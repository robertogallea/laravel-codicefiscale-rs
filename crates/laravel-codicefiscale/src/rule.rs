//! The codice fiscale validation rule.

use std::sync::Arc;

use codicefiscale::{DefaultBirthDateResolver, Parser, Validator};
use laravel::validation::{Field, Message, RuleError, ValidationRule};

use crate::config::CodiceFiscaleConfig;
use crate::messages::MessageKey;
use crate::places::BirthPlaces;

/// Validates a codice fiscale: format, check character, birth date and
/// birthplace, against the dataset the provider loaded.
///
/// Use it in `#[validate(...)]`, with `required` to reject a missing value
/// (like any custom rule, it skips a missing or blank one).
///
/// The framework's custom rules return one message per rule. When a code has
/// several failures (PHP reports one message for each), this rule's single
/// message holds all of them, each in the configured locale, separated by a
/// space.
#[derive(Debug, Clone, Default)]
pub struct CodiceFiscaleRule {}

impl CodiceFiscaleRule {
    /// A rule that checks the codice fiscale on its own.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Today's date in UTC from the framework's clock, as the core's `jiff` date.
/// (The framework uses jiff 1.x and the core 0.2, so the types differ.)
fn today() -> jiff::civil::Date {
    let today = laravel::now().date();
    jiff::civil::date(today.year(), today.month(), today.day())
}

impl ValidationRule for CodiceFiscaleRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let config = laravel::config();
        let config = config.section::<CodiceFiscaleConfig>();
        let places = laravel::resolve::<BirthPlaces>().await?;
        let repository = places.current();
        if repository.is_empty() {
            tracing::warn!(
                field = field.name,
                "the birthplace repository is empty, so the codice fiscale fails with \
                 `unknown_birth_place`; build the dataset with `codice-fiscale:update-places`"
            );
        }

        let validator = Validator::with_parser(Parser::with_resolver(
            Arc::clone(&repository) as _,
            DefaultBirthDateResolver::new(today()).with_max_age(config.max_age),
        ));

        let value = field.value.and_then(|value| value.as_str());
        let keys: Vec<MessageKey> = match value {
            None => vec![MessageKey::InvalidFormat],
            Some(value) => validator
                .validate(value)
                .errors()
                .iter()
                .map(|error| MessageKey::from(*error))
                .collect(),
        };
        if keys.is_empty() {
            return Ok(());
        }

        let mut messages: Vec<String> = Vec::new();
        for key in keys {
            let template = config
                .messages
                .get(&key)
                .map_or_else(|| key.template(config.locale).to_owned(), Clone::clone);
            if let RuleError::Invalid(message) = field.reject(Message::new(template))
                && messages.last() != Some(&message)
            {
                messages.push(message);
            }
        }
        Err(RuleError::invalid(messages.join(" ")))
    }
}
