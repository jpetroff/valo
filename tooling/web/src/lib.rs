//! # valo in a browser (`tooling/web`, 11.6)
//!
//! **What this crate is:** the compiler and the VM built for
//! `wasm32-unknown-unknown`, with two functions for JavaScript:
//!
//! ```text
//!   run(source, {name, args, env, files, stdin, stdout, stderr})
//!       → {code, stdout, stderr, files, diagnostics}
//!   check(source, {name, files}) → diagnostics
//! ```
//! - **`BrowserHost`:** the program's host. Files, variables, arguments and
//!   standard input live in memory (a `TestHost` inside), seeded from the
//!   options and handed back after the run; output goes to the `stdout` /
//!   `stderr` callbacks as it is written, and is collected too. The clock is
//!   `Date.now()`; `time::sleep` and loops that wait spin on it (the page
//!   does not repaint until the program ends: run-to-completion). No
//!   network, processes, tasks or keys.
//! - **`js`** (`Host::js`): paths from `globalThis` walked with `Reflect`,
//!   values as JSON text both ways (`JSON.parse` / `JSON.stringify`).
//! - **Imports:** `import ./lib` reads `lib.vl` from the `files` option
//!   (`MemLoader`). `import name` finds a library: `libs/name.vl` in `files`
//!   next to the main file or in a folder above it, else one of the libraries
//!   of the repository's `libs/` (`term`, `layout`, `prompt`), built in.
//!
//! Build: `cargo build --release -p valo-web --target
//! wasm32-unknown-unknown`, then `wasm-bindgen --target web` (or `nodejs`);
//! `tooling/web/README.md`. Tested by `tooling/web/test.mjs` under Node.
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (section *The host*).

use std::collections::HashMap;
use std::io;
use std::rc::Rc;

use js_sys::{Array, Function, JSON, Object, Reflect};
use valo_compiler::capabilities::Target;
use valo_compiler::diagnostic::{self, Diagnostic};
use valo_compiler::modules::{Loader, Located};
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, check_program_for, compile_program};
use valo_vm::capability::Caps;
use valo_vm::event::Event;
use valo_vm::files::{FsOp, FsOut};
use valo_vm::host::{Host, Invocation, JsOp, TestHost};
use valo_vm::vm::{Options as VmOptions, Vm};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

/// What `run` and `check` are given (all optional).
#[derive(Default)]
struct Options {
    /// The name of the program's file (`main.vl`).
    name: String,
    args: Vec<String>,
    env: HashMap<String, String>,
    /// Files by path: what the program reads, and what it imports.
    files: HashMap<String, String>,
    stdin: String,
    stdout: Option<Function>,
    stderr: Option<Function>,
}

impl Options {
    fn read(o: &JsValue) -> Options {
        let get = |key: &str| {
            if o.is_object() {
                Reflect::get(o, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED)
            } else {
                JsValue::UNDEFINED
            }
        };
        let name = get("name").as_string().unwrap_or_else(|| "main.vl".into());
        let args = match get("args").dyn_into::<Array>() {
            Ok(a) => a.iter().filter_map(|v| v.as_string()).collect(),
            Err(_) => Vec::new(),
        };
        Options {
            name,
            args,
            env: entries(&get("env")),
            files: entries(&get("files")),
            stdin: get("stdin").as_string().unwrap_or_default(),
            stdout: get("stdout").dyn_into().ok(),
            stderr: get("stderr").dyn_into().ok(),
        }
    }
}

/// The str-valued properties of an object.
fn entries(o: &JsValue) -> HashMap<String, String> {
    let Some(o) = o.dyn_ref::<Object>() else {
        return HashMap::new();
    };
    Object::entries(o)
        .iter()
        .filter_map(|pair| {
            let pair = Array::from(&pair);
            Some((pair.get(0).as_string()?, pair.get(1).as_string()?))
        })
        .collect()
}

/// The libraries of the repository's `libs/`, built in so that `import term`
/// works without files; their keys are `libs/<name>.vl`, so their own
/// `import ./term` finds one another.
const BUILT_IN_LIBRARIES: [(&str, &str); 3] = [
    ("libs/term.vl", include_str!("../../../libs/term.vl")),
    ("libs/layout.vl", include_str!("../../../libs/layout.vl")),
    ("libs/prompt.vl", include_str!("../../../libs/prompt.vl")),
];

/// Imports from the `files` option: `import ./x` is `x.vl` next to the
/// importing file; `import name` is a library (`library`).
struct MemLoader<'a> {
    files: &'a HashMap<String, String>,
}

impl MemLoader<'_> {
    /// The text of the file at `key`: from `files`, else a built-in library.
    fn text(&self, key: &str) -> Option<&str> {
        self.files.get(key).map(String::as_str).or_else(|| {
            let lib = BUILT_IN_LIBRARIES.iter().find(|(k, _)| *k == key);
            lib.map(|(_, text)| *text)
        })
    }
}

impl Loader for MemLoader<'_> {
    fn resolve(&self, from: &Located, rel: &str) -> Located {
        let dir = from.key.rsplit_once('/').map_or("", |(d, _)| d);
        let key = normalize(&format!("{dir}/{rel}.vl"));
        Located {
            name: key.clone(),
            key,
        }
    }

    fn load(&self, file: &Located) -> io::Result<String> {
        self.text(&file.key)
            .map(str::to_string)
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    /// As on disk (S35): `libs/name.vl` in the folder of the main file, then
    /// in each folder above it; then the built-in libraries, whose keys are
    /// those of the top folder.
    fn library(&self, main: &Located, name: &str) -> Option<Located> {
        let mut dir = main.key.rsplit_once('/').map(|(d, _)| d);
        loop {
            let key = normalize(&format!("{}/libs/{name}.vl", dir.unwrap_or("")));
            if self.text(&key).is_some() {
                return Some(Located {
                    name: key.clone(),
                    key,
                });
            }
            dir = dir?.rsplit_once('/').map(|(d, _)| d);
        }
    }

    fn searched(&self) -> Option<String> {
        let names: Vec<&str> = BUILT_IN_LIBRARIES
            .iter()
            .map(|(k, _)| k.trim_start_matches("libs/").trim_end_matches(".vl"))
            .collect();
        Some(format!(
            "`libs` next to the main file and in the folders above, and the built-in libraries {}",
            names.join(", ")
        ))
    }
}

/// `a/./b/../c` as `a/c`, without a leading `/`.
fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// The host of a program in a browser: memory, callbacks and `Date.now()`.
struct BrowserHost {
    inner: TestHost,
    stdout: Option<Function>,
    stderr: Option<Function>,
}

impl BrowserHost {
    fn new(opts: Options) -> BrowserHost {
        let inner = TestHost {
            stdin: opts.stdin.lines().map(str::to_string).collect(),
            files: opts.files,
            env: opts.env,
            program: Invocation {
                file: Some(opts.name),
                args: opts.args,
            },
            cwd: Some("/".into()),
            ..TestHost::default()
        };
        BrowserHost {
            inner,
            stdout: opts.stdout,
            stderr: opts.stderr,
        }
    }
}

/// Call `f(text)`; a callback that throws is an error of the write.
fn tell(f: Option<&Function>, text: &str) -> io::Result<()> {
    match f {
        Some(f) => f
            .call1(&JsValue::NULL, &JsValue::from_str(text))
            .map(|_| ())
            .map_err(js_error),
        None => Ok(()),
    }
}

impl Host for BrowserHost {
    fn capabilities(&self) -> Caps {
        Target::BROWSER.available
    }
    fn write_stdout(&mut self, s: &str) -> io::Result<()> {
        self.inner.stdout.push_str(s);
        tell(self.stdout.as_ref(), s)
    }
    fn write_stderr(&mut self, s: &str) -> io::Result<()> {
        self.inner.stderr.push_str(s);
        tell(self.stderr.as_ref(), s)
    }
    fn read_line(&mut self) -> io::Result<Option<String>> {
        self.inner.read_line()
    }
    fn read_file(&mut self, path: &str) -> io::Result<String> {
        self.inner.read_file(path)
    }
    fn write_file(&mut self, path: &str, content: &str) -> io::Result<()> {
        self.inner.write_file(path, content)
    }
    fn env(&self, name: &str) -> Option<String> {
        self.inner.env(name)
    }
    fn vars(&self) -> Vec<(String, String)> {
        self.inner.vars()
    }
    fn set_env(&mut self, name: &str, value: Option<&str>) -> io::Result<()> {
        self.inner.set_env(name, value)
    }
    fn main_file(&self) -> Option<String> {
        self.inner.main_file()
    }
    fn args(&self) -> Vec<String> {
        self.inner.args()
    }
    fn cwd(&self) -> io::Result<String> {
        self.inner.cwd()
    }
    fn fs(&mut self, op: FsOp<'_>) -> io::Result<FsOut> {
        self.inner.fs(op)
    }
    fn platform(&self) -> &'static str {
        "browser"
    }
    fn now(&self) -> f64 {
        js_sys::Date::now() / 1000.0
    }
    /// Spins: a page cannot block (run-to-completion, no repaint meanwhile).
    fn sleep(&mut self, seconds: f64) {
        if seconds > 0.0 && seconds.is_finite() {
            let end = self.now() + seconds;
            while self.now() < end {}
        }
    }
    /// No keys and no tasks: only time passes.
    fn next_event(&mut self, timeout: Option<f64>) -> io::Result<Event> {
        match timeout {
            Some(t) => {
                self.sleep(t);
                Ok(Event::Timeout)
            }
            None => Ok(Event::End),
        }
    }
    fn js(&mut self, op: JsOp<'_>) -> io::Result<String> {
        js(op).map_err(js_error)
    }
}

/// A JavaScript exception as an error: its message.
fn js_error(e: JsValue) -> io::Error {
    let text = match e.dyn_ref::<js_sys::Error>() {
        Some(e) => String::from(e.message()),
        None => e
            .as_string()
            .or_else(|| JSON::stringify(&e).ok().and_then(|s| s.as_string()))
            .unwrap_or_else(|| "a JavaScript exception".into()),
    };
    io::Error::other(text)
}

fn js(op: JsOp<'_>) -> Result<String, JsValue> {
    match op {
        JsOp::Get(path) => to_json(&walk(path)?.1),
        JsOp::Set(path, json) => {
            let (parent, name) = match path.rsplit_once('.') {
                Some((p, n)) => (walk(p)?.1, n),
                None => (js_sys::global().into(), path),
            };
            Reflect::set(&parent, &JsValue::from_str(name), &JSON::parse(json)?)?;
            Ok("null".into())
        }
        JsOp::Call(path, args) => {
            let (this, f) = walk(path)?;
            let Some(f) = f.dyn_ref::<Function>() else {
                return Err(js_sys::Error::new(&format!("`{path}` is not a function")).into());
            };
            let args = Array::from(&JSON::parse(args)?);
            to_json(&f.apply(&this, &args)?)
        }
        JsOp::Eval(code) => to_json(&js_sys::eval(code)?),
    }
}

/// The value at `path` from `globalThis`, and the object it was read from.
fn walk(path: &str) -> Result<(JsValue, JsValue), JsValue> {
    let mut parent = JsValue::UNDEFINED;
    let mut value: JsValue = js_sys::global().into();
    for name in path.split('.') {
        if name.is_empty() || value.is_null() || value.is_undefined() {
            let msg = format!("`{path}` leads nowhere");
            return Err(js_sys::Error::new(&msg).into());
        }
        parent = value;
        value = Reflect::get(&parent, &JsValue::from_str(name))?;
    }
    Ok((parent, value))
}

/// `v` as JSON text; `null` for what has no JSON form (`undefined`,
/// functions).
fn to_json(v: &JsValue) -> Result<String, JsValue> {
    if v.is_undefined() {
        return Ok("null".into());
    }
    Ok(JSON::stringify(v)?
        .as_string()
        .unwrap_or_else(|| "null".into()))
}

/// Set `o[key] = v`.
fn put(o: &Object, key: &str, v: impl Into<JsValue>) {
    let _ = Reflect::set(o, &JsValue::from_str(key), &v.into());
}

/// Diagnostics as objects: `{code, message, file, line, column, endLine,
/// endColumn, label, help}`.
fn diagnostics(sm: &SourceMap, diags: &[Diagnostic]) -> Array {
    diags
        .iter()
        .map(|d| {
            let o = Object::new();
            let (line, column) = sm.line_col(d.primary.start);
            let (end_line, end_column) = sm.line_col(d.primary.end);
            put(&o, "code", d.code);
            put(&o, "message", d.message.as_str());
            put(&o, "file", sm.file_at(d.primary.start).name.as_str());
            put(&o, "line", line);
            put(&o, "column", column);
            put(&o, "endLine", end_line);
            put(&o, "endColumn", end_column);
            put(&o, "label", d.label.as_str());
            put(&o, "help", d.help.join("\n"));
            JsValue::from(o)
        })
        .collect()
}

/// Run a program: `{code, stdout, stderr, files, diagnostics}`. `code` is 0,
/// 1 after a runtime error, 2 after compile errors (then `diagnostics` lists
/// them and `stderr` shows them), or what `env::exit` gave.
#[wasm_bindgen]
pub fn run(source: &str, options: JsValue) -> JsValue {
    let opts = Options::read(&options);
    let name = opts.name.clone();
    let mut sm = SourceMap::new(name.as_str(), source);
    let compiled = {
        let loader = MemLoader { files: &opts.files };
        let opts = CompileOptions {
            target: Target::BROWSER,
            ..CompileOptions::default()
        };
        compile_program(&mut sm, &name, &loader, opts)
    };
    let out = Object::new();
    let mut host = BrowserHost::new(opts);
    let code = match compiled {
        Err(diags) => {
            let _ = host.write_stderr(&diagnostic::render(&sm, &diags, false));
            put(&out, "diagnostics", diagnostics(&sm, &diags));
            2
        }
        Ok(program) => {
            put(&out, "diagnostics", Array::new());
            // (A VM in the `match` itself would hold the host until its end.)
            let result = Vm::new(&mut host, VmOptions::default()).run(Rc::new(program));
            match result {
                Ok(_) => 0,
                Err(e) => match e.exit_code() {
                    Some(code) => code,
                    None => {
                        let _ = host.write_stderr(&diagnostic::render_runtime(&sm, &e, false));
                        1
                    }
                },
            }
        }
    };
    let files = Object::new();
    let mut paths: Vec<&String> = host.inner.files.keys().collect();
    paths.sort();
    for p in paths {
        put(&files, p, host.inner.files[p].as_str());
    }
    put(&out, "code", code);
    put(&out, "stdout", host.inner.stdout.as_str());
    put(&out, "stderr", host.inner.stderr.as_str());
    put(&out, "files", files);
    out.into()
}

/// The errors of a program, without running it (for an editor): a list
/// like `diagnostics` of `run`; options `name` and `files`.
#[wasm_bindgen]
pub fn check(source: &str, options: JsValue) -> JsValue {
    let opts = Options::read(&options);
    let mut sm = SourceMap::new(opts.name.as_str(), source);
    let loader = MemLoader { files: &opts.files };
    let checked = check_program_for(&mut sm, &opts.name, &loader, Target::BROWSER);
    diagnostics(&sm, &checked.diags).into()
}

/// The version of valo.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_of_imports() {
        assert_eq!(normalize("/lib/./x.vl"), "lib/x.vl");
        assert_eq!(normalize("a/b/../c.vl"), "a/c.vl");
        let files = HashMap::from([("lib/util.vl".to_string(), "x".to_string())]);
        let loader = MemLoader { files: &files };
        let main = Located {
            key: "main.vl".into(),
            name: "main.vl".into(),
        };
        let util = loader.resolve(&main, "./lib/util");
        assert_eq!(util.key, "lib/util.vl");
        assert_eq!(loader.load(&util).unwrap(), "x");
        let back = loader.resolve(&util, "../main");
        assert_eq!(back.key, "main.vl");
    }

    #[test]
    fn libraries() {
        let files = HashMap::from([
            ("app/libs/mine.vl".to_string(), "m".to_string()),
            ("libs/term.vl".to_string(), "own term".to_string()),
        ]);
        let loader = MemLoader { files: &files };
        let main = Located {
            key: "app/main.vl".into(),
            name: "app/main.vl".into(),
        };
        // Next to the main file.
        assert_eq!(
            loader.library(&main, "mine").unwrap().key,
            "app/libs/mine.vl"
        );
        // A folder above; the program's own file wins over the built-in one.
        let term = loader.library(&main, "term").unwrap();
        assert_eq!(
            (term.key.as_str(), loader.load(&term).unwrap().as_str()),
            ("libs/term.vl", "own term")
        );
        // Built in, and its relative imports find the others.
        let layout = loader.library(&main, "layout").unwrap();
        assert!(loader.load(&layout).unwrap().contains("import ./term"));
        assert_eq!(loader.resolve(&layout, "./term").key, "libs/term.vl");
        assert!(loader.library(&main, "nope").is_none());
    }
}
