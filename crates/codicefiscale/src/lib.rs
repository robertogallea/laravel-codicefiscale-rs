#![doc = include_str!("../README.md")]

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
