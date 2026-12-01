//! The optional `fake` feature: structurally valid codici fiscali for ten
//! fixed municipalities, with no dataset (PHP ADR-0007).
#![cfg(feature = "fake")]

use std::sync::Arc;

use codicefiscale::faker::{CodiceFiscaleFaker, birth_date_range, known_birth_places};
use codicefiscale::{CodiceFiscale, InMemoryBirthPlaceRepository, Parser, Person, Validator};
use fake::rand::SeedableRng;
use fake::rand::rngs::StdRng;
use fake::{Fake, Faker};
use jiff::civil::{Date, date};

/// The ten municipalities of PHP ADR-0007, as plain literals.
const TEN_CODES: [&str; 10] = [
    "H501", "F205", "F839", "L219", "G273", "D969", "A944", "D612", "A662", "L736",
];

#[test]
fn faker_generates_structurally_valid_codici_fiscali_with_a_correct_check_character() {
    let mut rng = StdRng::seed_from_u64(1);
    for _ in 0..200 {
        let cf: CodiceFiscale = Faker.fake_with_rng(&mut rng);
        assert!(cf.has_valid_check_character(), "{cf}");
        assert!(!cf.as_str().contains(|c: char| c.is_ascii_lowercase()));
    }
}

#[test]
fn every_fake_code_uses_one_of_the_ten_fixed_birthplaces() {
    let mut rng = StdRng::seed_from_u64(2);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..500 {
        let cf: CodiceFiscale = Faker.fake_with_rng(&mut rng);
        let place = &cf.as_str()[11..15];
        assert!(TEN_CODES.contains(&place), "unexpected birthplace {place}");
        seen.insert(place.to_owned());
    }
    assert_eq!(seen.len(), 10, "all ten municipalities should be drawn");
}

const REFERENCE: Date = date(2026, 12, 1);

fn sample(seed: u64, count: usize) -> Vec<CodiceFiscale> {
    let faker = CodiceFiscaleFaker::with_reference_date(REFERENCE);
    let mut rng = StdRng::seed_from_u64(seed);
    (0..count).map(|_| faker.fake_with_rng(&mut rng)).collect()
}

#[test]
fn the_same_seed_gives_the_same_values() {
    let first = sample(7, 50);
    assert_eq!(first, sample(7, 50));
    // Literal pin of the first draw's date and birthplace (positions 6-14),
    // which come before the names so a `fake` locale-data update cannot move
    // them: a change to the recipe or the `rand` stream shows up here, not
    // only as a self-comparison.
    assert_eq!(&first[0].as_str()[6..15], "35E19G273");
}

#[test]
fn different_seeds_give_different_values() {
    assert_ne!(sample(7, 50), sample(8, 50));
}

#[test]
fn the_faker_dummy_is_seed_reproducible_too() {
    let draw = |seed| {
        let mut rng = StdRng::seed_from_u64(seed);
        (0..20)
            .map(|_| Faker.fake_with_rng::<CodiceFiscale, _>(&mut rng))
            .collect::<Vec<_>>()
    };
    assert_eq!(draw(11), draw(11));
}

#[test]
fn fake_people_validate_against_the_ten_places_and_parse_back_to_their_data() {
    let repository = Arc::new(InMemoryBirthPlaceRepository::new(known_birth_places()));
    let validator = Validator::new(repository.clone(), REFERENCE);
    let parser = Parser::new(repository, REFERENCE);
    let faker = CodiceFiscaleFaker::with_reference_date(REFERENCE);
    let generator = codicefiscale::Generator::new();
    let mut rng = StdRng::seed_from_u64(3);
    for _ in 0..300 {
        let person: Person = faker.fake_with_rng(&mut rng);
        let cf = generator.generate(&person).unwrap();
        let result = validator.validate(cf.as_str());
        assert!(result.is_valid(), "{cf}: {:?}", result.errors());
        let parsed = parser.parse(&cf);
        assert_eq!(parsed.birth_date(), Some(person.birth_date()), "{cf}");
        assert_eq!(parsed.gender(), person.gender());
        assert_eq!(parsed.birth_place_code(), person.birth_place());
    }
}

#[test]
fn the_ten_fixed_birthplaces_match_php_adr_0007() {
    let places: Vec<_> = known_birth_places()
        .into_iter()
        .map(|p| {
            (
                p.code().as_str().to_owned(),
                p.name().to_owned(),
                p.province().unwrap().to_owned(),
                p.istat_code().unwrap().to_owned(),
                p.valid_from().to_string(),
                p.valid_to(),
            )
        })
        .collect();
    let expected = [
        ("H501", "ROMA", "RM", "058091", "1992-04-04"),
        ("F205", "MILANO", "MI", "015146", "1997-07-26"),
        ("F839", "NAPOLI", "NA", "063049", "1929-04-13"),
        ("L219", "TORINO", "TO", "001272", "1889-08-12"),
        ("G273", "PALERMO", "PA", "082053", "1929-06-18"),
        ("D969", "GENOVA", "GE", "010025", "1926-02-06"),
        ("A944", "BOLOGNA", "BO", "037006", "1937-12-06"),
        ("D612", "FIRENZE", "FI", "048017", "1939-11-15"),
        ("A662", "BARI", "BA", "072006", "1937-04-02"),
        ("L736", "VENEZIA", "VE", "027042", "1999-04-17"),
    ];
    assert_eq!(places.len(), 10);
    for (got, want) in places.iter().zip(expected) {
        assert_eq!(
            (
                got.0.as_str(),
                got.1.as_str(),
                got.2.as_str(),
                got.3.as_str(),
                got.4.as_str()
            ),
            want
        );
        assert_eq!(got.5, None, "{} is an open era", got.0);
    }
}

#[test]
fn birth_dates_stay_within_the_last_hundred_years_and_the_places_current_era() {
    let places = known_birth_places();
    let venezia = places.iter().find(|p| p.code().as_str() == "L736").unwrap();
    // Venezia's current era (1999-04-17) starts after the 100-year window does.
    assert_eq!(
        birth_date_range(venezia, REFERENCE),
        (date(1999, 4, 17), REFERENCE)
    );
    let torino = places.iter().find(|p| p.code().as_str() == "L219").unwrap();
    assert_eq!(
        birth_date_range(torino, REFERENCE),
        (date(1926, 12, 1), REFERENCE)
    );

    let faker = CodiceFiscaleFaker::with_reference_date(REFERENCE);
    let mut rng = StdRng::seed_from_u64(5);
    for _ in 0..500 {
        let person: Person = faker.fake_with_rng(&mut rng);
        let place = places
            .iter()
            .find(|p| p.code() == person.birth_place())
            .unwrap();
        let (from, to) = birth_date_range(place, REFERENCE);
        assert!((from..=to).contains(&person.birth_date()));
    }
}
