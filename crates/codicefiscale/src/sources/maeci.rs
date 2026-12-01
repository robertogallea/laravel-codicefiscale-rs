//! MAECI's stati-esteri XLSX table.

use std::io::Cursor;

use calamine::{Data, Reader, Xlsx};
use jiff::civil::Date;

use crate::birthplace::{BirthPlace, BirthPlaceCode, CountryCode};
use crate::sources::error::SourceError;

const NAME: &str = crate::sources::MAECI_STATI_ESTERI;

/// `DATAFINEVALIDITA` of a row still in force.
const STILL_ACTIVE_PREFIX: &str = "31/12/9999";

fn cell_text(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `dd/mm/yyyy hh:mm:ss`, of which only the date part counts.
fn parse_date(text: &str) -> Result<Date, SourceError> {
    let bad = || SourceError::new(NAME, format!("{text:?} is not a valid stati-esteri date"));
    let day = text.get(..10).ok_or_else(bad)?;
    let (d, m, y) = (day.get(..2), day.get(3..5), day.get(6..10));
    let number = |part: Option<&str>| part.and_then(|p| p.parse::<i16>().ok()).ok_or_else(bad);
    Date::new(number(y)?, number(m)? as i8, number(d)? as i8).map_err(|_| bad())
}

/// Parses MAECI's stati-esteri table (the first sheet of the XLSX) into one
/// foreign [`BirthPlace`] per row, with the era the row states. The
/// `31/12/9999` sentinel end date becomes an open end.
///
/// Rows with no `CODAT`, a `CODAT` that is not a birthplace code, or a
/// `CODISO3166_1_ALPHA3` that is not a country code (special administrative
/// categories, Italy itself) are skipped. Rows shorter than the header are
/// padded with empty cells.
///
/// # Errors
///
/// A [`SourceError`] when the bytes are not an XLSX, there is no sheet or
/// header row, a required column is missing, or a kept row has an unparseable
/// date.
pub fn parse_maeci_stati_esteri(xlsx: &[u8]) -> Result<Vec<BirthPlace>, SourceError> {
    let err = |reason: String| SourceError::new(NAME, reason);
    let mut workbook: Xlsx<_> =
        Xlsx::new(Cursor::new(xlsx)).map_err(|e| err(format!("not an xlsx file: {e}")))?;
    let range = workbook
        .worksheet_range_at(0)
        .ok_or_else(|| err("no sheet".into()))?
        .map_err(|e| err(e.to_string()))?;

    let mut rows = range.rows();
    let header: Vec<String> = rows
        .next()
        .ok_or_else(|| err("no header row".into()))?
        .iter()
        .map(cell_text)
        .collect();
    let column = |name: &str| {
        header
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| err(format!("no {name} column")))
    };
    let (name, from, to, iso, cadastral) = (
        column("DENOMINAZIONE")?,
        column("DATAINIZIOVALIDITA")?,
        column("DATAFINEVALIDITA")?,
        column("CODISO3166_1_ALPHA3")?,
        column("CODAT")?,
    );

    let mut places = Vec::new();
    for row in rows {
        let text = |i: usize| row.get(i).map(cell_text).unwrap_or_default();
        let (Ok(code), Ok(country)) = (
            text(cadastral).parse::<BirthPlaceCode>(),
            text(iso).parse::<CountryCode>(),
        ) else {
            continue;
        };
        let end = text(to);
        places.push(BirthPlace::Foreign {
            code,
            name: text(name),
            country,
            valid_from: parse_date(&text(from))?,
            valid_to: if end.starts_with(STILL_ACTIVE_PREFIX) {
                None
            } else {
                Some(parse_date(&end)?)
            },
        });
    }
    Ok(places)
}
