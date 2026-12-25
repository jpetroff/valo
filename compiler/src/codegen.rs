//! # Code generation (`codegen.rs`)
//!
//! **What this file is:** the last compiler stage. It walks the syntax tree
//! and emits register-machine instructions (`valo_vm::opcode::Instr`) into a
//! function prototype (`valo_vm::chunk::Proto`), deciding which register holds
//! each intermediate value.
//!
//! **Pipeline position:** `ast::Program` + `resolve::Resolved` in →
//! `valo_vm::chunk::Program` out → `Vm::run`. Entry point: `compile`.
//!
//! **Textbook chapter:** `docs/impl/06-code-generation.md`.
//!
//! ## Technique (Lua `lcode.c` style, plan D1)
//!
//! - `FuncState::expr(e, dst)` compiles expression `e` so that its value ends
//!   up in register `dst`. The caller chooses `dst`.
//! - Temporaries are allocated stack-like above `dst` (`alloc`) and released
//!   in reverse order (`free_to`), so the register count stays small.
//! - Every emitted instruction records the span of the AST node responsible
//!   for it (`emit`), which is how runtime errors know their source location.
//!
//! Example: `(1 + 2) * 3` into R0
//!
//! ```text
//! LOADI 0 1     ; R0 = 1          lhs of + into dst
//! LOADI 1 2     ; R1 = 2          rhs of + into a temporary
//! ADD   0 0 1   ; R0 = R0 + R1    R1 freed
//! LOADI 1 3     ; R1 = 3          rhs of * reuses R1
//! MUL   0 0 1   ; R0 = R0 * R1
//! ```
//!
//! ## Where to change things
//!
//! | I want to…                                  | Look at                                          |
//! |---------------------------------------------|--------------------------------------------------|
//! | compile a new expression kind               | `FuncState::expr`, add a `match` arm              |
//! | compile a new top-level item (`def`)        | `compile`, the `for item in &program.items` loop  |
//! | change how a function is compiled           | `compile_function` (parameters, body, `RETURN`)   |
//! | change how closures capture (M6)            | `FuncState::closure` (descriptors), `FuncState::lambda` (names) |
//! | change how calls are compiled               | `FuncState::call` (the argument window)           |
//! | change own calls and loops (S31)            | `FuncState::own_tail_call`, `own_loop` (`TAKE`, `LOOP`) |
//! | change how defaults and start values are computed | the prologue loop in `compile_function` (`JMPIFSET`) |
//! | change what counts as a tail position       | `FuncState::expr_at` and its callers (`if_expr`, `block`) |
//! | change how names are loaded                 | `FuncState::name` (`GETGLOBAL`, `MOVE`, `GETUPVAL`, `GETSELF`) |
//! | map an operator to an opcode                | `ExprKind::Binary` arm (`let opcode = match op`) |
//! | add a constant type                         | `ConstKey` + `FuncState::constant` + `Const` in `vm/src/chunk.rs` |
//! | change string interpolation (M7)            | `FuncState::interp` (`CONCAT`)                   |
//! | compile a branch / jump                     | `emit_jmp` + `patch_here` (backpatching); see `if_expr`, `logic`, `compare` |
//! | change how blocks use registers             | `FuncState::block`                               |
//! | add an optimisation (constant folding…)     | `FuncState::expr` (see the `-<literal>` fold)    |
//! | change register limits                      | `MAX_REGS`, `FuncState::alloc`                   |
//! | change debug info for locals (debugger, D3)  | `FuncState::declare_local`, `close_locals`        |
//! | change annotation checks (M10)              | `Types::lower`, `FuncState::check_annotation` (`CHECKTYPE`, E0401), `Proto::ret_type` in `compile_function` |
//! | change calls of an alias (§7.1)             | `FuncState::alias_call` (`CHECKTYPE` after the call or the value) |
//!
//! ## Functions and calls (M4)
//!
//! - Every `fn` and lambda becomes its own `Proto`, compiled by its own
//!   `FuncState` (`compile_function`); top-level fns are children of
//!   `<main>`, local fns and lambdas of the function they appear in
//!   (`Proto::protos`). Parameters are `R0..R(arity-1)`.
//! - Closures (M6): the enclosing function turns the resolver's capture
//!   list into `Proto::upvals` (where `CLOSURE` copies each value from); a
//!   captured name compiles to `GETUPVAL`, a local fn's own name to
//!   `GETSELF`.
//! - Top-level fns are hoisted (plan D4): `<main>` starts with
//!   `CLOSURE r k; SETGLOBAL r g` for each of them, before any other code.
//! - A call reserves a *window* of consecutive registers
//!   `[base, base+1, …, base+n]` first — callee, then the arguments — and
//!   only then evaluates into it (`FuncState::call`). `CALL base n` leaves
//!   the result in `base`.
//!
//! ```text
//! f(1, g(2))  into R0       R0 = window base (dst is the top register)
//!   GETGLOBAL 0 f           callee
//!   LOADI     1 1           argument 1
//!   GETGLOBAL 2 g           argument 2 = inner call, window [2, 3]
//!   LOADI     3 2
//!   CALL      2 1           R2 = g(2)
//!   CALL      0 2           R0 = f(R1, R2)
//! ```
//!
//! Code generation error codes: E0301 limit exceeded, E0009 not supported yet.
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `HashMap<i64, u16>` — dictionary for constant deduplication (*Structs*).
//! - `fn finish(mut self)` — consumes the `FuncState` and returns its parts
//!   (*Ownership and borrowing*).
//! - `i16::try_from(n)` — checked narrowing conversion (*Integer types and casts*).
//! - `let Ok(k) = ... else { ... }` (*Pattern matching*).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use valo_vm::builtins::{NATIVES, native_id};
use valo_vm::capability::Needs;
use valo_vm::chunk::{
    Const, FileDesc, FnSig, GlobalDesc, GlobalKind, HostImport, LocalInfo, NativeId, Program,
    Proto, SrcSpan, StateType, Type, TypeCheck, TypeId, UpvalDesc, UpvalSrc,
};
use valo_vm::opcode::{Instr, MAX_SJ, MIN_SJ, OpCode};
use valo_vm::text::Re;
use valo_vm::value::Value;

use crate::ast::{
    Arg, BinOp, Binding, CmpLink, CmpOp, DefBody, Expr, ExprKind, FnDef, Item, Lambda,
    LambdaOrigin, LogicOp, Match, NodeId, Param, Pattern, PatternKind, SELF, StrPart, TextPat,
    TypeDef, TypeExpr, UnaryOp, With,
};
use crate::diagnostic::Diagnostic;
use crate::headers;
use crate::modules::Module;
use crate::pattern::{always_taken, is_irrefutable};
use crate::resolve::{
    BindingId, CaptureFrom, Family, GlobalId, GlobalSlot, LambdaTypes, Res, Resolved, Slot,
    StateSet,
};
use crate::span::{SourceMap, Span};
use crate::types::{Types, constant_value, literal_mismatch, literal_value};

/// Code generation options.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Emit `ECHO` after every top-level expression (`valo --echo`).
    pub echo: bool,
}

/// Compile a parsed and resolved program: one prototype per module
/// (`compile_module`), in the same order.
pub fn compile(
    modules: &[Module],
    resolved: &Resolved,
    sm: &SourceMap,
    opts: Options,
) -> Result<Program, Vec<Diagnostic>> {
    let mut protos = Vec::new();
    let mut diags = Vec::new();
    for m in modules {
        match compile_module(m, resolved, sm, opts) {
            Ok(p) => protos.push(Rc::new(p)),
            Err(ds) => diags.extend(ds),
        }
    }
    if !diags.is_empty() {
        return Err(diags);
    }
    // The main file comes last.
    let main = protos.pop().expect("a program has a main file");
    let (imports, slots) = host_imports(modules, resolved, protos.iter().chain([&main]));
    Ok(Program {
        inits: protos,
        main,
        globals: resolved
            .globals
            .iter()
            .enumerate()
            .map(|(i, g)| GlobalDesc {
                name: g.name.as_str().into(),
                kind: match g.slot {
                    GlobalSlot::Native(i) => GlobalKind::Native(NativeId(i)),
                    GlobalSlot::Fn | GlobalSlot::Let => GlobalKind::User,
                    // Nothing reads the slot of one that is not used.
                    GlobalSlot::Host => {
                        (slots.get(&(i as u32))).map_or(GlobalKind::User, |n| GlobalKind::Host(*n))
                    }
                },
            })
            .collect(),
        types: resolved.types.clone(),
        natives: (0..NATIVES.len()).map(native_sig).collect(),
        files: sm
            .files()
            .iter()
            .map(|f| FileDesc {
                name: f.name.as_str().into(),
                base: f.base,
                std: f.std,
                line_starts: f.line_starts.clone(),
            })
            .collect(),
        // Found by `capabilities.rs` in the finished program.
        needs: Needs::default(),
        exports: resolved.exports.clone(),
        imports,
    })
}

/// The functions of the application that `protos` use, in the order of their
/// declaration, and the place of each by its global slot (12.3).
fn host_imports<'p>(
    modules: &[Module],
    resolved: &Resolved,
    protos: impl Iterator<Item = &'p Rc<Proto>>,
) -> (Vec<HostImport>, HashMap<u32, u32>) {
    let mut out = Vec::new();
    let mut slots = HashMap::new();
    if !modules.iter().any(|m| m.app) {
        return (out, slots);
    }
    let mut used = HashSet::new();
    let mut todo: Vec<&Rc<Proto>> = protos.collect();
    while let Some(p) = todo.pop() {
        let reads = |i: &&Instr| i.op() == Ok(OpCode::GETGLOBAL);
        used.extend(p.code.iter().filter(reads).map(|i| u32::from(i.bx())));
        todo.extend(&p.protos);
    }
    for m in modules.iter().filter(|m| m.app) {
        for item in &m.program.items {
            let Item::Fn(d) = item else { continue };
            let Some(Some(Res::Global(g))) = resolved.lets.get(&d.id) else {
                continue;
            };
            if !used.contains(&g.0) {
                continue;
            }
            slots.insert(g.0, out.len() as u32);
            out.push(HostImport {
                name: resolved.globals[g.0 as usize].name.as_str().into(),
                params: d.params.iter().map(|p| p.name.as_str().into()).collect(),
                sig: signature(&d.params, d.ret.as_ref(), None, resolved.types()),
                span: d.name_span.into(),
            });
        }
    }
    (out, slots)
}

/// Compile the top level of one file: `<main>`, or `<module json>` for an
/// imported one.
///
/// It first creates every top-level fn and constructor (`CLOSURE` + `SETGLOBAL`, hoisting,
/// plan D4). Then every top-level expression is evaluated into a temporary
/// (and echoed with `--echo`); every top-level `let` stores its value into a
/// global slot (`SETGLOBAL`). It ends with `LOADUNIT` + `RETURN`.
fn compile_module(
    m: &Module,
    resolved: &Resolved,
    sm: &SourceMap,
    opts: Options,
) -> Result<Proto, Vec<Diagnostic>> {
    let file = &sm.files()[m.file];
    let start = Span::new(file.base as usize, file.base as usize);
    let name = match &m.name {
        Some(n) => format!("<module {n}>"),
        None => "<main>".to_string(),
    };
    let mut fs = FuncState::new(&name, start, resolved, sm);
    let mut diags = Vec::new();
    for item in &m.program.items {
        if let Item::Def(d) = item {
            if let Err(ds) = fs.constructor(d) {
                diags.extend(ds);
            }
            for f in &d.methods {
                if let Err(ds) = fs.top_level_fn(f) {
                    diags.extend(ds);
                }
            }
        }
        let Item::Fn(d) = item else { continue };
        if d.overload.is_some() || d.native {
            continue; // compiled with the first member of its family; no body
        }
        if let Some(family) = resolved.families.get(&d.id) {
            let r = compile_family(m, d, family, &mut fs, resolved, sm);
            if let Err(ds) = r {
                diags.extend(ds);
            }
            continue;
        }
        if let Err(ds) = fs.top_level_fn(d) {
            diags.extend(ds);
        }
    }
    // EXTEND: new `Item` kinds get arms here.
    for item in &m.program.items {
        match item {
            // Already created by the prologue above.
            Item::Fn(_) | Item::Def(_) => {}
            Item::Expr(e) => {
                let dst = fs.alloc(e.span);
                fs.expr(e, dst);
                if opts.echo {
                    fs.emit(Instr::abc(OpCode::ECHO, dst, 0, 0), e.span);
                }
                // An `err` must not be dropped silently at the top level
                // (Q23): the lenient `TRY` (C=1) passes every other value.
                fs.emit(Instr::abc(OpCode::TRY, dst, dst, 1), e.span);
                fs.free_to(dst);
            }
            Item::Let(b) => {
                let tmp = fs.alloc(b.init.span);
                fs.let_init(b, &m.qualified(&b.name), tmp);
                // `let _ = …` has no slot: the value is evaluated and
                // discarded. (Top-level `let`s are never locals.)
                if let Some(Res::Global(g)) = resolved.lets.get(&b.id).copied().flatten() {
                    let bx = fs.global_index(g, b.name_span);
                    fs.emit(Instr::abx(OpCode::SETGLOBAL, tmp, bx), b.name_span);
                }
                fs.free_to(tmp);
            }
        }
    }
    let end = Span::new(file.end() as usize, file.end() as usize);
    let r = fs.alloc(end);
    fs.emit(Instr::abc(OpCode::LOADUNIT, r, 0, 0), end);
    fs.emit(Instr::abc(OpCode::RETURN, r, 0, 0), end);
    match fs.finish() {
        Ok(p) if diags.is_empty() => Ok(p),
        Ok(_) => Err(diags),
        Err(ds) => {
            diags.extend(ds);
            Err(diags)
        }
    }
}

/// Compile an overload family (O1): `CLOSURE` for every member, then for the
/// dispatcher, which captures the members and goes into the family's global
/// slot. (The members need no slots of their own.)
///
/// The dispatcher of `add(a: int, b: int)` / `add(a: float, b: float)`:
///
/// ```text
///   ISTYPE   0 0     ; a: int?  then skip the jump
///   JMP      to 7
///   ISTYPE   1 1     ; b: int?
///   JMP      to 7
///   GETUPVAL 2 0     ; the first member
///   MOVE …; TAILCALL 2 2
///   …                ; pc 7: the same for float
///   NOMATCH  0 2     ; R0209
/// ```
///
/// Parameters the caller omitted hold `Missing`, which is passed on, so the
/// member's own prologue computes its default.
fn compile_family(
    m: &Module,
    first: &FnDef,
    family: &Family,
    fs: &mut FuncState,
    resolved: &Resolved,
    sm: &SourceMap,
) -> Result<(), Vec<Diagnostic>> {
    let name = m.qualified(&first.name);
    let span = first.name_span;
    let defs: Vec<&FnDef> = family
        .members
        .iter()
        .filter_map(|id| {
            m.program.items.iter().find_map(|i| match i {
                Item::Fn(d) if d.id == *id => Some(d),
                _ => None,
            })
        })
        .collect();
    let Some(Some(Res::Global(g))) = resolved.lets.get(&first.id).copied() else {
        return Ok(());
    };
    let mut diags = Vec::new();
    let mut regs = Vec::new();
    let mut sigs = Vec::new();
    for d in &defs {
        match compile_function(&name, d.name_span, Source::of(d), resolved, sm) {
            Ok(p) => {
                sigs.extend(p.sigs.iter().cloned());
                let k = fs.child(p, d.name_span);
                let r = fs.alloc(d.name_span);
                fs.emit(Instr::abx(OpCode::CLOSURE, r, k), d.name_span);
                regs.push(r);
            }
            Err(ds) => diags.extend(ds),
        }
    }
    if !diags.is_empty() {
        return Err(diags);
    }
    let mut ds = FuncState::new(&name, span, resolved, sm);
    for p in &first.params {
        ds.alloc(p.span);
    }
    let arity = first.params.len().min(255) as u8;
    let required: Vec<usize> = (0..first.params.len())
        .filter(|&i| first.params[i].default.is_none())
        .collect();
    ds.proto.arity = arity;
    ds.proto.required = required.len().min(255) as u8;
    ds.proto.sigs = sigs;
    ds.proto.overloads = resolved
        .sig(Res::Global(g))
        .map(|s| &s.overloads[..])
        .unwrap_or_default()
        .iter()
        .map(|&i| resolved.sigs[i].label(&name, sm).0.into())
        .collect();
    ds.proto.upvals = regs
        .iter()
        .map(|&r| UpvalDesc {
            src: UpvalSrc::Reg(r),
            // Not a variable of the user: hidden in the debugger.
            name: format!("${}", first.name).into(),
        })
        .collect();
    for &c in &family.order {
        let mut next = Vec::new();
        for &i in &required {
            let p = &defs[c].params[i];
            let types = resolved.types();
            let ty = p.ann.as_ref().map_or(Type::Any, |t| types.lower(t));
            let ty = ty.outer(types.table);
            if ty.accepts_all() {
                continue;
            }
            let k = ds.check(ty, &p.name, span);
            ds.emit(Instr::abx(OpCode::ISTYPE, i as u8, k), span);
            next.push(ds.emit_jmp(span));
        }
        let base = ds.alloc(span);
        let Ok(c) = u8::try_from(c) else {
            return Err(vec![Diagnostic::new(
                "E0301",
                "too many members in an overload family (max 256)",
                span,
            )]);
        };
        ds.emit(Instr::abc(OpCode::GETUPVAL, base, c, 0), span);
        for i in 0..arity {
            let r = ds.alloc(span);
            ds.emit(Instr::abc(OpCode::MOVE, r, i, 0), span);
        }
        ds.emit(Instr::abc(OpCode::TAILCALL, base, arity, 0), span);
        ds.free_to(base);
        for at in next {
            ds.patch_here(at);
        }
    }
    let n = ds.proto.required;
    ds.emit(Instr::abc(OpCode::NOMATCH, 0, n, 0), span);
    let k = fs.child(ds.finish()?, span);
    let r = fs.alloc(span);
    fs.emit(Instr::abx(OpCode::CLOSURE, r, k), span);
    let bx = fs.global_index(g, span);
    fs.emit(Instr::abx(OpCode::SETGLOBAL, r, bx), span);
    fs.free_to(regs.first().copied().unwrap_or(r));
    Ok(())
}

/// The declared types of parameters (S32).
fn declared_params(params: &[Param], types: Types<'_>) -> Vec<Type> {
    let lower = |p: &Param| p.ann.as_ref().map_or(Type::Any, |t| types.lower(t));
    params.iter().map(lower).collect()
}

/// The signature of a function (S32).
fn signature(
    params: &[Param],
    ret: Option<&TypeExpr>,
    types: Option<&LambdaTypes>,
    all: Types<'_>,
) -> FnSig {
    let mut sig = FnSig {
        params: declared_params(params, all),
        ret: ret.map_or(Type::Any, |t| all.lower(t)),
        declared: ret.is_some(),
    };
    let Some(t) = types else { return sig };
    // What a lambda inherits from a type variable is not "any type you
    // like", as in a generic fn: it is not known.
    let known = |u: &Type| if t.checked { erased(u) } else { u.clone() };
    for ((p, own), u) in params.iter().zip(&mut sig.params).zip(&t.params) {
        if p.ann.is_none() {
            *own = known(u);
        }
    }
    FnSig {
        ret: known(&t.ret),
        declared: true,
        ..sig
    }
}

/// `t` with `any` for its type variables, but not for those that say what a
/// function in it takes.
fn erased(t: &Type) -> Type {
    let all = |ts: &[Type]| ts.iter().map(erased).collect();
    let one = |t: &Type| Box::new(erased(t));
    match t {
        Type::Var(_) => Type::Any,
        Type::List(t) => Type::List(one(t)),
        Type::Tuple(ts) => Type::Tuple(all(ts)),
        Type::Dict(k, v) => Type::Dict(one(k), one(v)),
        Type::Union(_) if t.accepts_all() => Type::Any,
        Type::Union(ts) => Type::Union(all(ts)),
        Type::Result(t, e) => Type::Result(one(t), e.clone()),
        Type::Fn(params, ret) => Type::Fn(params.clone(), one(ret)),
        other => other.clone(),
    }
}

/// The declared types of a built-in, from its header. (`self` of a method is
/// not counted: `NativeDef::required`.)
pub(crate) fn native_sig(i: usize) -> FnSig {
    let (native, def) = (&NATIVES[i], &headers::header(i).def);
    FnSig {
        params: declared_params(&def.params[native.hidden()..], Types::BUILTIN),
        ret: (def.ret.as_ref()).map_or(Type::Any, |t| Types::BUILTIN.lower(t)),
        declared: true,
    }
}

/// What a function consists of.
#[derive(Clone, Copy)]
struct Source<'e> {
    params: &'e [Param],
    /// The accumulators (S31).
    accs: &'e [Param],
    ret: Option<&'e TypeExpr>,
    body: &'e Expr,
    /// Of a lambda: the types it has besides its annotations (S32).
    types: Option<&'e LambdaTypes>,
}

impl<'e> Source<'e> {
    fn of(d: &'e FnDef) -> Source<'e> {
        Source {
            params: &d.params,
            accs: &d.accs,
            ret: d.ret.as_ref(),
            body: &d.body,
            types: None,
        }
    }
}

/// Compile one function (a `fn`, a local `fn` or a lambda) into its own
/// prototype: parameters, then accumulators (S31) in `R0..`, the body into the next register, then
/// `RETURN`. Its captures (`Proto::upvals`) are filled in by the enclosing
/// function (`FuncState::closure`), which knows their registers.
fn compile_function(
    name: &str,
    def_span: Span,
    source: Source<'_>,
    resolved: &Resolved,
    sm: &SourceMap,
) -> Result<Proto, Vec<Diagnostic>> {
    let Source {
        params,
        accs,
        ret,
        body,
        types,
    } = source;
    let mut fs = FuncState::new(name, def_span, resolved, sm);
    for p in params.iter().chain(accs) {
        let r = fs.alloc(p.span);
        if let Some(Some(Res::Local(b))) = resolved.lets.get(&p.id).copied() {
            fs.declare_local(b, r);
        }
    }
    fs.proto.arity = params.len().min(255) as u8;
    fs.proto.required = params
        .iter()
        .filter(|p| p.default.is_none())
        .count()
        .min(255) as u8;
    fs.proto.accs = accs.len().min(255) as u8;
    let checked = types.filter(|t| t.checked);
    let inherited = checked.map_or(&[][..], |t| &t.params[..]);
    fs.prologue(params, 0, "parameter", name, inherited);
    // After the checks of the parameters: a start value may use them.
    fs.prologue(accs, params.len(), "accumulator", name, &[]);
    fs.body_start = fs.proto.code.len();
    fs.proto.ret_type = ret
        .map(|t| resolved.types().lower(t))
        .or_else(|| checked.map(|t| t.ret.clone()))
        .filter(|t| !t.accepts_all());
    fs.proto.sigs = vec![signature(params, ret, types, resolved.types())];
    let dst = fs.alloc(body.span);
    // The body is in tail position: a call there becomes TAILCALL (M5).
    fs.expr_at(body, dst, true);
    fs.emit(Instr::abc(OpCode::RETURN, dst, 0, 0), body.span);
    fs.finish()
}

/// The constructor of a record (C1): a function whose parameters are the
/// fields, checked like the parameters of a fn. Calls always pass a value (or
/// `Missing`) for every field, so all of them count as required. The
/// constructor of a class (C2) has one parameter, the value it wraps.
fn compile_constructor(
    name: &str,
    d: &TypeDef,
    fields: &[Param],
    (id, plain): (TypeId, bool),
    resolved: &Resolved,
    sm: &SourceMap,
) -> Result<Proto, Vec<Diagnostic>> {
    let mut fs = FuncState::new(name, d.name_span, resolved, sm);
    for p in fields {
        let r = fs.alloc(p.span);
        if let Some(Some(Res::Local(b))) = resolved.lets.get(&p.id).copied() {
            fs.declare_local(b, r);
        }
    }
    fs.proto.arity = fields.len().min(255) as u8;
    fs.proto.required = fs.proto.arity;
    let what = match d.body {
        DefBody::Record(_) => "field",
        _ => "parameter",
    };
    fs.prologue(fields, 0, what, name, &[]);
    // The constructor of a `@state` type makes a state (S38).
    let states = match resolved.types[id.0 as usize]
        .body
        .own()
        .and_then(|t| t.state)
    {
        Some(StateType::Value { states, .. }) if !plain => Some(states),
        _ => None,
    };
    fs.proto.sigs = vec![FnSig {
        params: declared_params(fields, resolved.types()),
        ret: resolved.types().named(states.unwrap_or(id)),
        declared: true,
    }];
    let Ok(bx) = u16::try_from(id.0) else {
        return Err(vec![Diagnostic::new(
            "E0301",
            "too many types (max 65536)",
            d.name_span,
        )]);
    };
    let dst = fs.alloc(d.name_span);
    fs.emit(Instr::abx(OpCode::NEWOBJ, dst, bx), d.name_span);
    if states.is_some() {
        let f = fs.alloc(d.name_span);
        let value = fs.alloc(d.name_span);
        fs.native(f, "state::new", d.name_span);
        fs.emit(Instr::abc(OpCode::MOVE, value, dst, 0), d.name_span);
        fs.emit(Instr::abc(OpCode::CALL, f, 1, 0), d.name_span);
        fs.emit(Instr::abc(OpCode::RETURN, f, 0, 0), d.name_span);
        return fs.finish();
    }
    fs.emit(Instr::abc(OpCode::RETURN, dst, 0, 0), d.name_span);
    fs.finish()
}

/// What a call calls.
enum Callee<'e> {
    /// A function value.
    Value(&'e Expr),
    /// A method of this receiver (C2).
    Method(&'e Expr, &'e str),
}

/// How an expression reads a register.
#[derive(Debug, Clone, Copy)]
enum Read {
    /// By this name.
    Name(NodeId),
    /// A lambda or local fn in it captures the value.
    Capture,
}

/// Per-function compilation state (Lua `FuncState`). One per function being
/// compiled (`compile` for `<main>`, `compile_function` for each fn and
/// lambda, `compile_constructor` for each record).
// RUST: `'r` ties the borrowed resolver output to the FuncState's lifetime.
struct FuncState<'r> {
    /// Name resolution results (which slot each name refers to).
    resolved: &'r Resolved,
    /// Source text, for lambda names (`<lambda@3:9>`).
    sm: &'r SourceMap,
    /// Register holding each local binding currently in scope.
    locals: HashMap<BindingId, u8>,
    /// The prototype being filled in.
    proto: Proto,
    /// First free register.
    free_reg: u16,
    /// High-water mark of `free_reg` = number of registers the frame needs.
    max_reg: u16,
    /// Value → index in `proto.consts`, so each constant is stored once.
    consts: HashMap<ConstKey, u16>,
    /// The type check of each parameter and accumulator (index into
    /// `proto.checks`), in register order.
    slot_checks: Vec<Option<u16>>,
    /// Where the body starts.
    body_start: usize,
    /// Reads of parameters that nothing reads afterwards (A3).
    last_reads: HashSet<NodeId>,
    /// Errors found while generating code.
    diags: Vec<Diagnostic>,
}

/// Constant-pool deduplication key. Floats are compared by bit pattern, so
/// `0.0` and `-0.0` stay distinct (and `NaN` would be a valid key).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum ConstKey {
    Int(i64),
    Float(u64),
    Str(Rc<str>),
    Regex(Rc<str>),
}

/// Registers are 8-bit operands.
const MAX_REGS: u16 = 255;

/// `LocalInfo::end_pc` of a local whose scope has not ended yet.
const OPEN: u32 = u32::MAX;

impl<'r> FuncState<'r> {
    /// The code before the body (M4b): a parameter (`what`: or field) that the
    /// caller omitted holds `Missing`; compute its default into its own
    /// register. Defaults run in order, so each may use the parameters before
    /// it.
    ///
    /// ```text
    /// JMPIFSET p +n     ; passed: skip the default
    /// <default → Rp>    ; n instructions
    /// ```
    ///
    /// Then the annotation checks (M10), so that defaults are checked too. In
    /// the callee, so calls through a value are covered as well.
    ///
    /// The start values of accumulators (A2) are computed and checked likewise.
    /// `first`: the register of `params[0]`.
    ///
    /// `inherited`: the types of a lambda's parameters (S32), or empty.
    fn prologue(
        &mut self,
        params: &[Param],
        first: usize,
        what: &str,
        name: &str,
        inherited: &[Type],
    ) {
        for (i, p) in (first..).zip(params) {
            let Some(default) = &p.default else { continue };
            let at = self.proto.code.len();
            self.emit(Instr::asbx(OpCode::JMPIFSET, i as u8, 0), p.span);
            self.expr(default, i as u8);
            self.patch_sbx(at);
        }
        for (i, p) in (first..).zip(params) {
            // (`self` is of the right type: that is how the method was found.)
            if let Some(ann) = p.ann.as_ref().filter(|_| p.name != SELF) {
                let what = format!("{what} {} of {name}", p.name);
                let span = Span::new(p.span.start as usize, ann.span.end as usize);
                // A literal default is checked now (E0401); the runtime check
                // stays, for the values callers pass.
                self.check_literal(ann, &what, p.default.as_ref());
                let k = self.check_annotation(ann, &what, i as u8, span);
                self.slot_checks.push(k);
            } else if let Some(t) = inherited.get(i - first).filter(|t| !t.accepts_all()) {
                let what = format!("{what} {} of {name}", p.name);
                let k = self.check(t.clone(), &what, p.span);
                self.emit(Instr::abx(OpCode::CHECKTYPE, i as u8, k), p.span);
                self.slot_checks.push(Some(k));
            } else {
                self.slot_checks.push(None);
            }
        }
    }

    fn new(name: &str, def_span: Span, resolved: &'r Resolved, sm: &'r SourceMap) -> FuncState<'r> {
        FuncState {
            resolved,
            sm,
            locals: HashMap::new(),
            proto: Proto {
                name: name.into(),
                arity: 0,
                required: 0,
                accs: 0,
                loop_start: None,
                num_regs: 0,
                code: Vec::new(),
                consts: Vec::new(),
                spans: Vec::new(),
                def_span: def_span.into(),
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
            free_reg: 0,
            max_reg: 0,
            consts: HashMap::new(),
            slot_checks: Vec::new(),
            body_start: 0,
            last_reads: HashSet::new(),
            diags: Vec::new(),
        }
    }

    /// Bind a local to register `r` from the next instruction on, and record
    /// it in the debug info (`Proto::locals`). Its range stays open until
    /// `close_locals` (end of block) or `finish` (parameters).
    fn declare_local(&mut self, b: BindingId, r: u8) {
        self.locals.insert(b, r);
        let name = self.resolved.locals[b.0 as usize].name.as_str();
        // Temporaries of a `_` partial (`$a0`) are not user variables.
        if name.starts_with('$') {
            return;
        }
        let name = name.into();
        self.proto.locals.push(LocalInfo {
            name,
            reg: r,
            start_pc: self.proto.code.len() as u32,
            end_pc: OPEN,
        });
    }

    /// End the scope of every local declared since `first` that is still open.
    fn close_locals(&mut self, first: usize) {
        let pc = self.proto.code.len() as u32;
        for l in &mut self.proto.locals[first..] {
            if l.end_pc == OPEN {
                l.end_pc = pc;
            }
        }
    }

    /// Finish the prototype, or return the errors collected on the way.
    // RUST: `mut self` (no `&`) consumes the FuncState; it cannot be used
    // after `finish`, which is exactly right.
    fn finish(mut self) -> Result<Proto, Vec<Diagnostic>> {
        if !self.diags.is_empty() {
            return Err(self.diags);
        }
        self.close_locals(0); // parameters live to the end
        self.proto.num_regs = self.max_reg.max(1) as u8;
        Ok(self.proto)
    }

    /// Append one instruction and remember which source produced it.
    fn emit(&mut self, instr: Instr, span: Span) {
        self.proto.code.push(instr);
        self.proto.spans.push(SrcSpan::from(span));
    }

    /// Reserve the next register. On overflow, report E0301 once and keep
    /// going with a dummy register so code generation can finish.
    fn alloc(&mut self, span: Span) -> u8 {
        if self.free_reg >= MAX_REGS {
            if !self.diags.iter().any(|d| d.code == "E0301") {
                self.diags.push(
                    Diagnostic::new(
                        "E0301",
                        "expression is too complex: more than 255 registers needed",
                        span,
                    )
                    .help("split it into smaller expressions"),
                );
            }
            return (MAX_REGS - 1) as u8;
        }
        let r = self.free_reg as u8;
        self.free_reg += 1;
        self.max_reg = self.max_reg.max(self.free_reg);
        r
    }

    /// Release `reg` and every register above it.
    fn free_to(&mut self, reg: u8) {
        self.free_reg = self.free_reg.min(reg as u16);
    }

    /// Index of a constant in the pool, adding it if new.
    fn constant(&mut self, k: Const, span: Span) -> u16 {
        let key = match &k {
            Const::Int(n) => ConstKey::Int(*n),
            Const::Float(x) => ConstKey::Float(x.to_bits()),
            Const::Str(t) => ConstKey::Str(Rc::clone(t)),
            Const::Regex(r) => ConstKey::Regex(r.source().into()),
        };
        if let Some(&i) = self.consts.get(&key) {
            return i;
        }
        let Ok(i) = u16::try_from(self.proto.consts.len()) else {
            if !self.diags.iter().any(|d| d.code == "E0301") {
                self.diags.push(Diagnostic::new(
                    "E0301",
                    "too many constants in one function (max 65536)",
                    span,
                ));
            }
            return 0;
        };
        self.proto.consts.push(k);
        self.consts.insert(key, i);
        i
    }

    /// Add a nested prototype; returns its `CLOSURE` index.
    fn child(&mut self, p: Proto, span: Span) -> u16 {
        self.proto.protos.push(Rc::new(p));
        u16::try_from(self.proto.protos.len() - 1).unwrap_or_else(|_| {
            if !self.diags.iter().any(|d| d.code == "E0301") {
                self.diags.push(Diagnostic::new(
                    "E0301",
                    "too many functions (max 65536)",
                    span,
                ));
            }
            0
        })
    }

    /// A global's index as a 16-bit `Bx` operand (E0301 if too many).
    fn global_index(&mut self, g: GlobalId, span: Span) -> u16 {
        u16::try_from(g.0).unwrap_or_else(|_| {
            if !self.diags.iter().any(|d| d.code == "E0301") {
                self.diags.push(Diagnostic::new(
                    "E0301",
                    "too many top-level bindings (max 65536)",
                    span,
                ));
            }
            0
        })
    }

    /// Load the value a name refers to into `dst`.
    fn name(&mut self, e: &Expr, dst: u8) {
        match self.resolved.names.get(&e.id).copied() {
            Some(Res::Global(g)) => {
                let bx = self.global_index(g, e.span);
                self.emit(Instr::abx(OpCode::GETGLOBAL, dst, bx), e.span);
            }
            Some(Res::Upvalue { index, .. }) => {
                self.emit(Instr::abc(OpCode::GETUPVAL, dst, index, 0), e.span);
            }
            Some(Res::SelfRef(_)) => self.emit(Instr::abc(OpCode::GETSELF, dst, 0, 0), e.span),
            Some(Res::Local(b)) => {
                let r = self.locals[&b];
                // A local already in `dst` needs no copy.
                if r != dst {
                    let last = self.last_reads.contains(&e.id);
                    let op = if last { OpCode::TAKE } else { OpCode::MOVE };
                    self.emit(Instr::abc(op, dst, r, 0), e.span);
                }
            }
            None => unreachable!("resolver left a name unresolved"),
        }
    }

    /// Load an integer: inline (`LOADI`) if it fits in 16 bits, otherwise via
    /// the constant pool (`LOADK`).
    fn load_int(&mut self, n: i64, dst: u8, span: Span) {
        match i16::try_from(n) {
            Ok(i) => self.emit(Instr::asbx(OpCode::LOADI, dst, i), span),
            Err(_) => {
                let k = self.constant(Const::Int(n), span);
                self.emit(Instr::abx(OpCode::LOADK, dst, k), span);
            }
        }
    }

    /// Load a float (always from the constant pool).
    fn load_float(&mut self, x: f64, dst: u8, span: Span) {
        let k = self.constant(Const::Float(x), span);
        self.emit(Instr::abx(OpCode::LOADK, dst, k), span);
    }

    /// Emit a `JMP` with a placeholder offset; returns its index for
    /// `patch_here` ("backpatching": the target is not known yet).
    fn emit_jmp(&mut self, span: Span) -> usize {
        self.emit(Instr::sj(OpCode::JMP, 0), span);
        self.proto.code.len() - 1
    }

    /// Point the `JMP` at index `at` to the next instruction to be emitted.
    fn patch_here(&mut self, at: usize) {
        // Offsets are relative to the instruction after the jump.
        let offset = self.proto.code.len() as i64 - (at as i64 + 1);
        if !(i64::from(MIN_SJ)..=i64::from(MAX_SJ)).contains(&offset) {
            let s = self.proto.spans[at];
            self.jump_too_far(Span {
                start: s.start,
                end: s.end,
            });
            return;
        }
        self.proto.code[at] = Instr::sj(OpCode::JMP, offset as i32);
    }

    /// E0301, once.
    fn jump_too_far(&mut self, span: Span) {
        if !self.diags.iter().any(|d| d.code == "E0301") {
            self.diags.push(Diagnostic::new(
                "E0301",
                "jump too far: a branch spans more than 8 million instructions",
                span,
            ));
        }
    }

    /// Point the `JMPIFSET` at index `at` to the next instruction (16-bit
    /// offset; E0301 if a default expression is too long).
    fn patch_sbx(&mut self, at: usize) {
        let offset = self.proto.code.len() - (at + 1);
        let Ok(off) = i16::try_from(offset) else {
            if !self.diags.iter().any(|d| d.code == "E0301") {
                let s = self.proto.spans[at];
                self.diags.push(Diagnostic::new(
                    "E0301",
                    "default value too long: more than 32767 instructions",
                    Span {
                        start: s.start,
                        end: s.end,
                    },
                ));
            }
            return;
        };
        let a = self.proto.code[at].a();
        self.proto.code[at] = Instr::asbx(OpCode::JMPIFSET, a, off);
    }

    /// Evaluate `e` into `dst`; `tail` = `e` is in tail position (its value
    /// is the function's result, M5). Tail positions: the fn body, both
    /// branches of an `if` in tail position, the last line of a block in
    /// tail position. A call there is compiled as `TAILCALL`. Operands of
    /// `and`/`or`, comparisons and anything in `<main>` are never tail
    /// positions.
    fn expr_at(&mut self, e: &Expr, dst: u8, tail: bool) {
        if !tail {
            return self.expr(e, dst);
        }
        match &e.kind {
            // Its result is checked after the call (§7.1): no tail call.
            ExprKind::Call { .. } if self.resolved.alias_calls.contains_key(&e.id) => {
                self.expr(e, dst)
            }
            ExprKind::Call {
                callee,
                args,
                piped,
            } => self.call(e, &Callee::Value(callee), args, *piped, dst, true),
            ExprKind::MethodCall {
                recv,
                name,
                args,
                piped,
                ..
            } => self.call(e, &Callee::Method(recv, name), args, *piped, dst, true),
            ExprKind::If {
                cond,
                then_br,
                else_br,
            } => self.if_expr(e, cond, then_br, else_br, dst, true),
            ExprKind::Match(m) => self.match_expr(e, m, dst, true),
            ExprKind::Block(items) => self.block(items, dst, true),
            _ => self.expr(e, dst),
        }
    }

    /// Evaluate `e` into register `dst`.
    /// EXTEND: every new `ExprKind` variant needs an arm here.
    fn expr(&mut self, e: &Expr, dst: u8) {
        match &e.kind {
            ExprKind::Int(n) => self.load_int(*n, dst, e.span),
            ExprKind::Float(x) => self.load_float(*x, dst, e.span),
            ExprKind::Bool(b) => {
                self.emit(Instr::abc(OpCode::LOADBOOL, dst, u8::from(*b), 0), e.span)
            }
            ExprKind::Unit => self.emit(Instr::abc(OpCode::LOADUNIT, dst, 0, 0), e.span),
            ExprKind::Call {
                callee,
                args,
                piped,
            } if self.resolved.alias_calls.contains_key(&e.id) => {
                self.alias_call(e, callee, args, *piped, dst)
            }
            ExprKind::Call {
                callee,
                args,
                piped,
            } => self.call(e, &Callee::Value(callee), args, *piped, dst, false),
            ExprKind::MethodCall {
                recv,
                name,
                args,
                piped,
                ..
            } => self.call(e, &Callee::Method(recv, name), args, *piped, dst, false),
            ExprKind::Pipe { .. } => unreachable!("pipes are removed by desugar.rs"),
            ExprKind::Command { .. } => unreachable!("commands are removed by desugar.rs"),
            ExprKind::Name(_) | ExprKind::Path(_) => self.name(e, dst),
            ExprKind::Unary {
                op: UnaryOp::Neg,
                operand,
            } => {
                // Fold `-<literal>`: same value, no NEG at runtime.
                // (`-n` cannot overflow: the lexer only produces 0..=i64::MAX.)
                match operand.kind {
                    ExprKind::Int(n) => return self.load_int(-n, dst, e.span),
                    ExprKind::Float(x) => return self.load_float(-x, dst, e.span),
                    _ => {}
                }
                self.expr(operand, dst);
                self.emit(Instr::abc(OpCode::NEG, dst, dst, 0), e.span);
            }
            ExprKind::Not(operand) => {
                self.expr(operand, dst);
                self.emit(Instr::abc(OpCode::NOT, dst, dst, 0), e.span);
            }
            ExprKind::Binary { op, lhs, rhs, .. } => {
                let opcode = match op {
                    BinOp::Add => OpCode::ADD,
                    BinOp::Sub => OpCode::SUB,
                    BinOp::Mul => OpCode::MUL,
                    BinOp::Div => OpCode::DIV,
                    BinOp::IDiv => OpCode::IDIV,
                    BinOp::Mod => OpCode::MOD,
                    BinOp::Pow => OpCode::POW,
                };
                // Left operand straight into dst, right operand into a fresh
                // temporary, combine into dst, release the temporary.
                self.expr(lhs, dst);
                let tmp = self.alloc(rhs.span);
                self.expr(rhs, tmp);
                self.emit(Instr::abc(opcode, dst, dst, tmp), e.span);
                self.free_to(tmp);
            }
            ExprKind::Logic {
                op,
                op_span,
                lhs,
                rhs,
            } => self.logic(*op, *op_span, lhs, rhs, dst),
            ExprKind::Compare { first, rest } => self.compare(first, rest, dst),
            ExprKind::If {
                cond,
                then_br,
                else_br,
            } => self.if_expr(e, cond, then_br, else_br, dst, false),
            ExprKind::Match(m) => self.match_expr(e, m, dst, false),
            ExprKind::Block(items) => self.block(items, dst, false),
            ExprKind::Assert(inner) => self.assert(inner, dst),
            ExprKind::Lambda(l) => self.lambda(e, l, None, dst),
            ExprKind::Str(text) => self.load_str(text, dst, e.span),
            ExprKind::Regex(text) => {
                let k = match Re::new(text) {
                    Ok(r) => self.constant(Const::Regex(Rc::new(r)), e.span),
                    // Reported by the lexer.
                    Err(_) => 0,
                };
                self.emit(Instr::abx(OpCode::LOADK, dst, k), e.span);
            }
            ExprKind::None => self.emit(Instr::abc(OpCode::LOADNONE, dst, 0, 0), e.span),
            // `with a as x while c: body` → `state::run([a], (x) => c, (x) => body)`
            // (S38, 10.4; the lambdas are made by `desugar.rs`).
            ExprKind::With(w) => self.with_loop(e, w, dst),
            // `on s.a.b` → `state::changed(s, [i, j])` (10.5).
            ExprKind::Changed { state, .. } => {
                let path = self
                    .resolved
                    .on_paths
                    .get(&e.id)
                    .cloned()
                    .unwrap_or_default();
                let path = path.into_iter().map(i64::from).collect();
                let args = [NArg::Expr(state), NArg::Ints(path)];
                self.native_call(dst, "state::changed", e.span, &args);
            }
            // E0909 was reported.
            ExprKind::On(_) => self.emit(Instr::abc(OpCode::LOADUNIT, dst, 0, 0), e.span),
            // `defer(after=t, key=k) e` → `state::later(x, (x) => e, t, k)`.
            ExprKind::Defer(d) => match &d.state {
                Some(state) => {
                    let args = [
                        NArg::Expr(state),
                        NArg::Expr(&d.body),
                        d.after.as_ref().map_or(NArg::None, NArg::Expr),
                        d.key.as_ref().map_or(NArg::None, NArg::Expr),
                        d.when.as_ref().map_or(NArg::None, NArg::Expr),
                    ];
                    self.native_call(dst, "state::later", e.span, &args);
                }
                // E0907 was reported.
                None => self.emit(Instr::abc(OpCode::LOADUNIT, dst, 0, 0), e.span),
            },
            // `e?` (D26): unwrap an ok, or return the err from this function.
            ExprKind::Try(inner) => {
                self.expr(inner, dst);
                self.emit(Instr::abc(OpCode::TRY, dst, dst, 0), e.span);
            }
            ExprKind::Interp(parts) => self.interp(parts, dst, e.span),
            ExprKind::List(items) => {
                self.sequence(OpCode::NEWLIST, items.iter(), dst, e.span);
            }
            ExprKind::Tuple(items) => {
                self.sequence(OpCode::NEWTUPLE, items.iter(), dst, e.span);
            }
            ExprKind::Dict(entries) => {
                let items = entries.iter().flat_map(|(k, v)| [k, v]);
                self.sequence(OpCode::NEWDICT, items, dst, e.span);
            }
            // `d.key` (C0). The span excludes parentheses around the whole:
            // an error (R0401) shows its source text as the access path.
            ExprKind::Field {
                base,
                name,
                name_span,
            } => {
                self.expr(base, dst);
                let k = self.constant(Const::Str(name.as_str().into()), *name_span);
                self.emit(
                    Instr::abx(OpCode::GETFIELD, dst, k),
                    base.span.to(*name_span),
                );
            }
            // `xs[i]` (M8): the base into dst, the index into a temporary.
            // The span is the whole expression: an index error (R0401)
            // names the access path from its source text.
            ExprKind::Index { base, index } => {
                self.expr(base, dst);
                let tmp = self.alloc(index.span);
                self.expr(index, tmp);
                self.emit(Instr::abc(OpCode::INDEX, dst, dst, tmp), e.span);
                self.free_to(tmp);
            }
            // A built-in by id (desugared comprehensions and `in`, D14):
            // built-in slots are never written, so GETGLOBAL always finds it.
            ExprKind::Builtin(id) => self.emit(Instr::abx(OpCode::GETGLOBAL, dst, *id), e.span),
            ExprKind::In { .. }
            | ExprKind::Text { .. }
            | ExprKind::Slice { .. }
            | ExprKind::Format { .. }
            | ExprKind::Comprehension { .. } => {
                unreachable!("removed by desugar.rs")
            }
        }
    }

    /// A list (M8), tuple or dict literal (C0): the values into consecutive
    /// registers, then one `NEWLIST dst base n` (E0301 if they do not fit:
    /// at most 255 values; a dict entry is two).
    fn sequence<'e>(
        &mut self,
        op: OpCode,
        items: impl Iterator<Item = &'e Expr>,
        dst: u8,
        span: Span,
    ) {
        let items: Vec<&Expr> = items.collect();
        // Values per element: a dict's are a key and a value.
        let per = if op == OpCode::NEWDICT { 2 } else { 1 };
        if items.len() > MAX_REGS as usize {
            if !self.diags.iter().any(|d| d.code == "E0301") {
                let (what, help) = match op {
                    OpCode::NEWLIST => ("list", "join several shorter lists with `+`"),
                    OpCode::NEWTUPLE => ("tuple", "use a list, or tuples inside a tuple"),
                    _ => (
                        "dict",
                        "build it from a list of pairs: dict([(key, value), …] + […])",
                    ),
                };
                let max = MAX_REGS as usize / per;
                self.diags.push(
                    Diagnostic::new(
                        "E0301",
                        format!("{what} literal has too many elements (max {max})"),
                        span,
                    )
                    .help(help),
                );
            }
            return;
        }
        let base = self.free_reg as u8;
        let n = (items.len() / per) as u8;
        for x in items {
            let r = self.alloc(x.span);
            self.expr(x, r);
        }
        self.emit(Instr::abc(op, dst, base, n), span);
        self.free_to(base);
    }

    /// `R[dst]` = the built-in `name`, whose global slot is its number.
    fn native(&mut self, dst: u8, name: &str, span: Span) {
        let id = native_id(name).unwrap_or_else(|| panic!("built-in `{name}` is missing"));
        let bx = self.global_index(GlobalId(u32::from(id.0)), span);
        self.emit(Instr::abx(OpCode::GETGLOBAL, dst, bx), span);
    }

    /// `s->set(a = x, b = y)` → `state::set(s, ['a', 'b'], [x, y])`, and
    /// `s->set(**v)` → `state::put(s, v)` (S38, 10.2).
    fn state_set(&mut self, e: &Expr, recv: &Expr, args: &[Arg], set: &StateSet, dst: u8) {
        let span = e.span;
        if set.queued {
            // In a loop: `state::queue(s, names | none, values | value,
            // immediate)`, the values being lambdas of the state (10.4).
            let values: Vec<&Expr> = args
                .iter()
                .filter_map(|a| match a {
                    Arg::Keyword { value, .. } | Arg::Spread { value, .. } => Some(value),
                    _ => None,
                })
                .collect();
            let (names, values) = match (set.names.is_empty(), values.first()) {
                (true, Some(v)) => (NArg::None, NArg::Expr(v)),
                _ => (NArg::Strs(&set.names), NArg::Exprs(values)),
            };
            let args = [NArg::Expr(recv), names, values, NArg::Bool(set.immediate)];
            return self.native_call(dst, "state::queue", span, &args);
        }
        let base = if u16::from(dst) + 1 == self.free_reg {
            dst
        } else {
            self.alloc(span)
        };
        let state = self.alloc(recv.span);
        if set.names.is_empty() {
            let value = self.alloc(span);
            self.native(base, "state::put", span);
            self.expr(recv, state);
            if let Some(x) = args.iter().find_map(|a| match a {
                Arg::Spread { value, .. } => Some(value),
                _ => None,
            }) {
                self.expr(x, value);
            }
            self.emit(Instr::abc(OpCode::CALL, base, 2, 0), span);
        } else {
            let names = self.alloc(span);
            let values = self.alloc(span);
            self.native(base, "state::set", span);
            self.expr(recv, state);
            let first = self.free_reg as u8;
            for n in &set.names {
                let r = self.alloc(span);
                self.load_str(n, r, span);
            }
            let count = set.names.len().min(255) as u8;
            self.emit(Instr::abc(OpCode::NEWLIST, names, first, count), span);
            self.free_to(first);
            for a in args {
                if let Arg::Keyword { value, .. } = a {
                    let r = self.alloc(value.span);
                    self.expr(value, r);
                }
            }
            self.emit(Instr::abc(OpCode::NEWLIST, values, first, count), span);
            self.free_to(first);
            self.emit(Instr::abc(OpCode::CALL, base, 3, 0), span);
        }
        if base != dst {
            self.emit(Instr::abc(OpCode::MOVE, dst, base, 0), span);
            self.free_to(base);
        } else {
            self.free_to(base + 1);
        }
    }

    /// A call of the built-in `name` with `args` in order, its result in
    /// `dst`.
    fn native_call(&mut self, dst: u8, name: &str, span: Span, args: &[NArg<'_>]) {
        let base = if u16::from(dst) + 1 == self.free_reg {
            dst
        } else {
            self.alloc(span)
        };
        let regs: Vec<u8> = args.iter().map(|_| self.alloc(span)).collect();
        self.native(base, name, span);
        for (a, &r) in args.iter().zip(&regs) {
            match a {
                NArg::Expr(x) => self.expr(x, r),
                NArg::None => self.emit(Instr::abc(OpCode::LOADNONE, r, 0, 0), span),
                NArg::Reg(from) => self.emit(Instr::abc(OpCode::MOVE, r, *from, 0), span),
                NArg::Bool(b) => self.emit(Instr::abc(OpCode::LOADBOOL, r, u8::from(*b), 0), span),
                NArg::Strs(names) => {
                    let first = self.free_reg as u8;
                    for n in names.iter() {
                        let x = self.alloc(span);
                        self.load_str(n, x, span);
                    }
                    let count = names.len().min(255) as u8;
                    self.emit(Instr::abc(OpCode::NEWLIST, r, first, count), span);
                    self.free_to(first);
                }
                NArg::Ints(ns) => {
                    let first = self.free_reg as u8;
                    for &n in ns {
                        let x = self.alloc(span);
                        self.load_int(n, x, span);
                    }
                    let count = ns.len().min(255) as u8;
                    self.emit(Instr::abc(OpCode::NEWLIST, r, first, count), span);
                    self.free_to(first);
                }
                NArg::Exprs(xs) => {
                    let first = self.free_reg as u8;
                    for x in xs {
                        let reg = self.alloc(x.span);
                        self.expr(x, reg);
                    }
                    let count = xs.len().min(255) as u8;
                    self.emit(Instr::abc(OpCode::NEWLIST, r, first, count), span);
                    self.free_to(first);
                }
            }
        }
        let n = args.len() as u8;
        self.emit(Instr::abc(OpCode::CALL, base, n, 0), span);
        if base != dst {
            self.emit(Instr::abc(OpCode::MOVE, dst, base, 0), span);
            self.free_to(base);
        } else {
            self.free_to(base + 1);
        }
    }

    /// `with a as x key=k while c: body` (S38). `state::mount` says whether
    /// the heads are needed: for a root loop, or a child loop (10.8) that
    /// mounts now. Only then are they evaluated, in place, so that `?` in a
    /// head leaves the function around.
    ///
    /// ```text
    /// r_key   = k                       (or none)
    /// r_body  = (x) => body
    /// r_heads = state::mount(r_body, r_key)
    /// TEST r_heads 0; JMP else
    /// r_heads = [a]; JMP end
    /// else: r_heads = none
    /// end:  dst = state::run(r_heads, (x) => c, r_body, r_key)
    /// ```
    fn with_loop(&mut self, e: &Expr, w: &With, dst: u8) {
        let span = e.span;
        let r_key = self.alloc(span);
        match &w.key {
            Some(k) => self.expr(k, r_key),
            None => self.emit(Instr::abc(OpCode::LOADNONE, r_key, 0, 0), span),
        }
        let r_body = self.alloc(span);
        self.expr(&w.body, r_body);
        let r_heads = self.alloc(span);
        let args = [NArg::Reg(r_body), NArg::Reg(r_key)];
        self.native_call(r_heads, "state::mount", span, &args);
        self.emit(Instr::abc(OpCode::TEST, r_heads, 0, 0), span);
        let to_else = self.emit_jmp(span);
        let first = self.free_reg as u8;
        for h in &w.heads {
            let reg = self.alloc(h.value.span);
            self.expr(&h.value, reg);
        }
        let count = w.heads.len().min(255) as u8;
        self.emit(Instr::abc(OpCode::NEWLIST, r_heads, first, count), span);
        self.free_to(first);
        let to_end = self.emit_jmp(span);
        self.patch_here(to_else);
        self.emit(Instr::abc(OpCode::LOADNONE, r_heads, 0, 0), span);
        self.patch_here(to_end);
        let cond = w.cond.as_ref().map_or(NArg::None, NArg::Expr);
        let args = [
            NArg::Reg(r_heads),
            cond,
            NArg::Reg(r_body),
            NArg::Reg(r_key),
        ];
        self.native_call(dst, "state::run", span, &args);
        self.free_to(r_key);
    }

    /// `LOADK dst k` for a string constant.
    fn load_str(&mut self, text: &str, dst: u8, span: Span) {
        let k = self.constant(Const::Str(text.into()), span);
        self.emit(Instr::abx(OpCode::LOADK, dst, k), span);
    }

    /// An interpolated string (D25): every part into consecutive registers
    /// (text pieces are string constants), then one `CONCAT dst base n`,
    /// which converts and joins them with a single allocation.
    fn interp(&mut self, parts: &[StrPart], dst: u8, span: Span) {
        if parts.len() > MAX_REGS as usize {
            if !self.diags.iter().any(|d| d.code == "E0301") {
                self.diags.push(
                    Diagnostic::new(
                        "E0301",
                        "string has too many interpolated parts (max 255)",
                        span,
                    )
                    .help("split it into several strings joined with `+`"),
                );
            }
            return;
        }
        let base = self.free_reg as u8;
        for p in parts {
            let r = self.alloc(span);
            match p {
                StrPart::Text(t) => self.load_str(t, r, span),
                StrPart::Expr(e) => self.expr(e, r),
            }
        }
        self.emit(
            Instr::abc(OpCode::CONCAT, dst, base, parts.len() as u8),
            span,
        );
        self.free_to(base);
    }

    /// The initialiser of `let b`: a lambda written there is named after
    /// the binding (plan D23).
    /// `shown`: the binding's name in traces (`json::limit`).
    fn let_init(&mut self, b: &Binding, shown: &str, dst: u8) {
        match &b.init.kind {
            ExprKind::Lambda(l) if l.origin == LambdaOrigin::Source => {
                self.lambda(&b.init, l, Some(shown), dst)
            }
            _ => self.expr(&b.init, dst),
        }
        if let Some(ann) = &b.ann {
            let what = format!("binding {shown}");
            // A constant is fully checked at compile time: it is still built
            // above, but it cannot be anything else when it runs.
            if !self.check_literal(ann, &what, Some(&b.init)) {
                self.check_annotation(ann, &what, dst, b.init.span);
            }
        }
    }

    /// If `init` is a constant (`3`, `{'a': [1, 2]}`), check it against
    /// `ann` now (M10): a mismatch is E0401. Returns whether `init` was a
    /// constant.
    fn check_literal(&mut self, ann: &TypeExpr, what: &str, init: Option<&Expr>) -> bool {
        let Some((e, v)) = init.and_then(|e| Some((e, constant_value(e)?))) else {
            return false;
        };
        if let Some(d) = literal_mismatch(&v, e, ann, what, self.resolved.types()) {
            self.diags.push(d.with(ann.span, "annotation"));
        }
        true
    }

    /// Check register `r` against annotation `ann` at run time (M10):
    /// `CHECKTYPE r k`, or nothing for `any` / a type variable.
    /// Returns `k`.
    fn check_annotation(&mut self, ann: &TypeExpr, what: &str, r: u8, span: Span) -> Option<u16> {
        let ty = self.resolved.types().lower(ann);
        if ty.accepts_all() {
            return None;
        }
        let k = self.check(ty, what, span);
        self.emit(Instr::abx(OpCode::CHECKTYPE, r, k), span);
        Some(k)
    }

    /// Add an entry to the type checks (`CHECKTYPE` / `ISTYPE` operand).
    fn check(&mut self, ty: Type, what: &str, span: Span) -> u16 {
        let Ok(k) = u16::try_from(self.proto.checks.len()) else {
            self.diags.push(Diagnostic::new(
                "E0301",
                "too many type checks in one function",
                span,
            ));
            return 0;
        };
        self.proto.checks.push(TypeCheck {
            ty,
            what: what.into(),
        });
        k
    }

    /// A lambda: compile its body as a function, then `CLOSURE` into `dst`.
    /// Display name (D23): the binding it is assigned to, `<partial f@l:c>`
    /// for a `_` partial, else `<lambda@l:c>`.
    fn lambda(&mut self, e: &Expr, l: &Lambda, binding: Option<&str>, dst: u8) {
        let (line, col) = self.sm.line_col(e.span.start);
        let name = match (&l.origin, binding) {
            (LambdaOrigin::Partial(f), _) => format!("<partial {f}@{line}:{col}>"),
            (LambdaOrigin::Comprehension, _) => format!("<comprehension@{line}:{col}>"),
            (LambdaOrigin::Loop, _) => format!("<loop@{line}:{col}>"),
            (LambdaOrigin::Change, _) => format!("<change@{line}:{col}>"),
            (LambdaOrigin::Source, Some(b)) => b.to_string(),
            (LambdaOrigin::Source, None) => format!("<lambda@{line}:{col}>"),
        };
        let source = Source {
            params: &l.params,
            accs: &[],
            ret: None,
            body: &l.body,
            types: self.resolved.lambda_types.get(&e.id),
        };
        match compile_function(&name, e.span, source, self.resolved, self.sm) {
            Ok(p) => self.closure(e.id, p, e.span, dst),
            Err(ds) => self.diags.extend(ds),
        }
    }

    /// Add `p` as a nested prototype and emit `CLOSURE dst k`. Fills in
    /// `p.upvals` from the resolver's capture list for node `id`: where this
    /// function finds each captured value (plan D5).
    fn closure(&mut self, id: NodeId, mut p: Proto, span: Span, dst: u8) {
        if let Some(caps) = self.resolved.captures.get(&id) {
            for c in &caps.list {
                let src = match c.from {
                    CaptureFrom::Local(b) => UpvalSrc::Reg(self.locals[&b]),
                    CaptureFrom::Upvalue(i) => UpvalSrc::Upval(i),
                    CaptureFrom::SelfFn => UpvalSrc::Current,
                };
                p.upvals.push(UpvalDesc {
                    src,
                    name: self.resolved.locals[c.binding.0 as usize]
                        .name
                        .as_str()
                        .into(),
                });
            }
        }
        let k = self.child(p, span);
        self.emit(Instr::abx(OpCode::CLOSURE, dst, k), span);
    }

    /// A call of an alias (§7.1): the call of the built-in it stands for, or
    /// its one argument, then `CHECKTYPE` against the alias.
    ///
    /// ```text
    /// <dict(pairs) → dst>   ; or <x → dst>
    /// CHECKTYPE dst k       ; k: the alias, "value of arg_struct(…)"
    /// ```
    fn alias_call(&mut self, e: &Expr, callee: &Expr, args: &[Arg], piped: Option<usize>, dst: u8) {
        let alias = &self.resolved.alias_calls[&e.id];
        match args {
            _ if alias.forwards => {
                self.call(e, &Callee::Value(callee), args, piped, dst, false);
            }
            [Arg::Positional(x)] => self.expr(x, dst),
            // (The resolver has reported it.)
            _ => self.emit(Instr::abc(OpCode::LOADUNIT, dst, 0, 0), e.span),
        }
        let what = format!("value of {}(…)", alias.shown);
        let k = self.check(self.resolved.types().named(alias.ty), &what, e.span);
        self.emit(Instr::abx(OpCode::CHECKTYPE, dst, k), e.span);
    }

    /// A call (see the module docs). The window `[base, base+n]` is reserved
    /// before anything is evaluated, so the arguments can be computed in any
    /// order straight into their slots: a piped argument first (Q17), then
    /// the callee, then the rest in source order. With a `CallPlan` (known
    /// callee, M4b) slot `k` is parameter `k`: keyword arguments land in
    /// their parameter's slot and omitted parameters get `LOADMISSING`.
    fn call(
        &mut self,
        e: &Expr,
        callee: &Callee<'_>,
        args: &[Arg],
        piped: Option<usize>,
        dst: u8,
        tail: bool,
    ) {
        if let Callee::Method(recv, _) = callee {
            if let Some(set) = self.resolved.state_sets.get(&e.id) {
                return self.state_set(e, recv, args, set, dst);
            }
        }
        let callee_span = match callee {
            Callee::Value(x) | Callee::Method(x, _) => x.span,
        };
        // Reuse dst as the window base when it is the topmost register.
        let base = if u16::from(dst) + 1 == self.free_reg {
            dst
        } else {
            self.alloc(callee_span)
        };
        // A method: its `self` is the first argument.
        let receiver = match callee {
            Callee::Method(x, _) => Some(self.alloc(x.span)),
            Callee::Value(_) => None,
        };
        // reg_of[i] = register of args[i]; `missing` = slots with no argument.
        let mut reg_of: Vec<Option<u8>> = vec![None; args.len()];
        let mut missing = Vec::new();
        // Fields taken from a spread `**d`: their index and register.
        let mut from_spread = Vec::new();
        let mut from_spread_field = 0;
        let mut spread = None;
        // Accumulators that keep their value: their register, and where to.
        let mut keep = Vec::new();
        let mut accs = 0;
        let own = self.resolved.own_calls.get(&e.id).copied();
        if let Some(own) = own.filter(|own| !own.nested) {
            assert_eq!(own.tail, tail, "the resolver knows the tail positions");
        }
        let nslots = match self.resolved.calls.get(&e.id) {
            Some(plan) => {
                accs = plan.accs;
                for (k, slot) in plan.slots.iter().enumerate() {
                    let r = self.alloc(e.span);
                    match *slot {
                        Slot::Arg(i) => reg_of[i] = Some(r),
                        Slot::Missing => missing.push(r),
                        // Only in a tail own call: the frame is the fn's.
                        Slot::Keep => {
                            let hidden = usize::from(receiver.is_some());
                            keep.push(((k + hidden) as u8, r));
                        }
                        Slot::Spread => from_spread.push((from_spread_field, r)),
                    }
                    from_spread_field += 1;
                }
                spread = plan.spread;
                plan.slots.len()
            }
            None => {
                for (i, a) in args.iter().enumerate() {
                    reg_of[i] = Some(self.alloc(arg_span(a)));
                }
                args.len()
            }
        };
        // The spread record itself, above the window.
        if let Some((i, _)) = spread {
            reg_of[i] = Some(self.alloc(arg_span(&args[i])));
        }
        let looping = match own {
            Some(own) if own.tail => self.own_tail_call(callee, args, &e.id),
            _ => None,
        };
        let piped = piped.filter(|&k| k < args.len());
        if let Some(k) = piped {
            if let (Some(x), Some(r)) = (args[k].value(), reg_of[k]) {
                self.expr(x, r);
            }
        }
        match callee {
            // The frame stays: nobody reads the callee.
            Callee::Value(_) if looping.is_some() => {}
            Callee::Value(x) => self.expr(x, base),
            Callee::Method(recv, name) => {
                let r = receiver.unwrap_or(base);
                self.expr(recv, r);
                match self.resolved.methods.get(&e.id) {
                    Some(_) if looping.is_some() => {}
                    Some(g) => {
                        let bx = self.global_index(*g, e.span);
                        self.emit(Instr::abx(OpCode::GETGLOBAL, base, bx), e.span);
                    }
                    None => {
                        let k = self.constant(Const::Str((*name).into()), e.span);
                        self.emit(Instr::abx(OpCode::METHOD, base, k), e.span);
                    }
                }
            }
        }
        let nslots = nslots + usize::from(receiver.is_some());
        for (i, (a, r)) in args.iter().zip(&reg_of).enumerate() {
            if Some(i) == piped {
                continue;
            }
            if let (Some(x), Some(r)) = (a.value(), *r) {
                self.expr(x, r);
            }
            if let (Some((s, id)), Some(r)) = (spread, *r) {
                if s == i {
                    self.check_spread(id, r, arg_span(a));
                }
            }
        }
        if let Some((s, id)) = spread {
            let own = self.resolved.types[id.0 as usize].body.own();
            let names = Rc::clone(own.expect("the constructor of a record"));
            let (record, span) = (reg_of[s].unwrap_or(0), arg_span(&args[s]));
            for (field, r) in from_spread {
                let k = self.constant(Const::Str(Rc::clone(&names.fields[field])), span);
                self.emit(Instr::abc(OpCode::MOVE, r, record, 0), span);
                self.emit(Instr::abx(OpCode::GETFIELD, r, k), span);
            }
        }
        for r in missing {
            self.emit(Instr::abc(OpCode::LOADMISSING, r, 0, 0), e.span);
        }
        for (from, r) in keep {
            self.emit(Instr::abc(OpCode::MOVE, r, from, 0), e.span);
        }
        // In tail position the callee replaces this frame and returns to our
        // caller itself (M5); nothing after the TAILCALL runs.
        let op = match (tail, accs > 0) {
            (true, false) => OpCode::TAILCALL,
            (false, false) => OpCode::CALL,
            (true, true) => OpCode::TAILOWN,
            (false, true) => OpCode::CALLOWN,
        };
        match looping {
            Some(changed) => self.own_loop(e, base + 1, &changed, args),
            None => self.emit(Instr::abc(op, base, nslots.min(255) as u8, 0), e.span),
        }
        if base != dst {
            // After a TAILCALL nothing runs: no copy to dst.
            if !tail {
                self.emit(Instr::abc(OpCode::MOVE, dst, base, 0), e.span);
            }
            self.free_to(base);
        } else {
            self.free_to(base + 1);
        }
    }

    /// Before the arguments of a tail own call (S31) are evaluated. A parameter
    /// (or accumulator) that gets a new value, and that the arguments read only
    /// once, is moved out of its register there (`TAKE`): nothing reads the old
    /// frame afterwards, and a list with no other reference can grow in place.
    ///
    /// If every slot has an argument or keeps its value, the call can stay in
    /// this frame (`LOOP`): returns the slots that get a new value, with the
    /// argument (`None`: the receiver).
    fn own_tail_call(
        &mut self,
        callee: &Callee<'_>,
        args: &[Arg],
        id: &NodeId,
    ) -> Option<Vec<(u8, Option<usize>)>> {
        let plan = self.resolved.calls.get(id)?;
        let total = self.slot_checks.len();
        let register = |x: &Expr| match self.resolved.names.get(&x.id) {
            Some(Res::Local(b)) => self.locals.get(b).copied(),
            _ => None,
        };
        let mut changed = Vec::new();
        let mut omitted = Vec::new();
        let mut reads = HashMap::new();
        let hidden = match callee {
            Callee::Value(_) => 0,
            Callee::Method(recv, _) => {
                self.reads(recv, &mut reads);
                if register(recv) != Some(0) {
                    changed.push((0, None));
                }
                1
            }
        };
        for k in hidden..total {
            let r = k as u8;
            match plan.slots.get(k - hidden) {
                Some(&Slot::Arg(i)) => {
                    if args[i].value().and_then(register) != Some(r) {
                        changed.push((r, Some(i)));
                    }
                }
                Some(Slot::Keep) => {}
                Some(Slot::Missing | Slot::Spread) | None => omitted.push(r),
            }
        }
        for x in args.iter().filter_map(Arg::value) {
            self.reads(x, &mut reads);
        }
        for r in changed.iter().map(|(r, _)| r).chain(&omitted) {
            if let Some([Read::Name(id)]) = reads.get(r).map(Vec::as_slice) {
                self.last_reads.insert(*id);
            }
        }
        omitted.is_empty().then_some(changed)
    }

    /// Where `e` reads the registers of parameters and accumulators.
    fn reads(&self, e: &Expr, out: &mut HashMap<u8, Vec<Read>>) {
        match &e.kind {
            ExprKind::Name(_) => {
                if let Some(Res::Local(b)) = self.resolved.names.get(&e.id) {
                    if let Some(&r) = self.locals.get(b) {
                        out.entry(r).or_default().push(Read::Name(e.id));
                    }
                }
            }
            ExprKind::Lambda(_) => self.captured(e.id, out),
            ExprKind::Block(items) => {
                for item in items {
                    if let Item::Fn(d) = item {
                        self.captured(d.id, out);
                    }
                }
            }
            _ => {}
        }
        e.children(&mut |x| self.reads(x, out));
    }

    /// A lambda or local fn reads what it captures.
    fn captured(&self, id: NodeId, out: &mut HashMap<u8, Vec<Read>>) {
        for c in self.resolved.captures.get(&id).iter().flat_map(|c| &c.list) {
            if let CaptureFrom::Local(b) = c.from {
                if let Some(&r) = self.locals.get(&b) {
                    out.entry(r).or_default().push(Read::Capture);
                }
            }
        }
    }

    /// The end of a tail own call that stays in the frame: the new values, in
    /// `R[first..]`, are checked here (the prologue, which checks every slot,
    /// does not run again), moved to the parameters, and the body starts over.
    fn own_loop(&mut self, e: &Expr, first: u8, changed: &[(u8, Option<usize>)], args: &[Arg]) {
        for &(slot, arg) in changed {
            let span = arg.map_or(e.span, |i| arg_span(&args[i]));
            if let Some(k) = self.slot_checks[slot as usize] {
                self.emit(Instr::abx(OpCode::CHECKTYPE, first + slot, k), span);
            }
        }
        let n = self.slot_checks.len() as u8;
        self.emit(Instr::abc(OpCode::LOOP, first, n, 0), e.span);
        self.proto.loop_start = Some(self.body_start as u32);
        self.jump_back(self.body_start, e.span);
    }

    /// `JMP` to the instruction at `target`, which is already there.
    fn jump_back(&mut self, target: usize, span: Span) {
        let offset = target as i64 - (self.proto.code.len() as i64 + 1);
        if offset < i64::from(MIN_SJ) {
            self.jump_too_far(span);
            return;
        }
        self.emit(Instr::sj(OpCode::JMP, offset as i32), span);
    }

    /// Register `r`, the argument of `**`, must be a record of type `id`.
    fn check_spread(&mut self, id: TypeId, r: u8, span: Span) {
        let ty = self.resolved.types().named(id);
        let what = format!("`**` in {ty}(…)");
        let k = self.check(ty, &what, span);
        self.emit(Instr::abx(OpCode::CHECKTYPE, r, k), span);
    }

    /// Create a top-level fn or a method, and store it in its global slot.
    fn top_level_fn(&mut self, d: &FnDef) -> Result<(), Vec<Diagnostic>> {
        let Some(Some(Res::Global(g))) = self.resolved.lets.get(&d.id).copied() else {
            return Ok(()); // defined twice (E0207): resolution failed anyway
        };
        let resolved = self.resolved;
        let mut proto = compile_function(
            &resolved.globals[g.0 as usize].name,
            d.name_span,
            Source::of(d),
            resolved,
            self.sm,
        )?;
        proto.is_method = d.is_method();
        self.global_fn(proto, g, d.name_span);
        Ok(())
    }

    /// `CLOSURE` + `SETGLOBAL`.
    fn global_fn(&mut self, proto: Proto, g: GlobalId, span: Span) {
        let k = self.child(proto, span);
        let r = self.alloc(span);
        self.emit(Instr::abx(OpCode::CLOSURE, r, k), span);
        let bx = self.global_index(g, span);
        self.emit(Instr::abx(OpCode::SETGLOBAL, r, bx), span);
        self.free_to(r);
    }

    /// Create the constructor of a type, and store it in its global slot.
    fn constructor(&mut self, d: &TypeDef) -> Result<(), Vec<Diagnostic>> {
        let Some(params) = d.body.params() else {
            return Ok(());
        };
        let Some(Some(Res::Global(g))) = self.resolved.lets.get(&d.id).copied() else {
            return Ok(()); // defined twice: an error already
        };
        let Some(id) = self.resolved.sig(Res::Global(g)).and_then(|s| s.makes) else {
            return Ok(());
        };
        let name = self.resolved.globals[g.0 as usize].name.as_str();
        let proto = compile_constructor(name, d, params, (id, false), self.resolved, self.sm)?;
        self.global_fn(proto, g, d.name_span);
        // The plain one of a `@state` type (S38).
        if let Some(&plain) = self.resolved.plain_constructors.get(&d.id) {
            let proto = compile_constructor(name, d, params, (id, true), self.resolved, self.sm)?;
            self.global_fn(proto, plain, d.name_span);
        }
        Ok(())
    }

    /// Indented block: each `let` gets the next free register for the rest
    /// of the block; the last expression goes into `dst`; then every
    /// register the block allocated is released, so the next block reuses
    /// them.
    fn block(&mut self, items: &[Item], dst: u8, tail: bool) {
        let mark = self.free_reg;
        let first_local = self.proto.locals.len();
        for (i, item) in items.iter().enumerate() {
            let last = i + 1 == items.len();
            match item {
                Item::Expr(e) if last => self.expr_at(e, dst, tail),
                Item::Expr(e) => {
                    let tmp = self.alloc(e.span);
                    self.expr(e, tmp);
                    self.free_to(tmp);
                }
                Item::Def(_) => unreachable!("only at the top level"),
                // A local fn (S21): a closure in the next register, bound
                // like a `let` for the rest of the block.
                Item::Fn(d) => {
                    let r = self.alloc(d.name_span);
                    match compile_function(
                        &d.name,
                        d.name_span,
                        Source::of(d),
                        self.resolved,
                        self.sm,
                    ) {
                        Ok(p) => self.closure(d.id, p, d.name_span, r),
                        Err(ds) => self.diags.extend(ds),
                    }
                    match self.resolved.lets.get(&d.id).copied().flatten() {
                        Some(Res::Local(id)) => self.declare_local(id, r),
                        _ => self.free_to(r),
                    }
                }
                Item::Let(b) => {
                    let r = self.alloc(b.init.span);
                    self.let_init(b, &b.name, r);
                    match self.resolved.lets.get(&b.id).copied().flatten() {
                        Some(Res::Local(id)) => self.declare_local(id, r),
                        // `let _ = …`: evaluated, then dropped.
                        _ => self.free_to(r),
                    }
                }
            }
        }
        // The block's `let`s go out of scope here (debug info, D3).
        self.close_locals(first_local);
        self.free_to(mark as u8);
    }

    /// ```text
    ///       cond → dst
    ///       TEST dst 0        ; skip the JMP if cond is true
    ///       JMP  else
    ///       then → dst
    ///       JMP  end
    /// else: else → dst
    /// end:
    /// ```
    fn if_expr(
        &mut self,
        e: &Expr,
        cond: &Expr,
        then_br: &Expr,
        else_br: &Expr,
        dst: u8,
        tail: bool,
    ) {
        // The condition can use `dst`: the branches overwrite it anyway.
        self.expr(cond, dst);
        self.emit(Instr::abc(OpCode::TEST, dst, 0, 0), cond.span);
        let to_else = self.emit_jmp(cond.span);
        self.expr_at(then_br, dst, tail);
        let to_end = self.emit_jmp(e.span);
        self.patch_here(to_else);
        self.expr_at(else_br, dst, tail);
        self.patch_here(to_end);
    }

    /// A `match` (O2): the subjects into registers, then one arm after the
    /// other. Every test of an arm is followed by a jump to the next arm,
    /// which the test skips if it succeeds.
    ///
    /// ```text
    /// match r:                r → R1
    ///     ok(n: int) ~> n     UNPACK R2 R1 0; JMP next     R2 = the payload
    ///                         ISTYPE R2 int;  JMP next     n is R2
    ///                         MOVE dst R2;    JMP end
    ///     x if x == 0 ~> …    (x is R1) guard → tmp; TEST tmp 0; JMP next
    ///                         …
    ///                         NOMATCH R1 1 1               R0210
    /// end:
    /// ```
    ///
    /// A name needs no code: it is another name for the register that holds
    /// the matched value or payload.
    fn match_expr(&mut self, e: &Expr, m: &Match, dst: u8, tail: bool) {
        let mark = self.free_reg;
        let regs: Vec<u8> = m.subjects.iter().map(|s| self.subject(s)).collect();
        let mut to_end = Vec::new();
        // Nothing follows a last arm that takes every value.
        let types = self.resolved.types();
        let total = m.arms.last().is_some_and(|a| always_taken(a, types));
        for (i, arm) in m.arms.iter().enumerate() {
            let arm_mark = self.free_reg;
            let first_local = self.proto.locals.len();
            let mut next = Vec::new();
            for (p, &r) in arm.patterns.iter().zip(&regs) {
                self.pattern(p, r, &mut next);
            }
            if let Some(g) = &arm.guard {
                let tmp = self.alloc(g.span);
                self.expr(g, tmp);
                self.emit(Instr::abc(OpCode::TEST, tmp, 0, 0), g.span);
                next.push(self.emit_jmp(g.span));
                self.free_to(tmp);
            }
            self.expr_at(&arm.body, dst, tail);
            if !(total && i + 1 == m.arms.len()) {
                to_end.push(self.emit_jmp(e.span));
            }
            self.close_locals(first_local);
            self.free_to(arm_mark as u8);
            for at in next {
                self.patch_here(at);
            }
        }
        if !total {
            // `NOMATCH` reports a run of registers: a single subject, or the
            // parameters of a fn, are one.
            let run = regs.windows(2).all(|w| w[1] == w[0].wrapping_add(1));
            let base = match regs.first() {
                Some(&first) if run => first,
                _ => {
                    let base = self.free_reg as u8;
                    for &r in &regs {
                        let copy = self.alloc(e.span);
                        self.emit(Instr::abc(OpCode::MOVE, copy, r, 0), e.span);
                    }
                    base
                }
            };
            // The error is about the subjects.
            let spans = m.subjects.iter().map(|s| s.span);
            let span = spans.reduce(Span::to).unwrap_or(e.span);
            let n = regs.len().min(255) as u8;
            let what = if m.clauses { 2 } else { 1 };
            self.emit(Instr::abc(OpCode::NOMATCH, base, n, what), span);
        }
        for at in to_end {
            self.patch_here(at);
        }
        self.free_to(mark as u8);
    }

    /// The register of a matched value: a local's own register, else a new
    /// one. (Locals never change, so no copy is needed.)
    fn subject(&mut self, s: &Expr) -> u8 {
        if let (ExprKind::Name(_), Some(Res::Local(b))) =
            (&s.kind, self.resolved.names.get(&s.id).copied())
        {
            if let Some(&r) = self.locals.get(&b) {
                return r;
            }
        }
        let r = self.alloc(s.span);
        self.expr(s, r);
        r
    }

    /// Test the value in register `r` against a pattern and bind its names;
    /// `next` collects the jumps taken when it does not fit.
    fn pattern(&mut self, p: &Pattern, r: u8, next: &mut Vec<usize>) {
        match &p.kind {
            PatternKind::Wild | PatternKind::Bind(_) => {}
            PatternKind::Type { ty, .. } => {
                if !is_irrefutable(p, self.resolved.types()) {
                    self.type_test(self.resolved.types().lower(ty), r, p.span, next);
                }
            }
            PatternKind::Literal(lit) => self.literal_test(lit, r, next),
            PatternKind::Ok(inner) | PatternKind::Err(inner) => {
                let payload = self.alloc(inner.span);
                let is_err = u8::from(matches!(p.kind, PatternKind::Err(_)));
                self.emit(Instr::abc(OpCode::UNPACK, payload, r, is_err), p.span);
                next.push(self.emit_jmp(p.span));
                self.pattern(inner, payload, next);
            }
            PatternKind::Text(t) => self.text_pattern(p, t, r, next),
        }
        if let Some(Some(Res::Local(b))) = self.resolved.lets.get(&p.id).copied() {
            self.declare_local(b, r);
        }
    }

    /// A text pattern (S34): a copy of the subject in a new register, which
    /// `MATCHTEXT` replaces by the first hole; the others follow it.
    fn text_pattern(&mut self, p: &Pattern, t: &TextPat, r: u8, next: &mut Vec<usize>) {
        // (`None`: reported by the lexer, E0011.)
        let Some(pattern) = t.compile() else { return };
        let first = self.alloc(p.span);
        for _ in t.holes.iter().skip(1) {
            self.alloc(p.span);
        }
        let k = self.proto.patterns.len();
        if k > usize::from(u16::MAX) && !self.diags.iter().any(|d| d.code == "E0301") {
            self.diags.push(Diagnostic::new(
                "E0301",
                "too many text patterns in one function",
                p.span,
            ));
        }
        self.proto.patterns.push(pattern);
        self.emit(Instr::abc(OpCode::MOVE, first, r, 0), p.span);
        self.emit(Instr::abx(OpCode::MATCHTEXT, first, k as u16), p.span);
        next.push(self.emit_jmp(p.span));
        for (i, h) in t.holes.iter().enumerate() {
            if let Some(Some(Res::Local(b))) = self.resolved.lets.get(&h.id).copied() {
                self.declare_local(b, first.saturating_add(i as u8));
            }
        }
    }

    /// `ISTYPE`, and the jump it skips on success.
    fn type_test(&mut self, ty: Type, r: u8, span: Span, next: &mut Vec<usize>) {
        let k = self.check(ty, "pattern", span);
        self.emit(Instr::abx(OpCode::ISTYPE, r, k), span);
        next.push(self.emit_jmp(span));
    }

    /// Whether `R[r]` equals a literal. The type is tested first, because
    /// `EQ` of two different types is an error (R0201).
    fn literal_test(&mut self, lit: &Expr, r: u8, next: &mut Vec<usize>) {
        let ty = match literal_value(lit) {
            Some(Value::Int(_)) => Type::Int,
            Some(Value::Float(_)) => Type::Float,
            Some(Value::Bool(_)) => Type::Bool,
            Some(Value::Str(_)) => Type::Str,
            Some(Value::None) => Type::None,
            _ => Type::Unit,
        };
        self.type_test(ty, r, lit.span, next);
        match &lit.kind {
            // The only value of its type.
            ExprKind::None | ExprKind::Unit => {}
            // `TEST r B` skips the jump if `R[r]` is not `B`.
            ExprKind::Bool(b) => {
                self.emit(Instr::abc(OpCode::TEST, r, u8::from(!b), 0), lit.span);
                next.push(self.emit_jmp(lit.span));
            }
            _ => {
                let tmp = self.alloc(lit.span);
                self.expr(lit, tmp);
                self.emit(Instr::abc(OpCode::EQ, tmp, r, tmp), lit.span);
                self.emit(Instr::abc(OpCode::TEST, tmp, 0, 0), lit.span);
                next.push(self.emit_jmp(lit.span));
                self.free_to(tmp);
            }
        }
    }

    /// Short circuit: `a and b` = if a then b else false; `a or b` = if a
    /// then true else b. The result is the last operand evaluated.
    ///
    /// ```text
    ///      lhs → dst
    ///      TEST dst 0|1     ; and: jump when false; or: jump when true
    ///      JMP  end
    ///      rhs → dst
    ///      [TEST dst 0; JMP +0]   only if rhs is not syntactically a bool
    /// end:
    /// ```
    fn logic(&mut self, op: LogicOp, op_span: Span, lhs: &Expr, rhs: &Expr, dst: u8) {
        self.expr(lhs, dst);
        let jump_when = u8::from(op == LogicOp::Or);
        self.emit(Instr::abc(OpCode::TEST, dst, jump_when, 0), lhs.span);
        let to_end = self.emit_jmp(op_span);
        self.expr(rhs, dst);
        if !is_bool_syntax(rhs) {
            // Operands must be bools (syntax.md S11). TEST checks the type;
            // both of its outcomes continue at the same place.
            self.emit(Instr::abc(OpCode::TEST, dst, 0, 0), rhs.span);
            self.emit(Instr::sj(OpCode::JMP, 0), rhs.span);
        }
        self.patch_here(to_end);
    }

    /// Comparison chain `a op1 b op2 c …` (Python): each operand evaluated
    /// once, in order; stop at the first false link.
    ///
    /// ```text
    ///      a → dst;  b → t1
    ///      op1 dst dst t1
    ///      TEST dst 0; JMP end
    ///      c → t2
    ///      op2 dst t1 t2
    /// end:
    /// ```
    fn compare(&mut self, first: &Expr, rest: &[CmpLink], dst: u8) {
        self.expr(first, dst);
        let mark = self.free_reg;
        let mut lhs_reg = dst;
        let mut lhs_span = first.span;
        let mut to_end = Vec::new();
        for (i, link) in rest.iter().enumerate() {
            let r = self.alloc(link.rhs.span);
            self.expr(&link.rhs, r);
            self.emit_cmp(link.op, dst, lhs_reg, r, lhs_span.to(link.rhs.span));
            if i + 1 < rest.len() {
                self.emit(Instr::abc(OpCode::TEST, dst, 0, 0), link.op_span);
                to_end.push(self.emit_jmp(link.op_span));
            }
            lhs_reg = r;
            lhs_span = link.rhs.span;
        }
        self.free_to(mark as u8);
        for at in to_end {
            self.patch_here(at);
        }
    }

    /// `R[dst] = R[l] op R[r]`; `>`/`>=` are `<`/`<=` with swapped operands (D18).
    fn emit_cmp(&mut self, op: CmpOp, dst: u8, l: u8, r: u8, span: Span) {
        let (opcode, b, c) = match op {
            CmpOp::Eq => (OpCode::EQ, l, r),
            CmpOp::Ne => (OpCode::NE, l, r),
            CmpOp::Lt => (OpCode::LT, l, r),
            CmpOp::Le => (OpCode::LE, l, r),
            CmpOp::Gt => (OpCode::LT, r, l),
            CmpOp::Ge => (OpCode::LE, r, l),
        };
        self.emit(Instr::abc(opcode, dst, b, c), span);
    }

    /// `assert e` (D29). For a single comparison `a op b`, both sides are
    /// kept in the two registers after the result, so a failure can print
    /// `left:` and `right:` (`ASSERT t 1`). The `ASSERT` instruction's span
    /// is `e`, which the error renderer quotes. Value: `()`.
    fn assert(&mut self, inner: &Expr, dst: u8) {
        // Reuse dst as the result register when it is the topmost one, so
        // t, t+1, t+2 are consecutive.
        let t = if u16::from(dst) + 1 == self.free_reg {
            dst
        } else {
            self.alloc(inner.span)
        };
        match &inner.kind {
            ExprKind::Compare { first, rest } if rest.len() == 1 => {
                let l = self.alloc(first.span);
                let r = self.alloc(rest[0].rhs.span);
                self.expr(first, l);
                self.expr(&rest[0].rhs, r);
                self.emit_cmp(rest[0].op, t, l, r, inner.span);
                self.emit(Instr::abc(OpCode::ASSERT, t, 1, 0), inner.span);
                self.free_to(l);
            }
            _ => {
                self.expr(inner, t);
                self.emit(Instr::abc(OpCode::ASSERT, t, 0, 0), inner.span);
            }
        }
        if t != dst {
            self.free_to(t);
        }
        self.emit(Instr::abc(OpCode::LOADUNIT, dst, 0, 0), inner.span);
    }
}

/// Source span of a call argument.
fn arg_span(a: &Arg) -> Span {
    match a {
        Arg::Positional(x) | Arg::Keyword { value: x, .. } => x.span,
        Arg::Placeholder(s) | Arg::Spread { span: s, .. } => *s,
    }
}

/// Whether `e` produces a bool by construction (no runtime check needed when
/// it is the right operand of `and`/`or`).
fn is_bool_syntax(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Bool(_) | ExprKind::Not(_) | ExprKind::Compare { .. } | ExprKind::Logic { .. }
    )
}

// Tests: `cargo test -p valo-compiler codegen`.

/// An argument of `native_call`.
enum NArg<'a> {
    /// An expression.
    Expr(&'a Expr),
    /// `none`.
    None,
    /// A bool.
    Bool(bool),
    /// A list of strings.
    Strs(&'a [String]),
    /// A list of expressions.
    Exprs(Vec<&'a Expr>),
    /// A list of ints.
    Ints(Vec<i64>),
    /// A register that holds the value already.
    Reg(u8),
}

#[cfg(test)]
mod tests {
    use crate::span::SourceMap;
    use crate::{CompileOptions, compile_source};

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__toplevel_globals.snap
    #[test]
    fn toplevel_globals() {
        insta::assert_snapshot!(disasm("let a = 1\nlet b = a + 2\nlet _ = b\nb * a"));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__nested_conditional.snap
    #[test]
    fn nested_conditional() {
        insta::assert_snapshot!(disasm(
            "let n = 5\nif n < 0: -1\nelif n == 0: 0\nelse: 1\nif n > 2 then 1.5 else 2.5"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__block_registers_are_reused.snap
    #[test]
    fn block_registers_are_reused() {
        // Hand count: the `if` value goes to R0 (dst). First block: a → R1,
        // b → R2, `a + b` uses R0 and temp R3 → 4 registers. Second block:
        // c → R1 again (the first block's registers were released) → no more.
        let d = disasm(
            "if true:\n    let a = 1\n    let b = 2\n    a + b\nelse: 0\n\
             if true:\n    let c = 3\n    c\nelse: 0",
        );
        assert!(d.starts_with("function <main> arity=0 regs=4 "), "{d}");
        insta::assert_snapshot!(d);
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__chain_logic_assert.snap
    #[test]
    fn chain_logic_assert() {
        insta::assert_snapshot!(disasm(
            "let x = 3\n0 < x <= 10\nx > 1 and x\nx > 1 or false\nassert x * 2 == 6\nassert not false"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__overload_dispatcher.snap
    #[test]
    fn overload_dispatcher() {
        // The more specific member (int) is tried first; `any` needs no test;
        // the omitted `k` is passed on.
        insta::assert_snapshot!(disasm(
            "fn f(x: any, k: int = 1) -> int = k\n\
             overload fn f(x: int | none, k: int = 2) -> int = k\nf(3)"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__match_arms.snap
    #[test]
    fn match_arms() {
        // `x` is matched in its own register; `n` is the payload's; the last
        // arm of `f` needs no NOMATCH; both calls are tail calls.
        insta::assert_snapshot!(disasm(
            "fn f(x: any) -> any\n    match x:\n        1 ~> f(2)\n        true ~> 0\n        \
             ok(n: int) if n > 0 ~> f(n)\n        none ~> 1\n        y ~> y\n\
             match f(1):\n    'a' ~> 1\n    _: int ~> 2"
        ));
    }

    #[test]
    fn float_constants_keep_signed_zero() {
        let d = disasm("0.0 + -0.0 + 0.0 + 1.5");
        assert!(
            d.contains("constants:\n  0  float 0.0\n  1  float -0.0\n  2  float 1.5\n"),
            "{d}"
        );
    }

    fn disasm(src: &str) -> String {
        let sm = SourceMap::new("t.vl", src);
        let p = compile_source(&sm, CompileOptions::default()).expect("compiles");
        valo_vm::disasm::disassemble(&p)
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__three_op_expression.snap
    #[test]
    fn three_op_expression() {
        insta::assert_snapshot!(disasm("(1 + 70000) * -3 - 2 ** 2"));
    }

    #[test]
    fn constants_are_deduplicated() {
        let d = disasm("100000 + 100000 + 40000");
        assert!(
            d.contains("constants:\n  0  int 100000\n  1  int 40000\n"),
            "{d}"
        );
    }

    #[test]
    fn register_limit_is_reported() {
        // A comparison chain keeps one register per operand (no recursion).
        let operands: Vec<String> = (0..300).map(|i| i.to_string()).collect();
        let sm = SourceMap::new("t.vl", operands.join(" < "));
        let err = compile_source(&sm, CompileOptions::default()).unwrap_err();
        assert_eq!(err.iter().map(|d| d.code).collect::<Vec<_>>(), ["E0301"]);
    }

    #[test]
    fn deep_nesting_compiles() {
        // The deepest expression the parser accepts goes through every pass
        // on a test thread's small stack.
        let n = crate::parser::MAX_DEPTH as usize / 2 - 1;
        let src = format!("{}1{}", "(1 + ".repeat(n), ")".repeat(n));
        let sm = SourceMap::new("t.vl", src);
        assert!(compile_source(&sm, CompileOptions::default()).is_ok());
        let ifs = format!(
            "{}1{}",
            "if true then ".repeat(n / 2),
            " else 0".repeat(n / 2)
        );
        let sm = SourceMap::new("t.vl", ifs);
        assert!(compile_source(&sm, CompileOptions::default()).is_ok());
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__two_functions.snap
    #[test]
    fn two_functions() {
        insta::assert_snapshot!(disasm(
            "print(sq(3) + add(1, sq(2)))\nfn sq(x: int) -> int = x * x\n\
             fn add(a: int, b: int) -> int\n    let s = a + b\n    s\n\
             let r = 5 |> add(1)\nr |> print"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__defaults_prologue.snap
    #[test]
    fn defaults_prologue() {
        // Two defaults (the second uses the first parameter); calls with
        // keywords out of order, with a gap, and through a pipe.
        insta::assert_snapshot!(disasm(
            "fn f(a: int, b: int = 1, c: int = a * 2) -> int = a + b + c\n\
             f(1, c=3, b=4)\nf(1, c=3)\nf(1)\n5 |> f(b=0)"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__closures.snap
    #[test]
    fn closures() {
        // `mid` captures `a` from a register of `outer`; the lambda captures
        // `a` from `mid`'s captures, `b` from a register and `mid` itself.
        insta::assert_snapshot!(disasm(
            "fn outer(a: int) -> int\n    fn mid(b: int) -> int\n        \
             let f = c => a + b + c + mid(0)\n        f(1)\n    mid(10)"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__partials.snap
    #[test]
    fn partials() {
        // A partial binds its fixed argument once, then builds the lambda; a
        // pipe into `_` is a plain call (no CLOSURE).
        insta::assert_snapshot!(disasm(
            "fn add(a: int, b: int) -> int = a + b\nlet inc = add(1, _)\nprint(5 |> add(2, _))"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__strings.snap
    #[test]
    fn strings() {
        // Text pieces are constants (deduplicated); every part goes into
        // consecutive registers, then one CONCAT.
        insta::assert_snapshot!(disasm(
            "let n = 2\nprint('a')\nprint('n = {n}, next {n + 1}, a')"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__lists.snap
    #[test]
    fn lists() {
        // Elements into consecutive registers, one NEWLIST; INDEX; a
        // comprehension calls the built-ins by slot (GETGLOBAL of `map`
        // even though `map` is rebound) with `<comprehension@…>` lambdas.
        insta::assert_snapshot!(disasm(
            "let xs = [1, 2, 3]\nlet map = 0\nlet y = xs[1]\n[x * y for x in xs if x in [1, 3]]"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__dicts.snap
    #[test]
    fn dicts() {
        insta::assert_snapshot!(disasm(
            "let cfg: any = {'port': 22}\ncfg.port\n(1, {}, cfg['a'].b)"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__records.snap
    #[test]
    fn records() {
        // A default, a check per field; a copy reads the other fields.
        insta::assert_snapshot!(disasm(
            "def disk as\n    host: str\n    mount: any = '/'\n    used: size\ndef size as int\n\
             let d = disk(used=1, host='nas')\ndisk(**d, used=2)"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__methods.snap
    #[test]
    fn methods() {
        // A known receiver: GETGLOBAL, no check of `self`. A wrapped one or an
        // unknown one: METHOD. Both in tail position too.
        insta::assert_snapshot!(disasm(
            "def a as\n    x: int\n    fn f(n: int, k: int = 1) -> int = self->f(n + self.x)\n\
             def b as a\n    fn g() -> int = self->f(2, k=3)\n\
             fn h(y: any) -> any = y->f(1)\nlet p = 5 |> a(x=1)->f(_)"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__codegen__tests__tail_calls.snap
    #[test]
    fn accumulators() {
        // Start values after the checks of the parameters; own calls pass
        // everything, a kept one by MOVE; a call from a lambda is no tail call
        // of the fn.
        insta::assert_snapshot!(disasm(
            "@acc(a = n, b: int = a)\nfn f(n: int, k: int = 1) -> int\n    if n == 0: a\n    \
             elif n < 0: f(n, a=0, b=b) + k\n    elif n > 9: map([n], m => f(m, b=1, a=a))[0]\n    \
             else: f(n - 1, b=a)\n\
             def d as\n    x: int\n    @acc(s = self.x)\n    fn m(n: int) -> int = self->m(n)\nf(3)"
        ));
    }

    #[test]
    fn own_loops() {
        // TAKE only for what is read once and gets a new value: not `xs` (it
        // stays), not `a` (a lambda captures it), not `b` (read twice, once by
        // the name of a pattern). Only changed values are checked again.
        insta::assert_snapshot!(disasm(
            "@acc(i = 0, out: list<int> = [])\nfn f(xs: list<int>) -> list<int>\n    \
             if i == len(xs): out\n    else: f(xs, i=i + 1, out=out->append(xs[i]))\n\
             fn g(a: any, b: any) -> any\n    | 0, _ ~> b\n    | x, y ~> g(() => a, [b, y])\nf([])"
        ));
    }

    #[test]
    fn tail_calls() {
        // Tail calls in both branches and at the end of a block; the call in
        // `1 + loop(...)` and the calls in <main> are not tail calls.
        insta::assert_snapshot!(disasm(
            "fn loop(n: int, acc: int) -> int\n    if n == 0: acc\n    elif n < 0: loop(-n, acc)\n    \
             else:\n        let m = n - 1\n        loop(m, acc + 1)\n\
             fn g(n: int) -> int = 1 + loop(n, 0)\nprint(g(3))"
        ));
    }
}
