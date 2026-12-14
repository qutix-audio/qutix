// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-core
//!
//! The Qutix core: the types and contracts shared by every module.
//!
//! Modules (`qutix-fx`, `qutix-studio`, `qutix-ai`, `qutix-deck`) never import
//! each other. They communicate only through what this crate defines:
//!
//! - [`address`]: parameter addresses, such as `fx/guitar/delay/mix`.
//! - [`param`]: parameter descriptions, identifiers and changes.
//! - [`module`]: the contract every module implements, split into a control
//!   side ([`Module`]) and an audio side ([`Processor`]).
//! - [`dsp`]: small real-time helpers, such as parameter smoothing.
//! - [`music`]: basic musical concepts (tempo, time signature).
//!
//! The full design is in `docs/en/design/core.md` (`docs/es/design/core.md`
//! in Spanish).

pub mod address;
pub mod dsp;
pub mod module;
pub mod music;
pub mod param;

pub use address::{AddressError, ParamAddress};
pub use dsp::SmoothedParam;
pub use module::{AudioConfig, Module, ModuleInfo, ProcessContext, Processor};
pub use music::{Tempo, TimeSignature};
pub use param::{Curve, ParamChange, ParamId, ParamKind, ParamSpec};
