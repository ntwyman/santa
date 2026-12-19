"""Exact-optimum fixtures for santai (ticket 23 oracle).

For each list: exact optimum and an optimal plan from exact_dp (iterative
deepening on --ub from 0, so the first plan found is optimal), the waste-budget
lift (rung 1), the windowed lift at L=4 (rung 2), and santai's Round 7
`levels` bound at several caps.

Lists are random canonical-alphabet strings, or with --manifest, random
slices of the real list taken as standalone lists (realistic gaps).

usage: python fixtures.py <levels-binary> <out.json> <cases> <min_n> <max_n> <seed> [--manifest <path>]
       python fixtures.py --check <cases> <max_n> <seed>   (exact_dp vs brute force)
"""
import json
import random
import subprocess
import sys
from pathlib import Path

from test_waste_budget import ALPHABETS, fluid, optimum
from waste_budget import lift

BIN = Path(__file__).resolve().parents[2] / "target" / "release"
CAPS = [(1, 4, 4), (16, 4, 4), (512, 4, 4), (2048, 4, 4), (2048, 3, 3)]


def exact(w, start=0):
    """Return (lift, plan, excess, seconds) by iterative deepening on the lift
    bound from a valid lower bound `start`; the first plan found is optimal."""
    s = "".join("C" if x == 2 else str(x // 5) for x in w)
    ub, secs = start, 0.0
    while True:
        out = subprocess.run([BIN / "exact_dp", "--force", "--ub", str(ub), "--list", s], capture_output=True, text=True)
        if out.returncode == 0:
            r = json.loads(out.stdout)
            return r["lift"], r["trips"], r["excess"], secs + r["seconds"]
        ub += 2


def window4(w):
    s = "".join("C" if x == 2 else str(x // 5) for x in w)
    out = subprocess.run([BIN / "window_lb", "--list", s, "4"], capture_output=True, text=True, check=True)
    return int(out.stdout.split("fluid ")[1].split()[0])


def levels(binary, w, k, h, c):
    out = subprocess.run([binary, str(k), str(h), str(c)], input=f"{len(w)}\n{' '.join(map(str, w))}\n",
                         capture_output=True, text=True, check=True)
    return int(out.stdout)


def check(cases, max_n, seed):
    rng = random.Random(seed)
    names = list(ALPHABETS)
    for k in range(cases):
        s = "".join(rng.choice(ALPHABETS[names[k % len(names)]]) for _ in range(rng.randint(3, max_n)))
        w = [2 if c == "C" else 5 * int(c) for c in s]
        assert exact(w)[0] == optimum(w)[0] - fluid(w), s
    print(f"exact_dp equals brute force on {cases} lists")


def main():
    if sys.argv[1] == "--check":
        return check(int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]))
    binary, out, cases, lo, hi, seed = sys.argv[1], sys.argv[2], *map(int, sys.argv[3:7])
    manifest = open(sys.argv[sys.argv.index("--manifest") + 1]).read().strip() if "--manifest" in sys.argv else None
    rng = random.Random(seed)
    names = list(ALPHABETS)
    rows = []
    for k in range(cases):
        n = rng.randint(lo, hi)
        if manifest:
            first = rng.randrange(len(manifest) - n)
            name, s = f"slice {first}-{first + n - 1}", manifest[first:first + n]
        else:
            name = names[k % len(names)]
            s = "".join(rng.choice(ALPHABETS[name]) for _ in range(n))
        w = [2 if c == "C" else 5 * int(c) for c in s]
        w4 = window4(w)
        gap, plan, excess, secs = exact(w, w4)
        fl = fluid(w)
        row = {"id": f"s{seed}-{k}", "alphabet": name, "houses": s, "weights": w, "fluid": fl, "opt": fl + gap,
               "opt_trips": len(plan), "min_trips": -(-sum(w) // 100), "plan": plan, "excess": excess,
               "rung1": fl + min(lift(w)), "window4": fl + w4, "exact_seconds": round(secs, 2)}
        for kk, h, c in CAPS:
            b = levels(binary, w, kk, h, c)
            assert b <= row["opt"], (s, kk, h, c, b, row["opt"])
            row[f"levels_K{kk}_{h}{c}"] = b
        rows.append(row)
        print(json.dumps({x: row[x] for x in row if x not in ("weights", "plan", "excess")}), flush=True)
    json.dump(rows, open(out, "w"), indent=0)


if __name__ == "__main__":
    main()
