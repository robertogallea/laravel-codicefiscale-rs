//! Parsing a [`CodiceFiscale`] into birth date, gender and birthplace, with
//! reference-date resolution of the two-digit birth year (ADR-0002).

use std::sync::Arc;

use jiff::civil::Date;

use crate::birthplace::{BirthPlace, BirthPlaceCode};
use crate::codice_fiscale::CodiceFiscale;
use crate::gender::Gender;
use crate::repository::{BirthPlaceRepository, attributable_era};

/// The maximum age of the default resolver, in whole years.
const DEFAULT_MAX_AGE: u32 = 120;

/// Month letters, January to December.
const MONTH_LETTERS: &[u8; 12] = b"ABCDEHLMPRST";

/// What a [`BirthDateResolver`] is given: the calendar-valid candidate dates
/// (ascending), the birthplace code and the repository to consult.
#[derive(Clone, Copy)]
pub struct BirthDateResolutionContext<'a> {
    candidates: &'a [Date],
    birth_place_code: &'a BirthPlaceCode,
    repository: &'a dyn BirthPlaceRepository,
}

impl<'a> BirthDateResolutionContext<'a> {
    /// Builds a context.
    pub fn new(
        candidates: &'a [Date],
        birth_place_code: &'a BirthPlaceCode,
        repository: &'a dyn BirthPlaceRepository,
    ) -> Self {
        Self {
            candidates,
            birth_place_code,
            repository,
        }
    }

    /// The candidate birth dates that are real calendar dates, ascending:
    /// none, one (e.g. a leap day) or two.
    pub fn candidates(&self) -> &'a [Date] {
        self.candidates
    }

    /// The code embedded in the codice fiscale.
    pub fn birth_place_code(&self) -> &'a BirthPlaceCode {
        self.birth_place_code
    }

    /// The repository holding the birthplace history.
    pub fn repository(&self) -> &'a dyn BirthPlaceRepository {
        self.repository
    }
}

/// Interprets the two-digit birth year. Swappable on a [`Parser`].
pub trait BirthDateResolver: Send + Sync {
    /// The most plausible complete birth date, or `None` when none is
    /// plausible: a two-digit year does not always carry enough information.
    fn resolve(&self, context: &BirthDateResolutionContext<'_>) -> Option<Date>;
}

/// Reference-date resolution: the default [`BirthDateResolver`].
///
/// A candidate after the reference date, or older than the maximum age on it,
/// is not plausible. Between two plausible candidates, a birthplace code
/// attributable for only one of them selects it; otherwise the younger wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultBirthDateResolver {
    reference_date: Date,
    max_age: u32,
}

impl DefaultBirthDateResolver {
    /// A resolver as of `reference_date` with a maximum age of 120.
    pub fn new(reference_date: Date) -> Self {
        Self {
            reference_date,
            max_age: DEFAULT_MAX_AGE,
        }
    }

    /// Sets the maximum age, in whole years; an age equal to it is still
    /// plausible.
    #[must_use]
    pub fn with_max_age(mut self, max_age: u32) -> Self {
        self.max_age = max_age;
        self
    }

    /// The date the birth year is resolved against.
    pub fn reference_date(&self) -> Date {
        self.reference_date
    }

    /// The maximum age, in whole years.
    pub fn max_age(&self) -> u32 {
        self.max_age
    }

    fn is_plausible(&self, candidate: Date) -> bool {
        candidate <= self.reference_date
            && whole_years(candidate, self.reference_date) <= i64::from(self.max_age)
    }
}

/// Completed years from `born` to `on` (`born <= on`). A 29 February birthday
/// falls on 1 March in a common year.
fn whole_years(born: Date, on: Date) -> i64 {
    let years = i64::from(on.year()) - i64::from(born.year());
    if (on.month(), on.day()) < (born.month(), born.day()) {
        years - 1
    } else {
        years
    }
}

impl BirthDateResolver for DefaultBirthDateResolver {
    fn resolve(&self, context: &BirthDateResolutionContext<'_>) -> Option<Date> {
        let plausible: Vec<Date> = context
            .candidates()
            .iter()
            .copied()
            .filter(|&candidate| self.is_plausible(candidate))
            .collect();

        match plausible.as_slice() {
            [] => None,
            [only] => Some(*only),
            _ => {
                let eras = context.repository().eras(context.birth_place_code());
                let mut attributable = plausible
                    .iter()
                    .copied()
                    .filter(|&candidate| attributable_era(&eras, candidate).is_some());
                match (attributable.next(), attributable.next()) {
                    (Some(only), None) => Some(only),
                    _ => plausible.iter().max().copied(),
                }
            }
        }
    }
}

/// The result of parsing a [`CodiceFiscale`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCodiceFiscale {
    surname_code: String,
    name_code: String,
    gender: Gender,
    birth_month: u8,
    birth_day: u8,
    birth_place_code: BirthPlaceCode,
    is_omocodia: bool,
    possible_birth_years: [i16; 2],
    birth_date: Option<Date>,
    birth_place: Option<BirthPlace>,
}

impl ParsedCodiceFiscale {
    /// The three surname letters.
    pub fn surname_code(&self) -> &str {
        &self.surname_code
    }

    /// The three name letters.
    pub fn name_code(&self) -> &str {
        &self.name_code
    }

    /// The gender.
    pub fn gender(&self) -> Gender {
        self.gender
    }

    /// The month of birth, 1 to 12.
    pub fn birth_month(&self) -> u8 {
        self.birth_month
    }

    /// The day of birth with the female offset removed. Not necessarily a
    /// real day of the month.
    pub fn birth_day(&self) -> u8 {
        self.birth_day
    }

    /// The embedded birthplace code, de-omocodized.
    pub fn birth_place_code(&self) -> &BirthPlaceCode {
        &self.birth_place_code
    }

    /// Whether the code is an omocodia variant.
    pub fn is_omocodia(&self) -> bool {
        self.is_omocodia
    }

    /// The two years the two-digit year may stand for: 19xx and 20xx.
    pub fn possible_birth_years(&self) -> [i16; 2] {
        self.possible_birth_years
    }

    /// The resolved birth date, or `None` when neither candidate is
    /// plausible (see [`BirthDateResolver`]).
    pub fn birth_date(&self) -> Option<Date> {
        self.birth_date
    }

    /// The year of [`birth_date`](Self::birth_date).
    pub fn birth_year(&self) -> Option<i16> {
        self.birth_date.map(|date| date.year())
    }

    /// The attributable era of the birthplace code for the resolved birth
    /// date. `None` when there is no birth date or the code has no
    /// attributable era.
    pub fn birth_place(&self) -> Option<&BirthPlace> {
        self.birth_place.as_ref()
    }
}

/// Parses codici fiscali into birth date, gender and birthplace.
///
/// The repository is shared, not copied: cloning a `Parser`, or handing its
/// [`repository`](Self::repository) to another service, bumps a reference
/// count.
#[derive(Clone)]
pub struct Parser {
    repository: Arc<dyn BirthPlaceRepository>,
    resolver: Arc<dyn BirthDateResolver>,
}

impl std::fmt::Debug for Parser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Parser").finish_non_exhaustive()
    }
}

impl Parser {
    /// A parser using the [`DefaultBirthDateResolver`] as of `reference_date`
    /// with a maximum age of 120. The core never reads a clock: pass today's
    /// date explicitly.
    pub fn new(repository: Arc<dyn BirthPlaceRepository>, reference_date: Date) -> Self {
        Self::with_resolver(repository, DefaultBirthDateResolver::new(reference_date))
    }

    /// A parser using a custom [`BirthDateResolver`], e.g. a
    /// [`DefaultBirthDateResolver`] with another maximum age.
    pub fn with_resolver(
        repository: Arc<dyn BirthPlaceRepository>,
        resolver: impl BirthDateResolver + 'static,
    ) -> Self {
        Self {
            repository,
            resolver: Arc::new(resolver),
        }
    }

    /// The shared repository.
    pub fn repository(&self) -> &Arc<dyn BirthPlaceRepository> {
        &self.repository
    }

    /// Decodes `cf`. Never fails: a field that makes no sense (a calendar
    /// date that does not exist, an unknown birthplace) is `None` in the
    /// result.
    pub fn parse(&self, cf: &CodiceFiscale) -> ParsedCodiceFiscale {
        // De-omocodize first: eligible positions may hold letters.
        let canonical = cf.canonical();
        let text = canonical.as_str();
        let number =
            |range: std::ops::Range<usize>| text[range].parse::<u8>().expect("canonical digits");

        let raw_day = number(9..11);
        let gender = if raw_day > 40 {
            Gender::Female
        } else {
            Gender::Male
        };
        let birth_day = if gender == Gender::Female {
            raw_day - 40
        } else {
            raw_day
        };
        let birth_month = 1 + MONTH_LETTERS
            .iter()
            .position(|&letter| letter == text.as_bytes()[8])
            .expect("structure guarantees a month letter") as u8;
        let year_code = i16::from(number(6..8));
        let possible_birth_years = [1900 + year_code, 2000 + year_code];
        let birth_place_code: BirthPlaceCode = text[11..15].parse().expect("canonical code");

        let candidates: Vec<Date> = possible_birth_years
            .iter()
            .filter_map(|&year| {
                Date::new(
                    year,
                    i8::try_from(birth_month).ok()?,
                    i8::try_from(birth_day).ok()?,
                )
                .ok()
            })
            .collect();
        let birth_date = self.resolver.resolve(&BirthDateResolutionContext::new(
            &candidates,
            &birth_place_code,
            self.repository.as_ref(),
        ));
        let birth_place =
            birth_date.and_then(|date| self.repository.attributable_era(&birth_place_code, date));

        ParsedCodiceFiscale {
            surname_code: text[0..3].to_owned(),
            name_code: text[3..6].to_owned(),
            gender,
            birth_month,
            birth_day,
            birth_place_code,
            is_omocodia: cf.omocodia_level() > 0,
            possible_birth_years,
            birth_date,
            birth_place,
        }
    }
}
