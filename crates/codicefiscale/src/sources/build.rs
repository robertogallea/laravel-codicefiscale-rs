//! Source priority and merge into a [`BirthPlaceDataset`].

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;

use crate::birthplace::{BirthPlace, BirthPlaceCode};
use crate::dataset::{BirthPlaceDataset, DatasetHeader};
use crate::sources::error::SourceError;
use crate::sources::{
    ANPR_COMUNI, ISTAT_HISTORICAL_COUNTRIES, ISTAT_SUPPRESSED_COMUNI, MAECI_STATI_ESTERI,
    PHP_PARITY_VERSION, parse_anpr_comuni, parse_istat_historical_countries,
    parse_istat_suppressed_comuni, parse_maeci_stati_esteri, retired_birth_places,
};

/// A downloaded source: its bytes and the day it was downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Download<T> {
    /// The downloaded content.
    pub content: T,
    /// The download date, recorded in the dataset header.
    pub downloaded_on: Date,
}

/// The four downloaded sources a dataset is built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFiles<'a> {
    /// ANPR's comuni archive CSV.
    pub anpr_comuni: Download<&'a [u8]>,
    /// ISTAT report 128: one or more JSON pages, in order.
    pub istat_suppressed_comuni: Download<Vec<&'a [u8]>>,
    /// MAECI's stati-esteri XLSX.
    pub maeci_stati_esteri: Download<&'a [u8]>,
    /// ISTAT report 469 JSON.
    pub istat_historical_countries: Download<&'a [u8]>,
}

/// The era identity two sources can contest: a later writer replaces an
/// earlier one on the same key (ADR-0006).
type Key = (BirthPlaceCode, Date);

fn upsert(map: &mut BTreeMap<Key, BirthPlace>, places: impl IntoIterator<Item = BirthPlace>) {
    for place in places {
        map.insert((place.code().clone(), place.valid_from()), place);
    }
}

fn codes(places: &[BirthPlace]) -> BTreeSet<&BirthPlaceCode> {
    places.iter().map(BirthPlace::code).collect()
}

/// Parses the four sources and merges them, with the fixed retired list, into
/// a dataset ordered domestic first, then by code, then by `valid_from`.
///
/// Domestic: ANPR wins a code outright over ISTAT's suppressed comuni (ADR-0007),
/// and both win over the retired list (ADR-0004). Within ANPR, a repeated
/// `(code, valid_from)` keeps the last row.
///
/// Foreign, as plain upserts on `(code, valid_from)` where the last writer
/// wins: the retired list, then ISTAT's current rows, then MAECI, then ISTAT's
/// historical rows, so a ceased entity keeps its historical meaning where MAECI
/// reassigned its code (`Z501` stays Antille olandesi, ADR-0006).
///
/// The header's `sources` is keyed by [`ANPR_COMUNI`], [`ISTAT_SUPPRESSED_COMUNI`],
/// [`MAECI_STATI_ESTERI`] and [`ISTAT_HISTORICAL_COUNTRIES`].
///
/// # Errors
///
/// The [`SourceError`] of the first source that cannot be parsed.
pub fn build_dataset(files: &SourceFiles<'_>) -> Result<BirthPlaceDataset, SourceError> {
    let anpr = parse_anpr_comuni(files.anpr_comuni.content)?;
    let suppressed =
        parse_istat_suppressed_comuni(files.istat_suppressed_comuni.content.iter().copied())?;
    let maeci = parse_maeci_stati_esteri(files.maeci_stati_esteri.content)?;
    let istat_countries =
        parse_istat_historical_countries(files.istat_historical_countries.content)?;
    let (retired_domestic, retired_foreign): (Vec<_>, Vec<_>) = retired_birth_places()
        .into_iter()
        .partition(BirthPlace::is_domestic);

    let mut carried: BTreeSet<BirthPlaceCode> = codes(&anpr).into_iter().cloned().collect();
    let mut domestic = BTreeMap::new();
    upsert(&mut domestic, anpr);
    for supplement in [suppressed, retired_domestic] {
        let fills: Vec<_> = supplement
            .into_iter()
            .filter(|p| !carried.contains(p.code()))
            .collect();
        carried.extend(codes(&fills).into_iter().cloned());
        upsert(&mut domestic, fills);
    }

    let mut foreign = BTreeMap::new();
    for writer in [
        retired_foreign,
        istat_countries.current,
        maeci,
        istat_countries.historical,
    ] {
        upsert(&mut foreign, writer);
    }

    let header = DatasetHeader {
        sources: BTreeMap::from([
            (ANPR_COMUNI.to_owned(), files.anpr_comuni.downloaded_on),
            (
                ISTAT_SUPPRESSED_COMUNI.to_owned(),
                files.istat_suppressed_comuni.downloaded_on,
            ),
            (
                MAECI_STATI_ESTERI.to_owned(),
                files.maeci_stati_esteri.downloaded_on,
            ),
            (
                ISTAT_HISTORICAL_COUNTRIES.to_owned(),
                files.istat_historical_countries.downloaded_on,
            ),
        ]),
        php_parity_version: PHP_PARITY_VERSION.to_owned(),
    };
    Ok(BirthPlaceDataset::new(
        header,
        domestic.into_values().chain(foreign.into_values()),
    ))
}
