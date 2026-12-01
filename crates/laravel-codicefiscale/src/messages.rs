//! The built-in English and Italian message sets (ADR-0013), copied from the
//! PHP package's `lang/{en,it}/validation.php`.

use crate::config::Locale;

/// A message key: the validation failures of the core plus `mismatch`
/// (ADR-0015). Keys are the PHP package's (its pre-3.3
/// `birth_place_not_valid_on_date` is `birth_place_not_attributable`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MessageKey {
    /// Not a structurally valid codice fiscale.
    InvalidFormat,
    /// The check character does not match.
    InvalidChecksum,
    /// No plausible birth date.
    InvalidDate,
    /// The birthplace code has never existed.
    UnknownBirthPlace,
    /// Every era of the birthplace code ended before the birth date.
    BirthPlaceNotAttributable,
    /// The code does not match a sibling field.
    Mismatch,
}

impl MessageKey {
    /// Every key, in the order PHP lists them.
    pub const ALL: [Self; 6] = [
        Self::InvalidFormat,
        Self::InvalidChecksum,
        Self::InvalidDate,
        Self::UnknownBirthPlace,
        Self::BirthPlaceNotAttributable,
        Self::Mismatch,
    ];

    /// The key's name, as in the core's `ValidationError::as_str`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidFormat => "invalid_format",
            Self::InvalidChecksum => "invalid_checksum",
            Self::InvalidDate => "invalid_date",
            Self::UnknownBirthPlace => "unknown_birth_place",
            Self::BirthPlaceNotAttributable => "birth_place_not_attributable",
            Self::Mismatch => "mismatch",
        }
    }

    /// The built-in template for `locale`.
    pub const fn template(self, locale: Locale) -> &'static str {
        match locale {
            Locale::En => match self {
                Self::InvalidFormat => "The :attribute is not a validly formatted codice fiscale.",
                Self::InvalidChecksum => "The :attribute has an invalid check character.",
                Self::InvalidDate => "The :attribute encodes a date that does not exist.",
                Self::UnknownBirthPlace => {
                    "The :attribute references a birthplace that is not recognized."
                }
                Self::BirthPlaceNotAttributable => {
                    "The :attribute references a birthplace that had already ceased to exist on the encoded date."
                }
                Self::Mismatch => "The :attribute does not match the provided :field.",
            },
            Locale::It => match self {
                Self::InvalidFormat => {
                    "Il campo :attribute non è un codice fiscale correttamente formattato."
                }
                Self::InvalidChecksum => {
                    "Il campo :attribute presenta un carattere di controllo non valido."
                }
                Self::InvalidDate => "Il campo :attribute codifica una data inesistente.",
                Self::UnknownBirthPlace => {
                    "Il campo :attribute fa riferimento a un luogo di nascita non riconosciuto."
                }
                Self::BirthPlaceNotAttributable => {
                    "Il campo :attribute fa riferimento a un luogo di nascita già cessato alla data codificata."
                }
                Self::Mismatch => {
                    "Il campo :attribute non corrisponde al valore fornito per :field."
                }
            },
        }
    }
}

impl From<codicefiscale::ValidationError> for MessageKey {
    fn from(error: codicefiscale::ValidationError) -> Self {
        use codicefiscale::ValidationError as E;
        match error {
            E::InvalidFormat => Self::InvalidFormat,
            E::InvalidChecksum => Self::InvalidChecksum,
            E::InvalidDate => Self::InvalidDate,
            E::UnknownBirthPlace => Self::UnknownBirthPlace,
            E::BirthPlaceNotAttributable => Self::BirthPlaceNotAttributable,
            // `ValidationError` is non-exhaustive: a failure this adapter does
            // not know yet reads as a format failure rather than panicking.
            _ => Self::InvalidFormat,
        }
    }
}
