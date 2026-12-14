// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading and writing WAV files as 32-bit float samples.

use std::path::Path;

/// Audio read from a file: one `Vec` per channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Audio {
    /// Samples per channel.
    pub channels: Vec<Vec<f32>>,
    /// Sample rate in Hz.
    pub sample_rate: u32,
}

/// Writes `channels` to `path` as a 32-bit float WAV file, creating parent
/// directories if needed.
pub fn write(path: &Path, channels: &[Vec<f32>], sample_rate: u32) -> Result<(), hound::Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let spec = hound::WavSpec {
        channels: channels.len() as u16,
        sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    let length = channels.first().map_or(0, Vec::len);
    for i in 0..length {
        for channel in channels {
            writer.write_sample(channel[i])?;
        }
    }
    writer.finalize()
}

/// Reads a WAV file. Integer files are converted to the -1 to 1 range.
pub fn read(path: &Path) -> Result<Audio, hound::Error> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let count = usize::from(spec.channels.max(1));
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1_i64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|v| v as f32 * scale))
                .collect::<Result<_, _>>()?
        }
    };
    let mut channels = vec![Vec::with_capacity(interleaved.len() / count); count];
    for frame in interleaved.chunks(count) {
        for (channel, &sample) in channels.iter_mut().zip(frame) {
            channel.push(sample);
        }
    }
    Ok(Audio {
        channels,
        sample_rate: spec.sample_rate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_samples_and_channels() {
        let dir = std::env::temp_dir().join(format!("qutix-wav-{}", std::process::id()));
        let path = dir.join("round_trip.wav");
        let channels = vec![vec![0.0, 0.5, -1.0], vec![0.25, -0.25, 1.0]];
        write(&path, &channels, 44_100).unwrap();
        let audio = read(&path).unwrap();
        assert_eq!(audio.channels, channels);
        assert_eq!(audio.sample_rate, 44_100);
        std::fs::remove_dir_all(dir).ok();
    }
}
