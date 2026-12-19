# Global integral lower bound

Status: resolved
Labels: ready-for-agent

## Question

How close is `baseline-v11` (10,245,623,563, gap 47,717 to the fluid LB) to the true optimum? Every local search is at a fixed point, and CP-SAT proves v11 optimal on 61 of 172 probed blocks and block groups, but those proofs hold only for each block's own houses. A valid *global* bound above the fluid LB would tell us how much is left to win, and when to stop.

From brainstorm issue #10.

## Plan

1. **LP vs IP check.** On sampled 10–25-trip blocks, compare the LP relaxation of the pattern (Gilmore–Gomory style) model and of the CP-SAT model with the integer optimum. If the LP closes most of the block's gap, a global LP is worth building.
2. **Global bound.** Pattern LP by column generation, or a Lagrangian strip decomposition: solve 20–30-trip strips integrally and dualise the houses that cross strip edges. Any valid bound above the fluid LB counts.
3. **Candidate cut:** excess 0 at a position with fluid slack 1 or 3 needs W(≥x) packed into K trips at exactly 99/100…100 (or 97/100…) with no weight from < x. On v11 this fails at 5,980 of 5,989 such positions (it holds at 9), so it's not a bound by itself. Use it only as a feasibility cut inside step 2.

Done when: a global lower bound that `check` or a separate script verifies, written into `CONTEXT.md`'s Lower bound section, or a clear result that LP-based bounds don't beat the fluid LB here.

## Answer

2026-12-19, Bauhaus. **No usable global bound yet. The pattern LP is real but modest, and per-block duals don't combine into a valid global bound.** Stopped here because a bound can't lower the submission, and the best this LP can do looks like about a third of the gap.

### Step 1: LP vs IP on blocks

Pattern (Gilmore–Gomory) LP by column generation with knapsack pricing per opener (`tools/lb/pattern_lp.py`), on the same 30 sampled 10–25-trip blocks as ticket 17 (26 of them proven optimal by CP-SAT):

| | Minutes |
|---|---:|
| Block gap to fluid LB | 331 |
| Gap left after pattern LP | 188 (43% closed) |
| Gap left after CP-SAT proofs (ticket 17) | about 29 (91% closed) |

On 10 of the 30 blocks the pattern LP is *below* the block's fluid LB; neither bound dominates. Braveheart measured the compact opener-indexed LP at 0 lift on 5 blocks, so that one is useless.

### Step 2: global Lagrangian bound from per-block duals

Idea: for any house values π, `cost ≥ Σπ + Σ_j min(0, min over trips opened by j of (c_j − π(trip)))`, because each house opens at most one trip, and the inner minimum is a knapsack over all closer houses. That is valid for any π (`tools/lb/global_lb.py`; checked against brute force on 60 random lists of 4–9 houses: never above the optimum).

On the first 19,267 houses of v11 (116 blocks, 4,318 trips, gap 2,892):

| | Minutes |
|---|---:|
| Plan cost | 41,440,179 |
| Fluid LB | 41,437,287 |
| Sum of per-block pattern LPs (not a global bound) | 41,438,224 (+937, 32% of the gap) |
| Global bound from those duals | −380,983,346 |

Per-block LP duals are only meaningful inside their block: trips that pick up houses from other blocks look underpriced, and the penalty (−422M) swamps everything. A valid bound needs column generation over the whole road at once (300k rows), or a subgradient pass on π across block edges. The sum of per-block LPs suggests even that would close at most about a third of the gap. Left as a possible future ticket; not worth it for the score.

### Facts worth keeping

- CP-SAT block proofs (ticket 17 and my cross-edge run) are much stronger locally than any LP here.
- The slack-1/3 positions (issue #10) are a 99.8% heuristic, not a bound.
