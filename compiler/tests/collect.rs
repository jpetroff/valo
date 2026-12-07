//! # Collection helpers on random lists (`tests/collect.rs`, 11.3)
//!
//! Runs `uniq`, `group_by`, `count_by`, `partition`, `chunk`, `take`/`drop`,
//! the set methods and `get_in`/`set_in` of the prelude on random lists of
//! ints, and compares what the program prints with a plain Rust model.
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

use proptest::prelude::*;
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, compile_source};
use valo_vm::host::TestHost;
use valo_vm::vm::{Options, Vm};

/// What `program` prints (it must not fail).
fn output(program: &str) -> String {
    let sm = SourceMap::new("t.vl", program);
    let program = compile_source(&sm, CompileOptions::default()).expect("compiles");
    let mut host = TestHost::default();
    let result = Vm::new(&mut host, Options::default()).run(&program);
    assert!(result.is_ok(), "{program:?} fails: {:?}", result.err());
    host.stdout
}

/// A list of ints as valo prints it (and reads it).
fn show(xs: &[i64]) -> String {
    let items: Vec<String> = xs.iter().map(i64::to_string).collect();
    format!("[{}]", items.join(", "))
}

/// The first of equal elements, in order.
fn uniq(xs: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    for &x in xs {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// `{key: f(elements with that key)}` in order of first sight, as printed.
fn by_key(xs: &[i64], show_group: impl Fn(&[i64]) -> String) -> String {
    let keys = uniq(&xs.iter().map(|x| x.rem_euclid(3)).collect::<Vec<_>>());
    let entries: Vec<String> = keys
        .iter()
        .map(|&k| {
            let group: Vec<i64> = xs
                .iter()
                .copied()
                .filter(|x| x.rem_euclid(3) == k)
                .collect();
            format!("{k}: {}", show_group(&group))
        })
        .collect();
    format!("{{{}}}", entries.join(", "))
}

fn ints() -> impl Strategy<Value = Vec<i64>> {
    prop::collection::vec(-6i64..6, 0..24)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn uniq_keeps_the_first_of_equals(xs in ints()) {
        let out = output(&format!("print(uniq({}))\n", show(&xs)));
        prop_assert_eq!(out, format!("{}\n", show(&uniq(&xs))));
    }

    #[test]
    fn group_and_count_by_key(xs in ints()) {
        let src = format!("let xs = {}\nprint(group_by(xs, x => x % 3))\nprint(count_by(xs, x => x % 3))\n", show(&xs));
        let expected = format!("{}\n{}\n", by_key(&xs, show), by_key(&xs, |g| g.len().to_string()));
        prop_assert_eq!(output(&src), expected);
    }

    #[test]
    fn partition_splits_in_order(xs in ints()) {
        let (yes, no): (Vec<i64>, Vec<i64>) = xs.iter().partition(|&&x| x > 0);
        let out = output(&format!("print(partition({}, x => x > 0))\n", show(&xs)));
        prop_assert_eq!(out, format!("({}, {})\n", show(&yes), show(&no)));
    }

    #[test]
    fn chunk_take_drop(xs in ints(), n in 1usize..8) {
        let chunks: Vec<String> = xs.chunks(n).map(show).collect();
        let k = n.min(xs.len());
        let src = format!(
            "let xs = {}\nprint(chunk(xs, {n}))\nprint(take(xs, {n}))\nprint(drop(xs, {n}))\nprint(flatten(chunk(xs, {n})) == xs)\n",
            show(&xs)
        );
        let expected = format!("[{}]\n{}\n{}\ntrue\n", chunks.join(", "), show(&xs[..k]), show(&xs[k..]));
        prop_assert_eq!(output(&src), expected);
    }

    #[test]
    fn set_methods(xs in ints(), ys in ints()) {
        let union = uniq(&[xs.clone(), ys.clone()].concat());
        let inter = uniq(&xs.iter().copied().filter(|x| ys.contains(x)).collect::<Vec<_>>());
        let diff: Vec<i64> = xs.iter().copied().filter(|x| !ys.contains(x)).collect();
        let src = format!(
            "let xs = {}\nlet ys = {}\nprint(xs->union(ys))\nprint(xs->intersect(ys))\nprint(xs->difference(ys))\n",
            show(&xs),
            show(&ys)
        );
        let expected = format!("{}\n{}\n{}\n", show(&union), show(&inter), show(&diff));
        prop_assert_eq!(output(&src), expected);
    }

    #[test]
    fn get_in_reads_what_set_in_wrote(xs in prop::collection::vec(-6i64..6, 1..10), v in -9i64..9, i in 0usize..10) {
        let i = i % xs.len();
        let mut changed = xs.clone();
        changed[i] = v;
        let src = format!(
            "let d = {{'a': {{'b': {}}}}}\nlet e = set_in(d, ['a', 'b', {i}], {v})\nprint(get_in(e, ['a', 'b', {i}]))\nprint(e['a']['b'])\nprint(d['a']['b'])\n",
            show(&xs)
        );
        let expected = format!("{v}\n{}\n{}\n", show(&changed), show(&xs));
        prop_assert_eq!(output(&src), expected);
    }
}
