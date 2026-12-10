//! # From annotations to checkable types (`types.rs`)
//!
//! **What this file is:** turns a type annotation (`ast::TypeExpr`) into the
//! VM's `chunk::Type`, and does the checks on types that need no running
//! program: literals against annotations (E0401), types that contain
//! themselves (E0701).
//!
//! ```text
//! def maybe as int | none          Program::types[0] = Alias(Union[Int, None])
//! def disk as                      Program::types[1] = Record(disk: host, size)
//!     host: str
//!     size: maybe
//! list<disk>                       List(Named(1, "disk"))
//! ```
//!
//! A type made by `def` is always `Type::Named`, an index into the table: a
//! tree could not hold a type that refers to itself. Which `def` a name means
//! depends on the file and its imports, so the resolver records it, by the
//! position of the name (`Resolved::type_names`).
//!
//! What an expression is known to be (C2) is worked out by the resolver, with
//! the helpers here: forward, from annotations, literals, constructors and
//! declared results. "Unknown" is always an answer.
//!
//! **Used by:** `resolve.rs`, `codegen.rs`, `pattern.rs`.
//!
//! **Textbook chapter:** `docs/impl/06-code-generation.md` (*Type annotations*).

use std::collections::HashMap;
use std::rc::Rc;

use valo_vm::chunk::{Type, TypeBody, TypeDesc, TypeId};
use valo_vm::error::mismatch_text;
use valo_vm::signature::TypeEnv;
use valo_vm::text::Re;
use valo_vm::value::{Dict, Key, Value};
use valo_vm::vm::{Step, find_mismatch};

use crate::ast::{BinOp, Expr, ExprKind, TypeExpr, TypeKind, UnaryOp};
use crate::diagnostic::Diagnostic;
use crate::overload::Kinds;
use crate::span::Span;

/// The types of a program.
#[derive(Debug, Clone, Copy)]
pub struct Types<'r> {
    /// Indexed by `TypeId`.
    pub table: &'r [TypeDesc],
    /// Which of them a name in an annotation means, by its span.
    names: Option<&'r HashMap<Span, TypeId>>,
}

impl<'r> Types<'r> {
    /// For the headers of built-ins: their spans are not positions of the
    /// program, and they name only built-in types.
    pub const BUILTIN: Types<'static> = Types {
        table: &[],
        names: None,
    };

    /// With the names that the resolver has found.
    pub fn new(table: &'r [TypeDesc], names: &'r HashMap<Span, TypeId>) -> Types<'r> {
        Types {
            table,
            names: Some(names),
        }
    }

    /// The type `id`, as written in an annotation.
    pub fn named(self, id: TypeId) -> Type {
        Type::Named(id, self.table[id.0 as usize].name.clone())
    }

    /// `id<args>` (S36). The arguments of a record or class are not checked
    /// when the program runs (S20): it is `id`. Those of an alias are put in
    /// for its type variables.
    pub fn instance(self, id: TypeId, args: Vec<Type>) -> Type {
        let desc = &self.table[id.0 as usize];
        match &desc.body {
            TypeBody::Alias(t) if desc.params.len() == args.len() => {
                substitute(t, &desc.params, &args)
            }
            _ => self.named(id),
        }
    }

    /// The checkable form of an annotation (M10). The resolver has already
    /// rejected unknown names (E0402) and wrong type-argument counts (E0403),
    /// so a name that is neither built in nor in the table is a type variable.
    /// `T | none | none` flattens to `T | none`; the error type of `T ! E` is
    /// not checked (MVP).
    pub fn lower(self, t: &TypeExpr) -> Type {
        let lower = |t: &TypeExpr| self.lower(t);
        if let Some(id) = self.names.and_then(|n| n.get(&t.span)) {
            match &t.kind {
                TypeKind::Name(_) | TypeKind::Path(_) => return self.named(*id),
                TypeKind::Generic(_, args) | TypeKind::PathGeneric(_, args) => {
                    return self.instance(*id, args.iter().map(lower).collect());
                }
                _ => {}
            }
        }
        match &t.kind {
            TypeKind::Unit => Type::Unit,
            TypeKind::Name(n) => match n.as_str() {
                "int" => Type::Int,
                "float" => Type::Float,
                "bool" => Type::Bool,
                "str" => Type::Str,
                "regex" => Type::Regex,
                "none" => Type::None,
                "any" => Type::Any,
                // The error type of `T ! err` is not checked in the MVP; a
                // `Var` checks nothing and keeps the name for messages.
                "err" => Type::Var("err".into()),
                // Only in the headers of built-ins; E0403 elsewhere.
                "tuple" => Type::Tuple(Vec::new()),
                var => Type::Var(var.into()),
            },
            TypeKind::Generic(n, args) if n == "list" && args.len() == 1 => {
                Type::List(Box::new(lower(&args[0])))
            }
            TypeKind::Generic(n, args) if n == "dict" && args.len() == 2 => {
                Type::Dict(Box::new(lower(&args[0])), Box::new(lower(&args[1])))
            }
            TypeKind::Generic(n, ts) if n == "tuple" => Type::Tuple(ts.iter().map(lower).collect()),
            TypeKind::Tuple(ts) => Type::Tuple(ts.iter().map(lower).collect()),
            // (After an error.)
            TypeKind::Path(_) | TypeKind::Generic(..) | TypeKind::PathGeneric(..) => Type::Any,
            TypeKind::Union(a, b) => {
                let mut members: Vec<Type> = Vec::new();
                for side in [lower(a), lower(b)] {
                    let parts = match side {
                        Type::Union(ts) => ts,
                        t => vec![t],
                    };
                    for t in parts {
                        if !members.contains(&t) {
                            members.push(t);
                        }
                    }
                }
                // (`T | none` stays: as a parameter of a function type it is
                // not `any`, S32.)
                if members.contains(&Type::Any) {
                    Type::Any
                } else {
                    Type::Union(members)
                }
            }
            TypeKind::Result(a, b) => Type::Result(Box::new(lower(a)), Box::new(lower(b))),
            TypeKind::Fn(params, ret) => {
                Type::Fn(params.iter().map(lower).collect(), Box::new(lower(ret)))
            }
        }
    }
}

/// The built-in type whose methods (C3) the values of `t` have.
pub fn builtin_name(t: &Type) -> Option<&'static str> {
    Some(match t {
        Type::Str => "str",
        Type::Regex => "regex",
        Type::List(_) => "list",
        Type::Tuple(_) => "tuple",
        Type::Dict(..) => "dict",
        Type::Int => "int",
        Type::Float => "float",
        Type::Bool => "bool",
        _ => return None,
    })
}

/// What is known about a member (`.field`, `->method`) of a type.
#[derive(Debug, Clone, PartialEq)]
pub enum Member<T> {
    /// It exists. The number says how many classes wrap the value that has it.
    Found(T, usize),
    /// Values of this type never have it.
    Missing,
    /// It depends on the value.
    Unknown,
}

/// An alias replaced by what it stands for, as often as needed.
pub fn head<'t>(t: &'t Type, table: &'t [TypeDesc]) -> &'t Type {
    let mut at = t;
    while let Some(next) = at.alias(table) {
        at = next;
    }
    at
}

/// Look for a member through `t` and, if `t` is a class, what it wraps.
/// `find`: the member of a type of its own, if it has it; `other`: of any
/// other type.
pub fn member<T>(
    t: &Type,
    table: &[TypeDesc],
    find: impl Fn(TypeId) -> Option<T>,
    other: impl Fn(&Type) -> Member<T>,
) -> Member<T> {
    let mut at = head(t, table);
    let mut depth = 0;
    loop {
        match at {
            Type::Any | Type::Var(_) | Type::Union(_) => return Member::Unknown,
            Type::Named(id, _) => {
                if let Some(found) = find(*id) {
                    return Member::Found(found, depth);
                }
                match table.get(id.0 as usize).map(|d| &d.body) {
                    Some(TypeBody::Class { base, .. }) => at = head(base, table),
                    _ => return Member::Missing,
                }
                depth += 1;
            }
            t => {
                return match other(t) {
                    Member::Found(x, _) => Member::Found(x, depth),
                    m => m,
                };
            }
        }
    }
}

/// `t` with every class replaced by what it wraps: what a built-in sees.
pub fn unwrapped(t: &Type, table: &[TypeDesc]) -> Type {
    match head(t, table) {
        Type::Named(id, _) => match &table[id.0 as usize].body {
            TypeBody::Class { base, .. } => unwrapped(base, table),
            _ => t.clone(),
        },
        Type::Union(ts) => Type::Union(ts.iter().map(|t| unwrapped(t, table)).collect()),
        other => other.clone(),
    }
}

/// The type of `a op b`, if it is clear.
pub fn binary_type(op: BinOp, a: &Type, b: &Type) -> Option<Type> {
    Some(match (a, b) {
        (Type::Int, Type::Int) if op == BinOp::Div => Type::Float,
        (Type::Int, Type::Int) => Type::Int,
        (Type::Float, Type::Float) => Type::Float,
        (Type::Str, Type::Str) if op == BinOp::Add => Type::Str,
        (Type::Str, Type::Int) if op == BinOp::Mul => Type::Str,
        (Type::List(_), Type::Int) if op == BinOp::Mul => a.clone(),
        (Type::List(x), Type::List(y)) if op == BinOp::Add => match x == y {
            true => a.clone(),
            false => Type::List(Box::new(Type::Any)),
        },
        _ => return None,
    })
}

/// The type of `base[index]`, if it is clear.
pub fn index_type(base: &Type, index: &Expr, table: &[TypeDesc]) -> Option<Type> {
    match unwrapped(base, table) {
        Type::Str => Some(Type::Str),
        Type::List(t) | Type::Dict(_, t) => Some(*t),
        Type::Tuple(ts) => match index.kind {
            ExprKind::Int(i) => ts.get(usize::try_from(i).ok()?).cloned(),
            _ => None,
        },
        _ => None,
    }
}

/// How alias or class `id` refers to itself without a list, dict, tuple, record, … in
/// between (E0701): the aliases on the way, `id` last.
pub fn unguarded_cycle(id: TypeId, table: &[TypeDesc]) -> Option<Vec<TypeId>> {
    /// The named types that `t` is, as a whole or as a member of a union.
    fn heads(t: &Type, out: &mut Vec<TypeId>) {
        match t {
            Type::Named(id, _) => out.push(*id),
            Type::Union(ts) => ts.iter().for_each(|t| heads(t, out)),
            _ => {}
        }
    }
    fn search(
        at: TypeId,
        goal: TypeId,
        table: &[TypeDesc],
        seen: &mut Vec<TypeId>,
    ) -> Option<Vec<TypeId>> {
        let t = match &table[at.0 as usize].body {
            TypeBody::Alias(t) | TypeBody::Class { base: t, .. } => t,
            TypeBody::Record(_) => return None,
        };
        let mut next = Vec::new();
        heads(t, &mut next);
        for n in next {
            if n == goal {
                return Some(vec![n]);
            }
            if seen.contains(&n) {
                continue;
            }
            seen.push(n);
            if let Some(mut path) = search(n, goal, table, seen) {
                path.insert(0, n);
                return Some(path);
            }
        }
        None
    }
    search(id, id, table, &mut Vec::new())
}

/// The value of a literal initialiser (`3`, `-2.5`, `'a'`, `none`, `()`,
/// `true`): a literal pattern, or a part of a constant (`constant_value`).
pub fn literal_value(e: &Expr) -> Option<Value> {
    Some(match &e.kind {
        ExprKind::Int(n) => Value::Int(*n),
        ExprKind::Float(x) => Value::Float(*x),
        ExprKind::Bool(b) => Value::Bool(*b),
        ExprKind::Str(s) => Value::Str(s.as_str().into()),
        ExprKind::Regex(r) => Value::Regex(Rc::new(Re::new(r).ok()?)),
        ExprKind::None => Value::None,
        ExprKind::Unit => Value::Unit,
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } => match &operand.kind {
            ExprKind::Int(n) => Value::Int(n.checked_neg()?),
            ExprKind::Float(x) => Value::Float(-x),
            _ => return None,
        },
        _ => return None,
    })
}

/// The value of a constant initialiser, for E0401: a literal
/// (`literal_value`), or a list, tuple or dict literal whose parts all are
/// constants (`{'a': [1, 2]}`). Built as `NEWLIST`, `NEWTUPLE` and `NEWDICT`
/// build it: a dict keeps the order of its keys, and a later equal key
/// replaces the value (C0). Only for checking: the code still builds the
/// container when it runs.
pub fn constant_value(e: &Expr) -> Option<Value> {
    let all = |items: &[Expr]| items.iter().map(constant_value).collect::<Option<Vec<_>>>();
    Some(match &e.kind {
        ExprKind::List(items) => Value::List(Rc::new(all(items)?)),
        ExprKind::Tuple(items) => Value::Tuple(all(items)?.into()),
        ExprKind::Dict(entries) => {
            let mut d = Dict::with_capacity(entries.len());
            for (k, v) in entries {
                // Not a key: R0206 when it runs.
                d.insert(Key::new(constant_value(k)?).ok()?, constant_value(v)?);
            }
            Value::Dict(Rc::new(d))
        }
        _ => literal_value(e)?,
    })
}

/// E0401 if the constant `v` (`constant_value(e)`) does not match an
/// annotation. `what`: the subject of the check, as in R0204 messages.
pub fn literal_mismatch(
    v: &Value,
    e: &Expr,
    ann: &TypeExpr,
    what: &str,
    types: Types<'_>,
) -> Option<Diagnostic> {
    type_mismatch(v, e, &types.lower(ann), what, types.table)
}

/// The same for a type.
pub fn type_mismatch(
    v: &Value,
    e: &Expr,
    ty: &Type,
    what: &str,
    table: &[TypeDesc],
) -> Option<Diagnostic> {
    let mut path = Vec::new();
    let bad = find_mismatch(v, ty, TypeEnv::of(table), &mut path)?;
    let d = Diagnostic::new(
        "E0401",
        mismatch_text(what, ty, bad, &path),
        part_span(e, &path, bad),
    )
    .label(format!("this is {}", bad.type_name()));
    Some(match (ty, v) {
        (Type::Float, Value::Int(n)) => d.help(format!("write it as a float: {n}.0")),
        _ => d,
    })
}

/// What the type variables `vars` of a declared result `ret` stand for, if
/// that value must be a `want` (S20): `dict<K, V>` as a `dict<str, bool>` is
/// `K = str, V = bool`. A union is followed only when one member fits. A
/// variable that `want` does not reach, or that would be two types, is `None`.
pub fn bind_vars(
    ret: &Type,
    want: &Type,
    vars: &[Rc<str>],
    table: &[TypeDesc],
) -> Vec<Option<Type>> {
    let mut out = vec![None; vars.len()];
    let mut twice = vec![false; vars.len()];
    bind(ret, want, vars, table, &mut out, &mut twice);
    for (t, twice) in out.iter_mut().zip(twice) {
        if twice {
            *t = None;
        }
    }
    out
}

fn bind(
    ret: &Type,
    want: &Type,
    vars: &[Rc<str>],
    table: &[TypeDesc],
    out: &mut [Option<Type>],
    twice: &mut [bool],
) {
    let want = head(want, table);
    let mut each = |r: &Type, w: &Type| bind(r, w, vars, table, out, twice);
    match head(ret, table) {
        Type::Var(v) => {
            let Some(i) = vars.iter().position(|x| x == v) else {
                return;
            };
            match &out[i] {
                Some(t) => twice[i] |= t != want,
                None => out[i] = Some(want.clone()),
            }
        }
        // `T | none`: the one member with type variables is at most a `want`.
        Type::Union(rs) => {
            let mut open = rs.iter().filter(|r| mentions_vars(r, vars));
            if let (Some(r), None) = (open.next(), open.next()) {
                each(r, want);
            }
        }
        ret => {
            let want = match want {
                Type::Union(ws) => {
                    let kinds = Kinds::of(ret, table);
                    let mut fit = ws.iter().filter(|w| !Kinds::of(w, table).disjoint(&kinds));
                    match (fit.next(), fit.next()) {
                        (Some(w), None) => head(w, table),
                        _ => return,
                    }
                }
                w => w,
            };
            match (ret, want) {
                (Type::List(r), Type::List(w)) | (Type::Result(r, _), Type::Result(w, _)) => {
                    each(r, w);
                }
                (Type::Dict(rk, rv), Type::Dict(wk, wv)) => {
                    each(rk, wk);
                    each(rv, wv);
                }
                (Type::Tuple(rs), Type::Tuple(ws)) if rs.len() == ws.len() => {
                    rs.iter().zip(ws).for_each(|(r, w)| each(r, w));
                }
                // (Not through a function type: its parameters go the other
                // way round.)
                _ => {}
            }
        }
    }
}

/// Whether one of the type variables `vars` is part of `t`.
pub fn mentions_vars(t: &Type, vars: &[Rc<str>]) -> bool {
    let any = |ts: &[Type]| ts.iter().any(|t| mentions_vars(t, vars));
    match t {
        Type::Var(v) => vars.contains(v),
        Type::List(t) => mentions_vars(t, vars),
        Type::Dict(a, b) | Type::Result(a, b) => mentions_vars(a, vars) || mentions_vars(b, vars),
        Type::Tuple(ts) | Type::Union(ts) => any(ts),
        Type::Fn(ps, r) => any(ps) || mentions_vars(r, vars),
        _ => false,
    }
}

/// Where in the constant `e` the part that `path` leads to is written: `bad`,
/// as `find_mismatch` gives them.
fn part_span(e: &Expr, path: &[Step<'_>], bad: &Value) -> Span {
    let key = |x: &Expr| constant_value(x).and_then(|k| Key::new(k).ok());
    let mut e = e;
    for step in path {
        let part = match (step, &e.kind) {
            (Step::Index(i), ExprKind::List(items) | ExprKind::Tuple(items)) => items.get(*i),
            // The value that stayed: that of the last equal key.
            (Step::Entry(k), ExprKind::Dict(entries)) => entries
                .iter()
                .rev()
                .find(|(x, _)| key(x).as_ref() == Some(*k))
                .map(|(_, v)| v),
            (Step::Key, ExprKind::Dict(entries)) => entries
                .iter()
                .find(|(x, _)| key(x).is_some_and(|k| k.value() == bad))
                .map(|(k, _)| k),
            _ => None,
        };
        match part {
            Some(part) => e = part,
            None => break,
        }
    }
    e.span
}

/// `t` with the type variables `vars` replaced by `args` (S36).
pub fn substitute(t: &Type, vars: &[Rc<str>], args: &[Type]) -> Type {
    let sub = |t: &Type| substitute(t, vars, args);
    match t {
        Type::Var(v) => match vars.iter().position(|x| x == v) {
            Some(i) => args[i].clone(),
            None => t.clone(),
        },
        Type::List(x) => Type::List(Box::new(sub(x))),
        Type::Dict(k, v) => Type::Dict(Box::new(sub(k)), Box::new(sub(v))),
        Type::Tuple(ts) => Type::Tuple(ts.iter().map(sub).collect()),
        Type::Union(ts) => {
            let mut members: Vec<Type> = Vec::new();
            for t in ts.iter().map(sub) {
                let parts = match t {
                    Type::Union(ts) => ts,
                    t => vec![t],
                };
                for t in parts {
                    if !members.contains(&t) {
                        members.push(t);
                    }
                }
            }
            match members.contains(&Type::Any) {
                true => Type::Any,
                false => Type::Union(members),
            }
        }
        Type::Result(a, b) => Type::Result(Box::new(sub(a)), Box::new(sub(b))),
        Type::Fn(ps, r) => Type::Fn(ps.iter().map(sub).collect(), Box::new(sub(r))),
        other => other.clone(),
    }
}
