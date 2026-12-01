//! The rule comparing a codice fiscale with one sibling input field.

use std::str::FromStr;

use codicefiscale::{
    BirthPlaceCode, CodiceFiscale, DefaultBirthDateResolver, Gender, Matcher, Parser,
    PartialPerson, PersonField, Validator,
};
use laravel::validation::{Field, InputValue, Message, RuleError, ValidationRule};

use crate::config::{CodiceFiscaleConfig, Locale};
use crate::messages::MessageKey;
use crate::places::BirthPlaces;
use crate::rule::template;

/// Compares a codice fiscale with one sibling input field, with the core's
/// `Matcher`. Put one entry per sibling field next to
/// [`CodiceFiscaleRule`](crate::CodiceFiscaleRule) in `#[validate(...)]`:
///
/// ```ignore
/// #[validate(
///     required,
///     CodiceFiscaleRule::new(),
///     CodiceFiscaleMatchRule::first_name("nome"),
///     CodiceFiscaleMatchRule::gender("sesso")
/// )]
/// codice_fiscale: String,
/// ```
///
/// A framework rule gives one message per entry, so each field that does not
/// match gives exactly one `mismatch` message, with `:attribute` the label of
/// the codice fiscale field and `:field` the sibling field's name (as in PHP).
///
/// The sibling is read from the same object as the codice fiscale field. As in
/// PHP, a sibling that is absent, not a string, blank or cannot be read as
/// what it stands for is skipped, never a mismatch:
///
/// - names compare as given;
/// - a birth date is `YYYY-MM-DD`, optionally followed by a time
///   (`T` or a space, then anything), which is ignored;
/// - a birthplace is a `BirthPlaceCode` (a letter and three digits, any case);
/// - a gender is `M` or `F`, any case.
///
/// The reference date for the birth year is the framework clock's date, and
/// the maximum age comes from the config. When the codice fiscale itself is
/// invalid this rule gives nothing and leaves the reporting to
/// `CodiceFiscaleRule`, so matching is skipped.
#[derive(Debug, Clone)]
pub struct CodiceFiscaleMatchRule {
    person_field: PersonField,
    sibling: String,
    locale: Option<Locale>,
}

impl CodiceFiscaleMatchRule {
    /// Compares the first name with the sibling input field `sibling`.
    pub fn first_name(sibling: impl Into<String>) -> Self {
        Self::new(PersonField::FirstName, sibling)
    }

    /// Compares the last name with the sibling input field `sibling`.
    pub fn last_name(sibling: impl Into<String>) -> Self {
        Self::new(PersonField::LastName, sibling)
    }

    /// Compares the birth date with the sibling input field `sibling`.
    pub fn birth_date(sibling: impl Into<String>) -> Self {
        Self::new(PersonField::BirthDate, sibling)
    }

    /// Compares the birthplace code with the sibling input field `sibling`.
    pub fn birth_place(sibling: impl Into<String>) -> Self {
        Self::new(PersonField::BirthPlace, sibling)
    }

    /// Compares the gender with the sibling input field `sibling`.
    pub fn gender(sibling: impl Into<String>) -> Self {
        Self::new(PersonField::Gender, sibling)
    }

    fn new(person_field: PersonField, sibling: impl Into<String>) -> Self {
        Self {
            person_field,
            sibling: sibling.into(),
            locale: None,
        }
    }

    /// Writes this rule's message in `locale`, whatever `CODICEFISCALE_LOCALE`
    /// says. Each sibling entry takes its own locale. A config message
    /// override still wins over the built-in message.
    #[must_use]
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = Some(locale);
        self
    }

    /// The sibling's value as a person with only this field set, or `None`
    /// when the sibling cannot be compared.
    fn person(&self, field: &Field<'_>) -> Option<PartialPerson> {
        let raw = field.get(&self.sibling).and_then(InputValue::as_str)?;
        if raw.trim().is_empty() {
            return None;
        }
        let person = PartialPerson::new();
        match self.person_field {
            PersonField::FirstName => Some(person.first_name(raw)),
            PersonField::LastName => Some(person.last_name(raw)),
            PersonField::BirthDate => parse_date(raw).map(|date| person.birth_date(date)),
            PersonField::BirthPlace => BirthPlaceCode::from_str(raw)
                .ok()
                .map(|code| person.birth_place(code)),
            PersonField::Gender => match raw.trim().to_ascii_uppercase().as_str() {
                "M" => Some(person.gender(Gender::Male)),
                "F" => Some(person.gender(Gender::Female)),
                _ => None,
            },
            _ => None,
        }
    }
}

/// `YYYY-MM-DD`, optionally followed by `T` or a space and a time of day.
fn parse_date(raw: &str) -> Option<laravel::time::civil::Date> {
    let raw = raw.trim();
    let date = match raw.split_once(['T', ' ']) {
        Some((date, _time)) => date,
        None => raw,
    };
    date.parse().ok()
}

impl ValidationRule for CodiceFiscaleMatchRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.and_then(InputValue::as_str) else {
            return Ok(());
        };
        let Some(person) = self.person(field) else {
            return Ok(());
        };

        let config = laravel::config();
        let config = config.section::<CodiceFiscaleConfig>();
        let repository = laravel::resolve::<BirthPlaces>().await?.current();
        let parser = Parser::with_resolver(
            repository as _,
            DefaultBirthDateResolver::new(laravel::now().date()).with_max_age(config.max_age),
        );
        let validator = Validator::with_parser(parser.clone());
        if !validator.validate(value).errors().is_empty() {
            return Ok(());
        }
        let Ok(cf) = CodiceFiscale::from_str(value) else {
            return Ok(());
        };

        let result = Matcher::with_parser(parser).compare(&cf, person);
        if result.mismatched().contains(&self.person_field) {
            return Err(field.reject(
                Message::new(template(config, self.locale, MessageKey::Mismatch))
                    .with("field", self.sibling.clone()),
            ));
        }
        Ok(())
    }
}
