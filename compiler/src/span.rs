//! # Source positions (`span.rs`)
//!
//! **What this file is:** how the compiler remembers *where* in the source
//! text something came from. A `Span` is a half-open byte range
//! `[start, end)`; every token, AST node and emitted instruction carries one,
//! so any error — at compile time or at runtime — can point at the exact
//! source characters. A `SourceMap` owns the text of every file of a program
//! and converts positions to a file and a human `line:column`.
//!
//! **Pipeline position:** used by every stage (lexer, parser, codegen,
//! diagnostics). `Span` converts to the VM's `SrcSpan` (in
//! `vm/src/chunk.rs`) when it is stored in bytecode.
//!
//! **Textbook chapter:** `docs/impl/02-source-text-and-spans.md`.
//!
//! ## Where to change things
//!
//! | I want to…                              | Look at                              |
//! |-----------------------------------------|--------------------------------------|
//! | change how columns are counted (tabs?)  | `SourceFile::line_col`               |
//! | change how files share one position range | `SourceMap` (and its VM twin, `chunk::FileDesc`) |
//!
//! Spans store byte positions because slicing Rust strings is by byte; line
//! and column are computed only when an error is printed. A program may have
//! several files: their positions do not overlap (see `SourceMap`), so a span
//! needs no file id. In the first (often only) file a position is simply the
//! byte offset.
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `impl From<Span> for SrcSpan` — conversion usable as `span.into()` (*Traits, impl and derive*).
//! - `impl Into<String>` parameters (*Strings and characters*).
//! - `u32` vs `usize` and `as` casts (*Integer types and casts*).

use std::ops::Range;

use valo_vm::chunk::SrcSpan;

/// Half-open byte range of positions (see [`SourceMap`]), within one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Span {
    /// First byte.
    pub start: u32,
    /// One past the last byte.
    pub end: u32,
}

impl Span {
    /// Construct a span.
    pub fn new(start: usize, end: usize) -> Span {
        Span {
            start: start as u32,
            end: end as u32,
        }
    }

    /// Smallest span covering both.
    pub fn to(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    /// The same span, `by` positions later.
    pub fn shifted(self, by: u32) -> Span {
        Span {
            start: self.start + by,
            end: self.end + by,
        }
    }
}

impl From<Span> for SrcSpan {
    fn from(s: Span) -> SrcSpan {
        SrcSpan::new(s.start, s.end)
    }
}

impl From<SrcSpan> for Span {
    fn from(s: SrcSpan) -> Span {
        Span {
            start: s.start,
            end: s.end,
        }
    }
}

/// One source file and its line index.
#[derive(Debug, Clone)]
pub struct SourceFile {
    /// Display name (path as given on the command line).
    pub name: String,
    /// Full text.
    pub text: String,
    /// Position of the first byte of this file (see [`SourceMap`]).
    pub base: u32,
    /// Part of valo itself (`std/json.vl`), not a file on disk.
    pub std: bool,
    /// Byte offset *within this file* at which each line starts.
    pub line_starts: Vec<u32>,
}

impl SourceFile {
    /// Position just past the last byte (where the EOF token is).
    pub fn end(&self) -> u32 {
        self.base + self.text.len() as u32
    }

    /// `pos` as a byte offset into `text`, clamped to the text.
    pub fn offset(&self, pos: u32) -> usize {
        (pos.saturating_sub(self.base) as usize).min(self.text.len())
    }

    /// `span` as a byte range of `text`, clamped to the text.
    pub fn range(&self, span: Span) -> Range<usize> {
        let start = self.offset(span.start);
        start..self.offset(span.end).max(start)
    }

    /// 1-based line and 1-based column (in characters) of a position.
    pub fn line_col(&self, pos: u32) -> (u32, u32) {
        let offset = self.offset(pos);
        let line = match self.line_starts.binary_search(&(offset as u32)) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        let start = self.line_starts[line] as usize;
        // RUST: `&self.text[a..b]` borrows a slice of the string by *byte*
        // range; `.chars().count()` counts Unicode characters in it, so a
        // 2-byte `ä` counts as one column.
        let col = self.text[start..offset].chars().count();
        (line as u32 + 1, col as u32 + 1)
    }
}

/// Every source file of one program, laid out end to end in one range of
/// positions (Go's `token.FileSet`, rustc's `SourceMap`):
///
/// ```text
///   file 0 "main.vl"        file 1 "lib/json.vl"
///   base 0, 10 bytes        base 11, 20 bytes
///   [ 0 ........ 9 ] EOF=10 [ 11 ........ 30 ] EOF=31
/// ```
///
/// A position alone says which file it is in, so spans need no file id. The
/// next file starts one past the previous file's EOF position, so that an
/// error at the end of one file is never taken for the start of the next.
#[derive(Debug, Clone)]
pub struct SourceMap {
    /// Never empty; the program's main file is first. Sorted by `base`.
    files: Vec<SourceFile>,
}

impl SourceMap {
    /// A map holding one file (the program's main file).
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> SourceMap {
        let mut map = SourceMap { files: Vec::new() };
        map.add(name, text);
        map
    }

    /// Add a file and return its index in [`SourceMap::files`].
    pub fn add(&mut self, name: impl Into<String>, text: impl Into<String>) -> usize {
        let text = text.into();
        let line_starts = valo_vm::chunk::line_starts(&text);
        let base = self.files.last().map_or(0, |f| f.end() + 1);
        self.files.push(SourceFile {
            name: name.into(),
            text,
            base,
            std: false,
            line_starts,
        });
        self.files.len() - 1
    }

    /// Add a file that is embedded in valo.
    pub fn add_std(&mut self, name: impl Into<String>, text: &str) -> usize {
        let i = self.add(name, text);
        self.files[i].std = true;
        i
    }

    /// All files, in order of their `base`.
    pub fn files(&self) -> &[SourceFile] {
        &self.files
    }

    /// The program's main file.
    pub fn main(&self) -> &SourceFile {
        &self.files[0]
    }

    /// Index in [`SourceMap::files`] of the file that contains a position
    /// (the same index as in the VM's `Program::files`).
    pub fn file_index(&self, pos: u32) -> usize {
        // `partition_point` counts the files that start at or before `pos`;
        // the last of them contains it. File 0 has base 0, so there is one.
        self.files.partition_point(|f| f.base <= pos) - 1
    }

    /// The file that contains a position.
    pub fn file_at(&self, pos: u32) -> &SourceFile {
        &self.files[self.file_index(pos)]
    }

    /// 1-based line and 1-based column (in characters) of a position, within
    /// its file.
    pub fn line_col(&self, pos: u32) -> (u32, u32) {
        self.file_at(pos).line_col(pos)
    }

    /// Text covered by a span.
    pub fn slice(&self, span: Span) -> &str {
        let file = self.file_at(span.start);
        &file.text[file.range(span)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_share_one_position_range() {
        let mut sm = SourceMap::new("a.vl", "ab\ncd");
        assert_eq!(sm.add("b.vl", "x\nä y"), 1);
        // a.vl: 0..5, EOF at 5. b.vl starts at 6: "x" 6, "\n" 7, "ä" 8..10.
        assert_eq!(sm.files()[1].base, 6);
        let at = |pos| {
            let (l, c) = sm.line_col(pos);
            (sm.file_at(pos).name.as_str(), l, c)
        };
        assert_eq!(at(0), ("a.vl", 1, 1));
        assert_eq!(at(4), ("a.vl", 2, 2));
        assert_eq!(at(5), ("a.vl", 2, 3)); // EOF of a.vl, not the start of b.vl
        assert_eq!(at(6), ("b.vl", 1, 1));
        assert_eq!(at(11), ("b.vl", 2, 3));
        assert_eq!(at(sm.files()[1].end()), ("b.vl", 2, 4));
        assert_eq!(at(999), ("b.vl", 2, 4)); // clamped to the last file's end
        assert_eq!(sm.slice(Span::new(3, 5)), "cd");
        assert_eq!(sm.slice(Span::new(8, 10)), "ä");
    }

    #[test]
    fn empty_files_keep_their_own_position() {
        let mut sm = SourceMap::new("a.vl", "");
        sm.add("b.vl", "");
        sm.add("c.vl", "z");
        let names: Vec<_> = (0..3).map(|p| sm.file_at(p).name.as_str()).collect();
        assert_eq!(names, ["a.vl", "b.vl", "c.vl"]);
    }

    #[test]
    fn line_col_counts_chars() {
        let sm = SourceMap::new("t.vl", "ab\nä+c\n");
        assert_eq!(sm.line_col(0), (1, 1));
        assert_eq!(sm.line_col(3), (2, 1));
        assert_eq!(sm.line_col(5), (2, 2)); // after 2-byte 'ä'
        assert_eq!(sm.line_col(8), (3, 1));
    }
}
