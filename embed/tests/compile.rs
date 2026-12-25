//! # Programs that are compiled while the application runs (12.10)
//!
//! `cargo test -p valo-embed --features compile`.
//!
//! **Textbook chapter:** `docs/impl/16-embedding.md`.

#![cfg(feature = "compile")]

use std::fs;
use std::path::Path;

use valo_embed::{BuildError, Builder, Engine, RestrictedHost, Script};

#[test]
fn a_script_is_compiled_when_it_changes() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("embed-compile");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let write = |text: &str| fs::write(dir.join("a.vl"), text).unwrap();
    let cache = dir.join("cache");
    let builder = Builder::new().root(&dir).cache(&cache);
    let result = || -> Result<i64, BuildError> {
        let script = Script::compile(&builder, "a.vl")?;
        let mut host = RestrictedHost::new();
        let mut i = Engine::new().load_script(&mut host, &script).unwrap();
        Ok(i.call("f", ()).unwrap())
    };
    let written = || {
        let entry = fs::read_dir(&cache).unwrap().flatten().next().unwrap();
        entry.metadata().unwrap().modified().unwrap()
    };
    write("pub fn f() -> int = 1\n");
    assert_eq!(result().unwrap(), 1);
    let first = written();
    assert_eq!(result().unwrap(), 1);
    assert_eq!(written(), first);
    write("pub fn f() -> int = 2\n");
    assert_eq!(result().unwrap(), 2);
    assert_ne!(written(), first);
    write("pub fn f() -> int = x\n");
    let e = result().unwrap_err().to_string();
    assert!(e.contains("error[E0201]") && e.contains("a.vl:1:21"), "{e}");
}
