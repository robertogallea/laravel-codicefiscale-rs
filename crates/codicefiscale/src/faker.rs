//! Random, structurally valid codici fiscali for tests and seeders (the
//! `fake` feature).
//!
//! Every value is built through the real [`Generator`], never by hand, so its
//! check character is right and it parses back to the person it was made
//! from. The birthplace is drawn from [`known_birth_places`]: ten well-known
//! municipalities whose current era is fixed in code, so no dataset is needed
//! (PHP ADR-0007). This is not a copy of the downloadable birthplace data
//! (ADR-0001) and the list stays that narrow on purpose.
//!
//! ```
//! use codicefiscale::CodiceFiscale;
//! use fake::{Fake, Faker};
//! use fake::rand::SeedableRng;
//! use fake::rand::rngs::StdRng;
//!
//! let mut rng = StdRng::seed_from_u64(42);
//! let cf: CodiceFiscale = Faker.fake_with_rng(&mut rng);
//! assert!(cf.has_valid_check_character());
//! ```
//!
//! # Reproducibility
//!
//! The same seed always gives the same person, given the same reference date.
//! `Dummy<Faker>` uses today's date (UTC) as the reference date, so its values
//! are stable within a day. Pin the date with
//! [`CodiceFiscaleFaker::with_reference_date`] for values that never change.
//!
//! # Building on top
//!
//! A framework's own random source can drive the same recipe through public
//! pieces: pick a place from [`known_birth_places`], a [`Gender`], a first and
//! last name, a date within [`birth_date_range`], then call
//! [`Generator::generate`] on the resulting [`Person`].

use fake::Faker;
use fake::faker::name::raw::{FirstName, LastName};
use fake::locales::IT_IT;
use fake::rand::RngExt;
use fake::{Dummy, Fake};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, ToSpan};

use crate::birthplace::BirthPlace;
use crate::codice_fiscale::CodiceFiscale;
use crate::gender::Gender;
use crate::generator::{Generator, Person};

/// How far back a fake birth date reaches. Within the default resolver's
/// 120-year window, so a generated code always parses back to its own date.
const MAX_FAKE_AGE_YEARS: i64 = 100;

/// The first day a two-digit year can resolve to: the parser tries only 19xx
/// and 20xx.
const FIRST_RESOLVABLE_DATE: Date = jiff::civil::date(1900, 1, 1);

/// The ten municipalities fake codici fiscali are born in: Roma, Milano,
/// Napoli, Torino, Palermo, Genova, Bologna, Firenze, Bari and Venezia, each
/// as its current domestic era.
pub fn known_birth_places() -> Vec<BirthPlace> {
    fn place(code: &str, name: &str, province: &str, istat: &str, from: Date) -> BirthPlace {
        BirthPlace::Domestic {
            code: code.parse().expect("a fixed, valid code"),
            name: name.to_owned(),
            province: province.to_owned(),
            istat_code: Some(istat.to_owned()),
            valid_from: from,
            valid_to: None,
        }
    }
    let date = jiff::civil::date;
    vec![
        place("H501", "ROMA", "RM", "058091", date(1992, 4, 4)),
        place("F205", "MILANO", "MI", "015146", date(1997, 7, 26)),
        place("F839", "NAPOLI", "NA", "063049", date(1929, 4, 13)),
        place("L219", "TORINO", "TO", "001272", date(1889, 8, 12)),
        place("G273", "PALERMO", "PA", "082053", date(1929, 6, 18)),
        place("D969", "GENOVA", "GE", "010025", date(1926, 2, 6)),
        place("A944", "BOLOGNA", "BO", "037006", date(1937, 12, 6)),
        place("D612", "FIRENZE", "FI", "048017", date(1939, 11, 15)),
        place("A662", "BARI", "BA", "072006", date(1937, 4, 2)),
        place("L736", "VENEZIA", "VE", "027042", date(1999, 4, 17)),
    ]
}

/// The inclusive range a fake birth date at `place` is drawn from, as seen
/// from `reference`: the last 100 years, never before the place's current era
/// began and, for a `reference` on or after 1900-01-01, never before
/// 1900-01-01 (a two-digit year never resolves to the 1800s, so an earlier
/// birth date would not parse back). For a `reference` before 1900 the range
/// keeps its earlier start.
///
/// # Panics
///
/// When `reference` is before the place's current era began
/// ([`BirthPlace::valid_from`]): no birth date is possible then, and the range
/// would run backwards. Draw the place among those already valid on
/// `reference` first, as [`CodiceFiscaleFaker`] does.
pub fn birth_date_range(place: &BirthPlace, reference: Date) -> (Date, Date) {
    assert!(
        place.valid_from() <= reference,
        "faker: reference date {reference} is before {}, the date birthplace {} is valid from",
        place.valid_from(),
        place.code()
    );
    let hundred_years_ago = reference
        .checked_sub(Span::new().years(MAX_FAKE_AGE_YEARS))
        .unwrap_or(Date::MIN);
    let mut from = place.valid_from().max(hundred_years_ago);
    if reference >= FIRST_RESOLVABLE_DATE {
        from = from.max(FIRST_RESOLVABLE_DATE);
    }
    (from, reference)
}

/// The [`known_birth_places`] already valid on `reference`, in their order.
///
/// # Panics
///
/// When none is: `reference` is before the earliest era start.
fn places_valid_on(reference: Date) -> Vec<BirthPlace> {
    let all = known_birth_places();
    let earliest = all
        .iter()
        .map(BirthPlace::valid_from)
        .min()
        .expect("the known birth places are not empty");
    assert!(
        reference >= earliest,
        "faker: reference date {reference} is before {earliest}, the earliest date a known birthplace is valid from"
    );
    all.into_iter()
        .filter(|place| place.valid_from() <= reference)
        .collect()
}

/// Configuration for generating fake codici fiscali with
/// [`fake::Dummy`]: `Dummy<CodiceFiscaleFaker> for CodiceFiscale` and for
/// [`Person`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CodiceFiscaleFaker {
    reference_date: Option<Date>,
}

impl CodiceFiscaleFaker {
    /// A faker whose reference date is today (UTC).
    pub fn new() -> Self {
        Self::default()
    }

    /// A faker with a fixed reference date: the same seed then gives the same
    /// values on any day.
    ///
    /// Only the [`known_birth_places`] already valid on the reference date are
    /// drawn, so an early date narrows the choice. The earliest supported
    /// reference date is 1889-08-12 (Torino); drawing from a faker with an
    /// earlier one panics (see [`person`](Self::person)).
    pub fn with_reference_date(reference_date: Date) -> Self {
        Self {
            reference_date: Some(reference_date),
        }
    }

    fn reference(&self) -> Date {
        self.reference_date
            .unwrap_or_else(|| Timestamp::now().to_zoned_datetime(TimeZone::UTC).date())
    }

    /// A random person born in one of the [`known_birth_places`] that were
    /// already valid on the reference date, on a date no later than it.
    ///
    /// # Panics
    ///
    /// When the reference date is before 1889-08-12, the earliest era start
    /// among the known birth places, with the message "faker: reference date
    /// YYYY-MM-DD is before 1889-08-12, the earliest date a known birthplace is
    /// valid from".
    pub fn person<R: RngExt + ?Sized>(&self, rng: &mut R) -> Person {
        let reference = self.reference();
        let places = places_valid_on(reference);
        let place = &places[rng.random_range(0..places.len())];
        let gender = if rng.random_bool(0.5) {
            Gender::Male
        } else {
            Gender::Female
        };
        let (from, to) = birth_date_range(place, reference);
        let days = i64::from((to - from).get_days());
        let birth_date = from + rng.random_range(0..=days).days();
        let first_name: String = FirstName(IT_IT).fake_with_rng(rng);
        let last_name: String = LastName(IT_IT).fake_with_rng(rng);
        Person::new(
            first_name,
            last_name,
            birth_date,
            place.code().clone(),
            gender,
        )
    }

    /// A random, structurally valid codice fiscale.
    ///
    /// # Panics
    ///
    /// When the reference date is before 1889-08-12, as [`person`](Self::person)
    /// does.
    pub fn codice_fiscale<R: RngExt + ?Sized>(&self, rng: &mut R) -> CodiceFiscale {
        Generator::new()
            .generate(&self.person(rng))
            .expect("a fake person always has an encodable birth year")
    }
}

impl Dummy<CodiceFiscaleFaker> for Person {
    fn dummy_with_rng<R: RngExt + ?Sized>(config: &CodiceFiscaleFaker, rng: &mut R) -> Self {
        config.person(rng)
    }
}

impl Dummy<CodiceFiscaleFaker> for CodiceFiscale {
    fn dummy_with_rng<R: RngExt + ?Sized>(config: &CodiceFiscaleFaker, rng: &mut R) -> Self {
        config.codice_fiscale(rng)
    }
}

/// `Faker.fake::<CodiceFiscale>()`, with today as the reference date.
impl Dummy<Faker> for CodiceFiscale {
    fn dummy_with_rng<R: RngExt + ?Sized>(_: &Faker, rng: &mut R) -> Self {
        CodiceFiscaleFaker::new().codice_fiscale(rng)
    }
}

/// `Faker.fake::<Person>()`, with today as the reference date.
impl Dummy<Faker> for Person {
    fn dummy_with_rng<R: RngExt + ?Sized>(_: &Faker, rng: &mut R) -> Self {
        CodiceFiscaleFaker::new().person(rng)
    }
}
