// SPDX-License-Identifier: GPL-3.0-or-later

//! Parameter addresses.
//!
//! Every parameter a module exposes has a stable address made of segments
//! separated by `/`. The first segment is the module; the last one, the
//! parameter. Examples: `fx/guitar/delay/mix`, `deck/1/play`,
//! `studio/transport/tempo`.
//!
//! Rules:
//! - At least two segments (module and parameter).
//! - No empty segment.
//! - Only lowercase ASCII letters, digits, `_` and `-`.
//!
//! The rules are strict on purpose: addresses appear in hand-written mappings,
//! and a typo should fail when the mapping loads, not during a live set.

use std::fmt;
use std::str::FromStr;

/// A validated parameter address.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ParamAddress(String);

/// Why a piece of text is not a valid address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddressError {
    /// The text is empty.
    Empty,
    /// There is a single segment; the module or the parameter is missing.
    TooFewSegments,
    /// A segment is empty, as in `fx//mix`.
    EmptySegment {
        /// Position of the empty segment, starting at 0.
        position: usize,
    },
    /// A segment contains a character that is not allowed.
    InvalidChar {
        /// Segment that contains the character.
        segment: String,
        /// The offending character.
        ch: char,
    },
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "the address is empty"),
            Self::TooFewSegments => {
                write!(f, "the address needs at least a module and a parameter")
            }
            Self::EmptySegment { position } => write!(f, "segment {position} is empty"),
            Self::InvalidChar { segment, ch } => write!(
                f,
                "character '{ch}' is not allowed in segment '{segment}' \
                 (only a-z, 0-9, '_' and '-')"
            ),
        }
    }
}

impl std::error::Error for AddressError {}

fn is_valid_char(ch: char) -> bool {
    ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-'
}

impl ParamAddress {
    /// Validates a piece of text and turns it into an address.
    pub fn parse(text: &str) -> Result<Self, AddressError> {
        if text.is_empty() {
            return Err(AddressError::Empty);
        }
        let mut count = 0;
        for (position, segment) in text.split('/').enumerate() {
            if segment.is_empty() {
                return Err(AddressError::EmptySegment { position });
            }
            if let Some(ch) = segment.chars().find(|&c| !is_valid_char(c)) {
                return Err(AddressError::InvalidChar {
                    segment: segment.to_owned(),
                    ch,
                });
            }
            count += 1;
        }
        if count < 2 {
            return Err(AddressError::TooFewSegments);
        }
        Ok(Self(text.to_owned()))
    }

    /// The address as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The address segments, in order.
    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }

    /// The module that owns the parameter (first segment).
    pub fn module(&self) -> &str {
        self.segments().next().unwrap_or_default()
    }

    /// The parameter name (last segment).
    pub fn param(&self) -> &str {
        self.segments().last().unwrap_or_default()
    }

    /// Whether this address lies under the given prefix, comparing whole
    /// segments: `fx/guitar/delay/mix` is under `fx/guitar` but not under
    /// `fx/guit`.
    pub fn is_within(&self, prefix: &str) -> bool {
        let prefix = prefix.trim_end_matches('/');
        self.0 == prefix || (self.0.starts_with(prefix) && self.0[prefix.len()..].starts_with('/'))
    }
}

impl FromStr for ParamAddress {
    type Err = AddressError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl fmt::Display for ParamAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_examples_from_the_docs() {
        for text in [
            "fx/guitar/delay/mix",
            "deck/1/play",
            "studio/transport/tempo",
        ] {
            assert!(ParamAddress::parse(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn exposes_module_and_param() {
        let address = ParamAddress::parse("fx/guitar/delay/mix").unwrap();
        assert_eq!(address.module(), "fx");
        assert_eq!(address.param(), "mix");
        assert_eq!(address.segments().count(), 4);
    }

    #[test]
    fn rejects_invalid_addresses() {
        assert_eq!(ParamAddress::parse(""), Err(AddressError::Empty));
        assert_eq!(ParamAddress::parse("fx"), Err(AddressError::TooFewSegments));
        assert_eq!(
            ParamAddress::parse("fx//mix"),
            Err(AddressError::EmptySegment { position: 1 })
        );
        assert!(matches!(
            ParamAddress::parse("fx/Delay/mix"),
            Err(AddressError::InvalidChar { ch: 'D', .. })
        ));
        assert!(matches!(
            ParamAddress::parse("fx/delay mix"),
            Err(AddressError::InvalidChar { ch: ' ', .. })
        ));
    }

    #[test]
    fn prefix_matching_respects_segments() {
        let address = ParamAddress::parse("fx/guitar/delay/mix").unwrap();
        assert!(address.is_within("fx"));
        assert!(address.is_within("fx/guitar/"));
        assert!(address.is_within("fx/guitar/delay/mix"));
        assert!(!address.is_within("fx/guit"));
        assert!(!address.is_within("deck"));
    }
}
