"""Key latency behind a flooding source. 1 cycle = 1 ms, data 5 per ms offered, a key every 50 ms, 10 s."""
from collections import deque
def sim(policy, bound):
    data, keys, order, lat, refused, seq = deque(), deque(), deque(), [], 0, 0
    turn = 0
    for t in range(10_000):
        if t % 50 == 0: keys.append(t); order.append(('k', t))
        for _ in range(5):
            if len(data) < bound: data.append(t); order.append(('d', t))
            else: refused += 1                       # Host stops reading: back-pressure, nothing lost
        if policy == 'fifo':
            if order:
                k, at = order.popleft()
                if k == 'k': keys.popleft(); lat.append(t - at)
                else: data.popleft()
        else:
            src = [keys, data] if policy == 'prio' or turn % 2 == 0 else [data, keys]
            turn += 1
            for q in src:
                if q:
                    at = q.popleft()
                    if q is keys: lat.append(t - at)
                    break
    return max(lat) if lat else None, len(lat)
for b in (16, 64, 1024, 10**9):
    print(b, {p: sim(p, b) for p in ('fifo', 'turns', 'prio')})
