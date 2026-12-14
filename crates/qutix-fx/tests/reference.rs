// SPDX-License-Identifier: GPL-3.0-or-later

//! Task T3: reference audio tests for the effects.
//!
//! Each test renders a deterministic signal through a chain with the offline
//! renderer and compares it against a WAV file in `tests/reference/`. To
//! regenerate the files after an intended change, run the tests with
//! `QUTIX_BLESS=1` and listen to the result before committing.

use qutix_core::AudioConfig;
use qutix_engine::{Automation, Chain, reference, render, signals};
use qutix_fx::Gain;
use std::path::PathBuf;

const SAMPLE_RATE: u32 = 48_000;

fn reference_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/reference")
}

fn config() -> AudioConfig {
    AudioConfig {
        sample_rate: SAMPLE_RATE,
        max_block_size: 128,
        channels: 1,
    }
}

fn guitar_note() -> Vec<f32> {
    signals::pluck(110.0, 1.0, SAMPLE_RATE)
}

fn check(name: &str, output: &[Vec<f32>]) {
    if let Err(error) = reference::check(&reference_dir(), name, output, SAMPLE_RATE) {
        panic!("{name}: {error}");
    }
}

#[test]
fn gain_minus_6_db() {
    let mut chain = Chain::new(config());
    let gain = chain.push(&Gain::new("guitar").unwrap());
    let automation = [Automation {
        frame: 0,
        node: gain,
        id: Gain::DB,
        value: -6.0,
    }];
    let output = render(&mut chain, &[guitar_note()], &automation, 128);
    check("gain_minus_6_db", &output);
}

#[test]
fn gain_automation_ramps_without_jumps() {
    let mut chain = Chain::new(config());
    let gain = chain.push(&Gain::new("guitar").unwrap());
    let point = |seconds: f64, value: f32| Automation {
        frame: (seconds * f64::from(SAMPLE_RATE)) as u64,
        node: gain,
        id: Gain::DB,
        value,
    };
    let automation = [point(0.25, -24.0), point(0.6, 6.0)];
    let output = render(&mut chain, &[guitar_note()], &automation, 64);
    check("gain_automation", &output);
}

#[test]
fn two_gains_in_a_chain_add_up() {
    let render_with = |gains: &[f32]| {
        let mut chain = Chain::new(config());
        let mut automation = Vec::new();
        for (i, &db) in gains.iter().enumerate() {
            let node = chain.push(&Gain::new(&format!("g{i}")).unwrap());
            automation.push(Automation {
                frame: 0,
                node,
                id: Gain::DB,
                value: db,
            });
        }
        render(&mut chain, &[guitar_note()], &automation, 128)
    };
    let two_steps = render_with(&[-3.0, -9.0]);
    let one_step = render_with(&[-12.0]);
    // During the 20 ms ramps the product of two ramps is not a single ramp;
    // compare once both have settled.
    let settled = 2_000;
    let difference = two_steps[0][settled..]
        .iter()
        .zip(&one_step[0][settled..])
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(difference < 1e-3, "difference {difference}");
}
