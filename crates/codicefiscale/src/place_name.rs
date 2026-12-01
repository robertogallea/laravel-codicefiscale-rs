//! Birthplace-name normalization for searching.

/// Normalizes a birthplace name for matching, as the PHP package does.
///
/// Upper-cases, folds the Latin diacritics of PHP's `LatinDiacritics` table to
/// plain letters, drops every character that is not `A-Z`, an apostrophe or a
/// space, then collapses runs of spaces and trims. Word and apostrophe
/// boundaries are kept, so `L'Aquila` stays distinct from `Laquila`.
///
/// ```
/// use codicefiscale::normalize_place_name;
///
/// assert_eq!(normalize_place_name("  Città   di Castello "), "CITTA DI CASTELLO");
/// ```
pub fn normalize_place_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut pending_space = false;
    for c in name.chars().flat_map(char::to_uppercase) {
        let c = fold(c);
        match c {
            ' ' => pending_space = !out.is_empty(),
            'A'..='Z' | '\'' => {
                if pending_space {
                    out.push(' ');
                    pending_space = false;
                }
                out.push(c);
            }
            _ => {}
        }
    }
    out
}

/// PHP's `LatinDiacritics::MAP`; upper-case only, as it is applied after
/// upper-casing.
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
