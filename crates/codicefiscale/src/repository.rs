//! The birthplace repository: a synchronous trait (ADR-0010) and its
//! in-memory implementation.

use std::cmp::Ordering;
use std::collections::HashMap;

use jiff::civil::Date;

use crate::birthplace::{BirthPlace, BirthPlaceCode};
use crate::place_name::normalize_place_name;

/// The attributable era of a code's `eras` for a birth date (ADR-0003): the
/// era valid on that date, else the earliest era instituted after it. `None`
/// when every era ended on or before the birth date, or `eras` is empty.
///
/// `eras` may come in any order.
pub fn attributable_era(eras: &[BirthPlace], birth_date: Date) -> Option<&BirthPlace> {
    eras.iter()
        .filter(|era| era.valid_to().is_none_or(|to| to > birth_date))
        .min_by_key(|era| era.valid_from())
}

/// A source of [`BirthPlace`] records.
///
/// Methods are synchronous (ADR-0010) and implementors are `Send + Sync`, so a
/// repository can be shared behind an `Arc`. Only [`eras`](Self::eras),
/// [`find`](Self::find) and [`search`](Self::search) need implementing:
/// attributability is computed once from the eras, never by an implementation.
pub trait BirthPlaceRepository: Send + Sync {
    /// Every era of `code`, oldest first (ascending `valid_from`); empty for a
    /// code that never existed.
    fn eras(&self, code: &BirthPlaceCode) -> Vec<BirthPlace>;

    /// The era of `code` valid on `on`, if any. Unlike PHP's `find`, the date
    /// is required: the core never reads a clock.
    fn find(&self, code: &BirthPlaceCode, on: Date) -> Option<BirthPlace>;

    /// Records whose name contains `name` (case- and accent-insensitive
    /// substring match on [`normalize_place_name`]). Unfiltered by validity
    /// unless `on` is given. Ordered open-ended eras first, then later
    /// `valid_to`, then later `valid_from`; `limit` caps the count.
    fn search(&self, name: &str, on: Option<Date>, limit: Option<usize>) -> Vec<BirthPlace>;

    /// The attributable era of `code` for `birth_date`; see
    /// [`attributable_era`].
    fn attributable_era(&self, code: &BirthPlaceCode, birth_date: Date) -> Option<BirthPlace> {
        let eras = self.eras(code);
        attributable_era(&eras, birth_date).cloned()
    }

    /// Whether `code` is attributable for `birth_date` (ADR-0003): at least
    /// one era was valid on it or on a later date.
    fn is_attributable(&self, code: &BirthPlaceCode, birth_date: Date) -> bool {
        self.attributable_era(code, birth_date).is_some()
    }
}

/// A [`BirthPlaceRepository`] holding every record in memory.
#[derive(Debug, Clone, Default)]
pub struct InMemoryBirthPlaceRepository {
    records: Vec<Entry>,
    by_code: HashMap<BirthPlaceCode, Vec<usize>>,
}

#[derive(Debug, Clone)]
struct Entry {
    place: BirthPlace,
    normalized_name: String,
}

impl InMemoryBirthPlaceRepository {
    /// Builds a repository from `places`. Insertion order breaks ties in
    /// [`search`](BirthPlaceRepository::search) ordering.
    pub fn new(places: impl IntoIterator<Item = BirthPlace>) -> Self {
        let mut repository = Self::default();
        for place in places {
            repository
                .by_code
                .entry(place.code().clone())
                .or_default()
                .push(repository.records.len());
            repository.records.push(Entry {
                normalized_name: normalize_place_name(place.name()),
                place,
            });
        }
        repository
    }

    /// Number of records (eras) held.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether the repository holds no record.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

/// `search` order: open-ended first, then later `valid_to`, then later
/// `valid_from`.
fn most_recent_first(a: &BirthPlace, b: &BirthPlace) -> Ordering {
    match (a.valid_to(), b.valid_to()) {
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(a_to), Some(b_to)) if a_to != b_to => b_to.cmp(&a_to),
        _ => b.valid_from().cmp(&a.valid_from()),
    }
}

impl BirthPlaceRepository for InMemoryBirthPlaceRepository {
    fn eras(&self, code: &BirthPlaceCode) -> Vec<BirthPlace> {
        let mut eras: Vec<BirthPlace> = self
            .by_code
            .get(code)
            .into_iter()
            .flatten()
            .map(|&i| self.records[i].place.clone())
            .collect();
        eras.sort_by_key(BirthPlace::valid_from);
        eras
    }

    fn find(&self, code: &BirthPlaceCode, on: Date) -> Option<BirthPlace> {
        self.by_code
            .get(code)?
            .iter()
            .map(|&i| &self.records[i].place)
            .find(|place| place.was_valid_on(on))
            .cloned()
    }

    fn search(&self, name: &str, on: Option<Date>, limit: Option<usize>) -> Vec<BirthPlace> {
        let needle = normalize_place_name(name);
        let mut matches: Vec<&BirthPlace> = self
            .records
            .iter()
            .filter(|e| on.is_none_or(|d| e.place.was_valid_on(d)))
            .filter(|e| e.normalized_name.contains(&needle))
            .map(|e| &e.place)
            .collect();
        matches.sort_by(|a, b| most_recent_first(a, b));
        matches
            .into_iter()
            .take(limit.unwrap_or(usize::MAX))
            .cloned()
            .collect()
    }
}
