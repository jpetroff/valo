# "send every new line to the peer" - which memory loses or repeats lines?
# events append lines; cycles may bundle several events; the arm may fail after sending k of the fresh lines.
import random
def run(kind, seed, fail, bundle, gated=False):
    r=random.Random(seed); lines=[]; got=[]; n=0
    sent=0           # cursor field in a per-connection object (rolled back when the arm fails)
    seen=[]          # `from old`: what this arm saw
    for cyc in range(200):
        before=list(lines)
        for _ in range(r.randint(1,bundle)):
            stepbefore=list(lines); lines=lines+[n]; n+=1
        if gated and r.random()<.5: continue           # this reader did not run in this cycle
        if kind=='cursor': fresh=lines[sent:]
        elif kind in('old-ok','old-ran'): fresh=lines[len(seen):]
        elif kind=='last-transition': fresh=lines[len(stepbefore):]
        elif kind=='last-cycle': fresh=lines[len(before):]
        bad= r.random()<fail
        k=r.randint(0,len(fresh)) if bad else len(fresh)
        got+=fresh[:k]
        if not bad or kind=='old-ran': seen=lines
        if not bad: sent=len(lines)
    return sum(1 for x in set(range(n))-set(got)), len(got)-len(set(got)), n
for title,kw in (('one event per cycle, no failures',dict(fail=0,bundle=1)),('bundles of 1-3',dict(fail=0,bundle=3)),('bundles, reader skips half the cycles',dict(fail=0,bundle=3,gated=True)),('bundles, 10 % of arms fail',dict(fail=.1,bundle=3))):
    print(title)
    for k in ('last-transition','last-cycle','old-ran','old-ok','cursor'):
        a=[run(k,s,**kw) for s in range(50)]
        N=sum(x[2] for x in a)
        print('   %-16s lost %5.1f %%  twice %5.1f %%'%(k,100*sum(x[0] for x in a)/N,100*sum(x[1] for x in a)/N))
