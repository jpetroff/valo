//! # Compiled programs kept between runs (`tests/cache.rs`, 12.10)
//!
//! Every kind of change in what a program is made from is noticed, and whatever
//! is wrong with the folder or an entry only means compiling again. That kept
//! programs behave the same is tested with the golden programs
//! (`golden_from_the_cache`).
//!
//! **Textbook chapter:** `docs/impl/09-driver-and-cli.md`.

#![cfg(feature = "cache")]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use valo_compiler::embed::Builder;

/// A folder for one test, with a folder `cache` that does not exist yet.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("cache")
            .join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn cache(&self) -> PathBuf {
        self.0.join("cache")
    }

    /// The entries and when they were written.
    fn entries(&self) -> BTreeMap<String, SystemTime> {
        let files = fs::read_dir(self.cache()).into_iter().flatten().flatten();
        files
            .map(|f| {
                (
                    f.file_name().into_string().unwrap(),
                    f.metadata().unwrap().modified().unwrap(),
                )
            })
            .collect()
    }

    fn valo(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_valo"));
        common::set_env(&mut cmd);
        cmd.env_remove("VALO_PATH").env("VALO_CACHE", self.cache());
        cmd.current_dir(&self.0).args(args);
        cmd
    }

    /// Run `valo args`; its output, and whether an entry was written.
    fn run(&self, args: &[&str]) -> (String, bool) {
        let before = self.entries();
        let out = self.valo(args).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap();
        (text, self.entries() != before)
    }

    /// `args` give `output`: compiled now, then found.
    #[track_caller]
    fn changed(&self, args: &[&str], output: &str) {
        assert_eq!(self.run(args), (output.to_string(), true), "compiled");
        self.same(args, output);
    }

    #[track_caller]
    fn same(&self, args: &[&str], output: &str) {
        assert_eq!(self.run(args), (output.to_string(), false), "found");
    }
}

#[test]
fn changes_are_noticed() {
    let d = Dir::new("changes");
    d.write("a.vl", "import ./lib/b\nimport c\nprint((b::x, c::y))\n");
    d.write("lib/b.vl", "import ./d\npub let x = d::z\n");
    d.write("lib/d.vl", "pub let z = 1\n");
    d.write("libs/c.vl", "pub let y = 1\n");
    let a = &["a.vl"][..];
    d.changed(a, "(1, 1)\n");
    // A file that an imported file imports; of the same length, too.
    d.write("lib/d.vl", "pub let z = 2\n");
    d.changed(a, "(2, 1)\n");
    d.write("a.vl", "import ./lib/b\nimport c\nprint((c::y, b::x))\n");
    d.changed(a, "(1, 2)\n");
    // One entry for one program.
    assert_eq!(d.entries().len(), 1);

    // A library in a folder that is searched earlier.
    let lib = &["--lib", "mine", "a.vl"][..];
    d.changed(lib, "(1, 2)\n");
    d.write("mine/c.vl", "pub let y = 3\n");
    d.changed(lib, "(3, 2)\n");
    d.same(a, "(1, 2)\n");
    fs::remove_file(d.0.join("mine/c.vl")).unwrap();
    d.changed(lib, "(1, 2)\n");

    // Flags that change the bytecode.
    d.changed(&["--echo", "a.vl"], "(1, 2)\n()\n");
    d.changed(&["--deny", "net", "a.vl"], "(1, 2)\n");
    d.same(a, "(1, 2)\n");

    // The same file under another name: names are in messages.
    d.changed(&["./a.vl"], "(1, 2)\n");

    // An import that is gone is an error, found or not.
    fs::remove_file(d.0.join("lib/d.vl")).unwrap();
    assert!(d.run(a).0.starts_with("error[E0501]"));
}

/// A program that was denied something never runs from the entry of one that
/// was not.
#[test]
fn capabilities_are_checked() {
    let d = Dir::new("capabilities");
    d.write("a.vl", "import fs\nprint(fs::exists('a.vl'))\n");
    d.changed(&["a.vl"], "true\n");
    let (text, written) = d.run(&["--deny", "fs", "a.vl"]);
    assert!(text.starts_with("error[E0508]") && !written, "{text}");
}

#[cfg(unix)]
#[test]
fn links_are_followed() {
    let d = Dir::new("links");
    d.write("a.vl", "import ./l\nimport m\nprint((l::x, m::x))\n");
    for (name, x) in [("one", 1), ("two", 2), ("three", 3), ("four", 4)] {
        d.write(&format!("{name}.vl"), &format!("pub let x = {x}\n"));
    }
    fs::create_dir(d.0.join("libs")).unwrap();
    let link = |to: &str, name: &str| {
        let name = d.0.join(name);
        let _ = fs::remove_file(&name);
        std::os::unix::fs::symlink(d.0.join(to), name).unwrap();
    };
    link("one.vl", "l.vl");
    link("three.vl", "libs/m.vl");
    d.changed(&["a.vl"], "(1, 3)\n");
    // No file changes, only where the links lead.
    link("two.vl", "l.vl");
    d.changed(&["a.vl"], "(2, 3)\n");
    link("four.vl", "libs/m.vl");
    d.changed(&["a.vl"], "(2, 4)\n");
}

#[test]
fn damaged_entries_are_replaced() {
    let d = Dir::new("damaged");
    d.write("a.vl", "print('some text')\n");
    d.changed(&["a.vl"], "some text\n");
    let path = d.cache().join(d.entries().keys().next().unwrap());
    let good = fs::read(&path).unwrap();
    let text = good.windows(9).rposition(|w| w == b"some text").unwrap();
    let mut other = good.clone();
    // Still a valid program, but not this one.
    other[text] = b'S';
    let longer = [&good[..], b"x"].concat();
    for bad in [&good[..good.len() / 2], b"", &other, &longer] {
        fs::write(&path, bad).unwrap();
        d.changed(&["a.vl"], "some text\n");
        assert_eq!(fs::read(&path).unwrap(), good);
    }
}

#[test]
fn it_can_be_off() {
    let d = Dir::new("off");
    d.write("a.vl", "print(1)\n");
    d.same(&["--no-cache", "a.vl"], "1\n");
    assert!(!d.cache().exists());
    let off = |cmd: &mut Command| {
        let out = cmd.env("XDG_CACHE_HOME", d.cache()).output().unwrap();
        assert_eq!(out.stdout, b"1\n");
    };
    off(d.valo(&["a.vl"]).env("VALO_CACHE", "off"));
    assert!(!d.cache().exists());
    // What is only printed is not kept.
    d.run(&["check", "a.vl"]);
    assert!(!d.cache().exists());
    // Nowhere to write.
    d.write("file", "");
    off(d.valo(&["a.vl"]).env("VALO_CACHE", d.0.join("file/cache")));
}

#[cfg(unix)]
#[test]
fn only_private_folders_are_used() {
    use std::os::unix::fs::PermissionsExt;
    let d = Dir::new("private");
    d.write("a.vl", "print(1)\n");
    d.changed(&["a.vl"], "1\n");
    let mode = |m| fs::set_permissions(d.cache(), fs::Permissions::from_mode(m)).unwrap();
    let is = fs::metadata(d.cache()).unwrap().permissions().mode();
    assert_eq!(is & 0o777, 0o700);
    // Others could have put something there: it is neither used nor written.
    mode(0o777);
    let path = d.cache().join(d.entries().keys().next().unwrap());
    fs::write(&path, "wrong").unwrap();
    d.same(&["a.vl"], "1\n");
    mode(0o755);
    d.changed(&["a.vl"], "1\n");
}

/// The folder of the system, for a user who has set nothing.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn the_folder_of_the_user() {
    let d = Dir::new("home");
    d.write("a.vl", "print(1)\n");
    let run = |xdg: Option<&str>| {
        let mut cmd = d.valo(&["a.vl"]);
        cmd.env("VALO_CACHE", "")
            .env("HOME", &d.0)
            .env_remove("XDG_CACHE_HOME");
        if let Some(dir) = xdg {
            cmd.env("XDG_CACHE_HOME", dir);
        }
        assert_eq!(cmd.output().unwrap().stdout, b"1\n");
    };
    let entries = |dir: &str| fs::read_dir(d.0.join(dir)).map_or(0, Iterator::count);
    run(Some("relative"));
    assert_eq!(entries(".cache/valo"), 1);
    run(Some(d.0.join("xdg").to_str().unwrap()));
    assert_eq!((entries("xdg/valo"), entries(".cache/valo")), (1, 1));
}

#[test]
fn applications_can_keep_programs() {
    let d = Dir::new("builder");
    d.write("a.vl", "import app\nimport ./b\nprint(app::f(b::x))\n");
    d.write("b.vl", "pub let x = 1\n");
    d.write("app.vla", "pub fn f(n: int) -> int\n");
    let builder = Builder::new()
        .root(&d.0)
        .module_file("app", "app.vla")
        .cache(d.cache());
    let compile = |builder: &Builder| {
        let before = d.entries();
        let c = builder.compile("a.vl").unwrap();
        (c.bytes, c.inputs, d.entries() != before)
    };
    let (bytes, inputs, written) = compile(&builder);
    assert!(written);
    assert_eq!(compile(&builder), (bytes.clone(), inputs, false));
    // Another set of declarations.
    d.write("app.vla", "pub fn f(n: int) -> int\npub fn g() -> int\n");
    assert!(compile(&builder).2);
    let allowed = builder.clone().allow(valo_vm::capability::Cap::Fs);
    assert!(compile(&allowed).2);
    d.write("b.vl", "pub let x = 2\n");
    let (new, _, written) = compile(&builder);
    assert!(written && new != bytes);
    // Many at once: nobody sees half an entry.
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                for _ in 0..20 {
                    assert_eq!(builder.compile("a.vl").unwrap().bytes, new);
                }
            });
        }
    });
}
