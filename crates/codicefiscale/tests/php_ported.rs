//! Hand-ported PHP unit tests (`ChecksumTest`, `OmocodiaTest`,
//! `CodiceFiscaleTest`) run through the public API. Where they disagree with
//! the golden corpus, the corpus wins (ADR-0009).

use std::collections::HashSet;

use codicefiscale::{
    CheckCharacterError, CodiceFiscale, OMOCODIA_POSITIONS, OmocodiaPositions, checksum,
};

fn cf(s: &str) -> CodiceFiscale {
    s.parse().expect("test code is structurally valid")
}

mod checksum_tests {
    use super::*;

    #[test]
    fn calculates_the_known_check_character_for_a_canonical_code() {
        assert_eq!(checksum::calculate("RSSMRA95E05F205"), Ok('Z'));
    }

    #[test]
    fn calculates_the_known_check_character_for_other_real_fixtures() {
        for (first15, expected) in [
            ("RSSMRA95E05F20R", 'U'), // omocodia variant (day substituted)
            ("MKJRLA80A01L4L7", 'I'), // omocodia variant (multiple positions)
            ("RSSMRA95E45F205", 'D'), // female code (day + 40)
            ("RBRRHR93L09Z357", 'P'), // international birthplace
            ("RSSMAX95E05F205", 'P'), // short name padded with X
        ] {
            assert_eq!(checksum::calculate(first15), Ok(expected), "{first15}");
        }
    }

    #[test]
    fn verify_confirms_a_correct_check_character_and_rejects_an_incorrect_one() {
        assert!(checksum::verify("RSSMRA95E05F205Z"));
        assert!(!checksum::verify("RSSMRA95E05F205A"));
    }

    #[test]
    fn malformed_input_is_an_error_not_a_panic() {
        assert_eq!(
            checksum::calculate("RSSMRA95E05F20"),
            Err(CheckCharacterError::WrongLength { found: 14 })
        );
        assert_eq!(
            checksum::calculate("rssmra95e05f205"),
            Err(CheckCharacterError::InvalidCharacter { position: 0 })
        );
        assert_eq!(
            checksum::calculate("RSSMRA95E05F20\u{e0}"),
            Err(CheckCharacterError::WrongLength { found: 16 })
        );
        assert!(!checksum::verify("RSSMRA95E05F205\u{e0}"));
        assert!(!checksum::verify(""));
    }
}

mod omocodia_tests {
    use super::*;

    const LEVELS: [(&str, u32); 8] = [
        ("RSSMRA95E05F205Z", 0),
        ("RSSMRA95E05F20RU", 1),
        ("RSSMRA95E05F2LRF", 2),
        ("RSSMRA95E05FNLRU", 3),
        ("RSSMRA95E0RFNLRP", 4),
        ("RSSMRA95ELRFNLRA", 5),
        ("RSSMRA9RELRFNLRM", 6),
        ("RSSMRAVRELRFNLRB", 7),
    ];

    #[test]
    fn canonical_leaves_an_already_canonical_code_unchanged() {
        assert_eq!(
            cf("RSSMRA95E05F205Z").canonical().as_str(),
            "RSSMRA95E05F205Z"
        );
    }

    #[test]
    fn canonical_reverses_a_single_substitution_back_to_its_digit() {
        assert_eq!(
            cf("RSSMRA95E05F20RU").canonical().as_str(),
            "RSSMRA95E05F205Z"
        );
    }

    #[test]
    fn canonical_reverses_every_substitution_level_to_the_same_base_code() {
        for (variant, _) in LEVELS {
            assert_eq!(
                cf(variant).canonical().as_str(),
                "RSSMRA95E05F205Z",
                "{variant}"
            );
        }
    }

    #[test]
    fn level_counts_the_letter_substituted_positions() {
        for (code, level) in LEVELS {
            assert_eq!(cf(code).omocodia_level(), level, "{code}");
        }
    }

    #[test]
    fn there_are_exactly_128_variants_each_with_a_correct_check_character() {
        let variants: Vec<_> = cf("RSSMRA95E05F205Z").omocodia_variants().collect();
        assert_eq!(variants.len(), 128);
        assert!(
            variants
                .iter()
                .all(CodiceFiscale::has_valid_check_character)
        );
    }

    #[test]
    fn variants_are_all_distinct() {
        let distinct: HashSet<_> = cf("RSSMRA95E05F205Z").omocodia_variants().collect();
        assert_eq!(distinct.len(), 128);
    }

    #[test]
    fn variants_include_the_canonical_form_and_the_known_real_fixtures() {
        let values: Vec<String> = cf("RSSMRA95E05F205Z")
            .omocodia_variants()
            .map(|v| v.to_string())
            .collect();
        for expected in ["RSSMRA95E05F205Z", "RSSMRA95E05F20RU", "RSSMRAVRELRFNLRB"] {
            assert!(values.iter().any(|v| v == expected), "{expected}");
        }
    }

    #[test]
    fn canonical_of_every_variant_is_the_original_canonical_code() {
        for variant in cf("RSSMRA95E05F205Z").omocodia_variants() {
            assert_eq!(variant.canonical().as_str(), "RSSMRA95E05F205Z");
        }
    }

    #[test]
    fn variants_of_a_non_canonical_code_are_the_same_128_member_set() {
        let from_variant: HashSet<_> = cf("RSSMRA95E05F20RU").omocodia_variants().collect();
        let from_canonical: HashSet<_> = cf("RSSMRA95E05F205Z").omocodia_variants().collect();
        assert_eq!(from_variant, from_canonical);
    }

    #[test]
    fn any_subset_of_positions_can_be_chosen() {
        let canonical = cf("RSSMRA95E05F205Z");
        // Position 14 (the last birthplace digit) only.
        let last_digit = OmocodiaPositions::from_positions(&[14]).unwrap();
        assert_eq!(
            canonical.omocodia_variant(last_digit).as_str(),
            "RSSMRA95E05F20RU"
        );
        assert_eq!(
            canonical.omocodia_variant(OmocodiaPositions::ALL).as_str(),
            "RSSMRAVRELRFNLRB"
        );
        assert_eq!(
            canonical.omocodia_variant(OmocodiaPositions::NONE),
            canonical
        );
    }

    #[test]
    fn positions_reject_ineligible_input() {
        assert_eq!(OmocodiaPositions::from_positions(&[11]), None);
        assert_eq!(OmocodiaPositions::from_bits(0b1000_0000), None);
        assert_eq!(OMOCODIA_POSITIONS.len(), 7);
    }

    #[test]
    fn equivalence_ignores_omocodia_and_the_check_character() {
        assert!(cf("RSSMRA95E05F205Z").is_equivalent_to(&cf("RSSMRA95E05F20RU")));
        assert!(cf("RSSMRA95E05F205Z").is_equivalent_to(&cf("RSSMRA95E05F205A")));
        assert!(!cf("RSSMRA95E05F205Z").is_equivalent_to(&cf("RSSMRA95E45F205D")));
    }
}

mod parsing_tests {
    use super::*;
    use codicefiscale::ParseCodiceFiscaleError as E;

    #[test]
    fn normalizes_case_and_php_trim_whitespace() {
        assert_eq!(cf(" rssmra95e05f205z\t\n").as_str(), "RSSMRA95E05F205Z");
        assert_eq!(cf("\0RSSMRA95E05F205Z\u{b}").as_str(), "RSSMRA95E05F205Z");
    }

    #[test]
    fn rejects_malformed_input_with_a_typed_error() {
        assert_eq!(
            "".parse::<CodiceFiscale>(),
            Err(E::WrongLength { found: 0 })
        );
        assert_eq!(
            "RSSMRA95E05F205ZZ".parse::<CodiceFiscale>(),
            Err(E::WrongLength { found: 17 })
        );
        // Form feed and no-break space are not trimmed.
        assert!("RSSMRA95E05F205Z\u{c}".parse::<CodiceFiscale>().is_err());
        assert!("\u{a0}RSSMRA95E05F205Z".parse::<CodiceFiscale>().is_err());
        // Month letter F is not a valid month.
        assert_eq!(
            "RSSMRA95F05F205Z".parse::<CodiceFiscale>(),
            Err(E::InvalidCharacter { position: 8 })
        );
        // Non-ASCII never panics, whatever the byte length.
        assert!("RSSMRA95E05F205\u{df}".parse::<CodiceFiscale>().is_err());
        assert!("\u{ff19}".repeat(6).parse::<CodiceFiscale>().is_err());
    }

    #[test]
    fn a_wrong_check_character_is_still_structurally_valid() {
        let parsed = cf("RSSMRA95E05F205A");
        assert!(!parsed.has_valid_check_character());
        assert_eq!(parsed.check_character(), 'A');
    }
}
