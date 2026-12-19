"""Pattern (Gilmore-Gomory) LP lower bound for one set of houses, by column generation.
Columns are trips: an opener j plus houses closer than j, total <= 100 lbs; cost 3 + (j + 1).
Rows: each house covered at least once. Pricing: per opener, a 0-1 knapsack over closer houses."""
import numpy as np, highspy

def pattern_lp(weights, houses, init_trips, max_iter=2000, tol=1e-9, partition=False):
    hs = sorted(houses); m = len(hs); pos = {h: i for i, h in enumerate(hs)}
    W = np.array([weights[h] for h in hs], dtype=np.int64)
    cost = np.array([4 + h for h in hs], dtype=np.float64)
    h = highspy.Highs(); h.setOptionValue("output_flag", False)
    inf = highspy.kHighsInf
    for _ in range(m):
        h.addRow(1.0, 1.0 if partition else inf, 0, np.array([], dtype=np.int32), np.array([], dtype=np.float64))
    def add(cols_pos):
        op = max(cols_pos)
        idx = np.array(sorted(cols_pos), dtype=np.int32)
        h.addCol(float(cost[op]), 0.0, inf, len(idx), idx, np.ones(len(idx)))
    seen = set()
    for t in init_trips:
        key = tuple(sorted(pos[x] for x in t)); seen.add(key); add(key)
    for it in range(max_iter):
        h.run()
        sol = h.getSolution(); pi = np.array(sol.row_dual)
        obj = h.getInfo().objective_function_value
        # pricing: for each opener j, max sum pi over subset of 0..j-1 with weight <= 100 - W[j]
        best_rc, new = 0.0, []
        dp = np.full(101, -np.inf); dp[0] = 0.0
        take = []  # store dp snapshots for reconstruction
        snaps = [dp.copy()]
        for j in range(m):
            cap = 100 - W[j]
            val = dp[:cap + 1].max() + pi[j]
            rc = cost[j] - val
            if rc < -tol:
                # reconstruct subset from snapshots
                c = int(np.argmax(dp[:cap + 1])); S = [j]; k = j
                while c > 0 and k > 0:
                    k -= 1
                    prev = snaps[k]
                    if prev[c] == snaps[k + 1][c]:
                        continue
                    S.append(k); c -= int(W[k])
                key = tuple(sorted(S))
                if key not in seen:
                    new.append((rc, key))
            # add item j to dp
            nd = dp.copy(); wj = int(W[j])
            nd[wj:] = np.maximum(dp[wj:], dp[:101 - wj] + pi[j])
            dp = nd; snaps.append(dp.copy())
        if not new:
            return (obj, it, hs, pi) if partition else (obj, it)
        new.sort()
        for rc, key in new[:max(10, m // 4)]:
            seen.add(key); add(key)
    if partition:  # not converged: return the last duals; any duals give a valid Lagrangian bound
        h.run(); sol = h.getSolution()
        return h.getInfo().objective_function_value, max_iter, hs, np.array(sol.row_dual)
    raise RuntimeError(f'column generation did not converge in {max_iter} iterations')
