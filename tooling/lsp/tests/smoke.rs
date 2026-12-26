//! # Smoke test: the server as an editor sees it (`tests/smoke.rs`)
//!
//! Plays the editor's part of the protocol against the real server loop
//! (`valo_lsp::server::run`), without processes or stdio:
//! `Connection::memory()` gives two connected ends, one for the "editor"
//! (this test) and one for the server, which runs on its own thread.
//!
//! Each test sends JSON-RPC messages exactly as VS Code would and checks the
//! `textDocument/publishDiagnostics` notifications that come back.
//!
//! **Textbook chapter:** `docs/impl/12-editor-tooling.md`.

use std::thread;
use std::time::Duration;

use lsp_server::{Connection, Message, Notification, Request, RequestId};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, Exit, Initialized,
    Notification as _, PublishDiagnostics,
};
use lsp_types::request::{
    Completion, Formatting, GotoDefinition, HoverRequest, Initialize, InlineValueRequest,
    References, Request as _, Shutdown, SignatureHelpRequest,
};
use lsp_types::{NumberOrString, Position, PublishDiagnosticsParams, Range};
use serde_json::json;

const URI: &str = "file:///tmp/demo.vl";

/// The editor's end of a running server.
struct Editor {
    conn: Connection,
    server: Option<thread::JoinHandle<()>>,
}

impl Editor {
    /// Start the server thread and do the `initialize` handshake, as
    /// `main.rs` does over stdio.
    fn start() -> Editor {
        let (editor, server) = Connection::memory();
        let handle = thread::spawn(move || {
            let (id, _params) = server.initialize_start().expect("initialize");
            let init = json!({ "capabilities": valo_lsp::server::capabilities() });
            server.initialize_finish(id, init).expect("initialized");
            valo_lsp::server::run(&server).expect("server loop");
        });
        let ed = Editor {
            conn: editor,
            server: Some(handle),
        };
        ed.request(1, Initialize::METHOD, json!({ "capabilities": {} }));
        let resp = ed.recv();
        let Message::Response(resp) = resp else {
            panic!("expected initialize response, got {resp:?}")
        };
        let caps = &resp.response_result.expect("result")["capabilities"];
        assert_eq!(caps["textDocumentSync"], json!(1)); // 1 = FULL
        assert_eq!(caps["documentFormattingProvider"], json!(true));
        ed.notify(Initialized::METHOD, json!({}));
        ed
    }

    fn request(&self, id: i32, method: &str, params: serde_json::Value) {
        let req = Request::new(RequestId::from(id), method.to_string(), params);
        self.conn.sender.send(req.into()).unwrap();
    }

    fn notify(&self, method: &str, params: serde_json::Value) {
        let not = Notification::new(method.to_string(), params);
        self.conn.sender.send(not.into()).unwrap();
    }

    fn recv(&self) -> Message {
        self.conn
            .receiver
            .recv_timeout(Duration::from_secs(10))
            .expect("server answered in time")
    }

    /// Wait for the next `publishDiagnostics`.
    fn diagnostics(&self) -> PublishDiagnosticsParams {
        match self.recv() {
            Message::Notification(n) if n.method == PublishDiagnostics::METHOD => {
                serde_json::from_value(n.params).unwrap()
            }
            other => panic!("expected publishDiagnostics, got {other:?}"),
        }
    }

    fn open(&self, text: &str) {
        let doc = json!({ "uri": URI, "languageId": "valo", "version": 1, "text": text });
        self.notify(DidOpenTextDocument::METHOD, json!({ "textDocument": doc }));
    }

    fn change(&self, version: i32, text: &str) {
        self.notify(
            DidChangeTextDocument::METHOD,
            json!({
                "textDocument": { "uri": URI, "version": version },
                "contentChanges": [{ "text": text }],
            }),
        );
    }

    /// `shutdown` request + `exit` notification; the server thread ends.
    fn stop(mut self) {
        self.request(99, Shutdown::METHOD, json!(null));
        let Message::Response(resp) = self.recv() else {
            panic!("expected shutdown response")
        };
        assert_eq!(resp.id, RequestId::from(99));
        self.notify(Exit::METHOD, json!(null));
        self.server.take().unwrap().join().unwrap();
    }
}

fn range(l1: u32, c1: u32, l2: u32, c2: u32) -> Range {
    Range::new(Position::new(l1, c1), Position::new(l2, c2))
}

#[test]
fn open_change_close_publishes_diagnostics() {
    let ed = Editor::start();

    // A parse error: `3 *` has no right operand (the cursor is after `*`).
    ed.open("1 + 2\n3 *\n");
    let d = ed.diagnostics();
    assert_eq!(d.uri.as_str(), URI);
    assert_eq!(d.version, Some(1));
    assert_eq!(d.diagnostics.len(), 1);
    let e = &d.diagnostics[0];
    assert_eq!(e.code, Some(NumberOrString::String("E0101".into())));
    assert_eq!(e.source.as_deref(), Some("valo"));
    assert_eq!(e.range.start, Position::new(1, 3));
    assert!(
        e.message.starts_with("expected an expression"),
        "{}",
        e.message
    );

    // A resolver error, with a help line.
    ed.change(2, "let _ = 1 + 2\n_ * 2\n");
    let d = ed.diagnostics();
    assert_eq!(d.version, Some(2));
    let e = &d.diagnostics[0];
    assert_eq!(e.code, Some(NumberOrString::String("E0206".into())));
    assert_eq!(e.range, range(1, 0, 1, 1));
    assert!(e.message.contains("\nhelp: "), "{}", e.message);

    // Fixed: an empty list clears the squiggles.
    ed.change(
        3,
        "fn double(x: int) -> int = x * 2\n\n21 |> double |> print\n",
    );
    let d = ed.diagnostics();
    assert_eq!(d.version, Some(3));
    assert_eq!(d.diagnostics, Vec::new());

    // Closing a broken file also clears its diagnostics.
    ed.change(4, "3 *\n");
    assert_eq!(ed.diagnostics().diagnostics.len(), 1);
    ed.notify(
        DidCloseTextDocument::METHOD,
        json!({ "textDocument": { "uri": URI } }),
    );
    let d = ed.diagnostics();
    assert_eq!(d.diagnostics, Vec::new());
    assert_eq!(d.version, None);

    ed.stop();
}

#[test]
fn unsupported_requests_get_an_error_not_silence() {
    let ed = Editor::start();
    ed.request(
        7,
        References::METHOD,
        json!({ "textDocument": { "uri": URI }, "position": { "line": 0, "character": 0 } }),
    );
    let Message::Response(resp) = ed.recv() else {
        panic!("expected a response")
    };
    assert_eq!(resp.id, RequestId::from(7));
    assert!(resp.response_result.is_err());
    ed.stop();
}

/// Only variables are evaluated by a debug hover.
#[test]
fn expressions_for_debug_hovers() {
    let ed = Editor::start();
    ed.open(
        "def point as\n    x: int\n\n\
         fn f(p: point, n: int = 1) -> int = p.x + n # p here\n\
         let q = point(x=1)\n\
         print('q {f(q, n=2)}')\n",
    );
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    let mut id = 10;
    let mut at = |line: u32, character: u32| {
        id += 1;
        ed.request(
            id,
            valo_lsp::server::EXPRESSION_AT,
            json!({ "textDocument": { "uri": URI }, "position": { "line": line, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        let found = resp.response_result.expect("never an error");
        found["expression"].as_str().map(str::to_string)
    };
    assert_eq!(at(3, 5).as_deref(), Some("p")); // the parameter
    assert_eq!(at(3, 38).as_deref(), Some("p.x"));
    assert_eq!(at(3, 42).as_deref(), Some("n"));
    assert_eq!(at(4, 4).as_deref(), Some("q"));
    assert_eq!(at(5, 12).as_deref(), Some("q")); // inside `{…}`
    // Functions, types, keywords, comments, text, names of arguments.
    for (line, character) in [
        (3, 3),
        (3, 9),
        (3, 0),
        (3, 46),
        (4, 9),
        (4, 14),
        (5, 7),
        (5, 1),
    ] {
        assert_eq!(at(line, character), None, "{line}:{character}");
    }
    // Garbage gets an answer too: an error would be shown to the user.
    ed.request(50, HoverRequest::METHOD, json!({ "position": 3 }));
    let Message::Response(resp) = ed.recv() else {
        panic!("expected a response")
    };
    assert_eq!(resp.response_result.expect("no error"), json!(null));
    ed.stop();
}

/// The values shown at the ends of the lines while debugging: those of the
/// paused function, above the stop.
#[test]
fn inline_values() {
    let ed = Editor::start();
    ed.open(
        "let base = 10\n\
         fn f(a: int, b: int = 2) -> int\n\
         \x20   let x = a + b\n\
         \x20   let g = c =>\n\
         \x20       c + a * a\n\
         \x20   let x = g(x) * base\n\
         \x20   let y = x\n\
         \x20   y\n\
         print(f(base))\n",
    );
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    let mut id = 10;
    let mut at = |line: u32, character: u32| -> Vec<(String, u64)> {
        id += 1;
        let place = json!({ "line": line, "character": character });
        ed.request(
            id,
            InlineValueRequest::METHOD,
            json!({
                "textDocument": { "uri": URI },
                "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 9, "character": 0 } },
                "context": { "frameId": 0, "stoppedLocation": { "start": place, "end": place } },
            }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        let found = resp.response_result.expect("never an error");
        let found = found.as_array().unwrap().iter();
        found
            .map(|v| {
                let name = v["variableName"].as_str().unwrap().to_string();
                (name, v["range"]["start"]["line"].as_u64().unwrap())
            })
            .collect()
    };
    let list = |found: Vec<(String, u64)>| -> Vec<String> {
        found.iter().map(|(n, l)| format!("{n}:{l}")).collect()
    };
    // In `f`, before the second `x` is made: the first one. Nothing from
    // inside the lambda.
    assert_eq!(
        list(at(5, 12)),
        ["a:1", "b:1", "x:2", "a:2", "b:2", "x:5", "base:5"]
    );
    // After it, the first `x` has no place to be shown.
    assert_eq!(
        list(at(6, 12)),
        ["a:1", "b:1", "a:2", "b:2", "x:5", "base:5", "x:6"]
    );
    // In the lambda: its own.
    assert_eq!(list(at(4, 8)), ["c:3", "c:4", "a:4"]);
    // At the top level: nothing from inside `f`.
    assert_eq!(list(at(8, 0)), ["base:0", "base:8"]);
    ed.stop();
}

/// Errors go to the file they are in; files that import a changed one are
/// checked again, with unsaved texts (I3).
#[test]
fn imports_between_open_and_closed_files() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lsp imports");
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(dir.join("lib/m.vl"), "pub fn f(n: int) -> int = n\n").unwrap();
    std::fs::write(dir.join("broken.vl"), "pub let x = nope\n").unwrap();
    let dir = dir.canonicalize().unwrap();
    let uri = |name: &str| valo_lsp::uri::path_to_uri(&dir.join(name));
    let (main, m, broken) = (uri("main.vl"), uri("lib/m.vl"), uri("broken.vl"));
    assert!(main.contains("lsp%20imports"));

    let ed = Editor::start();
    let open = |uri: &str, text: &str| {
        let doc = json!({ "uri": uri, "languageId": "valo", "version": 1, "text": text });
        ed.notify(DidOpenTextDocument::METHOD, json!({ "textDocument": doc }));
    };
    let change = |uri: &str, version: i32, text: &str| {
        ed.notify(
            DidChangeTextDocument::METHOD,
            json!({
                "textDocument": { "uri": uri, "version": version },
                "contentChanges": [{ "text": text }],
            }),
        );
    };
    let codes = |d: &PublishDiagnosticsParams| -> Vec<String> {
        let code = |d: &lsp_types::Diagnostic| match d.code.clone() {
            Some(NumberOrString::String(s)) => s,
            other => panic!("{other:?}"),
        };
        d.diagnostics.iter().map(code).collect()
    };

    // `main.vl` is only in the editor; `lib/m.vl` is read from disk.
    open(&main, "import ./lib/m\nprint(m::f(1))\n");
    let d = ed.diagnostics();
    assert_eq!((d.uri.as_str(), codes(&d)), (main.as_str(), vec![]));

    // Opening and editing `lib/m.vl`, unsaved, breaks `main.vl`.
    open(&m, "pub fn f(n: int) -> int = n\n");
    assert_eq!(ed.diagnostics().uri.as_str(), m);
    change(&m, 2, "fn f(n: int) -> int = n\n");
    let d = ed.diagnostics();
    assert_eq!((d.uri.as_str(), codes(&d)), (m.as_str(), vec![]));
    let d = ed.diagnostics();
    assert_eq!(d.uri.as_str(), main);
    assert_eq!(codes(&d), ["E0503"]);
    let related = d.diagnostics[0].related_information.as_ref().unwrap();
    assert_eq!(related[0].location.uri.as_str(), m);

    // Closing it without saving brings back the text on disk.
    ed.notify(
        DidCloseTextDocument::METHOD,
        json!({ "textDocument": { "uri": m } }),
    );
    let d = ed.diagnostics();
    assert_eq!((d.uri.as_str(), d.version), (m.as_str(), None));
    let d = ed.diagnostics();
    assert_eq!((d.uri.as_str(), codes(&d)), (main.as_str(), vec![]));

    // An error in an imported file that is not open is shown there, and
    // goes away with the import.
    change(&main, 2, "import ./broken\n");
    let d = ed.diagnostics();
    assert_eq!((d.uri.as_str(), codes(&d)), (main.as_str(), vec![]));
    let d = ed.diagnostics();
    assert_eq!(d.uri.as_str(), broken);
    assert_eq!(codes(&d), ["E0201"]);
    change(&main, 3, "import ./missing\n");
    let d = ed.diagnostics();
    assert_eq!(
        (d.uri.as_str(), codes(&d)),
        (main.as_str(), vec!["E0501".to_string()])
    );
    let d = ed.diagnostics();
    assert_eq!((d.uri.as_str(), codes(&d)), (broken.as_str(), vec![]));

    ed.stop();
}

/// `import name` finds `libs/name.vl` (S35), saved or not; its errors are
/// shown there.
#[test]
fn libraries() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lsp libraries");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("libs")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("libs/mylib.vl"), "pub fn f(n: int) -> int = n\n").unwrap();
    let dir = dir.canonicalize().unwrap();
    let uri = |name: &str| valo_lsp::uri::path_to_uri(&dir.join(name));
    let (main, lib, unsaved) = (
        uri("src/main.vl"),
        uri("libs/mylib.vl"),
        uri("libs/unsaved.vl"),
    );
    let ed = Editor::start();
    let open = |uri: &str, text: &str| {
        let doc = json!({ "uri": uri, "languageId": "valo", "version": 1, "text": text });
        ed.notify(DidOpenTextDocument::METHOD, json!({ "textDocument": doc }));
    };
    let next = || {
        let d = ed.diagnostics();
        let messages: Vec<String> = d.diagnostics.into_iter().map(|d| d.message).collect();
        (d.uri.as_str().to_string(), messages)
    };

    open(&unsaved, "pub let x = 1\n");
    assert_eq!(next(), (unsaved.clone(), vec![]));
    open(
        &main,
        "import mylib\nimport unsaved\nimport gone\nprint(mylib::f(unsaved::x))\n",
    );
    let (at, messages) = next();
    assert_eq!((at, messages.len()), (main.clone(), 1));
    assert!(messages[0].contains("`gone`"), "{messages:?}");
    assert!(
        messages[0].contains("looked for gone.vl in"),
        "{messages:?}"
    );
    ed.notify(
        DidChangeTextDocument::METHOD,
        json!({
            "textDocument": { "uri": main, "version": 2 },
            "contentChanges": [{ "text": "import mylib\nprint(mylib::f(1))\n" }],
        }),
    );
    assert_eq!(next(), (main.clone(), vec![]));
    let at = json!({ "textDocument": { "uri": main }, "position": { "line": 1, "character": 13 } });
    ed.request(5, GotoDefinition::METHOD, at);
    let Message::Response(resp) = ed.recv() else {
        panic!("expected a response")
    };
    assert_eq!(resp.response_result.unwrap()["uri"], json!(lib));
    ed.stop();
}

/// Hover and go to definition through `import term`, with the libraries of the
/// repository (S35): functions, values, types, methods, the module itself.
#[test]
fn names_of_libraries() {
    let repository = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let repository = repository.join("../..").canonicalize().unwrap();
    let uri = |name: &str| valo_lsp::uri::path_to_uri(&repository.join(name));
    // `libs/` is in a folder above; the document is not saved.
    let main = uri("examples/lsp_names_of_libraries.vl");
    let ed = Editor::start();
    let text = "import term\nimport layout as l\nfrom prompt import select\n\
                print(term::red('x'))\nprint(l::rule(width=3))\n\
                let b = term::style('red') + term::style('bold')\nprint(b->paint('x'))\n\
                print(term::out.width)\nlet t: term = term(color=1)\nprint(t->bold('x'))\n\
                print(select('q', ['x']))\n";
    let doc = json!({ "uri": main, "languageId": "valo", "version": 1, "text": text });
    ed.notify(DidOpenTextDocument::METHOD, json!({ "textDocument": doc }));
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    let ask = |method: &str, line: u32, character: u32| {
        let at = json!({ "textDocument": { "uri": main }, "position": { "line": line, "character": character } });
        ed.request(5, method, at);
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        resp.response_result.expect("a result")
    };
    // The place, the hover's first line, a part of its documentation, and the
    // line of the definition.
    for (line, character, shown, doc, file, defined) in [
        (
            3,
            8,
            "fn term::red(s: str) -> str",
            "Red text.",
            "term",
            "pub fn red(",
        ),
        (
            3,
            12,
            "fn term::red(s: str) -> str",
            "Red text.",
            "term",
            "pub fn red(",
        ),
        (
            4,
            10,
            "fn layout::rule(title: str = ''",
            "",
            "layout",
            "pub fn rule(",
        ),
        (
            6,
            11,
            "fn term::brush->paint(s: str) -> str",
            "The text in this style.",
            "term",
            "    fn paint(",
        ),
        (
            7,
            13,
            "let term::out: term",
            "The terminal of standard output",
            "term",
            "pub let out",
        ),
        (
            8,
            8,
            "def term as\n    ## Colours",
            "What a terminal can show.",
            "term",
            "pub def term as",
        ),
        (
            8,
            16,
            "def term as\n    ## Colours",
            "What a terminal can show.",
            "term",
            "pub def term as",
        ),
        (
            9,
            10,
            "fn term->bold(s: str) -> str",
            "Bold text.",
            "term",
            "    fn bold(",
        ),
        (
            10,
            8,
            "fn prompt::select<T>(question: str",
            "Asks for one of `items`",
            "prompt",
            "pub fn select<",
        ),
    ] {
        let hover = ask(HoverRequest::METHOD, line, character);
        let hover = hover["contents"]["value"].as_str().unwrap_or_default();
        assert!(
            hover.starts_with(&format!("```valo\n{shown}")),
            "{shown}: {hover}"
        );
        assert!(hover.contains(doc), "{shown}: {hover}");
        let at = ask(GotoDefinition::METHOD, line, character);
        let name = format!("libs/{file}.vl");
        assert_eq!(at["uri"], json!(uri(&name)), "{shown}");
        let source = std::fs::read_to_string(repository.join(&name)).unwrap();
        let row = at["range"]["start"]["line"].as_u64().unwrap() as usize;
        let found = source.lines().nth(row).unwrap();
        assert!(found.starts_with(defined), "{shown}: {found}");
    }
    // The import lines: the file.
    for (line, character, file) in [(0, 8, "term"), (1, 8, "layout"), (2, 6, "prompt")] {
        let at = ask(GotoDefinition::METHOD, line, character);
        assert_eq!(at["uri"], json!(uri(&format!("libs/{file}.vl"))));
        assert_eq!(at["range"]["start"], json!({ "line": 0, "character": 0 }));
    }
    ed.stop();
}

/// Types made by `def` (C1): hover, go to definition, signature help.
#[test]
fn types() {
    let uri = "file:///tmp/valo_types.vl";
    let text = "## A disk.\ndef disk as\n    host: str\n    size: (bytes) = 0\n\
                def bytes as int\n\
                let d: disk = disk(host='nas', size=1)\n\
                def crate as disk\n    ## Grows.\n    fn grow(by: int) -> crate = self\n\
                crate(d)->grow(1)->grow(2)\n";
    let ed = Editor::start();
    let doc = json!({ "uri": uri, "languageId": "valo", "version": 1, "text": text });
    ed.notify(DidOpenTextDocument::METHOD, json!({ "textDocument": doc }));
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    let id = std::cell::Cell::new(10);
    let ask = |method: &str, line: u32, character: u32| -> serde_json::Value {
        id.set(id.get() + 1);
        ed.request(
            id.get(),
            method,
            json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        resp.response_result.expect("a result")
    };
    let hover = |line, character| {
        let h = ask(HoverRequest::METHOD, line, character);
        h["contents"]["value"].as_str().map(str::to_string)
    };
    let disk = "```valo\ndef disk as\n    host: str\n    size: (bytes) = 0\n```\n\nA disk.";
    for character in [8, 15] {
        assert_eq!(hover(5, character).as_deref(), Some(disk));
    }
    assert_eq!(hover(1, 5).as_deref(), Some(disk));
    assert_eq!(
        hover(3, 12).as_deref(),
        Some("```valo\ndef bytes as int\n```")
    );
    let def = |line, character| {
        let start = ask(GotoDefinition::METHOD, line, character)["range"]["start"].clone();
        (start["line"].as_u64(), start["character"].as_u64())
    };
    assert_eq!(def(5, 8), (Some(1), Some(4)));
    assert_eq!(def(5, 15), (Some(1), Some(4)));
    assert_eq!(def(3, 12), (Some(4), Some(4)));
    let help = ask(SignatureHelpRequest::METHOD, 5, 37);
    assert_eq!(
        help["signatures"][0]["label"],
        "disk(host: str, size: (bytes) = 0) -> disk"
    );
    assert_eq!(help["activeParameter"], 1);
    // Methods (C2).
    let grow = "```valo\nfn crate->grow(by: int) -> crate\n```\n\nGrows.";
    for (line, character) in [(8, 9), (9, 11), (9, 20)] {
        assert_eq!(hover(line, character).as_deref(), Some(grow));
    }
    assert_eq!(def(9, 20), (Some(8), Some(7)));
    let help = ask(SignatureHelpRequest::METHOD, 9, 25);
    assert_eq!(help["signatures"][0]["label"], "->grow(by: int) -> crate");
    assert_eq!(
        hover(9, 1).as_deref(),
        Some("```valo\ndef crate as disk\n```")
    );
    ed.stop();
}

/// Hover, go to definition and signature help (I4).
#[test]
fn hover_definition_and_signature_help() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lsp_i4");
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let lib = "## The area of a rectangle.\n## In square units.\n\
               pub fn area(w: int, h: int,\n            unit: str = 'ä') -> str = '{w * h} {unit}'\n";
    std::fs::write(dir.join("shapes.vl"), lib).unwrap();
    let uri = |name: &str| valo_lsp::uri::path_to_uri(&dir.join(name));
    let (main, shapes) = (uri("main.vl"), uri("shapes.vl"));
    let text = "import ./shapes\n\
                from ./shapes import area as a\n\
                let side: int = 3\n\
                fn twice(n: int) -> int = n * 2\n\
                let double = twice\n\
                print(shapes::area(side, twice(side)))\n\
                [1] |> map(n => n + side)\n\
                let t = a(1, 2)\n\
                'ä {double(side)}' |> print\n";
    let ed = Editor::start();
    let doc = json!({ "uri": main, "languageId": "valo", "version": 1, "text": text });
    ed.notify(DidOpenTextDocument::METHOD, json!({ "textDocument": doc }));
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());

    let id = std::cell::Cell::new(10);
    let ask = |method: &str, line: u32, character: u32| -> serde_json::Value {
        id.set(id.get() + 1);
        ed.request(
            id.get(),
            method,
            json!({ "textDocument": { "uri": main }, "position": { "line": line, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        assert_eq!(resp.id, RequestId::from(id.get()));
        resp.response_result.expect("a result")
    };
    let hover = |line, character| {
        let h = ask(HoverRequest::METHOD, line, character);
        h["contents"]["value"].as_str().map(str::to_string)
    };
    let valo = |code: &str| Some(format!("```valo\n{code}\n```"));
    let area = "```valo\nfn shapes::area(w: int, h: int, unit: str = 'ä') -> str\n```\n\n\
                The area of a rectangle.\nIn square units.";
    assert_eq!(hover(5, 15).as_deref(), Some(area)); // `area` of the path
    assert_eq!(hover(1, 22).as_deref(), Some(area)); // the import line
    assert_eq!(hover(7, 8).as_deref(), Some(area)); // by its alias
    assert_eq!(hover(2, 5), valo("let side: int")); // a definition
    assert_eq!(hover(5, 21), valo("let side: int")); // a use
    assert_eq!(hover(3, 26), valo("n: int")); // a parameter
    assert_eq!(hover(5, 26), valo("fn twice(n: int) -> int"));
    assert_eq!(hover(8, 5), valo("let double(n: int) -> int")); // after a 2-byte char
    let print = hover(5, 2).unwrap();
    assert!(
        print.contains("fn print(x: any, end: str = '\\n') -> ()"),
        "{print}"
    );
    assert!(print.contains("standard output"), "{print}");
    let map = hover(6, 8).unwrap();
    assert!(
        map.contains("fn map<T, U>(xs: list<T>, f: T -> U) -> list<U>"),
        "{map}"
    );
    assert_eq!(hover(4, 1), None); // a keyword

    let def = |line, character| {
        let d = ask(GotoDefinition::METHOD, line, character);
        let start = &d["range"]["start"];
        let place = (start["line"].as_u64()?, start["character"].as_u64()?);
        Some((d["uri"].as_str()?.to_string(), place))
    };
    assert_eq!(def(5, 20), Some((main.clone(), (2, 4)))); // side
    assert_eq!(def(5, 10), Some((shapes.clone(), (2, 7)))); // shapes::area
    assert_eq!(def(7, 8), Some((shapes.clone(), (2, 7)))); // a
    assert_eq!(def(0, 10), Some((shapes.clone(), (0, 0)))); // import ./shapes
    assert_eq!(def(6, 16), Some((main.clone(), (6, 11)))); // the lambda's n
    assert_eq!(def(8, 5), Some((main.clone(), (4, 4)))); // double
    assert_eq!(def(5, 2), None); // print: no source

    let help = |line, character| {
        let h = ask(SignatureHelpRequest::METHOD, line, character);
        let label = h["signatures"][0]["label"].as_str()?.to_string();
        Some((label, h["activeParameter"].as_u64()?))
    };
    let label = "shapes::area(w: int, h: int, unit: str = 'ä') -> str".to_string();
    assert_eq!(help(5, 19), Some((label.clone(), 0)));
    assert_eq!(help(5, 25), Some((label.clone(), 1)));
    assert_eq!(help(5, 31), Some(("twice(n: int) -> int".to_string(), 0)));
    // A piped value is the first argument.
    let map = "map<T, U>(xs: list<T>, f: T -> U) -> list<U>".to_string();
    assert_eq!(help(6, 11), Some((map, 1)));
    assert_eq!(help(2, 5), None);

    // While a call is typed the text does not parse; names still work.
    let broken = "import ./shapes\nlet x = shapes::area(1, unit=\n";
    ed.notify(
        DidChangeTextDocument::METHOD,
        json!({
            "textDocument": { "uri": main, "version": 2 },
            "contentChanges": [{ "text": broken }],
        }),
    );
    assert_eq!(ed.diagnostics().diagnostics.len(), 1);
    assert_eq!(help(1, 23), Some((label.clone(), 1)));
    let h = ask(SignatureHelpRequest::METHOD, 1, 29);
    assert_eq!(h["activeParameter"], 2);
    // `unit: str = 'ä'` in UTF-16 units.
    assert_eq!(
        h["signatures"][0]["parameters"][2]["label"],
        json!([29, 44])
    );
    assert_eq!(hover(1, 18).as_deref(), Some(area));

    // A resolver error elsewhere does not turn the rest off.
    ed.notify(
        DidChangeTextDocument::METHOD,
        json!({
            "textDocument": { "uri": main, "version": 3 },
            "contentChanges": [{ "text": "let a: int = 1\nprint(nope)\nprint(a)\n" }],
        }),
    );
    assert_eq!(ed.diagnostics().diagnostics.len(), 1);
    assert_eq!(hover(2, 6), valo("let a: int"));
    assert_eq!(hover(1, 7), None);
    ed.stop();
}

/// An overload family shows all its members (O1).
#[test]
fn overloads_show_every_member() {
    let ed = Editor::start();
    ed.open(
        "## Ints.\nfn add(a: int, b: int) -> int = a + b\n\
         ## Floats.\noverload fn add(a: float, b: float) -> float = a + b\n\
         print(add(1, 2))\n",
    );
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    let ask = |method: &str, line: u32, character: u32| -> serde_json::Value {
        ed.request(
            5,
            method,
            json!({ "textDocument": { "uri": URI }, "position": { "line": line, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        resp.response_result.expect("a result")
    };
    let text =
        "```valo\nfn add(a: int, b: int) -> int\nfn add(a: float, b: float) -> float\n```\n\nInts.";
    for (line, character) in [(4, 7), (1, 4), (3, 13)] {
        let h = ask(HoverRequest::METHOD, line, character);
        assert_eq!(h["contents"]["value"], text, "{line}:{character}");
    }
    let d = ask(GotoDefinition::METHOD, 4, 7);
    let lines: Vec<_> = d
        .as_array()
        .unwrap()
        .iter()
        .map(|l| &l["range"]["start"]["line"])
        .collect();
    assert_eq!(lines, [1, 3]);
    let s = ask(SignatureHelpRequest::METHOD, 4, 13);
    let sigs = s["signatures"].as_array().unwrap();
    assert_eq!(sigs.len(), 2);
    assert_eq!(sigs[1]["label"], "add(a: float, b: float) -> float");
    assert_eq!(sigs[1]["documentation"], "Floats.");
    assert_eq!(s["activeParameter"], 1);
    ed.stop();
}

/// Names bound by the arms of a `match` (O2).
#[test]
fn hover_on_pattern_names() {
    let ed = Editor::start();
    ed.open(
        "let x = ok(1)\nmatch x:\n    ok(n: int) ~> print(n)\n    other ~> print(other)\n\
         fn f(a: int) -> int\n    | 0 ~> a\n    | k ~> k + a\n\
         fn app(g: int -> str) -> str = g(1)\nprint(app(v => str(v)))\nlet w = v => v\n\
         match 'a=1':\n    '{key}={val: int}' ~> print(key * val)\n    re'(?<grp>.)' ~> print(grp)\n    _ ~> print('')\n",
    );
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    for (line, character, want) in [
        (2, 7, "let n: int"),
        (2, 24, "let n: int"),
        (3, 5, "let other"),
        (3, 20, "let other"),
        // Clauses: the parameter itself, and the name a clause gives it.
        (4, 5, "a: int"),
        (5, 11, "a: int"),
        (6, 11, "let k"),
        // A lambda's parameter, with and without an inherited type (S32).
        (8, 10, "v: int"),
        (8, 19, "v: int"),
        (9, 8, "v"),
        // The holes of a text pattern, and the groups of a regex (S34).
        (11, 7, "let key"),
        (11, 13, "let val"),
        (11, 33, "let key"),
        (12, 28, "let grp"),
    ] {
        ed.request(
            5,
            HoverRequest::METHOD,
            json!({ "textDocument": { "uri": URI }, "position": { "line": line, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        let h = resp.response_result.expect("a result");
        assert_eq!(h["contents"]["value"], format!("```valo\n{want}\n```"));
    }
    ed.stop();
}

/// A type with type variables (S36): its name shows the `def`, the arguments
/// show themselves.
#[test]
fn hover_on_generic_types() {
    let ed = Editor::start();
    ed.open("def box<T> as\n    value: T\nfn f(b: box<int>) -> int = 1\nfn g(b: list<box<str>>) -> int = 1\n");
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    let ask = |line: u32, character: u32| {
        ed.request(
            5,
            HoverRequest::METHOD,
            json!({ "textDocument": { "uri": URI }, "position": { "line": line, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        resp.response_result.expect("a result")
    };
    let def = "```valo\ndef box<T> as\n    value: T\n```";
    assert_eq!(ask(2, 9)["contents"]["value"], def);
    assert_eq!(ask(3, 15)["contents"]["value"], def);
    assert_ne!(ask(2, 13)["contents"]["value"], def);
    ed.stop();
}

/// A built-in that calls a special method (S36) of a value of a known type
/// names the method: `len(t)` calls `tree->len`, `x in t` `tree->contains`.
#[test]
fn hover_on_special_method_calls() {
    let ed = Editor::start();
    ed.open(
        "import tree\n\
         ## Stacked values.\n\
         def stack as\n    items: list<int> = []\n    ## How many.\n    fn len() -> int = 2\n    \
         fn iter() -> list<int> = self.items\n    fn str() -> str = 's'\n\
         let s = stack(items=[1])\n\
         let t: tree<int> = tree::leaf(1)\n\
         print((len(s), head(s), str(s), 1 in s, 2 not in t, len(t), len([1]), str(1), len(t) in [1]))\n\
         print(1 in stack(items=[x for x in [1]]))\n\
         print([1 in [y] for y in s])\n",
    );
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    let ask = |character: u32| {
        ed.request(
            5,
            HoverRequest::METHOD,
            json!({ "textDocument": { "uri": URI }, "position": { "line": 10, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        let v = resp.response_result.expect("a result");
        v["contents"]["value"].as_str().unwrap_or("").to_string()
    };
    let line = "print((len(s), head(s), str(s), 1 in s, 2 not in t, len(t), len([1]), str(1), len(t) in [1]))";
    let at = |what: &str, nth: usize| line.match_indices(what).nth(nth).unwrap().0 as u32 + 1;
    let len_s = ask(at("len", 0));
    let want = "```valo\nfn len(";
    assert!(len_s.starts_with(want), "{len_s}");
    let want = "\n\n---\n\n`len` calls the method `stack->len` here:\n\n```valo\nfn stack->len() -> int\n```\n\nHow many.";
    assert!(len_s.ends_with(want), "{len_s}");
    // `head` and `in` fall back to `iter` for a record without the method.
    assert!(ask(at("head", 0)).contains("`head` calls the method `stack->iter` here"));
    assert!(ask(at("str", 0)).contains("`str` calls the method `stack->str` here"));
    let want =
        "`in` calls the method `stack->iter` here:\n\n```valo\nfn stack->iter() -> list<int>\n```";
    assert_eq!(ask(at(" in ", 0) + 1), want);
    let not_in = ask(at(" in ", 1) + 1);
    let want = "`in` calls the method `tree->contains` here:\n\n```valo\nfn tree->contains<T>(x: T) -> bool\n```";
    assert!(not_in.starts_with(want), "{not_in}");
    assert!(ask(at("len", 1)).contains("`len` calls the method `tree->len` here"));
    // A list, and a value without methods: the built-in alone.
    assert!(!ask(at("len", 2)).contains("calls the method"));
    assert!(!ask(at("str", 1)).contains("calls the method"));
    // The innermost `x in v` is that of a list: nothing to show.
    assert_eq!(ask(at(" in ", 2) + 1), "");
    // A comprehension's `in` is not the `x in v` around it.
    ed.request(
        6,
        HoverRequest::METHOD,
        json!({ "textDocument": { "uri": URI }, "position": { "line": 11, "character": 33 } }),
    );
    let Message::Response(resp) = ed.recv() else {
        panic!("expected a response")
    };
    assert_eq!(
        resp.response_result.expect("a result"),
        serde_json::Value::Null
    );
    // Nor is a list's `x in v` inside a comprehension over `s`.
    ed.request(
        7,
        HoverRequest::METHOD,
        json!({ "textDocument": { "uri": URI }, "position": { "line": 12, "character": 10 } }),
    );
    let Message::Response(resp) = ed.recv() else {
        panic!("expected a response")
    };
    assert_eq!(
        resp.response_result.expect("a result"),
        serde_json::Value::Null
    );
    ed.stop();
}

/// Accumulators (S31) are no part of a fn's signature; only its own calls are
/// offered their names.
#[test]
fn accumulators_are_private() {
    let ed = Editor::start();
    let text = "## Adds up.\n@acc(\n    t = 0,\n    u: int = 1,\n)\nfn f(n: int, k: int = 1) -> int\n    \
                if n == 0: t + u\n    else: f(n - 1, t=t + n)\nprint(f(3, k=2))\n";
    ed.open(text);
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    let ask = |method: &str, line: u32, character: u32| {
        ed.request(
            5,
            method,
            json!({ "textDocument": { "uri": URI }, "position": { "line": line, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        resp.response_result.expect("a result")
    };
    let hover = "```valo\nfn f(n: int, k: int = 1) -> int\n```\n\nAdds up.";
    for (line, character) in [(5, 3), (7, 10), (8, 6)] {
        let h = ask(HoverRequest::METHOD, line, character);
        assert_eq!(h["contents"]["value"], hover);
    }
    for (line, character, want) in [(2, 4, "t"), (3, 4, "u: int"), (6, 19, "u: int")] {
        let h = ask(HoverRequest::METHOD, line, character);
        assert_eq!(h["contents"]["value"], format!("```valo\n{want}\n```"));
    }
    let labels = |r: serde_json::Value| -> Vec<String> {
        let items = r.as_array().cloned().unwrap_or_default();
        let label = |i: &serde_json::Value| i["label"].as_str().unwrap().to_string();
        items.iter().map(label).collect()
    };
    // Inside, outside, after `t=`, and not in a call.
    assert_eq!(labels(ask(Completion::METHOD, 7, 19)), ["k=", "t=", "u="]);
    assert_eq!(labels(ask(Completion::METHOD, 8, 11)), ["k="]);
    assert!(labels(ask(Completion::METHOD, 7, 24)).is_empty());
    assert!(labels(ask(Completion::METHOD, 6, 8)).is_empty());
    // While the call is being typed.
    ed.change(2, &text.replace("t=t + n)", "u"));
    ed.diagnostics();
    assert_eq!(labels(ask(Completion::METHOD, 7, 20)), ["k=", "t=", "u="]);
    let help = ask(SignatureHelpRequest::METHOD, 7, 20);
    assert_eq!(
        help["signatures"][0]["label"],
        "f(n: int, k: int = 1) -> int"
    );
    ed.stop();
}

/// Methods of built-in types, and operators (C3).
#[test]
fn hover_on_builtin_methods_and_operators() {
    let ed = Editor::start();
    ed.open(
        "let s = ' a '\ns->split(',')->reverse()\nfn f(x: any) -> any = x->trim()\n\
         def vec as\n    x: int\n    ## Adds.\n    fn +(other: vec) -> vec = self\n",
    );
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    for (line, character, want) in [
        (
            1,
            4,
            "```valo\nfn str->split(sep: str | regex | int) -> list<str>\n```\n\nThe pieces of the text between the occurrences of `sep`, or pieces of `sep`\ncharacters: `s \\ sep`.",
        ),
        (
            1,
            16,
            "```valo\nfn list->reverse() -> list<T>\n```\n\nThe elements in reverse order.",
        ),
    ] {
        ed.request(
            5,
            HoverRequest::METHOD,
            json!({ "textDocument": { "uri": URI }, "position": { "line": line, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        let h = resp.response_result.expect("a result");
        assert_eq!(h["contents"]["value"], want);
    }
    ed.stop();
}

/// A standard module written in valo (C4): hover works, but there is no file to
/// go to.
#[test]
fn standard_modules() {
    let ed = Editor::start();
    ed.open("import json\nlet j = json::new('x')?\njson::parse('1')\nj->prune((_, v) => v == 1)\n");
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    let ask = |method: &str, line: u32, character: u32| -> serde_json::Value {
        ed.request(
            7,
            method,
            json!({ "textDocument": { "uri": URI }, "position": { "line": line, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        resp.response_result.expect("a result")
    };
    for (line, character, want) in [
        (
            1,
            15,
            "```valo\nfn json::new(input: str) -> json ! err\n```\n\nThe JSON object written in `input`; an err if it is another JSON value.",
        ),
        (
            2,
            8,
            "```valo\nfn json::parse(text: str) -> any ! err\n```\n\nThe value of a JSON text, or an err that says what is wrong and where. An int\nthat is too large becomes a float; a later equal key wins.",
        ),
        (
            3,
            4,
            "```valo\nfn json->prune(drop: (str, any) -> bool) -> json\n```\n\nThe object without the entries for which `drop(key, value)` is `true`,\nalso in nested objects.",
        ),
    ] {
        let h = ask(HoverRequest::METHOD, line, character);
        assert_eq!(h["contents"]["value"], want);
        assert!(ask(GotoDefinition::METHOD, line, character).is_null());
    }
    assert!(ask(GotoDefinition::METHOD, 0, 8).is_null());
    ed.stop();
}

/// Format Document: one edit that replaces the whole text with what
/// `valo fmt` makes of it; no edits for a text with errors. The editor's
/// indentation settings pick the unit: 2 or 4 spaces, or tabs; any other
/// tab size falls back to two spaces.
#[test]
fn formatting() {
    let ed = Editor::start();
    let format = |id: i32, tab_size: u32, insert_spaces: bool| {
        let params = json!({
            "textDocument": { "uri": URI },
            "options": { "tabSize": tab_size, "insertSpaces": insert_spaces },
        });
        ed.request(id, Formatting::METHOD, params);
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        assert_eq!(resp.id, RequestId::from(id));
        resp.response_result.expect("formatting result")
    };
    let messy = "fn f(x: int) -> int\n    g(x,\n       1)   \n\n\nprint(f(1))";
    ed.open(messy);
    ed.diagnostics();
    let whole = |text: &str| json!([{ "range": range(0, 0, 5, 11), "newText": text }]);
    let two = "fn f(x: int) -> int\n  g(x,\n     1)\n\nprint(f(1))\n";
    assert_eq!(format(2, 2, true), whole(two));
    assert_eq!(
        format(3, 4, true),
        whole("fn f(x: int) -> int\n    g(x,\n       1)\n\nprint(f(1))\n")
    );
    let tabs = "fn f(x: int) -> int\n\tg(x,\n\t   1)\n\nprint(f(1))\n";
    assert_eq!(format(4, 4, false), whole(tabs));
    assert_eq!(format(5, 2, false), whole(tabs));
    // Unsupported widths: two spaces.
    assert_eq!(format(6, 8, true), whole(two));
    assert_eq!(format(7, 3, true), whole(two));
    // Already formatted: no edits.
    ed.change(2, two);
    ed.diagnostics();
    assert_eq!(format(8, 2, true), json!([]));
    // A tab-indented text lexes and parses (only `g` is unknown) and
    // formats to the setting.
    ed.change(3, tabs);
    let codes: Vec<_> = ed
        .diagnostics()
        .diagnostics
        .into_iter()
        .map(|d| d.code)
        .collect();
    assert_eq!(codes, [Some(NumberOrString::String("E0201".into()))]);
    assert_eq!(format(9, 4, false), json!([]));
    assert_eq!(format(10, 2, true)[0]["newText"], json!(two));
    // Errors: nothing to do (the squiggles say why).
    ed.change(4, "print(\n");
    ed.diagnostics();
    assert_eq!(format(11, 2, true), json!(null));
    ed.stop();
}

/// Types with `@state` and the open states of a `with` loop (S38): hovers.
#[test]
fn states() {
    let uri = "file:///tmp/valo_states.vl";
    let text = "## A counter.\n@state(keep=2)\ndef counter as\n    n: int = 0\n\n\
                with counter() as c while c.current.n < 3:\n    c->set(n = c.current.n + 1)\n\
                let s: state<counter> = counter()\n";
    let ed = Editor::start();
    let doc = json!({ "uri": uri, "languageId": "valo", "version": 1, "text": text });
    ed.notify(DidOpenTextDocument::METHOD, json!({ "textDocument": doc }));
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    let id = std::cell::Cell::new(10);
    let hover = |line: u32, character: u32| -> String {
        id.set(id.get() + 1);
        ed.request(
            id.get(),
            HoverRequest::METHOD,
            json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        let h = resp.response_result.expect("a result");
        h["contents"]["value"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    // The type: its decorator, its doc, what its states hold.
    let ty = "```valo\n@state(keep=2)\ndef counter as\n    n: int = 0\n```\n\nA counter.\n\n\
              A `@state` type: `counter(…)` makes a state, a `state<counter>`";
    for (line, character) in [(2, 5), (5, 6), (7, 15)] {
        let h = hover(line, character);
        assert!(h.starts_with(ty), "{line}:{character}: {h}");
        assert!(h.contains("the last 3 values"), "{h}");
    }
    // The loop's name for the state: its type and how its `set` works.
    for (line, character) in [(5, 18), (6, 4)] {
        let h = hover(line, character);
        assert!(h.starts_with("```valo\nc: state<counter>\n```"), "{h}");
        assert!(h.contains("An open state of a `with` loop"), "{h}");
    }
    // A plain state is no open state.
    let h = hover(7, 4);
    assert!(h.starts_with("```valo\nlet s: state<counter>"), "{h}");
    assert!(!h.contains("open state"), "{h}");
    ed.stop();
}

/// The modules of phase 11 need nothing of their own in the server: hover
/// shows their headers, natives (`random::int`), methods (`s->to_base64`)
/// and functions written in valo (`http::incoming`, `dom::text`) alike.
#[test]
fn system_modules() {
    let ed = Editor::start();
    ed.open(concat!(
        "import dom\nimport env\nimport http\nimport random\nimport time\n",
        "let n = random::int(1, 6)\n",
        "let b = 'hi'->to_base64()\n",
        "let t = time::parse_iso('2026-12-07')\n",
        "let a = env::args()\n",
        "let d = dom::text('#x', 'y')\n",
        "let s = http::incoming(8080)\n",
    ));
    assert_eq!(ed.diagnostics().diagnostics, Vec::new());
    let hover = |id: i32, line: u32, character: u32| -> String {
        ed.request(
            id,
            HoverRequest::METHOD,
            json!({ "textDocument": { "uri": URI }, "position": { "line": line, "character": character } }),
        );
        let Message::Response(resp) = ed.recv() else {
            panic!("expected a response")
        };
        let v = resp.response_result.expect("a result");
        v["contents"]["value"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    for (i, (line, character, signature)) in [
        (5, 17, "fn random::int(a: int, b: int) -> int"),
        (6, 15, "fn str->to_base64() -> str"),
        (7, 15, "fn time::parse_iso(text: str) -> float ! err"),
        (8, 13, "fn env::args() -> list<str>"),
        (9, 13, "fn dom::text(selector: str, s: str) -> () ! err"),
        (
            10,
            15,
            "fn http::incoming(port: int, host: str = '127.0.0.1') -> state<listener> ! err",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let h = hover(10 + i as i32, line, character);
        assert!(
            h.starts_with(&format!("```valo\n{signature}\n```\n\n")),
            "{h}"
        );
    }
    ed.stop();
}
