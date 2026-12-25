//! # Compiled code containers (`chunk.rs`)
//!
//! **What this file is:** the data structures that hold compiled code.
//! A `Proto` (function *prototype*) is one compiled function: its
//! instructions, its constant pool and a table mapping each instruction back
//! to the source text. A `Program` is the whole compiled file: the `<main>`
//! prototype plus what is needed to print error locations.
//!
//! **Pipeline position:** output of `compiler/src/codegen.rs`, input of
//! `vm/src/vm.rs` and `vm/src/disasm.rs`. This module must never depend on
//! compiler types, because a later milestone (M11) writes `Program`s to
//! `.vlc` files and loads them without the compiler (plan §2.3).
//!
//! **Textbook chapter:** `docs/impl/05-bytecode-format.md`.
//!
//! ## Where to change things
//!
//! | I want to…                                   | Look at                                      |
//! |----------------------------------------------|----------------------------------------------|
//! | add a new kind of constant                   | `enum Const`, then `vm.rs` (`LOADK`), `disasm.rs` (`const_repr`, `const_entry`), `codegen.rs` |
//! | store more per-function data (params, types)  | `struct Proto` (+ `ProtoBuilder::new`, `FuncState::new` in codegen) |
//! | change what closures capture (M6)             | `struct UpvalDesc`, `enum UpvalSrc` (+ `CLOSURE` in `vm.rs`) |
//! | store more per-program data (types, M10)     | `struct Program` (+ `ProtoBuilder::program`, `codegen::compile`) |
//! | describe global slots (natives, M4)           | `struct GlobalDesc`, `enum GlobalKind`       |
//! | add nested functions                          | `Proto::protos` (indexed by `CLOSURE` Bx)    |
//! | build bytecode by hand in a VM test          | `ProtoBuilder` (see tests in `vm.rs`)       |
//! | record more debug info per local (types, M10) | `struct LocalInfo` (+ `FuncState::declare_local` in codegen) |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `Rc<Proto>` / `Rc<str>` — shared, reference-counted ownership (*Rc shared ownership*).
//! - `Vec<T>` — growable array (*Structs*).
//! - builder pattern: methods that take `self` and return `Self` so calls chain (*Ownership and borrowing*).
//! - `binary_search` returning `Ok(i)` / `Err(i)` (*Option and Result*).

use std::rc::Rc;

use crate::capability::Needs;
use crate::opcode::{Instr, OpCode};
use serde::{Deserialize, Serialize};

use crate::text::{Re, TextPattern};

/// Half-open range `[start, end)` of source positions, within one file.
///
/// The VM-side twin of `compiler::span::Span` (conversions live in
/// `compiler/src/span.rs`). Positions are byte offsets, shifted by the
/// file's base (`FileDesc`), not line/column: line and column are
/// computed only when an error is printed.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SrcSpan {
    /// First byte.
    pub start: u32,
    /// One past the last byte.
    pub end: u32,
}

impl SrcSpan {
    /// Construct a span.
    pub fn new(start: u32, end: u32) -> SrcSpan {
        // RUST: `SrcSpan { start, end }` is shorthand for
        // `SrcSpan { start: start, end: end }`.
        SrcSpan { start, end }
    }
}

/// A constant-pool entry.
///
/// Small integers are encoded directly in the instruction (`LOADI`); values
/// that do not fit go into the pool and are loaded with `LOADK index`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Const {
    /// Integer too large for `LOADI`'s 16-bit immediate.
    Int(i64),
    /// Float literal (there is no float immediate form).
    Float(f64),
    /// String literal, or the text pieces of an interpolated string (M7).
    /// `LOADK` shares the `Rc`, so loading a string never copies it.
    Str(Rc<str>),
    /// Regex literal, compiled once (S24).
    Regex(Rc<Re>),
}

/// A compiled function.
///
/// RUST: `Rc<str>` is a shared, immutable string. Cloning it copies a pointer
/// and bumps a counter instead of copying the text, which is cheap for names
/// that are copied into every stack-trace entry.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Proto {
    /// Display name: `<main>`, a fn name, or `<lambda@l:c>`.
    pub name: Rc<str>,
    /// Number of parameters.
    pub arity: u8,
    /// Number of parameters without a default (`required <= arity`; M4b).
    /// A call may pass `required..=arity` arguments; the VM fills the rest
    /// with `Value::Missing`, and the prologue computes their defaults.
    pub required: u8,
    /// Number of accumulators (A2, S31). They come after the parameters, and
    /// only own calls (`CALLOWN`, `TAILOWN`) pass them; for every other call
    /// the prologue computes their start values.
    pub accs: u8,
    /// Where the body starts, if an own call jumps back to it (`LOOP`, A3).
    pub loop_start: Option<u32>,
    /// Number of registers the frame needs.
    pub num_regs: u8,
    /// Instructions.
    pub code: Vec<Instr>,
    /// Constant pool (`LOADK` operands).
    pub consts: Vec<Const>,
    /// Source span of each instruction, parallel to `code`
    /// (`spans[pc]` belongs to `code[pc]`). Used for error locations.
    pub spans: Vec<SrcSpan>,
    /// Span of the whole definition.
    pub def_span: SrcSpan,
    /// Functions defined inside this one, in definition order. `CLOSURE A Bx`
    /// creates a closure of `protos[Bx]`. For `<main>` these are the
    /// top-level `fn`s (M4).
    pub protos: Vec<Rc<Proto>>,
    /// Debug info: which register holds which named local, and when
    /// (parameters first, then `let`s in the order they are compiled).
    /// Only the debugger reads it (Variables view, D3).
    pub locals: Vec<LocalInfo>,
    /// What a closure of this function captures (M6): `CLOSURE` in the
    /// *enclosing* function copies one value per entry into
    /// `Closure::captures`; `GETUPVAL A B` reads `captures[B]`.
    pub upvals: Vec<UpvalDesc>,
    /// Annotation checks (M10): `CHECKTYPE A Bx` checks `R[A]` against
    /// `checks[Bx]` (parameters in the prologue, annotated `let`s).
    pub checks: Vec<TypeCheck>,
    /// Text patterns (S34): `MATCHTEXT A Bx` tests `R[A]` against
    /// `patterns[Bx]`.
    pub patterns: Vec<TextPattern>,
    /// Declared return type (M10); `RETURN` checks the result against it,
    /// also after tail calls (`Frame::ret_checks`).
    pub ret_type: Option<Type>,
    /// For the dispatcher of an overload family (O1): its members as shown
    /// in R0209 (`add(a: int, b: int) -> int`). Empty for every other
    /// function. A dispatcher only tests its arguments (`ISTYPE`) and tail
    /// calls a member, so debuggers and traces pass over it.
    pub overloads: Vec<Rc<str>>,
    /// A method (C2): the first parameter is `self`, which messages about the
    /// number of arguments do not count.
    pub is_method: bool,
    /// The declared types (F1), which a function type is compared with: one
    /// signature, for a dispatcher one per member. Empty in hand-built
    /// prototypes, of which only the number of arguments is checked.
    pub sigs: Vec<FnSig>,
}

/// The declared types of a function (S32). What is not declared is `any`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct FnSig {
    /// Of the parameters, without accumulators.
    pub params: Vec<Type>,
    /// Of the result.
    pub ret: Type,
    /// Whether `ret` is declared: a lambda's may not be.
    pub declared: bool,
}

impl FnSig {
    /// As a function type of the first `n` parameters, for messages.
    pub fn as_type(&self, n: usize) -> Type {
        let n = n.min(self.params.len());
        Type::Fn(self.params[..n].to_vec(), Box::new(self.ret.clone()))
    }
}

/// A type annotation as the VM checks it (M10, plan D13).
///
/// Strict, like Pydantic's strict mode: no coercion (an `int` is not a
/// `float`). Type variables and `any` accept everything; a function type
/// checks the declared signature of the function (S32, `signature.rs`).
/// Deviation from plan §2.3 (`Program.types` + `TypeId`): each check carries
/// its own small tree, because the VM keeps no `Program` while running.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Type {
    /// `any`.
    Any,
    /// A type variable of a generic fn (`T` in `fn first<T>(…)`), or the
    /// unchecked error type `err` of `T ! err`: accepts every value.
    Var(Rc<str>),
    /// `()`.
    Unit,
    /// `int`.
    Int,
    /// `float`.
    Float,
    /// `bool`.
    Bool,
    /// `str`.
    Str,
    /// `regex`.
    Regex,
    /// `none` (on its own, or as a member of `T | none`).
    None,
    /// `list<T>`: every element is checked (plan Q9).
    List(Box<Type>),
    /// `tuple<A, B>`: exactly that many elements, each checked (C0). No
    /// types (`tuple`) = any number of elements, for headers of built-ins.
    Tuple(Vec<Type>),
    /// `dict<K, V>`: every key and value is checked (C0).
    Dict(Box<Type>, Box<Type>),
    /// `A | B | …` (flattened; `T | none` is the optional type, S9).
    Union(Vec<Type>),
    /// A type made by `def` (C1), with its name for messages. Looked up in
    /// `Program::types`, so that a type can refer to itself.
    Named(TypeId, Rc<str>),
    /// `T ! E`: an `err` is accepted as it is, `ok(v)` needs `v: T`.
    Result(Box<Type>, Box<Type>),
    /// `(A, B) -> C`: a function that can be called with such arguments and
    /// whose result is a `C` (S32).
    Fn(Vec<Type>, Box<Type>),
}

impl Type {
    /// What overload dispatch looks at (O1): the type without the types
    /// inside it (`list<int>` → `list<any>`, `T ! E` → `any ! any`). An alias
    /// is replaced by what it stands for; a record stays.
    pub fn outer(&self, types: &[TypeDesc]) -> Type {
        match self {
            Type::Named(..) => match self.alias(types) {
                Some(t) => t.outer(types),
                None => self.clone(),
            },
            Type::List(_) => Type::List(Box::new(Type::Any)),
            Type::Tuple(ts) => Type::Tuple(vec![Type::Any; ts.len()]),
            Type::Dict(..) => Type::Dict(Box::new(Type::Any), Box::new(Type::Any)),
            Type::Result(..) => Type::Result(Box::new(Type::Any), Box::new(Type::Any)),
            // Type variables: a parameter `any` would ask for a function that
            // takes every value (S32). Only the number of parameters counts.
            Type::Fn(params, _) => {
                let some = Type::Var("any".into());
                Type::Fn(vec![some; params.len()], Box::new(Type::Any))
            }
            Type::Union(ts) => {
                let mut out: Vec<Type> = Vec::new();
                for t in ts.iter().map(|t| t.outer(types)) {
                    let members = match t {
                        Type::Union(ts) => ts,
                        t => vec![t],
                    };
                    for t in members {
                        if !out.contains(&t) {
                            out.push(t);
                        }
                    }
                }
                if out.iter().any(Type::accepts_all) {
                    return Type::Any;
                }
                Type::Union(out)
            }
            other => other.clone(),
        }
    }

    /// What an alias stands for; `None` for every other type.
    pub fn alias<'t>(&self, types: &'t [TypeDesc]) -> Option<&'t Type> {
        let Type::Named(id, _) = self else {
            return None;
        };
        match types.get(id.0 as usize).map(|d| &d.body) {
            Some(TypeBody::Alias(t)) => Some(t),
            _ => None,
        }
    }

    /// Whether the check accepts every value (so `list<T>` need not visit
    /// its elements).
    pub fn accepts_all(&self) -> bool {
        match self {
            Type::Any | Type::Var(_) => true,
            // `T | none`
            Type::Union(ts) => ts.iter().any(Type::accepts_all),
            _ => false,
        }
    }

    /// Binding strength for printing: `->` < `!` < `|` < everything else.
    fn level(&self) -> u8 {
        match self {
            Type::Fn(..) => 0,
            Type::Result(..) => 1,
            Type::Union(_) => 2,
            _ => 3,
        }
    }

    fn fmt_at(&self, f: &mut std::fmt::Formatter<'_>, min: u8) -> std::fmt::Result {
        if self.level() < min {
            write!(f, "(")?;
            self.fmt_at(f, 0)?;
            return write!(f, ")");
        }
        match self {
            Type::Any => write!(f, "any"),
            Type::Var(n) => write!(f, "{n}"),
            Type::Unit => write!(f, "()"),
            Type::Int => write!(f, "int"),
            Type::Float => write!(f, "float"),
            Type::Bool => write!(f, "bool"),
            Type::Str => write!(f, "str"),
            Type::Regex => write!(f, "regex"),
            Type::Named(_, n) => write!(f, "{n}"),
            Type::None => write!(f, "none"),
            Type::List(t) => {
                write!(f, "list<")?;
                t.fmt_at(f, 0)?;
                write!(f, ">")
            }
            Type::Tuple(ts) if ts.is_empty() => write!(f, "tuple"),
            // Never `(A, B)`: before `->` that is a list of parameters.
            Type::Tuple(ts) => {
                write!(f, "tuple<")?;
                for (i, t) in ts.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    t.fmt_at(f, 0)?;
                }
                write!(f, ">")
            }
            Type::Dict(k, v) => {
                write!(f, "dict<")?;
                k.fmt_at(f, 0)?;
                write!(f, ", ")?;
                v.fmt_at(f, 0)?;
                write!(f, ">")
            }
            Type::Union(ts) => {
                for (i, t) in ts.iter().enumerate() {
                    if i > 0 {
                        write!(f, " | ")?;
                    }
                    t.fmt_at(f, 3)?;
                }
                Ok(())
            }
            Type::Result(t, e) => {
                t.fmt_at(f, 2)?;
                write!(f, " ! ")?;
                e.fmt_at(f, 2)
            }
            Type::Fn(params, ret) => {
                match params.as_slice() {
                    [p] if p.level() > 0 => p.fmt_at(f, 1)?,
                    _ => {
                        write!(f, "(")?;
                        for (i, p) in params.iter().enumerate() {
                            if i > 0 {
                                write!(f, ", ")?;
                            }
                            p.fmt_at(f, 0)?;
                        }
                        write!(f, ")")?;
                    }
                }
                write!(f, " -> ")?;
                ret.fmt_at(f, 0)
            }
        }
    }
}

/// User spelling (syntax.md S4): `list<int>`, `int | none`, `int ! err`,
/// `(int, int) -> int`.
impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.fmt_at(f, 0)
    }
}

/// Index of a type in `Program::types`.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TypeId(pub u32);

/// A type made by `def` (C1).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TypeDesc {
    /// Its name in messages: `disk`, `json::value`.
    pub name: Rc<str>,
    /// Its type variables (S36): `T` of `def tree<T>`. Not checked when the
    /// program runs, except that an alias puts its arguments in.
    pub params: Vec<Rc<str>>,
    /// What it is.
    pub body: TypeBody,
}

/// What a `def` defines.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum TypeBody {
    /// Another name for a type. It may refer to itself, inside a list, dict,
    /// tuple, result, function or record (E0701).
    Alias(Type),
    /// A type of its own, with fields.
    Record(Rc<RecordType>),
    /// A type of its own that wraps a value of type `base` (C2).
    Class {
        /// The type.
        ty: Rc<RecordType>,
        /// What it wraps.
        base: Type,
    },
}

impl TypeBody {
    /// The type of its own; `None` for an alias.
    pub fn own(&self) -> Option<&Rc<RecordType>> {
        match self {
            TypeBody::Alias(_) => None,
            TypeBody::Record(ty) | TypeBody::Class { ty, .. } => Some(ty),
        }
    }
}

/// A record or class; every value of it (`value::Obj`) points here.
#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct RecordType {
    /// Its index: two record types are the same if their ids are.
    pub id: TypeId,
    /// Its name, as in `disk(host='nas')`.
    pub name: Rc<str>,
    /// Names of the fields, in order.
    pub fields: Vec<Rc<str>>,
    /// A class: no fields, but one wrapped value (C2).
    pub wraps: bool,
    /// Its methods, and the global slots that hold them (C2).
    pub methods: Vec<(Rc<str>, u32)>,
    /// A `@state` type, or the type of its states (S38).
    pub state: Option<StateType>,
}

/// The part of a record type in states (S38, 10.2).
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateType {
    /// A type with `@state(keep=n)`.
    Value {
        /// Older values a state keeps.
        keep: u16,
        /// The global slot of the constructor, whose parameters have the
        /// types of the fields: `s->set(f=v)` checks `v` against them.
        ctor: u32,
        /// The type of its states, `state<T>`.
        states: TypeId,
    },
    /// `state<T>` of such a type `T`: the record with the fields `current`,
    /// `previous` and `stack` that the compiler makes for each `@state`
    /// type. It shows as `state(…)` with the current value.
    States {
        /// `T`.
        of: TypeId,
    },
}

/// The fields of every `state<T>`, in order (S38).
pub const STATE_FIELDS: [&str; 3] = ["current", "previous", "stack"];

impl RecordType {
    /// The global slot of a method.
    pub fn method(&self, name: &str) -> Option<u32> {
        let found = self.methods.iter().find(|(n, _)| &**n == name);
        found.map(|(_, slot)| *slot)
    }

    /// The names of the methods that can be called with `->`: not operators.
    pub fn method_names(&self) -> impl Iterator<Item = &str> {
        let names = self.methods.iter().map(|(n, _)| &**n);
        names.filter(|n| n.starts_with(|c: char| c.is_alphabetic() || c == '_'))
    }
}

/// One `CHECKTYPE` site: the type and what is checked, for the message
/// (`parameter n of fact`, `binding x`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TypeCheck {
    /// Required type.
    pub ty: Type,
    /// Subject of the check, as named in R0204 messages.
    pub what: Rc<str>,
}

/// One captured value of a closure (Lua's `Upvaldesc` in `lobject.h`).
///
/// Captures are copied when the closure is created (plan D5): valo
/// bindings are immutable, so there are no open upvalues and no `CLOSE`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct UpvalDesc {
    /// Where the enclosing function finds the value.
    pub src: UpvalSrc,
    /// Source name of the captured binding (traces, debugger, disasm).
    pub name: Rc<str>,
}

/// Where `CLOSURE` takes a captured value from, relative to the function
/// that executes the `CLOSURE`.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpvalSrc {
    /// Its register `R[i]`.
    Reg(u8),
    /// Its own capture `captures[i]`.
    Upval(u8),
    /// Its own closure: a lambda inside a local fn that calls that fn.
    /// (Deviation from Lua's `instack`/`idx` pair; it keeps a closure from
    /// ever capturing itself, so closures form no `Rc` cycles.)
    Current,
}

/// One named local variable of a function: lives in register `reg` while
/// `start_pc <= pc < end_pc` (Lua's `LocVar` in `lfunc.h`; DWARF location
/// lists play the same role in native code).
///
/// Registers have no names at run time; without this table a debugger
/// could only show `R0`, `R1`, … A shadowing `let x` gets its own entry;
/// both may be live at once, and the later one is the visible one.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct LocalInfo {
    /// Source name.
    pub name: Rc<str>,
    /// Register (`R[reg]` of the function's frame).
    pub reg: u8,
    /// First instruction at which the variable holds its value: `0` for a
    /// parameter, the instruction after the initialiser for a `let`.
    pub start_pc: u32,
    /// First instruction after its scope (the end of its block).
    pub end_pc: u32,
}

impl LocalInfo {
    /// Whether the variable holds its value when instruction `pc` runs.
    pub fn live_at(&self, pc: usize) -> bool {
        (self.start_pc as usize..self.end_pc as usize).contains(&pc)
    }
}

/// Index of a native function in `builtins::NATIVES`.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NativeId(pub u16);

/// What a global slot holds.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalKind {
    /// A top-level `let` or `fn`, set by `SETGLOBAL`.
    User,
    /// A built-in function; the VM fills the slot before running `<main>`.
    Native(NativeId),
    /// A function of the application, `Program::imports[i]` (12.3); likewise.
    Host(u32),
}

/// Description of one global slot (plan D4). Built-in functions, top-level
/// `fn`s and top-level `let` bindings live in globals;
/// `GETGLOBAL`/`SETGLOBAL` address them by index (`Bx`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct GlobalDesc {
    /// Source name (shadowed top-level names get one slot each, so names may
    /// repeat). Used in error messages and the disassembly.
    pub name: Rc<str>,
    /// User slot or built-in.
    pub kind: GlobalKind,
}

/// A complete compiled program.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Program {
    /// Top-level code of the imported modules (`<module json>`), in the order
    /// in which they run: each after the modules it imports, all before
    /// `main`. They are separate from `main` because each must run as the
    /// only frame: a top-level `?` then ends the program (`TRY`).
    pub inits: Vec<Rc<Proto>>,
    /// Top-level code of the main file.
    pub main: Rc<Proto>,
    /// Global slots, indexed by `GETGLOBAL`/`SETGLOBAL` operand `Bx`.
    pub globals: Vec<GlobalDesc>,
    /// The types made by `def`, indexed by `TypeId` (C1).
    pub types: Vec<TypeDesc>,
    /// The types of the built-ins, indexed by `NativeId` (S32): their headers
    /// are known only to the compiler. May be empty (see `Proto::sigs`).
    pub natives: Vec<FnSig>,
    /// The source files, in order of `base`; never empty, main file first.
    pub files: Vec<FileDesc>,
    /// The capabilities it uses (12.8).
    pub needs: Needs,
    /// The `pub fn`s of the main file, in the order of the source (12.1): what
    /// an application can call.
    pub exports: Vec<Export>,
    /// The functions of the application that it calls (12.3).
    pub imports: Vec<HostImport>,
}

/// A function that the application must provide (12.3).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct HostImport {
    /// Its path: `app::double`.
    pub name: Rc<str>,
    /// The names of its parameters.
    pub params: Vec<Rc<str>>,
    /// The types it is declared with.
    pub sig: FnSig,
    /// Its declaration.
    pub span: SrcSpan,
}

/// A public function of the main file (12.1). Its parameters and types are
/// those of the function in the slot (`Program::function`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Export {
    /// Its name.
    pub name: Rc<str>,
    /// Its global slot; for overloads, that of their dispatcher.
    pub slot: u32,
}

/// One source file of a program: enough to turn a position into
/// `name:line:column` without the text.
///
/// The files of a program share one range of positions (the compiler's
/// `SourceMap`): a `SrcSpan` in this file is `base` + the byte offset.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct FileDesc {
    /// Name, for messages.
    pub name: Rc<str>,
    /// Position of the file's first byte.
    pub base: u32,
    /// Part of valo itself: the debugger does not stop there.
    pub std: bool,
    /// Byte offset within the file at which each line starts (line 1 at
    /// index 0).
    pub line_starts: Vec<u32>,
}

impl Program {
    /// The function that the top-level code of a file puts into a global slot
    /// before anything else runs (`CLOSURE` + `SETGLOBAL`): a top-level `fn`,
    /// a constructor or a method. `None` for a `let`.
    pub fn function(&self, slot: u32) -> Option<&Rc<Proto>> {
        self.functions()
            .find(|(s, ..)| *s == slot)
            .map(|(_, f, _)| f)
    }

    /// All of them: the slot, the function, and where it is defined (the
    /// top-level code and the index of its `CLOSURE`).
    pub fn functions(&self) -> impl Iterator<Item = (u32, &Rc<Proto>, (&Rc<Proto>, usize))> {
        let tops = self.inits.iter().chain([&self.main]);
        tops.flat_map(|top| {
            let pairs = top.code.windows(2).enumerate();
            pairs.filter_map(move |(pc, pair)| {
                let (make, set) = (pair[0], pair[1]);
                let defines = make.op() == Ok(OpCode::CLOSURE)
                    && set.op() == Ok(OpCode::SETGLOBAL)
                    && make.a() == set.a();
                let f = top.protos.get(usize::from(make.bx()))?;
                defines.then_some((u32::from(set.bx()), f, (top, pc)))
            })
        })
    }

    /// Index in `files` of the file that contains a position.
    pub fn file_at(&self, pos: u32) -> usize {
        // The last file that starts at or before `pos`; file 0 starts at 0.
        self.files.partition_point(|f| f.base <= pos) - 1
    }

    /// 1-based line and byte-based column of a position, within its file. Use the compiler's
    /// source map instead when the source text is available (it counts
    /// columns in characters).
    pub fn line_col(&self, pos: u32) -> (u32, u32) {
        let file = &self.files[self.file_at(pos)];
        let offset = pos - file.base;
        // `binary_search` finds `offset` in the sorted line-start table:
        // `Ok(i)`  = offset is exactly the start of line i;
        // `Err(i)` = offset would be inserted at i, so it lies on line i - 1.
        let line = match file.line_starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        (line as u32 + 1, offset - file.line_starts[line] + 1)
    }
}

/// Byte offsets of line starts in `text` (always starts with 0).
pub fn line_starts(text: &str) -> Vec<u32> {
    // RUST: an iterator chain. `once(0)` yields 0; `match_indices('\n')` yields
    // the position of every newline; each line starts one byte after a
    // newline; `collect()` gathers everything into a `Vec<u32>`.
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i as u32 + 1))
        .collect()
}

/// Incremental builder for hand-assembled prototypes, used by VM unit tests
/// to exercise opcodes before the parser supports them.
///
/// ```
/// use valo_vm::chunk::ProtoBuilder;
/// use valo_vm::opcode::{Instr, OpCode};
/// let program = ProtoBuilder::new("<main>", 1)
///     .op(Instr::asbx(OpCode::LOADI, 0, 42))
///     .op(Instr::abc(OpCode::RETURN, 0, 0, 0))
///     .program();
/// assert_eq!(program.main.code.len(), 2);
/// ```
#[derive(Debug)]
pub struct ProtoBuilder {
    proto: Proto,
    globals: Vec<GlobalDesc>,
}

impl ProtoBuilder {
    /// Start a prototype with the given name and register count.
    pub fn new(name: &str, num_regs: u8) -> ProtoBuilder {
        ProtoBuilder {
            proto: Proto {
                // RUST: `.into()` converts `&str` into `Rc<str>` (via the
                // standard `From` trait); the target type is inferred.
                name: name.into(),
                arity: 0,
                required: 0,
                accs: 0,
                loop_start: None,
                num_regs,
                code: Vec::new(),
                consts: Vec::new(),
                spans: Vec::new(),
                def_span: SrcSpan::default(),
                protos: Vec::new(),
                locals: Vec::new(),
                upvals: Vec::new(),
                checks: Vec::new(),
                patterns: Vec::new(),
                ret_type: None,
                overloads: Vec::new(),
                is_method: false,
                sigs: Vec::new(),
            },
            globals: Vec::new(),
        }
    }

    /// Append an instruction with an empty span.
    // RUST: `mut self` takes the builder by value (ownership moves in), changes
    // it, and hands it back, so calls can be chained: `.op(..).op(..)`.
    pub fn op(mut self, instr: Instr) -> ProtoBuilder {
        self.proto.code.push(instr);
        self.proto.spans.push(SrcSpan::default());
        self
    }

    /// Append a constant.
    pub fn konst(mut self, k: Const) -> ProtoBuilder {
        self.proto.consts.push(k);
        self
    }

    /// Set the number of parameters (all required).
    pub fn arity(mut self, n: u8) -> ProtoBuilder {
        self.proto.arity = n;
        self.proto.required = n;
        self
    }

    /// Set the number of accumulators.
    pub fn accs(mut self, n: u8) -> ProtoBuilder {
        self.proto.accs = n;
        self
    }

    /// Set the number of parameters without a default (after `arity`).
    pub fn required(mut self, n: u8) -> ProtoBuilder {
        self.proto.required = n;
        self
    }

    /// Record a named local in register `reg`, live for `start..end`.
    pub fn local(mut self, name: &str, reg: u8, start: u32, end: u32) -> ProtoBuilder {
        self.proto.locals.push(LocalInfo {
            name: name.into(),
            reg,
            start_pc: start,
            end_pc: end,
        });
        self
    }

    /// Declare the next captured value (`captures[i]` of closures of this
    /// prototype).
    pub fn upval(mut self, name: &str, src: UpvalSrc) -> ProtoBuilder {
        self.proto.upvals.push(UpvalDesc {
            src,
            name: name.into(),
        });
        self
    }

    /// Add an annotation check (the next `CHECKTYPE` index, M10).
    pub fn check(mut self, what: &str, ty: Type) -> ProtoBuilder {
        self.proto.checks.push(TypeCheck {
            ty,
            what: what.into(),
        });
        self
    }

    /// Declare the return type (M10).
    pub fn ret(mut self, ty: Type) -> ProtoBuilder {
        self.proto.ret_type = Some(ty);
        self
    }

    /// Declare the types of the parameters and the result (S32).
    pub fn sig(mut self, params: Vec<Type>, ret: Type) -> ProtoBuilder {
        self.proto.sigs.push(FnSig {
            params,
            ret,
            declared: true,
        });
        self
    }

    /// Add a nested prototype (the next `CLOSURE` index).
    pub fn proto(mut self, child: Proto) -> ProtoBuilder {
        self.proto.protos.push(Rc::new(child));
        self
    }

    /// Declare the next global slot (used by `program`).
    pub fn global(mut self, name: &str) -> ProtoBuilder {
        self.globals.push(GlobalDesc {
            name: name.into(),
            kind: GlobalKind::User,
        });
        self
    }

    /// Declare the next global slot as the built-in `NATIVES[id]`.
    pub fn native_global(mut self, id: u16) -> ProtoBuilder {
        let name = crate::builtins::NATIVES
            .get(id as usize)
            .map_or("<native>", |n| n.name);
        self.globals.push(GlobalDesc {
            name: name.into(),
            kind: GlobalKind::Native(NativeId(id)),
        });
        self
    }

    /// Finish the prototype.
    pub fn build(self) -> Proto {
        self.proto
    }

    /// Wrap the prototype as the `main` of a program.
    pub fn program(self) -> Program {
        Program {
            inits: Vec::new(),
            main: Rc::new(self.proto),
            globals: self.globals,
            types: Vec::new(),
            natives: Vec::new(),
            files: vec![FileDesc {
                name: "<test>".into(),
                base: 0,
                std: false,
                line_starts: vec![0],
            }],
            needs: Needs::default(),
            exports: Vec::new(),
            imports: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_starts_and_line_col() {
        let ls = line_starts("ab\ncd\n\nx");
        assert_eq!(ls, vec![0, 3, 6, 7]);
        let p = Program {
            inits: Vec::new(),
            main: Rc::new(ProtoBuilder::new("<main>", 1).build()),
            globals: Vec::new(),
            types: Vec::new(),
            natives: Vec::new(),
            files: vec![
                FileDesc {
                    name: "t".into(),
                    base: 0,
                    std: false,
                    line_starts: ls,
                },
                FileDesc {
                    name: "u".into(),
                    base: 9,
                    std: false,
                    line_starts: vec![0, 2],
                },
            ],
            needs: Needs::default(),
            exports: Vec::new(),
            imports: Vec::new(),
        };
        assert_eq!(p.line_col(0), (1, 1));
        assert_eq!(p.line_col(4), (2, 2));
        assert_eq!(p.line_col(6), (3, 1));
        assert_eq!(p.line_col(7), (4, 1));
        // The EOF position of `t` (8) is still `t`; 9 starts `u`.
        assert_eq!((p.file_at(8), p.line_col(8)), (0, (4, 2)));
        assert_eq!((p.file_at(9), p.line_col(9)), (1, (1, 1)));
        assert_eq!((p.file_at(12), p.line_col(12)), (1, (2, 2)));
    }
}
