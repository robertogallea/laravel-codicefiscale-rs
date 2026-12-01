# A two-crate workspace: a framework-agnostic core and a thin Laravel-Rust adapter

The PHP package keeps a framework-agnostic core namespace and a Laravel layer in one Composer package (PHP ADR-0002). The Rust port splits these into two crates in one Cargo workspace: a core crate with no framework dependency (parsing, generation, validation, matching, omocodia, the `BirthPlaceRepository` contract), and an adapter crate that integrates it with Laravel for Rust. The core is useful on its own (other web frameworks, CLIs, WASM), and Laravel for Rust shipped on 2026-12-01, so its API will keep changing. Keeping it out of the core means framework churn only forces releases of the adapter.

## Considered Options

- **One crate, framework behind a Cargo feature**: fewer moving parts, but core semver would be tied to the framework's churn, and feature-gated code would make the dependency graph harder to see.
