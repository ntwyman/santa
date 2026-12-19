# Signed coal/heavy-bias barrier-crossing Beam-in-LNS

Status: claimed (Braveheart)
Labels: ready-for-agent

## Question

Every beam search tested so far (`beam`, `balanced_beam`, `beam_lns` `default` & `deep`) has ranked states strictly by admissible `g + fluid_lb` (with at most tiny `±0.35..0.65` tie jitter). Ticket 17's CP-SAT certificate proved `<= 48`-trip blocks are effectively optimal (0/86 improved; 25/30 of `10..25`t certified 100% OPT; ≥ 83%–91% of gap unavoidable), meaning any remaining gains must come from **multi-step phase shifts inside `40..250`-trip blocks that cross a `+1..+3 min` intermediate energy barrier** before paying back downstream.

Pure admissible `g + fluid_lb` always prunes branches that pay a temporary `+1..+3 min` cost to flush a 5-coal bundle early or hold it for a downstream drought. Inside `beam_lns`, non-admissible signed biases have **zero downside** (strict block acceptance + in-block `crossover_plans` + full `repack_windows` + `straddle 36` polish).

Can adding a `--preset biased` bank of 8 signed coal/mod-5/heavy/high-temperature barrier-crossing 5-coal-bundle beam variants break below `baseline-v11` (`10,245,623,563 min`)?

## Plan

1. Add `coal_bias: f64`, `mod5_bias: f64`, and `heavy_bias: f64` fields to `SubsetBeamConfig` and a new `VariantPreset::Biased` (`--preset biased`, 8 variants, all with `coal_bundles = true`) in `src/beam_lns.rs` & `src/bin/beam_lns.rs`:
   - V0 / V1: Eager coal flush (`coal_bias = +0.6`, `+1.8` per coal in `pend`)
   - V2 / V3: Patient coal hold (`coal_bias = -0.6`, `-1.5` per coal in `pend`)
   - V4: Strong mod-5 alignment (`mod5_bias = +2.5` on `coal_in_pend % 5`)
   - V5: Heavy-clear phase (`heavy_bias = +1.2` per `>= 35 lb` house in `pend`)
   - V6: High-temperature barrier jitter (`jitter = 2.5` min)
   - V7: Deep-opener eager coal (`openers=5, opener_window=16, coal_bias=+1.0`)
2. Also widen Stage-2 deep-polish admission in `recreate_stretch` slightly (`c1 <= best_cost + 60`) for `Biased` so deliberately perturbed trajectories get full `repack_windows(16,20,24)` + `straddle 36` + in-block `crossover` before comparison.
3. Run `--preset biased` across `baseline-v11`'s `40..250`-trip blocks (`top 180` at `w=384` first, then full sweep of remaining `40..250` + giant `251..410` blocks if any variant scores wins!).
4. Verify `VALID` and ADR-0001 via `check`; commit any strictly lower contender plan to `candidates/19-biased-barrier-beam-lns.json` on `opt/19-biased-barrier-beam-lns` and open a PR.

## Answer

_(in progress)_
