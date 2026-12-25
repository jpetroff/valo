//! Costs of the embedding path (`cargo run --release -p valo-embed --example
//! measure -- FILE…`): compile, size of the bytecode, decode, start a
//! small decoded program in another VM, and call one of its functions.
//! Medians of `SAMPLES` runs on this machine; not a test.

use std::hint::black_box;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use valo_compiler::modules::DiskLoader;
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, compile_program, compile_source};
use valo_vm::artifact;
use valo_vm::host::TestHost;
use valo_vm::value::Value;
use valo_vm::verify::verify;
use valo_vm::vm::{Options, Vm};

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
    let text = "let base = 2\nfn helper(x: int) -> int = x + base\npub fn price(x: int) -> int = 2 * helper(x)\n";
    let sm = SourceMap::new("price.vl", text);
    let program = compile_source(&sm, CompileOptions::default()).expect("compiles");
    let program = Rc::new(program);
    let start = |host: &mut TestHost| {
        let mut vm = Vm::new(host, Options::default());
        vm.init(&program).expect("starts");
    };
    println!("start: {:.2?}", median(|| start(&mut TestHost::default())));
    let mut host = TestHost::default();
    let mut vm = Vm::new(&mut host, Options::default());
    vm.init(&program).expect("starts");
    let slot = program.exports[0].slot;
    const CALLS: u32 = 10_000;
    let time = median(|| {
        for x in 0..CALLS {
            black_box(vm.invoke(slot, vec![Value::Int(x.into())])).expect("runs");
        }
    });
    println!("call: {:.2?}", time / CALLS);
}
