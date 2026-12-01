//! Downloading the four sources with the framework's HTTP client.
//!
//! The retry policy is the PHP package's (`DownloadRetryPolicy`): three
//! attempts, a pause between them, and only for a failure a retry can fix: a
//! dropped connection, a server error, or an ISTAT page cut short. A client
//! error (4xx) fails at once. The loop is ours rather than the client's
//! `retry` because that one cannot see a response whose body was cut short
//! after a `200`.

use std::time::Duration;

use laravel::http::client::{self, Error as HttpError};

use crate::config::CodiceFiscaleConfig;

const ATTEMPTS: u32 = 3;

/// ISTAT's page size, as in PHP. The report is fetched in pages because the
/// public endpoint cuts a large one short.
const PAGE_SIZE: usize = 200;

/// A guard against a changed API sending the fetch round in circles.
const MAX_PAGES: usize = 200;

#[derive(Debug)]
enum Failure {
    Http(HttpError),
    /// A 2xx response that is not a complete JSON page.
    IncompletePage(String),
}

impl Failure {
    fn is_transient(&self) -> bool {
        match self {
            Self::Http(HttpError::Connection(_)) | Self::IncompletePage(_) => true,
            Self::Http(error) => error.response().is_some_and(|r| r.server_error()),
        }
    }
}

impl From<Failure> for laravel::Error {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Http(error) => error.into(),
            Failure::IncompletePage(message) => laravel::Error::from(IncompletePage(message)),
        }
    }
}

#[derive(Debug)]
struct IncompletePage(String);

impl std::fmt::Display for IncompletePage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for IncompletePage {}

/// Runs `attempt` up to [`ATTEMPTS`] times, pausing between them, while it
/// fails with something a retry can fix.
async fn retrying<T, Fut>(
    config: &CodiceFiscaleConfig,
    mut attempt: impl FnMut() -> Fut,
) -> laravel::Result<T>
where
    Fut: Future<Output = Result<T, Failure>>,
{
    let mut number = 1;
    loop {
        match attempt().await {
            Ok(value) => return Ok(value),
            Err(failure) if failure.is_transient() && number < ATTEMPTS => {
                number += 1;
                if config.retry_delay_ms > 0 {
                    laravel::task::sleep(Duration::from_millis(config.retry_delay_ms)).await;
                }
            }
            Err(failure) => return Err(failure.into()),
        }
    }
}

pub(crate) async fn bytes(config: &CodiceFiscaleConfig, url: &str) -> laravel::Result<Vec<u8>> {
    retrying(config, || async {
        let response = client::get(url)
            .ensure_successful()
            .await
            .map_err(Failure::Http)?;
        Ok(response.bytes().to_vec())
    })
    .await
}

/// ISTAT's paged report, as `{"resultset": [...]}` pages the core parses.
///
/// Each page is retried on its own. The fetch fails unless it collects
/// exactly the number of rows the report declares in `totalRows`, so a short
/// report is never accepted.
pub(crate) async fn istat_pages(
    config: &CodiceFiscaleConfig,
    base_url: &str,
) -> laravel::Result<Vec<Vec<u8>>> {
    let first = istat_page(config, base_url, 1).await?;
    let total = first.total;
    let pages = total.div_ceil(PAGE_SIZE).max(1);
    if pages > MAX_PAGES {
        return Err(laravel::Error::from(IncompletePage(format!(
            "The ISTAT report at \"{base_url}\" declares {total} rows, more than {MAX_PAGES} pages \
             of {PAGE_SIZE}."
        ))));
    }

    let mut collected = first.rows.len();
    let mut out = vec![first.encoded()];
    for number in 2..=pages {
        let page = istat_page(config, base_url, number).await?;
        collected += page.rows.len();
        out.push(page.encoded());
    }
    if collected != total {
        return Err(laravel::Error::from(IncompletePage(format!(
            "The ISTAT report at \"{base_url}\" collected {collected} of {total} rows."
        ))));
    }
    Ok(out)
}

struct Page {
    total: usize,
    rows: Vec<serde_json::Value>,
}

impl Page {
    fn encoded(self) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({ "resultset": self.rows }))
            .expect("rows that were JSON are JSON")
    }
}

async fn istat_page(
    config: &CodiceFiscaleConfig,
    base_url: &str,
    number: usize,
) -> laravel::Result<Page> {
    let url = format!("{base_url}?PageNum={number}&PageSize={PAGE_SIZE}");
    retrying(config, || async {
        // The endpoint answers 400 to an empty JSON array and 411 to no body.
        let response = client::post(&url)
            .body("{}", "application/json")
            .ensure_successful()
            .await
            .map_err(Failure::Http)?;
        let incomplete = || {
            Failure::IncompletePage(format!(
                "The ISTAT report page \"{url}\" is not a complete JSON page."
            ))
        };
        let page: serde_json::Value =
            serde_json::from_slice(response.bytes()).map_err(|_| incomplete())?;
        let total = page["totalRows"].as_u64().ok_or_else(incomplete)?;
        let rows = page["body"].as_array().ok_or_else(incomplete)?.clone();
        Ok(Page {
            total: usize::try_from(total).map_err(|_| incomplete())?,
            rows,
        })
    })
    .await
}
