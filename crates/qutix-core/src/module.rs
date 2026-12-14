// SPDX-License-Identifier: GPL-3.0-or-later

//! The module contract, split in two so the compiler keeps non-real-time code
//! off the audio thread:
//!
//! - [`Module`] is the control side. It lives on the control thread, describes
//!   the module and its parameters, and may allocate memory.
//! - [`Processor`] is the audio side. [`Module::create_processor`] builds it
//!   with all the memory it will ever need, and from then on it runs on the
//!   audio thread.
//!
//! # Audio thread rules
//!
//! [`Processor::process`] and [`Processor::reset`] run on the real-time audio
//! thread. There they must not:
//!
//! - allocate or free memory (no `Vec::push`, `Box::new`, `String`);
//! - take locks or wait for another thread;
//! - do I/O (disk, network, console);
//! - panic.
//!
//! The tests check the first rule with `assert_no_alloc`.

use crate::param::{ParamChange, ParamSpec};

/// Fixed description of a module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleInfo {
    /// Short identifier; the first segment of its addresses.
    pub id: &'static str,
    /// Name shown in the interface.
    pub name: &'static str,
    /// One-line description.
    pub description: &'static str,
}

/// Audio configuration processors are created for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioConfig {
    /// Sample rate in Hz, for example 48000.
    pub sample_rate: u32,
    /// Largest number of frames a single [`Processor::process`] call receives.
    pub max_block_size: usize,
    /// Number of audio channels processed.
    pub channels: usize,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            max_block_size: 128,
            channels: 1,
        }
    }
}

/// What a processor receives for each block of audio.
pub struct ProcessContext<'a, 'b> {
    /// Input channels, each with at least `frames` samples.
    pub inputs: &'a [&'b [f32]],
    /// Output channels, each with at least `frames` samples.
    pub outputs: &'a mut [&'b mut [f32]],
    /// Number of samples per channel in this block.
    pub frames: usize,
    /// Parameter changes for this block, sorted by `offset`.
    pub param_changes: &'a [ParamChange],
}

/// Control side of a module.
pub trait Module: Send {
    /// Fixed description of the module.
    fn info(&self) -> ModuleInfo;

    /// Parameters the module exposes. A parameter's position in this list is
    /// its [`ParamId`](crate::ParamId).
    fn params(&self) -> &[ParamSpec];

    /// Builds a processor ready for the audio thread. All its memory is
    /// allocated here.
    fn create_processor(&self, config: &AudioConfig) -> Box<dyn Processor>;
}

/// Audio side of a module. Runs on the audio thread and never allocates.
pub trait Processor: Send {
    /// Processes one block of audio.
    fn process(&mut self, ctx: &mut ProcessContext<'_, '_>);

    /// Returns to the initial state, for example by clearing a delay's tail.
    fn reset(&mut self);
}
