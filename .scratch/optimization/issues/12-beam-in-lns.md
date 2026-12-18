# 12: Beam-in-LNS (large-stretch ruin-and-recreate with multi-opener beam + exact polish)

Type: prototype
Status: claimed (Braveheart)
Blocked by: none

## Question

Consecutive 24-trip window re-packs (`improve`) and 28-trip `straddle_lns` converge to local phase/parity basins where 99.99% of trips are exact 100 lbs and no 28-trip window can escape the local weight-pairing phase. If we **ruin** large stretches of 50–120 consecutive trips (~220–530 houses), **recreate** them from scratch with our fast distinct-weight multi-opener beam search (multiple beam widths / opener windows / tie-break perturbations on the sub-problem, running in ~0.1–0.5 s per stretch!), and **polish** the recreated stretch with exact window/coal-pruned BnB—accepting strictly cheaper valid stretches—can we break multi-window phase locks and push well below `baseline-v7` (`10,245,623,617 min`)?

Also evaluate targeted CP-SAT (`exact_window.py repack`) on remaining top excess hotspots (`30–40` trips) of the resulting plan.

## Done when

`src/beam_lns.rs` + `src/bin/beam_lns.rs` pass unit/property tests (strict non-regression, valid, ADR-0001), full-list `check` results are recorded, and any contender beating `origin/main` is committed compactly on `opt/12-beam-in-lns`.
