# 04: Improve a finished plan by swapping houses between trips

Type: prototype
Status: resolved
Blocked by: none

## Question

The baseline is never revisited after it's built. Write a pass that starts from a valid plan and repeatedly applies moves that lower some trip's `i_max` without breaking capacity. For example: swap a trip's farthest house with a nearer house of equal or lower weight from a trip that goes further out, or move a house into a trip that already reaches past it and has room. Possibly add simulated annealing on top. How much does that save starting from the baseline?

## Done when

An improvement pass with tests (plans stay valid, and the score never goes up for a strict-descent version). The answer has `check` output starting from the baseline plan, plus a note on which kinds of move actually produced savings.

## Answer

**Saves 115,052 min against the baseline, about 70% of the gap.** The move that pays is an exact re-pack of a window of 8–16 consecutive trips. Two-trip swaps and relocations do almost nothing.

```
$ ./target/release/check docs/santas_list.txt candidates/04-local-search.json
VALID
houses:      300000
trips:       68247
total time:  10245624657 min
lower bound: 10245575846 min
gap:         48811 min (0.0005%)
```

Baseline 10,245,739,709 → 10,245,624,657. Trips stay at 68,247, indexes descend within each trip and the farthest trip is last.

### How to run

```
cargo build --release
./target/release/solve docs/santas_list.txt candidates/baseline.json
./target/release/improve docs/santas_list.txt candidates/baseline.json candidates/04-local-search.json \
    window=8,12,16 states=500000 threads=8
```

This takes about 7 minutes of wall time on 8 threads (45 CPU-minutes). The result depends on `threads`, because the road is split into that many stretches, but for a given setting it is deterministic. Code: `src/improve.rs` (pass) and `src/bin/improve.rs` (CLI, `key=value` options). `Fill::Exact` is unchanged.

### Which moves helped

| Move | From | Saving | Time |
|---|---|---|---|
| Pair re-split, strict descent (optimal two-trip re-split of each trip with neighbours within ±32..400 indexes) | baseline | **0** | 1 s |
| Pair re-split + 60 rounds of equal-cost "sideways" moves | baseline | 7,408 | 30 s |
| Pair re-split, simulated annealing (200M moves, T 0.6→0.05) | baseline | 10,663 | 83 s |
| Window re-pack, k = 3 | baseline | 12,477 | 1 s |
| k = 4 | baseline | 42,296 | 2 s |
| k = 5 | baseline | ~70,000 | 1.5 s (8 thr) |
| k = 6 | baseline | 85,000–91,000 | 3–8 s |
| k = 8 | baseline | 105,410 | 15 s |
| k = 10 | baseline | 111,201 | 48 s |
| k = 12 | baseline | 112,430 | 122 s |
| k = 8 → 12 → 16 (the command above) | baseline | **115,052** | 421 s |
| k = 12 → 12 (2M-node budget) → 16 | baseline | 115,142 | ~12 min, three runs |
| Pair annealing after the windows | window-converged | 0 (made it worse, reverted) | 80 s |

- **Two-trip moves don't help.** The baseline is already optimal against every two-trip move: every relocation, swap, or re-split of two trips' houses. That includes the ticket's examples (moving a far house into a trip that reaches past it, or swapping it for nearer houses of equal weight). Since nearly every trip is exactly 100 lbs, a two-trip exchange must balance exactly, and farthest-first fill has already used every such exchange. Annealing and sideways moves only reach ~10k.
- **What works is re-packing several consecutive trips at once.** Pool the houses of k trips that are consecutive by farthest house, and solve "pack these into ≤ k trips minimising Σ farthest-house" exactly. The search is branch and bound over "join an open trip or open a new one", house by house from the farthest. It prunes with a fluid lower bound on the openers still needed, plus memoised failed states, and is capped at `states` search nodes per window. Slide the window along the road until a full sweep finds nothing. The saving rises steeply up to k ≈ 8 and then flattens (k = 16 adds only ~1.7k after k = 12). The improvements are chains of exchanges among 3+ trips that no pair move can reach.
- Most of the time goes into convergence sweeps at large k. Two things make it fast: windows remembered as unimprovable (by content hash) are skipped, and the road is split into stretches solved on separate threads, with cut offsets that alternate between rounds.

### What's left

The gap is 48,811 min: about one cut in six still has one extra trip, spread evenly along the road (max excess 4 at any cut). Whether that's reachable is ticket 01's question. If ticket 01 shows the true bound is near here, these windows have found almost all of it. If not, the next things to try are windows chosen differently (e.g. by straddling rather than by consecutive farthest house), or running the windows on top of a better constructor from ticket 03.
