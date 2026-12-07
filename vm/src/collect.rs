//! # Collection helpers (`collect.rs`, 11.3)
//!
//! **What this file is:** the built-ins that work on whole lists and dicts,
//! in the style of lodash: in the prelude `zip`, `enumerate`, `find`,
//! `find_index`, `any`, `all`, `count`, `sum`, `uniq`, `group_by`,
//! `count_by`, `index_by`, `partition`, `chunk`, `take`, `drop`,
//! `take_while`, `drop_while`, `flatten`, `compact`, `get_in`, `set_in`,
//! `update_in`; the dict methods `items`, `merge`, `pick`, `omit`,
//! `map_values`, `filter`, `invert`, `set`, `remove`; the list methods
//! `index_of`, `union`, `intersect`, `difference`, `set`, `insert`,
//! `remove_at`.
//!
//! **Pipeline position:** listed in `NATIVES` (`builtins.rs`), declared in
//! `compiler/src/std/prelude.vl`, `list.vl` and `dict.vl`.
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (section *Built-ins*).
//!
//! ## Where to change things
//!
//! | I want to…                               | Look at                     |
//! |------------------------------------------|-----------------------------|
//! | add a helper                             | a function here, a `NativeDef` at the end of `NATIVES`, its header (`prelude.vl`, `list.vl`, `dict.vl`); a prelude function that takes a list also goes into `hooks_of` (`compiler/src/resolve.rs`) |
//! | change what counts as "the same" value   | `Seen`, `same`              |
//! | change how paths step into values        | `step` (`get_in`), `set_at` (`set_in`) |
//!
//! Every function returns a new value: lists and dicts are copied only when
//! something else still holds them (`Rc::make_mut`).

use std::rc::Rc;

use crate::builtins::{arg_type_error, dict_arg, flag_or, int_arg, list_arg, sequence, two};
use crate::error::RuntimeError;
use crate::value::{Dict, Key, Value};
use crate::vm::{Vm, dict_key, values_equal};

type R = Result<Value, RuntimeError>;

/// The three-argument split of `args` (no `Debug` needed, unlike
/// `try_into().expect(…)`: smaller code).
fn three(mut args: Vec<Value>) -> (Value, Value, Value) {
    let c = args.pop().expect("three arguments");
    let (a, b) = two(args);
    (a, b, c)
}

#[inline(never)]
fn list(items: Vec<Value>) -> Value {
    Value::List(Rc::new(items))
}

/// A copy of part of a list, as a list.
#[inline(never)]
fn part(xs: &[Value]) -> Value {
    list(xs.to_vec())
}

/// `p(args…)`, which must be a bool (R0206).
#[inline(never)]
fn test(vm: &mut Vm<'_>, native: &str, p: &Value, args: Vec<Value>) -> Result<bool, RuntimeError> {
    match vm.call_value(p.clone(), args)? {
        Value::Bool(b) => Ok(b),
        other => Err(arg_type_error(
            native,
            "a predicate that returns a bool",
            &other,
        )),
    }
}

/// `key(x)`, or `x` without a key function.
#[inline(never)]
fn key_of(vm: &mut Vm<'_>, key: &Value, x: &Value) -> R {
    match key {
        Value::Missing | Value::None => Ok(x.clone()),
        f => vm.call_value(f.clone(), vec![x.clone()]),
    }
}

/// A count argument: an int of 0 or more (R0206).
#[inline(never)]
fn count_arg(native: &str, v: &Value, least: i64) -> Result<usize, RuntimeError> {
    let n = int_arg(native, v)?;
    match usize::try_from(n) {
        Ok(n) if n as i64 >= least => Ok(n),
        _ => Err(arg_type_error(
            native,
            if least == 0 {
                "a count of 0 or more"
            } else {
                "a size of 1 or more"
            },
            v,
        )),
    }
}

/// Equal values of the same type: values of different types are never the
/// same here (`values_equal` would call comparing them an error).
fn same(a: &Value, b: &Value) -> Result<bool, RuntimeError> {
    if a.type_name() != b.type_name() {
        return Ok(false);
    }
    values_equal(a, b)
}

/// Values seen so far: keys (str, int, bool, tuples of those) by hash, any
/// other value (floats, lists, records, …) by comparing with each.
#[derive(Default)]
struct Seen {
    keys: Dict,
    other: Vec<Value>,
}

impl Seen {
    /// Remember `v`; whether it was there before.
    #[inline(never)]
    fn insert(&mut self, v: Value) -> Result<bool, RuntimeError> {
        match Key::new(v) {
            Ok(k) => Ok(self.keys.insert(k, Value::Unit).is_some()),
            Err(v) => {
                if self.has_other(&v)? {
                    return Ok(true);
                }
                self.other.push(v);
                Ok(false)
            }
        }
    }

    #[inline(never)]
    fn contains(&self, v: &Value) -> Result<bool, RuntimeError> {
        match Key::new(v.clone()) {
            Ok(k) => Ok(self.keys.contains_key(&k)),
            Err(v) => self.has_other(&v),
        }
    }

    fn has_other(&self, v: &Value) -> Result<bool, RuntimeError> {
        for o in &self.other {
            if same(o, v)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn of(xs: &[Value]) -> Result<Seen, RuntimeError> {
        let mut seen = Seen::default();
        for x in xs {
            seen.insert(x.clone())?;
        }
        Ok(seen)
    }
}

// ---- prelude --------------------------------------------------------------

/// `zip(a, b)`: pairs of elements at the same index, as long as the shorter.
pub fn zip(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (a, b) = two(args);
    let a = sequence(vm, "zip", a)?;
    let b = sequence(vm, "zip", b)?;
    let pairs = a.iter().zip(b.iter());
    Ok(list(
        pairs
            .map(|(x, y)| Value::Tuple(Rc::new([x.clone(), y.clone()])))
            .collect(),
    ))
}

/// `enumerate(xs)`: `(index, element)` pairs.
pub fn enumerate(vm: &mut Vm<'_>, mut args: Vec<Value>) -> R {
    let xs = sequence(vm, "enumerate", args.swap_remove(0))?;
    let pairs = xs.iter().zip(0..);
    Ok(list(
        pairs
            .map(|(x, i)| Value::Tuple(Rc::new([Value::Int(i), x.clone()])))
            .collect(),
    ))
}

/// `p(x)` for the elements in order, up to the first for which it is
/// `stop`: the elements and the answers. One loop for all the helpers that
/// take a predicate (smaller code, 11.3).
#[inline(never)]
fn scan(
    vm: &mut Vm<'_>,
    native: &str,
    args: Vec<Value>,
    stop: Option<bool>,
) -> Result<(Rc<Vec<Value>>, Vec<bool>), RuntimeError> {
    let (xs, p) = two(args);
    let xs = sequence(vm, native, xs)?;
    let mut answers = Vec::with_capacity(xs.len());
    for x in xs.iter() {
        let yes = test(vm, native, &p, vec![x.clone()])?;
        answers.push(yes);
        if Some(yes) == stop {
            break;
        }
    }
    Ok((xs, answers))
}

/// The index of the first element for which `p` is true.
fn position(
    vm: &mut Vm<'_>,
    native: &str,
    args: Vec<Value>,
) -> Result<(Rc<Vec<Value>>, Option<usize>), RuntimeError> {
    let (xs, answers) = scan(vm, native, args, Some(true))?;
    let found = answers.last() == Some(&true);
    Ok((xs, found.then(|| answers.len() - 1)))
}

/// `find(xs, p)`: the first element for which `p` is true, or `none`.
pub fn find(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (xs, i) = position(vm, "find", args)?;
    Ok(i.map_or(Value::None, |i| xs[i].clone()))
}

/// `find_index(xs, p)`: the index of that element, or `none`.
pub fn find_index(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (_, i) = position(vm, "find_index", args)?;
    Ok(i.map_or(Value::None, |i| Value::Int(i as i64)))
}

/// `any(xs, p)`: whether `p` is true for an element (stops at the first).
pub fn any(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (_, i) = position(vm, "any", args)?;
    Ok(Value::Bool(i.is_some()))
}

/// `all(xs, p)`: whether `p` is true for every element (stops at the first
/// for which it is false).
pub fn all(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (_, answers) = scan(vm, "all", args, Some(false))?;
    Ok(Value::Bool(answers.last() != Some(&false)))
}

/// `count(xs, p)`: how many elements `p` is true for.
pub fn count(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (_, answers) = scan(vm, "count", args, None)?;
    Ok(Value::Int(answers.iter().filter(|&&yes| yes).count() as i64))
}

/// `sum(xs, key=none)`: the sum of the ints, or of the floats (no mixing,
/// D10); 0 for an empty list.
pub fn sum(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (xs, key) = two(args);
    let xs = sequence(vm, "sum", xs)?;
    let (mut ints, mut floats) = (0i64, None::<f64>);
    for (i, x) in xs.iter().enumerate() {
        match (key_of(vm, &key, x)?, floats) {
            (Value::Int(n), None) => {
                ints = ints
                    .checked_add(n)
                    .ok_or_else(|| RuntimeError::int_overflow("sum(…)"))?;
            }
            (Value::Float(f), Some(acc)) => floats = Some(acc + f),
            (Value::Float(f), None) if i == 0 => floats = Some(f),
            (other, _) => {
                return Err(RuntimeError::native_elem(
                    "sum",
                    "ints, or floats (not both)",
                    i,
                    &other,
                ));
            }
        }
    }
    Ok(floats.map_or(Value::Int(ints), Value::Float))
}

/// `uniq(xs, key=none)`: the elements without repeats (by `key(x)`), first
/// ones kept.
pub fn uniq(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (xs, key) = two(args);
    let xs = sequence(vm, "uniq", xs)?;
    distinct(vm, &xs, &key)
}

/// The elements of `xs` without repeats (by `key(x)`), first ones kept
/// (`uniq`, `list->union`).
#[inline(never)]
fn distinct(vm: &mut Vm<'_>, xs: &[Value], key: &Value) -> R {
    let mut seen = Seen::default();
    let mut out = Vec::new();
    for x in xs {
        if !seen.insert(key_of(vm, key, x)?)? {
            out.push(x.clone());
        }
    }
    Ok(list(out))
}

/// How `group_by`, `count_by` and `index_by` fill their dict.
#[derive(Clone, Copy)]
enum Group {
    Lists,
    Counts,
    Last,
}

#[inline(never)]
fn group(vm: &mut Vm<'_>, native: &str, args: Vec<Value>, how: Group) -> R {
    let (xs, key) = two(args);
    let xs = sequence(vm, native, xs)?;
    let mut d = Dict::new();
    for x in xs.iter() {
        let k = dict_key(vm.call_value(key.clone(), vec![x.clone()])?)?;
        let new = match (how, d.get_mut(&k)) {
            (Group::Lists, Some(Value::List(items))) => {
                Rc::make_mut(items).push(x.clone());
                continue;
            }
            (Group::Counts, Some(Value::Int(n))) => {
                *n += 1;
                continue;
            }
            (Group::Lists, _) => list(vec![x.clone()]),
            (Group::Counts, _) => Value::Int(1),
            // A key seen before keeps its place.
            (Group::Last, _) => x.clone(),
        };
        d.insert(k, new);
    }
    Ok(Value::Dict(Rc::new(d)))
}

/// `group_by(xs, key)`: `{key(x): [x, …]}`, keys in order of first sight.
pub fn group_by(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    group(vm, "group_by", args, Group::Lists)
}

/// `count_by(xs, key)`: `{key(x): how many}`.
pub fn count_by(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    group(vm, "count_by", args, Group::Counts)
}

/// `index_by(xs, key)`: `{key(x): x}`; a later element with the same key wins.
pub fn index_by(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    group(vm, "index_by", args, Group::Last)
}

/// `partition(xs, p)`: `(those p is true for, the others)`.
pub fn partition(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (xs, answers) = scan(vm, "partition", args, None)?;
    let (mut yes, mut no) = (Vec::new(), Vec::new());
    for (x, &a) in xs.iter().zip(&answers) {
        if a { &mut yes } else { &mut no }.push(x.clone());
    }
    Ok(Value::Tuple(Rc::new([list(yes), list(no)])))
}

/// `chunk(xs, n)`: lists of `n` elements; the last may be shorter.
pub fn chunk(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (xs, n) = two(args);
    let n = count_arg("chunk", &n, 1)?;
    let xs = sequence(vm, "chunk", xs)?;
    Ok(list(xs.chunks(n).map(part).collect()))
}

/// The first `n` elements (`take`), or all but them (`drop`).
#[inline(never)]
fn split(vm: &mut Vm<'_>, native: &str, args: Vec<Value>, first: bool) -> R {
    let (xs, n) = two(args);
    let n = count_arg(native, &n, 0)?;
    let xs = sequence(vm, native, xs)?;
    let n = n.min(xs.len());
    let slice = if first { &xs[..n] } else { &xs[n..] };
    Ok(part(slice))
}

/// `take(xs, n)`: the first `n` elements (all if there are fewer).
pub fn take(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    split(vm, "take", args, true)
}

/// `drop(xs, n)`: the elements after the first `n`.
pub fn drop(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    split(vm, "drop", args, false)
}

/// The elements before the first for which `p` is false (`take_while`), or
/// from it on (`drop_while`).
#[inline(never)]
fn split_while(vm: &mut Vm<'_>, native: &str, args: Vec<Value>, first: bool) -> R {
    let (xs, answers) = scan(vm, native, args, Some(false))?;
    let n = answers.iter().take_while(|&&yes| yes).count();
    let slice = if first { &xs[..n] } else { &xs[n..] };
    Ok(part(slice))
}

/// `take_while(xs, p)`.
pub fn take_while(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    split_while(vm, "take_while", args, true)
}

/// `drop_while(xs, p)`.
pub fn drop_while(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    split_while(vm, "drop_while", args, false)
}

/// `flatten(xs)`: the elements of the lists in `xs` in one list; an element
/// that is no list stays as it is. One level only.
pub fn flatten(vm: &mut Vm<'_>, mut args: Vec<Value>) -> R {
    let xs = sequence(vm, "flatten", args.swap_remove(0))?;
    let mut out = Vec::with_capacity(xs.len());
    for x in xs.iter() {
        match x {
            Value::List(inner) => out.extend(inner.iter().cloned()),
            other => out.push(other.clone()),
        }
    }
    Ok(list(out))
}

/// `compact(xs)`: the elements that are not `none`.
pub fn compact(vm: &mut Vm<'_>, mut args: Vec<Value>) -> R {
    let xs = sequence(vm, "compact", args.swap_remove(0))?;
    let kept = xs.iter().filter(|x| !matches!(x, Value::None));
    Ok(list(kept.cloned().collect()))
}

// ---- paths ------------------------------------------------------------------

/// One step into `x`: a key of a dict, an index of a list or tuple, a field
/// of a record by name; `None` when there is nothing there.
fn step(x: &Value, k: &Value) -> Option<Value> {
    if let (Value::Obj(o), Value::Str(name)) = (x, k) {
        if let Some(v) = o.field(name) {
            return Some(v.clone());
        }
    }
    let at = |xs: &[Value]| match k {
        Value::Int(i) => usize::try_from(*i).ok().and_then(|i| xs.get(i).cloned()),
        _ => None,
    };
    match x.unwrapped() {
        Value::Dict(d) => Key::new(k.clone()).ok().and_then(|k| d.get(&k).cloned()),
        Value::List(xs) => at(xs),
        Value::Tuple(xs) => at(xs),
        _ => None,
    }
}

/// The value at `path` in `x`, or `None`.
fn value_at(x: &Value, path: &[Value]) -> Option<Value> {
    let mut v = x.clone();
    for k in path {
        v = step(&v, k)?;
    }
    Some(v)
}

/// `get_in(x, path, default=none)`: the value at the end of `path` (keys of
/// dicts, indexes of lists and tuples, field names of records), or `default`.
pub fn get_in(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (x, path, default) = three(args);
    let path = sequence(vm, "get_in", path)?;
    Ok(value_at(&x, &path).unwrap_or(match default {
        Value::Missing => Value::None,
        d => d,
    }))
}

/// `x` with `v` at `path`. A `none` along the path becomes a dict.
fn set_at(x: Value, path: &[Value], v: Value) -> R {
    let Some((k, rest)) = path.split_first() else {
        return Ok(v);
    };
    match x {
        Value::None => set_at(Value::Dict(Rc::new(Dict::new())), path, v),
        Value::Dict(mut d) => {
            let key = dict_key(k.clone())?;
            let dm = Rc::make_mut(&mut d);
            let child = match dm.get_mut(&key) {
                Some(c) => std::mem::replace(c, Value::Unit),
                None => Value::None,
            };
            let new = set_at(child, rest, v)?;
            dm.insert(key, new);
            Ok(Value::Dict(d))
        }
        Value::List(mut xs) => {
            let i = int_arg("set_in", k)?;
            let len = xs.len();
            let Some(slot) = usize::try_from(i)
                .ok()
                .and_then(|i| Rc::make_mut(&mut xs).get_mut(i))
            else {
                return Err(RuntimeError::index_out_of_range(i, len));
            };
            let child = std::mem::replace(slot, Value::Unit);
            *slot = set_at(child, rest, v)?;
            Ok(Value::List(xs))
        }
        other => Err(arg_type_error(
            "set_in",
            "dicts and lists along the path",
            &other,
        )),
    }
}

/// `set_in(x, path, v)`: `x` with `v` at the end of `path`; missing dict
/// keys along it are made (as dicts).
pub fn set_in(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (x, path, v) = three(args);
    let path = sequence(vm, "set_in", path)?;
    set_at(x, &path, v)
}

/// `update_in(x, path, f)`: `x` with the value `v` at `path` replaced by
/// `f(v)` (`f(none)` when there is none).
pub fn update_in(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (x, path, f) = three(args);
    let path = sequence(vm, "update_in", path)?;
    let old = value_at(&x, &path).unwrap_or(Value::None);
    let new = vm.call_value(f, vec![old])?;
    set_at(x, &path, new)
}

// ---- dict methods -------------------------------------------------------------

/// The dict of a method call, ready to change (copied if it is shared).
fn dict_self(native: &str, v: Value) -> Result<Rc<Dict>, RuntimeError> {
    match v {
        Value::Dict(d) => Ok(d),
        other => Ok(Rc::new(dict_arg(native, &other)?.clone())),
    }
}

/// `d->items()`: `(key, value)` pairs in order.
pub fn items(_vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let d = dict_arg("dict->items", &args[0])?;
    let pairs = d
        .iter()
        .map(|(k, v)| Value::Tuple(Rc::new([k.value().clone(), v.clone()])));
    Ok(list(pairs.collect()))
}

fn merge_into(a: &mut Dict, b: &Dict, deep: bool) {
    for (k, v) in b {
        match (a.get_mut(k), v) {
            (Some(Value::Dict(old)), Value::Dict(new)) if deep => {
                merge_into(Rc::make_mut(old), new, true);
            }
            _ => {
                a.insert(k.clone(), v.clone());
            }
        }
    }
}

/// `d->merge(other, deep=false)`: the entries of both; `other` wins. With
/// `deep`, dicts under the same key are merged too.
pub fn merge(_vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (d, other, deep) = three(args);
    let deep = flag_or("dict->merge", &deep, false)?;
    let mut d = dict_self("dict->merge", d)?;
    merge_into(Rc::make_mut(&mut d), dict_arg("dict->merge", &other)?, deep);
    Ok(Value::Dict(d))
}

/// `d->pick(keys)`: only the entries of these keys, in their order.
pub fn pick(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (d, keys) = two(args);
    let keys = list_arg(vm, "dict->pick", keys)?;
    let d = dict_arg("dict->pick", &d)?;
    let mut out = Dict::new();
    for k in keys.iter() {
        let k = dict_key(k.clone())?;
        if let Some(v) = d.get(&k) {
            out.insert(k, v.clone());
        }
    }
    Ok(Value::Dict(Rc::new(out)))
}

/// `d->omit(keys)`: the entries without these keys.
pub fn omit(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (d, keys) = two(args);
    let keys = list_arg(vm, "dict->omit", keys)?;
    let mut d = dict_self("dict->omit", d)?;
    for k in keys.iter() {
        Rc::make_mut(&mut d).shift_remove(&dict_key(k.clone())?);
    }
    Ok(Value::Dict(d))
}

/// `d->map_values(f)`: the same keys with `f(value)`.
pub fn map_values(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (d, f) = two(args);
    let mut d = dict_self("dict->map_values", d)?;
    for v in Rc::make_mut(&mut d).values_mut() {
        let old = std::mem::replace(v, Value::Unit);
        *v = vm.call_value(f.clone(), vec![old])?;
    }
    Ok(Value::Dict(d))
}

/// `d->filter(p)`: the entries for which `p(key, value)` is true.
pub fn filter(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (d, p) = two(args);
    let d = dict_arg("dict->filter", &d)?;
    let mut out = Dict::new();
    for (k, v) in d {
        if test(vm, "dict->filter", &p, vec![k.value().clone(), v.clone()])? {
            out.insert(k.clone(), v.clone());
        }
    }
    Ok(Value::Dict(Rc::new(out)))
}

/// `d->invert()`: `{value: key}`; values must be keys (str, int, bool,
/// tuple); a later equal value wins.
pub fn invert(_vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let d = dict_arg("dict->invert", &args[0])?;
    let mut out = Dict::with_capacity(d.len());
    for (k, v) in d {
        out.insert(dict_key(v.clone())?, k.value().clone());
    }
    Ok(Value::Dict(Rc::new(out)))
}

/// `d->set(k, v)`: the dict with `k` set to `v` (added at the end if new).
pub fn dict_set(_vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (d, k, v) = three(args);
    let mut d = dict_self("dict->set", d)?;
    Rc::make_mut(&mut d).insert(dict_key(k)?, v);
    Ok(Value::Dict(d))
}

/// `d->remove(k)`: the dict without `k` (the same if it is not there).
pub fn dict_remove(_vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (d, k) = two(args);
    let mut d = dict_self("dict->remove", d)?;
    let k = dict_key(k)?;
    if d.contains_key(&k) {
        Rc::make_mut(&mut d).shift_remove(&k);
    }
    Ok(Value::Dict(d))
}

// ---- list methods ---------------------------------------------------------------

/// `xs->index_of(x)`: the index of the first element equal to `x`, or `none`.
pub fn index_of(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (xs, x) = two(args);
    let xs = list_arg(vm, "list->index_of", xs)?;
    for (i, y) in xs.iter().enumerate() {
        if same(y, &x)? {
            return Ok(Value::Int(i as i64));
        }
    }
    Ok(Value::None)
}

/// `xs->union(ys)`: the elements of both without repeats, in order.
pub fn union(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (xs, ys) = two(args);
    let mut all = (*list_arg(vm, "list->union", xs)?).clone();
    all.extend_from_slice(&list_arg(vm, "list->union", ys)?);
    distinct(vm, &all, &Value::Missing)
}

/// `xs->intersect(ys)` (keep the elements of `xs` also in `ys`, without
/// repeats) or `xs->difference(ys)` (those not in `ys`, repeats kept).
#[inline(never)]
fn by_membership(vm: &mut Vm<'_>, native: &str, args: Vec<Value>, keep_in: bool) -> R {
    let (xs, ys) = two(args);
    let xs = list_arg(vm, native, xs)?;
    let ys = Seen::of(&list_arg(vm, native, ys)?)?;
    let mut done = Seen::default();
    let mut out = Vec::new();
    for x in xs.iter() {
        if ys.contains(x)? == keep_in && !(keep_in && done.insert(x.clone())?) {
            out.push(x.clone());
        }
    }
    Ok(list(out))
}

/// `xs->intersect(ys)`.
pub fn intersect(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    by_membership(vm, "list->intersect", args, true)
}

/// `xs->difference(ys)`.
pub fn difference(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    by_membership(vm, "list->difference", args, false)
}

/// The list of a method call and an index into it: `0..len` (or `0..=len`
/// with `end`), else R0401.
fn list_index(
    vm: &mut Vm<'_>,
    native: &str,
    xs: Value,
    i: &Value,
    end: bool,
) -> Result<(Rc<Vec<Value>>, usize), RuntimeError> {
    let xs = list_arg(vm, native, xs)?;
    let i = int_arg(native, i)?;
    let len = xs.len() + usize::from(end);
    match usize::try_from(i) {
        Ok(at) if at < len => Ok((xs, at)),
        _ => Err(RuntimeError::index_out_of_range(i, xs.len())),
    }
}

/// `xs->set(i, x)`: the list with element `i` replaced (R0401 out of range).
pub fn list_set(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (xs, i, x) = three(args);
    let (mut xs, i) = list_index(vm, "list->set", xs, &i, false)?;
    Rc::make_mut(&mut xs)[i] = x;
    Ok(Value::List(xs))
}

/// `xs->insert(i, x)`: the list with `x` before element `i` (`i == len`:
/// at the end).
pub fn insert(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (xs, i, x) = three(args);
    let (mut xs, i) = list_index(vm, "list->insert", xs, &i, true)?;
    Rc::make_mut(&mut xs).insert(i, x);
    Ok(Value::List(xs))
}

/// `xs->remove_at(i)`: the list without element `i`.
pub fn remove_at(vm: &mut Vm<'_>, args: Vec<Value>) -> R {
    let (xs, i) = two(args);
    let (mut xs, i) = list_index(vm, "list->remove_at", xs, &i, false)?;
    Rc::make_mut(&mut xs).remove(i);
    Ok(Value::List(xs))
}
