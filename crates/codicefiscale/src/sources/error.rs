use std::error::Error;
use std::fmt;

/// Why a source file could not be parsed. Individual rows with an unparseable
/// code are skipped and never produce this error; it means the file as a whole
/// is unusable (not the expected format, a missing column, a bad date).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SourceError {
    /// Which source, e.g. `anpr_comuni`; see [`crate::sources`] for the names.
    pub source_name: &'static str,
    /// What is wrong with it.
    pub reason: String,
}

impl SourceError {
    pub(crate) fn new(source_name: &'static str, reason: impl Into<String>) -> Self {
        Self {
            source_name,
            reason: reason.into(),
        }
    }
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid {} source: {}", self.source_name, self.reason)
    }
}

impl Error for SourceError {}
