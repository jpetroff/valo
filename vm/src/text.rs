//! # Text natives (`text.rs`)
//!
//! **What this file is:** the built-ins behind the text operators (S34):
//!
//! | operator | native                              | method                   |
//! |----------|-------------------------------------|--------------------------|
//! | `s \ p`  | [`split`]                           | `s->split(p)`            |
//! | `xs \* p`| [`join`]                            | `xs->join(p)`            |
//! | `s \? p` | [`matches`]                         | `s->matches(p)`          |
//! | `s \?? p`| [`find_all`]                        | `s->find_all(p)`         |
//! | `s \- p` | [`remove`]                          | `s->remove(p)`           |
//! | `s \/ r` | [`rewrite`]                         | `s->rewrite(r)`          |
//! | `s * n`  | [`repeat_str`], [`repeat_list`] (called by `vm::arith`) | — |
//!
//! The compiler turns an operator into a call of the native by id
//! (`desugar.rs`), so a native sees operands of any type and reports wrong
//! ones with the spelling of the operator (R0201).
//!
//! **Textbook chapter:** `docs/07-virtual-machine.md` (*Text*).
//!
//! ## Where to change things
//!
//! | I want to…                      | Look at                              |
//! |---------------------------------|--------------------------------------|
//! | accept another kind of pattern  | `Pat`, `pattern`                     |
//! | change replacement              | `replace_all`, `rewrite`             |
//! | add a text operator             | `TextOp` in `compiler/src/ast.rs`, a native here, `builtins::NATIVES` |
//!
//! ## Rust features used here (see `docs/01-rust-primer.md`)
//!
//! - an enum with a lifetime (`Pat<'a>`) that borrows the pattern (*Lifetimes*).
//! - `checked_mul` before an allocation (*Integer types and casts*).

use std::rc::Rc;

use crate::error::RuntimeError;
use crate::value::{Dict, Value};
use crate::vm::Vm;

/// A compiled regex (S24): the engine of the `regex` crate, whose searches take
/// time linear in the text. Equal if written alike.
#[derive(Debug, Clone)]
pub struct Re(regex::Regex);

impl Re {
    /// Compile `source`; the error is for the user.
    pub fn new(source: &str) -> Result<Re, String> {
        match regex::Regex::new(source) {
            Ok(r) => Ok(Re(r)),
            Err(regex::Error::CompiledTooBig(_)) => Err("regex is too large".into()),
            // The last line says what is wrong; those before it draw it.
            Err(e) => {
                let text = e.to_string();
                let last = text.lines().last().unwrap_or_default();
                Err(last.trim_start_matches("error: ").to_string())
            }
        }
    }

    /// The regex as it is written between `re'` and `'`.
    pub fn source(&self) -> &str {
        self.0.as_str()
    }
}

impl PartialEq for Re {
    fn eq(&self, other: &Re) -> bool {
        self.source() == other.source()
    }
}

/// Longest text a repetition makes, in bytes.
const MAX_TEXT: usize = 1 << 30;
/// Longest list a repetition makes.
const MAX_ITEMS: usize = 1 << 26;

type Native = Result<Value, RuntimeError>;

/// What a text operator looks for.
enum Pat<'a> {
    /// This text.
    Str(&'a str),
    /// What fits this regex.
    Re(&'a Re),
}

impl Pat<'_> {
    /// Whether it occurs anywhere in `s`.
    fn found(&self, s: &str) -> bool {
        match self {
            Pat::Str(p) => s.contains(p),
            Pat::Re(r) => r.0.is_match(s),
        }
    }

    /// The matches in `s`, as byte ranges, from left to right.
    fn ranges(&self, s: &str) -> Vec<(usize, usize)> {
        match self {
            Pat::Str(p) => s.match_indices(p).map(|(i, m)| (i, i + m.len())).collect(),
            Pat::Re(r) => r.0.find_iter(s).map(|m| (m.start(), m.end())).collect(),
        }
    }
}

/// `v` as a pattern; `None` if it is not one.
fn pattern(v: &Value) -> Option<Pat<'_>> {
    match v.unwrapped() {
        Value::Str(p) => Some(Pat::Str(p)),
        Value::Regex(r) => Some(Pat::Re(r)),
        _ => None,
    }
}

fn str_of(v: &Value) -> Option<&Rc<str>> {
    match v.unwrapped() {
        Value::Str(s) => Some(s),
        _ => None,
    }
}

fn str_list(items: impl Iterator<Item = impl Into<Rc<str>>>) -> Value {
    Value::List(Rc::new(items.map(|s| Value::Str(s.into())).collect()))
}

fn wrong(sym: &str, args: &[Value]) -> RuntimeError {
    RuntimeError::text_operands(sym, &args[0], &args[1])
}

/// R0206 if a pattern is the empty text, which is found everywhere.
fn not_empty(sym: &str, p: &Pat<'_>) -> Result<(), RuntimeError> {
    match p {
        Pat::Str("") => Err(RuntimeError::empty_pattern(sym)),
        _ => Ok(()),
    }
}

/// `s \ p`: the pieces between the matches of `p`; for an int, pieces of so
/// many characters (the last may be shorter).
pub fn split(_vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    let Some(s) = str_of(&args[0]) else {
        return Err(wrong("\\", &args));
    };
    if let Value::Int(n) = args[1].unwrapped() {
        return match usize::try_from(*n) {
            Ok(n) if n > 0 => Ok(chunks(s, n)),
            _ => Err(RuntimeError::chunk_size(*n)),
        };
    }
    let Some(p) = pattern(&args[1]) else {
        return Err(wrong("\\", &args));
    };
    not_empty("\\", &p)?;
    Ok(match p {
        Pat::Str(sep) => str_list(s.split(sep)),
        Pat::Re(r) => str_list(r.0.split(s)),
    })
}

/// Pieces of `n` characters.
fn chunks(s: &str, n: usize) -> Value {
    let mut out = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        let end = rest.char_indices().nth(n).map_or(rest.len(), |(i, _)| i);
        let (piece, tail) = rest.split_at(end);
        out.push(piece);
        rest = tail;
    }
    str_list(out.into_iter())
}

/// `xs \* p`: the strs of `xs` with `p` between them; the separators of a
/// list are used in turn.
pub fn join(_vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    let Value::List(xs) = args[0].unwrapped() else {
        return Err(wrong("\\*", &args));
    };
    let one = [args[1].unwrapped().clone()];
    let seps: &[Value] = match &one[0] {
        Value::Str(_) => &one,
        Value::List(seps) if seps.is_empty() => return Err(RuntimeError::no_separators()),
        Value::List(seps) => seps,
        _ => return Err(wrong("\\*", &args)),
    };
    let expected = "a list of str";
    let mut texts = Vec::with_capacity(seps.len());
    for (i, sep) in seps.iter().enumerate() {
        match str_of(sep) {
            Some(t) => texts.push(t),
            None => {
                let what = "separators that are strs";
                return Err(RuntimeError::native_elem("list->join", what, i, sep));
            }
        }
    }
    let mut out = String::new();
    for (i, x) in xs.iter().enumerate() {
        let Some(t) = str_of(x) else {
            return Err(RuntimeError::native_elem("list->join", expected, i, x)
                .help("convert the elements first, e.g. map(xs, str)"));
        };
        if i > 0 {
            out.push_str(texts[(i - 1) % texts.len()]);
        }
        out.push_str(t);
    }
    Ok(Value::Str(out.into()))
}

/// The strs of the list `xs`, left operand of `sym`.
fn strs<'v>(sym: &str, xs: &'v [Value]) -> Result<Vec<&'v Rc<str>>, RuntimeError> {
    let one = |(i, x)| str_of(x).ok_or_else(|| RuntimeError::text_element(sym, i, x));
    xs.iter().enumerate().map(one).collect()
}

/// `a \? p`: whether `p` is found in a str, or in a str of a list.
pub fn matches(_vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    let Some(p) = pattern(&args[1]) else {
        return Err(wrong("\\?", &args));
    };
    match args[0].unwrapped() {
        Value::Str(s) => Ok(Value::Bool(p.found(s))),
        Value::List(xs) => {
            let found = strs("\\?", xs)?.into_iter().any(|s| p.found(s));
            Ok(Value::Bool(found))
        }
        _ => Err(wrong("\\?", &args)),
    }
}

/// `a \?? p`: the matches of `p` in a str, or the strs of a list in which it
/// is found.
pub fn find_all(_vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    let Some(p) = pattern(&args[1]) else {
        return Err(wrong("\\??", &args));
    };
    match args[0].unwrapped() {
        Value::Str(s) => {
            not_empty("\\??", &p)?;
            Ok(str_list(p.ranges(s).into_iter().map(|(a, b)| &s[a..b])))
        }
        Value::List(xs) => {
            let found = strs("\\??", xs)?.into_iter().filter(|s| p.found(s));
            Ok(Value::List(Rc::new(
                found.map(|s| Value::Str(Rc::clone(s))).collect(),
            )))
        }
        _ => Err(wrong("\\??", &args)),
    }
}

/// `s \- p`: `s` without the matches of `p`.
pub fn remove(vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    let (Some(s), Some(p)) = (str_of(&args[0]), pattern(&args[1])) else {
        return Err(wrong("\\-", &args));
    };
    not_empty("\\-", &p)?;
    replace_all(vm, s, &p, &Value::Str("".into()))
}

/// `s->replace(p, r)`: every match of `p` replaced by `r`.
pub fn replace(vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    let Some(s) = str_of(&args[0]) else {
        return Err(RuntimeError::native_arg("str->replace", "a str", &args[0]));
    };
    let Some(p) = pattern(&args[1]) else {
        return Err(RuntimeError::native_arg("str->replace", PATTERN, &args[1]));
    };
    not_empty("\\/", &p)?;
    replace_all(vm, s, &p, &args[2])
}

/// What can be looked for, for messages.
const PATTERN: &str = "a str or regex";

/// `s \/ (p, r)`: every match of `p` replaced by `r`; `s \/ {p: r, …}`: every
/// match of a key replaced by its value, in one pass.
pub fn rewrite(vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    let Some(s) = str_of(&args[0]) else {
        return Err(wrong("\\/", &args));
    };
    match args[1].unwrapped() {
        Value::Tuple(rule) if rule.len() == 2 => {
            let Some(p) = pattern(&rule[0]) else {
                return Err(wrong("\\/", &args));
            };
            not_empty("\\/", &p)?;
            replace_all(vm, s, &p, &rule[1])
        }
        Value::Dict(rules) => replace_keys(vm, s, rules),
        _ => Err(wrong("\\/", &args)),
    }
}

/// `s` with every match of `p` replaced by `r`: a str, or a function that is
/// called with the match.
fn replace_all(vm: &mut Vm<'_>, s: &str, p: &Pat<'_>, r: &Value) -> Native {
    // In a str that replaces the match of a regex, `$1` is a group.
    if let (Pat::Re(re), Value::Str(to)) = (p, r.unwrapped()) {
        return replace_groups(s, re, &template(re, to)?);
    }
    let mut out = String::with_capacity(s.len());
    let mut end = 0;
    for (a, b) in p.ranges(s) {
        out.push_str(&s[end..a]);
        out.push_str(&replacement(vm, r, &s[a..b])?);
        end = b;
    }
    out.push_str(&s[end..]);
    Ok(Value::Str(out.into()))
}

/// A piece of what replaces a match.
enum Piece {
    Text(String),
    /// The group with this number (0: the whole match).
    Group(usize),
}

/// `to` in pieces: `$1` and `$name` (as many letters, digits and `_` as
/// follow), `${name}`, `$$` for a `$`. Any other `$` is itself. R0206 for a
/// group that `re` does not have.
fn template(re: &Re, to: &str) -> Result<Vec<Piece>, RuntimeError> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut rest = to;
    while let Some(i) = rest.find('$') {
        text.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let (name, used) = if let Some(braced) = after.strip_prefix('{') {
            match braced.find('}') {
                Some(end) => (&braced[..end], end + 2),
                None => ("", 0),
            }
        } else {
            let end = after.find(|c| !word(c)).unwrap_or(after.len());
            (&after[..end], end)
        };
        if used == 0 {
            text.push('$');
            rest = after.strip_prefix('$').unwrap_or(after);
            continue;
        }
        let number = name.parse().ok().filter(|n| *n < re.0.captures_len());
        let named = || re.0.capture_names().position(|n| n == Some(name));
        let Some(group) = number.or_else(named) else {
            return Err(RuntimeError::unknown_group(name, re.source()));
        };
        if !text.is_empty() {
            out.push(Piece::Text(std::mem::take(&mut text)));
        }
        out.push(Piece::Group(group));
        rest = &after[used..];
    }
    text.push_str(rest);
    if !text.is_empty() {
        out.push(Piece::Text(text));
    }
    Ok(out)
}

/// `s` with every match of `re` replaced.
fn replace_groups(s: &str, re: &Re, to: &[Piece]) -> Native {
    let mut out = String::with_capacity(s.len());
    let mut end = 0;
    if to.iter().all(|p| matches!(p, Piece::Text(_))) {
        // Finding the groups costs more than finding the match.
        for m in re.0.find_iter(s) {
            out.push_str(&s[end..m.start()]);
            for p in to {
                if let Piece::Text(t) = p {
                    out.push_str(t);
                }
            }
            end = m.end();
        }
    } else {
        for c in re.0.captures_iter(s) {
            let m = c.get_match();
            out.push_str(&s[end..m.start()]);
            for p in to {
                match p {
                    Piece::Text(t) => out.push_str(t),
                    Piece::Group(i) => out.push_str(c.get(*i).map_or("", |m| m.as_str())),
                }
            }
            end = m.end();
        }
    }
    out.push_str(&s[end..]);
    Ok(Value::Str(out.into()))
}

/// The text that replaces `found`.
fn replacement(vm: &mut Vm<'_>, r: &Value, found: &str) -> Result<Rc<str>, RuntimeError> {
    let v = match r.unwrapped() {
        Value::Str(t) => return Ok(Rc::clone(t)),
        Value::Closure(_) | Value::Native(_) => {
            vm.call_value(r.unwrapped().clone(), vec![Value::Str(found.into())])?
        }
        other => return Err(RuntimeError::replacement(other, false)),
    };
    match str_of(&v) {
        Some(t) => Ok(Rc::clone(t)),
        None => Err(RuntimeError::replacement(&v, true)),
    }
}

/// `s` with every occurrence of a key replaced by its value. Where several
/// keys fit, the longest is taken.
fn replace_keys(vm: &mut Vm<'_>, s: &str, rules: &Dict) -> Native {
    let mut keys: Vec<(&str, &Value)> = Vec::with_capacity(rules.len());
    // Which bytes a key starts with: most places of a text start none.
    let mut first = [false; 256];
    for (k, r) in rules {
        let Value::Str(k) = k.value() else {
            return Err(RuntimeError::rewrite_key(k.value()));
        };
        match k.as_bytes().first() {
            Some(&b) => first[b as usize] = true,
            None => return Err(RuntimeError::empty_pattern("\\/")),
        }
        keys.push((k, r));
    }
    keys.sort_by_key(|(k, _)| std::cmp::Reverse(k.len()));
    let mut out = String::with_capacity(s.len());
    // `s[done..at]` is text without a match that is not in `out` yet.
    let (mut done, mut at) = (0, 0);
    while at < s.len() {
        let here = match first[s.as_bytes()[at] as usize] {
            true => keys.iter().find(|(k, _)| s[at..].starts_with(k)),
            false => None,
        };
        match here {
            Some((k, r)) => {
                out.push_str(&s[done..at]);
                out.push_str(&replacement(vm, r, k)?);
                at += k.len();
                done = at;
            }
            None => at += s[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    out.push_str(&s[done..]);
    Ok(Value::Str(out.into()))
}

/// `s * n`: `n` times `s` (empty if `n <= 0`).
pub fn repeat_str(s: &str, n: i64) -> Native {
    let n = usize::try_from(n).unwrap_or(0);
    match s.len().checked_mul(n) {
        Some(len) if len <= MAX_TEXT => Ok(Value::Str(s.repeat(n).into())),
        _ => Err(RuntimeError::too_large("str", n)),
    }
}

/// `xs * n`: a list of `n` times the elements of `xs` (empty if `n <= 0`).
pub fn repeat_list(xs: &[Value], n: i64) -> Native {
    let n = usize::try_from(n).unwrap_or(0);
    match xs.len().checked_mul(n) {
        Some(0) => Ok(Value::List(Rc::new(Vec::new()))),
        Some(len) if len <= MAX_ITEMS => {
            let mut out = Vec::with_capacity(len);
            for _ in 0..n {
                out.extend_from_slice(xs);
            }
            Ok(Value::List(Rc::new(out)))
        }
        _ => Err(RuntimeError::too_large("list", n)),
    }
}

/// The text argument `i` of a method.
fn arg<'v>(native: &str, args: &'v [Value], i: usize) -> Result<&'v Rc<str>, RuntimeError> {
    str_of(&args[i]).ok_or_else(|| RuntimeError::native_arg(native, "a str", &args[i]))
}

/// `s->words()`: the pieces between whitespace.
pub fn words(_vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    Ok(str_list(arg("str->words", &args, 0)?.split_whitespace()))
}

/// `s->upper()`.
pub fn upper(_vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    Ok(Value::Str(
        arg("str->upper", &args, 0)?.to_uppercase().into(),
    ))
}

/// `s->lower()`.
pub fn lower(_vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    Ok(Value::Str(
        arg("str->lower", &args, 0)?.to_lowercase().into(),
    ))
}

/// `s->starts_with(x)`.
pub fn starts_with(_vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    let x = arg("str->starts_with", &args, 1)?;
    Ok(Value::Bool(
        arg("str->starts_with", &args, 0)?.starts_with(&**x),
    ))
}

/// `s->ends_with(x)`.
pub fn ends_with(_vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    let x = arg("str->ends_with", &args, 1)?;
    Ok(Value::Bool(
        arg("str->ends_with", &args, 0)?.ends_with(&**x),
    ))
}

/// `s->captures(r)`: the first match of `r` and its groups (`none` for one
/// that took no part), or `none`.
pub fn captures(_vm: &mut Vm<'_>, args: Vec<Value>) -> Native {
    let s = arg("str->captures", &args, 0)?;
    let Value::Regex(r) = args[1].unwrapped() else {
        return Err(RuntimeError::native_arg(
            "str->captures",
            "a regex",
            &args[1],
        ));
    };
    let Some(c) = r.0.captures(s) else {
        return Ok(Value::None);
    };
    let group =
        |m: Option<regex::Match<'_>>| m.map_or(Value::None, |m| Value::Str(m.as_str().into()));
    Ok(Value::List(Rc::new(c.iter().map(group).collect())))
}
