#!/usr/bin/env python3
"""Diagnostic analyzer for Santa's Express Delivery Challenge plans.

Inspects where and why a valid plan loses minutes vs. the fluid lower bound:
  - Suffix excess by index band and top localized excess hotspots
  - Trip span (i_max - i_min) and straddling-cut structure
  - Per-weight-class house lag (i_max - i) and stranding frequency
  - Non-100-lb trips and coal-count mod 5 distribution

Pure Python stdlib; runs in <0.5s on the 300,000-house manifest.
"""

from __future__ import annotations

import argparse
import json
import sys
from collections import Counter
from pathlib import Path

CAPACITY = 100
LOAD_MINUTES = 3
WEIGHTS_ORDER = [2, 5, 10, 15, 20, 25, 30, 35, 40, 45]


def parse_manifest(path: Path) -> list[int]:
    s = path.read_text().strip()
    out: list[int] = []
    for i, ch in enumerate(s):
        if "1" <= ch <= "9":
            out.append(5 * (ord(ch) - ord("0")))
        elif ch == "C":
            out.append(2)
        else:
            raise ValueError(f"invalid character {ch!r} at index {i}")
    return out


def analyze(weights: list[int], plan: list[list[int]]) -> dict:
    n = len(weights)
    # Suffix trip counts: trips_at_max[m] = count of trips with i_max == m.
    trips_at_max = [0] * n
    trip_spans: list[tuple[int, int, int, int]] = []  # (span, i_min, i_max, load)
    non_full: list[dict] = []
    coal_mod5 = Counter()

    # Per-weight lag stats
    w_count = {w: 0 for w in WEIGHTS_ORDER}
    w_lag_sum = {w: 0 for w in WEIGHTS_ORDER}
    w_lag_gt15 = {w: 0 for w in WEIGHTS_ORDER}
    w_lag_gt30 = {w: 0 for w in WEIGHTS_ORDER}
    w_lag_gt60 = {w: 0 for w in WEIGHTS_ORDER}
    total_lag_gt15 = 0
    total_lag_gt30 = 0
    total_lag_gt60 = 0

    total_time = 0
    adr0001_desc_ok = True
    max_imaxes: list[int] = []

    for tid, trip in enumerate(plan):
        if not trip:
            raise ValueError(f"trip {tid} is empty")
        if adr0001_desc_ok:
            for a, b in zip(trip, trip[1:]):
                if a <= b:
                    adr0001_desc_ok = False
                    break
        i_max = max(trip)
        i_min = min(trip)
        max_imaxes.append(i_max)
        trips_at_max[i_max] += 1
        total_time += LOAD_MINUTES + i_max + 1

        load = 0
        coals = 0
        for h in trip:
            w = weights[h]
            load += w
            if w == 2:
                coals += 1
            lag = i_max - h
            w_count[w] += 1
            w_lag_sum[w] += lag
            if lag > 15:
                w_lag_gt15[w] += 1
                total_lag_gt15 += 1
            if lag > 30:
                w_lag_gt30[w] += 1
                total_lag_gt30 += 1
            if lag > 60:
                w_lag_gt60[w] += 1
                total_lag_gt60 += 1

        coal_mod5[coals % 5] += 1
        span = i_max - i_min
        trip_spans.append((span, i_min, i_max, load))
        if load < CAPACITY:
            non_full.append({"i_max": i_max, "i_min": i_min, "load": load, "houses": len(trip)})

    farthest_last_ok = bool(max_imaxes) and max_imaxes[-1] == max(max_imaxes)

    # Compute exact fluid LB and per-index suffix excess in reverse pass.
    bands_def = [
        ("0-1k", 0, 1_000),
        ("1k-10k", 1_000, 10_000),
        ("10k-100k", 10_000, 100_000),
        ("100k-200k", 100_000, 200_000),
        ("200k-290k", 200_000, 290_000),
        ("290k-300k", 290_000, max(300_000, n)),
    ]
    band_excess = {name: 0 for name, _, _ in bands_def}

    suffix_w = 0
    suffix_trips = 0
    lb_distance = 0
    excess_hist = Counter()
    excess_arr = [0] * n

    for x in range(n - 1, -1, -1):
        suffix_w += weights[x]
        suffix_trips += trips_at_max[x]
        min_reach = (suffix_w + CAPACITY - 1) // CAPACITY
        lb_distance += min_reach
        ex = suffix_trips - min_reach
        excess_arr[x] = ex
        excess_hist[ex] += 1
        for name, lo, hi in bands_def:
            if lo <= x < hi:
                band_excess[name] += ex
                break

    min_trips = (suffix_w + CAPACITY - 1) // CAPACITY
    lb = LOAD_MINUTES * min_trips + lb_distance
    gap = total_time - lb
    extra_trips = len(plan) - min_trips

    # Identify top excess hotspots: contiguous runs with excess >= 2 (fallback >= 1).
    def find_hotspots(thresh: int) -> list[dict]:
        runs: list[dict] = []
        in_run = False
        start = 0
        peak = 0
        acc = 0
        for x, ex in enumerate(excess_arr):
            if ex >= thresh:
                if not in_run:
                    in_run = True
                    start = x
                    peak = ex
                    acc = ex
                else:
                    if ex > peak:
                        peak = ex
                    acc += ex
            elif in_run:
                runs.append({"start": start, "end": x - 1, "len": x - start, "peak": peak, "excess_min": acc})
                in_run = False
        if in_run:
            runs.append({"start": start, "end": n - 1, "len": n - start, "peak": peak, "excess_min": acc})
        runs.sort(key=lambda r: (-r["excess_min"], -r["peak"]))
        return runs

    hotspots = find_hotspots(2)
    if len(hotspots) < 10:
        hotspots = find_hotspots(1)

    trip_spans.sort(reverse=True)
    spans_only = [s[0] for s in trip_spans]
    mean_span = sum(spans_only) / len(spans_only) if spans_only else 0.0
    p95_span = spans_only[int(0.05 * len(spans_only))] if spans_only else 0
    p99_span = spans_only[int(0.01 * len(spans_only))] if spans_only else 0

    weight_lag = []
    for w in WEIGHTS_ORDER:
        cnt = w_count[w]
        weight_lag.append(
            {
                "weight": w,
                "count": cnt,
                "mean_lag": round(w_lag_sum[w] / cnt, 2) if cnt else 0.0,
                "lag_gt15": w_lag_gt15[w],
                "lag_gt30": w_lag_gt30[w],
                "lag_gt60": w_lag_gt60[w],
            }
        )

    return {
        "houses": n,
        "trips": len(plan),
        "min_trips": min_trips,
        "extra_trips": extra_trips,
        "total_time": total_time,
        "lower_bound": lb,
        "gap": gap,
        "gap_pct": round(100.0 * gap / lb, 6) if lb else 0.0,
        "adr0001_descending": adr0001_desc_ok,
        "adr0001_farthest_last": farthest_last_ok,
        "band_excess": band_excess,
        "excess_histogram": {str(k): v for k, v in sorted(excess_hist.items())},
        "span_stats": {
            "mean": round(mean_span, 2),
            "p95": p95_span,
            "p99": p99_span,
            "max": spans_only[0] if spans_only else 0,
            "houses_lag_gt15": total_lag_gt15,
            "houses_lag_gt30": total_lag_gt30,
            "houses_lag_gt60": total_lag_gt60,
        },
        "longest_span_trips": [
            {"span": s, "i_min": lo, "i_max": hi, "load": ld}
            for s, lo, hi, ld in trip_spans[:15]
        ],
        "top_hotspots": hotspots[:15],
        "weight_lag": weight_lag,
        "non_full_trips": sorted(non_full, key=lambda d: d["i_max"]),
        "coal_mod5_trips": {str(k): v for k, v in sorted(coal_mod5.items())},
    }


def print_report(rep: dict) -> None:
    print(f"Houses:      {rep['houses']:,}")
    print(f"Trips:       {rep['trips']:,} (min {rep['min_trips']:,}, extra {rep['extra_trips']})")
    print(f"Total time:  {rep['total_time']:,} min")
    print(f"Lower bound: {rep['lower_bound']:,} min")
    print(f"Gap:         {rep['gap']:,} min ({rep['gap_pct']:.4f}%)")
    print(
        f"ADR-0001:    descending={rep['adr0001_descending']}, "
        f"farthest_last={rep['adr0001_farthest_last']}"
    )
    print("\nExcess by index band:")
    band_sum = 0
    for name, val in rep["band_excess"].items():
        band_sum += val
        print(f"  {name:>10}: {val:>8,} min")
    print(f"  {'sum':>10}: {band_sum:>8,} min (+ 3*{rep['extra_trips']} load = {band_sum + 3*rep['extra_trips']:,})")

    print("\nExcess distribution (# of index positions with excess = k):")
    for k, v in rep["excess_histogram"].items():
        print(f"  e={k}: {v:>7,} positions")

    sp = rep["span_stats"]
    print(
        f"\nTrip spans (i_max - i_min): mean={sp['mean']}, p95={sp['p95']}, "
        f"p99={sp['p99']}, max={sp['max']}"
    )
    print(
        f"Stranded houses (lag = i_max - i): "
        f">15: {sp['houses_lag_gt15']:,}, >30: {sp['houses_lag_gt30']:,}, >60: {sp['houses_lag_gt60']:,}"
    )

    print("\nPer-weight house lag:")
    print(f"  {'wt':>3}  {'count':>7}  {'mean_lag':>8}  {'>15':>6}  {'>30':>6}  {'>60':>5}")
    for row in rep["weight_lag"]:
        print(
            f"  {row['weight']:>3}  {row['count']:>7,}  {row['mean_lag']:>8.2f}  "
            f"{row['lag_gt15']:>6,}  {row['lag_gt30']:>6,}  {row['lag_gt60']:>5,}"
        )

    print("\nTop 10 excess hotspots (contiguous e >= 2):")
    for h in rep["top_hotspots"][:10]:
        print(
            f"  [{h['start']:>6}..{h['end']:>6}] len={h['len']:>4}  "
            f"peak={h['peak']}  excess={h['excess_min']:>4} min"
        )

    print("\nTop 8 longest-span trips:")
    for t in rep["longest_span_trips"][:8]:
        print(f"  span={t['span']:>4}  [{t['i_min']:>6}..{t['i_max']:>6}]  load={t['load']} lbs")

    print(f"\nNon-full trips (<100 lbs): {len(rep['non_full_trips'])}")
    for nf in rep["non_full_trips"][:10]:
        print(f"  i_max={nf['i_max']:>6}  i_min={nf['i_min']:>6}  load={nf['load']:>3} lbs  houses={nf['houses']}")
    print(f"Coal-per-trip mod 5 distribution: {rep['coal_mod5_trips']}")


def main() -> int:
    ap = argparse.ArgumentParser(description="Analyze gap structure of a Santa delivery plan.")
    ap.add_argument("manifest", type=Path)
    ap.add_argument("plan", type=Path)
    ap.add_argument("--json", action="store_true", help="Print JSON summary instead of text.")
    args = ap.parse_args()

    weights = parse_manifest(args.manifest)
    plan = json.loads(args.plan.read_text())
    rep = analyze(weights, plan)
    if args.json:
        print(json.dumps(rep, indent=2))
    else:
        print_report(rep)
    return 0


if __name__ == "__main__":
    sys.exit(main())
