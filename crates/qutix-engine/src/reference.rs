// SPDX-License-Identifier: GPL-3.0-or-later

//! Reference audio tests: compare rendered audio against a WAV file stored in
//! the repository.
//!
//! When a change to the sound is intended, regenerate the references by
//! running the tests with the `QUTIX_BLESS` environment variable set to `1`,
//! listen to the before and after, and commit the new files:
//!
//! ```text
//! QUTIX_BLESS=1 cargo test                      # Linux, macOS, Git Bash
//! $env:QUTIX_BLESS=1; cargo test                # PowerShell
//! ```

use crate::wav;
use std::fmt;
use std::path::{Path, PathBuf};

/// Largest difference allowed between a sample and its reference. It absorbs
/// tiny floating point differences between platforms and nothing audible.
pub const TOLERANCE: f32 = 1e-5;

/// Environment variable that regenerates references instead of comparing.
pub const BLESS_VAR: &str = "QUTIX_BLESS";

/// Why rendered audio does not match its reference.
#[derive(Debug)]
pub enum ReferenceError {
    /// The reference file does not exist yet.
    Missing(PathBuf),
    /// The reference file could not be read or written.
    Io(hound::Error),
    /// Channel count, length or sample rate differ.
    Shape {
        /// What differs, for humans.
        detail: String,
    },
    /// At least one sample differs by more than [`TOLERANCE`].
    Samples {
        /// Largest difference found.
        max_difference: f32,
        /// Channel of the largest difference.
        channel: usize,
        /// Sample of the largest difference.
        frame: usize,
    },
}

impl fmt::Display for ReferenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(path) => write!(
                f,
                "reference {} does not exist; run the tests with {BLESS_VAR}=1 to create it",
                path.display()
            ),
            Self::Io(error) => write!(f, "could not read or write the reference: {error}"),
            Self::Shape { detail } => write!(f, "output does not match the reference: {detail}"),
            Self::Samples {
                max_difference,
                channel,
                frame,
            } => write!(
                f,
                "output differs from the reference by {max_difference:e} \
                 (channel {channel}, sample {frame}; tolerance {TOLERANCE:e}). \
                 If the change is intended, run with {BLESS_VAR}=1 and listen to the result"
            ),
        }
    }
}

impl std::error::Error for ReferenceError {}

impl From<hound::Error> for ReferenceError {
    fn from(error: hound::Error) -> Self {
        Self::Io(error)
    }
}

fn blessing() -> bool {
    std::env::var(BLESS_VAR).is_ok_and(|v| v == "1")
}

/// Compares `channels` against `<dir>/<name>.wav`, or writes that file when
/// `QUTIX_BLESS=1`.
pub fn check(
    dir: &Path,
    name: &str,
    channels: &[Vec<f32>],
    sample_rate: u32,
) -> Result<(), ReferenceError> {
    let path = dir.join(format!("{name}.wav"));
    if blessing() {
        wav::write(&path, channels, sample_rate)?;
        return Ok(());
    }
    if !path.exists() {
        return Err(ReferenceError::Missing(path));
    }
    let reference = wav::read(&path)?;
    compare(
        &reference.channels,
        reference.sample_rate,
        channels,
        sample_rate,
    )
}

/// Compares two renders sample by sample.
pub fn compare(
    expected: &[Vec<f32>],
    expected_rate: u32,
    actual: &[Vec<f32>],
    actual_rate: u32,
) -> Result<(), ReferenceError> {
    if expected_rate != actual_rate {
        return Err(ReferenceError::Shape {
            detail: format!("sample rate {actual_rate}, expected {expected_rate}"),
        });
    }
    if expected.len() != actual.len() {
        return Err(ReferenceError::Shape {
            detail: format!("{} channels, expected {}", actual.len(), expected.len()),
        });
    }
    let mut worst = (0.0_f32, 0, 0);
    for (c, (exp, act)) in expected.iter().zip(actual).enumerate() {
        if exp.len() != act.len() {
            return Err(ReferenceError::Shape {
                detail: format!(
                    "{} samples in channel {c}, expected {}",
                    act.len(),
                    exp.len()
                ),
            });
        }
        for (i, (e, a)) in exp.iter().zip(act).enumerate() {
            let difference = if a.is_finite() {
                (e - a).abs()
            } else {
                f32::INFINITY
            };
            if difference > worst.0 {
                worst = (difference, c, i);
            }
        }
    }
    if worst.0 > TOLERANCE {
        return Err(ReferenceError::Samples {
            max_difference: worst.0,
            channel: worst.1,
            frame: worst.2,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiny_differences_pass_and_audible_ones_fail() {
        let reference = vec![vec![0.5, -0.5, 0.25]];
        let close = vec![vec![0.5 + 1e-7, -0.5, 0.25]];
        let far = vec![vec![0.5, -0.4, 0.25]];
        assert!(compare(&reference, 48_000, &close, 48_000).is_ok());
        match compare(&reference, 48_000, &far, 48_000) {
            Err(ReferenceError::Samples { frame, .. }) => assert_eq!(frame, 1),
            other => panic!("expected a sample mismatch, got {other:?}"),
        }
    }

    #[test]
    fn shape_mismatches_and_nan_fail() {
        let reference = vec![vec![0.0; 4]];
        assert!(compare(&reference, 48_000, &[vec![0.0; 3]], 48_000).is_err());
        assert!(compare(&reference, 48_000, &[vec![0.0; 4]], 44_100).is_err());
        assert!(compare(&reference, 48_000, &[vec![f32::NAN; 4]], 48_000).is_err());
    }

    #[test]
    fn missing_reference_explains_how_to_create_it() {
        if blessing() {
            return;
        }
        let error = check(Path::new("/nonexistent"), "nothing", &[vec![0.0]], 48_000).unwrap_err();
        assert!(error.to_string().contains(BLESS_VAR));
    }
}
