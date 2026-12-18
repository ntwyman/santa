# 11: Distinct-weight multi-opener and wide parallel beam search

Type: prototype
Status: claimed (Braveheart)
Blocked by: none

## Question

Ticket 09 showed that allowing a 2nd-farthest opener (`--skip-opener`) + 10-core `rayon` at `width=128` beat Ticket 03's best beam by 1,827 min in 192.6s. Currently `balanced_beam` only tries the 1st and 2nd remaining houses (even when both have identical weight, which is dominated) and caps the alternate opener at `children / 4`. Does branching over the top `K` **distinct weight classes** near the frontier (within a small lookahead window of the top remaining houses), optimizing inner-loop allocations, and scaling to wider beams (`width=256..512`) further reduce standalone beam gap and—chained with `improve` + `straddle_lns`—beat `baseline-v4` (`10,245,623,781 min`)?

## Done when

`src/balanced_beam.rs` (extended backward-compatibly with `--openers K`) passes all unit/property tests (reproducing `Fill::Exact` at control, valid, ≥ LB, ADR-0001), proxy ablation results are recorded, and any full-list contender beating `origin/main` is committed compactly on `opt/11-deep-multi-opener-beam` with `check` output.
