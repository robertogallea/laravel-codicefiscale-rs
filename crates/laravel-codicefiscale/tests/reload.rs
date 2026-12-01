//! A running application picks up a new dataset without a restart (ADR-0010).

mod support;

use std::sync::Arc;

use codicefiscale::BirthPlaceDataset;
use laravel::http::client;
use laravel::testing::MakesConsoleRequests;
use laravel::validation::{Validate, ValidationError};
use laravel_codicefiscale::{BirthPlaces, CodiceFiscaleRule};
use support::Logs;

const RELOAD_TICK: &str = "codice-fiscale:reload-places";

#[laravel::input]
#[validate(anyone)]
struct Registration {
    #[validate(required, CodiceFiscaleRule::new())]
    codice_fiscale: String,
}

/// A code that is valid with the fixture dataset (Roma H501).
const ROMA: &str = "RSSMRA95E05H501W";

async fn is_valid(app: &laravel::Application, code: &str) -> bool {
    let input = Registration {
        codice_fiscale: code.into(),
    };
    match app.scope(async || input.validate().await).await {
        Ok(_) => true,
        Err(ValidationError::Invalid(_)) => false,
        Err(other) => panic!("unexpected {other:?}"),
    }
}

fn app_reading(path: &std::path::Path) -> laravel::Application {
    support::builder()
        .with_env("CODICEFISCALE_DATASET_PATH", path.to_string_lossy())
        .with_env("CODICEFISCALE_RETRY_DELAY_MS", "0")
        .create()
}

/// What another process does when it updates the dataset: an atomic save.
fn replace_dataset_on_disk(path: &std::path::Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    BirthPlaceDataset::load(support::dataset_path())
        .unwrap()
        .save(path)
        .unwrap();
}

#[laravel::test]
async fn a_dataset_that_appears_on_disk_is_picked_up_without_a_restart() {
    let (_dir, path) = support::fresh_dataset_path();
    let app = app_reading(&path);
    app.boot().await.unwrap();
    assert!(!is_valid(&app, ROMA).await, "unknown before the update");

    replace_dataset_on_disk(&path);
    app.tick(RELOAD_TICK).await.unwrap();

    assert!(
        is_valid(&app, ROMA).await,
        "known after it, with no restart"
    );
}

#[laravel::test]
async fn a_dataset_replaced_on_disk_swaps_in_atomically_and_leaves_snapshots_alone() {
    let (_dir, path) = support::fresh_dataset_path();
    replace_dataset_on_disk(&path);
    let app = app_reading(&path);
    app.boot().await.unwrap();
    let places = app.resolve::<BirthPlaces>().await;
    let before = places.current();

    // Unchanged file: nothing is reloaded, the very same repository serves.
    app.tick(RELOAD_TICK).await.unwrap();
    assert!(Arc::ptr_eq(&before, &places.current()));

    // The same records written again are a new file (new inode, new mtime).
    replace_dataset_on_disk(&path);
    app.tick(RELOAD_TICK).await.unwrap();

    assert!(
        !Arc::ptr_eq(&before, &places.current()),
        "a new repository serves"
    );
    assert!(!before.is_empty(), "the snapshot taken before is intact");
}

#[laravel::test]
async fn a_replacement_that_cannot_be_loaded_keeps_the_current_data_and_warns() {
    let (_dir, path) = support::fresh_dataset_path();
    replace_dataset_on_disk(&path);
    let app = app_reading(&path);
    app.boot().await.unwrap();
    let (logs, _guard) = Logs::capture();

    std::fs::write(&path, "not json").unwrap();
    app.tick(RELOAD_TICK)
        .await
        .expect("a bad file is not a tick failure");
    app.tick(RELOAD_TICK).await.unwrap();

    assert!(is_valid(&app, ROMA).await, "the previous data still serves");
    let warnings = logs.warnings();
    assert_eq!(
        warnings.len(),
        1,
        "warned once for the one bad file: {warnings:?}"
    );
    assert!(
        warnings[0].contains("keeping the current birthplace data"),
        "{warnings:?}"
    );

    // The next good file is picked up again.
    replace_dataset_on_disk(&path);
    app.tick(RELOAD_TICK).await.unwrap();
    assert!(is_valid(&app, ROMA).await);
}

#[laravel::test]
async fn the_update_command_swaps_the_repository_of_the_application_it_runs_in() {
    let (_dir, path) = support::fresh_dataset_path();
    let app = app_reading(&path);
    app.boot().await.unwrap();
    assert!(!is_valid(&app, ROMA).await, "unknown before the update");
    let http = app
        .scope(async || support::serve_fixtures(client::fake().prevent_stray_requests()))
        .await;

    app.command("codice-fiscale:update-places")
        .await
        .assert_successful();

    // No tick, no restart.
    assert!(is_valid(&app, ROMA).await, "known after the update");
    drop(http);
}
