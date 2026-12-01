use std::error::Error;
use std::fmt;
use std::str::FromStr;

use crate::checksum;

/// Length of every codice fiscale.
pub(crate) const LENGTH: usize = 16;

/// Characters PHP's `trim()` strips by default. Notably this excludes form
/// feed and the non-breaking space, and includes NUL and vertical tab.
const TRIMMED: [char; 6] = [' ', '\t', '\n', '\r', '\0', '\x0B'];

/// A structurally valid codice fiscale in its normalized (upper-case) form.
///
/// Parsing checks the shape only: it does not verify the check character and
/// needs no birthplace data. A value may be an omocodia variant; see
/// [`CodiceFiscale::canonical`].
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CodiceFiscale(String);

/// Why a string is not a structurally valid codice fiscale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseCodiceFiscaleError {
    /// After trimming, the input is not exactly 16 bytes long.
    WrongLength {
        /// Number of bytes found.
        found: usize,
    },
    /// The byte at `position` (0-indexed) is not allowed there.
    InvalidCharacter {
        /// 0-indexed position within the trimmed, upper-cased input.
        position: usize,
    },
}

impl fmt::Display for ParseCodiceFiscaleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongLength { found } => write!(
                f,
                "a codice fiscale has {LENGTH} characters, found {found} bytes"
            ),
            Self::InvalidCharacter { position } => write!(
                f,
                "invalid character at position {position} of the codice fiscale"
            ),
        }
    }
}

impl Error for ParseCodiceFiscaleError {}

/// Kinds of character a position may hold.
#[derive(Clone, Copy)]
enum Slot {
    Letter,
    /// A digit, or one of the omocodia letters `LMNPQRSTUV`.
    DigitOrOmocodia,
    Month,
}

/// The shape of a codice fiscale: 6 letters, 2 year digits, a month letter,
/// 2 day digits, a letter, 3 digits, a check letter.
const SHAPE: [Slot; LENGTH] = {
    use Slot::{DigitOrOmocodia as D, Letter as L, Month as M};
    [L, L, L, L, L, L, D, D, M, D, D, L, D, D, D, L]
};

impl Slot {
    fn accepts(self, byte: u8) -> bool {
        match self {
            Slot::Letter => byte.is_ascii_uppercase(),
            Slot::DigitOrOmocodia => byte.is_ascii_digit() || b"LMNPQRSTUV".contains(&byte),
            // January to December, in order.
            Slot::Month => b"ABCDEHLMPRST".contains(&byte),
        }
    }
}

impl FromStr for CodiceFiscale {
    type Err = ParseCodiceFiscaleError;

    /// Trims PHP-style surrounding whitespace, upper-cases ASCII letters
    /// only, and checks the structure.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let normalized = s.trim_matches(&TRIMMED[..]).to_ascii_uppercase();
        let bytes = normalized.as_bytes();
        if bytes.len() != LENGTH {
            return Err(ParseCodiceFiscaleError::WrongLength { found: bytes.len() });
        }
        for (position, (&byte, slot)) in bytes.iter().zip(SHAPE).enumerate() {
            if !slot.accepts(byte) {
                return Err(ParseCodiceFiscaleError::InvalidCharacter { position });
            }
        }
        Ok(Self(normalized))
    }
}

impl TryFrom<&str> for CodiceFiscale {
    type Error = ParseCodiceFiscaleError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl CodiceFiscale {
    /// The normalized 16-character value.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The check character stored in this code (its last character).
    pub fn check_character(&self) -> char {
        char::from(self.0.as_bytes()[LENGTH - 1])
    }

    /// Whether the stored check character matches the first 15 characters.
    pub fn has_valid_check_character(&self) -> bool {
        checksum::verify(&self.0)
    }

    /// Builds a value from 15 already-validated characters by appending the
    /// computed check character.
    pub(crate) fn from_prefix(first15: &[u8]) -> Self {
        let prefix = std::str::from_utf8(first15).expect("prefix is ASCII");
        let check = checksum::calculate(prefix).expect("prefix has the codice fiscale shape");
        let mut value = String::with_capacity(LENGTH);
        value.push_str(prefix);
        value.push(check);
        Self(value)
    }
}

impl fmt::Display for CodiceFiscale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for CodiceFiscale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("CodiceFiscale").field(&self.0).finish()
    }
}

impl AsRef<str> for CodiceFiscale {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
