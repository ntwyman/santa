"""Check window_lb against brute force on small canonical-alphabet lists.

One window covering the list must give exactly OPT - fluid; every smaller L
must give at most that.

usage: python test_window_lb.py [cases] [max_n] [seed]
"""
import random
import sys

from test_waste_budget import ALPHABETS, fluid, optimum
from waste_budget import lift, weights
from window_lb import chain


def main():
    cases = int(sys.argv[1]) if len(sys.argv) > 1 else 200
    max_n = int(sys.argv[2]) if len(sys.argv) > 2 else 11
    rng = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 23)
    names = list(ALPHABETS)
    beats_rung1 = 0
    for k in range(cases):
        s = "".join(rng.choice(ALPHABETS[names[k % len(names)]]) for _ in range(rng.randint(3, max_n)))
        w = [int(x) for x in weights(s)]
        gap = optimum(w)[0] - fluid(w)
        exact = chain(w, len(w))
        assert exact == gap, (s, exact, gap)
        r1 = min(lift(w))
        for L in (1, 2, 3, 5):
            lb = chain(w, L)
            assert lb <= gap, (s, L, lb, gap)
        beats_rung1 += chain(w, 3) > r1
    print(f"{cases} lists: full window = OPT on all; L in 1,2,3,5 never above OPT; L=3 beats rung 1 on {beats_rung1}")


if __name__ == "__main__":
    main()
