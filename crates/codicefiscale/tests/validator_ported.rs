//! Hand-ported PHP unit tests (`ValidatorTest`, `ValidationResultTest`) run
//! through the public API. Where they disagree with the golden corpus, the
//! corpus wins (ADR-0009). PHP's `ValidationError::BirthPlaceNotAttributable`
//! (named `birth_place_not_valid_on_date` before 3.3) is the same here.

use std::sync::Arc;

use codicefiscale::{
    BirthPlace, BirthPlaceRepository, CodiceFiscale, InMemoryBirthPlaceRepository, Parser,
    ValidationError, ValidationResult, Validator, checksum,
};
use jiff::civil::{Date, date};

const TODAY: Date = date(2026, 8, 9);

fn cf(s: &str) -> CodiceFiscale {
    s.parse().expect("test code is structurally valid")
}

fn code(prefix: &str) -> String {
    format!("{prefix}{}", checksum::calculate(prefix).unwrap())
}

fn domestic(code: &str, name: &str, province: &str, from: Date, to: Option<Date>) -> BirthPlace {
    BirthPlace::Domestic {
        code: code.parse().unwrap(),
        name: name.to_owned(),
        province: province.to_owned(),
        istat_code: Some("000000".to_owned()),
        valid_from: from,
        valid_to: to,
    }
}

fn validator(places: Vec<BirthPlace>) -> Validator {
    Validator::new(Arc::new(InMemoryBirthPlaceRepository::new(places)), TODAY)
}

fn abbadia_under_lodi() -> BirthPlace {
    domestic("A004", "ABBADIA CERRETO", "LO", date(1992, 4, 16), None)
}

fn san_felice_before_merger() -> BirthPlace {
    domestic(
        "H837",
        "SAN FELICE",
        "BZ",
        date(1948, 3, 14),
        Some(date(1974, 9, 18)),
    )
}

fn senale_san_felice() -> BirthPlace {
    domestic("I603", "SENALE-SAN FELICE", "BZ", date(1974, 9, 18), None)
}

mod validation_result {
    use super::*;

    #[test]
    fn ok_is_valid_with_no_errors() {
        let result = ValidationResult::ok();
        assert!(result.is_valid());
        assert!(result.errors().is_empty());
    }

    #[test]
    fn with_error_is_invalid_with_exactly_that_error() {
        let result = ValidationResult::with_error(ValidationError::InvalidChecksum);
        assert!(!result.is_valid());
        assert_eq!(result.errors(), [ValidationError::InvalidChecksum]);
    }

    #[test]
    fn errors_have_stable_string_names() {
        let names: Vec<&str> = [
            ValidationError::InvalidFormat,
            ValidationError::InvalidChecksum,
            ValidationError::InvalidDate,
            ValidationError::UnknownBirthPlace,
            ValidationError::BirthPlaceNotAttributable,
        ]
        .iter()
        .map(|e| e.as_str())
        .collect();
        assert_eq!(
            names,
            [
                "invalid_format",
                "invalid_checksum",
                "invalid_date",
                "unknown_birth_place",
                "birth_place_not_attributable",
            ]
        );
        assert_eq!(ValidationError::InvalidDate.to_string(), "invalid_date");
    }
}

mod validator {
    use super::*;

    #[test]
    fn validate_format_is_valid_for_a_well_formed_string() {
        let result = validator(vec![]).validate_format("RSSMRA95E05F205Z");
        assert!(result.is_valid());
        assert!(result.errors().is_empty());
    }

    #[test]
    fn validate_format_reports_invalid_format_for_a_malformed_string() {
        let result = validator(vec![]).validate_format("ABC");
        assert!(!result.is_valid());
        assert_eq!(result.errors(), [ValidationError::InvalidFormat]);
    }

    #[test]
    fn validate_checksum_is_valid_for_a_correct_check_character() {
        assert!(
            validator(vec![])
                .validate_checksum(&cf("RSSMRA95E05F205Z"))
                .is_valid()
        );
    }

    #[test]
    fn validate_checksum_reports_invalid_checksum_for_a_wrong_check_character() {
        let result = validator(vec![]).validate_checksum(&cf("RSSMRA95E05F205A"));
        assert_eq!(result.errors(), [ValidationError::InvalidChecksum]);
    }

    #[test]
    fn validate_semantics_is_valid_for_a_real_date_and_a_recognized_birth_place() {
        let validator = validator(vec![abbadia_under_lodi()]);
        assert!(
            validator
                .validate_semantics(&cf(&code("RSSMRA00A01A004")))
                .is_valid()
        );
    }

    #[test]
    fn validate_semantics_reports_invalid_date_for_a_nonexistent_calendar_date() {
        // F979 is also unknown to the empty repository: both surface.
        let result = validator(vec![]).validate_semantics(&cf("LOIMLC71A77F979V"));
        assert_eq!(
            result.errors(),
            [
                ValidationError::InvalidDate,
                ValidationError::UnknownBirthPlace
            ]
        );
    }

    #[test]
    fn validate_semantics_reports_unknown_birth_place_for_a_code_that_never_existed() {
        let result = validator(vec![]).validate_semantics(&cf("LNEGLI94D20A000X"));
        assert_eq!(result.errors(), [ValidationError::UnknownBirthPlace]);
    }

    #[test]
    fn validate_semantics_reports_not_attributable_only_when_every_era_ended_before_the_birth() {
        let validator = validator(vec![san_felice_before_merger()]);
        // H837 ceased on 1974-09-18: nobody born in 1990 could carry it.
        let result = validator.validate_semantics(&cf(&code("RSSMRA90A01H837")));
        assert_eq!(
            result.errors(),
            [ValidationError::BirthPlaceNotAttributable]
        );
    }

    #[test]
    fn validate_accepts_a_birth_place_code_instituted_after_the_birth() {
        let validator = validator(vec![senale_san_felice(), san_felice_before_merger()]);
        assert!(validator.validate("RSSMRA51A01I603Z").is_valid());
    }

    #[test]
    fn validate_is_valid_for_a_fully_correct_code() {
        let validator = validator(vec![abbadia_under_lodi()]);
        assert!(validator.validate(&code("RSSMRA00A01A004")).is_valid());
    }

    #[test]
    fn validate_reports_only_a_format_error_for_malformed_input() {
        let result = validator(vec![]).validate("ABC");
        assert_eq!(result.errors(), [ValidationError::InvalidFormat]);
    }

    #[test]
    fn validate_reports_checksum_and_semantic_errors_together() {
        // Well-formed, wrong check character, and F205 is unknown.
        let result = validator(vec![]).validate("RSSMRA95E05F205A");
        assert_eq!(
            result.errors(),
            [
                ValidationError::InvalidChecksum,
                ValidationError::UnknownBirthPlace
            ]
        );
    }

    #[test]
    fn validate_normalizes_case_and_whitespace_like_parsing() {
        let validator = validator(vec![abbadia_under_lodi()]);
        let lower = format!(" {}\n", code("RSSMRA00A01A004").to_lowercase());
        assert!(validator.validate(&lower).is_valid());
    }

    #[test]
    fn validate_uses_the_reference_date_of_its_parser() {
        let repository: Arc<dyn BirthPlaceRepository> =
            Arc::new(InMemoryBirthPlaceRepository::default());
        // 1975-01-01: both `95` candidates are in the future.
        let validator = Validator::with_parser(Parser::new(repository, date(1975, 1, 1)));
        let result = validator.validate("RSSMRA95E05F205Z");
        assert_eq!(
            result.errors(),
            [
                ValidationError::InvalidDate,
                ValidationError::UnknownBirthPlace
            ]
        );
    }

    #[test]
    fn the_repository_is_shared_with_the_parser() {
        let repository: Arc<dyn BirthPlaceRepository> =
            Arc::new(InMemoryBirthPlaceRepository::default());
        let parser = Parser::new(Arc::clone(&repository), TODAY);
        let validator = Validator::with_parser(parser.clone());

        assert!(Arc::ptr_eq(&repository, validator.parser().repository()));
        // the test, `parser`, its clone inside the validator
        assert_eq!(Arc::strong_count(&repository), 3);
    }
}
