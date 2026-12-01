//! Generating the codice fiscale of a person.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use jiff::civil::Date;

use crate::birthplace::{BirthPlaceCode, ParseCodeError};
use crate::checksum;
use crate::codice_fiscale::CodiceFiscale;
use crate::gender::Gender;
use crate::name::{ItalianNameNormalizer, NameEncoder, NameNormalizer};

/// Month letters, January to December.
const MONTH_LETTERS: &[u8; 12] = b"ABCDEHLMPRST";

/// A whole person: everything needed to generate a codice fiscale, and to
/// match one completely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    first_name: String,
    last_name: String,
    birth_date: Date,
    birth_place: BirthPlaceCode,
    gender: Gender,
}

impl Person {
    /// A person. Names are kept as typed; the [`NameNormalizer`] of the
    /// service using them cleans them up.
    pub fn new(
        first_name: impl Into<String>,
        last_name: impl Into<String>,
        birth_date: Date,
        birth_place: BirthPlaceCode,
        gender: Gender,
    ) -> Self {
        Self {
            first_name: first_name.into(),
            last_name: last_name.into(),
            birth_date,
            birth_place,
            gender,
        }
    }

    /// The first name as given.
    pub fn first_name(&self) -> &str {
        &self.first_name
    }

    /// The last name as given.
    pub fn last_name(&self) -> &str {
        &self.last_name
    }

    /// The date of birth.
    pub fn birth_date(&self) -> Date {
        self.birth_date
    }

    /// The birthplace code.
    pub fn birth_place(&self) -> &BirthPlaceCode {
        &self.birth_place
    }

    /// The gender.
    pub fn gender(&self) -> Gender {
        self.gender
    }
}

/// Why no codice fiscale could be generated.
///
/// PHP's generator throws only for an invalid birthplace code; a name with no
/// letters encodes as `XXX` rather than failing, and so does it here.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GenerationError {
    /// The birthplace is not a letter followed by three digits.
    InvalidBirthPlaceCode(ParseCodeError),
    /// The birth year is before year 0: it has no two-digit encoding.
    BirthYearOutOfRange {
        /// The offending year.
        year: i16,
    },
}

impl fmt::Display for GenerationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBirthPlaceCode(e) => write!(f, "invalid birthplace code: {e}"),
            Self::BirthYearOutOfRange { year } => {
                write!(f, "birth year {year} cannot be encoded")
            }
        }
    }
}

impl Error for GenerationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidBirthPlaceCode(e) => Some(e),
            Self::BirthYearOutOfRange { .. } => None,
        }
    }
}

impl From<ParseCodeError> for GenerationError {
    fn from(error: ParseCodeError) -> Self {
        Self::InvalidBirthPlaceCode(error)
    }
}

/// Generates codici fiscali. It needs no birthplace data: the code is encoded
/// as given, so no repository is involved.
#[derive(Clone)]
pub struct Generator {
    normalizer: Arc<dyn NameNormalizer>,
}

impl fmt::Debug for Generator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Generator").finish_non_exhaustive()
    }
}

impl Default for Generator {
    fn default() -> Self {
        Self::new()
    }
}

impl Generator {
    /// A generator using the [`ItalianNameNormalizer`].
    pub fn new() -> Self {
        Self::with_normalizer(ItalianNameNormalizer)
    }

    /// A generator using a custom [`NameNormalizer`].
    pub fn with_normalizer(normalizer: impl NameNormalizer + 'static) -> Self {
        Self {
            normalizer: Arc::new(normalizer),
        }
    }

    /// The codice fiscale of `person`, in its canonical form.
    pub fn generate(&self, person: &Person) -> Result<CodiceFiscale, GenerationError> {
        let year = person.birth_date.year();
        if year < 0 {
            return Err(GenerationError::BirthYearOutOfRange { year });
        }
        let day = person.birth_date.day() as u8
            + if person.gender == Gender::Female {
                40
            } else {
                0
            };
        let month = MONTH_LETTERS[person.birth_date.month() as usize - 1] as char;

        let encoder = NameEncoder;
        let prefix = format!(
            "{}{}{:02}{month}{day:02}{}",
            encoder.surname_code(&self.normalizer.normalize(&person.last_name)),
            encoder.name_code(&self.normalizer.normalize(&person.first_name)),
            year % 100,
            person.birth_place,
        );
        let check = checksum::calculate(&prefix).expect("the prefix is well formed");
        Ok(format!("{prefix}{check}")
            .parse()
            .expect("a generated code is structurally valid"))
    }

    /// Like [`generate`](Self::generate), from loose parts: the birthplace is
    /// a string, trimmed and upper-cased as PHP does, and must be a letter and
    /// three digits.
    pub fn generate_from_parts(
        &self,
        first_name: &str,
        last_name: &str,
        birth_date: Date,
        gender: Gender,
        birth_place: &str,
    ) -> Result<CodiceFiscale, GenerationError> {
        let birth_place: BirthPlaceCode = birth_place.parse()?;
        self.generate(&Person::new(
            first_name,
            last_name,
            birth_date,
            birth_place,
            gender,
        ))
    }
}
