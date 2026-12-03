# codicefiscale (Rust)

Italian *codice fiscale* parsing, generation, validation and omocodia handling for Rust, ported from the PHP package [`robertogallea/laravel-codicefiscale`](https://github.com/robertogallea/laravel-codicefiscale). The full plan is in the spec, [issue #1](https://github.com/robertogallea/laravel-codicefiscale-rs/issues/1).

This is a Cargo workspace with two crates (ADR-0008). Each has its own README, which is also its crate documentation, and every example in them is compiled by `cargo test`.

| Crate | Purpose | README |
|---|---|---|
| `codicefiscale` | Framework-agnostic core. No framework dependency; builds for `wasm32-unknown-unknown`. | [`crates/codicefiscale`](crates/codicefiscale/README.md) |
| `laravel-codicefiscale` | Adapter for Laravel for Rust (`laravel-rust` 0.1.x, a beta): service provider, config, validation rules, model columns, the `codice-fiscale:update-places` and `codice-fiscale:install-skill` commands, dataset hot reload and a `Faker` helper. | [`crates/laravel-codicefiscale`](crates/laravel-codicefiscale/README.md) |

Start with the adapter README if you use Laravel for Rust, and with the core README otherwise. Domain terms are defined in [`CONTEXT.md`](CONTEXT.md); decisions are in [`docs/adr`](docs/adr).

## Parity with PHP

Behaviour matches PHP `robertogallea/laravel-codicefiscale` **3.3.0**, commit `a66afc919befbb6b8e5a038d39ee76759959687c`, the version recorded in the header of the golden corpus in `tests/golden/`. Every corpus case is asserted by the Rust tests (ADR-0009); regenerating the corpus from PHP is the only way to change what parity means. The core is released independently of the Laravel for Rust beta, so a framework change only forces an adapter release.

| Release | PHP version | PHP commit |
|---|---|---|
| 0.1.0 (both crates) | 3.3.0 | `a66afc919befbb6b8e5a038d39ee76759959687c` |
| 0.1.1 (both crates) | 3.3.0 | `a66afc919befbb6b8e5a038d39ee76759959687c` |

0.1.1 changes no parity behaviour: it fixes the fake generators (`faker::birth_date_range`, `CodiceFiscaleFaker`, `fake_codice_fiscale_on`) for a reference date before some birthplaces' current eras or before 1900, and makes a reference date before 1889-08-12 panic with a clear message. Output for a reference date from 2000-01-01 on is unchanged.

### Differences from PHP

- The core never reads a clock: `Parser`, `Validator` and `Matcher` take an explicit reference date. The adapter passes the framework clock's date.
- `codice-fiscale:update-places` has no `--municipalities-only` or `--countries-only`: the dataset is one file built from all four sources and written atomically.
- Sibling matching is one `CodiceFiscaleMatchRule` entry per field, not a fluent `matching(...)` builder, because a Laravel for Rust rule returns one message per entry.
- A model column that reads invalid values as `None` is its own type, `LenientCodiceFiscaleColumn`, because the framework has no custom casts.
- Fake codici fiscali come from a free function over the framework's `Faker` (`fake_codice_fiscale`), not a Faker provider method.
- The agent skill is installed on request by `codice-fiscale:install-skill`, not discovered by Boost, and there is no upgrade skill.
- Birthplace data is never bundled (ADR-0001); build it with the update command, or with the core's `sources` feature.

## Features

| Crate | Feature | Adds |
|---|---|---|
| `codicefiscale` | `sources` | The ANPR, ISTAT and MAECI source parsers. |
| `codicefiscale` | `serde` | `Serialize` and `Deserialize` for the public value types. |
| `codicefiscale` | `fake` | `fake::Dummy` support and the `faker` module. |
| `laravel-codicefiscale` | `model` | The model column types; the framework's `database` feature, no driver. |
| `laravel-codicefiscale` | `fake` | `fake_codice_fiscale`; the framework's `database` feature (where `Faker` lives) and the core's `fake`. |
| `laravel-codicefiscale` | `sqlite` | Pass-through to the framework's SQLite driver, for builds with no app (docs, `--all-features`); apps pick their own driver. |

All are off by default (ADR-0016), and the default adapter build has no database support.

## Minimum supported Rust version

Core: 1.85, the first release with edition 2024, with every feature on (`fake` 5.1 with `rand` 0.10, `csv` and `calamine` 0.35 do not raise it). Adapter: 1.99, the framework's. Both are checked in CI.

## Developing

`cargo test --workspace` runs everything, doctests included. The READMEs of both crates are their crate documentation (`#![doc = include_str!("../README.md")]`), so a README example that does not compile fails the tests. The core's tests that need `sources`, `serde` or `fake`, and the adapter's that need `model` or `fake`, get them from a self-referencing dev-dependency in each `Cargo.toml`, so a plain `cargo test` runs them. Dev-dependencies never reach a normal build.

The golden harness lives in `crates/codicefiscale/tests/golden_structural.rs` and `golden_domain.rs`, and reads the corpus in `tests/golden/` through `CARGO_MANIFEST_DIR`. The corpus is exported from the PHP repo; never edit it by hand. See [`AGENTS.md`](AGENTS.md) for the conventions in full.

## License

MIT.
