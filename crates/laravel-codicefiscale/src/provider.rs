//! The service provider: config section and shared repository.

use std::io::ErrorKind;

use codicefiscale::{BirthPlaceDataset, DatasetError, InMemoryBirthPlaceRepository};
use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::config::CodiceFiscaleConfig;
use crate::places::BirthPlaces;

/// Wires the package into an application: add it with
/// `providers.add(CodiceFiscaleServiceProvider)`.
///
/// It sets the [`CodiceFiscaleConfig`] section, registers [`BirthPlaces`] as a
/// shared singleton, and loads the dataset file when the application boots. A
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
        app.singleton(|app| async move {
            let path = &app.config().section::<CodiceFiscaleConfig>().dataset_path;
            let repository = match BirthPlaceDataset::load(path) {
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
            Ok(BirthPlaces::new(repository))
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.resolve::<BirthPlaces>().await?;
        Ok(())
    }
}
