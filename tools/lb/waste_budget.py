"""Waste-budget lower bound (ticket 23, rung 1).

Lemma. With T trips the final residuals sum to 100T - W (62 lb at T_min on the
real list). Let D(z) be the final waste of trips reaching z; D is nondecreasing
toward the workshop. At z the slack S(z) = s0(z) + 100 e(z) equals D(z) plus
the amounts still to be filled by houses below z. Those amounts are sums of 2s
and multiples of 5, so none is 1 or 3. Hence e(z) >= need(s0(z), D(z)), the
least e with s0 + 100e - D >= 0 and not in {1, 3}. Minimising the sum over
monotone D gives a bound. need(s, d + 100) = need(s, d) + 1, so D >= 100
(extra trips) never helps and the bound holds for every trip count.

usage: python waste_budget.py <manifest> [plan.json ...]
Prints the lift over the fluid LB; for each plan, checks the lemma pointwise.
"""
import json
import sys

import numpy as np


def need(s0, d):
    e = 0
    while s0 + 100 * e - d < 0 or s0 + 100 * e - d in (1, 3):
        e += 1
    return e


def main():
    s = open(sys.argv[1]).read().strip()
    w = np.array([2 if c == "C" else 5 * int(c) for c in s])
    n = len(w)
    suf = np.cumsum(w[::-1])[::-1]
    F = -(-suf // 100)
    s0 = 100 * F - suf
    budget = int(s0[0])
    tab = np.array([[need(a, d) for d in range(budget + 1)] for a in range(100)])
    cost = np.zeros(budget + 1, dtype=np.int64)
    for z in range(n - 1, -1, -1):
        cost = np.minimum.accumulate(cost) + tab[s0[z]]
    fluid = 3 * int(F[0]) + int(F.sum())
    lift = int(cost.min())
    print(f"fluid LB {fluid}  waste budget {budget} lb  lift {lift}  LB {fluid + lift}")

    for path in sys.argv[2:]:
        plan = json.load(open(path))
        opened = np.zeros(n, dtype=np.int64)
        waste = np.zeros(n, dtype=np.int64)
        for t in plan:
            opened[max(t)] += 1
            waste[max(t)] += 100 - int(w[t].sum())
        e = np.cumsum(opened[::-1])[::-1] - F
        D = np.cumsum(waste[::-1])[::-1]
        bad = sum(1 for z in range(n) if e[z] < need(int(s0[z]), int(D[z])))
        print(f"{path}: gap {int(e.sum())}  lemma violations {bad}")


if __name__ == "__main__":
    main()
