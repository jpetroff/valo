//! # HTTP servers and WebSockets, over real sockets (`tests/net.rs`, 11.4)
//!
//! Starts `valo run` on server programs and talks to them with a plain
//! `TcpStream`: requests with a query, JSON and form bodies, keep-alive,
//! wrong requests (400, 411, 413), HEAD, a handler's err through
//! `http::serve`, a closed server (503), and a WebSocket (handshake, messages
//! both ways, close). The client side of the WebSocket is written here.
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.
#![cfg(feature = "net")]

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, ChildStderr, ChildStdout, Command, Stdio};
use std::time::Duration;

/// A program running `valo run`, killed when dropped.
struct Server {
    child: Child,
    port: u16,
    // Kept open: a program that prints to a closed pipe fails.
    stdout: BufReader<ChildStdout>,
    stderr: Option<BufReader<ChildStderr>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Run `program` in a folder of its own; its first line of output (stdout,
/// or stderr with `on_stderr`) ends with the port.
fn start(test: &str, program: &str, on_stderr: bool) -> Server {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("net")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create a folder");
    fs::write(dir.join("main.vl"), program).expect("write the program");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_valo"));
    common::set_env(&mut cmd);
    cmd.args(["run", "main.vl"])
        .current_dir(&dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("start valo");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let mut stderr = BufReader::new(child.stderr.take().expect("stderr"));
    let mut line = String::new();
    if on_stderr {
        stderr.read_line(&mut line).expect("a first line");
    } else {
        stdout.read_line(&mut line).expect("a first line");
    }
    let port = line
        .trim()
        .rsplit(':')
        .next()
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("no port in {line:?}"));
    Server {
        child,
        port,
        stdout,
        stderr: Some(stderr),
    }
}

fn connect(port: u16) -> TcpStream {
    let s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    s
}

/// A response: status, headers (names in lower case), body.
#[derive(Debug)]
struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Reply {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Send `request` (raw bytes) and read one response; `head_only` for HEAD.
fn exchange(s: &mut TcpStream, request: &str, head_only: bool) -> Reply {
    s.write_all(request.as_bytes()).expect("send");
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        s.read_exact(&mut byte).expect("a response head");
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).expect("text");
    let mut lines = head.split("\r\n");
    let status = lines.next().expect("status line")[9..12]
        .parse()
        .expect("status");
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(": "))
        .map(|(k, v)| (k.to_ascii_lowercase(), v.to_owned()))
        .collect();
    let len: usize = headers
        .iter()
        .find(|(k, _)| k == "content-length")
        .map_or(0, |(_, v)| v.parse().expect("a length"));
    let mut body = vec![0; if head_only { 0 } else { len }];
    s.read_exact(&mut body).expect("the body");
    Reply {
        status,
        headers,
        body: String::from_utf8(body).expect("text"),
    }
}

fn get(port: u16, target: &str) -> Reply {
    let mut s = connect(port);
    exchange(
        &mut s,
        &format!("GET {target} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"),
        false,
    )
}

const ECHO: &str = "\
import http
let srv = http::listen(0)?
print(srv.port)

fn answer(req: http::request) -> any ! err
    match req.path:
        '/echo' ~> ok({'method': req.method, 'query': req.query, 'data': req->data()?, 'agent': req->header('User-Agent')})
        '/text' ~> ok('plain text')
        _ ~> ok(http::text('no such page', status=404))

@tail
fn serve() -> () ! err
    let e = srv->next()?
    if e.kind == 'request':
        let req = e.request
        match answer(req):
            ok(v) ~> http::reply(req, v, headers={'x-test': 'yes'})?
            err(why) ~> http::reply(req, '{why}', status=400)?
    else:
        ()
    serve()

serve()?
";

#[test]
fn requests_and_replies() {
    let srv = start("requests", ECHO, false);
    let r = get(srv.port, "/echo?q=a+b&x=%C3%A9");
    assert_eq!(r.status, 200);
    assert_eq!(r.header("content-type"), Some("application/json"));
    assert_eq!(r.header("x-test"), Some("yes"));
    assert_eq!(
        r.body,
        r#"{"method":"GET","query":{"q":"a b","x":"é"},"data":"","agent":null}"#
    );

    let r = get(srv.port, "/nowhere");
    assert_eq!((r.status, r.body.as_str()), (404, "no such page"));

    // A JSON body, and a form, on one connection (keep-alive).
    let mut s = connect(srv.port);
    let json = r#"{"a": [1, 2]}"#;
    let r = exchange(
        &mut s,
        &format!(
            "POST /echo HTTP/1.1\r\nHost: x\r\nUser-Agent: t\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{json}",
            json.len()
        ),
        false,
    );
    assert_eq!(r.header("connection"), Some("keep-alive"));
    assert_eq!(
        r.body,
        r#"{"method":"POST","query":{},"data":{"a":[1,2]},"agent":"t"}"#
    );
    let form = "name=ann+b&k=%26";
    let r = exchange(
        &mut s,
        &format!(
            "POST /echo HTTP/1.1\r\nHost: x\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{form}",
            form.len()
        ),
        false,
    );
    assert_eq!(
        r.body,
        r#"{"method":"POST","query":{},"data":{"name":"ann b","k":"&"},"agent":null}"#
    );
    // Bad JSON: the handler's err.
    let r = exchange(
        &mut s,
        "POST /echo HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{x",
        false,
    );
    assert_eq!(r.status, 400);
    assert!(r.body.starts_with("invalid JSON"), "{}", r.body);

    // HEAD: the length, no body.
    let r = exchange(&mut s, "HEAD /text HTTP/1.1\r\nHost: x\r\n\r\n", true);
    assert_eq!((r.status, r.header("content-length")), (200, Some("10")));
    let r = exchange(&mut s, "GET /text HTTP/1.1\r\nHost: x\r\n\r\n", false);
    assert_eq!(r.body, "plain text");
}

#[test]
fn wrong_requests() {
    let srv = start("wrong", ECHO, false);
    let mut s = connect(srv.port);
    assert_eq!(exchange(&mut s, "NOT HTTP\r\n\r\n", false).status, 400);
    let mut s = connect(srv.port);
    let chunked = "POST /echo HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n";
    assert_eq!(exchange(&mut s, chunked, false).status, 411);
    let mut s = connect(srv.port);
    let big = "POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 999999999\r\n\r\n";
    let r = exchange(&mut s, big, false);
    assert_eq!((r.status, r.header("connection")), (413, Some("close")));
    // The server still answers.
    assert_eq!(get(srv.port, "/text").body, "plain text");
}

#[test]
fn serve_answers_and_reports_errors() {
    let program = "\
import http
fn handler(req: http::request) -> any ! err
    match http::route(req, 'GET /users/:id'):
        none ~> if req.path == '/bad' then err('no luck') else ok(http::html('<p>hi</p>'))
        p ~> ok({'id': p['id']})
http::serve(0, handler)?
";
    let mut srv = start("serve", program, true);
    let r = get(srv.port, "/users/7");
    assert_eq!((r.status, r.body.as_str()), (200, r#"{"id":"7"}"#));
    let r = get(srv.port, "/");
    assert_eq!(r.header("content-type"), Some("text/html; charset=utf-8"));
    let r = get(srv.port, "/bad");
    assert_eq!((r.status, r.body.as_str()), (500, "internal error"));
    let mut line = String::new();
    srv.stderr
        .as_mut()
        .expect("stderr")
        .read_line(&mut line)
        .expect("a line");
    assert_eq!(line, "error: GET /bad: no luck\n");
}

#[test]
fn closing_answers_waiting_requests() {
    let program = "\
import http
let srv = http::listen(0)?
print(srv.port)
let e = srv->next()?
srv->close()?
print(srv->next())
";
    let mut srv = start("close", program, false);
    let r = get(srv.port, "/x");
    assert_eq!(r.status, 503);
    let mut out = String::new();
    srv.stdout
        .read_to_string(&mut out)
        .expect("the rest of stdout");
    assert_eq!(
        out,
        "err('cannot wait for a request: the server is closed')\n"
    );
}

// ---- WebSockets ----------------------------------------------------------------

const CHAT: &str = "\
import http
let srv = http::listen(0)?
print(srv.port)

@tail
fn serve() -> () ! err
    let e = srv->next()?
    match e.kind:
        'request' ~>
            if http::wants_socket(e.request):
                let s = http::upgrade(e.request)?
                s->send('hello {s.id}')?
            else:
                http::reply(e.request, 'not a socket', status=400)?
        'message' ~>
            if e.text == 'bye' then e.socket->close()? else e.socket->send('echo: {e.text}')?
        _ ~> print('closed')
    serve()

serve()?
";

/// Send a masked frame (clients must mask, RFC 6455 §5.3).
fn send_frame(s: &mut TcpStream, opcode: u8, data: &[u8]) {
    assert!(data.len() < 126);
    let mask = [7, 1, 9, 3];
    let mut frame = vec![0x80 | opcode, 0x80 | data.len() as u8];
    frame.extend_from_slice(&mask);
    frame.extend(data.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    s.write_all(&frame).expect("send a frame");
}

/// Read an (unmasked, short) frame: opcode and data.
fn read_frame(s: &mut TcpStream) -> (u8, Vec<u8>) {
    let mut h = [0; 2];
    s.read_exact(&mut h).expect("a frame head");
    let mut data = vec![0; usize::from(h[1] & 0x7f)];
    s.read_exact(&mut data).expect("frame data");
    (h[0] & 0x0f, data)
}

#[test]
fn websocket_messages_both_ways() {
    let srv = start("websocket", CHAT, false);
    let mut s = connect(srv.port);
    let key = "dGhlIHNhbXBsZSBub25jZQ==";
    s.write_all(
        format!(
            "GET /chat HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        )
        .as_bytes(),
    )
    .expect("handshake");
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        s.read_exact(&mut byte).expect("101");
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).expect("text");
    assert!(head.starts_with("HTTP/1.1 101 "), "{head}");
    // The example of RFC 6455 §1.3.
    assert!(
        head.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n"),
        "{head}"
    );

    assert_eq!(read_frame(&mut s), (1, b"hello 1".to_vec()));
    send_frame(&mut s, 1, "héllo".as_bytes());
    assert_eq!(read_frame(&mut s), (1, "echo: héllo".as_bytes().to_vec()));
    // The program closes it.
    send_frame(&mut s, 1, b"bye");
    let (op, _) = read_frame(&mut s);
    assert_eq!(op, 8);
    send_frame(&mut s, 8, &1000u16.to_be_bytes());

    // A plain request to the same server still gets an answer.
    let r = get(srv.port, "/chat");
    assert_eq!((r.status, r.body.as_str()), (400, "not a socket"));
}
