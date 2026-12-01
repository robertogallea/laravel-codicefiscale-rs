//! Without a dataset file the application still boots, warns, and every code
//! fails with `unknown_birth_place` (as in PHP, where an empty repository
//! knows no birthplace).

mod support;

use laravel::validation::{Validate, ValidationError};
use laravel_codicefiscale::CodiceFiscaleRule;
use support::Logs;

#[laravel::input]
#[validate(anyone)]
struct Registration {
    #[validate(required, CodiceFiscaleRule::new())]
    codice_fiscale: String,
}

#[laravel::test]
async fn the_app_boots_with_a_warning_and_every_code_has_an_unknown_birthplace() {
    let missing = tempfile::tempdir().unwrap().path().join("places.json");
    let (logs, _guard) = Logs::capture();
    let app = support::builder()
        .with_env("CODICEFISCALE_DATASET_PATH", missing.to_string_lossy())
        .create();

    app.boot().await.expect("the app boots without a dataset");

    let at_boot = logs.warnings();
    assert_eq!(at_boot.len(), 1, "{at_boot:?}");
    assert!(
        at_boot[0].contains("no birthplace dataset found"),
        "{at_boot:?}"
    );
    assert!(
        at_boot[0].contains(&*missing.to_string_lossy()),
        "{at_boot:?}"
    );

    // A code that is valid with a dataset (Roma H501).
    let input = Registration {
        codice_fiscale: "RSSMRA95E05H501W".into(),
    };
    let Err(ValidationError::Invalid(errors)) = app.scope(async || input.validate().await).await
    else {
        panic!("every code fails without a dataset");
    };

    assert_eq!(
        errors.errors()["codice_fiscale"],
        ["The codice fiscale references a birthplace that is not recognized."]
    );
    let all = logs.warnings();
    assert_eq!(all.len(), 2, "validation warns too: {all:?}");
    assert!(all[1].contains("empty"), "{all:?}");
}

#[laravel::test]
async fn a_corrupt_dataset_stops_the_boot() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("places.json");
    std::fs::write(&path, "not json").unwrap();
    let app = support::builder()
        .with_env("CODICEFISCALE_DATASET_PATH", path.to_string_lossy())
        .create();

    let error = app
        .boot()
        .await
        .expect_err("a corrupt dataset is not ignored");

    assert!(
        error.to_string().contains("invalid birthplace dataset"),
        "{error}"
    );
}

#[laravel::test]
async fn a_dataset_with_places_logs_no_warning() {
    let (logs, _guard) = Logs::capture();
    let app = support::app();

    app.boot().await.unwrap();

    assert_eq!(logs.warnings(), Vec::<String>::new());
}
