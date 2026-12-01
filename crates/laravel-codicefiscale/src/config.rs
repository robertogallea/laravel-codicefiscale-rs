//! The `codicefiscale` config section.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use laravel::config::{Config, Env};

use crate::messages::MessageKey;

/// The language of the built-in validation messages (ADR-0013).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Locale {
    /// English, the default.
    #[default]
    En,
    /// Italian.
    It,
}

/// A locale other than `en` or `it`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseLocaleError;

impl fmt::Display for ParseLocaleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("expected `en` or `it`")
    }
}

impl std::error::Error for ParseLocaleError {}

impl FromStr for Locale {
    type Err = ParseLocaleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "en" => Ok(Self::En),
            "it" => Ok(Self::It),
            _ => Err(ParseLocaleError),
        }
    }
}

/// Where `codice-fiscale:update-places` downloads each source from. The
/// defaults are those of the PHP package's `config/codicefiscale.php`. The
/// sources are never fetched during validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sources {
    /// ANPR's comuni archive (CSV).
    pub municipalities: String,
    /// ISTAT's report of suppressed comuni (Situas report 128).
    pub suppressed_municipalities: String,
    /// MAECI's stati-esteri table (XLSX).
    pub countries: String,
    /// ISTAT's "Storico Paesi esteri" report.
    pub historical_countries: String,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            municipalities: "https://www.anagrafenazionale.interno.it/wp-content/uploads/ANPR_archivio_comuni.csv".into(),
            suppressed_municipalities:
                "https://situas.istat.it/ShibO2Module/api/Report/Spool/1861-03-17/128".into(),
            countries: "https://www.anagrafenazionale.interno.it/wp-content/uploads/tabella_2_statiesteri.xlsx".into(),
            historical_countries:
                "https://situas-servizi.istat.it/publish/reportspooljson?pfun=469&pdata=01/01/1990"
                    .into(),
        }
    }
}

/// The package's config section. Read it with
/// `laravel::config().section::<CodiceFiscaleConfig>()`.
///
/// | Field | Environment variable | Default |
/// | --- | --- | --- |
/// | `dataset_path` | `CODICEFISCALE_DATASET_PATH` | `storage/codicefiscale/places.json` in the app's base path |
/// | `max_age` | `CODICEFISCALE_MAX_AGE` | 120 |
/// | `locale` | `CODICEFISCALE_LOCALE` | `en` |
/// | `messages` | `CODICEFISCALE_MESSAGE_<KEY>`, e.g. `CODICEFISCALE_MESSAGE_INVALID_FORMAT` | none |
/// | `sources.municipalities` | `CODICEFISCALE_SOURCE_MUNICIPALITIES` | PHP's |
/// | `sources.suppressed_municipalities` | `CODICEFISCALE_SOURCE_SUPPRESSED_MUNICIPALITIES` | PHP's |
/// | `sources.countries` | `CODICEFISCALE_SOURCE_COUNTRIES` | PHP's |
/// | `sources.historical_countries` | `CODICEFISCALE_SOURCE_HISTORICAL_COUNTRIES` | PHP's |
/// | `retry_delay_ms` | `CODICEFISCALE_RETRY_DELAY_MS` | 2000, as in PHP |
/// | `reload_interval_secs` | `CODICEFISCALE_RELOAD_INTERVAL` | 10 (`0` disables) |
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodiceFiscaleConfig {
    /// The dataset file the provider loads at boot.
    pub dataset_path: PathBuf,
    /// The maximum age, in whole years, a birth date may imply.
    pub max_age: u32,
    /// The language of the built-in messages.
    pub locale: Locale,
    /// Message templates that replace the built-in ones, by key. A template
    /// may use `:attribute` (and `:field` for `mismatch`).
    pub messages: BTreeMap<MessageKey, String>,
    /// Where the update command downloads the sources from.
    pub sources: Sources,
    /// How long the update command waits before it retries a failed download,
    /// in milliseconds. It makes three attempts in all.
    pub retry_delay_ms: u64,
    /// How often, in seconds, a running server or worker checks whether the
    /// dataset file was replaced. `0` turns the check off.
    pub reload_interval_secs: u32,
}

impl CodiceFiscaleConfig {
    /// Reads the section from the environment. The default dataset path is
    /// under the application's storage directory, so `config` must already
    /// hold the application's `app` section.
    pub fn from_env(config: &Config, env: &Env) -> Self {
        let defaults = Sources::default();
        let source = |name: &str, default: String| {
            env.get::<String>(&format!("CODICEFISCALE_SOURCE_{name}"))
                .unwrap_or(default)
        };
        Self {
            dataset_path: env
                .get("CODICEFISCALE_DATASET_PATH")
                .unwrap_or_else(|| config.app.storage_path("codicefiscale/places.json")),
            max_age: env.get("CODICEFISCALE_MAX_AGE").unwrap_or(
                codicefiscale::DefaultBirthDateResolver::new(laravel::time::civil::Date::ZERO)
                    .max_age(),
            ),
            locale: env.get("CODICEFISCALE_LOCALE").unwrap_or_default(),
            messages: MessageKey::ALL
                .into_iter()
                .filter_map(|key| {
                    let name = format!(
                        "CODICEFISCALE_MESSAGE_{}",
                        key.as_str().to_ascii_uppercase()
                    );
                    env.get::<String>(&name).map(|message| (key, message))
                })
                .collect(),
            sources: Sources {
                municipalities: source("MUNICIPALITIES", defaults.municipalities),
                suppressed_municipalities: source(
                    "SUPPRESSED_MUNICIPALITIES",
                    defaults.suppressed_municipalities,
                ),
                countries: source("COUNTRIES", defaults.countries),
                historical_countries: source("HISTORICAL_COUNTRIES", defaults.historical_countries),
            },
            retry_delay_ms: env.get("CODICEFISCALE_RETRY_DELAY_MS").unwrap_or(2000),
            reload_interval_secs: env.get("CODICEFISCALE_RELOAD_INTERVAL").unwrap_or(10),
        }
    }
}
