//! Hand-ported PHP importer tests (`MunicipalityCsvImporterTest`,
//! `IstatSuppressedMunicipalityJsonImporterTest`,
//! `ForeignCountryXlsxImporterTest`, `IstatForeignCountryJsonImporterTest`,
//! `RetiredBirthPlacesTest`, and the priority rules of `UpdatePlacesCommand`)
//! run through the public API of the `sources` feature. The PHP tests assert
//! on database rows; these assert on the parsed or merged records.

use codicefiscale::sources::{
    ANPR_COMUNI, Download, ISTAT_HISTORICAL_COUNTRIES, ISTAT_SUPPRESSED_COMUNI, MAECI_STATI_ESTERI,
    PHP_PARITY_VERSION, SourceFiles, build_dataset, parse_anpr_comuni,
    parse_istat_historical_countries, parse_istat_suppressed_comuni, parse_maeci_stati_esteri,
    retired_birth_places,
};
use codicefiscale::{BirthPlace, BirthPlaceCode, CountryCode};
use jiff::civil::{Date, date};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/golden/fixtures/");

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}{name}")).expect("fixture is readable")
}

fn code(s: &str) -> BirthPlaceCode {
    s.parse().unwrap()
}

fn with_code<'a>(places: &'a [BirthPlace], c: &str) -> Vec<&'a BirthPlace> {
    places.iter().filter(|p| p.code().as_str() == c).collect()
}

fn domestic(p: &BirthPlace) -> (&str, &str, Option<&str>, Date, Option<Date>) {
    (
        p.name(),
        p.province().unwrap(),
        p.istat_code(),
        p.valid_from(),
        p.valid_to(),
    )
}

mod anpr_comuni {
    use super::*;

    #[test]
    fn imports_the_abbadia_cerreto_and_roma_fixture_rows() {
        let places = parse_anpr_comuni(&fixture("anpr_comuni_sample.csv")).unwrap();
        assert_eq!(places.len(), 3);

        // DATACESSAZIONE is inclusive in the source, valid_to is exclusive.
        let milano = with_code(&places, "A004");
        assert_eq!(
            domestic(milano[0]),
            (
                "ABBADIA CERRETO",
                "MI",
                Some("015001"),
                date(1861, 3, 17),
                Some(date(1992, 4, 16))
            )
        );
        // "9999-12-31" (still active) is open-ended.
        assert_eq!(milano[1].province(), Some("LO"));
        assert_eq!(milano[1].valid_from(), date(1992, 4, 16));
        assert_eq!(milano[1].valid_to(), None);

        let roma = with_code(&places, "H501");
        assert_eq!(roma[0].name(), "ROMA");
        assert_eq!(roma[0].valid_to(), None);
        assert!(roma[0].code() == &code("H501"));
    }

    #[test]
    fn skips_the_nd_placeholder_code() {
        let csv = std::str::from_utf8(&fixture("anpr_comuni_sample.csv"))
            .unwrap()
            .to_owned()
            + "9001,\"1861-03-17\",\"1928-05-06\",\"022999\",\"ND\",\"SENALE\",\"SENALE\",\"\",\"\",22,\"022\",\"04\",\"\",\"C\",\"TN\",\"\",\"2016-06-17\",\"\"\n";
        let places = parse_anpr_comuni(csv.as_bytes()).unwrap();
        assert_eq!(places.len(), 3);
        assert!(places.iter().all(|p| p.name() != "SENALE"));
    }

    #[test]
    fn rejects_a_row_with_the_wrong_number_of_columns() {
        let mut csv = String::from_utf8(fixture("anpr_comuni_sample.csv")).unwrap();
        csv.push_str("1,\"1861-03-17\"\n");
        assert!(parse_anpr_comuni(csv.as_bytes()).is_err());
    }
}

mod istat_suppressed_comuni {
    use super::*;

    fn report() -> Vec<BirthPlace> {
        parse_istat_suppressed_comuni([fixture("istat_comuni_soppressi_sample.json")]).unwrap()
    }

    #[test]
    fn a_suppressed_comune_has_one_era_ending_when_the_suppression_took_effect() {
        let places = report();
        let agliate = with_code(&places, "A073");
        assert_eq!(agliate.len(), 1);
        assert_eq!(
            domestic(agliate[0]),
            (
                "Agliate",
                "MI",
                Some("015802"),
                date(1861, 3, 17),
                Some(date(1869, 4, 1))
            )
        );
    }

    #[test]
    fn a_comune_split_between_two_successors_is_imported_once() {
        let places = report();
        // 506 rows in the fixture, 490 distinct codes.
        assert_eq!(places.len(), 490);
        assert_eq!(with_code(&places, "A156").len(), 1);
    }

    #[test]
    fn a_row_whose_cadastral_code_is_not_a_birthplace_code_is_skipped() {
        let json = String::from_utf8(fixture("istat_comuni_soppressi_sample.json"))
            .unwrap()
            .replace("\"COD_CATASTO\":\"A073\"", "\"COD_CATASTO\":\"ND\"");
        let places = parse_istat_suppressed_comuni([json]).unwrap();
        assert_eq!(places.len(), 489);
        assert!(with_code(&places, "A073").is_empty());
    }

    #[test]
    fn a_payload_without_a_resultset_array_is_rejected() {
        let error = parse_istat_suppressed_comuni([r#"{"error":"timeout"}"#]).unwrap_err();
        assert!(error.reason.contains("resultset"), "{error}");
    }

    #[test]
    fn several_pages_are_read_as_one_report_and_the_first_row_of_a_code_wins() {
        let row = |code: &str, name: &str, date: &str| {
            format!(
                r#"{{"COMUNE":"{name}","COD_CATASTO":"{code}","SIGLA_UTS":"MI","PRO_COM_T":"015802","DATA_INIZIO_AMMINISTRATIVA":"{date}T00:00:00Z"}}"#
            )
        };
        let page = |rows: &[String]| format!(r#"{{"resultset":[{}]}}"#, rows.join(","));
        let places = parse_istat_suppressed_comuni([
            page(&[row("A073", "Agliate", "1869-04-01")]),
            page(&[
                row("A073", "Altro", "1900-01-01"),
                row("A156", "Albiano", "1870-01-01"),
            ]),
        ])
        .unwrap();
        let names: Vec<_> = places
            .iter()
            .map(|p| (p.code().as_str(), p.name()))
            .collect();
        assert_eq!(names, [("A073", "Agliate"), ("A156", "Albiano")]);
    }

    #[test]
    fn fields_are_trimmed_of_whitespace_including_non_breaking_spaces() {
        let json = r#"{"resultset":[{"COMUNE":"\u00a0Agliate ","COD_CATASTO":"A073\u00a0","SIGLA_UTS":"MI","PRO_COM_T":"015802","DATA_INIZIO_AMMINISTRATIVA":"1869-04-01T00:00:00Z"}]}"#;
        let places = parse_istat_suppressed_comuni([json]).unwrap();
        assert_eq!(places[0].name(), "Agliate");
        assert_eq!(places[0].code().as_str(), "A073");
    }
}

fn foreign(p: &BirthPlace) -> (&str, &str, Date, Option<Date>) {
    (
        p.name(),
        p.country().map(CountryCode::as_str).unwrap(),
        p.valid_from(),
        p.valid_to(),
    )
}

mod istat_historical_countries {
    use super::*;

    fn report() -> String {
        String::from_utf8(fixture("istat_storico_paesi_esteri_sample.json")).unwrap()
    }

    #[test]
    fn a_current_territory_has_a_maximally_wide_era() {
        let countries = parse_istat_historical_countries(report().as_bytes()).unwrap();
        // Gibilterra, a territory MAECI has no CODAT for.
        let gibraltar = with_code(&countries.current, "Z113");
        assert_eq!(
            foreign(gibraltar[0]),
            ("Gibilterra", "GIB", date(1900, 1, 1), None)
        );
    }

    #[test]
    fn current_rows_leave_out_every_historical_row() {
        let countries = parse_istat_historical_countries(report().as_bytes()).unwrap();
        assert_eq!(countries.current.len(), 232);
        assert!(with_code(&countries.current, "Z135").is_empty());
        assert!(with_code(&countries.current, "Z501").is_empty());
    }

    #[test]
    fn historical_rows_are_only_the_ceased_states_and_territories() {
        let countries = parse_istat_historical_countries(report().as_bytes()).unwrap();
        let pairs: Vec<_> = countries
            .historical
            .iter()
            .map(|p| (p.code().as_str(), p.country().unwrap().as_str()))
            .collect();
        let mut sorted = pairs.clone();
        sorted.sort_unstable();
        assert_eq!(
            sorted,
            [
                ("Z105", "CSK"),
                ("Z111", "DDR"),
                ("Z118", "YUG"),
                ("Z135", "SUN"),
                ("Z157", "SCG"),
                ("Z250", "YMD"),
                ("Z501", "ANT"),
            ]
        );
        assert_eq!(
            with_code(&countries.historical, "Z135")[0].name(),
            "Unione Sovietica"
        );
    }

    #[test]
    fn rows_with_a_malformed_code_or_no_iso_alpha3_are_skipped() {
        let json = report()
            .replace("\"COD_AT\":\"Z113\"", "\"COD_AT\":\"ND\"")
            .replace("\"ISO_3166_ALPHA3\":\"GRL\"", "\"ISO_3166_ALPHA3\":\"\"");
        let countries = parse_istat_historical_countries(json.as_bytes()).unwrap();
        assert_eq!(countries.current.len(), 230);
        assert!(with_code(&countries.current, "Z113").is_empty());
        assert!(with_code(&countries.current, "Z402").is_empty());
    }

    #[test]
    fn a_code_with_a_trailing_non_breaking_space_still_parses() {
        // Z501's COD_AT carries one in the real report.
        let countries = parse_istat_historical_countries(report().as_bytes()).unwrap();
        assert_eq!(
            with_code(&countries.historical, "Z501")[0].name(),
            "Antille olandesi"
        );
    }
}

/// Builds a minimal one-sheet XLSX (stored, uncompressed zip, inline strings)
/// so tests can corrupt individual cells of the MAECI table, as the PHP tests
/// do by editing the real file's shared strings.
mod xlsx {
    pub fn minimal(rows: &[Vec<&str>]) -> Vec<u8> {
        let column = |i: usize| char::from(b'A' + u8::try_from(i).unwrap());
        let mut sheet = String::from(
            r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
        );
        for (r, row) in rows.iter().enumerate() {
            sheet.push_str(&format!(r#"<row r="{}">"#, r + 1));
            for (c, text) in row.iter().enumerate() {
                sheet.push_str(&format!(
                    r#"<c r="{}{}" t="inlineStr"><is><t>{text}</t></is></c>"#,
                    column(c),
                    r + 1
                ));
            }
            sheet.push_str("</row>");
        }
        sheet.push_str("</sheetData></worksheet>");
        zip_stored(&[
            (
                "[Content_Types].xml",
                r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
            ),
            (
                "_rels/.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
            ),
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            ("xl/worksheets/sheet1.xml", &sheet),
        ])
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = !0u32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    fn zip_stored(files: &[(&str, &str)]) -> Vec<u8> {
        let (mut out, mut central) = (Vec::new(), Vec::new());
        for (name, content) in files {
            let (offset, crc) = (out.len() as u32, crc32(content.as_bytes()));
            let (size, name_len) = (content.len() as u32, name.len() as u16);
            let mut common = Vec::new();
            common.extend([20u16, 0, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()));
            common.extend(crc.to_le_bytes());
            common.extend(size.to_le_bytes());
            common.extend(size.to_le_bytes());
            common.extend(name_len.to_le_bytes());
            common.extend(0u16.to_le_bytes());
            out.extend(0x0403_4b50u32.to_le_bytes());
            out.extend(&common);
            out.extend(name.as_bytes());
            out.extend(content.as_bytes());
            central.extend(0x0201_4b50u32.to_le_bytes());
            central.extend(20u16.to_le_bytes());
            central.extend(&common);
            central.extend([0u8; 10]);
            central.extend(offset.to_le_bytes());
            central.extend(name.as_bytes());
        }
        let (central_offset, central_len) = (out.len() as u32, central.len() as u32);
        let count = files.len() as u16;
        out.extend(central);
        out.extend(0x0605_4b50u32.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend(count.to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend(central_len.to_le_bytes());
        out.extend(central_offset.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out
    }
}

mod maeci_stati_esteri {
    use super::*;

    const HEADER: [&str; 6] = [
        "DENOMINAZIONE",
        "DATAINIZIOVALIDITA",
        "DATAFINEVALIDITA",
        "CODISO3166_1_ALPHA3",
        "CODAT",
        "TIPO",
    ];

    fn row<'a>(name: &'a str, iso: &'a str, code: &'a str) -> Vec<&'a str> {
        vec![
            name,
            "01/01/1900 00:00:00",
            "31/12/9999 00:00:00",
            iso,
            code,
            "STATO",
        ]
    }

    #[test]
    fn imports_the_real_fixture_mapping_codat_and_the_iso_alpha3_code() {
        let places =
            parse_maeci_stati_esteri(&fixture("tabella_2_statiesteri_sample.xlsx")).unwrap();
        // 238 rows, 29 of them without a CODAT (or Italy itself).
        assert_eq!(places.len(), 209);
        let usa = with_code(&places, "Z404");
        assert_eq!(
            foreign(usa[0]),
            ("STATI UNITI D'AMERICA", "USA", date(1900, 1, 1), None)
        );
    }

    #[test]
    fn a_finite_end_date_is_kept_and_the_year_9999_sentinel_is_open_ended() {
        let rows = vec![
            HEADER.to_vec(),
            row("ALFA", "AAA", "Z900"),
            vec![
                "BETA",
                "01/01/1900 00:00:00",
                "31/12/1999 00:00:00",
                "BBB",
                "Z901",
                "STATO",
            ],
        ];
        let places = parse_maeci_stati_esteri(&xlsx::minimal(&rows)).unwrap();
        assert_eq!(places[0].valid_to(), None);
        assert_eq!(places[1].valid_to(), Some(date(1999, 12, 31)));
    }

    #[test]
    fn rows_with_a_malformed_codat_or_iso_code_are_skipped() {
        let rows = vec![
            HEADER.to_vec(),
            row("STATI UNITI", "USA", "ND"),
            row("SENZA CODICE", "AAA", ""),
            row("SENZA ISO", "", "Z902"),
            row("GIUSTO", "GGG", "Z903"),
        ];
        let places = parse_maeci_stati_esteri(&xlsx::minimal(&rows)).unwrap();
        assert_eq!(places.len(), 1);
        assert_eq!(places[0].code().as_str(), "Z903");
    }

    #[test]
    fn a_row_shorter_than_the_header_is_padded() {
        let rows = vec![HEADER.to_vec(), vec!["CORTO", "01/01/1900 00:00:00"]];
        assert!(
            parse_maeci_stati_esteri(&xlsx::minimal(&rows))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn something_that_is_not_an_xlsx_is_rejected() {
        assert!(parse_maeci_stati_esteri(b"not a zip").is_err());
    }
}

mod retired_birth_places {
    use super::*;

    fn kinds() -> (Vec<BirthPlace>, Vec<BirthPlace>) {
        retired_birth_places()
            .into_iter()
            .partition(BirthPlace::is_domestic)
    }

    #[test]
    fn a_retired_code_of_a_country_that_still_exists_carries_its_current_iso_code() {
        let (_, foreign_places) = kinds();
        let georgia = with_code(&foreign_places, "Z136");
        assert_eq!(foreign(georgia[0]).0, "GEORGIA");
        assert_eq!(foreign(georgia[0]).1, "GEO");
    }

    #[test]
    fn a_ceased_entity_carries_its_own_former_iso_code() {
        let (_, f) = kinds();
        assert_eq!(foreign(with_code(&f, "Z245")[0]).1, "VDR");
        assert_eq!(foreign(with_code(&f, "Z517")[0]).1, "PCZ");
        assert_eq!(foreign(with_code(&f, "Z346")[0]).1, "AFI");
    }

    #[test]
    fn a_territory_with_no_iso_code_carries_that_of_the_state_it_belongs_to() {
        let (_, f) = kinds();
        assert_eq!(foreign(with_code(&f, "Z800")[0]).0, "DIPENDENZE CANADESI");
        assert_eq!(foreign(with_code(&f, "Z800")[0]).1, "CAN");
        assert_eq!(foreign(with_code(&f, "Z238")[0]).1, "JPN");
        assert_eq!(foreign(with_code(&f, "Z201")[0]).1, "YEM");
    }

    #[test]
    fn every_foreign_code_has_one_maximally_wide_era_and_is_listed_once() {
        let (_, f) = kinds();
        assert_eq!(f.len(), 45);
        let mut codes: Vec<_> = f.iter().map(|p| p.code().as_str()).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), 45);
        for place in &f {
            assert_eq!(
                (place.valid_from(), place.valid_to()),
                (date(1900, 1, 1), None)
            );
        }
    }

    #[test]
    fn the_domestic_list_holds_70_codes_each_once() {
        let (d, _) = kinds();
        let mut codes: Vec<_> = d.iter().map(|p| p.code().as_str()).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), 70);
        assert_eq!(d.len(), 70);
        for c in ["M215", "M252", "D178", "M310", "B930", "I055"] {
            assert!(codes.contains(&c), "{c}");
        }
    }

    #[test]
    fn every_domestic_code_has_one_maximally_wide_era_a_province_and_no_istat_code() {
        let (d, _) = kinds();
        for place in &d {
            let (name, province, istat, from, to) = domestic(place);
            assert_eq!((from, to, istat), (date(1861, 3, 17), None, None));
            assert_eq!(province.len(), 2);
            assert!(province.bytes().all(|b| b.is_ascii_uppercase()));
            assert!(!name.is_empty());
        }
    }

    #[test]
    fn d178_is_crodo_mozzio_not_the_crognaleto_2_3_1_named_it() {
        let (d, _) = kinds();
        let d178 = with_code(&d, "D178");
        assert_eq!(
            (d178[0].name(), d178[0].province()),
            ("CRODO MOZZIO", Some("VB"))
        );
    }

    #[test]
    fn a_domestic_code_takes_the_source_province_else_todays_else_the_historical_one() {
        let (d, _) = kinds();
        let province = |c: &str| with_code(&d, c)[0].province().unwrap();
        for (c, p) in [
            ("B930", "GO"),
            ("G380", "PL"),
            ("M306", "BZ"),
            ("M219", "SS"),
            ("M222", "CN"),
            ("M215", "TN"),
            ("M224", "CR"),
            ("D687", "PV"),
            ("F554", "PU"),
            ("I366", "IM"),
            ("M293", "FU"),
            ("M296", "PL"),
            ("M310", "ZA"),
            ("H993", "PL"),
        ] {
            assert_eq!(province(c), p, "{c}");
        }
    }

    #[test]
    fn no_code_is_on_both_lists() {
        let (d, f) = kinds();
        assert!(
            d.iter()
                .all(|p| with_code(&f, p.code().as_str()).is_empty())
        );
    }
}

mod dataset_build {
    use super::*;

    const DATES: [Date; 4] = [
        date(2026, 11, 16),
        date(2026, 11, 17),
        date(2026, 11, 18),
        date(2026, 11, 19),
    ];

    fn download<T>(content: T, i: usize) -> Download<T> {
        Download {
            content,
            downloaded_on: DATES[i],
        }
    }

    fn build(
        anpr: &[u8],
        istat_suppressed: &[u8],
        maeci: &[u8],
        istat_countries: &[u8],
    ) -> Vec<BirthPlace> {
        build_dataset(&SourceFiles {
            anpr_comuni: download(anpr, 0),
            istat_suppressed_comuni: download(vec![istat_suppressed], 1),
            maeci_stati_esteri: download(maeci, 2),
            istat_historical_countries: download(istat_countries, 3),
        })
        .unwrap()
        .places()
        .cloned()
        .collect()
    }

    fn from_fixtures() -> Vec<BirthPlace> {
        build(
            &fixture("anpr_comuni_sample.csv"),
            &fixture("istat_comuni_soppressi_sample.json"),
            &fixture("tabella_2_statiesteri_sample.xlsx"),
            &fixture("istat_storico_paesi_esteri_sample.json"),
        )
    }

    #[test]
    fn the_header_records_each_source_download_date_and_the_parity_version() {
        let dataset = build_dataset(&SourceFiles {
            anpr_comuni: download(&fixture("anpr_comuni_sample.csv")[..], 0),
            istat_suppressed_comuni: download(
                vec![&fixture("istat_comuni_soppressi_sample.json")[..]],
                1,
            ),
            maeci_stati_esteri: download(&fixture("tabella_2_statiesteri_sample.xlsx")[..], 2),
            istat_historical_countries: download(
                &fixture("istat_storico_paesi_esteri_sample.json")[..],
                3,
            ),
        })
        .unwrap();
        let sources = &dataset.header().sources;
        assert_eq!(sources.len(), 4);
        assert_eq!(sources[ANPR_COMUNI], DATES[0]);
        assert_eq!(sources[ISTAT_SUPPRESSED_COMUNI], DATES[1]);
        assert_eq!(sources[MAECI_STATI_ESTERI], DATES[2]);
        assert_eq!(sources[ISTAT_HISTORICAL_COUNTRIES], DATES[3]);
        assert_eq!(dataset.header().php_parity_version, PHP_PARITY_VERSION);
        // The parity version is the PHP release the golden corpus was exported from.
        let corpus: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/golden/domain.json"
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            PHP_PARITY_VERSION,
            corpus["header"]["package_version"].as_str().unwrap()
        );
    }

    #[test]
    fn z501_stays_antille_olandesi_not_the_aruba_maeci_reassigned_it_to() {
        let places = from_fixtures();
        let z501 = with_code(&places, "Z501");
        assert_eq!(z501.len(), 1);
        assert_eq!(
            foreign(z501[0]),
            ("Antille olandesi", "ANT", date(1900, 1, 1), None)
        );
    }

    #[test]
    fn maeci_keeps_every_other_code_it_shares_with_istat() {
        let places = from_fixtures();
        assert_eq!(
            foreign(with_code(&places, "Z404")[0]).0,
            "STATI UNITI D'AMERICA"
        );
        // ISTAT fills a code MAECI lacks.
        assert_eq!(foreign(with_code(&places, "Z113")[0]).0, "Gibilterra");
        // ISTAT keeps a ceased state MAECI dropped.
        assert_eq!(foreign(with_code(&places, "Z135")[0]).1, "SUN");
    }

    #[test]
    fn maeci_beats_istat_current_but_istat_historical_beats_maeci() {
        let rows = vec![
            vec![
                "DENOMINAZIONE",
                "DATAINIZIOVALIDITA",
                "DATAFINEVALIDITA",
                "CODISO3166_1_ALPHA3",
                "CODAT",
            ],
            vec![
                "NOME MAECI",
                "01/01/1900 00:00:00",
                "31/12/9999 00:00:00",
                "GIB",
                "Z113",
            ],
            vec![
                "NOME MAECI DEL 135",
                "01/01/1900 00:00:00",
                "31/12/9999 00:00:00",
                "RUS",
                "Z135",
            ],
        ];
        let places = build(
            &fixture("anpr_comuni_sample.csv"),
            &fixture("istat_comuni_soppressi_sample.json"),
            &xlsx::minimal(&rows),
            &fixture("istat_storico_paesi_esteri_sample.json"),
        );
        assert_eq!(foreign(with_code(&places, "Z113")[0]).0, "NOME MAECI");
        assert_eq!(foreign(with_code(&places, "Z135")[0]).0, "Unione Sovietica");
    }

    #[test]
    fn a_source_wins_over_the_retired_foreign_list() {
        let rows = vec![
            vec![
                "DENOMINAZIONE",
                "DATAINIZIOVALIDITA",
                "DATAFINEVALIDITA",
                "CODISO3166_1_ALPHA3",
                "CODAT",
            ],
            vec![
                "GEORGIA DELLA FONTE",
                "01/01/1900 00:00:00",
                "31/12/9999 00:00:00",
                "GEO",
                "Z136",
            ],
        ];
        let places = build(
            &fixture("anpr_comuni_sample.csv"),
            &fixture("istat_comuni_soppressi_sample.json"),
            &xlsx::minimal(&rows),
            br#"{"resultset":[]}"#,
        );
        let z136 = with_code(&places, "Z136");
        assert_eq!(z136.len(), 1);
        assert_eq!(z136[0].name(), "GEORGIA DELLA FONTE");
    }

    #[test]
    fn anpr_wins_a_code_outright_over_istat_suppressed_comuni() {
        // ANPR carries A073 with an era of its own, and H837 as in the PHP test.
        let anpr = String::from_utf8(fixture("anpr_comuni_sample.csv")).unwrap()
            + "1,\"1862-01-01\",\"1869-03-31\",\"015802\",\"A073\",\"AGLIATE\",\"AGLIATE\",\"\",\"\",15,\"015\",\"03\",\"\",\"C\",\"MI\",\"\",\"2016-06-17\",\"\"\n"
            + "2,\"1948-03-14\",\"1974-09-17\",\"021081\",\"H837\",\"SAN FELICE\",\"SAN FELICE\",\"\",\"\",21,\"021\",\"04\",\"\",\"C\",\"BZ\",\"\",\"2016-06-17\",\"\"\n";
        let places = build(
            anpr.as_bytes(),
            &fixture("istat_comuni_soppressi_sample.json"),
            &fixture("tabella_2_statiesteri_sample.xlsx"),
            &fixture("istat_storico_paesi_esteri_sample.json"),
        );
        let agliate = with_code(&places, "A073");
        assert_eq!(agliate.len(), 1);
        assert_eq!(agliate[0].name(), "AGLIATE");
        assert_eq!(agliate[0].valid_from(), date(1862, 1, 1));
        let felice = with_code(&places, "H837");
        assert_eq!(felice.len(), 1);
        assert_eq!(felice[0].name(), "SAN FELICE");
    }

    #[test]
    fn istat_suppressed_comuni_fill_only_the_codes_anpr_lacks() {
        let places = from_fixtures();
        let agliate = with_code(&places, "A073");
        assert_eq!(agliate.len(), 1);
        assert_eq!(agliate[0].valid_to(), Some(date(1869, 4, 1)));
    }

    #[test]
    fn a_source_wins_over_the_retired_domestic_list_and_the_list_fills_the_rest() {
        let anpr = String::from_utf8(fixture("anpr_comuni_sample.csv")).unwrap()
            + "1,\"1861-03-17\",\"9999-12-31\",\"031001\",\"B930\",\"CA SANTO\",\"\",\"\",\"\",31,\"031\",\"06\",\"\",\"A\",\"GO\",\"\",\"2016-06-17\",\"\"\n";
        let places = build(
            anpr.as_bytes(),
            &fixture("istat_comuni_soppressi_sample.json"),
            &fixture("tabella_2_statiesteri_sample.xlsx"),
            &fixture("istat_storico_paesi_esteri_sample.json"),
        );
        let b930 = with_code(&places, "B930");
        assert_eq!(b930.len(), 1);
        assert_eq!(b930[0].name(), "CA SANTO");
        // Carried by no source: always added.
        assert_eq!(with_code(&places, "M215").len(), 1);
    }

    #[test]
    fn a_failing_source_fails_the_build_with_its_name() {
        let error = build_dataset(&SourceFiles {
            anpr_comuni: download(&b"not,a,comuni\n"[..], 0),
            istat_suppressed_comuni: download(vec![], 1),
            maeci_stati_esteri: download(&b""[..], 2),
            istat_historical_countries: download(&b"{}"[..], 3),
        })
        .unwrap_err();
        assert_eq!(error.source_name, ANPR_COMUNI);
    }
}
