# codicefiscale (Rust)

Italian *codice fiscale* parsing, validation and omocodia handling for Rust, ported from the PHP package [`robertogallea/laravel-codicefiscale`](https://github.com/robertogallea/laravel-codicefiscale). The full plan is in the spec, [issue #1](https://github.com/robertogallea/laravel-codicefiscale-rs/issues/1).

This is a Cargo workspace with two crates (ADR-0008):

| Crate | Purpose |
|---|---|
| `codicefiscale` | Framework-agnostic core. No framework dependency; builds for `wasm32-unknown-unknown`. |
| `laravel-codicefiscale` | Adapter for Laravel for Rust (`laravel-rust` 0.1.x, a beta): service provider, config, validation rule, the `codice-fiscale:update-places` command and dataset hot reload. |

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

## Parsing and validating

`Parser` and `Validator` share one birthplace repository through an `Arc`. The core never reads a clock, so the reference date is explicit; the default resolver allows a maximum age of 120, configurable with `DefaultBirthDateResolver::with_max_age` and `Parser::with_resolver`.

```rust
use std::sync::Arc;
use codicefiscale::{BirthPlaceRepository, CodiceFiscale, InMemoryBirthPlaceRepository, Parser, Validator};
use jiff::civil::date;

let repository: Arc<dyn BirthPlaceRepository> = Arc::new(InMemoryBirthPlaceRepository::default());
let today = date(2026, 12, 1);

let cf: CodiceFiscale = "RSSMRA95E05F205Z".parse()?;
let parsed = Parser::new(Arc::clone(&repository), today).parse(&cf);
assert_eq!(parsed.birth_date(), Some(date(1995, 5, 5)));

// Every failure, in order, with stable names such as `unknown_birth_place`.
let result = Validator::new(repository, today).validate("RSSMRA95E05F205A");
let names: Vec<_> = result.errors().iter().map(|e| e.as_str()).collect();
assert_eq!(names, ["invalid_checksum", "unknown_birth_place"]);
# Ok::<(), codicefiscale::ParseCodiceFiscaleError>(())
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

let cf = Generator::new().generate_from_parts("Mario", "Rossi", date(1995, 5, 5), Gender::Male, "F205")?;
assert_eq!(cf.as_str(), "RSSMRA95E05F205Z");

let repository: Arc<dyn BirthPlaceRepository> = Arc::new(InMemoryBirthPlaceRepository::default());
let result = Matcher::new(repository, date(2026, 12, 1))
    .compare(&cf, PartialPerson::new().first_name("Luigi").gender(Gender::Male));
assert_eq!(result.mismatched().iter().map(|f| f.as_str()).collect::<Vec<_>>(), ["first_name"]);
assert!(!result.matches());
# Ok::<(), codicefiscale::GenerationError>(())
```

## Building a birthplace dataset (`sources` feature)

Birthplace data is never bundled (ADR-0001). With the optional `sources` feature the core turns the downloaded ANPR, ISTAT and MAECI files into a dataset, with no network I/O: you download the bytes, the core parses and merges them.

```rust,ignore
use codicefiscale::sources::{build_dataset, Download, SourceFiles};

let dataset = build_dataset(&SourceFiles {
    anpr_comuni: Download { content: &anpr_csv, downloaded_on },
    istat_suppressed_comuni: Download { content: vec![&page1, &page2], downloaded_on },
    maeci_stati_esteri: Download { content: &maeci_xlsx, downloaded_on },
    istat_historical_countries: Download { content: &istat_json, downloaded_on },
})?;
dataset.save("places.json")?;
```

ANPR wins a code over ISTAT's suppressed comuni; ISTAT's historical countries win over MAECI (`Z501` stays Antille olandesi); the fixed list of retired codes is always added. Without the feature the core depends on neither a CSV nor an XLSX crate.

## Optional features: `serde` and `fake`

Both are off by default.

**`serde`** exposes `Serialize` and `Deserialize` on the public types. `CodiceFiscale`, `BirthPlaceCode` and `CountryCode` are plain JSON strings; a `BirthPlace` is an object tagged by `type` (`"domestic"` or `"foreign"`) with the dataset file's field names. Deserialization goes through `FromStr`, so it trims and upper-cases like PHP and rejects a malformed value; like `FromStr` it checks structure, not the check character. The `serde` crate itself is always compiled in because the dataset file is JSON; the feature only gates the public impls (ADR-0016).

```rust,ignore
let cf: CodiceFiscale = serde_json::from_str("\"rssmra95e05f205z\"")?; // RSSMRA95E05F205Z
assert!(serde_json::from_str::<CodiceFiscale>("\"not a code\"").is_err());
```

**`fake`** builds on `fake` 5.1, the version Laravel for Rust uses. `Faker.fake::<CodiceFiscale>()` (and `Person`) generate structurally valid codici fiscali through the real `Generator`, with no dataset: the birthplace is one of ten fixed municipalities (`faker::known_birth_places()`: Roma H501, Milano F205, Napoli F839, Torino L219, Palermo G273, Genova D969, Bologna A944, Firenze D612, Bari A662, Venezia L736; PHP ADR-0007). Birth dates fall in the last 100 years and never before the place's current era. The same seed gives the same values; `Faker` uses today (UTC) as the reference date, so pin it with `CodiceFiscaleFaker::with_reference_date` for values that never change.

```rust,ignore
use codicefiscale::faker::CodiceFiscaleFaker;
use fake::{Fake, rand::{SeedableRng, rngs::StdRng}};

let mut rng = StdRng::seed_from_u64(7);
let cf: CodiceFiscale = CodiceFiscaleFaker::with_reference_date(date(2026, 12, 1)).fake_with_rng(&mut rng);
```

## Tests

`cargo test --workspace`. The core's tests that need `sources`, `serde` or `fake` get them from a self-referencing dev-dependency in `crates/codicefiscale/Cargo.toml`, so a plain `cargo test` runs them (a `required-features` setting would skip them silently); dev-dependencies never reach a normal build. The golden harness lives in the core crate at `crates/codicefiscale/tests/golden_structural.rs` and reads `tests/golden/structural.json` from the workspace root through `CARGO_MANIFEST_DIR`, so the corpus stays where ADR-0009 puts it. The sections of `tests/golden/domain.json` (`dataset`, `birthplaces`, `name_search`, `parsing`, `validation`, `generation`, `matching`) run in `golden_domain.rs` against a dataset built from the PHP fixtures in `tests/golden/fixtures/`, which must equal the corpus's `dataset` section record by record. Hand-ported PHP unit tests are in `crates/codicefiscale/tests/php_ported.rs`, `birthplace_ported.rs`, `parser_ported.rs`, `validator_ported.rs`, `name_ported.rs`, `generator_ported.rs`, `matcher_ported.rs` and, for the importers, `sources_ported.rs`. Every generated corpus code, and a loop of generated persons, must pass the `Validator` (a synthetic era stands in for codes such as `F205` that the sample fixtures lack). The corpus's `1995-04-31` matching date is a PHP overflow into 1995-05-01, which a civil date cannot hold, so the harness applies that overflow before calling the API.

## Minimum supported Rust version

Core: 1.85, the first release with edition 2024 (found by trying 1.84, which cannot parse the manifest, and 1.85, which builds and passes the tests; adding `jiff` and `serde` did not raise it, nor did the `sources` feature with `csv` and `calamine` 0.35, nor `fake` 5.1 with `rand` 0.10, as `cargo +1.85 check --all-features` confirms; `fake` declares 1.63 itself). Adapter: 1.99, the framework's. Both are checked in CI.

Domain terms are defined in [`CONTEXT.md`](CONTEXT.md); decisions are in [`docs/adr`](docs/adr).

## Laravel for Rust adapter

`laravel-codicefiscale` needs Rust 1.99 (the framework's) and builds on `laravel-rust` 0.1.x without its default features. Laravel for Rust has no package auto-discovery, so add the provider by hand:

```rust,ignore
use laravel::Application;
use laravel_codicefiscale::{CodiceFiscaleRule, CodiceFiscaleServiceProvider};
// CodiceFiscaleMatchRule: see "Matching against other input fields"

Application::configure()
    .with_providers(|providers| {
        providers.add(CodiceFiscaleServiceProvider);
    })
    .run();

#[laravel::input]
struct Registration {
    #[validate(required, CodiceFiscaleRule::new())]
    codice_fiscale: String,
}
```

The provider loads the birthplace dataset file at boot. Without one the app still boots and logs a warning, and every code fails with `unknown_birth_place` until `codice-fiscale:update-places` has built the file. The adapter never touches the app's database.

Config section `CodiceFiscaleConfig`, read from the environment:

| Variable | Default |
|---|---|
| `CODICEFISCALE_DATASET_PATH` | `storage/codicefiscale/places.json` |
| `CODICEFISCALE_MAX_AGE` | `120` |
| `CODICEFISCALE_LOCALE` | `en` (`en` or `it`) |
| `CODICEFISCALE_MESSAGE_<KEY>` | built-in message; keys `INVALID_FORMAT`, `INVALID_CHECKSUM`, `INVALID_DATE`, `UNKNOWN_BIRTH_PLACE`, `BIRTH_PLACE_NOT_ATTRIBUTABLE`, `MISMATCH` |
| `CODICEFISCALE_RETRY_DELAY_MS` | `2000` (PHP's pause between download attempts) |
| `CODICEFISCALE_RELOAD_INTERVAL` | `10` (seconds between checks for a replaced dataset file; `0` turns them off) |
| `CODICEFISCALE_SOURCE_MUNICIPALITIES`, `_SUPPRESSED_MUNICIPALITIES`, `_COUNTRIES`, `_HISTORICAL_COUNTRIES` | the PHP package's URLs |

### Matching against other input fields

To reject a code that belongs to someone else, add one `CodiceFiscaleMatchRule` entry per sibling field next to `CodiceFiscaleRule`; the argument is the sibling's name in your input:

```rust,ignore
#[laravel::input]
struct Registration {
    #[validate(
        required,
        CodiceFiscaleRule::new(),
        CodiceFiscaleMatchRule::first_name("nome"),
        CodiceFiscaleMatchRule::last_name("cognome"),
        CodiceFiscaleMatchRule::birth_date("data_nascita"),
        CodiceFiscaleMatchRule::birth_place("luogo_nascita"),
        CodiceFiscaleMatchRule::gender("sesso")
    )]
    codice_fiscale: String,
    nome: Option<String>,
    // ...
}
```

Each field that does not match gives its own `mismatch` message, with `:attribute` (the codice fiscale field's label) and `:field` (the sibling's name, as in PHP). The entries are separate because a framework rule returns one message per entry; that is why this is not a builder on `CodiceFiscaleRule` (which could only join the sentences into one). A sibling that is absent, not a string, blank or unreadable is skipped, not a mismatch: a birth date is `YYYY-MM-DD` (a trailing time is ignored), a birthplace is a `BirthPlaceCode`, a gender is `M` or `F` in any case. An invalid codice fiscale reports its own failures through `CodiceFiscaleRule` and matching is skipped. The comparison is the core `Matcher` with the configured maximum age and the framework clock's date.

Messages come in English and Italian (ADR-0013) and use `:attribute`. `CodiceFiscaleRule` returns a single message, so when a code fails several checks its message holds one sentence per failure, in the core's order. The reference date is today's UTC date from the framework's clock.

### Updating the birthplace data

```text
$ cargo run -- codice-fiscale:update-places
Downloading ANPR comuni archive...
...
Wrote 563 domestic and 285 foreign birthplaces to storage/codicefiscale/places.json.
```

The command downloads the four configured sources with the framework's HTTP client, builds the dataset with the core's `sources` feature and writes it atomically (a temp file in the same directory, then a rename; ADR-0014). The counts it reports are the birthplaces in the new file. It takes no options: unlike PHP's `--municipalities-only` and `--countries-only`, the Rust dataset is one file built from all four sources, so a partial update has nothing to update.

- Each download makes up to three attempts with a pause between them (`CODICEFISCALE_RETRY_DELAY_MS`), retrying a dropped connection, a 5xx or an ISTAT page cut short; a 4xx fails at once. This is PHP's policy.
- ISTAT's suppressed-comuni report is fetched in pages of 200 rows, as in PHP, because the public endpoint cuts a large report short. Each page is retried alone, and the fetch fails unless it collects exactly the `totalRows` the report declares, so a short report is detected instead of accepted.
- A failed download or parse writes nothing: the previous file stays byte-for-byte as it was, and the command exits with status 1.

The package never schedules the command, so it makes no network call you did not ask for. To refresh the data weekly, schedule it in your application:

```rust,ignore
Application::configure().with_schedule(|schedule, _| {
    schedule.command("codice-fiscale:update-places").weekly();
});
```

`schedule:run` starts the command in a process of its own, which is why running apps do not rely on being the process that updated the file.

### Reloading without a restart (ADR-0010)

A running server or queue worker picks up a new dataset on its own. The provider registers a tick, `codice-fiscale:reload-places`, that every `CODICEFISCALE_RELOAD_INTERVAL` seconds compares a stamp of the dataset file (modification time, length and, on Unix, the inode) with the stamp of the data being served. Only a different stamp reloads the file, on a blocking thread, and swaps the new repository in atomically through `BirthPlaces`. A rename always changes the inode, so the atomic replace that the command performs is always noticed. A file that is missing or cannot be loaded leaves the current data in place and logs one warning. In the process that runs the update command, the repository is swapped directly, without waiting for the tick.

Why a tick rather than the alternatives: checking the file inside `BirthPlaces::current()` would put a stat, and after a change a whole parse, on a lookup; a file-watching crate (`notify`) adds a dependency and platform differences for a file that changes once in weeks; a hand-rolled background task is what the framework's ticks already are. The tick only stats a local file and never touches the network. Lookups take a snapshot (`BirthPlaces::current()` clones an `Arc`) and never wait for a reload; a snapshot taken before a swap is unaffected by it. Framework ticks run in the server, in `queue:work` and in commands marked `with_ticks`; a short-lived command loads the file once at start.

### Model columns (`model` feature, ADR-0012)

Laravel for Rust has no custom casts: a model field's type decides how its column is read and written. The adapter's column types wrap the core `CodiceFiscale`. They live behind the opt-in `model` feature, which turns on the framework's driver-neutral `database` feature and no driver (you pick yours), so the default build still has no database support:

```toml
laravel-codicefiscale = { version = "0.1", features = ["model"] }
```

```rust,ignore
use laravel_codicefiscale::{CodiceFiscaleColumn, LenientCodiceFiscaleColumn};

#[laravel::model]
pub struct Person {
    pub id: i64,
    pub fiscal_code: CodiceFiscaleColumn,            // NOT NULL
    pub legacy_code: LenientCodiceFiscaleColumn,     // nullable
}

let person = create!(Person {
    fiscal_code: " rssmra95e05f205z ".parse::<CodiceFiscaleColumn>()?, // stores RSSMRA95E05F205Z
    legacy_code: LenientCodiceFiscaleColumn::default(),
})
.await?;
Person::first_where(Person::fiscal_code.eq(&code)).await?;
let core: codicefiscale::CodiceFiscale = person.fiscal_code.into();
```

- Writing stores the normalized form, which is what PHP's cast stores (`CodiceFiscale::from($v)->value()`); parsing an invalid string fails before any insert, as PHP's `set()` throws.
- `CodiceFiscaleColumn`: a stored value that is not a structurally valid codice fiscale is a decode error (the row fails to load). `Option<CodiceFiscaleColumn>` is a nullable column that reads NULL as `None` but still errors on garbage.
- `LenientCodiceFiscaleColumn` is the PHP cast's read side: NULL and any invalid stored value read as `None` (`.get()`), so a legacy row never makes a model unreadable. It is a separate type because the framework decodes every `Option<T>` through `T`'s own decode and fails the row when that fails; there is no hook to turn the error into `None`.
- Both convert to and from `CodiceFiscale`, and compare with `eq`/`ne`/`is_in` in a model `where`.
