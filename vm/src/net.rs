//! # HTTP server and WebSockets (`net.rs`, 11.4)
//!
//! **What this file is:** the engine behind the std module `http`: a server
//! that listens on a port, reads HTTP/1.1 requests, hands them to the program
//! one at a time, and writes its replies; and WebSockets for requests that
//! ask to be upgraded.
//!
//! ```text
//!   listener thread ──accept──► connection thread (one per client)
//!                                   │ httparse: head, Content-Length body
//!                                   ▼
//!   Server.inbox: events ◄── Request / Message / Closed
//!        ▲  waiting: request id → where its answer goes
//!        │  sockets: socket id → where messages to it go
//!   VM thread: Host::net(Next) takes an event (blocks, with a time limit);
//!              Reply / Upgrade / Send answer through the channels
//! ```
//! - The VM never touches a socket: connection threads do, and talk to it
//!   through the inbox (a mutex and a condvar) and `mpsc` channels.
//! - A connection waits for the answer of one request before it reads the
//!   next (keep-alive, no pipelining); a request the program never answers
//!   keeps its connection waiting until the server is closed (then 503).
//! - A WebSocket's thread reads with a short time limit, so that between
//!   reads it can send what the program queued (`tungstenite` does the
//!   framing; the handshake is written here, `accept_key`).
//! - Without the cargo feature `net` the types stay and `run` says "this
//!   build has no network" (an `err` in the program).
//!
//! **Pipeline position:** the natives `http::*` (`builtins.rs`) build a
//! `NetOp` and give it to `Host::net`; `StdHost` and the debugger's host call
//! `run` here. Other hosts have no network.
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (section *The host*).
//!
//! ## Where to change things
//!
//! | I want to…                         | Look at                               |
//! |------------------------------------|---------------------------------------|
//! | add an operation                   | `NetOp` (and `NetOut`), an arm in `engine::run`, a native in `builtins.rs`, its header in `compiler/src/std/http.vl` |
//! | change limits (head, body, idle)   | the constants in `engine`             |
//! | change how requests are read       | `engine::read_request`                |
//! | change how replies are written     | `engine::write_response`              |
//! | change WebSockets                  | `engine::websocket`, `accept_key`     |
//! | change the scripted network        | `Fake` (and `Script::parse` in `event.rs`) |
//! | change a server as a `with` source | `Source::Net` in `state.rs`           |

use std::io;
use std::sync::{Arc, Mutex};

/// One operation of the std module `http` (11.4).
#[derive(Debug)]
pub enum NetOp<'a> {
    /// Listen on `host:port` (port 0: any free one) → `NetOut::Server`.
    Listen { host: &'a str, port: u16 },
    /// The next event of a server, waiting up to `timeout` seconds (`None`:
    /// no limit) → `NetOut::Event` (`None` after the time limit).
    Next { server: i64, timeout: Option<f64> },
    /// Answer a request.
    Reply {
        server: i64,
        request: i64,
        response: Response,
    },
    /// Turn a request into a WebSocket; the socket has the request's number.
    Upgrade { server: i64, request: i64 },
    /// Send a text message on a WebSocket.
    Send {
        server: i64,
        socket: i64,
        text: &'a str,
    },
    /// Close a WebSocket (no error if it is closed already).
    CloseSocket { server: i64, socket: i64 },
    /// Stop listening; requests not answered get 503, sockets are closed.
    Close(i64),
}

/// What a network operation returns.
#[derive(Debug, PartialEq)]
pub enum NetOut {
    /// Done; nothing to say.
    Done,
    /// A server's number and the port it listens on.
    Server { id: i64, port: u16 },
    /// The next event, or `None` when the time limit passed.
    Event(Option<NetEvent>),
    /// No event will come any more (a script that has ended, `Fake`).
    Ended,
}

/// Something that happened on a server.
#[derive(Debug, Clone, PartialEq)]
pub enum NetEvent {
    /// A request, waiting for its answer.
    Request(Request),
    /// A text message on WebSocket `socket` (binary ones as lossy text).
    Message { socket: i64, text: String },
    /// WebSocket `socket` was closed (by either side) or broke.
    Closed { socket: i64 },
}

/// An HTTP request as the program sees it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Request {
    /// Its number on its server (also the number of its WebSocket).
    pub id: i64,
    /// `GET`, `POST`, …
    pub method: String,
    /// The path, percent-decoded, without the query.
    pub path: String,
    /// The query parameters, decoded; a later equal name wins.
    pub query: Vec<(String, String)>,
    /// The headers, names in lower case; repeated ones joined by `, `.
    pub headers: Vec<(String, String)>,
    /// The body as text (bytes that are no UTF-8 replaced).
    pub body: String,
    /// The client's address, `ip:port`.
    pub peer: String,
}

/// What a request is answered with.
#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    pub status: u16,
    /// Headers as given; `content-length` and `connection` are set here.
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// The servers of a program, by number (`n` is `servers[n - 1]`); shared
/// by the handles of one host and its tasks.
pub type Servers = Arc<Mutex<Table>>;

/// The servers a program started. Numbers are never reused.
#[derive(Debug, Default)]
pub struct Table {
    #[cfg(feature = "net")]
    servers: Vec<Arc<engine::Server>>,
}

/// Run `op`; the program's servers live in `servers`.
pub fn run(op: NetOp<'_>, servers: &Servers) -> io::Result<NetOut> {
    #[cfg(feature = "net")]
    {
        engine::run(op, servers)
    }
    #[cfg(not(feature = "net"))]
    {
        let _ = (op, servers);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this build has no network",
        ))
    }
}

/// The network of a script (11.5, `valo run --events`, goldens): clients
/// are the script's `request`, `socket`, `message` and `close` lines, on its
/// virtual clock; what the program answers is written to its output as
/// `[http] …` lines. One queue serves every server.
#[derive(Debug, Default)]
pub struct Fake {
    /// Per server: open.
    servers: Vec<bool>,
    /// Requests waiting for an answer: number, method and path, whether it
    /// asks for a WebSocket.
    waiting: Vec<(i64, String, bool)>,
    /// Open WebSockets.
    sockets: Vec<i64>,
    /// Numbers given so far.
    last: i64,
    /// Sockets the program closed: their `Closed` event comes next.
    closed: std::collections::VecDeque<i64>,
}

impl Fake {
    /// Run `op` on `script`: the result and a line for the output, if any.
    pub fn run(
        &mut self,
        op: NetOp<'_>,
        script: &mut crate::event::Script,
    ) -> io::Result<(NetOut, Option<String>)> {
        let server = match op {
            NetOp::Listen { .. } => 0,
            NetOp::Next { server, .. }
            | NetOp::Reply { server, .. }
            | NetOp::Upgrade { server, .. }
            | NetOp::Send { server, .. }
            | NetOp::CloseSocket { server, .. }
            | NetOp::Close(server) => server,
        };
        let open = usize::try_from(server - 1)
            .ok()
            .and_then(|i| self.servers.get(i).copied());
        let error = |kind, text: &str| io::Error::new(kind, text.to_string());
        if server != 0 && open != Some(true) {
            return Err(error(io::ErrorKind::NotConnected, "the server is closed"));
        }
        let gone = || {
            let text = "the request is not waiting for an answer";
            error(io::ErrorKind::InvalidInput, text)
        };
        let line = |s: String| Ok((NetOut::Done, Some(format!("[http] {s}\n"))));
        match op {
            NetOp::Listen { port, .. } => {
                self.servers.push(true);
                let port = if port == 0 { 49152 } else { port };
                let id = self.servers.len() as i64;
                Ok((NetOut::Server { id, port }, None))
            }
            NetOp::Next { timeout, .. } => {
                if let Some(socket) = self.closed.pop_front() {
                    return Ok((NetOut::Event(Some(NetEvent::Closed { socket })), None));
                }
                let event = match script.next_net(timeout) {
                    None if timeout.is_none() => return Ok((NetOut::Ended, None)),
                    None => None,
                    Some(l) => Some(self.event(l)),
                };
                Ok((NetOut::Event(event), None))
            }
            NetOp::Reply {
                request, response, ..
            } => {
                let i = self.waiting.iter().position(|(id, ..)| *id == request);
                let (_, what, _) = self.waiting.remove(i.ok_or_else(gone)?);
                line(format!(
                    "{what} → {} {}",
                    response.status,
                    short(&response.body)
                ))
            }
            NetOp::Upgrade { request, .. } => {
                let i = self.waiting.iter().position(|(id, ..)| *id == request);
                let i = i.ok_or_else(gone)?;
                if !self.waiting[i].2 {
                    let text = "the request asks for no WebSocket";
                    return Err(error(io::ErrorKind::InvalidInput, text));
                }
                self.waiting.remove(i);
                self.sockets.push(request);
                line(format!("socket {request} open"))
            }
            NetOp::Send { socket, text, .. } => {
                if !self.sockets.contains(&socket) {
                    return Err(error(io::ErrorKind::NotConnected, "the socket is closed"));
                }
                line(format!("socket {socket} ← {text}"))
            }
            NetOp::CloseSocket { socket, .. } => {
                if !self.sockets.contains(&socket) {
                    return Ok((NetOut::Done, None));
                }
                self.sockets.retain(|&s| s != socket);
                self.closed.push_back(socket);
                line(format!("socket {socket} closed"))
            }
            NetOp::Close(server) => {
                self.servers[(server - 1) as usize] = false;
                Ok((NetOut::Done, None))
            }
        }
    }

    /// The event of a script line.
    fn event(&mut self, line: crate::event::NetLine) -> NetEvent {
        use crate::event::NetLine;
        match line {
            NetLine::Request {
                method,
                target,
                body,
                socket,
            } => {
                self.last += 1;
                let id = self.last;
                let (path, query) = target.split_once('?').unwrap_or((&target, ""));
                let mut headers = vec![("host".to_string(), "localhost".to_string())];
                if socket {
                    headers.push(("connection".into(), "Upgrade".into()));
                    headers.push(("upgrade".into(), "websocket".into()));
                }
                let kind = match body.as_bytes().first() {
                    None => None,
                    Some(b'{' | b'[') => Some("application/json"),
                    Some(_) if body.contains('=') => Some("application/x-www-form-urlencoded"),
                    Some(_) => Some("text/plain"),
                };
                if let Some(k) = kind {
                    headers.push(("content-type".into(), k.into()));
                }
                self.waiting.push((id, format!("{method} {path}"), socket));
                NetEvent::Request(Request {
                    id,
                    path: percent_decode(path, false),
                    query: decode_form(query),
                    method,
                    headers,
                    body,
                    peer: "127.0.0.1:50000".into(),
                })
            }
            NetLine::Message { socket, text } => NetEvent::Message { socket, text },
            NetLine::Close { socket } => {
                self.sockets.retain(|&s| s != socket);
                NetEvent::Closed { socket }
            }
        }
    }
}

/// A body as one short line in the output of `Fake`: as it is, or its
/// start and its size.
fn short(body: &str) -> String {
    let first = body.lines().next().unwrap_or("");
    if first.len() == body.len() && body.chars().count() <= 60 {
        return body.to_string();
    }
    let start: String = first.chars().take(40).collect();
    format!("{start}… ({} bytes)", body.len())
}

/// `a=1&b=x%20y` as pairs: `+` is a space, `%XX` a byte (form encoding,
/// also of queries). Pairs without `=` have an empty value.
pub fn decode_form(text: &str) -> Vec<(String, String)> {
    text.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (percent_decode(k, true), percent_decode(v, true))
        })
        .collect()
}

pub use crate::codec::percent_decode;

/// The `Sec-WebSocket-Accept` of a `Sec-WebSocket-Key` (RFC 6455 §4.2.2):
/// base64 of the SHA-1 of the key and a fixed GUID.
#[cfg(feature = "net")]
pub fn accept_key(key: &str) -> String {
    let mut h = sha1_smol::Sha1::new();
    h.update(key.trim().as_bytes());
    h.update(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    base64(&h.digest().bytes())
}

pub use crate::codec::base64;

/// The usual text of a status code (`404` → `Not Found`).
pub fn reason(status: u16) -> &'static str {
    match status {
        100 => "Continue",
        101 => "Switching Protocols",
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "",
    }
}

#[cfg(feature = "net")]
mod engine {
    use super::{
        NetEvent, NetOp, NetOut, Request, Response, Servers, accept_key, decode_form,
        percent_decode, reason,
    };
    use std::collections::VecDeque;
    use std::io::{self, Read, Write};
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
    use std::thread;
    use std::time::{Duration, Instant};
    use tungstenite::protocol::{Role, WebSocket};
    use tungstenite::{Error as WsError, Message};

    fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
        m.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The most bytes of a request head (request line and headers).
    const MAX_HEAD: usize = 64 * 1024;
    /// The most bytes of a request body.
    const MAX_BODY: usize = 8 * 1024 * 1024;
    /// How long a connection may wait for the next request.
    const IDLE: Duration = Duration::from_secs(60);
    /// How often a WebSocket thread looks for messages to send.
    const POLL: Duration = Duration::from_millis(20);
    /// How long a closing WebSocket waits for the other side's close.
    const CLOSING: Duration = Duration::from_secs(2);

    /// One listening server.
    #[derive(Debug)]
    pub struct Server {
        inbox: Mutex<Inbox>,
        /// Signalled when an event arrives or the server closes.
        changed: Condvar,
        closed: AtomicBool,
        /// Where to connect to wake the listener thread when closing.
        wake: SocketAddr,
    }

    #[derive(Debug, Default)]
    struct Inbox {
        events: VecDeque<NetEvent>,
        /// The number of the last request.
        last_id: i64,
        /// Requests not answered yet. Lists, not maps: few at a time, and a
        /// map type costs kilobytes of code.
        waiting: Vec<(i64, Waiting)>,
        /// Open WebSockets: where messages to them go.
        sockets: Vec<(i64, Sender<ToConn>)>,
    }

    #[derive(Debug)]
    struct Waiting {
        answer: Sender<ToConn>,
        /// The `Sec-WebSocket-Key` of a request that asks for a WebSocket.
        key: Option<String>,
    }

    /// What the program tells a connection's thread. One type for the
    /// answer and, after `Upgrade`, the WebSocket's messages: the request's
    /// channel goes on as the socket's (one channel type: smaller code).
    #[derive(Debug)]
    enum ToConn {
        Response(Response),
        /// Become a WebSocket.
        Upgrade,
        Text(String),
        Close,
    }

    impl Server {
        fn push(&self, event: NetEvent) {
            lock(&self.inbox).events.push_back(event);
            self.changed.notify_all();
        }

        /// A request arrived: its number and where its answer will come.
        fn arrive(&self, mut request: Request, key: Option<String>) -> (i64, Receiver<ToConn>) {
            let (answer, rx) = mpsc::channel();
            let mut inbox = lock(&self.inbox);
            let mut id = 0;
            if !self.closed.load(Ordering::SeqCst) {
                inbox.last_id += 1;
                request.id = inbox.last_id;
                id = request.id;
                inbox.waiting.push((request.id, Waiting { answer, key }));
                inbox.events.push_back(NetEvent::Request(request));
                drop(inbox);
                self.changed.notify_all();
            }
            (id, rx)
        }
    }

    fn closed(what: &str) -> io::Error {
        io::Error::new(io::ErrorKind::NotConnected, format!("the {what} is closed"))
    }

    fn server(servers: &Servers, id: i64) -> io::Result<Arc<Server>> {
        let t = lock(servers);
        let i = usize::try_from(id).ok().and_then(|i| i.checked_sub(1));
        i.and_then(|i| t.servers.get(i))
            .cloned()
            .ok_or_else(|| closed("server"))
    }

    pub fn run(op: NetOp<'_>, servers: &Servers) -> io::Result<NetOut> {
        let id = match &op {
            NetOp::Listen { host, port } => return listen(host, *port, servers),
            NetOp::Next { server, .. }
            | NetOp::Reply { server, .. }
            | NetOp::Upgrade { server, .. }
            | NetOp::Send { server, .. }
            | NetOp::CloseSocket { server, .. } => *server,
            NetOp::Close(server) => *server,
        };
        let s = server(servers, id)?;
        match op {
            NetOp::Listen { .. } => unreachable!("handled above"),
            NetOp::Next { timeout, .. } => next(&s, timeout).map(NetOut::Event),
            NetOp::Reply {
                request, response, ..
            } => {
                let w = take_waiting(&s, request)?;
                // A client that went away is no error of the program.
                let _ = w.answer.send(ToConn::Response(response));
                Ok(NetOut::Done)
            }
            NetOp::Upgrade { request, .. } => {
                let mut inbox = lock(&s.inbox);
                let Some(at) = inbox.waiting.iter().position(|(i, _)| *i == request) else {
                    return Err(answered());
                };
                if inbox.waiting[at].1.key.is_none() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "the request asks for no WebSocket",
                    ));
                }
                let (_, w) = inbox.waiting.remove(at);
                let _ = w.answer.send(ToConn::Upgrade);
                inbox.sockets.push((request, w.answer));
                Ok(NetOut::Done)
            }
            NetOp::Send { socket, text, .. } => {
                let inbox = lock(&s.inbox);
                let tx = inbox.sockets.iter().find(|(i, _)| *i == socket);
                match tx.map(|(_, tx)| tx.send(ToConn::Text(text.to_owned()))) {
                    Some(Ok(())) => Ok(NetOut::Done),
                    _ => Err(closed("socket")),
                }
            }
            NetOp::CloseSocket { socket, .. } => {
                let mut inbox = lock(&s.inbox);
                if let Some(at) = inbox.sockets.iter().position(|(i, _)| *i == socket) {
                    let (_, tx) = inbox.sockets.remove(at);
                    let _ = tx.send(ToConn::Close);
                }
                Ok(NetOut::Done)
            }
            NetOp::Close(_) => {
                if !s.closed.swap(true, Ordering::SeqCst) {
                    let mut inbox = lock(&s.inbox);
                    // Dropped senders: waiting connections answer 503.
                    inbox.waiting.clear();
                    for (_, tx) in inbox.sockets.drain(..) {
                        let _ = tx.send(ToConn::Close);
                    }
                    drop(inbox);
                    s.changed.notify_all();
                    // Wake the listener, which then sees `closed`.
                    let _ = TcpStream::connect_timeout(&s.wake, Duration::from_secs(1));
                }
                Ok(NetOut::Done)
            }
        }
    }

    fn answered() -> io::Error {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "the request is not waiting for an answer",
        )
    }

    fn take_waiting(s: &Server, request: i64) -> io::Result<Waiting> {
        let mut inbox = lock(&s.inbox);
        match inbox.waiting.iter().position(|(i, _)| *i == request) {
            Some(at) => Ok(inbox.waiting.remove(at).1),
            None => Err(answered()),
        }
    }

    fn listen(host: &str, port: u16, servers: &Servers) -> io::Result<NetOut> {
        let listener = TcpListener::bind((host, port))?;
        let addr = listener.local_addr()?;
        let wake = match addr.ip() {
            IpAddr::V4(ip) if ip.is_unspecified() => (Ipv4Addr::LOCALHOST, addr.port()).into(),
            IpAddr::V6(ip) if ip.is_unspecified() => (Ipv6Addr::LOCALHOST, addr.port()).into(),
            _ => addr,
        };
        let server = Arc::new(Server {
            inbox: Mutex::default(),
            changed: Condvar::new(),
            closed: AtomicBool::new(false),
            wake,
        });
        let s = Arc::clone(&server);
        thread::Builder::new()
            .name("valo-http".into())
            .spawn(move || accept(&listener, &s))?;
        let mut t = lock(servers);
        t.servers.push(server);
        Ok(NetOut::Server {
            id: i64::try_from(t.servers.len()).unwrap_or(i64::MAX),
            port: addr.port(),
        })
    }

    /// The listener thread: a thread per connection, until the server closes.
    fn accept(listener: &TcpListener, server: &Arc<Server>) {
        for conn in listener.incoming() {
            if server.closed.load(Ordering::SeqCst) {
                break;
            }
            if let Ok(stream) = conn {
                let s = Arc::clone(server);
                // No thread (out of resources): the connection is dropped.
                let _ = thread::Builder::new().spawn(move || connection(&s, stream));
            }
        }
    }

    /// The next event, waiting up to `timeout` seconds.
    fn next(s: &Server, timeout: Option<f64>) -> io::Result<Option<NetEvent>> {
        let deadline = timeout.map(|t| Instant::now() + crate::host::seconds(t));
        let mut inbox = lock(&s.inbox);
        loop {
            if let Some(e) = inbox.events.pop_front() {
                return Ok(Some(e));
            }
            if s.closed.load(Ordering::SeqCst) {
                return Err(closed("server"));
            }
            inbox = match deadline {
                None => s
                    .changed
                    .wait(inbox)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(d) => {
                    let left = d.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return Ok(None);
                    }
                    s.changed
                        .wait_timeout(inbox, left)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
            };
        }
    }

    /// A request read from a connection.
    struct Parsed {
        request: Request,
        keep_alive: bool,
        head_only: bool,
        key: Option<String>,
    }

    /// A connection's thread: requests one after another, until the client
    /// or the program closes it, or it becomes a WebSocket.
    fn connection(server: &Server, mut stream: TcpStream) {
        let peer = stream
            .peer_addr()
            .map(|a| a.to_string())
            .unwrap_or_default();
        let _ = stream.set_read_timeout(Some(IDLE));
        let mut buf = Vec::new();
        loop {
            let p = match read_request(&mut stream, &mut buf) {
                Ok(Some(p)) => p,
                Ok(None) => return,
                Err(status) => {
                    let _ = write_response(&mut stream, &plain(status), false, false);
                    return;
                }
            };
            let Parsed {
                mut request,
                keep_alive,
                head_only,
                key,
            } = p;
            request.peer.clone_from(&peer);
            let wants_socket = key.clone();
            let (id, answer) = server.arrive(request, key);
            match answer.recv() {
                Ok(ToConn::Response(r)) => {
                    if write_response(&mut stream, &r, keep_alive, head_only).is_err()
                        || !keep_alive
                    {
                        return;
                    }
                }
                Ok(ToConn::Upgrade) => {
                    let key = wants_socket.unwrap_or_default();
                    let head = format!(
                        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
                        accept_key(&key)
                    );
                    if stream.write_all(head.as_bytes()).is_ok() {
                        websocket(server, stream, id, &answer);
                    }
                    return;
                }
                // Closed (503), or nothing a request waits for.
                Ok(ToConn::Text(_) | ToConn::Close) | Err(_) => {
                    let _ = write_response(&mut stream, &plain(503), false, head_only);
                    return;
                }
            }
        }
    }

    /// A reply with the text of its status.
    fn plain(status: u16) -> Response {
        Response {
            status,
            headers: vec![("content-type".into(), "text/plain; charset=utf-8".into())],
            body: format!("{status} {}\n", reason(status)),
        }
    }

    /// Read bytes into `buf`: how many (0 at the end).
    fn read_more(stream: &mut TcpStream, buf: &mut Vec<u8>) -> io::Result<usize> {
        let mut chunk = [0; 8192];
        let n = stream.read(&mut chunk)?;
        buf.extend_from_slice(&chunk[..n]);
        Ok(n)
    }

    /// The next request of a connection (`buf` holds bytes read past the
    /// last one); `None` when the client is done; a status to answer with
    /// when the request is wrong.
    fn read_request(stream: &mut TcpStream, buf: &mut Vec<u8>) -> Result<Option<Parsed>, u16> {
        loop {
            if !buf.is_empty() {
                let mut slots = [httparse::EMPTY_HEADER; 64];
                let mut req = httparse::Request::new(&mut slots);
                match req.parse(buf) {
                    Ok(httparse::Status::Complete(n)) => {
                        let method = req.method.unwrap_or("GET").to_owned();
                        let target = req.path.unwrap_or("/").to_owned();
                        let http10 = req.version == Some(0);
                        let mut headers: Vec<(String, String)> = Vec::new();
                        for h in req.headers.iter() {
                            let name = h.name.to_ascii_lowercase();
                            let value = String::from_utf8_lossy(h.value).into_owned();
                            match headers.iter_mut().find(|(k, _)| *k == name) {
                                Some((_, v)) => {
                                    v.push_str(", ");
                                    v.push_str(&value);
                                }
                                None => headers.push((name, value)),
                            }
                        }
                        return finish(stream, buf, n, method, &target, headers, http10);
                    }
                    Ok(httparse::Status::Partial) if buf.len() > MAX_HEAD => return Err(431),
                    Ok(httparse::Status::Partial) => {}
                    Err(httparse::Error::TooManyHeaders) => return Err(431),
                    Err(_) => return Err(400),
                }
            }
            match read_more(stream, buf) {
                Ok(0) if buf.is_empty() => return Ok(None),
                Ok(0) => return Err(400),
                Ok(_) => {}
                // Idle too long, or reset: close without a word.
                Err(_) => return Ok(None),
            }
        }
    }

    /// The rest of a request whose head is the first `n` bytes of `buf`.
    fn finish(
        stream: &mut TcpStream,
        buf: &mut Vec<u8>,
        n: usize,
        method: String,
        target: &str,
        headers: Vec<(String, String)>,
        http10: bool,
    ) -> Result<Option<Parsed>, u16> {
        let header = |name: &str| {
            headers
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
        };
        if header("transfer-encoding").is_some() {
            return Err(411);
        }
        let len = match header("content-length") {
            None => 0,
            Some(v) => v.trim().parse::<usize>().map_err(|_| 400u16)?,
        };
        if len > MAX_BODY {
            return Err(413);
        }
        if buf.len() < n + len
            && header("expect").is_some_and(|v| v.eq_ignore_ascii_case("100-continue"))
        {
            let _ = stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        }
        while buf.len() < n + len {
            match read_more(stream, buf) {
                Ok(0) | Err(_) => return Ok(None),
                Ok(_) => {}
            }
        }
        let body = String::from_utf8_lossy(&buf[n..n + len]).into_owned();
        buf.drain(..n + len);
        let connection = header("connection").unwrap_or("").to_ascii_lowercase();
        let keep_alive = if http10 {
            connection.contains("keep-alive")
        } else {
            !connection.contains("close")
        };
        let key = header("upgrade")
            .filter(|u| u.eq_ignore_ascii_case("websocket"))
            .and_then(|_| header("sec-websocket-key"))
            .map(str::to_owned);
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let head_only = method == "HEAD";
        Ok(Some(Parsed {
            request: Request {
                id: 0,
                method,
                path: percent_decode(path, false),
                query: decode_form(query),
                headers,
                body,
                peer: String::new(),
            },
            keep_alive,
            head_only,
            key,
        }))
    }

    /// Write a reply; header values lose line breaks (no header injection).
    fn write_response(
        stream: &mut TcpStream,
        r: &Response,
        keep_alive: bool,
        head_only: bool,
    ) -> io::Result<()> {
        let mut head = format!("HTTP/1.1 {} {}\r\n", r.status, reason(r.status));
        for (k, v) in &r.headers {
            let k = k.trim();
            if k.eq_ignore_ascii_case("content-length") || k.eq_ignore_ascii_case("connection") {
                continue;
            }
            let clean = |s: &str| s.replace(['\r', '\n'], " ");
            head.push_str(&format!("{}: {}\r\n", clean(k), clean(v)));
        }
        let conn = if keep_alive { "keep-alive" } else { "close" };
        head.push_str(&format!(
            "content-length: {}\r\nconnection: {conn}\r\n\r\n",
            r.body.len()
        ));
        stream.write_all(head.as_bytes())?;
        if !head_only {
            stream.write_all(r.body.as_bytes())?;
        }
        stream.flush()
    }

    /// A WebSocket's thread: messages from the client become events; what
    /// the program sends goes out between reads. Ends with a `Closed` event.
    fn websocket(server: &Server, stream: TcpStream, socket: i64, outgoing: &Receiver<ToConn>) {
        let _ = stream.set_read_timeout(Some(POLL));
        let mut ws = WebSocket::from_raw_socket(stream, Role::Server, None);
        let mut closing: Option<Instant> = None;
        'conn: loop {
            while closing.is_none() {
                match outgoing.try_recv() {
                    Ok(ToConn::Text(t)) => {
                        if ws.send(Message::text(t)).is_err() {
                            break 'conn;
                        }
                    }
                    Ok(ToConn::Close) | Err(TryRecvError::Disconnected) => {
                        let _ = ws.close(None);
                        let _ = ws.flush();
                        closing = Some(Instant::now());
                    }
                    Ok(ToConn::Response(_) | ToConn::Upgrade) | Err(TryRecvError::Empty) => break,
                }
            }
            if closing.is_some_and(|t| t.elapsed() > CLOSING) {
                break;
            }
            match ws.read() {
                Ok(Message::Text(t)) => server.push(NetEvent::Message {
                    socket,
                    text: t.as_str().to_owned(),
                }),
                Ok(Message::Binary(b)) => server.push(NetEvent::Message {
                    socket,
                    text: String::from_utf8_lossy(&b).into_owned(),
                }),
                Ok(_) => {}
                Err(WsError::Io(e))
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => break,
            }
        }
        let mut inbox = lock(&server.inbox);
        inbox.sockets.retain(|(i, _)| *i != socket);
        inbox.events.push_back(NetEvent::Closed { socket });
        drop(inbox);
        server.changed.notify_all();
    }
}
