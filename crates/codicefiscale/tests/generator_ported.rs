//! Hand-ported PHP unit tests (`GeneratorTest`, `DateEncoderTest`,
//! `BirthPlaceEncoderTest`) run through the public API. Where they disagree
//! with the golden corpus, the corpus wins (ADR-0009).

use codicefiscale::{
    BirthPlaceCode, Gender, GenerationError, Generator, ItalianNameNormalizer, NameNormalizer,
    Person,
};
use jiff::civil::{Date, date};

fn person(first: &str, last: &str, born: Date, place: &str, gender: Gender) -> Person {
    Person::new(first, last, born, place.parse().unwrap(), gender)
}

fn generate(first: &str, last: &str, born: Date, place: &str, gender: Gender) -> String {
    Generator::new()
        .generate(&person(first, last, born, place, gender))
        .unwrap()
        .to_string()
}

#[test]
fn generates_a_checksum_correct_code_for_a_known_fixture() {
    let code = generate("Mario", "Rossi", date(1995, 5, 5), "F205", Gender::Male);
    assert_eq!(code, "RSSMRA95E05F205Z");
}

#[test]
fn generates_other_real_fixtures_correctly() {
    let cases = [
        (
            "Ma",
            "Rossi",
            date(1995, 5, 5),
            Gender::Male,
            "RSSMAX95E05F205P",
        ),
        (
            "ASH",
            "OS",
            date(1990, 1, 1),
            Gender::Male,
            "SOXSHA90A01F205B",
        ),
        (
            "MARIO",
            "OM",
            date(1990, 1, 1),
            Gender::Male,
            "MOXMRA90A01F205S",
        ),
        (
            "IO",
            "ROSSI",
            date(1990, 1, 1),
            Gender::Male,
            "RSSIOX90A01F205V",
        ),
        (
            "Mario",
            "Rossi",
            date(1995, 5, 5),
            Gender::Female,
            "RSSMRA95E45F205D",
        ),
    ];
    for (first, last, born, gender, expected) in cases {
        assert_eq!(generate(first, last, born, "F205", gender), expected);
    }
}

#[test]
fn generates_from_accented_apostrophe_names_without_pre_normalizing() {
    let code = generate("José", "D'Angelo", date(1985, 8, 1), "H501", Gender::Male);
    assert_eq!(code, "DNGJSO85M01H501C");
}

#[test]
fn encodes_the_month_letters_and_the_female_day_offset() {
    // DateEncoderTest fixtures, seen through the generated code's date part.
    let cases = [
        (date(1985, 8, 1), Gender::Male, "85M01"),
        (date(1995, 5, 5), Gender::Female, "95E45"),
        (date(1990, 1, 1), Gender::Male, "90A01"),
        (date(1971, 12, 5), Gender::Male, "71T05"),
        (date(2000, 6, 15), Gender::Male, "00H15"),
    ];
    for (born, gender, expected) in cases {
        let code = generate("Mario", "Rossi", born, "H501", gender);
        assert_eq!(&code[6..11], expected);
    }
}

#[test]
fn the_birthplace_is_encoded_as_its_four_character_value() {
    let code = generate("Mario", "Rossi", date(1985, 8, 1), "H501", Gender::Male);
    assert_eq!(&code[11..15], "H501");
}

#[test]
fn a_birthplace_string_is_trimmed_and_upper_cased() {
    let code = Generator::new()
        .generate_from_parts("Mario", "Rossi", date(1960, 1, 1), Gender::Male, " h501 ")
        .unwrap();
    assert_eq!(code.as_str(), "RSSMRA60A01H501Q");
}

#[test]
fn an_invalid_birthplace_code_is_a_typed_error() {
    for place in ["H50", "H5011", "", "1501", "HH01", "H5 1"] {
        let result = Generator::new().generate_from_parts(
            "Mario",
            "Rossi",
            date(1980, 1, 1),
            Gender::Male,
            place,
        );
        assert!(
            matches!(result, Err(GenerationError::InvalidBirthPlaceCode(_))),
            "{place:?}"
        );
    }
}

#[test]
fn a_birth_year_before_the_common_era_is_a_typed_error() {
    let result = Generator::new().generate(&person(
        "Mario",
        "Rossi",
        date(-5, 1, 1),
        "H501",
        Gender::Male,
    ));
    assert_eq!(
        result,
        Err(GenerationError::BirthYearOutOfRange { year: -5 })
    );
}

#[test]
fn a_name_without_letters_encodes_as_x() {
    let code = generate("", "", date(1985, 11, 30), "H501", Gender::Male);
    assert_eq!(code, "XXXXXX85S30H501W");
}

#[test]
fn a_custom_name_normalizer_is_used() {
    struct Reverse;
    impl NameNormalizer for Reverse {
        fn normalize(&self, name: &str) -> String {
            ItalianNameNormalizer.normalize(&name.chars().rev().collect::<String>())
        }
    }
    let generator = Generator::with_normalizer(Reverse);
    let code = generator
        .generate(&person(
            "Mario",
            "Rossi",
            date(1995, 5, 5),
            "F205",
            Gender::Male,
        ))
        .unwrap();
    // ISSOR -> SSR; OIRAM -> consonants R,M, padded with its first vowel O
    assert_eq!(&code.as_str()[..6], "SSRRMO");
}

#[test]
fn a_person_exposes_what_it_was_built_from() {
    let p = person("Mario", "Rossi", date(1995, 5, 5), "F205", Gender::Male);
    assert_eq!(p.first_name(), "Mario");
    assert_eq!(p.last_name(), "Rossi");
    assert_eq!(p.birth_date(), date(1995, 5, 5));
    assert_eq!(p.birth_place(), &"F205".parse::<BirthPlaceCode>().unwrap());
    assert_eq!(p.gender(), Gender::Male);
}
