//! # Names and paths in a paused program (`names.rs`)
//!
//! **What this file is:** two things that hover, Watch and logpoints need
//! before they can read a value.
//!
//! - [`Path`] is the text they send, parsed: a name followed by fields and
//!   indexes (`c.current.n`, `rows[0]['id']`, `json::limit`). A path only
//!   *reads*, so it is safe in a paused program; calls and operators are not
//!   paths.
//! - [`Names`] knows which function every variable belongs to, from the debug
//!   info of the compiled program. It lets a hover say *why* a name has no
//!   value ("not captured by `f`"), and keeps it from showing a variable of
//!   the same name from another function.
//!
//! **Textbook chapter:** `docs/impl/13-debugger.md` (§13.5).
//!
//! ## Where to change things
//!
//! | I want to…                              | Look at                      |
//! |-----------------------------------------|------------------------------|
//! | accept more than names, `.f` and `[i]`  | `Path::read`                 |
//! | how a name is looked up in a frame      | `program::DapHook::lookup`   |
//! | where a function begins and ends        | `Names::add`                 |

use std::collections::HashMap;
use std::rc::Rc;

use valo_compiler::lexer::lex;
use valo_compiler::span::SourceMap;
use valo_compiler::token::{Keyword, Token, TokenKind};
use valo_vm::chunk::{Program, Proto};
use valo_vm::value::Value;

/// A name and what is read from its value: `rows[0].id`.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    /// `rows`, or `json::limit`.
    pub name: String,
    /// `[0]`, `.id`.
    pub steps: Vec<Step>,
}

/// One step into a value.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// `.id`
    Field(Rc<str>),
    /// `[0]`, `['key']`
    Index(Value),
    /// `[i]`: the index is itself a path.
    IndexPath(Path),
}

impl Path {
    /// `text` as a path, if it is one.
    pub fn parse(text: &str) -> Option<Path> {
        let lexed = lex(text);
        if !lexed.diags.is_empty() {
            return None;
        }
        let layout = |t: &Token| {
            matches!(
                t.kind,
                TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent | TokenKind::Eof
            )
        };
        let kinds: Vec<TokenKind> = lexed
            .tokens
            .into_iter()
            .filter(|t| !layout(t))
            .map(|t| t.kind)
            .collect();
        match Path::read(&kinds)? {
            (path, []) => Some(path),
            _ => None,
        }
    }

    /// The path that `tokens` start with, and the tokens after it.
    fn read(tokens: &[TokenKind]) -> Option<(Path, &[TokenKind])> {
        // RUST: slice patterns match the first elements and bind the rest.
        let (name, mut rest) = match tokens {
            [
                TokenKind::Ident(module),
                TokenKind::ColonColon,
                TokenKind::Ident(name),
                rest @ ..,
            ] => (format!("{module}::{name}"), rest),
            [TokenKind::Ident(name), rest @ ..] if name != "_" => (name.clone(), rest),
            [TokenKind::Kw(Keyword::SelfValue), rest @ ..] => ("self".to_string(), rest),
            _ => return None,
        };
        let mut steps = Vec::new();
        loop {
            match rest {
                [TokenKind::Dot, TokenKind::Ident(field), after @ ..] => {
                    steps.push(Step::Field(field.as_str().into()));
                    rest = after;
                }
                [TokenKind::LBracket, inner @ ..] => {
                    let (step, after) = match inner {
                        [TokenKind::Int(i), after @ ..] => (Step::Index(Value::Int(*i)), after),
                        [TokenKind::Kw(Keyword::True), after @ ..] => {
                            (Step::Index(Value::Bool(true)), after)
                        }
                        [TokenKind::Kw(Keyword::False), after @ ..] => {
                            (Step::Index(Value::Bool(false)), after)
                        }
                        [
                            TokenKind::StrStart,
                            TokenKind::StrText(s),
                            TokenKind::StrEnd,
                            after @ ..,
                        ] => (Step::Index(Value::Str(s.as_str().into())), after),
                        [TokenKind::StrStart, TokenKind::StrEnd, after @ ..] => {
                            (Step::Index(Value::Str("".into())), after)
                        }
                        _ => {
                            let (path, after) = Path::read(inner)?;
                            (Step::IndexPath(path), after)
                        }
                    };
                    let [TokenKind::RBracket, after @ ..] = after else {
                        return None;
                    };
                    steps.push(step);
                    rest = after;
                }
                _ => return Some((Path { name, steps }, rest)),
            }
        }
    }
}

/// A place in a source file, as the client sends it: 1-based, the column in
/// UTF-16 units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct At {
    /// Index in `SourceMap::files`.
    pub file: usize,
    pub line: u32,
    pub column: u32,
}

impl At {
    /// As a position of the source map; `None` outside of the text.
    fn position(self, sm: &SourceMap) -> Option<u32> {
        let file = sm.files().get(self.file)?;
        let line = (self.line as usize).checked_sub(1)?;
        let start = *file.line_starts.get(line)?;
        let mut units = self.column.saturating_sub(1) as usize;
        let mut offset = start;
        for c in file.text[start as usize..].chars() {
            if units == 0 || c == '\n' {
                break;
            }
            units = units.saturating_sub(c.len_utf16());
            offset += c.len_utf8() as u32;
        }
        Some(file.base + offset)
    }
}

/// Index of a function in [`Names`].
pub type FnId = usize;

/// One function of the program.
#[derive(Debug)]
struct FnNames {
    name: Rc<str>,
    /// The function around it; `None` for the top-level code of a file.
    parent: Option<FnId>,
    /// First and last position of its source text.
    extent: (u32, u32),
    /// The names of its parameters and `let`s.
    locals: Vec<Rc<str>>,
}

/// Every function of a program and the names of its variables.
#[derive(Debug, Default)]
pub struct Names {
    fns: Vec<FnNames>,
    // Raw pointers are identity keys here, never read (as in `LineTable`).
    ids: HashMap<*const Proto, FnId>,
}

impl Names {
    pub fn new(program: &Program) -> Names {
        let mut names = Names::default();
        for top in program.inits.iter().chain([&program.main]) {
            names.add(top, None);
        }
        names
    }

    /// Add a function and those inside it; returns where its text ends.
    fn add(&mut self, proto: &Rc<Proto>, parent: Option<FnId>) -> u32 {
        let id = self.fns.len();
        self.ids.insert(Rc::as_ptr(proto), id);
        // `def_span` is only the name of a `fn`; the text goes on to the end
        // of its last expression.
        let own = proto.spans.iter().map(|s| s.end).max().unwrap_or(0);
        let mut end = own.max(proto.def_span.end);
        self.fns.push(FnNames {
            name: Rc::clone(&proto.name),
            parent,
            extent: (proto.def_span.start, end),
            locals: proto.locals.iter().map(|l| Rc::clone(&l.name)).collect(),
        });
        for child in &proto.protos {
            end = end.max(self.add(child, Some(id)));
        }
        self.fns[id].extent.1 = end;
        end
    }

    /// The entry of a running function.
    pub fn id(&self, proto: &Rc<Proto>) -> Option<FnId> {
        self.ids.get(&Rc::as_ptr(proto)).copied()
    }

    /// Display name of a function.
    pub fn name(&self, id: FnId) -> &str {
        &self.fns[id].name
    }

    /// For a function without a name of its own (`<lambda@3:9>`): the nearest
    /// `fn` around it.
    pub fn home(&self, id: FnId) -> Option<&str> {
        let named = |id: &FnId| !self.fns[*id].name.starts_with('<');
        if named(&id) {
            return None;
        }
        self.outwards(id).find(named).map(|f| self.name(f))
    }

    /// Whether `id` is what `name` means in the code right around it: a
    /// local `fn`, which does not capture itself.
    pub fn is_called(&self, id: FnId, name: &str, around: FnId) -> bool {
        *self.fns[id].name == *name && self.fns[id].parent == Some(around)
    }

    /// The innermost function whose text contains a place.
    pub fn fn_at(&self, sm: &SourceMap, at: At) -> Option<FnId> {
        let pos = at.position(sm)?;
        let around = |f: &FnNames| match f.parent {
            Some(_) => f.extent.0 <= pos && pos <= f.extent.1,
            // Top-level code: the whole file.
            None => sm.file_index(f.extent.0) == at.file,
        };
        let found = self.fns.iter().enumerate().filter(|(_, f)| around(f));
        // Functions nest, so the one that starts last is the innermost.
        found
            .max_by_key(|(id, f)| (f.parent.is_some(), f.extent.0, *id))
            .map(|(id, _)| id)
    }

    /// The function that a variable `name` used in `from` belongs to: `from`
    /// or the nearest function around it that has one. `None`: a top-level
    /// name, or none at all.
    pub fn owner(&self, from: FnId, name: &str) -> Option<FnId> {
        self.outwards(from)
            .find(|&id| self.fns[id].locals.iter().any(|l| **l == *name))
    }

    /// Some function with a variable `name`, if possible one inside `near`.
    pub fn anywhere(&self, near: FnId, name: &str) -> Option<FnId> {
        let has = |id: &FnId| self.fns[*id].locals.iter().any(|l| **l == *name);
        let all = || (0..self.fns.len()).filter(has);
        all()
            .find(|&id| self.encloses(near, id))
            .or_else(|| all().next())
    }

    /// Whether `inner` is `outer` or inside it.
    pub fn encloses(&self, outer: FnId, inner: FnId) -> bool {
        self.outwards(inner).any(|id| id == outer)
    }

    /// `from` and the functions around it, innermost first.
    fn outwards(&self, from: FnId) -> impl Iterator<Item = FnId> {
        std::iter::successors(Some(from), |&id| self.fns[id].parent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        let p = Path::parse("c.current.n").unwrap();
        assert_eq!(p.name, "c");
        assert_eq!(
            p.steps,
            [Step::Field("current".into()), Step::Field("n".into())]
        );
        let p = Path::parse("m::xs[0]['a'][i.j]").unwrap();
        assert_eq!(p.name, "m::xs");
        assert_eq!(p.steps[0], Step::Index(Value::Int(0)));
        assert_eq!(p.steps[1], Step::Index(Value::Str("a".into())));
        assert_eq!(p.steps[2], Step::IndexPath(Path::parse("i.j").unwrap()));
        for text in [
            "", "x + 1", "f(1)", "1", "'a'", "x.", "x[", "x[]", "if", "_", "x y", "# x",
        ] {
            assert_eq!(Path::parse(text), None, "{text}");
        }
    }

    #[test]
    fn places_count_utf16_units() {
        let sm = SourceMap::new("t.vl", "a\n'😀' + x\n");
        let at = |line, column| {
            At {
                file: 0,
                line,
                column,
            }
            .position(&sm)
        };
        assert_eq!(at(1, 1), Some(0));
        // `'` 1, the emoji 2 units and 4 bytes, `' + ` 4.
        assert_eq!(at(2, 8), Some(2 + 1 + 4 + 4));
        // Past the end of a line: its end.
        assert_eq!(at(1, 99), Some(1));
        assert_eq!(at(9, 1), None);
    }
}
