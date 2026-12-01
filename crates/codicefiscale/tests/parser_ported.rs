//! Hand-ported PHP unit tests (`ParserTest`, `DefaultBirthDateResolverTest`)
//! run through the public API. Where they disagree with the golden corpus,
//! the corpus wins (ADR-0009).
//!
//! PHP builds its inputs with the `Generator`, which is not ported yet, so
//! codes are built from a 15-character prefix plus the computed check
//! character.

use std::sync::Arc;

use codicefiscale::{
    BirthDateResolutionContext, BirthDateResolver, BirthPlace, BirthPlaceCode,
    BirthPlaceRepository, CodiceFiscale, DefaultBirthDateResolver, Gender,
    InMemoryBirthPlaceRepository, Parser, checksum,
};
use jiff::civil::{Date, date};

fn cf(s: &str) -> CodiceFiscale {
    s.parse().expect("test code is structurally valid")
}

/// A code for `prefix`, with the right check character.
fn code(prefix: &str) -> CodiceFiscale {
    cf(&format!("{prefix}{}", checksum::calculate(prefix).unwrap()))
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

fn repository(places: Vec<BirthPlace>) -> Arc<dyn BirthPlaceRepository> {
    Arc::new(InMemoryBirthPlaceRepository::new(places))
}

fn empty() -> Arc<dyn BirthPlaceRepository> {
    repository(vec![])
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

const TODAY: Date = date(2026, 8, 9);

mod parser {
    use super::*;

    #[test]
    fn decodes_surname_name_gender_month_day_and_birth_place_code() {
        let parsed = Parser::new(empty(), TODAY).parse(&cf("RSSMRA95E05F205Z"));

        assert_eq!(parsed.surname_code(), "RSS");
        assert_eq!(parsed.name_code(), "MRA");
        assert_eq!(parsed.gender(), Gender::Male);
        assert_eq!(parsed.birth_month(), 5);
        assert_eq!(parsed.birth_day(), 5);
        assert_eq!(parsed.birth_place_code().as_str(), "F205");
        assert!(!parsed.is_omocodia());
    }

    #[test]
    fn decodes_an_omocodia_variant_to_the_fields_of_its_canonical_form() {
        let parsed = Parser::new(empty(), TODAY).parse(&cf("RSSMRA95E05F20RU"));

        assert_eq!(parsed.surname_code(), "RSS");
        assert_eq!(parsed.name_code(), "MRA");
        assert_eq!(parsed.gender(), Gender::Male);
        assert_eq!(parsed.birth_month(), 5);
        assert_eq!(parsed.birth_day(), 5);
        assert_eq!(parsed.birth_place_code().as_str(), "F205");
        assert!(parsed.is_omocodia());
    }

    #[test]
    fn decodes_a_female_code_subtracting_the_forty_day_offset() {
        let parsed = Parser::new(empty(), TODAY).parse(&cf("RSSMRA95E45F205D"));

        assert_eq!(parsed.gender(), Gender::Female);
        assert_eq!(parsed.birth_day(), 5);
    }

    #[test]
    fn decodes_a_foreign_birth_place_code() {
        let parsed = Parser::new(empty(), TODAY).parse(&cf("RBRRHR93L09Z357P"));

        assert_eq!(parsed.birth_place_code().as_str(), "Z357");
        assert!(parsed.birth_place_code().is_foreign());
        // Position 8 is `L`: July.
        assert_eq!(parsed.birth_month(), 7);
        assert_eq!(parsed.birth_day(), 9);
    }

    #[test]
    fn possible_birth_years_expose_both_century_candidates() {
        let parsed = Parser::new(empty(), TODAY).parse(&cf("RSSMRA95E05F205Z"));

        assert_eq!(parsed.possible_birth_years(), [1995, 2095]);
    }

    #[test]
    fn birth_date_is_resolved_against_the_reference_date() {
        let parsed = Parser::new(empty(), TODAY).parse(&cf("RSSMRA95E05F205Z"));

        // 2095 is after the reference date; only 1995 is plausible.
        assert_eq!(parsed.birth_year(), Some(1995));
        assert_eq!(parsed.birth_date(), Some(date(1995, 5, 5)));
    }

    #[test]
    fn the_reference_date_decides_which_candidate_is_plausible() {
        let after = Parser::new(empty(), date(2100, 1, 1)).parse(&cf("RSSMRA95E05F205Z"));
        // 1995-05-05 is 104 years old, 2095-05-05 is not yet born: both
        // plausible, no history, so the younger wins.
        assert_eq!(after.birth_date(), Some(date(2095, 5, 5)));
    }

    #[test]
    fn a_custom_resolver_is_used_instead_of_the_default() {
        struct Youngest;
        impl BirthDateResolver for Youngest {
            fn resolve(&self, context: &BirthDateResolutionContext<'_>) -> Option<Date> {
                context.candidates().iter().max().copied()
            }
        }

        let parser = Parser::with_resolver(empty(), Youngest);
        let parsed = parser.parse(&cf("RSSMRA95E05F205Z"));

        assert_eq!(parsed.birth_year(), Some(2095));
    }

    #[test]
    fn birth_year_and_birth_date_are_none_when_no_candidate_is_plausible() {
        let parser = Parser::new(empty(), date(1975, 1, 1));
        let parsed = parser.parse(&cf("RSSMRA95E05F205Z"));

        assert_eq!(parsed.birth_year(), None);
        assert_eq!(parsed.birth_date(), None);
        assert_eq!(parsed.birth_place(), None);
    }

    #[test]
    fn a_leap_day_code_resolves_to_the_century_whose_calendar_has_that_day() {
        let parsed = Parser::new(empty(), TODAY).parse(&code("RSSMRA00B29H501"));

        assert_eq!(parsed.possible_birth_years(), [1900, 2000]);
        assert_eq!(parsed.birth_date(), Some(date(2000, 2, 29)));
    }

    #[test]
    fn birth_place_history_selects_the_older_candidate_when_valid_only_for_that_date() {
        let repository = repository(vec![domestic(
            "H501",
            "ROMA",
            "RM",
            date(1900, 1, 1),
            Some(date(1950, 1, 1)),
        )]);
        let parser = Parser::new(repository, TODAY);

        let parsed = parser.parse(&code("RSSMRA26A01H501"));

        assert_eq!(parsed.birth_date(), Some(date(1926, 1, 1)));
    }

    #[test]
    fn birth_place_history_selects_the_younger_candidate_when_valid_only_for_that_date() {
        // The era starts in 2020 (after 1926 and 2026): attributable for
        // both, so this falls back to the younger candidate.
        let repository = repository(vec![domestic("H501", "ROMA", "RM", date(2020, 1, 1), None)]);
        let parsed = Parser::new(repository, TODAY).parse(&code("RSSMRA26A01H501"));

        assert_eq!(parsed.birth_date(), Some(date(2026, 1, 1)));
    }

    #[test]
    fn inconclusive_birth_place_history_falls_back_to_the_younger_candidate() {
        let parsed = Parser::new(empty(), TODAY).parse(&code("RSSMRA26A01H501"));

        assert_eq!(parsed.birth_date(), Some(date(2026, 1, 1)));
    }

    #[test]
    fn birth_place_is_none_for_an_unrecognized_code() {
        let parsed = Parser::new(empty(), TODAY).parse(&cf("RSSMRA95E05F205Z"));

        assert_eq!(parsed.birth_place(), None);
    }

    #[test]
    fn birth_place_is_the_era_valid_on_the_parsed_birth_date() {
        let milano = domestic(
            "A004",
            "ABBADIA CERRETO",
            "MI",
            date(1861, 3, 17),
            Some(date(1992, 4, 16)),
        );
        let lodi = domestic("A004", "ABBADIA CERRETO", "LO", date(1992, 4, 16), None);
        let parser = Parser::new(repository(vec![milano, lodi]), TODAY);

        let under_milano = parser.parse(&code("RSSMRA50A01A004"));
        let under_lodi = parser.parse(&code("RSSMRA00A01A004"));

        assert_eq!(under_milano.birth_place().unwrap().province(), Some("MI"));
        assert_eq!(under_lodi.birth_place().unwrap().province(), Some("LO"));
    }

    #[test]
    fn birth_place_is_the_era_instituted_after_the_birth_when_none_was_valid_on_it() {
        // Born 1951, code issued after the 1974 merger as I603.
        let repository = repository(vec![senale_san_felice(), san_felice_before_merger()]);
        let parsed = Parser::new(repository, TODAY).parse(&cf("RSSMRA51A01I603Z"));

        assert_eq!(parsed.birth_place().unwrap().name(), "SENALE-SAN FELICE");
    }

    #[test]
    fn birth_place_is_the_earliest_post_birth_era_and_none_once_every_era_ended() {
        let renamed = domestic(
            "I603",
            "SENALE-SAN FELICE (RENAMED)",
            "BZ",
            date(2000, 1, 1),
            None,
        );
        let instituted = domestic(
            "I603",
            "SENALE-SAN FELICE",
            "BZ",
            date(1974, 9, 18),
            Some(date(2000, 1, 1)),
        );
        // Seeded newest-first on purpose.
        let repository = repository(vec![renamed, instituted, san_felice_before_merger()]);
        let parser = Parser::new(repository, TODAY);

        let after_ceased = parser.parse(&code("RSSMRA90A01H837"));

        assert_eq!(
            parser
                .parse(&cf("RSSMRA51A01I603Z"))
                .birth_place()
                .unwrap()
                .name(),
            "SENALE-SAN FELICE"
        );
        assert_eq!(after_ceased.birth_place(), None);
    }

    #[test]
    fn a_two_digit_year_resolves_to_the_older_century_when_the_code_ceased_before_the_younger() {
        // 1926 and 2026 are both plausible, but H837 ceased in 1974.
        let parser = Parser::new(repository(vec![san_felice_before_merger()]), TODAY);

        assert_eq!(
            parser.parse(&code("RSSMRA26A01H837")).birth_year(),
            Some(1926)
        );
    }

    #[test]
    fn a_nonsense_birth_place_code_gives_no_birth_place_but_a_birth_date() {
        let parsed = Parser::new(empty(), TODAY).parse(&cf("LNEGLI94D20A000X"));

        assert_eq!(parsed.birth_place_code().as_str(), "A000");
        assert_eq!(parsed.birth_place(), None);
        assert_eq!(parsed.birth_date(), Some(date(1994, 4, 20)));
    }

    #[test]
    fn a_nonexistent_calendar_date_gives_neither_birth_date_nor_birth_place() {
        // Raw day 77 is female, day 37: not a day of any month.
        let parsed = Parser::new(empty(), TODAY).parse(&cf("LOIMLC71A77F979V"));

        assert_eq!(parsed.birth_day(), 37);
        assert_eq!(parsed.birth_date(), None);
        assert_eq!(parsed.birth_place(), None);
    }

    #[test]
    fn the_repository_is_shared_not_copied() {
        let repository = empty();
        let parser = Parser::new(Arc::clone(&repository), TODAY);
        let clone = parser.clone();

        assert!(Arc::ptr_eq(&repository, parser.repository()));
        assert!(Arc::ptr_eq(&repository, clone.repository()));
        // the test, the parser and its clone
        assert_eq!(Arc::strong_count(&repository), 3);
    }
}

mod default_resolver {
    use super::*;

    fn resolve(
        resolver: &DefaultBirthDateResolver,
        candidates: &[Date],
        repository: &dyn BirthPlaceRepository,
        place_code: &str,
    ) -> Option<Date> {
        let place_code: BirthPlaceCode = place_code.parse().unwrap();
        resolver.resolve(&BirthDateResolutionContext::new(
            candidates,
            &place_code,
            repository,
        ))
    }

    fn resolver(max_age: u32) -> DefaultBirthDateResolver {
        DefaultBirthDateResolver::new(TODAY).with_max_age(max_age)
    }

    #[test]
    fn prefers_the_younger_candidate_when_history_is_inconclusive() {
        let repo = InMemoryBirthPlaceRepository::default();
        let got = resolve(
            &resolver(120),
            &[date(1926, 1, 1), date(2026, 1, 1)],
            &repo,
            "H501",
        );
        assert_eq!(got, Some(date(2026, 1, 1)));
    }

    #[test]
    fn excludes_a_candidate_after_the_reference_date() {
        let repo = InMemoryBirthPlaceRepository::default();
        let got = resolve(
            &resolver(120),
            &[date(1926, 1, 1), date(2026, 12, 31)],
            &repo,
            "H501",
        );
        assert_eq!(got, Some(date(1926, 1, 1)));
    }

    #[test]
    fn excludes_a_candidate_whose_exact_age_exceeds_max_age() {
        let repo = InMemoryBirthPlaceRepository::default();
        // 1925-08-09 is exactly 101 years before the reference date.
        let got = resolve(
            &resolver(100),
            &[date(1925, 8, 9), date(2026, 1, 1)],
            &repo,
            "H501",
        );
        assert_eq!(got, Some(date(2026, 1, 1)));
    }

    #[test]
    fn keeps_a_candidate_whose_exact_age_equals_max_age() {
        let repo = InMemoryBirthPlaceRepository::default();
        let got = resolve(&resolver(100), &[date(1926, 8, 9)], &repo, "H501");
        assert_eq!(got, Some(date(1926, 8, 9)));
    }

    #[test]
    fn computes_exact_age_on_both_sides_of_the_birthday() {
        let repo = InMemoryBirthPlaceRepository::default();
        let before = DefaultBirthDateResolver::new(date(2026, 6, 14)).with_max_age(25);
        let on = DefaultBirthDateResolver::new(date(2026, 6, 15)).with_max_age(25);

        assert_eq!(
            resolve(&before, &[date(2000, 6, 15)], &repo, "H501"),
            Some(date(2000, 6, 15))
        );
        assert_eq!(resolve(&on, &[date(2000, 6, 15)], &repo, "H501"), None);
    }

    #[test]
    fn a_leap_day_birthday_falls_on_the_first_of_march_in_common_years() {
        let repo = InMemoryBirthPlaceRepository::default();
        let day_before = DefaultBirthDateResolver::new(date(2025, 2, 28)).with_max_age(120);
        let anniversary = DefaultBirthDateResolver::new(date(2025, 3, 1)).with_max_age(120);

        assert_eq!(
            resolve(&day_before, &[date(1904, 2, 29)], &repo, "H501"),
            Some(date(1904, 2, 29))
        );
        assert_eq!(
            resolve(&anniversary, &[date(1904, 2, 29)], &repo, "H501"),
            None
        );
    }

    #[test]
    fn is_none_when_no_candidate_is_plausible() {
        let repo = InMemoryBirthPlaceRepository::default();
        let got = resolve(
            &resolver(5),
            &[date(1926, 1, 1), date(2026, 12, 31)],
            &repo,
            "H501",
        );
        assert_eq!(got, None);
    }

    #[test]
    fn returns_the_sole_candidate_when_only_one_is_given() {
        let repo = InMemoryBirthPlaceRepository::default();
        assert_eq!(
            resolve(&resolver(120), &[date(2026, 2, 28)], &repo, "H501"),
            Some(date(2026, 2, 28))
        );
        assert_eq!(resolve(&resolver(120), &[], &repo, "H501"), None);
    }

    #[test]
    fn history_selects_the_older_candidate_when_valid_only_for_that_date() {
        let repo = InMemoryBirthPlaceRepository::new([domestic(
            "H501",
            "ROMA",
            "RM",
            date(1900, 1, 1),
            Some(date(1950, 1, 1)),
        )]);
        let got = resolve(
            &resolver(120),
            &[date(1926, 1, 1), date(2026, 1, 1)],
            &repo,
            "H501",
        );
        assert_eq!(got, Some(date(1926, 1, 1)));
    }

    #[test]
    fn falls_back_to_the_younger_when_the_code_was_instituted_after_both_dates() {
        let repo = InMemoryBirthPlaceRepository::new([domestic(
            "H501",
            "ROMA",
            "RM",
            date(2020, 1, 1),
            None,
        )]);
        let got = resolve(
            &resolver(120),
            &[date(1926, 1, 1), date(2026, 1, 1)],
            &repo,
            "H501",
        );
        assert_eq!(got, Some(date(2026, 1, 1)));
    }

    #[test]
    fn falls_back_to_the_younger_when_history_is_valid_for_both_dates() {
        let repo = InMemoryBirthPlaceRepository::new([domestic(
            "H501",
            "ROMA",
            "RM",
            date(1900, 1, 1),
            None,
        )]);
        let got = resolve(
            &resolver(120),
            &[date(1926, 1, 1), date(2026, 1, 1)],
            &repo,
            "H501",
        );
        assert_eq!(got, Some(date(2026, 1, 1)));
    }

    #[test]
    fn history_rules_out_a_candidate_after_the_code_ceased() {
        let repo = InMemoryBirthPlaceRepository::new([san_felice_before_merger()]);
        let got = resolve(
            &resolver(120),
            &[date(1926, 1, 1), date(2026, 1, 1)],
            &repo,
            "H837",
        );
        assert_eq!(got, Some(date(1926, 1, 1)));
    }

    #[test]
    fn the_default_max_age_is_120() {
        assert_eq!(DefaultBirthDateResolver::new(TODAY).max_age(), 120);
        assert_eq!(DefaultBirthDateResolver::new(TODAY).reference_date(), TODAY);
    }
}
