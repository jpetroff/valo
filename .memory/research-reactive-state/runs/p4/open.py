"""Cycle 0: header, opening, first lines, entry arms, baseline of `from` arms, version 0, first frame, waiting events."""
class Err(Exception): pass
class Cell:
    def __init__(s, n, v): s.n, s.v, s.opening, s.versions = n, v, v, []
def run(title, items, first, entry, frm, events=(), baseline='entry', draw=None, v0='cycle'):
    log, opened, ok = [], [], False
    print(f'-- {title}')
    env = {}
    try:
        for name, mk, can in items:
            v = mk(env); log.append(f'eval {name}')
            if not can: raise Err(f'open {name}')
            env[name] = Cell(name, v); opened.append(name); log.append(f'open {name}={v}')
        last = {k: f[0](env) for k, f in frm.items()}                    # 'open'
        first(env, log)
        if baseline == 'lines': last = {k: f[0](env) for k, f in frm.items()}
        for nm, a in entry: log.append(f'entry arm {nm}'); a(env, log)
        if baseline == 'entry': last = {k: f[0](env) for k, f in frm.items()}
        def settle():
            for k, (path, arm) in frm.items():
                now = path(env)
                if now != last[k]: log.append(f'`from` arm {k}: {last[k]} -> {now}'); last[k] = now; arm(env, log)
        settle(); ok = True
        def end(cycle):
            for c in env.values():
                if not c.versions or c.versions[-1] != c.v: c.versions.append(c.v)
            log.append(f'cycle {cycle} frame ' + ' '.join(f'{c.n}={c.v}' for c in env.values()))
        end(0)
        for i, (nm, f) in enumerate(events, 1): log.append(f'event {nm}'); f(env); settle(); end(i)
    except Err as e: log.append(f'err {e}')
    for n in reversed(opened): log.append(f'close {n}')
    for l in log: print('   ', l)
    if ok: print('    versions', {c.n: c.versions for c in env.values()})
nop = lambda e, l: None
W = [('out', lambda e: 'h(p)', True), ('state', lambda e: f"board({e['out'].v})", True)]
run('header uses earlier item', W, nop, [], {})
run('second item fails', [W[0], ('screen', lambda e: 0, False)], nop, [], {})
def load(e, l): e['doc'].v = 'TEXT'
saves = {'save': (lambda e: e['doc'].v, lambda e, l: l.append('   SAVE ' + e['doc'].v))}
key = [('key', lambda e: setattr(e['doc'], 'v', e['doc'].v + '!'))]
D = [('doc', lambda e: '', True)]
for b in ('open', 'lines', 'entry'):
    run(f'load in entry arm, autosave `from` arm, baseline={b}', D, nop, [('on file', load)], saves, key, baseline=b)
run('load in header', [('doc', lambda e: 'TEXT', True)], nop, [], saves, key)
run('load in first lines', D, load, [], saves, key)
run('async load as later event', D, nop, [], saves, [('response', lambda e: load(e, 0))] + key)
