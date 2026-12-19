"""Waste-budget lower bound (ticket 23, rung 1).

Lemma. Let D(z) be the final waste of trips reaching z; D is nondecreasing
toward the workshop and D(0) = 100T - W. At z the slack S(z) = s0(z) + 100 e(z)
equals D(z) plus the amounts still to be filled by houses below z. Those
amounts are sums of 2s and multiples of 5, so none is 1 or 3. Hence, for
D(z) < 100, e(z) >= need(s0(z), D(z)), the least e with s0 + 100e - D >= 0
and not in {1, 3}. For D(z) >= 100, e(z) >= 1 because s0 < 100.

Recurrence (all trip counts, after the Research Director's repair on issue #12):
states d = 0..99 plus one absorbing state "d >= 100". Scan z from far to near,
let d only increase, and charge need(s0, d), or 1 in the absorbing state. At
z = 0 the absorbing state is charged 4 (1 minute of travel plus 3 of loading
for the extra trip). End in d = B (T = T_min, B = 100 T_min - W) or in the
absorbing state (T > T_min, so D(0) >= B + 100 >= 100). need is not monotone
in d (the holes 1 and 3), so states B+1..99 are kept; a path through them
must end absorbing.

usage: python waste_budget.py <manifest> [plan.json ...]
Prints the lift over the fluid LB for each branch; for each plan, checks the
lemma pointwise.
"""
import json
import sys

import numpy as np

ABSORB = 100


def need(s0, d):
    if d >= ABSORB:
        return 1
    e = 0
    while s0 + 100 * e - d < 0 or s0 + 100 * e - d in (1, 3):
        e += 1
    return e


NEED = np.array([[need(a, d) for d in range(ABSORB + 1)] for a in range(100)])


def lift(w):
    """Return (lift for T = T_min, lift for T > T_min) over the fluid LB."""
    w = np.asarray(w)
    suf = np.cumsum(w[::-1])[::-1]
    s0 = 100 * (-(-suf // 100)) - suf
    budget = int(s0[0])
    cost = np.full(ABSORB + 1, 10**18, dtype=np.int64)
    cost[0] = 0
    for z in range(len(w) - 1, -1, -1):
        cost = np.minimum.accumulate(cost) + NEED[s0[z]]
    cost[ABSORB] += 3  # z = 0: the extra trip's loading on top of 1 minute of travel
    return int(cost[budget]), int(cost[ABSORB])


def weights(s):
    return np.array([2 if c == "C" else 5 * int(c) for c in s.strip()])


def main():
    w = weights(open(sys.argv[1]).read())
    n = len(w)
    suf = np.cumsum(w[::-1])[::-1]
    F = -(-suf // 100)
    s0 = 100 * F - suf
    fluid = 3 * int(F[0]) + int(F.sum())
    tmin, extra = lift(w)
    best = min(tmin, extra)
    print(f"fluid LB {fluid}  waste budget {int(s0[0])} lb")
    print(f"lift T=T_min {tmin}  lift T>T_min {extra}  lift {best}  LB {fluid + best}")

    for path in sys.argv[2:]:
        plan = json.load(open(path))
        opened = np.zeros(n, dtype=np.int64)
        waste = np.zeros(n, dtype=np.int64)
        for t in plan:
            opened[max(t)] += 1
            waste[max(t)] += 100 - int(w[t].sum())
        e = np.cumsum(opened[::-1])[::-1] - F
        D = np.cumsum(waste[::-1])[::-1]
        bad = sum(1 for z in range(n) if e[z] < need(int(s0[z]), min(int(D[z]), ABSORB)))
        print(f"{path}: gap {int(e.sum())}  lemma violations {bad}")


if __name__ == "__main__":
    main()
