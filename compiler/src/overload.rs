//! # Overload families (`overload.rs`)
//!
//! **What this file is:** how the members of a family (`fn` + `overload fn`,
//! S29, O1) are compared. Dispatch looks at the *outer type* of the required
//! parameters. An outer type is a set of kinds of values ([`Kinds`]):
//!
//! ```text
//! int          {int}              list<int>     {list}       T ! err   {result}
//! int | none   {int, none}        int -> int    {function}   any, T    everything
//! ```
//!
//! A member is *more specific* than another if each of its sets is contained
//! in the other's, and they are not all equal. The family is closed, so every
//! pair can be compared while compiling: two members must either never accept
//! the same arguments, or one must be more specific. Anything else is E0602,
//! and dispatch can never be ambiguous at run time.
//!
//! **Used by:** `resolve.rs` (E0601, E0602, order of the members).
//!
//! **Textbook chapter:** `docs/impl/06-code-generation.md` (*Overloads*).

use std::collections::BTreeSet;

use valo_vm::chunk::{Type, TypeDesc, TypeId};

/// A set of kinds of values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kinds {
    /// Every value: `any` or a type variable. More than all kinds together, so
    /// that no union is equal to it.
    All,
    /// Built-in kinds (indices into `NAMES`) and record types.
    Some(BTreeSet<Kind>),
}

/// One kind of value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Index into `NAMES`.
    Builtin(u8),
    /// Each record type is a kind of its own (C1).
    Record(TypeId),
}

/// The built-in kinds. EXTEND: a new kind of value is a new entry here and an
/// arm in `Kinds::of`.
const NAMES: &[&str] = &[
    "()", "int", "float", "bool", "str", "none", "list", "function", "result", "dict", "tuple",
    "regex",
];

impl Kinds {
    /// The kinds of values a type accepts.
    pub fn of(t: &Type, types: &[TypeDesc]) -> Kinds {
        let builtin = match t {
            Type::Any | Type::Var(_) => return Kinds::All,
            Type::Union(ts) => {
                let mut all = BTreeSet::new();
                for t in ts {
                    match Kinds::of(t, types) {
                        Kinds::All => return Kinds::All,
                        Kinds::Some(set) => all.extend(set),
                    }
                }
                return Kinds::Some(all);
            }
            Type::Named(id, _) => {
                return match t.alias(types) {
                    Some(t) => Kinds::of(t, types),
                    None => Kinds::Some(BTreeSet::from([Kind::Record(*id)])),
                };
            }
            Type::Unit => 0,
            Type::Int => 1,
            Type::Float => 2,
            Type::Bool => 3,
            Type::Str => 4,
            Type::None => 5,
            Type::List(_) => 6,
            Type::Fn(..) => 7,
            Type::Result(..) => 8,
            Type::Dict(..) => 9,
            // (A dispatcher still tests the number of elements.)
            Type::Tuple(_) => 10,
            Type::Regex => 11,
        };
        Kinds::Some(BTreeSet::from([Kind::Builtin(builtin)]))
    }

    fn contains(&self, other: &Kinds) -> bool {
        match (self, other) {
            (Kinds::All, _) => true,
            (Kinds::Some(_), Kinds::All) => false,
            (Kinds::Some(a), Kinds::Some(b)) => b.is_subset(a),
        }
    }

    /// The name of a kind in both sets, if there is one.
    fn common(&self, other: &Kinds, types: &[TypeDesc]) -> Option<String> {
        let name = |k: &Kind| match k {
            Kind::Builtin(i) => NAMES[*i as usize].to_string(),
            Kind::Record(id) => types[id.0 as usize].name.to_string(),
        };
        match (self, other) {
            (Kinds::All, Kinds::All) => Some("any".to_string()),
            (Kinds::All, Kinds::Some(a)) | (Kinds::Some(a), Kinds::All) => a.first().map(name),
            (Kinds::Some(a), Kinds::Some(b)) => a.intersection(b).next().map(name),
        }
    }

    /// Whether no value is of both.
    pub fn disjoint(&self, other: &Kinds) -> bool {
        match (self, other) {
            (Kinds::Some(a), Kinds::Some(b)) => a.is_disjoint(b),
            _ => false,
        }
    }

    /// For ordering: a set that contains another one is larger.
    // RUST: `u64`, not `usize`: `1 << 32` does not fit the `usize` of 32-bit
    // targets (WebAssembly), and the sizes of all parameters are summed.
    fn size(&self) -> u64 {
        match self {
            Kinds::All => 1 << 32,
            Kinds::Some(set) => set.len() as u64,
        }
    }
}

/// How two members (the kinds of their required parameters) relate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relation {
    /// No arguments fit both.
    Disjoint,
    /// One is more specific: it goes first.
    Ordered,
    /// They accept exactly the same arguments.
    Same,
    /// Some arguments fit both and neither is more specific; such arguments,
    /// by kind.
    Crossing(Vec<String>),
}

/// Compare two members of a family.
pub fn relation(a: &[Kinds], b: &[Kinds], types: &[TypeDesc]) -> Relation {
    let pairs = || a.iter().zip(b);
    let Some(common) = pairs().map(|(x, y)| x.common(y, types)).collect() else {
        return Relation::Disjoint;
    };
    let wider = pairs().all(|(x, y)| x.contains(y));
    let narrower = pairs().all(|(x, y)| y.contains(x));
    match (wider, narrower) {
        (true, true) => Relation::Same,
        (false, false) => Relation::Crossing(common),
        _ => Relation::Ordered,
    }
}

/// The order in which a dispatcher tries the members: every one before those
/// it is more specific than, otherwise as written.
pub fn dispatch_order(members: &[Vec<Kinds>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..members.len()).collect();
    // A more specific member accepts fewer kinds in total. (A stable sort
    // keeps the source order of the rest.)
    order.sort_by_key(|&i| members[i].iter().map(Kinds::size).sum::<u64>());
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;
    use valo_vm::chunk::{RecordType, TypeBody};

    fn kinds(of: &[u8]) -> Kinds {
        Kinds::Some(of.iter().map(|&i| Kind::Builtin(i)).collect())
    }

    #[test]
    fn relations() {
        use Relation::*;
        let (int, float, num) = (|| kinds(&[1]), || kinds(&[2]), || kinds(&[1, 2]));
        let relation = |a: &[Kinds], b: &[Kinds]| relation(a, b, &[]);
        let all = || Kinds::All;
        assert_eq!(relation(&[int()], &[float()]), Disjoint);
        assert_eq!(relation(&[int(), int()], &[int(), float()]), Disjoint);
        assert_eq!(relation(&[int()], &[int()]), Same);
        assert_eq!(relation(&[], &[]), Same);
        assert_eq!(relation(&[int()], &[num()]), Ordered);
        assert_eq!(relation(&[all()], &[num()]), Ordered);
        assert_eq!(relation(&[int(), int()], &[int(), num()]), Ordered);
        assert_eq!(
            relation(&[num()], &[kinds(&[2, 4])]),
            Crossing(vec!["float".into()])
        );
        assert_eq!(
            relation(&[int(), all()], &[all(), float()]),
            Crossing(vec!["int".into(), "float".into()])
        );
        assert_eq!(relation(&[all()], &[all()]), Same);
    }

    #[test]
    fn specific_members_come_first() {
        let members = [
            vec![Kinds::All],
            vec![kinds(&[1, 2])],
            vec![kinds(&[1])],
            vec![kinds(&[4])],
        ];
        assert_eq!(dispatch_order(&members), [2, 3, 1, 0]);
    }

    #[test]
    fn kinds_of_types() {
        let record = |id, name: &str| TypeDesc {
            name: name.into(),
            params: Vec::new(),
            body: TypeBody::Record(Rc::new(RecordType {
                id: TypeId(id),
                name: name.into(),
                fields: Vec::new(),
                wraps: false,
                methods: Vec::new(),
                state: None,
            })),
        };
        let named = |id| Type::Named(TypeId(id), "".into());
        let types = [
            record(0, "a"),
            record(1, "b"),
            TypeDesc {
                name: "ab".into(),
                params: Vec::new(),
                body: TypeBody::Alias(Type::Union(vec![named(0), named(1)])),
            },
        ];
        let of = |t: &Type| Kinds::of(t, &types);
        let union = Type::Union(vec![Type::Int, Type::Float]);
        assert_eq!(of(&union), kinds(&[1, 2]));
        let list = |t| of(&Type::List(Box::new(t)));
        assert_eq!(list(Type::Int), list(Type::Str));
        assert_eq!(of(&Type::Var("T".into())), Kinds::All);
        // Records are kinds of their own; an alias is what it stands for.
        let rel = |x: &Type, y: &Type| relation(&[of(x)], &[of(y)], &types);
        assert_eq!(rel(&named(0), &named(1)), Relation::Disjoint);
        assert_eq!(rel(&named(0), &named(2)), Relation::Ordered);
        let crossing = Type::Union(vec![named(0), Type::Int]);
        assert_eq!(
            rel(&named(2), &crossing),
            Relation::Crossing(vec!["a".into()])
        );
    }
}
