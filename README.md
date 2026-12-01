# codicefiscale (Rust)

Italian *codice fiscale* parsing, validation and omocodia handling for Rust, ported from the PHP package [`robertogallea/laravel-codicefiscale`](https://github.com/robertogallea/laravel-codicefiscale). The full plan is in the spec, [issue #1](https://github.com/robertogallea/laravel-codicefiscale-rs/issues/1).

This is a Cargo workspace with two crates (ADR-0008):

| Crate | Purpose |
|---|---|
| `codicefiscale` | Framework-agnostic core. No framework dependency; builds for `wasm32-unknown-unknown`. |
| `laravel-codicefiscale` | Adapter for Laravel for Rust. Empty for now. |

## Parity target

Behaviour matches PHP `robertogallea/laravel-codicefiscale` **3.2.0**, commit `288b670b0ed08d8daa2b308894850485b26800f3`, the version recorded in the header of the golden corpus in `tests/golden/`. Every corpus case is asserted by the Rust tests (ADR-0009); regenerating the corpus from PHP is the only way to change what parity means.

## Core usage

```rust
use codicefiscale::{CodiceFiscale, OmocodiaPositions};

// Lower case and surrounding whitespace are handled as PHP does.
let cf: CodiceFiscale = " rssmra95e05f20ru\n".parse()?;
assert_eq!(cf.canonical().as_str(), "RSSMRA95E05F205Z");
assert!(cf.has_valid_check_character());

// Any subset of the 7 omocodia positions; all 128 via `omocodia_variants()`.
let last_digit = OmocodiaPositions::from_positions(&[14]).unwrap();
assert_eq!(cf.omocodia_variant(last_digit).as_str(), "RSSMRA95E05F20RU");
# Ok::<(), codicefiscale::ParseCodiceFiscaleError>(())
```

Parsing is structural only and needs no birthplace data. Malformed input returns a typed error and never panics.

## Tests

`cargo test --workspace`. The golden harness lives in the core crate at `crates/codicefiscale/tests/golden_structural.rs` and reads `tests/golden/structural.json` from the workspace root through `CARGO_MANIFEST_DIR`, so the corpus stays where ADR-0009 puts it. The birthplace sections of `tests/golden/domain.json` run in `golden_domain.rs`. Hand-ported PHP unit tests are in `crates/codicefiscale/tests/php_ported.rs` and `birthplace_ported.rs`.

## Minimum supported Rust version

Core: 1.85, the first release with edition 2024 (found by trying 1.84, which cannot parse the manifest, and 1.85, which builds and passes the tests; adding `jiff` and `serde` did not raise it, as `cargo +1.85 check` confirms). Adapter: 1.99, the framework's. Both are checked in CI.

Domain terms are defined in [`CONTEXT.md`](CONTEXT.md); decisions are in [`docs/adr`](docs/adr).
