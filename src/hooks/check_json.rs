//! `check-json` — verify that files parse as JSON.
//!
//! On top of plain syntax checking, duplicate object keys are rejected (the
//! upstream hook uses a `object_pairs_hook` for this). serde_json silently
//! keeps the *last* duplicate, so we drive a custom seed visitor that walks
//! the whole document and fails on any repeated key.
//!
//! `--jsonc` switches to the JSON-with-comments dialect: comments and trailing
//! commas are allowed, while every other JSON5-ism (unquoted keys, single
//! quotes, missing commas, hex numbers, ...) stays rejected, so the check does
//! not silently relax into a different language. Duplicate-key rejection is
//! identical in both modes. The JSONC parser has no duplicate detection of its
//! own, so the AST is walked here instead.

use clap::Parser;
use jsonc_parser::ast::{ObjectPropName, Value as JsoncValue};
use serde::de::{DeserializeSeed, Error as _, MapAccess, SeqAccess, Visitor};
use std::collections::HashSet;

#[derive(Parser)]
#[command(
    about = "Check that JSON files parse as valid JSON (rejecting duplicate keys; --jsonc accepts comments and trailing commas)."
)]
struct Args {
    /// Accept JSONC: allow comments and trailing commas.
    #[arg(long)]
    jsonc: bool,

    /// Filenames to check.
    filenames: Vec<String>,
}

/// Seed that recursively validates a JSON document for duplicate keys.
struct DupSeed;

impl<'de> DeserializeSeed<'de> for DupSeed {
    type Value = ();
    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(DupVisitor)
    }
}

struct DupVisitor;

impl<'de> Visitor<'de> for DupVisitor {
    type Value = ();

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut seen = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key.clone()) {
                return Err(A::Error::custom(format!("Duplicate key: {key}")));
            }
            map.next_value_seed(DupSeed)?;
        }
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        while let Some(()) = seq.next_element_seed(DupSeed)? {}
        Ok(())
    }

    // JSON scalars carry no keys; accept them unchanged. serde_json routes
    // numbers to i64/u64/f64 and strings to the borrowed/owned `visit_*_str`.
    fn visit_bool<E: serde::de::Error>(self, _v: bool) -> Result<Self::Value, E> {
        Ok(())
    }
    fn visit_i64<E: serde::de::Error>(self, _v: i64) -> Result<Self::Value, E> {
        Ok(())
    }
    fn visit_u64<E: serde::de::Error>(self, _v: u64) -> Result<Self::Value, E> {
        Ok(())
    }
    fn visit_f64<E: serde::de::Error>(self, _v: f64) -> Result<Self::Value, E> {
        Ok(())
    }
    fn visit_str<E: serde::de::Error>(self, _v: &str) -> Result<Self::Value, E> {
        Ok(())
    }
    fn visit_borrowed_str<E: serde::de::Error>(self, _v: &str) -> Result<Self::Value, E> {
        Ok(())
    }
    fn visit_string<E: serde::de::Error>(self, _v: String) -> Result<Self::Value, E> {
        Ok(())
    }
    fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
        Ok(())
    }
}

/// Walk a JSONC AST and reject duplicate object keys, matching strict mode.
fn check_duplicates(value: &JsoncValue<'_>) -> Result<(), String> {
    match value {
        JsoncValue::Object(object) => {
            let mut seen = HashSet::new();
            for prop in &object.properties {
                let key = match &prop.name {
                    ObjectPropName::String(lit) => lit.value.as_ref(),
                    ObjectPropName::Word(lit) => lit.value,
                };
                if !seen.insert(key) {
                    return Err(format!("Duplicate key: {key}"));
                }
                check_duplicates(&prop.value)?;
            }
        }
        JsoncValue::Array(array) => {
            for element in &array.elements {
                check_duplicates(element)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Validate a document as JSONC while keeping the same duplicate-key rule as
/// strict JSON. Only comments and trailing commas are relaxed; every option
/// that would turn the parser into JSON5 is explicitly disabled.
fn check_jsonc(text: &str) -> Result<(), String> {
    let options = jsonc_parser::ParseOptions {
        allow_comments: true,
        allow_loose_object_property_names: false,
        allow_trailing_commas: true,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    };
    let parsed = jsonc_parser::parse_to_ast(text, &Default::default(), &options)
        .map_err(|err| err.to_string())?;
    // An empty or comment-only document has no value; strict JSON reports the
    // same "EOF while parsing a value" for it.
    let Some(value) = parsed.value else {
        return Err("EOF while parsing a value".to_owned());
    };
    check_duplicates(&value)
}

pub fn run(args: &[String]) -> i32 {
    let args =
        Args::parse_from(std::iter::once("check-json".to_owned()).chain(args.iter().cloned()));

    let mut retval = 0;
    for filename in &args.filenames {
        let Ok(bytes) = std::fs::read(filename) else {
            continue;
        };
        let result = if args.jsonc {
            match std::str::from_utf8(&bytes) {
                Ok(text) => check_jsonc(text),
                Err(err) => Err(err.to_string()),
            }
        } else {
            // `DupSeed` stops after the first value, so `end()` is required to
            // reject trailing content (serde_json's own `from_str` does this
            // via `end`; a bare `Deserializer` does not).
            let mut de = serde_json::Deserializer::from_slice(&bytes);
            match DupSeed.deserialize(&mut de) {
                Ok(()) => de.end().map_err(|err| err.to_string()),
                Err(err) => Err(err.to_string()),
            }
        };
        if let Err(err) = result {
            println!("{filename}: Failed to json decode ({err})");
            retval = 1;
        }
    }
    retval
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_on(contents: &[u8]) -> i32 {
        let path = crate::util::write_temp_file(contents);
        run(&[path.to_string_lossy().into_owned()])
    }

    fn run_jsonc(contents: &[u8]) -> i32 {
        let path = crate::util::write_temp_file(contents);
        run(&["--jsonc".to_owned(), path.to_string_lossy().into_owned()])
    }

    #[test]
    fn valid_json_passes() {
        assert_eq!(run_on(b"{\"a\": 1, \"b\": [1, 2, 3]}"), 0);
    }

    #[test]
    fn invalid_syntax_fails() {
        assert_eq!(run_on(b"{\"a\": 1,,}"), 1);
    }

    #[test]
    fn duplicate_top_level_key_fails() {
        assert_eq!(run_on(b"{\"a\": 1, \"a\": 2}"), 1);
    }

    #[test]
    fn duplicate_nested_key_fails() {
        assert_eq!(run_on(b"{\"a\": {\"b\": 1, \"b\": 2}}"), 1);
    }

    #[test]
    fn duplicate_key_in_array_object_fails() {
        assert_eq!(run_on(b"[{\"x\": 1, \"x\": 2}]"), 1);
    }

    #[test]
    fn strict_mode_rejects_comments_and_trailing_commas() {
        assert_eq!(run_on(b"{\"a\": 1} // comment\n"), 1);
        assert_eq!(run_on(b"{\"a\": 1,}"), 1);
        assert_eq!(run_on(b"{\"a\": 1} garbage"), 1);
    }

    #[test]
    fn jsonc_comments_and_trailing_commas_pass() {
        assert_eq!(
            run_jsonc(b"{\n  // line comment\n  \"a\": 1, /* block */\n  \"b\": [1, 2,],\n}"),
            0
        );
    }

    #[test]
    fn jsonc_duplicate_key_fails() {
        assert_eq!(run_jsonc(b"{ // note\n \"a\": 1,\n \"a\": 2,\n}"), 1);
    }

    #[test]
    fn jsonc_duplicate_nested_key_fails() {
        assert_eq!(run_jsonc(b"{\"a\": {\"b\": 1, \"b\": 2}}"), 1);
    }

    #[test]
    fn jsonc_does_not_relax_into_json5() {
        assert_eq!(run_jsonc(b"{a: 1}"), 1);
        assert_eq!(run_jsonc(b"{'a': 1}"), 1);
        assert_eq!(run_jsonc(b"{\"a\": 1 \"b\": 2}"), 1);
        assert_eq!(run_jsonc(b"{\"a\": 0x10}"), 1);
    }

    #[test]
    fn jsonc_empty_or_comment_only_fails() {
        assert_eq!(run_jsonc(b""), 1);
        assert_eq!(run_jsonc(b"// nothing here\n"), 1);
    }
}
