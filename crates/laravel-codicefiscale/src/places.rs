//! The shared birthplace repository (ADR-0010).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::SystemTime;

use codicefiscale::{BirthPlaceDataset, InMemoryBirthPlaceRepository};

/// The application's birthplace repository, behind a handle that can swap in
/// a freshly loaded copy atomically. A reader takes a snapshot with
/// [`current`](Self::current) and keeps it for as long as it needs; a swap
/// never invalidates a snapshot already taken.
///
/// A lookup never waits for a reload. A reload (reading and parsing the file)
/// runs outside the lock, and the write lock covers only the store of one
/// `Arc`, so a reader's wait is as long as an `Arc` clone and a pointer
/// store. That is why the handle stays on `std::sync::RwLock`: a lock-free
/// swap (`arc-swap`) would shave a few nanoseconds off a wait that is already
/// that short, at the price of a dependency.
///
/// # Reloading
///
/// The dataset file is replaced by an atomic rename (ADR-0014), possibly by
/// another process: the scheduled `codice-fiscale:update-places` runs in its
/// own. The provider registers a tick that calls
/// [`reload_if_changed`](Self::reload_if_changed) every few seconds. It
/// compares a cheap stamp of the file (modification time, length and, on
/// Unix, the inode, which a rename always changes) and reloads only when the
/// stamp differs from the one of the data being served. The update command
/// swaps the repository directly in the process it runs in.
#[derive(Debug)]
pub struct BirthPlaces {
    current: RwLock<Arc<InMemoryBirthPlaceRepository>>,
    path: PathBuf,
    /// The stamp of the file as it was when the served data was loaded.
    seen: Mutex<Option<Stamp>>,
}

impl BirthPlaces {
    pub(crate) fn new(
        repository: InMemoryBirthPlaceRepository,
        path: PathBuf,
        seen: Option<Stamp>,
    ) -> Self {
        Self {
            current: RwLock::new(Arc::new(repository)),
            path,
            seen: Mutex::new(seen),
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
    ///
    /// The dataset file is not consulted: if it changes later, the next
    /// [`reload_if_changed`](Self::reload_if_changed) replaces this data.
    pub fn replace(&self, repository: InMemoryBirthPlaceRepository) {
        *self
            .current
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Arc::new(repository);
    }

    /// Swaps in a repository built from the file the caller has just written,
    /// and remembers the file's stamp so the next reload check leaves it be.
    pub(crate) fn swap_in_written(&self, repository: InMemoryBirthPlaceRepository) {
        self.replace(repository);
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = Stamp::of(&self.path);
    }

    /// Reloads the dataset file when it is not the one being served, and
    /// returns whether it swapped in a new repository.
    ///
    /// A missing file, or one that cannot be loaded, leaves the current data
    /// in place (a bad file is warned about once, not at every check). The
    /// file is read on a blocking thread, never on the caller's.
    pub async fn reload_if_changed(self: &Arc<Self>) -> laravel::Result<bool> {
        let places = Arc::clone(self);
        let outcome = laravel::task::spawn_blocking(move || places.load_if_changed())
            .await
            .map_err(laravel::Error::from)?;
        Ok(match outcome {
            Loaded::Unchanged => false,
            Loaded::Reloaded(repository) => {
                self.replace(repository);
                tracing::info!(path = %self.path.display(), "reloaded the birthplace dataset");
                true
            }
            Loaded::Unreadable(error) => {
                tracing::warn!(
                    path = %self.path.display(),
                    %error,
                    "the birthplace dataset file changed but cannot be loaded; keeping the \
                     current birthplace data"
                );
                false
            }
        })
    }

    /// The blocking half: stat the file and, if it is not the version being
    /// served, read it. It touches no lock a lookup takes.
    fn load_if_changed(&self) -> Loaded {
        let Some(stamp) = Stamp::of(&self.path) else {
            return Loaded::Unchanged;
        };
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if *seen == Some(stamp) {
            return Loaded::Unchanged;
        }
        // Remember the stamp even when the file is bad, so it is warned about
        // once rather than at every check.
        *seen = Some(stamp);
        drop(seen);
        match BirthPlaceDataset::load(&self.path) {
            Ok(dataset) => Loaded::Reloaded(dataset.into_repository()),
            Err(error) => Loaded::Unreadable(error),
        }
    }
}

enum Loaded {
    Unchanged,
    Reloaded(InMemoryBirthPlaceRepository),
    Unreadable(codicefiscale::DatasetError),
}

/// What identifies one version of the dataset file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
    #[cfg(unix)]
    inode: (u64, u64),
}

impl Stamp {
    /// The stamp of the file at `path`, or `None` when it cannot be read.
    pub(crate) fn of(path: &Path) -> Option<Self> {
        let metadata = std::fs::metadata(path).ok()?;
        #[cfg(unix)]
        let inode = {
            use std::os::unix::fs::MetadataExt;
            (metadata.dev(), metadata.ino())
        };
        Some(Self {
            modified: metadata.modified().ok(),
            len: metadata.len(),
            #[cfg(unix)]
            inode,
        })
    }
}
