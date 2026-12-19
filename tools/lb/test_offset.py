"""Check offset-aware exact_dp and levels_offset against brute force.

A block at offset a: each trip costs 3 + a + farthest local index + 1. For
random small lists and offsets, brute force over all partitions (any trip
count) gives OPT_a; exact_dp --offset must equal it and levels_offset must not
exceed it. Reports lists whose optimal trip count changes with the offset.

--changing checks only the CHANGING lists. --extra draws heavy lists (houses 6-9) and keeps only those whose offset-0
optimum uses more than the minimum number of trips (about 18% of them), so
the optimal trip count should change as the offset grows.

usage: python test_offset.py <levels_offset-binary> [cases] [max_n] [seed] [--extra]
"""
import json
import random
import subprocess
import sys
from functools import lru_cache
from pathlib import Path

from test_waste_budget import ALPHABETS

# Lists whose optimal trip count at offset 0 is above the bin-packing minimum,
# so it changes with the offset (found by brute force, seed 9).
CHANGING = ["9C79686C76", "796C6678998", "689677CCC86", "9697766CC8", "67C8886C67", "8C77989CC6C",
            "698776C7C7", "8C978C7666C", "9666C7978CC", "689C9C9CC96", "76C9C66887", "77C777C667C",
            "5558766665", "87797669667", "6987866C7C", "88677C69C6C", "599945C1269", "7778979668",
            "9797854182", "669667CC8C7"]
EXE = Path(__file__).resolve().parents[2] / "target" / "release" / "exact_dp"
OFFSETS = [0, 1, 7, 60, 1000, 250000]


def brute(w, a):
    n = len(w)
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
        best, sub = None, rest
        while True:
            trip = sub | (1 << top)
            if load[trip] <= 100:
                c, t = f(mask & ~trip)
                cand = (c + 3 + a + top + 1, t + 1)
                if best is None or cand < best:
                    best = cand
            if sub == 0:
                break
            sub = (sub - 1) & rest
        return best

    return f((1 << n) - 1)


def main():
    args = [x for x in sys.argv[1:] if not x.startswith("--")]
    levels = args[0]
    cases = int(args[1]) if len(args) > 1 else 200
    max_n = int(args[2]) if len(args) > 2 else 11
    rng = random.Random(int(args[3]) if len(args) > 3 else 24)
    extra = "--extra" in sys.argv
    fixed = CHANGING if "--changing" in sys.argv else None
    if fixed:
        cases = len(fixed)
    names = list(ALPHABETS)
    changed = tight = checks = 0
    for k in range(cases):
        s = fixed[k] if fixed else "".join(rng.choice(ALPHABETS[names[k % len(names)]]) for _ in range(rng.randint(3, max_n)))
        w = [2 if c == "C" else 5 * int(c) for c in s]
        while extra and brute(w, 0)[1] == -(-sum(w) // 100):
            s = "".join(rng.choice("6789") for _ in range(rng.randint(4, max_n)))
            w = [5 * int(c) for c in s]
        trips_at = {}
        for a in OFFSETS:
            opt, trips = brute(w, a)
            trips_at[a] = trips
            r = json.loads(subprocess.run([EXE, "--force", "--offset", str(a), "--list", s],
                                          capture_output=True, text=True, check=True).stdout)
            assert r["opt"] == opt, (s, a, r["opt"], opt)
            for kk in (1, 16, 512):
                b = int(subprocess.run([levels, str(kk), "4", "4", str(a)], input=f"{len(w)}\n{' '.join(map(str, w))}\n",
                                       capture_output=True, text=True, check=True).stdout)
                assert b <= opt, (s, a, kk, b, opt)
                tight += kk == 512 and b == opt
            checks += 1
        if len(set(trips_at.values())) > 1:
            changed += 1
            print(f"trip count changes with offset: {s} {trips_at}")
    print(f"{cases} lists x {len(OFFSETS)} offsets: exact_dp = brute force on all {checks}; "
          f"levels_offset never above OPT (K=1,16,512); K=512 tight on {tight}/{checks}; "
          f"{changed} lists change optimal trip count with offset")


if __name__ == "__main__":
    main()
