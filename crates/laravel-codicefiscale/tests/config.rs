//! The package's config section and what the provider leaves alone.

mod support;

use laravel::Application;
use laravel::config::Env;
use laravel::foundation::StartupError;
use laravel_codicefiscale::{
    CodiceFiscaleConfig, CodiceFiscaleServiceProvider, Locale, MessageKey,
};

fn app_with_env(vars: &[(&str, &str)]) -> Application {
    Application::configure()
        .replace_env(Env::from_iter(
            [("APP_BASE_PATH", "/srv/app")]
                .into_iter()
                .chain(vars.iter().copied()),
        ))
        .with_providers(|providers| {
            providers.add(CodiceFiscaleServiceProvider);
        })
        .create()
}

#[test]
fn the_defaults_match_the_php_package() {
    let app = app_with_env(&[]);
    let config = app.config().section::<CodiceFiscaleConfig>();

    assert_eq!(
        config.dataset_path,
        std::path::Path::new("/srv/app/storage/codicefiscale/places.json")
    );
    assert_eq!(config.max_age, 120);
    assert_eq!(config.locale, Locale::En);
    assert!(config.messages.is_empty());
    assert_eq!(
        config.sources.municipalities,
        "https://www.anagrafenazionale.interno.it/wp-content/uploads/ANPR_archivio_comuni.csv"
    );
    assert_eq!(
        config.sources.suppressed_municipalities,
        "https://situas.istat.it/ShibO2Module/api/Report/Spool/1861-03-17/128"
    );
    assert_eq!(
        config.sources.countries,
        "https://www.anagrafenazionale.interno.it/wp-content/uploads/tabella_2_statiesteri.xlsx"
    );
    assert_eq!(
        config.sources.historical_countries,
        "https://situas-servizi.istat.it/publish/reportspooljson?pfun=469&pdata=01/01/1990"
    );
    assert_eq!(
        config.retry_delay_ms, 2000,
        "PHP waits 2 seconds between attempts"
    );
    assert_eq!(config.reload_interval_secs, 10);
}

#[test]
fn every_key_reads_from_the_environment() {
    let app = app_with_env(&[
        ("CODICEFISCALE_DATASET_PATH", "/data/places.json"),
        ("CODICEFISCALE_MAX_AGE", "99"),
        ("CODICEFISCALE_LOCALE", "it"),
        ("CODICEFISCALE_RETRY_DELAY_MS", "50"),
        ("CODICEFISCALE_RELOAD_INTERVAL", "30"),
        ("CODICEFISCALE_MESSAGE_MISMATCH", "No match for :field."),
        (
            "CODICEFISCALE_SOURCE_MUNICIPALITIES",
            "https://example.test/anpr.csv",
        ),
        (
            "CODICEFISCALE_SOURCE_SUPPRESSED_MUNICIPALITIES",
            "https://example.test/soppressi",
        ),
        (
            "CODICEFISCALE_SOURCE_COUNTRIES",
            "https://example.test/stati.xlsx",
        ),
        (
            "CODICEFISCALE_SOURCE_HISTORICAL_COUNTRIES",
            "https://example.test/storico",
        ),
    ]);
    let config = app.config().section::<CodiceFiscaleConfig>();
    assert_eq!(config.retry_delay_ms, 50);
    assert_eq!(config.reload_interval_secs, 30);

    assert_eq!(
        config.dataset_path,
        std::path::Path::new("/data/places.json")
    );
    assert_eq!(config.max_age, 99);
    assert_eq!(config.locale, Locale::It);
    assert_eq!(
        config.messages.iter().collect::<Vec<_>>(),
        [(&MessageKey::Mismatch, &"No match for :field.".to_owned())]
    );
    assert_eq!(
        config.sources.municipalities,
        "https://example.test/anpr.csv"
    );
    assert_eq!(
        config.sources.suppressed_municipalities,
        "https://example.test/soppressi"
    );
    assert_eq!(config.sources.countries, "https://example.test/stati.xlsx");
    assert_eq!(
        config.sources.historical_countries,
        "https://example.test/storico"
    );
}

#[test]
fn an_unknown_locale_stops_the_application_from_starting() {
    let error = Application::configure()
        .replace_env(Env::from_iter([("CODICEFISCALE_LOCALE", "fr")]))
        .with_providers(|providers| {
            providers.add(CodiceFiscaleServiceProvider);
        })
        .try_create()
        .unwrap_err();

    assert!(matches!(error, StartupError::Env(_)), "{error}");
    assert!(
        error.to_string().contains("CODICEFISCALE_LOCALE"),
        "{error}"
    );
}

#[laravel::test]
async fn booting_leaves_the_datasets_directory_as_it_found_it() {
    // The dataset is a file, never a table: nothing but it exists beside it,
    // no SQLite file, no migration.
    let app = support::app();
    app.boot().await.unwrap();

    let dir = support::dataset_path().parent().unwrap().to_path_buf();
    let names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["places.json"]);
}
