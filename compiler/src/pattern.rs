//! # Which pattern covers which (`pattern.rs`)
//!
//! **What this file is:** finds arms of a `match` (S7, S29, O2) that can never
//! run, because an earlier arm without a guard already takes every value they
//! match (E0604). Arms are compared one to one: that `true` and `false`
//! together cover a bool is not seen (exhaustiveness comes later, M12).
//!
//! **Used by:** `resolve.rs` (E0604), `codegen.rs` (`is_irrefutable`).
//!
//! **Textbook chapter:** `docs/impl/06-code-generation.md` (*Match*).

use valo_vm::chunk::{Type, TypeDesc};
use valo_vm::signature::TypeEnv;
use valo_vm::text::HoleType;
use valo_vm::value::Value;
use valo_vm::vm::{find_mismatch, values_equal};

use crate::ast::{Arm, Pattern, PatternKind, TextPat, TextSource};
use crate::types::{Types, literal_value};

/// Whether a pattern matches every value.
pub fn is_irrefutable(p: &Pattern, types: Types<'_>) -> bool {
    match &p.kind {
        PatternKind::Wild | PatternKind::Bind(_) => true,
        PatternKind::Type { ty, .. } => types.lower(ty).accepts_all(),
        PatternKind::Literal(_)
        | PatternKind::Ok(_)
        | PatternKind::Err(_)
        | PatternKind::Text(_) => false,
    }
}

/// Whether an arm is always taken when it is reached.
pub fn always_taken(arm: &Arm, types: Types<'_>) -> bool {
    arm.guard.is_none() && arm.patterns.iter().all(|p| is_irrefutable(p, types))
}

/// The earlier arm that makes `arms[i]` unreachable.
pub fn covered_by<'a>(arms: &'a [Arm], i: usize, types: Types<'_>) -> Option<&'a Arm> {
    let arm = &arms[i];
    arms[..i].iter().find(|a| {
        a.guard.is_none()
            && a.patterns.len() == arm.patterns.len()
            && a.patterns
                .iter()
                .zip(&arm.patterns)
                .all(|(p, q)| covers(p, q, types))
    })
}

/// Whether `p` matches every value that `q` matches.
fn covers(p: &Pattern, q: &Pattern, types: Types<'_>) -> bool {
    use PatternKind as K;
    if is_irrefutable(p, types) {
        return true;
    }
    match (&p.kind, &q.kind) {
        (K::Ok(a), K::Ok(b)) | (K::Err(a), K::Err(b)) => covers(a, b, types),
        (K::Literal(a), K::Literal(b)) => match (literal_value(a), literal_value(b)) {
            (Some(a), Some(b)) => {
                a.type_name() == b.type_name() && values_equal(&a, &b) == Ok(true)
            }
            _ => false,
        },
        (K::Text(a), K::Text(b)) if same_text(a, b) => true,
        (K::Text(a), _) if any_str(a) => pattern_fits(&Type::Str, q, types),
        (K::Text(a), K::Literal(b)) => match literal_value(b) {
            Some(Value::Str(s)) => a
                .compile()
                .is_some_and(|p| matches!(p.values(&s), Ok(Some(_)))),
            _ => false,
        },
        (K::Type { ty, .. }, _) => pattern_fits(&types.lower(ty), q, types),
        // `none` and `()` are the only values of their types.
        (K::Literal(a), K::Type { ty, .. }) => matches!(
            (literal_value(a), types.lower(ty)),
            (Some(Value::None), Type::None) | (Some(Value::Unit), Type::Unit)
        ),
        _ => false,
    }
}

/// Whether two text patterns match the same texts (false if unsure).
fn same_text(a: &TextPat, b: &TextPat) -> bool {
    let types = |t: &TextPat| t.holes.iter().map(|h| h.ty).collect::<Vec<_>>();
    a.source == b.source && types(a) == types(b)
}

/// `'{x}'`: whether a text pattern matches every str.
fn any_str(t: &TextPat) -> bool {
    matches!(&t.source, TextSource::Texts(texts) if texts.iter().all(String::is_empty))
        && t.holes.iter().all(|h| h.ty == HoleType::Str)
}

/// Whether every value that `q` matches is of type `t`.
fn pattern_fits(t: &Type, q: &Pattern, types: Types<'_>) -> bool {
    if t.accepts_all() {
        return true;
    }
    if let Some(t) = t.alias(types.table) {
        return pattern_fits(t, q, types);
    }
    match &q.kind {
        PatternKind::Wild | PatternKind::Bind(_) => false,
        PatternKind::Literal(e) => literal_value(e).is_some_and(|v| {
            find_mismatch(&v, t, TypeEnv::of(types.table), &mut Vec::new()).is_none()
        }),
        PatternKind::Type { ty, .. } => type_fits(t, &types.lower(ty), types.table, MAX_STEPS),
        PatternKind::Text(_) => type_fits(t, &Type::Str, types.table, MAX_STEPS),
        PatternKind::Ok(inner) => members(t).any(|m| match m {
            Type::Result(ok, _) => pattern_fits(ok, inner, types),
            Type::Named(..) => m.alias(types.table).is_some() && pattern_fits(m, q, types),
            _ => false,
        }),
        // The type of an err is not checked.
        PatternKind::Err(_) => members(t).any(|m| match m {
            Type::Named(..) => m.alias(types.table).is_some() && pattern_fits(m, q, types),
            m => matches!(m, Type::Result(..)),
        }),
    }
}

/// The members of a union; a type of its own is its only member.
fn members(t: &Type) -> impl Iterator<Item = &Type> {
    match t {
        Type::Union(ts) => ts.iter(),
        other => std::slice::from_ref(other).iter(),
    }
}

/// How deep `type_fits` looks: two types that contain themselves can be
/// compared without end.
const MAX_STEPS: u32 = 16;

/// Whether every value of type `u` is also of type `t` (false if unsure).
fn type_fits(t: &Type, u: &Type, table: &[TypeDesc], steps: u32) -> bool {
    if t.accepts_all() || t == u {
        return true;
    }
    let Some(steps) = steps.checked_sub(1) else {
        return false;
    };
    let fits = |t: &Type, u: &Type| type_fits(t, u, table, steps);
    if let Some(u) = u.alias(table) {
        return fits(t, u);
    }
    if let Some(t) = t.alias(table) {
        return fits(t, u);
    }
    match (t, u) {
        (_, Type::Union(us)) => us.iter().all(|u| fits(t, u)),
        (Type::Union(ts), _) => ts.iter().any(|t| fits(t, u)),
        (Type::List(a), Type::List(b)) => fits(a, b),
        (Type::Result(a, _), Type::Result(b, _)) => fits(a, b),
        (Type::Dict(a, b), Type::Dict(c, d)) => fits(a, c) && fits(b, d),
        (Type::Tuple(a), Type::Tuple(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(t, u)| fits(t, u))
        }
        // Every function that `u` accepts (S32): one that takes any value, or
        // the same values. (A type variable in a pattern accepts every one.)
        (Type::Fn(a, ra), Type::Fn(b, rb)) => {
            let param =
                |(a, b): (&Type, &Type)| matches!(a, Type::Var(_)) || *b == Type::Any || a == b;
            a.len() == b.len() && a.iter().zip(b).all(param) && fits(ra, rb)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{ExprKind, Item, Match};
    use crate::span::SourceMap;

    /// The `match` in `match x:` with these arms.
    fn parse(arms: &[&str]) -> Match {
        let lines: Vec<String> = arms.iter().map(|a| format!("    {a} ~> 0\n")).collect();
        let src = format!("match x:\n{}", lines.concat());
        let program = crate::parse_source(&SourceMap::new("t.vl", src)).expect("parses");
        match program.items.into_iter().next() {
            Some(Item::Expr(e)) => match e.kind {
                ExprKind::Match(m) => *m,
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    fn covered(first: &str, second: &str) -> bool {
        covered_by(&parse(&[first, second]).arms, 1, Types::BUILTIN).is_some()
    }

    #[test]
    fn coverage() {
        for (p, q) in [
            ("_", "1"),
            ("n", "ok(1)"),
            ("n: any", "_"),
            ("-1", "-1"),
            ("'a'", "'a'"),
            ("n: int", "3"),
            ("n: int | str", "'s'"),
            ("n: int | str | none", "m: none | int"),
            ("n: list<any>", "m: list<int>"),
            ("none", "_: none"),
            ("_: none", "none"),
            ("()", "_: ()"),
            ("ok(n)", "ok(ok(1))"),
            ("ok(n: int)", "ok(5)"),
            ("r: int ! err", "ok(5)"),
            ("r: int ! err", "err('x')"),
            ("r: any ! err", "ok(n)"),
            ("r: any ! err", "q: int ! err"),
            ("f: int -> any", "g: int -> str"),
            ("f: int -> int", "g: any -> int"),
            ("d: dict<any, any>", "e: dict<str, int>"),
            ("p: (int | str, any)", "q: tuple<str, int>"),
            ("_", "1 if x"),
        ] {
            assert!(covered(p, q), "{p} covers {q}");
        }
        for (p, q) in [
            ("1", "1.0"),
            ("1", "'1'"),
            ("1", "n: int"),
            ("n if x", "1"),
            ("n: int", "n"),
            ("n: int", "1.5"),
            ("n: list<int>", "m: list<any>"),
            ("ok(1)", "ok(n)"),
            ("ok(n)", "err(n)"),
            ("r: int ! err", "ok(n)"),
            ("r: int ! err", "q: str ! err"),
            ("f: int -> int", "g: () -> int"),
            ("f: int -> int", "g: str -> str"),
            ("f: any -> int", "g: int -> int"),
            ("f: int -> int", "g: int -> any"),
            ("true", "_: bool"),
            ("d: dict<str, any>", "e: dict<any, any>"),
            ("p: (any, any)", "q: (any,)"),
        ] {
            assert!(!covered(p, q), "{p} does not cover {q}");
        }
    }

    #[test]
    fn last_arms() {
        let last = |arm| always_taken(&parse(&[arm]).arms[0], Types::BUILTIN);
        assert!(last("_") && last("n") && last("n: any"));
        assert!(!last("_ if x") && !last("n: int") && !last("ok(_)"));
    }
}
