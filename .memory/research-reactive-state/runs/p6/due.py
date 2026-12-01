import p6trace as T
for d in ('success', 'attempt'):
    T.DUE = d
    vm, cyc, p = T.program(False); s = p['screen']
    cyc()
    out = [sorted(p['net']['open'])]
    cyc(s, 'key', '9001'); cyc(s, 'key', 'enter'); out.append(sorted(p['net']['open']))
    cyc(s, 'key', 'ctrl-z'); out.append((p['conf'].port, sorted(p['net']['open'])))
    print(d, out)
