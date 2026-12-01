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
//! The provider reads the birthplace dataset file once at boot. The adapter
//! never touches the application's database.

mod config;
mod messages;
mod places;
mod provider;
mod rule;

pub use config::{CodiceFiscaleConfig, Locale, ParseLocaleError, Sources};
pub use messages::MessageKey;
pub use places::BirthPlaces;
pub use provider::CodiceFiscaleServiceProvider;
pub use rule::CodiceFiscaleRule;
