//! A fake codice fiscale from the framework's `Faker` (the `fake` feature).

use codicefiscale::faker::{birth_date_range, known_birth_places};
use codicefiscale::{BirthPlace, CodiceFiscale, Gender, Generator, Person};
use laravel::model::Faker;
use laravel::time::civil::Date;

/// A random, structurally valid [`CodiceFiscale`] for a factory or a seeder,
/// as seen from today's date on the framework's clock.
///
/// It draws only from `Faker`'s own methods, so `Faker::seed` (and the seed
/// `#[laravel::test]` sets from the test's name) makes it reproducible. The
/// birthplace is one of the ten fixed municipalities of
/// [`codicefiscale::faker::known_birth_places`], so no dataset is needed. The
/// code is built by the real `Generator`: its check character is right and it
/// is in canonical form (no omocodia substitution).
///
/// ```no_run
/// use laravel::model::{Faker, IntoCreate, create, factory, model};
/// use laravel_codicefiscale::{CodiceFiscaleColumn, fake_codice_fiscale};
///
/// #[model]
/// pub struct Person {
///     pub id: i64,
///     pub fiscal_code: CodiceFiscaleColumn,
/// }
///
/// #[factory(Person)]
/// pub struct PersonFactory;
///
/// impl PersonFactory {
///     fn definition(fake: &mut Faker) -> impl IntoCreate<Person> {
///         create!(Person { fiscal_code: CodiceFiscaleColumn::from(fake_codice_fiscale(fake)) })
///     }
/// }
/// ```
///
/// # Panics
///
/// Outside an application, because it reads the framework clock. Use
/// [`fake_codice_fiscale_on`] to pass the date yourself, which also panics when
/// the date is before 1889-08-12 (see there).
pub fn fake_codice_fiscale(fake: &mut Faker) -> CodiceFiscale {
    fake_codice_fiscale_on(fake, laravel::now().date())
}

/// Like [`fake_codice_fiscale`], with the reference date given: birth dates
/// fall in the 100 years up to `reference`, so the same seed and the same
/// date give the same code on any day.
///
/// Only the known birthplaces already valid on `reference` are drawn, in the
/// order of `known_birth_places()`, so an early date narrows the choice
/// (Venezia's current era starts on 1999-04-17, Torino's on 1889-08-12). For a
/// `reference` on or after 1900-01-01 birth dates are never before 1900-01-01,
/// because a two-digit year does not resolve to the 1800s; for an earlier one
/// the codice fiscale cannot validate. For any `reference` from 2000-01-01 on
/// the output is the same as in 0.1.0.
///
/// # Panics
///
/// When `reference` is before 1889-08-12, the earliest era start among the
/// known birthplaces, with the message "faker: reference date YYYY-MM-DD is
/// before 1889-08-12, the earliest date a known birthplace is valid from".
/// [`fake_codice_fiscale`] panics this way only if the framework clock is set
/// before that date.
pub fn fake_codice_fiscale_on(fake: &mut Faker, reference: Date) -> CodiceFiscale {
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
    let places: Vec<BirthPlace> = all
        .into_iter()
        .filter(|place| place.valid_from() <= reference)
        .collect();
    let place = fake.pick(&places);
    let gender = *fake.pick(&[Gender::Male, Gender::Female]);
    let (from, to) = birth_date_range(place, reference);
    let birth_date = fake.date_between(from, to);
    let person = Person::new(
        fake.first_name(),
        fake.last_name(),
        birth_date,
        place.code().clone(),
        gender,
    );
    Generator::new()
        .generate(&person)
        .expect("a fake person always has an encodable birth year")
}
