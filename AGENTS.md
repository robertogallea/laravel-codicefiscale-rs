# AGENTS.md

Guidance for AI coding agents working in this repository.

## Project

`robertogallea/laravel-codicefiscale-rs` is the Rust port of the PHP package `robertogallea/laravel-codicefiscale` 3.x: Italian codice fiscale parsing, generation and validation. It is a Cargo workspace of two crates (ADR-0008): the framework-agnostic core `codicefiscale` and the thin Laravel for Rust adapter `laravel-codicefiscale`. The spec is issue #1.

## Conventions

- Rust edition 2024. The core's MSRV is its `rust-version` (checked in CI); the adapter's follows Laravel for Rust.
- Behavioural parity with PHP 3.x is a hard requirement, proven by the golden corpus under `tests/golden/` (ADR-0009). The corpus is exported from the PHP repo; never edit it by hand, regenerate it.
- Tests go through each crate's public API. The core's golden harnesses are `crates/codicefiscale/tests/golden_structural.rs` and `golden_domain.rs`.
- The core's optional features are `sources`, `serde` and `fake`, all off by default (ADR-0016). Its tests enable them through a self-referencing dev-dependency, so a plain `cargo test` covers them; CI also builds the core with no features and with all of them. Keep the no-feature build free of the `fake` and source dependencies.
- Before committing run `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` and `cargo test --workspace --all-features`.
- The adapter's tests boot a real app under `#[laravel::test]` with the provider, against a dataset built from the PHP fixtures through `codicefiscale::sources` (`crates/laravel-codicefiscale/tests/support`). Laravel for Rust is a beta: read its source in `~/.cargo/registry/src/*/laravel-rust-0.1.2/` rather than trusting memory. The framework and the core both use jiff 1.x, so the framework's dates (`laravel::now().date()`, `laravel::time::civil::Date`) go to the core as they are; the adapter has no jiff dependency of its own (`crates/laravel-codicefiscale/tests/framework_dates.rs` proves it). The `codice-fiscale:update-places` command (`src/command.rs`, downloads in `src/download.rs`) is tested with the framework's HTTP fake serving the PHP fixtures (`support::serve_fixtures`), each test on its own temp dataset path, never the shared fixture file; retries run with `CODICEFISCALE_RETRY_DELAY_MS=0`. Sibling matching is `CodiceFiscaleMatchRule` (`src/match_rule.rs`), one rule entry per sibling because the framework gives one message per custom rule entry; siblings are read with `Field::get`; tests in `tests/sibling_match.rs`. Hot reload is a framework tick (`RELOAD_TICK`, run in tests with `app.tick(..)`) over `BirthPlaces::reload_if_changed`, see the README. jiff 0.2 still appears in the tree only through `cronexpr`, a dependency of `laravel-rust-schedule`. Keep `laravel-rust` on `default-features = false` and never in a normal dependency with a `database*` feature (CI checks the tree); tests needing a database use dev-features. The model column types (`src/column.rs`, ADR-0012) sit behind the adapter's `model` feature (`laravel-rust/database`, no driver) so the default build stays database-free; `tests/model_column.rs` runs on in-memory SQLite from a dev-dependency. The adapter, like the core, has a self-referencing dev-dependency that turns on `model` and `fake` for `cargo test`, so those tests and the README doctests run without flags. `fake_codice_fiscale` (`src/fake.rs`, feature `fake` = `laravel-rust/database` + `codicefiscale/fake`) is built only on `Faker`'s public methods; `Faker` is the framework's `laravel::model::Faker`, behind its `database` feature (`tests/fake_helper.rs`). `codice-fiscale:install-skill` (`src/install_skill.rs`) embeds `skills/using-laravel-codicefiscale/SKILL.md` as `SKILL`; the framework has no agent-skills convention, so the default is `<base>/.claude/skills/`, `--path` overrides, `--force` overwrites (`tests/install_skill.rs`, which also checks the skill has no PHP and uses the glossary's terms). The skill must describe the Rust API only: update it when the public API changes. Each crate's README is its crate documentation (`#![doc = include_str!("../README.md")]`) and the skill's example is doctested too, so every example compiles; the root README is the workspace overview and has no Rust examples. The framework decodes `Option<T>` through `T::decode`, so invalid-as-`None` is its own type, `LenientCodiceFiscaleColumn`. CI also checks that the `model` tree has no driver.
- Read `CONTEXT.md` and the relevant `docs/adr/*.md` before making domain-level changes; see `docs/agents/domain.md` for the consumer rules. Use the glossary's terms exactly.
- Commit messages never mention authors: no `Co-Authored-By:` trailers or similar attribution lines.

## Agent skills

### Issue tracker

Issues live on GitHub (`robertogallea/laravel-codicefiscale-rs`), via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `CONTEXT.md` + `docs/adr/` at the repo root. See `docs/agents/domain.md`.
