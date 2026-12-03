# codicefiscale

Framework-agnostic Italian *codice fiscale* parsing, generation, validation and omocodia handling for Rust, ported from the PHP package [`robertogallea/laravel-codicefiscale`](https://github.com/robertogallea/laravel-codicefiscale) 3.x. It has no framework dependency and builds for `wasm32-unknown-unknown`.

Using Laravel for Rust? The adapter crate [`laravel-codicefiscale`](https://crates.io/crates/laravel-codicefiscale) wires this core into an app: validation rules, model columns, the birthplace update command and fake data for factories.

```toml
[dependencies]
codicefiscale = "0.1"
```

Domain terms (`BirthPlaceCode`, Attributable era, Canonical form and the rest) are defined in the [glossary](https://github.com/robertogallea/laravel-codicefiscale-rs/blob/main/CONTEXT.md).

## Structural codice fiscale

```rust
use codicefiscale::{CodiceFiscale, OmocodiaPositions};

// Lower case and surrounding whitespace are handled as PHP does.
let cf: CodiceFiscale = " rssmra95e05f20ru\n".parse().unwrap();
assert_eq!(cf.canonical().as_str(), "RSSMRA95E05F205Z");
assert!(cf.has_valid_check_character());

// Any subset of the 7 omocodia positions; all 128 via `omocodia_variants()`.
let last_digit = OmocodiaPositions::from_positions(&[14]).unwrap();
assert_eq!(cf.omocodia_variant(last_digit).as_str(), "RSSMRA95E05F20RU");
```

Parsing is structural only and needs no birthplace data. Malformed input returns a typed error and never panics.

## Parsing and validating

`Parser` and `Validator` share one birthplace repository through an `Arc`. The core never reads a clock, so the reference date is explicit; the default resolver allows a maximum age of 120, configurable with `DefaultBirthDateResolver::with_max_age` and `Parser::with_resolver`.

```rust
use std::sync::Arc;
use codicefiscale::{BirthPlaceRepository, CodiceFiscale, InMemoryBirthPlaceRepository, Parser, Validator};
use jiff::civil::date;

let repository: Arc<dyn BirthPlaceRepository> = Arc::new(InMemoryBirthPlaceRepository::default());
let today = date(2026, 12, 1);

let cf: CodiceFiscale = "RSSMRA95E05F205Z".parse().unwrap();
let parsed = Parser::new(Arc::clone(&repository), today).parse(&cf);
assert_eq!(parsed.birth_date(), Some(date(1995, 5, 5)));

// Every failure, in order, with stable names such as `unknown_birth_place`.
let result = Validator::new(repository, today).validate("RSSMRA95E05F205A");
let names: Vec<_> = result.errors().iter().map(|e| e.as_str()).collect();
assert_eq!(names, ["invalid_checksum", "unknown_birth_place"]);
```

When neither candidate year is plausible there is no birth date. A birthplace code attributable for only one candidate decides the tie.

## Generating and matching

`Generator` needs no birthplace data. Names are cleaned by a `NameNormalizer` (accents, apostrophes, spaces; `ItalianNameNormalizer` by default), and a name with no letters encodes as `XXX`, as in PHP. The only generation error is an invalid birthplace code, plus a birth year before 0.

`Matcher` decodes through a `Parser`, so it shares that parser's repository and reference date. A `PartialPerson` field that is absent is skipped, not compared; the result lists matched, mismatched and skipped `PersonField`s (`as_str()` gives `last_name`, `first_name`, `birth_date`, `birth_place`, `gender`).

```rust
use std::sync::Arc;
use codicefiscale::{
    BirthPlaceRepository, Gender, Generator, InMemoryBirthPlaceRepository, Matcher, PartialPerson,
};
use jiff::civil::date;

let cf = Generator::new()
    .generate_from_parts("Mario", "Rossi", date(1995, 5, 5), Gender::Male, "F205")
    .unwrap();
assert_eq!(cf.as_str(), "RSSMRA95E05F205Z");

let repository: Arc<dyn BirthPlaceRepository> = Arc::new(InMemoryBirthPlaceRepository::default());
let result = Matcher::new(repository, date(2026, 12, 1))
    .compare(&cf, PartialPerson::new().first_name("Luigi").gender(Gender::Male));
assert_eq!(result.mismatched().iter().map(|f| f.as_str()).collect::<Vec<_>>(), ["first_name"]);
assert!(!result.matches());
```

## Optional features

All are off by default (ADR-0016). The no-feature build depends on neither a CSV or XLSX crate nor `fake`.

| Feature | What it adds |
|---|---|
| `sources` | The ANPR, ISTAT and MAECI source parsers and `build_dataset`. Bytes in, records out; no network I/O. |
| `serde` | `Serialize` and `Deserialize` for the public value types. |
| `fake` | `fake::Dummy` support and the `faker` module: random, structurally valid codici fiscali. |

### Building a birthplace dataset (`sources`)

Birthplace data is never bundled (ADR-0001). You download the files, the core parses and merges them.

```rust,no_run
use codicefiscale::sources::{build_dataset, Download, SourceFiles};

let anpr_csv = std::fs::read("anpr.csv").unwrap();
let page1 = std::fs::read("istat_suppressed_page1.json").unwrap();
let maeci_xlsx = std::fs::read("maeci.xlsx").unwrap();
let istat_json = std::fs::read("istat_historical.json").unwrap();
let downloaded_on = jiff::civil::date(2026, 12, 1);

let dataset = build_dataset(&SourceFiles {
    anpr_comuni: Download { content: &anpr_csv, downloaded_on },
    istat_suppressed_comuni: Download { content: vec![&page1], downloaded_on },
    maeci_stati_esteri: Download { content: &maeci_xlsx, downloaded_on },
    istat_historical_countries: Download { content: &istat_json, downloaded_on },
})
.unwrap();
dataset.save("places.json").unwrap();
```

ANPR wins a code over ISTAT's suppressed comuni; ISTAT's historical countries win over MAECI (`Z501` stays Antille olandesi); the fixed list of retired codes is always added. Load the file again with `BirthPlaceDataset::load(path)` and `into_repository()`.

### `serde`

`CodiceFiscale`, `BirthPlaceCode` and `CountryCode` are plain JSON strings; a `BirthPlace` is an object tagged by `type` (`"domestic"` or `"foreign"`) with the dataset file's field names. Deserialization goes through `FromStr`, so it trims and upper-cases like PHP and rejects a malformed value; like `FromStr` it checks structure, not the check character. The `serde` crate itself is always compiled in because the dataset file is JSON; the feature only gates the public impls (ADR-0016).

```rust
use codicefiscale::CodiceFiscale;

let cf: CodiceFiscale = serde_json::from_str("\"rssmra95e05f205z\"").unwrap();
assert_eq!(cf.as_str(), "RSSMRA95E05F205Z");
assert!(serde_json::from_str::<CodiceFiscale>("\"not a code\"").is_err());
```

### `fake`

Builds on `fake` 5.1 (`rand` 0.10), the version Laravel for Rust uses. `Faker.fake::<CodiceFiscale>()` and `Person` generate structurally valid codici fiscali through the real `Generator`, with no dataset: the birthplace is one of ten fixed municipalities (`faker::known_birth_places()`: Roma H501, Milano F205, Napoli F839, Torino L219, Palermo G273, Genova D969, Bologna A944, Firenze D612, Bari A662, Venezia L736; PHP ADR-0007). Birth dates fall in the last 100 years, never before the place's current era and, for a reference date from 1900 on, never before 1900-01-01 (a two-digit year does not resolve to the 1800s). Only the places already valid on the reference date are drawn, so an early date narrows the choice (Venezia from 1999-04-17, Torino from 1889-08-12); for a reference date from 2000-01-01 on the values are the same as in 0.1.0. The earliest supported reference date is 1889-08-12: an earlier one panics with a clear message, from `person`, `codice_fiscale` and `birth_date_range`. The same seed gives the same values; `Faker` uses today (UTC) as the reference date, so pin it with `CodiceFiscaleFaker::with_reference_date` for values that never change.

```rust
use codicefiscale::CodiceFiscale;
use codicefiscale::faker::CodiceFiscaleFaker;
use fake::Fake;
use fake::rand::SeedableRng;
use fake::rand::rngs::StdRng;
use jiff::civil::date;

let faker = CodiceFiscaleFaker::with_reference_date(date(2026, 12, 1));
let first: CodiceFiscale = faker.fake_with_rng(&mut StdRng::seed_from_u64(7));
let again: CodiceFiscale = faker.fake_with_rng(&mut StdRng::seed_from_u64(7));
assert_eq!(first, again);
assert!(first.has_valid_check_character());
```

```rust,should_panic(expected = "reference date 1889-08-11 is before 1889-08-12")
use codicefiscale::faker::CodiceFiscaleFaker;
use fake::rand::SeedableRng;
use fake::rand::rngs::StdRng;
use jiff::civil::date;

// No known birthplace is valid before 1889-08-12 (Torino).
CodiceFiscaleFaker::with_reference_date(date(1889, 8, 11))
    .codice_fiscale(&mut StdRng::seed_from_u64(1));
```

A framework's own random source can rebuild the same recipe from public pieces (`known_birth_places`, `birth_date_range`, `Generator`); that is what the adapter's `fake_codice_fiscale` does with Laravel for Rust's `Faker`.

## Parity with PHP

Behaviour matches PHP `robertogallea/laravel-codicefiscale`, proven by a golden corpus exported from the PHP package (ADR-0009). Each release matches the PHP version in the corpus header it was built against:

| Release | PHP version | PHP commit |
|---|---|---|
| 0.1.x | 3.3.0 | `a66afc919befbb6b8e5a038d39ee76759959687c` |

Differences from PHP are listed in the [repository README](https://github.com/robertogallea/laravel-codicefiscale-rs#readme).

## Minimum supported Rust version

Rust 1.85, the first release with edition 2024, with every feature on. CI checks it. The core is released independently of the Laravel for Rust beta.

## License

MIT.
