# `serde` and `fake` are optional core features; serde stays compiled in for the dataset file

The dataset file is JSON (ADR-0014), so `serde` and `serde_json` are ordinary dependencies of the core and `jiff` has its `serde` feature on. That does not make the public types serde-aware. The optional `serde` feature gates only the public impls: strings for `CodiceFiscale`, `BirthPlaceCode` and `CountryCode`, and a `type`-tagged object for `BirthPlace`. The private file DTOs keep their own shape and reach the codes through a `#[serde(with = ...)]` helper built on `Display`/`FromStr`, so the file never depends on the feature. Deserialization is `FromStr`: it trims, upper-cases and checks structure, and it does not check the check character, the same as parsing a string.

The `fake` feature depends on `fake` 5.1 (`rand` 0.10), the version Laravel for Rust resolves, so a seeded `StdRng` means the same thing in both. It generates through the real `Generator` and draws from the ten municipalities fixed in code (PHP ADR-0007), with no dataset. The pieces (`known_birth_places`, `birth_date_range`, `Person`) are public so the adapter's Faker helper can reuse them with Laravel's own `Faker`, without the core knowing about the framework.

`fake` 5.1 and `rand` 0.10 build on Rust 1.85, so the core's MSRV does not change and CI keeps one MSRV check, now with `--all-features`.

## Considered Options

- **Make serde optional too**: rejected, the dataset file needs it and a second, hand-written JSON path would drift from the first.
- **Deserialize without validating, check later**: rejected, user story 40 asks that invalid JSON never becomes a value.
