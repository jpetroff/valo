from cycle import *
def upd(**k): return lambda self, *a: {**self, **{f: (v(self, *a) if callable(v) else v) for f, v in k.items()}}
def board(**kw):
    return Obj('state', {'a': 0, 'b': 0, 'port': 9000, 'n': 0, 'status': '', **kw}, {
        'set_a': upd(a=lambda s, v: v), 'set_b': upd(b=lambda s, v: v), 'use_port': upd(port=lambda s, p: p),
        'inc': upd(n=lambda s: s['n'] + 1), 'say': upd(status=lambda s, t: t)})
def key_obj(): return Obj('screen', {'typed': 0}, {'key': lambda s, k: s, 'draw': lambda s: s})
def title(t): print(f'\n=== {t}')

title('1  user example: header, body (changes a), footer (changes b), shows a and b')
def policies():
    # plain models of A and B for comparison: frame = list of (reader, value seen)
    def parts(st, send):
        yield f"head a={st['a']} b={st['b']}"
        if st['a'] == 0: send('a', 1)
        yield f"body a={st['a']} b={st['b']}"
        if st['b'] == 0: send('b', 1)
        yield f"foot a={st['a']} b={st['b']}"
    class Abandon(Exception): pass
    for name in 'AB':
        st, runs, loops = {'a': 0, 'b': 0}, [], 0
        dirty = True
        while dirty and loops < 10:
            dirty, out, loops = False, [], loops + 1
            def send(f, v):
                global _d
                st[f] = v
                if name == 'A': raise Abandon
                changed.append(f)
            changed = []
            try:
                for p in parts(st, send): out.append(p)
                dirty = bool(changed)
            except Abandon: dirty = True; out.append('...abandoned')
            runs.append(out)
        print('  ', name, f'{loops} runs'); [print('      ', r) for r in runs]
policies()
def example(how):
    vm = VM(); st, sc = board(), key_obj(); vm.objs = [st, sc]
    act = vm.later if how == 'later' else vm.send
    def app():
        vm.put(f'head a={st.a} b={st.b}')
        if st.a == 0: act(st, 'set_a', 1)
        vm.put(f'body a={st.a} b={st.b}')
        if st.b == 0: act(st, 'set_b', 1)
        vm.put(f'foot a={st.a} b={st.b}')
    vm.open(Block('app', [Arm('draw', app, line='on screen->draw()'), Arm('error', lambda e: vm.send(st, 'say', 'err'), line='on ! e')]))
    vm.cycle(); return vm
print('   C/D+later'); vm = example('later'); print('    versions of state:', len(vm.objs[0].versions))
print('   D, `->` in a draw arm'); example('send')

title('2a feedback loop: on state.n: state->inc()')
vm = VM(); st = board(); vm.objs = [st]
vm.open(Block('app', [Arm('state', lambda: vm.send(st, 'inc'), paths=[lambda: st.n], line='on state.n (line 7)'),
    Arm('draw', lambda: vm.put(f'n={st.n} {st.status}'), line='draw'), Arm('error', lambda e: vm.send(st, 'say', 'loop'), line='on ! e')]))
vm.cycle(); print('    runs:', vm.runs)
title('2b correction: on state.port from old: if port > 65535: state->use_port(old)   (settles)')
vm = VM(); st = board(); vm.objs = [st]
def fix(old):
    vm.say(f'arm: old={old} now={st.port}')
    if st.port > 65535: vm.send(st, 'use_port', old[0])
vm.open(Block('app', [Arm('state', fix, paths=[lambda: st.port], frm=True, line='on state.port from old')])); vm.cycle(); vm.cycle(st, 'use_port', 70000)
print('    versions:', [v['port'] for v in st.versions], '(equal value = no version)')
title('2c draw loop: every frame does `later state->inc()`')
vm = VM(False); st = board(); vm.objs = [st]
def d(): vm.put(f'n={st.n}'); vm.later(st, 'inc')
vm.open(Block('app', [Arm('draw', d, line='draw'), Arm('error', lambda e: vm.send(st, 'say', 'loop'), line='on ! e')])); vm.cycle(); print('   ', vm.log[-2:], 'versions', len(st.versions))
title('2d 500 sends in one arm with an arm per event: no false alarm')
vm = VM(False); st = board(); vm.objs = [st]; seen = []
vm.open(Block('app', [Arm('event', lambda p: [vm.send(st, 'inc') for _ in range(500)], st, 'use_port'), Arm('event', lambda: seen.append(st.n), st, 'inc')]))
vm.cycle(); vm.cycle(st, 'use_port', 1); print('    n =', st.n, 'event arm ran', len(seen), 'times, first saw n =', seen[0], '; versions', len(st.versions))

title('3  two objects, one arm: others see both or none')
vm = VM(); x = Obj('from', {'v': 100}, {'take': upd(v=lambda s, n: s['v'] - n)}); y = Obj('to', {'v': 0}, {'add': upd(v=lambda s, n: s['v'] + n)}); sc = key_obj(); vm.objs = [x, y, sc]
def move(k):
    vm.send(x, 'take', 30); vm.say(f'inside the arm: from={x.v} to={y.v}')
    if k == 'bad': raise Fault('assert failed')
    vm.send(y, 'add', 30)
vm.open(Block('app', [Arm('event', move, sc, 'key', line='on screen->key(k)'), Arm('state', lambda o: vm.say(f'other arm sees from={x.v} to={y.v}'), paths=[lambda: x.v, lambda: y.v], frm=True, line='on from.v, to.v'),
    Arm('error', lambda e: vm.say(f'error arm: from={x.v} to={y.v}'), line='on ! e')]))
vm.cycle(); vm.cycle(sc, 'key', 'ok'); vm.cycle(sc, 'key', 'bad')

title('4  external event during a frame')
vm = VM(); st, f = board(), Obj('file', {'size': 10}, {'change': upd(size=lambda s, n: n)}); vm.objs = [st, f]; arrive = [True]
def app():
    vm.put(f'head {f.size}')
    if arrive.pop() if arrive else False: vm.ext.append((f, 'change', 99)); vm.say('-- Host: file changed (while drawing) -> queued')
    vm.put(f'foot {f.size}')
vm.open(Block('app', [Arm('draw', app, line='draw')])); vm.cycle()
while vm.ext: o, ev, *a = vm.ext.popleft(); vm.cycle(o, ev, *a)

title('5  failing arms: event arm keeps the event, loses its own sends; draw arm all or nothing; change arm covers the gap')
vm = VM(); st, sc = board(), key_obj(); vm.objs = [st, sc]
def ev(p): vm.send(st, 'inc'); raise Fault('disk full')
def foot():
    vm.put('foot begins')
    if st.port == 2: raise Fault('R0301 in foot')
    vm.put('foot ends')
first = [1]
def chg(old):
    if st.port == 1 and first: first.pop(); raise Fault('peer busy')
    vm.say(f'change arm handles {old[0]} -> {st.port}')
vm.open(Block('app', [Arm('event', ev, st, 'use_port', line='on state->use_port(p)'), Arm('state', chg, paths=[lambda: st.port], frm=True, line='on state.port from old'),
    Arm('draw', lambda: vm.put(f'head port={st.port} n={st.n} {st.status}'), line='head'), Arm('draw', foot, line='foot'), Arm('error', lambda e: vm.send(st, 'say', str(e)), line='on ! e')]))
vm.cycle(); vm.cycle(st, 'use_port', 1); vm.cycle(st, 'use_port', 2)

title('6  own writes, fold, by value against live, reaction after the run')
vm = VM(); st, sc = board(), key_obj(); vm.objs = [st, sc]
def h(k):
    s = types.SimpleNamespace(**st.val)
    r1 = vm.send(st, 'inc'); r2 = vm.send(st, 'inc')
    vm.say(f'copy n={s.n}, first result n={r1.n}, second result n={r2.n}, state.n={st.n}')
    vm.later(st, 'inc'); vm.say(f'after later: state.n={st.n}')
vm.open(Block('app', [Arm('event', h, sc, 'key', line='key'), Arm('event', lambda: vm.say(f'on state->inc(): n={st.n}'), st, 'inc', line='inc')])); vm.cycle(); vm.cycle(sc, 'key', 'x')

title('7  an arm waits for a dialog: data goes on, dialog has the keyboard, state behind is drawn')
vm = VM(); st, sc = board(), key_obj(); f = Obj('file', {'size': 1}, {'change': upd(size=lambda s, n: n)}); vm.objs = [st, sc, f]
def ask():
    snap = f.size; vm.send(st, 'say', 'asking')
    dlg = Block('dialog', [Arm('event', lambda k: vm.close(dlg, k) if k in 'yn' else vm.say(f'dialog got {k}'), sc, 'key', line='dialog key'), Arm('draw', lambda: vm.put('[sure? y/n]'), line='dialog draw')])
    yield Wait(dlg)
    vm.say(f'copy from before the wait {snap}, now {f.size}, status {st.status!r}')
    raise Fault('second half fails')
vm.open(Block('app', [Arm('event', lambda k: ask() if k == 'q' else vm.say(f'app got {k}'), sc, 'key', line='app key'), Arm('event', lambda n: vm.say(f'app: file change {n}, handled late'), f, 'change', line='file change'),
    Arm('draw', lambda: vm.put(f'app size={f.size} {st.status}'), line='app draw'), Arm('error', lambda e: vm.say(f'on ! e: {e}; status still {st.status!r}'), line='on ! e')]))
vm.cycle(); vm.cycle(sc, 'key', 'q'); vm.cycle(f, 'change', 2); vm.cycle(sc, 'key', 'x'); vm.cycle(sc, 'key', 'y'); vm.cycle(sc, 'key', 'z')

title('8  marks in a draw arm: relative to the last frame that was shown, not to the last pass')
for rule in ('last pass', 'last shown'):
    vm = VM(False); st = board(); vm.objs = [st]; mem = {}; arm = None
    def app():
        base = mem.get('pass') if rule == 'last pass' else (arm.shown or {}).get('state')
        mark = '***' if base is None or base['port'] != st.port else ''
        mem['pass'] = dict(st.val); vm.put(f'{mark}port {st.port}{mark} a={st.a}')
        if st.a != st.port: vm.later(st, 'set_a', st.port)
    arm = Arm('draw', app, line='draw'); vm.open(Block('app', [arm])); vm.cycle(); vm.cycle(st, 'use_port', 80)
    print('   ', rule, '->', vm.screen, f'({vm.passes} passes)')

title('9  a state that listens by itself: class on self.file->change is part of the event')
vm = VM(); s = Obj('sync', {'file': 1, 'seen': 0}, {'file_change': lambda v, n: {**v, 'file': n, 'seen': v['seen'] + 1}}); vm.objs = [s]
once = [1]
def app():
    vm.put(f'head seen={s.seen}')
    if once: once.pop(); vm.ext.append((s, 'file_change', 7)); vm.say('-- Host: change for sync.file arrives while app() runs')
    vm.put(f'foot seen={s.seen} file={s.file}')
vm.open(Block('app', [Arm('state', lambda o: vm.say(f'arm: seen {o[0]} -> {s.seen}'), paths=[lambda: s.seen], frm=True, line='on sync.seen from old'), Arm('draw', app, line='draw')]))
vm.cycle()
while vm.ext: o, e, *a = vm.ext.popleft(); vm.cycle(o, e, *a)

title('10 child opened by an arm does not get the event that opened it; broadcast to siblings; children close first')
vm = VM(); st, sc = board(), key_obj(); vm.objs = [st, sc]; cnt = [0]
def connect(k):
    cnt[0] += 1; n = cnt[0]
    vm.open(Block(f'conn{n}', [Arm('event', lambda t: vm.say(f'conn{n} sends {t}'), st, 'say', line='say'), Arm('event', lambda k: vm.say(f'conn{n} got key {k}'), sc, 'key', line='k')]), vm.root)
vm.open(Block('srv', [Arm('event', connect, sc, 'key', line='connect')])); vm.cycle(); vm.cycle(sc, 'key', 'c'); vm.cycle(sc, 'key', 'c'); vm.cycle(st, 'say', 'hi')
