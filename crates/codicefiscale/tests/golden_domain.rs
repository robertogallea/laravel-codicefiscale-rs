//! Runs the sections of the domain golden corpus (`dataset`, `birthplaces`,
//! `name_search`, `parsing`, `validation`, `generation`, `matching`) against the public API (ADR-0009).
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
    DefaultBirthDateResolver, Gender, GenerationError, Generator, InMemoryBirthPlaceRepository,
    Matcher, Parser, PartialPerson, PersonField, ValidationError, Validator,
};
use jiff::ToSpan;
use jiff::civil::{Date, date as civil_date};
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
    // PHP emits its own `ValidationError` values (no renaming since 3.3).
    assert!(corpus["header"].get("validation_error_mapping").is_none());
    assert_eq!(
        corpus["header"]["validation_error_names"],
        json!([
            ValidationError::InvalidFormat.as_str(),
            ValidationError::InvalidChecksum.as_str(),
            ValidationError::InvalidDate.as_str(),
            ValidationError::UnknownBirthPlace.as_str(),
            ValidationError::BirthPlaceNotAttributable.as_str(),
        ])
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
            .map(|e| e.as_str().unwrap())
            .collect();
        let label = format!("{input:?} (reference date {})", case["reference_date"]);
        assert_eq!(errors, expected, "errors, {label}");
        assert_eq!(json!(result.is_valid()), case["valid"], "valid, {label}");
    }
}

fn gender_of(value: &Value) -> Gender {
    match value.as_str().expect("gender string") {
        "M" => Gender::Male,
        "F" => Gender::Female,
        other => panic!("unknown gender {other}"),
    }
}

#[test]
fn generation() {
    let corpus = corpus();
    let cases = section(&corpus, "generation");
    assert_eq!(cases.len(), 59);
    let generator = Generator::new();
    let (mut generated, mut rejected) = (0, 0);
    for case in &cases {
        let result = generator.generate_from_parts(
            case["first_name"].as_str().unwrap(),
            case["last_name"].as_str().unwrap(),
            date_of(&case["birth_date"]),
            gender_of(&case["gender"]),
            case["birth_place"].as_str().unwrap(),
        );
        let label = format!("{case}");
        match (case["code"].as_str(), case["error"].as_str()) {
            (Some(code), None) => {
                assert_eq!(result.expect(&label).as_str(), code, "{label}");
                generated += 1;
            }
            (None, Some("InvalidBirthPlaceCodeException")) => {
                assert!(
                    matches!(result, Err(GenerationError::InvalidBirthPlaceCode(_))),
                    "{label}"
                );
                rejected += 1;
            }
            other => panic!("unexpected corpus case {other:?}"),
        }
    }
    assert_eq!((generated, rejected), (53, 6));
}

/// The corpus's PHP `DateTimeImmutable` lets a day overflow its month
/// (`1995-04-31` is 1995-05-01); `jiff` civil dates cannot, so that
/// overflow is reproduced here before the date reaches the Rust API.
fn date_of(value: &Value) -> Date {
    let text = value.as_str().expect("date string");
    if let Ok(date) = text.parse() {
        return date;
    }
    let mut parts = text.splitn(3, '-').map(|p| p.parse::<i32>().unwrap());
    let (y, m, d) = (
        parts.next().unwrap(),
        parts.next().unwrap(),
        parts.next().unwrap(),
    );
    civil_date(i16::try_from(y).unwrap(), i8::try_from(m).unwrap(), 1)
        .checked_add((i64::from(d) - 1).days())
        .expect("overflowed date")
}

/// The fixture repository plus, for each of `codes` it does not know (the
/// sample fixtures lack e.g. `F205`), a synthetic open-ended domestic era, so
/// the validator is judging structure and dates rather than the sample's gaps.
fn repository_covering<'a>(
    codes: impl IntoIterator<Item = &'a str>,
) -> Arc<dyn BirthPlaceRepository> {
    let known = repository();
    let mut places: Vec<BirthPlace> = built_dataset().places().cloned().collect();
    let mut added: Vec<&str> = Vec::new();
    for code in codes {
        let parsed: BirthPlaceCode = code.parse().unwrap();
        if known.eras(&parsed).is_empty() && !added.contains(&code) {
            added.push(code);
            places.push(BirthPlace::Domestic {
                code: parsed,
                name: "SYNTHETIC".to_owned(),
                province: "XX".to_owned(),
                istat_code: None,
                valid_from: civil_date(1861, 3, 17),
                valid_to: None,
            });
        }
    }
    Arc::new(InMemoryBirthPlaceRepository::new(places))
}

#[test]
fn every_generated_corpus_code_passes_the_validator() {
    let corpus = corpus();
    let cases = section(&corpus, "generation");
    let repository = repository_covering(
        cases
            .iter()
            .filter_map(|c| c["code"].as_str().map(|code| &code[11..15])),
    );
    let mut checked = 0;
    for case in &cases {
        let Some(code) = case["code"].as_str() else {
            continue;
        };
        // A reference date a day after the birth, so the code is valid on it.
        let born = date_of(&case["birth_date"]);
        let validator = Validator::new(Arc::clone(&repository), born.tomorrow().unwrap());
        let result = validator.validate(code);
        assert!(result.is_valid(), "{code}: {:?}", result.errors());
        checked += 1;
    }
    assert_eq!(checked, 53);
}

#[test]
fn generated_persons_validate_parse_back_and_match() {
    let places = ["H501", "F205", "A004", "Z404", "Z135", "M215"];
    let repository = repository_covering(places);
    let generator = Generator::new();
    let names = [
        ("Mario", "Rossi"),
        ("Anna Maria", "Dell'Acqua"),
        ("Nicolò", "D'Angelo"),
        ("Io", "Fo"),
        ("Zoë", "Müller"),
    ];
    let mut count = 0;
    for year in (1930..=2025).step_by(5) {
        for (month, day) in [(1, 1), (2, 28), (6, 15), (12, 31)] {
            let born = civil_date(year, month, day);
            for (first, last) in names {
                for place in places {
                    for gender in [Gender::Male, Gender::Female] {
                        let reference = born.checked_add(10.days()).unwrap();
                        let cf = generator
                            .generate_from_parts(first, last, born, gender, place)
                            .unwrap();
                        let ctx = format!("{first} {last} {born} {place} {gender}: {cf}");

                        let validator = Validator::new(Arc::clone(&repository), reference);
                        let result = validator.validate(cf.as_str());
                        assert!(result.is_valid(), "{ctx}: {:?}", result.errors());

                        let parsed = validator.parser().parse(&cf);
                        assert_eq!(parsed.birth_date(), Some(born), "{ctx}");
                        assert_eq!(parsed.gender(), gender, "{ctx}");
                        assert_eq!(parsed.birth_place_code().as_str(), place, "{ctx}");

                        let person = PartialPerson::new()
                            .first_name(first)
                            .last_name(last)
                            .birth_date(born)
                            .birth_place(place.parse().unwrap())
                            .gender(gender);
                        let matched =
                            Matcher::with_parser(validator.parser().clone()).compare(&cf, person);
                        assert!(matched.matches() && matched.skipped().is_empty(), "{ctx}");
                        count += 1;
                    }
                }
            }
        }
    }
    assert_eq!(count, 20 * 4 * 5 * 6 * 2);
}

#[test]
fn matching() {
    let corpus = corpus();
    let repository = shared_repository();
    let cases = section(&corpus, "matching");
    assert_eq!(cases.len(), 36);
    fn names(value: &Value) -> Vec<&str> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect()
    }
    for case in &cases {
        let input = case["input"].as_str().unwrap();
        let cf: CodiceFiscale = input.parse().unwrap();
        let p = &case["person"];
        let mut person = PartialPerson::new();
        if let Some(v) = p["first_name"].as_str() {
            person = person.first_name(v);
        }
        if let Some(v) = p["last_name"].as_str() {
            person = person.last_name(v);
        }
        if !p["birth_date"].is_null() {
            person = person.birth_date(date_of(&p["birth_date"]));
        }
        if let Some(v) = p["birth_place"].as_str() {
            person = person.birth_place(v.parse().unwrap());
        }
        if !p["gender"].is_null() {
            person = person.gender(gender_of(&p["gender"]));
        }
        let parser = Parser::new(Arc::clone(&repository), date_of(&case["reference_date"]));
        let result = Matcher::with_parser(parser).compare(&cf, person);

        let label = format!("{input} {p}");
        let as_names = |fields: &[PersonField]| -> Vec<&'static str> {
            fields.iter().map(|f| f.as_str()).collect()
        };
        assert_eq!(
            as_names(result.matched()),
            names(&case["matched"]),
            "matched, {label}"
        );
        assert_eq!(
            as_names(result.mismatched()),
            names(&case["mismatched"]),
            "mismatched, {label}"
        );
        assert_eq!(
            as_names(result.skipped()),
            names(&case["skipped"]),
            "skipped, {label}"
        );
        assert_eq!(json!(result.matches()), case["matches"], "matches, {label}");
    }
}
