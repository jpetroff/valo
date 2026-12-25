//! How much stack nested calls through built-ins take: runs `levels` nested
//! `map`s (or JSON methods) on a thread with `kib` KiB of stack. Overflowing it ends the process:
//! `cargo run -p valo-embed --example stack -- map 50 2048`.

use valo_compiler::embed::Builder;
use valo_embed::{Engine, RestrictedHost};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [kind, levels, kib] = &args[..] else {
        eprintln!("usage: stack map|sort|text LEVELS KIB");
        std::process::exit(64);
    };
    let levels: i64 = levels.parse().expect("a number");
    let nest = match kind.as_str() {
        "map" => "sum(map([n - 1], nest))",
        "sort" => "len(sort([n - 1], key=nest))",
        _ => "len(str(box(n=n - 1)))",
    };
    let text = format!(
        "def box as\n    n: int\n    fn str() -> str = str(nest(self.n))\nfn nest(n: int) -> int = if n <= 0: 0\nelse: 1 + {nest}\npub fn run(n: int) -> int = nest(n)\n"
    );
    let dir = std::env::temp_dir().join(format!("valo-stack-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    std::fs::write(dir.join("t.vl"), text).expect("written");
    let bytes = Builder::new().root(&dir).compile("t.vl").map(|c| c.bytes);
    let _ = std::fs::remove_dir_all(&dir);
    let bytes = bytes.expect("it compiles");
    let run = move || {
        let mut host = RestrictedHost::new();
        let mut engine = Engine::new();
        engine.nesting(200);
        let mut i = engine.load(&mut host, &bytes).expect("it starts");
        i.call::<_, i64>("run", (levels,))
            .map(|_| ())
            .map_err(|e| e.to_string())
    };
    let kib: usize = kib.parse().expect("a number");
    let thread = std::thread::Builder::new().stack_size(kib << 10);
    let result = thread
        .spawn(run)
        .expect("a thread")
        .join()
        .expect("no panic");
    println!("{result:?}");
}
