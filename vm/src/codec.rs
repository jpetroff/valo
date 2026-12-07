//! # Text codecs and dates (`codec.rs`, 11.7)
//!
//! **What this file is:** small conversions without a crate: base64, hex
//! and URL (percent) encoding of text, ISO 8601 times in UTC, and the
//! random numbers of the std module `random` (wyrand).
//!
//! - Decoding gives bytes; valo has no bytes type yet, so they must be
//!   UTF-8 text (`decoded`).
//! - Dates use the proleptic Gregorian calendar (`civil_from_days` and
//!   `days_from_civil`, after Howard Hinnant's algorithms), no time zones
//!   besides the offset written in a time.
//!
//! **Pipeline position:** called by natives in `builtins.rs`
//! (`str->to_base64`, `time::iso`, `random::int`, …) and by `net.rs` (the
//! WebSocket handshake, query strings).
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (section *Built-in functions*).

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding.
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= c.len() {
                out.push(BASE64[(n >> shift & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The bytes of base64 text: the standard or the URL alphabet (`-_`),
/// padding optional, whitespace skipped.
pub fn from_base64(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    let mut padding = false;
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => {
                padding = true;
                continue;
            }
            c if c.is_ascii_whitespace() => continue,
            c => return Err(format!("`{}` is not a base64 character", c as char)),
        };
        if padding {
            return Err("text after the `=` padding".into());
        }
        acc = acc << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    if bits >= 6 {
        return Err("the base64 text is cut short".into());
    }
    Ok(out)
}

/// Lower-case hex, two digits a byte.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(DIGITS[usize::from(b >> 4)] as char);
        out.push(DIGITS[usize::from(b & 15)] as char);
    }
    out
}

/// The bytes of hex text (either case, an even number of digits).
pub fn from_hex(text: &str) -> Result<Vec<u8>, String> {
    let digits = text.as_bytes();
    if digits.len() % 2 != 0 {
        return Err("an odd number of hex digits".into());
    }
    let digit = |c: u8| match (c as char).to_digit(16) {
        Some(d) => Ok(d as u8),
        None => Err(format!("`{}` is not a hex digit", c as char)),
    };
    digits
        .chunks(2)
        .map(|p| Ok(digit(p[0])? << 4 | digit(p[1])?))
        .collect()
}

/// Every byte but the unreserved ones (`A-Z a-z 0-9 - _ . ~`, RFC 3986)
/// as `%XX`.
pub fn url_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for &b in text.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push_str(&hex(&[b]).to_ascii_uppercase());
        }
    }
    out
}

/// `%XX` escapes undone (and `+` as a space with `plus`); bad escapes stay.
pub fn percent_decode(s: &str, plus: bool) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match b[i] {
            b'+' if plus => out.push(b' '),
            b'%' => match (
                b.get(i + 1).and_then(|&c| hex(c)),
                b.get(i + 2).and_then(|&c| hex(c)),
            ) {
                (Some(h), Some(l)) => {
                    out.push((h * 16 + l) as u8);
                    i += 3;
                    continue;
                }
                _ => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Decoded bytes as text: an error unless they are UTF-8.
pub fn decoded(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes).map_err(|_| "the bytes are not UTF-8 text".into())
}

// ---- dates ----

/// The date `days` after 1970-01-01: year, month (1..=12), day (1..=31).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The days from 1970-01-01 to a date (month 1..=12).
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Seconds since 1970 as an ISO 8601 time in UTC:
/// `2026-12-07T10:20:30Z`, with milliseconds when there are any
/// (`…:30.250Z`).
pub fn iso(t: f64) -> String {
    let mut ms = (t * 1000.0).round() as i64;
    let mut secs = ms.div_euclid(1000);
    ms = ms.rem_euclid(1000);
    let days = secs.div_euclid(86_400);
    secs = secs.rem_euclid(86_400);
    let (y, mo, d) = civil_from_days(days);
    let (h, mi, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    let frac = if ms == 0 {
        String::new()
    } else {
        format!(".{ms:03}")
    };
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}{frac}Z")
}

/// An ISO 8601 time as seconds since 1970: `2026-12-07`,
/// `2026-12-07T10:20`, `2026-12-07 10:20:30.5`, with `Z` or an offset
/// `+01:00` / `-0530` (none: UTC).
pub fn parse_iso(text: &str) -> Result<f64, String> {
    let bad = || format!("not an ISO 8601 time: `{text}`");
    let mut p = Parser {
        s: text.trim().as_bytes(),
        at: 0,
    };
    let year = p.int(4).ok_or_else(bad)?;
    p.eat(b'-').ok_or_else(bad)?;
    let month = p.int(2).ok_or_else(bad)? as u32;
    p.eat(b'-').ok_or_else(bad)?;
    let day = p.int(2).ok_or_else(bad)? as u32;
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return Err(format!("no such date: `{text}`"));
    }
    let mut secs = 0.0;
    if p.eat(b'T')
        .or_else(|| p.eat(b't'))
        .or_else(|| p.eat(b' '))
        .is_some()
    {
        let h = p.int(2).ok_or_else(bad)?;
        p.eat(b':').ok_or_else(bad)?;
        let m = p.int(2).ok_or_else(bad)?;
        let mut s = 0.0;
        if p.eat(b':').is_some() {
            s = p.int(2).ok_or_else(bad)? as f64;
            if p.eat(b'.').or_else(|| p.eat(b',')).is_some() {
                let start = p.at;
                while p.peek().is_some_and(|c| c.is_ascii_digit()) {
                    p.at += 1;
                }
                let digits = std::str::from_utf8(&p.s[start..p.at]).unwrap_or("");
                s += format!("0.{digits}").parse::<f64>().map_err(|_| bad())?;
            }
        }
        if h > 24 || m > 59 || s >= 61.0 || (h == 24 && (m > 0 || s > 0.0)) {
            return Err(format!("no such time of day: `{text}`"));
        }
        secs = (h * 3600 + m * 60) as f64 + s;
        match p.peek() {
            Some(b'Z' | b'z') => p.at += 1,
            Some(sign @ (b'+' | b'-')) => {
                p.at += 1;
                let oh = p.int(2).ok_or_else(bad)?;
                p.eat(b':');
                let om = p.int(2).ok_or_else(bad)?;
                let offset = (oh * 3600 + om * 60) as f64;
                secs -= if sign == b'+' { offset } else { -offset };
            }
            _ => {}
        }
    }
    if p.at != p.s.len() {
        return Err(bad());
    }
    Ok(days_from_civil(year, month, day) as f64 * 86_400.0 + secs)
}

struct Parser<'a> {
    s: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.at).copied()
    }
    fn eat(&mut self, c: u8) -> Option<()> {
        (self.peek() == Some(c)).then(|| self.at += 1)
    }
    /// Exactly `n` digits.
    fn int(&mut self, n: usize) -> Option<i64> {
        let digits = self.s.get(self.at..self.at + n)?;
        if !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        self.at += n;
        std::str::from_utf8(digits).ok()?.parse().ok()
    }
}

// ---- random numbers ----

/// The next number of a wyrand generator with state `state`.
pub fn wyrand(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0xa076_1d64_78bd_642f);
    let t = u128::from(*state) * u128::from(*state ^ 0xe703_7ed1_a0b4_28db);
    (t >> 64) as u64 ^ t as u64
}

/// A number in `0..n` (n > 0), by multiplying instead of dividing (the
/// bias is below 2^-64 · n).
pub fn below(state: &mut u64, n: u128) -> u128 {
    (u128::from(wyrand(state)) * n) >> 64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_both_ways() {
        for (plain, coded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
        ] {
            assert_eq!(base64(plain.as_bytes()), coded);
            assert_eq!(from_base64(coded).unwrap(), plain.as_bytes());
        }
        assert_eq!(from_base64("Zm9vYg").unwrap(), b"foob");
        assert_eq!(from_base64("-_8=").unwrap(), [0xfb, 0xff]);
        assert!(from_base64("Zm9v!").is_err());
        assert!(from_base64("Zg==Zg").is_err());
        assert!(from_base64("Z").is_err());
    }

    #[test]
    fn hex_and_url() {
        assert_eq!(hex("é!".as_bytes()), "c3a921");
        assert_eq!(from_hex("C3A921").unwrap(), "é!".as_bytes());
        assert!(from_hex("abc").is_err());
        assert!(from_hex("zz").is_err());
        assert_eq!(url_encode("a b&c=é~"), "a%20b%26c%3D%C3%A9~");
        assert_eq!(percent_decode("a%20b%26c%3D%C3%A9~+", false), "a b&c=é~+");
    }

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        for d in [-800_000, -1, 0, 59, 10_957, 20_000, 2_932_896] {
            let (y, m, day) = civil_from_days(d);
            assert_eq!(days_from_civil(y, m, day), d);
        }
        assert_eq!(iso(0.0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_796_638_830.25), "2026-12-07T10:20:30.250Z");
        assert_eq!(iso(-0.5), "1969-12-31T23:59:59.500Z");
        assert_eq!(
            parse_iso("2026-12-07T10:20:30.25Z").unwrap(),
            1_796_638_830.25
        );
        assert_eq!(
            parse_iso("2026-12-07 11:20:30.25+01:00").unwrap(),
            1_796_638_830.25
        );
        assert_eq!(
            parse_iso("2026-12-07T05:50:30-0430").unwrap(),
            1_796_638_830.0
        );
        assert_eq!(parse_iso("1970-01-02").unwrap(), 86_400.0);
        assert!(parse_iso("2026-02-29").is_err());
        assert!(parse_iso("2024-02-29").is_ok());
        assert!(parse_iso("2026-12-07T25:00").is_err());
        assert!(parse_iso("2026-12-07T10:20Zx").is_err());
        assert!(parse_iso("7 Dec 2026").is_err());
    }

    #[test]
    fn random_ranges() {
        let mut s = 42;
        let a = wyrand(&mut s);
        let mut t = 42;
        assert_eq!(a, wyrand(&mut t));
        for _ in 0..1000 {
            assert!(below(&mut s, 6) < 6);
        }
    }
}
