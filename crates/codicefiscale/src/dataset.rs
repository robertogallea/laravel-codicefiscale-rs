//! The versioned birthplace dataset file (ADR-0014).
//!
//! One JSON document: a `header` (format version, each source's download
//! date, the PHP parity version) and a body of `domestic` and `foreign`
//! records. [`BirthPlaceDataset::save`] writes a temp file next to the target
//! and renames it, so readers never see a half-written file.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::birthplace::{BirthPlace, BirthPlaceCode, CountryCode};
use crate::repository::InMemoryBirthPlaceRepository;

/// The dataset file format this crate reads and writes.
pub const FORMAT_VERSION: u32 = 1;

/// Provenance of a dataset. The format version is implicit: it is always
/// [`FORMAT_VERSION`] when written and checked when read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DatasetHeader {
    /// Download date of each source, keyed by source name (e.g.
    /// `anpr_comuni`).
    pub sources: BTreeMap<String, Date>,
    /// The PHP package version whose behaviour the data and rules follow.
    pub php_parity_version: String,
}

/// Why a dataset file could not be read or written.
#[derive(Debug)]
#[non_exhaustive]
pub enum DatasetError {
    /// Reading, writing or renaming the file failed.
    Io(io::Error),
    /// The document is not valid JSON, or a record is malformed.
    Json(serde_json::Error),
    /// The file declares a format version this crate does not understand.
    UnsupportedFormatVersion {
        /// The version the file declares.
        found: u32,
        /// The version this crate supports.
        supported: u32,
    },
}

impl fmt::Display for DatasetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "birthplace dataset file error: {e}"),
            Self::Json(e) => write!(f, "invalid birthplace dataset: {e}"),
            Self::UnsupportedFormatVersion { found, supported } => write!(
                f,
                "unsupported birthplace dataset format version {found} (this version reads {supported})"
            ),
        }
    }
}

impl Error for DatasetError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Json(e) => Some(e),
            Self::UnsupportedFormatVersion { .. } => None,
        }
    }
}

impl From<io::Error> for DatasetError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<serde_json::Error> for DatasetError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

/// Every birthplace record plus its provenance, as stored in the dataset
/// file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BirthPlaceDataset {
    header: DatasetHeader,
    domestic: Vec<BirthPlace>,
    foreign: Vec<BirthPlace>,
}

impl BirthPlaceDataset {
    /// Builds a dataset, splitting `places` into domestic and foreign while
    /// keeping their relative order.
    pub fn new(header: DatasetHeader, places: impl IntoIterator<Item = BirthPlace>) -> Self {
        let (domestic, foreign) = places.into_iter().partition(BirthPlace::is_domestic);
        Self {
            header,
            domestic,
            foreign,
        }
    }

    /// The provenance header.
    pub fn header(&self) -> &DatasetHeader {
        &self.header
    }

    /// Every record, domestic first.
    pub fn places(&self) -> impl Iterator<Item = &BirthPlace> {
        self.domestic.iter().chain(&self.foreign)
    }

    /// Builds an in-memory repository over a copy of the records.
    pub fn repository(&self) -> InMemoryBirthPlaceRepository {
        InMemoryBirthPlaceRepository::new(self.places().cloned())
    }

    /// Builds an in-memory repository, consuming the dataset.
    pub fn into_repository(self) -> InMemoryBirthPlaceRepository {
        InMemoryBirthPlaceRepository::new(self.domestic.into_iter().chain(self.foreign))
    }

    /// Serializes to the dataset file's JSON.
    pub fn to_json(&self) -> String {
        let file = FileRef {
            header: HeaderRef {
                format_version: FORMAT_VERSION,
                sources: &self.header.sources,
                php_parity_version: &self.header.php_parity_version,
            },
            domestic: self.domestic.iter().map(DomesticRecord::from).collect(),
            foreign: self.foreign.iter().map(ForeignRecord::from).collect(),
        };
        serde_json::to_string(&file).expect("a dataset always serializes")
    }

    /// Parses the dataset file's JSON, rejecting an unknown format version
    /// before reading anything else.
    pub fn from_json(json: &str) -> Result<Self, DatasetError> {
        let probe: Probe = serde_json::from_str(json)?;
        if probe.header.format_version != FORMAT_VERSION {
            return Err(DatasetError::UnsupportedFormatVersion {
                found: probe.header.format_version,
                supported: FORMAT_VERSION,
            });
        }
        let file: File = serde_json::from_str(json)?;
        Ok(Self {
            header: DatasetHeader {
                sources: file.header.sources,
                php_parity_version: file.header.php_parity_version,
            },
            domestic: file.domestic.into_iter().map(BirthPlace::from).collect(),
            foreign: file.foreign.into_iter().map(BirthPlace::from).collect(),
        })
    }

    /// Loads a dataset file.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, DatasetError> {
        Self::from_json(&std::fs::read_to_string(path)?)
    }

    /// Saves atomically: writes a temp file in the same directory, then
    /// renames it over `path`.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), DatasetError> {
        let path = path.as_ref();
        let tmp = temp_path(path);
        let result =
            std::fs::write(&tmp, self.to_json()).and_then(|()| std::fs::rename(&tmp, path));
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        Ok(result?)
    }
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    path.with_file_name(name)
}

// Private DTOs: the file format is defined here, independent of the public
// types.

#[derive(Deserialize)]
struct Probe {
    header: ProbeHeader,
}

#[derive(Deserialize)]
struct ProbeHeader {
    format_version: u32,
}

#[derive(Serialize)]
struct FileRef<'a> {
    header: HeaderRef<'a>,
    domestic: Vec<DomesticRecord>,
    foreign: Vec<ForeignRecord>,
}

#[derive(Serialize)]
struct HeaderRef<'a> {
    format_version: u32,
    sources: &'a BTreeMap<String, Date>,
    php_parity_version: &'a str,
}

#[derive(Deserialize)]
struct File {
    header: FileHeader,
    domestic: Vec<DomesticRecord>,
    foreign: Vec<ForeignRecord>,
}

#[derive(Deserialize)]
struct FileHeader {
    sources: BTreeMap<String, Date>,
    php_parity_version: String,
}

#[derive(Serialize, Deserialize)]
struct DomesticRecord {
    #[serde(with = "crate::serde_support::as_string")]
    code: BirthPlaceCode,
    name: String,
    province: String,
    istat_code: Option<String>,
    valid_from: Date,
    valid_to: Option<Date>,
}

#[derive(Serialize, Deserialize)]
struct ForeignRecord {
    #[serde(with = "crate::serde_support::as_string")]
    code: BirthPlaceCode,
    name: String,
    #[serde(with = "crate::serde_support::as_string")]
    country_code: CountryCode,
    valid_from: Date,
    valid_to: Option<Date>,
}

impl From<&BirthPlace> for DomesticRecord {
    fn from(place: &BirthPlace) -> Self {
        let BirthPlace::Domestic {
            code,
            name,
            province,
            istat_code,
            valid_from,
            valid_to,
        } = place
        else {
            unreachable!("only domestic records are stored in the domestic list")
        };
        Self {
            code: code.clone(),
            name: name.clone(),
            province: province.clone(),
            istat_code: istat_code.clone(),
            valid_from: *valid_from,
            valid_to: *valid_to,
        }
    }
}

impl From<&BirthPlace> for ForeignRecord {
    fn from(place: &BirthPlace) -> Self {
        let BirthPlace::Foreign {
            code,
            name,
            country,
            valid_from,
            valid_to,
        } = place
        else {
            unreachable!("only foreign records are stored in the foreign list")
        };
        Self {
            code: code.clone(),
            name: name.clone(),
            country_code: country.clone(),
            valid_from: *valid_from,
            valid_to: *valid_to,
        }
    }
}

impl From<DomesticRecord> for BirthPlace {
    fn from(r: DomesticRecord) -> Self {
        Self::Domestic {
            code: r.code,
            name: r.name,
            province: r.province,
            istat_code: r.istat_code,
            valid_from: r.valid_from,
            valid_to: r.valid_to,
        }
    }
}

impl From<ForeignRecord> for BirthPlace {
    fn from(r: ForeignRecord) -> Self {
        Self::Foreign {
            code: r.code,
            name: r.name,
            country: r.country_code,
            valid_from: r.valid_from,
            valid_to: r.valid_to,
        }
    }
}
