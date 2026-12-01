# The birthplace dataset is persisted as a versioned JSON file defined by the core, not a SQLite database

The PHP package stores birthplaces in a dedicated SQLite file that it queries on every call (PHP ADR-0004/0005). In the Rust port the repository lives in memory (ADR-0010), so the stored dataset is only persistence. Package migrations in Laravel for Rust always run on the app's default connection, which PHP ADR-0004 forbids touching. The dataset is therefore one JSON file whose format is defined and versioned by the core. Its header holds the format version, each source's download date, and the PHP parity version. It is written atomically with a temp file and rename, which is also the adapter's reload trigger. The core can load and save it, so non-Laravel users get the same pipeline. The adapter's default location is `storage/app/codicefiscale/places.json`.

## Considered Options

- **SQLite with PHP's two-table schema**: would let a PHP app and a Rust app share one file, but adds a DB dependency for data that is never queried in place.
- **Tables in the app's DB via package migrations**: rejected for the same reason as in PHP ADR-0004.
