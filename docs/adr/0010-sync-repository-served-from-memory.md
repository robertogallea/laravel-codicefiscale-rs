# The birthplace repository is synchronous and served from memory; the adapter reloads it when the data changes

PHP's `BirthPlaceRepository` queries a SQLite file on every call (PHP ADR-0004). Laravel for Rust is async on Tokio, while the core must also serve CLIs and WASM. The whole birthplace dataset is about 20k rows and read-only between updates. So the core's repository trait is **synchronous**, and the core ships an in-memory implementation. The adapter loads it at boot and swaps in a freshly loaded copy atomically when the stored data changes. That keeps PHP's "run the update command, and the new data applies without a restart" behaviour.

## Considered Options

- **Async trait**: matches the framework, but forces async on every core user for what is a lookup in memory.
- **Sync trait with a blocking DB query on each call**: blocks Tokio worker threads.
