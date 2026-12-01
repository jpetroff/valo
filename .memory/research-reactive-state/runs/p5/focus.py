"""P5: live paths (events on a field) on top of P3's cycle. Values are nested immutable dicts; a class = table of pure transitions."""
import sys; sys.path.insert(0, __import__('os').path.join(__import__('os').path.dirname(__import__('os').path.abspath(__file__)), '..', 'p3'))
from cycle import *
CLIP = {'copy': lambda s, t: {**s, 'text': t}}
EDIT = {'insert': lambda s, t: {**s, 'text': s['text'] + t}, 'cut': lambda s: {**s, 'text': ''}}
class Path:
    """state.clip : no object of its own, (root, field); interned, so two ways to the same field are one path"""
    made = {}
    def __new__(c, root, field, on, react=None):
        k = (id(root), field)
        if k not in c.made:
            p = object.__new__(c); p.root, p.field, p.on, p.react, p.name = root, field, on, react or {}, f'{root.name}.{field}'; c.made[k] = p
        return c.made[k]
    def __getattr__(s, f): return s.__dict__['root'].val[s.__dict__['field']][f]
class FVM(VM):
    def trans(s, o, ev, a):
        if not isinstance(o, Path): return super().trans(o, ev, a)
        r, old = o.root, o.root.val
        kid = o.on[ev](dict(old[o.field]), *a)
        new = {**old, o.field: kid}                       # copy-update of the owner, its checks run here
        if ev in o.react: new = o.react[ev](new, *a)      # `on self.clip->copy(t)` of the owner: same transition
        if r.__dict__.get('check') and not r.check(new): raise Fault('assert of the owner')
        if new != old: r.val = new; r.depth = s.depth
        return types.SimpleNamespace(**kid)
def undo(o):                                              # @history on a whole object
    if len(o.versions) > 1: o.versions.pop(); o.val = dict(o.versions[-1]); print('    undo', o.name, '->', o.val)
def title(t): print(f'\n=== {t}')

title('U1 clipboard is its own object: copy, type, undo')
doc = Obj('doc', {'text': 'a'}, EDIT); clip = Obj('clip', {'text': None}, CLIP)
vm = FVM(); vm.objs = [doc, clip]; key = Obj('screen', {}, {'key': lambda s, k: s})
def k(x):
    if x == 'c': vm.send(clip, 'copy', doc.text)
    elif x == 'x': vm.send(clip, 'copy', doc.text); vm.send(doc, 'cut')
    elif x == 'v': vm.send(doc, 'insert', clip.text)
    else: vm.send(doc, 'insert', x)
vm.open(Block('app', [Arm('event', k, obj=key, ev='key', line='on key'), Arm('error', lambda e: None, line='on ! e')])); vm.cycle()
for x in 'bcde': vm.cycle(key, 'key', x) if x in 'bc' else vm.cycle(key, 'key', x)
print('    doc', doc.val, 'clip', clip.val, 'versions of doc', len(doc.versions))
undo(doc); undo(doc); print('    after 2 undos: doc', doc.val, '| clip', clip.val)

title('U2 clipboard is a field of the object with history')
st = Obj('state', {'text': 'a', 'clip': {'text': None}}, {'insert': EDIT['insert']}); c = Path(st, 'clip', CLIP)
vm = FVM(); vm.objs = [st]
def k2(x): vm.send(c, 'copy', st.text) if x == 'c' else vm.send(st, 'insert', x)
vm.open(Block('app', [Arm('event', k2, obj=key, ev='key', line='on key')])); vm.cycle()
for x in 'bc': vm.cycle(key, 'key', x)
print('    ', st.val, 'versions', len(st.versions)); undo(st); print('     ^ ctrl-c was an undo step of its own: ctrl-z changes nothing in the text, but empties the clipboard')
vm.cycle(key, 'key', 'c'); vm.cycle(key, 'key', 'd'); undo(st); undo(st)

title('U3 two live fields, history on one of them (per path)')
st = Obj('state', {'doc': {'text': 'a'}, 'clip': {'text': None}}, {}); d = Path(st, 'doc', {**EDIT}); c = Path(st, 'clip', CLIP)
hist = [dict(st.val['doc'])]
d.on['undo'] = lambda s: hist[-1] if (len(hist) > 1 and hist.pop()) else s
vm = FVM(); vm.objs = [st]
def k3(x):
    if x == 'c': vm.send(c, 'copy', d.text)
    elif x == 'z': vm.send(d, 'undo')
    else: vm.send(d, 'insert', x)
vm.open(Block('app', [Arm('event', k3, obj=key, ev='key', line='on key')])); vm.cycle()
for x in 'bcdzz':
    vm.cycle(key, 'key', x)
    if x != 'z' and st.val['doc'] != hist[-1]: hist.append(dict(st.val['doc']))
    print('    ', x, st.val)

title('U4 arms: path event, path state, marks, owner reacts, equal value')
st = Obj('state', {'text': 'a', 'n': 0, 'clip': {'text': None}}, {'insert': EDIT['insert']})
c = Path(st, 'clip', CLIP, {'copy': lambda o, t: {**o, 'n': o['n'] + 1}}); c2 = Path(st, 'clip', CLIP); print('    one path:', c is c2)
vm = FVM(); vm.objs = [st]; log = []
vm.open(Block('app', [
  Arm('event', lambda t: log.append(f'event copy({t}) n={st.n}'), obj=c, ev='copy', line='on state.clip->copy'),
  Arm('state', lambda old: log.append(f'clip.text {old[0]} -> {c.text}, changed(text)={False}'), paths=[lambda: c.text], frm=True, line='on state.clip.text from old'),
  Arm('state', lambda: log.append(f'text arm {st.text}'), paths=[lambda: st.text], line='on state.text'),
  Arm('state', lambda old: log.append(f'whole state changed'), paths=[lambda: dict(st.val)], frm=True, line='on state from old'),
  Arm('event', lambda x: vm.send(c, 'copy', x), obj=key, ev='key', line='on key')])); vm.cycle()
for x in 'qqr': vm.cycle(key, 'key', x); print('    ', x, log, 'versions', len(st.versions)); log.clear()

title('U5 failure: copy through a path, then a fault; and an owner assert')
st = Obj('state', {'text': 'a', 'clip': {'text': None}}, {'insert': EDIT['insert']}); st.check = lambda s: s['clip']['text'] != 'bad'
c = Path(st, 'clip', CLIP); other = Obj('other', {'n': 0}, {'inc': lambda s: {**s, 'n': s['n'] + 1}})
vm = FVM(); vm.objs = [st, other]
def boom(x):
    vm.send(other, 'inc'); vm.send(c, 'copy', x)
    if x == 'f': raise Fault('division by zero')
vm.open(Block('app', [Arm('event', boom, obj=key, ev='key', line='on key'), Arm('error', lambda e: None, line='on ! e')])); vm.cycle()
for x in ('f', 'bad', 'ok'): vm.cycle(key, 'key', x); print('    ', x, st.val, other.val)

title('U6 in a frame: later through a path')
st = Obj('state', {'clip': {'text': None}}, {}); c = Path(st, 'clip', CLIP); vm = FVM(); vm.objs = [st]
def app():
    vm.put(f'clip={c.text}')
    if c.text is None: vm.later(c, 'copy', 'seen')
vm.open(Block('app', [Arm('draw', app, line='draw')])); vm.cycle()
