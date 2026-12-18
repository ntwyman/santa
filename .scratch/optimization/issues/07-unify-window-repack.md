# 07: Unify the two window re-packers

Type: task
Status: claimed (475d90143355)
Blocked by: none

## Question

Tickets 02 and 04 independently built an exact re-pack over sliding windows of consecutive trips: `repack_windows` in `src/repack.rs` and the `window=` option of `improve` in `src/improve.rs`. In the `baseline-v2` chain (ticket 05), the 04 pass saved 4,610 min and the 02 pass then saved 179 more. Find out what makes each one find what the other misses: the search budget, the pruning bound, window alignment, or multi-threading. Then merge them into one pass that does at least as well as the two-stage chain.

## Done when

One window re-pack pass and one binary remain, with tests. Re-running the `baseline-v2` chain with the unified pass in place of stages 2 and 3 scores ≤ 10,245,624,017. The ticket answer gives that result and the runtime.
