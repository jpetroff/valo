//! # Desugaring (`desugar.rs`)
//!
//! **What this file is:** a small pass that rewrites convenience syntax into
//! the core forms the later passes understand, so name resolution and code
//! generation never see it: the pipe (plan D24), `_` partial application
//! (plan D6, M6), membership `x in xs` and list comprehensions (D27, M8).
//!
//! ```text
//! x |> f(a, b)   →   f(x, a, b)     the value becomes the FIRST argument
//! x |> f(a, _)   →   f(a, x)        … or fills the first `_` (no lambda)
//! x |> f         →   f(x)           any other right side is called with x
//!
//! f(a, _, k=b)   →   block                       a `_` partial: fixed
//!                      let $a0 = a                arguments are evaluated
//!                      let $a1 = b                once, in source order,
//!                      ($p0) => f($a0, $p0, k=$a1)   when the partial is built
//!
//! x in xs        →   list->contains(xs, x)   x evaluated first; `not in` → not(…)
//! '{x:>8}'       →   '{str::format(x, '>8')}'  (S34)
//! x[a:b]         →   list->slice(x, a, b)    `none` for a bound that is left out (S34)
//! s \ p          →   str->split(s, p)        and the other text operators (S34)
//! [e for x in xs if c]  →  map(filter(xs, x => c), x => e)
//! [e for x in xs for y in ys]  →  flat_map(xs, x => map(ys, y => e))
//! {k: v for x in xs}     →  dict(map(xs, x => (k, v)))
//! ```
//!
//! `contains`, `map`, `filter`, `flat_map` and `dict` are referenced as built-ins by
//! id (`ExprKind::Builtin`), not by name, so a user `let map = …` cannot
//! change what a comprehension does.
//!
//! A piped `Call` records the index of the piped argument (`piped`), which
//! tells code generation to evaluate it before the callee (Q17), and keeps
//! the pipe's span, so errors point at the whole stage. A partial whose
//! callee is not a plain name binds the callee to `$c` first (after a piped
//! value, before the other arguments); a plain name stays in the call so the
//! resolver can still check its arity and keywords. The lambda is marked
//! `partial_of` (its display name becomes `<partial f@l:c>`, D23). Generated
//! names start with `$`, which source code cannot spell, so they never
//! clash with user names; every generated node gets the call's span.
//!
//! **Pipeline position:** `ast::Program` from the parser in → rewritten
//! `ast::Program` out → `resolve.rs`. `--dump ast` shows the program *before*
//! this pass. Entry point: `desugar`.
//!
//! **Textbook chapter:** `docs/impl/04-syntax-analysis.md` (section *Desugaring*).
//!
//! ## Where to change things
//!
//! | I want to…                                   | Look at                     |
//! |----------------------------------------------|-----------------------------|
//! | rewrite another construct                    | `Desugar::expr`, after the children are rewritten |
//! | change the comprehension / `in` rewrite      | `Desugar::comprehension`, `Desugar::membership` |
//! | change the pipe rewrite                      | `Desugar::pipe`             |
//! | change the partial rewrite                   | `Desugar::partial`          |
//! | visit a new expression kind                  | `Desugar::children`         |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `&mut` traversal that edits the tree in place (*Ownership and borrowing*).
//! - `std::mem::replace` to move a value out of a `&mut` place (*Ownership and borrowing*).

use valo_vm::builtins::native_id;

use crate::ast::{
    Arg, BinOp, Binding, Clause, CmdArg, DefBody, Expr, ExprKind, FnDef, Import, ImportPath,
    ImportWhat, Item, Lambda, LambdaOrigin, LogicOp, NodeId, Param, Path, Program, StrPart, TextOp,
};
use crate::span::Span;

/// The native behind `x[a:b]`; its result has the type of `x` (`resolve.rs`).
pub const SLICE: &str = "list->slice";

/// Rewrite every pipe in `program` into a call, and every `_` partial into
/// a lambda.
pub fn desugar(mut program: Program) -> Program {
    let mut d = Desugar {
        next_id: program.next_id,
        command: None,
        loops: Vec::new(),
    };
    for item in &mut program.items {
        d.item(item);
    }
    // Commands call the std module `proc` under a name no program can
    // write (S37): it needs no `import`, and a program's own `proc` stays.
    if let Some(span) = d.command {
        program.imports.push(Import {
            span,
            path: ImportPath {
                text: "proc".into(),
                span,
            },
            what: ImportWhat::Module {
                alias: Some((PROC.into(), span)),
            },
        });
    }
    program.next_id = d.next_id;
    program
}

/// The name under which a file with commands imports `proc` (S37).
pub const PROC: &str = "proc$";

/// Pass state: the next fresh `NodeId`, and where the first command is.
struct Desugar {
    next_id: u32,
    command: Option<Span>,
    /// Every `with` around, innermost last (S38).
    loops: Vec<LoopCtx>,
}

/// A `with` being desugared.
struct LoopCtx {
    /// The names of its states.
    names: Vec<(String, Span)>,
    /// Directly in its body: not in an `on` block or deferred work.
    in_body: bool,
}

/// Whether an argument is a lambda.
fn is_lambda(a: &Arg) -> bool {
    match a {
        Arg::Positional(x) | Arg::Keyword { value: x, .. } => {
            matches!(x.kind, ExprKind::Lambda(_))
        }
        _ => false,
    }
}

/// A placeholder for an expression that is moved out and put back.
fn hole(span: Span) -> Expr {
    Expr {
        id: NodeId(u32::MAX),
        span,
        kind: ExprKind::Unit,
    }
}

/// Whether a call's arguments contain a `_` placeholder.
fn has_placeholder(args: &[Arg]) -> bool {
    args.iter().any(|a| matches!(a, Arg::Placeholder(_)))
}

/// Put a piped value into the first `_`, or before all arguments; returns
/// where.
fn fill(args: &mut Vec<Arg>, value: Expr) -> usize {
    let slot = args.iter().position(|a| matches!(a, Arg::Placeholder(_)));
    match slot {
        Some(k) => {
            args[k] = Arg::Positional(value);
            k
        }
        None => {
            args.insert(0, Arg::Positional(value));
            0
        }
    }
}

impl Desugar {
    /// A fresh node with `span`.
    fn node(&mut self, span: Span, kind: ExprKind) -> Expr {
        Expr {
            id: self.id(),
            span,
            kind,
        }
    }

    fn id(&mut self) -> NodeId {
        self.next_id += 1;
        NodeId(self.next_id - 1)
    }

    fn item(&mut self, item: &mut Item) {
        match item {
            Item::Expr(e) => self.expr(e),
            Item::Let(b) => self.expr(&mut b.init),
            Item::Fn(d) => self.fn_def(d),
            Item::Def(d) => {
                if let DefBody::Record(fields) = &mut d.body {
                    for e in fields.iter_mut().filter_map(|p| p.default.as_mut()) {
                        self.expr(e);
                    }
                }
                for m in &mut d.methods {
                    self.fn_def(m);
                }
            }
        }
    }

    fn fn_def(&mut self, d: &mut FnDef) {
        // A fn written in a loop runs whenever it is called: it is not part
        // of the frame (E0907 for its `defer`).
        let loops = std::mem::take(&mut self.loops);
        for p in d.params.iter_mut().chain(&mut d.accs) {
            if let Some(e) = &mut p.default {
                self.expr(e);
            }
        }
        self.expr(&mut d.body);
        self.loops = loops;
    }

    /// Rewrite `e`: children first (so `a |> f |> g` works from the inside
    /// out), then `e` itself. A pipe handles its right side itself, because
    /// a `_` there is filled by the piped value, not turned into a lambda.
    fn expr(&mut self, e: &mut Expr) {
        match e.kind {
            ExprKind::Pipe { .. } => return self.pipe(e),
            ExprKind::With(_) => return self.with(e),
            ExprKind::Defer(_) => return self.defer(e),
            _ => {}
        }
        self.children(e);
        if let ExprKind::MethodCall {
            recv, name, args, ..
        } = &mut e.kind
        {
            if let ExprKind::Name(n) = &recv.kind {
                let open = self
                    .loops
                    .iter()
                    .flat_map(|l| &l.names)
                    .any(|(s, _)| s == n);
                if open && matches!(name.as_str(), "set" | "immediate_set") {
                    let n = n.clone();
                    self.change(&n, args);
                }
            }
        }
        match &e.kind {
            ExprKind::Call { args, .. } | ExprKind::MethodCall { args, .. }
                if has_placeholder(args) =>
            {
                self.partial(e)
            }
            ExprKind::In { .. } => self.membership(e),
            ExprKind::Text { .. } => self.text_op(e),
            ExprKind::Slice { .. } => self.slice(e),
            ExprKind::Format { .. } => self.format(e),
            ExprKind::Comprehension { .. } => self.comprehension(e),
            ExprKind::Command { .. } => self.command(e),
            _ => {}
        }
    }

    /// `$(a {x} | b {*ys})` → `proc$::pipe([['a', '{x}'], ['b'] + ys])`;
    /// `$&(…)` → `proc$::start_pipe(…)` (S37). Arguments with `{…}` are
    /// interpolated strings, so any value becomes its text.
    fn command(&mut self, e: &mut Expr) {
        let ExprKind::Command {
            background,
            commands,
        } = std::mem::replace(&mut e.kind, ExprKind::Unit)
        else {
            unreachable!("checked by the caller");
        };
        let span = e.span;
        self.command.get_or_insert(span);
        let cmds = commands.into_iter().map(|c| self.argv(c, span)).collect();
        let list = self.node(span, ExprKind::List(cmds));
        let name = if background { "start_pipe" } else { "pipe" };
        let callee = self.node(
            span,
            ExprKind::Path(Path {
                namespace: PROC.into(),
                namespace_span: span,
                name: name.into(),
                name_span: span,
            }),
        );
        e.kind = ExprKind::Call {
            callee: Box::new(callee),
            args: vec![Arg::Positional(list)],
            piped: None,
        };
    }

    /// The argument list of one command: a list literal, joined with `+` to
    /// the lists that `{*xs}` spread.
    fn argv(&mut self, args: Vec<CmdArg>, span: Span) -> Expr {
        let mut chunks = Vec::new();
        let mut words = Vec::new();
        for arg in args {
            match arg {
                CmdArg::Parts(parts) => {
                    let kind = match parts.as_slice() {
                        [StrPart::Text(t)] => ExprKind::Str(t.clone()),
                        _ => ExprKind::Interp(parts),
                    };
                    words.push(self.node(span, kind));
                }
                CmdArg::Spread(xs) => {
                    if !words.is_empty() {
                        let list = ExprKind::List(std::mem::take(&mut words));
                        chunks.push(self.node(span, list));
                    }
                    chunks.push(xs);
                }
            }
        }
        if !words.is_empty() || chunks.is_empty() {
            chunks.push(self.node(span, ExprKind::List(words)));
        }
        let mut chunks = chunks.into_iter();
        let first = chunks.next().expect("at least one chunk");
        chunks.fold(first, |lhs, rhs| {
            self.node(
                span,
                ExprKind::Binary {
                    op: BinOp::Add,
                    op_span: span,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
            )
        })
    }

    /// A call of the built-in `name` (by id, D14) with positional `args`.
    fn builtin_call(
        &mut self,
        span: Span,
        name: &str,
        args: Vec<Expr>,
        piped: Option<usize>,
    ) -> ExprKind {
        let id = native_id(name).unwrap_or_else(|| panic!("built-in `{name}` exists"));
        ExprKind::Call {
            callee: Box::new(self.node(span, ExprKind::Builtin(id.0))),
            args: args.into_iter().map(Arg::Positional).collect(),
            piped,
        }
    }

    /// `x in xs` → `xs->contains(x)`, with `x` evaluated first (Python
    /// order; the `piped` mechanism of Q17); `not in` → `not …`. The native of
    /// lists takes every collection.
    fn membership(&mut self, e: &mut Expr) {
        let ExprKind::In {
            item,
            coll,
            negated,
            ..
        } = std::mem::replace(&mut e.kind, ExprKind::Unit)
        else {
            unreachable!("checked by the caller");
        };
        let call = self.builtin_call(e.span, "list->contains", vec![*coll, *item], Some(1));
        e.kind = if negated {
            ExprKind::Not(Box::new(self.node(e.span, call)))
        } else {
            call
        };
    }

    /// `s \ p` → `str->split(s, p)`, … (S34). The native behind an operator
    /// takes every type and reports wrong ones with the operator.
    fn text_op(&mut self, e: &mut Expr) {
        let ExprKind::Text { op, lhs, rhs, .. } = std::mem::replace(&mut e.kind, ExprKind::Unit)
        else {
            unreachable!("checked by the caller");
        };
        let native = match op {
            TextOp::Split => "str->split",
            TextOp::Join => "list->join",
            TextOp::Found => "str->matches",
            TextOp::FindAll => "str->find_all",
            TextOp::Remove => "str->remove",
            TextOp::Replace => "str->rewrite",
        };
        e.kind = self.builtin_call(e.span, native, vec![*lhs, *rhs], None);
    }

    /// `x[a:b]` → `list->slice(x, a, b)`, with `none` for a bound that is left
    /// out (S34). The native takes strs too.
    fn slice(&mut self, e: &mut Expr) {
        let ExprKind::Slice { base, from, to } = std::mem::replace(&mut e.kind, ExprKind::Unit)
        else {
            unreachable!("checked by the caller");
        };
        let mut args = vec![*base];
        for bound in [from, to] {
            args.push(match bound {
                Some(b) => *b,
                None => self.node(e.span, ExprKind::None),
            });
        }
        e.kind = self.builtin_call(e.span, SLICE, args, None);
    }

    /// `x:spec` in an interpolation → `str::format(x, 'spec')` (S34).
    fn format(&mut self, e: &mut Expr) {
        let ExprKind::Format {
            value,
            spec,
            spec_span,
        } = std::mem::replace(&mut e.kind, ExprKind::Unit)
        else {
            unreachable!("checked by the caller");
        };
        let spec = self.node(spec_span, ExprKind::Str(spec));
        e.kind = self.builtin_call(e.span, "str::format", vec![*value, spec], None);
    }

    /// A comprehension (S15, D27), built from the innermost clause out:
    ///
    /// ```text
    /// [e for x in xs]                 →  map(xs, x => e)
    /// [e for x in xs if c]            →  map(filter(xs, x => c), x => e)
    /// [e for x in xs for y in ys]     →  flat_map(xs, x => map(ys, y => e))
    /// {k: v for x in xs}              →  dict(map(xs, x => (k, v)))
    /// ```
    ///
    /// Every loop variable is a lambda parameter (a fresh binding per
    /// element); the lambdas are named `<comprehension@l:c>`.
    fn comprehension(&mut self, e: &mut Expr) {
        let span = e.span;
        let ExprKind::Comprehension { key, elem, clauses } =
            std::mem::replace(&mut e.kind, ExprKind::Unit)
        else {
            unreachable!("checked by the caller");
        };
        // One group per `for`: (variable, its span, list, `if` conditions).
        let mut groups: Vec<(String, Span, Expr, Vec<Expr>)> = Vec::new();
        for c in clauses {
            match c {
                Clause::For {
                    var,
                    var_span,
                    iter,
                } => groups.push((var, var_span, iter, Vec::new())),
                Clause::If(cond) => match groups.last_mut() {
                    Some(g) => g.3.push(cond),
                    None => unreachable!("the parser starts with a `for` clause"),
                },
            }
        }
        let is_dict = key.is_some();
        let mut body = match key {
            Some(k) => {
                let at = k.span.to(elem.span);
                self.node(at, ExprKind::Tuple(vec![*k, *elem]))
            }
            None => *elem,
        };
        let last = groups.len().saturating_sub(1);
        for (i, (var, var_span, iter, conds)) in groups.into_iter().enumerate().rev() {
            let mut list = iter;
            for cond in conds {
                let pred = self.comp_lambda(span, &var, var_span, cond);
                let kind = self.builtin_call(span, "filter", vec![list, pred], None);
                list = self.node(span, kind);
            }
            let f = self.comp_lambda(span, &var, var_span, body);
            let name = if i == last { "map" } else { "flat_map" };
            let kind = self.builtin_call(span, name, vec![list, f], None);
            body = self.node(span, kind);
        }
        e.kind = if is_dict {
            self.builtin_call(span, "dict", vec![body], None)
        } else {
            body.kind
        };
    }

    /// `var => body`, a comprehension step.
    fn comp_lambda(&mut self, span: Span, var: &str, var_span: Span, body: Expr) -> Expr {
        let param = Param {
            id: self.id(),
            name: var.to_string(),
            span: var_span,
            ann: None,
            default: None,
        };
        self.node(
            span,
            ExprKind::Lambda(Box::new(Lambda {
                params: vec![param],
                body,
                origin: LambdaOrigin::Comprehension,
            })),
        )
    }

    /// `lhs |> rhs` → a call (D24).
    fn pipe(&mut self, e: &mut Expr) {
        // Move the pipe out of the tree, leaving a placeholder for a moment.
        let ExprKind::Pipe {
            op_span,
            mut lhs,
            rhs,
        } = std::mem::replace(&mut e.kind, ExprKind::Unit)
        else {
            unreachable!("checked by the caller");
        };
        // `x |> f(a)?` → `f(x, a)?`: the `?` applies to the whole stage
        // (S10, D26), so the pipe is rewritten inside it.
        if let ExprKind::Try(inner) = rhs.kind {
            let mut stage = Expr {
                id: self.id(),
                span: e.span,
                kind: ExprKind::Pipe {
                    op_span,
                    lhs,
                    rhs: inner,
                },
            };
            self.pipe(&mut stage);
            e.kind = ExprKind::Try(Box::new(stage));
            return;
        }
        self.expr(&mut lhs);
        let mut rhs = *rhs;
        match rhs.kind {
            // `x |> f(a)` → `f(x, a)`; `x |> f(a, _)` → `f(a, x)`.
            ExprKind::Call {
                mut callee,
                mut args,
                piped: None,
            } => {
                self.expr(&mut callee);
                for a in &mut args {
                    self.arg(a);
                }
                let piped = fill(&mut args, *lhs);
                e.kind = ExprKind::Call {
                    callee,
                    args,
                    piped: Some(piped),
                };
                // More `_` left (`x |> f(_, _)`): a partial with `x` fixed.
                if let ExprKind::Call { args, .. } = &e.kind {
                    if has_placeholder(args) {
                        self.partial(e);
                    }
                }
            }
            // `x |> d->get()` → `d->get(x)`.
            ExprKind::MethodCall {
                mut recv,
                name,
                name_span,
                mut args,
                piped: None,
            } => {
                self.expr(&mut recv);
                for a in &mut args {
                    self.arg(a);
                }
                let piped = fill(&mut args, *lhs);
                let more = has_placeholder(&args);
                e.kind = ExprKind::MethodCall {
                    recv,
                    name,
                    name_span,
                    args,
                    piped: Some(piped),
                };
                if more {
                    self.partial(e);
                }
            }
            // `x |> f` → `f(x)`. A computed function (`x |> (y |> f)`) is
            // rewritten first, then called with `x`.
            _ => {
                self.expr(&mut rhs);
                e.kind = ExprKind::Call {
                    callee: Box::new(rhs),
                    args: vec![Arg::Positional(*lhs)],
                    piped: Some(0),
                };
            }
        }
    }

    /// `f(a, _, k=b)` (children already rewritten) → a block that binds the
    /// fixed arguments to temporaries and ends with a lambda (D6).
    fn partial(&mut self, e: &mut Expr) {
        let span = e.span;
        // `method`: the method called on `callee`, the receiver.
        let (callee, method, args, piped) = match std::mem::replace(&mut e.kind, ExprKind::Unit) {
            ExprKind::Call {
                callee,
                args,
                piped,
            } => (callee, None, args, piped),
            ExprKind::MethodCall {
                recv,
                name,
                name_span,
                args,
                piped,
            } => (recv, Some((name, name_span)), args, piped),
            _ => unreachable!("checked by the caller"),
        };
        let mut lets: Vec<Item> = Vec::new();
        let mut params: Vec<Param> = Vec::new();
        let mut new_args: Vec<Arg> = Vec::with_capacity(args.len());
        // Fixed values in evaluation order (index into `new_args` for the
        // piped one, which goes first, Q17).
        let mut fixed: Vec<(usize, String, Expr)> = Vec::new();
        for (i, a) in args.into_iter().enumerate() {
            match a {
                Arg::Placeholder(p_span) => {
                    let name = format!("$p{}", params.len());
                    params.push(Param {
                        id: self.id(),
                        name: name.clone(),
                        span: p_span,
                        ann: None,
                        default: None,
                    });
                    new_args.push(Arg::Positional(self.node(span, ExprKind::Name(name))));
                }
                // Making a lambda has no effect, so it can stay where it is:
                // there it takes its types from the parameter (S32).
                a @ (Arg::Positional(_) | Arg::Keyword { .. }) if is_lambda(&a) => new_args.push(a),
                Arg::Positional(v) => {
                    let name = format!("$a{}", fixed.len());
                    fixed.push((i, name.clone(), v));
                    new_args.push(Arg::Positional(self.node(span, ExprKind::Name(name))));
                }
                Arg::Spread { span: at, value } => {
                    let name = format!("$a{}", fixed.len());
                    fixed.push((i, name.clone(), value));
                    new_args.push(Arg::Spread {
                        span: at,
                        value: self.node(span, ExprKind::Name(name)),
                    });
                }
                Arg::Keyword {
                    name: kw,
                    name_span,
                    value,
                } => {
                    let name = format!("$a{}", fixed.len());
                    fixed.push((i, name.clone(), value));
                    new_args.push(Arg::Keyword {
                        name: kw,
                        name_span,
                        value: self.node(span, ExprKind::Name(name)),
                    });
                }
            }
        }
        let bind = |d: &mut Desugar, name: String, init: Expr| {
            Item::Let(Binding {
                id: d.id(),
                name,
                name_span: span,
                ann: None,
                init,
                public: false,
            })
        };
        // The piped value is evaluated first (Q17).
        if let Some(k) = piped {
            if let Some(pos) = fixed.iter().position(|(i, ..)| *i == k) {
                let (_, name, v) = fixed.remove(pos);
                lets.push(bind(self, name, v));
            }
        }
        let (callee, mut partial_of) = match &callee.kind {
            ExprKind::Name(n) => {
                let n = n.clone();
                (*callee, n)
            }
            ExprKind::Path(p) => {
                let n = p.to_string();
                (*callee, n)
            }
            _ => {
                let c = self.node(span, ExprKind::Name("$c".into()));
                lets.push(bind(self, "$c".into(), *callee));
                (c, "<expr>".to_string())
            }
        };
        for (_, name, v) in fixed {
            lets.push(bind(self, name, v));
        }
        let call = match method {
            None => ExprKind::Call {
                callee: Box::new(callee),
                args: new_args,
                piped: None,
            },
            Some((name, name_span)) => {
                partial_of = format!("{partial_of}->{name}");
                ExprKind::MethodCall {
                    recv: Box::new(callee),
                    name,
                    name_span,
                    args: new_args,
                    piped: None,
                }
            }
        };
        let call = self.node(span, call);
        let lambda = ExprKind::Lambda(Box::new(Lambda {
            params,
            body: call,
            origin: LambdaOrigin::Partial(partial_of),
        }));
        if lets.is_empty() {
            e.kind = lambda;
        } else {
            lets.push(Item::Expr(self.node(span, lambda)));
            e.kind = ExprKind::Block(lets);
        }
    }

    fn arg(&mut self, a: &mut Arg) {
        match a {
            Arg::Positional(x) | Arg::Keyword { value: x, .. } | Arg::Spread { value: x, .. } => {
                self.expr(x);
            }
            Arg::Placeholder(_) => {}
        }
    }

    /// A lambda of the states `names` (S38): the body, `while` condition or
    /// deferred work of a loop.
    fn loop_lambda(&mut self, names: &[(String, Span)], body: Expr) -> Expr {
        let params = names
            .iter()
            .map(|(name, span)| Param {
                id: self.id(),
                name: name.clone(),
                span: *span,
                ann: None,
                default: None,
            })
            .collect();
        let span = body.span;
        self.node(
            span,
            ExprKind::Lambda(Box::new(Lambda {
                params,
                body,
                origin: LambdaOrigin::Loop,
            })),
        )
    }

    /// `with a as x while c: body` (S38): the condition and the body become
    /// lambdas of `x`, called by the loop every frame.
    ///
    /// ```text
    /// with a as x, b as y while c: body   →   with a as x, b as y
    ///                                             while (x, y) => c: (x, y) => body
    /// ```
    fn with(&mut self, e: &mut Expr) {
        let ExprKind::With(w) = &mut e.kind else {
            unreachable!("called for a with")
        };
        for h in &mut w.heads {
            self.expr(&mut h.value);
        }
        if let Some(k) = &mut w.key {
            self.expr(k);
        }
        let names: Vec<(String, Span)> = w
            .heads
            .iter()
            .map(|h| (h.name.clone(), h.name_span))
            .collect();
        self.loops.push(LoopCtx {
            names: names.clone(),
            in_body: true,
        });
        if let Some(c) = &mut w.cond {
            self.expr(c);
        }
        self.loop_body(&mut w.body);
        self.loops.pop();
        if let Some(c) = w.cond.take() {
            w.cond = Some(self.loop_lambda(&names, c));
        }
        let body = std::mem::replace(&mut w.body, hole(e.span));
        w.body = self.loop_lambda(&names, body);
    }

    /// `defer e` in a loop (S38): `e` becomes a lambda of the states of the
    /// innermost `with`, which see their values when it runs; the first state
    /// names the loop. Outside of a loop `state` stays `None` (E0907).
    fn defer(&mut self, e: &mut Expr) {
        let ExprKind::Defer(d) = &mut e.kind else {
            unreachable!("called for a defer")
        };
        for x in d.after.iter_mut().chain(&mut d.key).chain(&mut d.when) {
            self.expr(x);
        }
        d.in_body = self.loops.last().is_some_and(|l| l.in_body);
        self.outside_body(|me| me.expr(&mut d.body));
        let Some(names) = self.loops.last().map(|l| l.names.clone()) else {
            return;
        };
        let (first, span) = names[0].clone();
        d.state = Some(self.node(span, ExprKind::Name(first)));
        let body = std::mem::replace(&mut d.body, hole(e.span));
        d.body = self.loop_lambda(&names, body);
    }

    /// Run `f` with the innermost loop marked as not directly in its body
    /// (an `on` block, deferred work).
    fn outside_body(&mut self, f: impl FnOnce(&mut Self)) {
        let was = self
            .loops
            .last_mut()
            .map(|l| std::mem::replace(&mut l.in_body, false));
        f(self);
        if let (Some(l), Some(was)) = (self.loops.last_mut(), was) {
            l.in_body = was;
        }
    }

    /// The body of a `with`: an `on` standing directly in it becomes an `if`
    /// (`on`); any other `on` stays, for E0909.
    fn loop_body(&mut self, body: &mut Expr) {
        match &mut body.kind {
            ExprKind::On(_) => self.on(body),
            ExprKind::Block(items) => {
                for item in items.iter_mut() {
                    match item {
                        Item::Expr(e) if matches!(e.kind, ExprKind::On(_)) => self.on(e),
                        other => self.item(other),
                    }
                }
            }
            _ => self.expr(body),
        }
    }

    /// `on` in a loop body (S38 §3.6): the comma is `and`, stacked lines are
    /// `or`, the guard comes after the fields of its line.
    ///
    /// ```text
    /// on s.a, t.b if g:      →   if changed(s.a) and changed(t.b) and g
    /// on s.c:                       or changed(s.c):
    ///     body                      body
    ///                            else: ()
    /// ```
    fn on(&mut self, e: &mut Expr) {
        let ExprKind::On(o) = &mut e.kind else {
            unreachable!("called for an on")
        };
        let logic = |op, at: Span, lhs: Option<Expr>, rhs: Expr, me: &mut Self| match lhs {
            None => rhs,
            Some(lhs) => me.node(
                lhs.span.to(rhs.span),
                ExprKind::Logic {
                    op,
                    op_span: at,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
            ),
        };
        let mut cond = None;
        for l in std::mem::take(&mut o.lines) {
            let mut line = None;
            for p in l.paths {
                let test = self.changed(p);
                line = Some(logic(LogicOp::And, l.kw, line, test, self));
            }
            if let Some(mut g) = l.guard {
                self.expr(&mut g);
                line = Some(logic(LogicOp::And, l.kw, line, g, self));
            }
            if let Some(line) = line {
                cond = Some(logic(LogicOp::Or, l.kw, cond, line, self));
            }
        }
        self.outside_body(|me| me.expr(&mut o.body));
        let span = e.span;
        let body = std::mem::replace(&mut o.body, hole(span));
        let cond = cond.unwrap_or_else(|| self.node(span, ExprKind::Bool(false)));
        let unit = self.node(span, ExprKind::Unit);
        e.kind = ExprKind::If {
            cond: Box::new(cond),
            then_br: Box::new(body),
            else_br: Box::new(unit),
        };
    }

    /// `s.a.b` after `on`: whether that field of `s` changed.
    fn changed(&mut self, p: Expr) -> Expr {
        let span = p.span;
        let mut path = Vec::new();
        let mut root = p;
        while let ExprKind::Field {
            base,
            name,
            name_span,
        } = root.kind
        {
            path.push((name, name_span));
            root = *base;
        }
        path.reverse();
        self.expr(&mut root);
        self.node(
            span,
            ExprKind::Changed {
                state: Box::new(root),
                path,
            },
        )
    }

    /// `s->set(a = x)` on a state of a loop (S38): every value becomes a
    /// lambda of `s`, evaluated when the change is applied, with `s.current`
    /// the value built so far.
    ///
    /// ```text
    /// s->set(a = x, b = y)   →   s->set(a = (s) => x, b = (s) => y)
    /// s->set(**v)            →   s->set(**((s) => v))
    /// ```
    fn change(&mut self, state: &str, args: &mut [Arg]) {
        for a in args {
            if let Arg::Keyword { value, .. } | Arg::Spread { value, .. } = a {
                let span = value.span;
                let body = std::mem::replace(value, hole(span));
                let param = Param {
                    id: self.id(),
                    name: state.to_string(),
                    span,
                    ann: None,
                    default: None,
                };
                *value = self.node(
                    span,
                    ExprKind::Lambda(Box::new(Lambda {
                        params: vec![param],
                        body,
                        origin: LambdaOrigin::Change,
                    })),
                );
            }
        }
    }

    /// Recurse into the sub-expressions of `e`.
    /// EXTEND: every new `ExprKind` with children needs an arm.
    fn children(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Unit
            | ExprKind::Name(_)
            | ExprKind::Path(_) => {}
            ExprKind::Not(x) | ExprKind::Assert(x) | ExprKind::Unary { operand: x, .. } => {
                self.expr(x)
            }
            ExprKind::With(_) | ExprKind::Defer(_) => unreachable!("handled by `expr`"),
            // Not directly in a loop body (E0909): its fields stay as they are.
            ExprKind::On(o) => {
                for g in o.lines.iter_mut().filter_map(|l| l.guard.as_mut()) {
                    self.expr(g);
                }
                self.expr(&mut o.body);
            }
            ExprKind::Changed { state, .. } => self.expr(state),
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::Logic { lhs, rhs, .. }
            | ExprKind::Pipe { lhs, rhs, .. }
            | ExprKind::Text { lhs, rhs, .. } => {
                self.expr(lhs);
                self.expr(rhs);
            }
            ExprKind::Compare { first, rest } => {
                self.expr(first);
                for link in rest {
                    self.expr(&mut link.rhs);
                }
            }
            ExprKind::If {
                cond,
                then_br,
                else_br,
            } => {
                self.expr(cond);
                self.expr(then_br);
                self.expr(else_br);
            }
            ExprKind::Match(m) => {
                for s in &mut m.subjects {
                    self.expr(s);
                }
                for a in &mut m.arms {
                    if let Some(g) = &mut a.guard {
                        self.expr(g);
                    }
                    self.expr(&mut a.body);
                }
            }
            ExprKind::Block(items) => {
                for i in items {
                    self.item(i);
                }
            }
            ExprKind::Call { callee, args, .. } => {
                self.expr(callee);
                for a in args {
                    self.arg(a);
                }
            }
            ExprKind::MethodCall { recv, args, .. } => {
                self.expr(recv);
                for a in args {
                    self.arg(a);
                }
            }
            ExprKind::Lambda(l) => self.expr(&mut l.body),
            ExprKind::Str(_) | ExprKind::Regex(_) | ExprKind::None => {}
            ExprKind::Try(x) | ExprKind::Format { value: x, .. } => self.expr(x),
            ExprKind::List(items) | ExprKind::Tuple(items) => {
                for x in items {
                    self.expr(x);
                }
            }
            ExprKind::Dict(entries) => {
                for (k, v) in entries {
                    self.expr(k);
                    self.expr(v);
                }
            }
            ExprKind::Field { base, .. } => self.expr(base),
            ExprKind::Index { base, index } => {
                self.expr(base);
                self.expr(index);
            }
            ExprKind::Slice { base, from, to } => {
                self.expr(base);
                for bound in from.iter_mut().chain(to) {
                    self.expr(bound);
                }
            }
            ExprKind::In { item, coll, .. } => {
                self.expr(item);
                self.expr(coll);
            }
            ExprKind::Comprehension { key, elem, clauses } => {
                if let Some(k) = key {
                    self.expr(k);
                }
                self.expr(elem);
                for c in clauses {
                    match c {
                        Clause::For { iter, .. } => self.expr(iter),
                        Clause::If(cond) => self.expr(cond),
                    }
                }
            }
            ExprKind::Builtin(_) => {}
            ExprKind::Interp(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        self.expr(x);
                    }
                }
            }
            ExprKind::Command { commands, .. } => {
                for arg in commands.iter_mut().flatten() {
                    match arg {
                        CmdArg::Spread(x) => self.expr(x),
                        CmdArg::Parts(parts) => {
                            for p in parts {
                                if let StrPart::Expr(x) = p {
                                    self.expr(x);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::span::SourceMap;
    use crate::{ast, parse_source};

    fn desugared(src: &str) -> String {
        let sm = SourceMap::new("t.vl", src);
        ast::dump(&super::desugar(parse_source(&sm).expect("parses")))
    }

    #[test]
    fn pipes_become_calls() {
        assert_eq!(desugared("x |> f"), "(expr (pcall f x))\n");
        assert_eq!(desugared("x |> f(a)"), "(expr (pcall f x a))\n");
        assert_eq!(
            desugared("x |> f(a)\n  |> g\n  |> h(1, 2)"),
            "(expr (pcall h (pcall g (pcall f x a)) 1 2))\n"
        );
        assert_eq!(desugared("x |> (y |> f)"), "(expr (pcall (pcall f y) x))\n");
        assert_eq!(desugared("a + 1 |> f"), "(expr (pcall f (+ a 1)))\n");
        assert_eq!(desugared("x |> f(k=1)"), "(expr (pcall f x k=1))\n");
    }

    #[test]
    fn partials_become_lambdas() {
        assert_eq!(
            desugared("f(_, 2)"),
            "(expr (block (let $a0 2) (expr (lambda partial:f (($p0)) (call f $p0 $a0)))))\n"
        );
        assert_eq!(
            desugared("f(_, _)"),
            "(expr (lambda partial:f (($p0) ($p1)) (call f $p0 $p1)))\n"
        );
        assert_eq!(
            desugared("g(1)(_, k=2)"),
            "(expr (block (let $c (call g 1)) (let $a0 2) \
             (expr (lambda partial:<expr> (($p0)) (call $c $p0 k=$a0)))))\n"
        );
        // A partial inside an argument is rewritten first.
        assert_eq!(
            desugared("h(f(_, 1))"),
            "(expr (call h (block (let $a0 1) (expr (lambda partial:f (($p0)) (call f $p0 $a0))))))\n"
        );
    }

    #[test]
    fn membership_and_comprehensions() {
        // `x` is evaluated first (the piped slot), as in Python.
        assert_eq!(
            desugared("x in xs"),
            "(expr (pcall (builtin list->contains) xs x))\n"
        );
        assert_eq!(
            desugared("x not in xs"),
            "(expr (not (pcall (builtin list->contains) xs x)))\n"
        );
        assert_eq!(
            desugared("[x * 2 for x in xs if x > 0]"),
            "(expr (call (builtin map) (call (builtin filter) xs (lambda comp ((x)) (> x 0))) \
             (lambda comp ((x)) (* x 2))))\n"
        );
        assert_eq!(
            desugared("[x + y for x in a for y in b if y != x]"),
            "(expr (call (builtin flat_map) a (lambda comp ((x)) (call (builtin map) \
             (call (builtin filter) b (lambda comp ((y)) (!= y x))) (lambda comp ((y)) (+ x y))))))\n"
        );
        assert_eq!(
            desugared("{x: y for x in a for y in b}"),
            "(expr (call (builtin dict) (call (builtin flat_map) a (lambda comp ((x)) \
             (call (builtin map) b (lambda comp ((y)) (tuple x y)))))))\n"
        );
        // Pipes inside are rewritten too.
        assert_eq!(
            desugared("[x |> f for x in xs |> g]"),
            "(expr (call (builtin map) (pcall g xs) (lambda comp ((x)) (pcall f x))))\n"
        );
    }

    #[test]
    fn pipes_fill_placeholders() {
        assert_eq!(desugared("x |> f(1, _)"), "(expr (pcall f 1 x))\n");
        // `?` ends the stage: it applies to the rewritten call.
        assert_eq!(desugared("x |> f(a)?"), "(expr (? (pcall f x a)))\n");
        assert_eq!(
            desugared("x |> f? |> g(1)??"),
            "(expr (? (? (pcall g (? (pcall f x)) 1))))\n"
        );
        // Methods: the receiver is no argument, and is evaluated once.
        assert_eq!(desugared("x |> d->get(1)"), "(expr (p-> d get x 1))\n");
        assert_eq!(
            desugared("x |> d->get(1, _)?"),
            "(expr (? (p-> d get 1 x)))\n"
        );
        assert_eq!(
            desugared("d->get(_)"),
            "(expr (lambda partial:d->get (($p0)) (-> d get $p0)))\n"
        );
        assert_eq!(
            desugared("f()->get(_, k=2)"),
            "(expr (block (let $c (call f)) (let $a0 2) \
             (expr (lambda partial:<expr>->get (($p0)) (-> $c get $p0 k=$a0)))))\n"
        );
        // A second `_`: a partial with the piped value fixed, evaluated first.
        assert_eq!(
            desugared("x |> f(a, _, _)"),
            "(expr (block (let $a1 x) (let $a0 a) \
             (expr (lambda partial:f (($p0)) (call f $a0 $a1 $p0)))))\n"
        );
    }
}
