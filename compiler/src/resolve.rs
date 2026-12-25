//! # Name resolution (`resolve.rs`)
//!
//! **What this file is:** the pass between parsing and code generation that
//! answers "which binding does this name refer to?". For every `Name`
//! expression it records a `Res` (a global slot or a local binding), and for
//! every `let` it records which slot the binding defines. Code generation
//! reads these side tables (keyed by `ast::NodeId`) instead of looking names
//! up itself.
//!
//! **Pipeline position:** `ast::Program` in → `Resolved` out → `codegen.rs`.
//! Entry point: `resolve`. Printed by `valo check --dump resolved` (`dump`).
//!
//! **Textbook chapter:** `docs/impl/06-code-generation.md` (*Closures*, M6) and
//! `docs/impl/11-roadmap.md`.
//!
//! ## Rules (plan D4, D14, syntax.md S5, S13, S19)
//!
//! - **Global slots** are numbered before anything is resolved: first the
//!   built-ins (`vm::builtins::NATIVES`, slots `0..N`, the *prelude*), then
//!   every top-level `fn` and every top-level `let` in source order.
//! - **Top-level `fn`s are hoisted** (Rust item rule): visible in the whole
//!   file. A top-level `let` with the same name shadows the fn from its line
//!   on. Two top-level fns with the same name: E0207.
//! - `let` inside a block or fn body is a **local**, visible until the end
//!   of its block. Parameters are locals of their fn. A `fn` inside a block
//!   (S21) is a local too, visible from its line on; inside its own body its
//!   name is `Res::SelfRef` (the running closure, `GETSELF`).
//! - **Captures** (M6, plan D5): a lambda or nested fn that uses a local of
//!   an enclosing function captures it. Lookup walks the function stack
//!   outwards (Lua's `singlevar`); every function between the use and the
//!   definition gets a capture entry (`Resolved::captures`), and the use
//!   becomes `Res::Upvalue { index }`. Globals are never captured.
//! - A local fn may not use a *later* local fn of its block: local mutual
//!   recursion is E0204 (Q16); define such fns at the top level.
//! - Shadowing is allowed in the same scope (Q7=b): every `let` makes a new
//!   binding. The initialiser is resolved *before* the new name is added, so
//!   `let x = x + 1` reads the previous `x`.
//! - Lookup order: locals (innermost block first, newest first), then
//!   top-level `let`s seen so far (newest first), then top-level fns, then
//!   imported names, then the prelude. Each function on the stack is searched before the
//!   globals.
//! - **Paths** `int::parse` (S26, S27): the part before `::` is looked up in
//!   `Resolver::namespaces` (built-in types, imported modules), never
//!   among values, so no binding can hide it. The whole path resolves to a
//!   global slot at compile time: a call costs the same as `f(x)`.
//! - **Modules** (S26, I3) are resolved one after the other, dependencies
//!   first, into one set of global slots; `Resolver::exports` holds what
//!   the finished ones offer. A name listed in `from … import` and the short
//!   form (`json` for `json::json`) are found after the file's own top-level
//!   names and before the prelude; they may not collide with a fn of the
//!   file, the prelude or each other (E0504).
//! - **Overloads** (S29, O1): a top-level `fn` and the `overload fn`s of its
//!   name form a family with one global slot and one signature;
//!   `Resolver::family` checks it with `overload.rs`.
//! - **Inside a fn body** "top-level `let`s seen so far" means: those before
//!   the `fn`. If the name is still not found, the first *later* top-level
//!   `let` of that name is used (a forward reference; reading it before it
//!   is set is the runtime error R0302).
//! - **Signatures**: top-level and local fns and natives have a known
//!   signature, and so do bindings initialised with one of them (`let g =
//!   f`), with a lambda or with a `_` partial (`let inc = add(1, _)`). Calls
//!   to a known signature are checked here (E0205) instead of at runtime
//!   (R0207).
//! - **Types** in annotations live in their own namespace: `int float bool
//!   str none any err`, `list<T>`, `dict<K, V>`, `tuple<…>` and the fn's
//!   type variables (E0402 unknown name, E0403 wrong number of type
//!   arguments). They are only checked for existence here; values are
//!   checked at runtime from M10.
//! - Errors: E0201 undefined name (+ did-you-mean), E0203 top-level name used
//!   before its definition, E0205 wrong number of arguments, E0206 `_` used
//!   as a value, E0207 defined twice, E0402/E0403 bad type, E0421 defaulted
//!   parameter passed by position, E0422 keyword arguments to an unknown
//!   callee, E0424 unknown keyword / required parameter passed by name,
//!   E0425 keyword given twice, E0503 unknown or private name of a module,
//!   E0504 import collision, E0505 module as a value, E0506 statement in an
//!   imported file, E0507 unknown name before `::`,
//!   E0601–E0603 overload families, E0604 unreachable arm, E0204 local fn uses a later local fn, E0401 literal argument or result of the wrong type,
//!   E0404 argument, `let`, result or default of a type that can never match, E0208
//!   `?` inside a comprehension (M8), E0301 more than 255 captures, E0801 own
//!   call that is no tail call in a `@tail` fn, E0802 one that does not name
//!   every accumulator (S31).
//! - **Own calls** (S31): a call inside a fn whose target has the fn's own
//!   `SigKey` (`Resolver::own_call`). Where an expression stands (`Pos`) is
//!   passed down, for tail calls and for the reason in E0801 and E0802.
//! - **Keyword arguments** (S19, plan D28): for a call to a known signature,
//!   `plan_call` records which argument fills each parameter
//!   (`Resolved::calls`, a `CallPlan`); omitted defaulted parameters become
//!   `Slot::Missing`. Defaults are resolved in a scope holding only the
//!   earlier parameters.
//!
//! ## Where to change things
//!
//! | I want to…                                | Look at                                     |
//! |-------------------------------------------|---------------------------------------------|
//! | resolve a new expression kind             | `Resolver::expr` (recurse into children)     |
//! | add a scope-introducing construct         | push/pop a `Scope` on the current `FnScope` (see `ExprKind::Block`) |
//! | add a function-like construct             | push/pop a `FnScope` (see `fn_def`, `lambda`) |
//! | change the lookup order                   | `Resolver::lookup`, `lookup_in` (captures)    |
//! | change undefined-name messages            | `Resolver::undefined`, `suggest`             |
//! | change how `a::b` is looked up            | `Resolver::path`, `namespace`, `builtin_namespaces` |
//! | change what an import makes visible       | `Resolver::import`, `add_imported`, `exports_of` |
//! | change what is known of a function        | `Sig` (built-ins: `headers.rs`)              |
//! | change the rules of overload families     | `Resolver::declare_families`, `family`; `overload.rs` |
//! | change argument checks of calls           | `Resolver::call`, `plan_call`, `wrong_count` |
//! | change calls of an alias (§7.1)           | `Resolver::alias_called`, `alias_call`; `Resolved::alias_calls` |
//! | add a builtin type name                   | `SCALAR_TYPES`, `GENERIC_TYPES`, `Resolver::check_type` |
//! | change the `--dump resolved` format       | `dump`                                       |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `HashMap<NodeId, Res>` — side tables keyed by node id (*Structs*).
//! - `.iter().rev().find_map(..)` — search from the end (*Closures and iterators*).
//! - newtypes `BindingId(u32)`, `GlobalId(u32)` so the two kinds of index
//!   cannot be mixed up (*Structs*).
//! - recursion over a stack of scopes with `&mut self` (`lookup_in`), adding
//!   capture entries on the way back out (*Ownership and borrowing*).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::ops::Range;
use std::rc::Rc;

use valo_vm::builtins::{NATIVES, native_id, native_method, native_methods};
pub use valo_vm::chunk::TypeId;
use valo_vm::chunk::{
    Export, FnSig, NativeId, RecordType, STATE_FIELDS, StateType, Type, TypeBody, TypeDesc,
};
use valo_vm::signature::{fn_fits, mentions_function};
use valo_vm::suggest::suggest;
use valo_vm::text::HoleType;
use valo_vm::value::Value;

use crate::ast::{
    Arg, Arm, BinOp, Binding, DefBody, Defer, Expr, ExprKind, FnDef, Import, ImportName,
    ImportWhat, Item, Lambda, LambdaOrigin, Match, NodeId, On, Param, Path, Pattern, PatternKind,
    SELF, StateDecl, StrPart, TypeDef, TypeExpr, TypeKind, With,
};
use crate::desugar::SLICE;
use crate::diagnostic::Diagnostic;
use crate::headers;
use crate::modules::{Module, Target, native_modules};
use crate::overload::{Kinds, Relation, dispatch_order, relation};
use crate::pattern::covered_by;
use crate::span::{SourceMap, Span};
use crate::types::{
    Member, Types, binary_type, bind_vars, builtin_name, constant_value, head, index_type,
    literal_mismatch, member, substitute, type_mismatch, unguarded_cycle, unwrapped,
};

/// Index of a local binding (unique per program; codegen maps it to a register).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindingId(pub u32);

/// Index of a global slot (`GETGLOBAL`/`SETGLOBAL` operand).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlobalId(pub u32);

/// What a name refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Res {
    /// A local binding of the current function (lives in a register).
    Local(BindingId),
    /// A global slot.
    Global(GlobalId),
    /// A local of an enclosing function, captured by the current one:
    /// `captures[index]` of the running closure (`GETUPVAL`, M6).
    Upvalue {
        /// The captured binding.
        binding: BindingId,
        /// Its position in the current function's capture list.
        index: u8,
    },
    /// The name of the local fn whose body this is: the running closure
    /// itself (`GETSELF`, M6). Never captured, so a closure never holds
    /// itself (no `Rc` cycle).
    SelfRef(BindingId),
}

impl Res {
    /// The local binding this refers to, if any.
    pub fn binding(self) -> Option<BindingId> {
        match self {
            Res::Local(b) | Res::Upvalue { binding: b, .. } | Res::SelfRef(b) => Some(b),
            Res::Global(_) => None,
        }
    }
}

/// Where a captured value comes from, seen from the enclosing function
/// that creates the closure (becomes `chunk::UpvalSrc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureFrom {
    /// A local (register) of the enclosing function.
    Local(BindingId),
    /// A capture of the enclosing function itself.
    Upvalue(u8),
    /// The enclosing function's own closure (it is a local fn using its
    /// own name inside a lambda it creates).
    SelfFn,
}

/// One captured binding of a lambda or nested fn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    /// The binding (its name is `Resolved::locals[binding].name`).
    pub binding: BindingId,
    /// Where the enclosing function finds it.
    pub from: CaptureFrom,
}

/// The capture list of one lambda or nested fn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnCaptures {
    /// Fn name, or `lambda`.
    pub name: String,
    /// Where it is defined.
    pub span: Span,
    /// Index = upvalue index.
    pub list: Vec<Capture>,
}

/// A declared local, for diagnostics and dumps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefInfo {
    /// Source name.
    pub name: String,
    /// Span of the name where it is defined.
    pub span: Span,
    /// Its type annotation.
    pub ann: Option<Span>,
    /// A parameter (else a `let` or a local fn).
    pub param: bool,
}

/// What a global slot holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalSlot {
    /// Built-in `NATIVES[i]`.
    Native(u16),
    /// A top-level `fn`.
    Fn,
    /// A top-level `let`.
    Let,
    /// A function of the application, which has no body (12.3).
    Host,
}

/// A global slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalInfo {
    /// Source name.
    pub name: String,
    /// Span of the defining name (empty for built-ins).
    pub span: Span,
    /// The type annotation of a `let`.
    pub ann: Option<Span>,
    /// Kind of slot.
    pub slot: GlobalSlot,
}

/// One resolved name use, in source order (for `--dump resolved`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    /// Span of the name.
    pub span: Span,
    /// The name.
    pub name: String,
    /// Its target.
    pub res: Res,
}

/// Output of name resolution.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resolved {
    /// `ExprKind::Name` node → its target.
    pub names: HashMap<NodeId, Res>,
    /// Defining node → the slot it defines: `Binding` (`None` for `let _`),
    /// `Param` (a local) and `FnDef` (a global).
    pub lets: HashMap<NodeId, Option<Res>>,
    /// Global slots, indexed by `GlobalId` (built-ins first).
    pub globals: Vec<GlobalInfo>,
    /// Local bindings, indexed by `BindingId`.
    pub locals: Vec<DefInfo>,
    /// Every name use, in source order.
    pub uses: Vec<Use>,
    /// Calls to a statically known callee: which argument fills each
    /// parameter (M4b). Calls not listed pass their arguments as written.
    pub calls: HashMap<NodeId, CallPlan>,
    /// Captures of every lambda (keyed by its `Expr` id) and nested fn
    /// (keyed by its `FnDef` id), M6.
    pub captures: HashMap<NodeId, FnCaptures>,
    /// Known signatures.
    pub sigs: Vec<Sig>,
    /// Name target → index into `sigs`.
    pub known: HashMap<SigKey, usize>,
    /// What each module sees, indexed like the modules.
    pub scopes: Vec<ModuleScope>,
    /// The overload families, by the node of their first member.
    pub families: HashMap<NodeId, Family>,
    /// The types made by `def` (C1), indexed by `TypeId`.
    pub types: Vec<TypeDesc>,
    /// Where they are defined, likewise.
    pub type_defs: Vec<TypeInfo>,
    /// Which of them a name in a type means: the span of the name (or path).
    pub type_names: HashMap<Span, TypeId>,
    /// `MethodCall` node → the slot of its method (C2). Calls not listed find
    /// their method when they run.
    pub methods: HashMap<NodeId, GlobalId>,
    /// The **own calls** (S31): calls of a fn inside itself, also from a
    /// lambda or local fn there.
    pub own_calls: HashMap<NodeId, OwnCall>,
    /// Lambdas that have types from where they are written (S32).
    pub lambda_types: HashMap<NodeId, LambdaTypes>,
    /// The parameters among them without an annotation, for the language
    /// server.
    pub inherited: HashMap<BindingId, Type>,
    /// Calls of a built-in that call a special method of their first
    /// argument, whose type is known (S36: `len(t)` calls `tree->len`), for
    /// the language server: the span of the callee (for `x in v`, the text
    /// between `x` and `v`) → the method.
    pub hooks: HashMap<Span, GlobalId>,
    /// `s->set(…)` of a state (S38, 10.2), by the `MethodCall` node.
    pub state_sets: HashMap<NodeId, StateSet>,
    /// The field indexes of the path of every `Changed` test of `on` (S38,
    /// 10.5), by its node.
    pub on_paths: HashMap<NodeId, Vec<u16>>,
    /// The second constructor of each `@state` type, which makes a plain
    /// value: its methods call it (S38). By the `TypeDef` node.
    pub plain_constructors: HashMap<NodeId, GlobalId>,
    /// The names of open states (S38): the states of a `with`, in its
    /// condition, body and deferred work. For hovers.
    pub open_states: HashSet<BindingId>,
    /// Calls of an alias (S8, §7.1), by the `Call` node: their result is
    /// checked against the alias when they run.
    pub alias_calls: HashMap<NodeId, AliasCall>,
    /// The `pub fn`s of the main file (12.1).
    pub exports: Vec<Export>,
}

/// A call of an alias: `name(…)` or `module::name(…)` (§7.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasCall {
    /// The alias.
    pub ty: TypeId,
    /// As the call writes it: `pair`, `m::pair`.
    pub shown: String,
    /// The callee is the built-in that makes values of what the alias stands
    /// for (`dict`, `int`, `float`, `str`), resolved like a call of it.
    /// Otherwise the call is a checked cast of its one argument.
    pub forwards: bool,
}

/// A change of a state: `s->set(a = x, b = y)` or `s->set(**v)` (S38).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateSet {
    /// The fields set by name, in the order of the arguments; empty for
    /// `**v`, which replaces the whole value.
    pub names: Vec<String>,
    /// On an open state, inside its loop: the change is queued and its
    /// values are lambdas of the state (10.4).
    pub queued: bool,
    /// `immediate_set` (queued only).
    pub immediate: bool,
}

/// The types of a lambda (S32), besides its own annotations.
#[derive(Debug, Clone, PartialEq)]
pub struct LambdaTypes {
    /// Of every parameter.
    pub params: Vec<Type>,
    /// Of the result.
    pub ret: Type,
    /// Whether they must be checked when it runs. Not for a `_` partial of a
    /// known callee, which checks them itself.
    pub checked: bool,
}

/// An own call (S31).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnCall {
    /// A tail call of the fn: the running frame is the fn's and ends here.
    pub tail: bool,
    /// Inside a lambda or local fn within the fn.
    pub nested: bool,
}

/// A type made by `def`, for diagnostics and editors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeInfo {
    /// Span of the defining name.
    pub span: Span,
    /// The whole definition.
    pub def: Span,
}

impl Resolved {
    /// The known signature of a name's target.
    pub fn sig(&self, r: Res) -> Option<&Sig> {
        self.known.get(&sig_key(r)).map(|&i| &self.sigs[i])
    }

    /// How many older values the states of `id` keep, if `id` is a type
    /// with `@state` (S38). For hovers.
    pub fn state_keep(&self, id: TypeId) -> Option<u16> {
        match self.types.get(id.0 as usize)?.body.own()?.state? {
            StateType::Value { keep, .. } => Some(keep),
            StateType::States { .. } => None,
        }
    }

    /// To lower annotations.
    pub fn types(&self) -> Types<'_> {
        Types::new(&self.types, &self.type_names)
    }
}

/// An overload family (O1). All members share one global slot, which holds
/// the dispatcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    /// Its members in source order (`FnDef` nodes), the first one included.
    pub members: Vec<NodeId>,
    /// The order in which the dispatcher tries them (indices into `members`).
    pub order: Vec<usize>,
}

/// How a call's arguments map onto the callee's parameters, in declaration
/// order (keyword arguments normalised, plan D28).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallPlan {
    /// One entry per parameter, up to the last one that is passed; omitted
    /// trailing defaulted parameters are left out (the VM fills them with
    /// `Missing`).
    pub slots: Vec<Slot>,
    /// For a constructor call with a spread `**d` (C1): which argument it is,
    /// and the type that `d` must have.
    pub spread: Option<(usize, TypeId)>,
    /// For an own call of a fn with accumulators (S31): how many of the slots,
    /// at the end, are for these. All parameters have a slot then.
    pub accs: usize,
}

/// What fills one parameter slot of a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// `args[i]` of the call (source order).
    Arg(usize),
    /// Nothing: the callee computes the default (`LOADMISSING`).
    Missing,
    /// This field of the spread argument.
    Spread,
    /// The value that the accumulator in this slot has now (S31).
    Keep,
}

/// Scalar type names (S4, S9, S10, S13).
const SCALAR_TYPES: &[&str] = &["int", "float", "bool", "str", "regex", "none", "any", "err"];
/// Generic type names and their number of type arguments (`None` = one or more).
const GENERIC_TYPES: &[(&str, Option<usize>)] =
    &[("list", Some(1)), ("dict", Some(2)), ("tuple", None)];

/// The built-in functions that make a value of a built-in type, which a call
/// of an alias of that type calls (§7.1). (`list` and `bool` have none.)
const CONVERSIONS: &[&str] = &["int", "float", "str", "dict"];

/// Whether `name` is a built-in type, which no module may be called (S27).
pub fn is_builtin_type(name: &str) -> bool {
    SCALAR_TYPES.contains(&name) || GENERIC_TYPES.iter().any(|(n, _)| *n == name)
}

/// Names reached with `name::member`: a built-in type (I2) or an imported
/// module (I3).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Namespace {
    /// The part before `::`.
    name: String,
    /// What may stand after `::`.
    members: Vec<(String, GlobalId)>,
    /// The same, in types.
    types: Vec<(String, TypeId)>,
    /// Top-level names of the module that are not `pub`, and where they are
    /// defined.
    private: Vec<(String, Span)>,
    /// The import line (`None` for a built-in type).
    import: Option<Span>,
}

/// What a resolved module offers to the files that import it.
#[derive(Debug, Clone, Default)]
struct Exports {
    /// The module's own name.
    name: String,
    /// Its `pub` names.
    public: Vec<(String, GlobalId)>,
    /// Its `pub` types. (A record is here and, as a constructor, above.)
    types: Vec<(String, TypeId)>,
    /// Its other top-level names.
    private: Vec<(String, Span)>,
}

/// A name an import makes usable without `::`.
#[derive(Debug, Clone)]
struct Imported {
    name: String,
    global: GlobalId,
    /// Where it is imported.
    span: Span,
    /// The short form of `import json` (`json` for `json::json`), not a name
    /// listed after `from … import`.
    short: bool,
}

/// A type an import makes usable without `::`.
#[derive(Debug, Clone)]
struct ImportedType {
    name: String,
    id: TypeId,
    /// Where it is imported.
    span: Span,
    /// As in `Imported`.
    short: bool,
}

/// One namespace per built-in type that a program can name before `::`
/// (`none` is a keyword and `any` holds no values of its own).
fn builtin_namespaces() -> Vec<Namespace> {
    SCALAR_TYPES
        .iter()
        .copied()
        .chain(GENERIC_TYPES.iter().map(|(n, _)| *n))
        .filter(|n| !matches!(*n, "none" | "any"))
        .map(|n| Namespace {
            name: n.to_string(),
            members: Vec::new(),
            types: Vec::new(),
            private: Vec::new(),
            import: None,
        })
        .collect()
}

/// The signature of a statically known callee.
#[derive(Debug, Clone, PartialEq)]
pub struct Sig {
    /// Name as defined (`new`, not `json::new`; a built-in's whole path).
    pub name: String,
    /// Type variables.
    pub type_params: Vec<String>,
    /// Parameters in order.
    pub params: Vec<SigParam>,
    /// Return type (`None` for a lambda).
    pub ret: Option<Span>,
    /// How many leading parameters may be passed by position: the required
    /// ones, plus a built-in's omittable positional ones (`range(a, b)`,
    /// Q26). The rest are keyword-only (S19).
    pub positional: usize,
    /// Where it is defined (`None` for built-ins).
    pub def: Option<Span>,
    /// For a built-in: its index in `NATIVES`. The other spans of the
    /// signature are then ranges of its header's text (`headers::header`).
    pub native: Option<u16>,
    /// For an overload family (O1): its members, as indices into
    /// `Resolved::sigs`. The parameters above are the first member's, with
    /// the union of all members' types.
    pub overloads: Vec<usize>,
    /// For the constructor of a record (C1): its type. All parameters are
    /// passed by name.
    pub record: Option<TypeId>,
    /// For every constructor, also of a class (C2): the type it makes.
    pub makes: Option<TypeId>,
    /// The constructor of a `@state` type, outside of its methods: it makes
    /// a state of that value (S38).
    pub state: bool,
    /// The type of the result (`ret` without a type).
    pub ret_ann: Option<TypeExpr>,
    /// The accumulators of the fn (S31), which only its own calls may name.
    pub accs: Vec<SigParam>,
}

/// A parameter of a [`Sig`].
#[derive(Debug, Clone, PartialEq)]
pub struct SigParam {
    /// Its name.
    pub name: String,
    /// May be omitted.
    pub has_default: bool,
    /// The whole parameter as written: `indent: int = 0`.
    pub span: Span,
    /// Its type (a lambda's may be missing).
    pub ann: Option<TypeExpr>,
}

impl SigParam {
    fn new(p: &Param) -> SigParam {
        SigParam {
            name: p.name.clone(),
            has_default: p.default.is_some(),
            span: param_span(p),
            ann: p.ann.clone(),
        }
    }
}

impl Sig {
    fn new(name: &str, params: &[Param]) -> Sig {
        Sig {
            name: name.to_string(),
            type_params: Vec::new(),
            params: params.iter().map(SigParam::new).collect(),
            ret: None,
            positional: params.iter().filter(|p| p.default.is_none()).count(),
            def: None,
            native: None,
            overloads: Vec::new(),
            record: None,
            makes: None,
            state: false,
            ret_ann: None,
            accs: Vec::new(),
        }
    }

    /// Of the constructor of type `id`.
    fn of_constructor(d: &TypeDef, params: &[Param], id: TypeId) -> Sig {
        let sig = Sig::new(&d.name, params);
        let record = matches!(d.body, DefBody::Record(_)).then_some(id);
        Sig {
            ret: Some(d.name_span),
            positional: if record.is_some() { 0 } else { sig.positional },
            def: Some(d.name_span),
            type_params: d.type_params.iter().map(|(n, _)| n.clone()).collect(),
            record,
            makes: Some(id),
            ..sig
        }
    }

    /// Of a method of type `def_name`, without `self`.
    fn of_method(m: &FnDef, def_name: &str) -> Sig {
        let mut sig = Sig::of_fn(m);
        sig.params.remove(0);
        sig.positional -= 1;
        sig.name = format!("{def_name}->{}", m.name);
        sig
    }

    /// Of a fn definition.
    fn of_fn(d: &FnDef) -> Sig {
        Sig {
            type_params: d.type_params.iter().map(|(n, _)| n.clone()).collect(),
            ret: d.ret.as_ref().map(|t| t.span),
            ret_ann: d.ret.clone(),
            def: Some(d.name_span),
            accs: d.accs.iter().map(SigParam::new).collect(),
            ..Sig::new(&d.name, &d.params)
        }
    }

    /// Of the built-in `NATIVES[i]`, with the types of its header.
    fn of_native(i: usize) -> Sig {
        let (native, def) = (&NATIVES[i], &headers::header(i).def);
        let sig = match native.method() {
            Some((ty, _)) => Sig::of_method(def, ty),
            None => Sig::of_fn(def),
        };
        Sig {
            name: native.name.to_string(),
            positional: native.params[native.hidden()..]
                .iter()
                .filter(|p| !p.has_default || p.positional)
                .count(),
            def: None,
            native: Some(i as u16),
            ..sig
        }
    }

    /// How a call is written: `area(a: int, unit: str = 'm') -> str`, with
    /// `shown` as the name; and the byte range of each parameter in it.
    pub fn label(&self, shown: &str, sm: &SourceMap) -> (String, Vec<Range<usize>>) {
        let slice = |span: Span| match self.native {
            Some(i) => &headers::header(i as usize).text[span.start as usize..span.end as usize],
            None => sm.slice(span),
        };
        // A parameter may be written over several lines.
        let one_line = |span| slice(span).split_whitespace().collect::<Vec<_>>().join(" ");
        let mut out = shown.to_string();
        if !self.type_params.is_empty() {
            let _ = write!(out, "<{}>", self.type_params.join(", "));
        }
        out.push('(');
        let mut ranges = Vec::new();
        for (i, p) in self.params.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let start = out.len();
            out.push_str(&one_line(p.span));
            ranges.push(start..out.len());
        }
        out.push(')');
        if let Some(ret) = self.ret {
            let _ = write!(out, " -> {}", one_line(ret));
        }
        (out, ranges)
    }
}

/// From a parameter's name to the end of its default or type.
fn param_span(p: &Param) -> Span {
    let end = match (&p.default, &p.ann) {
        (Some(d), _) => d.span,
        (None, Some(t)) => t.span,
        (None, None) => p.span,
    };
    p.span.to(end)
}

/// The names one module sees at the end of its top level, in lookup order,
/// for the language server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleScope {
    /// Usable as they are: own lets (newest first) and fns, imported names,
    /// the prelude.
    pub names: Vec<(String, GlobalId)>,
    /// Paths: `json::new`.
    pub paths: Vec<(String, GlobalId)>,
    /// Types made by `def`, by name and by path.
    pub types: Vec<(String, TypeId)>,
}

/// Resolve every name of a program: its modules in dependency order
/// (`modules::load`).
pub fn resolve(modules: &[Module]) -> Result<Resolved, Vec<Diagnostic>> {
    let (resolved, diags) = resolve_all(modules);
    if diags.is_empty() {
        Ok(resolved)
    } else {
        Err(diags)
    }
}

/// [`resolve`], but a program with errors still gives what was resolved (for
/// the language server).
pub fn resolve_all(modules: &[Module]) -> (Resolved, Vec<Diagnostic>) {
    let mut r = Resolver {
        prelude: Vec::new(),
        types: builtin_namespaces(),
        natives: Vec::new(),
        exports: Vec::new(),
        namespaces: Vec::new(),
        imported: Vec::new(),
        own_types: Vec::new(),
        imported_types: Vec::new(),
        items: Vec::new(),
        all_lets: Vec::new(),
        lets_done: 0,
        funcs: vec![FnScope::default()],
        fn_ctx: None,
        literals: HashMap::new(),
        pos: Pos::Used(Used::new("")),
        fields: HashMap::new(),
        open: HashSet::new(),
        loop_types: Vec::new(),
        methods_of: None,
        expr_types: HashMap::new(),
        local_types: HashMap::new(),
        expected: HashMap::new(),
        lambda_names: HashMap::new(),
        global_types: HashMap::new(),
        out: Resolved::default(),
        diags: Vec::new(),
    };
    r.declare_natives();
    for m in modules {
        r.module(m);
    }
    (r.out, r.diags)
}

/// One block scope.
#[derive(Debug, Default)]
struct Scope {
    /// Bindings in definition order.
    names: Vec<(String, BindingId)>,
    /// Local fns of this block not reached yet (for E0204).
    later_fns: Vec<(String, Span)>,
}

/// The scopes of one function being resolved (`<main>`, a fn, a lambda).
#[derive(Debug, Default)]
struct FnScope {
    /// Block scopes, innermost last.
    scopes: Vec<Scope>,
    /// What this function captures (index = upvalue index).
    captures: Vec<Capture>,
    /// For a local fn: its own name and binding (`Res::SelfRef`).
    self_name: Option<(String, BindingId)>,
    /// A step of a list comprehension (M8): a `?` directly inside would
    /// only leave this hidden lambda, so it is E0208.
    comprehension: bool,
    /// The fn itself, for its own calls (S31); `None` for a lambda.
    own: Option<OwnFn>,
    /// What it is called in messages: `lambda`.
    what: &'static str,
}

/// A fn whose body is being resolved (S31).
#[derive(Debug, Clone)]
struct OwnFn {
    /// How a name refers to it.
    key: SigKey,
    /// Whether it is `@tail`.
    tail: bool,
}

/// An own call being resolved.
#[derive(Debug, Clone, Copy)]
struct Own {
    call: OwnCall,
    /// The lambda or local fn it is in.
    inner: Option<&'static str>,
    /// E0801 was reported.
    reported: bool,
}

/// Where an expression stands in its function (S31). The tail positions are
/// those of `FuncState::expr_at`, which checks that both agree.
#[derive(Debug, Clone, Copy)]
enum Pos {
    /// Its value is the result of the function (M5).
    Tail,
    /// Something is done with its value.
    Used(Used),
}

/// Why an expression is not in tail position.
#[derive(Debug, Clone, Copy)]
struct Used {
    /// What happens to its value.
    why: &'static str,
    /// What does it.
    by: Option<(Span, &'static str)>,
    how: How,
}

/// What is done with a value, as far as a message depends on it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum How {
    /// An operand of this arithmetic.
    Operand(BinOp),
    /// `?`.
    Try,
    /// A default or start value: the accumulators may not exist yet.
    BeforeBody,
    Other,
}

impl Used {
    const fn new(why: &'static str) -> Used {
        Used {
            why,
            by: None,
            how: How::Other,
        }
    }

    /// Its result is needed for what is at `span`.
    fn by(span: Span, what: &'static str) -> Used {
        Used {
            by: Some((span, what)),
            ..Used::new("its result is still needed")
        }
    }
}

/// Key of a known signature: a global slot or a local binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SigKey {
    /// A global slot.
    Global(GlobalId),
    /// A local binding.
    Binding(BindingId),
}

fn sig_key(r: Res) -> SigKey {
    match r {
        Res::Global(g) => SigKey::Global(g),
        Res::Local(b) | Res::Upvalue { binding: b, .. } | Res::SelfRef(b) => SigKey::Binding(b),
    }
}

/// While resolving a fn or lambda body: what it may see.
#[derive(Debug, Clone)]
struct FnCtx {
    /// Number of top-level `let`s before the fn (`all_lets[..top_len]`).
    top_len: usize,
    /// Declared type variables.
    type_params: Vec<String>,
}

struct Resolver {
    /// Built-ins (global slots `0..N`).
    prelude: Vec<(String, GlobalId)>,
    /// The namespaces of the built-in types.
    types: Vec<Namespace>,
    /// The standard modules.
    natives: Vec<Exports>,
    /// The modules resolved so far, indexed like the `modules` argument.
    exports: Vec<Exports>,

    // The fields up to `fn_ctx` belong to the module being resolved.
    /// What may stand before `::` (S26, S27), apart from all values.
    namespaces: Vec<Namespace>,
    /// Names imported for use without `::`.
    imported: Vec<Imported>,
    /// The types this file defines.
    own_types: Vec<(String, TypeId)>,
    /// Types imported for use without `::`.
    imported_types: Vec<ImportedType>,
    /// Top-level fns and constructors (hoisted: visible everywhere).
    items: Vec<(String, GlobalId)>,
    /// Every top-level `let` (not `_`) in source order.
    all_lets: Vec<(String, Span, GlobalId)>,
    /// How many of `all_lets` the top-level walk has passed.
    lets_done: usize,
    /// The functions being resolved, outermost (`<main>`) first: each
    /// nested fn or lambda pushes one.
    funcs: Vec<FnScope>,
    /// Set while resolving a fn or lambda body.
    fn_ctx: Option<FnCtx>,
    /// Constants bound by a `_` partial (`$a0`), for E0401.
    literals: HashMap<BindingId, (Value, Expr)>,
    /// Where the expression being resolved stands (S31).
    pos: Pos,
    /// The fields of each record, with their types.
    fields: HashMap<TypeId, Vec<(String, Type)>>,
    /// The `@state` type whose methods are being resolved (S38).
    methods_of: Option<TypeId>,
    /// The parameters of loop lambdas: open states (S38, 10.4).
    open: HashSet<BindingId>,
    /// The types of the states of every `with` around, innermost last.
    loop_types: Vec<Vec<Type>>,
    /// What expressions and bindings are known to be (C2). Never `any` or a
    /// type variable: those are not listed.
    expr_types: HashMap<NodeId, Type>,
    local_types: HashMap<BindingId, Type>,
    global_types: HashMap<GlobalId, Type>,
    /// The types that lambdas and calls should have, where they are written
    /// (S32); set before the expression is resolved.
    expected: HashMap<NodeId, Type>,
    /// The name of the `let` that a lambda is written in, for its R0204
    /// subject (plan D23).
    lambda_names: HashMap<NodeId, String>,
    out: Resolved,
    diags: Vec<Diagnostic>,
}

impl Resolver {
    /// Number the global slots of the built-ins and record their signatures.
    fn declare_natives(&mut self) {
        self.natives = native_modules()
            .into_iter()
            .map(|n| Exports {
                name: n.to_string(),
                ..Exports::default()
            })
            .collect();
        for (i, n) in NATIVES.iter().enumerate() {
            let g = self.new_global(n.name, Span::default(), GlobalSlot::Native(i as u16));
            match n.path() {
                // A method of a built-in type (`method_of`).
                _ if n.method().is_some() => {}
                (None, name) => self.prelude.push((name.to_string(), g)),
                (Some(namespace), name) => {
                    let members = match self.types.iter_mut().find(|t| t.name == namespace) {
                        Some(t) => Some(&mut t.members),
                        // `None`: internal (`state::new`), called only by
                        // the code the compiler makes.
                        None => self
                            .natives
                            .iter_mut()
                            .find(|m| m.name == namespace)
                            .map(|m| &mut m.public),
                    };
                    if let Some(members) = members {
                        members.push((name.to_string(), g));
                    }
                }
            }
            self.add_sig(SigKey::Global(g), Sig::of_native(i));
        }
    }

    /// Resolve one module. Its imports are in `exports` already; afterwards,
    /// so is the module itself.
    fn module(&mut self, m: &Module) {
        self.namespaces = self.types.clone();
        self.imported.clear();
        self.own_types.clear();
        self.imported_types.clear();
        self.items.clear();
        self.all_lets.clear();
        self.lets_done = 0;
        if let Some(natives) = self
            .natives
            .iter()
            .find(|n| m.std && Some(&n.name) == m.name.as_ref())
        {
            self.items = natives.public.clone();
        }
        self.declare_globals(m);
        for (import, target) in m.program.imports.iter().zip(&m.targets) {
            self.import(import, *target);
        }
        self.define_types(m);
        self.declare_families(m);
        for item in &m.program.items {
            if let (Item::Expr(e), Some(name)) = (item, &m.name) {
                self.diags.push(
                    Diagnostic::new(
                        "E0506",
                        format!("module `{name}` may only hold definitions"),
                        e.span,
                    )
                    .label("this is run for its effect")
                    .help("a file that is imported holds only `import`, `fn`, `def` and `let`; move this line into a fn"),
                );
            }
            self.item(item, true);
        }
        let exports = self.exports_of(m);
        // The main file comes last, so its functions are what remains.
        self.out.exports = self.public_fns(m, &exports);
        self.exports.push(exports);
        let scope = self.scope_of_module();
        self.out.scopes.push(scope);
    }

    /// Pre-pass: number the global slots of a module's fns, constructors and
    /// lets, and its types, and record the signatures of the fns.
    fn declare_globals(&mut self, m: &Module) {
        for item in &m.program.items {
            match item {
                Item::Let(b) if b.name != "_" => {
                    let shown = m.qualified(&b.name);
                    let g = self.new_global(&shown, b.name_span, GlobalSlot::Let);
                    self.out.globals[g.0 as usize].ann = b.ann.as_ref().map(|t| t.span);
                    self.all_lets.push((b.name.clone(), b.name_span, g));
                }
                Item::Fn(d) if d.overload.is_none() => {
                    self.declare_fn(d.id, &m.qualified(&d.name), Sig::of_fn(d));
                    if let (true, Some(g)) = (d.native, self.out.globals.last_mut()) {
                        g.slot = GlobalSlot::Host;
                    }
                }
                Item::Def(d) => self.declare_type(m, d),
                _ => {}
            }
        }
    }

    /// Number a type, and the slot of its constructor. What it stands for is
    /// filled in by `define_types`, when the names of all types are known.
    fn declare_type(&mut self, m: &Module, d: &TypeDef) {
        let name = d.name.as_str();
        let taken = |message: String| Diagnostic::new("E0207", message, d.name_span);
        if is_builtin_type(name) {
            self.diags.push(
                taken(format!("a type cannot be called `{name}`"))
                    .label("this is the name of a built-in type"),
            );
            return;
        }
        if let Some((_, first)) = self.own_types.iter().find(|(n, _)| n == name) {
            let first = self.out.type_defs[first.0 as usize].span;
            self.diags.push(
                taken(format!("type `{name}` is defined twice"))
                    .label("second definition")
                    .with(first, "first defined here"),
            );
            return;
        }
        let id = TypeId(self.out.types.len() as u32);
        // The short form of S26: `json` for `json::json`.
        let path = match &m.name {
            Some(module) if module == name => name.to_string(),
            _ => m.qualified(name),
        };
        let body = match &d.body {
            DefBody::Alias(_) => TypeBody::Alias(Type::Any),
            DefBody::Record(fields) => TypeBody::Record(Rc::new(RecordType {
                id,
                name: name.into(),
                fields: fields.iter().map(|p| p.name.as_str().into()).collect(),
                wraps: false,
                methods: self.declare_methods(d, &path),
                state: None,
            })),
            DefBody::Class(_) => TypeBody::Class {
                ty: Rc::new(RecordType {
                    id,
                    name: name.into(),
                    fields: Vec::new(),
                    wraps: true,
                    methods: self.declare_methods(d, &path),
                    state: None,
                }),
                base: Type::Any,
            },
        };
        self.out.types.push(TypeDesc {
            name: path.as_str().into(),
            params: d
                .type_params
                .iter()
                .map(|(n, _)| n.as_str().into())
                .collect(),
            body,
        });
        self.out.type_defs.push(TypeInfo {
            span: d.name_span,
            def: d.span,
        });
        self.own_types.push((name.to_string(), id));
        if let Some(params) = d.body.params() {
            let sig = Sig::of_constructor(d, params, id);
            let state = d.state.is_some();
            self.declare_fn(
                d.id,
                &path,
                Sig {
                    state,
                    ..sig.clone()
                },
            );
            if let Some(st) = d.state {
                // Inside the methods of the type, its values are plain: the
                // `commit` hook and transitions build them (S38).
                let plain = self.new_global(&path, d.name_span, GlobalSlot::Fn);
                self.add_sig(SigKey::Global(plain), sig);
                self.out.plain_constructors.insert(d.id, plain);
                self.declare_states(d, id, st, &path);
            }
        }
    }

    /// The record type `state<T>` of a `@state` type `T` (S38, 10.2), and
    /// what `T` keeps: `state.rs` makes the states.
    fn declare_states(&mut self, d: &TypeDef, of: TypeId, st: StateDecl, path: &str) {
        let Some(Some(Res::Global(ctor))) = self.out.lets.get(&d.id).copied() else {
            return; // defined twice: an error already
        };
        let states = TypeId(self.out.types.len() as u32);
        let name: Rc<str> = format!("state<{path}>").into();
        let ty = RecordType {
            id: states,
            name: Rc::clone(&name),
            fields: STATE_FIELDS.iter().map(|&f| f.into()).collect(),
            wraps: false,
            methods: Vec::new(),
            state: Some(StateType::States { of }),
        };
        self.out.types.push(TypeDesc {
            name,
            params: Vec::new(),
            body: TypeBody::Record(Rc::new(ty)),
        });
        self.out.type_defs.push(TypeInfo {
            span: d.name_span,
            def: d.span,
        });
        let ctor = self
            .out
            .plain_constructors
            .get(&d.id)
            .copied()
            .unwrap_or(ctor);
        let value = StateType::Value {
            keep: st.keep,
            ctor: ctor.0,
            states,
        };
        match &mut self.out.types[of.0 as usize].body {
            TypeBody::Record(r) | TypeBody::Class { ty: r, .. } => {
                if let Some(r) = Rc::get_mut(r) {
                    r.state = Some(value);
                }
            }
            TypeBody::Alias(_) => {}
        }
    }

    /// `state<T>` of a `@state` type `T`.
    fn states_of(&self, of: TypeId) -> Option<TypeId> {
        match self.out.types.get(of.0 as usize)?.body.own()?.state? {
            StateType::Value { states, .. } => Some(states),
            StateType::States { .. } => None,
        }
    }

    /// For a type `state<T>`: `T` and how much it keeps.
    fn state_value(&self, t: &Type) -> Option<(TypeId, u16)> {
        let Type::Named(id, _) = head(t, &self.out.types) else {
            return None;
        };
        let StateType::States { of } = self.out.types[id.0 as usize].body.own()?.state? else {
            return None;
        };
        match self.out.types[of.0 as usize].body.own()?.state? {
            StateType::Value { keep, .. } => Some((of, keep)),
            StateType::States { .. } => None,
        }
    }

    /// `state<X>` for the `X` written: the type of the states of `X`, if `X`
    /// is a `@state` type.
    fn states_named(&self, x: &TypeExpr) -> Option<TypeId> {
        let id = match &x.kind {
            TypeKind::Name(n) if !self.is_type_var(n) => self.lookup_type(n)?,
            TypeKind::Path(p) => self.lookup_path_type(p)?,
            _ => return None,
        };
        self.states_of(id)
    }

    /// Number the slots of the methods of a type. `path`: the type in
    /// messages.
    fn declare_methods(&mut self, d: &TypeDef, path: &str) -> Vec<(Rc<str>, u32)> {
        let mut out: Vec<(Rc<str>, u32)> = Vec::new();
        for m in &d.methods {
            let key = m.method_key();
            if let Some((_, slot)) = out.iter().find(|(n, _)| **n == *key) {
                let first = self.out.globals[*slot as usize].span;
                self.diags.push(
                    Diagnostic::new(
                        "E0207",
                        format!("method `{key}` is defined twice in {}", d.name),
                        m.name_span,
                    )
                    .label("second definition")
                    .with(first, "first defined here"),
                );
                continue;
            }
            let shown = format!("{path}->{key}");
            let g = self.new_global(&shown, m.name_span, GlobalSlot::Fn);
            self.out.lets.insert(m.id, Some(Res::Global(g)));
            self.add_sig(SigKey::Global(g), Sig::of_method(m, path));
            out.push((key.into(), g.0));
        }
        out
    }

    /// Find what the aliases of a module stand for (E0701), and which types
    /// its fns and constructors name: calls are checked before the walk
    /// reaches their definitions.
    fn define_types(&mut self, m: &Module) {
        for item in &m.program.items {
            match item {
                Item::Fn(d) => {
                    let anns = d.params.iter().filter_map(|p| p.ann.as_ref());
                    for t in anns.chain(&d.ret) {
                        self.bind_type(t, &d.type_params);
                    }
                }
                Item::Def(d) => {
                    if let DefBody::Alias(t) = &d.body {
                        let saved = self.fn_ctx.replace(FnCtx {
                            top_len: 0,
                            type_params: d.type_params.iter().map(|(n, _)| n.clone()).collect(),
                        });
                        self.bind_type(t, &d.type_params);
                        self.check_type(t);
                        self.fn_ctx = saved;
                    }
                    let params = d.body.params().unwrap_or_default();
                    for t in params.iter().filter_map(|p| p.ann.as_ref()) {
                        self.bind_type(t, &d.type_params);
                    }
                    for m in &d.methods {
                        let anns = m.params.iter().filter_map(|p| p.ann.as_ref());
                        for t in anns.chain(&m.ret) {
                            self.bind_type(t, &m.type_params);
                        }
                    }
                }
                Item::Let(b) => {
                    if let Some(t) = &b.ann {
                        self.bind_type(t, &[]);
                    }
                }
                Item::Expr(_) => {}
            }
        }
        let mut aliases = Vec::new();
        for item in &m.program.items {
            let Item::Def(d) = item else { continue };
            let own = self.own_types.iter().find(|(n, _)| *n == d.name);
            let Some((_, id)) = own else { continue };
            if self.out.type_defs[id.0 as usize].span != d.name_span {
                continue; // defined twice
            }
            let id = *id;
            let types = self.out.types();
            match &d.body {
                DefBody::Alias(t) => {
                    let alias = TypeBody::Alias(types.lower(t));
                    self.out.types[id.0 as usize].body = alias;
                    aliases.push((d, id));
                }
                DefBody::Class(p) => {
                    let wrapped = p.ann.as_ref().map_or(Type::Any, |t| types.lower(t));
                    if let TypeBody::Class { base, .. } = &mut self.out.types[id.0 as usize].body {
                        *base = wrapped;
                    }
                    aliases.push((d, id));
                }
                DefBody::Record(fields) => {
                    let field = |p: &Param| {
                        let ty = p.ann.as_ref().map_or(Type::Any, |t| types.lower(t));
                        (p.name.clone(), ty)
                    };
                    let fields = fields.iter().map(field).collect();
                    self.fields.insert(id, fields);
                }
            }
            if let Some(states) = self.states_of(id) {
                let t = self.out.types().named(id);
                let [current, previous, stack] = STATE_FIELDS.map(String::from);
                let fields = vec![
                    (current, t.clone()),
                    (previous, Type::Union(vec![t.clone(), Type::None])),
                    (stack, Type::List(Box::new(t))),
                ];
                self.fields.insert(states, fields);
            }
        }
        // A fn may use a `let` below it: its annotation is all that is known.
        for item in &m.program.items {
            let Item::Let(b) = item else { continue };
            let slot = self.all_lets.iter().find(|(_, s, _)| *s == b.name_span);
            if let (Some((_, _, g)), Some(t)) = (slot, &b.ann) {
                let ty = self.out.types().lower(t);
                if !ty.accepts_all() {
                    self.global_types.insert(*g, ty);
                }
            }
        }
        for (d, id) in aliases {
            let Some(path) = unguarded_cycle(id, &self.out.types) else {
                continue;
            };
            // Breaks the cycle, so that it is reported once and nothing
            // follows it.
            match &mut self.out.types[id.0 as usize].body {
                TypeBody::Alias(t) | TypeBody::Class { base: t, .. } => *t = Type::Any,
                TypeBody::Record(_) => {}
            }
            let through: Vec<String> = path[..path.len() - 1]
                .iter()
                .map(|t| format!("`{}`", self.out.types[t.0 as usize].name))
                .collect();
            let label = match through.is_empty() {
                true => "this type is itself".to_string(),
                false => format!("this type is itself, through {}", through.join(" and ")),
            };
            self.diags.push(
                Diagnostic::new(
                    "E0701",
                    format!("type `{}` contains itself without end", d.name),
                    d.name_span,
                )
                .label(label)
                .help(format!(
                    "a type may contain itself inside a list, dict, tuple or record, e.g. `list<{}>`",
                    d.name
                )),
            );
        }
    }

    /// Record which types an annotation names. Says nothing about unknown
    /// names: `check_type` does when the walk gets there.
    fn bind_type(&mut self, t: &TypeExpr, type_params: &[(String, Span)]) {
        match &t.kind {
            TypeKind::Unit => {}
            TypeKind::Name(n) => {
                if type_params.iter().all(|(v, _)| v != n) {
                    if let Some(id) = self.lookup_type(n) {
                        self.out.type_names.insert(t.span, id);
                    }
                }
            }
            TypeKind::Path(p) => {
                if let Some(id) = self.lookup_path_type(p) {
                    self.out.type_names.insert(t.span, id);
                }
            }
            TypeKind::Generic(n, ts) if n == "state" && self.lookup_type(n).is_none() => {
                if let [x] = &ts[..] {
                    if let Some(id) = self.states_named(x) {
                        self.out.type_names.insert(t.span, id);
                    }
                }
                ts.iter().for_each(|t| self.bind_type(t, type_params));
            }
            TypeKind::Generic(n, ts) => {
                let builtin = GENERIC_TYPES.iter().any(|(g, _)| g == n);
                if let Some(id) = self.lookup_type(n).filter(|_| !builtin) {
                    self.out.type_names.insert(t.span, id);
                }
                ts.iter().for_each(|t| self.bind_type(t, type_params));
            }
            TypeKind::PathGeneric(p, ts) => {
                if let Some(id) = self.lookup_path_type(p) {
                    self.out.type_names.insert(t.span, id);
                }
                ts.iter().for_each(|t| self.bind_type(t, type_params));
            }
            TypeKind::Tuple(ts) => {
                ts.iter().for_each(|t| self.bind_type(t, type_params));
            }
            TypeKind::Union(a, b) | TypeKind::Result(a, b) => {
                self.bind_type(a, type_params);
                self.bind_type(b, type_params);
            }
            TypeKind::Fn(params, ret) => {
                params.iter().for_each(|t| self.bind_type(t, type_params));
                self.bind_type(ret, type_params);
            }
        }
    }

    /// The type of a module that `p` names, if it exports one.
    fn lookup_path_type(&self, p: &Path) -> Option<TypeId> {
        let ns = self.namespaces.iter().find(|ns| ns.name == p.namespace)?;
        let found = ns.types.iter().find(|(n, _)| *n == p.name);
        found.map(|(_, id)| *id)
    }

    /// The number of type variables of type `id` (S36).
    fn type_arity(&self, id: TypeId) -> usize {
        self.out.types[id.0 as usize].params.len()
    }

    /// E0403 unless type `id`, written `shown` at `span`, gets as many type
    /// arguments as it has type variables (S36).
    fn type_args(&mut self, id: TypeId, shown: &str, got: usize, span: Span) {
        let want = self.type_arity(id);
        if want == got {
            return;
        }
        let d = match (want, got) {
            (0, _) => Diagnostic::new("E0403", format!("`{shown}` takes no type arguments"), span)
                .label("remove the `<…>`"),
            (_, 0) => {
                let vars = vec!["int"; want].join(", ");
                Diagnostic::new(
                    "E0403",
                    format!("`{shown}` needs type arguments, e.g. {shown}<{vars}>"),
                    span,
                )
                .label("missing `<…>`")
            }
            _ => Diagnostic::new(
                "E0403",
                format!(
                    "`{shown}` takes {want} type argument{}, found {got}",
                    if want == 1 { "" } else { "s" },
                ),
                span,
            )
            .label("wrong number of type arguments"),
        };
        self.diags.push(d);
    }

    /// The type made by `def` that `name` means in this file.
    fn lookup_type(&self, name: &str) -> Option<TypeId> {
        let own = self.own_types.iter().find(|(n, _)| n == name);
        own.map(|(_, id)| *id).or_else(|| {
            let imported = self.imported_types.iter().find(|i| i.name == name);
            imported.map(|i| i.id)
        })
    }

    /// Add the `overload fn`s of a module to their families, and check each
    /// family.
    fn declare_families(&mut self, m: &Module) {
        let fns = || {
            m.program.items.iter().filter_map(|i| match i {
                Item::Fn(d) => Some(d),
                _ => None,
            })
        };
        let mut families: Vec<(GlobalId, Vec<&FnDef>)> = Vec::new();
        for d in fns().filter(|d| d.overload.is_some()) {
            let first = fns().find(|f| f.name == d.name && f.overload.is_none());
            let Some(first) = first.filter(|f| f.span.start < d.span.start) else {
                self.no_first_member(m, d, first);
                continue;
            };
            let Some(Some(Res::Global(g))) = self.out.lets.get(&first.id).copied() else {
                continue;
            };
            self.out.lets.insert(d.id, Some(Res::Global(g)));
            // The editor can jump from a member to the first one.
            self.out.uses.push(Use {
                span: d.name_span,
                name: d.name.clone(),
                res: Res::Global(g),
            });
            match families.iter_mut().find(|(f, _)| *f == g) {
                Some((_, members)) => members.push(d),
                None => families.push((g, vec![first, d])),
            }
        }
        for (g, members) in families {
            self.family(g, &members);
        }
    }

    /// E0603: an `overload fn` that no `fn` above it starts a family for.
    fn no_first_member(&mut self, m: &Module, d: &FnDef, later: Option<&FnDef>) {
        let name = &d.name;
        let mut e = Diagnostic::new(
            "E0603",
            format!("`overload fn {name}` has no first member"),
            d.name_span,
        );
        let imports = |i: &Import| match &i.what {
            ImportWhat::Names(names) => names.iter().any(|n| n.local().0 == name),
            ImportWhat::Module { .. } => false,
        };
        let local_let = self.all_lets.iter().find(|(n, _, _)| n == name);
        e = if let Some(f) = later {
            e.label("comes before the family")
                .with(f.name_span, "first member")
                .help("move the plain `fn` above its overloads")
        } else if let Some((_, span, _)) = local_let {
            e.label("no `fn` of this name")
                .with(*span, "this is a `let`")
        } else if m.program.imports.iter().any(imports) {
            e.label("this name is imported").help(
                "a family belongs to one file; define the overload in the module, or use another name",
            )
        } else if self.prelude.iter().any(|(n, _)| n == name) {
            e.label("this is a built-in function")
                .help("built-in functions cannot be overloaded; use another name")
        } else {
            e.label("no top-level `fn` of this name")
                .help("the first member of a family is written without `overload`")
        };
        self.diags.push(e);
    }

    /// Check the members of one family (E0601, E0602), and record how to
    /// dispatch and its signature.
    fn family(&mut self, g: GlobalId, members: &[&FnDef]) {
        let first = members[0];
        let decorated = members.iter().flat_map(|d| {
            [("tail", d.tail), ("acc", d.acc_span)].map(|(name, span)| (d, name, span))
        });
        for (d, name, span) in decorated {
            let Some(span) = span else { continue };
            self.diags.push(
                Diagnostic::new(
                    "E0803",
                    format!("`@{name}` on a member of the overload family `{}`", d.name),
                    span,
                )
                .label("not allowed here")
                .with(d.name_span, "this fn is overloaded")
                .help("put the loop in a helper fn"),
            );
        }
        let shape = |d: &FnDef| -> Vec<(String, bool)> {
            let param = |p: &Param| (p.name.clone(), p.default.is_some());
            d.params.iter().map(param).collect()
        };
        let mut ok = true;
        for d in &members[1..] {
            if shape(d) != shape(first) {
                ok = false;
                self.different_params(first, d);
            }
        }
        if !ok {
            return;
        }
        let kinds: Vec<Vec<Kinds>> = members
            .iter()
            .map(|d| {
                let required = d.params.iter().filter(|p| p.default.is_none());
                required
                    .map(|p| {
                        let types = self.out.types();
                        let ty = p.ann.as_ref().map_or(Type::Any, |t| types.lower(t));
                        Kinds::of(&ty, types.table)
                    })
                    .collect()
            })
            .collect();
        // A misspelled type (E0402, reported later) says nothing about overlaps.
        let unknown = |d: &FnDef| {
            let anns = d.params.iter().filter_map(|p| p.ann.as_ref());
            anns.into_iter()
                .any(|t| self.has_unknown_type(t, &d.type_params))
        };
        let mut pairs = Vec::new();
        for (j, d) in members.iter().enumerate() {
            for (i, other) in members[..j].iter().enumerate() {
                if unknown(d) || unknown(other) {
                    continue;
                }
                let relation = relation(&kinds[i], &kinds[j], &self.out.types);
                pairs.push((*other, *d, relation));
            }
        }
        for (a, b, relation) in pairs {
            self.check_pair(a, b, &relation);
        }
        self.out.families.insert(
            first.id,
            Family {
                members: members.iter().map(|d| d.id).collect(),
                order: dispatch_order(&kinds),
            },
        );
        let mut sig = Sig::of_fn(first);
        for d in members {
            self.out.sigs.push(Sig::of_fn(d));
            sig.overloads.push(self.out.sigs.len() - 1);
        }
        // E0401 needs a literal that fits no member.
        for d in &members[1..] {
            for (p, other) in sig.params.iter_mut().zip(&d.params) {
                p.ann = match (p.ann.take(), &other.ann) {
                    (Some(a), Some(b)) => Some(TypeExpr {
                        span: a.span,
                        kind: TypeKind::Union(Box::new(a), Box::new(b.clone())),
                    }),
                    _ => None,
                };
            }
        }
        self.add_sig(SigKey::Global(g), sig);
    }

    /// E0601 for member `d`.
    fn different_params(&mut self, first: &FnDef, d: &FnDef) {
        let list = |d: &FnDef| {
            let param = |p: &Param| match p.default {
                Some(_) => format!("{}=…", p.name),
                None => p.name.clone(),
            };
            d.params.iter().map(param).collect::<Vec<_>>().join(", ")
        };
        self.diags.push(
            Diagnostic::new(
                "E0601",
                format!("members of `{}` must have the same parameters", d.name),
                d.name_span,
            )
            .label(format!("these are ({})", list(d)))
            .with(
                first.name_span,
                format!("the first member has ({})", list(first)),
            )
            .help("only the types and the values of defaults may differ; give the function another name"),
        );
    }

    /// E0602 unless dispatch can always choose between two members.
    fn check_pair(&mut self, a: &FnDef, b: &FnDef, relation: &Relation) {
        let d = match relation {
            Relation::Disjoint | Relation::Ordered => return,
            Relation::Same => Diagnostic::new(
                "E0602",
                format!("two members of `{}` accept the same arguments", b.name),
                b.name_span,
            )
            .label("second member")
            .with(a.name_span, "first member")
            .help("members are chosen by the outer types of the parameters without a default: `list<int>` and `list<str>` are both lists, all tuples are alike, all functions too, and `any` is like a type variable"),
            Relation::Crossing(kinds) => Diagnostic::new(
                "E0602",
                format!(
                    "two members of `{}` both accept ({}), and neither is more specific",
                    b.name,
                    kinds.join(", ")
                ),
                b.name_span,
            )
            .label("second member")
            .with(a.name_span, "first member")
            .help("change the types so that the two never overlap, or one accepts only part of what the other does"),
        };
        self.diags.push(d);
    }

    /// What the module just resolved sees.
    fn scope_of_module(&self) -> ModuleScope {
        let lets = self.all_lets.iter().rev().map(|(n, _, g)| (n, *g));
        let others = self.items.iter().map(|(n, g)| (n, *g));
        let imported = self.imported.iter().map(|i| (&i.name, i.global));
        let prelude = self.prelude.iter().map(|(n, g)| (n, *g));
        let names = lets.chain(others).chain(imported).chain(prelude);
        let paths = self.namespaces.iter().flat_map(|ns| {
            let path = |(n, g): &(String, GlobalId)| (format!("{}::{n}", ns.name), *g);
            ns.members.iter().map(path)
        });
        let imported = self.imported_types.iter().map(|i| (i.name.clone(), i.id));
        let types = self.own_types.iter().cloned().chain(imported);
        let type_paths = self.namespaces.iter().flat_map(|ns| {
            let path = |(n, id): &(String, TypeId)| (format!("{}::{n}", ns.name), *id);
            ns.types.iter().map(path)
        });
        ModuleScope {
            names: names.map(|(n, g)| (n.clone(), g)).collect(),
            paths: paths.collect(),
            types: types.chain(type_paths).collect(),
        }
    }

    /// The `pub` and other top-level names of the module just resolved. Of
    /// several `pub` definitions of one name the last counts, as it would
    /// below them in the module itself; a `let` comes before a `fn`.
    fn exports_of(&self, m: &Module) -> Exports {
        let public = |name: &str, want: Span| {
            m.program.items.iter().any(|i| match i {
                Item::Let(b) => b.public && b.name == name && b.name_span == want,
                Item::Fn(d) => d.public && d.name == name && d.name_span == want,
                Item::Def(d) => d.public && d.name == name && d.name_span == want,
                Item::Expr(_) => false,
            })
        };
        let mut out = Exports {
            name: m.name.clone().unwrap_or_default(),
            ..Exports::default()
        };
        let lets = self.all_lets.iter().rev().map(|(n, s, g)| (n, *s, *g));
        let fns = self
            .items
            .iter()
            .map(|(n, g)| (n, self.out.globals[g.0 as usize].span, *g));
        for (name, span, g) in lets.chain(fns) {
            let native = matches!(self.out.globals[g.0 as usize].slot, GlobalSlot::Native(_));
            if !native && !public(name, span) {
                out.private.push((name.clone(), span));
            } else if !out.public.iter().any(|(n, _)| n == name) {
                out.public.push((name.clone(), g));
            }
        }
        for (name, id) in &self.own_types {
            let span = self.out.type_defs[id.0 as usize].span;
            if public(name, span) {
                out.types.push((name.clone(), *id));
            } else if !out.private.iter().any(|(_, s)| *s == span) {
                out.private.push((name.clone(), span));
            }
        }
        out
    }

    /// The `pub fn`s among `exports`, in the order of the source: no `let`,
    /// even if it holds a function, no constructor and no method (12.1).
    fn public_fns(&self, m: &Module, exports: &Exports) -> Vec<Export> {
        let mut out: Vec<Export> = Vec::new();
        for item in &m.program.items {
            let Item::Fn(d) = item else { continue };
            // Of several definitions of one name, `exports` has the one that
            // counts; all overloads have one slot.
            let Some(Some(Res::Global(g))) = self.out.lets.get(&d.id) else {
                continue;
            };
            let counts = exports.public.iter().any(|(n, e)| *n == d.name && e == g);
            if d.public && counts && !out.iter().any(|e| e.slot == g.0) {
                out.push(Export {
                    name: d.name.as_str().into(),
                    slot: g.0,
                });
            }
        }
        out
    }

    /// Make visible what one import line names (S26).
    fn import(&mut self, import: &Import, target: Target) {
        let exports = match target {
            Target::File(i) => self.exports[i].clone(),
            Target::Native(n) => self
                .natives
                .iter()
                .find(|m| m.name == n)
                .expect("`native_modules` lists it")
                .clone(),
        };
        match &import.what {
            ImportWhat::Module { alias } => {
                let (name, span) = match alias {
                    Some((a, s)) => (a.as_str(), *s),
                    None => (exports.name.as_str(), import.path.span),
                };
                self.import_module(import, name, span, &exports);
            }
            ImportWhat::Names(names) => {
                for n in names {
                    self.import_name(import, n, &exports);
                }
            }
        }
    }

    /// `import path (as name)?`: the namespace `name`, and the short form if
    /// the module exports its own name.
    fn import_module(&mut self, import: &Import, name: &str, span: Span, exports: &Exports) {
        let rename = format!(
            "give this one another name: `import {} as …`",
            import.path.text
        );
        if is_builtin_type(name) {
            self.diags.push(
                Diagnostic::new("E0504", format!("a module cannot be called `{name}`"), span)
                    .label("this is the name of a built-in type")
                    .help(rename),
            );
            return;
        }
        let other = self
            .namespaces
            .iter()
            .find(|ns| ns.name == name)
            .and_then(|ns| ns.import);
        if let Some(first) = other {
            self.diags.push(
                Diagnostic::new("E0504", format!("two modules are called `{name}`"), span)
                    .label("second import")
                    .with(first, "first imported here")
                    .help(rename),
            );
            return;
        }
        self.namespaces.push(Namespace {
            name: name.to_string(),
            members: exports.public.clone(),
            types: exports.types.clone(),
            private: exports.private.clone(),
            import: Some(span),
        });
        if let Some((_, g)) = exports.public.iter().find(|(n, _)| *n == exports.name) {
            let short = Imported {
                name: name.to_string(),
                global: *g,
                span,
                short: true,
            };
            if !self.add_imported(short, &rename) {
                return;
            }
        }
        if let Some((_, id)) = exports.types.iter().find(|(n, _)| *n == exports.name) {
            let short = ImportedType {
                name: name.to_string(),
                id: *id,
                span,
                short: true,
            };
            self.add_imported_type(short, &rename);
        }
    }

    /// One name of `from path import …`.
    fn import_name(&mut self, import: &Import, n: &ImportName, exports: &Exports) {
        let value = exports.public.iter().find(|(m, _)| *m == n.name);
        let ty = exports.types.iter().find(|(m, _)| *m == n.name);
        if value.is_none() && ty.is_none() {
            let d = not_exported(&import.path.text, "", &n.name, n.span, exports);
            self.diags.push(d);
            return;
        }
        let (name, span) = n.local();
        let rename = format!(
            "import it under another name: `from {} import {} as …`",
            import.path.text, n.name
        );
        // The editor can jump from the import to the definition.
        if let Some((_, g)) = value {
            self.out.uses.push(Use {
                span: n.span,
                name: n.name.clone(),
                res: Res::Global(*g),
            });
            let imported = Imported {
                name: name.to_string(),
                global: *g,
                span,
                short: false,
            };
            if !self.add_imported(imported, &rename) {
                return;
            }
        }
        if let Some((_, id)) = ty {
            self.out.type_names.insert(n.span, *id);
            let imported = ImportedType {
                name: name.to_string(),
                id: *id,
                span,
                short: false,
            };
            self.add_imported_type(imported, &rename);
        }
    }

    /// Add an imported type unless it collides (E0504) with a type of this
    /// file, a built-in type or another import.
    fn add_imported_type(&mut self, new: ImportedType, rename: &str) {
        let name = new.name.as_str();
        let mut d = Diagnostic::new(
            "E0504",
            format!("the imported type `{name}` is already taken"),
            new.span,
        );
        if let Some(first) = self.imported_types.iter().find(|i| i.name == name) {
            if first.id == new.id && first.short != new.short {
                return;
            }
            d = d
                .label("second import")
                .with(first.span, "first imported here");
        } else if let Some((_, id)) = self.own_types.iter().find(|(n, _)| n == name) {
            let def = self.out.type_defs[id.0 as usize].span;
            d = d.label("imported here").with(def, "a type of this file");
        } else if is_builtin_type(name) {
            d = d.label("this is the name of a built-in type");
        } else {
            self.imported_types.push(new);
            return;
        }
        if new.short {
            d = d.help(format!(
                "the module exports a type of its own name, so importing it also defines the type `{name}`"
            ));
        }
        self.diags.push(d.help(rename));
    }

    /// Add an imported name unless it collides (E0504) with the prelude, a
    /// fn of this file or another import. Returns whether it is usable.
    fn add_imported(&mut self, new: Imported, rename: &str) -> bool {
        let name = new.name.as_str();
        let mut d = Diagnostic::new(
            "E0504",
            format!("the imported name `{name}` is already taken"),
            new.span,
        );
        if let Some(first) = self.imported.iter().find(|i| i.name == name) {
            // `import json` and `from json import json` mean the same thing.
            if first.global == new.global && first.short != new.short {
                return true;
            }
            d = d
                .label("second import")
                .with(first.span, "first imported here");
        } else if let Some((_, g)) = self.items.iter().find(|(n, _)| n == name) {
            let def = self.out.globals[g.0 as usize].span;
            let what = match self.record_of(*g) {
                Some(_) => "a type of this file",
                None => "a fn of this file",
            };
            d = d.label("imported here").with(def, what);
        } else if self.prelude.iter().any(|(n, _)| n == name) {
            d = d.label("this is the name of a built-in function");
        } else {
            self.imported.push(new);
            return true;
        }
        if new.short {
            d = d.help(format!(
                "the module exports its own name, so importing it also defines `{name}`"
            ));
        }
        self.diags.push(d.help(rename));
        false
    }

    /// The type whose constructor is in slot `g`.
    fn record_of(&self, g: GlobalId) -> Option<TypeId> {
        self.out.sig(Res::Global(g)).and_then(|s| s.makes)
    }

    /// A fn or constructor, defined by node `id`. `shown`: the name in
    /// traces, `json::new`.
    fn declare_fn(&mut self, id: NodeId, shown: &str, sig: Sig) {
        let name_span = sig.def.unwrap_or_default();
        let first = self.items.iter().find(|(n, _)| *n == sig.name);
        if let Some((_, first)) = first {
            let first_span = self.out.globals[first.0 as usize].span;
            let mut d = Diagnostic::new("E0207", "", name_span)
                .label("second definition")
                .with(first_span, "first defined here");
            if sig.makes.is_some() || self.record_of(*first).is_some() {
                d.message = format!("`{}` is both a fn and a type", sig.name);
                self.diags.push(d.help(
                    "this type also defines a function, its constructor; rename one of them",
                ));
                return;
            }
            d.message = format!("fn `{}` is defined twice", sig.name);
            self.diags.push(
                d.help("top-level fns are visible in the whole file, so each name can be defined only once; rename one of them, or add it to a family with `overload fn`"),
            );
            return;
        }
        let g = self.new_global(shown, name_span, GlobalSlot::Fn);
        self.out.lets.insert(id, Some(Res::Global(g)));
        self.items.push((sig.name.clone(), g));
        self.add_sig(SigKey::Global(g), sig);
    }

    fn new_global(&mut self, name: &str, span: Span, slot: GlobalSlot) -> GlobalId {
        self.out.globals.push(GlobalInfo {
            name: name.to_string(),
            span,
            ann: None,
            slot,
        });
        GlobalId(self.out.globals.len() as u32 - 1)
    }

    fn add_sig(&mut self, key: SigKey, sig: Sig) {
        self.out.sigs.push(sig);
        self.out.known.insert(key, self.out.sigs.len() - 1);
    }

    /// The function being resolved.
    fn func(&mut self) -> &mut FnScope {
        self.funcs.last_mut().expect("<main> is always there")
    }

    /// The innermost block scope (there is one inside every fn body and
    /// block).
    fn scope(&mut self) -> &mut Scope {
        self.func().scopes.last_mut().expect("a block has a scope")
    }

    fn new_local(
        &mut self,
        name: &str,
        span: Span,
        ann: Option<&TypeExpr>,
        param: bool,
    ) -> BindingId {
        self.out.locals.push(DefInfo {
            name: name.to_string(),
            span,
            ann: ann.map(|t| t.span),
            param,
        });
        BindingId(self.out.locals.len() as u32 - 1)
    }

    /// `top_level`: the item is a line of the file itself, not of a block.
    fn item(&mut self, item: &Item, top_level: bool) {
        match item {
            Item::Expr(e) => {
                self.used(e, Used::new("its result is dropped, and more lines follow"));
                if self.out.state_sets.get(&e.id).is_some_and(|s| !s.queued) {
                    self.dropped_state(e);
                }
            }
            Item::Let(b) => self.binding(b, top_level),
            Item::Fn(d) if top_level => self.fn_def(d, None),
            Item::Fn(d) => {
                // A local fn (S21): bound in the block from here on, before
                // its body is resolved, so the body can call itself.
                let id = self.new_local(&d.name, d.name_span, None, false);
                let scope = self.scope();
                if let Some(i) = scope.later_fns.iter().position(|(n, _)| *n == d.name) {
                    scope.later_fns.remove(i);
                }
                scope.names.push((d.name.clone(), id));
                self.out.lets.insert(d.id, Some(Res::Local(id)));
                self.add_sig(SigKey::Binding(id), Sig::of_fn(d));
                self.fn_def(d, Some(id));
            }
            Item::Def(d) => self.type_def(d),
        }
    }

    /// `let`: annotation and initialiser first (the initialiser sees the
    /// *previous* binding of the same name), then the new binding.
    fn binding(&mut self, b: &Binding, top_level: bool) {
        // Its name in R0204 messages, as `codegen.rs` shows it: `json::limit`.
        let shown = match self.all_lets.get(self.lets_done) {
            Some((_, _, g)) if top_level && b.name != "_" => {
                self.out.globals[g.0 as usize].name.clone()
            }
            _ => b.name.clone(),
        };
        if matches!(&b.init.kind, ExprKind::Lambda(l) if l.origin == LambdaOrigin::Source) {
            self.lambda_names.insert(b.init.id, shown.clone());
        }
        if let Some(t) = &b.ann {
            self.check_type(t);
            self.expect_ann(&b.init, t);
        }
        let used = if b.name.starts_with('$') {
            Used::new("its result is an argument")
        } else {
            Used::by(b.name_span, "by this `let`")
        };
        self.used(&b.init, used);
        // A literal initialiser is checked by `codegen.rs` (E0401).
        if let Some(t) = &b.ann {
            let want = self.out.types().lower(t);
            let what = format!("binding {shown}");
            self.value_fits(&what, &want, Some(t.span), &b.init, false);
        }
        // `let g = f` gives `g` the signature of `f`; `let g = x => …` and
        // `let g = f(1, _)` the lambda's.
        let sig = self.sig_of(&b.init, b);
        let ty = match &b.ann {
            Some(t) => Some(self.out.types().lower(t)),
            None => self.type_of(&b.init).cloned(),
        };
        if b.name == "_" {
            self.out.lets.insert(b.id, None);
            return;
        }
        let res = if top_level {
            let (_, _, g) = self.all_lets[self.lets_done];
            self.lets_done += 1;
            if let Some(t) = ty.filter(|t| !t.accepts_all()) {
                self.global_types.insert(g, t);
            }
            Res::Global(g)
        } else {
            let id = self.new_local(&b.name, b.name_span, b.ann.as_ref(), false);
            self.local_is(id, ty);
            if b.name.starts_with('$')
                && let Some(v) = constant_value(&b.init)
            {
                self.literals.insert(id, (v, b.init.clone()));
            }
            self.scope().names.push((b.name.clone(), id));
            Res::Local(id)
        };
        self.out.lets.insert(b.id, Some(res));
        if let Some(i) = sig {
            self.out.known.insert(sig_key(res), i);
        }
    }

    /// The signature an initialiser gives the binding `b`: that of a named
    /// callee, of a lambda, or of the lambda at the end of a block (a `_`
    /// partial after desugaring).
    fn sig_of(&mut self, init: &Expr, b: &Binding) -> Option<usize> {
        match &init.kind {
            ExprKind::Name(_) | ExprKind::Path(_) => self
                .out
                .names
                .get(&init.id)
                .and_then(|r| self.out.known.get(&sig_key(*r)))
                .copied(),
            ExprKind::Lambda(l) => {
                self.out.sigs.push(Sig {
                    def: Some(b.name_span),
                    ..Sig::new(&b.name, &l.params)
                });
                Some(self.out.sigs.len() - 1)
            }
            ExprKind::Block(items) => match items.last() {
                Some(Item::Expr(e)) => self.sig_of(e, b),
                _ => None,
            },
            _ => None,
        }
    }

    /// A fn (top-level, or local with binding `local`): parameters become
    /// locals of a new `FnScope`; the body sees the top-level `let`s defined
    /// before the fn (plus later ones as forward references, see `lookup`)
    /// and, for a local fn, the enclosing function's locals (captures).
    fn fn_def(&mut self, d: &FnDef, local: Option<BindingId>) {
        let mut type_params: Vec<String> = match (&self.fn_ctx, local) {
            (Some(c), Some(_)) => c.type_params.clone(),
            _ => Vec::new(),
        };
        type_params.extend(d.type_params.iter().map(|(n, _)| n.clone()));
        let saved_ctx = self.fn_ctx.replace(FnCtx {
            top_len: self.visible_lets(),
            type_params,
        });
        self.funcs.push(FnScope {
            self_name: local.map(|b| (d.name.clone(), b)),
            own: self.own_fn(d),
            what: if local.is_some() { "local fn" } else { "fn" },
            ..FnScope::default()
        });
        for (i, (name, span)) in d.type_params.iter().enumerate() {
            if let Some((_, first)) = d.type_params[..i].iter().find(|(n, _)| n == name) {
                self.diags.push(
                    Diagnostic::new(
                        "E0207",
                        format!("type variable `{name}` is declared twice"),
                        *span,
                    )
                    .label("second declaration")
                    .with(*first, "first declared here"),
                );
            }
        }
        // Parameters are added one by one, so a default sees only the
        // parameters before it (S19).
        self.func().scopes.push(Scope::default());
        self.params(&d.params, "parameter", &d.name);
        // Start values see the parameters and the accumulators before (S31).
        // The type of one without an annotation stays unknown: the start value
        // says nothing about the later ones.
        self.params(&d.accs, "accumulator", &d.name);
        // Its name in R0204 messages: `json::new`, `point->moved`.
        let shown = match self.out.lets.get(&d.id) {
            Some(Some(Res::Global(g))) => self.out.globals[g.0 as usize].name.clone(),
            _ => d.name.clone(),
        };
        self.defaults_fit(&d.params, "parameter", &shown);
        self.defaults_fit(&d.accs, "accumulator", &shown);
        if let Some(t) = &d.ret {
            self.check_type(t);
            self.expect_ann(&d.body, t);
        }
        self.expr_at(&d.body, Pos::Tail);
        // (The body of a built-in is a placeholder.)
        if let Some(t) = d.ret.as_ref().filter(|_| !d.native) {
            let want = self.out.types().lower(t);
            let what = format!("return value of {shown}");
            self.value_fits(&what, &want, Some(t.span), &d.body, true);
        }
        let f = self.funcs.pop().expect("pushed above");
        if local.is_some() {
            self.out.captures.insert(
                d.id,
                FnCaptures {
                    name: d.name.clone(),
                    span: d.name_span,
                    list: f.captures,
                },
            );
        }
        self.fn_ctx = saved_ctx;
    }

    /// The fields of a record, or what a class wraps: its constructor is a fn
    /// with these parameters. Then the methods. (Aliases are done:
    /// `define_types`.)
    fn type_def(&mut self, d: &TypeDef) {
        let Some(params) = d.body.params() else {
            return;
        };
        let what = match d.body {
            DefBody::Record(_) => "field",
            _ => "parameter",
        };
        for (i, (name, span)) in d.type_params.iter().enumerate() {
            if let Some((_, first)) = d.type_params[..i].iter().find(|(n, _)| n == name) {
                self.diags.push(
                    Diagnostic::new(
                        "E0207",
                        format!("type variable `{name}` is declared twice"),
                        *span,
                    )
                    .label("second declaration")
                    .with(*first, "first declared here"),
                );
            }
        }
        let saved_ctx = self.fn_ctx.replace(FnCtx {
            top_len: self.visible_lets(),
            type_params: d.type_params.iter().map(|(n, _)| n.clone()).collect(),
        });
        self.funcs.push(FnScope::default());
        self.func().scopes.push(Scope::default());
        self.params(params, what, &d.name);
        if let Some(Some(Res::Global(g))) = self.out.lets.get(&d.id) {
            let shown = self.out.globals[g.0 as usize].name.clone();
            self.defaults_fit(params, what, &shown);
        }
        self.funcs.pop();
        self.fn_ctx = saved_ctx;
        let own = self
            .own_types
            .iter()
            .find(|(n, _)| *n == d.name)
            .map(|(_, id)| *id);
        let saved = std::mem::replace(&mut self.methods_of, own.filter(|_| d.state.is_some()));
        for m in &d.methods {
            self.fn_def(m, None);
            self.hook_shape(&d.name, m);
            if d.state.is_some() && m.name == "commit" {
                self.commit_shape(&d.name, m);
            }
        }
        self.methods_of = saved;
    }

    /// E0705: the method `commit` of a `@state` type (S38) takes the value
    /// before and returns a result.
    fn commit_shape(&mut self, ty: &str, m: &FnDef) {
        let own = &m.params[1..];
        let required = own.iter().filter(|p| p.default.is_none()).count();
        let result = m.ret.as_ref().map(|t| self.out.types().lower(t));
        let result_fits = result.is_none_or(|t| may_be(&t, |t| matches!(t, Type::Result(..))));
        if required == 1 && own.len() == 1 && result_fits {
            return;
        }
        let span = match (required == 1, &m.ret) {
            (true, Some(ann)) => ann.span,
            _ => m.name_span,
        };
        self.diags.push(
            Diagnostic::new(
                "E0705",
                format!("method `commit` of {ty} must take one argument and return a result"),
                span,
            )
            .label("every new value of a state goes through this method")
            .help(format!(
                "write `fn commit(prev: {ty} | none) -> {ty} ! err`"
            )),
        );
    }

    /// E0705: a method named like a special method (S36), which a built-in
    /// or an operator calls, must take its arguments and may only return what
    /// the caller can use.
    fn hook_shape(&mut self, ty: &str, m: &FnDef) {
        let key = m.method_key();
        let Some(hook) = HOOKS.iter().find(|h| h.name == key) else {
            return;
        };
        let own = &m.params[1..];
        let required = own.iter().filter(|p| p.default.is_none()).count();
        let args_fit = required == hook.args;
        let result_fits = match (hook.result, &m.ret) {
            (Some((_, fits)), Some(ann)) => may_be(&self.out.types().lower(ann), fits),
            _ => true,
        };
        if args_fit && result_fits {
            return;
        }
        let args = ["no arguments", "one argument", "two arguments"][hook.args];
        let must = match (args_fit, hook.result) {
            (false, Some((ret, _))) => format!("take {args} and return {ret}"),
            (false, None) => format!("take {args}"),
            (true, Some((ret, _))) => format!("return {ret}"),
            (true, None) => unreachable!("the result is not checked"),
        };
        let span = match (args_fit, &m.ret) {
            (true, Some(ann)) => ann.span,
            _ => m.name_span,
        };
        self.diags.push(
            Diagnostic::new("E0705", format!("method `{key}` of {ty} must {must}"), span)
                .label(format!("`{}` calls this method", hook.caller))
                .help(format!(
                    "give it another name if it is not meant for `{}`",
                    hook.caller
                )),
        );
    }

    /// Declare parameters (of a fn, lambda or constructor; `what`: parameter
    /// or field) in the current scope, in order; resolve their annotations
    /// and defaults. `_` binds nothing.
    fn params(&mut self, params: &[Param], what: &str, fn_name: &str) {
        for p in params {
            if let Some(t) = &p.ann {
                self.check_type(t);
            }
            if let Some(default) = &p.default {
                if let Some(t) = &p.ann {
                    self.expect_ann(default, t);
                }
                let used = Used {
                    how: How::BeforeBody,
                    ..Used::new("it runs before the body")
                };
                self.used(default, used);
            }
            if p.name == "_" {
                self.out.lets.insert(p.id, None);
                continue;
            }
            let first = self
                .scope()
                .names
                .iter()
                .find(|(n, _)| *n == p.name)
                .map(|(_, b)| *b);
            if let Some(first) = first {
                let first_span = self.out.locals[first.0 as usize].span;
                self.diags.push(
                    Diagnostic::new(
                        "E0207",
                        format!("{what} `{}` is defined twice in {fn_name}", p.name),
                        p.span,
                    )
                    .label("second definition")
                    .with(first_span, "first defined here"),
                );
            }
            let id = self.new_local(&p.name, p.span, p.ann.as_ref(), true);
            self.out.lets.insert(p.id, Some(Res::Local(id)));
            self.scope().names.push((p.name.clone(), id));
            let ty = p.ann.as_ref().map(|t| self.out.types().lower(t));
            self.local_is(id, ty);
        }
    }

    /// Remember the type of a local, if it says anything.
    fn local_is(&mut self, id: BindingId, ty: Option<Type>) {
        if let Some(t) = ty.filter(|t| !t.accepts_all()) {
            self.local_types.insert(id, t);
        }
    }

    /// What an expression that was resolved is known to be.
    fn type_of(&self, e: &Expr) -> Option<&Type> {
        self.expr_types.get(&e.id)
    }

    /// The type of the result of a call.
    fn result_type(&self, sig: &Sig) -> Option<Type> {
        if let Some(id) = sig.makes {
            // The constructor of a `@state` type makes a state (S38).
            let id = match sig.state {
                true => self.states_of(id).unwrap_or(id),
                false => id,
            };
            return Some(self.out.types().named(id));
        }
        if !sig.overloads.is_empty() {
            let mut all = sig
                .overloads
                .iter()
                .map(|&i| self.result_type(&self.out.sigs[i]));
            let first = all.next()??;
            return all.all(|t| t.as_ref() == Some(&first)).then_some(first);
        }
        let types = match sig.native {
            Some(_) => Types::BUILTIN,
            None => self.out.types(),
        };
        sig.ret_ann.as_ref().map(|t| types.lower(t))
    }

    /// What `e` is known to be; its children are resolved. Forward only: no
    /// inference from how a value is used.
    fn infer(&self, e: &Expr) -> Option<Type> {
        let table = &self.out.types[..];
        // The type that all of several expressions have.
        let same = |es: &mut dyn Iterator<Item = &Expr>| -> Option<Type> {
            let first = self.type_of(es.next()?)?;
            for x in es {
                if self.type_of(x) != Some(first) {
                    return None;
                }
            }
            Some(first.clone())
        };
        let or_any = |t: Option<Type>| Box::new(t.unwrap_or(Type::Any));
        let of = |x: &Expr| self.type_of(x).map(|t| head(t, table));
        Some(match &e.kind {
            ExprKind::Int(_) => Type::Int,
            ExprKind::Float(_) => Type::Float,
            ExprKind::Bool(_) | ExprKind::Not(_) | ExprKind::Compare { .. } => Type::Bool,
            ExprKind::Str(_) | ExprKind::Interp(_) => Type::Str,
            ExprKind::Regex(_) => Type::Regex,
            ExprKind::None => Type::None,
            ExprKind::Unit | ExprKind::Assert(_) | ExprKind::Defer(_) | ExprKind::On(_) => {
                Type::Unit
            }
            ExprKind::Changed { .. } => Type::Bool,
            ExprKind::List(items) => Type::List(or_any(same(&mut items.iter()))),
            ExprKind::Tuple(items) => {
                let item = |x| self.type_of(x).cloned().unwrap_or(Type::Any);
                Type::Tuple(items.iter().map(item).collect())
            }
            ExprKind::Dict(entries) => Type::Dict(
                or_any(same(&mut entries.iter().map(|(k, _)| k))),
                or_any(same(&mut entries.iter().map(|(_, v)| v))),
            ),
            ExprKind::Name(_) | ExprKind::Path(_) => match self.out.names.get(&e.id)? {
                Res::Global(g) => self.global_types.get(g)?.clone(),
                other => self.local_types.get(&other.binding()?)?.clone(),
            },
            ExprKind::Unary { operand, .. } => match of(operand)? {
                t @ (Type::Int | Type::Float) => t.clone(),
                _ => return None,
            },
            ExprKind::Binary { op, lhs, rhs, .. } => match of(lhs)? {
                // An operator method (C3).
                Type::Named(id, _) => {
                    let slot = table[id.0 as usize].body.own()?.method(op.as_str())?;
                    self.result_type(self.out.sig(Res::Global(GlobalId(slot)))?)?
                }
                t => binary_type(*op, t, of(rhs)?)?,
            },
            // The value is that of an operand; only the first must be a bool.
            ExprKind::Logic { rhs, .. } => match of(rhs)? {
                Type::Bool => Type::Bool,
                _ => return None,
            },
            ExprKind::If {
                then_br, else_br, ..
            } => same(&mut [&**then_br, &**else_br].into_iter())?,
            ExprKind::Match(m) => same(&mut m.arms.iter().map(|a| &a.body))?,
            ExprKind::Block(items) => match items.last()? {
                Item::Expr(x) => self.type_of(x)?.clone(),
                _ => return None,
            },
            // A slice (S34).
            ExprKind::Call { callee, args, .. } if is_slice(callee) => {
                slice_type(self.type_of(args.first()?.value()?)?, table)?
            }
            // Checked against the alias when it runs (§7.1).
            ExprKind::Call { .. } if self.out.alias_calls.contains_key(&e.id) => {
                self.out.types().named(self.out.alias_calls[&e.id].ty)
            }
            ExprKind::Call { callee, .. } => {
                let sig = match callee.kind {
                    ExprKind::Builtin(i) => self.out.sig(Res::Global(GlobalId(u32::from(i)))),
                    _ => self.known_sig(callee).map(|i| &self.out.sigs[i]),
                };
                let known = sig.and_then(|s| self.result_type(s));
                if let Some(t) = known {
                    return Some(t);
                }
                // Through a function type (S32).
                let t = match self.type_of(callee) {
                    Some(t) => t.clone(),
                    None => self.name_type(callee)?,
                };
                match head(&t, table) {
                    // A generic function may have promised more than its body
                    // keeps (S20): not enough to choose a method.
                    Type::Fn(_, ret) if !has_own_type(ret, table, 4) => (**ret).clone(),
                    _ => return None,
                }
            }
            ExprKind::Try(x) => match of(x)? {
                Type::Result(t, _) => (**t).clone(),
                _ => return None,
            },
            ExprKind::Index { base, index } => index_type(self.type_of(base)?, index, table)?,
            ExprKind::Field { base, name, .. } => match self.field_of(self.type_of(base)?, name) {
                Member::Found(t, _) => t,
                _ => return None,
            },
            // (`method_call` records the type itself.)
            _ => return None,
        })
    }

    /// The type of `.name` of a value of type `t`.
    fn field_of(&self, t: &Type, name: &str) -> Member<Type> {
        let field = |id| {
            let fields = self.fields.get(&id)?;
            let found = fields.iter().find(|(n, _)| n == name);
            found.map(|(_, t)| t.clone())
        };
        member(t, &self.out.types, field, |t| match t {
            Type::Dict(_, v) => Member::Found((**v).clone(), 0),
            _ => Member::Missing,
        })
    }

    /// The slot of `->name()` of a value of type `t`.
    fn method_of(&self, t: &Type, name: &str) -> Member<GlobalId> {
        let method = |id: TypeId| {
            let ty = self.out.types[id.0 as usize].body.own()?;
            ty.method(name).map(GlobalId)
        };
        member(t, &self.out.types, method, |t| {
            let found = builtin_name(t).and_then(|ty| native_method(ty, name));
            match found {
                Some(id) => Member::Found(GlobalId(u32::from(id.0)), 0),
                None => Member::Missing,
            }
        })
    }

    /// The special method (S36) that a call of the built-in `native` calls on
    /// its first argument, when the type of that argument is known: the
    /// method of the built-in's own name, else `iter` where the built-in
    /// falls back to it (a record; a class uses the value it wraps first).
    fn hook_called(&self, native: &str, args: &[Arg]) -> Option<GlobalId> {
        let (own, fallback) = match native {
            "len" | "head" | "last" => (native, true),
            "list->contains" => ("contains", true),
            "str" | "int" | "float" | "get" => (native, false),
            "map" | "filter" | "reduce" | "flat_map" | "each" | "sort" | "min" | "max" | "zip"
            | "enumerate" | "find" | "find_index" | "any" | "all" | "count" | "sum" | "uniq"
            | "group_by" | "count_by" | "index_by" | "partition" | "chunk" | "take" | "drop"
            | "take_while" | "drop_while" | "flatten" | "compact" => ("iter", false),
            _ => return None,
        };
        let Some(Arg::Positional(x)) = args.first() else {
            return None;
        };
        let t = self.type_of(x)?;
        // Its own method, not one of what it wraps.
        let found = |name: &str| match self.method_of(t, name) {
            Member::Found(g, 0) => {
                let slot = self.out.globals[g.0 as usize].slot;
                (!matches!(slot, GlobalSlot::Native(_))).then_some(g)
            }
            _ => None,
        };
        let record = || match head(t, &self.out.types) {
            Type::Named(id, _) => {
                matches!(self.out.types[id.0 as usize].body, TypeBody::Record(_))
            }
            _ => false,
        };
        found(own).or_else(|| (fallback && record()).then(|| found("iter")).flatten())
    }

    /// Whether `t` has a method `name` made by a `def`, not by a built-in type.
    fn has_own_method(&self, t: &Type, name: &str) -> bool {
        match self.method_of(t, name) {
            Member::Found(g, _) => {
                let slot = self.out.globals[g.0 as usize].slot;
                !matches!(slot, GlobalSlot::Native(_))
            }
            _ => false,
        }
    }

    /// The members of `t` and of what it wraps: fields or methods.
    fn member_names(&self, t: &Type, methods: bool) -> Vec<String> {
        let mut out = Vec::new();
        let mut at = head(t, &self.out.types);
        while let Type::Named(id, _) = at {
            let Some(ty) = self.out.types[id.0 as usize].body.own() else {
                break;
            };
            match methods {
                true => out.extend(ty.method_names().map(str::to_string)),
                false => out.extend(ty.fields.iter().map(|n| n.to_string())),
            }
            match &self.out.types[id.0 as usize].body {
                TypeBody::Class { base, .. } => at = head(base, &self.out.types),
                _ => break,
            }
        }
        if let Some(ty) = builtin_name(at).filter(|_| methods) {
            out.extend(native_methods(ty).into_iter().map(str::to_string));
        }
        out
    }

    /// E0703: values of type `t` have no field or method `name`.
    fn no_member(&mut self, t: &Type, name: &str, span: Span, method: bool) {
        let what = if method { "method" } else { "field" };
        let names = self.member_names(t, method);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let other = self.member_names(t, !method);
        let mut d = Diagnostic::new("E0703", format!("{t} has no {what} `{name}`"), span)
            .label(format!("unknown {what}"));
        if let Type::Result(..) = head(t, &self.out.types) {
            d = d.help("this is a result; take its value with `?`");
        } else if other.iter().any(|n| n == name) {
            d = d.help(match method {
                true => format!("`{name}` is a field: write `.{name}`"),
                false => format!("`{name}` is a method: write `->{name}(…)`"),
            });
        } else if let Some(s) = suggest(name, &names) {
            d = d.help(format!("did you mean `{s}`?"));
        } else if self.prelude.iter().any(|(n, _)| n == name) {
            d = d.help(format!("to call the function, write `{name}(…)`"));
        } else if !names.is_empty() {
            d = d.help(format!("the {what}s are: {}", names.join(", ")));
        }
        self.diags.push(d);
    }

    /// `recv->name(args)` (C2). If the type of the receiver is known, so is
    /// the method: its arguments are checked like those of a fn. Otherwise it
    /// is found when the call runs, and takes no keyword arguments.
    fn method_call(&mut self, e: &Expr, recv: &Expr, name: &str, name_span: Span, args: &[Arg]) {
        self.used(recv, Used::by(name_span, "by this method call"));
        if matches!(name, "set" | "immediate_set") {
            let state = self.type_of(recv).and_then(|t| self.state_value(t));
            if let Some((of, _)) = state {
                return self.state_set(e, recv, of, name, name_span, args);
            }
        }
        let found = match self.type_of(recv) {
            Some(t) => self.method_of(t, name),
            None => Member::Unknown,
        };
        if let Member::Found(g, _) = found {
            if let Some(sig) = self.out.sig(Res::Global(g)).cloned() {
                self.expect_args(&sig, args);
            }
        }
        self.args(args, name_span);
        match found {
            Member::Found(g, depth) => {
                self.out.uses.push(Use {
                    span: name_span,
                    name: name.to_string(),
                    res: Res::Global(g),
                });
                let Some(sig) = self.out.sig(Res::Global(g)).cloned() else {
                    return;
                };
                if let Some(t) = self.result_type(&sig).filter(|t| !t.accepts_all()) {
                    self.expr_types.insert(e.id, t);
                }
                // A method of a wrapped value needs that value as `self`:
                // found when the call runs.
                let mut own = None;
                if depth == 0 {
                    self.out.methods.insert(e.id, g);
                    own = self.own_call(e, SigKey::Global(g), args);
                }
                if let Some(plan) = self.plan_call(e, sig, args, own) {
                    self.out.calls.insert(e.id, plan);
                }
            }
            Member::Missing => {
                if let Some(t) = self.type_of(recv).cloned() {
                    self.no_member(&t, name, name_span, true);
                }
            }
            Member::Unknown => {
                self.no_spread(args);
                for a in args {
                    if let Arg::Keyword { name_span, .. } = a {
                        self.diags.push(
                            Diagnostic::new(
                                "E0422",
                                "keyword arguments need a method known at compile time",
                                *name_span,
                            )
                            .label("the type before `->` is not known here")
                            .help(
                                "give the value a type: `let x: … = …`, or an annotated parameter",
                            ),
                        );
                    }
                }
            }
        }
    }

    /// Resolve the arguments of a call.
    /// `s->set(a = x, b = y)` or `s->set(**v)` of a state of type `of` (S38,
    /// 10.2). Outside of a loop it makes a new state; `immediate_set` is only
    /// for loops (E0903).
    fn state_set(
        &mut self,
        e: &Expr,
        recv: &Expr,
        of: TypeId,
        name: &str,
        name_span: Span,
        args: &[Arg],
    ) {
        let ty = self.out.types[of.0 as usize].name.to_string();
        let bad = |msg: String, span: Span| Diagnostic::new("E0903", msg, span);
        let queued = self.is_open(recv);
        let thunks = args.iter().any(|a| match a {
            Arg::Keyword { value, .. } | Arg::Spread { value, .. } => {
                matches!(&value.kind, ExprKind::Lambda(l) if l.origin == LambdaOrigin::Change)
            }
            _ => false,
        });
        if queued {
            self.expect_changes(of, args);
        }
        self.args(args, name_span);
        if thunks && !queued {
            // `desugar.rs` goes by names: a `let` in the loop hid the state.
            self.diags.push(
                bad(
                    match &recv.kind {
                        ExprKind::Name(n) => format!("`{n}` is not the state of the `with` here"),
                        _ => "not the state of the `with` here".to_string(),
                    },
                    recv.span,
                )
                .label("a binding in the loop hides the state of the same name")
                .help("give the other binding another name"),
            );
            return;
        }
        if name == "immediate_set" && !queued {
            self.diags.push(
                bad("`immediate_set` outside of a `with` loop".into(), name_span)
                    .label("there is no frame to start again here")
                    .help("outside of a loop, `set` makes a new state at once: `s->set(…)`"),
            );
            return;
        }
        let fields: Option<Vec<String>> = self
            .fields
            .get(&of)
            .map(|fs| fs.iter().map(|(n, _)| n.clone()).collect());
        let mut names: Vec<(String, Span)> = Vec::new();
        let mut spread = None;
        let mut ok = true;
        for a in args {
            match a {
                Arg::Keyword {
                    name: field,
                    name_span: at,
                    ..
                } => {
                    if let Some((_, first)) = names.iter().find(|(n, _)| n == field) {
                        self.diags.push(
                            bad(format!("field `{field}` is set twice"), *at)
                                .label("second time")
                                .with(*first, "first time"),
                        );
                        ok = false;
                    } else if !fields.as_ref().is_some_and(|fs| fs.contains(field)) {
                        let d = bad(format!("`{ty}` has no field `{field}`"), *at)
                            .label("unknown field");
                        let known: Vec<&str> =
                            fields.iter().flatten().map(String::as_str).collect();
                        self.diags
                            .push(match (suggest(field, &known), known.is_empty()) {
                                (Some(s), _) => d.help(format!("did you mean `{s}`?")),
                                (None, true) => d.help(format!(
                                    "`{ty}` has no fields: replace its value with `s->set(**v)`"
                                )),
                                (None, false) => {
                                    d.help(format!("the fields are: {}", known.join(", ")))
                                }
                            });
                        ok = false;
                    }
                    names.push((field.clone(), *at));
                }
                Arg::Spread { span, value } => {
                    if let Some(t) = self.type_of(value) {
                        let fits =
                            matches!(head(t, &self.out.types), Type::Named(id, _) if *id == of);
                        if !fits && !t.accepts_all() {
                            let shown = t.to_string();
                            self.diags.push(
                                bad(format!("a state of `{ty}` cannot hold a `{shown}`"), *span)
                                    .label(format!("this is a `{shown}`")),
                            );
                            ok = false;
                        }
                    }
                    spread = Some(*span);
                }
                Arg::Positional(x) => {
                    self.diags.push(
                        bad("`set` takes fields by name".into(), x.span)
                            .label("no field name")
                            .help(
                                "write `s->set(field = value)`, or `s->set(**v)` for a whole value",
                            ),
                    );
                    ok = false;
                }
                Arg::Placeholder(_) => {}
            }
        }
        match (spread, names.first()) {
            (Some(span), Some(_)) => {
                self.diags.push(
                    bad("`**` and fields by name in one `set`".into(), span)
                        .label("the whole value")
                        .help("set the fields of the value first: `s->set(**t(**v, a = x))`"),
                );
                ok = false;
            }
            (None, None) if args.is_empty() => {
                self.diags.push(
                    bad("`set` without fields".into(), name_span)
                        .label("nothing changes")
                        .help("write `s->set(field = value)`"),
                );
                ok = false;
            }
            _ => {}
        }
        if args
            .iter()
            .filter(|a| matches!(a, Arg::Spread { .. }))
            .count()
            > 1
        {
            ok = false;
        }
        if queued {
            self.expr_types.insert(e.id, Type::Unit);
        } else if let Some(states) = self.states_of(of) {
            let t = self.out.types().named(states);
            self.expr_types.insert(e.id, t);
        }
        if ok {
            let names = names.into_iter().map(|(n, _)| n).collect();
            self.out.state_sets.insert(
                e.id,
                StateSet {
                    names,
                    queued,
                    immediate: name == "immediate_set",
                },
            );
        }
    }

    /// Whether `e` names an open state: a state of a running loop (10.4).
    fn is_open(&self, e: &Expr) -> bool {
        match self.out.names.get(&e.id) {
            Some(Res::Local(b) | Res::Upvalue { binding: b, .. }) => self.open.contains(b),
            _ => false,
        }
    }

    /// The values of a queued `set` are lambdas of the state, evaluated when
    /// the change is applied: they take the state and return a field (or,
    /// for `**`, the whole value).
    fn expect_changes(&mut self, of: TypeId, args: &[Arg]) {
        let Some(states) = self.states_of(of) else {
            return;
        };
        let state = self.out.types().named(states);
        let fields = self.fields.get(&of).cloned().unwrap_or_default();
        for a in args {
            let (value, ret) = match a {
                Arg::Keyword { name, value, .. } => {
                    let t = fields
                        .iter()
                        .find(|(n, _)| n == name)
                        .map(|(_, t)| t.clone());
                    (value, t.unwrap_or(Type::Any))
                }
                Arg::Spread { value, .. } => (value, self.out.types().named(of)),
                _ => continue,
            };
            let t = Type::Fn(vec![state.clone()], Box::new(ret));
            self.expected.insert(value.id, t);
        }
    }

    /// `with a as x, b as y while c: body` (S38, 10.4): the heads must be
    /// states (E0906); the condition and the body are lambdas of them.
    fn with(&mut self, w: &With) {
        let mut types = Vec::new();
        for h in &w.heads {
            self.expr(&h.value);
            let t = match self.type_of(&h.value).cloned() {
                Some(t) if self.state_value(&t).is_some() || t.accepts_all() => t,
                Some(t) => {
                    self.diags.push(
                        Diagnostic::new("E0906", format!("`with` needs a state, found `{t}`"), h.value.span)
                            .label("not a state")
                            .help("a loop runs over states: values of a type with `@state`, like `counter()`"),
                    );
                    Type::Any
                }
                None => Type::Any,
            };
            types.push(t);
        }
        if let Some(k) = &w.key {
            self.expr(k);
        }
        self.loop_types.push(types.clone());
        if let Some(c) = &w.cond {
            let t = Type::Fn(types.clone(), Box::new(Type::Bool));
            self.expected.insert(c.id, t);
            self.expr(c);
        }
        self.expected
            .insert(w.body.id, Type::Fn(types, Box::new(Type::Any)));
        self.expr(&w.body);
        self.loop_types.pop();
    }

    /// E0909: an `on` that is not directly in a `with` body (`desugar.rs`
    /// turned those into `if`s).
    fn misplaced_on(&mut self, o: &On) {
        let kw = o.lines[0].kw;
        self.diags.push(
            Diagnostic::new("E0909", "`on` outside of the body of a `with`", kw)
                .label("not directly in a loop body")
                .help("`on` lines stand directly in the body of a `with`, not in an `if`, `match`, fn or other `on`"),
        );
        for g in o.lines.iter().filter_map(|l| l.guard.as_ref()) {
            self.expr(g);
        }
        self.expr(&o.body);
    }

    /// A `Changed` test of `on s.a.b` (S38 §3.6): `s` is a state of the loop
    /// (E0911) and `a.b` a path of fields of its type, records all the way
    /// down to the last.
    fn changed(&mut self, e: &Expr, state: &Expr, path: &[(String, Span)]) {
        self.expr(state);
        let bad = |msg: String, span: Span| Diagnostic::new("E0911", msg, span);
        let of = self
            .type_of(state)
            .and_then(|t| self.state_value(t))
            .map(|(of, _)| of);
        let Some(mut of) = of.filter(|_| self.is_open(state)) else {
            self.diags.push(
                bad(
                    "`on` of something that is not a state of the `with`".into(),
                    state.span,
                )
                .label("not a state of this loop")
                .help("name a field of a state bound by `with … as s`: `on s.field:`"),
            );
            return;
        };
        let mut indexes = Vec::new();
        for (k, (name, span)) in path.iter().enumerate() {
            let ty = self.out.types[of.0 as usize].name.to_string();
            let fields = self.fields.get(&of).cloned().unwrap_or_default();
            let Some(i) = fields.iter().position(|(n, _)| n == name) else {
                let known: Vec<&str> = fields.iter().map(|(n, _)| n.as_str()).collect();
                let d = bad(format!("`{ty}` has no field `{name}`"), *span).label("unknown field");
                self.diags.push(match suggest(name, &known) {
                    Some(s) => d.help(format!("did you mean `{s}`?")),
                    None => d.help(format!("the fields are: {}", known.join(", "))),
                });
                return;
            };
            indexes.push(i as u16);
            if k + 1 < path.len() {
                let next = match head(&fields[i].1, &self.out.types) {
                    Type::Named(id, _) if self.fields.contains_key(id) => Some(*id),
                    _ => None,
                };
                let Some(next) = next else {
                    self.diags.push(
                        bad(format!("`{name}` is not a record"), *span)
                            .label(format!("of type `{}`: it has no fields", fields[i].1))
                            .help("`on` goes into fields of records only"),
                    );
                    return;
                };
                of = next;
            }
        }
        self.out.on_paths.insert(e.id, indexes);
    }

    /// `defer(after=t, key=k) e` (S38, 10.4): only in a loop (E0907); `e` is
    /// a lambda of the states of the innermost `with`.
    fn defer(&mut self, d: &Defer) {
        for x in d.after.iter().chain(&d.key).chain(&d.when) {
            self.expr(x);
        }
        if d.in_body {
            self.diags.push(
                Diagnostic::new("E0910", "`defer` directly in the body of a loop", d.kw)
                    .label("this would defer the work again in every frame")
                    .help("put it in an `on` block: `on s.field: defer …`"),
            );
        }
        match &d.state {
            Some(s) => {
                self.expr(s);
                let types = self.loop_types.last().cloned().unwrap_or_default();
                // With `when=`, the work is a function of the task's result.
                let ret = match d.when {
                    Some(_) => Type::Fn(vec![Type::Any], Box::new(Type::Any)),
                    None => Type::Any,
                };
                self.expected
                    .insert(d.body.id, Type::Fn(types, Box::new(ret)));
            }
            None => self.diags.push(
                Diagnostic::new("E0907", "`defer` outside of a `with` loop", d.kw)
                    .label("no loop runs this")
                    .help("`defer` puts work on the stack of the `with` around it; a fn written in a loop is not part of it"),
            ),
        }
        self.expr(&d.body);
        if let (Some(t), ExprKind::Lambda(l)) = (&d.when, &d.body.kind) {
            self.when_work(t, &l.body);
        }
    }

    /// E0908 unless the work of `defer(when=t)` is a function: it is called
    /// with the task's result (10.7).
    fn when_work(&mut self, task: &Expr, work: &Expr) {
        if matches!(work.kind, ExprKind::Lambda(_)) {
            return;
        }
        let known = self.type_of(work).cloned();
        if known.is_none_or(|t| t.accepts_all() || matches!(t, Type::Fn(..))) {
            return;
        }
        self.diags.push(
            Diagnostic::new(
                "E0908",
                "the work of `defer(when=…)` is no function",
                work.span,
            )
            .label("this is called with the task's result")
            .with(task.span, "the task")
            .help("take the result as a parameter: `defer(when=t) r => s->set(x = r)`"),
        );
    }

    /// In a method of a `@state` type, its constructor makes a plain value
    /// (S38): the call goes to the second constructor.
    fn plain_inside(&mut self, callee: &Expr) {
        let Some(Res::Global(g)) = self.out.names.get(&callee.id).copied() else {
            return;
        };
        let Some(of) = self
            .out
            .sig(Res::Global(g))
            .filter(|s| s.state)
            .and_then(|s| s.makes)
        else {
            return;
        };
        if self.methods_of != Some(of) {
            return;
        }
        let def = self
            .out
            .lets
            .iter()
            .find(|(_, r)| **r == Some(Res::Global(g)));
        let plain = def.and_then(|(id, _)| self.out.plain_constructors.get(id).copied());
        if let Some(plain) = plain {
            self.out.names.insert(callee.id, Res::Global(plain));
            for u in self.out.uses.iter_mut().rev().take(1) {
                if u.res == Res::Global(g) {
                    u.res = Res::Global(plain);
                }
            }
        }
    }

    /// E0902: `s.previous` of a state that keeps nothing (S38).
    fn no_previous(&mut self, of: TypeId, span: Span) {
        let ty = self.out.types[of.0 as usize].name.to_string();
        let mut d = Diagnostic::new(
            "E0902",
            format!("states of `{ty}` keep no older value"),
            span,
        )
        .label("this is always `none`")
        .help(format!("keep one: `@state(keep=1)` above `def {ty}`"));
        if let Some(info) = self.out.type_defs.get(of.0 as usize) {
            d = d.with(info.span, "defined here");
        }
        self.diags.push(d);
    }

    /// E0904: a new state that nobody uses (S38): outside of a loop, `set`
    /// changes nothing by itself.
    fn dropped_state(&mut self, e: &Expr) {
        self.diags.push(
            Diagnostic::new("E0904", "the new state is dropped", e.span)
                .label("`set` makes a new state here, and nothing uses it")
                .help("outside of a `with` loop states do not change: `let s = s->set(…)`"),
        );
    }

    fn args(&mut self, args: &[Arg], callee: Span) {
        for a in args {
            match a {
                Arg::Positional(x)
                | Arg::Keyword { value: x, .. }
                | Arg::Spread { value: x, .. } => {
                    self.used(x, Used::by(callee, "as an argument of this call"));
                }
                // `desugar.rs` has turned every `_` into a lambda parameter.
                Arg::Placeholder(_) => unreachable!("placeholders are removed by desugar.rs"),
            }
        }
    }

    /// A lambda (S3): like a fn body, without a name or a return type. It
    /// sees what the code around it sees (captures, type variables).
    fn lambda(&mut self, e: &Expr, l: &Lambda) {
        let type_params = self
            .fn_ctx
            .as_ref()
            .map(|c| c.type_params.clone())
            .unwrap_or_default();
        let saved_ctx = self.fn_ctx.replace(FnCtx {
            top_len: self.visible_lets(),
            type_params,
        });
        self.funcs.push(FnScope {
            comprehension: l.origin == LambdaOrigin::Comprehension,
            what: match l.origin {
                LambdaOrigin::Source => "lambda",
                LambdaOrigin::Partial(_) => "partial",
                LambdaOrigin::Comprehension => "comprehension",
                LambdaOrigin::Loop => "loop",
                LambdaOrigin::Change => "change",
            },
            ..FnScope::default()
        });
        self.func().scopes.push(Scope::default());
        self.params(&l.params, "parameter", "lambda");
        if matches!(l.origin, LambdaOrigin::Loop | LambdaOrigin::Change) {
            for p in &l.params {
                if let Some(Some(Res::Local(id))) = self.out.lets.get(&p.id) {
                    self.open.insert(*id);
                    self.out.open_states.insert(*id);
                }
            }
        }
        // Types from where the lambda is written (S32).
        let n = l.params.len();
        let expected = self
            .expected
            .remove(&e.id)
            .and_then(|t| only_member(&t, &self.out.types, |t| matches!(t, Type::Fn(..))));
        let inherited = match expected {
            Some(Type::Fn(params, ret)) if params.len() == n => Some((params, *ret)),
            _ => None,
        };
        if let Some((params, ret)) = &inherited {
            for (p, t) in l.params.iter().zip(params) {
                if let (None, Some(Some(Res::Local(id)))) = (&p.ann, self.out.lets.get(&p.id)) {
                    let id = *id;
                    self.out.inherited.insert(id, t.clone());
                    self.local_is(id, Some(t.clone()));
                }
            }
            self.expect(&l.body, ret);
        }
        self.expr_at(&l.body, Pos::Tail);
        // Its result is checked when it returns, like that of a fn: there is
        // no annotation to point at but the expected type's.
        let name = self.lambda_names.remove(&e.id);
        if let (Some((_, ret)), LambdaOrigin::Source) = (&inherited, &l.origin) {
            let what = match name {
                Some(n) => format!("return value of {n}"),
                None => "return value of the lambda".to_string(),
            };
            self.value_fits(&what, ret, None, &l.body, true);
        }
        let f = self.funcs.pop().expect("pushed above");
        let of_callee = match l.origin {
            LambdaOrigin::Partial(_) => self.partial_types(l),
            _ => None,
        };
        // The loop passes the states itself and checks what a change makes;
        // an `err` from `?` ends the loop (S38 §3.7): nothing to check here.
        let checked = !matches!(l.origin, LambdaOrigin::Loop | LambdaOrigin::Change);
        let types = of_callee.or(inherited.map(|(params, ret)| LambdaTypes {
            params,
            ret,
            checked,
        }));
        if let Some(t) = types {
            self.out.lambda_types.insert(e.id, t);
        }
        self.out.captures.insert(
            e.id,
            FnCaptures {
                name: "lambda".into(),
                span: e.span,
                list: f.captures,
            },
        );
        self.fn_ctx = saved_ctx;
    }

    /// How many top-level `let`s the code being resolved can see.
    fn visible_lets(&self) -> usize {
        self.fn_ctx.as_ref().map_or(self.lets_done, |c| c.top_len)
    }

    /// Resolve an expression, and find out what it is known to be.
    /// Its value is not the result of the function.
    fn expr(&mut self, e: &Expr) {
        self.used(e, Used::new("its result is still needed"));
    }

    /// `expr`, saying what becomes of the value.
    fn used(&mut self, e: &Expr, used: Used) {
        self.expr_at(e, Pos::Used(used));
    }

    fn expr_at(&mut self, e: &Expr, pos: Pos) {
        let outer = std::mem::replace(&mut self.pos, pos);
        self.expr_kind(e);
        self.pos = outer;
        if let Some(t) = self.infer(e).filter(|t| !t.accepts_all()) {
            self.expr_types.insert(e.id, t);
        }
    }

    /// EXTEND: every new `ExprKind` with children recurses here.
    fn expr_kind(&mut self, e: &Expr) {
        let pos = self.pos;
        match &e.kind {
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Regex(_)
            | ExprKind::Unit => {}
            ExprKind::Name(name) => {
                self.name(e, name);
                self.no_constructor_value(e, name);
            }
            ExprKind::Path(p) => {
                self.path(e, p);
                self.no_constructor_value(e, &p.to_string());
            }
            ExprKind::Unary { operand, .. }
            | ExprKind::Not(operand)
            | ExprKind::Assert(operand) => self.expr(operand),
            ExprKind::With(w) => self.with(w),
            ExprKind::Defer(d) => self.defer(d),
            ExprKind::On(o) => self.misplaced_on(o),
            ExprKind::Changed { state, path } => self.changed(e, state, path),
            ExprKind::Binary {
                op,
                op_span,
                lhs,
                rhs,
            } => {
                for (x, other) in [(lhs, rhs), (rhs, lhs)] {
                    let used = Used {
                        how: How::Operand(*op),
                        ..Used::by(op_span.to(other.span), "by this operation")
                    };
                    self.used(x, used);
                }
            }
            ExprKind::Logic {
                op_span, lhs, rhs, ..
            } => {
                for (x, other) in [(lhs, rhs), (rhs, lhs)] {
                    let rest = op_span.to(other.span);
                    self.used(x, Used::by(rest, "by this operation"));
                }
            }
            ExprKind::Compare { first, rest } => {
                let op = |i: usize| Used::by(rest[i].op_span, "by this comparison");
                self.used(first, op(0));
                for (i, link) in rest.iter().enumerate() {
                    self.used(&link.rhs, op(i));
                }
            }
            ExprKind::If {
                cond,
                then_br,
                else_br,
            } => {
                self.used(cond, Used::new("its result is a condition"));
                self.expr_at(then_br, pos);
                self.expr_at(else_br, pos);
            }
            ExprKind::Match(m) => self.match_expr(m),
            ExprKind::Block(items) => {
                let later_fns = items
                    .iter()
                    .filter_map(|i| match i {
                        Item::Fn(d) => Some((d.name.clone(), d.name_span)),
                        _ => None,
                    })
                    .collect();
                self.func().scopes.push(Scope {
                    names: Vec::new(),
                    later_fns,
                });
                for (i, item) in items.iter().enumerate() {
                    match item {
                        Item::Expr(x) if i + 1 == items.len() => self.expr_at(x, pos),
                        _ => self.item(item, false),
                    }
                }
                self.func().scopes.pop();
            }
            ExprKind::Call { callee, args, .. } => self.call(e, callee, args),
            ExprKind::MethodCall {
                recv,
                name,
                name_span,
                args,
                ..
            } => self.method_call(e, recv, name, *name_span, args),
            ExprKind::Lambda(l) => self.lambda(e, l),
            ExprKind::Str(_) | ExprKind::None => {}
            ExprKind::Try(x) => {
                // The `?` is the last character of the node.
                let q = Span {
                    start: e.span.end.saturating_sub(1),
                    end: e.span.end,
                };
                if self.func().comprehension {
                    self.diags.push(
                        Diagnostic::new("E0208", "`?` inside a comprehension", q)
                            .label("this would only leave the comprehension's hidden function, not the enclosing fn")
                            .help("build the list of results first and check it afterwards (e.g. filter(rs, is_err)), or loop with a recursive fn, where `?` returns from that fn"),
                    );
                }
                let used = Used {
                    how: How::Try,
                    ..Used::by(q, "by this `?`")
                };
                self.used(x, used)
            }
            ExprKind::Interp(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        self.used(x, Used::new("its result goes into a string"));
                    }
                }
            }
            ExprKind::List(items) | ExprKind::Tuple(items) => {
                for x in items {
                    self.used(x, Used::new("its result goes into a larger value"));
                }
            }
            ExprKind::Dict(entries) => {
                for (k, v) in entries {
                    self.used(k, Used::new("its result goes into a dict"));
                    self.used(v, Used::new("its result goes into a dict"));
                }
            }
            ExprKind::Field {
                base,
                name,
                name_span,
            } => {
                self.used(base, Used::by(*name_span, "to read this field"));
                if let Some(t) = self.type_of(base).cloned() {
                    if self.field_of(&t, name) == Member::Missing {
                        self.no_member(&t, name, *name_span, false);
                    }
                    if let Some((of, 0)) = self.state_value(&t).filter(|_| name == "previous") {
                        self.no_previous(of, *name_span);
                    }
                }
            }
            ExprKind::Index { base, index } => {
                self.expr(base);
                self.expr(index);
            }
            ExprKind::Builtin(_) => {}
            ExprKind::Pipe { .. } => unreachable!("pipes are removed by desugar.rs"),
            ExprKind::Command { .. } => unreachable!("commands are removed by desugar.rs"),
            ExprKind::In { .. }
            | ExprKind::Text { .. }
            | ExprKind::Slice { .. }
            | ExprKind::Format { .. }
            | ExprKind::Comprehension { .. } => {
                unreachable!("removed by desugar.rs")
            }
        }
    }

    /// A `match`: each arm is a scope that holds the names its patterns bind.
    fn match_expr(&mut self, m: &Match) {
        let pos = self.pos;
        for s in &m.subjects {
            self.used(s, Used::new("its result is matched"));
        }
        // After a misspelled type, coverage means nothing.
        let mut bad_type = false;
        for (i, arm) in m.arms.iter().enumerate() {
            self.func().scopes.push(Scope::default());
            let errors = self.diags.len();
            for (p, s) in arm.patterns.iter().zip(&m.subjects) {
                let ty = self.type_of(s).cloned();
                self.pattern(p, ty);
            }
            bad_type |= self.diags.len() > errors;
            if !bad_type {
                if let Some(first) = covered_by(&m.arms, i, self.out.types()) {
                    let what = if m.clauses { "clause" } else { "arm" };
                    self.unreachable_arm(what, arm.span(), first);
                }
            }
            if let Some(g) = &arm.guard {
                self.used(g, Used::new("its result decides a guard"));
            }
            self.expr_at(&arm.body, pos);
            self.func().scopes.pop();
        }
    }

    /// Declare the name a pattern binds, if any. `ty`: what the matched value
    /// is known to be.
    fn pattern(&mut self, p: &Pattern, ty: Option<Type>) {
        let (name, span, ann) = match &p.kind {
            PatternKind::Wild | PatternKind::Literal(_) => return,
            PatternKind::Text(t) => {
                for h in &t.holes {
                    let ty = match h.ty {
                        HoleType::Str if h.optional => Type::Union(vec![Type::Str, Type::None]),
                        HoleType::Str => Type::Str,
                        HoleType::Int => Type::Int,
                        HoleType::Float => Type::Float,
                    };
                    if let Some(name) = &h.name {
                        self.pattern_name(h.id, name, h.span, None, Some(ty));
                    }
                }
                return;
            }
            PatternKind::Err(inner) => return self.pattern(inner, None),
            PatternKind::Ok(inner) => {
                let ty = ty.and_then(|t| match head(&t, &self.out.types) {
                    Type::Result(t, _) => Some((**t).clone()),
                    _ => None,
                });
                return self.pattern(inner, ty);
            }
            PatternKind::Bind(n) => (Some(n), p.span, None),
            PatternKind::Type {
                name,
                name_span,
                ty,
            } => {
                self.check_type(ty);
                (name.as_ref(), *name_span, Some(ty))
            }
        };
        if let Some(name) = name {
            self.pattern_name(p.id, name, span, ann, ty);
        }
    }

    /// Declare a name that a pattern binds: `lets[id]`.
    fn pattern_name(
        &mut self,
        id: NodeId,
        name: &str,
        span: Span,
        ann: Option<&TypeExpr>,
        ty: Option<Type>,
    ) {
        let names = &self.scope().names;
        let first = names.iter().find(|(n, _)| n == name).map(|(_, b)| *b);
        if let Some(first) = first {
            let first_span = self.out.locals[first.0 as usize].span;
            self.diags.push(
                Diagnostic::new("E0207", format!("`{name}` is bound twice in one arm"), span)
                    .label("second time")
                    .with(first_span, "first time"),
            );
        }
        let local = self.new_local(name, span, ann, false);
        let ty = match ann {
            Some(t) => Some(self.out.types().lower(t)),
            None => ty,
        };
        self.local_is(local, ty);
        self.out.lets.insert(id, Some(Res::Local(local)));
        self.scope().names.push((name.to_string(), local));
    }

    /// E0604: every value the arm at `span` matches is taken by `first`.
    fn unreachable_arm(&mut self, what: &str, span: Span, first: &Arm) {
        let mut d = Diagnostic::new("E0604", format!("this {what} can never be reached"), span)
            .label("unreachable")
            .with(
                first.span(),
                format!("this {what} already takes these values"),
            );
        // `limit ~> …` meant as a comparison with an existing name.
        if let [
            Pattern {
                kind: PatternKind::Bind(n),
                ..
            },
        ] = &first.patterns[..]
        {
            let known = self.lookup(n, first.span()).is_some();
            if known {
                d = d.help(format!(
                    "`{n}` here is a new name for the matched value; to compare with the existing `{n}`, use a guard: `x if x == {n} ~> …`"
                ));
            }
        }
        self.diags.push(d);
    }

    /// A call: resolve callee and arguments. When the callee has a known
    /// signature, check the arguments against it and record how they map
    /// onto the parameters (`Resolved::calls`); otherwise only positional
    /// arguments are allowed (E0422).
    fn call(&mut self, e: &Expr, callee: &Expr, args: &[Arg]) {
        match (&callee.kind, self.alias_called(callee)) {
            (_, Some(id)) => {
                if !self.alias_call(e, callee, args, id) {
                    return;
                }
            }
            // Not `self.expr`: a constructor is no value otherwise.
            (ExprKind::Name(n), None) => self.name(callee, n),
            (ExprKind::Path(p), None) => self.path(callee, p),
            _ => self.expr(callee),
        }
        self.plain_inside(callee);
        let sig = self.known_sig(callee);
        // What a value must be called with (S32); also that of a lambda
        // bound with a type.
        let declared = match self.type_of(callee).map(|t| head(t, &self.out.types)) {
            Some(Type::Fn(params, _)) => Some(params.clone()),
            _ => self
                .name_type(callee)
                .and_then(|t| match head(&t, &self.out.types) {
                    Type::Fn(params, _) => Some(params.clone()),
                    _ => None,
                }),
        };
        let lambda = |i: &usize| {
            let s = &self.out.sigs[*i];
            s.ret_ann.is_none() && s.makes.is_none() && s.overloads.is_empty()
        };
        let declared = declared.filter(|_| sig.as_ref().is_none_or(lambda));
        match (sig, &declared) {
            (_, Some(params)) => {
                let positional = args.iter().filter_map(|a| match a {
                    Arg::Positional(x) => Some(x),
                    _ => None,
                });
                for (x, t) in positional.zip(params) {
                    self.expect(x, t);
                }
            }
            (Some(i), None) => {
                let sig = self.out.sigs[i].clone();
                self.expect_args(&sig, args);
                self.expect_ok(e, &sig, args);
            }
            (None, None) => {}
        }
        self.args(args, callee.span);
        // (`x in v` calls the built-in `list->contains` directly.)
        let native = match callee.kind {
            ExprKind::Builtin(id) => Some(id as usize),
            _ => sig.and_then(|i| self.out.sigs[i].native).map(usize::from),
        };
        if let Some(n) = native {
            let name = NATIVES[n].name;
            if let Some(g) = self.hook_called(name, args) {
                let span = match (&callee.kind, args) {
                    // `item in coll` is `contains(coll, item)`: what lies
                    // between them is the `in` (or `not in`).
                    (ExprKind::Builtin(_), [Arg::Positional(coll), Arg::Positional(item)])
                        if name == "list->contains" =>
                    {
                        Some(Span::new(item.span.end as usize, coll.span.start as usize))
                    }
                    // A comprehension: no name to show it at.
                    (ExprKind::Builtin(_), _) => None,
                    _ => Some(callee.span),
                };
                if let Some(span) = span {
                    self.out.hooks.insert(span, g);
                }
            }
        }
        let own = match self.out.names.get(&callee.id) {
            Some(&res) => self.own_call(e, sig_key(res), args),
            None => None,
        };
        match sig {
            Some(i) => {
                // Name the callee as this file does: `json::new`, or an
                // imported name.
                let mut sig = self.out.sigs[i].clone();
                match &callee.kind {
                    // The built-in that an alias calls (§7.1).
                    _ if self.out.alias_calls.contains_key(&e.id) => {
                        sig.name = self.out.alias_calls[&e.id].shown.clone();
                    }
                    ExprKind::Path(p) => sig.name = p.to_string(),
                    ExprKind::Name(n) if self.is_imported(n, callee.id) => sig.name = n.clone(),
                    _ => {}
                }
                let plan = match sig.record {
                    Some(id) => self.plan_record(e, &sig, id, args),
                    None => self.plan_call(e, sig, args, own),
                };
                if let Some(plan) = plan {
                    self.out.calls.insert(e.id, plan);
                }
            }
            None => {
                if let (true, Some(params)) = (self.no_spread(args), &declared) {
                    self.check_count(e, callee, params.len(), args);
                }
                for a in args {
                    if let Arg::Keyword { name_span, .. } = a {
                        self.diags.push(
                            Diagnostic::new(
                                "E0422",
                                "keyword arguments need a function known at compile time",
                                *name_span,
                            )
                            .label("the callee here is a computed value")
                            .help("call a top-level fn or a built-in by its name, or pass the arguments by position"),
                        );
                    }
                }
            }
        }
        if let Some(params) = declared {
            self.check_declared(callee, &params, args);
        }
    }

    /// The alias that `callee` names, if it is called (§7.1): `pair(x)`,
    /// `m::pair(x)`, where no value has that name.
    fn alias_called(&mut self, callee: &Expr) -> Option<TypeId> {
        let id = match &callee.kind {
            ExprKind::Name(n) => {
                if self.lookup(n, callee.span).is_some() {
                    return None;
                }
                self.lookup_type(n)?
            }
            ExprKind::Path(p) => {
                let ns = self.namespaces.iter().find(|ns| ns.name == p.namespace)?;
                if ns.members.iter().any(|(n, _)| *n == p.name) {
                    return None;
                }
                ns.types.iter().find(|(n, _)| *n == p.name)?.1
            }
            _ => return None,
        };
        let alias = matches!(self.out.types[id.0 as usize].body, TypeBody::Alias(_));
        alias.then_some(id)
    }

    /// A call of the alias `id` (§7.1). Of an alias of `int`, `float`, `str`
    /// or `dict` (also through other aliases), it calls that built-in: the
    /// callee is resolved to it, and the caller checks the call like one of
    /// it (true). Of any other, it is a checked cast of its one argument,
    /// resolved here (false). Either way, codegen checks the result against
    /// the alias, and `infer` knows it is one.
    fn alias_call(&mut self, e: &Expr, callee: &Expr, args: &[Arg], id: TypeId) -> bool {
        let shown = match &callee.kind {
            ExprKind::Path(p) => p.to_string(),
            ExprKind::Name(n) => n.clone(),
            _ => unreachable!("only names call an alias"),
        };
        // The editor shows the type under the name.
        self.out.type_names.insert(callee.span, id);
        let ty = self.out.types().named(id);
        let made_by = builtin_name(head(&ty, &self.out.types)).filter(|n| CONVERSIONS.contains(n));
        let builtin = made_by.and_then(|b| self.prelude.iter().find(|(n, _)| n == b));
        let builtin = builtin.map(|(_, g)| *g);
        self.out.alias_calls.insert(
            e.id,
            AliasCall {
                ty: id,
                shown: shown.clone(),
                forwards: builtin.is_some(),
            },
        );
        if let Some(g) = builtin {
            self.out.names.insert(callee.id, Res::Global(g));
            return true;
        }
        // Like an annotation, it gives a lambda its types (S32).
        if let [Arg::Positional(x)] = args {
            self.expect(x, &ty);
        }
        self.args(args, callee.span);
        let def = self.out.type_defs[id.0 as usize].span;
        let help = format!("an alias checks one value, passed by position: `{shown}(x)`");
        for a in args {
            match a {
                Arg::Keyword {
                    name, name_span, ..
                } => self.diags.push(
                    Diagnostic::new(
                        "E0424",
                        format!("`{shown}` has no parameter named `{name}`"),
                        *name_span,
                    )
                    .label("unknown keyword")
                    .with(def, "defined here")
                    .help(help.clone()),
                ),
                Arg::Spread { span, .. } => self.diags.push(
                    Diagnostic::new(
                        "E0205",
                        format!("`{shown}` takes 1 value, not the fields of a record"),
                        *span,
                    )
                    .label("`**` here")
                    .with(def, "defined here")
                    .help(help.clone()),
                ),
                Arg::Positional(_) | Arg::Placeholder(_) => {}
            }
        }
        let given = args
            .iter()
            .filter(|a| matches!(a, Arg::Positional(_)))
            .count();
        if given != 1 && given == args.len() {
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    format!("`{shown}` takes 1 argument but {given} were given"),
                    e.span,
                )
                .label(format!("called with {given} arguments"))
                .with(def, "defined here")
                .help(help),
            );
        }
        false
    }

    /// The signature of a callee that is known by name.
    fn known_sig(&self, callee: &Expr) -> Option<usize> {
        match callee.kind {
            ExprKind::Name(_) | ExprKind::Path(_) => {
                let res = self.out.names.get(&callee.id)?;
                self.out.known.get(&sig_key(*res)).copied()
            }
            _ => None,
        }
    }

    /// The type of the binding that a name refers to. (The callee of a call is
    /// resolved without `expr_at`, so `type_of` does not have it.)
    fn name_type(&self, e: &Expr) -> Option<Type> {
        match self.out.names.get(&e.id)? {
            Res::Global(g) => self.global_types.get(g).cloned(),
            other => self.local_types.get(&other.binding()?).cloned(),
        }
    }

    /// E0205: a call through a function type with the wrong number of
    /// arguments (S32). The value may take more, but only those are declared.
    fn check_count(&mut self, e: &Expr, callee: &Expr, want: usize, args: &[Arg]) {
        let given = args.len();
        if given == want || args.iter().any(|a| !matches!(a, Arg::Positional(_))) {
            return;
        }
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        let d = Diagnostic::new(
            "E0205",
            format!(
                "{} takes {want} argument{} but {given} {} given",
                callee_text(callee),
                plural(want),
                if given == 1 { "was" } else { "were" }
            ),
            e.span,
        )
        .label(format!("called with {given} argument{}", plural(given)));
        let d = self.with_declaration(d, callee);
        self.diags.push(d);
    }

    /// Point at the annotation of the binding that `callee` names.
    fn with_declaration(&self, d: Diagnostic, callee: &Expr) -> Diagnostic {
        let binding = self.out.names.get(&callee.id).and_then(|r| r.binding());
        match binding.map(|b| self.out.locals[b.0 as usize].span) {
            Some(span) => d.with(span, "its type is declared here"),
            None => d,
        }
    }

    /// The constant that the argument `x` is, or that it stands for: `f(1, _)`
    /// passes the 1 through a hidden binding. With the expression written.
    fn constant<'a>(&'a self, x: &'a Expr) -> Option<(Value, &'a Expr)> {
        if let Some(v) = constant_value(x) {
            return Some((v, x));
        }
        let bound = self.out.names.get(&x.id).and_then(|r| r.binding())?;
        self.literals.get(&bound).map(|(v, e)| (v.clone(), e))
    }

    /// E0401, E0404: the arguments of a call through a function type (S32).
    fn check_declared(&mut self, callee: &Expr, params: &[Type], args: &[Arg]) {
        for (i, (a, want)) in args.iter().zip(params).enumerate() {
            let Arg::Positional(x) = a else { return };
            let what = format!("argument {} of {}", i + 1, callee_text(callee));
            let d = match self.constant(x) {
                Some((v, e)) => type_mismatch(&v, e, want, &what, &self.out.types),
                None => self.disjoint(&what, want, x, false),
            };
            if let Some(d) = d {
                let d = self.with_declaration(d, callee);
                self.diags.push(d);
            }
        }
    }

    /// `expect`, with the type of an annotation.
    fn expect_ann(&mut self, e: &Expr, ann: &TypeExpr) {
        let t = self.out.types().lower(ann);
        self.expect(e, &t);
    }

    /// The value of `e` should be a `t`: lambdas in it take their types from
    /// there (S32). Called before `e` is resolved.
    fn expect(&mut self, e: &Expr, t: &Type) {
        let inner = |fits: fn(&Type) -> bool| only_member(t, &self.out.types, fits);
        match &e.kind {
            ExprKind::Lambda(_) | ExprKind::Call { .. } => {
                self.expected.insert(e.id, t.clone());
            }
            ExprKind::Block(items) => {
                if let Some(Item::Expr(x)) = items.last() {
                    self.expect(x, t);
                }
            }
            ExprKind::If {
                then_br, else_br, ..
            } => {
                self.expect(then_br, t);
                self.expect(else_br, t);
            }
            ExprKind::Match(m) => {
                for arm in &m.arms {
                    self.expect(&arm.body, t);
                }
            }
            ExprKind::List(items) => {
                if let Some(Type::List(t)) = inner(|t| matches!(t, Type::List(_))) {
                    items.iter().for_each(|x| self.expect(x, &t));
                }
            }
            ExprKind::Tuple(items) => {
                if let Some(Type::Tuple(ts)) = inner(|t| matches!(t, Type::Tuple(_))) {
                    for (x, t) in items.iter().zip(&ts) {
                        self.expect(x, t);
                    }
                }
            }
            ExprKind::Dict(entries) => {
                if let Some(Type::Dict(_, t)) = inner(|t| matches!(t, Type::Dict(..))) {
                    entries.iter().for_each(|(_, x)| self.expect(x, &t));
                }
            }
            _ => {}
        }
    }

    /// `expect` for the arguments of a call. Built-ins check what their
    /// callbacks return themselves; which member of a family is called is
    /// decided when the call runs.
    fn expect_args(&mut self, sig: &Sig, args: &[Arg]) {
        if sig.native.is_some() || !sig.overloads.is_empty() {
            return;
        }
        let mut positional = sig.params.iter().take(sig.positional);
        for a in args {
            let (p, x) = match a {
                Arg::Positional(x) => (positional.next(), x),
                Arg::Keyword { name, value, .. } => {
                    let mut all = sig.params.iter().chain(&sig.accs);
                    (all.find(|p| p.name == *name), value)
                }
                _ => continue,
            };
            if let Some(ann) = p.and_then(|p| p.ann.as_ref()) {
                self.expect_ann(x, ann);
            }
        }
    }

    /// `ok(x)` where a `T ! E` is expected: `x` should be a `T`.
    fn expect_ok(&mut self, e: &Expr, sig: &Sig, args: &[Arg]) {
        let is_ok = |i: u16| NATIVES[i as usize].name == "ok";
        if !sig.native.is_some_and(is_ok) {
            return;
        }
        let (Some(t), [Arg::Positional(x)]) = (self.expected.remove(&e.id), args) else {
            return;
        };
        let result = only_member(&t, &self.out.types, |t| matches!(t, Type::Result(..)));
        if let Some(Type::Result(t, _)) = result {
            self.expect(x, &t);
        }
    }

    /// The types of a `_` partial: those of its callee, if that is known.
    fn partial_types(&self, l: &Lambda) -> Option<LambdaTypes> {
        let (callee, args) = match &l.body.kind {
            ExprKind::Call { callee, args, .. } => (Some(callee), args),
            ExprKind::MethodCall { args, .. } => (None, args),
            _ => return None,
        };
        // What the call passes as argument `i`.
        let place = |i: usize| match &args[i] {
            Arg::Positional(x) => match &x.kind {
                ExprKind::Name(n) => l.params.iter().position(|p| p.name == *n),
                _ => None,
            },
            _ => None,
        };
        let sig = match callee {
            Some(c) => self.known_sig(c).map(|i| &self.out.sigs[i]),
            None => self
                .out
                .methods
                .get(&l.body.id)
                .and_then(|g| self.out.sig(Res::Global(*g))),
        };
        let mut params = vec![Type::Any; l.params.len()];
        if let Some(sig) = sig {
            let plan = self.out.calls.get(&l.body.id)?;
            let alias = self.out.alias_calls.get(&l.body.id);
            let ret = match (alias, sig.overloads.is_empty()) {
                // The built-in that an alias calls (§7.1).
                (Some(a), _) => self.out.types().named(a.ty),
                (None, true) => self.result_type(sig)?,
                (None, false) => return None,
            };
            let types = match sig.native {
                Some(_) => Types::BUILTIN,
                None => self.out.types(),
            };
            for (k, slot) in plan.slots.iter().enumerate() {
                let Slot::Arg(i) = slot else { continue };
                let ann = sig.params.get(k).and_then(|p| p.ann.as_ref());
                if let (Some(j), Some(ann)) = (place(*i), ann) {
                    params[j] = types.lower(ann);
                }
            }
            return Some(LambdaTypes {
                params,
                ret,
                checked: false,
            });
        }
        let t = self.name_type(callee?)?;
        let Type::Fn(want, ret) = head(&t, &self.out.types) else {
            return None;
        };
        for (i, t) in want.iter().enumerate().take(args.len()) {
            if let Some(j) = place(i) {
                params[j] = t.clone();
            }
        }
        Some(LambdaTypes {
            params,
            ret: (**ret).clone(),
            checked: false,
        })
    }

    /// The signature of the function that `x` is, if `x` names a definition
    /// or is a lambda with declared types (S32).
    fn definition(&self, x: &Expr) -> Option<(FnSig, usize)> {
        let sig = match &x.kind {
            ExprKind::Lambda(l) => {
                let t = self.out.lambda_types.get(&x.id)?;
                let params = l.params.iter().zip(&t.params);
                let sig = FnSig {
                    params: params
                        .map(|(p, t)| {
                            (p.ann.as_ref()).map_or(t.clone(), |a| self.out.types().lower(a))
                        })
                        .collect(),
                    ret: t.ret.clone(),
                    declared: true,
                };
                return Some((sig, l.params.len()));
            }
            ExprKind::Name(_) | ExprKind::Path(_) => &self.out.sigs[self.known_sig(x)?],
            _ => return None,
        };
        // The result of a lambda has no annotation of its own.
        if !sig.overloads.is_empty() || sig.record.is_some() {
            return None;
        }
        let types = match sig.native {
            Some(_) => Types::BUILTIN,
            None => self.out.types(),
        };
        let param = |p: &SigParam| p.ann.as_ref().map_or(Type::Any, |t| types.lower(t));
        let fn_sig = FnSig {
            params: sig.params.iter().map(param).collect(),
            ret: self.result_type(sig)?,
            declared: true,
        };
        let required = sig.params.iter().filter(|p| !p.has_default).count();
        Some((fn_sig, required))
    }

    /// Whether `x` is a function that does not fit a function type; its
    /// signature as a type.
    fn wrong_function(&self, want: &Type, x: &Expr) -> Option<Type> {
        let want = only_member(want, &self.out.types, |t| matches!(t, Type::Fn(..)))?;
        let Type::Fn(params, ret) = &want else {
            return None;
        };
        let (sig, required) = self.definition(x)?;
        let count = (required..=sig.params.len()).contains(&params.len());
        if count && fn_fits(params, ret, &sig, &self.out.types) {
            return None;
        }
        Some(sig.as_type(if count { params.len() } else { required }))
    }

    /// E0404, if `x` has no value in common with `want`: by its kind, or, for
    /// a list, tuple or dict literal, by one of its entries (`misfit`).
    fn disjoint(&self, what: &str, want: &Type, x: &Expr, native: bool) -> Option<Diagnostic> {
        if let Some(d) = self.generic_call(want, x, native) {
            return Some(d);
        }
        let table = &self.out.types[..];
        let wrong = self.wrong_function(want, x);
        let t = match &wrong {
            Some(t) => t,
            None => self.type_of(x)?,
        };
        // A built-in takes a class for what it wraps.
        let got = match native {
            true => unwrapped(t, table),
            false => t.clone(),
        };
        if wrong.is_none() && !Kinds::of(want, table).disjoint(&Kinds::of(&got, table)) {
            // The header of a built-in says what it takes on the outside
            // only: it checks its own arguments (R0206).
            if native {
                return None;
            }
            let m = self.misfit(want, x)?;
            if !m.path.is_empty() {
                return Some(entry_misfit(what, x, m));
            }
        }
        let d = Diagnostic::new("E0404", format!("{what}: expected {want}, got {t}"), x.span)
            .label(format!("this is {t}"));
        Some(match (want, head(&got, table)) {
            (Type::Float, Type::Int) => d.help("annotations never convert; use float(x)"),
            (_, Type::Result(..)) => d.help("this is a result; handle it with `?`"),
            _ => d,
        })
    }

    /// E0404 in the arguments of `x`, if it is a call of a generic fn whose
    /// result must be a `want` (S20): its type variables are what `want` makes
    /// them (`dict<K, V>` as a `dict<str, bool>`), and each argument must have
    /// a value in common with its parameter with them put in. Not if a
    /// built-in takes the result (`native`): it may call a method of it
    /// (S36), or take a class for what it wraps.
    fn generic_call(&self, want: &Type, x: &Expr, native: bool) -> Option<Diagnostic> {
        let ExprKind::Call { callee, args, .. } = &x.kind else {
            return None;
        };
        if native {
            return None;
        }
        let sig = &self.out.sigs[self.known_sig(callee)?];
        // (Not a family, nor a constructor: a record or class.)
        let generic = sig.overloads.is_empty() && sig.makes.is_none();
        let (Some(ret), Some(plan)) = (&sig.ret_ann, self.out.calls.get(&x.id)) else {
            return None;
        };
        if !generic || sig.type_params.is_empty() {
            return None;
        }
        let types = match sig.native {
            Some(_) => Types::BUILTIN,
            None => self.out.types(),
        };
        let table = &self.out.types[..];
        let vars: Vec<Rc<str>> = sig.type_params.iter().map(|v| v.as_str().into()).collect();
        // `any`, or a type variable of the fn around the call, says nothing.
        let bound: Vec<Option<Type>> = bind_vars(&types.lower(ret), want, &vars, table)
            .into_iter()
            .map(|t| t.filter(|t| !t.accepts_all()))
            .collect();
        if bound.iter().all(Option::is_none) {
            return None;
        }
        let found: Vec<String> = (vars.iter().zip(&bound))
            .filter_map(|(v, t)| Some(format!("{v} = {}", t.as_ref()?)))
            .collect();
        let put: Vec<Type> = (vars.iter().zip(&bound))
            .map(|(v, t)| t.clone().unwrap_or_else(|| Type::Var(v.clone())))
            .collect();
        let name = match &callee.kind {
            ExprKind::Path(p) => p.to_string(),
            ExprKind::Name(n) => n.clone(),
            _ => sig.name.clone(),
        };
        let inner = sig.native.is_some();
        for (p, slot) in sig.params.iter().zip(&plan.slots) {
            let (Some(ann), Slot::Arg(i)) = (&p.ann, slot) else {
                continue;
            };
            let (Arg::Positional(a) | Arg::Keyword { value: a, .. }) = &args[*i] else {
                continue;
            };
            let declared = types.lower(ann);
            let param = substitute(&declared, &vars, &put);
            // Nothing new; a callback, whose types are not always known; or
            // reported already, by the check of the call itself.
            let what = format!("parameter {} of {name}", p.name);
            if param == declared
                || mentions_function(&param, table, 4)
                || self.hooked(sig, p, a)
                || self.disjoint(&what, &declared, a, inner).is_some()
            {
                continue;
            }
            // A built-in takes a class for what it wraps, but not where the
            // value itself is what it gives back (`ok(json(d))` for a
            // `json ! err`: `T` must be a `json`).
            let unwrap = inner && !matches!(declared, Type::Var(_));
            let d = (self.disjoint(&what, &param, a, unwrap))
                .or_else(|| self.literal_never(&what, &param, a));
            if let Some(d) = d {
                let shown = match head(want, table) {
                    t if t == want => want.to_string(),
                    t => format!("{want} ({t})"),
                };
                let from = format!(
                    "{}: inferred from the expected type {shown}",
                    found.join(", ")
                );
                return Some(d.with(callee.span, from));
            }
        }
        None
    }

    /// E0404 if an entry of `x`, a list, dict or tuple literal, can never be
    /// one of a `want` (`misfit`). Also for a built-in's argument: the types
    /// here come from the expected type, not from its header.
    fn literal_never(&self, what: &str, want: &Type, x: &Expr) -> Option<Diagnostic> {
        // (The kind of anything else is checked by `disjoint`.)
        if !matches!(
            x.kind,
            ExprKind::List(_) | ExprKind::Tuple(_) | ExprKind::Dict(_)
        ) {
            return None;
        }
        let m = self.misfit(want, x)?;
        if !m.path.is_empty() {
            return Some(entry_misfit(what, x, m));
        }
        let t = &m.got;
        let d = Diagnostic::new("E0404", format!("{what}: expected {want}, got {t}"), x.span);
        Some(d.label(format!("this is {t}")))
    }

    /// Where the value of `x` can never be a `want`, as the run-time check
    /// (M10) would find it: `x` as a whole, by its kind, or an entry of a
    /// list, tuple or dict literal against the type of its elements, keys or
    /// values. Only what is certain: an empty literal fits every list or
    /// dict, an unknown type everything, a union if one member may fit.
    fn misfit<'e>(&self, want: &Type, x: &'e Expr) -> Option<Misfit<'e>> {
        let table = &self.out.types[..];
        let all = |want: &Type, x: &'e Expr| -> Option<Misfit<'e>> {
            Some(Misfit {
                path: Vec::new(),
                entry: x,
                want: want.clone(),
                got: self.type_of(x)?.clone(),
            })
        };
        let by_kind = |want: &Type, x: &'e Expr| {
            let got = self.type_of(x)?;
            let never = Kinds::of(want, table).disjoint(&Kinds::of(got, table));
            if never { all(want, x) } else { None }
        };
        match (&x.kind, head(want, table)) {
            (_, Type::Union(ts)) => {
                let mut inside = Vec::new();
                for t in ts {
                    let m = self.misfit(t, x)?;
                    if !m.path.is_empty() {
                        inside.push(m);
                    }
                }
                // As at run time: if only one member fits `x` from the
                // outside (`list<int>` in `list<int> | none`), what is wrong
                // inside it.
                match inside.len() {
                    1 => inside.pop(),
                    _ => all(want, x),
                }
            }
            (ExprKind::List(items), Type::List(t)) => {
                let mut items = items.iter().enumerate();
                items.find_map(|(i, x)| Some(self.misfit(t, x)?.inside(Step::Index(i))))
            }
            // `tuple`, in the header of a built-in, is any tuple.
            (ExprKind::Tuple(items), Type::Tuple(ts)) if !ts.is_empty() => {
                if items.len() != ts.len() {
                    return all(want, x);
                }
                let mut pairs = items.iter().zip(ts).enumerate();
                pairs.find_map(|(i, (x, t))| Some(self.misfit(t, x)?.inside(Step::Index(i))))
            }
            (ExprKind::Dict(entries), Type::Dict(kt, vt)) => {
                for (i, (k, v)) in entries.iter().enumerate() {
                    if let Some(m) = by_kind(kt, k) {
                        return Some(m.inside(Step::Key));
                    }
                    // A later equal key replaces the value: unless both are
                    // literals, they may be equal.
                    let replaced = entries[i + 1..].iter().any(|(later, _)| {
                        let both = constant_value(k).zip(constant_value(later));
                        both.is_none_or(|(a, b)| a == b)
                    });
                    if replaced {
                        continue;
                    }
                    if let Some(m) = self.misfit(vt, v) {
                        return Some(m.inside(Step::Entry(key_text(k))));
                    }
                }
                None
            }
            _ => by_kind(want, x),
        }
    }

    /// E0401, E0404: the value of `e` must be a `want`, the type of the
    /// annotation at `ann` (M10). Each result of an `if`, a `match` or a
    /// block is checked on its own. `what`: the subject, as in R0204
    /// messages (`binding x`, `return value of f`). `literal`: whether a
    /// literal `e` is checked here; `codegen.rs` checks the literal
    /// initialiser of a `let` and a literal default itself.
    fn value_fits(&mut self, what: &str, want: &Type, ann: Option<Span>, e: &Expr, literal: bool) {
        if want.accepts_all() {
            return;
        }
        let mut found = Vec::new();
        results(e, &mut found);
        for x in found {
            if self.never_returns(x) {
                continue;
            }
            let d = match constant_value(x) {
                Some(_) if !literal && std::ptr::eq(x, e) => continue,
                Some(v) => type_mismatch(&v, x, want, what, &self.out.types),
                None => self.disjoint(what, want, x, false),
            };
            let Some(mut d) = d else { continue };
            // As in R0204: no auto-wrap in `ok` (Q29).
            let result = |t: &Type| matches!(t, Type::Result(..));
            let wrapped = self
                .type_of(x)
                .is_some_and(|t| result(head(t, &self.out.types)));
            if !wrapped && may_be(head(want, &self.out.types), result) {
                d = d.help("wrap the value in ok(...)");
            }
            self.diags.push(match ann {
                Some(span) => d.with(span, "annotation"),
                None => d,
            });
        }
    }

    /// E0401, E0404: the defaults of `params` (`what`: parameter, field or
    /// accumulator; of `shown`), which are resolved. A literal default is
    /// checked by `codegen.rs`.
    fn defaults_fit(&mut self, params: &[Param], what: &str, shown: &str) {
        for p in params {
            if let (Some(ann), Some(default)) = (&p.ann, &p.default) {
                let want = self.out.types().lower(ann);
                let what = format!("{what} {} of {shown}", p.name);
                self.value_fits(&what, &want, Some(ann.span), default, false);
            }
        }
    }

    /// Whether `x` is a call that ends the program (`env::exit`): what it
    /// would return does not matter.
    fn never_returns(&self, x: &Expr) -> bool {
        let ExprKind::Call { callee, .. } = &x.kind else {
            return false;
        };
        let g = match (&callee.kind, self.out.names.get(&callee.id)) {
            (ExprKind::Builtin(i), _) => GlobalId(u32::from(*i)),
            (_, Some(Res::Global(g))) => *g,
            _ => return false,
        };
        match self.out.globals.get(g.0 as usize).map(|g| &g.slot) {
            Some(GlobalSlot::Native(i)) => NATIVES[*i as usize].name == "env::exit",
            _ => false,
        }
    }

    /// What its own calls need to know about fn `d` (S31). The members of an
    /// overload family have none: their name is that of the dispatcher.
    fn own_fn(&self, d: &FnDef) -> Option<OwnFn> {
        let res = self.out.lets.get(&d.id).copied().flatten()?;
        let sig = self.out.sig(res)?;
        sig.overloads.is_empty().then(|| OwnFn {
            key: sig_key(res),
            tail: d.tail.is_some(),
        })
    }

    /// Record call `e` of `key` if it is an own call (S31): the callee is a fn
    /// around it. E0801 if it must be a tail call and is none.
    fn own_call(&mut self, e: &Expr, key: SigKey, args: &[Arg]) -> Option<Own> {
        let is_own = |f: &FnScope| f.own.as_ref().is_some_and(|o| o.key == key);
        let level = self.funcs.iter().rposition(is_own)?;
        let inner = self.funcs.get(level + 1).map(|f| f.what);
        let own = Own {
            call: OwnCall {
                tail: inner.is_none() && matches!(self.pos, Pos::Tail),
                nested: inner.is_some(),
            },
            inner,
            reported: false,
        };
        self.out.own_calls.insert(e.id, own.call);
        if own.call.tail || !self.funcs[level].own.as_ref().is_some_and(|o| o.tail) {
            return Some(own);
        }
        let name = self.out.sigs[*self.out.known.get(&key)?].name.clone();
        let d = Diagnostic::new(
            "E0801",
            format!("`{name}` is `@tail`, but this call is not the last thing it does"),
            e.span,
        );
        let d = self.not_tail(d, inner, &name);
        let how = match self.pos {
            Pos::Used(used) if inner.is_none() => used.how,
            _ => How::Other,
        };
        self.diags.push(match how {
            How::Operand(op) => {
                // The new value is the author's: moving `n * …` into the call
                // is right only for associative operations.
                let start = if op == BinOp::Mul { "1" } else { "…" };
                let call = short_call(&name, e, args, "r=…");
                d.help(format!(
                    "carry the rest in an accumulator: `@acc(r = {start})`, then `{call}`"
                ))
            }
            How::Try => d.help(format!(
                "drop the `?`: the result of `{name}` can be returned as it is"
            )),
            How::BeforeBody | How::Other => {
                d.help("make the call the last thing the fn does, or remove `@tail`")
            }
        });
        Some(Own {
            reported: true,
            ..own
        })
    }

    /// Say in `d` why the own call being resolved is no tail call.
    fn not_tail(&self, d: Diagnostic, inner: Option<&str>, name: &str) -> Diagnostic {
        match (inner, self.pos) {
            (Some(what), _) => d.label(format!(
                "a call inside a {what} is no tail call of `{name}`"
            )),
            (None, Pos::Used(used)) => {
                let d = d.label(used.why);
                match used.by {
                    Some((span, text)) => d.with(span, text),
                    None => d,
                }
            }
            (None, Pos::Tail) => d,
        }
    }

    /// E0802: an own call that is no tail call, and leaves out accumulators
    /// (S31): to carry on and to start over would both make sense.
    fn not_all_named(&mut self, e: &Expr, sig: &Sig, missing: &[&str], inner: Option<&str>) {
        let quoted: Vec<String> = missing.iter().map(|n| format!("`{n}`")).collect();
        let (last, rest) = quoted.split_last().expect("one is missing");
        let list = match rest {
            [] => format!("the accumulator {last}"),
            _ => format!("the accumulators {} and {last}", rest.join(", ")),
        };
        let carry: Vec<String> = missing.iter().map(|n| format!("{n}={n}")).collect();
        let d = Diagnostic::new(
            "E0802",
            format!("this call of `{}` must name {list}", sig.name),
            e.span,
        );
        let d = self.not_tail(d, inner, &sig.name);
        self.diags.push(match self.pos {
            Pos::Used(u) if u.how == How::BeforeBody && inner.is_none() => {
                d.help("pass start values")
            }
            _ => d.help(format!(
                "only a tail call keeps what it does not name: write `{}` to carry on, or start values to start over",
                carry.join(", ")
            )),
        });
    }

    /// E0009: `**` in a call of something else than a constructor.
    fn no_spread(&mut self, args: &[Arg]) -> bool {
        let spread = args.iter().find_map(|a| match a {
            Arg::Spread { span, .. } => Some(*span),
            _ => None,
        });
        if let Some(span) = spread {
            self.diags.push(
                Diagnostic::new("E0009", "`**` is not supported here yet", span)
                    .label("only the constructor of a record takes `**`"),
            );
        }
        spread.is_none()
    }

    /// Match the arguments of a constructor call against the fields (S17):
    /// an optional `**d` first, then fields by name. Reports E0704, E0425;
    /// `None` on error.
    fn plan_record(&mut self, e: &Expr, sig: &Sig, id: TypeId, args: &[Arg]) -> Option<CallPlan> {
        let errors = self.diags.len();
        let mut slots: Vec<Option<usize>> = vec![None; sig.params.len()];
        let mut spread = None;
        let mut positional = false;
        let required: Vec<&str> = sig
            .params
            .iter()
            .filter(|p| !p.has_default)
            .map(|p| p.name.as_str())
            .collect();
        for (j, a) in args.iter().enumerate() {
            match a {
                Arg::Positional(_) if positional => {}
                Arg::Positional(x) => {
                    positional = true;
                    let shown = match &required[..] {
                        [] => "name=…".to_string(),
                        names => names
                            .iter()
                            .map(|n| format!("{n}=…"))
                            .collect::<Vec<_>>()
                            .join(", "),
                    };
                    self.diags.push(
                        Diagnostic::new(
                            "E0704",
                            format!("the fields of `{}` are passed by name", sig.name),
                            x.span,
                        )
                        .label("passed by position")
                        .help(format!("write `{}({shown})`", sig.name)),
                    );
                }
                Arg::Keyword {
                    name, name_span, ..
                } => match sig.params.iter().position(|p| p.name == *name) {
                    None => self.no_such_field(sig, name, *name_span),
                    Some(k) => match slots[k] {
                        Some(first) => {
                            self.diags.push(
                                Diagnostic::new(
                                    "E0425",
                                    format!("field `{name}` is given twice"),
                                    *name_span,
                                )
                                .label("second time")
                                .with(arg_span(&args[first]), "first time"),
                            );
                        }
                        None => slots[k] = Some(j),
                    },
                },
                Arg::Spread { span, .. } => {
                    let d = match spread {
                        Some(_) => Diagnostic::new("E0704", "only one `**` is allowed", *span)
                            .label("second one"),
                        None if j > 0 => Diagnostic::new("E0704", "`**` comes first", *span)
                            .label("after other fields")
                            .help("the fields after `**` replace those of the record"),
                        None => {
                            spread = Some((j, id));
                            self.spread_fits(sig, id, a);
                            continue;
                        }
                    };
                    self.diags.push(d);
                    spread = spread.or(Some((j, id)));
                }
                Arg::Placeholder(_) => unreachable!("placeholders are removed by desugar.rs"),
            }
        }
        let missing: Vec<String> = sig
            .params
            .iter()
            .zip(&slots)
            .filter(|(p, slot)| !p.has_default && slot.is_none())
            .map(|(p, _)| format!("`{}`", p.name))
            .collect();
        if spread.is_none() && !positional && !missing.is_empty() {
            let s = if missing.len() == 1 { "" } else { "s" };
            let mut d = Diagnostic::new(
                "E0704",
                format!("`{}` needs the field{s} {}", sig.name, missing.join(", ")),
                e.span,
            )
            .label(format!("missing {}", missing.join(", ")));
            if let Some(def) = sig.def {
                d = d.with(def, "defined here");
            }
            self.diags.push(d);
        }
        if self.diags.len() > errors {
            return None;
        }
        self.check_args(sig, &[], &slots, args);
        let slot = |s: Option<usize>| match (s, spread) {
            (Some(i), _) => Slot::Arg(i),
            (None, Some(_)) => Slot::Spread,
            (None, None) => Slot::Missing,
        };
        Some(CallPlan {
            slots: slots.into_iter().map(slot).collect(),
            spread,
            accs: 0,
        })
    }

    /// E0404: `**d`, and `d` is never of type `id`.
    fn spread_fits(&mut self, sig: &Sig, id: TypeId, spread: &Arg) {
        let Arg::Spread { span, value } = spread else {
            return;
        };
        let Some(t) = self.type_of(value) else { return };
        let table = &self.out.types[..];
        let want = self.out.types().named(id);
        if Kinds::of(&want, table).disjoint(&Kinds::of(t, table)) {
            let d = Diagnostic::new(
                "E0404",
                format!("`**` in {}(…): expected {want}, got {t}", sig.name),
                *span,
            )
            .label(format!("this is {t}"));
            self.diags.push(d);
        }
    }

    /// E0704: an unknown field in a constructor call.
    fn no_such_field(&mut self, sig: &Sig, name: &str, span: Span) {
        let names: Vec<&str> = sig.params.iter().map(|p| p.name.as_str()).collect();
        let mut d = Diagnostic::new(
            "E0704",
            format!("`{}` has no field `{name}`", sig.name),
            span,
        )
        .label("unknown field");
        if let Some(def) = sig.def {
            d = d.with(def, "defined here");
        }
        self.diags.push(match suggest(name, &names) {
            Some(s) => d.help(format!("did you mean `{s}`?")),
            None => d.help(format!("the fields are: {}", names.join(", "))),
        });
    }

    /// E0704: a constructor that is not called. Its arguments have names, so
    /// nothing could call it as a value.
    fn no_constructor_value(&mut self, e: &Expr, name: &str) {
        let Some(Res::Global(g)) = self.out.names.get(&e.id).copied() else {
            return;
        };
        if self
            .out
            .sig(Res::Global(g))
            .is_none_or(|s| s.record.is_none())
        {
            return;
        }
        let field = self
            .out
            .sig(Res::Global(g))
            .and_then(|s| s.params.first())
            .map_or("", |p| &p.name)
            .to_string();
        self.diags.push(
            Diagnostic::new("E0704", format!("`{name}` is a type, not a value"), e.span)
                .label("a constructor can only be called")
                .help(format!(
                    "name its fields: `{name}({field}=…)`, or as a function `x => {name}({field}=x)`"
                )),
        );
    }

    /// Whether the name at node `id` refers to the import `name`.
    fn is_imported(&self, name: &str, id: NodeId) -> bool {
        self.imported
            .iter()
            .any(|i| i.name == name && self.out.names.get(&id) == Some(&Res::Global(i.global)))
    }

    /// Match `args` against a signature (S19): positional arguments
    /// fill the required parameters in order, keyword arguments name the
    /// defaulted ones. Reports E0205, E0421, E0424, E0425; `None` on error.
    /// An own call (`own`) may also name the accumulators; E0802 if it is no
    /// tail call and does not name them all.
    fn plan_call(
        &mut self,
        e: &Expr,
        sig: Sig,
        args: &[Arg],
        own: Option<Own>,
    ) -> Option<CallPlan> {
        if !self.no_spread(args) {
            return None;
        }
        let required = sig.params.iter().filter(|p| !p.has_default).count();
        let accs = match own {
            Some(_) => &sig.accs[..],
            None => &[],
        };
        // The accumulators follow the parameters.
        let all = || sig.params.iter().chain(accs);
        let mut slots: Vec<Option<usize>> = vec![None; all().count()];
        let mut positional = 0;
        // Required parameters wrongly passed by name (E0424) still count as
        // supplied, so the same mistake is not also reported as E0205.
        let mut named_required = 0;
        let mut ok = true;
        for (j, a) in args.iter().enumerate() {
            match a {
                Arg::Positional(x) => {
                    positional += 1;
                    let k = positional - 1;
                    if k >= sig.positional && k < sig.params.len() {
                        let name = &sig.params[k].name;
                        self.diags.push(
                            Diagnostic::new(
                                "E0421",
                                format!("`{name}` has a default and must be passed by name"),
                                x.span,
                            )
                            .label(format!("passed by position as parameter {}", k + 1))
                            .help(format!(
                                "write `{name}=…`: parameters with a default are keyword-only"
                            )),
                        );
                        ok = false;
                    } else if k < sig.params.len() {
                        slots[k] = Some(j);
                    }
                }
                Arg::Keyword {
                    name, name_span, ..
                } => match all().position(|p| p.name == *name) {
                    None => {
                        let names: Vec<&str> = all()
                            .filter(|p| p.has_default)
                            .map(|p| p.name.as_str())
                            .collect();
                        let mut d = Diagnostic::new(
                            "E0424",
                            format!("`{}` has no parameter named `{name}`", sig.name),
                            *name_span,
                        )
                        .label("unknown keyword");
                        if let Some(def) = sig.def {
                            d = d.with(def, "defined here");
                        }
                        d = match suggest(name, &names) {
                            _ if sig.accs.iter().any(|a| a.name == *name) => d.help(format!(
                                "`{name}` is an accumulator of `{0}`; only `{0}` sets it",
                                sig.name
                            )),
                            Some(s) => d.help(format!("did you mean `{s}`?")),
                            None if names.is_empty() => {
                                d.help(format!("`{}` takes no keyword arguments", sig.name))
                            }
                            None => {
                                d.help(format!("the keyword parameters are: {}", names.join(", ")))
                            }
                        };
                        self.diags.push(d);
                        ok = false;
                    }
                    Some(k) if k < sig.positional => {
                        named_required += 1;
                        self.diags.push(
                            Diagnostic::new(
                                "E0424",
                                format!("`{name}` is a required parameter of `{}`", sig.name),
                                *name_span,
                            )
                            .label("passed by name")
                            .help(format!(
                                "pass `{name}` by position; only parameters with a default are passed by name"
                            )),
                        );
                        ok = false;
                    }
                    Some(k) if slots[k].is_some() => {
                        self.diags.push(
                            Diagnostic::new(
                                "E0425",
                                format!("keyword argument `{name}` is given twice"),
                                *name_span,
                            )
                            .label("second time")
                            .with(arg_span(&args[slots[k].unwrap_or(0)]), "first time"),
                        );
                        ok = false;
                    }
                    Some(k) => slots[k] = Some(j),
                },
                Arg::Placeholder(_) | Arg::Spread { .. } => {
                    unreachable!("removed by desugar.rs, or checked above")
                }
            }
        }
        let supplied = positional + named_required;
        if supplied < required || positional > sig.params.len() {
            self.wrong_count(e, &sig, required, positional, accs);
            return None;
        }
        if !ok {
            return None;
        }
        let arity = sig.params.len();
        if let Some(own) = own.filter(|own| !own.call.tail && !own.reported) {
            let missing: Vec<&str> = all()
                .zip(&slots)
                .skip(arity)
                .filter(|(_, s)| s.is_none())
                .map(|(a, _)| a.name.as_str())
                .collect();
            if !missing.is_empty() {
                self.not_all_named(e, &sig, &missing, own.inner);
                return None;
            }
        }
        self.check_args(&sig, accs, &slots, args);
        // Trailing omitted parameters are padded by the VM.
        while accs.is_empty() && slots.last() == Some(&None) {
            slots.pop();
        }
        let omitted = |k: usize| match k < arity {
            true => Slot::Missing,
            false => Slot::Keep,
        };
        Some(CallPlan {
            slots: slots
                .into_iter()
                .enumerate()
                .map(|(k, s)| s.map_or(omitted(k), Slot::Arg))
                .collect(),
            spread: None,
            accs: accs.len(),
        })
    }

    /// E0401: literal arguments that do not match their parameter's type.
    /// The run-time check stays, for all other values.
    fn check_args(&mut self, sig: &Sig, accs: &[SigParam], slots: &[Option<usize>], args: &[Arg]) {
        for (k, (p, slot)) in sig.params.iter().chain(accs).zip(slots).enumerate() {
            let noun = match sig.record {
                _ if k >= sig.params.len() => "accumulator",
                Some(_) => "field",
                None => "parameter",
            };
            let (Some(ann), Some(i)) = (&p.ann, slot) else {
                continue;
            };
            let (Arg::Positional(x) | Arg::Keyword { value: x, .. }) = &args[*i] else {
                continue;
            };
            let Some((v, e)) = self.constant(x) else {
                self.never_fits(sig, noun, p, ann, x);
                continue;
            };
            let what = format!("{noun} {} of {}", p.name, sig.name);
            let types = match sig.native {
                Some(_) => Types::BUILTIN,
                None => self.out.types(),
            };
            if let Some(d) = literal_mismatch(&v, e, ann, &what, types) {
                // A built-in's annotation is not in any source file.
                self.diags.push(match sig.native {
                    Some(_) => d,
                    None => d.with(ann.span, "annotation"),
                });
            }
        }
    }

    /// E0404: an argument whose type is known, and has no value in common with
    /// the type of the parameter.
    fn never_fits(&mut self, sig: &Sig, noun: &str, p: &SigParam, ann: &TypeExpr, x: &Expr) {
        if self.hooked(sig, p, x) {
            return;
        }
        let what = format!("{noun} {} of {}", p.name, sig.name);
        let native = sig.native.is_some();
        let want = match native {
            true => Types::BUILTIN.lower(ann),
            false => self.out.types().lower(ann),
        };
        if let Some(d) = self.disjoint(&what, &want, x, native) {
            self.diags.push(match native {
                true => d,
                false => d.with(ann.span, "annotation"),
            });
        }
    }

    /// Whether built-in `sig` calls a method of argument `x` for parameter `p`
    /// instead: `len(x)` calls a method `len`, `map(x, f)` one called `iter`
    /// (S36).
    fn hooked(&self, sig: &Sig, p: &SigParam, x: &Expr) -> bool {
        let first = sig.params.first().is_some_and(|q| std::ptr::eq(p, q));
        let (Some(i), Some(t)) = (sig.native.filter(|_| first), self.type_of(x)) else {
            return false;
        };
        let hooks = hooks_of(NATIVES[i as usize].name);
        hooks.iter().any(|h| self.has_own_method(t, h))
    }

    /// E0205: wrong number of positional arguments to a known callee.
    /// `accs`: the accumulators that the call may name.
    fn wrong_count(&mut self, e: &Expr, sig: &Sig, want: usize, given: usize, accs: &[SigParam]) {
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        let what = if want == sig.params.len() || sig.positional == sig.params.len() {
            "argument"
        } else {
            "positional argument"
        };
        // `range` takes 1 to 2 arguments (Q26).
        let takes = if sig.positional > want {
            format!("{want} to {} {what}s", sig.positional)
        } else {
            format!("{want} {what}{}", plural(want))
        };
        let mut d = Diagnostic::new(
            "E0205",
            format!(
                "`{}` takes {takes} but {given} {} given",
                sig.name,
                if given == 1 { "was" } else { "were" }
            ),
            e.span,
        )
        .label(format!("called with {given} {what}{}", plural(given)));
        if let Some(def) = sig.def {
            d = d.with(def, "defined here");
        }
        if given < want {
            let shown: Vec<&str> = sig.params[..want]
                .iter()
                .enumerate()
                .map(|(j, p)| if j < given { p.name.as_str() } else { "_" })
                .collect();
            d = d.help(format!(
                "to fix only some arguments, use a partial: `{}({})`",
                sig.name,
                shown.join(", ")
            ));
        } else if !accs.is_empty() {
            let names: Vec<String> = accs.iter().map(|a| format!("`{}=…`", a.name)).collect();
            d = d.help(format!(
                "accumulators are passed by name: {}",
                names.join(", ")
            ));
        }
        self.diags.push(d);
    }

    fn name(&mut self, e: &Expr, name: &str) {
        if name == "_" {
            self.diags.push(
                Diagnostic::new("E0206", "`_` is not a value", e.span)
                    .label("`_` cannot be read")
                    .help("`_` discards a value (`let _ = …`) or stands for a missing argument in a call (`f(a, _)`); it is not a variable"),
            );
            return;
        }
        match self.lookup(name, e.span) {
            Some(res) => {
                self.out.names.insert(e.id, res);
                // Names made up by `desugar.rs` (`$a0`) are not user uses.
                if !name.starts_with('$') {
                    self.out.uses.push(Use {
                        span: e.span,
                        name: name.to_string(),
                        res,
                    });
                }
            }
            None if name == SELF => self.diags.push(
                Diagnostic::new("E0702", "`self` outside of a method", e.span)
                    .label("there is no receiver here")
                    .help("`self` is the value before `->`, inside a `fn` of a `def` block"),
            ),
            None => self.undefined(e.span, name),
        }
    }

    /// `namespace::name` as a value (S26).
    fn path(&mut self, e: &Expr, p: &Path) {
        let Some(ns) = self.namespace(p) else { return };
        let Some((_, g)) = ns.members.iter().find(|(n, _)| *n == p.name) else {
            let prefix = format!("{}::", p.namespace);
            if let Some(&(_, id)) = ns.types.iter().find(|(n, _)| *n == p.name) {
                let d = Diagnostic::new("E0503", format!("`{p}` is a type, not a value"), e.span)
                    .label("used as a value");
                self.diags.push(self.alias_help(d, id, &p.to_string()));
                return;
            }
            let exports = Exports {
                name: ns.name,
                public: ns.members,
                types: ns.types,
                private: ns.private,
            };
            let d = match ns.import {
                None if native_method(&p.namespace, &p.name).is_some() => Diagnostic::new(
                    "E0503",
                    format!("`{}` has no `{}`", p.namespace, p.name),
                    p.name_span,
                )
                .label("not found")
                .help(format!("`{0}` is a method: write `x->{0}(…)`", p.name)),
                None if exports.public.is_empty() => Diagnostic::new(
                    "E0503",
                    format!("`{}` has no `{}`", p.namespace, p.name),
                    p.name_span,
                )
                .label("not found")
                .help(format!("nothing is defined under `{prefix}` yet")),
                _ => not_exported(&p.namespace, &prefix, &p.name, p.name_span, &exports),
            };
            self.diags.push(d);
            return;
        };
        let res = Res::Global(*g);
        self.out.names.insert(e.id, res);
        self.out.uses.push(Use {
            span: e.span,
            name: p.to_string(),
            res,
        });
    }

    /// The namespace a path names; E0507 if there is none.
    fn namespace(&mut self, p: &Path) -> Option<Namespace> {
        if let Some(ns) = self.namespaces.iter().find(|ns| ns.name == p.namespace) {
            return Some(ns.clone());
        }
        let names: Vec<&str> = self.namespaces.iter().map(|ns| ns.name.as_str()).collect();
        let mut d = Diagnostic::new(
            "E0507",
            format!("`{}` is not a module or a built-in type", p.namespace),
            p.namespace_span,
        )
        .label("not found");
        if native_modules().contains(&p.namespace.as_str()) {
            d = d.help(format!(
                "add `import {}` at the top of the file",
                p.namespace
            ));
        } else if let Some(s) = suggest(&p.namespace, &names) {
            d = d.help(format!("did you mean `{s}::{}`?", p.name));
        } else if self.lookup(&p.namespace, p.namespace_span).is_some() {
            d = d.help(format!(
                "`{}` is a value; only modules and types can stand before `::`",
                p.namespace
            ));
        }
        self.diags.push(d);
        None
    }

    /// Find what `name` refers to here (order: see the module docs). `span`
    /// is the use, for the capture-limit error.
    fn lookup(&mut self, name: &str, span: Span) -> Option<Res> {
        if let Some(r) = self.lookup_in(self.funcs.len() - 1, name, span) {
            return Some(r);
        }
        let visible = self.visible_lets();
        let global = self.all_lets[..visible]
            .iter()
            .rev()
            .find(|(n, _, _)| n == name)
            .map(|(_, _, g)| *g)
            .or_else(|| self.items.iter().find(|(n, _)| n == name).map(|(_, g)| *g))
            .or_else(|| {
                let import = self.imported.iter().find(|i| i.name == name);
                import.map(|i| i.global)
            })
            .or_else(|| {
                self.prelude
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, g)| *g)
            });
        if let Some(g) = global {
            return Some(Res::Global(g));
        }
        // Forward reference from a fn body to a later top-level `let`.
        if self.fn_ctx.is_some() {
            return self.all_lets[visible..]
                .iter()
                .find(|(n, _, _)| n == name)
                .map(|(_, _, g)| Res::Global(*g));
        }
        None
    }

    /// Look `name` up among the locals of `funcs[level]`, then of the
    /// functions around it. A local of an enclosing function is captured by
    /// every function in between (Lua `singlevar`).
    fn lookup_in(&mut self, level: usize, name: &str, span: Span) -> Option<Res> {
        let f = &self.funcs[level];
        // RUST: `find_map` returns the first `Some` produced by the closure.
        let local = f.scopes.iter().rev().find_map(|s| {
            s.names
                .iter()
                .rev()
                .find(|(n, _)| n == name)
                .map(|(_, b)| *b)
        });
        if let Some(b) = local {
            return Some(Res::Local(b));
        }
        if let Some((n, b)) = &f.self_name {
            if n == name {
                return Some(Res::SelfRef(*b));
            }
        }
        if level == 0 {
            return None;
        }
        let (binding, from) = match self.lookup_in(level - 1, name, span)? {
            Res::Local(b) => (b, CaptureFrom::Local(b)),
            Res::Upvalue { binding, index } => (binding, CaptureFrom::Upvalue(index)),
            Res::SelfRef(b) => (b, CaptureFrom::SelfFn),
            Res::Global(_) => unreachable!("lookup_in only finds locals"),
        };
        let captures = &mut self.funcs[level].captures;
        let index = match captures.iter().position(|c| c.binding == binding) {
            Some(i) => i,
            None => {
                captures.push(Capture { binding, from });
                captures.len() - 1
            }
        };
        if index > u8::MAX as usize {
            if !self.diags.iter().any(|d| d.code == "E0301") {
                self.diags.push(
                    Diagnostic::new("E0301", "too many captured variables", span)
                        .label("a function can capture at most 256 variables"),
                );
            }
            return Some(Res::Upvalue { binding, index: 0 });
        }
        Some(Res::Upvalue {
            binding,
            index: index as u8,
        })
    }

    /// What to write instead of the alias `shown` (type `id`) as a value
    /// (§7.1): a call, or an annotation.
    fn alias_help(&self, d: Diagnostic, id: TypeId, shown: &str) -> Diagnostic {
        if !matches!(self.out.types[id.0 as usize].body, TypeBody::Alias(_)) {
            return d;
        }
        d.help(format!(
            "call it to check a value against the alias: `{shown}(x)`, as a function `x => {shown}(x)`; or annotate a binding: `let v: {shown} = x`"
        ))
    }

    /// E0203 if a top-level `let` of this name comes later; E0204/E0201 if
    /// a local fn of an enclosing block comes later; else E0201.
    fn undefined(&mut self, span: Span, name: &str) {
        // A later local fn of an enclosing block: from inside another
        // function (a local fn or lambda) that is local mutual recursion.
        let current = self.funcs.len() - 1;
        let later = self.funcs.iter().enumerate().rev().find_map(|(level, f)| {
            f.scopes.iter().rev().find_map(|s| {
                s.later_fns
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, d)| (level, *d))
            })
        });
        if let Some((level, def)) = later {
            let d = if level < current {
                Diagnostic::new(
                    "E0204",
                    format!("`{name}` is a local fn defined later in this block"),
                    span,
                )
                .label("used here")
                .with(def, "defined here")
                .help("local fns cannot call each other (mutual recursion); define both fns at the top level of the file")
            } else {
                Diagnostic::new("E0201", format!("undefined name `{name}`"), span)
                    .label("used here")
                    .with(def, "defined later in this block")
                    .help("move the local fn above this line")
            };
            self.diags.push(d);
            return;
        }
        if let Some((_, def, _)) = self.all_lets[self.lets_done..]
            .iter()
            .find(|(n, _, _)| n == name)
        {
            self.diags.push(
                Diagnostic::new(
                    "E0203",
                    format!("`{name}` is used before its definition"),
                    span,
                )
                .label("used here")
                .with(*def, "defined here")
                .help("top-level code runs from top to bottom; move the definition above this use"),
            );
            return;
        }
        let module = self.namespaces.iter().find(|ns| ns.name == name);
        if let Some(ns) = module.filter(|ns| ns.import.is_some()) {
            let mut d =
                Diagnostic::new("E0505", format!("`{name}` is a module, not a value"), span)
                    .label("a module cannot be used as a value");
            d = match ns.members.first() {
                Some((first, _)) => d.help(format!("write e.g. `{name}::{first}`")),
                None if !ns.types.is_empty() => d.help(format!("`{name}` exports only types")),
                None => d.help(format!(
                    "`{name}` exports nothing (`pub fn`, `pub def`, `pub let`)"
                )),
            };
            self.diags.push(d);
            return;
        }
        if let Some(id) = self.lookup_type(name) {
            let d = Diagnostic::new("E0201", format!("`{name}` is a type, not a value"), span)
                .label("used as a value");
            self.diags.push(self.alias_help(d, id, name));
            return;
        }
        let visible_lets = self.fn_ctx.as_ref().map_or(self.lets_done, |c| c.top_len);
        let visible: Vec<&str> = self
            .prelude
            .iter()
            .chain(&self.items)
            .map(|(n, _)| n.as_str())
            .chain(self.imported.iter().map(|i| i.name.as_str()))
            .chain(
                self.all_lets[..visible_lets]
                    .iter()
                    .map(|(n, _, _)| n.as_str()),
            )
            .chain(
                self.funcs
                    .iter()
                    .flat_map(|f| f.scopes.iter().flat_map(|s| &s.names))
                    .map(|(n, _)| n.as_str())
                    .filter(|n| !n.starts_with('$')),
            )
            .collect();
        let mut d = Diagnostic::new("E0201", format!("undefined name `{name}`"), span)
            .label("not found in this scope");
        if let Some(new) = renamed_value(name) {
            d = d.help(match new.split_once("::") {
                Some((m, _)) if !is_builtin_type(m) => {
                    format!("`{name}` is now written `{new}`; it needs `import {m}`")
                }
                _ => format!("`{name}` is now written `{new}`"),
            });
        } else if let Some((ty, _)) = NATIVES
            .iter()
            .filter_map(|n| n.method())
            .find(|(_, m)| *m == name)
        {
            d = d.help(format!(
                "`{name}` is a method of {ty}: write `x->{name}(…)`, or `x => x->{name}(…)` for a function"
            ));
        } else if let Some(s) = suggest(name, &visible) {
            d = d.help(format!("did you mean `{s}`?"));
        }
        self.diags.push(d);
    }

    /// Check that every name in an annotation is a type (E0402) used with
    /// the right number of type arguments (E0403).
    fn check_type(&mut self, t: &TypeExpr) {
        match &t.kind {
            TypeKind::Unit => {}
            TypeKind::Name(n) => {
                if SCALAR_TYPES.contains(&n.as_str()) || self.is_type_var(n) {
                    return;
                }
                if let Some(id) = self.lookup_type(n) {
                    self.out.type_names.insert(t.span, id);
                    self.type_args(id, n, 0, t.span);
                    return;
                }
                if let Some((_, count)) = GENERIC_TYPES.iter().find(|(g, _)| g == n) {
                    let example = match count {
                        Some(2) => "dict<str, int>",
                        Some(_) => "list<int>",
                        None => "tuple<int, str>",
                    };
                    self.diags.push(
                        Diagnostic::new(
                            "E0403",
                            format!("`{n}` needs type arguments, e.g. {example}"),
                            t.span,
                        )
                        .label("missing `[…]`"),
                    );
                    return;
                }
                self.unknown_type(t.span, n);
            }
            TypeKind::Path(p) => {
                let Some(ns) = self.namespace(p) else { return };
                if let Some((_, id)) = ns.types.iter().find(|(n, _)| *n == p.name) {
                    let id = *id;
                    self.out.type_names.insert(t.span, id);
                    self.type_args(id, &p.to_string(), 0, t.span);
                    return;
                }
                let shown = &p.namespace;
                let d = if ns.private.iter().any(|(n, _)| *n == p.name) {
                    let exports = Exports {
                        private: ns.private,
                        ..Exports::default()
                    };
                    not_exported(shown, "", &p.name, p.name_span, &exports)
                } else {
                    let d = Diagnostic::new(
                        "E0503",
                        format!("`{shown}` has no type `{}`", p.name),
                        p.name_span,
                    )
                    .label("not a type");
                    let names: Vec<&str> = ns.types.iter().map(|(n, _)| n.as_str()).collect();
                    match suggest(&p.name, &names) {
                        Some(s) => d.help(format!("did you mean `{shown}::{s}`?")),
                        None => d,
                    }
                };
                self.diags.push(d);
            }
            TypeKind::Generic(n, args) if n == "state" && self.lookup_type(n).is_none() => {
                for a in args {
                    self.check_type(a);
                }
                self.state_type(t, args);
            }
            TypeKind::Generic(n, args) => {
                match GENERIC_TYPES.iter().find(|(g, _)| g == n) {
                    Some((_, Some(want))) if *want != args.len() => {
                        self.diags.push(
                            Diagnostic::new(
                                "E0403",
                                format!(
                                    "`{n}` takes {want} type argument{}, found {}",
                                    if *want == 1 { "" } else { "s" },
                                    args.len()
                                ),
                                t.span,
                            )
                            .label("wrong number of type arguments"),
                        );
                    }
                    Some(_) => {}
                    None if !self.is_type_var(n) && self.lookup_type(n).is_some() => {
                        let id = self.lookup_type(n).expect("tested above");
                        self.out.type_names.insert(t.span, id);
                        self.type_args(id, n, args.len(), t.span);
                    }
                    None if SCALAR_TYPES.contains(&n.as_str()) || self.is_type_var(n) => {
                        self.diags.push(
                            Diagnostic::new(
                                "E0403",
                                format!("`{n}` takes no type arguments"),
                                t.span,
                            )
                            .label("remove the `[…]`"),
                        );
                    }
                    None => self.unknown_type(t.span, n),
                }
                for a in args {
                    self.check_type(a);
                }
            }
            TypeKind::PathGeneric(p, args) => {
                match self.lookup_path_type(p) {
                    Some(id) => {
                        self.out.type_names.insert(t.span, id);
                        self.type_args(id, &p.to_string(), args.len(), t.span);
                    }
                    None => {
                        // The messages of a path without arguments.
                        let bare = TypeExpr {
                            span: t.span,
                            kind: TypeKind::Path(p.clone()),
                        };
                        self.check_type(&bare);
                    }
                }
                for a in args {
                    self.check_type(a);
                }
            }
            TypeKind::Tuple(ts) => {
                for x in ts {
                    self.check_type(x);
                }
            }
            TypeKind::Union(a, b) | TypeKind::Result(a, b) => {
                self.check_type(a);
                self.check_type(b);
            }
            TypeKind::Fn(params, ret) => {
                for x in params {
                    self.check_type(x);
                }
                self.check_type(ret);
            }
        }
    }

    /// `state<X>` (S38): `X` must be a `@state` type (E0905), a type
    /// variable or `any`; those two are not checked.
    fn state_type(&mut self, t: &TypeExpr, args: &[TypeExpr]) {
        let [x] = args else {
            self.diags.push(
                Diagnostic::new(
                    "E0403",
                    format!("`state` takes 1 type argument, found {}", args.len()),
                    t.span,
                )
                .label("wrong number of type arguments"),
            );
            return;
        };
        if let Some(id) = self.states_named(x) {
            self.out.type_names.insert(t.span, id);
            return;
        }
        let unchecked = match &x.kind {
            TypeKind::Name(n) => n == "any" || self.is_type_var(n),
            _ => false,
        };
        let known = match &x.kind {
            TypeKind::Name(n) => {
                SCALAR_TYPES.contains(&n.as_str()) || self.lookup_type(n).is_some()
            }
            TypeKind::Path(p) => self.lookup_path_type(p).is_some(),
            _ => true,
        };
        if !unchecked && known {
            self.diags.push(
                Diagnostic::new("E0905", format!("`{x}` is not a `@state` type"), x.span)
                    .label("states hold values of `@state` types")
                    .help("write `@state` above the `def` of the type"),
            );
        }
    }

    fn is_type_var(&self, n: &str) -> bool {
        // (`fn_ctx` holds the type variables of every enclosing fn.)
        self.fn_ctx
            .as_ref()
            .is_some_and(|c| c.type_params.iter().any(|t| t == n))
    }

    fn unknown_type(&mut self, span: Span, name: &str) {
        let mut candidates: Vec<&str> = SCALAR_TYPES
            .iter()
            .copied()
            .chain(GENERIC_TYPES.iter().map(|(g, _)| *g))
            .chain(self.own_types.iter().map(|(n, _)| n.as_str()))
            .chain(self.imported_types.iter().map(|i| i.name.as_str()))
            .collect();
        if let Some(c) = &self.fn_ctx {
            candidates.extend(c.type_params.iter().map(String::as_str));
        }
        let mut d =
            Diagnostic::new("E0402", format!("unknown type `{name}`"), span).label("not a type");
        if self.namespaces.iter().any(|ns| ns.name == name) {
            d = d.help(format!(
                "`{name}` is a module, and it exports no type `{name}`"
            ));
            self.diags.push(d);
            return;
        }
        let capitalised = name.starts_with(|c: char| c.is_uppercase());
        match suggest(name, &candidates) {
            _ if name == "error" => d = d.help("`error` is now written `err`"),
            // `json` for `json::json`.
            _ if headers::module_text(name).is_some() => {
                d = d.help(format!("add `import {name}` at the top of the file"));
            }
            Some(s) => d = d.help(format!("did you mean `{s}`?")),
            None if capitalised && self.fn_ctx.is_some() => {
                d = d.help(format!(
                    "a type variable must be declared after the fn name: `fn f<{name}>(…)`"
                ));
            }
            None => {
                d = d.help(
                    "the types are int, float, bool, str, none, any, err, list<T>, dict<K, V>, tuple<…>",
                );
            }
        }
        self.diags.push(d);
    }

    /// Whether the outer part of an annotation names a type that does not
    /// exist.
    fn has_unknown_type(&self, t: &TypeExpr, type_params: &[(String, Span)]) -> bool {
        match &t.kind {
            TypeKind::Name(n) => {
                !is_builtin_type(n)
                    && type_params.iter().all(|(v, _)| v != n)
                    && !self.out.type_names.contains_key(&t.span)
            }
            TypeKind::Path(_) | TypeKind::PathGeneric(..) => {
                !self.out.type_names.contains_key(&t.span)
            }
            TypeKind::Generic(n, _) => {
                !is_builtin_type(n) && !self.out.type_names.contains_key(&t.span)
            }
            TypeKind::Union(a, b) => {
                self.has_unknown_type(a, type_params) || self.has_unknown_type(b, type_params)
            }
            _ => false,
        }
    }
}

/// The current spelling of a built-in that was renamed (I0, I2).
fn renamed_value(name: &str) -> Option<&'static str> {
    match name {
        "Ok" => Some("ok"),
        "Err" => Some("err"),
        "parse_int" => Some("int::parse"),
        "parse_float" => Some("float::parse"),
        "read_file" => Some("fs::read"),
        "write_file" => Some("fs::write"),
        "read_line" => Some("io::read_line"),
        "str_len" => Some("len"),
        _ => None,
    }
}

/// E0503: `name` is private in a module, or not there at all. `shown` is the
/// module as written; `prefix` (`json::`) goes before a suggested name.
fn not_exported(
    shown: &str,
    prefix: &str,
    name: &str,
    span: Span,
    exports: &Exports,
) -> Diagnostic {
    if let Some((_, def)) = exports.private.iter().find(|(n, _)| n == name) {
        return Diagnostic::new("E0503", format!("`{name}` is private in `{shown}`"), span)
            .label("not exported")
            .with(*def, "defined here without `pub`")
            .help(format!(
                "write `pub` before the definition to export `{name}`"
            ));
    }
    let mut names: Vec<&str> = exports.public.iter().map(|(n, _)| n.as_str()).collect();
    for (n, _) in &exports.types {
        if !names.contains(&n.as_str()) {
            names.push(n);
        }
    }
    let d = Diagnostic::new("E0503", format!("`{shown}` has no `{name}`"), span).label("not found");
    match suggest(name, &names) {
        Some(s) => d.help(format!("did you mean `{prefix}{s}`?")),
        None if names.is_empty() => d.help(format!(
            "`{shown}` exports nothing (`pub fn`, `pub def`, `pub let`)"
        )),
        None => d.help(format!("`{shown}` has: {}", names.join(", "))),
    }
}

/// Whether a callee is the native behind `x[a:b]`.
fn is_slice(callee: &Expr) -> bool {
    matches!(callee.kind, ExprKind::Builtin(i) if native_id(SLICE) == Some(NativeId(i)))
}

/// The type of a slice of a `base`.
fn slice_type(base: &Type, table: &[TypeDesc]) -> Option<Type> {
    match unwrapped(base, table) {
        t @ (Type::Str | Type::List(_)) => Some(t),
        _ => None,
    }
}

/// Source span of a call argument.
/// A call as it is written, with one more argument; what is not short is `…`.
fn short_call(name: &str, e: &Expr, args: &[Arg], more: &str) -> String {
    fn atom(e: &Expr) -> String {
        match &e.kind {
            ExprKind::Name(n) if !n.starts_with('$') => n.clone(),
            ExprKind::Int(n) => n.to_string(),
            ExprKind::Field { base, name, .. } => format!("{}.{name}", atom(base)),
            _ => "…".to_string(),
        }
    }
    let value = |x: &Expr| match &x.kind {
        ExprKind::Binary { op, lhs, rhs, .. } => {
            format!("{} {} {}", atom(lhs), op.as_str(), atom(rhs))
        }
        _ => atom(x),
    };
    let callee = match &e.kind {
        ExprKind::MethodCall { recv, name, .. } => format!("{}->{name}", atom(recv)),
        _ => name.to_string(),
    };
    let mut list: Vec<String> = args
        .iter()
        .map(|a| match a {
            Arg::Positional(x) => value(x),
            Arg::Keyword { name, value: x, .. } => format!("{name}={}", value(x)),
            Arg::Placeholder(_) | Arg::Spread { .. } => "…".to_string(),
        })
        .collect();
    list.push(more.to_string());
    format!("{callee}({})", list.join(", "))
}

/// Where an argument can never fit its type (E0404, `Resolver::misfit`).
struct Misfit<'e> {
    /// From the argument to `entry`, outermost first; empty for the argument.
    path: Vec<Step>,
    entry: &'e Expr,
    /// What it should be.
    want: Type,
    /// What it is.
    got: Type,
}

/// One step into a container literal.
enum Step {
    /// An element of a list or tuple.
    Index(usize),
    /// The value of a dict at this key, as written.
    Entry(String),
    /// A key of a dict (always the last step).
    Key,
}

impl Misfit<'_> {
    /// The same, one `step` further out.
    fn inside(mut self, step: Step) -> Self {
        self.path.insert(0, step);
        self
    }
}

/// How a path into a literal names a key: `'a'`, `name` or `…`.
fn key_text(k: &Expr) -> String {
    match (constant_value(k), &k.kind) {
        (Some(v), _) => v.repr(),
        (None, ExprKind::Name(n)) => n.to_string(),
        _ => "…".to_string(),
    }
}

/// E0404 for an entry of argument `x`, named as in R0204: `element ['a']`,
/// `a key of element [0]`.
fn entry_misfit(what: &str, x: &Expr, m: Misfit<'_>) -> Diagnostic {
    let mut at = String::new();
    for step in &m.path {
        match step {
            Step::Index(i) => at.push_str(&format!("[{i}]")),
            Step::Entry(k) => at.push_str(&format!("[{k}]")),
            Step::Key => {}
        }
    }
    let entry = match m.path.last() {
        Some(Step::Key) if at.is_empty() => "a key".to_string(),
        Some(Step::Key) => format!("a key of element {at}"),
        _ => format!("element {at}"),
    };
    let (want, got) = (&m.want, &m.got);
    let d = Diagnostic::new(
        "E0404",
        format!("{what}, {entry}: expected {want}, got {got}"),
        m.entry.span,
    )
    .label(format!("this is {got}"))
    .with(x.span, "in this value");
    match (want, got, &m.entry.kind) {
        (Type::Float, Type::Int, ExprKind::Int(n)) => d.help(format!("write it as a float: {n}.0")),
        (Type::Float, Type::Int, _) => d.help("annotations never convert; use float(x)"),
        (_, Type::Result(..), _) => d.help("this is a result; handle it with `?`"),
        _ => d,
    }
}

/// The expressions whose values are that of `e`: the results of both
/// branches of an `if`, of every arm of a `match`, of a block. An `assert`
/// that ends a branch marks it as not to be reached: it is left out.
fn results<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
    match &e.kind {
        ExprKind::Block(items) => {
            if let Some(Item::Expr(x)) = items.last() {
                results(x, out);
            }
        }
        ExprKind::If {
            then_br, else_br, ..
        } => {
            results(then_br, out);
            results(else_br, out);
        }
        ExprKind::Match(m) => m.arms.iter().for_each(|a| results(&a.body, out)),
        ExprKind::Assert(_) => {}
        _ => out.push(e),
    }
}

/// The only member of `t` (an alias, a union, or a single type) that `fits`.
fn only_member(t: &Type, table: &[TypeDesc], fits: fn(&Type) -> bool) -> Option<Type> {
    match head(t, table) {
        Type::Union(ts) => {
            let mut all = ts.iter().map(|t| head(t, table)).filter(|t| fits(t));
            let first = all.next()?;
            all.next().is_none().then(|| first.clone())
        }
        t => fits(t).then(|| t.clone()),
    }
}

/// Whether a value of type `t` may be or hold a record or class (true if
/// unsure). A function in it does not count: it is called first.
fn has_own_type(t: &Type, table: &[TypeDesc], depth: u32) -> bool {
    let any = |ts: &[Type]| ts.iter().any(|t| has_own_type(t, table, depth));
    match t {
        Type::List(t) | Type::Result(t, _) => has_own_type(t, table, depth),
        Type::Dict(_, t) => has_own_type(t, table, depth),
        Type::Tuple(ts) | Type::Union(ts) => any(ts),
        Type::Named(..) => match t.alias(table) {
            Some(t) if depth > 0 => has_own_type(t, table, depth - 1),
            _ => true,
        },
        _ => false,
    }
}

/// How messages name the callee of a call through a value.
fn callee_text(callee: &Expr) -> String {
    match &callee.kind {
        ExprKind::Name(n) => format!("`{n}`"),
        _ => "this function".to_string(),
    }
}

fn arg_span(a: &Arg) -> Span {
    match a {
        Arg::Positional(x) | Arg::Keyword { value: x, .. } => x.span,
        Arg::Placeholder(s) | Arg::Spread { span: s, .. } => *s,
    }
}

fn res_str(r: Res) -> String {
    match r {
        Res::Local(BindingId(i)) => format!("local#{i}"),
        Res::Global(GlobalId(i)) => format!("global#{i}"),
        Res::Upvalue {
            binding: BindingId(b),
            index,
        } => format!("upval#{index} (local#{b})"),
        Res::SelfRef(BindingId(b)) => format!("self (local#{b})"),
    }
}

/// Text form for `--dump resolved`: built-ins, declared globals and locals,
/// then every name use with its target.
pub fn dump(r: &Resolved, sm: &SourceMap) -> String {
    let mut out = String::new();
    let natives: Vec<&str> = r
        .globals
        .iter()
        .filter(|g| matches!(g.slot, GlobalSlot::Native(_)))
        .map(|g| g.name.as_str())
        .collect();
    let _ = writeln!(
        out,
        "natives: global#0..#{} ({})",
        natives.len().saturating_sub(1),
        natives.join(" ")
    );
    let user: Vec<(usize, &GlobalInfo)> = r
        .globals
        .iter()
        .enumerate()
        .filter(|(_, g)| !matches!(g.slot, GlobalSlot::Native(_)))
        .collect();
    if user.is_empty() {
        out.push_str("globals: (none)\n");
    } else {
        out.push_str("globals:\n");
        for (i, g) in user {
            let (l, c) = sm.line_col(g.span.start);
            let pos = format!("{l}:{c}");
            let what = match g.slot {
                GlobalSlot::Fn => " fn",
                GlobalSlot::Host => " host",
                GlobalSlot::Let | GlobalSlot::Native(_) => "",
            };
            let line = format!("  global#{i:<3} {:<12} {pos:<7}{what}", g.name);
            let _ = writeln!(out, "{}", line.trim_end());
        }
    }
    if !r.types.is_empty() {
        out.push_str("types:\n");
        for (i, (t, info)) in r.types.iter().zip(&r.type_defs).enumerate() {
            let (l, c) = sm.line_col(info.span.start);
            let _ = writeln!(out, "  type#{i:<3} {:<12} {l}:{c}", t.name);
        }
    }
    if r.locals.is_empty() {
        out.push_str("locals: (none)\n");
    } else {
        out.push_str("locals:\n");
        for (i, d) in r.locals.iter().enumerate() {
            let (l, c) = sm.line_col(d.span.start);
            let _ = writeln!(out, "  local#{i:<3} {:<12} {l}:{c}", d.name);
        }
    }
    if !r.captures.is_empty() {
        out.push_str("captures:\n");
        let mut fns: Vec<&FnCaptures> = r.captures.values().collect();
        fns.sort_by_key(|f| f.span.start);
        for f in fns {
            let (l, c) = sm.line_col(f.span.start);
            let list: Vec<String> = f
                .list
                .iter()
                .enumerate()
                .map(|(i, cap)| {
                    let from = match cap.from {
                        CaptureFrom::Local(BindingId(b)) => format!("local#{b}"),
                        CaptureFrom::Upvalue(u) => format!("upval#{u}"),
                        CaptureFrom::SelfFn => "self".to_string(),
                    };
                    format!("#{i} {} <- {from}", r.locals[cap.binding.0 as usize].name)
                })
                .collect();
            let list = if list.is_empty() {
                "(none)".to_string()
            } else {
                list.join(", ")
            };
            let _ = writeln!(out, "  {:<12} {:<7} {list}", f.name, format!("{l}:{c}"));
        }
    }
    if r.uses.is_empty() {
        out.push_str("uses: (none)\n");
    } else {
        out.push_str("uses:\n");
        for u in &r.uses {
            let (l, c) = sm.line_col(u.span.start);
            let pos = format!("{l}:{c}");
            let _ = writeln!(out, "  {pos:<7} {} -> {}", u.name, res_str(u.res));
        }
    }
    out
}

// Tests: `cargo test -p valo-compiler resolve`.
/// What a special method must return: in words, and as a test.
type HookResult = (&'static str, fn(&Type) -> bool);

/// A special method (S36): a method that a built-in or an operator calls.
struct Hook {
    /// The method's name (`fn -()` is `NEG_METHOD`).
    name: &'static str,
    /// The number of arguments it is called with (without `self`).
    args: usize,
    /// What it must return, if the caller checks it: for messages, and test.
    result: Option<HookResult>,
    /// What calls it, for messages.
    caller: &'static str,
}

/// The special methods whose shape is not checked by the parser (operators
/// are: one parameter, `fn -()` none). Their callers are in the VM
/// (`Vm::hook`, `builtins.rs`).
const HOOKS: &[Hook] = &[
    Hook {
        name: "str",
        args: 0,
        result: Some(("a str", |t| *t == Type::Str)),
        caller: "str(x)",
    },
    Hook {
        name: "len",
        args: 0,
        result: Some(("an int", |t| *t == Type::Int)),
        caller: "len(x)",
    },
    Hook {
        name: "iter",
        args: 0,
        result: Some(("a list", |t| matches!(t, Type::List(_)))),
        caller: "for x in v",
    },
    Hook {
        name: "contains",
        args: 1,
        result: Some(("a bool", |t| *t == Type::Bool)),
        caller: "x in v",
    },
    Hook {
        name: "get",
        args: 1,
        result: None,
        caller: "get(v, k)",
    },
    Hook {
        name: "slice",
        args: 2,
        result: None,
        caller: "v[a:b]",
    },
    Hook {
        name: "int",
        args: 0,
        result: Some(("an int", |t| *t == Type::Int)),
        caller: "int(x)",
    },
    Hook {
        name: "float",
        args: 0,
        result: Some(("a float", |t| *t == Type::Float)),
        caller: "float(x)",
    },
    Hook {
        name: "head",
        args: 0,
        result: None,
        caller: "head(x)",
    },
    Hook {
        name: "last",
        args: 0,
        result: None,
        caller: "last(x)",
    },
    Hook {
        name: "json",
        args: 0,
        result: None,
        caller: "json::encode(x)",
    },
    Hook {
        name: "<",
        args: 1,
        result: Some(("a bool", |t| *t == Type::Bool)),
        caller: "a < b",
    },
    Hook {
        name: "<=",
        args: 1,
        result: Some(("a bool", |t| *t == Type::Bool)),
        caller: "a <= b",
    },
];

/// The special methods a built-in calls on its first argument (S36).
fn hooks_of(native: &str) -> &'static [&'static str] {
    match native {
        "len" => &["len", "iter"],
        "get" => &["get"],
        "int" => &["int"],
        "float" => &["float"],
        "head" => &["head", "iter"],
        "last" => &["last", "iter"],
        "list->contains" => &["contains", "iter"],
        "list->slice" | "str->slice" => &["slice"],
        "map" | "filter" | "reduce" | "flat_map" | "each" | "dict" | "sort" | "min" | "max"
        | "zip" | "enumerate" | "find" | "find_index" | "any" | "all" | "count" | "sum"
        | "uniq" | "group_by" | "count_by" | "index_by" | "partition" | "chunk" | "take"
        | "drop" | "take_while" | "drop_while" | "flatten" | "compact" => &["iter"],
        _ => &[],
    }
}

/// Whether a value of type `t` may fit `fits`: `any`, a type variable, or a
/// union with such a member may.
fn may_be(t: &Type, fits: fn(&Type) -> bool) -> bool {
    match t {
        Type::Any | Type::Var(_) => true,
        Type::Union(ts) => ts.iter().any(|t| may_be(t, fits)),
        t => fits(t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::NoLoader;

    fn resolve_src(src: &str) -> Result<String, Vec<&'static str>> {
        let sm = SourceMap::new("t.vl", src);
        let modules = crate::modules::load(&mut sm.clone(), "", &NoLoader).expect("parses");
        resolve(&modules)
            .map(|r| dump(&r, &sm))
            .map_err(|ds| ds.iter().map(|d| d.code).collect())
    }

    // Snapshot: src/snapshots/valo_compiler__resolve__tests__toplevel_rebinding.snap
    #[test]
    fn toplevel_rebinding() {
        insta::assert_snapshot!(
            resolve_src("let x = 1\nlet x = x + 1\nlet y = x * x\ny + x").unwrap()
        );
    }

    // Snapshot: src/snapshots/valo_compiler__resolve__tests__block_shadowing.snap
    #[test]
    fn block_shadowing() {
        insta::assert_snapshot!(
            resolve_src(
                "let x = 1\nlet y = if true:\n    let x = x + 1\n    let x = x * 10\n    \
                 if x > 0:\n        let x = 0\n        x\n    else: x\nelse: x\nx + y"
            )
            .unwrap()
        );
    }

    #[test]
    fn block_locals_end_with_their_block() {
        assert_eq!(
            resolve_src("let a = if true:\n    let t = 1\n    t\nelse: 0\nt"),
            Err(vec!["E0201"])
        );
    }

    #[test]
    fn errors() {
        assert_eq!(resolve_src("y + 1\nlet y = 2"), Err(vec!["E0203"]));
        assert_eq!(resolve_src("let x = x"), Err(vec!["E0203"]));
        assert_eq!(resolve_src("let count = 1\ncuont"), Err(vec!["E0201"]));
        assert_eq!(resolve_src("let _ = 1\n_ + 1"), Err(vec!["E0206"]));
        assert!(resolve_src("let _ = 1\nlet _ = 2").is_ok());
    }

    #[test]
    fn comprehensions() {
        // A `?` directly inside would only leave the hidden lambda.
        assert_eq!(
            resolve_src("[f(x)? for x in xs]")
                .map(|_| ())
                .unwrap_err()
                .len(),
            3
        );
        let codes = |src: &str| resolve_src(src).err().unwrap_or_default();
        let pre = "fn f(x: int) -> int ! err = ok(x)\nlet xs = [1]\n";
        assert_eq!(codes(&format!("{pre}[f(x)? for x in xs]")), ["E0208"]);
        assert_eq!(
            codes(&format!("{pre}[x for x in xs if f(x)? > 0]")),
            ["E0208"]
        );
        assert_eq!(
            codes(&format!("{pre}[y for x in xs for y in [f(x)?]]")),
            ["E0208"]
        );
        // The first list is evaluated outside the comprehension; a lambda
        // written inside one has its own `?`.
        assert!(codes(&format!("{pre}[x for x in ok(xs)?]")).is_empty());
        assert!(codes(&format!("{pre}[(y => f(y)?) for x in xs]")).is_empty());
        // Loop variables are visible in later clauses and the element only.
        assert_eq!(codes("[x for x in [1]]\nx"), ["E0201"]);
        assert!(codes("[x + y for x in [1] for y in [x] if y > x]").is_empty());
        // A user `map` does not change what a comprehension calls.
        assert!(codes("let map = 1\n[x for x in [1]]").is_empty());
    }

    // Snapshot: src/snapshots/valo_compiler__resolve__tests__functions_and_globals.snap
    #[test]
    fn functions_and_globals() {
        // `twice` is used before its definition (hoisting); `limit` inside
        // `scaled` is a forward reference to a later `let`; `inc` is
        // shadowed by a `let` from line 6 on, and `inc2` keeps the fn's
        // signature.
        insta::assert_snapshot!(
            resolve_src(
                "let a = twice(2)\nfn twice(x: int) -> int = x * 2\n\
                 fn scaled(x: int) -> int = x * limit\nlet limit = 10\n\
                 fn inc(x: int) -> int = x + 1\nlet inc2 = inc\nlet inc = 5\nprint(inc2(inc))"
            )
            .unwrap()
        );
    }

    #[test]
    fn fn_bodies_see_globals_as_at_definition() {
        let src = "let x = 1\nfn f() -> int = x\nlet x = 2\nf()";
        let d = resolve_src(src).unwrap();
        // The slots of the built-ins come first.
        let x = format!("2:17    x -> global#{}", NATIVES.len());
        assert!(d.contains(&x), "{d}");
    }

    // Snapshot: src/snapshots/valo_compiler__resolve__tests__capture_chain.snap
    #[test]
    fn capture_chain() {
        // `a` is captured by `mid` and, through it, by the lambda (3
        // levels); `mid` inside the lambda is the lambda's capture of
        // `mid`'s own closure.
        insta::assert_snapshot!(
            resolve_src(
                "fn outer(a: int) -> int\n    fn mid(b: int) -> int\n        \
                 let f = c => a + b + c + mid(0)\n        f(1)\n    mid(10)"
            )
            .unwrap()
        );
    }

    #[test]
    fn local_fns_and_lambdas() {
        let ok = |s: &str| resolve_src(s).unwrap();
        // A local fn calling itself is `self`, not a capture.
        let d =
            ok("fn f() -> int\n    fn g(n: int) -> int = if n == 0 then 0 else g(n - 1)\n    g(3)");
        assert!(d.contains("g -> self (local#0)"), "{d}");
        // Globals are never captured.
        let d = ok("let k = 1\nlet f = x => x + k");
        assert!(d.contains("k -> global#"), "{d}");
        // Keyword arguments to a local fn with defaults.
        assert!(
            resolve_src(
                "fn f() -> int\n    fn g(a: int, b: int = 2) -> int = a + b\n    g(1, b=3)"
            )
            .is_ok()
        );
        // A lambda parameter `_` binds nothing.
        assert_eq!(resolve_src("let f = (_, y) => _").unwrap_err(), ["E0206"]);
    }

    #[test]
    fn keyword_arguments() {
        let codes = |s: &str| -> Vec<&'static str> { resolve_src(s).unwrap_err() };
        let f = "fn f(a: int, b: int = 1, c: int = 2) -> int = a + b + c\n";
        assert!(resolve_src(&format!("{f}f(1)\nf(1, c=3)\nf(1, c=3, b=4)\n5 |> f(b=1)")).is_ok());
        assert_eq!(codes(&format!("{f}f(1, 2)")), ["E0421"]);
        assert_eq!(codes(&format!("{f}f(1, 2, 3)")), ["E0421", "E0421"]);
        assert_eq!(codes(&format!("{f}f(1, d=2)")), ["E0424"]);
        assert_eq!(codes(&format!("{f}f(1, a=2)")), ["E0424"]);
        assert_eq!(codes(&format!("{f}f(1, b=2, b=3)")), ["E0425"]);
        assert_eq!(codes(&format!("{f}f(b=2)")), ["E0205"]);
        assert_eq!(
            codes(&format!("{f}let h = if true then f else f\nh(1, b=2)")),
            ["E0422"]
        );
        // Defaults see earlier parameters only.
        assert_eq!(codes("fn g(a: int = b, b: int = 1) -> int = a"), ["E0201"]);
        assert!(resolve_src("fn g(a: int, b: int = a * 2) -> int = b").is_ok());
        // Built-ins go through the same signature check.
        assert_eq!(codes("print(1, sep=2)"), ["E0424"]);
        assert!(resolve_src("print(1, end='')").is_ok());
    }

    /// E0404 looks into list, tuple and dict literals; only what never fits.
    #[test]
    fn literal_entries() {
        let pre = "def m as dict<str, bool>\ndef rec as\n    x: int\n\
                   def cls as dict<str, int>\n    fn n() -> int = 1\n\
                   fn g(x: dict<str, bool>) -> int = 1\nfn h(x: m) -> int = 1\n\
                   fn nest(x: dict<str, dict<str, int>>) -> int = 1\n\
                   fn fl(x: list<float>) -> int = 1\nfn tu(x: (int, str)) -> int = 1\n\
                   fn un(x: dict<str, int> | list<str> | none) -> int = 1\n\
                   fn opt(x: dict<str, int | none>) -> int = 1\n\
                   fn an(x: dict<str, any>) -> int = 1\nfn gen<T>(x: list<T>) -> int = 1\n\
                   fn recs(x: list<rec>) -> int = 1\nfn cs(x: list<cls>) -> int = 1\n\
                   let s = 'a'\nlet c = cls({'a': 1})\n";
        let with = |src: &str| {
            let all = format!("{pre}{src}");
            resolve_src(&all).err().unwrap_or_default()
        };
        for (src, code) in [
            // A constant is checked whole (E0401); with any other expression
            // in it, entry by entry (E0404).
            ("g({'a': 3})", "E0401"),
            ("g({'a': len(s)})", "E0404"),
            ("g({1: true})", "E0401"),
            ("g({len(s): true})", "E0404"),
            ("h({'a': 3})", "E0401"),
            ("h({'a': len(s)})", "E0404"),
            ("g({s: 3})", "E0404"),
            ("g({'a': s})", "E0404"),
            ("let d = [1]\ng({'a': true, 'b': d})", "E0404"),
            ("nest({'a': {'b': 'c'}})", "E0401"),
            ("nest({'a': {'b': s}})", "E0404"),
            ("nest({'a': {'b': 1}, 'c': [1]})", "E0401"),
            ("nest({'a': {'b': 1}, s: [1]})", "E0404"),
            ("fl([1.0, 2])", "E0401"),
            ("fl([1.0, len(s)])", "E0404"),
            ("tu((1, 2))", "E0401"),
            ("tu((1, len(s)))", "E0404"),
            ("tu((1, 'a', 2))", "E0401"),
            ("tu((1, s, 2))", "E0404"),
            ("un({'a': 'b'})", "E0401"),
            ("un({'a': s})", "E0404"),
            ("un(['a', 1])", "E0401"),
            ("un([s, 1])", "E0404"),
            ("recs([rec(x=1), 2])", "E0404"),
            ("cs([c, {'a': 1}])", "E0404"),
            ("let f: dict<str, bool> -> int = g\nf({'a': 1})", "E0401"),
            (
                "let f: dict<str, bool> -> int = g\nf({'a': len(s)})",
                "E0404",
            ),
            ("g({})\nh({})\nfl([])\nnest({'a': {}})", ""),
            ("g({'a': true, s: false})\ntu((1, s))\nfl([1.0, 2.0])", ""),
            ("an({'a': 1, 'b': [1], 'c': none})\ngen([1, 'a'])", ""),
            (
                "opt({'a': none, 'b': 2})\nun(none)\nun({'a': 1})\nun(['a'])",
                "",
            ),
            ("recs([rec(x=1)])\ncs([c])", ""),
            // A later equal key replaces the value; `s` may be 'b'.
            ("g({'a': 1, 'a': true})\ng({s: 1, 'b': true})", ""),
            // Unknown types fit everything.
            ("let k = v => g({'a': v})", ""),
            // Built-ins check their own arguments (a constant one: E0401).
            ("dict([('a', 1), [s, 2]])", ""),
            ("dict([('a', 1), ['b', 2]])", "E0401"),
        ] {
            let want: Vec<&str> = (!code.is_empty()).then_some(code).into_iter().collect();
            assert_eq!(with(src), want, "{src}");
        }
    }

    #[test]
    fn alias_calls() {
        let defs = "def num as int | float\ndef flags as dict<str, bool>\n";
        let codes = |s: &str| resolve_src(&format!("{defs}{s}")).unwrap_err();
        assert!(resolve_src(&format!("{defs}num(1)\nflags([('a', true)])")).is_ok());
        // A value of the same name comes first.
        assert!(resolve_src(&format!("{defs}fn num(x: any) -> int = 1\nnum('a')")).is_ok());
        assert_eq!(codes("num"), ["E0201"]);
        assert_eq!(codes("num(1, 2)"), ["E0205"]);
        assert_eq!(codes("num(x=1)"), ["E0424"]);
        assert_eq!(codes("flags(1)"), ["E0401"]);
        assert_eq!(codes("flags([], [])"), ["E0205"]);
    }

    #[test]
    fn function_errors() {
        let codes = |s| resolve_src(s).unwrap_err();
        assert_eq!(codes("fn f() -> int = 1\nfn f() -> int = 2"), ["E0207"]);
        assert_eq!(codes("fn f(x: int, x: int) -> int = x"), ["E0207"]);
        assert_eq!(codes("fn f<T, T>(x: T) -> T = x"), ["E0207"]);
        assert_eq!(codes("fn f(x: int) -> int = x\nf()"), ["E0205"]);
        assert_eq!(
            codes("fn f(x: int) -> int = x\nlet g = f\ng(1, 2)"),
            ["E0205"]
        );
        assert_eq!(codes("print()"), ["E0205"]);
        assert_eq!(codes("fn f(x: itn) -> int = x"), ["E0402"]);
        assert_eq!(codes("fn f(x: T) -> int = 1"), ["E0402"]);
        assert_eq!(
            codes("fn f<T>(x: list<T>) -> T | none = none_value"),
            ["E0201"]
        );
        assert_eq!(codes("let x: list = 1"), ["E0403"]);
        assert_eq!(codes("let x: int<str> = 1"), ["E0403"]);
        assert_eq!(codes("let x: dict<str> = {}"), ["E0403"]);
        assert_eq!(codes("let x: (int, strr) = (1, 'a')"), ["E0402"]);
        // Types (C1): visible in the whole file, apart from values.
        assert!(resolve_src("let x: a = 1\ndef a as list<a> | int\nlet a = 2").is_ok());
        assert!(resolve_src("def a as int\nfn f<a>(x: a) -> a = x\nf('s')").is_ok());
        assert!(resolve_src("fn f(x: a) -> int = 1\ndef a as\n    x: a | none").is_ok());
        assert_eq!(
            codes("fn g() -> int = f(1)\nfn f(x: a) -> int = 1\ndef a as str"),
            ["E0401"]
        );
        assert_eq!(codes("def a as b\ndef b as c\ndef c as a | int"), ["E0701"]);
        assert!(resolve_src("def a as (a, int) | (a -> a) | dict<str, a> | a ! err").is_ok());
        assert_eq!(codes("def a as int\nlet x: a<int> = 1"), ["E0403"]);
        assert_eq!(codes("def a as\n    x: int\nlet a = 1\na(x=1)"), ["E0422"]);
        // Known types (C2): forward, and never from how a value is used.
        let pre = "def d as\n    x: int\n    fn m(n: int, k: int = 0) -> d ! err = ok(self)\n\
                   def w as list<d>\n    fn m2() -> int = 1\n\
                   fn any_of(x: any) -> any = x\nfn id<T>(x: T) -> T = x\n";
        let with = |src: &str| {
            let all = format!("{pre}{src}");
            resolve_src(&all).err().unwrap_or_default()
        };
        for (src, code) in [
            ("d(x=1)->no()", "E0703"),
            ("let v = d(x=1)\nfn f() -> int = v->no()", "E0703"),
            ("fn f(v: list<(int, d)>) -> int = v[0][1]->no()", "E0703"),
            ("fn f(v: dict<str, d>) -> int = v.a->no()", "E0703"),
            ("let v = d(x=1)->m(1)?\nv->no()", "E0703"),
            ("let v = if true then d(x=1) else d(x=2)\nv.y", "E0703"),
            ("w([])[0]->no()", "E0703"),
            ("w([])->m(1)", "E0703"),
            (
                "fn f(v: any) -> int\n    match v:\n        a: d ~> a->no()\n        _ ~> 1",
                "E0703",
            ),
            (
                "fn f(v: d ! err) -> int\n    match v:\n        ok(a) ~> a->no()\n        _ ~> 1",
                "E0703",
            ),
            ("let f = (v: d) => v->no()", "E0703"),
            ("d(x=1)->m('a')", "E0401"),
            // A constant list is checked as a literal.
            ("d(x=1)->m([1])", "E0401"),
            ("d(x=1)->m([1 + 1])", "E0404"),
            ("d(x=1)->m(1, k=1.0 + 1.0)", "E0404"),
            ("[d(x=1)] |> map(v => v->m(1, k=2))", "E0422"),
            ("any_of(1)->m(1, k=2)", "E0422"),
            ("id(d(x=1))->m(1, k=2)", "E0422"),
            ("fn f(v: d | w) -> any = v->m(1, k=2)", "E0422"),
            ("len(w([]) + [1])", ""),
            ("len(w([]))\nmap(w([]), v => v)\nd(x=1) |> any_of", ""),
            ("any_of(1)->no()\nid(d(x=1))->no()", ""),
            ("fn f(v: d | w) -> any = v->no()", ""),
            ("let v: any = d(x=1)\nv->no()", ""),
            ("fn f(v: any) -> int = later->no()\nlet later = d(x=1)", ""),
            (
                "fn f(v: any) -> int = later->no()\nlet later: d = d(x=1)",
                "E0703",
            ),
            (
                "let v = true and 5\nid(v)\nfn f(b: bool) -> int = 1\nf(v)",
                "",
            ),
            ("let v = d(x=1)\nlet v = any_of(v)\nv->no()", ""),
        ] {
            let want: Vec<&str> = (!code.is_empty()).then_some(code).into_iter().collect();
            assert_eq!(with(src), want, "{src}");
        }
        // Local fns (M6): visible from their line on; no mutual recursion.
        assert!(resolve_src("let v = if true:\n    fn g() -> int = 1\n    g()\nelse: 0").is_ok());
        assert_eq!(
            codes("let v = if true:\n    let t = g()\n    fn g() -> int = 1\n    t\nelse: 0"),
            ["E0201"]
        );
        assert_eq!(
            codes("fn f() -> int\n    fn g() -> int = h()\n    fn h() -> int = 1\n    g()"),
            ["E0204"]
        );
        // `_` partials (M6) get the lambda's signature.
        assert!(resolve_src("fn f(x: int) -> int = x\nf(_)").is_ok());
        assert_eq!(
            codes("fn f(x: int, y: int) -> int = x\nlet g = f(1, _)\ng(1, 2)"),
            ["E0205"]
        );
        assert_eq!(codes("let g = (a, b) => a\ng(1)"), ["E0205"]);
        assert_eq!(codes("let g = (a, a) => a"), ["E0207"]);
        assert_eq!(codes("fn f(x: int) -> int = x\nf(x=1)"), ["E0424"]);
        // In main, a later `let` is still E0203; from a fn body it is fine.
        assert_eq!(codes("print(y)\nlet y = 1"), ["E0203"]);
        assert!(resolve_src("fn f() -> int = y\nlet y = 1").is_ok());
        // Fine: dynamic callee, and correct counts.
        assert!(
            resolve_src("fn f(x: int) -> int = x\nlet h = if true then f else f\nh(1, 2)").is_ok()
        );
        assert!(resolve_src("fn f<T>(x: T, d: list<list<T>>) -> T | any ! err = x").is_ok());
        assert!(
            resolve_src("fn f<T>(x: T, d: dict<str, list<T>>) -> (T, any) ! err = ok((x, d))")
                .is_ok()
        );
    }

    #[test]
    fn generic_call_expected_type() {
        // E0404: the type variables of a generic call are what the expected
        // type makes them (S20).
        let pre = "def m as dict<str, bool>\ndef b as\n    v: int\n\
                   def c as list<int>\n    fn n() -> int = 1\n\
                   fn g(x: dict<str, bool>) -> int = 1\nfn h(x: m) -> int = 1\n\
                   fn k(xs: list<int>) -> int = 1\nfn kb(xs: list<b>) -> int = 1\n\
                   fn r(x: int ! err) -> int = 1\nfn o(x: int | none) -> int = 1\n\
                   fn wrap<T>(x: T) -> list<T> = [x]\nfn id<T>(x: T) -> T = x\n\
                   fn two(x: int) -> int = x\noverload fn two(x: str) -> int = 0\n";
        let with = |src: &str| {
            let all = format!("{pre}{src}");
            resolve_src(&all).err().unwrap_or_default()
        };
        for (src, code) in [
            ("g(dict([('a', 3)]))", "E0404"),
            ("g(dict([(1, true)]))", "E0404"),
            ("h(dict([('a', 3)]))", "E0404"),
            ("k(wrap('a'))", "E0404"),
            ("k(wrap(wrap(1)))", "E0404"),
            ("k(id(wrap('a')))", "E0404"),
            ("r(ok('a'))", "E0404"),
            ("o(get({'a': 'x'}, 'a'))", "E0404"),
            ("g(id({'a': 1}))", "E0404"),
            // Unknown or partly known: accepted.
            (
                "g(dict([('a', true)]))\nh(dict([('a', false)]))\ng(dict([]))",
                "",
            ),
            ("let ps = [('a', 1)]\ng(dict(ps))", ""),
            ("g(dict([(s, 1) for s in ['a']]))", ""),
            ("fn f(x: any) -> int = g(dict([('a', x)]))", ""),
            (
                "fn f<V>(x: dict<str, V>) -> int = 1\nf(dict([('a', 3)]))",
                "",
            ),
            ("fn f<V>(v: V) -> int = g(dict([('a', v)]))", ""),
            ("k(wrap(1))\nkb(wrap(b(v=1)))\no(get({'a': 1}, 'a'))", ""),
            (
                "k(map([1], x => x))\nk(map([1], two))\nk(map([1], str))",
                "",
            ),
            ("len(wrap(c([1])))\nlen(id(c([1])))\ntwo(id('a'))", ""),
        ] {
            let want: Vec<&str> = (!code.is_empty()).then_some(code).into_iter().collect();
            assert_eq!(with(src), want, "{src}");
        }
    }

    #[test]
    fn values_that_never_fit_their_annotation() {
        // E0404 (E0401 for a literal) where a `let`, a declared result or a
        // default has a known type that can never match (M10).
        let pre = "def m as dict<str, int>\ndef c as dict<str, int>\n    fn n() -> int = 1\n\
                   def r as\n    x: int\n@state\ndef s as\n    n: int = 0\n\
                   fn name() -> str = 'x'\nfn any_of(x: any) -> any = x\n\
                   fn id<T>(x: T) -> T = x\nfn first<T>(xs: list<T>) -> T | none = none\n\
                   fn p(t: str) -> int ! err = ok(1)\nlet l: list<int> = [1]\n";
        let with = |src: &str| {
            let all = format!("{pre}{src}");
            resolve_src(&all).err().unwrap_or_default()
        };
        for (src, want) in [
            // Bindings.
            ("let d: dict<str, int> = l", &["E0404"][..]),
            ("let d: m = l", &["E0404"]),
            ("let d: m = name()", &["E0404"]),
            ("let d: int = if true then 1 else name()", &["E0404"]),
            ("let d: int = if true then 1 else 'a'", &["E0401"]),
            (
                "let d: int = match 1:\n    1 ~> name()\n    _ ~> 2",
                &["E0404"],
            ),
            ("let d: int -> int = name", &["E0404"]),
            ("fn f() -> int\n    let d: str = len(l)\n    1", &["E0404"]),
            ("let d: dict<str, int> = c({})", &["E0404"]),
            // (`{'a': 1}`, a constant, is E0401 in `codegen.rs`.)
            ("let d: c = {'a': len(l)}", &["E0404"]),
            ("let d: r = s()", &["E0404"]),
            // Results.
            ("fn f() -> m = l", &["E0404"]),
            ("fn f() -> int = 'a'", &["E0401"]),
            (
                "fn f(b: bool) -> int\n    if b: 1\n    else: name()",
                &["E0404"],
            ),
            (
                "fn f(b: bool) -> int = if b then name() else name()",
                &["E0404", "E0404"],
            ),
            (
                "fn f(n: int) -> int\n    | 0 ~> name()\n    | _ ~> n",
                &["E0404"],
            ),
            ("fn f() -> int ! err = len(l)", &["E0404"]),
            ("fn f() -> int ! err = p('1')?", &["E0404"]),
            ("fn f() -> int = p('1')", &["E0404"]),
            ("fn f() -> int = err('no')", &["E0404"]),
            (
                "fn f() -> int\n    fn g() -> str = len(l)\n    1",
                &["E0404"],
            ),
            (
                "def e as\n    x: int\n    fn f() -> int = name()",
                &["E0404"],
            ),
            ("fn a(f: int -> int) -> int = 1\na(x => name())", &["E0404"]),
            ("let f: int -> str = x => x + 1", &["E0404"]),
            // Defaults.
            ("fn f(x: int = name()) -> int = x", &["E0404"]),
            ("def e as\n    x: int = name()", &["E0404"]),
            ("@acc(t: int = name())\nfn f(n: int) -> int = t", &["E0404"]),
            // What may fit.
            (
                "let d: dict<str, int> = {}\nlet e: m = d\nlet f: dict<str, int> = e",
                &[],
            ),
            ("let d: c = c({})\nlet e: r = r(x=1)", &[]),
            (
                "let d: int = any_of(1)\nlet e: int = id(1)\nlet f: int | none = first(l)",
                &[],
            ),
            (
                "let d: str | none = none\nlet e: int | none = if true then 1 else none",
                &[],
            ),
            ("fn f() -> int ! err\n    let n = p('1')?\n    ok(n)", &[]),
            ("fn f() -> int ! err = p('1')", &[]),
            (
                "fn f(b: bool) -> int ! err = if b then err('no') else ok(1)",
                &[],
            ),
            ("fn f(b: bool) -> int | none = if b then 1 else none", &[]),
            (
                "fn f<T>(x: T) -> T = x\nfn g<T>(x: list<T>) -> T = x[0]",
                &[],
            ),
            ("fn f() -> c = c({})\nfn g(x: c) -> int = x->n()", &[]),
            (
                "fn f(b: bool) -> int\n    if b: 1\n    else: assert false",
                &[],
            ),
            ("fn f(x: int = len(l), y: str = name()) -> int = x", &[]),
            ("let f: int -> int = x => x + 1\nlet g: any = x => x", &[]),
        ] {
            assert_eq!(with(src), want, "{src}");
        }
    }
}
