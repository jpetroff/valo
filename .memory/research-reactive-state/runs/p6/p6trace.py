"""P6: final program (i) on top of P3's cycle. DUE='success' is P3's text, 'attempt' the correction. Input: inner block first, taken."""
import sys; sys.path.insert(0, '../p3')
from cycle import *
DUE = 'attempt'
class V(VM):
    def deliver(s, o, ev, a, depth, chain):
        if ev != 'key': return super().deliver(o, ev, a, depth, chain)
        for b in reversed(list(s.root.tree())):              # input: innermost and newest first, first match takes it
            for x in b.arms:
                if x.kind == 'event' and x.obj is o and x.ev == ev and (not x.guard or x.guard(*a)):
                    s.run(b, x, a, depth, chain); return
    def trans(s, o, ev, a):
        if ev == 'undo':
            if len(o.versions) > 1: o.versions.pop(); o.val = dict(o.versions[-1]); o.depth = s.depth
            return None
        r = o.on[ev](dict(o.val), *a)
        if isinstance(r, str): raise Fault(r)                # err returned, `?` in the arm
        if r != o.val: o.val = r; o.depth = s.depth
    def step(s):
        if DUE == 'success': return super().step()
        if s.q or any(b.waitfor or b.inbox for b in s.root.tree()):
            keep = [x for b in s.root.tree() for x in b.arms]; return super().step()
        for b in list(s.root.tree()):
            for x in b.arms:
                if x.kind != 'state': continue
                n = x.now(); tried = getattr(x, 'tried', x.last)
                if n == tried and x.last is not None or getattr(x, 'tried', None) == n: continue
                x.tried = n
                if x.child and x.child.alive: s.close(x.child)
                s.run(b, x, (x.last,) if x.frm else (), 1, [], trig=n); return True
        return False
def up(**k): return lambda s, *a: {**s, **{f: (v(s, *a) if callable(v) else v) for f, v in k.items()}}
def program(trace=True):
    vm = V(trace); disk = ['one\n', 'two\n']; net = {'busy': {9001}, 'open': set()}; calls = {'wrap': 0}
    conf = Obj('conf', {'port': 9000}, {'use_port': lambda s, p: {**s, 'port': p} if 0 < p < 65536 else 'port must be 1..65535'})
    state = Obj('state', {'lines': tuple(disk), 'status': ''}, {'load': up(lines=lambda s, t: t), 'say': up(status=lambda s, t: t)})
    clip = Obj('clip', {'text': ''}, {'copy': lambda s, t: s if t == '' else {'text': t}})
    line = Obj('line', {'text': ''}, {'put': up(text=lambda s, t: s['text'] + t), 'clear': up(text='')})
    file = Obj('file', {'modified': 0}, {'change': up(modified=lambda s: s['modified'] + 1)})
    screen = Obj('screen', {'open': True}, {'key': lambda s, k: s, 'close': up(open=False)})
    vm.objs = [conf, state, clip, line, file, screen]; started = {}
    cache = {}
    def wrap(ls):
        if ls not in cache: calls['wrap'] += 1; cache[ls] = [l.strip() for l in ls]
        return cache[ls]
    def ch(o, f): return vm.start is None or vm.start[o.name][f] != o.val[f]
    def app():
        vm.put(f'[{state.status or "ok"} | port {conf.port}]')
        for l in wrap(state.lines): vm.put(l)
        new = [n for n, c in (('port', ch(conf, 'port')), ('lines', ch(state, 'lines')), ('clipboard', ch(clip, 'text'))) if c]
        vm.put(f'> {line.text}  changed: {", ".join(new) or "-"}')
    def enter():
        t = line.text; vm.send(line, 'clear')
        if t.isdigit(): vm.send(conf, 'use_port', int(t))
        else: disk.append(t + '\n'); vm.ext.append((file, 'change'))
    def key(k): return {'ctrl-c': lambda: vm.send(clip, 'copy', line.text), 'ctrl-v': lambda: vm.send(line, 'put', clip.text), 'ctrl-z': lambda: vm.send(conf, 'undo'),
                        'ctrl-q': lambda: vm.send(screen, 'close'), 'enter': enter}.get(k, lambda: vm.send(line, 'put', k))()
    arm = Arm('state', None, paths=[lambda: conf.port], line='on conf.port')
    def listen():
        vm.send(state, 'say', '')
        net['open'].clear()
        if conf.port in net['busy']: raise Fault(f'port {conf.port} in use')
        net['open'].add(conf.port); arm.child = vm.open(Block(f'server:{conf.port}'), vm.root)
    arm.fn = listen
    def said(e): vm.send(state, 'say', str(e))
    vm.open(Block('app', [Arm('event', lambda: vm.send(state, 'load', tuple(disk)), file, 'change', line='on file->change'),
        Arm('event', key, screen, 'key', line='on screen->key'), arm, Arm('draw', app, line='on screen->draw'), Arm('error', said, line='on ! e')]))
    def cyc(*e):
        vm.start = None if not e else {o.name: dict(o.val) for o in vm.objs}; 
        vm.cycle(*e)
    return vm, cyc, dict(conf=conf, state=state, clip=clip, line=line, file=file, screen=screen, net=net, calls=calls, disk=disk)
if __name__ == '__main__':
    vm, cyc, p = program(); s, f = p['screen'], p['file']
    def info(): print(f"      => port {p['conf'].port} listening {sorted(p['net']['open'])} clip {p['clip'].text!r} wrap runs {p['calls']['wrap']} undo steps {len(p['conf'].versions)-1}")
    print('START'); cyc(); info()
    for k in ('h', 'i'): print('KEY', k); cyc(s, 'key', k); info()
    print('CTRL-C (copy)'); cyc(s, 'key', 'ctrl-c'); info()
    print('FILE CHANGES WHILE DRAWING'); 
    fired = [1]
    app = [a for a in vm.root.arms if a.kind == 'draw'][0]; orig = app.fn
    def racing():
        orig()
        if fired: fired.pop(); p['disk'].append('three\n'); vm.ext.append((f, 'change')); vm.say('-- Host: file changed, queued')
    app.fn = racing
    cyc(s, 'key', '!'); info()
    while vm.ext: o, e, *a = vm.ext.popleft(); cyc(o, e, *a); info()
    print('PORT 8080 OK'); [cyc(s, 'key', k) for k in ('enter',)]; 
    while vm.ext: o, e, *a = vm.ext.popleft(); cyc(o, e, *a)
    [cyc(s, 'key', k) for k in ('8080',)]; cyc(s, 'key', 'enter'); info()
    print('PORT 9001 IN USE'); cyc(s, 'key', '9001'); cyc(s, 'key', 'enter'); info()
    print('UNDO'); cyc(s, 'key', 'ctrl-z'); info()
    print('PORT 0 REFUSED'); cyc(s, 'key', '0'); cyc(s, 'key', 'enter'); info(); print('      line', repr(p['line'].text))
    print('CTRL-Q'); cyc(s, 'key', 'ctrl-q'); print('      screen open:', s.open)
