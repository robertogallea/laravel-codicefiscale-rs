//! The `codice-fiscale:update-places` command.

use codicefiscale::sources::{Download, SourceFiles, build_dataset};
use laravel::config::Section;
use laravel::console::{Console, clap};
use laravel::container::Inject;

use crate::config::CodiceFiscaleConfig;
use crate::download;
use crate::places::BirthPlaces;

/// Downloads every configured source, rebuilds the birthplace dataset and
/// writes it atomically.
#[derive(clap::Parser)]
#[command(name = "codice-fiscale:update-places")]
pub struct UpdatePlaces;

#[laravel::console::command]
impl UpdatePlaces {
    async fn handle(
        self,
        console: &mut Console,
        config: Section<CodiceFiscaleConfig>,
        places: Inject<BirthPlaces>,
    ) -> laravel::Result<()> {
        let sources = &config.sources;
        console.info("Downloading ANPR comuni archive...");
        let anpr = download::bytes(&config, &sources.municipalities).await?;
        console.info("Downloading ISTAT suppressed-comuni report...");
        let suppressed = download::istat_pages(&config, &sources.suppressed_municipalities).await?;
        console.info("Downloading MAECI stati-esteri table...");
        let maeci = download::bytes(&config, &sources.countries).await?;
        console.info("Downloading ISTAT historical foreign-countries report...");
        let historical = download::bytes(&config, &sources.historical_countries).await?;

        let downloaded_on = laravel::now().date();
        let dataset = build_dataset(&SourceFiles {
            anpr_comuni: Download {
                content: &anpr,
                downloaded_on,
            },
            istat_suppressed_comuni: Download {
                content: suppressed.iter().map(Vec::as_slice).collect(),
                downloaded_on,
            },
            maeci_stati_esteri: Download {
                content: &maeci,
                downloaded_on,
            },
            istat_historical_countries: Download {
                content: &historical,
                downloaded_on,
            },
        })?;

        let domestic = dataset.places().filter(|p| p.is_domestic()).count();
        let foreign = dataset.places().count() - domestic;
        if let Some(parent) = config.dataset_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        dataset.save(&config.dataset_path)?;
        // Swap in this process's repository directly; other processes notice
        // the replaced file on their next reload check.
        places.swap_in_written(dataset.into_repository());
        console.line(format!(
            "Wrote {domestic} domestic and {foreign} foreign birthplaces to {}.",
            config.dataset_path.display()
        ));
        Ok(())
    }
}
