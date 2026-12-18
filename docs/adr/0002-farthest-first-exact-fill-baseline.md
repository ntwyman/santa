# 2. Baseline: farthest-first greedy with exact fill

Status: accepted (2026-12-18)

## Context

Every house weighs one of ten values (2, 5, …, 45 lbs), so `src/solve.rs` keeps one stack per weight with the farthest house on top. "The farthest house that fits" is then the highest top among at most ten stacks, which makes a full solve O(n), about 16 ms.

Plain fill came out 0.1656% above the LB. 11,185 of its trips stranded 1 lb, and the accumulated waste pushed every later trip further out. Exact fill (skip a house that would leave 1 or 3 lbs free; if no house qualifies, take the farthest one that fits) reaches the minimum 68,247 trips and a gap of 0.0016%.

## Decision

Exact fill is the baseline. `solve_with(…, Fill::Plain)` stays in the code for comparison. The solver makes a single pass and never revisits a placement. Improvements come as new variants or post-processing steps measured against this baseline, and exact fill stays as it is.

## Consequences

Exact fill is a heuristic. On short manifests it can lose a minute or two (`docs/sample.txt`: 947 vs plain's 946). It wins at scale, and the test `exact_fill_beats_plain_greedy_on_large_manifests` checks that.
