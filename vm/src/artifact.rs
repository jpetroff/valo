//! # Bytecode files (`artifact.rs`, 12.5)
//!
//! **What this file is:** a compiled program as bytes that can be stored: in
//! the executable of an application, in a `.vlc` file, in a cache.
//!
//! ```text
//!  0  magic "VALO"
//!  4  format version          u16   the layout of this header and of Program
//!  6  zero                    u16
//!  8  core fingerprint        u32   the built-ins and instructions (`core`)
//! 12  required capabilities   u32   `Caps::bits`
//! 16  optional capabilities   u32
//! 20  length of the payload   u64
//! 28  payload                       `Program`, by postcard
//! ```
//!
//! All numbers are little-endian. Bytecode names built-ins by their number, so
//! it only fits a VM with the same built-ins and instructions: `core` says
//! whether they are the same, without a version somebody has to remember to
//! raise.
//!
//! **Who may write such bytes:** only the compiler. `decode` finds accidents
//! (a file cut off, damaged, or from another version of valo), and
//! `verify.rs` keeps wrong indices out of the VM. That does not make bytecode
//! of a stranger safe to load.
//!
//! **Textbook chapter:** `docs/impl/16-embedding.md`.
//!
//! ## Where to change things
//!
//! | I want to…                                  | Look at                    |
//! |---------------------------------------------|----------------------------|
//! | change `Program` or anything inside it      | raise `FORMAT`; the test `layout_of_the_format` reminds you |
//! | change the header                           | `encode`, `Header::read`, `FORMAT` |
//! | check more before a program runs            | `verify.rs`                |

use std::fmt;
use std::sync::OnceLock;

use crate::builtins::NATIVES;
use crate::capability::{Caps, Needs};
use crate::chunk::Program;
use crate::opcode::OpCode;
use crate::verify;

/// The first bytes of every file.
pub const MAGIC: [u8; 4] = *b"VALO";
/// The version of the layout.
pub const FORMAT: u16 = 1;
/// The length of the header.
pub const HEADER: usize = 28;

/// Why bytes are not a program this VM can run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactError {
    /// They do not start like compiled valo.
    NotValo,
    /// Another layout.
    Format(u16),
    /// Compiled for other built-ins: by another version of valo.
    Core,
    /// The program is not as long as the header says: cut off, or followed by
    /// something else.
    Length {
        /// What the header says.
        expected: u64,
        /// What is there.
        found: u64,
    },
    /// It needs a capability this version of valo does not know.
    Capabilities,
    /// The payload is no program, or one the compiler cannot have made.
    Damaged(String),
    /// A program that cannot be written.
    Encode(String),
}

impl fmt::Display for ArtifactError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const AGAIN: &str = "compile it again with the version of valo that runs it";
        match self {
            ArtifactError::NotValo => f.write_str("this is not compiled valo"),
            ArtifactError::Format(v) => {
                write!(f, "bytecode format {v} instead of {FORMAT}: {AGAIN}")
            }
            ArtifactError::Core | ArtifactError::Capabilities => {
                write!(f, "bytecode of another version of valo: {AGAIN}")
            }
            ArtifactError::Length { expected, found } => write!(
                f,
                "the bytecode has {found} bytes instead of {expected}: it was cut off or changed"
            ),
            ArtifactError::Damaged(why) => write!(f, "the bytecode is damaged: {why}"),
            ArtifactError::Encode(why) => write!(f, "the program cannot be written: {why}"),
        }
    }
}

impl std::error::Error for ArtifactError {}

/// A number that changes with whatever bytecode refers to in the VM: names,
/// parameters and capabilities of the built-ins in their order, and the
/// instructions. The same in every build of one version, whatever its features.
pub fn core() -> u32 {
    static CORE: OnceLock<u32> = OnceLock::new();
    *CORE.get_or_init(|| {
        // FNV-1a.
        let mut hash = 0x811c_9dc5_u32;
        let mut add = |text: &str| {
            for b in text.bytes().chain([0]) {
                hash = (hash ^ u32::from(b)).wrapping_mul(0x0100_0193);
            }
        };
        for n in NATIVES {
            add(n.name);
            for p in n.params {
                add(p.name);
                add(if p.has_default { "=" } else { "" });
                add(if p.positional { "/" } else { "" });
            }
            add(n.cap.map_or("", |c| c.name()));
        }
        for op in OpCode::ALL {
            add(op.name());
        }
        hash
    })
}

/// The header of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// What the program needs.
    pub needs: Needs,
    /// The length of the payload.
    pub length: u64,
}

impl Header {
    /// Read the header without the program: whether this VM has the version
    /// for it, and what it needs.
    pub fn read(bytes: &[u8]) -> Result<Header, ArtifactError> {
        if !bytes.starts_with(&MAGIC) {
            return Err(ArtifactError::NotValo);
        }
        let format = u16::from_le_bytes(field(bytes, 4)?);
        if format != FORMAT || u16::from_le_bytes(field(bytes, 6)?) != 0 {
            return Err(ArtifactError::Format(format));
        }
        if u32::from_le_bytes(field(bytes, 8)?) != core() {
            return Err(ArtifactError::Core);
        }
        let caps = |at| {
            let bits = u32::from_le_bytes(field(bytes, at)?);
            Caps::from_bits(bits).ok_or(ArtifactError::Capabilities)
        };
        Ok(Header {
            needs: Needs {
                required: caps(12)?,
                optional: caps(16)?,
            },
            length: u64::from_le_bytes(field(bytes, 20)?),
        })
    }
}

/// `N` bytes of the header.
fn field<const N: usize>(bytes: &[u8], at: usize) -> Result<[u8; N], ArtifactError> {
    let part = bytes.get(at..at + N).and_then(|b| b.try_into().ok());
    part.ok_or(ArtifactError::Length {
        expected: HEADER as u64,
        found: bytes.len() as u64,
    })
}

/// `program` as bytes.
pub fn encode(program: &Program) -> Result<Vec<u8>, ArtifactError> {
    let payload =
        postcard::to_allocvec(program).map_err(|e| ArtifactError::Encode(e.to_string()))?;
    let mut out = Vec::with_capacity(HEADER + payload.len());
    out.extend(MAGIC);
    out.extend(FORMAT.to_le_bytes());
    out.extend([0, 0]);
    out.extend(core().to_le_bytes());
    out.extend(program.needs.required.bits().to_le_bytes());
    out.extend(program.needs.optional.bits().to_le_bytes());
    out.extend((payload.len() as u64).to_le_bytes());
    out.extend(payload);
    Ok(out)
}

/// The program in `bytes`, checked: every index in it is valid.
pub fn decode(bytes: &[u8]) -> Result<Program, ArtifactError> {
    let header = Header::read(bytes)?;
    let payload = &bytes[HEADER..];
    if payload.len() as u64 != header.length {
        return Err(ArtifactError::Length {
            expected: header.length.saturating_add(HEADER as u64),
            found: bytes.len() as u64,
        });
    }
    let damaged = |why: &str| ArtifactError::Damaged(why.to_string());
    let (program, rest) = postcard::take_from_bytes::<Program>(payload)
        .map_err(|e| ArtifactError::Damaged(e.to_string()))?;
    if !rest.is_empty() {
        return Err(damaged("bytes after the program"));
    }
    if program.needs != header.needs {
        return Err(damaged("the header names other capabilities"));
    }
    verify::verify(&program).map_err(ArtifactError::Damaged)?;
    Ok(program)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::ProtoBuilder;
    use crate::opcode::Instr;

    fn small() -> Program {
        ProtoBuilder::new("<main>", 1)
            .op(Instr::abc(OpCode::LOADUNIT, 0, 0, 0))
            .op(Instr::abc(OpCode::RETURN, 0, 0, 0))
            .program()
    }

    #[test]
    fn round_trip() {
        let program = small();
        let bytes = encode(&program).unwrap();
        assert_eq!(decode(&bytes), Ok(program));
        assert_eq!(bytes[..4], MAGIC);
        assert_eq!(
            bytes.len(),
            HEADER + Header::read(&bytes).unwrap().length as usize
        );
    }

    #[test]
    fn what_is_wrong_is_named() {
        let good = encode(&small()).unwrap();
        let with = |at: usize, v: u8| {
            let mut bytes = good.clone();
            bytes[at] = v;
            decode(&bytes).unwrap_err()
        };
        assert_eq!(decode(b""), Err(ArtifactError::NotValo));
        assert_eq!(decode(b"print(1)\n"), Err(ArtifactError::NotValo));
        assert_eq!(with(4, 9), ArtifactError::Format(9));
        assert_eq!(with(6, 1), ArtifactError::Format(FORMAT));
        assert_eq!(with(8, !good[8]), ArtifactError::Core);
        assert_eq!(with(15, 0x80), ArtifactError::Capabilities);
        assert!(matches!(with(12, 1), ArtifactError::Damaged(_)));
        // Cut off anywhere, or with something behind it.
        for n in MAGIC.len()..good.len() {
            let e = decode(&good[..n]);
            assert!(matches!(e, Err(ArtifactError::Length { .. })), "{n}: {e:?}");
        }
        let longer = [&good[..], &[0]].concat();
        assert!(matches!(decode(&longer), Err(ArtifactError::Length { .. })));
        let mut inside = longer.clone();
        inside[20] += 1;
        assert!(matches!(decode(&inside), Err(ArtifactError::Damaged(_))));
    }

    #[test]
    fn layout_of_the_format() {
        // If this fails, `Program` is written in another way: raise `FORMAT`,
        // then change the text.
        let bytes = encode(&small()).unwrap();
        let hex: String = bytes[HEADER..].iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            format!("format {FORMAT}: {hex}"),
            "format 1: 00063c6d61696e3e0000000001020001000200000000000000000000000000000000000001063c746573743e0000010000000000"
        );
    }
}
