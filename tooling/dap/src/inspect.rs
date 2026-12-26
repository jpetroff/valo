//! # What is inside a value (`inspect.rs`)
//!
//! **What this file is:** the rows that appear when the user expands a value
//! in the Variables view, a hover or the Watch view. Most values list their
//! parts; a function lists what a user wants to know about it:
//!
//! ```text
//!  f = <fn f/1>
//!    signature    c =>
//!    defined at   demo.vl:7:13
//!    a            10              ← captured from the function around it
//! ```
//!
//! **Textbook chapter:** `docs/impl/13-debugger.md` (§13.5).
//!
//! ## Where to change things
//!
//! | I want to…                         | Look at              |
//! |------------------------------------|----------------------|
//! | make another kind of value expand  | `expands`, `children` |
//! | change what a function shows       | `function`, `signature` |

use std::rc::Rc;

use valo_compiler::span::{SourceMap, Span};
use valo_vm::error::Site;
use valo_vm::value::{Closure, ErrVal, Value};

/// One row under an expanded value.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub name: String,
    pub cell: Cell,
    /// What leads from the parent to this value in source code (`[0]`,
    /// `.x`), if anything does.
    pub step: Option<String>,
}

/// What a row shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    /// A value of the program, which may expand again.
    Value(Value),
    /// A remark of the debugger.
    Text(String),
}

impl Row {
    fn part(name: String, value: &Value, step: String) -> Row {
        Row {
            name,
            cell: Cell::Value(value.clone()),
            step: Some(step),
        }
    }

    fn value(name: impl Into<String>, value: Value) -> Row {
        Row {
            name: name.into(),
            cell: Cell::Value(value),
            step: None,
        }
    }

    fn text(name: impl Into<String>, text: String) -> Row {
        Row {
            name: name.into(),
            cell: Cell::Text(text),
            step: None,
        }
    }
}

/// Whether a value has rows to show.
pub fn expands(v: &Value) -> bool {
    match v {
        Value::List(xs) => !xs.is_empty(),
        Value::Dict(d) => !d.is_empty(),
        Value::Tuple(_) | Value::Obj(_) | Value::Ok(_) | Value::Err(_) | Value::Closure(_) => true,
        _ => false,
    }
}

/// The rows under a value: `[0]`, `[1]`, … of a list or tuple, `['key']`, …
/// of a dict, the fields of a record, the history of an `err`, and what a
/// function is made of.
pub fn children(v: &Value, sm: &SourceMap) -> Vec<Row> {
    let indexed = |xs: &[Value]| {
        let rows = xs.iter().enumerate();
        rows.map(|(i, x)| Row::part(format!("[{i}]"), x, format!("[{i}]")))
            .collect()
    };
    match v {
        Value::List(xs) => indexed(xs),
        Value::Tuple(xs) => indexed(xs),
        Value::Dict(d) => {
            let rows = d.iter().map(|(k, v)| {
                let at = format!("[{}]", k.value().repr());
                Row::part(at.clone(), v, at)
            });
            rows.collect()
        }
        // What a class wraps.
        Value::Obj(o) if o.ty.wraps => {
            let base = o.base().cloned();
            base.map(|v| Row::value("value", v)).into_iter().collect()
        }
        Value::Obj(o) => {
            let fields = o.ty.fields.iter().zip(o.fields.iter());
            fields
                .map(|(name, v)| Row::part(name.to_string(), v, format!(".{name}")))
                .collect()
        }
        Value::Ok(v) => vec![Row::value("value", (**v).clone())],
        Value::Err(e) => failure(e, sm),
        Value::Closure(c) => function(c, sm),
        _ => Vec::new(),
    }
}

/// An `err`: its payload, and how it got here (`context`, `?`).
fn failure(e: &ErrVal, sm: &SourceMap) -> Vec<Row> {
    let site = |s: &Site| format!("{} at {}", s.fn_name, place(sm, s.span.start));
    let mut rows = vec![Row::value("error", e.payload.clone())];
    // Outermost first, as `valo FILE` prints them.
    for msg in e.context.iter().rev() {
        rows.push(Row::text("context", msg.to_string()));
    }
    rows.push(Row::text("origin", site(&e.origin)));
    for s in &e.propagated {
        rows.push(Row::text("propagated by ?", site(s)));
    }
    rows
}

/// A function: its header, where it is, and the values it captured.
fn function(c: &Closure, sm: &SourceMap) -> Vec<Row> {
    let mut rows = Vec::new();
    if c.proto.overloads.is_empty() {
        rows.push(Row::text("signature", signature(c, sm)));
    }
    for member in &c.proto.overloads {
        rows.push(Row::text("overload", member.to_string()));
    }
    let at = place(sm, c.proto.def_span.start);
    rows.push(Row::text("defined at", at));
    for (desc, v) in c.proto.upvals.iter().zip(c.captures.iter()) {
        let name = match desc.name.strip_prefix('$') {
            None => desc.name.to_string(),
            // What a `_` partial keeps (`desugar.rs`): `$a0`, `$a1`, … are
            // its arguments, `$c` is the function if it is computed.
            Some("c") => "function".to_string(),
            Some(rest) => match rest.strip_prefix('a').and_then(|n| n.parse::<usize>().ok()) {
                Some(n) => format!("fixed argument {}", n + 1),
                None => continue,
            },
        };
        rows.push(Row::value(name, v.clone()));
    }
    rows
}

/// The header of a function: `add(a: int, b: int = …) -> int`, or the first
/// line of a lambda.
fn signature(c: &Closure, sm: &SourceMap) -> String {
    let p = &c.proto;
    let text = sm.slice(Span::new(
        p.def_span.start as usize,
        p.def_span.end as usize,
    ));
    // Of a `fn`, `def_span` is the name; of a lambda, all of it.
    let named = !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_');
    let (true, Some(sig)) = (named, p.sigs.first()) else {
        let mut lines = text.lines();
        let first = lines.next().unwrap_or("").trim_end();
        let more = if lines.next().is_some() { " …" } else { "" };
        return format!("{first}{more}");
    };
    let names = p.locals.iter().map(|l| &*l.name);
    let params: Vec<String> = names
        .zip(&sig.params)
        .enumerate()
        .map(|(i, (name, ty))| match i < usize::from(p.required) {
            true => format!("{name}: {ty}"),
            false => format!("{name}: {ty} = …"),
        })
        .collect();
    format!("{}({}) -> {}", p.name, params.join(", "), sig.ret)
}

/// `demo.vl:7:13`
fn place(sm: &SourceMap, pos: u32) -> String {
    let file = sm.file_at(pos);
    let (line, col) = file.line_col(pos);
    let name = std::path::Path::new(&file.name).file_name();
    let name = name.map_or(file.name.as_str().into(), |n| n.to_string_lossy());
    format!("{name}:{line}:{col}")
}

/// The function in a value, for a link to its definition.
pub fn as_function(v: &Value) -> Option<&Rc<Closure>> {
    match v {
        Value::Closure(c) => Some(c),
        _ => None,
    }
}
