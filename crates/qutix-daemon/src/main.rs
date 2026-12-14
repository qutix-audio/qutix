// SPDX-License-Identifier: GPL-3.0-or-later

//! `qutixd`: the headless Qutix core.
//!
//! Runs the audio engine and, from task 0.7 on, exposes the API used by the
//! interface, the controls and the GPIO service. For now it can list audio
//! devices and run an instrument through a gain with the real interface.

use qutix_core::{ModuleInfo, ParamChange};
use qutix_engine::Chain;
use qutix_engine::backend::device::{self, StreamOptions};
use qutix_fx::Gain;
use std::process::ExitCode;

const MODULES: [ModuleInfo; 4] = [
    qutix_fx::INFO,
    qutix_studio::INFO,
    qutix_ai::INFO,
    qutix_deck::INFO,
];

const USAGE: &str = "\
Usage:
  qutixd                 Show modules and this help
  qutixd devices         List audio devices
  qutixd run [options]   Play the input through Qutix to the output

Options for run:
  --input <name|id>      Input device (default: the system's default input)
  --output <name|id>     Output device (default: the system's default output)
  --channel <n>          Input channel with the instrument, starting at 0 (default: 0)
  --gain-db <dB>         Gain applied to the instrument, -60 to 12 (default: 0)
  --buffer <frames>      Buffer size per callback (default: chosen by the system)
  --prefill <frames>     Safety margin between input and output (default: 256)
";

#[derive(Debug, Clone, PartialEq)]
struct RunOptions {
    stream: StreamOptions,
    gain_db: f32,
}

fn parse_run(args: &[String]) -> Result<RunOptions, String> {
    let mut options = RunOptions {
        stream: StreamOptions {
            prefill_frames: 256,
            max_block_size: 128,
            ..StreamOptions::default()
        },
        gain_db: 0.0,
    };
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        let mut value = || {
            iter.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        let number = |text: String| {
            text.parse::<f64>()
                .map_err(|_| format!("{flag}: '{text}' is not a number"))
        };
        match flag.as_str() {
            "--input" => options.stream.input = Some(value()?),
            "--output" => options.stream.output = Some(value()?),
            "--channel" => options.stream.input_channel = number(value()?)? as usize,
            "--gain-db" => options.gain_db = number(value()?)? as f32,
            "--buffer" => options.stream.buffer_frames = Some(number(value()?)? as u32),
            "--prefill" => options.stream.prefill_frames = number(value()?)? as usize,
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    Ok(options)
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn module_ids_are_unique() {
        let mut ids: Vec<_> = MODULES.iter().map(|m| m.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), MODULES.len());
    }

    #[test]
    fn run_options_have_sensible_defaults() {
        let options = parse_run(&[]).unwrap();
        assert_eq!(options.gain_db, 0.0);
        assert_eq!(options.stream.prefill_frames, 256);
        assert_eq!(options.stream.input, None);
    }

    #[test]
    fn run_options_are_parsed() {
        let options = parse_run(&args(&[
            "--input",
            "USB",
            "--channel",
            "1",
            "--gain-db",
            "-6",
            "--buffer",
            "128",
        ]))
        .unwrap();
        assert_eq!(options.stream.input.as_deref(), Some("USB"));
        assert_eq!(options.stream.input_channel, 1);
        assert_eq!(options.gain_db, -6.0);
        assert_eq!(options.stream.buffer_frames, Some(128));
    }

    #[test]
    fn bad_options_are_reported() {
        assert!(parse_run(&args(&["--gain-db"])).is_err());
        assert!(parse_run(&args(&["--gain-db", "loud"])).is_err());
        assert!(parse_run(&args(&["--volume", "3"])).is_err());
    }
}
