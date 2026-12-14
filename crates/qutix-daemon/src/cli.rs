// SPDX-License-Identifier: GPL-3.0-or-later

//! Command-line parsing for `qutixd`, kept apart from the code that touches
//! audio hardware so it can be tested anywhere.

use qutix_core::ModuleInfo;
use qutix_engine::backend::device::StreamOptions;

/// Modules built into this binary.
pub const MODULES: [ModuleInfo; 4] = [
    qutix_fx::INFO,
    qutix_studio::INFO,
    qutix_ai::INFO,
    qutix_deck::INFO,
];

/// Help text.
pub const USAGE: &str = "\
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
/// Options of the `run` command.
pub struct RunOptions {
    /// How to open the devices.
    pub stream: StreamOptions,
    /// Gain applied to the instrument, in dB.
    pub gain_db: f32,
}

/// Parses the arguments that follow `run`.
pub fn parse_run(args: &[String]) -> Result<RunOptions, String> {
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
