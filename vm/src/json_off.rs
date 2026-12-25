//! `json.rs` in a build without the feature `json` (12.8): the same
//! functions, none of which is ever called, because `Vm::call` refuses the
//! built-ins of `json` and `js` before.

use crate::value::Value;
use crate::vm::Step;

/// See `json.rs`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Style {
    /// Spaces per level.
    pub indent: usize,
    /// Object keys in sorted order.
    pub sort_keys: bool,
    /// Every non-ASCII character as `\uXXXX`.
    pub ascii: bool,
}

/// What every function says.
const OFF: &str = "this build of valo has no JSON";

/// See `json.rs`.
pub fn parse(_text: &str) -> Result<Value, String> {
    Err(OFF.into())
}

/// See `json.rs`.
pub fn find_unencodable<'v>(_v: &'v Value, _path: &mut Vec<Step<'v>>) -> Option<&'v Value> {
    None
}

/// See `json.rs`.
pub fn encode(_v: &Value, _style: Style) -> Result<String, String> {
    Err(OFF.into())
}

/// See `json.rs`.
pub fn reformat(_text: &str, _width: usize) -> Result<String, String> {
    Err(OFF.into())
}

/// See `json.rs`.
pub fn escape(s: &str) -> String {
    s.to_string()
}

/// See `json.rs`.
pub fn unescape(_s: &str) -> Result<String, String> {
    Err(OFF.into())
}
