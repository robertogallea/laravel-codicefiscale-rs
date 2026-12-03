# laravel-codicefiscale

[Laravel for Rust](https://crates.io/crates/laravel-rust) adapter for the [`codicefiscale`](https://crates.io/crates/codicefiscale) crate: a service provider, a config section, a validation rule, rules that match a codice fiscale against other input fields, model column types, a command that builds the birthplace dataset from the official sources, fake data for factories and an agent skill. Ported from the PHP package [`robertogallea/laravel-codicefiscale`](https://github.com/robertogallea/laravel-codicefiscale) 3.x.

It needs Rust 1.99 and `laravel-rust` 0.1.x (a beta), without its default features. The adapter never touches the app's database, except through the opt-in `model` feature.

```toml
[dependencies]
laravel-codicefiscale = "0.1"
# Optional: model columns (`model`) and the Faker helper (`fake`).
# laravel-codicefiscale = { version = "0.1", features = ["model", "fake"] }
```

Domain terms (`BirthPlaceCode`, Attributable era, Reference-date resolution and the rest) are defined in the [glossary](https://github.com/robertogallea/laravel-codicefiscale-rs/blob/main/CONTEXT.md). The core API (`CodiceFiscale`, `Parser`, `Validator`, `Generator`, `Matcher`) is documented in the `codicefiscale` crate.

## Setup

Laravel for Rust has no package auto-discovery, so add the provider by hand. Then build the birthplace dataset once with `codice-fiscale:update-places` (see below).

```rust,no_run
use laravel::Application;
use laravel_codicefiscale::{CodiceFiscaleRule, CodiceFiscaleServiceProvider};

#[laravel::input]
struct Registration {
    #[validate(required, CodiceFiscaleRule::new())]
    codice_fiscale: String,
}

Application::configure()
    .with_providers(|providers| {
        providers.add(CodiceFiscaleServiceProvider);
    })
    .run();
```

The provider loads the birthplace dataset file at boot. Without one the app still boots and logs a warning, and every code fails with `unknown_birth_place` until `codice-fiscale:update-places` has built the file.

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

## Rules

`CodiceFiscaleRule` checks format, check character and semantics (birth date and Attributable birthplace code). Messages come in English and Italian and use `:attribute`. It returns a single message, so when a code fails several checks the message holds one sentence per failure, in the core's order. The reference date is today's UTC date from the framework's clock.

### A locale per rule

The framework has no request locale, so messages use `CODICEFISCALE_LOCALE` for the whole app. To write one rule's messages in another language, give the rule a `Locale`. The locale is part of the input type's rules, so a form offered in both languages needs one input type per language. It overrides the configured locale for that rule only, and a `CODICEFISCALE_MESSAGE_<KEY>` override still wins over the built-in message. `CodiceFiscaleMatchRule` takes it too, one per sibling entry:

```rust,no_run
use laravel_codicefiscale::{CodiceFiscaleMatchRule, CodiceFiscaleRule, Locale};

#[laravel::input]
struct Registration {
    #[validate(
        required,
        CodiceFiscaleRule::new().locale(Locale::It),
        CodiceFiscaleMatchRule::first_name("nome").locale(Locale::It)
    )]
    codice_fiscale: String,
    nome: Option<String>,
}
```

### Matching against other input fields

To reject a code that belongs to someone else, add one `CodiceFiscaleMatchRule` entry per sibling field next to `CodiceFiscaleRule`; the argument is the sibling's name in your input:

```rust,no_run
use laravel_codicefiscale::{CodiceFiscaleMatchRule, CodiceFiscaleRule};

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
    cognome: Option<String>,
    data_nascita: Option<String>,
    luogo_nascita: Option<String>,
    sesso: Option<String>,
}
```

Each field that does not match gives its own `mismatch` message, with `:attribute` (the codice fiscale field's label) and `:field` (the sibling's name, as in PHP). The entries are separate because a framework rule returns one message per entry. A sibling that is absent, not a string, blank or unreadable is skipped, not a mismatch: a birth date is `YYYY-MM-DD` (a trailing time is ignored), a birthplace is a `BirthPlaceCode`, a gender is `M` or `F` in any case. An invalid codice fiscale reports its own failures through `CodiceFiscaleRule` and matching is skipped. The comparison is the core `Matcher` with the configured maximum age and the framework clock's date.

## Model columns (`model` feature)

Laravel for Rust has no custom casts: a model field's type decides how its column is read and written. The column types wrap the core `CodiceFiscale` and live behind the opt-in `model` feature (ADR-0012), which turns on the framework's driver-neutral `database` feature and no driver (you pick yours).

```rust,no_run
use laravel::model::{create, model};
use laravel_codicefiscale::{CodiceFiscaleColumn, LenientCodiceFiscaleColumn};

#[model]
pub struct Person {
    pub id: i64,
    pub fiscal_code: CodiceFiscaleColumn,        // NOT NULL
    pub legacy_code: LenientCodiceFiscaleColumn, // nullable
}

async fn example() -> laravel::Result<()> {
    let code = " rssmra95e05f205z ".parse::<CodiceFiscaleColumn>()?; // stores RSSMRA95E05F205Z
    let person = create!(Person {
        fiscal_code: code.clone(),
        legacy_code: LenientCodiceFiscaleColumn::default(),
    })
    .await?;
    Person::first_where(Person::fiscal_code.eq(&code)).await?;
    let core: codicefiscale::CodiceFiscale = person.fiscal_code.into();
    assert!(core.has_valid_check_character());
    Ok(())
}
```

- Writing stores the normalized form, as PHP's cast does; parsing an invalid string fails before any insert.
- `CodiceFiscaleColumn`: a stored value that is not a structurally valid codice fiscale is a decode error (the row fails to load). `Option<CodiceFiscaleColumn>` is a nullable column that reads NULL as `None` but still errors on garbage.
- `LenientCodiceFiscaleColumn` is the PHP cast's read side: NULL and any invalid stored value read as `None` (`.get()`), so a legacy row never makes a model unreadable. It is a separate type because the framework decodes every `Option<T>` through `T`'s own decode and fails the row when that fails.
- Both convert to and from `CodiceFiscale`, and compare with `eq`/`ne`/`is_in` in a model `where`.

## Updating the birthplace data

```text
$ cargo run -- codice-fiscale:update-places
Downloading ANPR comuni archive...
...
Wrote 563 domestic and 285 foreign birthplaces to storage/codicefiscale/places.json.
```

The command downloads the four configured sources with the framework's HTTP client, builds the dataset with the core's `sources` feature and writes it atomically (a temp file in the same directory, then a rename; ADR-0014). It takes no options: unlike PHP's `--municipalities-only` and `--countries-only`, the Rust dataset is one file built from all four sources.

- Each download makes up to three attempts with a pause between them (`CODICEFISCALE_RETRY_DELAY_MS`), retrying a dropped connection, a 5xx or an ISTAT page cut short; a 4xx fails at once. This is PHP's policy.
- ISTAT's suppressed-comuni report is fetched in pages of 200 rows, as in PHP, and the fetch fails unless it collects exactly the `totalRows` the report declares.
- A failed download or parse writes nothing: the previous file stays byte-for-byte as it was, and the command exits with status 1.

The package never schedules the command, so it makes no network call you did not ask for. To refresh the data weekly, schedule it in your application:

```rust,no_run
use laravel::Application;

Application::configure()
    .with_schedule(|schedule, _| {
        schedule.command("codice-fiscale:update-places").weekly();
    })
    .run();
```

### Reloading without a restart

A running server or queue worker picks up a new dataset on its own (ADR-0010). The provider registers a tick, `codice-fiscale:reload-places`, that every `CODICEFISCALE_RELOAD_INTERVAL` seconds compares a stamp of the dataset file (modification time, length and, on Unix, the inode) with the stamp of the data being served. Only a different stamp reloads the file, on a blocking thread, and swaps the new repository in atomically through `BirthPlaces`. A file that is missing or cannot be loaded leaves the current data in place and logs one warning. Lookups take a snapshot (`BirthPlaces::current()` clones an `Arc`) and never wait for a reload. Framework ticks run in the server, in `queue:work` and in commands marked `with_ticks`; a short-lived command loads the file once at start.

## Fake data (`fake` feature)

`fake_codice_fiscale` takes the framework's `Faker` and returns a random, structurally valid `CodiceFiscale`. It uses only `Faker`'s public methods (`pick`, `first_name`, `last_name`, `date_between`), so `Faker::seed`, and the seed `#[laravel::test]` sets from the test's name, make it reproducible. The birthplace is one of ten fixed municipalities (the core's `faker::known_birth_places()`), so no dataset is needed. It needs the framework's `database` feature, because that is where `Faker` lives; the `fake` feature turns it on without a driver.

```rust,no_run
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel_codicefiscale::{CodiceFiscaleColumn, fake_codice_fiscale};

#[model]
pub struct Person {
    pub id: i64,
    pub fiscal_code: CodiceFiscaleColumn,
}

#[factory(Person)]
pub struct PersonFactory;

impl PersonFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Person> {
        create!(Person { fiscal_code: CodiceFiscaleColumn::from(fake_codice_fiscale(fake)) })
    }
}
```

Birth dates fall in the last 100 years as of the framework clock's today. `fake_codice_fiscale_on(fake, date)` pins the reference date. Only the birthplaces already valid on that date are drawn (Venezia from 1999-04-17, Torino from 1889-08-12), and for a date from 1900 on birth dates are never before 1900-01-01; for a date from 2000-01-01 on the codici fiscali are the same as in 0.1.0. A date before 1889-08-12, when no birthplace is valid yet, panics: "faker: reference date YYYY-MM-DD is before 1889-08-12, the earliest date a known birthplace is valid from".

## Agent skill

`codice-fiscale:install-skill` writes a usage skill for AI agents, which describes the Rust API of both crates, into the app's agent skills folder. It is the counterpart of PHP's Boost guideline and skill; there is no upgrade skill.

```text
$ cargo run -- codice-fiscale:install-skill
Installed the skill at ./.claude/skills/using-laravel-codicefiscale/SKILL.md.
```

- Nothing runs it for you: the package never writes into your app on its own.
- The default folder is `.claude/skills` under the app's base path (Laravel for Rust has no agent convention of its own). `--path <dir>` picks another one, relative to the base path or absolute, for example `--path .agents/skills`.
- It refuses to overwrite an existing `SKILL.md`, so your edits stay yours; `--force` replaces it.
- The skill text is the `SKILL` constant, embedded in the crate.

## Parity with PHP

Behaviour matches the PHP package, proven by the golden corpus in the repository (ADR-0009). Each release matches one PHP version:

| Release | PHP version | PHP commit |
|---|---|---|
| 0.1.x | 3.3.0 | `a66afc919befbb6b8e5a038d39ee76759959687c` |

Differences from PHP are listed in the [repository README](https://github.com/robertogallea/laravel-codicefiscale-rs#differences-from-php).

## Features and Rust versions

| Feature | Adds |
|---|---|
| `model` | `CodiceFiscaleColumn` and `LenientCodiceFiscaleColumn`; turns on `laravel-rust/database`, no driver. |
| `fake` | `fake_codice_fiscale` and `fake_codice_fiscale_on`; turns on `laravel-rust/database` and `codicefiscale/fake`. |
| `sqlite` | Pass-through to `laravel-rust/database-sqlite`. The framework's `database` feature compiles only with a driver, which your app brings itself, so you never need this in an app; it is for builds with no app around them (`cargo doc`, docs.rs, `--all-features`). |

All are off by default, and the default build has no database support. Minimum Rust version: 1.99, the framework's. The core `codicefiscale` supports 1.85.

## License

MIT.
