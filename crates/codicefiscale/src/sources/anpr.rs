//! ANPR's comuni archive CSV.

use jiff::civil::Date;

use crate::birthplace::{BirthPlace, BirthPlaceCode};
use crate::sources::error::SourceError;

const NAME: &str = crate::sources::ANPR_COMUNI;

/// The `DATACESSAZIONE` sentinel for a comune still in existence.
const STILL_ACTIVE: &str = "9999-12-31";

/// Parses ANPR's comuni archive CSV into one domestic [`BirthPlace`] per row.
///
/// `DATACESSAZIONE` is the last valid day in the source, while `valid_to` is
/// exclusive, so it becomes the following day; the `9999-12-31` sentinel
/// becomes an open end. Rows whose `CODCATASTALE` is not a birthplace code
/// (ANPR's `ND` placeholder) are skipped. Rows come back in file order, with
/// no de-duplication.
///
/// # Errors
///
/// A [`SourceError`] when the file has no header, lacks a required column,
/// has a row with a different number of columns than the header, or has an
/// unparseable date.
pub fn parse_anpr_comuni(csv: &[u8]) -> Result<Vec<BirthPlace>, SourceError> {
    let err = |reason: String| SourceError::new(NAME, reason);
    let mut reader = csv::ReaderBuilder::new().from_reader(csv);
    let header = reader.headers().map_err(|e| err(e.to_string()))?.clone();
    let column = |name: &str| {
        header
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| err(format!("no {name} column")))
    };
    let (from, to, istat, cadastral, name, province) = (
        column("DATAISTITUZIONE")?,
        column("DATACESSAZIONE")?,
        column("CODISTAT")?,
        column("CODCATASTALE")?,
        column("DENOMINAZIONE_IT")?,
        column("SIGLAPROVINCIA")?,
    );

    let mut places = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| err(e.to_string()))?;
        let Ok(code) = record[cadastral].parse::<BirthPlaceCode>() else {
            continue;
        };
        let date = |text: &str, what: &str| {
            text.parse::<Date>()
                .map_err(|_| err(format!("{text:?} is not a valid {what} date")))
        };
        let valid_to = match &record[to] {
            STILL_ACTIVE => None,
            text => Some(
                date(text, "DATACESSAZIONE")?
                    .tomorrow()
                    .map_err(|e| err(e.to_string()))?,
            ),
        };
        places.push(BirthPlace::Domestic {
            code,
            name: record[name].to_owned(),
            province: record[province].to_owned(),
            istat_code: Some(record[istat].to_owned()).filter(|s| !s.is_empty()),
            valid_from: date(&record[from], "DATAISTITUZIONE")?,
            valid_to,
        });
    }
    Ok(places)
}
