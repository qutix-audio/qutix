// SPDX-License-Identifier: GPL-3.0-or-later

//! The real-time half of a duplex stream: takes mono input from a ring
//! buffer, runs it through the chain and writes interleaved output.
//!
//! It is separate from the device code so it can be tested, including for
//! allocations, without an audio interface.

use super::StreamStats;
use crate::Chain;
use cpal::{FromSample, Sample};
use rtrb::Consumer;
use std::sync::Arc;

/// Runs a chain between an input ring buffer and an output callback.
pub struct DuplexCore {
    chain: Chain,
    input: Consumer<f32>,
    in_buf: Vec<f32>,
    out_buf: Vec<f32>,
    stats: Arc<StreamStats>,
}

impl DuplexCore {
    /// Creates the core. Buffers are sized to the chain's `max_block_size`;
    /// longer callbacks are processed in several blocks.
    ///
    /// Panics if the chain is not mono: phase 0 processes one input channel.
    pub fn new(chain: Chain, input: Consumer<f32>, stats: Arc<StreamStats>) -> Self {
        assert_eq!(chain.config().channels, 1, "the duplex core processes mono");
        let block = chain.config().max_block_size;
        Self {
            chain,
            input,
            in_buf: vec![0.0; block],
            out_buf: vec![0.0; block],
            stats,
        }
    }

    /// The chain being run.
    pub fn chain_mut(&mut self) -> &mut Chain {
        &mut self.chain
    }

    /// Fills one output callback. `output` is interleaved with
    /// `out_channels` channels; the mono result goes to every channel.
    /// Real-time safe.
    pub fn render<T>(&mut self, output: &mut [T], out_channels: usize)
    where
        T: Sample + FromSample<f32>,
    {
        let out_channels = out_channels.max(1);
        let total = output.len() / out_channels;
        let block = self.in_buf.len();
        let mut done = 0;
        let mut starved = false;

        while done < total {
            let frames = block.min(total - done);
            let available = self.input.slots().min(frames);
            if let Ok(chunk) = self.input.read_chunk(available) {
                let (first, second) = chunk.as_slices();
                self.in_buf[..first.len()].copy_from_slice(first);
                self.in_buf[first.len()..available].copy_from_slice(second);
                chunk.commit_all();
            }
            if available < frames {
                self.in_buf[available..frames].fill(0.0);
                starved = true;
            }

            self.chain.process(
                &[&self.in_buf[..frames]],
                &mut [&mut self.out_buf[..frames]],
                frames,
            );

            let frame_slots = output[done * out_channels..(done + frames) * out_channels]
                .chunks_exact_mut(out_channels);
            for (slots, &sample) in frame_slots.zip(&self.out_buf[..frames]) {
                let value = T::from_sample(sample.clamp(-1.0, 1.0));
                slots.fill(value);
            }
            done += frames;
        }

        if starved {
            self.stats.add_underrun();
        }
        self.stats.add_block();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qutix_core::{AudioConfig, ProcessContext, Processor};

    struct Double;

    impl Processor for Double {
        fn process(&mut self, ctx: &mut ProcessContext<'_, '_>) {
            for (out, inp) in ctx.outputs.iter_mut().zip(ctx.inputs.iter()) {
                for (o, i) in out.iter_mut().zip(inp.iter()).take(ctx.frames) {
                    *o = i * 2.0;
                }
            }
        }

        fn reset(&mut self) {}
    }

    fn core(block: usize) -> (DuplexCore, rtrb::Producer<f32>, Arc<StreamStats>) {
        let mut chain = Chain::new(AudioConfig {
            sample_rate: 48_000,
            max_block_size: block,
            channels: 1,
        });
        chain.push_processor(Box::new(Double));
        let (producer, consumer) = rtrb::RingBuffer::new(64);
        let stats = Arc::new(StreamStats::default());
        (
            DuplexCore::new(chain, consumer, stats.clone()),
            producer,
            stats,
        )
    }

    #[test]
    fn mono_result_goes_to_every_output_channel() {
        let (mut core, mut producer, stats) = core(4);
        for s in [0.1, 0.2, 0.3] {
            producer.push(s).unwrap();
        }
        let mut output = [0.0f32; 6];
        core.render(&mut output, 2);
        assert_eq!(output, [0.2, 0.2, 0.4, 0.4, 0.6, 0.6]);
        assert_eq!(stats.underruns(), 0);
        assert_eq!(stats.blocks(), 1);
    }

    #[test]
    fn long_callbacks_are_split_into_blocks() {
        let (mut core, mut producer, _) = core(2);
        for i in 0..5 {
            producer.push(i as f32 * 0.1).unwrap();
        }
        let mut output = [0.0f32; 5];
        core.render(&mut output, 1);
        let expected = [0.0, 0.2, 0.4, 0.6, 0.8];
        for (o, e) in output.iter().zip(expected) {
            assert!((o - e).abs() < 1e-6);
        }
    }

    #[test]
    fn missing_input_becomes_silence_and_counts_an_underrun() {
        let (mut core, mut producer, stats) = core(4);
        producer.push(0.25).unwrap();
        let mut output = [1.0f32; 3];
        core.render(&mut output, 1);
        assert_eq!(output, [0.5, 0.0, 0.0]);
        assert_eq!(stats.underruns(), 1);
    }

    #[test]
    fn integer_outputs_are_converted_and_clipped() {
        let (mut core, mut producer, _) = core(4);
        producer.push(0.25).unwrap();
        producer.push(0.9).unwrap();
        let mut output = [0i16; 2];
        core.render(&mut output, 1);
        assert_eq!(output[0], i16::from_sample(0.5f32));
        assert_eq!(output[1], i16::MAX);
    }
}
