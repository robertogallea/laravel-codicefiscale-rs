//! Shared test-app plumbing: a dataset built from the PHP package's fixture
//! files, and applications booted with the provider.

#![allow(dead_code)] // each test binary uses a different part

use std::path::PathBuf;
use std::sync::OnceLock;

use codicefiscale::sources::{Download, SourceFiles, build_dataset};
use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel_codicefiscale::CodiceFiscaleServiceProvider;
use tempfile::TempDir;

fn fixture(name: &str) -> Vec<u8> {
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
