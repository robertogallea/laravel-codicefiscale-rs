//! `fake_codice_fiscale_on` with a reference date earlier than some places'
//! current eras (or before 1900): it only draws places already valid then, keeps its output for
//! dates from 2000-01-01 on, and panics clearly before 1889-08-12.

use std::sync::Mutex;

use codicefiscale::faker::known_birth_places;
use codicefiscale::{CodiceFiscale, InMemoryBirthPlaceRepository, Validator};
use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::db;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::civil::{Date, date};
use laravel_codicefiscale::{CodiceFiscaleColumn, fake_codice_fiscale_on};
use std::sync::Arc;

/// The reference date the factory below draws as of. Only
/// `the_reference_date_decides_which_places_are_drawn` sets it, so tests do not
/// race on it.
static REFERENCE: Mutex<Option<Date>> = Mutex::new(None);

#[model]
pub struct Person {
    pub id: i64,
    pub fiscal_code: CodiceFiscaleColumn,
}

#[factory(Person)]
pub struct PersonFactory;

impl PersonFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Person> {
        let reference = REFERENCE.lock().unwrap().expect("a reference date");
        create!(Person {
            fiscal_code: CodiceFiscaleColumn::from(fake_codice_fiscale_on(fake, reference)),
        })
    }
}

/// The same, fixed at a date before every place.
#[model]
pub struct Early {
    pub id: i64,
    pub fiscal_code: CodiceFiscaleColumn,
}

#[factory(Early)]
pub struct EarlyFactory;

impl EarlyFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Early> {
        create!(Early {
            fiscal_code: CodiceFiscaleColumn::from(fake_codice_fiscale_on(fake, date(1889, 8, 11))),
        })
    }
}

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_config(|config, _| {
            config.database.default = "app".into();
            config
                .database
                .add_connection("app", ConnectionConfig::new("sqlite::memory:"));
        })
        .create()
}

async fn create_tables() -> laravel::Result<()> {
    let connection = db::default_connection()?;
    connection
        .schema()
        .create("people", |table| {
            table.id();
            table.string("fiscal_code");
        })
        .await?;
    connection
        .schema()
        .create("earlies", |table| {
            table.id();
            table.string("fiscal_code");
        })
        .await?;
    Ok(())
}

async fn seeded(reference: Date, seed: u64, count: usize) -> laravel::Result<Vec<String>> {
    *REFERENCE.lock().unwrap() = Some(reference);
    Faker::seed(seed);
    let people = Person::factory().count(count).create().await?;
    Ok(people
        .iter()
        .map(|person| person.fiscal_code.as_str().to_owned())
        .collect())
}

#[laravel::test(app = app)]
async fn the_reference_date_decides_which_places_are_drawn() -> laravel::Result<()> {
    create_tables().await?;
    let places = known_birth_places();

    // Early references: only places already valid, dates not after it.
    for reference in [
        date(1950, 1, 1),
        date(1889, 8, 12),
        date(1899, 12, 31),
        date(1999, 4, 16),
    ] {
        let repository = Arc::new(InMemoryBirthPlaceRepository::new(places.clone()));
        let validator = Validator::new(repository, reference);
        for code in seeded(reference, 9, 150).await? {
            let cf: CodiceFiscale = code.parse()?;
            // A two-digit year never resolves before 1900, so only references
            // from 1900 on give codici fiscali that validate.
            if reference >= date(1900, 1, 1) {
                let result = validator.validate(cf.as_str());
                assert!(
                    result.is_valid(),
                    "{reference} {code}: {:?}",
                    result.errors()
                );
            }
            let place = places
                .iter()
                .find(|p| p.code().as_str() == &code[11..15])
                .unwrap();
            assert!(place.valid_from() <= reference, "{reference} {code}");
        }
    }

    // From 2000-01-01 on, the output of 0.1.0 is unchanged (captured before
    // the fix).
    let pins: [(Date, u64, [&str; 4]); 6] = [
        (
            date(2000, 1, 1),
            7,
            [
                "BRELSE39L08G273N",
                "GLDLBY98S60F205J",
                "RBRCNL75P58D612T",
                "RCHGVN38B19F839L",
            ],
        ),
        (
            date(2000, 1, 1),
            42,
            [
                "STRKRA98C44F205X",
                "BRTVNN63B55A944Z",
                "DBBMRL59L08A944O",
                "BRNJYA45H67A662U",
            ],
        ),
        (
            date(2005, 3, 10),
            7,
            [
                "BRELSE40D04G273Z",
                "GLDLBY01P53F205E",
                "RBRCNL78R62D612O",
                "RCHGVN38R14F839H",
            ],
        ),
        (
            date(2005, 3, 10),
            42,
            [
                "STRKRA99H58F205V",
                "BRTVNN65C65A944H",
                "DBBMRL61D28A944N",
                "BRNJYA46C43A662X",
            ],
        ),
        (
            date(2026, 12, 1),
            7,
            [
                "BRELSE43E10G273X",
                "GLDLBY13H68F205G",
                "RBRCNL91R44D612N",
                "RCHGVN41L04F839X",
            ],
        ),
        (
            date(2026, 12, 1),
            42,
            [
                "STRKRA04S52F205D",
                "BRTVNN74A59A944L",
                "DBBMRL68S17A944W",
                "BRNJYA49A48A662I",
            ],
        ),
    ];
    for (reference, seed, expected) in pins {
        assert_eq!(
            seeded(reference, seed, 4).await?,
            expected,
            "{reference} {seed}"
        );
    }
    Ok(())
}

#[laravel::test(app = app)]
#[should_panic(
    expected = "faker: reference date 1889-08-11 is before 1889-08-12, the earliest date a known birthplace is valid from"
)]
async fn a_reference_before_every_place_panics_with_a_clear_message() {
    create_tables().await.unwrap();
    for _ in 0..50 {
        Early::factory().create().await.unwrap();
    }
}
