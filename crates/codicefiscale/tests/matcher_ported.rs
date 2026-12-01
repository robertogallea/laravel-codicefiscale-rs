//! Hand-ported PHP unit tests (`MatcherTest`) run through the public API.
//! Where they disagree with the golden corpus, the corpus wins (ADR-0009).

use std::sync::Arc;

use codicefiscale::{
    BirthPlaceRepository, CodiceFiscale, Gender, Generator, InMemoryBirthPlaceRepository, Matcher,
    Parser, PartialPerson, Person, PersonField,
};
use jiff::civil::date;

fn mario_rossi() -> Person {
    Person::new(
        "Mario",
        "Rossi",
        date(1995, 5, 5),
        "F205".parse().unwrap(),
        Gender::Male,
    )
}

fn matcher() -> Matcher {
    let repository: Arc<dyn BirthPlaceRepository> =
        Arc::new(InMemoryBirthPlaceRepository::default());
    Matcher::new(repository, date(2026, 8, 9))
}

fn generated() -> CodiceFiscale {
    Generator::new().generate(&mario_rossi()).unwrap()
}

fn sorted(fields: &[PersonField]) -> Vec<PersonField> {
    let mut fields = fields.to_vec();
    fields.sort_by_key(|f| PersonField::ALL.iter().position(|a| a == f));
    fields
}

#[test]
fn matching_the_exact_person_a_code_was_generated_from_matches_every_field() {
    let result = matcher().compare(&generated(), mario_rossi());

    assert!(result.matches());
    assert_eq!(sorted(result.matched()), PersonField::ALL);
    assert_eq!(result.mismatched(), []);
    assert_eq!(result.skipped(), []);
}

#[test]
fn a_partial_person_reports_the_absent_fields_as_skipped_not_matched() {
    let partial = PartialPerson::new().first_name("Mario").last_name("Rossi");
    let result = matcher().compare(&generated(), partial);

    assert!(result.matches());
    assert_eq!(
        sorted(result.matched()),
        [PersonField::LastName, PersonField::FirstName]
    );
    assert_eq!(result.mismatched(), []);
    assert_eq!(
        sorted(result.skipped()),
        [
            PersonField::BirthDate,
            PersonField::BirthPlace,
            PersonField::Gender
        ]
    );
}

#[test]
fn the_three_states_are_distinguishable() {
    let cf = generated();
    let matcher = matcher();

    let fully_verified = matcher.compare(&cf, mario_rossi());
    assert!(fully_verified.matches() && fully_verified.skipped().is_empty());

    let partial_nothing_failed = matcher.compare(&cf, PartialPerson::new().first_name("Mario"));
    assert!(partial_nothing_failed.matches() && !partial_nothing_failed.skipped().is_empty());

    let explicit_mismatch = matcher.compare(&cf, PartialPerson::new().first_name("Luigi"));
    assert!(!explicit_mismatch.matches());
}

#[test]
fn changing_a_single_field_reports_exactly_that_field_as_mismatched() {
    let other_gender = Person::new(
        "Mario",
        "Rossi",
        date(1995, 5, 5),
        "F205".parse().unwrap(),
        Gender::Female,
    );
    let result = matcher().compare(&generated(), other_gender);

    assert!(!result.matches());
    assert_eq!(result.mismatched(), [PersonField::Gender]);
    assert_eq!(
        sorted(result.matched()),
        [
            PersonField::LastName,
            PersonField::FirstName,
            PersonField::BirthDate,
            PersonField::BirthPlace
        ]
    );
    assert_eq!(result.skipped(), []);
}

#[test]
fn a_birth_date_mismatches_when_the_code_encodes_an_undecodable_date() {
    // Day 77 is female, day 37: not a real day of any month, so the parsed
    // birth date is None and no caller date can match it.
    let cf: CodiceFiscale = "LOIMLC71A77F979V".parse().unwrap();
    let result = matcher().compare(&cf, PartialPerson::new().birth_date(date(1971, 1, 1)));

    assert!(!result.matches());
    assert_eq!(result.mismatched(), [PersonField::BirthDate]);
}

#[test]
fn birth_date_is_compared_against_the_resolved_date_at_the_reference_date() {
    let cf: CodiceFiscale = "RSSMRA26E05H501H".parse().unwrap();
    let repository: Arc<dyn BirthPlaceRepository> =
        Arc::new(InMemoryBirthPlaceRepository::default());
    let early = Matcher::with_parser(Parser::new(Arc::clone(&repository), date(2026, 3, 1)));
    let late = Matcher::with_parser(Parser::new(repository, date(2026, 12, 1)));
    let on = |born| PartialPerson::new().birth_date(date(born, 5, 5));

    assert!(early.compare(&cf, on(1926)).matches());
    assert!(!early.compare(&cf, on(2026)).matches());
    assert!(late.compare(&cf, on(2026)).matches());
}

#[test]
fn names_are_normalized_before_comparing() {
    let result = matcher().compare(
        &generated(),
        PartialPerson::new()
            .first_name("  Màrio  ")
            .last_name("rössi"),
    );
    assert_eq!(
        sorted(result.matched()),
        [PersonField::LastName, PersonField::FirstName]
    );
}

#[test]
fn the_birthplace_of_an_omocodia_variant_is_compared_de_omocodized() {
    let cf = generated().omocodia_variants().last().unwrap();
    let result = matcher().compare(
        &cf,
        PartialPerson::new().birth_place("F205".parse().unwrap()),
    );
    assert_eq!(result.matched(), [PersonField::BirthPlace]);
}

#[test]
fn fields_have_stable_names() {
    let names: Vec<_> = PersonField::ALL.iter().map(|f| f.as_str()).collect();
    assert_eq!(
        names,
        [
            "last_name",
            "first_name",
            "birth_date",
            "birth_place",
            "gender"
        ]
    );
    assert_eq!(PersonField::BirthDate.to_string(), "birth_date");
}

#[test]
fn the_matcher_shares_the_repository_of_its_parser() {
    let repository: Arc<dyn BirthPlaceRepository> =
        Arc::new(InMemoryBirthPlaceRepository::default());
    let parser = Parser::new(Arc::clone(&repository), date(2026, 8, 9));
    let matcher = Matcher::with_parser(parser);
    assert!(Arc::ptr_eq(matcher.parser().repository(), &repository));
}
