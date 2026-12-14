// SPDX-License-Identifier: GPL-3.0-or-later

//! Audio backends: what runs a [`Chain`](crate::Chain) against the outside
//! world.
//!
//! - [`device`]: real audio interfaces through cpal (WASAPI on Windows, ALSA
//!   on Linux). The input and output streams are joined by a non-blocking
//!   ring buffer; [`duplex`] holds the real-time part of that join.
//! - [`null`]: processes silence at real-time pace, without an interface. It
//!   is used to test the core and the API on machines without audio hardware.

pub mod device;
pub mod duplex;
pub mod null;

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

/// Counters a running stream updates from the audio thread. They only use
/// atomics, so reading them never blocks the audio.
#[derive(Debug, Default)]
pub struct StreamStats {
    blocks: AtomicU64,
    underruns: AtomicU64,
    overruns: AtomicU64,
}

impl StreamStats {
    /// Audio callbacks processed so far.
    pub fn blocks(&self) -> u64 {
        self.blocks.load(Ordering::Relaxed)
    }

    /// Times the output needed input that had not arrived yet. Each one is a
    /// short gap of silence.
    pub fn underruns(&self) -> u64 {
        self.underruns.load(Ordering::Relaxed)
    }

    /// Times the input arrived with no room left to store it. Each one drops
    /// some input samples.
    pub fn overruns(&self) -> u64 {
        self.overruns.load(Ordering::Relaxed)
    }

    pub(crate) fn add_block(&self) {
        self.blocks.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn add_underrun(&self) {
        self.underruns.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn add_overrun(&self) {
        self.overruns.fetch_add(1, Ordering::Relaxed);
    }
}

/// Why a backend could not start or keep running.
#[derive(Debug)]
pub enum BackendError {
    /// No device matched what was asked for.
    DeviceNotFound(String),
    /// The input and output devices cannot run at a common sample rate.
    SampleRateMismatch {
        /// Rate the output runs at.
        output: u32,
        /// What happened when the input was asked for that rate.
        detail: String,
    },
    /// The device uses a sample format Qutix does not handle yet.
    UnsupportedFormat(String),
    /// An error reported by the audio system.
    Audio(String),
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceNotFound(what) => write!(f, "no audio device matches '{what}'"),
            Self::SampleRateMismatch { output, detail } => write!(
                f,
                "the input cannot run at the output's sample rate ({output} Hz): {detail}"
            ),
            Self::UnsupportedFormat(format) => write!(f, "unsupported sample format: {format}"),
            Self::Audio(message) => write!(f, "audio system error: {message}"),
        }
    }
}

impl std::error::Error for BackendError {}

impl From<cpal::Error> for BackendError {
    fn from(error: cpal::Error) -> Self {
        Self::Audio(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_count_each_kind_separately() {
        let stats = StreamStats::default();
        stats.add_block();
        stats.add_block();
        stats.add_underrun();
        stats.add_overrun();
        stats.add_overrun();
        stats.add_overrun();
        assert_eq!(
            (stats.blocks(), stats.underruns(), stats.overruns()),
            (2, 1, 3)
        );
    }

    #[test]
    fn errors_explain_what_happened() {
        let cases = [
            (BackendError::DeviceNotFound("USB".into()), "USB"),
            (
                BackendError::SampleRateMismatch {
                    output: 48_000,
                    detail: "nope".into(),
                },
                "48000 Hz",
            ),
            (BackendError::UnsupportedFormat("u8".into()), "u8"),
            (BackendError::Audio("busy".into()), "busy"),
        ];
        for (error, expected) in cases {
            assert!(error.to_string().contains(expected), "{error}");
        }
    }
}
