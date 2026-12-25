//! # Checks before a program runs (`verify.rs`, 12.5)
//!
//! **What this file is:** `verify` walks a program that was read from bytes
//! and makes sure that everything in it that is a number means something:
//! registers, constants, jumps, functions, globals, types, positions. The VM
//! relies on it: a wrong register would be a panic, a wrong type a wrong
//! message.
//!
//! It does not follow the flow of the code. A program can still read a
//! register nobody wrote (it holds `()`) or run forever. So this guards
//! against damaged files, not against malicious ones.
//!
//! **Textbook chapter:** `docs/impl/16-embedding.md`.
//!
//! ## Where to change things
//!
//! | I want to…                        | Look at                              |
//! |-----------------------------------|--------------------------------------|
//! | add an instruction                | `Code::instr`: which registers and numbers it uses |
//! | add a field to `Proto`, `Program` | `Check::proto`, `Check::program`     |

use std::collections::HashSet;
use std::rc::Rc;

use crate::builtins::NATIVES;
use crate::chunk::{
    Const, FnSig, GlobalKind, NativeId, Program, Proto, SrcSpan, StateType, Type, TypeBody,
    UpvalSrc,
};
use crate::opcode::{Instr, OpCode};
use crate::text::TextPattern;

/// How deep functions can be nested in functions, and types in types: the
/// parser stops far earlier.
const MAX_DEPTH: usize = 1000;

type Checked = Result<(), String>;

/// `Ok` if every number in `program` is valid, else what is wrong.
pub fn verify(program: &Program) -> Checked {
    Check { program }.program()
}

fn ensure(ok: bool, what: impl FnOnce() -> String) -> Checked {
    if ok { Ok(()) } else { Err(what()) }
}

struct Check<'p> {
    program: &'p Program,
}

impl Check<'_> {
    fn program(&self) -> Checked {
        let p = self.program;
        self.files()?;
        ensure(
            p.natives.is_empty() || p.natives.len() == NATIVES.len(),
            || "types of other built-ins".into(),
        )?;
        for sig in &p.natives {
            self.sig(sig)?;
        }
        for (i, g) in p.globals.iter().enumerate() {
            let ok = match g.kind {
                GlobalKind::User => true,
                GlobalKind::Native(NativeId(n)) => usize::from(n) < NATIVES.len(),
                GlobalKind::Host(n) => (n as usize) < p.imports.len(),
            };
            ensure(ok, || {
                format!("global {i} is a function that does not exist")
            })?;
        }
        self.types()?;
        for import in &p.imports {
            ensure(import.params.len() == import.sig.params.len(), || {
                format!("the parameters of `{}`", import.name)
            })?;
            self.sig(&import.sig)?;
            self.span(import.span)?;
        }
        for top in p.inits.iter().chain([&p.main]) {
            ensure(
                top.arity == 0 && top.accs == 0 && top.upvals.is_empty(),
                || format!("`{}` has parameters", top.name),
            )?;
            self.proto(top, None, 0)?;
        }
        let functions: HashSet<u32> = p.functions().map(|(slot, ..)| slot).collect();
        for e in &p.exports {
            ensure(functions.contains(&e.slot), || {
                format!("`{}` is not a function", e.name)
            })?;
        }
        Ok(())
    }

    /// `Program::line_col` works for every position.
    fn files(&self) -> Checked {
        let files = &self.program.files;
        // RUST: a function, because a closure cannot be generic.
        fn sorted(xs: impl Iterator<Item = u32>) -> bool {
            xs.is_sorted_by(|a, b| a < b)
        }
        let ok = files.first().is_some_and(|f| f.base == 0)
            && sorted(files.iter().map(|f| f.base))
            && files.iter().all(|f| {
                f.line_starts.first() == Some(&0) && sorted(f.line_starts.iter().copied())
            });
        ensure(ok, || "the table of files".into())
    }

    fn span(&self, s: SrcSpan) -> Checked {
        ensure(s.start <= s.end, || "a position in the source".into())
    }

    fn types(&self) -> Checked {
        let p = self.program;
        for (i, t) in p.types.iter().enumerate() {
            let bad = || format!("type `{}`", t.name);
            let (own, wraps) = match &t.body {
                TypeBody::Alias(to) => {
                    self.ty(to, 0)?;
                    ensure(self.ends(to, 0), || format!("type `{}` is itself", t.name))?;
                    continue;
                }
                TypeBody::Record(ty) => (ty, false),
                TypeBody::Class { ty, base } => {
                    self.ty(base, 0)?;
                    (ty, true)
                }
            };
            ensure(own.id.0 as usize == i && own.wraps == wraps, bad)?;
            for (_, slot) in &own.methods {
                self.user_global(*slot)?;
            }
            let known = |id: u32| (id as usize) < p.types.len();
            match own.state {
                None => {}
                Some(StateType::Value { ctor, states, .. }) => {
                    self.user_global(ctor)?;
                    ensure(known(states.0), bad)?;
                }
                Some(StateType::States { of }) => ensure(known(of.0), bad)?,
            }
        }
        Ok(())
    }

    /// Whether looking through aliases and unions ends: `def a = a` does not.
    fn ends(&self, t: &Type, depth: usize) -> bool {
        depth <= self.program.types.len()
            && match t {
                Type::Union(ts) => ts.iter().all(|t| self.ends(t, depth)),
                _ => (t.alias(&self.program.types)).is_none_or(|t| self.ends(t, depth + 1)),
            }
    }

    fn ty(&self, t: &Type, depth: usize) -> Checked {
        ensure(depth < MAX_DEPTH, || "a type is nested too deep".into())?;
        let all = |ts: &[Type]| ts.iter().try_for_each(|t| self.ty(t, depth + 1));
        match t {
            Type::Any | Type::Var(_) | Type::Unit | Type::Int | Type::Float | Type::Bool => Ok(()),
            Type::Str | Type::Regex | Type::None => Ok(()),
            Type::List(t) => self.ty(t, depth + 1),
            Type::Tuple(ts) | Type::Union(ts) => all(ts),
            Type::Dict(a, b) | Type::Result(a, b) => {
                self.ty(a, depth + 1)?;
                self.ty(b, depth + 1)
            }
            Type::Fn(ts, ret) => {
                all(ts)?;
                self.ty(ret, depth + 1)
            }
            Type::Named(id, name) => ensure((id.0 as usize) < self.program.types.len(), || {
                format!("type `{name}` does not exist")
            }),
        }
    }

    fn sig(&self, sig: &FnSig) -> Checked {
        sig.params.iter().try_for_each(|t| self.ty(t, 0))?;
        self.ty(&sig.ret, 0)
    }

    fn user_global(&self, slot: u32) -> Checked {
        let g = self.program.globals.get(slot as usize);
        ensure(g.is_some_and(|g| g.kind == GlobalKind::User), || {
            format!("global {slot} cannot be set")
        })
    }

    /// `parent`: the function whose `CLOSURE` makes this one.
    fn proto(&self, p: &Rc<Proto>, parent: Option<&Proto>, depth: usize) -> Checked {
        self.function(p, parent, depth)
            .map_err(|why| match why.starts_with("in `") {
                true => why,
                false => format!("in `{}`: {why}", p.name),
            })
    }

    fn function(&self, p: &Rc<Proto>, parent: Option<&Proto>, depth: usize) -> Checked {
        ensure(depth < MAX_DEPTH, || "functions are nested too deep".into())?;
        let regs = usize::from(p.num_regs);
        let slots = usize::from(p.arity) + usize::from(p.accs);
        let hidden = u8::from(p.is_method);
        ensure(
            hidden <= p.required && p.required <= p.arity && slots <= regs,
            || "the number of parameters".into(),
        )?;
        ensure(p.spans.len() == p.code.len(), || "the positions".into())?;
        self.span(p.def_span)?;
        p.spans.iter().try_for_each(|s| self.span(*s))?;
        let size = p.code.len();
        ensure(p.loop_start.is_none_or(|at| (at as usize) < size), || {
            "the start of the loop".into()
        })?;
        for l in &p.locals {
            let ok =
                usize::from(l.reg) < regs && l.start_pc <= l.end_pc && l.end_pc as usize <= size;
            ensure(ok, || format!("the variable `{}`", l.name))?;
        }
        for u in &p.upvals {
            let ok = match (u.src, parent) {
                (UpvalSrc::Reg(r), Some(f)) => r < f.num_regs,
                (UpvalSrc::Upval(i), Some(f)) => usize::from(i) < f.upvals.len(),
                (UpvalSrc::Current, Some(_)) => true,
                (_, None) => false,
            };
            ensure(ok, || format!("the captured value `{}`", u.name))?;
        }
        p.checks.iter().try_for_each(|c| self.ty(&c.ty, 0))?;
        p.ret_type.iter().try_for_each(|t| self.ty(t, 0))?;
        p.sigs.iter().try_for_each(|s| self.sig(s))?;
        for t in &p.patterns {
            if let TextPattern::Holes { texts, holes } = t {
                ensure(texts.len() == holes.len() + 1, || "a text pattern".into())?;
            }
        }
        let code = Code {
            check: self,
            p,
            regs,
        };
        for (pc, i) in p.code.iter().enumerate() {
            code.instr(pc, *i)
                .map_err(|why| format!("instruction {pc} ({i:?}): {why}"))?;
        }
        (p.protos.iter()).try_for_each(|child| self.proto(child, Some(p), depth + 1))
    }
}

/// The instructions of one function.
struct Code<'c> {
    check: &'c Check<'c>,
    p: &'c Proto,
    regs: usize,
}

impl Code<'_> {
    /// The registers `from..from + n` exist.
    fn window(&self, from: u8, n: usize) -> Checked {
        ensure(usize::from(from) + n <= self.regs, || {
            "no such register".into()
        })
    }

    fn index(&self, i: u16, len: usize, what: &str) -> Checked {
        ensure(usize::from(i) < len, || format!("no such {what}"))
    }

    /// An instruction follows the one that may be skipped.
    fn skips(&self, pc: usize) -> Checked {
        self.jump(pc, 1)
    }

    /// `offset` after the next instruction there is another one.
    fn jump(&self, pc: usize, offset: i32) -> Checked {
        let target = pc as i64 + 1 + i64::from(offset);
        ensure((0..self.p.code.len() as i64).contains(&target), || {
            "it leaves the function".into()
        })
    }

    /// The constant is the name of a field or method.
    fn name(&self, i: u16) -> Checked {
        let k = self.p.consts.get(usize::from(i));
        ensure(matches!(k, Some(Const::Str(_))), || "no such name".into())
    }

    fn instr(&self, pc: usize, i: Instr) -> Checked {
        let program = self.check.program;
        let op = i.op().map_err(|b| format!("no instruction {b}"))?;
        let (a, b, c, bx) = (i.a(), i.b(), i.c(), i.bx());
        let (many_b, many_c) = (usize::from(b), usize::from(c));
        // `A` is a register, except in jumps.
        if op != OpCode::JMP {
            self.window(a, 1)?;
        }
        // EXTEND: what else a new instruction uses.
        match op {
            OpCode::LOADUNIT
            | OpCode::RETURN
            | OpCode::LOADI
            | OpCode::ECHO
            | OpCode::LOADBOOL
            | OpCode::GETSELF
            | OpCode::LOADNONE
            | OpCode::LOADMISSING => Ok(()),
            OpCode::LOADK => self.index(bx, self.p.consts.len(), "constant"),
            OpCode::ADD
            | OpCode::SUB
            | OpCode::MUL
            | OpCode::DIV
            | OpCode::IDIV
            | OpCode::MOD
            | OpCode::POW
            | OpCode::EQ
            | OpCode::NE
            | OpCode::LT
            | OpCode::LE
            | OpCode::INDEX => {
                self.window(b, 1)?;
                self.window(c, 1)
            }
            OpCode::NEG | OpCode::MOVE | OpCode::NOT | OpCode::TRY | OpCode::TAKE => {
                self.window(b, 1)
            }
            OpCode::UNPACK => {
                self.window(b, 1)?;
                self.skips(pc)
            }
            OpCode::GETGLOBAL => self.index(bx, program.globals.len(), "global"),
            OpCode::SETGLOBAL => self.check.user_global(bx.into()),
            OpCode::TEST => self.skips(pc),
            OpCode::JMP => self.jump(pc, i.sj_offset()),
            OpCode::JMPIFSET => self.jump(pc, i.sbx().into()),
            // The function, then the arguments.
            OpCode::CALL | OpCode::TAILCALL | OpCode::CALLOWN | OpCode::TAILOWN => {
                self.window(a, 1 + many_b)
            }
            OpCode::LOOP | OpCode::NOMATCH => self.window(a, many_b),
            OpCode::CLOSURE => self.index(bx, self.p.protos.len(), "function"),
            OpCode::GETUPVAL => self.index(b.into(), self.p.upvals.len(), "captured value"),
            OpCode::CONCAT | OpCode::NEWLIST | OpCode::NEWTUPLE => self.window(b, many_c),
            OpCode::NEWDICT => self.window(b, 2 * many_c),
            OpCode::GETFIELD => self.name(bx),
            OpCode::METHOD => {
                self.window(a, 2)?;
                self.name(bx)
            }
            OpCode::ASSERT => self.window(a, if b == 1 { 3 } else { 1 }),
            OpCode::CHECKTYPE => self.index(bx, self.p.checks.len(), "type check"),
            OpCode::ISTYPE => {
                self.index(bx, self.p.checks.len(), "type check")?;
                self.skips(pc)
            }
            OpCode::MATCHTEXT => {
                let n = match self.p.patterns.get(usize::from(bx)) {
                    None => return Err("no such text pattern".into()),
                    Some(TextPattern::Holes { holes, .. }) => holes.len(),
                    Some(TextPattern::Regex { groups, .. }) => groups.len(),
                };
                self.window(a, n)?;
                self.skips(pc)
            }
            OpCode::NEWOBJ => {
                let ty = program.types.get(usize::from(bx));
                match ty.and_then(|t| t.body.own()) {
                    None => Err("no such type of record".into()),
                    Some(ty) => self.window(0, if ty.wraps { 1 } else { ty.fields.len() }),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::{GlobalDesc, ProtoBuilder, TypeDesc, TypeId};

    fn unit() -> Instr {
        Instr::abc(OpCode::RETURN, 0, 0, 0)
    }

    /// The error of a program with this first instruction.
    fn error(i: Instr) -> String {
        let p = ProtoBuilder::new("<main>", 2).op(i).op(unit()).op(unit());
        verify(&p.program()).expect_err("a wrong instruction")
    }

    #[test]
    fn wrong_numbers() {
        use OpCode as O;
        for (i, why) in [
            (Instr(0xff), "no instruction 255"),
            (Instr::abc(O::LOADUNIT, 2, 0, 0), "no such register"),
            (Instr::abc(O::ADD, 0, 1, 2), "no such register"),
            (Instr::abc(O::MOVE, 0, 9, 0), "no such register"),
            (Instr::abc(O::CALL, 1, 1, 0), "no such register"),
            (Instr::abc(O::TAILOWN, 0, 2, 0), "no such register"),
            (Instr::abc(O::LOOP, 1, 2, 0), "no such register"),
            (Instr::abc(O::NEWLIST, 0, 1, 2), "no such register"),
            (Instr::abc(O::NEWDICT, 0, 1, 1), "no such register"),
            (Instr::abc(O::ASSERT, 0, 1, 0), "no such register"),
            (Instr::abx(O::METHOD, 1, 0), "no such register"),
            (Instr::abx(O::LOADK, 0, 0), "no such constant"),
            (Instr::abx(O::GETFIELD, 0, 0), "no such name"),
            (Instr::abx(O::GETGLOBAL, 0, 0), "no such global"),
            (Instr::abx(O::SETGLOBAL, 0, 0), "global 0 cannot be set"),
            (Instr::abx(O::CLOSURE, 0, 0), "no such function"),
            (Instr::abc(O::GETUPVAL, 0, 0, 0), "no such captured value"),
            (Instr::abx(O::CHECKTYPE, 0, 0), "no such type check"),
            (Instr::abx(O::MATCHTEXT, 0, 0), "no such text pattern"),
            (Instr::abx(O::NEWOBJ, 0, 0), "no such type of record"),
            (Instr::sj(O::JMP, 2), "it leaves the function"),
            (Instr::sj(O::JMP, -2), "it leaves the function"),
            (Instr::asbx(O::JMPIFSET, 0, -2), "it leaves the function"),
        ] {
            let e = error(i);
            assert!(
                e.starts_with("in `<main>`: instruction 0") && e.ends_with(why),
                "{e}"
            );
        }
        // A test skips the next instruction: there must be another.
        let p = ProtoBuilder::new("<main>", 1)
            .op(Instr::abc(O::TEST, 0, 0, 0))
            .op(unit());
        assert!(verify(&p.program()).is_err());
    }

    #[test]
    fn wrong_tables() {
        let main = || ProtoBuilder::new("<main>", 1).op(unit()).program();
        assert_eq!(verify(&main()), Ok(()));
        let wrong = |change: fn(&mut Program)| {
            let mut p = main();
            change(&mut p);
            verify(&p).expect_err("a wrong table")
        };
        wrong(|p| p.files.clear());
        wrong(|p| p.files[0].line_starts.clear());
        wrong(|p| Rc::make_mut(&mut p.main).spans.clear());
        wrong(|p| Rc::make_mut(&mut p.main).arity = 1);
        wrong(|p| Rc::make_mut(&mut p.main).ret_type = Some(Type::Named(TypeId(0), "t".into())));
        wrong(|p| {
            p.globals.push(GlobalDesc {
                name: "app::f".into(),
                kind: GlobalKind::Host(0),
            });
        });
        let e = wrong(|p| {
            p.types.push(TypeDesc {
                name: "t".into(),
                params: vec![],
                body: TypeBody::Alias(Type::Union(vec![
                    Type::Int,
                    Type::Named(TypeId(0), "t".into()),
                ])),
            });
        });
        assert_eq!(e, "type `t` is itself");
    }
}
