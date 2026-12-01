import subprocess,time
V='../../../../target/release/valo'  # run from runs/v
pre="""def st as
    port: int = 1
    lines: list[str] = []
let g = st(LINES)
"""
var={
'explicit typed record':("fn d(s: st, n: int) -> int = s.port + n\nfn c(s: st, n: int) -> int = 0 + d(s, n)\nfn b(s: st, n: int) -> int = 0 + c(s, n)\nfn a(s: st, n: int) -> int = 0 + b(s, n)\n","a(g, n)"),
'explicit, param any':("fn d(s: any, n: int) -> int = s.port + n\nfn c(s: any, n: int) -> int = 0 + d(s, n)\nfn b(s: any, n: int) -> int = 0 + c(s, n)\nfn a(s: any, n: int) -> int = 0 + b(s, n)\n","a(g, n)"),
'global read in leaf (stand-in for context)':("fn d(n: int) -> int = g.port + n\nfn c(n: int) -> int = 0 + d(n)\nfn b(n: int) -> int = 0 + c(n)\nfn a(n: int) -> int = 0 + b(n)\n","a(n)"),
'field passed only (int)':("fn d(p: int, n: int) -> int = p + n\nfn c(p: int, n: int) -> int = 0 + d(p, n)\nfn b(p: int, n: int) -> int = 0 + c(p, n)\nfn a(p: int, n: int) -> int = 0 + b(p, n)\n","a(g.port, n)"),
}
def run(src):
    open('ctx.vl','w').write(src); best=9
    for _ in range(5):
        t=time.perf_counter(); p=subprocess.run([V,'run','ctx.vl'],capture_output=True,text=True); best=min(best,time.perf_counter()-t)
        if p.returncode: print(p.stderr[:300]); break
    return best
for lines in ("","lines=[str(i) for i in range(1000)]"):
    base=run(pre.replace('LINES',lines)+"fn loop(n: int, s: int) -> int\n    if n == 0: s\n    else: loop(n - 1, s)\nprint(loop(1000000, 0))\n")
    for k,(f,call) in var.items():
        N=1000000 if not lines else 100000
        t=run(pre.replace('LINES',lines)+f+f"fn loop(n: int, s: int) -> int\n    if n == 0: s\n    else: loop(n - 1, s + {call})\nprint(loop({N}, 0))\n")
        print('lines' if lines else 'small',k,round((t-base*(N/1000000))*1e9/N),'ns per 4-level chain')
