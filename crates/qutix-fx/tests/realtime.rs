// SPDX-License-Identifier: GPL-3.0-or-later

//! Task T4: effect processors must not allocate on the audio thread.
//!
//! This test binary installs `AllocDisabler` as its global allocator. Inside
//! `assert_no_alloc`, any allocation or deallocation aborts the test binary in
//! debug builds. Every new effect gets a case here.

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use qutix_core::{AudioConfig, Module, ParamChange};
use qutix_engine::{Chain, signals};
use qutix_fx::Gain;

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

fn assert_module_is_real_time_safe(module: &dyn Module, changes: &[ParamChange]) {
    let config = AudioConfig {
        sample_rate: 48_000,
        max_block_size: 128,
        channels: 1,
    };
    let mut chain = Chain::new(config);
    let node = chain.push(module);
    let input = signals::noise(0.5, 0.1, 48_000, 1);
    let mut output = vec![0.0; 128];

    for block in input.chunks(128) {
        for &change in changes {
            chain.queue_change(node, change).unwrap();
        }
        assert_no_alloc(|| {
            chain.process(&[block], &mut [&mut output[..]], block.len());
        });
    }
}

#[test]
fn gain_does_not_allocate() {
    let changes = [
        ParamChange {
            id: Gain::DB,
            offset: 0,
            value: -12.0,
        },
        ParamChange {
            id: Gain::DB,
            offset: 64,
            value: 3.0,
        },
    ];
    assert_module_is_real_time_safe(&Gain::new("guitar").unwrap(), &changes);
}
