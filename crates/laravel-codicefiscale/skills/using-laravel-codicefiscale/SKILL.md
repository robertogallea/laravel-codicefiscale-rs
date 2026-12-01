---
name: using-laravel-codicefiscale
description: "Use when generating, parsing, validating or matching an Italian codice fiscale in a Laravel for Rust app, or when touching the birthplace data (BirthPlaceCode, BirthPlace) or the laravel-codicefiscale integrations: CodiceFiscaleRule, CodiceFiscaleMatchRule, CodiceFiscaleColumn, fake_codice_fiscale, codice-fiscale:update-places. Covers the Rust crates codicefiscale and laravel-codicefiscale."
---

# Using codicefiscale and laravel-codicefiscale

Two crates. `codicefiscale` is the framework-agnostic core. `laravel-codicefiscale` is the Laravel for Rust adapter on top of it. The rustdoc of each public type is the full contract (`cargo doc --open -p codicefiscale`); this skill is a map to it. Read the item's docs before calling an API you have not confirmed.

## Reach for these, do not hand-roll them

- **`CodiceFiscale`**: the only value type for a codice fiscale. `parse()` trims, upper-cases and checks structure only, never the check character or the birthplace. Use `has_valid_check_character()` for the check character.
- **`Generator`**: builds a `CodiceFiscale` from a `Person`, which takes a `BirthPlaceCode`, not a place name. `generate_from_parts` is the shortcut. It needs no birthplace data.
- **`Parser`**: decodes a `CodiceFiscale` into its parts. `surname_code()` and `name_code()` are 3-character encoded fragments, never the person's real name. `birth_date()` and `birth_year()` are `Option`: the two-digit year is ambiguous, so Reference-date resolution picks the most plausible candidate as of the reference date, and returns `None` when no Plausible birth date exists.
- **`Validator`**: `validate()` returns every failure in order as a `ValidationResult` of `ValidationError`s (`invalid_format`, `invalid_checksum`, `invalid_date`, `unknown_birth_place`, `birth_place_not_attributable`), with `validate_format`, `validate_checksum` and `validate_semantics` as separate tiers. It judges the birthplace by an Attributable birthplace code, never by on-date validity alone.
- **`Matcher`**: compares a `CodiceFiscale` with a `PartialPerson`. A field that is absent is skipped, not mismatched. Nothing else compares a codice fiscale with a person.
- **Omocodia**: `canonical()` returns the Canonical form, `omocodia_variant(OmocodiaPositions)` one substitution and `omocodia_variants()` all 128.
- **Birthplace domain**: `BirthPlaceRepository` (`eras`, `find`, `search`, `attributable_era`) over `BirthPlace` records, each a Domestic birthplace or a Foreign birthplace with a `[valid_from, valid_to)` era. `Parser::parse(..).birth_place()` is the Attributable era, which is `None` for an unknown code or a code whose every era ended before the birth. A Retired birthplace code still resolves. Check that a code exists at all with `eras(code)` not empty.

The core never reads a clock: `Parser`, `Validator` and `Matcher` take an explicit reference date (a `jiff::civil::Date`) and an `Arc<dyn BirthPlaceRepository>`. The default maximum age is 120.

```rust
use std::sync::Arc;
use codicefiscale::{BirthPlaceRepository, InMemoryBirthPlaceRepository, Validator};

let repository: Arc<dyn BirthPlaceRepository> = Arc::new(InMemoryBirthPlaceRepository::default());
let result = Validator::new(repository, "2026-12-01".parse().unwrap()).validate("RSSMRA95E05F205A");
assert!(!result.is_valid());
```

## In a Laravel for Rust app

The framework has no package auto-discovery: `providers.add(CodiceFiscaleServiceProvider)` once, then:

- **`CodiceFiscaleRule::new()`** in `#[validate(...)]` checks format, check character and semantics, with built-in English and Italian messages (`CODICEFISCALE_LOCALE`).
- **`CodiceFiscaleMatchRule`** cross-checks sibling input fields: add one entry per field (`first_name("nome")`, `last_name`, `birth_date`, `birth_place`, `gender`). An absent or blank sibling is skipped.
- **A locale per rule**: `CodiceFiscaleRule::new().locale(Locale::It)` and `CodiceFiscaleMatchRule::gender("sesso").locale(Locale::It)` write that rule's messages in the given `Locale`, overriding `CODICEFISCALE_LOCALE` for it (the framework has no request locale). Set it on each `CodiceFiscaleMatchRule` entry you want translated. A `CODICEFISCALE_MESSAGE_<KEY>` override still wins over the built-in message.
- **`CodiceFiscaleColumn`** and **`LenientCodiceFiscaleColumn`** are model field types, behind the `model` feature. The strict one fails to load a row holding an invalid value; the lenient one reads NULL and invalid values as `None`. Both convert to and from `CodiceFiscale`.
- **`fake_codice_fiscale(&mut Faker)`**, behind the `fake` feature, gives a factory a random valid codice fiscale from `Faker`'s own methods, so `Faker::seed` keeps it reproducible. It is built from ten fixed municipalities and needs no dataset; it is not for a specific person.
- **`codice-fiscale:update-places`** downloads the ANPR, ISTAT and MAECI sources and writes the birthplace dataset file. Run it once before any semantic validation or birthplace lookup can succeed; until then every code fails with `unknown_birth_place`. It never touches the app's database, and the package never schedules it: schedule it in the app if you want it.

```rust,no_run
use laravel_codicefiscale::{CodiceFiscaleMatchRule, CodiceFiscaleRule, Locale};

#[laravel::input]
struct Registration {
    #[validate(
        required,
        CodiceFiscaleRule::new().locale(Locale::It),
        CodiceFiscaleMatchRule::gender("sesso").locale(Locale::It)
    )]
    codice_fiscale: String,
    sesso: Option<String>,
}
```

## Before writing code

1. Read the item's rustdoc. The names above are a map, not the contract.
2. Resolve birthplaces through the shared `BirthPlaces` repository (the provider registers it), not by building a repository per request.
3. Pass a `BirthPlaceCode` where a place is needed. `search()` turns a typed name into candidate `BirthPlace` records, and never feeds back into generation.
