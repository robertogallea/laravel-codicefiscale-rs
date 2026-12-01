//! Hand-ported PHP unit tests (`BirthPlaceCodeTest`, `DomesticBirthPlaceTest`,
//! `ForeignBirthPlaceTest`, `BirthPlaceAttributabilityTest`,
//! `InMemoryBirthPlaceRepositoryTest`, `PlaceNameNormalizerTest`) run through
//! the public API. Where they disagree with the golden corpus, the corpus wins.

use codicefiscale::{
    BirthPlace, BirthPlaceCode, BirthPlaceRepository, CountryCode, InMemoryBirthPlaceRepository,
    attributable_era, normalize_place_name,
};
use jiff::civil::{Date, date};

mod codes {
    use super::*;

    #[test]
    fn accepts_a_real_domestic_cadastral_code() {
        assert_eq!("H501".parse::<BirthPlaceCode>().unwrap().as_str(), "H501");
    }

    #[test]
    fn normalizes_lowercase_input() {
        assert_eq!("h501".parse::<BirthPlaceCode>().unwrap().as_str(), "H501");
        assert_eq!(
            " h501\n".parse::<BirthPlaceCode>().unwrap().as_str(),
            "H501"
        );
    }

    #[test]
    fn is_foreign_only_for_z_prefixed_codes() {
        assert!(!"H501".parse::<BirthPlaceCode>().unwrap().is_foreign());
        assert!("Z404".parse::<BirthPlaceCode>().unwrap().is_foreign());
    }

    #[test]
    fn rejects_malformed_input() {
        for bad in ["H50", "H5011", "1501", "H5L1", "", "Ì501"] {
            assert!(bad.parse::<BirthPlaceCode>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn compares_by_value() {
        let a: BirthPlaceCode = "H501".parse().unwrap();
        assert_eq!(a, "h501".parse().unwrap());
        assert_ne!(a, "Z404".parse().unwrap());
    }

    #[test]
    fn country_code_is_three_letters_and_normalized() {
        assert_eq!("usa".parse::<CountryCode>().unwrap().as_str(), "USA");
        for bad in ["US", "USAA", "U5A", ""] {
            assert!(bad.parse::<CountryCode>().is_err(), "{bad:?}");
        }
    }
}

fn code(s: &str) -> BirthPlaceCode {
    s.parse().unwrap()
}

fn domestic(
    c: &str,
    name: &str,
    province: &str,
    istat: &str,
    from: Date,
    to: Option<Date>,
) -> BirthPlace {
    BirthPlace::Domestic {
        code: code(c),
        name: name.into(),
        province: province.into(),
        istat_code: Some(istat.into()),
        valid_from: from,
        valid_to: to,
    }
}

fn abbadia_under_milano() -> BirthPlace {
    domestic(
        "A004",
        "ABBADIA CERRETO",
        "MI",
        "015001",
        date(1861, 3, 17),
        Some(date(1992, 4, 16)),
    )
}

fn abbadia_under_lodi() -> BirthPlace {
    domestic(
        "A004",
        "ABBADIA CERRETO",
        "LO",
        "098001",
        date(1992, 4, 16),
        None,
    )
}

fn san_felice_before_merger() -> BirthPlace {
    domestic(
        "H837",
        "SAN FELICE",
        "BZ",
        "021081",
        date(1948, 3, 14),
        Some(date(1974, 9, 18)),
    )
}

fn senale_san_felice() -> BirthPlace {
    domestic(
        "I603",
        "SENALE-SAN FELICE",
        "BZ",
        "021094",
        date(1974, 9, 18),
        None,
    )
}

fn usa() -> BirthPlace {
    BirthPlace::Foreign {
        code: code("Z404"),
        name: "STATI UNITI D'AMERICA".into(),
        country: "USA".parse().unwrap(),
        valid_from: date(1900, 1, 1),
        valid_to: None,
    }
}

mod eras {
    use super::*;

    #[test]
    fn domestic_exposes_code_name_province_and_istat_code() {
        let place = abbadia_under_lodi();
        assert_eq!(place.code().as_str(), "A004");
        assert_eq!(place.name(), "ABBADIA CERRETO");
        assert_eq!(place.province(), Some("LO"));
        assert_eq!(place.istat_code(), Some("098001"));
        assert!(place.country().is_none());
    }

    #[test]
    fn foreign_exposes_code_name_and_country() {
        let place = usa();
        assert_eq!(place.code().as_str(), "Z404");
        assert_eq!(place.country().unwrap().as_str(), "USA");
        assert!(place.province().is_none() && place.istat_code().is_none());
    }

    #[test]
    fn was_valid_on_is_half_open() {
        let milano = abbadia_under_milano();
        assert!(milano.was_valid_on(date(1900, 1, 1)));
        assert!(milano.was_valid_on(date(1861, 3, 17)));
        assert!(milano.was_valid_on(date(1992, 4, 15)));
        assert!(!milano.was_valid_on(date(1992, 4, 16)));
        assert!(!milano.was_valid_on(date(1860, 1, 1)));
    }

    #[test]
    fn an_open_ended_era_is_valid_indefinitely() {
        let lodi = abbadia_under_lodi();
        assert!(lodi.was_valid_on(date(1992, 4, 16)));
        assert!(lodi.was_valid_on(date(2100, 1, 1)));
        assert!(!lodi.was_valid_on(date(1992, 4, 15)));
    }
}

mod attributability {
    use super::*;

    #[test]
    fn a_code_instituted_after_the_birth_date_is_attributable_with_the_era_instituted_after() {
        let eras = [senale_san_felice()];
        let era = attributable_era(&eras, date(1951, 1, 1)).unwrap();
        assert_eq!(era.name(), "SENALE-SAN FELICE");
    }

    #[test]
    fn a_code_whose_every_era_ended_before_the_birth_date_is_not_attributable() {
        assert!(attributable_era(&[san_felice_before_merger()], date(1990, 1, 1)).is_none());
    }

    #[test]
    fn the_era_valid_on_the_birth_date_wins_whatever_the_list_order() {
        let eras = [abbadia_under_lodi(), abbadia_under_milano()];
        assert_eq!(
            attributable_era(&eras, date(1950, 1, 1))
                .unwrap()
                .province(),
            Some("MI")
        );
    }

    #[test]
    fn among_eras_all_instituted_after_the_birth_the_earliest_wins() {
        let eras = [abbadia_under_lodi(), abbadia_under_milano()];
        assert_eq!(
            attributable_era(&eras, date(1850, 1, 1))
                .unwrap()
                .province(),
            Some("MI")
        );
    }

    #[test]
    fn a_code_valid_on_the_birth_date_is_attributable_with_that_very_era() {
        let eras = [san_felice_before_merger()];
        assert_eq!(
            attributable_era(&eras, date(1951, 1, 1)).unwrap().name(),
            "SAN FELICE"
        );
    }

    #[test]
    fn a_maximally_wide_foreign_era_is_attributable_for_any_date() {
        let eras = [usa()];
        assert_eq!(attributable_era(&eras, date(1850, 1, 1)), Some(&eras[0]));
        assert_eq!(attributable_era(&eras, date(2020, 1, 1)), Some(&eras[0]));
    }

    #[test]
    fn an_empty_history_is_never_attributable() {
        assert!(attributable_era(&[], date(1951, 1, 1)).is_none());
    }
}

mod place_names {
    use super::*;

    #[test]
    fn normalizes_like_the_php_place_name_normalizer() {
        for (input, expected) in [
            ("roma", "ROMA"),
            ("Città di Castello", "CITTA DI CASTELLO"),
            ("L'Aquila", "L'AQUILA"),
            ("Reggio Emilia", "REGGIO EMILIA"),
            ("  Reggio   Emilia  ", "REGGIO EMILIA"),
            ("Stati Uniti d'America (USA)", "STATI UNITI D'AMERICA USA"),
            ("Cote d'Ivoire", "COTE D'IVOIRE"),
            ("ÀNGERA", "ANGERA"),
            ("San Felice/St. Felix", "SAN FELICEST FELIX"),
            ("", ""),
        ] {
            assert_eq!(normalize_place_name(input), expected, "{input:?}");
        }
    }
}

mod repository {
    use super::*;

    fn repo(places: impl IntoIterator<Item = BirthPlace>) -> InMemoryBirthPlaceRepository {
        InMemoryBirthPlaceRepository::new(places)
    }

    #[test]
    fn find_resolves_the_era_valid_on_the_given_date() {
        let r = repo([abbadia_under_milano(), abbadia_under_lodi()]);
        let a004 = code("A004");
        assert_eq!(
            r.find(&a004, date(1950, 1, 1)).unwrap().province(),
            Some("MI")
        );
        assert_eq!(
            r.find(&a004, date(2000, 1, 1)).unwrap().province(),
            Some("LO")
        );
    }

    #[test]
    fn find_is_none_for_an_unknown_code_or_a_date_outside_every_era() {
        let r = repo([abbadia_under_milano()]);
        assert!(r.find(&code("Z999"), date(2000, 1, 1)).is_none());
        assert!(r.find(&code("A004"), date(1800, 1, 1)).is_none());
    }

    #[test]
    fn resolves_a_foreign_birthplace_the_same_way() {
        let r = repo([usa()]);
        let found = r.find(&code("Z404"), date(2000, 1, 1)).unwrap();
        assert_eq!(found.country().unwrap().as_str(), "USA");
    }

    #[test]
    fn eras_are_oldest_first_whatever_the_seeding_order() {
        let r = repo([
            abbadia_under_lodi(),
            senale_san_felice(),
            abbadia_under_milano(),
        ]);
        let eras = r.eras(&code("A004"));
        assert_eq!(eras.len(), 2);
        assert_eq!(eras[0].province(), Some("MI"));
        assert_eq!(eras[1].province(), Some("LO"));
    }

    #[test]
    fn eras_are_empty_for_a_code_that_never_existed() {
        assert!(repo([abbadia_under_lodi()]).eras(&code("Z999")).is_empty());
    }

    #[test]
    fn attributability_comes_from_the_eras() {
        let r = repo([san_felice_before_merger(), senale_san_felice()]);
        assert!(r.is_attributable(&code("H837"), date(1951, 1, 1)));
        assert!(!r.is_attributable(&code("H837"), date(1990, 1, 1)));
        assert!(r.is_attributable(&code("I603"), date(1951, 1, 1)));
        assert!(!r.is_attributable(&code("Z999"), date(1951, 1, 1)));
        assert_eq!(
            r.attributable_era(&code("I603"), date(1951, 1, 1))
                .unwrap()
                .name(),
            "SENALE-SAN FELICE"
        );
        assert!(
            r.attributable_era(&code("H837"), date(1990, 1, 1))
                .is_none()
        );
    }

    #[test]
    fn search_matches_a_substring_case_and_accent_insensitively() {
        let citta = domestic(
            "C745",
            "CITTÀ DI CASTELLO",
            "PG",
            "054011",
            date(1861, 1, 1),
            None,
        );
        let r = repo([abbadia_under_lodi(), citta]);
        assert_eq!(r.search("abbadia", None, None).len(), 1);
        assert_eq!(r.search("ABBADIA", None, None)[0].name(), "ABBADIA CERRETO");
        assert_eq!(r.search("citta di castello", None, None).len(), 1);
        assert!(r.search("nonexistent", None, None).is_empty());
    }

    #[test]
    fn search_is_unfiltered_by_default_and_filters_by_date_when_given() {
        let r = repo([abbadia_under_milano(), abbadia_under_lodi()]);
        assert_eq!(r.search("abbadia", None, None).len(), 2);
        let on = r.search("abbadia", Some(date(1950, 1, 1)), None);
        assert_eq!(on.len(), 1);
        assert_eq!(on[0].province(), Some("MI"));
    }

    #[test]
    fn search_orders_most_recent_era_first_and_honours_limit() {
        let r = repo([abbadia_under_milano(), abbadia_under_lodi()]);
        let one = r.search("abbadia", None, Some(1));
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].province(), Some("LO"));
        assert!(r.search("abbadia", None, Some(0)).is_empty());
    }

    #[test]
    fn search_spans_domestic_and_foreign() {
        let r = repo([abbadia_under_lodi(), usa()]);
        assert_eq!(r.search("abbadia", None, None).len(), 1);
        assert_eq!(r.search("stati", None, None).len(), 1);
    }

    #[test]
    fn the_repository_can_be_shared_across_threads() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<InMemoryBirthPlaceRepository>();
        assert_send_sync::<std::sync::Arc<dyn BirthPlaceRepository>>();
    }
}
