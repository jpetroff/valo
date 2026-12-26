//! # The server loop (`server.rs`)
//!
//! **What this file is:** what the server does after the `initialize`
//! handshake. It receives every message from the editor, keeps the text of
//! each open `.vl` file in memory, re-checks the open files with the real
//! compiler whenever one changes (others may import it), and sends the errors
//! of each file back as `textDocument/publishDiagnostics`.
//!
//! LSP has three message kinds, all handled in `run`:
//!
//! - **requests** (have an id, need exactly one response): `shutdown`,
//!   `textDocument/hover`, `definition`, `signatureHelp` (`analysis.rs`),
//!   `formatting` (`valo_compiler::format`, as `valo fmt`);
//! - **notifications** (no id, no response): `didOpen`, `didChange`,
//!   `didClose`;
//! - **responses** to requests the *server* sent to the editor (none yet).
//!
//! The editor owns the truth about open files: after `didOpen` the server
//! must use the text it was sent, not the file on disk (which is stale until
//! the user saves).
//!
//! **Textbook chapter:** `docs/impl/12-editor-tooling.md`.
//!
//! ## Where to change things
//!
//! | I want to…                                   | Look at                                     |
//! |----------------------------------------------|---------------------------------------------|
//! | advertise a new feature to the editor        | `capabilities` (e.g. `definition_provider`) |
//! | answer a new request (hover, definition, …)  | `handle_request`                            |
//! | react to a new notification (didSave, …)     | `handle_notification`                       |
//! | run more/fewer compiler stages               | `check`                                     |
//! | change which files are checked and sent      | `Server::publish`                           |
//! | change where imported files come from        | `EditorLoader`                              |
//! | send changes as edits, not whole text        | `TextDocumentSyncKind::INCREMENTAL` + `didChange` |
//! | map the editor's tab size / tabs to `valo fmt` | `format_options`                          |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `HashMap<String, Document>` — the open-document store (*Collections*).
//! - generic functions with a trait bound (`fn notification<N: Notification>`)
//!   and associated constants (`N::METHOD`) (*Traits, impl and derive*).
//! - `std::panic::catch_unwind` — a compiler bug must not kill the editor's
//!   server (*Errors and panics*).

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::str::FromStr;

use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument,
    Notification as LspNotification, PublishDiagnostics,
};
use lsp_types::request::{
    Completion, Formatting, GotoDefinition, HoverRequest, InlineValueRequest,
    Request as LspRequest, SignatureHelpRequest,
};
use lsp_types::{
    CompletionOptions, DocumentFormattingParams, FormattingOptions, GotoDefinitionResponse,
    HoverProviderCapability, InlineValue, InlineValueParams, InlineValueVariableLookup, OneOf,
    Position, PublishDiagnosticsParams, Range, ServerCapabilities, SignatureHelpOptions,
    TextDocumentPositionParams, TextDocumentSyncCapability, TextDocumentSyncKind, TextEdit, Uri,
};
use serde_json::json;
use valo_compiler::check_program;
use valo_compiler::format::{FormatError, FormatOptions, IndentUnit, format};
use valo_compiler::modules::{self, Libraries, Loader, Located};
use valo_compiler::span::SourceMap;

use crate::analysis::Analysis;
use crate::convert::Converter;
use crate::line_index::LineIndex;
use crate::uri::{path_to_uri, uri_to_path};

/// What the debugger evaluates at a place (`Analysis::expression_at`). Not
/// part of LSP: the extension asks before VS Code shows a debug hover, so
/// that nothing but variables is evaluated. The parameters are those of a
/// hover; the result is `{ range, expression }` or `null`.
pub const EXPRESSION_AT: &str = "valo/expressionAt";

/// Errors that end the server (broken connection, protocol violations).
pub type ServerError = Box<dyn Error + Send + Sync>;

/// What the server can do, sent in the `initialize` response. The editor
/// only sends requests for features listed here.
///
/// EXTEND: each roadmap step (tooling/lsp/README.md) turns on one more field,
/// e.g. `definition_provider: Some(OneOf::Left(true))` for go-to-definition.
pub fn capabilities() -> ServerCapabilities {
    ServerCapabilities {
        // FULL: every change sends the whole text. Simple and fast enough for
        // script-sized files; INCREMENTAL (only the edited range) is an
        // optimisation for later.
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
        hover_provider: Some(HoverProviderCapability::Simple(true)),
        definition_provider: Some(OneOf::Left(true)),
        signature_help_provider: Some(SignatureHelpOptions {
            trigger_characters: Some(vec!["(".into(), ",".into(), "=".into()]),
            ..Default::default()
        }),
        // Keyword arguments only, so far.
        completion_provider: Some(CompletionOptions::default()),
        // Format Document: `valo fmt` on the editor's text.
        document_formatting_provider: Some(OneOf::Left(true)),
        // While debugging: values at the ends of the lines.
        inline_value_provider: Some(OneOf::Left(true)),
        ..Default::default()
    }
}

/// One open file, as the editor last sent it.
#[derive(Debug)]
struct Document {
    uri: Uri,
    text: String,
    /// Editor's version number, echoed in diagnostics so the editor can drop
    /// results that belong to an older text.
    version: i32,
}

/// The errors of every file that has some, by its URI.
type Errors = BTreeMap<String, Vec<lsp_types::Diagnostic>>;

/// Server state: the open documents, and the errors the editor shows now.
#[derive(Debug, Default)]
struct Server {
    /// By URI.
    docs: HashMap<String, Document>,
    shown: Errors,
    /// By URI: the analysis of the last text without syntax errors.
    analyses: HashMap<String, Analysis>,
}

/// Main loop: handle messages until the editor asks to shut down.
pub fn run(connection: &Connection) -> Result<(), ServerError> {
    let mut server = Server::default();
    // RUST: iterating a channel receiver blocks until the next message
    // arrives and ends when the editor closes the connection.
    for msg in &connection.receiver {
        match msg {
            Message::Request(req) => {
                if connection.handle_shutdown(&req)? {
                    return Ok(());
                }
                server.handle_request(connection, req)?;
            }
            Message::Notification(not) => server.handle_notification(connection, not)?,
            Message::Response(_) => {}
        }
    }
    Ok(())
}

impl Server {
    fn handle_request(&mut self, connection: &Connection, req: Request) -> Result<(), ServerError> {
        let id = req.id.clone();
        // EXTEND: answer another request with one more arm here (and
        // advertise it in `capabilities`).
        let result = match req.method.as_str() {
            HoverRequest::METHOD => self
                .at_cursor(req.params, |a, text, at| a.hover(text, at))
                .and_then(serde_json::to_value),
            GotoDefinition::METHOD => self
                .at_cursor(req.params, |a, text, at| {
                    a.definition(text, at).map(|mut places| match places.len() {
                        1 => GotoDefinitionResponse::Scalar(places.remove(0)),
                        _ => GotoDefinitionResponse::Array(places),
                    })
                })
                .and_then(serde_json::to_value),
            SignatureHelpRequest::METHOD => self
                .at_cursor(req.params, |a, text, at| a.signature_help(text, at))
                .and_then(serde_json::to_value),
            Completion::METHOD => self
                .at_cursor(req.params, |a, text, at| a.completion(text, at))
                .and_then(serde_json::to_value),
            EXPRESSION_AT => self
                .at_cursor(req.params, |a, text, at| {
                    let span = a.expression_at(text, at)?;
                    let ix = LineIndex::new(text);
                    let range =
                        Range::new(ix.position(text, span.start), ix.position(text, span.end));
                    let expression = &text[span.start as usize..span.end as usize];
                    Some(json!({ "range": range, "expression": expression }))
                })
                .and_then(serde_json::to_value),
            InlineValueRequest::METHOD => self
                .inline_values(req.params)
                .and_then(serde_json::to_value),
            Formatting::METHOD => self.formatting(req.params).and_then(serde_json::to_value),
            method => {
                let resp = Response::new_err(
                    id,
                    ErrorCode::MethodNotFound as i32,
                    format!("valo-lsp does not support {method} yet"),
                );
                connection.sender.send(resp.into())?;
                return Ok(());
            }
        };
        let resp = match result {
            Ok(value) => Response::new_ok(id, value),
            Err(e) => Response::new_err(id, ErrorCode::InvalidParams as i32, e.to_string()),
        };
        connection.sender.send(resp.into())?;
        Ok(())
    }

    /// Answer a request about a place in a document, given its text and the
    /// byte offset of the place. `None` (JSON `null`) is "nothing there".
    fn at_cursor<T>(
        &self,
        params: serde_json::Value,
        answer: impl Fn(&Analysis, &str, usize) -> Option<T>,
    ) -> Result<Option<T>, serde_json::Error> {
        // The parameters of these requests all start with the position.
        let p: TextDocumentPositionParams = match serde_json::from_value(params) {
            Ok(p) => p,
            // The editor sends these requests as the mouse moves: an error
            // would open a notification each time.
            Err(e) => {
                eprintln!("valo-lsp: bad position: {e}");
                return Ok(None);
            }
        };
        let uri = p.text_document.uri.as_str();
        let (Some(doc), Some(analysis)) = (self.docs.get(uri), self.analyses.get(uri)) else {
            return Ok(None);
        };
        let offset = LineIndex::new(&doc.text).offset(&doc.text, p.position) as usize;
        // A bug here must not end the server (as in `check`).
        let found = catch_unwind(AssertUnwindSafe(|| answer(analysis, &doc.text, offset)));
        Ok(found.unwrap_or_default())
    }

    /// `textDocument/inlineValue`: which variables to show at the ends of the
    /// lines while the program is paused. The editor takes the values from
    /// the scopes of the frame (`InlineValueVariableLookup`), and leaves out
    /// names that have none.
    fn inline_values(
        &self,
        params: serde_json::Value,
    ) -> Result<Option<Vec<InlineValue>>, serde_json::Error> {
        let p: InlineValueParams = serde_json::from_value(params)?;
        let uri = p.text_document.uri.as_str();
        let (Some(doc), Some(analysis)) = (self.docs.get(uri), self.analyses.get(uri)) else {
            return Ok(None);
        };
        let ix = LineIndex::new(&doc.text);
        let stop = ix.offset(&doc.text, p.context.stopped_location.start) as usize;
        // A bug here must not end the server (as in `check`).
        let found = catch_unwind(AssertUnwindSafe(|| analysis.inline_values(&doc.text, stop)));
        let visible = p.range.start.line..=p.range.end.line;
        let values = found
            .unwrap_or_default()
            .into_iter()
            .map(|(name, span)| InlineValueVariableLookup {
                range: Range::new(
                    ix.position(&doc.text, span.start),
                    ix.position(&doc.text, span.end),
                ),
                variable_name: Some(name),
                case_sensitive_lookup: true,
            })
            .filter(|v| visible.contains(&v.range.start.line))
            .map(InlineValue::from);
        Ok(Some(values.collect()))
    }

    /// `textDocument/formatting`: the whole document, formatted, as one edit
    /// (VS Code reduces it to the lines that changed). `None` (no edits) for
    /// a text with errors, which the editor already shows.
    fn formatting(
        &self,
        params: serde_json::Value,
    ) -> Result<Option<Vec<TextEdit>>, serde_json::Error> {
        let p: DocumentFormattingParams = serde_json::from_value(params)?;
        let Some(doc) = self.docs.get(p.text_document.uri.as_str()) else {
            return Ok(None);
        };
        let opts = format_options(&p.options);
        // A bug here must not end the server (as in `check`).
        let result = catch_unwind(AssertUnwindSafe(|| format(&doc.text, &opts)));
        let formatted = match result {
            Ok(Ok(formatted)) => formatted,
            Ok(Err(FormatError::Syntax(_))) => return Ok(None),
            Ok(Err(e)) => {
                eprintln!("valo-lsp: cannot format {}: {e}", doc.uri.as_str());
                return Ok(None);
            }
            Err(_) => {
                eprintln!("valo-lsp: the formatter panicked on {}", doc.uri.as_str());
                return Ok(None);
            }
        };
        if formatted == doc.text {
            return Ok(Some(Vec::new()));
        }
        let end = LineIndex::new(&doc.text).position(&doc.text, doc.text.len() as u32);
        let whole = Range::new(Position::new(0, 0), end);
        Ok(Some(vec![TextEdit::new(whole, formatted)]))
    }

    fn handle_notification(
        &mut self,
        connection: &Connection,
        not: Notification,
    ) -> Result<(), ServerError> {
        match not.method.as_str() {
            DidOpenTextDocument::METHOD => {
                let p = params::<DidOpenTextDocument>(not)?;
                let uri = p.text_document.uri;
                let doc = Document {
                    uri: uri.clone(),
                    text: p.text_document.text,
                    version: p.text_document.version,
                };
                self.docs.insert(uri.as_str().to_string(), doc);
                self.publish(connection, &uri)?;
            }
            DidChangeTextDocument::METHOD => {
                let p = params::<DidChangeTextDocument>(not)?;
                // With FULL sync there is exactly one change: the whole text.
                if let Some(change) = p.content_changes.into_iter().last() {
                    let uri = p.text_document.uri;
                    let doc = Document {
                        uri: uri.clone(),
                        text: change.text,
                        version: p.text_document.version,
                    };
                    self.docs.insert(uri.as_str().to_string(), doc);
                    self.publish(connection, &uri)?;
                }
            }
            DidCloseTextDocument::METHOD => {
                let p = params::<DidCloseTextDocument>(not)?;
                self.docs.remove(p.text_document.uri.as_str());
                // Clears the squiggles of the closed file, unless an open
                // one imports it.
                self.publish(connection, &p.text_document.uri)?;
            }
            // Notifications we do not handle are ignored (the protocol allows that).
            _ => {}
        }
        Ok(())
    }

    /// `changed` was opened, changed or closed. Check every open document
    /// again (it may import the changed one) and send the errors of every
    /// file whose errors are different now; those of `changed` always, as
    /// the editor waits for the result of its new version.
    fn publish(&mut self, connection: &Connection, changed: &Uri) -> Result<(), ServerError> {
        let mut errors = Errors::new();
        let mut analyses = Vec::new();
        for (uri, doc) in &self.docs {
            let (found, analysis) = check(&self.docs, doc);
            analyses.extend(analysis.map(|a| (uri.clone(), a)));
            for (uri, found) in found {
                let list = errors.entry(uri).or_default();
                for d in found {
                    // A file may be checked on its own and for its importers.
                    if !list.contains(&d) {
                        list.push(d);
                    }
                }
            }
        }
        self.analyses.extend(analyses);
        self.analyses.retain(|uri, _| self.docs.contains_key(uri));
        // Documents are checked in no particular order.
        for list in errors.values_mut() {
            list.sort_by_key(|d| (d.range.start.line, d.range.start.character));
        }
        let mut uris: Vec<&str> = vec![changed.as_str()];
        uris.extend(errors.keys().chain(self.shown.keys()).map(String::as_str));
        let mut sent: Vec<&str> = Vec::new();
        for uri in uris {
            let same = errors.get(uri) == self.shown.get(uri) && uri != changed.as_str();
            if same || sent.contains(&uri) {
                continue;
            }
            sent.push(uri);
            let Ok(parsed) = Uri::from_str(uri) else {
                continue;
            };
            let list = errors.get(uri).cloned().unwrap_or_default();
            let version = self.docs.get(uri).map(|d| d.version);
            send_diagnostics(connection, parsed, list, version)?;
        }
        self.shown = errors;
        Ok(())
    }
}

/// Source files as the editor sees them: the open documents, which may have
/// unsaved changes, and the other files on disk. Files are named by their
/// URI and identified by their canonical path.
struct EditorLoader<'a> {
    docs: &'a HashMap<String, Document>,
    /// Where bare imports are searched: `VALO_PATH` of the server, `libs/`.
    libraries: Libraries,
}

/// Identity of a document: its canonical path, or its URI if it is not a
/// file (an unsaved new document).
fn key_of(uri: &str) -> String {
    match uri_to_path(uri) {
        Some(p) => modules::canonical(&p).display().to_string(),
        None => uri.to_string(),
    }
}

impl EditorLoader<'_> {
    /// The open document with this identity.
    fn open(&self, key: &str) -> Option<&Document> {
        self.docs.values().find(|d| key_of(d.uri.as_str()) == key)
    }

    /// The file at `path`.
    fn located(&self, path: &Path) -> Located {
        let path: PathBuf = modules::canonical(path);
        let key = path.display().to_string();
        let name = match self.open(&key) {
            Some(d) => d.uri.as_str().to_string(),
            None => path_to_uri(&path),
        };
        Located { key, name }
    }
}

impl Loader for EditorLoader<'_> {
    fn resolve(&self, from: &Located, rel: &str) -> Located {
        self.located(&modules::import_path(Path::new(&from.key), rel))
    }

    fn library(&self, main: &Located, name: &str) -> Option<Located> {
        let found = self.libraries.candidates(main, name);
        let mut found = found.iter().map(|p| (p, self.located(p)));
        // Also a document that is not saved yet.
        let hit = found.find(|(p, at)| p.is_file() || self.open(&at.key).is_some());
        hit.map(|(_, at)| at)
    }

    fn searched(&self) -> Option<String> {
        Some(self.libraries.places())
    }

    /// A URI like all names; no editor opens it (`Converter`, `definition`).
    fn std_name(&self, module: &str) -> String {
        format!("valo-std:/{module}.vl")
    }

    fn load(&self, file: &Located) -> io::Result<String> {
        match self.open(&file.key) {
            Some(d) => Ok(d.text.clone()),
            None => std::fs::read_to_string(&file.key),
        }
    }
}

/// Compile the program whose main file is `doc`: its errors, converted, per
/// file (no errors give no entries), and what is known about it.
///
/// EXTEND: when the compiler gains passes that report errors, they show up
/// here for free, because `check_program` runs the stages of `valo check`.
fn check(docs: &HashMap<String, Document>, doc: &Document) -> (Errors, Option<Analysis>) {
    let uri = doc.uri.as_str();
    let mut sm = SourceMap::new(uri, doc.text.as_str());
    let loader = EditorLoader {
        docs,
        libraries: Libraries::new(Vec::new()),
    };
    // RUST: `catch_unwind` turns a panic inside the closure into an `Err`
    // instead of ending the process; `AssertUnwindSafe` tells the compiler we
    // accept that `sm` may be half-used after a panic (we drop it anyway).
    let result = catch_unwind(AssertUnwindSafe(|| {
        check_program(&mut sm, &key_of(uri), &loader)
    }));
    let mut errors = Errors::new();
    let Ok(checked) = result else {
        eprintln!("valo-lsp: the compiler panicked on {uri}");
        return (errors, None);
    };
    // Every file of `sm` is named by a URI.
    if let Some(conv) = Converter::new(&sm) {
        for d in &checked.diags {
            let (uri, d) = conv.diagnostic(d);
            errors.entry(uri.as_str().to_string()).or_default().push(d);
        }
    }
    let analysis = checked.resolved.map(|(modules, resolved)| Analysis {
        sm,
        modules,
        resolved,
    });
    (errors, analysis)
}

/// `valo fmt` options from the editor's (`editor.tabSize`,
/// `editor.insertSpaces` in VS Code): spaces of the tab size, or tabs when
/// the editor indents with tabs (then the tab size does not matter). A
/// tab size `valo fmt` does not offer (`IndentUnit::is_supported`: 2 or 4)
/// falls back to its default, two spaces, so Format Document always works.
pub fn format_options(editor: &FormattingOptions) -> FormatOptions {
    let asked = if editor.insert_spaces {
        IndentUnit::Spaces(u8::try_from(editor.tab_size).unwrap_or(u8::MAX))
    } else {
        IndentUnit::Tab
    };
    FormatOptions {
        indent: if asked.is_supported() {
            asked
        } else {
            IndentUnit::DEFAULT
        },
    }
}

/// Decode the parameters of a notification of type `N`.
fn params<N: LspNotification>(not: Notification) -> Result<N::Params, ServerError> {
    Ok(serde_json::from_value(not.params)?)
}

/// Send `textDocument/publishDiagnostics` for one file.
fn send_diagnostics(
    connection: &Connection,
    uri: Uri,
    diagnostics: Vec<lsp_types::Diagnostic>,
    version: Option<i32>,
) -> Result<(), ServerError> {
    let params = PublishDiagnosticsParams {
        uri,
        diagnostics,
        version,
    };
    let not = Notification::new(PublishDiagnostics::METHOD.to_string(), params);
    connection.sender.send(not.into())?;
    Ok(())
}
