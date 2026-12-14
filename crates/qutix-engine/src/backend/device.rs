// SPDX-License-Identifier: GPL-3.0-or-later

//! Real audio interfaces through cpal.
//!
//! Input and output run as two streams joined by a ring buffer. The input
//! callback pushes one channel (the instrument) into the ring; the output
//! callback runs the chain through [`DuplexCore`] and writes the result to
//! every output channel. The ring starts with some silence so the output does
//! not run dry while the two streams settle; that silence is part of the
//! round-trip latency.

use super::duplex::DuplexCore;
use super::{BackendError, StreamStats};
use crate::Chain;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use qutix_core::AudioConfig;
use std::sync::Arc;

/// Size of the ring buffer between input and output, in samples.
const RING_CAPACITY: usize = 16_384;

/// An audio device as the system reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Stable identifier, usable to select the device.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Input channels of its default input configuration (0 if none).
    pub input_channels: u16,
    /// Output channels of its default output configuration (0 if none).
    pub output_channels: u16,
    /// Sample rate of its default configuration, if known.
    pub sample_rate: Option<u32>,
    /// Whether it is the system's default input.
    pub default_input: bool,
    /// Whether it is the system's default output.
    pub default_output: bool,
}

/// Lists the audio devices of the system's default audio host.
pub fn list_devices() -> Result<Vec<DeviceInfo>, BackendError> {
    let host = cpal::default_host();
    let default_in = host.default_input_device().and_then(|d| d.id().ok());
    let default_out = host.default_output_device().and_then(|d| d.id().ok());

    let mut devices = Vec::new();
    for device in host.devices()? {
        let Ok(id) = device.id() else { continue };
        let name = device
            .description()
            .map(|d| d.name().to_owned())
            .unwrap_or_else(|_| device.to_string());
        let input = device.default_input_config().ok();
        let output = device.default_output_config().ok();
        devices.push(DeviceInfo {
            id: id.to_string(),
            name,
            input_channels: input.as_ref().map_or(0, |c| c.channels()),
            output_channels: output.as_ref().map_or(0, |c| c.channels()),
            sample_rate: output.as_ref().or(input.as_ref()).map(|c| c.sample_rate()),
            default_input: default_in.as_ref() == Some(&id),
            default_output: default_out.as_ref() == Some(&id),
        });
    }
    Ok(devices)
}

/// How to open the devices.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamOptions {
    /// Input device: its id or part of its name. `None` uses the default.
    pub input: Option<String>,
    /// Output device: its id or part of its name. `None` uses the default.
    pub output: Option<String>,
    /// Input channel that carries the instrument, starting at 0.
    pub input_channel: usize,
    /// Buffer size per callback, in frames. `None` lets the system choose.
    pub buffer_frames: Option<u32>,
    /// Silence placed in the ring buffer at start, in frames. Larger values
    /// avoid gaps on slow systems at the cost of latency.
    pub prefill_frames: usize,
    /// Largest block the chain processes at once.
    pub max_block_size: usize,
}

/// What a running stream ended up using.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamInfo {
    /// Input device name.
    pub input_name: String,
    /// Output device name.
    pub output_name: String,
    /// Sample rate of both streams.
    pub sample_rate: u32,
    /// Channels of the input stream.
    pub input_channels: u16,
    /// Channels of the output stream.
    pub output_channels: u16,
    /// Requested buffer size, if any.
    pub buffer_frames: Option<u32>,
    /// Silence placed in the ring at start, in frames.
    pub prefill_frames: usize,
}

impl StreamInfo {
    /// Latency Qutix adds on top of the system's own buffers: the prefill
    /// plus one requested buffer on each side, in milliseconds.
    pub fn added_latency_ms(&self) -> f64 {
        let buffers = 2 * self.buffer_frames.unwrap_or(0) as usize;
        (self.prefill_frames + buffers) as f64 * 1000.0 / f64::from(self.sample_rate)
    }
}

/// Input and output streams running a chain. Dropping it stops the audio.
pub struct DeviceStream {
    _input: cpal::Stream,
    _output: cpal::Stream,
    stats: Arc<StreamStats>,
    info: StreamInfo,
}

impl DeviceStream {
    /// Counters of the running stream.
    pub fn stats(&self) -> &StreamStats {
        &self.stats
    }

    /// What the stream ended up using.
    pub fn info(&self) -> &StreamInfo {
        &self.info
    }
}

fn find_device(
    host: &cpal::Host,
    wanted: Option<&str>,
    input: bool,
) -> Result<cpal::Device, BackendError> {
    let Some(wanted) = wanted else {
        let default = if input {
            host.default_input_device()
        } else {
            host.default_output_device()
        };
        return default.ok_or_else(|| {
            BackendError::DeviceNotFound(
                if input {
                    "default input"
                } else {
                    "default output"
                }
                .into(),
            )
        });
    };
    let needle = wanted.to_lowercase();
    host.devices()?
        .find(|device| {
            let capable = if input {
                device.supports_input()
            } else {
                device.supports_output()
            };
            let id = device.id().map(|id| id.to_string()).unwrap_or_default();
            let name = device
                .description()
                .map(|d| d.name().to_lowercase())
                .unwrap_or_default();
            capable && (id == wanted || name.contains(&needle))
        })
        .ok_or_else(|| BackendError::DeviceNotFound(wanted.to_owned()))
}

fn device_name(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.name().to_owned())
        .unwrap_or_else(|_| device.to_string())
}

/// Opens the devices and starts running the chain that `build` creates for
/// the sample rate the devices agree on.
pub fn start(
    options: &StreamOptions,
    build: impl FnOnce(&AudioConfig) -> Chain,
) -> Result<DeviceStream, BackendError> {
    let host = cpal::default_host();
    let input_device = find_device(&host, options.input.as_deref(), true)?;
    let output_device = find_device(&host, options.output.as_deref(), false)?;

    let output_supported = output_device.default_output_config()?;
    let sample_rate = output_supported.sample_rate();
    let wanted_channels = options.input_channel + 1;
    let input_supported = match input_device.default_input_config() {
        Ok(config)
            if config.sample_rate() == sample_rate
                && usize::from(config.channels()) >= wanted_channels =>
        {
            config
        }
        _ => input_device
            .supported_input_configs()?
            .filter(|range| {
                range.min_sample_rate() <= sample_rate
                    && sample_rate <= range.max_sample_rate()
                    && usize::from(range.channels()) >= wanted_channels
            })
            .max_by_key(|range| {
                (
                    range.sample_format() == SampleFormat::F32,
                    std::cmp::Reverse(range.channels()),
                )
            })
            .map(|range| range.with_sample_rate(sample_rate))
            .ok_or_else(|| BackendError::SampleRateMismatch {
                output: sample_rate,
                detail: format!(
                    "no input configuration supports it with at least {wanted_channels} channel(s)"
                ),
            })?,
    };

    if options.input_channel >= usize::from(input_supported.channels()) {
        return Err(BackendError::Audio(format!(
            "input channel {} does not exist; the device has {}",
            options.input_channel,
            input_supported.channels()
        )));
    }

    let buffer_size = options
        .buffer_frames
        .map_or(BufferSize::Default, BufferSize::Fixed);
    let input_config = StreamConfig {
        channels: input_supported.channels(),
        sample_rate,
        buffer_size,
    };
    let output_config = StreamConfig {
        channels: output_supported.channels(),
        sample_rate,
        buffer_size,
    };

    let chain = build(&AudioConfig {
        sample_rate,
        max_block_size: options.max_block_size.max(1),
        channels: 1,
    });

    let (mut producer, consumer) = rtrb::RingBuffer::new(RING_CAPACITY);
    let prefill = options.prefill_frames.min(RING_CAPACITY / 2);
    for _ in 0..prefill {
        let _ = producer.push(0.0);
    }

    let stats = Arc::new(StreamStats::default());
    let core = DuplexCore::new(chain, consumer, stats.clone());

    let input = match input_supported.sample_format() {
        SampleFormat::F32 => build_input::<f32>(
            &input_device,
            &input_config,
            options.input_channel,
            producer,
            stats.clone(),
        ),
        SampleFormat::I16 => build_input::<i16>(
            &input_device,
            &input_config,
            options.input_channel,
            producer,
            stats.clone(),
        ),
        SampleFormat::I32 => build_input::<i32>(
            &input_device,
            &input_config,
            options.input_channel,
            producer,
            stats.clone(),
        ),
        SampleFormat::U16 => build_input::<u16>(
            &input_device,
            &input_config,
            options.input_channel,
            producer,
            stats.clone(),
        ),
        other => return Err(BackendError::UnsupportedFormat(other.to_string())),
    }?;
    let output = match output_supported.sample_format() {
        SampleFormat::F32 => build_output::<f32>(&output_device, &output_config, core),
        SampleFormat::I16 => build_output::<i16>(&output_device, &output_config, core),
        SampleFormat::I32 => build_output::<i32>(&output_device, &output_config, core),
        SampleFormat::U16 => build_output::<u16>(&output_device, &output_config, core),
        other => return Err(BackendError::UnsupportedFormat(other.to_string())),
    }?;

    input.play()?;
    output.play()?;

    Ok(DeviceStream {
        _input: input,
        _output: output,
        stats,
        info: StreamInfo {
            input_name: device_name(&input_device),
            output_name: device_name(&output_device),
            sample_rate,
            input_channels: input_config.channels,
            output_channels: output_config.channels,
            buffer_frames: options.buffer_frames,
            prefill_frames: prefill,
        },
    })
}

fn report_error(error: cpal::Error) {
    eprintln!("audio stream error: {error}");
}

fn build_input<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channel: usize,
    mut producer: rtrb::Producer<f32>,
    stats: Arc<StreamStats>,
) -> Result<cpal::Stream, BackendError>
where
    T: SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    let stream = device.build_input_stream(
        *config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let mut dropped = false;
            for frame in data.chunks_exact(channels) {
                if producer.push(frame[channel].to_sample::<f32>()).is_err() {
                    dropped = true;
                }
            }
            if dropped {
                stats.add_overrun();
            }
        },
        report_error,
        None,
    )?;
    Ok(stream)
}

fn build_output<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut core: DuplexCore,
) -> Result<cpal::Stream, BackendError>
where
    T: SizedSample + Sample + FromSample<f32> + Send + 'static,
{
    let channels = usize::from(config.channels);
    let stream = device.build_output_stream(
        *config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| core.render(data, channels),
        report_error,
        None,
    )?;
    Ok(stream)
}
