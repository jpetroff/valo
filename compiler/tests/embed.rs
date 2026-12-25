//! # Compiling in `build.rs` (`tests/embed.rs`, 12.5)
//!
//! What `embed::Builder` finds, what it tells Cargo to look at, and its
//! errors; and bytecode files of real programs, whole and damaged.
//!
//! **Textbook chapter:** `docs/impl/16-embedding.md`.

use std::fs;
use std::path::{Path, PathBuf};

use valo_compiler::embed::{BuildError, Builder, Compiled};
use valo_compiler::modules::DiskLoader;
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, compile_program};
use valo_vm::artifact::{self, HEADER, Header};
use valo_vm::capability::{Cap, Caps};

/// A package made of these files.
fn package(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("embed")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    for (path, text) in files {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fs::canonicalize(dir).unwrap()
}

const PRICING: &[(&str, &str)] = &[
    ("api/app.vla", "pub fn double(n: int) -> int\n"),
    (
        "scripts/pricing.vl",
        "import app\nimport tax\nimport ./parts/round\npub fn price(x: int) -> int = round::up(tax::add(app::double(x)))\n",
    ),
    (
        "scripts/parts/round.vl",
        "pub fn up(x: int) -> int = x + 1\n",
    ),
    ("shared/tax.vl", "pub fn add(x: int) -> int = x + 10\n"),
    ("libs/tax.vl", "pub fn add(x: int) -> int = x + 20\n"),
];

fn builder(dir: &Path) -> Builder {
    Builder::new().root(dir).module_file("app", "api/app.vla")
}

fn names(c: &Compiled) -> Vec<&str> {
    c.program.files.iter().map(|f| &*f.name).collect()
}

/// What Cargo looks at, relative to the package.
fn watched(c: &Compiled, dir: &Path) -> Vec<String> {
    let short = |p: &PathBuf| p.strip_prefix(dir).unwrap().display().to_string();
    let mut out: Vec<String> = c.watch().iter().map(short).collect();
    out.sort();
    out
}

#[test]
fn what_a_program_is_made_of() {
    let dir = package("whole", PRICING);
    let c = builder(&dir).compile("scripts/pricing.vl").unwrap();
    assert_eq!(
        names(&c),
        [
            "scripts/pricing.vl",
            "api/app.vla",
            "libs/tax.vl",
            "scripts/parts/round.vl"
        ]
    );
    // `scripts`: a new `scripts/libs/tax.vl` would come first. `libs`: an
    // `app.vl` in it would be a second module `app`.
    assert_eq!(
        watched(&c, &dir),
        [
            "api/app.vla",
            "libs",
            "libs/tax.vl",
            "scripts",
            "scripts/parts/round.vl",
            "scripts/pricing.vl"
        ]
    );
    assert_eq!(artifact::decode(&c.bytes).unwrap(), c.program);
    // An own folder of libraries comes before `libs/`.
    let c = builder(&dir)
        .library("shared")
        .compile("scripts/pricing.vl")
        .unwrap();
    assert!(names(&c).contains(&"shared/tax.vl"));
    fs::create_dir_all(dir.join("scripts/libs")).unwrap();
    fs::write(
        dir.join("scripts/libs/tax.vl"),
        "pub fn add(x: int) -> int = x\n",
    )
    .unwrap();
    let c = builder(&dir).compile("scripts/pricing.vl").unwrap();
    assert!(names(&c).contains(&"scripts/libs/tax.vl"));
}

#[test]
fn the_same_bytes_everywhere() {
    let (a, b) = (package("here", PRICING), package("over/there", PRICING));
    let compile = |dir: &Path| builder(dir).compile("scripts/pricing.vl").unwrap().bytes;
    let bytes = compile(&a);
    assert!(bytes == compile(&b));
    // A full path to the program is the same program.
    let full = builder(&a).compile(a.join("scripts/pricing.vl")).unwrap();
    assert!(bytes == full.bytes);
    let text = String::from_utf8_lossy(&bytes);
    assert!(!text.contains(a.to_str().unwrap()));
}

#[test]
fn nothing_outside_of_the_package() {
    let dir = package(
        "outer",
        &[
            ("libs/tax.vl", "pub fn add(x: int) -> int = x\n"),
            ("app/main.vl", "import tax\n"),
        ],
    );
    let e = Builder::new()
        .root(dir.join("app"))
        .compile("main.vl")
        .unwrap_err();
    assert!(e.to_string().contains("error[E0501]"), "{e}");
    let c = Builder::new().root(dir.join("app")).library("../libs");
    assert_eq!(
        names(&c.compile("main.vl").unwrap()),
        ["main.vl", "../libs/tax.vl"]
    );
}

#[test]
fn capabilities() {
    let dir = package(
        "caps",
        &[("a.vl", "import fs\npub fn f() -> any = fs::read('x')\n")],
    );
    let b = || Builder::new().root(&dir);
    let e = b().compile("a.vl").unwrap_err();
    assert!(e.to_string().contains("error[E0508]"), "{e}");
    let needs = |b: Builder| {
        Header::read(&b.compile("a.vl").unwrap().bytes)
            .unwrap()
            .needs
    };
    let fs = Caps::of(&[Cap::Fs]);
    let with = needs(b().allow(Cap::Fs));
    assert_eq!((with.required, with.optional), (fs, Caps::NONE));
    let maybe = needs(b().optional(Cap::Fs));
    assert_eq!((maybe.required, maybe.optional), (Caps::NONE, fs));
    for b in [b().allow(Cap::Task), b().optional(Cap::Task)] {
        assert!(matches!(b.compile("a.vl"), Err(BuildError::Tasks)));
    }
}

#[test]
fn errors() {
    let dir = package("errors", &[("a.vl", "import app\nprint(app::f('x'))\n")]);
    let b = || Builder::new().root(&dir);
    assert!(matches!(b().compile("b.vl"), Err(BuildError::Io(..))));
    assert!(matches!(
        b().library("none").compile("a.vl"),
        Err(BuildError::NoLibrary(_))
    ));
    let e = b().module_text("fs", "").compile("a.vl");
    assert!(matches!(e, Err(BuildError::Module(_))));
    let e = b()
        .module_text("app", "pub fn f(n: int) -> int\n")
        .compile("a.vl");
    // Cargo shows the `Debug` text.
    let shown = format!("{:?}", e.unwrap_err());
    assert!(
        shown.contains("error[E0401]") && shown.contains("─[ a.vl:2:14 ]"),
        "{shown}"
    );
    // Also a module that the program does not import.
    let e = b()
        .module_text("app", "pub fn f(n: str) -> int\n")
        .module_text("other", "pub fn g(n: any) -> int\n")
        .compile("a.vl");
    assert!(e.unwrap_err().to_string().contains("error[E0509]"));
    if std::env::var_os("OUT_DIR").is_none() {
        assert!(matches!(
            b().compile_to_out_dir("a.vl", "a.vlc"),
            Err(BuildError::NoOutDir)
        ));
    }
}

#[test]
fn real_programs_as_bytes() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
    let mut seen = 0;
    for entry in fs::read_dir(examples).unwrap().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "vl") {
            continue;
        }
        let at = DiskLoader::locate(&path);
        let mut sm = SourceMap::new(at.name, fs::read_to_string(&path).unwrap());
        let loader = DiskLoader::new(Vec::new());
        let program = compile_program(&mut sm, &at.key, &loader, CompileOptions::default());
        let Ok(program) = program else { continue };
        let bytes = artifact::encode(&program).unwrap();
        assert!(artifact::decode(&bytes).unwrap() == program, "{path:?}");
        seen += 1;
        // Damaged bytes are an error or another valid program, never a panic.
        let step = (bytes.len() / 200).max(1);
        for at in (HEADER..bytes.len()).step_by(step) {
            let mut bad = bytes.clone();
            bad[at] = bad[at].wrapping_add(1 + (at % 7) as u8);
            let _ = artifact::decode(&bad);
        }
    }
    assert!(seen > 3, "{seen} programs");
}
