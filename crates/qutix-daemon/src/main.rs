// SPDX-License-Identifier: GPL-3.0-or-later

//! `qutixd`: the headless Qutix core.
//!
//! Runs the audio engine and, from task 0.7 on, exposes the API used by the
//! interface, the controls and the GPIO service. For now it can list audio
//! devices and run an instrument through a gain with the real interface.

mod cli;

use cli::{MODULES, USAGE, parse_run};
use qutix_core::ParamChange;
use qutix_engine::Chain;
use qutix_engine::backend::device;
use qutix_fx::Gain;
use std::process::ExitCode;

fn show_modules() {
    println!("qutixd {}", env!("CARGO_PKG_VERSION"));
    println!();
    println!("Available modules:");
    for module in MODULES {
        println!(
            "  {:<8} {:<12} {}",
            module.id, module.name, module.description
        );
    }
    println!();
    print!("{USAGE}");
}

fn list_devices() -> Result<(), String> {
    let devices = device::list_devices().map_err(|e| e.to_string())?;
    if devices.is_empty() {
        println!("No audio devices found.");
    }
    for d in devices {
        let mut tags = Vec::new();
        if d.default_input {
            tags.push("default input");
        }
        if d.default_output {
            tags.push("default output");
        }
        let tags = if tags.is_empty() {
            String::new()
        } else {
            format!(" [{}]", tags.join(", "))
        };
        let rate = d.sample_rate.map_or("?".into(), |r| format!("{r} Hz"));
        println!("{}{tags}", d.name);
        println!(
            "    in: {} ch   out: {} ch   {rate}   id: {}",
            d.input_channels, d.output_channels, d.id
        );
    }
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let options = parse_run(args)?;
    let gain = Gain::new("main").map_err(|e| e.to_string())?;
    let stream = device::start(&options.stream, |config| {
        let mut chain = Chain::new(*config);
        let node = chain.push(&gain);
        chain
            .queue_change(
                node,
                ParamChange {
                    id: Gain::DB,
                    offset: 0,
                    value: options.gain_db,
                },
            )
            .expect("an empty queue has room");
        chain
    })
    .map_err(|e| e.to_string())?;

    let info = stream.info();
    println!(
        "Input:  {} (channel {} of {})",
        info.input_name, options.stream.input_channel, info.input_channels
    );
    println!(
        "Output: {} ({} channels)",
        info.output_name, info.output_channels
    );
    println!(
        "{} Hz, gain {} dB, latency added by Qutix: {:.1} ms (plus the system's own buffers)",
        info.sample_rate,
        options.gain_db,
        info.added_latency_ms()
    );
    println!("Playing. Press Enter to stop.");

    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);

    let stats = stream.stats();
    println!(
        "Stopped after {} callbacks: {} gaps (underruns), {} lost input (overruns).",
        stats.blocks(),
        stats.underruns(),
        stats.overruns()
    );
    if stats.underruns() > 0 || stats.overruns() > 0 {
        println!("If you heard clicks, try a larger --prefill or --buffer.");
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        None | Some("help" | "--help" | "-h") => {
            show_modules();
            Ok(())
        }
        Some("devices") => list_devices(),
        Some("run") => run(&args[1..]),
        Some(other) => Err(format!("unknown command '{other}'\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
