//! # JSON (`json.rs`)
//!
//! **What this file is:** JSON text to values and back, for the natives
//! `json::parse` and `json::encode` (`builtins.rs`) of the standard module
//! `json` (`compiler/src/std/json.vl`). The grammar of JSON is left to
//! `serde_json`; this file says which value each part becomes.
//!
//! | JSON                  | valo                                            |
//! |-----------------------|-------------------------------------------------|
//! | `null`                | `none`                                          |
//! | `true`                | `bool`                                          |
//! | `1`                   | `int`; a `float` if it is beyond the int range  |
//! | `1.0`, `1e3`          | `float`                                         |
//! | `"a"`                 | `str`                                           |
//! | `[…]`, `{…}`          | `list`; `dict` in the order of the text         |
//!
//! Values are built while the text is read (`Deserialize`), without
//! `serde_json::Value` in between: its objects do not keep their order.
//!
//! **Textbook chapter:** `docs/07-virtual-machine.md` (*Calls*).
//!
//! ## Rust features used here (see `docs/01-rust-primer.md`)
//!
//! - `impl Visitor for …` — serde calls the method that fits the JSON it found
//!   (*Traits, impl and derive*).
//! - a newtype (`struct Json(Value)`) to implement another crate's trait for
//!   our type (*Structs*).

use std::fmt;
use std::rc::Rc;

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};
use serde_json::ser::PrettyFormatter;

use crate::value::{Dict, Key, Value};
use crate::vm::Step;

/// A value being read.
struct Json(Value);

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Json, D::Error> {
        d.deserialize_any(JsonVisitor).map(Json)
    }
}

struct JsonVisitor;

impl<'de> Visitor<'de> for JsonVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::None)
    }

    fn visit_bool<E>(self, b: bool) -> Result<Value, E> {
        Ok(Value::Bool(b))
    }

    fn visit_i64<E>(self, n: i64) -> Result<Value, E> {
        Ok(Value::Int(n))
    }

    fn visit_u64<E>(self, n: u64) -> Result<Value, E> {
        Ok(i64::try_from(n).map_or(Value::Float(n as f64), Value::Int))
    }

    fn visit_f64<E>(self, x: f64) -> Result<Value, E> {
        Ok(Value::Float(x))
    }

    fn visit_str<E>(self, s: &str) -> Result<Value, E> {
        Ok(Value::Str(s.into()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(Json(v)) = seq.next_element()? {
            items.push(v);
        }
        Ok(Value::List(Rc::new(items)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut d = Dict::new();
        while let Some((k, Json(v))) = map.next_entry::<String, Json>()? {
            // A later equal key wins, as in a dict literal.
            d.insert(Key::str(&k), v);
        }
        Ok(Value::Dict(Rc::new(d)))
    }
}

/// The value of a JSON text, or what is wrong with it.
pub fn parse(text: &str) -> Result<Value, String> {
    match serde_json::from_str(text) {
        Ok(Json(v)) => Ok(v),
        Err(e) => {
            let message = e.to_string();
            let at = format!(" at line {} column {}", e.line(), e.column());
            let what = message.strip_suffix(&at).unwrap_or(&message);
            // serde_json counts bytes, and from 0 in an empty text.
            let line = text.split('\n').nth(e.line().saturating_sub(1));
            let before = line.unwrap_or("").char_indices();
            let column = before.take_while(|(i, _)| *i < e.column()).count();
            Err(format!(
                "invalid JSON at {}:{}: {what}",
                e.line(),
                column.max(1)
            ))
        }
    }
}

/// The part of `v` that has no JSON form, if any; `path` leads to it.
pub fn find_unencodable<'v>(v: &'v Value, path: &mut Vec<Step<'v>>) -> Option<&'v Value> {
    match v.unwrapped() {
        Value::None | Value::Bool(_) | Value::Int(_) | Value::Str(_) => None,
        Value::Float(x) if x.is_finite() => None,
        Value::List(xs) => {
            for (i, x) in xs.iter().enumerate() {
                path.push(Step::Index(i));
                if let Some(bad) = find_unencodable(x, path) {
                    return Some(bad);
                }
                path.pop();
            }
            None
        }
        Value::Dict(d) => {
            for (k, x) in d.iter() {
                if !matches!(k.value(), Value::Str(_)) {
                    path.push(Step::Key);
                    return Some(k.value());
                }
                path.push(Step::Entry(k));
                if let Some(bad) = find_unencodable(x, path) {
                    return Some(bad);
                }
                path.pop();
            }
            None
        }
        _ => Some(v),
    }
}

/// A value being written; `find_unencodable` found nothing in it.
struct Encoded<'v>(&'v Value);

impl Serialize for Encoded<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.0.unwrapped() {
            Value::Bool(b) => s.serialize_bool(*b),
            Value::Int(n) => s.serialize_i64(*n),
            Value::Float(x) => s.serialize_f64(*x),
            Value::Str(t) => s.serialize_str(t),
            Value::List(xs) => {
                let mut seq = s.serialize_seq(Some(xs.len()))?;
                for x in xs.iter() {
                    seq.serialize_element(&Encoded(x))?;
                }
                seq.end()
            }
            Value::Dict(d) => {
                let mut map = s.serialize_map(Some(d.len()))?;
                for (k, x) in d.iter() {
                    map.serialize_entry(&Encoded(k.value()), &Encoded(x))?;
                }
                map.end()
            }
            _ => s.serialize_unit(),
        }
    }
}

/// `v` as JSON text: on one line, or with `indent` spaces per level.
pub fn encode(v: &Value, indent: usize) -> Result<String, String> {
    let mut out = Vec::new();
    let spaces = " ".repeat(indent);
    let written = if indent == 0 {
        serde_json::to_writer(&mut out, &Encoded(v))
    } else {
        let format = PrettyFormatter::with_indent(spaces.as_bytes());
        let mut ser = serde_json::Serializer::with_formatter(&mut out, format);
        Encoded(v).serialize(&mut ser)
    };
    written.map_err(|e| e.to_string())?;
    String::from_utf8(out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn json_value() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::None),
            any::<bool>().prop_map(Value::Bool),
            any::<i64>().prop_map(Value::Int),
            any::<f64>()
                .prop_filter("finite", |x| x.is_finite())
                .prop_map(Value::Float),
            any::<String>().prop_map(|s| Value::Str(s.into())),
        ];
        leaf.prop_recursive(4, 32, 4, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..4).prop_map(|xs| Value::List(Rc::new(xs))),
                prop::collection::vec((any::<String>(), inner), 0..4).prop_map(|es| {
                    let entries = es.into_iter().map(|(k, v)| (Key::str(&k), v));
                    Value::Dict(Rc::new(entries.collect()))
                }),
            ]
        })
    }

    proptest! {
        /// What is written reads back as the same value, bit for bit.
        #[test]
        fn round_trip(v in json_value(), indent in 0usize..5) {
            let mut path = Vec::new();
            prop_assert!(find_unencodable(&v, &mut path).is_none());
            let text = encode(&v, indent).unwrap();
            prop_assert_eq!(parse(&text).unwrap(), v);
        }
    }

    #[test]
    fn errors_have_a_place() {
        let err = |t| parse(t).unwrap_err();
        assert_eq!(err("[1,\n x]"), "invalid JSON at 2:2: expected value");
        assert!(err("").starts_with("invalid JSON at 1:1: EOF"));
        assert_eq!(err("[\"ä\" x]"), "invalid JSON at 1:6: expected `,` or `]`");
        assert!(err(&"[".repeat(200)).contains("recursion limit"));
    }
}
