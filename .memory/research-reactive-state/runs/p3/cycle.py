"""Simulation of the recommended cycle (P3). One thread, immutable states, runs are transactions."""
from collections import deque
import types
DEPTH, RUNS = 100, 100_000

class Fault(Exception): pass
class Unsettled(Exception): pass
class DrawSend(Fault): pass
class Wait:                       # yielded by an arm: wait for this block here
    def __init__(s, block): s.block = block

class Obj:
    def __init__(s, name, val, on, undo=True):
        s.name, s.val, s.on, s.versions, s.depth = name, dict(val), on, [dict(val)], 0
    def __getattr__(s, f):
        try: return s.__dict__['val'][f]
        except KeyError: raise Fault(f'no field {f}')

class Arm:
    def __init__(s, kind, fn, obj=None, ev=None, paths=None, frm=False, guard=None, line='?'):
        s.kind, s.fn, s.obj, s.ev, s.paths, s.frm, s.guard, s.line = kind, fn, obj, ev, paths, frm, guard, line
        s.last = None; s.shown = None; s.child = None
    def now(s): return tuple(p() for p in s.paths)

class Block:
    def __init__(s, name, arms=(), objs=()):
        s.name, s.arms, s.objs = name, list(arms), list(objs)
        s.kids, s.parent, s.alive, s.waitfor, s.inbox, s.result = [], None, False, None, deque(), None
    def tree(s):
        if not s.alive: return
        yield s
        for k in list(s.kids): yield from k.tree()

class VM:
    def __init__(s, trace=True):
        s.log, s.trace, s.q, s.drawing, s.run_id = [], trace, deque(), False, 0
        s.objs, s.root, s.frames, s.screen, s.ext = [], None, 0, [], deque()
        s.cur = None; s.depth = 0; s.chain = []; s.runs = 0; s.passes = 0; s.mid = None; s.opened = False
    def say(s, t):
        s.log.append(t)
        if s.trace: print('   ', t)
    # ---- what programs call
    def send(s, o, ev, *a):
        if s.drawing: raise DrawSend(f'draw arm sends {o.name}->{ev} now; write `later`')
        new = s.trans(o, ev, a); s.q.append(('react', o, ev, a, s.depth + 1, s.run_id, s.chain)); return new
    def later(s, o, ev, *a): s.q.append(('event', o, ev, a, s.depth + 1, s.run_id, s.chain))
    def put(s, t):
        if not s.drawing: raise Fault('drawing outside a draw arm')
        s.buf.append(t)
    def trans(s, o, ev, a):
        new = o.on[ev](dict(o.val), *a)
        if new != o.val: o.val = new; o.depth = s.depth
        return types.SimpleNamespace(**new)
    def open(s, b, parent=None):
        b.alive, b.parent = True, parent
        if parent: parent.kids.append(b)
        else: s.root = b
        for a in b.arms:
            if a.kind == 'state' and a.frm: a.last = a.now()
        s.opened = True; return b
    def close(s, b, result=None):
        for k in list(b.kids): s.close(k)
        b.alive, b.result = False, result; s.opened = True
        if b.parent and b in b.parent.kids: b.parent.kids.remove(b)
        s.say(f'close {b.name}')
    # ---- runs
    def run(s, b, arm, args, depth, chain, gen=None, trig=None):
        """one run (or the part of one between two waits) = one transaction"""
        s.runs += 1
        chain = chain + [arm.line]
        save = [(o, dict(o.val), o.depth) for o in s.objs]; s.run_id += 1; me = s.run_id
        old = (s.depth, s.chain); s.depth, s.chain = depth, chain
        before = trig if trig is not None else (arm.now() if arm.paths else None)
        try:
            if depth > DEPTH or s.runs > RUNS:
                raise Unsettled(' -> '.join(chain[-4:]))
            if gen is None:
                r = arm.fn(*args)
                gen = r if isinstance(r, types.GeneratorType) else None
            if gen is not None:
                try:
                    w = next(gen)
                    b.waitfor = (w.block, arm, gen, before, depth); s.open(w.block, b)
                    s.say(f'{b.name}: {arm.line} waits for {w.block.name}')
                    return True
                except StopIteration: pass
            if arm.paths: arm.last = before
            return True
        except Fault as e:
            for o, v, d in save: o.val, o.depth = v, d
            s.q = deque(x for x in s.q if x[5] != me)
            if arm.paths: arm.seen = before
            s.say(f'FAILED {arm.line}: {e}')
            s.depth, s.chain = old
            s.error(b, e, depth, chain, arm); return False
        finally: s.depth, s.chain = old
    def error(s, b, e, depth, chain, arm):
        if arm.kind == 'error': b = b.parent
        while b:
            for a in b.arms:
                if a.kind == 'error':
                    return s.run(b, a, (e,), min(depth, 50), [])
            b = b.parent
        raise SystemExit(f'unhandled: {e}')
    # ---- delivery
    def captured(s, b, o):
        """b waits for an inner block that listens to o"""
        return b.waitfor and any(a.kind == 'event' and a.obj is o for t in b.waitfor[0].tree() for a in t.arms)
    def deliver(s, o, ev, a, depth, chain):
        for b in [b for b in s.root.tree()]:                         # listeners fixed before the first arm runs
            if not b.alive: continue
            if b.waitfor:
                if not s.captured(b, o) and any(x.kind == 'event' and x.obj is o and x.ev == ev for x in b.arms): b.inbox.append((o, ev, a))
                continue
            s.dispatch(b, o, ev, a, depth, chain)
    def dispatch(s, b, o, ev, a, depth, chain):
        for x in b.arms:
            if x.kind == 'event' and x.obj is o and x.ev == ev and (not x.guard or x.guard(*a)):
                s.run(b, x, a, depth, chain); return
    # ---- settle: events before states, outer before inner, top before bottom
    def step(s):
        if s.q:
            kind, o, ev, a, depth, _, chain = s.q.popleft()
            s.depth = depth; s.chain = chain
            if kind == 'event':
                if depth > DEPTH: raise Unsettled(f'later {o.name}->{ev}')
                s.trans(o, ev, a)
            s.deliver(o, ev, a, depth, chain); s.depth = 0; s.chain = []; return True
        for b in list(s.root.tree()):
            if b.waitfor:
                w, arm, gen, before, d = b.waitfor
                if not w.alive: b.waitfor = None; s.say(f'{b.name}: {arm.line} goes on'); s.run(b, arm, (), 0, [], gen, before); return True
                continue
            if b.inbox: s.dispatch(b, *b.inbox.popleft(), 0, []); return True
        for b in list(s.root.tree()):
            if b.waitfor: continue
            for x in b.arms:
                if x.kind != 'state': continue
                n = x.now()
                if n == x.last or n == getattr(x, 'seen', None): continue
                x.seen = None
                d = max([o.depth for o in s.objs if o.depth] or [0]) + 1
                if x.child and x.child.alive: s.close(x.child)
                s.run(b, x, (x.last,) if x.frm else (), d, [f'(depth {d-1})'] if d > 5 else [], trig=n); return True
        return False
    def settle(s):
        while s.step(): pass
    def arms(s): return [x for b in s.root.tree() for x in b.arms]
    def cycle(s, o=None, ev=None, *a):
        s.runs = 0; s.passes = 0
        start = {id(x): dict(x.val) for x in s.objs}
        for x in s.objs: x.depth = 0
        if o:
            s.say(f'event {o.name}->{ev}{a}'); s.trans(o, ev, a)
        base = [(x, dict(x.val)) for x in s.objs]; lasts = [(x, x.last) for x in s.arms()]
        try:
            if o: s.deliver(o, ev, a, 0, [])
            drawn = s.passes_(start, False)
        except Unsettled as e:                        # back to just after the event's own transition
            s.drawing = False; s.q.clear()
            for x, v in base: x.val = v
            for x, l in lasts: x.last = l
            for x in s.arms():
                if x.paths: x.seen = x.now()
            s.depth = 0; s.chain = []
            s.say(f'FAILED cycle does not settle: {e}; back to the state after the event')
            s.error(s.root, e, 0, [], Arm('event', None)); s.opened = True
            drawn = s.passes_({i: None for i in start}, True)
        for x in s.objs:
            if x.val != x.versions[-1]: x.versions.append(dict(x.val))
        if drawn:
            s.frames += 1; s.screen = s.buf; s.say(f'frame {s.frames} (pass {s.passes}): {s.screen}')
            for x in s.arms():
                if x.kind == 'draw': x.shown = {o.name: dict(o.val) for o in s.objs}
    def passes_(s, prev, last):
        drawn, reported = False, set()
        while True:
            s.settle()
            if not (s.opened or any(x.val != prev[id(x)] for x in s.objs)): return drawn
            s.opened = False; prev = {id(x): dict(x.val) for x in s.objs}; s.passes += 1; drawn = True
            if s.passes > DEPTH and not last: raise Unsettled('every frame causes the next: ' + ', '.join(f'{o.name}->{ev}' for _, o, ev, *_ in s.lastq))
            s.buf = []; s.drawing = True; errs = []
            for b in list(s.root.tree()):             # waiting blocks draw too
                for x in b.arms:
                    if x.kind != 'draw': continue
                    keep, n = list(s.buf), len(s.q)
                    try: x.fn()
                    except Fault as e:                # all or nothing, reported once per cycle
                        s.buf = keep
                        while len(s.q) > n: s.q.pop()
                        if x not in reported: reported.add(x); errs.append((b, e, x))
            s.drawing = False; s.lastq = list(s.q)
            if last: s.q.clear()
            for b, e, x in errs: s.say(f'FAILED draw {x.line}: {e}'); s.error(b, e, 0, [], x)
            if not s.q and not errs: return drawn
