//! # File URIs (`uri.rs`)
//!
//! **What this file is:** the translation between the URIs the editor uses
//! (`file:///home/me/my%20lib.vl`) and file paths, which imports are relative
//! to (I3). Only `file:` URIs have a path; a new unsaved document
//! (`untitled:Untitled-1`) has none.
//!
//! **Textbook chapter:** `docs/impl/12-editor-tooling.md`.

use std::path::{Path, PathBuf};

/// The path of a `file:` URI.
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    // Before the path may come a host name; only this machine's is ours.
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    if !path.starts_with('/') {
        return None;
    }
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(b) = rest.next() {
        if b == b'%' {
            let hex = |b: u8| (b as char).to_digit(16);
            let (hi, lo) = (hex(rest.next()?)?, hex(rest.next()?)?);
            bytes.push((hi * 16 + lo) as u8);
        } else {
            bytes.push(b);
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    // `/c:/x` is the path `c:/x` on Windows.
    let drive = path.as_bytes();
    if cfg!(windows) && drive.len() > 2 && drive[2] == b':' {
        return Some(PathBuf::from(&path[1..]));
    }
    Some(PathBuf::from(path))
}

/// The `file:` URI of an absolute path.
pub fn path_to_uri(path: &Path) -> String {
    let text = path.display().to_string();
    let text = if cfg!(windows) {
        // Canonical Windows paths start with `\\?\`.
        let plain = text.strip_prefix(r"\\?\").unwrap_or(&text);
        format!("/{}", plain.replace('\\', "/"))
    } else {
        text
    };
    let mut out = String::from("file://");
    for b in text.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            // As VS Code does: everything else is escaped.
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_and_uris() {
        let path = Path::new("/home/me/my lib/ä#1.vl");
        let uri = path_to_uri(path);
        assert_eq!(uri, "file:///home/me/my%20lib/%C3%A4%231.vl");
        assert_eq!(uri_to_path(&uri).as_deref(), Some(path));
        assert_eq!(uri_to_path("untitled:Untitled-1"), None);
        assert_eq!(uri_to_path("file://server/share/a.vl"), None);
        assert_eq!(uri_to_path("file:///a%2"), None);
        assert_eq!(uri_to_path("file:///a%+1"), None);
    }
}
