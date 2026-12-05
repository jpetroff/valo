//! # What is seen in a terminal's window (`common/screen.rs`, Linux)
//!
//! **What this file is:** [`Screen`], a terminal emulator as small as the tests
//! need it. It is fed with what a program writes to a [`super::pty::Pty`], and
//! knows what its window then shows, where the cursor is, and what has been
//! scrolled out of the window. So a test can tell that a frame is drawn over
//! itself and not over the text above it.
//!
//! ```text
//! let mut s = Screen::new(20, 4, Grow::Blank);
//! s.feed("one\r\ntwo\r\n\x1b[1Athree");
//! assert_eq!(s.lines(), ["one", "three"]);
//! ```
//!
//! - Understood: text, `\r`, `\n`, `ESC[nA`, `ESC[K`, `ESC[2K`, `ESC[J`,
//!   `ESC[?25l`, `ESC[?25h`. `ESC[…m` is ignored. Anything else fails the test.
//! - Text that reaches the last column leaves the cursor **in** it: the next
//!   character starts a line, `\r` and `\n` do not (as in xterm and others). An
//!   erase then takes the last character with it.
//! - A change of the width wraps the lines anew, as most terminals do (VTE, kitty,
//!   iTerm2, Windows Terminal, tmux; xterm does not).
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

use valo_vm::tty::width;

/// What fills a window that becomes higher.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grow {
    /// Empty lines at the bottom.
    Blank,
    /// Lines that had been scrolled out.
    History,
}

/// A row of the window, or above it.
#[derive(Clone, Default)]
struct Row {
    /// What is in each column: a character, with those that take no column;
    /// `""` in the second column of a wide one.
    cells: Vec<String>,
    /// Whether the text continues in the next row.
    wrapped: bool,
}

pub struct Screen {
    columns: usize,
    rows: usize,
    grow: Grow,
    /// All rows up to the last one that was used, also those scrolled out.
    all: Vec<Row>,
    /// The first row of the window.
    top: usize,
    /// The cursor: a row of `all`, and a column. The column is `columns` after
    /// text in the last one.
    row: usize,
    column: usize,
    pub cursor_shown: bool,
    /// An escape sequence that is not complete yet.
    pending: String,
}

impl Screen {
    pub fn new(columns: usize, rows: usize, grow: Grow) -> Screen {
        Screen {
            columns,
            rows,
            grow,
            all: vec![Row::default()],
            top: 0,
            row: 0,
            column: 0,
            cursor_shown: true,
            pending: String::new(),
        }
    }

    /// Show what a program writes.
    pub fn feed(&mut self, text: &str) {
        for c in text.chars() {
            if !self.pending.is_empty() {
                self.pending.push(c);
                let parameters = &self.pending[1..];
                if parameters.starts_with('[') && parameters.len() > 1 && c.is_ascii_alphabetic() {
                    let sequence = std::mem::take(&mut self.pending);
                    self.escape(&sequence[2..]);
                } else {
                    assert!(parameters.starts_with('['), "{parameters:?} after ESC");
                }
            } else {
                match c {
                    '\x1b' => self.pending.push(c),
                    '\r' => self.column = 0,
                    '\n' => self.line_feed(),
                    _ if c.is_control() => panic!("control character {c:?}"),
                    _ => self.put(c),
                }
            }
        }
    }

    fn escape(&mut self, sequence: &str) {
        match sequence {
            "K" => self.erase_to_end(),
            "2K" => {
                self.all[self.row].wrapped = false;
                self.all[self.row].cells.clear();
            }
            "J" => {
                self.erase_to_end();
                self.all.truncate(self.row + 1);
            }
            "?25l" => self.cursor_shown = false,
            "?25h" => self.cursor_shown = true,
            _ if sequence.ends_with('m') => {}
            _ => {
                let n = sequence
                    .strip_suffix('A')
                    .and_then(|n| {
                        if n.is_empty() {
                            Some(1)
                        } else {
                            n.parse().ok()
                        }
                    })
                    .unwrap_or_else(|| panic!("sequence ESC[{sequence}"));
                // 0 is 1, and the window ends at its top.
                let up: usize = std::cmp::max(n, 1);
                self.row = self.row.saturating_sub(up).max(self.top);
                self.column = self.column.min(self.columns - 1);
            }
        }
    }

    fn erase_to_end(&mut self) {
        let column = self.column.min(self.columns - 1);
        let row = &mut self.all[self.row];
        row.cells.truncate(column);
        row.wrapped = false;
    }

    fn line_feed(&mut self) {
        self.row += 1;
        if self.row == self.all.len() {
            self.all.push(Row::default());
        }
        if self.row == self.top + self.rows {
            self.top += 1;
        }
    }

    fn put(&mut self, c: char) {
        let w = width(&c.to_string());
        if w == 0 {
            let cells = &mut self.all[self.row].cells;
            let at = self.column.min(cells.len());
            let base = cells[..at].iter_mut().rev().find(|cell| !cell.is_empty());
            return base.expect("a character before").push(c);
        }
        if self.column + w > self.columns && self.column > 0 {
            self.all[self.row].wrapped = true;
            self.line_feed();
            self.column = 0;
        }
        let cells = &mut self.all[self.row].cells;
        while cells.len() < self.column + w {
            cells.push(" ".to_string());
        }
        // Half of a wide character is nothing.
        if cells[self.column].is_empty() {
            cells[self.column - 1] = " ".to_string();
        }
        if cells.get(self.column + w).is_some_and(String::is_empty) {
            cells[self.column + w] = " ".to_string();
        }
        cells[self.column] = c.to_string();
        for cell in &mut cells[self.column + 1..self.column + w] {
            cell.clear();
        }
        self.column += w;
    }

    /// Change the size of the window.
    pub fn resize(&mut self, columns: usize, rows: usize) {
        let mut all: Vec<Row> = vec![Row::default()];
        let (mut cursor, mut top) = ((0, 0), 0);
        for (r, old) in self.all.iter().enumerate() {
            let start = (all.len() - 1, all[all.len() - 1].cells.len());
            if r == self.top {
                top = start.0;
            }
            for (i, cell) in old.cells.iter().enumerate() {
                // The second half has been moved with the first one.
                if cell.is_empty() {
                    continue;
                }
                let w = if old.cells.get(i + 1).is_some_and(String::is_empty) {
                    2
                } else {
                    1
                };
                let row = all.last_mut().unwrap();
                if row.cells.len() + w > columns && !row.cells.is_empty() {
                    row.wrapped = true;
                    all.push(Row::default());
                }
                if (r, i) == (self.row, self.column) {
                    cursor = (all.len() - 1, all[all.len() - 1].cells.len());
                }
                let row = all.last_mut().unwrap();
                row.cells.push(cell.clone());
                row.cells.resize(row.cells.len() + w - 1, String::new());
            }
            if r == self.row && self.column >= old.cells.len() {
                let end = (all.len() - 1, all[all.len() - 1].cells.len());
                cursor = (end.0, end.1 + self.column - old.cells.len());
            }
            if !old.wrapped && r + 1 < self.all.len() {
                all.push(Row::default());
            }
        }
        self.row = cursor.0;
        self.column = cursor.1.min(columns);
        let last = all.len().saturating_sub(rows);
        self.top = match self.grow {
            Grow::Blank => top.max(last),
            Grow::History => last,
        }
        // The cursor stays in the window.
        .min(self.row);
        (self.all, self.columns, self.rows) = (all, columns, rows);
    }

    /// The lines of the window, without spaces at their ends and empty lines at
    /// the bottom.
    pub fn lines(&self) -> Vec<String> {
        let end = self.all.len().min(self.top + self.rows);
        trimmed(self.all[self.top..end].iter().map(Row::text).collect())
    }

    /// All text, also what was scrolled out; wrapped rows are one line.
    pub fn text(&self) -> Vec<String> {
        let mut lines = vec![String::new()];
        for row in &self.all {
            lines.last_mut().unwrap().push_str(&row.text());
            if !row.wrapped {
                lines.push(String::new());
            }
        }
        trimmed(lines)
    }

    /// The row of the window and the column of the cursor.
    pub fn cursor(&self) -> (usize, usize) {
        (self.row - self.top, self.column)
    }
}

impl Row {
    fn text(&self) -> String {
        self.cells.concat()
    }
}

fn trimmed(lines: Vec<String>) -> Vec<String> {
    let mut lines: Vec<String> = lines.iter().map(|l| l.trim_end().to_string()).collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}
