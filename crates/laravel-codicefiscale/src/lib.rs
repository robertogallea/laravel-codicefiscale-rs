//! Laravel for Rust adapter for the [`codicefiscale`] crate.
//!
//! Add [`CodiceFiscaleServiceProvider`] to the application's providers (the
//! framework has no package auto-discovery), then put [`CodiceFiscaleRule`] in
//! `#[validate(...)]` on an input struct:
//!
//! ```ignore
//! use laravel_codicefiscale::CodiceFiscaleRule;
//!
//! #[laravel::input]
//! struct Registration {
//!     #[validate(required, CodiceFiscaleRule::new())]
//!     codice_fiscale: String,
//! }
//! ```
//!
//! The provider reads the birthplace dataset file at boot, and a tick reloads
//! it when the file is replaced (build it with `codice-fiscale:update-places`).
//! The adapter never touches the application's database.

#[cfg(feature = "model")]
mod column;
mod command;
mod config;
mod download;
mod match_rule;
mod messages;
mod places;
mod provider;
mod rule;

#[cfg(feature = "model")]
pub use column::{CodiceFiscaleColumn, LenientCodiceFiscaleColumn};
pub use command::UpdatePlaces;
pub use config::{CodiceFiscaleConfig, Locale, ParseLocaleError, Sources};
pub use match_rule::CodiceFiscaleMatchRule;
pub use messages::MessageKey;
pub use places::BirthPlaces;
pub use provider::{CodiceFiscaleServiceProvider, RELOAD_TICK};
pub use rule::CodiceFiscaleRule;
