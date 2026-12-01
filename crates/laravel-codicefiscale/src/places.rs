//! The shared birthplace repository (ADR-0010).

use std::sync::{Arc, RwLock};

use codicefiscale::InMemoryBirthPlaceRepository;

/// The application's birthplace repository, behind a handle that can swap in
/// a freshly loaded copy atomically. A reader takes a snapshot with
/// [`current`](Self::current) and keeps it for as long as it needs; a swap
/// never invalidates a snapshot already taken, and a lookup never waits for a
/// reload (the lock is held only to clone the `Arc`).
#[derive(Debug)]
pub struct BirthPlaces {
    current: RwLock<Arc<InMemoryBirthPlaceRepository>>,
}

impl BirthPlaces {
    pub(crate) fn new(repository: InMemoryBirthPlaceRepository) -> Self {
        Self {
            current: RwLock::new(Arc::new(repository)),
        }
    }

    /// The repository as of now.
    pub fn current(&self) -> Arc<InMemoryBirthPlaceRepository> {
        Arc::clone(
            &self
                .current
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    /// Replaces the repository. Snapshots already taken keep the old one.
    pub fn replace(&self, repository: InMemoryBirthPlaceRepository) {
        *self
            .current
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Arc::new(repository);
    }
}
