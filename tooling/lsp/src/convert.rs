//! # Compiler diagnostics → LSP diagnostics (`convert.rs`)
//!
//! **What this file is:** the translation from the compiler's error type
//! (`valo_compiler::diagnostic::Diagnostic`: code, message, byte spans,
//! labels, help lines) to the LSP `Diagnostic` the editor draws as a squiggle
//! with a hover message.
//!
//! | valo `Diagnostic`      | LSP `Diagnostic`                                   |
//! |------------------------|----------------------------------------------------|
//! | `primary` (byte span)  | `range` (line + UTF-16 column, via `LineIndex`)    |
//! | `code` (`E0101`)       | `code`, shown next to the message                  |
//! | `message` + `label` + `help` | `message` (one text, several lines)          |
//! | `secondary` spans      | `relatedInformation` (clickable locations)         |
//! | (always an error)      | `severity = ERROR`, `source = "valo"`              |
//!
//! ## Where to change things
//!
//! | I want to…                               | Look at                         |
//! |------------------------------------------|---------------------------------|
//! | warnings / hints (once the compiler has them) | `severity` in `diagnostic`  |
//! | link each code to its documentation      | set `code_description`          |
//! | quick fixes from `help` lines (L4)       | keep `help` structured in `data`, read it in a code-action handler |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - iterator `map` + `collect` into a `Vec` (*Closures and iterators*).
//! - `bool::then_some` to build an `Option` "only if not empty" (*Option and Result*).

use std::str::FromStr;

use lsp_types::{
    DiagnosticRelatedInformation, DiagnosticSeverity, Location, NumberOrString, Range, Uri,
};
use valo_compiler::diagnostic::Diagnostic;
use valo_compiler::span::{SourceMap, Span};

use crate::line_index::LineIndex;

/// Converts positions of one compiled program. Every file of its source map
/// must be named by its URI.
pub struct Converter<'a> {
    sm: &'a SourceMap,
    /// Per file of `sm`.
    files: Vec<(Uri, LineIndex)>,
}

impl<'a> Converter<'a> {
    /// Index every file of `sm`; `None` if a file's name is not a URI.
    pub fn new(sm: &'a SourceMap) -> Option<Converter<'a>> {
        let files = sm
            .files()
            .iter()
            .map(|f| Some((Uri::from_str(&f.name).ok()?, LineIndex::new(&f.text))))
            .collect::<Option<Vec<_>>>()?;
        Some(Converter { sm, files })
    }

    /// The document and LSP range of a span.
    pub fn location(&self, span: Span) -> Location {
        let i = self.sm.file_index(span.start);
        let file = &self.sm.files()[i];
        let (uri, ix) = &self.files[i];
        // `LineIndex` works with byte offsets within the document.
        let at = |pos| ix.position(&file.text, file.offset(pos) as u32);
        Location::new(uri.clone(), Range::new(at(span.start), at(span.end)))
    }

    /// Convert one compiler diagnostic, and say which document it is in.
    pub fn diagnostic(&self, d: &Diagnostic) -> (Uri, lsp_types::Diagnostic) {
        let location = self.location(d.primary);
        (location.uri.clone(), self.convert(location.range, d))
    }

    fn convert(&self, range: Range, d: &Diagnostic) -> lsp_types::Diagnostic {
        let mut message = d.message.clone();
        if !d.label.is_empty() {
            message.push('\n');
            message.push_str(&d.label);
        }
        for help in &d.help {
            message.push_str("\nhelp: ");
            message.push_str(help);
        }

        let related: Vec<DiagnosticRelatedInformation> = d
            .secondary
            .iter()
            // An editor cannot open the standard modules.
            .filter(|(span, _)| !self.sm.file_at(span.start).std)
            .map(|(span, text_)| DiagnosticRelatedInformation {
                location: self.location(*span),
                message: text_.clone(),
            })
            .collect();

        lsp_types::Diagnostic {
            range,
            severity: Some(DiagnosticSeverity::ERROR),
            code: Some(NumberOrString::String(d.code.to_string())),
            source: Some("valo".to_string()),
            message,
            // RUST: `cond.then_some(value)` is `Some(value)` if `cond`, else `None`.
            related_information: (!related.is_empty()).then_some(related),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lsp_types::Position;
    use pretty_assertions::assert_eq;

    /// Positions count from the start of their own document, and a label in
    /// another file links to that document.
    #[test]
    fn locations_are_per_document() {
        let mut sm = SourceMap::new("file:///a.vl", "one\ntwo\n");
        sm.add("file:///b.vl", "x\nyy zz\n");
        let b = sm.files()[1].base as usize;
        let d = Diagnostic::new("E0201", "m", Span::new(b + 5, b + 7)).with(Span::new(4, 7), "see");
        let (uri, out) = Converter::new(&sm).unwrap().diagnostic(&d);
        assert_eq!(uri.as_str(), "file:///b.vl");
        assert_eq!(
            out.range,
            Range::new(Position::new(1, 3), Position::new(1, 5))
        );
        let related = &out.related_information.unwrap()[0].location;
        assert_eq!(related.uri.as_str(), "file:///a.vl");
        assert_eq!(related.range.start, Position::new(1, 0));
    }

    #[test]
    fn converts_all_parts() {
        let text = "let x = 1\nlet x2 = ä + y\n";
        let sm = SourceMap::new("file:///t.vl", text);
        let y = text.find('y').unwrap();
        let d = Diagnostic::new("E0201", "unknown name `y`", Span::new(y, y + 1))
            .label("not defined")
            .with(Span::new(4, 5), "did you mean this?")
            .help("define `y` before using it");
        let (uri, out) = Converter::new(&sm).unwrap().diagnostic(&d);
        assert_eq!(uri.as_str(), "file:///t.vl");
        // `ä` is 2 bytes but one UTF-16 unit: `y` is at column 13, not 14.
        assert_eq!(
            out.range,
            Range::new(Position::new(1, 13), Position::new(1, 14))
        );
        assert_eq!(out.code, Some(NumberOrString::String("E0201".into())));
        assert_eq!(
            out.message,
            "unknown name `y`\nnot defined\nhelp: define `y` before using it"
        );
        let related = out.related_information.unwrap();
        assert_eq!(
            related[0].location.range,
            Range::new(Position::new(0, 4), Position::new(0, 5))
        );
        assert_eq!(related[0].message, "did you mean this?");
    }
}
