# 07: Unify the two window re-packers

Type: task
Status: resolved
Blocked by: none

## Question

Tickets 02 and 04 independently built an exact re-pack over sliding windows of consecutive trips: `repack_windows` in `src/repack.rs` and the `window=` option of `improve` in `src/improve.rs`. In the `baseline-v2` chain (ticket 05), the 04 pass saved 4,610 min and the 02 pass then saved 179 more. Find out what makes each one find what the other misses: the search budget, the pruning bound, window alignment, or multi-threading. Then merge them into one pass that does at least as well as the two-stage chain.

## Done when

One window re-pack pass and one binary remain, with tests. Re-running the `baseline-v2` chain with the unified pass in place of stages 2 and 3 scores ≤ 10,245,624,017. The ticket answer gives that result and the runtime.

## Answer

2026-12-18. **One window re-pack pass now replaces stages 2 and 3, and it beats the baseline.** From the stage-1 beam plan it reaches **10,245,623,781 min**, VALID with 68,247 trips and a gap of 47,935. That is 236 min below `baseline-v2` (10,245,624,017). It runs in 12.2 min on 10 threads, against about 18 min for the two stages it replaces. The plan is at `candidates/07-unified.json`, with indexes descending in every trip and the farthest trip last.

```
VALID
houses:      300000
trips:       68247
total time:  10245623781 min
lower bound: 10245575846 min
gap:         47935 min (0.0005%)
```

### Why the two passes found different savings

Each pass had one strong half. 02 had the better **search**, and 04 had the better **driver**.

**The search: 02's always finds at least as much as 04's, and does it 3–4× faster.** I ran both searches on the same fixed windows (every window, read-only, no plan changes):

| Plan, window size, windows | 02 search improves | 04 `repack_bb` improves | 04 found something 02 missed | CPU, 02 / 04 |
|---|---|---|---|---|
| Stage 1, k=8, all 68,240 (500k nodes each) | 5,260 windows, 9,109 min | 5,256, 9,078 min | 0 | 5 s / 17 s |
| Stage 1, k=16, every 4th, 17,058 (500k) | 3,774, 8,824 min | 3,316, 7,018 min | 0 | 121 s / 363 s |
| Stage 2, k=20, all 68,228 (02: 200k, 04: 500k) | 119 windows | 46 | 0 | 757 s / 3,287 s |

The last row is the 179 min that stage 3 found: 04's search could not find 73 of the 119 improving 20-trip windows even with 2.5× the node budget. The trip cap in `repack_bb` (at most k trips) made no difference, because 02's search never used more trips than the window had.

An ablation of 02's search on 4,265 sixteen-trip windows (stage 1, 500k nodes) shows where its strength comes from:

| Variant | Windows improved | Min saved | Windows out of budget | CPU |
|---|---|---|---|---|
| As is | 938 | 2,258 | 108 | 29 s |
| Bound counts 1 lb / 3 lb leftovers as usable (as 04 does) | 890 | 2,045 | 201 | 46 s |
| No exact-fit dominance (04 has none) | 904 | 2,053 | 245 | 54 s |
| No memo | 612 | 1,072 | 1,700 | 63 s |

All three features matter. The biggest is the memo. 02 keeps the best cost seen for every state (house, free-capacity multiset) and cuts any later visit that is no cheaper. 04 only remembered states that had failed, keyed by the budget they failed under, so it re-expanded states it had already reached more cheaply.

**The driver: 04's gets more out of the same search.** 04 sweeps step 1 with every alignment, repeats sweeps until nothing improves, goes through sizes 8 → 12 → 16, splits the road across threads, and skips windows whose content is unchanged since they last failed. 02 used one size at step 3 with 4 shifted passes, on a single thread. Run alone on the stage-1 plan, 02's pass (`20 3 200000 4`) reaches 10,245,624,157 in 788 s. Stage 2 then stage 3 reaches 624,017, so 04's driver added 140 min that 02 alone misses. The small windows are nearly all solved exactly: at k=8 only 1 of 68,240 windows runs out of budget, but at k=20 with 200k nodes 9,806 of 68,228 do. Settling a region with cheap small windows first leaves the large windows less to find. Threading only changes the speed. The cut offsets alternate between rounds, so no window is skipped.

### Unified design

`santa::repack::repack_windows(weights, plan, &WindowOptions { sizes, node_limit, threads, verbose })` combines 04's driver (above) with 02's search (`Search`, exposed per window as `repack_houses`). The one binary is `improve … window=… states=… threads=…`. It also runs 04's pair descent before and between window sizes, which saves 518 min on the stage-1 plan, before any window runs.

Removed: the `repack_windows` binary, 02's single-size window driver, and 04's `repack_exact`, `pack` and `repack_bb` searches with their driver (`window_chunk`, `window_descent`, `trip_hash`), about 600 lines. `repack_tail` and the `repack` binary stay; the tail is one fixed set of trips, not a window pass. Tests: 04's brute-force check of `repack_exact` and `repack_bb` is replaced by 02's brute-force optimality test, extended so that a search with the optimum as the incumbent finds nothing cheaper. The window test in `repack.rs` now uses the new driver with 1–3 threads and a 50-node budget, and asserts that the windows save something. `improve`'s window test is unchanged. `cargo test` passes (33 passed, 1 ignored).

### Runs (all from `candidates/05-1-beam.json`, 10 threads)

| Sizes | Nodes per window | Total time | Wall time |
|---|---|---|---|
| 8,12,16,20 | 200k | 10,245,623,976 | 197 s |
| **8,12,16,20,24** | **500k** | **10,245,623,781** | **734 s** |
| 8,12,16,20,24,28 | 500k | 10,245,623,777 | 1,420 s |

With 500k nodes, each size saves: 8 → 2,288, 12 → 1,400, 16 → 604, 20 → 176, 24 → 39, 28 → 4. The gains fade past 20 trips, so 28 is not worth its extra 11 minutes.

### How to reproduce (deterministic for a fixed `threads`)

```
cargo build --release
./target/release/beam docs/santas_list.txt candidates/05-1-beam.json 64 3 32      # ~6 min
./target/release/improve docs/santas_list.txt candidates/05-1-beam.json candidates/07-unified.json \
    window=8,12,16,20,24 states=500000 threads=10                                 # ~12 min
./target/release/check docs/santas_list.txt candidates/07-unified.json
```
