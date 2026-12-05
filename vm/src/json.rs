//! # JSON (`json.rs`)
//!
//! **What this file is:** JSON text to values and back, for the natives
//! `json::parse`, `json::encode`, `json::minify`, `json::indent`,
//! `json::escape` and `json::unescape` (`builtins.rs`) of the standard module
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
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (*Calls*).
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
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

/// How `encode` writes a value.
#[derive(Clone, Copy, Debug, Default)]
pub struct Style {
    /// Spaces per level; 0 writes one line.
    pub indent: usize,
    /// Object keys in sorted order instead of insertion order.
    pub sort_keys: bool,
    /// Every non-ASCII character as `\uXXXX`.
    pub ascii: bool,
}

/// A value being written; `find_unencodable` found nothing in it. The flag
/// sorts the keys of objects.
struct Encoded<'v>(&'v Value, bool);

impl Serialize for Encoded<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let sort = self.1;
        match self.0.unwrapped() {
            Value::Bool(b) => s.serialize_bool(*b),
            Value::Int(n) => s.serialize_i64(*n),
            Value::Float(x) => s.serialize_f64(*x),
            Value::Str(t) => s.serialize_str(t),
            Value::List(xs) => {
                let mut seq = s.serialize_seq(Some(xs.len()))?;
                for x in xs.iter() {
                    seq.serialize_element(&Encoded(x, sort))?;
                }
                seq.end()
            }
            Value::Dict(d) => {
                let mut entries: Vec<_> = d.iter().collect();
                if sort {
                    // `find_unencodable` saw that every key is a str.
                    entries.sort_by(|(a, _), (b, _)| match (a.value(), b.value()) {
                        (Value::Str(a), Value::Str(b)) => a.cmp(b),
                        _ => std::cmp::Ordering::Equal,
                    });
                }
                let mut map = s.serialize_map(Some(entries.len()))?;
                for (k, x) in entries {
                    map.serialize_entry(&Encoded(k.value(), sort), &Encoded(x, sort))?;
                }
                map.end()
            }
            _ => s.serialize_unit(),
        }
    }
}

/// `v` as JSON text, written in `style`.
pub fn encode(v: &Value, style: Style) -> Result<String, String> {
    let mut out = Vec::new();
    let spaces = " ".repeat(style.indent);
    let value = Encoded(v, style.sort_keys);
    let written = if style.indent == 0 {
        serde_json::to_writer(&mut out, &value)
    } else {
        let format = PrettyFormatter::with_indent(spaces.as_bytes());
        let mut ser = serde_json::Serializer::with_formatter(&mut out, format);
        value.serialize(&mut ser)
    };
    written.map_err(|e| e.to_string())?;
    let text = String::from_utf8(out).map_err(|e| e.to_string())?;
    Ok(if style.ascii { ascii_only(&text) } else { text })
}

/// JSON text with every non-ASCII character escaped. Outside strings JSON
/// text is ASCII, so only string bodies change.
fn ascii_only(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut units = [0u16; 2];
            for u in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{u:04x}"));
            }
        }
    }
    out
}

/// The JSON `text` written again with `width` spaces per level, or on one
/// line without spaces when `width` is 0. Only space between tokens
/// changes: key order, repeated keys and the spelling of numbers and
/// strings stay as written. An err message for text that is no JSON.
pub fn reformat(text: &str, width: usize) -> Result<String, String> {
    parse(text)?;
    let mut out = String::with_capacity(text.len());
    let mut level = 0usize;
    let newline = |out: &mut String, level: usize| {
        if width > 0 {
            out.push('\n');
            out.extend(std::iter::repeat_n(' ', level * width));
        }
    };
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                out.push(c);
                while let Some(c) = chars.next() {
                    out.push(c);
                    match c {
                        '\\' => out.extend(chars.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            ' ' | '\t' | '\n' | '\r' => {}
            '{' | '[' => {
                while chars
                    .next_if(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
                    .is_some()
                {}
                let close = if c == '{' { '}' } else { ']' };
                out.push(c);
                if chars.next_if_eq(&close).is_some() {
                    out.push(close);
                } else {
                    level += 1;
                    newline(&mut out, level);
                }
            }
            '}' | ']' => {
                level = level.saturating_sub(1);
                newline(&mut out, level);
                out.push(c);
            }
            ',' => {
                out.push(c);
                newline(&mut out, level);
            }
            ':' => {
                out.push(c);
                if width > 0 {
                    out.push(' ');
                }
            }
            _ => out.push(c),
        }
    }
    Ok(out)
}

/// The body of a JSON string for `s`, without the quotes: `"`, `\\` and
/// control characters escaped.
pub fn escape(s: &str) -> String {
    let quoted = serde_json::to_string(s).unwrap_or_default();
    quoted[1..quoted.len() - 1].to_string()
}

/// The text of the JSON string body `s` (its escapes undone), or what is
/// wrong with it.
pub fn unescape(s: &str) -> Result<String, String> {
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '"' => return Err("invalid JSON string: unescaped quote".into()),
            _ => {}
        }
    }
    serde_json::from_str::<String>(&format!("\"{s}\"")).map_err(|e| {
        let message = e.to_string();
        let what = message.split(" at line ").next().unwrap_or(&message);
        format!("invalid JSON string: {what}")
    })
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
            let style = Style { indent, ..Style::default() };
            let text = encode(&v, style).unwrap();
            prop_assert_eq!(parse(&text).unwrap(), v);
        }

        /// Reformatted text has the same value, and minifies to one text.
        #[test]
        fn reformat_keeps_the_value(v in json_value(), indent in 0usize..5, width in 0usize..5) {
            let style = Style { indent, ..Style::default() };
            let text = encode(&v, style).unwrap();
            let again = reformat(&text, width).unwrap();
            prop_assert_eq!(parse(&again).unwrap(), v.clone());
            let flat = encode(&v, Style::default()).unwrap();
            prop_assert_eq!(reformat(&again, 0).unwrap(), flat);
        }

        /// `unescape` undoes `escape`, and `ascii` text reads back the same.
        #[test]
        fn escape_round_trip(s in any::<String>()) {
            prop_assert_eq!(unescape(&escape(&s)).unwrap(), s.clone());
            let v = Value::Str(s.as_str().into());
            let style = Style { ascii: true, ..Style::default() };
            let text = encode(&v, style).unwrap();
            prop_assert!(text.is_ascii());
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
