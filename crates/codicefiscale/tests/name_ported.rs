//! Hand-ported PHP unit tests (`NameEncoderTest`, `ItalianNameNormalizerTest`)
//! run through the public API. Where they disagree with the golden corpus, the
//! corpus wins (ADR-0009).

use codicefiscale::{ItalianNameNormalizer, NameEncoder, NameNormalizer};

mod name_encoder {
    use super::*;

    #[test]
    fn surname_code_takes_the_first_three_consonants() {
        assert_eq!(NameEncoder.surname_code("ROSSI"), "RSS");
    }

    #[test]
    fn surname_code_pads_with_vowels_then_x() {
        for (surname, expected) in [("OS", "SOX"), ("OM", "MOX"), ("IO", "IOX")] {
            assert_eq!(NameEncoder.surname_code(surname), expected, "{surname}");
        }
    }

    #[test]
    fn name_code_takes_all_consonants_when_there_are_three_or_fewer() {
        for (name, expected) in [
            ("MARIO", "MRA"),
            ("ASH", "SHA"),
            ("IO", "IOX"),
            ("MA", "MAX"),
        ] {
            assert_eq!(NameEncoder.name_code(name), expected, "{name}");
        }
    }

    #[test]
    fn name_code_skips_the_second_consonant_when_there_are_four_or_more() {
        // ALBERTO -> consonants L,B,R,T -> skip the 2nd (B) -> L,R,T
        assert_eq!(NameEncoder.name_code("ALBERTO"), "LRT");
    }
}

mod italian_name_normalizer {
    use super::*;

    fn normalize(name: &str) -> String {
        ItalianNameNormalizer.normalize(name)
    }

    #[test]
    fn uppercases_a_plain_name() {
        assert_eq!(normalize("mario"), "MARIO");
    }

    #[test]
    fn transliterates_accented_letters_instead_of_dropping_them() {
        assert_eq!(normalize("José"), "JOSE");
    }

    #[test]
    fn strips_apostrophes() {
        assert_eq!(normalize("D'Angelo"), "DANGELO");
    }

    #[test]
    fn strips_extra_whitespace() {
        assert_eq!(normalize("  Mario  Luigi  "), "MARIOLUIGI");
    }

    #[test]
    fn normalizes_other_accented_and_punctuated_real_names() {
        for (input, expected) in [
            ("François Núñez", "FRANCOISNUNEZ"),
            ("Anne-Marie", "ANNEMARIE"),
            ("ÀNGELA", "ANGELA"),
        ] {
            assert_eq!(normalize(input), expected, "{input}");
        }
    }

    #[test]
    fn drops_characters_outside_the_latin_table() {
        assert_eq!(normalize("Мария"), "");
        assert_eq!(normalize("Mario2"), "MARIO");
    }

    #[test]
    fn a_custom_normalizer_can_replace_it() {
        struct Shout;
        impl NameNormalizer for Shout {
            fn normalize(&self, name: &str) -> String {
                name.to_uppercase()
            }
        }
        assert_eq!(Shout.normalize("ab"), "AB");
    }
}
