//! # Values that cross threads (`portable.rs`, 9.1)
//! **What this file is:** a copy of a `Value` (and of a `RuntimeError`) that
//! holds no `Rc`, so it may move to another thread. A task (`task.rs`, S37)
//! runs in its own VM on a worker thread: the function it runs and every
//! value that function captured are copied into a `Portable` here, sent, and
//! turned back into ordinary values there. The result comes back the same way.
//!
//! This is Erlang's rule (messages are copied): values are immutable and
//! acyclic, so a copy behaves exactly like the original. A value that shares
//! one part twice (`[xs, xs]`) is copied twice; equality cannot tell.
//!
//! - Functions cross as the number of their compiled code (`Protos`, the
//!   same order on both sides: the program is the same bytes) plus their
//!   captured values.
//! - Records cross as their `TypeId` plus their fields.
//! - Regexes cross as their source and are compiled again (once per worker).
//!
//! ## Where to change things
//! | I want to…                         | Look at                         |
//! |------------------------------------|---------------------------------|
//! | send a new kind of `Value`         | `Portable`, `to_portable`, `Thaw::value` |
//! | change how functions are numbered  | `Protos::new`                   |
//! | send more of a runtime error       | `PortableError`                 |

use std::collections::HashMap;
use std::rc::Rc;

use crate::chunk::{NativeId, Program, Proto, RecordType, SrcSpan, TypeDesc, TypeId};
use crate::error::{Access, ErrTrail, ErrorKind, RuntimeError, Site, TraceEntry};
use crate::text::Re;
use crate::value::{Closure, Dict, ErrVal, Key, Obj, Value};

/// A value without `Rc`: it can move to another thread.
#[derive(Debug, Clone, PartialEq)]
pub enum Portable {
    /// `()`.
    Unit,
    /// `true` / `false`.
    Bool(bool),
    /// An int.
    Int(i64),
    /// A float.
    Float(f64),
    /// `none`.
    None,
    /// A built-in function.
    Native(NativeId),
    /// The omitted-argument sentinel; never a language value.
    Missing,
    /// A str.
    Str(String),
    /// A regex, by its source.
    Regex(String),
    /// A list.
    List(Vec<Portable>),
    /// A tuple.
    Tuple(Vec<Portable>),
    /// A dict, entries in order.
    Dict(Vec<(Portable, Portable)>),
    /// A record or class: its type and fields.
    Obj(TypeId, Vec<Portable>),
    /// `ok(v)`.
    Ok(Box<Portable>),
    /// `err(e)` with its history.
    Err(Box<PortableErr>),
    /// A function: the number of its code (`Protos`) and its captures.
    Closure(u32, Vec<Portable>),
}

/// The inside of an `err` (`ErrVal`).
#[derive(Debug, Clone, PartialEq)]
pub struct PortableErr {
    /// The error value.
    pub payload: Portable,
    /// `context` messages.
    pub context: Vec<String>,
    /// Where it was made.
    pub origin: PortableSite,
    /// Every `?` that passed it on.
    pub propagated: Vec<PortableSite>,
}

/// A `Site`.
#[derive(Debug, Clone, PartialEq)]
pub struct PortableSite {
    /// Function display name.
    pub fn_name: String,
    /// Source span.
    pub span: SrcSpan,
}

impl PortableSite {
    fn new(s: &Site) -> PortableSite {
        PortableSite {
            fn_name: s.fn_name.to_string(),
            span: s.span,
        }
    }

    fn site(&self) -> Site {
        Site {
            fn_name: self.fn_name.as_str().into(),
            span: self.span,
        }
    }
}

/// Every compiled function of a program, numbered: first the top-level code
/// of each module and what it contains (depth first), then `main`. Both
/// sides of a thread number the same program the same way.
#[derive(Debug, Default)]
pub struct Protos {
    /// By number.
    list: Vec<Rc<Proto>>,
    /// Number by address (only compared, never followed).
    ids: HashMap<*const Proto, u32>,
}

impl Protos {
    /// Number the functions of `program`.
    pub fn new(program: &Program) -> Protos {
        fn walk(p: &Rc<Proto>, out: &mut Protos) {
            let id = out.list.len() as u32;
            out.ids.insert(Rc::as_ptr(p), id);
            out.list.push(Rc::clone(p));
            for child in &p.protos {
                walk(child, out);
            }
        }
        let mut out = Protos::default();
        for init in &program.inits {
            walk(init, &mut out);
        }
        walk(&program.main, &mut out);
        out
    }

    /// The number of `p`; `None` if it is not part of the program.
    pub fn id(&self, p: &Rc<Proto>) -> Option<u32> {
        self.ids.get(&Rc::as_ptr(p)).copied()
    }

    /// The function numbered `id`.
    pub fn get(&self, id: u32) -> Option<&Rc<Proto>> {
        self.list.get(id as usize)
    }
}

/// Why a value cannot be copied: a function that is not part of the
/// program. Cannot happen for a compiled program; kept as an error so that
/// a VM bug is a message, not a crash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unknown;

/// `v` as a portable copy.
pub fn to_portable(v: &Value, protos: &Protos) -> Result<Portable, Unknown> {
    let all = |xs: &[Value]| -> Result<Vec<Portable>, Unknown> {
        xs.iter().map(|x| to_portable(x, protos)).collect()
    };
    Ok(match v {
        Value::Unit => Portable::Unit,
        Value::Bool(b) => Portable::Bool(*b),
        Value::Int(n) => Portable::Int(*n),
        Value::Float(x) => Portable::Float(*x),
        Value::None => Portable::None,
        Value::Native(id) => Portable::Native(*id),
        // The Rust closure behind it belongs to one thread (12.4).
        Value::Host(_) => return Err(Unknown),
        Value::Missing => Portable::Missing,
        Value::Str(s) => Portable::Str(s.to_string()),
        Value::Regex(r) => Portable::Regex(r.source().to_string()),
        Value::List(xs) => Portable::List(all(xs)?),
        Value::Tuple(xs) => Portable::Tuple(all(xs)?),
        Value::Dict(d) => Portable::Dict(
            d.iter()
                .map(|(k, x)| Ok((to_portable(k.value(), protos)?, to_portable(x, protos)?)))
                .collect::<Result<_, Unknown>>()?,
        ),
        Value::Obj(o) => Portable::Obj(o.ty.id, all(&o.fields)?),
        Value::Ok(x) => Portable::Ok(Box::new(to_portable(x, protos)?)),
        Value::Err(e) => Portable::Err(Box::new(PortableErr {
            payload: to_portable(&e.payload, protos)?,
            context: e.context.iter().map(|c| c.to_string()).collect(),
            origin: PortableSite::new(&e.origin),
            propagated: e.propagated.iter().map(PortableSite::new).collect(),
        })),
        Value::Closure(c) => {
            Portable::Closure(protos.id(&c.proto).ok_or(Unknown)?, all(&c.captures)?)
        }
    })
}

/// Turns portable copies back into values on one thread: knows that
/// thread's functions and record types, and keeps compiled regexes.
pub struct Thaw<'a> {
    /// The functions of this thread's copy of the program.
    pub protos: &'a Protos,
    /// Its types (`Program::types`).
    pub types: &'a [TypeDesc],
    /// Regexes compiled so far, by source.
    pub regexes: &'a mut HashMap<String, Rc<Re>>,
}

impl Thaw<'_> {
    /// The value of `p`.
    pub fn value(&mut self, p: Portable) -> Result<Value, Unknown> {
        Ok(match p {
            Portable::Unit => Value::Unit,
            Portable::Bool(b) => Value::Bool(b),
            Portable::Int(n) => Value::Int(n),
            Portable::Float(x) => Value::Float(x),
            Portable::None => Value::None,
            Portable::Native(id) => Value::Native(id),
            Portable::Missing => Value::Missing,
            Portable::Str(s) => Value::Str(s.into()),
            Portable::Regex(source) => Value::Regex(self.regex(source)?),
            Portable::List(xs) => Value::List(Rc::new(self.all(xs)?)),
            Portable::Tuple(xs) => Value::Tuple(self.all(xs)?.into()),
            Portable::Dict(entries) => {
                let mut d = Dict::with_capacity(entries.len());
                for (k, x) in entries {
                    let k = Key::new(self.value(k)?).map_err(|_| Unknown)?;
                    d.insert(k, self.value(x)?);
                }
                Value::Dict(Rc::new(d))
            }
            Portable::Obj(id, fields) => Value::Obj(Rc::new(Obj {
                ty: self.record(id)?,
                fields: self.all(fields)?.into(),
            })),
            Portable::Ok(x) => Value::Ok(Rc::new(self.value(*x)?)),
            Portable::Err(e) => {
                let e = *e;
                Value::Err(Rc::new(ErrVal {
                    payload: self.value(e.payload)?,
                    context: e.context.into_iter().map(Rc::from).collect(),
                    origin: e.origin.site(),
                    propagated: e.propagated.iter().map(PortableSite::site).collect(),
                }))
            }
            Portable::Closure(id, captures) => Value::Closure(Rc::new(Closure {
                proto: Rc::clone(self.protos.get(id).ok_or(Unknown)?),
                captures: self.all(captures)?.into(),
            })),
        })
    }

    fn all(&mut self, xs: Vec<Portable>) -> Result<Vec<Value>, Unknown> {
        xs.into_iter().map(|x| self.value(x)).collect()
    }

    fn regex(&mut self, source: String) -> Result<Rc<Re>, Unknown> {
        if let Some(r) = self.regexes.get(&source) {
            return Ok(Rc::clone(r));
        }
        let r = Rc::new(Re::known(&source));
        self.regexes.insert(source, Rc::clone(&r));
        Ok(r)
    }

    /// The record type `id` of this thread.
    pub fn record(&self, id: TypeId) -> Result<Rc<RecordType>, Unknown> {
        let desc = self.types.get(id.0 as usize).ok_or(Unknown)?;
        desc.body.own().cloned().ok_or(Unknown)
    }
}

/// A runtime fault without `Rc`: a task's fault on its way to the thread
/// that waits for it.
#[derive(Debug, Clone)]
pub struct PortableError {
    kind: ErrorKind,
    message: String,
    notes: Vec<String>,
    trace: Vec<(String, SrcSpan, u32, bool)>,
    trail: Option<(Vec<String>, PortableSite, Vec<PortableSite>)>,
    access: Option<Access>,
    label: Option<&'static str>,
}

impl PortableError {
    /// A copy of `e`.
    pub fn new(e: &RuntimeError) -> PortableError {
        PortableError {
            kind: e.kind,
            message: e.message.clone(),
            notes: e.notes.clone(),
            trace: e
                .trace
                .iter()
                .map(|t| (t.fn_name.to_string(), t.span, t.tail_calls, t.native))
                .collect(),
            trail: e.trail.as_ref().map(|t| {
                let context = t.context.iter().map(|c| c.to_string()).collect();
                let origin = PortableSite::new(&t.origin);
                (
                    context,
                    origin,
                    t.propagated.iter().map(PortableSite::new).collect(),
                )
            }),
            access: e.access.as_deref().cloned(),
            label: e.label,
        }
    }

    /// The fault again, on this thread.
    pub fn error(&self) -> RuntimeError {
        RuntimeError {
            kind: self.kind,
            message: self.message.clone(),
            notes: self.notes.clone(),
            trace: self
                .trace
                .iter()
                .map(|(name, span, tail_calls, native)| TraceEntry {
                    fn_name: name.as_str().into(),
                    span: *span,
                    tail_calls: *tail_calls,
                    native: *native,
                })
                .collect(),
            trail: self.trail.as_ref().map(|(context, origin, propagated)| {
                Box::new(ErrTrail {
                    context: context.iter().map(|c| c.as_str().into()).collect(),
                    origin: origin.site(),
                    propagated: propagated.iter().map(PortableSite::site).collect(),
                })
            }),
            access: self.access.clone().map(Box::new),
            label: self.label,
        }
    }
}

/// The bytes of `program` for worker threads (`postcard`).
pub fn program_bytes(program: &Program) -> Vec<u8> {
    // RUST: serialising plain data into a `Vec` cannot fail.
    postcard::to_allocvec(program).unwrap_or_default()
}

/// A program from `program_bytes`; `None` if the bytes are broken.
pub fn program_from(bytes: &[u8]) -> Option<Program> {
    postcard::from_bytes(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::{
        FileDesc, FnSig, GlobalDesc, HostImport, ProtoBuilder, RecordType, Type, TypeBody,
    };
    use crate::link::HostFn;

    fn program() -> Program {
        let inner = ProtoBuilder::new("inner", 1).arity(1).build();
        let main = ProtoBuilder::new("<main>", 2).proto(inner).build();
        let rec = RecordType {
            id: TypeId(0),
            name: "point".into(),
            fields: vec!["x".into(), "y".into()],
            wraps: false,
            methods: vec![],
            state: None,
        };
        Program {
            inits: vec![],
            main: Rc::new(main),
            globals: vec![GlobalDesc {
                name: "g".into(),
                kind: crate::chunk::GlobalKind::User,
            }],
            types: vec![TypeDesc {
                name: "point".into(),
                params: vec![],
                body: TypeBody::Record(Rc::new(rec)),
            }],
            natives: vec![],
            files: vec![FileDesc {
                name: "t.vl".into(),
                base: 0,
                std: false,
                line_starts: vec![0],
            }],
            needs: Default::default(),
            exports: Vec::new(),
            imports: Vec::new(),
        }
    }

    #[test]
    fn functions_of_an_application_stay() {
        let program = program();
        let import = HostImport {
            name: "app::f".into(),
            params: vec![],
            sig: FnSig {
                params: vec![],
                ret: Type::Unit,
                declared: true,
            },
            span: SrcSpan::default(),
        };
        let f = Value::Host(Rc::new(HostFn { index: 0, import }));
        let captured = Value::Closure(Rc::new(Closure {
            proto: Rc::clone(&program.main.protos[0]),
            captures: vec![f.clone()].into(),
        }));
        for v in [f.clone(), Value::List(Rc::new(vec![f])), captured] {
            assert_eq!(to_portable(&v, &Protos::new(&program)), Err(Unknown));
        }
    }

    #[test]
    fn values_round_trip_through_another_copy_of_the_program() {
        let here = program();
        let there = program_from(&program_bytes(&here)).expect("bytes read back");
        assert_eq!(there, here);
        let (pa, pb) = (Protos::new(&here), Protos::new(&there));
        let point = here.types[0].body.own().cloned().unwrap();
        let closure = Value::Closure(Rc::new(Closure {
            proto: Rc::clone(&here.main.protos[0]),
            captures: vec![Value::Int(3), Value::Str("s".into())].into(),
        }));
        let mut d = Dict::new();
        d.insert(
            Key::str("k"),
            Value::Tuple(vec![Value::Int(1), Value::None].into()),
        );
        let site = Site {
            fn_name: "f".into(),
            span: SrcSpan::new(1, 2),
        };
        let v = Value::List(Rc::new(vec![
            Value::Unit,
            Value::Bool(true),
            Value::Float(1.5),
            Value::Native(NativeId(0)),
            Value::Regex(Rc::new(Re::new("a+").unwrap())),
            Value::Dict(Rc::new(d)),
            Value::Obj(Rc::new(Obj {
                ty: point,
                fields: vec![Value::Int(1), Value::Int(2)].into(),
            })),
            Value::Ok(Rc::new(Value::Int(7))),
            Value::Err(Rc::new(ErrVal {
                payload: Value::Str("bad".into()),
                context: vec!["while x".into()],
                origin: site.clone(),
                propagated: vec![site],
            })),
            closure,
        ]));
        let p = to_portable(&v, &pa).expect("copyable");
        let mut regexes = HashMap::new();
        let mut thaw = Thaw {
            protos: &pb,
            types: &there.types,
            regexes: &mut regexes,
        };
        let back = thaw.value(p).expect("thawed");
        // Functions compare by identity; compare the rest by display and the
        // function by its code number.
        assert_eq!(back.repr(), v.repr());
        let (Value::List(a), Value::List(b)) = (&back, &v) else {
            panic!("list")
        };
        let (Value::Closure(ca), Value::Closure(cb)) = (&a[9], &b[9]) else {
            panic!("closure")
        };
        assert_eq!(pb.id(&ca.proto), pa.id(&cb.proto));
        assert_eq!(ca.captures.len(), 2);
    }

    #[test]
    fn errors_round_trip() {
        let mut e = RuntimeError::new(ErrorKind::HostIo, "boom");
        e.notes.push("help: x".into());
        e.trace.push(TraceEntry {
            fn_name: "f".into(),
            span: SrcSpan::new(3, 4),
            tail_calls: 2,
            native: false,
        });
        assert_eq!(PortableError::new(&e).error(), e);
    }
}
