//! Birthplace value types: [`BirthPlaceCode`], [`CountryCode`] and the
//! time-bounded [`BirthPlace`] record.

use std::error::Error;
use std::fmt;
use std::str::FromStr;

use jiff::civil::Date;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Characters PHP's `trim()` strips by default; the PHP package normalizes
/// codes with `strtoupper(trim(..))`.
const TRIMMED: [char; 6] = [' ', '\t', '\n', '\r', '\0', '\x0B'];

fn normalize(input: &str) -> String {
    input.trim_matches(TRIMMED).to_ascii_uppercase()
}

/// Why a string is not a [`BirthPlaceCode`] or a [`CountryCode`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseCodeError {
    /// Not a letter followed by three digits.
    InvalidBirthPlaceCode {
        /// The normalized input.
        input: String,
    },
    /// Not three letters.
    InvalidCountryCode {
        /// The normalized input.
        input: String,
    },
}

impl fmt::Display for ParseCodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBirthPlaceCode { input } => write!(
                f,
                "{input:?} is not a birthplace code (a letter and three digits)"
            ),
            Self::InvalidCountryCode { input } => write!(
                f,
                "{input:?} is not a country code (three letters, ISO alpha-3)"
            ),
        }
    }
}

impl Error for ParseCodeError {}

/// The 4-character cadastral code embedded in a codice fiscale's positions
/// 12-15 (e.g. `H501` for Roma). Distinct from, and never equal to, an ISTAT
/// code.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BirthPlaceCode(String);

impl BirthPlaceCode {
    /// The normalized (upper-case) code.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether this is the code of a country or territory (`Z`-prefixed).
    pub fn is_foreign(&self) -> bool {
        self.0.starts_with('Z')
    }
}

impl FromStr for BirthPlaceCode {
    type Err = ParseCodeError;

    /// Trims and upper-cases the input, then requires a letter and three
    /// digits.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let code = normalize(s);
        match code.as_bytes() {
            [first, rest @ ..]
                if first.is_ascii_uppercase() && is_three(rest, u8::is_ascii_digit) =>
            {
                Ok(Self(code))
            }
            _ => Err(ParseCodeError::InvalidBirthPlaceCode { input: code }),
        }
    }
}

fn is_three(bytes: &[u8], class: fn(&u8) -> bool) -> bool {
    bytes.len() == 3 && bytes.iter().all(class)
}

impl fmt::Display for BirthPlaceCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An ISO alpha-3 country code: a country's own current code, the former code
/// of a ceased state (`SUN`, `PCZ`), or, for a territory with no code of its
/// own, the code of the state it belongs to today (ADR-0005). It is never
/// empty.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CountryCode(String);

impl CountryCode {
    /// The normalized (upper-case) code.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for CountryCode {
    type Err = ParseCodeError;

    /// Trims and upper-cases the input, then requires three letters.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let code = normalize(s);
        if is_three(code.as_bytes(), u8::is_ascii_uppercase) {
            Ok(Self(code))
        } else {
            Err(ParseCodeError::InvalidCountryCode { input: code })
        }
    }
}

impl fmt::Display for CountryCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A single time-bounded record describing a [`BirthPlaceCode`] during one
/// era: the `[valid_from, valid_to)` window in which that name (and province)
/// held. `valid_to` is exclusive; `None` means the era is open-ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BirthPlace {
    /// An Italian comune.
    Domestic {
        /// The cadastral code.
        code: BirthPlaceCode,
        /// The comune's name in this era.
        name: String,
        /// The province's abbreviation in this era.
        province: String,
        /// The ISTAT code; `None` for a retired code no source carries.
        istat_code: Option<String>,
        /// First day of the era.
        valid_from: Date,
        /// First day after the era, or `None` if it is still open.
        valid_to: Option<Date>,
    },
    /// A country or territory.
    Foreign {
        /// The `Z`-prefixed cadastral code.
        code: BirthPlaceCode,
        /// The country's name.
        name: String,
        /// The most relevant ISO alpha-3 code (ADR-0005); never empty.
        country: CountryCode,
        /// First day of the era.
        valid_from: Date,
        /// First day after the era, or `None` if it is still open.
        valid_to: Option<Date>,
    },
}

impl BirthPlace {
    /// The record's [`BirthPlaceCode`].
    pub fn code(&self) -> &BirthPlaceCode {
        match self {
            Self::Domestic { code, .. } | Self::Foreign { code, .. } => code,
        }
    }

    /// The record's name.
    pub fn name(&self) -> &str {
        match self {
            Self::Domestic { name, .. } | Self::Foreign { name, .. } => name,
        }
    }

    /// First day of the era.
    pub fn valid_from(&self) -> Date {
        match self {
            Self::Domestic { valid_from, .. } | Self::Foreign { valid_from, .. } => *valid_from,
        }
    }

    /// First day after the era; `None` if the era is open-ended.
    pub fn valid_to(&self) -> Option<Date> {
        match self {
            Self::Domestic { valid_to, .. } | Self::Foreign { valid_to, .. } => *valid_to,
        }
    }

    /// The province, for a domestic birthplace.
    pub fn province(&self) -> Option<&str> {
        match self {
            Self::Domestic { province, .. } => Some(province),
            Self::Foreign { .. } => None,
        }
    }

    /// The ISTAT code, for a domestic birthplace that has one.
    pub fn istat_code(&self) -> Option<&str> {
        match self {
            Self::Domestic { istat_code, .. } => istat_code.as_deref(),
            Self::Foreign { .. } => None,
        }
    }

    /// The country code, for a foreign birthplace.
    pub fn country(&self) -> Option<&CountryCode> {
        match self {
            Self::Domestic { .. } => None,
            Self::Foreign { country, .. } => Some(country),
        }
    }

    /// Whether this is a domestic birthplace.
    pub fn is_domestic(&self) -> bool {
        matches!(self, Self::Domestic { .. })
    }

    /// Whether `date` falls in `[valid_from, valid_to)`.
    pub fn was_valid_on(&self, date: Date) -> bool {
        date >= self.valid_from() && self.valid_to().is_none_or(|to| date < to)
    }
}

// The dataset file stores codes as plain strings. These impls are the only
// serde surface of the public types; a broader optional `serde` feature is
// tracked separately (#7).
macro_rules! serde_as_string {
    ($t:ty) => {
        impl Serialize for $t {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(&self.0)
            }
        }
        impl<'de> Deserialize<'de> for $t {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = String::deserialize(d)?;
                text.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}
serde_as_string!(BirthPlaceCode);
serde_as_string!(CountryCode);
