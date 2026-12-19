"""Re-pack groups of 2-3 neighbouring zero-straddle blocks exactly with CP-SAT,
to test whether moving houses across block edges ever helps.
Usage: merge_blocks.py <manifest> <plan> <out> <max_trips> <top> <time_limit>"""
import json, sys
sys.path.insert(0, str(__import__("pathlib").Path(__file__).resolve().parent))
from exact_window import (parse_manifest, find_zero_straddle_blocks, plan_score,
                          fluid_lb_subset, solve_pool_cpsat)
from pathlib import Path

manifest, plan_p, out_p = sys.argv[1], sys.argv[2], sys.argv[3]
max_trips, top, tl = int(sys.argv[4]), int(sys.argv[5]), float(sys.argv[6])
w = parse_manifest(Path(manifest))
plan = json.load(open(plan_p))
blocks = find_zero_straddle_blocks(plan)   # in road order
def gap(tids):
    picked = [plan[t] for t in tids]
    return plan_score(picked) - fluid_lb_subset(w, [h for t in picked for h in t])
bgap = [gap(b) for b in blocks]
groups = []
for i in range(len(blocks)):
    for k in (2, 3):
        if i + k > len(blocks): break
        tids = [t for b in blocks[i:i + k] for t in b]
        if len(tids) > max_trips: break
        g = gap(tids)
        # merged gap above the blocks' own gaps = slack that only crossing edges can use
        groups.append((g, sum(bgap[i:i + k]), i, k, tids))
groups.sort(key=lambda r: r[0], reverse=True)
print(f"{len(blocks)} blocks, {len(groups)} groups of 2-3 blocks with <= {max_trips} trips; trying top {top}", flush=True)
used, saved_total, improved, proven, replace = set(), 0, 0, 0, []
before = plan_score(plan)
for g, gsum, i, k, tids in groups[:top]:
    if used & set(range(i, i + k)): continue
    picked = [plan[t] for t in tids]
    houses = [h for t in picked for h in t]
    inc = plan_score(picked)
    r = solve_pool_cpsat(w, houses, incumbent_trips=picked, time_limit_s=tl, workers=8, strictly_improve=True)
    saved = inc - r.cost
    if r.status in ("OPTIMAL", "OPTIMAL_INCUMBENT") or r.cost == r.lower_bound: proven += 1
    tag = "IMPROVED" if saved > 0 else "no gain"
    print(f"  [{tag}] blocks {i}..{i+k-1} ({len(tids)}t) gap {g} (sum of block gaps {gsum}) saved {saved} rem_lb {r.cost - r.lower_bound} {r.status} {r.elapsed_s:.1f}s", flush=True)
    if saved > 0:
        assert sorted(h for t in r.trips for h in t) == sorted(houses)
        replace.append((tids, r.trips))
        saved_total += saved; improved += 1
    used |= set(range(i, i + k))
drop = {t for tids, _ in replace for t in tids}
plan = [t for j, t in enumerate(plan) if j not in drop] + [tr for _, trips in replace for tr in trips]
for t in plan: t.sort(reverse=True)
plan.sort(key=lambda t: t[0])
after = plan_score(plan)
assert after == before - saved_total
json.dump(plan, open(out_p, "w"), separators=(",", ":"))
print(f"Done: {before:,} -> {after:,} (saved {saved_total}) improved {improved}, proven optimal {proven} -> {out_p}", flush=True)
