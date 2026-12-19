"""Windowed exact lower bound (ticket 23, rung 2), Python reference.

Houses are scanned far to near. After house z is processed, S(z) = 100 N(z) -
W(>=z) = s0(z) + 100 e(z) is the spare capacity of the trips reaching z.

Canonical residuals. A trip's remaining capacity of 1 can never be used and
one of 3 can take at most one coal, ending at 1. So 1 becomes 1 lb of waste
(d += 1) and 3 becomes waste 1 plus a live 2. This is exact.

Window [a, b) relaxes only its entry: the trips reaching b (opened at b or
beyond) arrive with spare capacity Q0 = S(b) - d(b) in some unknown split. The
window minimises over every split. Each house placed in an entering trip can
then go into a fresh entering trip, so that minimum equals a fluid pool: a
house of weight w fits iff the pool has w left. At the exit, the pool's
remainder is canonicalised like any residual. Trips opened inside the window
are tracked exactly as a multiset of canonical residuals. With one window
covering the whole list (entry Q0 = 0), the bound is the exact optimum.

Chain between windows: state (e, d) at each boundary. The next window's pool
is S - d. Smaller d with the same e dominates (a larger pool only adds
options), so each e keeps a Pareto set over (d, cost). Cost is the sum of
e(z) over all houses (travel above fluid) plus 3 e(0) loading for extra trips.

usage: python window_lb.py <manifest> <L> [first_house last_house]
"""
import sys

import numpy as np


def weights(s):
    return [2 if c == "C" else 5 * int(c) for c in s.strip()]


def canon(r):
    """Split a residual into (live part or 0, waste)."""
    if r == 1:
        return 0, 1
    if r == 3:
        return 2, 1
    return r, 0


def window(ws, s0s, F, e_b, Q0, z_hi):
    """Exact DP over one window of houses z_hi, z_hi-1, ..., z_hi-len(ws)+1.

    ws/s0s/F are indexed by house. Entry: e_b, pool Q0 (already canonical).
    Returns {(e_exit, d_add): min cost} where cost = sum of e(z) in the window.
    """
    F_b = F[z_hi + 1] if z_hi + 1 < len(F) else 0
    # state: (pool, live residuals sorted tuple, d_add, opens) -> cost
    states = {(Q0, (), 0, 0): 0}
    z = z_hi
    for w in ws:
        nxt = {}

        def push(key, c):
            if nxt.get(key, 1 << 60) > c:
                nxt[key] = c

        e_shift = e_b - (F[z] - F_b)
        for (q, live, dd, op), c in states.items():
            # pool
            if q >= w:
                push((q - w, live, dd, op), c + e_shift + op)
            # each distinct live residual
            seen = set()
            for i, r in enumerate(live):
                if r < w or r in seen:
                    continue
                seen.add(r)
                part, waste = canon(r - w)
                rest = live[:i] + live[i + 1:]
                new = tuple(sorted(rest + ((part,) if part else ())))
                push((q, new, dd + waste, op), c + e_shift + op)
            # open a trip
            part, waste = canon(100 - w)
            new = tuple(sorted(live + ((part,) if part else ())))
            push((q, new, dd + waste, op + 1), c + e_shift + op + 1)
        states = nxt
        z -= 1
    out = {}
    z += 1  # last house processed
    for (q, live, dd, op), c in states.items():
        part, waste = canon(q)
        e_exit = e_b + op - (F[z] - F_b)
        key = (e_exit, dd + waste)
        if out.get(key, 1 << 60) > c:
            out[key] = c
    return out


def chain(w, L, d_cap=120):
    """Lower bound on (plan time - fluid LB) for weights w (house 0 first)."""
    n = len(w)
    suf = np.cumsum(w[::-1])[::-1]
    F = [int(x) for x in -(-suf // 100)]
    s0 = [int(x) for x in 100 * np.array(F) - suf]
    # chain: e -> list of (d, cost) Pareto
    front = {0: [(0, 0)]}
    hi = n - 1
    while hi >= 0:
        lo = max(0, hi - L + 1)
        ws = w[lo:hi + 1][::-1]
        S_b_s0 = s0[hi + 1] if hi + 1 < n else 0
        new = {}
        for e_b, pts in front.items():
            for d_b, cost in pts:
                q0 = S_b_s0 + 100 * e_b - d_b
                part, waste = canon(q0)
                res = window(ws, s0, F, e_b, part, hi)
                for (e_a, dd), c in res.items():
                    d_a = min(d_b + waste + dd, d_cap)
                    new.setdefault(e_a, []).append((d_a, cost + c))
        front = {}
        for e, pts in new.items():
            pts.sort()
            keep, best = [], 1 << 60
            for d, c in pts:
                if c < best:
                    keep.append((d, c))
                    best = c
            front[e] = keep
        hi = lo - 1
    return min(c + 3 * e for e, pts in front.items() for _, c in pts)


def main():
    w = weights(open(sys.argv[1]).read())
    L = int(sys.argv[2])
    if len(sys.argv) > 4:
        w = w[int(sys.argv[3]):int(sys.argv[4]) + 1]
    print(f"houses {len(w)}  L {L}  lift over fluid {chain(w, L)}")


if __name__ == "__main__":
    main()
