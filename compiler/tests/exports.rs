//! # Public functions of a program (`tests/exports.rs`, 12.1)
//!
//! `Program::exports`: which functions of the main file an application can
//! call, and that they are the right ones.
//!
//! **Textbook chapter:** `docs/impl/05-bytecode-format.md`.

use valo_compiler::modules::DiskLoader;
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, compile_program, compile_source};
use valo_vm::chunk::Program;

fn compile(text: &str) -> Program {
    compile_source(&SourceMap::new("t.vl", text), CompileOptions::default()).expect("compiles")
}

/// Each export as `name(parameters, + if some have a default) line`, where
/// the line is that of the function in its slot.
fn exports(p: &Program) -> Vec<String> {
    let show = |e: &valo_vm::chunk::Export| {
        let f = p.function(e.slot).expect("a function");
        assert_eq!(f.name, e.name);
        assert_eq!(p.globals[e.slot as usize].name, e.name);
        let more = if f.required < f.arity { "+" } else { "" };
        let (line, _) = p.line_col(f.def_span.start);
        format!("{}({}{more}) {line}", e.name, f.required)
    };
    p.exports.iter().map(show).collect()
}

#[test]
fn only_public_functions_in_the_order_of_the_source() {
    let p = compile(
        "\
fn hidden(x: int) -> int = x
pub fn twice(x: int, by: int = 2) -> int = hidden(x) * by
pub let double = (x: int) => x * 2
pub def point as
    x: int
    fn len() -> int = self.x
pub fn also() -> int
    fn nested() -> int = 1
    nested()
",
    );
    assert_eq!(exports(&p), ["twice(1+) 2", "also(0) 7"]);
}

#[test]
fn pub_is_what_makes_the_difference() {
    assert!(compile("fn f() -> int = 1\n").exports.is_empty());
    assert_eq!(exports(&compile("pub fn f() -> int = 1\n")), ["f(0) 1"]);
}

#[test]
fn overloads_are_one_export() {
    let p = compile(
        "\
pub fn show(x: int) -> str = 'int'
overload fn show(x: str) -> str = 'str'
pub fn last() -> int = 1
",
    );
    let names: Vec<&str> = p.exports.iter().map(|e| &*e.name).collect();
    assert_eq!(names, ["show", "last"]);
    assert_eq!(p.function(p.exports[0].slot).unwrap().overloads.len(), 2);
}

#[test]
fn imported_functions_are_not_exported() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("exports");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("lib.vl"),
        "pub fn price() -> int = 1\npub fn other() -> int = 2\n",
    )
    .unwrap();
    let main = dir.join("main.vl");
    let text =
        "from ./lib import other\nimport ./lib\npub fn price() -> int = lib::price() + other()\n";
    std::fs::write(&main, text).unwrap();
    let at = DiskLoader::locate(&main);
    let mut sm = SourceMap::new(at.name, text);
    let loader = DiskLoader::new(Vec::new());
    let p =
        compile_program(&mut sm, &at.key, &loader, CompileOptions::default()).expect("compiles");
    assert_eq!(exports(&p), ["price(0) 3"]);
    assert_eq!(
        p.file_at(p.function(p.exports[0].slot).unwrap().def_span.start),
        0
    );
}
