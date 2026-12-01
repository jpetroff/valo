# help popup, opened as LAST expression of an arm (beside its parent), closes on 'q'; the document takes every key
import sys; sys.path.insert(0, '../p3')
from p6trace import *
for mode in ('broadcast (P3)', 'innermost takes input'):
    vm = (V if 'inner' in mode else VM)(False)
    doc = Obj('doc', {'text': ''}, {'put': up(text=lambda s, t: s['text'] + t)}); sc = Obj('screen', {}, {'key': lambda s, k: s}); vm.objs = [doc, sc]
    if 'inner' in mode: V.step = VM.step
    def key(k):
        if k == '?':
            pop = Block('help'); pop.arms = [Arm('event', lambda k: vm.close(pop) if k == 'q' else None, sc, 'key', line='help key')]; vm.open(pop, vm.root)
        else: vm.send(doc, 'put', k)
    vm.open(Block('app', [Arm('event', key, sc, 'key', line='app key')])); vm.cycle()
    for k in 'a?xyqb': vm.cycle(sc, 'key', k)
    print(f'{mode:24} keys a ? x y q b -> text {doc.text!r}')
