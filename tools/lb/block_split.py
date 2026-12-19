"""Split the incumbent's gap at its clean cuts (cuts no trip crosses).

Each block between clean cuts is a standalone list; the incumbent's trips in
it are a plan for it. Runs santai's Round 7 `levels` bound on each block and
reports the sum of (block cost - block bound): the gap not yet proven
unavoidable inside blocks. The rest of the global gap (incumbent - global
bound) can only come from plans that move houses across clean cuts, or from
the global bound being looser at those cuts.

With --exact MAX SECS, each gapped block of at most MAX houses is also run
through exact_dp (minimum trip count, since an extra trip costs about the
block's offset in the full road) asking for a plan one minute cheaper than the incumbent's
(SECS per block): "no plan" proves the block optimal, so the bound is loose
there; a plan is a real saving.

--dump PATH writes the blocks proven optimal, with their Round 7 bound and
whether a free trip count would beat the block locally, as santai fixtures.

usage: python block_split.py <levels-binary> <manifest> <plan.json> [K] [--exact MAX SECS] [--dump PATH]
"""
import json
import subprocess
import sys
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor


def main():
    binary, manifest, plan_path = sys.argv[1:4]
    k = sys.argv[4] if len(sys.argv) > 4 and not sys.argv[4].startswith("--") else "2048"
    exact_max, exact_secs = (int(sys.argv[sys.argv.index("--exact") + 1]), int(sys.argv[sys.argv.index("--exact") + 2])) \
        if "--exact" in sys.argv else (0, 0)
    s = open(manifest).read().strip()
    w = [2 if c == "C" else 5 * int(c) for c in s]
    n = len(w)
    plan = json.load(open(plan_path))
    cross = [0] * (n + 1)  # trips spanning cut c (between c-1 and c)
    for t in plan:
        cross[min(t) + 1] += 1
        cross[max(t) + 1] -= 1
    cuts, run = [0], 0
    for c in range(1, n):
        run += cross[c]
        if run == 0:
            cuts.append(c)
    cuts.append(n)
    owner = {}
    for t in plan:
        owner.setdefault(min(t), []).append(t)
    blocks = []
    for a, b in zip(cuts, cuts[1:]):
        trips = [t for i in range(a, b) for t in owner.get(i, [])]
        cost = sum(3 + max(t) - a + 1 for t in trips)
        blocks.append((a, b, cost))

    def bound(blk):
        a, b, _ = blk
        out = subprocess.run([binary, k, "4", "4"], input=f"{b - a}\n{' '.join(map(str, w[a:b]))}\n",
                             capture_output=True, text=True, check=True)
        return int(out.stdout)

    with ThreadPoolExecutor(10) as ex:
        lbs = list(ex.map(bound, blocks))
    for (a, b, _), lb in zip(blocks, lbs):
        trips = sum(1 for i in range(a, b) for t in owner.get(i, []))
        assert trips == -(-sum(w[a:b]) // 100), f"block {a}-{b - 1} uses more than its minimum trip count"
    slack = [(c - lb, a, b) for (a, b, c), lb in zip(blocks, lbs)]
    assert all(d >= 0 for d, *_ in slack)
    print(f"blocks {len(blocks)}  largest {max(b - a for a, b, _ in blocks)} houses")
    print(f"sum of block gaps above Round 7 block bounds (K={k}, 4/4): {sum(d for d, *_ in slack)}")
    print(f"blocks proven optimal: {sum(d == 0 for d, *_ in slack)}")
    for d, a, b in sorted(slack, reverse=True)[:10]:
        print(f"  houses {a}-{b - 1}: {d}")
    if not exact_max:
        return
    exe = Path(__file__).resolve().parents[2] / "target" / "release" / "exact_dp"
    cost = {(a, b): c for a, b, c in blocks}

    def decide(item):
        d, a, b = item
        ws = w[a:b]
        suf, travel = 0, 0
        for x in reversed(ws):
            suf += x
            travel += -(-suf // 100)
        lift = cost[(a, b)] - (3 * -(-sum(ws) // 100) + travel)
        hs = "".join("C" if x == 2 else str(x // 5) for x in ws)
        try:
            out = subprocess.run([exe, "--force", "--min-trips", "--ub", str(lift - 1), "--list", hs],
                                 capture_output=True, text=True, timeout=exact_secs)
        except subprocess.TimeoutExpired:
            return item, "timeout", None
        if out.returncode != 0:
            free = subprocess.run([exe, "--force", "--ub", str(lift - 1), "--list", hs],
                                  capture_output=True, text=True, timeout=exact_secs)
            return item, "optimal", free.returncode != 0
        return item, "improvable", json.loads(out.stdout)["opt"] - cost[(a, b)]

    todo = [x for x in slack if x[0] > 0 and x[2] - x[1] <= exact_max]
    with ThreadPoolExecutor(10) as ex:
        res = list(ex.map(decide, todo))
    for status in ("optimal", "improvable", "timeout"):
        sel = [r for r in res if r[1] == status]
        print(f"{status}: {len(sel)} blocks, Round 7 block gap {sum(r[0][0] for r in sel)}")
    for (d, a, b), status, delta in res:
        if status == "improvable":
            print(f"  IMPROVABLE houses {a}-{b - 1}: {delta} min")
    opt = [r for r in res if r[1] == "optimal"]
    print(f"optimal blocks also optimal with a free trip count: {sum(r[2] for r in opt)} of {len(opt)}")
    if "--dump" in sys.argv:
        rows = []
        for (d, a, b), _, free_opt in sorted(opt, key=lambda r: -r[0][0]):
            ws = w[a:b]
            rows.append({"houses_range": [a, b - 1], "houses": s[a:b], "weights": ws, "opt_local": cost[(a, b)] - 0,
                         "opt_is_block_cost": True, "free_trip_count_also_optimal": free_opt,
                         f"levels_K{k}_44": cost[(a, b)] - d, "shortfall": d,
                         "plan_local": [[i - a for i in t] for i in range(a, b) for t in owner.get(i, [])]})
        json.dump(rows, open(sys.argv[sys.argv.index("--dump") + 1], "w"), indent=0)


if __name__ == "__main__":
    main()
