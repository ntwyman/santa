#!/usr/bin/env python3
"""Symmetry-free opener-indexed exact MILP / CP-SAT solver for Santa's Challenge.

Formulation (no trip-slot symmetry, no big-M):
  For a pool of houses H (sorted ascending by original road index):
    - Binary x[i, j] for i <= j: house i rides on the trip whose farthest house is j.
    - y[j] = x[j, j]: house j opens a trip, costing LOAD_MINUTES + (idx[j] + 1).
    - Minimize sum_j (3 + idx[j] + 1) * y[j]
    - Coverage:  sum_{j >= i} x[i, j] == 1                     for all i
    - Capacity:  sum_{i <= j} w[i] * x[i, j] <= 100 * y[j]     for all j
    - Linking:   x[i, j] <= y[j]                               for all i < j
    - Exact-pool tightenings when total weight W is a multiple of 100 and
      incumbent uses K = W / 100 trips (zero slack):
        * sum_{i <= j} w[i] * x[i, j] == 100 * y[j]
        * sum_j y[j] == K
        * sum_{i <= j, w[i] == 2} x[i, j] == 5 * c5[j]  (coal multiple-of-5 cut!)

Subcommands:
  self-test   Verify exactness against brute-force OPT on tiny manifests.
  slice-opt   Measure closable headroom on real slices / wide windows of a plan.
  repack      Polish hotspot, wide, or straddling-cut windows of an existing plan.
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from dataclasses import dataclass
from pathlib import Path

CAPACITY = 100
LOAD_MINUTES = 3


def parse_manifest(path: Path) -> list[int]:
    s = path.read_text().strip()
    out: list[int] = []
    for i, ch in enumerate(s):
        if "1" <= ch <= "9":
            out.append(5 * (ord(ch) - ord("0")))
        elif ch == "C":
            out.append(2)
        else:
            raise ValueError(f"invalid char {ch!r} at {i}")
    return out


def trip_cost(trip: list[int]) -> int:
    return LOAD_MINUTES + max(trip) + 1


def plan_score(plan: list[list[int]]) -> int:
    return sum(trip_cost(t) for t in plan)


def fluid_lb_subset(weights: list[int], houses: list[int]) -> int:
    """Fluid LB on an arbitrary subset of road house indexes (exact relative to road positions)."""
    # For a subset of road positions, each trip with max index m pays (3 + m + 1).
    # Writing m + 1 = sum_{x=0..m} 1 = (h_0 + 1) + sum_{k=1..r} (h_k - h_{k-1}):
    # at least ceil(W(>= h_k)/100) trips reach h_k!
    hs = sorted(houses)
    if not hs:
        return 0
    suffix = 0
    dist = 0
    prev_pos = 0
    # Compute suffix weights from farthest down, then sum step differences.
    suf = [0] * len(hs)
    for k in range(len(hs) - 1, -1, -1):
        suffix += weights[hs[k]]
        suf[k] = suffix
    for k, h in enumerate(hs):
        step = (h + 1) if k == 0 else (h - hs[k - 1])
        dist += step * ((suf[k] + CAPACITY - 1) // CAPACITY)
    min_trips = (suf[0] + CAPACITY - 1) // CAPACITY
    return LOAD_MINUTES * min_trips + dist


@dataclass
class SolveResult:
    trips: list[list[int]]
    cost: int
    lower_bound: int
    status: str
    elapsed_s: float


def weight_span_limit(w: int, profile: str) -> int:
    """Per-weight max house-index span (j - i) for primal search on large blocks."""
    if profile == "standard":
        if w >= 35:
            return 24
        if w >= 20:
            return 42
        if w >= 5:
            return 70
        return 160
    if profile == "tight":
        if w >= 35:
            return 16
        if w >= 20:
            return 30
        if w >= 5:
            return 50
        return 120
    if profile == "wide":
        if w >= 35:
            return 32
        if w >= 20:
            return 55
        if w >= 5:
            return 90
        return 200
    raise ValueError(f"unknown weight-span profile: {profile}")


def solve_pool_cpsat(
    weights: list[int],
    houses: list[int],
    incumbent_trips: list[list[int]] | None = None,
    time_limit_s: float = 10.0,
    workers: int = 8,
    max_pos_span: int | None = None,
    weight_spans: str | None = None,
    strictly_improve: bool = False,
) -> SolveResult:
    from ortools.sat.python import cp_model

    t0 = time.perf_counter()
    hs = sorted(houses)
    m = len(hs)
    if m == 0:
        return SolveResult([], 0, 0, "OPTIMAL", 0.0)

    pos_of = {h: idx for idx, h in enumerate(hs)}
    ws = [weights[h] for h in hs]
    total_w = sum(ws)
    min_trips = (total_w + CAPACITY - 1) // CAPACITY
    zero_slack = (total_w % CAPACITY == 0) and (
        incumbent_trips is None or len(incumbent_trips) == min_trips
    )

    inc_cost = plan_score(incumbent_trips) if incumbent_trips is not None else None
    inc_pairs: set[tuple[int, int]] = set()
    if incumbent_trips is not None:
        for tr in incumbent_trips:
            op = pos_of[max(tr)]
            for h in tr:
                inc_pairs.add((pos_of[h], op))

    model = cp_model.CpModel()
    # Create variables x[i, j] for allowed pairs i <= j.
    x: dict[tuple[int, int], cp_model.IntVar] = {}
    by_house: list[list[cp_model.IntVar]] = [[] for _ in range(m)]
    by_opener: list[list[tuple[int, cp_model.IntVar]]] = [[] for _ in range(m)]

    for i in range(m):
        w_lim = weight_span_limit(ws[i], weight_spans) if weight_spans is not None else None
        for j in range(i, m):
            if (i, j) not in inc_pairs:
                if max_pos_span is not None and (j - i) > max_pos_span:
                    continue
                if w_lim is not None and (j - i) > w_lim:
                    continue
            v = model.NewBoolVar(f"x_{i}_{j}")
            x[(i, j)] = v
            by_house[i].append(v)
            by_opener[j].append((i, v))

    y = [x[(j, j)] for j in range(m)]

    # 1. Full coverage: each house assigned to exactly one opener.
    for i in range(m):
        model.Add(sum(by_house[i]) == 1)

    # 2. Capacity + linking + exact-pool coal-mod-5 cut.
    pref_w = 0
    pref_coals = 0
    for j in range(m):
        pref_w += ws[j]
        if ws[j] == 2:
            pref_coals += 1
        yj = y[j]
        if zero_slack and (pref_w < CAPACITY or (ws[j] == 2 and pref_coals < 5)):
            model.Add(yj == 0)
        load_terms = [ws[i] * v for i, v in by_opener[j]]
        if zero_slack:
            model.Add(sum(load_terms) == CAPACITY * yj)
            coal_vars = [v for i, v in by_opener[j] if ws[i] == 2]
            if coal_vars:
                c5 = model.NewIntVar(0, min(len(coal_vars) // 5, CAPACITY // 10), f"c5_{j}")
                model.Add(sum(coal_vars) == 5 * c5)
        else:
            model.Add(sum(load_terms) <= CAPACITY * yj)

        for i, v in by_opener[j]:
            if i != j:
                model.Add(v <= yj)

    # Farthest house in the pool has no j > m - 1 to ride on, so it must open a trip.
    model.Add(y[m - 1] == 1)

    # 3. Minimum trips & suffix fluid-LB cuts (strengthens root LP/propagation!).
    if zero_slack:
        model.Add(sum(y) == min_trips)
    else:
        model.Add(sum(y) >= min_trips)

    suffix_w = 0
    for k in range(m - 1, 0, -1):
        suffix_w += ws[k]
        req = (suffix_w + CAPACITY - 1) // CAPACITY
        if req > 1:
            model.Add(sum(y[k:]) >= req)

    # 4. Objective (shift out constant base offset in zero-slack mode for tight scaling!).
    if zero_slack:
        base_const = min_trips * (LOAD_MINUTES + hs[0] + 1)
        obj_expr = sum((hs[j] - hs[0]) * y[j] for j in range(m))
    else:
        base_const = 0
        obj_expr = sum((LOAD_MINUTES + hs[j] + 1) * y[j] for j in range(m))
    if inc_cost is not None:
        inc_shifted = inc_cost - base_const
        if strictly_improve:
            model.Add(obj_expr <= inc_shifted - 1)
        else:
            model.Add(obj_expr <= inc_shifted)
            # Warm-start hint with incumbent trips.
            for (i, j), v in x.items():
                model.AddHint(v, 1 if (i, j) in inc_pairs else 0)

    model.Minimize(obj_expr)

    solver = cp_model.CpSolver()
    solver.parameters.max_time_in_seconds = time_limit_s
    solver.parameters.num_search_workers = workers
    solver.parameters.random_seed = 42

    st = solver.Solve(model)
    elapsed = time.perf_counter() - t0
    st_name = solver.StatusName(st)

    lb = base_const + int(round(solver.BestObjectiveBound()))
    if st in (cp_model.OPTIMAL, cp_model.FEASIBLE):
        out_trips: list[list[int]] = []
        for j in range(m):
            if solver.Value(y[j]) == 1:
                tr = [hs[i] for i, v in by_opener[j] if solver.Value(v) == 1]
                tr.sort(reverse=True)
                out_trips.append(tr)
        out_trips.sort(key=lambda t: t[0])
        cost = plan_score(out_trips)
        return SolveResult(out_trips, cost, min(lb, cost), st_name, elapsed)

    # Infeasible (e.g. strictly_improve proved incumbent optimal!) or timeout without feasible.
    if incumbent_trips is not None:
        proven_lb = inc_cost if (strictly_improve and st == cp_model.INFEASIBLE) else min(lb, inc_cost)
        return SolveResult(
            [sorted(t, reverse=True) for t in incumbent_trips],
            inc_cost,
            proven_lb,
            "OPTIMAL_INCUMBENT" if (strictly_improve and st == cp_model.INFEASIBLE) else st_name,
            elapsed,
        )
    return SolveResult([], 0, lb, st_name, elapsed)


def solve_pool_highs(
    weights: list[int],
    houses: list[int],
    incumbent_trips: list[list[int]] | None = None,
    time_limit_s: float = 10.0,
    workers: int = 8,
    max_pos_span: int | None = None,
    weight_spans: str | None = None,
) -> SolveResult:
    import highspy

    t0 = time.perf_counter()
    hs = sorted(houses)
    m = len(hs)
    if m == 0:
        return SolveResult([], 0, 0, "OPTIMAL", 0.0)

    pos_of = {h: idx for idx, h in enumerate(hs)}
    ws = [weights[h] for h in hs]
    total_w = sum(ws)
    min_trips = (total_w + CAPACITY - 1) // CAPACITY
    zero_slack = (total_w % CAPACITY == 0) and (
        incumbent_trips is None or len(incumbent_trips) == min_trips
    )
    inc_cost = plan_score(incumbent_trips) if incumbent_trips is not None else None
    inc_pairs: set[tuple[int, int]] = set()
    if incumbent_trips is not None:
        for tr in incumbent_trips:
            op = pos_of[max(tr)]
            for h in tr:
                inc_pairs.add((pos_of[h], op))

    h = highspy.Highs()
    h.setOptionValue("output_flag", False)
    h.setOptionValue("time_limit", float(time_limit_s))
    h.setOptionValue("threads", int(workers))

    base_const = min_trips * (LOAD_MINUTES + hs[0] + 1) if zero_slack else 0
    x_idx: dict[tuple[int, int], int] = {}
    by_house: list[list[int]] = [[] for _ in range(m)]
    by_opener: list[list[tuple[int, int]]] = [[] for _ in range(m)]

    for i in range(m):
        w_lim = weight_span_limit(ws[i], weight_spans) if weight_spans is not None else None
        for j in range(i, m):
            if (i, j) not in inc_pairs:
                if max_pos_span is not None and (j - i) > max_pos_span:
                    continue
                if w_lim is not None and (j - i) > w_lim:
                    continue
            if i == j:
                cost = float(hs[j] - hs[0]) if zero_slack else float(LOAD_MINUTES + hs[j] + 1)
            else:
                cost = 0.0
            col = h.getNumCol()
            h.addVar(0.0, 1.0)
            h.changeColCost(col, cost)
            h.changeColIntegrality(col, highspy.HighsVarType.kInteger)
            x_idx[(i, j)] = col
            by_house[i].append(col)
            by_opener[j].append((i, col))

    y_idx = [x_idx[(j, j)] for j in range(m)]
    # Farthest house must open a trip.
    h.changeColBounds(y_idx[m - 1], 1.0, 1.0)

    # Coverage
    for i in range(m):
        cols = by_house[i]
        h.addRow(1.0, 1.0, len(cols), cols, [1.0] * len(cols))

    # Capacity + linking + coal-mod-5 + exact opener eliminations
    pref_w = 0
    pref_coals = 0
    for j in range(m):
        pref_w += ws[j]
        if ws[j] == 2:
            pref_coals += 1
        yj = y_idx[j]
        if zero_slack and (pref_w < CAPACITY or (ws[j] == 2 and pref_coals < 5)):
            h.changeColBounds(yj, 0.0, 0.0)
        cols = []
        vals = []
        for i, c in by_opener[j]:
            cols.append(c)
            vals.append(float(ws[i] - CAPACITY) if i == j else float(ws[i]))
        if zero_slack:
            h.addRow(0.0, 0.0, len(cols), cols, vals)
            coal_cols = [c for i, c in by_opener[j] if ws[i] == 2]
            if coal_cols:
                c5_col = h.getNumCol()
                h.addVar(0.0, float(min(len(coal_cols) // 5, CAPACITY // 10)))
                h.changeColIntegrality(c5_col, highspy.HighsVarType.kInteger)
                h.addRow(0.0, 0.0, len(coal_cols) + 1, coal_cols + [c5_col], [1.0] * len(coal_cols) + [-5.0])
        else:
            h.addRow(-highspy.kHighsInf, 0.0, len(cols), cols, vals)

        for i, c in by_opener[j]:
            if i != j:
                h.addRow(-highspy.kHighsInf, 0.0, 2, [c, yj], [1.0, -1.0])

    # Suffix trip count cuts
    if zero_slack:
        h.addRow(float(min_trips), float(min_trips), m, y_idx, [1.0] * m)
    else:
        h.addRow(float(min_trips), highspy.kHighsInf, m, y_idx, [1.0] * m)

    suffix_w = 0
    for k in range(m - 1, 0, -1):
        suffix_w += ws[k]
        req = (suffix_w + CAPACITY - 1) // CAPACITY
        if req > 1:
            sub = y_idx[k:]
            h.addRow(float(req), highspy.kHighsInf, len(sub), sub, [1.0] * len(sub))

    h.run()
    elapsed = time.perf_counter() - t0
    info = h.getInfo()
    st_name = h.modelStatusToString(h.getModelStatus())
    lb = (base_const + int(round(info.mip_dual_bound))) if info.mip_dual_bound > -1e20 else 0

    sol = h.getSolution().col_value
    if sol and info.primal_solution_status == highspy.SolutionStatus.kSolutionStatusFeasible:
        out_trips: list[list[int]] = []
        for j in range(m):
            if sol[y_idx[j]] > 0.5:
                tr = [hs[i] for i, c in by_opener[j] if sol[c] > 0.5]
                tr.sort(reverse=True)
                out_trips.append(tr)
        out_trips.sort(key=lambda t: t[0])
        cost = plan_score(out_trips)
        if inc_cost is None or cost <= inc_cost:
            return SolveResult(out_trips, cost, min(lb, cost), st_name, elapsed)

    if incumbent_trips is not None:
        return SolveResult(
            [sorted(t, reverse=True) for t in incumbent_trips],
            inc_cost,
            min(lb, inc_cost),
            st_name,
            elapsed,
        )
    return SolveResult([], 0, lb, st_name, elapsed)


def brute_force_opt(weights: list[int]) -> int:
    """Exact subset DP for tiny manifests (n <= 12) used in self-test."""
    n = len(weights)
    full = (1 << n) - 1
    valid_trips: list[tuple[int, int]] = []
    for mask in range(1, 1 << n):
        w = 0
        hi = 0
        for i in range(n):
            if mask & (1 << i):
                w += weights[i]
                hi = i
        if w <= CAPACITY:
            valid_trips.append((mask, LOAD_MINUTES + hi + 1))

    dp = [10**9] * (1 << n)
    dp[0] = 0
    for mask in range(1, 1 << n):
        # Force highest set bit to break symmetry.
        hi_bit = 1 << (mask.bit_length() - 1)
        best = 10**9
        sub = mask
        while sub:
            if sub & hi_bit:
                w = sum(weights[i] for i in range(n) if sub & (1 << i))
                if w <= CAPACITY:
                    cand = dp[mask ^ sub] + LOAD_MINUTES + (mask.bit_length())
                    if cand < best:
                        best = cand
            sub = (sub - 1) & mask
        dp[mask] = best
    return dp[full]


def cmd_self_test(_args: argparse.Namespace) -> int:
    cases = ["21C441C", "99999", "77777", "98C76C54C3", "9C897C6C87"]
    for s in cases:
        ws = [2 if c == "C" else 5 * int(c) for c in s]
        bf = brute_force_opt(ws)
        hs = list(range(len(ws)))
        r_cp = solve_pool_cpsat(ws, hs, time_limit_s=5.0, workers=4)
        r_hi = solve_pool_highs(ws, hs, time_limit_s=5.0)
        assert r_cp.cost == bf, f"CP-SAT mismatch on {s}: got {r_cp.cost}, want {bf}"
        assert r_hi.cost == bf, f"HiGHS mismatch on {s}: got {r_hi.cost}, want {bf}"
        print(f"  [PASS] {s:>12}  OPT={bf}  cpsat={r_cp.cost} ({r_cp.status})  highs={r_hi.cost} ({r_hi.status})")
    print("All exact_window self-tests passed!")
    return 0


def compute_excess(weights: list[int], plan: list[list[int]]) -> list[int]:
    n = len(weights)
    at_max = [0] * n
    for t in plan:
        at_max[max(t)] += 1
    ex = [0] * n
    sw = 0
    st = 0
    for x in range(n - 1, -1, -1):
        sw += weights[x]
        st += at_max[x]
        ex[x] = st - (sw + CAPACITY - 1) // CAPACITY
    return ex


def find_zero_straddle_blocks(plan: list[list[int]]) -> list[list[int]]:
    """Return list of trip-index lists for every exact zero-straddle block in `plan`."""
    n_trips = len(plan)
    order = sorted(range(n_trips), key=lambda tid: max(plan[tid]))
    suf_min = [10**12] * (n_trips + 1)
    for i in range(n_trips - 1, -1, -1):
        suf_min[i] = min(suf_min[i + 1], min(plan[order[i]]))
    blocks: list[list[int]] = []
    start = 0
    pref_max = -1
    for i in range(n_trips):
        pref_max = max(pref_max, max(plan[order[i]]))
        if i + 1 == n_trips or pref_max < suf_min[i + 1]:
            blocks.append(order[start : i + 1])
            start = i + 1
    return blocks


def select_windows(
    weights: list[int],
    plan: list[list[int]],
    mode: str,
    window_trips: int,
    top_k: int,
    min_trips: int = 10,
    max_trips: int = 45,
    block_sort: str = "gap",
) -> list[tuple[str, list[int]]]:
    """Return list of (label, trip_indices) sorted by priority."""
    n_trips = len(plan)
    imaxes = [max(t) for t in plan]
    imins = [min(t) for t in plan]
    order = sorted(range(n_trips), key=lambda tid: imaxes[tid])
    pos_in_order = {tid: idx for idx, tid in enumerate(order)}

    ex = compute_excess(weights, plan)
    # Find hotspot centers (highest excess positions, well-separated).
    peaks: list[tuple[int, int]] = []
    in_run = False
    start = 0
    best_x = 0
    best_e = 0
    acc = 0
    for x, e in enumerate(ex):
        if e >= 2:
            if not in_run:
                in_run = True
                start = x
                best_x = x
                best_e = e
                acc = e
            else:
                acc += e
                if e > best_e:
                    best_e = e
                    best_x = x
        elif in_run:
            peaks.append((acc, best_x))
            in_run = False
    if in_run:
        peaks.append((acc, best_x))
    peaks.sort(reverse=True)

    windows: list[tuple[str, list[int]]] = []
    used_centers: list[int] = []

    if mode == "hotspots":
        # Wide consecutive-i_max windows centered on top excess hotspots.
        for acc, cx in peaks:
            if len(windows) >= top_k:
                break
            if any(abs(cx - u) < window_trips * 4 for u in used_centers):
                continue
            # Find trip in `order` with i_max closest to cx.
            lo, hi = 0, n_trips - 1
            while lo < hi:
                mid = (lo + hi) // 2
                if imaxes[order[mid]] < cx:
                    lo = mid + 1
                else:
                    hi = mid
            start_o = max(0, min(n_trips - window_trips, lo - window_trips // 2))
            tids = order[start_o : start_o + window_trips]
            windows.append((f"hotspot@{cx}(ex={acc})", tids))
            used_centers.append(cx)

    elif mode == "straddle":
        # Non-consecutive straddling-cut windows: all trips spanning cx (i_min <= cx <= i_max)
        # plus nearest flanking trips up to window_trips!
        # Build quick spatial list of trips by i_max for fast lookup.
        for acc, cx in peaks:
            if len(windows) >= top_k:
                break
            if any(abs(cx - u) < 60 for u in used_centers):
                continue
            straddlers = [tid for tid in range(n_trips) if imins[tid] <= cx <= imaxes[tid]]
            # Sort straddlers by proximity to cx, keep at most window_trips.
            straddlers.sort(key=lambda tid: abs((imins[tid] + imaxes[tid]) // 2 - cx))
            chosen = list(straddlers[:window_trips])
            chosen_set = set(chosen)
            if len(chosen) < window_trips:
                # Pad with trips closest in i_max to cx or to straddlers' i_min.
                lo, hi = 0, n_trips - 1
                while lo < hi:
                    mid = (lo + hi) // 2
                    if imaxes[order[mid]] < cx:
                        lo = mid + 1
                    else:
                        hi = mid
                radius = 1
                while len(chosen) < window_trips and radius < n_trips:
                    for cand_o in (lo - radius, lo + radius):
                        if 0 <= cand_o < n_trips:
                            tid = order[cand_o]
                            if tid not in chosen_set:
                                chosen.append(tid)
                                chosen_set.add(tid)
                                if len(chosen) >= window_trips:
                                    break
                    radius += 1
            windows.append((f"straddle@{cx}(ex={acc},span_cnt={len(straddlers)})", chosen))
            used_centers.append(cx)

    elif mode == "long-span":
        # Pick trips with the largest i_max - i_min span and pair each with
        # trips near its i_min AND trips near its i_max (bridging 60..240 houses!).
        by_span = sorted(range(n_trips), key=lambda tid: imaxes[tid] - imins[tid], reverse=True)
        half = max(2, (window_trips - 1) // 2)
        for tid in by_span:
            if len(windows) >= top_k:
                break
            hi_x = imaxes[tid]
            lo_x = imins[tid]
            if any(abs(hi_x - u) < 80 for u in used_centers):
                continue
            chosen = [tid]
            chosen_set = {tid}
            for target_x, quota in ((lo_x, half), (hi_x, window_trips - 1 - half)):
                lo, hi = 0, n_trips - 1
                while lo < hi:
                    mid = (lo + hi) // 2
                    if imaxes[order[mid]] < target_x:
                        lo = mid + 1
                    else:
                        hi = mid
                added = 0
                radius = 0
                while added < quota and radius < n_trips:
                    for cand_o in ((lo,) if radius == 0 else (lo - radius, lo + radius)):
                        if 0 <= cand_o < n_trips:
                            ct = order[cand_o]
                            if ct not in chosen_set:
                                chosen.append(ct)
                                chosen_set.add(ct)
                                added += 1
                                if added >= quota:
                                    break
                    radius += 1
            windows.append((f"bridge[{lo_x}..{hi_x}](span={hi_x - lo_x})", chosen))
            used_centers.append(hi_x)
    elif mode == "blocks":
        blocks = find_zero_straddle_blocks(plan)
        cands: list[tuple[int, int, int, int, list[int]]] = []
        for tids in blocks:
            nt = len(tids)
            if nt < min_trips or nt > max_trips:
                continue
            picked = [plan[tid] for tid in tids]
            houses = [h for t in picked for h in t]
            inc = plan_score(picked)
            flb = fluid_lb_subset(weights, houses)
            gap = inc - flb
            if gap <= 0:
                continue
            lo_x = min(houses)
            hi_x = max(houses)
            cands.append((gap, nt, lo_x, hi_x, tids))
        if block_sort == "gap":
            cands.sort(key=lambda r: (r[0], r[1]), reverse=True)
        elif block_sort == "size":
            cands.sort(key=lambda r: (r[1], r[0]), reverse=True)
        elif block_sort == "sample":
            # Deterministic evenly spaced sample across gap-sorted blocks.
            cands.sort(key=lambda r: (r[0], r[1]), reverse=True)
            if len(cands) > top_k and top_k > 0:
                step = len(cands) / top_k
                cands = [cands[int(i * step)] for i in range(top_k)]
        for gap, nt, lo_x, hi_x, tids in cands[:top_k]:
            windows.append((f"block[{lo_x}..{hi_x}]({nt}t,g={gap})", tids))
    else:
        raise ValueError(f"unknown mode {mode}")

    return windows


def cmd_slice_opt(args: argparse.Namespace) -> int:
    weights = parse_manifest(args.manifest)
    plan = json.loads(args.plan.read_text())
    windows = select_windows(
        weights,
        plan,
        args.mode,
        args.trips,
        args.slices,
        min_trips=args.min_trips,
        max_trips=args.max_trips,
        block_sort=args.block_sort,
    )

    total_inc = 0
    total_opt = 0
    total_lb = 0
    total_fluid = 0
    proven_opt = 0
    print(
        f"Probing {len(windows)} {args.mode} windows "
        f"(trips={args.trips}, block_range={args.min_trips}..{args.max_trips}, "
        f"limit={args.time_limit}s, solver={args.solver}, strictly_improve={args.strictly_improve}):",
        flush=True,
    )
    for label, tids in windows:
        picked = [plan[tid] for tid in tids]
        houses = [h for t in picked for h in t]
        inc = plan_score(picked)
        flb = fluid_lb_subset(weights, houses)
        if args.solver == "cpsat":
            res = solve_pool_cpsat(
                weights,
                houses,
                incumbent_trips=picked,
                time_limit_s=args.time_limit,
                workers=args.workers,
                max_pos_span=args.max_span,
                weight_spans=args.weight_spans,
                strictly_improve=args.strictly_improve,
            )
        else:
            res = solve_pool_highs(
                weights,
                houses,
                incumbent_trips=picked,
                time_limit_s=args.time_limit,
                workers=args.workers,
                max_pos_span=args.max_span,
                weight_spans=args.weight_spans,
            )
        saved = inc - res.cost
        rem_to_lb = res.cost - res.lower_bound
        inc_gap = inc - flb
        if res.status in ("OPTIMAL", "OPTIMAL_INCUMBENT") or rem_to_lb == 0:
            proven_opt += 1
        total_inc += inc
        total_opt += res.cost
        total_lb += res.lower_bound
        total_fluid += flb
        print(
            f"  {label:<36} houses={len(houses):>3}  inc_gap_fluid={inc_gap:>3}  "
            f"saved={saved:>3}  rem_to_mip_lb={rem_to_lb:>3}  status={res.status:<17} ({res.elapsed_s:.2f}s)",
            flush=True,
        )
    print(
        f"TOTAL across {len(windows)} windows ({proven_opt}/{len(windows)} proven OPT): "
        f"inc_gap_fluid={total_inc - total_fluid:,}  saved={total_inc - total_opt:,}  "
        f"max_remaining_gap_to_mip_lb={total_opt - total_lb:,}",
        flush=True,
    )
    return 0


def cmd_repack(args: argparse.Namespace) -> int:
    weights = parse_manifest(args.manifest)
    plan: list[list[int]] = json.loads(args.in_plan.read_text())
    before = plan_score(plan)
    windows = select_windows(
        weights,
        plan,
        args.mode,
        args.trips,
        args.top,
        min_trips=args.min_trips,
        max_trips=args.max_trips,
        block_sort=args.block_sort,
    )

    total_saved = 0
    improved_cnt = 0
    proven_opt = 0
    touched: set[int] = set()
    for label, tids in windows:
        if any(tid in touched for tid in tids):
            continue
        picked = [plan[tid] for tid in tids]
        houses = [h for t in picked for h in t]
        inc = plan_score(picked)
        if args.solver == "cpsat":
            res = solve_pool_cpsat(
                weights,
                houses,
                incumbent_trips=picked,
                time_limit_s=args.time_limit,
                workers=args.workers,
                max_pos_span=args.max_span,
                weight_spans=args.weight_spans,
                strictly_improve=args.strictly_improve,
            )
        else:
            res = solve_pool_highs(
                weights,
                houses,
                incumbent_trips=picked,
                time_limit_s=args.time_limit,
                workers=args.workers,
                max_pos_span=args.max_span,
                weight_spans=args.weight_spans,
            )
        saved = inc - res.cost
        if res.status in ("OPTIMAL", "OPTIMAL_INCUMBENT") or res.cost == res.lower_bound:
            proven_opt += 1
        if saved > 0:
            # Verify exact house preservation before accepting.
            new_houses = sorted(h for t in res.trips for h in t)
            if new_houses != sorted(houses):
                raise RuntimeError(f"house mismatch in {label}")
            if len(res.trips) == len(tids):
                for tid, tr in zip(tids, res.trips):
                    plan[tid] = tr
                touched.update(tids)
            else:
                # Rebuild plan cleanly if trip count changed.
                tset = set(tids)
                plan = [t for i, t in enumerate(plan) if i not in tset] + res.trips
                touched.clear()
            total_saved += saved
            improved_cnt += 1
            print(f"  [IMPROVED] {label:<36} saved={saved:>3} min  ({res.status}, {res.elapsed_s:.2f}s)", flush=True)
        else:
            print(f"  [no gain ] {label:<36} rem_lb={res.cost - res.lower_bound:>3}  status={res.status} ({res.elapsed_s:.2f}s)", flush=True)

    # Enforce ADR-0001: descending within every trip, farthest trip last.
    for t in plan:
        t.sort(reverse=True)
    plan.sort(key=lambda t: t[0])
    after = plan_score(plan)
    assert after == before - total_saved, f"score accounting mismatch: {before} -> {after} vs {total_saved}"

    args.out_plan.parent.mkdir(parents=True, exist_ok=True)
    args.out_plan.write_text(json.dumps(plan, separators=(",", ":")))
    print(
        f"Done: before={before:,}  after={after:,}  saved={total_saved:,} min "
        f"across {improved_cnt}/{len(windows)} windows ({proven_opt} proven OPT) -> {args.out_plan}",
        flush=True,
    )
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="Opener-indexed exact MILP/CP-SAT window solver.")
    sub = ap.add_subparsers(dest="cmd", required=True)

    sub.add_parser("self-test", help="Run exactness checks against brute-force OPT.")

    sp = sub.add_parser("slice-opt", help="Measure closable headroom on real windows of a plan.")
    sp.add_argument("--manifest", type=Path, default=Path("docs/santas_list.txt"))
    sp.add_argument("--plan", type=Path, default=Path("nick_twyman_solution.json"))
    sp.add_argument("--mode", choices=["hotspots", "straddle", "long-span", "blocks"], default="hotspots")
    sp.add_argument("--trips", type=int, default=30)
    sp.add_argument("--min-trips", type=int, default=20)
    sp.add_argument("--max-trips", type=int, default=45)
    sp.add_argument("--block-sort", choices=["gap", "size", "sample"], default="gap")
    sp.add_argument("--slices", type=int, default=5)
    sp.add_argument("--time-limit", type=float, default=15.0)
    sp.add_argument("--workers", type=int, default=8)
    sp.add_argument("--max-span", type=int, default=None)
    sp.add_argument("--weight-spans", choices=["tight", "standard", "wide"], default=None)
    sp.add_argument("--strictly-improve", action="store_true")
    sp.add_argument("--solver", choices=["cpsat", "highs"], default="cpsat")

    rp = sub.add_parser("repack", help="Repack hotspot/straddle/long-span/block windows of a plan.")
    rp.add_argument("--manifest", type=Path, default=Path("docs/santas_list.txt"))
    rp.add_argument("--in-plan", type=Path, required=True)
    rp.add_argument("--out-plan", type=Path, required=True)
    rp.add_argument("--mode", choices=["hotspots", "straddle", "long-span", "blocks"], default="straddle")
    rp.add_argument("--trips", type=int, default=25)
    rp.add_argument("--min-trips", type=int, default=20)
    rp.add_argument("--max-trips", type=int, default=45)
    rp.add_argument("--block-sort", choices=["gap", "size", "sample"], default="gap")
    rp.add_argument("--top", type=int, default=20)
    rp.add_argument("--time-limit", type=float, default=10.0)
    rp.add_argument("--workers", type=int, default=8)
    rp.add_argument("--max-span", type=int, default=None)
    rp.add_argument("--weight-spans", choices=["tight", "standard", "wide"], default=None)
    rp.add_argument("--strictly-improve", action="store_true")
    rp.add_argument("--solver", choices=["cpsat", "highs"], default="cpsat")

    args = ap.parse_args()
    if args.cmd == "self-test":
        return cmd_self_test(args)
    if args.cmd == "slice-opt":
        return cmd_slice_opt(args)
    if args.cmd == "repack":
        return cmd_repack(args)
    return 2


if __name__ == "__main__":
    sys.exit(main())
