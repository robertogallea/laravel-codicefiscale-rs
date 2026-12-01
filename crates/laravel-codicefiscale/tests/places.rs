//! The shared repository handle (ADR-0010).

mod support;

use codicefiscale::{BirthPlaceRepository, InMemoryBirthPlaceRepository};
use laravel_codicefiscale::BirthPlaces;

#[laravel::test]
async fn the_provider_shares_one_repository_loaded_from_the_dataset() {
    let app = support::app();
    app.boot().await.unwrap();

    let first = app.resolve::<BirthPlaces>().await;
    let second = app.resolve::<BirthPlaces>().await;

    assert!(std::sync::Arc::ptr_eq(&first.current(), &second.current()));
    let roma = "H501".parse().unwrap();
    assert!(!first.current().eras(&roma).is_empty());
}

#[laravel::test]
async fn a_swap_leaves_snapshots_already_taken_untouched() {
    let app = support::app();
    app.boot().await.unwrap();
    let places = app.resolve::<BirthPlaces>().await;
    let before = places.current();

    places.replace(InMemoryBirthPlaceRepository::default());

    assert!(!before.is_empty(), "the old snapshot is intact");
    assert!(places.current().is_empty(), "new readers see the swap");
}
