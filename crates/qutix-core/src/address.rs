// SPDX-License-Identifier: GPL-3.0-or-later

//! Direcciones de parámetros.
//!
//! Cada parámetro que expone un módulo tiene una dirección estable formada por
//! segmentos separados por `/`. El primer segmento es el módulo; el último, el
//! parámetro. Ejemplos: `fx/guitarra/delay/mix`, `deck/1/play`,
//! `studio/transport/tempo`.
//!
//! Reglas:
//! - Al menos dos segmentos (módulo y parámetro).
//! - Ningún segmento vacío.
//! - Solo letras minúsculas ASCII, dígitos, `_` y `-`.
//!
//! Las reglas son estrictas a propósito: las direcciones aparecen en mappings
//! escritos a mano y conviene que un error de tipeo falle al cargar, no en vivo.

use std::fmt;
use std::str::FromStr;

/// Dirección validada de un parámetro.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ParamAddress(String);

/// Motivo por el que un texto no es una dirección válida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddressError {
    /// El texto está vacío.
    Empty,
    /// Hay un solo segmento; falta el módulo o el parámetro.
    TooFewSegments,
    /// Hay un segmento vacío, por ejemplo en `fx//mix`.
    EmptySegment {
        /// Posición del segmento vacío, empezando en 0.
        position: usize,
    },
    /// Un segmento tiene un carácter no permitido.
    InvalidChar {
        /// Segmento donde está el carácter.
        segment: String,
        /// El carácter no permitido.
        ch: char,
    },
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "la dirección está vacía"),
            Self::TooFewSegments => {
                write!(f, "la dirección necesita al menos módulo y parámetro")
            }
            Self::EmptySegment { position } => {
                write!(f, "el segmento {position} está vacío")
            }
            Self::InvalidChar { segment, ch } => write!(
                f,
                "carácter '{ch}' no permitido en el segmento '{segment}' \
                 (solo a-z, 0-9, '_' y '-')"
            ),
        }
    }
}

impl std::error::Error for AddressError {}

fn is_valid_char(ch: char) -> bool {
    ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-'
}

impl ParamAddress {
    /// Valida un texto y lo convierte en dirección.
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

    /// La dirección como texto.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Los segmentos de la dirección, en orden.
    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }

    /// El módulo dueño del parámetro (primer segmento).
    pub fn module(&self) -> &str {
        self.segments().next().unwrap_or_default()
    }

    /// El nombre del parámetro (último segmento).
    pub fn param(&self) -> &str {
        self.segments().last().unwrap_or_default()
    }

    /// Indica si esta dirección está dentro del prefijo dado, comparando
    /// segmentos completos: `fx/guitarra/delay/mix` está dentro de
    /// `fx/guitarra`, pero no dentro de `fx/guit`.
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
            "fx/guitarra/delay/mix",
            "deck/1/play",
            "studio/transport/tempo",
        ] {
            assert!(ParamAddress::parse(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn exposes_module_and_param() {
        let address = ParamAddress::parse("fx/guitarra/delay/mix").unwrap();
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
        let address = ParamAddress::parse("fx/guitarra/delay/mix").unwrap();
        assert!(address.is_within("fx"));
        assert!(address.is_within("fx/guitarra/"));
        assert!(address.is_within("fx/guitarra/delay/mix"));
        assert!(!address.is_within("fx/guit"));
        assert!(!address.is_within("deck"));
    }
}
