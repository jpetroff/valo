//! # Breakpoints that count or log (`breakpoints.rs`)
//!
//! **What this file is:** what a breakpoint does when its line is reached.
//! A plain one stops. One with a *hit count* stops only some of the times;
//! a *logpoint* writes a message to the Debug Console and never stops:
//!
//! ```text
//!  hit count      stops…                 log message
//!  5              the 5th time only      n = {n}, first: {xs[0]}
//!  >= 5  > 5      from then on
//!  % 5            every 5th time
//! ```
//!
//! Conditions (`n > 3`) need the compiler in a paused frame (L01).
//!
//! **Textbook chapter:** `docs/impl/13-debugger.md` (§13.5).
//!
//! ## Where to change things
//!
//! | I want to…                    | Look at                                   |
//! |-------------------------------|-------------------------------------------|
//! | another kind of hit count     | `HitRule::parse`, `HitRule::holds`         |
//! | what a log message may read   | `names::Path` (text: `parse_message`)      |
//! | how a message is written      | `program::DapHook::log`                    |

use serde_json::Value;

use crate::names::Path;

/// One line with a breakpoint.
#[derive(Debug, Clone, PartialEq)]
pub struct Breakpoint {
    pub id: i64,
    /// How often the line was reached.
    hits: u64,
    rule: Option<HitRule>,
    /// The message of a logpoint.
    log: Option<Vec<Part>>,
}

/// What to do at a line.
#[derive(Debug, Clone, PartialEq)]
pub enum Reached {
    Nothing,
    Stop(i64),
    Log(Vec<Part>),
}

/// Which visits of a line count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HitRule {
    Exactly(u64),
    AtLeast(u64),
    Every(u64),
}

/// A piece of a log message.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(String),
    /// `{n}`: the text of a [`Path`]. The session thread makes breakpoints
    /// and the program thread reads them, but a `Path` cannot change threads
    /// (its indexes are valo values, with `Rc`).
    Path(String),
}

impl Breakpoint {
    /// From a DAP `SourceBreakpoint`; the error is shown at the breakpoint.
    pub fn new(id: i64, request: &Value) -> Result<Breakpoint, String> {
        let text = |key: &str| {
            request[key]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        };
        if text("condition").is_some() {
            return Err(
                "conditions are not available yet; use a hit count or a log message".into(),
            );
        }
        Ok(Breakpoint {
            id,
            hits: 0,
            rule: text("hitCondition").map(HitRule::parse).transpose()?,
            log: text("logMessage").map(parse_message).transpose()?,
        })
    }

    /// Whether both do the same, wherever they are and however often they
    /// were reached.
    pub fn same_as(&self, other: &Breakpoint) -> bool {
        self.rule == other.rule && self.log == other.log
    }

    pub fn is_logpoint(&self) -> bool {
        self.log.is_some()
    }

    /// The line is about to run.
    pub fn reach(&mut self) -> Reached {
        self.hits += 1;
        if self.rule.is_some_and(|r| !r.holds(self.hits)) {
            return Reached::Nothing;
        }
        match &self.log {
            Some(parts) => Reached::Log(parts.clone()),
            None => Reached::Stop(self.id),
        }
    }
}

impl HitRule {
    fn parse(text: &str) -> Result<HitRule, String> {
        let wrong = || format!("hit count `{text}`: write `5`, `>= 5`, `> 5` or `% 5`");
        let digits = text.trim_start_matches(|c: char| !c.is_ascii_digit());
        let n: u64 = digits.parse().map_err(|_| wrong())?;
        match text[..text.len() - digits.len()].trim() {
            "" | "=" | "==" if n > 0 => Ok(HitRule::Exactly(n)),
            ">=" => Ok(HitRule::AtLeast(n)),
            ">" => Ok(HitRule::AtLeast(n.saturating_add(1))),
            "%" if n > 0 => Ok(HitRule::Every(n)),
            _ => Err(wrong()),
        }
    }

    fn holds(self, hits: u64) -> bool {
        match self {
            HitRule::Exactly(n) => hits == n,
            HitRule::AtLeast(n) => hits >= n,
            HitRule::Every(n) => hits % n == 0,
        }
    }
}

/// `n = {n}` as text and paths. As in a valo string, `\{` is a brace.
fn parse_message(message: &str) -> Result<Vec<Part>, String> {
    let mut parts = Vec::new();
    let mut text = String::new();
    let mut rest = message;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '\\' if rest.starts_with(['{', '}']) => {
                text.push_str(&rest[..1]);
                rest = &rest[1..];
            }
            '{' => {
                let Some((inside, after)) = rest.split_once('}') else {
                    return Err("log message: a `{` is not closed (write `\\{` for a brace)".into());
                };
                if Path::parse(inside).is_none() {
                    return Err(format!(
                        "log message: `{{{inside}}}` is not a name, field or index"
                    ));
                }
                if !text.is_empty() {
                    parts.push(Part::Text(std::mem::take(&mut text)));
                }
                parts.push(Part::Path(inside.into()));
                rest = after;
            }
            c => text.push(c),
        }
    }
    if !text.is_empty() {
        parts.push(Part::Text(text));
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stops(rule: &str) -> Vec<u64> {
        let rule = HitRule::parse(rule).unwrap();
        (1..=7).filter(|n| rule.holds(*n)).collect()
    }

    #[test]
    fn hit_counts() {
        assert_eq!(stops("3"), [3]);
        assert_eq!(stops("== 3"), [3]);
        assert_eq!(stops(">=6"), [6, 7]);
        assert_eq!(stops("> 5"), [6, 7]);
        assert_eq!(stops("% 3"), [3, 6]);
        for wrong in ["", "x", "0", "%0", "< 3", "3 times", "n > 3", "-1"] {
            assert!(HitRule::parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn messages() {
        let value = |s: &str| Part::Path(s.into());
        let text = |s: &str| Part::Text(s.into());
        assert_eq!(
            parse_message("ä {n}: {xs[0].id}!").unwrap(),
            [
                text("ä "),
                value("n"),
                text(": "),
                value("xs[0].id"),
                text("!")
            ]
        );
        assert_eq!(parse_message("a \\{b\\}").unwrap(), [text("a {b}")]);
        assert!(parse_message("{n").is_err());
        assert!(parse_message("{n + 1}").is_err());
        assert!(parse_message("{}").is_err());
    }
}
