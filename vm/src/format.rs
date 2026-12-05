//! # Format specs (`format.rs`)
//!
//! **What this file is:** the part after `:` in `'{x:>8.2}'` (S34): its
//! grammar ([`FormatSpec::parse`], also used by the lexer, which must know
//! where a spec starts) and what it does ([`format()`], the native `str::format`).
//!
//! ```text
//! spec := [[fill] align] ['+'] ['0'] [width] [','] ['.' digits] [kind]
//! align := '<' | '>' | '^'          kind := 'x' | 'X' | 'b' | 'o' | 'e' | '%'
//! ```
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (*Text*).

use std::iter::repeat_n;

use crate::error::RuntimeError;
use crate::value::Value;
use crate::vm::Vm;

/// Widest field.
const MAX_WIDTH: usize = 10_000;
/// Most digits after the point.
const MAX_PRECISION: usize = 100;

/// A parsed format spec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatSpec {
    fill: char,
    align: Option<Align>,
    plus: bool,
    zero: bool,
    width: usize,
    group: bool,
    precision: Option<usize>,
    kind: Option<char>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Align {
    Left,
    Right,
    Center,
}

fn align(c: Option<char>) -> Option<Align> {
    match c? {
        '<' => Some(Align::Left),
        '>' => Some(Align::Right),
        '^' => Some(Align::Center),
        _ => None,
    }
}

/// The digits at the start of `s`, and the rest.
fn digits(s: &str) -> (&str, &str) {
    s.split_at(s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len()))
}

impl FormatSpec {
    /// Read a whole spec; `None` if it is empty or malformed.
    pub fn parse(s: &str) -> Option<FormatSpec> {
        if s.is_empty() {
            return None;
        }
        let mut spec = FormatSpec {
            fill: ' ',
            align: None,
            plus: false,
            zero: false,
            width: 0,
            group: false,
            precision: None,
            kind: None,
        };
        let mut rest = s;
        let mut chars = s.chars();
        let (first, second) = (chars.next()?, chars.next());
        if let Some(a) = align(second) {
            if matches!(first, '{' | '}' | '\'' | '\\' | '\n') {
                return None;
            }
            spec.fill = first;
            spec.align = Some(a);
            rest = chars.as_str();
        } else if let Some(a) = align(Some(first)) {
            spec.align = Some(a);
            rest = &s[1..];
        }
        if let Some(r) = rest.strip_prefix('+') {
            spec.plus = true;
            rest = r;
        }
        if let Some(r) = rest.strip_prefix('0') {
            spec.zero = true;
            rest = r;
        }
        let (width, r) = digits(rest);
        if !width.is_empty() {
            spec.width = width.parse().ok().filter(|w| *w <= MAX_WIDTH)?;
        }
        rest = r;
        if let Some(r) = rest.strip_prefix(',') {
            spec.group = true;
            rest = r;
        }
        if let Some(r) = rest.strip_prefix('.') {
            let (n, r) = digits(r);
            spec.precision = Some(n.parse().ok().filter(|n| *n <= MAX_PRECISION)?);
            rest = r;
        }
        let mut kind = rest.chars();
        spec.kind = kind.next();
        let known = matches!(spec.kind, None | Some('x' | 'X' | 'b' | 'o' | 'e' | '%'));
        // With an alignment, `0` is a fill like any other (as in Python).
        if spec.zero && spec.align.is_some() {
            spec.zero = false;
            if spec.fill == ' ' {
                spec.fill = '0';
            }
        }
        // Only decimal digits come in groups.
        let fits = !spec.group || matches!(spec.kind, None | Some('%'));
        (known && fits && kind.next().is_none()).then_some(spec)
    }

    /// `text` in a field of `width`.
    fn pad(&self, text: &str, default: Align) -> String {
        let missing = self.width.saturating_sub(text.chars().count());
        let left = match self.align.unwrap_or(default) {
            Align::Left => 0,
            Align::Right => missing,
            Align::Center => missing / 2,
        };
        let mut out = String::with_capacity(text.len() + missing);
        out.extend(repeat_n(self.fill, left));
        out.push_str(text);
        out.extend(repeat_n(self.fill, missing - left));
        out
    }

    /// A number: its sign, and its digits (`12.5`, `ff`, `1e9`, `inf`).
    fn number(&self, negative: bool, digits: &str) -> String {
        let finite = digits.starts_with(|c: char| c.is_ascii_hexdigit());
        let mut digits = digits.to_string();
        if self.group && finite {
            digits = grouped(&digits);
        }
        let sign = match (negative, self.plus) {
            (true, _) => "-",
            (false, true) => "+",
            (false, false) => "",
        };
        let mut out = sign.to_string();
        if self.zero && finite {
            let zeros = self.width.saturating_sub(sign.len() + digits.len());
            out.extend(repeat_n('0', zeros));
        }
        out.push_str(&digits);
        self.pad(&out, Align::Right)
    }

    fn int(&self, n: i64) -> Result<String, &'static str> {
        let digits = match self.kind {
            Some('e' | '%') => return self.float(n as f64),
            _ if self.precision.is_some() => return Err("an int has no digits after the point"),
            Some('x') => format!("{:x}", n.unsigned_abs()),
            Some('X') => format!("{:X}", n.unsigned_abs()),
            Some('b') => format!("{:b}", n.unsigned_abs()),
            Some('o') => format!("{:o}", n.unsigned_abs()),
            _ => n.unsigned_abs().to_string(),
        };
        Ok(self.number(n < 0, &digits))
    }

    fn float(&self, x: f64) -> Result<String, &'static str> {
        let abs = x.abs();
        let digits = match (self.kind, self.precision) {
            (Some('%'), p) => format!("{:.*}%", p.unwrap_or(0), abs * 100.0),
            (Some('e'), Some(p)) => format!("{abs:.p$e}"),
            (Some('e'), None) => format!("{abs:e}"),
            (Some(_), _) => return Err("`x`, `X`, `b` and `o` are for ints"),
            (None, Some(p)) => format!("{abs:.p$}"),
            (None, None) => format!("{abs:?}"),
        };
        Ok(self.number(x.is_sign_negative() && !x.is_nan(), &digits))
    }

    fn text(&self, s: &str) -> Result<String, &'static str> {
        if self.kind.is_some() || self.plus || self.zero || self.group {
            return Err("only numbers take `+`, `0`, `,` and a kind");
        }
        let end = match self.precision {
            Some(n) => s.char_indices().nth(n).map_or(s.len(), |(i, _)| i),
            None => s.len(),
        };
        Ok(self.pad(&s[..end], Align::Left))
    }
}

/// `1234567.25` → `1,234,567.25`.
fn grouped(digits: &str) -> String {
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    let mut out = String::with_capacity(digits.len() + end / 3);
    for (i, c) in digits[..end].chars().enumerate() {
        if i > 0 && (end - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out + &digits[end..]
}

/// `str::format(x, spec)`: what `'{x:spec}'` stands for.
pub fn format(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let Value::Str(source) = args[1].unwrapped() else {
        return Err(RuntimeError::native_arg("str::format", "a str", &args[1]));
    };
    let Some(spec) = FormatSpec::parse(source) else {
        return Err(RuntimeError::bad_format(source));
    };
    let text = match &args[0] {
        Value::Int(n) => spec.int(*n),
        Value::Float(x) => spec.float(*x),
        Value::Str(s) => spec.text(s),
        other => spec.text(&vm.display(other)?),
    };
    match text {
        Ok(t) => Ok(Value::Str(t.into())),
        Err(why) => Err(RuntimeError::format_value(source, &args[0], why)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(spec: &str, n: i64) -> String {
        FormatSpec::parse(spec).unwrap().int(n).unwrap()
    }

    fn float(spec: &str, x: f64) -> String {
        FormatSpec::parse(spec).unwrap().float(x).unwrap()
    }

    fn text(spec: &str, s: &str) -> String {
        FormatSpec::parse(spec).unwrap().text(s).unwrap()
    }

    #[test]
    fn specs() {
        for bad in [
            "", " ", " 8", " int", "int", "8 ", "s", "8d", ".", ".x", "<<<", "}>3", "'<3", ",x",
            "10001", ".101", "5,,", "+-",
        ] {
            assert_eq!(FormatSpec::parse(bad), None, "{bad:?}");
        }
        for good in [
            "8", ">8", " >8", "*^8", "+", "0", "08", ",", ".2", "x", "+08,.2%",
        ] {
            assert!(FormatSpec::parse(good).is_some(), "{good:?}");
        }
    }

    #[test]
    fn numbers() {
        assert_eq!(int("5", 42), "   42");
        assert_eq!(int("<5", 42), "42   ");
        assert_eq!(int("*^6", 42), "**42**");
        assert_eq!(int("05", -42), "-0042");
        assert_eq!(int("<05", 42), "42000");
        assert_eq!(int("+", 42), "+42");
        assert_eq!(int(",", 1234567), "1,234,567");
        assert_eq!(int(",", 123), "123");
        assert_eq!(int("x", -255), "-ff");
        assert_eq!(int("08b", 5), "00000101");
        assert_eq!(int("x", i64::MIN), "-8000000000000000");
        assert_eq!(float(".2", 2.71599), "2.72");
        assert_eq!(float("8.1", -2.25), "    -2.2");
        assert_eq!(float(",.2", 1234567.891), "1,234,567.89");
        assert_eq!(float("%", 0.256), "26%");
        assert_eq!(float(".1%", 0.256), "25.6%");
        assert_eq!(float(".2e", 12345.0), "1.23e4");
        assert_eq!(float("5", 1.0), "  1.0");
        assert_eq!(float("06", f64::INFINITY), "   inf");
        assert_eq!(float("5", f64::NAN), "  NaN");
    }

    #[test]
    fn texts() {
        assert_eq!(text("5", "ab"), "ab   ");
        assert_eq!(text(">5", "éé"), "   éé");
        assert_eq!(text(".2", "😀bc"), "😀b");
        assert_eq!(text("2", "abc"), "abc");
        assert!(FormatSpec::parse("x").unwrap().text("a").is_err());
        assert!(FormatSpec::parse(".2").unwrap().int(1).is_err());
        assert!(FormatSpec::parse("x").unwrap().float(1.0).is_err());
    }
}
