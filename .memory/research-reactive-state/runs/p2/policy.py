# hit rates of cache policies. A trace = list of cycles, a cycle = list of (place, key) calls.
from collections import OrderedDict
def last_per_fn(tr):
    h=n=0; k=object(); 
    for c in tr:
        for p,x in c:
            n+=1; h+= x==k; k=x
    return h,n,1
def last_per_place(tr):
    d={};h=n=0
    for c in tr:
        for p,x in c:
            n+=1; h+= d.get(p,None)==x; d[p]=x
    return h,n,len(d)
def lru(size):
    def f(tr):
        d=OrderedDict();h=n=m=0
        for c in tr:
            for p,x in c:
                n+=1
                if x in d: h+=1; d.move_to_end(x)
                else:
                    d[x]=1
                    if len(d)>size: d.popitem(last=False)
                m=max(m,len(d))
        return h,n,m
    return f
def gen(keep):   # dropped when not used for `keep` whole cycles
    def f(tr):
        d={};h=n=m=0
        for t,c in enumerate(tr):
            for p,x in c:
                n+=1; h+= x in d; d[x]=t
            m=max(m,len(d))
            d={x:u for x,u in d.items() if t-u<keep}
        return h,n,m
    return f
def both(keep,cap): # generation, plus always the last `cap`
    def f(tr):
        d=OrderedDict();h=n=m=0
        for t,c in enumerate(tr):
            for p,x in c:
                n+=1; h+= x in d; d[x]=t; d.move_to_end(x)
            m=max(m,len(d))
            while len(d)>cap and t-next(iter(d.values()))>=keep: d.popitem(last=False)
        return h,n,m
    return f
import random
random.seed(1)
def fib(n,seen):
    # calls made by a cached fib (perfect cache); record calls
    out=[]
    def g(n):
        out.append(('f',n))
        if n<2 or n in seen: return
        seen.add(n); g(n-1); g(n-2)
    g(n); return out
T={}
v=0; tr=[]
for i in range(1000):
    if random.random()<0.15: v+=1
    tr.append([('a',v)])
T['one state, 15 % of events touch it']=tr
v=w=0; tr=[]
for i in range(1000):
    if random.random()<0.15: v+=1
    if random.random()<0.15: w+=1
    tr.append([('a',('A',v)),('b',('B',w))])
T['two boards, one fn, two places']=tr
rows=list(range(200)); nx=200; tr=[]
for i in range(300):
    rows[random.randrange(200)]=nx; nx+=1
    tr.append([('r',x) for x in rows])
T['200 rows in map, one changes']=tr
rows=list(range(200)); nx=200; tr=[]
for i in range(300):
    rows=[nx]+rows; rows=rows[:200]; nx+=1
    tr.append([('r',x) for x in rows])
T['200 rows, a new one on top (scroll)']=tr
T['undo/redo between two values']=[[('a',(i//3)%2)] for i in range(300)]
T['popup shown every 10th cycle']=[[('p',0)] if i%10==0 else [] for i in range(300)]
T['key typed: new value each cycle']=[[('a',i)] for i in range(1000)]
P={'last, per fn':last_per_fn,'last, per place':last_per_place,'LRU 128':lru(128),'LRU 1000':lru(1000),'used in last 2 cycles':gen(1),'last 2 cycles or newest 64':both(1,64)}
for t,tr in T.items():
    print(t)
    for p,f in P.items():
        h,n,m=f(tr); print('   %-28s hits %5.1f %%  most kept %d'%(p,100*h/n,m))
print('--- generations counted only in cycles where the fn was called; newest 64 always')
def gencalled(cap):
    def f(tr):
        d=OrderedDict();h=n=m=0;t=0
        for c in tr:
            if not c: continue
            t+=1
            for p,x in c:
                n+=1; h+= x in d; d[x]=t; d.move_to_end(x)
            m=max(m,len(d))
            while len(d)>cap and next(iter(d.values()))<t: d.popitem(last=False)
        return h,n,m
    return f
T['200 rows, drawn only every 10th cycle']=[[('r',x) for x in range(200)] if i%10==0 else [] for i in range(300)]
for t,tr in T.items():
    for nm,f in (('gen',both(1,64)),('called',gencalled(64))):
        h,n,m=f(tr); print('%-40s %-7s hits %5.1f %%  most kept %d'%(t,nm,100*h/n,m))
