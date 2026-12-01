//! The service provider: config section and shared repository.

use std::io::ErrorKind;
use std::sync::Arc;

use codicefiscale::{BirthPlaceDataset, DatasetError, InMemoryBirthPlaceRepository};
use laravel::config::{Config, Env};
use laravel::container::{Container, Inject, Registrar};
use laravel::foundation::ServiceProvider;
use laravel::time::ToSpan;

use crate::command::UpdatePlaces;
use crate::config::CodiceFiscaleConfig;
use crate::install_skill::InstallSkill;
use crate::places::{BirthPlaces, Stamp};

/// The name of the tick that reloads the dataset when its file is replaced.
pub const RELOAD_TICK: &str = "codice-fiscale:reload-places";

async fn reload_places(places: Inject<BirthPlaces>) -> laravel::Result<()> {
    let places: Arc<BirthPlaces> = places.into();
    places.reload_if_changed().await?;
    Ok(())
}

/// Wires the package into an application: add it with
/// `providers.add(CodiceFiscaleServiceProvider)`.
///
/// It sets the [`CodiceFiscaleConfig`] section, registers [`BirthPlaces`] as a
/// shared singleton, loads the dataset file when the application boots, and
/// registers a tick ([`RELOAD_TICK`]) that picks up a replaced dataset file. A
/// missing dataset file is not an error: the application boots with an empty
/// repository and logs a warning. A file that exists but cannot be read, or
/// that declares an unknown format version, stops the boot.
pub struct CodiceFiscaleServiceProvider;

impl ServiceProvider for CodiceFiscaleServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let section = CodiceFiscaleConfig::from_env(config, env);
        config.set(section);
    }

    fn register(&self, app: &mut Registrar) {
        app.commands().add::<UpdatePlaces>();
        app.commands().add::<InstallSkill>();
        let interval = app
            .config()
            .section::<CodiceFiscaleConfig>()
            .reload_interval_secs;
        if interval > 0 {
            app.ticks()
                .every(i64::from(interval).seconds(), reload_places)
                .name(RELOAD_TICK);
        }
        app.singleton(|app| async move {
            let path = app
                .config()
                .section::<CodiceFiscaleConfig>()
                .dataset_path
                .clone();
            // Stamp before loading: a file replaced in between is then
            // reloaded once more, never missed.
            let stamp = Stamp::of(&path);
            let repository = match BirthPlaceDataset::load(&path) {
                Ok(dataset) => dataset.into_repository(),
                Err(DatasetError::Io(error)) if error.kind() == ErrorKind::NotFound => {
                    tracing::warn!(
                        path = %path.display(),
                        "no birthplace dataset found; every codice fiscale will fail validation \
                         with `unknown_birth_place` until `codice-fiscale:update-places` has run"
                    );
                    InMemoryBirthPlaceRepository::default()
                }
                Err(error) => return Err(laravel::Error::from(error)),
            };
            Ok(BirthPlaces::new(repository, path, stamp))
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.resolve::<BirthPlaces>().await?;
        Ok(())
    }
}
