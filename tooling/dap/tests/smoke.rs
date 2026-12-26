//! # Smoke test: a debug session as VS Code drives it (`tests/smoke.rs`)
//!
//! Starts the real `valo-dap` binary (Cargo builds it for integration tests
//! and puts its path in `CARGO_BIN_EXE_valo-dap`), then plays the client's
//! part: the same requests, in the same order, that VS Code sends when you
//! press F5. Each test checks the events that come back.
//!
//! To watch a real session's traffic instead, see "Seeing the messages" in
//! `tooling/dap/README.md`.
//!
//! **Textbook chapter:** `docs/impl/13-debugger.md`.

use std::io::{BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};
use valo_dap::protocol::{read_message, write_message};

/// The client's end of a running adapter.
struct Client {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    seq: i64,
    /// Every message received, in order.
    log: Vec<Value>,
}

impl Client {
    fn start() -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_valo-dap"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start valo-dap");
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Client {
            child,
            stdin,
            stdout,
            seq: 0,
            log: Vec::new(),
        }
    }

    fn request(&mut self, command: &str, arguments: Value) {
        self.seq += 1;
        let msg = json!({ "seq": self.seq, "type": "request", "command": command, "arguments": arguments });
        write_message(&mut self.stdin, &msg).unwrap();
        self.stdin.flush().unwrap();
    }

    /// Read until a message matches `pred`; returns it.
    fn wait_for(&mut self, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
        loop {
            let msg = read_message(&mut self.stdout).unwrap().unwrap_or_else(|| {
                panic!(
                    "stream closed while waiting for {what}; got {:#?}",
                    self.log
                )
            });
            self.log.push(msg.clone());
            if pred(&msg) {
                return msg;
            }
        }
    }

    fn response(&mut self, command: &str) -> Value {
        let resp = self.wait_for(command, |m| {
            m["type"] == "response" && m["command"] == command
        });
        // Only a failed launch may open a notification in the editor.
        if resp["success"] == false {
            let shown = &resp["body"]["error"]["showUser"];
            assert_eq!(*shown, command == "launch", "{resp:#}");
        }
        resp
    }

    fn event(&mut self, event: &str) -> Value {
        self.wait_for(event, |m| m["type"] == "event" && m["event"] == event)
    }

    /// All `output` events received so far with this category, concatenated.
    fn output(&self, category: &str) -> String {
        self.log
            .iter()
            .filter(|m| m["event"] == "output" && m["body"]["category"] == category)
            .filter_map(|m| m["body"]["output"].as_str())
            .collect()
    }

    /// `initialize` + `launch`; returns the launch response. After a
    /// successful launch the adapter sends `initialized` (ready for
    /// breakpoints), as VS Code expects.
    fn launch(&mut self, program: &str) -> Value {
        self.launch_with(json!({ "program": program }))
    }

    fn launch_with(&mut self, args: Value) -> Value {
        self.request(
            "initialize",
            json!({ "adapterID": "valo", "linesStartAt1": true }),
        );
        let init = self.response("initialize");
        assert_eq!(init["success"], true);
        assert_eq!(init["body"]["supportsConfigurationDoneRequest"], true);
        self.request("launch", args);
        let launch = self.response("launch");
        if launch["success"] == true {
            self.event("initialized");
        }
        launch
    }

    /// `setBreakpoints` for `file`; returns the verified breakpoints.
    fn breakpoints(&mut self, file: &str, lines: &[u32]) -> Vec<Value> {
        let bps: Vec<Value> = lines.iter().map(|l| json!({ "line": l })).collect();
        self.request(
            "setBreakpoints",
            json!({ "source": { "path": file }, "breakpoints": bps }),
        );
        let resp = self.response("setBreakpoints");
        resp["body"]["breakpoints"].as_array().unwrap().clone()
    }

    /// Wait for `stopped`; check its reason; return the stack as
    /// `(name, line)` pairs, innermost first.
    fn stopped(&mut self, reason: &str) -> Vec<(String, u64)> {
        let ev = self.event("stopped");
        assert_eq!(ev["body"]["reason"], reason, "{ev:#}");
        assert_eq!(ev["body"]["threadId"], 1);
        self.request("stackTrace", json!({ "threadId": 1 }));
        let st = self.response("stackTrace");
        assert_eq!(st["success"], true, "{st:#}");
        st["body"]["stackFrames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                (
                    f["name"].as_str().unwrap().to_string(),
                    f["line"].as_u64().unwrap(),
                )
            })
            .collect()
    }

    /// `next`, `stepIn` or `stepOut`.
    fn step(&mut self, command: &str) {
        self.request(command, json!({ "threadId": 1 }));
        assert_eq!(self.response(command)["success"], true);
    }

    fn resume(&mut self) {
        self.request("continue", json!({ "threadId": 1 }));
        assert_eq!(self.response("continue")["success"], true);
    }

    fn disconnect(mut self) {
        self.request("disconnect", json!({}));
        self.response("disconnect");
        let status = self.child.wait().unwrap();
        assert!(status.success());
    }
}

/// Write a program into Cargo's per-test temporary directory.
fn program(name: &str, text: &str) -> String {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

#[test]
fn runs_a_program_and_shows_its_output() {
    let file = program(
        "dap_ok.vl",
        "fn sq(x: int) -> int = x * x\n\n7 |> sq |> print\nprint(true)\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.request("configurationDone", json!({}));
    c.response("configurationDone");
    let exited = c.event("exited");
    assert_eq!(exited["body"]["exitCode"], 0);
    c.event("terminated");
    assert_eq!(c.output("stdout"), "49\ntrue\n");

    c.request("threads", json!({}));
    assert_eq!(c.response("threads")["body"]["threads"][0]["name"], "main");
    c.disconnect();
}

#[test]
fn tasks_and_commands_run_under_the_debugger() {
    let file = program(
        "dap_tasks.vl",
        "import task\n\nlet t = task::spawn(() => 6 * 7)\nprint(task::wait(t))\n\
         print($(echo hi)?.stdout, end='')\nprint($&(true)->wait()?.code)\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.request("configurationDone", json!({}));
    c.response("configurationDone");
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    c.event("terminated");
    assert_eq!(c.output("stdout"), "42\nhi\n0\n");
    c.disconnect();
}

#[test]
fn runtime_error_goes_to_stderr_with_exit_code_1() {
    let file = program("dap_err.vl", "print(1)\nprint(1 // 0)\n");
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.request("configurationDone", json!({}));
    assert_eq!(c.event("exited")["body"]["exitCode"], 1);
    c.event("terminated");
    assert_eq!(c.output("stdout"), "1\n");
    let err = c.output("stderr");
    assert!(err.contains("error[R"), "stderr was: {err}");
    assert!(err.contains("dap_err.vl:2:"), "stderr was: {err}");
    c.disconnect();
}

#[test]
fn compile_error_fails_the_launch() {
    let file = program("dap_bad.vl", "print(3 *)\n");
    let mut c = Client::start();
    let launch = c.launch(&file);
    assert_eq!(launch["success"], false);
    assert!(c.output("stderr").contains("[E0101]"), "{:#?}", c.log);
    c.disconnect();
}

#[test]
fn missing_program_and_unknown_requests_get_error_responses() {
    let mut c = Client::start();
    let launch = c.launch("/definitely/not/here.vl");
    assert_eq!(launch["success"], false);
    c.request("stepBack", json!({ "threadId": 1 }));
    assert_eq!(c.response("stepBack")["success"], false);
    c.disconnect();
}

/// `fn fact` with its body on lines 2–3 and the call on line 5.
const FACT: &str =
    "fn fact(n: int) -> int\n    if n <= 1: 1\n    else: n * fact(n - 1)\n\nprint(fact(3))\n";

fn names(stack: &[(String, u64)]) -> Vec<(&str, u64)> {
    stack.iter().map(|(n, l)| (n.as_str(), *l)).collect()
}

#[test]
fn breakpoints_stop_and_show_the_call_stack() {
    let file = program("dap_fact.vl", FACT);
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);

    // Line 4 is blank: that breakpoint moves to line 5. Line 99 has no code.
    let bps = c.breakpoints(&file, &[2, 4, 99]);
    assert_eq!(bps[0]["verified"], true);
    assert_eq!(bps[0]["line"], 2);
    assert_eq!(bps[1]["verified"], true);
    assert_eq!(bps[1]["line"], 5);
    assert_eq!(bps[2]["verified"], false);
    // Another file is not part of the program.
    let other = c.breakpoints("/elsewhere/x.vl", &[1]);
    assert_eq!(other[0]["verified"], false);

    c.request("configurationDone", json!({}));
    let stack = c.stopped("breakpoint");
    assert_eq!(names(&stack), [("<main>", 5)]);
    let hit = &c
        .log
        .iter()
        .rev()
        .find(|m| m["event"] == "stopped")
        .unwrap()["body"]["hitBreakpointIds"];
    assert_eq!(hit, &json!([bps[1]["id"]]));

    c.resume();
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("fact", 2), ("<main>", 5)]
    );
    c.resume();
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("fact", 2), ("fact", 3), ("<main>", 5)]
    );

    // Paging: VS Code first asks for a few frames, then for the rest.
    c.request(
        "stackTrace",
        json!({ "threadId": 1, "startFrame": 1, "levels": 1 }),
    );
    let page = c.response("stackTrace");
    assert_eq!(page["body"]["totalFrames"], 3);
    assert_eq!(page["body"]["stackFrames"].as_array().unwrap().len(), 1);
    assert_eq!(page["body"]["stackFrames"][0]["line"], 3);
    assert_eq!(
        page["body"]["stackFrames"][0]["source"]["name"],
        "dap_fact.vl"
    );

    // Removing all breakpoints lets the program finish.
    assert!(c.breakpoints(&file, &[]).is_empty());
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "6\n");

    // Not stopped any more: no stack to show.
    c.request("stackTrace", json!({ "threadId": 1 }));
    assert_eq!(c.response("stackTrace")["success"], false);
    c.disconnect();
}

#[test]
fn tail_calls_show_as_a_label_frame() {
    let file = program(
        "dap_count.vl",
        "fn count(n: int) -> int\n    if n == 0: 0\n    else: count(n - 1)\n\nprint(count(3))\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[2]);
    c.request("configurationDone", json!({}));
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("count", 2), ("<main>", 5)]
    );
    c.resume();
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("count", 2), ("… 1 tail call elided …", 0), ("<main>", 5)]
    );
    // Stop button: the program ends without an error message.
    c.request("terminate", json!({}));
    c.response("terminate");
    assert_eq!(c.event("exited")["body"]["exitCode"], 130);
    c.event("terminated");
    assert_eq!(c.output("stderr"), "");
    c.disconnect();
}

#[test]
fn a_breakpoint_on_a_one_line_loop_stops_every_step() {
    // The call jumps back to the body (A3), past the default on the same line.
    let file = program(
        "dap_one_line.vl",
        "@acc(t = 0)\n\
         fn f(n: int, k: int = 1) -> int = if n == 0 then t else f(n - 1, t=t + n, k=k)\n\
         print(f(2))\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[2]);
    c.request("configurationDone", json!({}));
    // `<main>` defines `f` there.
    assert_eq!(names(&c.stopped("breakpoint")), [("<main>", 2)]);
    c.resume();
    let steps = ["", "… 1 tail call elided …", "… 2 tail calls elided …"];
    for (i, step) in steps.iter().enumerate() {
        let stack = c.stopped("breakpoint");
        match i {
            0 => assert_eq!(names(&stack), [("f", 2), ("<main>", 3)]),
            _ => assert_eq!(names(&stack), [("f", 2), (*step, 0), ("<main>", 3)]),
        }
        // Accumulators are shown like parameters.
        assert_eq!(c.evaluate("t", 0).unwrap(), ["0", "2", "3"][i]);
        c.resume();
    }
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "3\n");
    c.disconnect();
}

#[test]
fn stop_on_entry_then_pause_a_long_run() {
    let file = program(
        "dap_spin.vl",
        "fn spin(n: int) -> int\n    if n == 0: 0\n    else: spin(n - 1)\n\nprint(spin(100000000))\n",
    );
    let mut c = Client::start();
    let launch = c.launch_with(json!({ "program": file, "stopOnEntry": true }));
    assert_eq!(launch["success"], true);
    c.request("configurationDone", json!({}));
    // Line 1: `<main>` defines `spin` first.
    assert_eq!(names(&c.stopped("entry")), [("<main>", 1)]);
    c.resume();
    c.request("pause", json!({ "threadId": 1 }));
    c.response("pause");
    // The pause lands at the next line start: inside `spin`, or (if it
    // arrives very quickly) on line 5 of `<main>` just before the call.
    let stack = c.stopped("pause");
    assert!(
        stack[0].0 == "spin" || names(&stack) == [("<main>", 5)],
        "{stack:?}"
    );
    c.request("terminate", json!({}));
    c.response("terminate");
    assert_eq!(c.event("exited")["body"]["exitCode"], 130);
    c.disconnect();
}

#[test]
fn run_without_debugging_ignores_breakpoints() {
    let file = program("dap_nodebug.vl", FACT);
    let mut c = Client::start();
    let launch = c.launch_with(json!({ "program": file, "noDebug": true }));
    assert_eq!(launch["success"], true);
    c.breakpoints(&file, &[2]);
    c.request("configurationDone", json!({}));
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "6\n");
    assert!(!c.log.iter().any(|m| m["event"] == "stopped"));
    c.disconnect();
}

/// `sq` with a two-line body, called from line 5.
const SQ: &str = "fn sq(x: int) -> int\n    let y = x * x\n    y\n\nlet a = sq(3)\nprint(a)\n";

#[test]
fn step_over_in_and_out() {
    let file = program("dap_sq.vl", SQ);
    let mut c = Client::start();
    let launch = c.launch_with(json!({ "program": file, "stopOnEntry": true }));
    assert_eq!(launch["success"], true);
    // Line 7 is the implicit end of `<main>`: no breakpoint there.
    let bps = c.breakpoints(&file, &[7]);
    assert_eq!(bps[0]["verified"], false);
    c.request("configurationDone", json!({}));
    assert_eq!(names(&c.stopped("entry")), [("<main>", 1)]);

    c.step("next");
    assert_eq!(names(&c.stopped("step")), [("<main>", 5)]);
    c.step("stepIn");
    assert_eq!(names(&c.stopped("step")), [("sq", 2), ("<main>", 5)]);
    c.step("next");
    assert_eq!(names(&c.stopped("step")), [("sq", 3), ("<main>", 5)]);
    // Out of `sq`: the rest of line 5 (storing `a`) runs, then line 6.
    c.step("stepOut");
    assert_eq!(names(&c.stopped("step")), [("<main>", 6)]);
    // `print` is a built-in: nothing to step into. The end of `<main>` is
    // not a stop, so the program finishes.
    c.step("stepIn");
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "9\n");
    c.disconnect();
}

#[test]
fn a_breakpoint_inside_a_stepped_over_call_wins() {
    let file = program("dap_over_bp.vl", FACT);
    let mut c = Client::start();
    let launch = c.launch_with(json!({ "program": file, "stopOnEntry": true }));
    assert_eq!(launch["success"], true);
    c.breakpoints(&file, &[3]);
    c.request("configurationDone", json!({}));
    assert_eq!(names(&c.stopped("entry")), [("<main>", 1)]);
    c.step("next");
    assert_eq!(names(&c.stopped("step")), [("<main>", 5)]);
    // Stepping over `fact(3)` meets the breakpoint in the first call.
    c.step("next");
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("fact", 3), ("<main>", 5)]
    );
    // That stop ended the step; without breakpoints, stepping out of the
    // only `fact` frame on the stack runs to the end of the program.
    c.breakpoints(&file, &[]);
    c.step("stepOut");
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "6\n");
    c.disconnect();
}

#[test]
fn stepping_over_a_tail_call_lands_in_the_callee() {
    let file = program(
        "dap_tail_step.vl",
        "fn count(n: int) -> int\n    if n == 0: 0\n    else: count(n - 1)\n\nprint(count(2))\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[3]);
    c.request("configurationDone", json!({}));
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("count", 3), ("<main>", 5)]
    );
    c.breakpoints(&file, &[]);
    // The tail call replaced the frame: same depth, so `next` stops in it.
    c.step("next");
    assert_eq!(
        names(&c.stopped("step")),
        [("count", 2), ("… 1 tail call elided …", 0), ("<main>", 5)]
    );
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    c.disconnect();
}

/// A global, a defaulted parameter, and a shadowed `let`.
const VARS: &str = "let base = 10\nfn f(a: int, b: int = 2) -> int\n    let x = a + b\n    let x = x * base\n    x\n\nprint(f(1))\n";

impl Client {
    /// `variables` of a reference as `(name, value, type)`.
    fn variables(&mut self, reference: i64) -> Vec<(String, String, String)> {
        self.request("variables", json!({ "variablesReference": reference }));
        let resp = self.response("variables");
        assert_eq!(resp["success"], true, "{resp:#}");
        resp["body"]["variables"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                let s = |k: &str| v[k].as_str().unwrap().to_string();
                (s("name"), s("value"), s("type"))
            })
            .collect()
    }

    /// Hover in frame `frame_id`: `Ok(popover text)`, or `Err(message)` if
    /// the client gets nothing to show.
    fn evaluate(&mut self, expression: &str, frame_id: i64) -> Result<String, String> {
        self.evaluate_with(
            json!({ "expression": expression, "frameId": frame_id, "context": "hover" }),
        )
    }

    /// The same in the Watch view.
    fn watch(&mut self, expression: &str, frame_id: i64) -> Result<String, String> {
        self.evaluate_with(
            json!({ "expression": expression, "frameId": frame_id, "context": "watch" }),
        )
    }

    /// Hover over the text at `line`:`column` of `file`, as VS Code sends it.
    fn hover_at(
        &mut self,
        expression: &str,
        frame_id: i64,
        file: &str,
        (line, column): (u32, u32),
    ) -> Result<String, String> {
        self.evaluate_with(json!({
            "expression": expression, "frameId": frame_id, "context": "hover",
            "source": { "path": file }, "line": line, "column": column,
        }))
    }

    fn evaluate_with(&mut self, args: Value) -> Result<String, String> {
        self.request("evaluate", args);
        let resp = self.response("evaluate");
        if resp["success"] == true {
            Ok(resp["body"]["result"].as_str().unwrap().to_string())
        } else {
            Err(resp["message"].as_str().unwrap().to_string())
        }
    }
}

fn vars(list: &[(String, String, String)]) -> Vec<(&str, &str, &str)> {
    list.iter()
        .map(|(n, v, t)| (n.as_str(), v.as_str(), t.as_str()))
        .collect()
}

#[test]
fn variables_show_locals_and_globals() {
    let file = program("dap_vars.vl", VARS);
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[5]);
    c.request("configurationDone", json!({}));
    assert_eq!(names(&c.stopped("breakpoint")), [("f", 5), ("<main>", 7)]);

    // Frame ids are 0 (f) and 2 (<main>); each has Locals and Globals.
    c.request("scopes", json!({ "frameId": 0 }));
    let scopes = c.response("scopes");
    let refs: Vec<(&str, i64)> = scopes["body"]["scopes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["name"].as_str().unwrap(),
                s["variablesReference"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(refs[0].0, "Locals");
    assert_eq!(refs[1].0, "Globals");

    // The second `x` shadows the first: only one `x` is shown.
    assert_eq!(
        vars(&c.variables(refs[0].1)),
        [("a", "1", "int"), ("b", "2", "int"), ("x", "30", "int")]
    );
    // Top-level bindings, without the built-ins.
    assert_eq!(
        vars(&c.variables(refs[1].1)),
        [("base", "10", "int"), ("f", "<fn f/2>", "function")]
    );
    // `<main>` has no locals (its `let`s are globals).
    c.request("scopes", json!({ "frameId": 2 }));
    let main_locals = c.response("scopes")["body"]["scopes"][0]["variablesReference"]
        .as_i64()
        .unwrap();
    assert!(c.variables(main_locals).is_empty());

    // Hover: names resolve in the frame, then in the globals.
    assert_eq!(c.evaluate("x", 0), Ok("30".to_string()));
    assert_eq!(c.evaluate("base", 0), Ok("10".to_string()));
    assert_eq!(
        c.evaluate("a", 2),
        Ok("`a` is a variable of `f`: select `f` in the Call Stack to see it".to_string())
    );

    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "30\n");
    // Not stopped: nothing to show.
    c.request("variables", json!({ "variablesReference": 1 }));
    assert_eq!(c.response("variables")["success"], false);
    c.disconnect();
}

/// A lambda capturing `a` from `outer` (M6).
const CLOSURE: &str =
    "fn outer(a: int) -> int\n    let f = c =>\n        a + c\n    f(1) + 0\n\nprint(outer(10))\n";

#[test]
fn closures_show_their_captures() {
    let file = program("dap_closure.vl", CLOSURE);
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[3]);
    c.request("configurationDone", json!({}));
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("f", 3), ("outer", 4), ("<main>", 6)]
    );
    c.request("scopes", json!({ "frameId": 0 }));
    let scopes = c.response("scopes")["body"]["scopes"].clone();
    let refs: Vec<(&str, i64)> = scopes
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["name"].as_str().unwrap(),
                s["variablesReference"].as_i64().unwrap(),
            )
        })
        .collect();
    let names: Vec<&str> = refs.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, ["Locals", "Closure", "Globals"]);
    assert_eq!(vars(&c.variables(refs[0].1)), [("c", "1", "int")]);
    assert_eq!(vars(&c.variables(refs[1].1)), [("a", "10", "int")]);
    // Hover finds captured names too.
    assert_eq!(c.evaluate("a", 0), Ok("10".to_string()));
    // `outer` captures nothing: no Closure scope.
    c.request("scopes", json!({ "frameId": 2 }));
    let outer = c.response("scopes")["body"]["scopes"].clone();
    assert_eq!(outer.as_array().unwrap().len(), 2);
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "11\n");
    c.disconnect();
}

#[test]
fn strings_show_quoted() {
    let file = program("dap_str.vl", "let s = 'a\\tb'\nprint(s)\n");
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[2]);
    c.request("configurationDone", json!({}));
    c.stopped("breakpoint");
    assert_eq!(vars(&c.variables(1)), [("s", "'a\\tb'", "str")]);
    assert_eq!(c.evaluate("s", 0), Ok("'a\\tb'".to_string()));
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "a\tb\n");
    c.disconnect();
}

#[test]
fn locals_appear_as_their_lines_run() {
    let file = program("dap_vars_step.vl", VARS);
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[7]);
    c.request("configurationDone", json!({}));
    c.stopped("breakpoint");
    // Into `f`: it stops in the prologue (the header line), before the
    // default of `b` is computed; `x` does not exist yet.
    c.step("stepIn");
    assert_eq!(names(&c.stopped("step")), [("f", 2), ("<main>", 7)]);
    assert_eq!(
        vars(&c.variables(2)),
        [
            ("a", "1", "int"),
            ("b", "(default not computed yet)", "<missing>")
        ]
    );
    c.step("next");
    assert_eq!(names(&c.stopped("step")), [("f", 3), ("<main>", 7)]);
    assert_eq!(vars(&c.variables(2)).len(), 2);
    c.step("next");
    c.stopped("step");
    assert_eq!(vars(&c.variables(2))[2], ("x", "3", "int"));
    c.step("next");
    c.stopped("step");
    assert_eq!(vars(&c.variables(2))[2], ("x", "30", "int"));
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    c.disconnect();
}

impl Client {
    /// `setExceptionBreakpoints` with the given filters.
    fn exception_filters(&mut self, filters: &[&str]) {
        self.request("setExceptionBreakpoints", json!({ "filters": filters }));
        assert_eq!(self.response("setExceptionBreakpoints")["success"], true);
    }
}

const DIV: &str = "fn div(a: int, b: int) -> int\n    let q = a // b\n    q\n\nprint(div(7, 0))\n";

#[test]
fn stops_at_a_runtime_error_with_frames_and_variables_intact() {
    let file = program("dap_div.vl", DIV);
    let mut c = Client::start();
    let init = {
        c.request("initialize", json!({ "adapterID": "valo" }));
        c.response("initialize")
    };
    let filters: Vec<&str> = init["body"]["exceptionBreakpointFilters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["filter"].as_str().unwrap())
        .collect();
    assert_eq!(filters, ["runtime", "assert"]);
    c.request("launch", json!({ "program": file }));
    assert_eq!(c.response("launch")["success"], true);
    c.event("initialized");
    c.exception_filters(&["runtime"]);
    c.request("configurationDone", json!({}));

    // Stopped *on* the failing line, inside `div`, before unwinding.
    let ev = c.wait_for("stopped", |m| m["event"] == "stopped");
    assert_eq!(ev["body"]["reason"], "exception");
    assert!(
        ev["body"]["text"]
            .as_str()
            .unwrap()
            .contains("division by zero")
    );
    c.request("stackTrace", json!({ "threadId": 1 }));
    let st = c.response("stackTrace");
    let frames = st["body"]["stackFrames"].as_array().unwrap();
    assert_eq!(
        (frames[0]["name"].as_str(), frames[0]["line"].as_u64()),
        (Some("div"), Some(2))
    );
    assert_eq!(frames[1]["line"], 5);
    // `q` is not set yet: its `let` is the line that failed.
    assert_eq!(
        vars(&c.variables(2)),
        [("a", "7", "int"), ("b", "0", "int")]
    );

    c.request("exceptionInfo", json!({ "threadId": 1 }));
    let info = c.response("exceptionInfo");
    assert_eq!(info["body"]["exceptionId"], "R0102");
    assert_eq!(info["body"]["breakMode"], "unhandled");
    assert!(
        info["body"]["description"]
            .as_str()
            .unwrap()
            .contains("division by zero")
    );

    // Continuing lets the error end the program, as `valo FILE` would.
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 1);
    assert!(c.output("stderr").contains("error[R0102]"));
    c.request("exceptionInfo", json!({ "threadId": 1 }));
    assert_eq!(c.response("exceptionInfo")["success"], false);
    c.disconnect();
}

#[test]
fn failed_asserts_have_their_own_filter() {
    let src = "let a = 2\nassert a + a == 5\n";
    // Only "runtime" ticked: the failed assert does not stop.
    let file = program("dap_assert_off.vl", src);
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.exception_filters(&["runtime"]);
    c.request("configurationDone", json!({}));
    assert_eq!(c.event("exited")["body"]["exitCode"], 1);
    assert!(!c.log.iter().any(|m| m["event"] == "stopped"));
    c.disconnect();

    // "assert" ticked: it stops, quoting the assertion and both sides.
    let file = program("dap_assert_on.vl", src);
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.exception_filters(&["assert"]);
    c.request("configurationDone", json!({}));
    assert_eq!(names(&c.stopped("exception")), [("<main>", 2)]);
    c.request("exceptionInfo", json!({ "threadId": 1 }));
    let info = c.response("exceptionInfo");
    assert_eq!(info["body"]["exceptionId"], "R0701");
    assert_eq!(
        info["body"]["description"],
        "assertion failed: a + a == 5\nleft: 4\nright: 5"
    );
    // Stop button at an error: the run ends, the error is still reported.
    c.request("terminate", json!({}));
    c.response("terminate");
    assert_eq!(c.event("exited")["body"]["exitCode"], 1);
    c.disconnect();
}

#[test]
fn stack_overflow_stops_and_pages_its_frames() {
    let file = program(
        "dap_overflow.vl",
        "fn f(n: int) -> int = 1 + f(n - 1)\n\nprint(f(0))\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.exception_filters(&["runtime"]);
    c.request("configurationDone", json!({}));
    let ev = c.wait_for("stopped", |m| m["event"] == "stopped");
    assert_eq!(ev["body"]["reason"], "exception");
    // VS Code asks for the first 20 frames, then more on demand.
    c.request(
        "stackTrace",
        json!({ "threadId": 1, "startFrame": 0, "levels": 20 }),
    );
    let st = c.response("stackTrace");
    assert_eq!(st["body"]["stackFrames"].as_array().unwrap().len(), 20);
    assert!(st["body"]["totalFrames"].as_u64().unwrap() > 100_000);
    c.request("exceptionInfo", json!({ "threadId": 1 }));
    assert_eq!(c.response("exceptionInfo")["body"]["exceptionId"], "R0301");
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 1);
    c.disconnect();
}

/// M8: a callback run by `map` shows `<native map>` between it and its
/// caller, and lists expand into their elements.
#[test]
fn callbacks_and_lists() {
    let file = program(
        "dap_lists.vl",
        "let xs = [[1, 2], [3]]\nlet f = x =>\n    len(x)\nprint(map(xs, f))\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[3]);
    c.request("configurationDone", json!({}));
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("f", 3), ("<native map>", 0), ("<main>", 4)]
    );
    // Globals: `xs` can be expanded, its elements too.
    c.request("variables", json!({ "variablesReference": 1 }));
    let globals = c.response("variables")["body"]["variables"].clone();
    let xs = &globals[0];
    assert_eq!(
        (xs["name"].as_str(), xs["value"].as_str()),
        (Some("xs"), Some("[[1, 2], [3]]"))
    );
    let xs_ref = xs["variablesReference"].as_i64().unwrap();
    assert!(xs_ref > 0);
    assert_eq!(
        vars(&c.variables(xs_ref)),
        [("[0]", "[1, 2]", "list"), ("[1]", "[3]", "list")]
    );
    // The lambda's parameter is the first element.
    assert_eq!(c.evaluate("x", 0), Ok("[1, 2]".to_string()));
    c.request("continue", json!({ "threadId": 1 }));
    c.response("continue");
    c.stopped("breakpoint");
    c.breakpoints(&file, &[]);
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "[2, 1]\n");
    c.disconnect();
}

/// C0: tuples and dicts expand, dicts by key.
#[test]
fn tuples_and_dicts_expand() {
    let file = program(
        "dap_dicts.vl",
        "let d = {'host': 'nas', 1: (2, {})}\nlet e = {}\nprint(d.host)\n\
         def point as\n    x: int\n    y: int = 0\nlet p = point(x=1)\nprint(p)\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[3]);
    c.request("configurationDone", json!({}));
    c.stopped("breakpoint");
    c.request("variables", json!({ "variablesReference": 1 }));
    let globals = c.response("variables")["body"]["variables"].clone();
    assert_eq!(globals[1]["variablesReference"], 0);
    let d = globals[0]["variablesReference"].as_i64().unwrap();
    assert_eq!(
        vars(&c.variables(d)),
        [("['host']", "'nas'", "str"), ("[1]", "(2, {})", "tuple")]
    );
    // C1: the fields of a record; the parameters of its constructor.
    c.breakpoints(&file, &[6, 8]);
    c.request("continue", json!({ "threadId": 1 }));
    c.response("continue");
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("point", 6), ("<main>", 7)]
    );
    assert_eq!(c.evaluate("x", 0), Ok("1".to_string()));
    c.request("continue", json!({ "threadId": 1 }));
    c.response("continue");
    c.stopped("breakpoint");
    c.request("variables", json!({ "variablesReference": 1 }));
    let globals = c.response("variables")["body"]["variables"].clone();
    let p = globals
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == "p")
        .unwrap();
    assert_eq!(p["value"], "point(x=1, y=0)");
    assert_eq!(p["type"], "point");
    let p = p["variablesReference"].as_i64().unwrap();
    assert_eq!(
        vars(&c.variables(p)),
        [("x", "1", "int"), ("y", "0", "int")]
    );
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    c.disconnect();
}

/// C2: `self` is a local of a method; methods are not listed as globals; a
/// class expands into what it wraps.
#[test]
fn methods_can_be_debugged() {
    let file = program(
        "dap_methods.vl",
        "def ids as list<int>\n    fn top(n: int) -> int\n        let r = self[n]\n        r\n\
         let i = ids([7, 8])\nprint(i->top(1))\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[4]);
    c.request("configurationDone", json!({}));
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("ids->top", 4), ("<main>", 6)]
    );
    assert_eq!(c.evaluate("self", 0), Ok("ids([7, 8])".to_string()));
    c.request("variables", json!({ "variablesReference": 1 }));
    let globals = c.response("variables")["body"]["variables"].clone();
    let globals = globals.as_array().unwrap();
    let shown: Vec<&str> = globals
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(shown, ["ids", "i"]);
    let i = globals[1]["variablesReference"].as_i64().unwrap();
    assert_eq!(vars(&c.variables(i)), [("value", "[7, 8]", "list")]);
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "8\n");
    c.disconnect();
}

/// Breakpoints, stepping and variables in an imported file (I3).
#[test]
fn imported_modules_can_be_debugged() {
    let lib = program(
        "dap_mod_lib.vl",
        "let factor = 3\npub fn scale(n: int) -> int\n    let r = n * factor\n    r\n",
    );
    let main = program(
        "dap_mod_main.vl",
        "import ./dap_mod_lib as lib\n\nlet factor = 10\nprint(lib::scale(factor))\n",
    );
    let mut c = Client::start();
    let launch = c.launch_with(json!({ "program": main, "stopOnEntry": true }));
    assert_eq!(launch["success"], true, "{launch:#}");
    let bps = c.breakpoints(&lib, &[4]);
    assert_eq!(bps[0]["verified"], true);
    c.request("configurationDone", json!({}));
    // The module has run already; the entry is the main file's first line.
    assert_eq!(names(&c.stopped("entry")), [("<main>", 3)]);
    c.resume();
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("dap_mod_lib::scale", 4), ("<main>", 4)]
    );
    // A name means the module's own global there, and main's in main.
    assert_eq!(c.evaluate("r", 0), Ok("30".to_string()));
    assert_eq!(c.evaluate("factor", 0), Ok("3".to_string()));
    assert_eq!(c.evaluate("factor", 2), Ok("10".to_string()));
    assert_eq!(c.evaluate("dap_mod_lib::factor", 2), Ok("3".to_string()));
    // Nor do the Globals mix them up (inline values look names up there).
    for (frame, value) in [(0, "3"), (2, "10")] {
        c.request("scopes", json!({ "frameId": frame }));
        let scopes = c.response("scopes")["body"]["scopes"].clone();
        let globals = scopes.as_array().unwrap().last().unwrap().clone();
        assert_eq!(globals["name"], "Globals");
        let shown = c.variables(globals["variablesReference"].as_i64().unwrap());
        let factors: Vec<&str> = shown
            .iter()
            .filter(|(name, ..)| name == "factor")
            .map(|(_, value, _)| value.as_str())
            .collect();
        assert_eq!(factors, [value], "frame {frame}");
        // The file's own come first.
        assert!(!shown[0].0.contains("::"), "{shown:?}");
    }
    c.request("stackTrace", json!({ "threadId": 1 }));
    let frames = c.response("stackTrace")["body"]["stackFrames"].clone();
    assert_eq!(frames[0]["source"]["name"], "dap_mod_lib.vl");
    assert_eq!(frames[1]["source"]["name"], "dap_mod_main.vl");
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "30\n");
    c.disconnect();
}

/// `import name` finds `libs/name.vl` next to the program (S35); there is no
/// terminal, but the environment.
#[test]
fn libraries_and_no_terminal() {
    std::fs::create_dir_all(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("libs")).unwrap();
    program("libs/dap_library.vl", "pub let x = 3\n");
    let main = program(
        "dap_uses_library.vl",
        "import dap_library\nimport env\nimport tty\nprint(dap_library::x)\n\
         print(env::get('CARGO_PKG_NAME'))\nprint(tty::input())\n\
         print(is_err(tty::raw(() => tty::read_key())))\n",
    );
    let mut c = Client::start();
    let launch = c.launch(&main);
    assert_eq!(launch["success"], true, "{launch:#}");
    c.request("configurationDone", json!({}));
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "3\nvalo-dap\nfalse\ntrue\n");
    c.disconnect();
}

/// Stepping into an overloaded call lands in the member; the dispatcher is
/// not a place to stop (O1).
#[test]
fn step_into_an_overload() {
    let file = program(
        "dap_overload.vl",
        "fn add(a: int, b: int) -> int\n    let r = a + b\n    r\n\
         overload fn add(a: str, b: str) -> str\n    let r = a + b\n    r\n\
         print(add('x', 'y'))\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[7]);
    c.request("configurationDone", json!({}));
    assert_eq!(names(&c.stopped("breakpoint")), [("<main>", 7)]);
    c.step("stepIn");
    assert_eq!(names(&c.stopped("step")), [("add", 5), ("<main>", 7)]);
    // Only the family is a global; no hidden ones.
    let globals = c.variables(1);
    assert_eq!(vars(&globals), [("add", "<fn add/2>", "function")]);
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "xy\n");
    c.disconnect();
}

/// Arms are places to stop, and their names are locals (O2).
#[test]
fn match_arms_can_be_debugged() {
    let file = program(
        "dap_match.vl",
        "fn f(r: any) -> int\n    match r:\n        0 ~> 0\n        ok(n) ~>\n            let k = n + 1\n            k\n        _ ~> 1\n\nprint(f(ok(5)))\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[3, 6]);
    c.request("configurationDone", json!({}));
    assert_eq!(names(&c.stopped("breakpoint")), [("f", 3), ("<main>", 9)]);
    c.step("next");
    assert_eq!(names(&c.stopped("step")), [("f", 4), ("<main>", 9)]);
    c.resume();
    assert_eq!(names(&c.stopped("breakpoint")), [("f", 6), ("<main>", 9)]);
    c.request("scopes", json!({ "frameId": 0 }));
    let locals = c.response("scopes")["body"]["scopes"][0]["variablesReference"]
        .as_i64()
        .unwrap();
    assert_eq!(
        vars(&c.variables(locals)),
        [
            ("r", "ok(5)", "result"),
            ("n", "5", "int"),
            ("k", "6", "int")
        ]
    );
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    c.disconnect();
}

/// The code of a standard module is in the stack, but not a place to stop (C4).
#[test]
fn standard_modules_are_stepped_over() {
    let file = program(
        "dap_std.vl",
        "import json\n\nlet j = json::new('\\{\"a\": 1\\}')?\nlet k = j->prune((_, v) =>\n    int::is(v)\n)\nprint(k)\n",
    );
    let mut c = Client::start();
    let launch = c.launch_with(json!({ "program": file, "stopOnEntry": true }));
    assert_eq!(launch["success"], true, "{launch:#}");
    c.breakpoints(&file, &[5]);
    c.request("configurationDone", json!({}));
    assert_eq!(names(&c.stopped("entry")), [("<main>", 3)]);
    c.step("stepIn");
    assert_eq!(names(&c.stopped("step")), [("<main>", 4)]);
    // The callback is the program's own code, called by the module's.
    c.step("stepIn");
    let stack = c.stopped("breakpoint");
    let stack = names(&stack);
    assert!(
        stack[0].0.starts_with("<lambda@4:") && stack[0].1 == 5,
        "{stack:?}"
    );
    assert!(stack.iter().any(|(n, _)| *n == "json->prune"), "{stack:?}");
    c.request("stackTrace", json!({ "threadId": 1 }));
    let frames = c.response("stackTrace")["body"]["stackFrames"].clone();
    let prune = frames
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "json->prune");
    let source = &prune.unwrap()["source"];
    assert_eq!(source["name"], "<std>/json.vl");
    assert!(source["path"].is_null());
    // The client asks for its text.
    let reference = source["sourceReference"].as_i64().unwrap();
    let ask = json!({ "sourceReference": reference, "source": source });
    c.request("source", ask);
    let text = c.response("source")["body"]["content"].clone();
    assert!(text.as_str().unwrap().contains("prune"), "{text}");
    c.request("source", json!({ "sourceReference": 99 }));
    assert_eq!(c.response("source")["success"], false);
    c.request(
        "setBreakpoints",
        json!({ "source": source, "breakpoints": [{ "line": 5 }] }),
    );
    let bps = c.response("setBreakpoints")["body"]["breakpoints"].clone();
    assert_eq!(bps[0]["verified"], false);
    assert!(
        bps[0]["message"]
            .as_str()
            .unwrap()
            .contains("standard modules")
    );
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "{}\n");
    c.disconnect();
}

const LOOP: &str = "@state(keep=1)\ndef counter as\n    n: int = 0\n\n\
                    with counter() as c while c.current.n < 2:\n    c->set(n = c.current.n + 1)\n    print(c.current.n)\n";

/// A paused `with` loop (S38): its states in Locals, and a Loop scope with
/// the frame, the open states and what waits for the end of the frame.
#[test]
fn loops_show_their_states() {
    let file = program("dap_loop.vl", LOOP);
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[7]);
    c.request("configurationDone", json!({}));
    c.stopped("breakpoint");
    c.request("scopes", json!({ "frameId": 0 }));
    let scopes = c.response("scopes")["body"]["scopes"].clone();
    let refs: Vec<(String, i64)> = scopes
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["name"].as_str().unwrap().to_string(),
                s["variablesReference"].as_i64().unwrap(),
            )
        })
        .collect();
    let names: Vec<&str> = refs.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["Locals", "Loop", "Globals"]);
    let state = "state(counter(n=0))";
    assert_eq!(
        vars(&c.variables(refs[0].1)),
        [("c", state, "state<counter>")]
    );
    assert_eq!(
        vars(&c.variables(refs[1].1)),
        [
            ("frame", "0", "int"),
            ("counter", state, "state<counter>"),
            ("queued changes", "1", "int"),
            ("deferred", "0", "int"),
            ("child loops", "0", "int"),
        ]
    );
    // Frame 1: the state expands into its value, the one before and the
    // stack, newest first.
    c.resume();
    c.stopped("breakpoint");
    c.request("variables", json!({ "variablesReference": refs[0].1 }));
    let locals = c.response("variables")["body"]["variables"].clone();
    let expand = locals[0]["variablesReference"].as_i64().unwrap();
    assert_eq!(
        vars(&c.variables(expand)),
        [
            ("current", "counter(n=1)", "counter"),
            ("previous", "counter(n=0)", "counter"),
            ("stack", "[counter(n=1), counter(n=0)]", "list"),
        ]
    );
    assert_eq!(vars(&c.variables(refs[1].1))[0], ("frame", "1", "int"));
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "0\n1\n");
    c.disconnect();
}

/// What hovers over names that have no value get: a reason in the popover if
/// it is a variable, else nothing (the client then shows the type).
#[test]
fn hovers_explain_missing_values() {
    let text = "let late = 5\n\
                fn outer(a: int, b: int) -> int\n    let f = c =>\n        a + c\n    let x = f(b)\n    x + 1\n\n\
                fn other(a: int) -> int = a + 1\n\n\
                print(outer(10, 20) + other(1))\nlet later = 6\n";
    let file = program("dap_hover.vl", text);
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[4, 5]);
    c.request("configurationDone", json!({}));

    // In `outer`, before `f` runs.
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("outer", 5), ("<main>", 10)]
    );
    let ok = |s: &str| Ok(s.to_string());
    assert_eq!(c.evaluate("x", 0), ok("`x` has no value yet"));
    assert_eq!(c.evaluate("later", 0), ok("`later` has no value yet"));
    let not_running = "`c` is a variable of `f`, which is not running";
    assert_eq!(c.evaluate("c", 0), ok(not_running));
    assert_eq!(c.hover_at("c", 0, &file, (4, 13)), ok(not_running));
    // `a` is a parameter of both fns: the place decides which one is meant.
    assert_eq!(c.hover_at("a", 0, &file, (4, 9)), ok("10"));
    assert_eq!(
        c.hover_at("a", 0, &file, (8, 27)),
        ok("`a` is a variable of `other`, which is not running")
    );
    assert_eq!(c.hover_at("late", 0, &file, (1, 5)), ok("5"));
    // In the Watch view the same is an error of that row.
    assert_eq!(c.watch("x", 0), Err("`x` has no value yet".to_string()));
    assert_eq!(c.watch("a", 0), ok("10"));
    // Not variables: no popover from the debugger.
    for text in ["if", "x + 1", "f(1)", "nothing", "int", "print", "", "# a"] {
        assert!(c.evaluate(text, 0).is_err(), "{text}");
    }

    // In `f`: `b` of `outer` is not captured.
    c.resume();
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [("f", 4), ("outer", 5), ("<main>", 10)]
    );
    assert_eq!(c.evaluate("c", 0), ok("20"));
    assert_eq!(c.evaluate("a", 0), ok("10"));
    assert_eq!(
        c.evaluate("b", 0),
        ok("`b` is not captured by `f`: select `outer` in the Call Stack to see it")
    );
    assert_eq!(c.evaluate("b", 2), ok("20"));
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    // The program is gone: still quiet (checked in `response`).
    assert!(c.evaluate("a", 0).is_err());
    c.disconnect();
}

/// Fields and indexes can be read in a hover and in the Watch view.
#[test]
fn paths_can_be_evaluated() {
    let file = program(
        "dap_paths.vl",
        "def point as\n    x: int\n    tags: list<str>\n\
         let i = 1\nlet p = point(x=7, tags=['a', 'b'])\nlet d = {'host': p, 'n': 2}\nprint(d.n)\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[7]);
    c.request("configurationDone", json!({}));
    c.stopped("breakpoint");
    for (path, value) in [
        ("p.x", "7"),
        ("p.tags[0]", "'a'"),
        ("p.tags[i]", "'b'"),
        ("d['host'].tags", "['a', 'b']"),
        ("d.host.x", "7"),
    ] {
        assert_eq!(c.evaluate(path, 0), Ok(value.to_string()), "{path}");
    }
    let why = c.evaluate("p.tags[5]", 0).unwrap();
    assert!(why.contains("out of range"), "{why}");
    assert!(c.watch("p.y", 0).unwrap_err().contains('y'));
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    c.disconnect();
}

/// `variables` of what `expression` expands to, as `(name, value)`.
fn expand(c: &mut Client, expression: &str, frame_id: i64) -> Vec<(String, String)> {
    c.request(
        "evaluate",
        json!({ "expression": expression, "frameId": frame_id, "context": "watch" }),
    );
    let reference = c.response("evaluate")["body"]["variablesReference"]
        .as_i64()
        .unwrap();
    c.request("variables", json!({ "variablesReference": reference }));
    let rows = c.response("variables")["body"]["variables"].clone();
    let text = |v: &Value| v.as_str().unwrap().to_string();
    let rows = rows.as_array().unwrap().iter();
    rows.map(|r| (text(&r["name"]), text(&r["value"])))
        .collect()
}

fn pairs(rows: &[(String, String)]) -> Vec<(&str, &str)> {
    rows.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect()
}

/// A function value shows its header, its place and what it captured.
#[test]
fn functions_can_be_inspected() {
    let text = "fn add(a: int, b: int, by: int = 1) -> int = (a + b) * by\n\n\
                fn outer(a: int) -> int\n\
                \x20   fn go(n: int) -> int\n\
                \x20       if n == 0: a\n\
                \x20       else: 1 + go(n - 1)\n\
                \x20   let f = c =>\n\
                \x20       go(c) + 1\n\
                \x20   let g = add(a, _)\n\
                \x20   print(map([1], x =>\n\
                \x20       f(x) + g(x)\n\
                \x20   ))\n\
                \x20   f(1)\n\n\
                print(outer(10))\n";
    let file = program("dap_functions.vl", text);
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints(&file, &[5, 11]);
    c.request("configurationDone", json!({}));

    // The callback has no name: the stack says which fn it is in.
    assert_eq!(
        names(&c.stopped("breakpoint")),
        [
            ("<lambda@10:20> in outer", 11),
            ("<native map>", 0),
            ("outer", 10),
            ("<main>", 15)
        ]
    );
    let f = expand(&mut c, "f", 0);
    assert_eq!(
        pairs(&f),
        [
            ("signature", "c => …"),
            ("defined at", "dap_functions.vl:7:13"),
            ("go", "<fn go/1>"),
        ]
    );
    let g = expand(&mut c, "g", 0);
    assert_eq!(
        pairs(&g),
        [
            ("signature", "add(a, _)"),
            ("defined at", "dap_functions.vl:9:13"),
            ("fixed argument 1", "10"),
        ]
    );
    let go = expand(&mut c, "go", 2);
    assert_eq!(
        pairs(&go),
        [
            ("signature", "go(n: int) -> int"),
            ("defined at", "dap_functions.vl:4:8"),
            ("a", "10"),
        ]
    );
    let add = expand(&mut c, "add", 0);
    assert_eq!(add[0].1, "add(a: int, b: int, by: int = …) -> int");

    // The link to the definition.
    c.request("evaluate", json!({ "expression": "f", "frameId": 0 }));
    let link = c.response("evaluate")["body"]["valueLocationReference"].clone();
    c.request("locations", json!({ "locationReference": link }));
    let place = c.response("locations")["body"].clone();
    assert_eq!((&place["line"], &place["column"]), (&json!(7), &json!(13)));
    assert_eq!(place["source"]["name"], "dap_functions.vl");
    c.request("locations", json!({ "locationReference": 999_999 }));
    assert_eq!(c.response("locations")["success"], false);

    // A local fn knows itself, although it does not capture itself.
    c.resume();
    assert_eq!(c.stopped("breakpoint")[0], ("go".to_string(), 5));
    assert_eq!(c.evaluate("go", 0), Ok("<fn go/1>".to_string()));
    c.breakpoints(&file, &[]);
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    c.disconnect();
}

/// An `err` shows its history, and a stop at an error the whole trace.
#[test]
fn errors_show_where_they_come_from() {
    let text = "fn load(n: int) -> int ! err\n\
                \x20   err('no {n}')\n\n\
                fn start() -> int ! err\n\
                \x20   context(load(3), 'starting')?\n\n\
                let good = ok([1])\n\
                let r = start()\n\
                print(is_err(r))\n\
                map([1], x => r?)\n\
                r?\n";
    let file = program("dap_err_trail.vl", text);
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.exception_filters(&["runtime", "assert"]);
    c.breakpoints(&file, &[9]);
    c.request("configurationDone", json!({}));
    c.stopped("breakpoint");
    assert_eq!(pairs(&expand(&mut c, "good", 0)), [("value", "[1]")]);
    let r = expand(&mut c, "r", 0);
    assert_eq!(
        pairs(&r),
        [
            ("error", "'no 3'"),
            ("context", "starting"),
            ("origin", "load at dap_err_trail.vl:2:5"),
            ("propagated by ?", "start at dap_err_trail.vl:5:5"),
        ]
    );
    c.resume();
    c.stopped("exception");
    c.request("exceptionInfo", json!({ "threadId": 1 }));
    let info = c.response("exceptionInfo")["body"].clone();
    let trace = info["details"]["stackTrace"].as_str().unwrap().to_string();
    assert!(trace.contains("origin: load at"), "{trace}");
    assert!(trace.contains("propagated by `?` in:"), "{trace}");
    assert!(trace.contains("stack trace (most recent call first):"));
    let said = info["description"].as_str().unwrap();
    assert!(said.contains("context: starting"), "{said}");
    // The same words as at the end of the run (`valo FILE`).
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 1);
    let stderr = c.output("stderr");
    assert!(
        stderr.ends_with(trace.split_once("stack trace").unwrap().1),
        "{stderr}\n---\n{trace}"
    );
    c.disconnect();
}

/// An error in a task ends the program where it is waited for; the trace
/// shows the task's own frames first.
#[test]
fn errors_of_tasks_keep_their_frames() {
    let file = program(
        "dap_task_err.vl",
        "import task\n\nfn boom(n: int) -> int\n    1 // n\n\nlet t = task::spawn(() => boom(0))\nprint(task::wait(t))\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.exception_filters(&["runtime"]);
    c.request("configurationDone", json!({}));
    assert_eq!(
        names(&c.stopped("exception")),
        [("task::wait", 21), ("<main>", 7)]
    );
    c.request("exceptionInfo", json!({ "threadId": 1 }));
    let info = c.response("exceptionInfo")["body"].clone();
    let trace = info["details"]["stackTrace"].as_str().unwrap();
    let (boom, main) = (trace.find(": boom "), trace.find("<main>"));
    assert!(boom.is_some() && boom < main, "{trace}");
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 1);
    c.disconnect();
}

impl Client {
    /// `setBreakpoints` with everything a breakpoint can have.
    fn breakpoints_with(&mut self, file: &str, list: Value) -> Vec<Value> {
        self.request(
            "setBreakpoints",
            json!({ "source": { "path": file }, "breakpoints": list }),
        );
        let r = self.response("setBreakpoints");
        r["body"]["breakpoints"].as_array().unwrap().clone()
    }
}

/// A logpoint writes and goes on: it neither stops nor ends a step.
#[test]
fn logpoints_write_and_never_stop() {
    let file = program(
        "dap_logpoints.vl",
        "fn double(n: int) -> int\n    let r = n * 2\n    r\n\n\
         let xs = ['a', 'b']\nlet y = double(4)\nprint(y)\n",
    );
    let mut c = Client::start();
    let launch = c.launch_with(json!({ "program": file, "stopOnEntry": true }));
    assert_eq!(launch["success"], true, "{launch:#}");
    let bps = c.breakpoints_with(
        &file,
        json!([
            { "line": 3, "logMessage": "n = {n}, r = {r}, {xs[0]} {xs} \\{x} {xs[7]} {nope}" },
            { "line": 7, "logMessage": "{n + 1}" },
            { "line": 7, "condition": "y > 3" },
        ]),
    );
    assert_eq!(bps[0]["verified"], true, "{bps:#?}");
    for bad in &bps[1..] {
        assert_eq!(bad["verified"], false);
        assert!(bad["message"].is_string(), "{bad:#}");
    }
    c.request("configurationDone", json!({}));
    c.stopped("entry");
    c.step("next");
    assert_eq!(names(&c.stopped("step")), [("<main>", 5)]);
    c.step("next");
    assert_eq!(names(&c.stopped("step")), [("<main>", 6)]);
    // Over the call, with the logpoint inside.
    c.step("next");
    assert_eq!(names(&c.stopped("step")), [("<main>", 7)]);
    let log = c.output("console");
    assert!(log.starts_with("n = 4, r = 8, a ['a', 'b'] {x} {"), "{log}");
    assert_eq!(log.lines().count(), 1, "{log}");
    let event = c.log.iter().find(|m| m["body"]["category"] == "console");
    let event = event.unwrap();
    assert_eq!(event["body"]["line"], 3);
    assert_eq!(event["body"]["source"]["path"], file.as_str());
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("stdout"), "8\n");
    c.disconnect();
}

/// Hit counts, for breakpoints and logpoints. Sending a breakpoint again
/// (the client does when any other in the file changes) keeps its count.
#[test]
fn hit_counts_choose_the_visits() {
    let file = program(
        "dap_hit_counts.vl",
        "fn f(n: int) -> int\n    let r = n * 2\n    r\n\n\
         print(f(1) + f(2) + f(3) + f(4) + f(5) + f(6) + f(7) + f(8) + f(9))\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    let list = json!([
        { "line": 2, "hitCondition": "% 4" },
        { "line": 3, "hitCondition": "> 7", "logMessage": "r {r}" },
        { "line": 5, "hitCondition": "often" },
    ]);
    let bps = c.breakpoints_with(&file, list.clone());
    assert_eq!(bps[0]["verified"], true, "{bps:#?}");
    assert_eq!(bps[2]["verified"], false, "{bps:#?}");
    c.request("configurationDone", json!({}));
    c.stopped("breakpoint");
    assert_eq!(c.evaluate("n", 0), Ok("4".to_string()));
    let again = c.breakpoints_with(&file, list);
    assert_eq!(again[0]["id"], bps[0]["id"]);
    c.resume();
    c.stopped("breakpoint");
    assert_eq!(c.evaluate("n", 0), Ok("8".to_string()));
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("console"), "r 16\nr 18\n");
    c.disconnect();
}

/// Long values are cut, big ones come in pages, and every part says how
/// source code reads it ("Add to Watch", "Copy Value").
#[test]
fn big_values_come_in_parts() {
    let file = program(
        "dap_big.vl",
        "def point as\n    x: int\n    tags: list<str>\n\n\
         let xs = range(0, 5000)\nlet p = point(x = 1, tags = ['a'])\n\
         let d = {'k': [1, 2], 'it\\'s': [3]}\nprint(len(xs))\n",
    );
    let mut c = Client::start();
    let launch = c.launch(&file);
    assert_eq!(launch["success"], true, "{launch:#}");
    c.breakpoints(&file, &[8]);
    c.request("configurationDone", json!({}));
    c.stopped("breakpoint");

    let ask = |c: &mut Client, args: Value| -> Vec<Value> {
        c.request("variables", args);
        let r = c.response("variables");
        r["body"]["variables"].as_array().unwrap().clone()
    };
    let globals = ask(&mut c, json!({ "variablesReference": 1 }));
    let find = |rows: &[Value], name: &str| -> Value {
        let row = rows.iter().find(|v| v["name"] == name);
        row.unwrap_or_else(|| panic!("{name} in {rows:#?}")).clone()
    };
    let xs = find(&globals, "xs");
    assert_eq!(xs["indexedVariables"], 5000);
    let shown = xs["value"].as_str().unwrap();
    assert!(shown.starts_with("[0, 1, 2, ") && shown.ends_with('…'));
    assert_eq!(shown.chars().count(), 1001);
    let page = json!({ "variablesReference": xs["variablesReference"], "filter": "indexed",
                       "start": 4900, "count": 100 });
    let page = ask(&mut c, page);
    assert_eq!(page.len(), 100);
    assert_eq!(page[0]["name"], "[4900]");
    assert_eq!(page[0]["value"], "4900");
    assert_eq!(page[0]["evaluateName"], "xs[4900]");
    // All of it, for the clipboard.
    let whole = c.evaluate_with(json!({
        "expression": "xs", "frameId": 0, "context": "clipboard",
    }));
    assert!(whole.unwrap().ends_with("4998, 4999]"));

    // Each `evaluateName` reads the value of its row.
    for name in ["p", "d"] {
        let mut open = vec![find(&globals, name)];
        assert!(open[0]["indexedVariables"].is_null());
        let mut seen = 0;
        while let Some(row) = open.pop() {
            seen += 1;
            let path = row["evaluateName"].as_str().unwrap();
            let value = row["value"].as_str().unwrap().to_string();
            assert_eq!(c.watch(path, 0), Ok(value), "{path}");
            if row["variablesReference"] != 0 {
                open.extend(ask(
                    &mut c,
                    json!({ "variablesReference": row["variablesReference"] }),
                ));
            }
        }
        assert_eq!(seen, if name == "p" { 4 } else { 6 }, "{name}");
    }
    c.resume();
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    c.disconnect();
}

/// A log message says why a name has no value, without advice that only
/// helps while the program is stopped.
#[test]
fn logpoints_explain_missing_values() {
    let file = program(
        "dap_log_missing.vl",
        "fn outer(a: int, b: int) -> int\n    let f = c =>\n        a + c\n    let x = f(b)\n    x + 1\n\n\
         print(outer(10, 20))\n",
    );
    let mut c = Client::start();
    assert_eq!(c.launch(&file)["success"], true);
    c.breakpoints_with(&file, json!([{ "line": 3, "logMessage": "{a} {b}" }]));
    c.request("configurationDone", json!({}));
    assert_eq!(c.event("exited")["body"]["exitCode"], 0);
    assert_eq!(c.output("console"), "10 {`b` is not captured by `f`}\n");
    c.disconnect();
}
