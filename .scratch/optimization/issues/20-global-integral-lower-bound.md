# Global integral lower bound

Status: claimed (Bauhaus)
Labels: ready-for-agent

## Question

How close is `baseline-v11` (10,245,623,563, gap 47,717 to the fluid LB) to the true optimum? Every local search is at a fixed point, and CP-SAT proves v11 optimal on 61 of 172 probed blocks and block groups, but those proofs hold only for each block's own houses. A valid *global* bound above the fluid LB would tell us how much is left to win, and when to stop.

From brainstorm issue #10.

## Plan

1. **LP vs IP check.** On sampled 10–25-trip blocks, compare the LP relaxation of the pattern (Gilmore–Gomory style) model and of the CP-SAT model with the integer optimum. If the LP closes most of the block's gap, a global LP is worth building.
2. **Global bound.** Pattern LP by column generation, or a Lagrangian strip decomposition: solve 20–30-trip strips integrally and dualise the houses that cross strip edges. Any valid bound above the fluid LB counts.
3. **Candidate cut:** excess 0 at a position with fluid slack 1 or 3 needs W(≥x) packed into K trips at exactly 99/100…100 (or 97/100…) with no weight from < x. On v11 this fails at 5,980 of 5,989 such positions (it holds at 9), so it's not a bound by itself. Use it only as a feasibility cut inside step 2.

Done when: a global lower bound that `check` or a separate script verifies, written into `CONTEXT.md`'s Lower bound section, or a clear result that LP-based bounds don't beat the fluid LB here.
