"""Long exact CP-SAT runs on chosen spots of a plan (ticket 21, outliers half).
Targets: 'blocks:I-J' (zero-straddle block indexes I..J inclusive, road order),
'houses:A-B' (all trips whose houses lie within A..B), 'hotspot:X:K' (K trips nearest
to house X by farthest house). Improvements are spliced in and written out.
Usage: long_runs.py <manifest> <plan> <out> <time_limit_s> <target> [<target> ...]"""
import json, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from exact_window import parse_manifest, find_zero_straddle_blocks, plan_score, fluid_lb_subset, solve_pool_cpsat

manifest, plan_p, out_p, tl = sys.argv[1], sys.argv[2], sys.argv[3], float(sys.argv[4])
w = parse_manifest(Path(manifest)); plan = json.load(open(plan_p))
blocks = find_zero_straddle_blocks(plan)
imax = [max(t) for t in plan]
def select(tgt):
    kind, _, arg = tgt.partition(":")
    if kind == "blocks":
        i, j = map(int, arg.split("-")); return [t for b in blocks[i:j + 1] for t in b]
    if kind == "houses":
        a, b = map(int, arg.split("-")); return [k for k, t in enumerate(plan) if min(t) >= a and max(t) <= b]
    if kind == "hotspot":
        x, k = map(int, arg.split(":")); order = sorted(range(len(plan)), key=lambda t: abs(imax[t] - x)); return sorted(order[:k])
    raise ValueError(tgt)
before = plan_score(plan); replace = []; used = set()
for tgt in sys.argv[5:]:
    tids = select(tgt)
    if used & set(tids):
        print(f"  skip {tgt}: overlaps an earlier target", flush=True); continue
    used |= set(tids)
    picked = [plan[t] for t in tids]; houses = [h for t in picked for h in t]
    inc = plan_score(picked); flb = fluid_lb_subset(w, houses)
    r = solve_pool_cpsat(w, houses, incumbent_trips=picked, time_limit_s=tl, workers=10, strictly_improve=True)
    saved = inc - r.cost
    print(f"  {tgt:<22} {len(tids):>3}t gap {inc - flb:>3}  saved {saved:>3}  unproven {r.cost - r.lower_bound:>3}  {r.status} {r.elapsed_s:.0f}s", flush=True)
    if saved > 0:
        assert sorted(h for t in r.trips for h in t) == sorted(houses)
        replace.append((tids, r.trips))
drop = {t for tids, _ in replace for t in tids}
plan = [t for k, t in enumerate(plan) if k not in drop] + [tr for _, trips in replace for tr in trips]
for t in plan: t.sort(reverse=True)
plan.sort(key=lambda t: t[0])
after = plan_score(plan)
json.dump(plan, open(out_p, "w"), separators=(",", ":"))
print(f"Done: {before:,} -> {after:,} (saved {before - after}) -> {out_p}", flush=True)
