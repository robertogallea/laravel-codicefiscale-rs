# The attributability failure is named `birth_place_not_attributable`, in both packages

PHP 3.x names this validation failure `birth_place_not_valid_on_date`. The name predates PHP ADR-0011 (here ADR-0003): a code fails only when every one of its eras ended before the birth date, and the glossary marks "valid on the birth date" as a term to avoid. The Rust port uses `birth_place_not_attributable` from its first release. PHP adopts the same name and accepts the old key as a deprecated alias until 4.0. Until PHP ships the rename, the golden corpus maps the old name to the new one.
