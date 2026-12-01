//! ISTAT's Situas reports: 128 (suppressed comuni) and 469 (historical
//! foreign countries). Both arrive as `{"resultset": [...rows]}` JSON.

use std::collections::HashSet;

use jiff::civil::{Date, date};
use serde_json::Value;

use crate::birthplace::{BirthPlace, BirthPlaceCode, CountryCode};
use crate::sources::error::SourceError;

const SUPPRESSED: &str = crate::sources::ISTAT_SUPPRESSED_COMUNI;
const COUNTRIES: &str = crate::sources::ISTAT_HISTORICAL_COUNTRIES;

/// ISTAT gives no institution date; ANPR's archive starts here.
pub(crate) const DOMESTIC_VALID_FROM: Date = date(1861, 3, 17);

/// ISTAT, like MAECI, gives no validity dates for foreign codes, so every
/// foreign era is maximally wide from here.
pub(crate) const FOREIGN_VALID_FROM: Date = date(1900, 1, 1);

fn resultset(source: &'static str, json: &[u8]) -> Result<Vec<Value>, SourceError> {
    let mut document: Value =
        serde_json::from_slice(json).map_err(|e| SourceError::new(source, e.to_string()))?;
    match document.get_mut("resultset").map(Value::take) {
        Some(Value::Array(rows)) => Ok(rows),
        _ => Err(SourceError::new(source, "no \"resultset\" array")),
    }
}

/// A string field, trimmed of whitespace including non-breaking spaces (Z501's
/// `COD_AT` is `"Z501\u{00A0}"`); empty when absent or not a string.
fn field<'a>(row: &'a Value, key: &str) -> &'a str {
    row.get(key)
        .and_then(Value::as_str)
        .map_or("", |s| s.trim_matches(char::is_whitespace))
}

/// Parses one or more pages of ISTAT's suppressed-comuni report 128 (the
/// "Elenco comuni soppressi e non ricostituiti"), each a `{"resultset": [...]}`
/// JSON document. A single complete download is one page; a paged download is
/// the pages in order. Detecting a page cut short is the downloader's job: it
/// knows how many rows the report declares.
///
/// Each code becomes one era from 1861-03-17 to the suppression date
/// (`DATA_INIZIO_AMMINISTRATIVA`, already exclusive). A comune split between
/// successors appears once per successor; the first row wins. Rows with an
/// unparseable code or date are skipped.
///
/// The result is *every* code in the report, including ones ANPR also carries;
/// [`build_dataset`](crate::sources::build_dataset) lets ANPR win those.
///
/// # Errors
///
/// A [`SourceError`] when a page is not JSON or has no `resultset` array.
pub fn parse_istat_suppressed_comuni<P: AsRef<[u8]>>(
    pages: impl IntoIterator<Item = P>,
) -> Result<Vec<BirthPlace>, SourceError> {
    let mut seen = HashSet::new();
    let mut places = Vec::new();
    for page in pages {
        for row in resultset(SUPPRESSED, page.as_ref())? {
            let Ok(code) = field(&row, "COD_CATASTO").parse::<BirthPlaceCode>() else {
                continue;
            };
            let Ok(valid_to) = field(&row, "DATA_INIZIO_AMMINISTRATIVA")
                .get(..10)
                .unwrap_or_default()
                .parse::<Date>()
            else {
                continue;
            };
            if !seen.insert(code.clone()) {
                continue;
            }
            places.push(BirthPlace::Domestic {
                code,
                name: field(&row, "COMUNE").to_owned(),
                province: field(&row, "SIGLA_UTS").to_owned(),
                istat_code: Some(field(&row, "PRO_COM_T").to_owned()).filter(|s| !s.is_empty()),
                valid_from: DOMESTIC_VALID_FROM,
                valid_to: Some(valid_to),
            });
        }
    }
    Ok(places)
}

/// The rows of ISTAT's report 469, split by whether the entity still exists.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IstatCountries {
    /// Entities that still exist (`TIPO_PAESE` `Stato`, `Territorio`,
    /// `Territorio/Altro`).
    pub current: Vec<BirthPlace>,
    /// Ceased entities (`Stato storico`, `Territorio storico`). Where MAECI
    /// reassigned such a code to a successor, the codice fiscale still means
    /// the historical entity (`Z501` is Antille olandesi), so these rows win
    /// over MAECI's (ADR-0006).
    pub historical: Vec<BirthPlace>,
}

/// Parses ISTAT's report 469 "Storico Paesi esteri". Rows whose `COD_AT` or
/// `ISO_3166_ALPHA3` does not parse are skipped. Every era is maximally wide:
/// from 1900-01-01, open-ended.
///
/// # Errors
///
/// A [`SourceError`] when the document is not JSON or has no `resultset`
/// array.
pub fn parse_istat_historical_countries(json: &[u8]) -> Result<IstatCountries, SourceError> {
    let mut countries = IstatCountries::default();
    for row in resultset(COUNTRIES, json)? {
        let (Ok(code), Ok(country)) = (
            field(&row, "COD_AT").parse::<BirthPlaceCode>(),
            field(&row, "ISO_3166_ALPHA3").parse::<CountryCode>(),
        ) else {
            continue;
        };
        let place = BirthPlace::Foreign {
            code,
            name: field(&row, "DENOMINAZIONE_IT").to_owned(),
            country,
            valid_from: FOREIGN_VALID_FROM,
            valid_to: None,
        };
        if matches!(
            field(&row, "TIPO_PAESE"),
            "Stato storico" | "Territorio storico"
        ) {
            countries.historical.push(place);
        } else {
            countries.current.push(place);
        }
    }
    Ok(countries)
}
