//! `fake_codice_fiscale` in a factory (seam 5): the same `Faker::seed` gives
//! the same codici fiscali, and every one is a valid codice fiscale.

use codicefiscale::CodiceFiscale;
use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::db;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel_codicefiscale::{CodiceFiscaleColumn, fake_codice_fiscale};

#[model]
pub struct Person {
    pub id: i64,
    pub fiscal_code: CodiceFiscaleColumn,
}

#[factory(Person)]
pub struct PersonFactory;

impl PersonFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Person> {
        create!(Person {
            fiscal_code: CodiceFiscaleColumn::from(fake_codice_fiscale(fake)),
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

async fn create_table() -> laravel::Result<()> {
    db::default_connection()?
        .schema()
        .create("people", |table| {
            table.id();
            table.string("fiscal_code");
        })
        .await?;
    Ok(())
}

async fn seeded_codes(seed: u64, count: usize) -> laravel::Result<Vec<String>> {
    Faker::seed(seed);
    let people = Person::factory().count(count).create().await?;
    Ok(people
        .iter()
        .map(|person| person.fiscal_code.as_str().to_owned())
        .collect())
}

#[laravel::test(app = app)]
async fn the_same_seed_gives_the_same_codici_fiscali() -> laravel::Result<()> {
    create_table().await?;

    let first = seeded_codes(42, 20).await?;
    let second = seeded_codes(42, 20).await?;
    let other = seeded_codes(43, 20).await?;

    assert_eq!(first, second);
    assert_ne!(first, other);
    Ok(())
}

#[laravel::test(app = app)]
async fn every_fake_code_is_a_valid_canonical_codice_fiscale() -> laravel::Result<()> {
    create_table().await?;

    for code in seeded_codes(7, 50).await? {
        let cf: CodiceFiscale = code.parse()?;
        assert!(cf.has_valid_check_character(), "{code}");
        assert_eq!(cf.canonical(), cf, "{code} is the canonical form");
    }
    Ok(())
}
