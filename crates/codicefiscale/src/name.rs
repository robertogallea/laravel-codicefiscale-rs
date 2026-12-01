//! Name encoding for generation and matching: the Italian name normalizer
//! behind the [`NameNormalizer`] trait, and the surname and first-name codes.

const VOWELS: &[u8] = b"AEIOU";

/// Encodes an already-normalized (upper case, `A-Z` only) surname or first
/// name into its three-letter code. Run a [`NameNormalizer`] first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NameEncoder;

impl NameEncoder {
    /// The surname code: the first three consonants, padded with vowels and
    /// then `X`.
    pub fn surname_code(&self, normalized_surname: &str) -> String {
        let consonants = consonants_of(normalized_surname);
        let code: Vec<u8> = consonants.into_iter().take(3).collect();
        pad(code, normalized_surname)
    }

    /// The first-name code: all consonants when there are three or fewer;
    /// otherwise the first, third and fourth. Padded with vowels and then `X`.
    pub fn name_code(&self, normalized_name: &str) -> String {
        let consonants = consonants_of(normalized_name);
        let code = if consonants.len() <= 3 {
            consonants
        } else {
            vec![consonants[0], consonants[2], consonants[3]]
        };
        pad(code, normalized_name)
    }
}

fn consonants_of(normalized: &str) -> Vec<u8> {
    normalized
        .bytes()
        .filter(|b| b.is_ascii_uppercase() && !VOWELS.contains(b))
        .collect()
}

fn pad(mut code: Vec<u8>, normalized: &str) -> String {
    code.extend(
        normalized
            .bytes()
            .filter(|b| VOWELS.contains(b))
            .take(3usize.saturating_sub(code.len())),
    );
    code.resize(3, b'X');
    String::from_utf8(code).expect("ASCII letters")
}

/// Turns a name as a person typed it (accents, apostrophes, mixed case, extra
/// whitespace) into the plain upper case `A-Z` form [`NameEncoder`] expects.
pub trait NameNormalizer: Send + Sync {
    /// The normalized name.
    fn normalize(&self, name: &str) -> String;
}

/// The default [`NameNormalizer`], as in PHP: trim, upper-case, fold Latin
/// diacritics to plain letters, then drop everything that is not `A-Z`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ItalianNameNormalizer;

/// PHP's `LatinDiacritics::MAP`. Broader transliteration is out of scope.
fn fold(c: char) -> char {
    match c {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'A',
        'È' | 'É' | 'Ê' | 'Ë' => 'E',
        'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
        'Ç' => 'C',
        'Ñ' => 'N',
        'Ý' => 'Y',
        other => other,
    }
}

impl NameNormalizer for ItalianNameNormalizer {
    fn normalize(&self, name: &str) -> String {
        name.trim()
            .to_uppercase()
            .chars()
            .map(fold)
            .filter(char::is_ascii_uppercase)
            .collect()
    }
}
