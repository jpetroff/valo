//! # What the compiler knows about a document (`analysis.rs`)
//!
//! **What this file is:** the answers to hover, go-to-definition and
//! signature help (I4). An [`Analysis`] holds the compiler's output for one
//! open document and the files it imports: the source map, the parsed
//! modules, and `resolve::Resolved`, whose `uses` say what every name refers
//! to and whose `sigs` describe the functions.
//!
//! While the user types, the text is often broken. The server keeps the
//! analysis of the last text without syntax errors. If the current text
//! differs from it, spans no longer fit, so names are looked up by their
//! spelling instead (`Analysis::by_name`).
//!
//! | request           | method                      | built on                    |
//! |-------------------|-----------------------------|-----------------------------|
//! | hover             | `Analysis::hover`           | `Use`, `Sig::label`, `##` lines, `Resolved::hooks` |
//! | go to definition  | `Analysis::definition`      | `Use`, `GlobalInfo`, `DefInfo` |
//! | signature help    | `Analysis::signature_help`  | the tokens before the cursor |
//! | completion        | `Analysis::completion`      | the same: keyword arguments |
//! | values while debugging | `Analysis::inline_values` | `Use`, `functions` |
//! | hover while debugging | `Analysis::expression_at` | `Use`, the tokens before the word |
//!
//! Built-in functions have no source file to jump to; their types and
//! documentation come from the compiler's headers (`headers.rs`).
//!
//! **Textbook chapter:** `docs/impl/12-editor-tooling.md`.
//!
//! ## Where to change things
//!
//! | I want to…                          | Look at                            |
//! |-------------------------------------|------------------------------------|
//! | change what a hover shows           | `Analysis::describe`, `doc`        |
//! | find which call the cursor is in    | `open_call`                        |
//! | find what the cursor is on          | `word_at`, `Analysis::target`      |

use std::collections::{HashMap, HashSet};

use lsp_types::{
    CompletionItem, CompletionItemKind, Documentation, Hover, HoverContents, Location,
    MarkupContent, MarkupKind, ParameterInformation, ParameterLabel, Range, SignatureHelp,
    SignatureInformation,
};
use valo_compiler::ast::{Expr, ExprKind, FnDef, Item, LambdaOrigin, Program};
use valo_compiler::headers;
use valo_compiler::lexer::lex;
use valo_compiler::modules::{Module, Target};
use valo_compiler::resolve::{BindingId, GlobalId, GlobalSlot, Res, Resolved, Sig, TypeId};
use valo_compiler::span::{SourceMap, Span};
use valo_compiler::token::{Keyword, Token, TokenKind};

use crate::convert::Converter;
use crate::line_index::LineIndex;

/// The compiler's output for a document (the main file of `sm`).
#[derive(Debug)]
pub struct Analysis {
    /// Its text and the imported files.
    pub sm: SourceMap,
    /// The parsed files, the document last.
    pub modules: Vec<Module>,
    /// What its names refer to (as far as they could be resolved).
    pub resolved: Resolved,
}

impl Analysis {
    /// What the word at byte `offset` of `text` shows when hovered.
    pub fn hover(&self, text: &str, offset: usize) -> Option<Hover> {
        let word = word_at(text, offset).or_else(|| in_at(text, offset))?;
        let hook = self.hook(text, &word);
        let mut value = String::new();
        // `x in v` is no name: only the method it calls.
        if word.name != "in" {
            let (shown, doc) = match self.type_of(text, &word) {
                Some(id) => {
                    let info = &self.resolved.type_defs[id.0 as usize];
                    let shown = self.sm.slice(info.def).to_string();
                    let doc = self.doc_at(info.span);
                    match self.resolved.state_keep(id) {
                        Some(keep) => state_type(&shown, doc, keep),
                        None => (shown, doc),
                    }
                }
                None => {
                    let res = self.target(text, &word)?;
                    let mut doc = self.doc(res);
                    let open = res
                        .binding()
                        .is_some_and(|b| self.resolved.open_states.contains(&b));
                    if open {
                        add_paragraph(&mut doc, &open_state_note(&word.name));
                    }
                    (self.describe(res), doc)
                }
            };
            value = format!("```valo\n{shown}\n```");
            if !doc.is_empty() {
                value.push_str("\n\n");
                value.push_str(&doc);
            }
        }
        // `len(t)` calls `t->len()` (S36): the built-in, then the method.
        if let Some(m) = hook {
            let res = Res::Global(m);
            let name = &self.resolved.globals[m.0 as usize].name;
            if !value.is_empty() {
                value.push_str("\n\n---\n\n");
            }
            value.push_str(&format!(
                "`{}` calls the method `{name}` here:\n\n```valo\n{}\n```",
                word.name,
                self.describe(res)
            ));
            let doc = self.doc(res);
            if !doc.is_empty() {
                value.push_str("\n\n");
                value.push_str(&doc);
            }
        }
        if value.is_empty() {
            return None;
        }
        let ix = LineIndex::new(text);
        Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value,
            }),
            range: Some(Range::new(
                ix.position(text, word.span.start),
                ix.position(text, word.span.end),
            )),
        })
    }

    /// What a debugger evaluates when the mouse is at byte `offset` of
    /// `text`: a variable, or fields and indexes of one up to the word at
    /// `offset` (`c.current` in `c.current.n`). `None` for everything whose
    /// hover says more than its value: functions, types, keywords, text.
    pub fn expression_at(&self, text: &str, offset: usize) -> Option<Span> {
        let (root, span) = path_at(text, offset)?;
        // `self` is a keyword, so it has no `Use`.
        if root.name == "self" {
            return Some(span);
        }
        match self.target(text, &root) {
            Some(Res::Global(g)) => {
                let slot = self.resolved.globals[g.0 as usize].slot;
                matches!(slot, GlobalSlot::Let).then_some(span)
            }
            Some(_) => Some(span),
            // Of an edited text only the top-level names are known.
            None => (text != self.sm.main().text).then_some(span),
        }
    }

    /// The variables whose values a debugger shows at the ends of the lines,
    /// when the program is paused at byte `stop` of `text`: name and span,
    /// once per line. They are the ones that the code above `stop` in the
    /// same function sees; the code of the lambdas in it has not run, or in
    /// another frame.
    pub fn inline_values(&self, text: &str, stop: usize) -> Vec<(String, Span)> {
        if text != self.sm.main().text {
            return Vec::new();
        }
        let Some(main) = self.modules.last() else {
            return Vec::new();
        };
        let stop = stop as u32;
        let fns = functions(&main.program);
        let holds = |f: &Span, at: u32| f.start <= at && at <= f.end;
        // The innermost function is the one that starts last.
        let here = fns
            .iter()
            .filter(|f| holds(f, stop))
            .max_by_key(|f| f.start);
        let line_end = text[stop as usize..]
            .find('\n')
            .map_or(text.len(), |n| stop as usize + n) as u32;
        let shown = |s: Span| {
            let inner = fns.iter().filter(|f| Some(*f) != here);
            let mut inner = inner.filter(|f| here.is_none_or(|h| holds(h, f.start)));
            s.start < line_end
                && here.is_none_or(|h| holds(h, s.start))
                && !inner.any(|f| holds(f, s.start))
        };
        let r = &self.resolved;
        // The program is about to run the line of `stop`: a `let` there has
        // no value yet.
        let line_start = text[..stop as usize].rfind('\n').map_or(0, |n| n + 1) as u32;
        let locals = r.locals.iter().enumerate();
        let locals = locals
            .filter(|(_, l)| l.param || l.span.start < line_start)
            .map(|(i, l)| (l.span, Res::Local(BindingId(i as u32))));
        let globals = r.globals.iter().enumerate();
        let globals = globals
            .filter(|(_, g)| matches!(g.slot, GlobalSlot::Let) && g.span.start < line_start)
            .map(|(i, g)| (g.span, Res::Global(GlobalId(i as u32))));
        let uses = r.uses.iter().map(|u| (u.span, u.res));
        let mut found: Vec<(&str, Span, VarId)> = locals
            .chain(globals)
            .chain(uses)
            .filter(|(span, _)| shown(*span))
            // The value of a function says little.
            .filter(|(_, res)| r.sig(*res).is_none())
            .filter_map(|(span, res)| {
                let (id, name) = match res {
                    Res::Global(g) => {
                        let global = &r.globals[g.0 as usize];
                        let is_let = matches!(global.slot, GlobalSlot::Let);
                        (is_let.then_some(VarId::Global(g))?, &global.name)
                    }
                    other => {
                        let b = other.binding()?;
                        (VarId::Local(b), &r.locals[b.0 as usize].name)
                    }
                };
                let named = !name.starts_with('$') && name != "_";
                // A use through a path (`m::x`) names another module's.
                let plain = text.get(span.start as usize..span.end as usize) == Some(name);
                (named && plain).then_some((name.as_str(), span, id))
            })
            .collect();
        found.sort_by_key(|(_, span, _)| span.start);
        // The debugger looks values up by name, so of several variables with
        // one name only the latest can be shown (`let x = x + 1`).
        let latest: HashMap<&str, VarId> = found.iter().map(|(n, _, id)| (*n, *id)).collect();
        found.retain(|(name, _, id)| latest[name] == *id);
        let line = |s: Span| self.sm.main().line_col(s.start).0;
        let mut seen = HashSet::new();
        found.retain(|(name, span, _)| seen.insert((*name, line(*span))));
        found
            .into_iter()
            .map(|(name, span, _)| (name.to_string(), span))
            .collect()
    }

    /// Where the word at byte `offset` of `text` is defined: a name, or the
    /// file of an `import` line. An overload family has several places.
    /// The standard modules are not files that an editor can open.
    pub fn definition(&self, text: &str, offset: usize) -> Option<Vec<Location>> {
        let mut found = self.definitions(text, offset)?;
        let std = |l: &Location| l.uri.as_str().starts_with("valo-std:");
        found.retain(|l| !std(l));
        (!found.is_empty()).then_some(found)
    }

    fn definitions(&self, text: &str, offset: usize) -> Option<Vec<Location>> {
        let conv = Converter::new(&self.sm)?;
        if let Some(file) = self.imported_file(text, offset) {
            let base = self.sm.files()[file].base as usize;
            return Some(vec![conv.location(Span::new(base, base))]);
        }
        let word = word_at(text, offset)?;
        if let Some(id) = self.type_of(text, &word) {
            let info = &self.resolved.type_defs[id.0 as usize];
            return Some(vec![conv.location(info.span)]);
        }
        let res = self.target(text, &word)?;
        let span = self.def_span(res)?;
        let members: Vec<Location> = match self.resolved.sig(res) {
            // (A `let` bound to a family is defined at the `let`.)
            Some(sig) if sig.def == Some(span) => self
                .members(sig)
                .filter_map(|s| Some(conv.location(s.def?)))
                .collect(),
            _ => Vec::new(),
        };
        if members.is_empty() {
            return Some(vec![conv.location(span)]);
        }
        Some(members)
    }

    /// The members of an overload family; a signature of its own is its only
    /// member.
    fn members<'a>(&'a self, sig: &'a Sig) -> impl Iterator<Item = &'a Sig> {
        let family = sig.overloads.iter().map(|&i| &self.resolved.sigs[i]);
        let own = sig.overloads.is_empty().then_some(sig);
        family.chain(own)
    }

    /// The signature of the call around byte `offset` of `text`.
    pub fn signature_help(&self, text: &str, offset: usize) -> Option<SignatureHelp> {
        let call = open_call(text, offset)?;
        let res = self.callee(text, &call, offset)?;
        let sig = self.resolved.sig(res)?;
        let active = match &call.keyword {
            Some(k) => sig.params.iter().position(|p| p.name == *k),
            None => Some(call.position).filter(|i| *i < sig.positional),
        };
        // No parameter to mark is an index past the last one (LSP 3.17).
        let active = active.unwrap_or(sig.params.len()) as u32;
        let signature = |s: &Sig| {
            let (label, ranges) = s.label(&call.callee.name, &self.sm);
            let utf16 = |i: usize| label[..i].encode_utf16().count() as u32;
            let parameters = ranges
                .iter()
                .map(|r| ParameterInformation {
                    label: ParameterLabel::LabelOffsets([utf16(r.start), utf16(r.end)]),
                    documentation: None,
                })
                .collect();
            let doc = match s.def {
                Some(span) => self.doc_at(span),
                None => self.doc(res),
            };
            SignatureInformation {
                label,
                documentation: (!doc.is_empty()).then_some(Documentation::String(doc)),
                parameters: Some(parameters),
                active_parameter: None,
            }
        };
        Some(SignatureHelp {
            signatures: self.members(sig).map(signature).collect(),
            active_signature: Some(0),
            active_parameter: Some(active),
        })
    }

    /// What the call around byte `offset` calls. While it is being typed, the
    /// text is rarely the analysed one.
    fn callee(&self, text: &str, call: &OpenCall, offset: usize) -> Option<Res> {
        self.target(text, &call.callee).or_else(|| {
            let local = self.resolved.locals.iter().enumerate().rev();
            let mut before = local
                .filter(|(_, l)| l.name == call.callee.name && (l.span.start as usize) < offset);
            before.find_map(|(i, _)| {
                let res = Res::Local(BindingId(i as u32));
                self.resolved.sig(res).map(|_| res)
            })
        })
    }

    /// The keyword arguments that may be written at byte `offset` of `text`:
    /// parameters with a default, and in an own call the accumulators (S31).
    pub fn completion(&self, text: &str, offset: usize) -> Option<Vec<CompletionItem>> {
        let call = open_call(text, offset)?;
        if call.keyword.is_some() {
            return None;
        }
        let sig = self.resolved.sig(self.callee(text, &call, offset)?)?;
        let name = call.callee.name.trim_start_matches("->");
        let own = enclosing_fns(text, offset).iter().any(|f| f == name);
        let accs = if own { &sig.accs[..] } else { &[] };
        let params = sig.params.iter().skip(sig.positional);
        let items = params
            .map(|p| (p, "parameter"))
            .chain(accs.iter().map(|a| (a, "accumulator")))
            .map(|(p, what)| CompletionItem {
                label: format!("{}=", p.name),
                kind: Some(CompletionItemKind::FIELD),
                detail: Some(what.to_string()),
                ..CompletionItem::default()
            });
        Some(items.collect())
    }

    /// The type made by `def` that a word refers to: in an annotation, where
    /// it is defined, or as a constructor.
    fn type_of(&self, text: &str, word: &Word) -> Option<TypeId> {
        let r = &self.resolved;
        if text == self.sm.main().text {
            // The name of the type, without its arguments (`tree` of
            // `tree<int>`, S36): `int` there is no `tree`.
            let inside = |s: &Span| {
                let name_end = text
                    .get(s.start as usize..s.end as usize)
                    .and_then(|t| t.find('<'))
                    .map_or(s.end, |i| s.start + i as u32);
                s.start <= word.span.start && word.span.end <= name_end
            };
            let named = r.type_names.iter().find(|(s, _)| inside(s));
            let defined = || {
                let i = r.type_defs.iter().position(|d| d.span == word.span)?;
                Some(TypeId(i as u32))
            };
            if let Some(id) = named.map(|(_, id)| *id).or_else(defined) {
                return Some(id);
            }
        }
        match self.target(text, word) {
            // Not a `let` of a record.
            Some(res) => r.sig(res).and_then(|s| s.makes),
            None => {
                let types = &r.scopes.last()?.types;
                let found = types.iter().find(|(n, _)| *n == word.name);
                found.map(|(_, id)| *id)
            }
        }
    }

    /// The special method (S36) that the built-in call at `word` calls on a
    /// value of a known type: `len` of `len(t)`, or `in` of `x in t`. Only
    /// in the analysed text; the analysis knows no types of other values.
    fn hook(&self, text: &str, word: &Word) -> Option<GlobalId> {
        if text != self.sm.main().text {
            return None;
        }
        let hooks = &self.resolved.hooks;
        if word.name != "in" {
            return hooks.get(&word.span).copied();
        }
        // `x in v` is recorded by the text between `x` and `v`.
        let around = |s: &&Span| s.start <= word.span.start && word.span.end <= s.end;
        hooks.iter().find(|(s, _)| around(s)).map(|(_, g)| *g)
    }

    /// What a word refers to.
    fn target(&self, text: &str, word: &Word) -> Option<Res> {
        if text != self.sm.main().text {
            return self.by_name(&word.name);
        }
        let used = self.resolved.uses.iter().find(|u| u.span == word.span);
        if let Some(u) = used {
            return Some(u.res);
        }
        // The definition itself. (The document's positions start at 0.)
        let r = &self.resolved;
        let global = r
            .globals
            .iter()
            .position(|g| !matches!(g.slot, GlobalSlot::Native(_)) && g.span == word.span);
        let local = r.locals.iter().position(|l| l.span == word.span);
        match (global, local) {
            (Some(i), _) => Some(Res::Global(GlobalId(i as u32))),
            (None, Some(i)) if !r.locals[i].name.starts_with('$') => {
                Some(Res::Local(BindingId(i as u32)))
            }
            _ => None,
        }
    }

    /// What a top-level name, imported name, built-in or path is called in
    /// the document.
    fn by_name(&self, name: &str) -> Option<Res> {
        // A method: if only one type has it.
        if name.starts_with("->") {
            let globals = self.resolved.globals.iter().enumerate();
            let mut found = globals.filter(|(_, g)| g.name.ends_with(name));
            return match (found.next(), found.next()) {
                (Some((i, _)), None) => Some(Res::Global(GlobalId(i as u32))),
                _ => None,
            };
        }
        let scope = self.resolved.scopes.last()?;
        let mut all = scope.names.iter().chain(&scope.paths);
        all.find(|(n, _)| n == name).map(|(_, g)| Res::Global(*g))
    }

    /// The file that the import path at `offset` names.
    fn imported_file(&self, text: &str, offset: usize) -> Option<usize> {
        if text != self.sm.main().text {
            return None;
        }
        let main = self.modules.last()?;
        let offset = offset as u32;
        let mut imports = main.program.imports.iter().zip(&main.targets);
        let (_, target) =
            imports.find(|(i, _)| i.path.span.start <= offset && offset <= i.path.span.end)?;
        match target {
            Target::File(i) => Some(self.modules[*i].file),
            Target::Native(_) => None,
        }
    }

    /// Span of the defining name; `None` for built-ins.
    fn def_span(&self, res: Res) -> Option<Span> {
        match res {
            Res::Global(g) => {
                let g = &self.resolved.globals[g.0 as usize];
                (!matches!(g.slot, GlobalSlot::Native(_))).then_some(g.span)
            }
            other => Some(self.resolved.locals[other.binding()?.0 as usize].span),
        }
    }

    /// A line of valo (one per overload): `fn json::new(input: str) -> json ! err`,
    /// `let n: int`, `x: str` (a parameter).
    fn describe(&self, res: Res) -> String {
        let (name, ann, param) = match res {
            Res::Global(g) => {
                let g = &self.resolved.globals[g.0 as usize];
                (g.name.as_str(), g.ann, false)
            }
            other => {
                let b = other.binding().expect("not a global");
                let l = &self.resolved.locals[b.0 as usize];
                (l.name.as_str(), l.ann, l.param)
            }
        };
        let sig = self.resolved.sig(res);
        match sig {
            // A fn, not a `let` bound to one.
            Some(s) if s.native.is_some() && self.def_span(res).is_none() => {
                format!("fn {}", s.label(name, &self.sm).0)
            }
            Some(s) if s.ret.is_some() && s.def.is_some() && s.def == self.def_span(res) => {
                let lines: Vec<String> = self
                    .members(s)
                    .map(|m| format!("fn {}", m.label(name, &self.sm).0))
                    .collect();
                lines.join("\n")
            }
            Some(s) => format!("let {}", s.label(name, &self.sm).0),
            None => {
                let kind = if param { "" } else { "let " };
                match ann {
                    Some(t) => format!("{kind}{name}: {}", self.sm.slice(t)),
                    // A lambda's parameter may have a type all the same (S32).
                    None => match res.binding().and_then(|b| self.resolved.inherited.get(&b)) {
                        Some(t) => format!("{kind}{name}: {t}"),
                        None => format!("{kind}{name}"),
                    },
                }
            }
        }
    }

    /// The `##` lines above a definition in a source file.
    fn doc_at(&self, span: Span) -> String {
        let file = self.sm.file_at(span.start);
        headers::doc_above(&file.text, file.offset(span.start))
    }

    /// The `##` lines above the definition.
    fn doc(&self, res: Res) -> String {
        match (self.def_span(res), self.resolved.sig(res)) {
            (Some(span), _) => {
                let param = |b: BindingId| self.resolved.locals[b.0 as usize].param;
                // The lines above a parameter belong to its fn.
                if res.binding().is_some_and(param) {
                    return String::new();
                }
                self.doc_at(span)
            }
            (None, Some(sig)) => match sig.native {
                Some(i) => {
                    let h = headers::header(i as usize);
                    headers::doc_above(h.text, h.def.name_span.start as usize)
                }
                None => String::new(),
            },
            (None, None) => String::new(),
        }
    }
}

/// The hover of a type with `@state(keep=n)` (S38): the decorator above
/// its `def`, and what its states hold.
fn state_type(def: &str, mut doc: String, keep: u16) -> (String, String) {
    let decorator = match keep {
        0 => "@state".to_string(),
        n => format!("@state(keep={n})"),
    };
    let name = def
        .strip_prefix("pub ")
        .unwrap_or(def)
        .strip_prefix("def ")
        .and_then(|d| d.split([' ', '<']).next())
        .unwrap_or("T");
    let previous = match keep {
        0 => "always `none` (it keeps no older value)".to_string(),
        _ => "the value before, or `none`".to_string(),
    };
    let note = format!(
        "A `@state` type: `{name}(…)` makes a state, a `state<{name}>` with \
         `current` (its value), `previous` ({previous}) and `stack` (the last {} \
         values, newest first). `s->set(f = v)` makes a new state; in a `with` \
         loop it queues a change for the end of the frame.",
        u32::from(keep) + 1
    );
    add_paragraph(&mut doc, &note);
    (format!("{decorator}\n{def}"), doc)
}

/// What a hover adds for the name of an open state (S38).
fn open_state_note(name: &str) -> String {
    format!(
        "An open state of a `with` loop: `{name}.current` is its value in this \
         frame; `{name}->set(f = v)` queues a change, applied at the end of the \
         frame; `on {name}.f:` runs when the field changed."
    )
}

/// `doc` with `text` as one more paragraph.
fn add_paragraph(doc: &mut String, text: &str) {
    if !doc.is_empty() {
        doc.push_str("\n\n");
    }
    doc.push_str(text);
}

/// A variable, wherever it is used from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VarId {
    Local(BindingId),
    Global(GlobalId),
}

/// The text of every function in a file that runs in a frame of its own:
/// `fn`s, methods and lambdas, in no particular order.
fn functions(program: &Program) -> Vec<Span> {
    fn function(d: &FnDef, out: &mut Vec<Span>) {
        out.push(d.span);
        expr(&d.body, out);
    }
    fn item(item: &Item, out: &mut Vec<Span>) {
        match item {
            Item::Expr(e) => expr(e, out),
            Item::Let(b) => expr(&b.init, out),
            Item::Fn(d) => function(d, out),
            Item::Def(d) => {
                out.push(d.span);
                d.methods.iter().for_each(|m| function(m, out));
            }
        }
    }
    fn expr(e: &Expr, out: &mut Vec<Span>) {
        match &e.kind {
            // `f(a, _)`: its text belongs to the code around it.
            ExprKind::Lambda(l) if matches!(l.origin, LambdaOrigin::Partial(_)) => {}
            ExprKind::Lambda(l) => {
                out.push(e.span);
                expr(&l.body, out);
            }
            ExprKind::Block(items) => items.iter().for_each(|i| item(i, out)),
            _ => e.children(&mut |x| expr(x, out)),
        }
    }
    let mut out = Vec::new();
    program.items.iter().for_each(|i| item(i, &mut out));
    out
}

/// A name or path in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Word {
    /// `area`, `shapes::area`; `->area` for a method call.
    name: String,
    span: Span,
}

/// The name or path that token `i` of `tokens` belongs to.
fn word_of(tokens: &[Token], i: usize) -> Option<Word> {
    let ident = |k: usize| match tokens.get(k).map(|t| &t.kind) {
        Some(TokenKind::Ident(n)) => Some(n.as_str()),
        _ => None,
    };
    let colons = |k: usize| {
        tokens
            .get(k)
            .is_some_and(|t| t.kind == TokenKind::ColonColon)
    };
    // The last token of the path.
    let last = match tokens.get(i)?.kind {
        TokenKind::ColonColon => i + 1,
        _ if colons(i + 1) => i + 2,
        _ => i,
    };
    let name = ident(last)?;
    // `@acc` names no value.
    if last >= 1 && tokens[last - 1].kind == TokenKind::At {
        return None;
    }
    if last >= 2 && colons(last - 1) {
        let namespace = ident(last - 2)?;
        return Some(Word {
            name: format!("{namespace}::{name}"),
            span: tokens[last - 2].span.to(tokens[last].span),
        });
    }
    // `x->area(`, not `fn f() -> area`.
    let method = last >= 1
        && tokens[last - 1].kind == TokenKind::Arrow
        && tokens
            .get(last + 1)
            .is_some_and(|t| t.kind == TokenKind::LParen);
    Some(Word {
        name: if method {
            format!("->{name}")
        } else {
            name.to_string()
        },
        span: tokens[last].span,
    })
}

/// The name or path at byte `offset` of `text`.
fn word_at(text: &str, offset: usize) -> Option<Word> {
    let tokens = lex(text).tokens;
    let offset = offset as u32;
    let touches = |t: &Token| t.span.start <= offset && offset <= t.span.end;
    let is_name = |t: &Token| matches!(t.kind, TokenKind::Ident(_));
    let i = tokens
        .iter()
        .position(|t| touches(t) && is_name(t))
        .or_else(|| {
            tokens
                .iter()
                .position(|t| touches(t) && t.kind == TokenKind::ColonColon)
        })?;
    word_of(&tokens, i)
}

/// The variable that the word at byte `offset` of `text` reads from, and the
/// span from there to the end of the word: `rows` and `rows[0].id` at `id`.
/// `None` if a call comes in between, as in `f(1).id`.
fn path_at(text: &str, offset: usize) -> Option<(Word, Span)> {
    let tokens = lex(text).tokens;
    let kind = |k: usize| tokens.get(k).map(|t| &t.kind);
    let is_name = |k: usize| {
        matches!(
            kind(k),
            Some(TokenKind::Ident(_) | TokenKind::Kw(Keyword::SelfValue))
        )
    };
    let at = offset as u32;
    let i = (0..tokens.len())
        .find(|&k| is_name(k) && tokens[k].span.start <= at && at <= tokens[k].span.end)?;
    let mut first = i;
    while first >= 2 && kind(first - 1) == Some(&TokenKind::Dot) {
        first -= 2;
        // Over `[…]`, to what is indexed.
        while kind(first) == Some(&TokenKind::RBracket) {
            let mut depth = 0;
            first = (0..=first).rev().find(|&k| {
                match tokens[k].kind {
                    TokenKind::RBracket => depth += 1,
                    TokenKind::LBracket => depth -= 1,
                    _ => {}
                }
                depth == 0
            })?;
            first = first.checked_sub(1)?;
        }
        if !is_name(first) {
            return None;
        }
    }
    let root = match kind(first) {
        Some(TokenKind::Kw(_)) => Word {
            name: "self".to_string(),
            span: tokens[first].span,
        },
        _ => word_of(&tokens, first)?,
    };
    // Hovering the module of `m::limit` means the whole path.
    let end = tokens[i].span.end.max(root.span.end) as usize;
    let span = Span::new(root.span.start as usize, end);
    Some((root, span))
}

/// The keyword `in` at byte `offset` of `text` (of `x in v`, `x not in v`,
/// or a comprehension's `for x in xs`, which has no method to show).
fn in_at(text: &str, offset: usize) -> Option<Word> {
    let offset = offset as u32;
    let tokens = lex(text).tokens;
    let t = tokens.iter().find(|t| {
        t.kind == TokenKind::Kw(Keyword::In) && t.span.start <= offset && offset <= t.span.end
    })?;
    Some(Word {
        name: "in".to_string(),
        span: t.span,
    })
}

/// The names of the fns around byte `offset` of `text`: the lines above that
/// are indented less, and the line itself. Works for half-typed code.
fn enclosing_fns(text: &str, offset: usize) -> Vec<String> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut out = Vec::new();
    let mut deepest = usize::MAX;
    for line in text[..offset].lines().rev() {
        if line.trim().is_empty() || indent(line) >= deepest {
            continue;
        }
        deepest = indent(line);
        let words: Vec<&str> = line
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|w| !w.is_empty())
            .collect();
        let fn_at = words.iter().take(3).position(|w| *w == "fn");
        out.extend(fn_at.and_then(|i| words.get(i + 1)).map(|n| n.to_string()));
    }
    out
}

/// A call whose `)` comes after the cursor (or not at all yet).
#[derive(Debug, PartialEq, Eq)]
struct OpenCall {
    callee: Word,
    /// How many positional arguments come before the one at the cursor,
    /// counting a value piped in.
    position: usize,
    /// The name of the keyword argument at the cursor.
    keyword: Option<String>,
}

/// The innermost call around byte `offset` of `text`, found by walking over
/// the tokens before it: that works for half-typed code too.
fn open_call(text: &str, offset: usize) -> Option<OpenCall> {
    let tokens = lex(text).tokens;
    /// An open bracket: the index of its token, the top-level commas after
    /// it, and whether an argument is `_`.
    struct Open {
        at: usize,
        commas: usize,
        last_comma: usize,
        placeholder: bool,
    }
    let mut stack: Vec<Open> = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        if t.span.end as usize > offset || t.kind == TokenKind::Eof {
            break;
        }
        match &t.kind {
            TokenKind::LParen
            | TokenKind::LBracket
            | TokenKind::LBrace
            | TokenKind::InterpStart => stack.push(Open {
                at: i,
                commas: 0,
                last_comma: i,
                placeholder: false,
            }),
            TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace | TokenKind::InterpEnd => {
                stack.pop();
            }
            TokenKind::Comma => {
                if let Some(open) = stack.last_mut() {
                    open.commas += 1;
                    open.last_comma = i;
                }
            }
            TokenKind::Ident(n) if n == "_" => {
                if let Some(open) = stack.last_mut() {
                    open.placeholder = true;
                }
            }
            // These never stand inside brackets: an earlier bracket was not
            // closed.
            TokenKind::Kw(
                Keyword::Let
                | Keyword::Fn
                | Keyword::Def
                | Keyword::Pub
                | Keyword::Import
                | Keyword::From,
            ) => stack.clear(),
            _ => {}
        }
    }
    let is_call = |open: &Open| {
        let callee = word_of(&tokens, open.at.checked_sub(1)?)?;
        let first = tokens
            .iter()
            .position(|t| t.span.start == callee.span.start)?;
        let before = first.checked_sub(1).map(|k| &tokens[k].kind);
        // `fn area(` defines, `area(` calls.
        let defines = before == Some(&TokenKind::Kw(Keyword::Fn));
        // The `(` must touch its callee (after a newline it is a group).
        let touches = tokens[open.at].span.start == callee.span.end;
        (tokens[open.at].kind == TokenKind::LParen && !defines && touches)
            .then_some((callee, before == Some(&TokenKind::PipeGt)))
    };
    let (open, (callee, piped)) = stack.iter().rev().find_map(|o| Some((o, is_call(o)?)))?;
    // The argument at the cursor starts after the last comma: `name =`?
    let keyword = match &tokens[open.last_comma + 1..] {
        [a, b, ..] if b.kind == TokenKind::Eq && b.span.end as usize <= offset => match &a.kind {
            TokenKind::Ident(n) => Some(n.clone()),
            _ => None,
        },
        _ => None,
    };
    Some(OpenCall {
        callee,
        position: open.commas + usize::from(piped && !open.placeholder),
        keyword,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The call at the `^` in `src`: callee, position, keyword.
    fn call(src: &str) -> Option<(String, usize, Option<String>)> {
        let at = src.find('^').unwrap();
        let text = src.replace('^', "");
        open_call(&text, at).map(|c| (c.callee.name, c.position, c.keyword))
    }

    fn some(
        name: &str,
        position: usize,
        keyword: Option<&str>,
    ) -> Option<(String, usize, Option<String>)> {
        Some((name.to_string(), position, keyword.map(str::to_string)))
    }

    #[test]
    fn open_calls() {
        assert_eq!(call("f(^)"), some("f", 0, None));
        assert_eq!(call("f(^"), some("f", 0, None));
        assert_eq!(call("f(1, ^"), some("f", 1, None));
        assert_eq!(call("f(1, 2^)\ng(3)"), some("f", 1, None));
        assert_eq!(call("f(g(1, 2), ^)"), some("f", 1, None));
        assert_eq!(call("f(g(1, ^2))"), some("g", 1, None));
        assert_eq!(call("f([1, 2, ^3])"), some("f", 0, None));
        assert_eq!(call("m::f(1, (2 + ^3))"), some("m::f", 1, None));
        assert_eq!(call("f(1, end=^)"), some("f", 1, Some("end")));
        assert_eq!(call("print('{f(1, ^)}')"), some("f", 1, None));
        // A piped value is the first argument, unless `_` says otherwise.
        assert_eq!(call("x |> f(^)"), some("f", 1, None));
        assert_eq!(call("x |> f(1, _, ^)"), some("f", 2, None));
        // No call.
        assert_eq!(call("f(1)^"), None);
        assert_eq!(call("(1 + ^2)"), None);
        assert_eq!(call("fn f(a: ^int) -> int = a"), None);
        // An unclosed bracket on an earlier line.
        assert_eq!(call("f(1\nlet x = ^2"), None);
    }

    #[test]
    fn decorators_are_no_calls() {
        assert_eq!(call("@acc(a = ^0)"), None);
        assert_eq!(call("@acc(a = f(^0))"), some("f", 0, None));
        assert!(word_at("@acc(a = 0)", 2).is_none());
        assert!(word_at("@acc(a = 0)", 5).is_some());
    }

    #[test]
    fn enclosing() {
        let fns = |src: &str| {
            let at = src.find('^').unwrap();
            enclosing_fns(&src.replace('^', ""), at)
        };
        assert_eq!(fns("fn f() -> int\n    1\nfn g() -> int =\n    g(^"), ["g"]);
        let src = "pub fn f() -> int\n    fn g() -> int\n        1\n\n    let x = 1\n    f(^)";
        assert_eq!(fns(src), ["f"]);
        assert_eq!(fns("fn f() -> int\n    fn g() -> int = f(^"), ["g", "f"]);
        assert!(fns("fn f() -> int\n    1\nf(^").is_empty());
    }

    #[test]
    fn debugger_paths() {
        let path = |src: &str| {
            let at = src.find('^').unwrap();
            let text = src.replace('^', "");
            path_at(&text, at).map(|(root, span)| {
                let text = &text[span.start as usize..span.end as usize];
                (root.name, text.to_string())
            })
        };
        let some = |root: &str, text: &str| Some((root.to_string(), text.to_string()));
        assert_eq!(path("c.curr^ent.n"), some("c", "c.current"));
        assert_eq!(path("c.current.n^"), some("c", "c.current.n"));
        assert_eq!(path("^c.current.n"), some("c", "c"));
        assert_eq!(
            path("rows[f(1)[0]][2].i^d"),
            some("rows", "rows[f(1)[0]][2].id")
        );
        assert_eq!(path("rows[^i]"), some("i", "i"));
        assert_eq!(path("m::li^mit"), some("m::limit", "m::limit"));
        assert_eq!(path("self.^x"), some("self", "self.x"));
        assert_eq!(path("print('a {b^} c')"), some("b", "b"));
        for none in ["f(1).i^d", "1 +^ 2", "'a^b'", "# a^b", "i^f x: 1"] {
            assert_eq!(path(none), None, "{none}");
        }
    }

    #[test]
    fn words() {
        let name = |text: &str, at| word_at(text, at).map(|w| w.name);
        assert_eq!(name("a + foo", 5), Some("foo".into()));
        assert_eq!(name("a + foo", 7), Some("foo".into()));
        assert_eq!(name("a + foo", 3), None);
        for at in 0..=6 {
            assert_eq!(name("m::foo(1)", at), Some("m::foo".into()), "{at}");
        }
    }
}
