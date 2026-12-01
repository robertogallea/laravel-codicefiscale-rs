//! The codice fiscale check character.

use std::error::Error;
use std::fmt;

const ODD: [u8; 36] = [
    // 0-9
    1, 0, 5, 7, 9, 13, 15, 17, 19, 21, // A-Z
    1, 0, 5, 7, 9, 13, 15, 17, 19, 21, 2, 4, 18, 20, 11, 3, 6, 8, 12, 14, 16, 10, 22, 25, 24, 23,
];

fn value(byte: u8, position: usize) -> Option<u32> {
    let index = match byte {
        b'0'..=b'9' => usize::from(byte - b'0'),
        b'A'..=b'Z' => 10 + usize::from(byte - b'A'),
        _ => return None,
    };
    // Positions are 1-based in the specification: odd ones use the table.
    Some(if position % 2 == 0 {
        // Even positions: digits and letters map to 0-9 and 0-25.
        if index < 10 {
            index as u32
        } else {
            (index - 10) as u32
        }
    } else {
        u32::from(ODD[index])
    })
}

/// Why a check character could not be computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CheckCharacterError {
    /// The prefix is not exactly 15 bytes long.
    WrongLength {
        /// Number of bytes found.
        found: usize,
    },
    /// The byte at `position` (0-indexed) is not an upper-case ASCII letter
    /// or digit.
    InvalidCharacter {
        /// 0-indexed position of the offending byte.
        position: usize,
    },
}

impl fmt::Display for CheckCharacterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongLength { found } => {
                write!(f, "expected 15 characters, found {found} bytes")
            }
            Self::InvalidCharacter { position } => {
                write!(f, "character at position {position} is not A-Z or 0-9")
            }
        }
    }
}

impl Error for CheckCharacterError {}

/// Computes the check character of the first 15 characters of a code.
///
/// The prefix must be upper-case ASCII letters and digits; it need not be
/// structurally valid otherwise.
pub fn calculate(first15: &str) -> Result<char, CheckCharacterError> {
    let bytes = first15.as_bytes();
    if bytes.len() != 15 {
        return Err(CheckCharacterError::WrongLength { found: bytes.len() });
    }
    let mut sum = 0;
    for (index, &byte) in bytes.iter().enumerate() {
        sum += value(byte, index + 1)
            .ok_or(CheckCharacterError::InvalidCharacter { position: index })?;
    }
    Ok(char::from(b'A' + (sum % 26) as u8))
}

/// Whether the 16th character of `code` is the check character of its first
/// 15. Anything that is not a 16-byte upper-case alphanumeric string is
/// reported as `false`.
pub fn verify(code: &str) -> bool {
    code.len() == 16
        && code.is_char_boundary(15)
        && calculate(&code[..15]).is_ok_and(|check| code[15..].starts_with(check))
}
