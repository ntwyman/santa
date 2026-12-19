"""Global Lagrangian lower bound from per-block pattern-LP duals.
For any plan (each house in exactly one trip), with any house values pi:
  cost = sum(pi) + sum over trips (c_p - pi(p))  >=  sum(pi) + sum_j min(0, min over trips opened by j of (c_j - pi(p)))
because each house j opens at most one trip. The min over trips opened by j is a 0-1 knapsack over all houses closer than j."""
import json, sys, math, time
import numpy as np
from multiprocessing import Pool
_here = __import__("pathlib").Path(__file__).resolve().parent; sys.path.insert(0, str(_here.parent / "solvers")); sys.path.insert(0, str(_here))
from pathlib import Path
from exact_window import parse_manifest, find_zero_straddle_blocks, plan_score
from pattern_lp import pattern_lp

W = parse_manifest(Path(sys.argv[1])); PLAN = json.load(open(sys.argv[2]))

def block_duals(tids):
    picked = [PLAN[t] for t in tids]; houses = [h for t in picked for h in t]
    obj, it, hs, pi = pattern_lp(W, houses, picked, partition=True, max_iter=300)
    return obj, plan_score(picked), list(zip(hs, pi.tolist()))

if __name__ == "__main__":
    t0 = time.time()
    blocks = find_zero_straddle_blocks(PLAN)
    blocks.sort(key=len, reverse=True)  # big ones first for load balance
    n = len(W); pi = np.zeros(n); lp_sum = inc_sum = 0.0
    with Pool(10) as pool:
        for k, (obj, inc, pairs) in enumerate(pool.imap_unordered(block_duals, blocks, chunksize=1)):
            lp_sum += obj; inc_sum += inc
            for h, v in pairs: pi[h] = v
            if k % 50 == 0 or k < 10: print(f"  {k}/{len(blocks)} blocks, {time.time()-t0:.0f}s", flush=True)
    print(f"sum of block LPs {lp_sum:,.2f}  (plan {inc_sum:,.0f})  {time.time()-t0:.0f}s", flush=True)
    # global pricing over the whole road
    w = np.array(W, dtype=np.int64)
    dp = np.full(101, -np.inf); dp[0] = 0.0
    penalty = 0.0; violated = 0
    for j in range(n):
        cap = 100 - w[j]
        best = dp[:cap + 1].max() + pi[j]
        rc = (4 + j) - best
        if rc < 0:
            penalty += rc; violated += 1
        wj = int(w[j])
        dp[wj:] = np.maximum(dp[wj:], dp[:101 - wj] + pi[j])  # RHS is evaluated before assignment
    lb = pi.sum() + penalty
    fluid = 10_245_575_846
    print(f"sum(pi) {pi.sum():,.3f}  penalty {penalty:,.3f} over {violated} openers  ->  global LB {math.ceil(lb - 1e-6):,}")
    print(f"fluid LB {fluid:,}; improvement over fluid {math.ceil(lb - 1e-6) - fluid:,}; plan {inc_sum:,.0f}; {time.time()-t0:.0f}s")
