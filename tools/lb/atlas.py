"""Offset-aware conditional gap atlas for clean-cut blocks of a plan (ticket 24).

A clean cut is one no trip of the plan crosses. For a block [a, b) between
clean cuts, the plan's trips inside it cost C = sum of 3 + farthest index + 1
(absolute indexes). levels_offset (santai Round 7 with offset a; not
independent) bounds every plan for exactly these houses at that offset, any
trip count. So C - bound is the block's conditional gap: how much any
re-packing *of this block's houses alone* could still save. It is not
additive into a global certificate: a global optimum may move houses across
the plan's cuts.

Selection: every block of at most SMALL houses whose standalone (offset 0)
Round 7 gap is positive, plus the TOP largest-standalone-gap blocks above SMALL.

usage: python atlas.py <levels_offset> <levels> <manifest> <plan.json> <out.json> [SMALL TOP]
"""
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor


def run(binary, ws, *args):
    out = subprocess.run([binary, "2048", "4", "4", *map(str, args)], input=f"{len(ws)}\n{' '.join(map(str, ws))}\n",
                         capture_output=True, text=True, check=True)
    return int(out.stdout)


def main():
    lev_off, lev, manifest, plan_path, out_path = sys.argv[1:6]
    small, top = (int(sys.argv[6]), int(sys.argv[7])) if len(sys.argv) > 7 else (200, 10)
    s = open(manifest).read().strip()
    w = [2 if c == "C" else 5 * int(c) for c in s]
    n = len(w)
    plan = json.load(open(plan_path))
    cross = [0] * (n + 1)
    for t in plan:
        cross[min(t) + 1] += 1
        cross[max(t) + 1] -= 1
    cuts, run_ = [0], 0
    for c in range(1, n):
        run_ += cross[c]
        if run_ == 0:
            cuts.append(c)
    cuts.append(n)
    by_min = {}
    for t in plan:
        by_min.setdefault(min(t), []).append(t)
    blocks = []
    for a, b in zip(cuts, cuts[1:]):
        trips = [t for i in range(a, b) for t in by_min.get(i, [])]
        blocks.append({"first": a, "last": b - 1, "houses": b - a, "trips": len(trips),
                       "min_trips": -(-sum(w[a:b]) // 100), "cost": sum(3 + max(t) + 1 for t in trips),
                       "local_cost": sum(3 + max(t) - a + 1 for t in trips)})

    def standalone(blk):
        return run(lev, w[blk["first"]:blk["last"] + 1])

    with ThreadPoolExecutor(10) as ex:
        for blk, lb in zip(blocks, ex.map(standalone, blocks)):
            blk["standalone_gap"] = blk["local_cost"] - lb
    chosen = [x for x in blocks if x["houses"] <= small and x["standalone_gap"] > 0]
    chosen += sorted((x for x in blocks if x["houses"] > small), key=lambda x: -x["standalone_gap"])[:top]

    def offset_bound(blk):
        return run(lev_off, w[blk["first"]:blk["last"] + 1], blk["first"])

    with ThreadPoolExecutor(10) as ex:
        for blk, lb in zip(chosen, ex.map(offset_bound, chosen)):
            blk["offset_bound"] = lb
            blk["conditional_gap"] = blk["cost"] - lb
            assert blk["conditional_gap"] >= 0, blk
    json.dump(chosen, open(out_path, "w"), indent=0)
    for label, sel in (("<= %d houses" % small, [x for x in chosen if x["houses"] <= small]),
                       ("> %d houses (top %d)" % (small, top), [x for x in chosen if x["houses"] > small])):
        print(f"{label}: {len(sel)} blocks, standalone gap {sum(x['standalone_gap'] for x in sel)}, "
              f"offset-aware conditional gap {sum(x['conditional_gap'] for x in sel)}, "
              f"closed to 0 on {sum(x['conditional_gap'] == 0 for x in sel)}")


if __name__ == "__main__":
    main()
