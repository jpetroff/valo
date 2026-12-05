//! # Function types and signatures (`signature.rs`)
//!
//! **What this file is:** whether a function with declared types (`FnSig`)
//! may be used as a function type (S32). Types are compared, never values, so
//! the answer is the same when compiling and when running.
//!
//! ```text
//! wanted              int -> str
//! fn a(x: int | none) -> str       fits: it takes more than it must
//! fn b(x: int) -> str | none       does not: its result may be none
//! x => …                           does not: its result is not declared
//! fn c<T>(x: T) -> T               does not: T is int, and int is no str
//! ```
//!
//! **Used by:** `vm.rs` (`find_mismatch`), and the compiler (E0404).
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (*Type checks*).
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `Option` combinators and `let … else` (*Option and Result*).

use crate::chunk::{FnSig, Type, TypeBody, TypeDesc};

/// What type checks look up.
#[derive(Debug, Clone, Copy)]
pub struct TypeEnv<'a> {
    /// `Program::types`.
    pub types: &'a [TypeDesc],
    /// `Program::natives`.
    pub natives: &'a [FnSig],
}

impl<'a> TypeEnv<'a> {
    /// No types at all.
    pub const EMPTY: TypeEnv<'static> = TypeEnv::of(&[]);

    /// These types, and no built-ins: for values that are no functions.
    pub const fn of(types: &'a [TypeDesc]) -> TypeEnv<'a> {
        TypeEnv {
            types,
            natives: &[],
        }
    }
}

/// Whether a function with signature `sig` can be used as `params -> ret`: it
/// takes every such argument (it may take more), and its result is a `ret`.
/// The caller has compared the number of required parameters.
///
/// A type variable of the wanted type accepts everything (S20). Those of `sig`
/// stand for one type each, found at their first use.
pub fn fn_fits<'t>(
    params: &'t [Type],
    ret: &'t Type,
    sig: &'t FnSig,
    types: &'t [TypeDesc],
) -> bool {
    let Some(own) = sig.params.get(..params.len()) else {
        return false;
    };
    // The usual case.
    if own == params && sig.ret == *ret {
        return true;
    }
    let mut fit = Fit {
        types,
        vars: Vec::new(),
    };
    let takes = |(wanted, own)| fit.fits(own, wanted, Sig::Want, MAX_STEPS);
    params.iter().zip(own).all(takes) && fit.fits(ret, &sig.ret, Sig::Got, MAX_STEPS)
}

/// How deep types are compared: two types that contain themselves could be
/// compared without end.
const MAX_STEPS: u32 = 16;

/// Which of two types is part of the signature.
#[derive(Debug, Clone, Copy)]
enum Sig {
    Want,
    Got,
    Neither,
}

impl Sig {
    fn flip(self) -> Sig {
        match self {
            Sig::Want => Sig::Got,
            Sig::Got => Sig::Want,
            Sig::Neither => Sig::Neither,
        }
    }
}

// RUST: every type outlives the comparison, so the bindings borrow (`'t`).
struct Fit<'t> {
    types: &'t [TypeDesc],
    /// What the type variables of the signature stand for.
    vars: Vec<(&'t str, &'t Type)>,
}

impl<'t> Fit<'t> {
    /// Whether every value of type `got` is also of type `want` (false if
    /// unsure).
    fn fits(&mut self, want: &'t Type, got: &'t Type, sig: Sig, steps: u32) -> bool {
        let Some(steps) = steps.checked_sub(1) else {
            return false;
        };
        match (want, got, sig) {
            (Type::Any, ..) => return true,
            (Type::Var(n), _, Sig::Want) => {
                return match self.var(n) {
                    Some(t) => self.fits(t, got, Sig::Neither, steps),
                    None => self.bind(n, got),
                };
            }
            (_, Type::Var(n), Sig::Got) => {
                return match self.var(n) {
                    Some(t) => self.fits(want, t, Sig::Neither, steps),
                    None => self.bind(n, want),
                };
            }
            (Type::Var(_), ..) | (_, Type::Var(_), _) => return true,
            (Type::Named(a, _), Type::Named(b, _), _) if a == b => return true,
            _ => {}
        }
        if let Some(t) = alias(got, self.types) {
            return self.fits(want, t, sig, steps);
        }
        if let Some(t) = alias(want, self.types) {
            return self.fits(t, got, sig, steps);
        }
        match (want, got) {
            (_, Type::Union(ts)) => ts.iter().all(|t| self.fits(want, t, sig, steps)),
            // A type variable takes what no other member takes.
            (Type::Union(ts), _) => {
                let var = |t: &&Type| matches!(t, Type::Var(_));
                let others = ts.iter().filter(|t| !var(t));
                others.chain(ts.iter().filter(var)).any(|t| {
                    let before = self.vars.len();
                    let ok = self.fits(t, got, sig, steps);
                    if !ok {
                        self.vars.truncate(before);
                    }
                    ok
                })
            }
            (Type::List(a), Type::List(b)) => self.fits(a, b, sig, steps),
            (Type::Result(a, _), Type::Result(b, _)) => self.fits(a, b, sig, steps),
            (Type::Dict(ka, a), Type::Dict(kb, b)) => {
                self.fits(ka, kb, sig, steps) && self.fits(a, b, sig, steps)
            }
            (Type::Tuple(a), Type::Tuple(_)) if a.is_empty() => true,
            (Type::Tuple(a), Type::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| self.fits(a, b, sig, steps))
            }
            // The parameters go the other way round.
            (Type::Fn(a, ra), Type::Fn(b, rb)) => {
                a.len() == b.len()
                    && (a.iter().zip(b)).all(|(a, b)| self.fits(b, a, sig.flip(), steps))
                    && self.fits(ra, rb, sig, steps)
            }
            _ => want == got,
        }
    }

    fn var(&self, name: &str) -> Option<&'t Type> {
        let found = self.vars.iter().find(|(n, _)| *n == name);
        found.map(|(_, t)| *t)
    }

    fn bind(&mut self, name: &'t str, t: &'t Type) -> bool {
        self.vars.push((name, t));
        true
    }
}

/// Whether a function type is part of `t`, at most `depth` aliases away.
pub fn mentions_function(t: &Type, types: &[TypeDesc], depth: u32) -> bool {
    let any = |ts: &[Type]| ts.iter().any(|t| mentions_function(t, types, depth));
    match t {
        Type::Fn(..) => true,
        Type::List(t) | Type::Result(t, _) => mentions_function(t, types, depth),
        Type::Dict(_, t) => mentions_function(t, types, depth),
        Type::Tuple(ts) | Type::Union(ts) => any(ts),
        Type::Named(..) if depth > 0 => {
            alias(t, types).is_some_and(|t| mentions_function(t, types, depth - 1))
        }
        _ => false,
    }
}

fn alias<'t>(t: &Type, types: &'t [TypeDesc]) -> Option<&'t Type> {
    let Type::Named(id, _) = t else { return None };
    match types.get(id.0 as usize).map(|d| &d.body) {
        Some(TypeBody::Alias(t)) => Some(t),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::TypeId;
    use Type::{Any, Bool, Int, None as Nil, Str};

    fn var(n: &str) -> Type {
        Type::Var(n.into())
    }
    fn list(t: Type) -> Type {
        Type::List(Box::new(t))
    }
    fn or(a: Type, b: Type) -> Type {
        Type::Union(vec![a, b])
    }
    fn f(params: &[Type], ret: Type) -> Type {
        Type::Fn(params.to_vec(), Box::new(ret))
    }
    /// Whether a function declared as `own` can be used as `wanted`.
    fn fits_in(own: &Type, wanted: &Type, types: &[TypeDesc]) -> bool {
        let (Type::Fn(p, r), Type::Fn(op, or)) = (wanted, own) else {
            panic!("function types")
        };
        let sig = FnSig {
            params: op.clone(),
            ret: (**or).clone(),
            declared: true,
        };
        fn_fits(p, r, &sig, types)
    }
    fn fits(own: &Type, wanted: &Type) -> bool {
        fits_in(own, wanted, &[])
    }

    #[test]
    fn parameters_and_results_go_opposite_ways() {
        let want = f(&[Int], Str);
        assert!(fits(&f(&[Int], Str), &want));
        assert!(fits(&f(&[or(Int, Nil)], Str), &want));
        assert!(fits(&f(&[Any], Str), &want));
        assert!(!fits(&f(&[Str], Str), &want));
        assert!(!fits(&f(&[Int], Int), &want));
        assert!(!fits(&f(&[Int], or(Str, Nil)), &want));
        assert!(fits(&f(&[Int], Str), &f(&[Int], or(Str, Nil))));
        // Defaults: more parameters are no problem, fewer are.
        assert!(fits(&f(&[Int, Bool], Str), &want));
        assert!(!fits(&f(&[], Str), &want));
    }

    #[test]
    fn any_is_every_value() {
        assert!(!fits(&f(&[Int], Int), &f(&[Any], Int)));
        assert!(fits(&f(&[Int], Int), &f(&[Int], Any)));
        assert!(!fits(&f(&[Any], Any), &f(&[Int], Int)));
        assert!(fits(&f(&[list(Any)], Int), &f(&[list(Int)], Int)));
        assert!(!fits(&f(&[list(Int)], Int), &f(&[list(Any)], Int)));
        // A type variable is "some type".
        assert!(fits(&f(&[Int], Int), &f(&[var("T")], var("U"))));
        assert!(fits(&f(&[Any], Any), &f(&[Int], var("U"))));
    }

    #[test]
    fn functions_inside_function_types() {
        // Two levels down, the direction is that of the outside again.
        let want = f(&[f(&[Int], Int)], Int);
        assert!(fits(&f(&[f(&[Int], Int)], Int), &want));
        assert!(fits(&f(&[f(&[Int], or(Int, Nil))], Int), &want));
        assert!(!fits(&f(&[f(&[Any], Int)], Int), &want));
        assert!(!fits(&f(&[f(&[Str], Str)], Int), &want));
        assert!(fits(&f(&[Int], f(&[Any], Int)), &f(&[Int], f(&[Int], Int))));
    }

    #[test]
    fn variables_of_the_signature_are_instantiated() {
        let id = f(&[var("T")], var("T"));
        assert!(fits(&id, &f(&[Int], Int)));
        assert!(!fits(&id, &f(&[Int], Str)));
        let same = f(&[var("T"), var("T")], Bool);
        assert!(fits(&same, &f(&[Int, Int], Bool)));
        assert!(!fits(&same, &f(&[Int, Str], Bool)));
        let map = f(&[list(var("T")), f(&[var("T")], var("U"))], list(var("U")));
        let int_to_str = f(&[Int], Str);
        assert!(fits(&map, &f(&[list(Int), int_to_str.clone()], list(Str))));
        assert!(!fits(&map, &f(&[list(Int), int_to_str.clone()], list(Int))));
        assert!(!fits(&map, &f(&[list(Str), int_to_str], list(Str))));
        // `none` goes to `none`, whatever comes first.
        let first = f(&[list(or(var("T"), Nil))], var("T"));
        assert!(fits(&first, &f(&[list(or(Nil, Int))], Int)));
        // The variables of the two sides are different ones.
        assert!(fits(&f(&[var("T")], Int), &f(&[Str], var("T"))));
    }

    #[test]
    fn recursive_aliases_end() {
        let named = |i: u32| Type::Named(TypeId(i), "t".into());
        let desc = |t: Type| TypeDesc {
            name: "t".into(),
            params: Vec::new(),
            body: TypeBody::Alias(t),
        };
        // def a as int | list<a>, def b as int | list<b>, def c as int
        let types = [
            desc(or(Int, list(named(0)))),
            desc(or(Int, list(named(1)))),
            desc(Int),
        ];
        let of = |i| f(&[named(i)], named(i));
        assert!(fits_in(&of(0), &of(0), &types));
        assert!(fits_in(&of(2), &f(&[Int], Int), &types));
        // Equal, but never seen to be so.
        assert!(!fits_in(&of(0), &of(1), &types));
    }
}
