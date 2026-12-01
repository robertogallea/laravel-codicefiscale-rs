//! Framework-agnostic Italian *codice fiscale* core.
//!
//! This crate mirrors the structural behaviour of the PHP package
//! `robertogallea/laravel-codicefiscale` 3.x. A [`CodiceFiscale`] is parsed
//! with [`FromStr`](std::str::FromStr) and needs no birthplace data, so it
//! works in any environment, WASM included.
//!
//! ```
//! use codicefiscale::CodiceFiscale;
//!
//! let cf: CodiceFiscale = " rssmra95e05f20ru\n".parse().unwrap();
//! assert_eq!(cf.as_str(), "RSSMRA95E05F20RU");
//! assert_eq!(cf.canonical().as_str(), "RSSMRA95E05F205Z");
//! ```

pub mod checksum;
mod codice_fiscale;
mod omocodia;

pub use checksum::CheckCharacterError;
pub use codice_fiscale::{CodiceFiscale, ParseCodiceFiscaleError};
pub use omocodia::{OMOCODIA_POSITIONS, OmocodiaPositions};
