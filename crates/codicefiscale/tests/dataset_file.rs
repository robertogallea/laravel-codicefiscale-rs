//! The versioned birthplace dataset file (ADR-0014).

use std::collections::BTreeMap;
use std::path::PathBuf;

use codicefiscale::{
    BirthPlace, BirthPlaceCode, BirthPlaceDataset, BirthPlaceRepository, DatasetError,
    DatasetHeader,
};
use jiff::civil::date;

fn dataset() -> BirthPlaceDataset {
    let retired_domestic = BirthPlace::Domestic {
        code: "A141".parse().unwrap(),
        name: "ALBARO VESCOVA".into(),
        province: "PL".into(),
        istat_code: None,
        valid_from: date(1861, 3, 17),
        valid_to: None,
    };
    let domestic = BirthPlace::Domestic {
        code: "A004".parse().unwrap(),
        name: "ABBADIA CERRETO".into(),
        province: "MI".into(),
        istat_code: Some("015001".into()),
        valid_from: date(1861, 3, 17),
        valid_to: Some(date(1992, 4, 16)),
    };
    let foreign = BirthPlace::Foreign {
        code: "Z404".parse().unwrap(),
        name: "STATI UNITI D'AMERICA".into(),
        country: "USA".parse().unwrap(),
        valid_from: date(1900, 1, 1),
        valid_to: None,
    };
    let header = DatasetHeader {
        sources: BTreeMap::from([
            ("anpr_comuni".to_string(), date(2026, 11, 30)),
            ("maeci_stati_esteri".to_string(), date(2026, 11, 29)),
        ]),
        php_parity_version: "3.2.0".into(),
    };
    BirthPlaceDataset::new(header, [foreign, domestic, retired_domestic])
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("codicefiscale-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_save_followed_by_a_load_gives_an_equal_dataset() {
    let dir = temp_dir("roundtrip");
    let path = dir.join("places.json");
    let original = dataset();
    original.save(&path).unwrap();
    assert_eq!(BirthPlaceDataset::load(&path).unwrap(), original);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn save_leaves_only_the_final_file_behind_and_replaces_an_existing_one() {
    let dir = temp_dir("atomic");
    let path = dir.join("places.json");
    std::fs::write(&path, "stale").unwrap();
    dataset().save(&path).unwrap();
    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["places.json"]);
    assert!(BirthPlaceDataset::load(&path).is_ok());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_file_is_one_json_document_with_header_and_body() {
    let json: serde_json::Value = serde_json::from_str(&dataset().to_json()).unwrap();
    assert_eq!(json["header"]["format_version"], 1);
    assert_eq!(json["header"]["php_parity_version"], "3.2.0");
    assert_eq!(json["header"]["sources"]["anpr_comuni"], "2026-11-30");
    assert_eq!(json["domestic"].as_array().unwrap().len(), 2);
    assert_eq!(json["foreign"][0]["country_code"], "USA");
    assert_eq!(json["domestic"][1]["istat_code"], serde_json::Value::Null);
    assert_eq!(json["domestic"][0]["valid_to"], "1992-04-16");
}

#[test]
fn an_unknown_format_version_is_rejected_with_a_typed_error() {
    let json = dataset()
        .to_json()
        .replace("\"format_version\":1", "\"format_version\":99");
    assert!(json.contains("99"));
    match BirthPlaceDataset::from_json(&json) {
        Err(DatasetError::UnsupportedFormatVersion {
            found: 99,
            supported: 1,
        }) => {}
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn an_unknown_version_is_rejected_even_if_the_body_has_another_shape() {
    let json = r#"{"header":{"format_version":2},"places":[]}"#;
    assert!(matches!(
        BirthPlaceDataset::from_json(json),
        Err(DatasetError::UnsupportedFormatVersion { found: 2, .. })
    ));
}

#[test]
fn malformed_json_and_invalid_records_are_typed_errors() {
    assert!(matches!(
        BirthPlaceDataset::from_json("{"),
        Err(DatasetError::Json(_))
    ));
    let bad = dataset().to_json().replace("A004", "a00");
    assert!(matches!(
        BirthPlaceDataset::from_json(&bad),
        Err(DatasetError::Json(_))
    ));
    let missing = PathBuf::from("/nonexistent-dir/places.json");
    assert!(matches!(
        BirthPlaceDataset::load(&missing),
        Err(DatasetError::Io(_))
    ));
}

#[test]
fn a_foreign_record_without_a_country_code_is_rejected() {
    let json = dataset()
        .to_json()
        .replace("\"country_code\":\"USA\"", "\"country_code\":\"\"");
    assert!(BirthPlaceDataset::from_json(&json).is_err());
}

#[test]
fn the_dataset_serves_a_repository() {
    let repo = dataset().into_repository();
    let code: BirthPlaceCode = "A141".parse().unwrap();
    assert_eq!(repo.eras(&code).len(), 1);
    assert_eq!(repo.search("stati uniti", None, None).len(), 1);
}
