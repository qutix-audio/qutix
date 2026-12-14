// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-core
//!
//! Núcleo de Qutix: los tipos y contratos que comparten todos los módulos.
//!
//! Los módulos (`qutix-fx`, `qutix-studio`, `qutix-ai`, `qutix-deck`) nunca se
//! importan entre sí. Se comunican solo a través de lo que define este crate:
//!
//! - [`address`]: direcciones de parámetros, como `fx/guitarra/delay/mix`.
//! - [`module`]: el contrato que implementa cada módulo.
//! - [`music`]: conceptos musicales básicos (tempo, compás).
//!
//! Ver `docs/vision-y-arquitectura.md` para el diseño completo.

pub mod address;
pub mod module;
pub mod music;

pub use address::{AddressError, ParamAddress};
pub use module::{AudioConfig, Module, ModuleInfo, ParamSpec, ProcessContext};
pub use music::{Tempo, TimeSignature};
