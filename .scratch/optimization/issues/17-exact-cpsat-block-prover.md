# Exact CP-SAT zero-straddle block prover and optimizer

Status: claimed (Braveheart)
Labels: ready-for-agent

## Question

`baseline-v11` (`10,245,623,563 min`, gap `47,717 min`) is now a fixed point of every existing Rust heuristic: global `balanced_beam` (including 5-coal-bundle `w=512`), `improve` windows up to 28, `straddle_lns` up to 56 trips, and `beam_lns` up to `w=1024/2048` across all block sizes.

Two critical questions remain (and `map.md`'s #1 open question in `## Fog`):
1. **Can a non-farthest-first exact global solver (OR-Tools CP-SAT with LP/SAT cuts & CDCL) beat `baseline-v11`** on zero-straddle blocks of size `20..55` trips or top remaining excess hotspots?
2. **How much of the `47,717 min` fluid-LB gap is mathematically unavoidable?** Because `baseline-v11` decomposes into 1,779 exact zero-straddle blocks (sum of per-block fluid LBs = `47,725` vs global `47,726`), certifying exact block optima on `<= 40`-trip blocks directly measures how close `baseline-v11` is to true OPT!

## Plan

1. Extend `tools/solvers/exact_window.py` (isolated Python `uv` toolchain, zero Rust dependency):
   - Add `--mode blocks` targeting zero-straddle blocks of `baseline-v11` filtered by `--min-trips` / `--max-trips`, sorted by fluid-LB gap descending (or stratified sampling across size buckets `10..20`, `21..30`, `31..40`, `41..55`).
   - Add exact zero-slack mod-5 coal & trip-count tightening in the CP-SAT opener-indexed model: whenever a zero-straddle block has `total_w == 100 * K` and `flb + (3 + h_min + 1) >= incumbent`, enforce **exact `K` trips** (`sum(y_j) == K`), **exact 100-lb load** on every opened trip (`sum_i w_i * x_{i,j} == 100 * y_j`), and **`coal_in_trip_j % 5 == 0`** (`sum_{coal} x_{i,j} == 5 * c_j`), dramatically accelerating optimality proofs!
   - Support **warm-starting** CP-SAT with `baseline-v11`'s incumbent block packing (`AddHint`) and upper-bounding objective `<= incumbent`.
2. Run two campaigns on `baseline-v11` (`10,245,623,563`):
   - **Prover sweep**: Certify exact optimality across high-gap zero-straddle blocks in `20..35` trips (and sampled `10..20` blocks) to measure the exact unavoidable-gap fraction on `baseline-v11`.
   - **Optimizer sweep**: Run CP-SAT on the top high-gap `28..55`-trip blocks AND top `35..45`-trip excess hotspots (`repack` mode) to hunt for any exact non-farthest-first improvements below `baseline-v11`.
3. If any block improves, splice the verified `VALID` trips into `baseline-v11`, verify with `check` and ADR-0001, commit `candidates/17-exact-cpsat-block-prover.json` on `opt/17-exact-cpsat-block-prover`, and open a PR.

## Answer

_(in progress)_
