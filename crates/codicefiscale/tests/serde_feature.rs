//! The optional `serde` feature: strings for codes, structured values for
//! birthplace records, and deserialization that validates structure.
#![cfg(feature = "serde")]

use codicefiscale::{BirthPlace, BirthPlaceCode, CodiceFiscale, CountryCode};
use jiff::civil::date;
use serde_json::json;

#[test]
fn codice_fiscale_serializes_as_a_string() {
    let cf: CodiceFiscale = "RSSMRA95E05F205Z".parse().unwrap();
    assert_eq!(serde_json::to_string(&cf).unwrap(), "\"RSSMRA95E05F205Z\"");
}

#[test]
fn a_valid_codice_fiscale_round_trips_through_json() {
    let cf: CodiceFiscale = "RSSMRA95E05F205Z".parse().unwrap();
    let back: CodiceFiscale = serde_json::from_str(&serde_json::to_string(&cf).unwrap()).unwrap();
    assert_eq!(back, cf);
}

#[test]
fn a_malformed_codice_fiscale_fails_to_deserialize() {
    for bad in [
        "\"\"",
        "\"RSSMRA95E05F205\"",
        "\"RSSMRA95E05F205ZZ\"",
        "\"1SSMRA95E05F205Z\"",
        "\"RSSMRA95X05F205Z\"",
        "42",
        "null",
    ] {
        assert!(
            serde_json::from_str::<CodiceFiscale>(bad).is_err(),
            "{bad} should not deserialize"
        );
    }
}

#[test]
fn deserialization_normalizes_like_from_str() {
    // FromStr trims PHP-style whitespace and upper-cases, so JSON input does too.
    let cf: CodiceFiscale = serde_json::from_str("\" rssmra95e05f205z \"").unwrap();
    assert_eq!(cf.as_str(), "RSSMRA95E05F205Z");
}

#[test]
fn deserialization_checks_structure_not_the_check_character() {
    // Same contract as `FromStr`: a wrong check character still parses.
    assert!(serde_json::from_str::<CodiceFiscale>("\"RSSMRA95E05F205A\"").is_ok());
}

#[test]
fn birthplace_and_country_codes_serialize_as_strings() {
    let code: BirthPlaceCode = "h501".parse().unwrap();
    assert_eq!(serde_json::to_string(&code).unwrap(), "\"H501\"");
    let country: CountryCode = "fra".parse().unwrap();
    assert_eq!(serde_json::to_string(&country).unwrap(), "\"FRA\"");
}

#[test]
fn malformed_birthplace_and_country_codes_fail_to_deserialize() {
    assert!(serde_json::from_str::<BirthPlaceCode>("\"HH01\"").is_err());
    assert!(serde_json::from_str::<BirthPlaceCode>("\"H5011\"").is_err());
    assert!(serde_json::from_str::<CountryCode>("\"FR\"").is_err());
    assert_eq!(
        serde_json::from_str::<BirthPlaceCode>("\" h501\"")
            .unwrap()
            .as_str(),
        "H501"
    );
}

#[test]
fn a_domestic_birthplace_serializes_as_a_structured_value() {
    let place = BirthPlace::Domestic {
        code: "H501".parse().unwrap(),
        name: "ROMA".into(),
        province: "RM".into(),
        istat_code: Some("058091".into()),
        valid_from: date(1992, 4, 4),
        valid_to: None,
    };
    assert_eq!(
        serde_json::to_value(&place).unwrap(),
        json!({
            "type": "domestic",
            "code": "H501",
            "name": "ROMA",
            "province": "RM",
            "istat_code": "058091",
            "valid_from": "1992-04-04",
            "valid_to": null
        })
    );
}

#[test]
fn a_foreign_birthplace_serializes_as_a_structured_value() {
    let place = BirthPlace::Foreign {
        code: "Z110".parse().unwrap(),
        name: "SVIZZERA".into(),
        country: "CHE".parse().unwrap(),
        valid_from: date(1861, 3, 17),
        valid_to: Some(date(2000, 1, 1)),
    };
    assert_eq!(
        serde_json::to_value(&place).unwrap(),
        json!({
            "type": "foreign",
            "code": "Z110",
            "name": "SVIZZERA",
            "country_code": "CHE",
            "valid_from": "1861-03-17",
            "valid_to": "2000-01-01"
        })
    );
}

#[test]
fn birthplace_records_round_trip() {
    for place in [
        BirthPlace::Domestic {
            code: "H501".parse().unwrap(),
            name: "ROMA".into(),
            province: "RM".into(),
            istat_code: None,
            valid_from: date(1992, 4, 4),
            valid_to: None,
        },
        BirthPlace::Foreign {
            code: "Z110".parse().unwrap(),
            name: "SVIZZERA".into(),
            country: "CHE".parse().unwrap(),
            valid_from: date(1861, 3, 17),
            valid_to: None,
        },
    ] {
        let back: BirthPlace =
            serde_json::from_str(&serde_json::to_string(&place).unwrap()).unwrap();
        assert_eq!(back, place);
    }
}

#[test]
fn a_birthplace_record_with_a_malformed_code_fails_to_deserialize() {
    let bad = json!({
        "type": "foreign", "code": "Z11", "name": "X", "country_code": "CHE",
        "valid_from": "1861-03-17", "valid_to": null
    });
    assert!(serde_json::from_value::<BirthPlace>(bad).is_err());
    let missing_country = json!({
        "type": "foreign", "code": "Z110", "name": "X",
        "valid_from": "1861-03-17", "valid_to": null
    });
    assert!(serde_json::from_value::<BirthPlace>(missing_country).is_err());
}
