//! Birthplace source parsers and the dataset builder (ADR-0011).
//!
//! Behind the `sources` Cargo feature. Everything here is pure: source bytes
//! in, [`BirthPlace`](crate::BirthPlace) records out. Downloading the sources
//! is the caller's job (the Laravel adapter's update command does it), so the
//! core never touches the network.
//!
//! * [`parse_anpr_comuni`]: ANPR's comuni archive CSV.
//! * [`parse_istat_suppressed_comuni`]: ISTAT report 128, one or more JSON
//!   pages.
//! * [`parse_maeci_stati_esteri`]: MAECI's stati-esteri XLSX.
//! * [`parse_istat_historical_countries`]: ISTAT report 469.
//! * [`retired_birth_places`]: the fixed list of retired codes (ADR-0004).
//! * [`build_dataset`]: merges all of the above by source priority
//!   (ADR-0006, ADR-0007) into a [`BirthPlaceDataset`](crate::BirthPlaceDataset).
//!
//! Rows whose codes do not parse are skipped, never fatal.

mod anpr;
mod build;
mod error;
pub(crate) mod istat;
mod maeci;
mod retired;

pub use anpr::parse_anpr_comuni;
pub use build::{Download, SourceFiles, build_dataset};
pub use error::SourceError;
pub use istat::{IstatCountries, parse_istat_historical_countries, parse_istat_suppressed_comuni};
pub use maeci::parse_maeci_stati_esteri;
pub use retired::retired_birth_places;

/// Name of ANPR's comuni archive in a dataset header's `sources` and in
/// [`SourceError::source_name`].
pub const ANPR_COMUNI: &str = "anpr_comuni";
/// Name of ISTAT's suppressed-comuni report (128).
pub const ISTAT_SUPPRESSED_COMUNI: &str = "istat_suppressed_comuni";
/// Name of MAECI's stati-esteri table.
pub const MAECI_STATI_ESTERI: &str = "maeci_stati_esteri";
/// Name of ISTAT's historical foreign-countries report (469).
pub const ISTAT_HISTORICAL_COUNTRIES: &str = "istat_historical_countries";

/// The PHP package version whose behaviour a built dataset follows; recorded
/// as the header's `php_parity_version`.
pub const PHP_PARITY_VERSION: &str = "3.3.0";
