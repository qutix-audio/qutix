// SPDX-License-Identifier: GPL-3.0-or-later

//! Task T4: the real-time path of the chain must not allocate.
//!
//! This test binary installs `AllocDisabler` as its global allocator. Inside
//! `assert_no_alloc`, any allocation or deallocation aborts the test binary in
//! debug builds, so a regression makes this test fail loudly.

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use qutix_core::{AudioConfig, ParamChange, ParamId, ProcessContext, Processor};
use qutix_engine::Chain;

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

struct Scale {
    factor: f32,
}

impl Processor for Scale {
    fn process(&mut self, ctx: &mut ProcessContext<'_, '_>) {
        if let Some(change) = ctx.param_changes.last() {
            self.factor = change.value;
        }
        for (out, inp) in ctx.outputs.iter_mut().zip(ctx.inputs.iter()) {
            for (o, i) in out.iter_mut().zip(inp.iter()).take(ctx.frames) {
                *o = i * self.factor;
            }
        }
    }

    fn reset(&mut self) {
        self.factor = 1.0;
    }
}

#[test]
fn chain_process_does_not_allocate() {
    let config = AudioConfig {
        sample_rate: 48_000,
        max_block_size: 64,
        channels: 2,
    };
    let mut chain = Chain::new(config);
    let first = chain.push_processor(Box::new(Scale { factor: 0.5 }));
    chain.push_processor(Box::new(Scale { factor: 2.0 }));

    let left = vec![0.25; 64];
    let right = vec![-0.25; 64];
    let mut out_left = vec![0.0; 64];
    let mut out_right = vec![0.0; 64];

    for block in 0..100 {
        chain
            .queue_change(
                first,
                ParamChange {
                    id: ParamId(0),
                    offset: 10,
                    value: 0.5 + block as f32 * 0.001,
                },
            )
            .unwrap();
        assert_no_alloc(|| {
            chain.process(&[&left, &right], &mut [&mut out_left, &mut out_right], 64);
        });
    }
    assert!(out_left.iter().all(|s| s.is_finite() && *s > 0.0));
}

#[test]
fn duplex_render_does_not_allocate() {
    use qutix_engine::backend::StreamStats;
    use qutix_engine::backend::duplex::DuplexCore;
    use std::sync::Arc;

    let mut chain = Chain::new(AudioConfig {
        sample_rate: 48_000,
        max_block_size: 64,
        channels: 1,
    });
    chain.push_processor(Box::new(Scale { factor: 0.5 }));
    let (mut producer, consumer) = rtrb::RingBuffer::new(1024);
    let mut core = DuplexCore::new(chain, consumer, Arc::new(StreamStats::default()));
    let mut output_f32 = vec![0.0f32; 256 * 2];
    let mut output_i16 = vec![0i16; 100 * 2];

    for _ in 0..50 {
        for _ in 0..300 {
            let _ = producer.push(0.25);
        }
        assert_no_alloc(|| {
            core.render(&mut output_f32, 2);
            core.render(&mut output_i16, 2);
        });
    }
}
