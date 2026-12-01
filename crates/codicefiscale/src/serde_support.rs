//! Serde plumbing shared by the dataset file (always compiled) and the public
//! `serde` feature.
//!
//! Codes travel as plain strings and are validated through `FromStr`, so a
//! value read from JSON gets the same trimming, upper-casing and structural
//! check as one parsed from user input.

/// `#[serde(with = "...")]` helper: any `Display + FromStr` type as a string.
pub(crate) mod as_string {
    use std::fmt::Display;
    use std::str::FromStr;

    use serde::{Deserialize, Deserializer, Serializer};

    pub(crate) fn serialize<T: Display, S: Serializer>(
        value: &T,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_str(value)
    }

    pub(crate) fn deserialize<'de, T, D>(deserializer: D) -> Result<T, D::Error>
    where
        T: FromStr,
        T::Err: Display,
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// The public impls, behind the `serde` feature: the string-like value types
/// serialize as strings.
#[cfg(feature = "serde")]
mod public {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::{BirthPlaceCode, CodiceFiscale, CountryCode};

    macro_rules! serde_as_string {
        ($($t:ty),*) => {$(
            impl Serialize for $t {
                fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                    super::as_string::serialize(self, s)
                }
            }
            impl<'de> Deserialize<'de> for $t {
                fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                    super::as_string::deserialize(d)
                }
            }
        )*};
    }
    serde_as_string!(CodiceFiscale, BirthPlaceCode, CountryCode);
}
