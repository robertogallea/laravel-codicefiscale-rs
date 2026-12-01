//! The codice fiscale model column types on in-memory SQLite (ADR-0012, seam 3).

use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::db;
use laravel::model::{create, model};
use laravel_codicefiscale::{CodiceFiscaleColumn, LenientCodiceFiscaleColumn};

#[model]
pub struct Person {
    pub id: i64,
    pub fiscal_code: CodiceFiscaleColumn,
    pub legacy_code: LenientCodiceFiscaleColumn,
}

#[model]
pub struct Contact {
    pub id: i64,
    pub fiscal_code: Option<CodiceFiscaleColumn>,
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
            table.string("legacy_code").nullable();
        })
        .await?;
    db::default_connection()?
        .schema()
        .create("contacts", |table| {
            table.id();
            table.string("fiscal_code").nullable();
        })
        .await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn a_valid_value_round_trips_through_a_model() -> laravel::Result<()> {
    create_table().await?;
    let code = "RSSMRA95E05F205Z".parse::<CodiceFiscaleColumn>()?;

    let created = create!(Person {
        fiscal_code: code.clone(),
        legacy_code: LenientCodiceFiscaleColumn::default()
    })
    .await?;
    let fresh = created.fresh().await?.expect("the row exists");

    assert_eq!(fresh.fiscal_code, code);
    assert_eq!(fresh.fiscal_code.as_str(), "RSSMRA95E05F205Z");
    Ok(())
}

/// Inserts a row behind the column type's back, like a legacy row, a seeder or
/// a write from outside the application.
async fn insert_raw(fiscal_code: &str, legacy_code: Option<&str>) -> laravel::Result<()> {
    db::query!(
        "INSERT INTO people (fiscal_code, legacy_code) VALUES ({fiscal_code}, {legacy_code})"
    )
    .insert()
    .await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn garbage_in_a_non_null_column_is_a_decode_error() -> laravel::Result<()> {
    create_table().await?;
    insert_raw("not-a-real-code", None).await?;

    let error = Person::find(1).await.expect_err("garbage must not decode");

    assert!(
        format!("{error:#}").contains("fiscal_code"),
        "the error names the column: {error:#}"
    );
    Ok(())
}

#[laravel::test(app = app)]
async fn garbage_in_a_lenient_column_reads_as_none() -> laravel::Result<()> {
    create_table().await?;
    insert_raw("RSSMRA95E05F205Z", Some("not-a-real-code")).await?;
    insert_raw("RSSMRA95E05F205Z", None).await?;
    insert_raw("RSSMRA95E05F205Z", Some("rssmra95e05f205z")).await?;

    let garbage = Person::find(1).await?.expect("row 1");
    let null = Person::find(2).await?.expect("row 2");
    let valid = Person::find(3).await?.expect("row 3");

    assert_eq!(garbage.legacy_code.get(), None, "garbage reads as None");
    assert_eq!(null.legacy_code.get(), None, "NULL reads as None");
    // A legacy row in lower case is structurally valid after normalization,
    // like PHP's tryFrom().
    assert_eq!(
        valid.legacy_code.get().map(CodiceFiscaleColumn::as_str),
        Some("RSSMRA95E05F205Z")
    );
    Ok(())
}

/// The corpus's `format` cases. PHP's cast stores
/// `CodiceFiscale::from($value)->value()` for a string (and `->value()` for an
/// instance), and refuses an invalid one before the insert. `value()` is the
/// normalized form, which the corpus records as `try_from` (null where `from()`
/// throws), so the cast's stored string for an input is its `try_from`.
fn format_cases() -> Vec<(String, Option<String>)> {
    let corpus: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/golden/structural.json"))
            .expect("the corpus is JSON");
    corpus["sections"]["format"]
        .as_array()
        .expect("a format section")
        .iter()
        .map(|case| {
            (
                case["input"].as_str().expect("input").to_owned(),
                case["try_from"].as_str().map(str::to_owned),
            )
        })
        .collect()
}

#[laravel::test(app = app)]
async fn the_stored_string_is_what_the_php_cast_stores() -> laravel::Result<()> {
    create_table().await?;
    let cases = format_cases();
    assert!(cases.len() > 20, "the corpus has the format cases");
    let mut stored_cases = 0;

    for (input, php_stores) in cases {
        match (input.parse::<CodiceFiscaleColumn>(), php_stores) {
            (Ok(code), Some(php_stores)) => {
                let person = create!(Person {
                    fiscal_code: code,
                    legacy_code: LenientCodiceFiscaleColumn::default()
                })
                .await?;
                let stored = db::table("people")
                    .filter(db::col("id").eq(person.id))
                    .value::<String>("fiscal_code")
                    .await?;
                assert_eq!(stored, Some(php_stores), "stored form of {input:?}");
                stored_cases += 1;
            }
            // PHP refuses to write it (`from()` throws).
            (Err(_), None) => {}
            (parsed, php_stores) => {
                panic!("{input:?}: parsed {parsed:?} but PHP stores {php_stores:?}")
            }
        }
    }
    assert!(stored_cases > 10, "normalization cases were written");
    Ok(())
}

#[laravel::test(app = app)]
async fn the_columns_work_in_a_where_clause() -> laravel::Result<()> {
    create_table().await?;
    let first: CodiceFiscaleColumn = "RSSMRA95E05F205Z".parse()?;
    let second: CodiceFiscaleColumn = "RSSMRA95E05H501W".parse()?;
    create!(Person {
        fiscal_code: first.clone(),
        legacy_code: second.clone()
    })
    .await?;
    create!(Person {
        fiscal_code: second.clone(),
        legacy_code: LenientCodiceFiscaleColumn::default()
    })
    .await?;

    let by_code = Person::first_where(Person::fiscal_code.eq(&second))
        .await?
        .expect("a row has the second code");
    assert_eq!(by_code.id, 2);

    let by_legacy = Person::first_where(Person::legacy_code.eq(&second))
        .await?
        .expect("a row has the second code as its legacy code");
    assert_eq!(by_legacy.id, 1);

    // A lower-case input is normalized before it is compared.
    let typed: CodiceFiscaleColumn = " rssmra95e05f205z ".parse()?;
    let found = Person::first_where(Person::fiscal_code.eq(typed)).await?;
    assert_eq!(found.map(|person| person.id), Some(1));
    Ok(())
}

#[test]
fn the_column_converts_to_and_from_the_core_value() {
    let core: codicefiscale::CodiceFiscale = "RSSMRA95E05F205Z".parse().unwrap();

    let column = CodiceFiscaleColumn::from(core.clone());
    let lenient = LenientCodiceFiscaleColumn::from(core.clone());

    assert_eq!(column.codice_fiscale(), &core);
    assert_eq!(codicefiscale::CodiceFiscale::from(column), core);
    assert_eq!(
        Option::<codicefiscale::CodiceFiscale>::from(lenient),
        Some(core)
    );
}

/// `Option<CodiceFiscaleColumn>` is a nullable column that still fails on
/// garbage: the framework decodes an `Option<T>` through `T`, so only
/// `LenientCodiceFiscaleColumn` can read garbage as `None`.
#[laravel::test(app = app)]
async fn an_option_of_the_strict_column_reads_null_but_not_garbage() -> laravel::Result<()> {
    create_table().await?;
    let null = None::<&str>;
    let garbage = "not-a-real-code";
    db::query!("INSERT INTO contacts (fiscal_code) VALUES ({null})")
        .insert()
        .await?;
    db::query!("INSERT INTO contacts (fiscal_code) VALUES ({garbage})")
        .insert()
        .await?;

    assert_eq!(Contact::find(1).await?.expect("row 1").fiscal_code, None);
    assert!(Contact::find(2).await.is_err());
    Ok(())
}
