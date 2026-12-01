//! Shared test-app plumbing: a dataset built from the PHP package's fixture
//! files, and applications booted with the provider.

#![allow(dead_code)] // each test binary uses a different part

use std::path::PathBuf;
use std::sync::OnceLock;

use codicefiscale::sources::{Download, SourceFiles, build_dataset};
use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::http::client::{FakeHandler, FakeResponse, HttpFake, Request, response};
use laravel::validation::{Validate, ValidationError};
use laravel_codicefiscale::CodiceFiscaleServiceProvider;
use tempfile::TempDir;

pub fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/../../tests/golden/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&path).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

/// Writes the dataset the golden corpus was exported from, built by the core's
/// `sources` parsers from the PHP fixtures.
fn write_fixture_dataset(path: &std::path::Path) {
    let (anpr, istat_comuni, maeci, istat_paesi) = (
        fixture("anpr_comuni_sample.csv"),
        fixture("istat_comuni_soppressi_sample.json"),
        fixture("tabella_2_statiesteri_sample.xlsx"),
        fixture("istat_storico_paesi_esteri_sample.json"),
    );
    let downloaded_on = "2026-11-16".parse().unwrap();
    let dataset = build_dataset(&SourceFiles {
        anpr_comuni: Download {
            content: &anpr,
            downloaded_on,
        },
        istat_suppressed_comuni: Download {
            content: vec![&istat_comuni],
            downloaded_on,
        },
        maeci_stati_esteri: Download {
            content: &maeci,
            downloaded_on,
        },
        istat_historical_countries: Download {
            content: &istat_paesi,
            downloaded_on,
        },
    })
    .expect("the PHP fixtures build a dataset");
    dataset.save(path).expect("the dataset is written");
}

/// The fixture dataset, written once per test process.
pub fn dataset_path() -> PathBuf {
    static DIR: OnceLock<TempDir> = OnceLock::new();
    let dir = DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        write_fixture_dataset(&dir.path().join("places.json"));
        dir
    });
    dir.path().join("places.json")
}

/// An application builder with the provider, reading the fixture dataset
/// (`CODICEFISCALE_DATASET_PATH` set to it; later `with_env` calls may replace
/// that).
pub fn builder() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env(
            "CODICEFISCALE_DATASET_PATH",
            dataset_path().to_string_lossy().into_owned(),
        )
        .with_providers(|providers| {
            providers.add(CodiceFiscaleServiceProvider);
        })
}

/// An application with the provider, reading the fixture dataset.
pub fn app() -> Application {
    builder().create()
}

/// [`app`] with extra environment variables and a hook on the final config.
pub fn app_with(
    envs: impl IntoIterator<Item = (&'static str, String)>,
    configure: impl FnOnce(&mut laravel::config::Config) + 'static,
) -> Application {
    builder()
        .with_envs(envs)
        .with_config(move |config, _| configure(config))
        .create()
}

/// Captures `tracing` output as text until dropped.
#[derive(Clone, Default)]
pub struct Logs(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl Logs {
    pub fn capture() -> (Self, tracing::subscriber::DefaultGuard) {
        // Registering a never-used subscriber for the whole run keeps tracing
        // from caching this crate's callsites as disabled on another thread
        // (the framework's own tests do the same).
        static REGISTERED: std::sync::LazyLock<tracing::Dispatch> =
            std::sync::LazyLock::new(|| {
                let dispatch = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
                drop(tracing::dispatcher::set_default(&dispatch));
                dispatch
            });
        std::sync::LazyLock::force(&REGISTERED);

        let logs = Self::default();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_ansi(false)
            .with_writer(logs.clone())
            .finish();
        (logs, tracing::subscriber::set_default(subscriber))
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }

    /// The captured lines at WARN level.
    pub fn warnings(&self) -> Vec<String> {
        self.text()
            .lines()
            .filter(|line| line.contains(" WARN "))
            .map(str::to_owned)
            .collect()
    }
}

impl std::io::Write for Logs {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Logs {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Adds the four sources to `http`, each served the way its upstream does,
/// from the PHP fixture files. Patterns already on `http` answer first, so a
/// test can break one source before calling this.
pub fn serve_fixtures(http: HttpFake) -> HttpFake {
    serve_fixtures_with_pages(http, istat_pages(0))
}

/// [`serve_fixtures`], with ISTAT's suppressed-comuni endpoint answered by
/// `pages` (see [`istat_pages`]).
pub fn serve_fixtures_with_pages(http: HttpFake, pages: impl Into<FakeHandler>) -> HttpFake {
    http.with(
        "ANPR_archivio_comuni.csv",
        response().body(fixture("anpr_comuni_sample.csv")),
    )
    .with(
        "tabella_2_statiesteri.xlsx",
        response().body(fixture("tabella_2_statiesteri_sample.xlsx")),
    )
    .with("situas.istat.it/ShibO2Module/api/Report/Spool/*", pages)
    .with(
        "situas-servizi.istat.it/*pfun=469*",
        response().body(fixture("istat_storico_paesi_esteri_sample.json")),
    )
}

/// The page number a Situas request asks for.
pub fn page_number(request: &Request) -> usize {
    query_number(request, "PageNum")
}

fn query_number(request: &Request, name: &str) -> usize {
    let query = request.url().split_once('?').map_or("", |(_, query)| query);
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix(&format!("{name}=")))
        .unwrap_or_else(|| panic!("{name} is in {}", request.url()))
        .parse()
        .unwrap()
}

/// ISTAT's suppressed-comuni fixture served page by page, as the Situas
/// endpoint does. Each page declares `extra_rows` more rows than the report
/// holds, as a report that lost some would.
pub fn istat_pages(extra_rows: usize) -> impl Fn(&Request) -> FakeResponse + Send + Sync + 'static {
    let rows: Vec<serde_json::Value> =
        serde_json::from_slice::<serde_json::Value>(&fixture("istat_comuni_soppressi_sample.json"))
            .unwrap()["resultset"]
            .as_array()
            .unwrap()
            .clone();
    move |request| {
        let size = query_number(request, "PageSize");
        let start = ((page_number(request) - 1) * size).min(rows.len());
        let body = &rows[start..(start + size).min(rows.len())];
        response().json(serde_json::json!({
            "label": [],
            "totalRows": rows.len() + extra_rows,
            "body": body,
        }))
    }
}

/// Every record of the corpus's `dataset` section, in the corpus's order.
pub fn corpus_dataset() -> Vec<serde_json::Value> {
    let path = format!(
        "{}/../../tests/golden/domain.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let corpus: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    corpus["sections"]["dataset"].as_array().unwrap().clone()
}

/// A `BirthPlace` in the corpus's record shape.
pub fn corpus_record(place: &codicefiscale::BirthPlace) -> serde_json::Value {
    serde_json::json!({
        "kind": if place.is_domestic() { "domestic" } else { "foreign" },
        "code": place.code().as_str(),
        "name": place.name(),
        "province": place.province(),
        "istat_code": if place.is_domestic() { Some(place.istat_code().unwrap_or("")) } else { None },
        "country_code": place.country().map(|c| c.as_str()),
        "valid_from": place.valid_from().to_string(),
        "valid_to": place.valid_to().map(|d| d.to_string()),
    })
}

/// A dataset path inside a fresh temporary directory whose `codicefiscale`
/// subdirectory does not exist yet, like a first run on a new install.
pub fn fresh_dataset_path() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("codicefiscale/places.json");
    (dir, path)
}

/// Boots `app` and validates `input` in its scope, returning the messages for
/// the `codice_fiscale` field (none when the input is valid).
pub async fn messages_of<T: Validate + Sync>(app: &Application, input: T) -> Vec<String> {
    app.boot().await.expect("the application boots");
    match app.scope(async || input.validate().await).await {
        Ok(()) => Vec::new(),
        Err(ValidationError::Invalid(errors)) => errors
            .errors()
            .get("codice_fiscale")
            .cloned()
            .unwrap_or_default(),
        Err(ValidationError::Failed(error)) => panic!("validation could not run: {error}"),
    }
}
