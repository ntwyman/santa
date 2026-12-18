# 10: Non-consecutive straddling-cut and long-span bridge LNS

Type: prototype
Status: claimed (Braveheart)
Blocked by: none

## Question

`src/repack.rs` and `src/improve.rs` only repack windows of consecutive trips by `i_max`, whereas coal's multiple-of-5 rule creates trips spanning 30–238 houses that straddle excess hotspots. Does a 10-core `rayon` LNS pass (`src/straddle_lns.rs`) over non-consecutive straddling-cut, long-span bridge, and zero-slack coal-pruned hotspot neighborhoods beat `baseline-v2` (10,245,624,017 min)?

## Done when

`src/straddle_lns.rs` and `src/bin/straddle_lns.rs` pass unit/property tests (strict non-regression, valid, ADR-0001, plus a synthetic non-consecutive fixture), and the answer quotes `check` output starting from `baseline-v2`.
