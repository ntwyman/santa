# 02: Re-pack the trips nearest the workshop exactly

Type: prototype
Status: resolved
Blocked by: none

## Question

Every non-full trip, and every trip where `candidates/dell.json` differs from ours, has `i_max` ≤ 82. The houses there are few enough for an exact search: DP, branch-and-bound, or an ILP. Take every trip with `i_max` below some cutoff K, re-pack those houses optimally, and leave the rest of the plan unchanged. How much does that save, and how does the saving grow with K?

## Done when

A pass that takes a plan, re-packs the trips below K, and returns a VALID plan. The answer has a table of K, total time, and runtime. It must save at least 24 minutes, since `candidates/dell.json` shows that's possible.

## Answer

**Pass**: `src/repack.rs` (branch `opt/02-tail-repack`). An exact branch-and-bound packs a set of houses to minimise their total trip time. It visits houses farthest first, and each house either joins an open trip with room or opens a new one. It prunes with the fluid bound after the open trips' free capacity is used, puts a house in a trip it fills exactly (a swap argument shows that is safe), tries one trip per distinct free capacity, and memoises (house, free-capacity multiset). A node budget makes it anytime: past the budget it returns the best packing found, never worse than the input. `Fill::Exact` is unchanged.

- `repack_tail(weights, plan, K, nodes)` re-packs every trip with `i_max < K` (binary `repack`).
- `repack_windows(weights, plan, window, step, offset, nodes)` runs the same search over a window of `window` consecutive trips (ranked by `i_max`), sliding outward `step` trips at a time over the whole road (binary `repack_windows`, repeated passes with shifted alignment). The tail pass is this pass's first window.

### Tail only (`repack`, from the baseline; 10 cores shared with other agents)

| K | trips | houses | saved (min) | total time | proven optimal | runtime |
|---|---|---|---|---|---|---|
| 50 | 11 | 36 | 0 | 10,245,739,709 | yes | <0.01 s |
| 83 | 18 | 63 | 17 | 10,245,739,692 | yes | 0.02 s |
| 100 | 24 | 87 | 26 | 10,245,739,683 | yes | 0.4 s |
| 120 | 29 | 113 | 50 | 10,245,739,659 | yes | 0.1 s |
| 150 | 34 | 132 | 52 | 10,245,739,657 | yes | 0.4 s |
| 170 | 40 | 155 | 53 | 10,245,739,656 | yes | 1.7 s |
| 175 | 42 | 165 | 53 | 10,245,739,656 | yes | 34 s |
| 190 | 46 | 179 | 60 | 10,245,739,649 | yes | 78–106 s |
| 200 | 47 | 182 | 53 | 10,245,739,656 | no (50M nodes) | 21 s |
| 300 | 70 | 284 | 53 | 10,245,739,656 | no (50M nodes) | 21 s |

The saving passes `dell.json`'s 24 minutes at K = 100 (26). It grows to 50 by K = 120 and then levels off around 53–60. Proving optimality blows up past K ≈ 190, because the fluid bound is about 30 minutes loose for these sets (for example, at K = 100 the optimum is 1,360 and the bound is 1,333). Note that `dell.json` was 24 minutes *worse* than the baseline on its 15 differing trips, not better.

### Whole road: sliding windows (the real win)

The same exact search, applied to windows of 15–25 consecutive trips all along the road, closes most of the gap. The windows that hit their node budget still return their best packing.

| Run (input → output) | window / step / nodes | passes | saved | total time | runtime |
|---|---|---|---|---|---|
| baseline → A | 20 / 5 / 200k | 1 | 75,471 | 10,245,664,238 | 4–5 min |
| baseline → A | 15 / 4 / 100k | 1 | 66,501 | 10,245,673,208 | 1.5 min |
| baseline → B | 15 / 4 / 100k | 12 | 114,000 | 10,245,625,709 | 12 min |
| baseline → (alt) | 20 / 5 / 200k | 8 | 114,695 | 10,245,625,014 | 25 min |
| B → C | 20 / 3 / 200k | 4 | 1,255 | **10,245,624,454** | 15 min |
| B → (alt) | 25 / 6 / 300k | 3 | 1,181 | 10,245,624,528 | 15 min |

Best: C, saved **115,255 min** against the baseline. The gap falls from 163,863 to 48,608. Passes converge (the last pass saved 51), so more of the same pays little.

Best `check` (`candidates/02-tail-repack.json`, sha256 `35b08900…ea88`):

```
VALID
houses:      300000
trips:       68247
total time:  10245624454 min
lower bound: 10245575846 min
gap:         48608 min (0.0005%)
```

Farthest trip last and indexes descending in every trip: verified.

### How to reproduce (deterministic, ~27 min)

```
cargo build --release
./target/release/solve docs/santas_list.txt candidates/baseline.json
./target/release/repack_windows docs/santas_list.txt candidates/baseline.json candidates/02-b.json 15 4 100000 12
./target/release/repack_windows docs/santas_list.txt candidates/02-b.json candidates/02-tail-repack.json 20 3 200000 4
./target/release/check docs/santas_list.txt candidates/02-tail-repack.json
# tail only: ./target/release/repack docs/santas_list.txt candidates/baseline.json out.json 190
```

**Note (ticket 07):** the `repack_windows` binary has been removed. Its search now runs inside `improve … window=…` (see [07](07-unify-window-repack.md)). To run the commands above as written, check out tag `baseline-v2`.

Ideas not tried: a tighter bound inside the search (ticket 01's bin-packing count per position) would let windows of 30+ trips finish; windows could run in parallel threads (they are independent when they don't overlap); and the pass could be chained after ticket 03/04's output.
