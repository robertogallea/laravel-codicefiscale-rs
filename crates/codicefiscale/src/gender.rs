use std::fmt;

/// The gender encoded in a codice fiscale: the day of birth is offset by 40
/// for a female.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Gender {
    /// Encoded as the plain day of birth.
    Male,
    /// Encoded as the day of birth plus 40.
    Female,
}

impl Gender {
    /// `"M"` or `"F"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Male => "M",
            Self::Female => "F",
        }
    }
}

impl fmt::Display for Gender {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
