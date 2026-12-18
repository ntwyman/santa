# 09: Parallel inventory-balanced and rollout-guided beam search

Type: prototype
Status: claimed (Braveheart)
Blocked by: none

## Question

`src/beam.rs` (ticket 03) runs single-threaded, ranks states purely by `g + fluid_lb` (blind to local coal-mod-5 depletion and heavy-vs-small weight skew), and always opens at the farthest remaining house. Does a 10-core `rayon` beam search (`src/balanced_beam.rs`) with frontier balance penalties, short exact-fill rollouts, and optional 2nd-farthest opener—followed by existing window repacks—produce a better global phase and beat `baseline-v2` (10,245,624,017 min)?

## Done when

`src/balanced_beam.rs` and `src/bin/balanced_beam.rs` pass unit/property tests (reproducing `Fill::Exact` at control settings, valid, ≥ LB, ADR-0001), and the answer records `check` results on `docs/santas_list.txt` both standalone and chained with window repacking.
