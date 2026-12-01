//! Runs the sections of the domain golden corpus (`dataset`, `birthplaces`,
//! `name_search`, `parsing`, `validation`) against the public API (ADR-0009).
//!
//! The corpus lives at `tests/golden/domain.json` in the workspace root and is
//! exported from the PHP package; it is never edited by hand. The repository
//! every case runs against is built from the PHP fixture files in
//! `tests/golden/fixtures/` through the `sources` parsers, and
//! `built_dataset_equals_the_corpus_records` pins the build to the corpus's
//! `dataset` section record by record. The `sources` feature is on for this
//! test through the crate's self-referencing dev-dependency.

use codicefiscale::sources::{Download, SourceFiles, build_dataset};
use std::sync::Arc;

use codicefiscale::{
    BirthPlace, BirthPlaceCode, BirthPlaceDataset, BirthPlaceRepository, CodiceFiscale,
    DefaultBirthDateResolver, InMemoryBirthPlaceRepository, Parser, ValidationError, Validator,
};
use jiff::civil::Date;
use serde_json::{Value, json};

fn corpus() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/golden/domain.json"
    );
    let text = std::fs::read_to_string(path).expect("domain golden corpus is readable");
    let corpus: Value = serde_json::from_str(&text).expect("corpus is valid JSON");
    assert_eq!(corpus["header"]["corpus_format_version"], 1);
    corpus
}

fn section(corpus: &Value, name: &str) -> Vec<Value> {
    let cases = corpus["sections"][name]
        .as_array()
        .unwrap_or_else(|| panic!("section `{name}` is missing"))
        .clone();
    assert!(!cases.is_empty(), "section `{name}` is empty");
    cases
}

fn date(value: &Value) -> Date {
    value
        .as_str()
        .expect("date string")
        .parse()
        .expect("valid date")
}

fn opt_date(value: &Value) -> Option<Date> {
    (!value.is_null()).then(|| date(value))
}

fn str_of(value: &Value) -> String {
    value.as_str().expect("string").to_owned()
}

/// A corpus record to a `BirthPlace`. The corpus writes a missing ISTAT code
/// as `""`; the Rust type uses `None`.
fn place(record: &Value) -> BirthPlace {
    let code = str_of(&record["code"]).parse().expect("valid code");
    let (name, valid_from, valid_to) = (
        str_of(&record["name"]),
        date(&record["valid_from"]),
        opt_date(&record["valid_to"]),
    );
    match record["kind"].as_str().unwrap() {
        "domestic" => BirthPlace::Domestic {
            code,
            name,
            province: str_of(&record["province"]),
            istat_code: Some(str_of(&record["istat_code"])).filter(|s| !s.is_empty()),
            valid_from,
            valid_to,
        },
        "foreign" => BirthPlace::Foreign {
            code,
            name,
            country: str_of(&record["country_code"])
                .parse()
                .expect("valid country"),
            valid_from,
            valid_to,
        },
        other => panic!("unknown kind {other}"),
    }
}

/// A `BirthPlace` back to the corpus's record shape, so cases compare as the
/// PHP package emitted them.
fn record(place: &BirthPlace) -> Value {
    json!({
        "kind": if place.is_domestic() { "domestic" } else { "foreign" },
        "code": place.code().as_str(),
        "name": place.name(),
        "province": place.province(),
        "istat_code": if place.is_domestic() {
            Some(place.istat_code().unwrap_or(""))
        } else {
            None
        },
        "country_code": place.country().map(|c| c.as_str()),
        "valid_from": place.valid_from().to_string(),
        "valid_to": place.valid_to().map(|d| d.to_string()),
    })
}

fn records(places: &[BirthPlace]) -> Vec<Value> {
    places.iter().map(record).collect()
}

/// The dataset the corpus was exported from, rebuilt from the PHP fixtures.
fn built_dataset() -> BirthPlaceDataset {
    let fixture = |name: &str| {
        std::fs::read(format!(
            "{}/../../tests/golden/fixtures/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap_or_else(|e| panic!("fixture {name}: {e}"))
    };
    let (anpr, istat_comuni, maeci, istat_paesi) = (
        fixture("anpr_comuni_sample.csv"),
        fixture("istat_comuni_soppressi_sample.json"),
        fixture("tabella_2_statiesteri_sample.xlsx"),
        fixture("istat_storico_paesi_esteri_sample.json"),
    );
    let downloaded_on = "2026-11-16".parse().unwrap();
    build_dataset(&SourceFiles {
        anpr_comuni: Download {
            content: &anpr,
            downloaded_on,
        },
        istat_suppressed_comuni: Download {
            content: vec![&istat_comuni],
            downloaded_on,
        },
        maeci_stati_esteri: Download {
            content: &maeci,
            downloaded_on,
        },
        istat_historical_countries: Download {
            content: &istat_paesi,
            downloaded_on,
        },
    })
    .expect("the PHP fixtures build a dataset")
}

fn repository() -> InMemoryBirthPlaceRepository {
    built_dataset().into_repository()
}

#[test]
fn dataset_is_faithfully_represented() {
    let corpus = corpus();
    let cases = section(&corpus, "dataset");
    let roundtripped: Vec<Value> = cases.iter().map(|c| record(&place(c))).collect();
    assert_eq!(roundtripped, cases);
}

#[test]
fn built_dataset_equals_the_corpus_records() {
    let corpus = corpus();
    let expected = section(&corpus, "dataset");
    assert_eq!(expected.len(), 848);
    let built: Vec<Value> = built_dataset().places().map(record).collect();
    assert_eq!(built.len(), expected.len(), "record count");
    for (i, (got, want)) in built.iter().zip(&expected).enumerate() {
        assert_eq!(got, want, "record {i}");
    }
}

#[test]
fn dataset_eras_resolve_per_code() {
    let corpus = corpus();
    let repo = repository();
    let cases = section(&corpus, "dataset");
    let mut codes: Vec<&str> = cases.iter().map(|c| c["code"].as_str().unwrap()).collect();
    codes.sort_unstable();
    codes.dedup();
    for code in codes {
        let expected: Vec<&Value> = cases.iter().filter(|c| c["code"] == code).collect();
        let eras = repo.eras(&code.parse().unwrap());
        assert_eq!(eras.len(), expected.len(), "eras of {code}");
    }
}

#[test]
fn birthplaces() {
    let corpus = corpus();
    let repo = repository();
    for case in section(&corpus, "birthplaces") {
        let code: BirthPlaceCode = str_of(&case["code"]).parse().unwrap();
        let birth_date = date(&case["birth_date"]);
        let label = format!("{code} born {birth_date}");

        assert_eq!(
            Value::Array(records(&repo.eras(&code))),
            case["eras"],
            "eras, {label}"
        );
        assert_eq!(
            json!(repo.is_attributable(&code, birth_date)),
            case["attributable"],
            "attributable, {label}"
        );
        assert_eq!(
            repo.attributable_era(&code, birth_date)
                .as_ref()
                .map(record)
                .unwrap_or(Value::Null),
            case["attributable_era"],
            "attributable era, {label}"
        );
        assert_eq!(
            repo.find(&code, birth_date)
                .as_ref()
                .map(record)
                .unwrap_or(Value::Null),
            case["valid_on_birth_date"],
            "valid on birth date, {label}"
        );
    }
}

#[test]
fn name_search() {
    let corpus = corpus();
    let repo = repository();
    for case in section(&corpus, "name_search") {
        let query = case["query"].as_str().unwrap();
        let on = opt_date(&case["on"]);
        let limit = case["limit"].as_u64().map(|n| usize::try_from(n).unwrap());
        assert_eq!(
            Value::Array(records(&repo.search(query, on, limit))),
            case["results"],
            "search {query:?} on {on:?} limit {limit:?}"
        );
    }
}

/// The parser a `parsing` or `validation` case ran with: the default resolver
/// at the case's reference date and maximum age, over the shared repository.
fn parser_for(case: &Value, repository: &Arc<dyn BirthPlaceRepository>) -> Parser {
    let max_age = u32::try_from(case["max_age"].as_u64().expect("max_age")).unwrap();
    Parser::with_resolver(
        Arc::clone(repository),
        DefaultBirthDateResolver::new(date(&case["reference_date"])).with_max_age(max_age),
    )
}

fn shared_repository() -> Arc<dyn BirthPlaceRepository> {
    Arc::new(repository())
}

#[test]
fn parsing() {
    let corpus = corpus();
    let repository = shared_repository();
    let cases = section(&corpus, "parsing");
    assert_eq!(cases.len(), 78);
    for case in &cases {
        let input = case["input"].as_str().unwrap();
        let cf: CodiceFiscale = input
            .parse()
            .unwrap_or_else(|e| panic!("{input:?} is not structurally valid: {e}"));
        let parsed = parser_for(case, &repository).parse(&cf);
        let label = format!("{input} (reference date {})", case["reference_date"]);

        assert_eq!(
            json!(parsed.surname_code()),
            case["surname_code"],
            "surname code, {label}"
        );
        assert_eq!(
            json!(parsed.name_code()),
            case["name_code"],
            "name code, {label}"
        );
        assert_eq!(
            json!(parsed.gender().as_str()),
            case["gender"],
            "gender, {label}"
        );
        assert_eq!(
            json!(parsed.birth_month()),
            case["birth_month"],
            "month, {label}"
        );
        assert_eq!(json!(parsed.birth_day()), case["birth_day"], "day, {label}");
        assert_eq!(
            json!(parsed.birth_place_code().as_str()),
            case["birth_place_code"],
            "birthplace code, {label}"
        );
        assert_eq!(
            json!(parsed.is_omocodia()),
            case["is_omocodia"],
            "omocodia, {label}"
        );
        assert_eq!(
            json!(parsed.possible_birth_years()),
            case["possible_birth_years"],
            "possible years, {label}"
        );
        assert_eq!(
            json!(parsed.birth_date().map(|d| d.to_string())),
            case["birth_date"],
            "birth date, {label}"
        );
        assert_eq!(
            json!(parsed.birth_year()),
            case["birth_year"],
            "birth year, {label}"
        );
        assert_eq!(
            parsed.birth_place().map(record).unwrap_or(Value::Null),
            case["birth_place"],
            "birthplace, {label}"
        );
    }
}

#[test]
fn validation() {
    let corpus = corpus();
    let mapping = &corpus["header"]["validation_error_mapping"];
    // PHP's `birth_place_not_valid_on_date` is `birth_place_not_attributable`.
    assert_eq!(
        mapping["birth_place_not_valid_on_date"],
        ValidationError::BirthPlaceNotAttributable.as_str()
    );
    let repository = shared_repository();
    let cases = section(&corpus, "validation");
    assert_eq!(cases.len(), 42);
    for case in &cases {
        let input = case["input"].as_str().unwrap();
        let validator = Validator::with_parser(parser_for(case, &repository));
        let result = validator.validate(input);

        let errors: Vec<&str> = result.errors().iter().map(|e| e.as_str()).collect();
        let expected: Vec<&str> = case["errors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                mapping[e.as_str().unwrap()]
                    .as_str()
                    .unwrap_or_else(|| e.as_str().unwrap())
            })
            .collect();
        let label = format!("{input:?} (reference date {})", case["reference_date"]);
        assert_eq!(errors, expected, "errors, {label}");
        assert_eq!(json!(result.is_valid()), case["valid"], "valid, {label}");
    }
}
