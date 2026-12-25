//! Costs of the embedding path (`cargo run --release -p valo-embed --example
//! measure -- FILE…`): compile, size of the bytecode, decode, first run.
//! Medians of `SAMPLES` runs on this machine; not a test.

use std::hint::black_box;
use std::path::Path;
use std::time::{Duration, Instant};

use valo_compiler::modules::DiskLoader;
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, compile_program};
use valo_vm::portable::{program_bytes, program_from};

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
    println!("| program | compile | bytes | decode |\n|---|---|---|---|");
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
        let bytes = program_bytes(&compile());
        println!(
            "| {file} | {:.2?} | {} | {:.2?} |",
            median(compile),
            bytes.len(),
            median(|| program_from(&bytes).expect("the bytes read back")),
        );
    }
}
