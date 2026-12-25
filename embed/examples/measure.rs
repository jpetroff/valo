//! Costs of the embedding path (`cargo run --release -p valo-embed --example
//! measure -- FILE…`): compile, size of the bytecode, decode, start a
//! small decoded program in another VM, and call its functions through the
//! public interface: alone, with a function of the application, with lists.
//! Medians of `SAMPLES` runs on this machine; not a test.

use std::hint::black_box;
use std::path::Path;
use std::time::{Duration, Instant};

use valo_compiler::embed::Builder;
use valo_compiler::modules::DiskLoader;
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, compile_program};
use valo_embed::{Engine, Module, RestrictedHost, Script};
use valo_vm::artifact;
use valo_vm::verify::verify;

const SAMPLES: usize = 51;

/// The median time of `f`.
fn median<T>(mut f: impl FnMut() -> T) -> Duration {
    let mut times: Vec<Duration> = (0..SAMPLES)
        .map(|_| {
            let start = Instant::now();
            black_box(f());
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    times[SAMPLES / 2]
}

fn main() {
    println!("| program | compile | bytes | decode | of it verify |\n|---|---|---|---|---|");
    for file in std::env::args().skip(1) {
        let path = Path::new(&file);
        let text = std::fs::read_to_string(path).expect("the program can be read");
        let compile = || {
            let at = DiskLoader::locate(path);
            let mut sm = SourceMap::new(at.name, text.clone());
            let loader = DiskLoader::new(Vec::new());
            compile_program(&mut sm, &at.key, &loader, CompileOptions::default())
                .expect("the program compiles")
        };
        let program = compile();
        let bytes = artifact::encode(&program).expect("the program is written");
        println!(
            "| {file} | {:.2?} | {} | {:.2?} | {:.2?} |",
            median(compile),
            bytes.len(),
            median(|| artifact::decode(&bytes).expect("the bytes read back")),
            median(|| verify(&program)),
        );
    }
    calls();
}

/// Starting and calling a small program that is decoded already.
fn calls() {
    let dir = std::env::temp_dir().join(format!("valo-measure-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let text = "import app\nlet base = 2\nfn helper(x: int) -> int = x + base\n\
        pub fn price(x: int) -> int = 2 * helper(x)\n\
        pub fn asks(x: int) -> int = app::double(helper(x))\n\
        pub fn same(xs: list<list<int>>) -> list<list<int>> = xs\n";
    std::fs::write(dir.join("price.vl"), text).expect("written");
    let compiled = Builder::new()
        .root(&dir)
        .module_text("app", "pub fn double(n: int) -> int\n")
        .compile("price.vl");
    let _ = std::fs::remove_dir_all(&dir);
    let script = Script::decode(&compiled.expect("compiles").bytes).expect("reads back");
    let engine = || {
        let app = Module::new("app").function("double", |n: i64| n * 2);
        let mut engine = Engine::new();
        engine.register(app.expect("a name")).expect("one module");
        engine
    };
    let start = || {
        let mut host = RestrictedHost::new();
        engine()
            .load_script(&mut host, &script)
            .expect("starts")
            .finish()
    };
    println!("start: {:.2?}", median(start));
    let mut host = RestrictedHost::new();
    let mut i = engine().load_script(&mut host, &script).expect("starts");
    const CALLS: u32 = 10_000;
    for name in ["price", "asks"] {
        let time = median(|| {
            for x in 0..CALLS {
                let y: i64 = i.call(name, (i64::from(x),)).expect("runs");
                black_box(y);
            }
        });
        println!("call {name}: {:.2?}", time / CALLS);
    }
    let lists = vec![(0..100).collect::<Vec<i64>>(); 100];
    let time = median(|| {
        i.call::<_, Vec<Vec<i64>>>("same", (lists.clone(),))
            .expect("runs")
    });
    println!("100 lists of 100 there and back: {time:.2?}");
}
