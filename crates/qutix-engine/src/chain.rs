// SPDX-License-Identifier: GPL-3.0-or-later

//! A chain of processors: input, processors in order, output.
//!
//! Building the chain ([`Chain::push`]) and queueing parameter changes
//! ([`Chain::queue_change`]) happen outside the audio thread. [`Chain::process`]
//! is the real-time path: it never allocates, locks or does I/O.

use qutix_core::{AudioConfig, Module, ParamChange, ProcessContext, Processor};
use std::fmt;

/// Most channels a chain can process.
pub const MAX_CHANNELS: usize = 8;

/// Most parameter changes a node can hold for one block.
pub const MAX_CHANGES_PER_BLOCK: usize = 64;

/// Position of a processor in a [`Chain`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub usize);

/// A node's queue of parameter changes for the next block is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueFull;

impl fmt::Display for QueueFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the node already holds {MAX_CHANGES_PER_BLOCK} changes for this block"
        )
    }
}

impl std::error::Error for QueueFull {}

struct Node {
    processor: Box<dyn Processor>,
    pending: Vec<ParamChange>,
}

/// A chain of processors with preallocated buffers.
pub struct Chain {
    config: AudioConfig,
    nodes: Vec<Node>,
    front: Vec<f32>,
    back: Vec<f32>,
}

impl Chain {
    /// Creates an empty chain. Panics if `config.channels` is zero or larger
    /// than [`MAX_CHANNELS`].
    pub fn new(config: AudioConfig) -> Self {
        assert!(
            (1..=MAX_CHANNELS).contains(&config.channels),
            "a chain supports 1 to {MAX_CHANNELS} channels"
        );
        let size = config.channels * config.max_block_size;
        Self {
            config,
            nodes: Vec::new(),
            front: vec![0.0; size],
            back: vec![0.0; size],
        }
    }

    /// Audio configuration of the chain.
    pub fn config(&self) -> &AudioConfig {
        &self.config
    }

    /// Number of processors in the chain.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the chain has no processors (it then copies input to output).
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Appends a processor created by `module`. Not real-time safe.
    pub fn push(&mut self, module: &dyn Module) -> NodeId {
        self.push_processor(module.create_processor(&self.config))
    }

    /// Appends an already created processor. Not real-time safe.
    pub fn push_processor(&mut self, processor: Box<dyn Processor>) -> NodeId {
        self.nodes.push(Node {
            processor,
            pending: Vec::with_capacity(MAX_CHANGES_PER_BLOCK),
        });
        NodeId(self.nodes.len() - 1)
    }

    /// Queues a parameter change for the next block, keeping each node's
    /// changes sorted by offset.
    ///
    /// Panics if `node` does not belong to this chain.
    pub fn queue_change(&mut self, node: NodeId, change: ParamChange) -> Result<(), QueueFull> {
        let pending = &mut self.nodes[node.0].pending;
        if pending.len() == pending.capacity() {
            return Err(QueueFull);
        }
        let index = pending.partition_point(|c| c.offset <= change.offset);
        pending.insert(index, change);
        Ok(())
    }

    /// Resets every processor to its initial state.
    pub fn reset(&mut self) {
        for node in &mut self.nodes {
            node.processor.reset();
            node.pending.clear();
        }
    }

    /// Processes one block. Real-time safe.
    ///
    /// `inputs` and `outputs` need `config.channels` channels with at least
    /// `frames` samples each. Blocks longer than `config.max_block_size` are
    /// cut to that size; changes with an offset past the end of the block
    /// apply on its last sample.
    pub fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], frames: usize) {
        let channels = self.config.channels;
        let stride = self.config.max_block_size;
        let frames = frames.min(stride);
        debug_assert!(inputs.len() >= channels && outputs.len() >= channels);

        for (c, input) in inputs.iter().take(channels).enumerate() {
            self.front[c * stride..c * stride + frames].copy_from_slice(&input[..frames]);
        }

        let last = frames.saturating_sub(1) as u32;
        for node in &mut self.nodes {
            for change in &mut node.pending {
                change.offset = change.offset.min(last);
            }

            let mut ins: [&[f32]; MAX_CHANNELS] = Default::default();
            for (c, slot) in ins.iter_mut().take(channels).enumerate() {
                *slot = &self.front[c * stride..c * stride + frames];
            }
            let mut outs: [&mut [f32]; MAX_CHANNELS] = Default::default();
            for (slot, chunk) in outs.iter_mut().zip(self.back.chunks_mut(stride)) {
                *slot = &mut chunk[..frames];
            }

            let mut ctx = ProcessContext {
                inputs: &ins[..channels],
                outputs: &mut outs[..channels],
                frames,
                param_changes: &node.pending,
            };
            node.processor.process(&mut ctx);
            node.pending.clear();
            std::mem::swap(&mut self.front, &mut self.back);
        }

        for (c, output) in outputs.iter_mut().take(channels).enumerate() {
            output[..frames].copy_from_slice(&self.front[c * stride..c * stride + frames]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qutix_core::ParamId;

    /// Multiplies by the last value it received, applied from its offset.
    struct Scale {
        factor: f32,
    }

    impl Processor for Scale {
        fn process(&mut self, ctx: &mut ProcessContext<'_, '_>) {
            let mut next = 0;
            for i in 0..ctx.frames {
                while let Some(change) = ctx.param_changes.get(next) {
                    if change.offset as usize > i {
                        break;
                    }
                    self.factor = change.value;
                    next += 1;
                }
                for (out, inp) in ctx.outputs.iter_mut().zip(ctx.inputs.iter()) {
                    out[i] = inp[i] * self.factor;
                }
            }
        }

        fn reset(&mut self) {
            self.factor = 1.0;
        }
    }

    fn change(offset: u32, value: f32) -> ParamChange {
        ParamChange {
            id: ParamId(0),
            offset,
            value,
        }
    }

    fn config(channels: usize) -> AudioConfig {
        AudioConfig {
            sample_rate: 48_000,
            max_block_size: 8,
            channels,
        }
    }

    fn run(chain: &mut Chain, input: &[f32]) -> Vec<f32> {
        let mut out = vec![0.0; input.len()];
        chain.process(&[input], &mut [out.as_mut_slice()], input.len());
        out
    }

    #[test]
    fn empty_chain_copies_input() {
        let mut chain = Chain::new(config(1));
        assert_eq!(run(&mut chain, &[1.0, -0.5, 0.25]), vec![1.0, -0.5, 0.25]);
    }

    #[test]
    fn processors_run_in_order() {
        let mut chain = Chain::new(config(1));
        chain.push_processor(Box::new(Scale { factor: 2.0 }));
        chain.push_processor(Box::new(Scale { factor: 3.0 }));
        assert_eq!(run(&mut chain, &[1.0, 2.0]), vec![6.0, 12.0]);
    }

    #[test]
    fn changes_apply_at_their_offset_in_order() {
        let mut chain = Chain::new(config(1));
        let node = chain.push_processor(Box::new(Scale { factor: 1.0 }));
        chain.queue_change(node, change(3, 0.0)).unwrap();
        chain.queue_change(node, change(1, 2.0)).unwrap();
        assert_eq!(run(&mut chain, &[1.0; 5]), vec![1.0, 2.0, 2.0, 0.0, 0.0]);
        assert_eq!(
            run(&mut chain, &[1.0; 2]),
            vec![0.0, 0.0],
            "changes are consumed"
        );
    }

    #[test]
    fn late_changes_apply_on_the_last_sample() {
        let mut chain = Chain::new(config(1));
        let node = chain.push_processor(Box::new(Scale { factor: 1.0 }));
        chain.queue_change(node, change(100, 5.0)).unwrap();
        assert_eq!(run(&mut chain, &[1.0; 3]), vec![1.0, 1.0, 5.0]);
    }

    #[test]
    fn queue_reports_when_full() {
        let mut chain = Chain::new(config(1));
        let node = chain.push_processor(Box::new(Scale { factor: 1.0 }));
        for i in 0..MAX_CHANGES_PER_BLOCK {
            chain.queue_change(node, change(i as u32, 1.0)).unwrap();
        }
        assert_eq!(chain.queue_change(node, change(0, 1.0)), Err(QueueFull));
    }

    #[test]
    fn channels_stay_separate() {
        let mut chain = Chain::new(config(2));
        chain.push_processor(Box::new(Scale { factor: 2.0 }));
        let left = [1.0, 2.0];
        let right = [-1.0, -2.0];
        let mut out_l = [0.0; 2];
        let mut out_r = [0.0; 2];
        chain.process(&[&left, &right], &mut [&mut out_l, &mut out_r], 2);
        assert_eq!(out_l, [2.0, 4.0]);
        assert_eq!(out_r, [-2.0, -4.0]);
    }
}
