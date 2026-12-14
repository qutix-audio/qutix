// SPDX-License-Identifier: GPL-3.0-or-later

//! Offline rendering: runs audio through a [`Chain`] block by block, without an
//! audio interface and without real time.
//!
//! The result depends only on the input, the chain and the automation, never on
//! timing, so it can be compared sample by sample against a stored reference.

use crate::chain::{Chain, MAX_CHANNELS, NodeId};
use qutix_core::{ParamChange, ParamId};

/// A parameter change scheduled at an absolute position of the render.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Automation {
    /// Sample of the whole render where the change applies.
    pub frame: u64,
    /// Node that receives the change.
    pub node: NodeId,
    /// Parameter of that node.
    pub id: ParamId,
    /// New real value.
    pub value: f32,
}

/// Renders `input` (one `Vec` per channel, all the same length) through
/// `chain` in blocks of `block_size` frames, applying `automation` at its exact
/// sample. Returns one `Vec` per channel with the output.
///
/// Panics if the channel count does not match the chain, if the channels
/// differ in length, or if `block_size` is zero or larger than the chain's
/// `max_block_size`.
pub fn render(
    chain: &mut Chain,
    input: &[Vec<f32>],
    automation: &[Automation],
    block_size: usize,
) -> Vec<Vec<f32>> {
    let channels = chain.config().channels;
    assert_eq!(input.len(), channels, "input channels must match the chain");
    assert!(
        block_size > 0 && block_size <= chain.config().max_block_size,
        "block size must be between 1 and the chain's max_block_size"
    );
    let length = input.first().map_or(0, Vec::len);
    assert!(
        input.iter().all(|c| c.len() == length),
        "all channels must have the same length"
    );

    let mut automation = automation.to_vec();
    automation.sort_by_key(|a| a.frame);
    let mut next_automation = 0;

    let mut output = vec![vec![0.0; length]; channels];
    let mut start = 0;
    while start < length {
        let frames = block_size.min(length - start);
        let end = (start + frames) as u64;

        while let Some(a) = automation.get(next_automation) {
            if a.frame >= end {
                break;
            }
            let offset = a.frame.saturating_sub(start as u64) as u32;
            chain
                .queue_change(
                    a.node,
                    ParamChange {
                        id: a.id,
                        offset,
                        value: a.value,
                    },
                )
                .expect("too many automation points in one block");
            next_automation += 1;
        }

        let mut ins: [&[f32]; MAX_CHANNELS] = Default::default();
        for (slot, channel) in ins.iter_mut().zip(input) {
            *slot = &channel[start..start + frames];
        }
        let mut outs: [&mut [f32]; MAX_CHANNELS] = Default::default();
        for (slot, channel) in outs.iter_mut().zip(output.iter_mut()) {
            *slot = &mut channel[start..start + frames];
        }
        chain.process(&ins[..channels], &mut outs[..channels], frames);
        start += frames;
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use qutix_core::{AudioConfig, ProcessContext, Processor};

    /// Outputs the last parameter value it received, ignoring the input.
    struct Hold {
        value: f32,
    }

    impl Processor for Hold {
        fn process(&mut self, ctx: &mut ProcessContext<'_, '_>) {
            let mut next = 0;
            for i in 0..ctx.frames {
                while let Some(change) = ctx.param_changes.get(next) {
                    if change.offset as usize > i {
                        break;
                    }
                    self.value = change.value;
                    next += 1;
                }
                ctx.outputs[0][i] = self.value;
            }
        }

        fn reset(&mut self) {
            self.value = 0.0;
        }
    }

    fn chain() -> (Chain, NodeId) {
        let mut chain = Chain::new(AudioConfig {
            sample_rate: 48_000,
            max_block_size: 4,
            channels: 1,
        });
        let node = chain.push_processor(Box::new(Hold { value: 0.0 }));
        (chain, node)
    }

    fn point(frame: u64, node: NodeId, value: f32) -> Automation {
        Automation {
            frame,
            node,
            id: ParamId(0),
            value,
        }
    }

    #[test]
    fn automation_lands_on_its_exact_sample_across_blocks() {
        let (mut chain, node) = chain();
        let automation = [point(6, node, 2.0), point(1, node, 1.0)];
        let out = render(&mut chain, &[vec![0.0; 10]], &automation, 4);
        assert_eq!(
            out[0],
            vec![0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0]
        );
    }

    #[test]
    fn block_size_does_not_change_the_result() {
        let automation = |node| [point(3, node, 0.5), point(9, node, -1.0)];
        let (mut a, node_a) = chain();
        let (mut b, node_b) = chain();
        let input = vec![vec![0.0; 13]];
        let out_a = render(&mut a, &input, &automation(node_a), 4);
        let out_b = render(&mut b, &input, &automation(node_b), 3);
        assert_eq!(out_a, out_b);
    }
}
