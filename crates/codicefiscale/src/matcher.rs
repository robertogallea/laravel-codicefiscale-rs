//! Matching a [`CodiceFiscale`] against a partial person.

use std::fmt;
use std::sync::Arc;

use jiff::civil::Date;

use crate::birthplace::BirthPlaceCode;
use crate::codice_fiscale::CodiceFiscale;
use crate::gender::Gender;
use crate::generator::Person;
use crate::name::{ItalianNameNormalizer, NameEncoder, NameNormalizer};
use crate::parser::Parser;
use crate::repository::BirthPlaceRepository;

/// A field of a person that a codice fiscale encodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PersonField {
    /// The last name (the surname code).
    LastName,
    /// The first name (the name code).
    FirstName,
    /// The date of birth, against the resolved birth date.
    BirthDate,
    /// The birthplace code.
    BirthPlace,
    /// The gender.
    Gender,
}

impl PersonField {
    /// Every field, in the order a [`MatchResult`] lists them (PHP's order:
    /// last name first).
    pub const ALL: [PersonField; 5] = [
        Self::LastName,
        Self::FirstName,
        Self::BirthDate,
        Self::BirthPlace,
        Self::Gender,
    ];

    /// The stable name: `last_name`, `first_name`, `birth_date`,
    /// `birth_place` or `gender`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LastName => "last_name",
            Self::FirstName => "first_name",
            Self::BirthDate => "birth_date",
            Self::BirthPlace => "birth_place",
            Self::Gender => "gender",
        }
    }
}

impl fmt::Display for PersonField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A person some of whose fields are known. An absent field is not compared.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartialPerson {
    first_name: Option<String>,
    last_name: Option<String>,
    birth_date: Option<Date>,
    birth_place: Option<BirthPlaceCode>,
    gender: Option<Gender>,
}

impl PartialPerson {
    /// A person with no field set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the first name.
    #[must_use]
    pub fn first_name(mut self, first_name: impl Into<String>) -> Self {
        self.first_name = Some(first_name.into());
        self
    }

    /// Sets the last name.
    #[must_use]
    pub fn last_name(mut self, last_name: impl Into<String>) -> Self {
        self.last_name = Some(last_name.into());
        self
    }

    /// Sets the date of birth.
    #[must_use]
    pub fn birth_date(mut self, birth_date: Date) -> Self {
        self.birth_date = Some(birth_date);
        self
    }

    /// Sets the birthplace code.
    #[must_use]
    pub fn birth_place(mut self, birth_place: BirthPlaceCode) -> Self {
        self.birth_place = Some(birth_place);
        self
    }

    /// Sets the gender.
    #[must_use]
    pub fn gender(mut self, gender: Gender) -> Self {
        self.gender = Some(gender);
        self
    }

    /// The first name, if set.
    pub fn get_first_name(&self) -> Option<&str> {
        self.first_name.as_deref()
    }

    /// The last name, if set.
    pub fn get_last_name(&self) -> Option<&str> {
        self.last_name.as_deref()
    }

    /// The date of birth, if set.
    pub fn get_birth_date(&self) -> Option<Date> {
        self.birth_date
    }

    /// The birthplace code, if set.
    pub fn get_birth_place(&self) -> Option<&BirthPlaceCode> {
        self.birth_place.as_ref()
    }

    /// The gender, if set.
    pub fn get_gender(&self) -> Option<Gender> {
        self.gender
    }
}

impl From<Person> for PartialPerson {
    fn from(person: Person) -> Self {
        Self::from(&person)
    }
}

impl From<&Person> for PartialPerson {
    fn from(person: &Person) -> Self {
        Self {
            first_name: Some(person.first_name().to_owned()),
            last_name: Some(person.last_name().to_owned()),
            birth_date: Some(person.birth_date()),
            birth_place: Some(person.birth_place().clone()),
            gender: Some(person.gender()),
        }
    }
}

/// Which fields matched, mismatched or were skipped (absent), each in
/// [`PersonField::ALL`] order. A caller needing one message per mismatching
/// field iterates [`mismatched`](Self::mismatched).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MatchResult {
    matched: Vec<PersonField>,
    mismatched: Vec<PersonField>,
    skipped: Vec<PersonField>,
}

impl MatchResult {
    /// True when nothing checked failed: a fully verified match when
    /// [`skipped`](Self::skipped) is empty too, a partial match otherwise.
    pub fn matches(&self) -> bool {
        self.mismatched.is_empty()
    }

    /// The fields that were compared and agree.
    pub fn matched(&self) -> &[PersonField] {
        &self.matched
    }

    /// The fields that were compared and differ.
    pub fn mismatched(&self) -> &[PersonField] {
        &self.mismatched
    }

    /// The fields that were not compared because the person lacks them.
    pub fn skipped(&self) -> &[PersonField] {
        &self.skipped
    }
}

/// Compares a codice fiscale with a [`PartialPerson`].
///
/// It decodes through a [`Parser`], so it shares that parser's repository
/// and reference date; clones share the repository, not copy it.
#[derive(Clone)]
pub struct Matcher {
    parser: Parser,
    normalizer: Arc<dyn NameNormalizer>,
}

impl fmt::Debug for Matcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Matcher").finish_non_exhaustive()
    }
}

impl Matcher {
    /// A matcher with a default [`Parser`] as of `reference_date`.
    pub fn new(repository: Arc<dyn BirthPlaceRepository>, reference_date: Date) -> Self {
        Self::with_parser(Parser::new(repository, reference_date))
    }

    /// A matcher sharing `parser`, and so its repository and resolver.
    pub fn with_parser(parser: Parser) -> Self {
        Self {
            parser,
            normalizer: Arc::new(ItalianNameNormalizer),
        }
    }

    /// Replaces the name normalizer.
    #[must_use]
    pub fn with_name_normalizer(mut self, normalizer: impl NameNormalizer + 'static) -> Self {
        self.normalizer = Arc::new(normalizer);
        self
    }

    /// The parser (and so the repository and resolver) in use.
    pub fn parser(&self) -> &Parser {
        &self.parser
    }

    /// Compares `cf` with `person` field by field. A whole [`Person`] works
    /// too. Names are normalized and compared by code, the birth date with the
    /// resolved birth date (no date at all never matches), the birthplace with
    /// the de-omocodized code.
    pub fn compare(&self, cf: &CodiceFiscale, person: impl Into<PartialPerson>) -> MatchResult {
        let person = person.into();
        let parsed = self.parser.parse(cf);
        let encoder = NameEncoder;
        let mut result = MatchResult::default();

        for field in PersonField::ALL {
            let outcome = match field {
                PersonField::LastName => person.last_name.as_deref().map(|name| {
                    encoder.surname_code(&self.normalizer.normalize(name)) == parsed.surname_code()
                }),
                PersonField::FirstName => person.first_name.as_deref().map(|name| {
                    encoder.name_code(&self.normalizer.normalize(name)) == parsed.name_code()
                }),
                PersonField::BirthDate => person
                    .birth_date
                    .map(|date| parsed.birth_date() == Some(date)),
                PersonField::BirthPlace => person
                    .birth_place
                    .as_ref()
                    .map(|code| code == parsed.birth_place_code()),
                PersonField::Gender => person.gender.map(|gender| gender == parsed.gender()),
            };
            match outcome {
                None => result.skipped.push(field),
                Some(true) => result.matched.push(field),
                Some(false) => result.mismatched.push(field),
            }
        }
        result
    }
}
