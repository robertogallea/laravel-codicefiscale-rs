//! `codice-fiscale:update-places`, with the framework's HTTP client faked to
//! serve the PHP package's fixture files.

mod support;

use codicefiscale::BirthPlaceDataset;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::http::client::{self, FakeHandler, HttpFake, Request};
use laravel::testing::MakesConsoleRequests;

fn app_writing_to(path: &std::path::Path) -> laravel::Application {
    support::builder()
        .with_env("CODICEFISCALE_DATASET_PATH", path.to_string_lossy())
        // Retries happen at once; the real pause is the PHP package's 2 seconds.
        .with_env("CODICEFISCALE_RETRY_DELAY_MS", "0")
        .create()
}

#[laravel::test]
async fn the_command_writes_the_corpus_dataset_and_reports_the_counts() {
    let (_dir, path) = support::fresh_dataset_path();
    let app = app_writing_to(&path);
    // The download date each source is recorded with is the framework's today.
    app.travel_to(
        "2026-12-01T09:30:00Z"
            .parse::<laravel::time::Timestamp>()
            .unwrap(),
    );
    let http = app
        .scope(async || support::serve_fixtures(client::fake().prevent_stray_requests()))
        .await;

    let expected = support::corpus_dataset();
    let domestic = expected.iter().filter(|r| r["kind"] == "domestic").count();
    let foreign = expected.len() - domestic;
    assert_eq!(expected.len(), 848, "the corpus is what it was exported as");

    app.command("codice-fiscale:update-places")
        .await
        .assert_successful()
        .assert_output_contains(&format!("{domestic} domestic"))
        .assert_output_contains(&format!("{foreign} foreign"));

    let written = BirthPlaceDataset::load(&path).expect("the command wrote a dataset");
    let recorded: Vec<_> = written
        .header()
        .sources
        .iter()
        .map(|(name, on)| (name.as_str(), on.to_string()))
        .collect();
    assert_eq!(
        recorded,
        [
            ("anpr_comuni", "2026-12-01".to_owned()),
            ("istat_historical_countries", "2026-12-01".to_owned()),
            ("istat_suppressed_comuni", "2026-12-01".to_owned()),
            ("maeci_stati_esteri", "2026-12-01".to_owned()),
        ]
    );
    let records: Vec<_> = written.places().map(support::corpus_record).collect();
    assert_eq!(records.len(), expected.len());
    for (i, (got, want)) in records.iter().zip(&expected).enumerate() {
        assert_eq!(got, want, "record {i}");
    }
    drop(http);
}

/// A dataset file already on disk, to prove a failed update leaves it alone.
fn existing_dataset(path: &std::path::Path) -> Vec<u8> {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::copy(support::dataset_path(), path).unwrap();
    std::fs::read(path).unwrap()
}

#[laravel::test]
async fn a_failure_part_way_leaves_the_previous_file_byte_for_byte_and_fails_the_command() {
    let (_dir, path) = support::fresh_dataset_path();
    let before = existing_dataset(&path);
    let app = app_writing_to(&path);
    // ANPR and ISTAT's report arrive; MAECI's table then fails for good.
    let http = app
        .scope(async || {
            support::serve_fixtures(
                client::fake()
                    .prevent_stray_requests()
                    .with("tabella_2_statiesteri.xlsx", 404),
            )
        })
        .await;

    app.command("codice-fiscale:update-places")
        .await
        .assert_failed()
        .assert_error_output_contains("tabella_2_statiesteri.xlsx");

    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(leftovers(&path), Vec::<String>::new());
    drop(http);
}

#[laravel::test]
async fn a_source_that_cannot_be_parsed_leaves_the_previous_file_and_fails_the_command() {
    let (_dir, path) = support::fresh_dataset_path();
    let before = existing_dataset(&path);
    let app = app_writing_to(&path);
    let http = app
        .scope(async || {
            support::serve_fixtures(
                client::fake()
                    .prevent_stray_requests()
                    .with("tabella_2_statiesteri.xlsx", "this is not a spreadsheet"),
            )
        })
        .await;

    app.command("codice-fiscale:update-places")
        .await
        .assert_failed()
        .assert_error_output_contains("maeci_stati_esteri");

    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(leftovers(&path), Vec::<String>::new());
    drop(http);
}

/// Files next to the dataset other than the dataset itself (a temp file left
/// behind would be one).
fn leftovers(path: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name != "places.json")
        .collect()
}

fn sent_to(http: &HttpFake, needle: &str) -> usize {
    http.sent()
        .iter()
        .filter(|r| r.url().contains(needle))
        .count()
}

#[laravel::test]
async fn a_dropped_connection_is_retried() {
    let (_dir, path) = support::fresh_dataset_path();
    let app = app_writing_to(&path);
    let dropped = Arc::new(AtomicUsize::new(0));
    let http = app
        .scope(async || {
            let pages = support::istat_pages(0);
            let seen = dropped.clone();
            // ANPR drops twice and then answers; ISTAT's second page drops once.
            let http = client::fake().prevent_stray_requests().with(
                "ANPR_archivio_comuni.csv",
                client::sequence()
                    .push(client::failed_connection())
                    .push(client::failed_connection())
                    .push(client::response().body(support::fixture("anpr_comuni_sample.csv"))),
            );
            support::serve_fixtures_with_pages(http, move |request: &Request| -> FakeHandler {
                if support::page_number(request) == 2 && seen.fetch_add(1, Ordering::SeqCst) == 0 {
                    client::failed_connection()
                } else {
                    pages(request).into()
                }
            })
        })
        .await;

    app.command("codice-fiscale:update-places")
        .await
        .assert_successful();

    assert_eq!(sent_to(&http, "ANPR_archivio_comuni"), 3);
    assert_eq!(
        sent_to(&http, "Report/Spool"),
        4,
        "three pages, one of them twice"
    );
    assert_eq!(
        dropped.load(Ordering::SeqCst),
        2,
        "page two was asked for twice"
    );
}

#[laravel::test]
async fn a_source_that_keeps_dropping_fails_after_three_attempts() {
    let (_dir, path) = support::fresh_dataset_path();
    let before = existing_dataset(&path);
    let app = app_writing_to(&path);
    let http = app
        .scope(async || {
            support::serve_fixtures(
                client::fake()
                    .prevent_stray_requests()
                    .with("tabella_2_statiesteri.xlsx", client::failed_connection()),
            )
        })
        .await;

    app.command("codice-fiscale:update-places")
        .await
        .assert_failed();

    assert_eq!(sent_to(&http, "tabella_2_statiesteri"), 3);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[laravel::test]
async fn a_server_error_is_retried_but_a_client_error_is_not() {
    let (_dir, path) = support::fresh_dataset_path();
    let app = app_writing_to(&path);
    let http = app
        .scope(async || {
            support::serve_fixtures(client::fake().prevent_stray_requests().with(
                "tabella_2_statiesteri.xlsx",
                client::sequence().push(503).push(
                    client::response().body(support::fixture("tabella_2_statiesteri_sample.xlsx")),
                ),
            ))
        })
        .await;
    app.command("codice-fiscale:update-places")
        .await
        .assert_successful();
    assert_eq!(sent_to(&http, "tabella_2_statiesteri"), 2);

    let http = app
        .scope(async || {
            support::serve_fixtures(
                client::fake()
                    .prevent_stray_requests()
                    .with("ANPR_archivio_comuni.csv", 404),
            )
        })
        .await;
    app.command("codice-fiscale:update-places")
        .await
        .assert_failed();
    assert_eq!(sent_to(&http, "ANPR_archivio_comuni"), 1, "a 404 is final");
}

#[laravel::test]
async fn a_short_istat_report_is_detected_rather_than_accepted() {
    let (_dir, path) = support::fresh_dataset_path();
    let before = existing_dataset(&path);
    let app = app_writing_to(&path);
    // The report says 508 rows and delivers its 507.
    let http = app
        .scope(async || {
            support::serve_fixtures_with_pages(
                client::fake().prevent_stray_requests(),
                support::istat_pages(1),
            )
        })
        .await;

    app.command("codice-fiscale:update-places")
        .await
        .assert_failed()
        .assert_error_output_contains("collected 507 of 508 rows");

    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(
        sent_to(&http, "Report/Spool"),
        3,
        "every declared page was fetched"
    );
}

#[laravel::test]
async fn an_istat_page_cut_short_by_a_dropped_connection_is_retried() {
    let (_dir, path) = support::fresh_dataset_path();
    let app = app_writing_to(&path);
    let cut = Arc::new(AtomicUsize::new(0));
    let http = app
        .scope(async || {
            let pages = support::istat_pages(0);
            let seen = cut.clone();
            support::serve_fixtures_with_pages(
                client::fake().prevent_stray_requests(),
                move |request: &Request| -> FakeHandler {
                    // A 200 whose body stops in the middle of the JSON.
                    if support::page_number(request) == 2
                        && seen.fetch_add(1, Ordering::SeqCst) == 0
                    {
                        client::response()
                            .body("{\"label\":[],\"totalRows\":507,\"bo")
                            .into()
                    } else {
                        pages(request).into()
                    }
                },
            )
        })
        .await;

    app.command("codice-fiscale:update-places")
        .await
        .assert_successful();

    assert_eq!(sent_to(&http, "Report/Spool"), 4);
    let written = BirthPlaceDataset::load(&path).unwrap();
    assert_eq!(written.places().count(), 848);
}

#[laravel::test]
async fn an_istat_page_that_stays_cut_short_fails_the_command() {
    let (_dir, path) = support::fresh_dataset_path();
    let before = existing_dataset(&path);
    let app = app_writing_to(&path);
    let http = app
        .scope(async || {
            support::serve_fixtures_with_pages(
                client::fake().prevent_stray_requests(),
                client::response().body("{\"label\":[],\"totalRows\":507,\"bo"),
            )
        })
        .await;

    app.command("codice-fiscale:update-places")
        .await
        .assert_failed()
        .assert_error_output_contains("not a complete JSON page");

    assert_eq!(sent_to(&http, "Report/Spool"), 3);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[laravel::test]
async fn the_command_can_be_scheduled_by_name_and_the_package_schedules_nothing_itself() {
    // The README's snippet: an application that schedules the command starts,
    // and `schedule:list` shows it.
    let scheduled = support::builder()
        .with_schedule(|schedule, _| {
            schedule.command("codice-fiscale:update-places").weekly();
        })
        .create();
    scheduled
        .command("schedule:list")
        .await
        .assert_successful()
        .assert_output_contains("codice-fiscale:update-places");

    // Without that line, the package schedules nothing.
    support::app()
        .command("schedule:list")
        .await
        .assert_output_missing("update-places");
}
