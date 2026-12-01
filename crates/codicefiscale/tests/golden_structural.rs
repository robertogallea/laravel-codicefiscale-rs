//! Runs every case of the structural golden corpus against the public API.
//!
//! The corpus lives at `tests/golden/structural.json` in the workspace root
//! (ADR-0009) and is exported from the PHP package; it is never edited by hand.

use codicefiscale::{CodiceFiscale, OmocodiaPositions, checksum};
use serde_json::Value;

fn corpus() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/golden/structural.json"
    );
    let text = std::fs::read_to_string(path).expect("structural golden corpus is readable");
    let corpus: Value = serde_json::from_str(&text).expect("corpus is valid JSON");
    assert_eq!(corpus["header"]["corpus_format_version"], 1);
    corpus
}

fn section(name: &str) -> Vec<Value> {
    let cases = corpus()["sections"][name]
        .as_array()
        .unwrap_or_else(|| panic!("section `{name}` is missing"))
        .clone();
    assert!(!cases.is_empty(), "section `{name}` is empty");
    cases
}

fn str_field<'a>(case: &'a Value, key: &str) -> &'a str {
    case[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` is not a string in {case}"))
}

#[test]
fn format() {
    for case in section("format") {
        let input = str_field(&case, "input");
        let parsed = input.parse::<CodiceFiscale>();
        match case["try_from"].as_str() {
            Some(expected) => {
                let cf = parsed.unwrap_or_else(|e| panic!("{input:?} should parse: {e}"));
                assert_eq!(cf.as_str(), expected, "input {input:?}");
            }
            None => {
                assert!(
                    case["error"].is_string(),
                    "corpus case has no error: {case}"
                );
                assert!(parsed.is_err(), "{input:?} should not parse");
            }
        }
    }
}

#[test]
fn checksum_calculate() {
    for case in section("checksum_calculate") {
        let input = str_field(&case, "input");
        let expected = str_field(&case, "check_character");
        let computed = checksum::calculate(input).unwrap_or_else(|e| panic!("{input}: {e}"));
        assert_eq!(computed.to_string(), expected, "prefix {input}");
    }
}

#[test]
fn checksum_verify() {
    for case in section("checksum_verify") {
        let code = str_field(&case, "code");
        let expected = case["valid"].as_bool().expect("valid is a bool");
        assert_eq!(checksum::verify(code), expected, "code {code}");
        let cf: CodiceFiscale = code.parse().expect("corpus verify codes are well-formed");
        assert_eq!(cf.has_valid_check_character(), expected, "code {code}");
    }
}

#[test]
fn omocodia_canonical() {
    for case in section("omocodia_canonical") {
        let input = str_field(&case, "input");
        let cf: CodiceFiscale = input.parse().expect("corpus input parses");
        assert_eq!(
            cf.canonical().as_str(),
            str_field(&case, "canonical"),
            "{input:?}"
        );
        assert_eq!(
            u64::from(cf.omocodia_level()),
            case["level"].as_u64().expect("level is a number"),
            "{input:?}"
        );
    }
}

#[test]
fn omocodia_equivalence() {
    for case in section("omocodia_equivalence") {
        let a: CodiceFiscale = str_field(&case, "a").parse().expect("a parses");
        let b: CodiceFiscale = str_field(&case, "b").parse().expect("b parses");
        let expected = case["equivalent"].as_bool().expect("equivalent is a bool");
        assert_eq!(a.is_equivalent_to(&b), expected, "{a} vs {b}");
    }
}

/// The corpus indexes variants in the order PHP yields them: bit 6 of the
/// index (the most significant) selects the first eligible position, bit 0
/// the last. The public API keys its position set the other way round (bit
/// `i` is the `i`-th eligible position), so the index is bit-reversed.
fn positions_for_corpus_index(index: u64) -> OmocodiaPositions {
    let reversed = (index as u8).reverse_bits() >> 1;
    OmocodiaPositions::from_bits(reversed).expect("a 7-bit mask")
}

#[test]
fn omocodia_variants() {
    for case in section("omocodia_variants") {
        let input = str_field(&case, "input");
        let cf: CodiceFiscale = input.parse().expect("corpus input parses");
        let variants = case["variants"].as_array().expect("variants is an array");
        assert!(!variants.is_empty());
        for variant in variants {
            let index = variant["index"].as_u64().expect("index is a number");
            let expected = str_field(variant, "code");
            let positions = positions_for_corpus_index(index);
            let produced = cf.omocodia_variant(positions);
            assert_eq!(produced.as_str(), expected, "{input:?} index {index}");
            assert_eq!(
                u64::from(produced.omocodia_level()),
                variant["level"].as_u64().expect("level is a number"),
                "{input:?} index {index}"
            );
            assert_eq!(produced.omocodia_positions(), positions);
        }
        if case["scope"] == "full" {
            // The all-variants iterator yields the same 128 codes in corpus order.
            let all: Vec<_> = cf.omocodia_variants().collect();
            assert_eq!(all.len(), variants.len());
            for (produced, variant) in all.iter().zip(variants) {
                assert_eq!(produced.as_str(), str_field(variant, "code"), "{input:?}");
            }
        }
    }
}

/// Guards against the corpus growing a section this harness silently ignores.
#[test]
fn every_corpus_section_is_run() {
    const RUN: [&str; 6] = [
        "format",
        "checksum_calculate",
        "checksum_verify",
        "omocodia_canonical",
        "omocodia_equivalence",
        "omocodia_variants",
    ];
    let corpus = corpus();
    let sections = corpus["sections"]
        .as_object()
        .expect("sections is an object");
    for name in sections.keys() {
        assert!(RUN.contains(&name.as_str()), "section `{name}` has no test");
    }
    let total: usize = sections
        .values()
        .map(|s| s.as_array().map_or(0, Vec::len))
        .sum();
    println!(
        "structural corpus: {total} cases in {} sections",
        sections.len()
    );
}
