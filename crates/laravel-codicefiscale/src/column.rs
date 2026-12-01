//! The model column type (ADR-0012).
//!
//! Laravel for Rust has no custom casts: a model field's Rust type decides how
//! the column is read and written, through the framework's `Decode` and
//! `Value`. The orphan rule keeps the adapter from implementing those for the
//! core's [`CodiceFiscale`], so the column type is a wrapper around it.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use codicefiscale::{CodiceFiscale, ParseCodiceFiscaleError};
use laravel::db::{AnyRow, Decode, Nullable, Value};
use laravel::model::{ComparableTo, FillValue};
use serde::{Deserialize, Serialize};

/// A codice fiscale in a non-null model column.
///
/// Reading a value that is not a structurally valid codice fiscale fails the
/// decode (for a nullable column see [`LenientCodiceFiscaleColumn`]). Writing
/// stores the normalized form, the one PHP's cast stores.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CodiceFiscaleColumn(CodiceFiscale);

impl CodiceFiscaleColumn {
    /// The core value.
    pub fn codice_fiscale(&self) -> &CodiceFiscale {
        &self.0
    }

    /// The normalized string, as stored.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The core value, by value.
    pub fn into_inner(self) -> CodiceFiscale {
        self.0
    }
}

impl From<CodiceFiscale> for CodiceFiscaleColumn {
    fn from(value: CodiceFiscale) -> Self {
        Self(value)
    }
}

impl From<CodiceFiscaleColumn> for CodiceFiscale {
    fn from(value: CodiceFiscaleColumn) -> Self {
        value.0
    }
}

impl FromStr for CodiceFiscaleColumn {
    type Err = ParseCodiceFiscaleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse().map(Self)
    }
}

impl fmt::Display for CodiceFiscaleColumn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Decode for CodiceFiscaleColumn {
    fn decode(row: &AnyRow, index: usize) -> laravel::Result<Self> {
        Ok(String::decode(row, index)?.parse()?)
    }
}

impl Nullable for CodiceFiscaleColumn {
    fn null() -> Value<'static> {
        Value::Text(None)
    }
}

impl From<CodiceFiscaleColumn> for Value<'_> {
    fn from(value: CodiceFiscaleColumn) -> Self {
        Value::Text(Some(Cow::Owned(value.0.to_string())))
    }
}

impl<'a> From<&'a CodiceFiscaleColumn> for Value<'a> {
    fn from(value: &'a CodiceFiscaleColumn) -> Self {
        Value::Text(Some(Cow::Borrowed(value.as_str())))
    }
}

impl<'a> From<&&'a CodiceFiscaleColumn> for Value<'a> {
    fn from(value: &&'a CodiceFiscaleColumn) -> Self {
        <Value as From<&CodiceFiscaleColumn>>::from(*value)
    }
}

/// A codice fiscale in a nullable model column that never makes a row
/// unreadable.
///
/// NULL and a stored value that is not a structurally valid codice fiscale
/// both read as `None`, like PHP's cast (`tryFrom()`), so a legacy row never
/// stops a model from loading. Use it instead of `Option<CodiceFiscaleColumn>`:
/// the framework decodes any `Option<T>` through `T`'s own decode and fails the
/// row when it fails, with no hook to turn that into `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LenientCodiceFiscaleColumn(Option<CodiceFiscaleColumn>);

impl LenientCodiceFiscaleColumn {
    /// The code, if the column held a valid one.
    pub fn get(&self) -> Option<&CodiceFiscaleColumn> {
        self.0.as_ref()
    }

    /// The code, by value.
    pub fn into_inner(self) -> Option<CodiceFiscaleColumn> {
        self.0
    }
}

impl From<Option<CodiceFiscaleColumn>> for LenientCodiceFiscaleColumn {
    fn from(value: Option<CodiceFiscaleColumn>) -> Self {
        Self(value)
    }
}

impl From<CodiceFiscaleColumn> for LenientCodiceFiscaleColumn {
    fn from(value: CodiceFiscaleColumn) -> Self {
        Self(Some(value))
    }
}

impl From<CodiceFiscale> for LenientCodiceFiscaleColumn {
    fn from(value: CodiceFiscale) -> Self {
        Self(Some(value.into()))
    }
}

impl From<LenientCodiceFiscaleColumn> for Option<CodiceFiscale> {
    fn from(value: LenientCodiceFiscaleColumn) -> Self {
        value.0.map(CodiceFiscaleColumn::into_inner)
    }
}

impl Decode for LenientCodiceFiscaleColumn {
    const NULLABLE: bool = true;

    fn decode(row: &AnyRow, index: usize) -> laravel::Result<Self> {
        // NULL, a value that is not a string (PHP's cast reads it as null
        // too) and a string that is not a codice fiscale are all absent.
        let stored = Option::<String>::decode(row, index).ok().flatten();
        Ok(Self(stored.and_then(|text| text.parse().ok())))
    }
}

impl Nullable for LenientCodiceFiscaleColumn {
    fn null() -> Value<'static> {
        Value::Text(None)
    }
}

impl From<LenientCodiceFiscaleColumn> for Value<'_> {
    fn from(value: LenientCodiceFiscaleColumn) -> Self {
        value.0.map_or_else(CodiceFiscaleColumn::null, Into::into)
    }
}

impl<'a> From<&'a LenientCodiceFiscaleColumn> for Value<'a> {
    fn from(value: &'a LenientCodiceFiscaleColumn) -> Self {
        match &value.0 {
            Some(code) => code.into(),
            None => CodiceFiscaleColumn::null(),
        }
    }
}

impl<'a> From<&&'a LenientCodiceFiscaleColumn> for Value<'a> {
    fn from(value: &&'a LenientCodiceFiscaleColumn) -> Self {
        <Value as From<&LenientCodiceFiscaleColumn>>::from(*value)
    }
}

// A strict code fills and compares with a lenient column, as a `T` does with
// an `Option<T>` column.
impl ComparableTo<LenientCodiceFiscaleColumn> for CodiceFiscaleColumn {}

impl ComparableTo<LenientCodiceFiscaleColumn> for &CodiceFiscaleColumn {}

impl FillValue<LenientCodiceFiscaleColumn> for CodiceFiscaleColumn {
    async fn fill(self) -> laravel::Result<LenientCodiceFiscaleColumn> {
        Ok(self.into())
    }
}

impl FillValue<LenientCodiceFiscaleColumn> for &CodiceFiscaleColumn {
    fn fill(
        self,
    ) -> impl Future<Output = laravel::Result<LenientCodiceFiscaleColumn>> + Send + 'static {
        std::future::ready(Ok(self.clone().into()))
    }
}
