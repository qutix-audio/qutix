// SPDX-License-Identifier: GPL-3.0-or-later

//! # qutix-engine
//!
//! The Qutix audio engine.
//!
//! - [`chain`]: a chain of processors that runs on the audio thread without
//!   allocating, with per-node parameter changes.
//! - [`offline`]: renders audio through a chain without an audio interface and
//!   without real time. Deterministic: the same input always gives the same
//!   output. It is the base of the reference audio tests (task T2).
//! - [`wav`]: reading and writing WAV files.
//! - [`reference`](mod@reference): compares rendered audio against stored reference files
//!   (task T3).
//! - [`signals`]: deterministic test signals.
//! - [`backend`]: real audio interfaces (cpal) and the null backend (task
//!   0.2).
//!
//! Parameter changes from other threads (command queues) come in task 0.3.
//! See `docs/en/design/core.md`.

pub mod backend;
pub mod chain;
pub mod offline;
pub mod reference;
pub mod signals;
pub mod wav;

pub use chain::{Chain, NodeId, QueueFull};
pub use offline::{Automation, render};
