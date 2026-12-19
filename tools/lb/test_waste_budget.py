"""Brute-force check of the waste-budget bound on small canonical-alphabet lists.

Exact optimum by subset DP over all partitions (any trip count). Asserts
fluid + lift <= OPT, and reports how often the bound is tight and how often
the optimum uses more than the minimum number of trips.

usage: python test_waste_budget.py [cases] [max_n] [seed]
Random lists this small rarely trigger the lemma (lift > 0 needs total waste
0-2 lb and a far suffix at 97 or 99 mod 100); Bauhaus's broader CP-SAT check
is in notes/Bauhaus.md (2026-12-19 17:07).
"""
import random
import sys
from functools import lru_cache

from waste_budget import lift, weights

ALPHABETS = {
    "uniform": "123456789C",
    "coal-heavy": "CCCCC19",
    "heavy": "6789C",
    "nines-coal": "99999C",
    "odd-coal": "13579C",
}


def optimum(w):
    n = len(w)
    full = (1 << n) - 1
    load = [0] * (1 << n)
    for m in range(1, 1 << n):
        low = (m & -m).bit_length() - 1
        load[m] = load[m & (m - 1)] + w[low]

    @lru_cache(maxsize=None)
    def f(mask):
        if mask == 0:
            return 0, 0
        top = mask.bit_length() - 1
        rest = mask & ~(1 << top)
        best = None
        sub = rest
        while True:
            trip = sub | (1 << top)
            if load[trip] <= 100:
                c, t = f(mask & ~trip)
                cand = (c + 3 + top + 1, t + 1)
                if best is None or cand[0] < best[0]:
                    best = cand
            if sub == 0:
                break
            sub = (sub - 1) & rest
        return best

    return f(full)


def fluid(w):
    suf, tot = 0, 0
    for x in reversed(w):
        suf += x
        tot += -(-suf // 100)
    return 3 * -(-sum(w) // 100) + tot


def main():
    cases = int(sys.argv[1]) if len(sys.argv) > 1 else 300
    max_n = int(sys.argv[2]) if len(sys.argv) > 2 else 11
    rng = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 23)
    names = list(ALPHABETS)
    tight = extra_opt = lifted = 0
    for k in range(cases):
        name = names[k % len(names)]
        s = "".join(rng.choice(ALPHABETS[name]) for _ in range(rng.randint(3, max_n)))
        w = [int(x) for x in weights(s)]
        opt, trips = optimum(w)
        tmin = -(-sum(w) // 100)
        lb = fluid(w) + min(lift(w))
        assert lb <= opt, (s, lb, opt)
        tight += lb == opt
        lifted += lb > fluid(w)
        if trips > tmin:
            extra_opt += 1
            print(f"extra-trip optimum: {s}  trips {trips} > {tmin}  OPT {opt}  LB {lb}")
    print(f"{cases} lists, 0 violations; lifted {lifted}; tight {tight}; extra-trip optima {extra_opt}")


if __name__ == "__main__":
    main()
