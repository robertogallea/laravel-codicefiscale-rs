//! The framework and the core share one `jiff`, so no date conversion is needed.

mod support;

use codicefiscale::DefaultBirthDateResolver;

#[laravel::test]
async fn the_frameworks_date_is_the_cores_date() {
    let app = support::app();
    app.boot().await.unwrap();

    app.scope(async || {
        // `laravel::now().date()` is a `jiff::civil::Date`; the core takes one.
        // This compiles only if both crates use the same `jiff`, with no
        // year/month/day bridge in between.
        let _resolver = DefaultBirthDateResolver::new(laravel::now().date());
    })
    .await;
}
