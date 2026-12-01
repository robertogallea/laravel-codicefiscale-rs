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

mod birthplace;
pub mod checksum;
mod codice_fiscale;
mod dataset;
#[cfg(feature = "fake")]
pub mod faker;
mod gender;
mod generator;
mod matcher;
mod name;
mod omocodia;
mod parser;
mod place_name;
mod repository;
mod serde_support;
#[cfg(feature = "sources")]
pub mod sources;
mod validator;

pub use birthplace::{BirthPlace, BirthPlaceCode, CountryCode, ParseCodeError};
pub use checksum::CheckCharacterError;
pub use codice_fiscale::{CodiceFiscale, ParseCodiceFiscaleError};
pub use dataset::{BirthPlaceDataset, DatasetError, DatasetHeader, FORMAT_VERSION};
pub use gender::Gender;
pub use generator::{GenerationError, Generator, Person};
pub use matcher::{MatchResult, Matcher, PartialPerson, PersonField};
pub use name::{ItalianNameNormalizer, NameEncoder, NameNormalizer};
pub use omocodia::{OMOCODIA_POSITIONS, OmocodiaPositions};
pub use parser::{
    BirthDateResolutionContext, BirthDateResolver, DefaultBirthDateResolver, ParsedCodiceFiscale,
    Parser,
};
pub use place_name::normalize_place_name;
pub use repository::{BirthPlaceRepository, InMemoryBirthPlaceRepository, attributable_era};
pub use validator::{ValidationError, ValidationResult, Validator};
