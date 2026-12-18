# 05: Combine the strategies that worked

Type: task
Status: resolved
Blocked by: 02, 03, 04

## Question

Chain the strategies from 02–04 that beat the baseline: build with the best fill, then run the improvement passes. Promote the best VALID result to the baseline, following the rule in map.md.

## Done when

`nick_twyman_solution.json` and the Baseline table in map.md are updated (or the answer explains why no combination beat the baseline), and the result is tagged `baseline-v<N>`.

## Answer

2026-12-18. Tickets 01–04 are merged into `main`. The winning chain is beam search (03), then ticket 04's window pass, then ticket 02's 20-trip windows. It reaches **10,245,624,017 min**, VALID with 68,247 trips and a gap of 48,171. That's 115,692 below `baseline-v1` and 437 below the best single ticket (02). It's promoted to `nick_twyman_solution.json` and tagged `baseline-v2`.

| Stage | Command | Total time | Runtime |
|---|---|---|---|
| 1 | `beam docs/santas_list.txt candidates/05-1-beam.json 64 3 32` | 10,245,628,806 | 328 s |
| 2 | `improve docs/santas_list.txt candidates/05-1-beam.json candidates/05-2-windows.json window=8,12,16 states=500000 threads=8` | 10,245,624,196 | 315 s |
| 3 | `repack_windows docs/santas_list.txt candidates/05-2-windows.json candidates/05-3-repack20.json 20 3 200000 4` | 10,245,624,017 | 789 s |

All binaries are in `./target/release/`. Every stage is deterministic for a fixed `threads` value.

A quick check showed the two approaches stack: with `beam … 4 2 8` and then `improve … window=8`, the result is 5,265 min lower than running the same window pass on the baseline.

Two exact window re-packers now exist, in `src/improve.rs` (04) and `src/repack.rs` (02). Both contributed to this result, so neither was removed. Ticket 07 is for unifying them.

**Note (ticket 07):** the `repack_windows` binary has been removed, so stage 3 no longer runs as written. `improve`'s `window=` option now uses ticket 02's search, so stage 2 alone gives different numbers. One command now replaces stages 2 and 3, and it does better (10,245,623,781 in about 12 min): `improve docs/santas_list.txt candidates/05-1-beam.json candidates/07-unified.json window=8,12,16,20,24 states=500000 threads=10`. See [07](07-unify-window-repack.md). To rerun the old chain exactly, check out tag `baseline-v2`.
