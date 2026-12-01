# changed(f): 'cycle' = differs from the value at the start of this cycle; 'arm' = differs from what this arm last handled successfully.
# A reader is `on state: if changed(state.f): report`. Lost = a change of f that no successful run of the reader ever reported (a later change of f covers it).
import random
def run(kind, seed, wait, fail, every):
    r = random.Random(seed); f = g = 0; seen = (0, 0); due = False; lost = unreported = 0; n = 0; waiting = 0; pending = False; spurious = 0
    for c in range(400):
        sf, sg = f, g
        x = r.random()
        if x < .15: f += 1; n += 1; pending = True
        else: g += 1
        if waiting: waiting -= 1; due = True; continue          # reader's block waits in place
        if r.random() < wait: waiting = r.randint(1, 3)
        due = True
        base = sf if kind == 'cycle' else seen[0]
        mark = f != base
        if r.random() < fail: continue                          # run failed: previous stays, next run only at the next change
        if mark: pending = False
        elif pending: unreported += 1; pending = False          # ran well, the change of f will never be reported
        seen = (f, g)
    return unreported, n
for name, kw in (('draw arm: runs every change cycle', dict(wait=0, fail=0)), ('draw arm, 5 % fail', dict(wait=0, fail=.05)), ('state arm, block waits now and then', dict(wait=.1, fail=0)), ('state arm, 10 % fail', dict(wait=0, fail=.1))):
    o = []
    for k in ('cycle', 'arm'):
        a = [run(k, s, every=1, **kw) for s in range(100)]
        o.append(f"{k} {100*sum(x[0] for x in a)/sum(x[1] for x in a):.1f} %")
    print(f'{name:40} never reported: ', ' | '.join(o))
