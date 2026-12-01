//! Validation of codici fiscali: every failure, in a fixed order.

use std::fmt;
use std::sync::Arc;

use jiff::civil::Date;

use crate::codice_fiscale::CodiceFiscale;
use crate::parser::Parser;
use crate::repository::BirthPlaceRepository;

/// One reason a codice fiscale is not valid. The string names
/// ([`as_str`](Self::as_str)) are stable (ADR-0015).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ValidationError {
    /// Not a structurally valid codice fiscale.
    InvalidFormat,
    /// The check character does not match.
    InvalidChecksum,
    /// No plausible birth date: not a calendar date, or beyond the reference
    /// date or the maximum age.
    InvalidDate,
    /// The birthplace code has never existed.
    UnknownBirthPlace,
    /// Every era of the birthplace code ended before the birth date.
    BirthPlaceNotAttributable,
}

impl ValidationError {
    /// The stable name: `invalid_format`, `invalid_checksum`, `invalid_date`,
    /// `unknown_birth_place` or `birth_place_not_attributable`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidFormat => "invalid_format",
            Self::InvalidChecksum => "invalid_checksum",
            Self::InvalidDate => "invalid_date",
            Self::UnknownBirthPlace => "unknown_birth_place",
            Self::BirthPlaceNotAttributable => "birth_place_not_attributable",
        }
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The outcome of a validation: every failure found, in PHP's order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ValidationResult {
    errors: Vec<ValidationError>,
}

impl ValidationResult {
    /// A result with no failure.
    pub fn ok() -> Self {
        Self::default()
    }

    /// A result with exactly one failure.
    pub fn with_error(error: ValidationError) -> Self {
        Self {
            errors: vec![error],
        }
    }

    /// Whether there is no failure.
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }

    /// Every failure, in order.
    pub fn errors(&self) -> &[ValidationError] {
        &self.errors
    }
}

/// Validates codici fiscale strings against a birthplace repository.
///
/// [`validate`](Self::validate) reports every failure: a malformed string
/// yields `invalid_format` alone; otherwise `invalid_checksum`,
/// `invalid_date`, then `unknown_birth_place` or
/// `birth_place_not_attributable` (never with `invalid_date`: no date,
/// nothing to attribute).
#[derive(Debug, Clone)]
pub struct Validator {
    parser: Parser,
}

impl Validator {
    /// A validator using a default [`Parser`] as of `reference_date`.
    pub fn new(repository: Arc<dyn BirthPlaceRepository>, reference_date: Date) -> Self {
        Self::with_parser(Parser::new(repository, reference_date))
    }

    /// A validator sharing `parser`, and so its repository and resolver.
    pub fn with_parser(parser: Parser) -> Self {
        Self { parser }
    }

    /// The parser (and so the repository and resolver) in use.
    pub fn parser(&self) -> &Parser {
        &self.parser
    }

    /// Structure only.
    pub fn validate_format(&self, value: &str) -> ValidationResult {
        match value.parse::<CodiceFiscale>() {
            Ok(_) => ValidationResult::ok(),
            Err(_) => ValidationResult::with_error(ValidationError::InvalidFormat),
        }
    }

    /// The check character only.
    pub fn validate_checksum(&self, cf: &CodiceFiscale) -> ValidationResult {
        if cf.has_valid_check_character() {
            ValidationResult::ok()
        } else {
            ValidationResult::with_error(ValidationError::InvalidChecksum)
        }
    }

    /// The birth date and birthplace.
    pub fn validate_semantics(&self, cf: &CodiceFiscale) -> ValidationResult {
        let parsed = self.parser.parse(cf);
        let birth_date = parsed.birth_date();
        let mut errors = Vec::new();

        if birth_date.is_none() {
            errors.push(ValidationError::InvalidDate);
        }
        let repository = self.parser.repository();
        if repository.eras(parsed.birth_place_code()).is_empty() {
            errors.push(ValidationError::UnknownBirthPlace);
        } else if birth_date
            .is_some_and(|date| !repository.is_attributable(parsed.birth_place_code(), date))
        {
            errors.push(ValidationError::BirthPlaceNotAttributable);
        }
        ValidationResult { errors }
    }

    /// Every failure of `value`. A malformed string is never passed to the
    /// other checks; once the format passes, the checksum and the semantics
    /// both contribute.
    pub fn validate(&self, value: &str) -> ValidationResult {
        let Ok(cf) = value.parse::<CodiceFiscale>() else {
            return ValidationResult::with_error(ValidationError::InvalidFormat);
        };
        let mut errors = self.validate_checksum(&cf).errors;
        errors.extend(self.validate_semantics(&cf).errors);
        ValidationResult { errors }
    }
}
