# Full-road 5-coal-bundle global beam + ultra-wide coal-bundle block rebuilds

Status: claimed (Braveheart)
Labels: ready-for-agent

## Question

Ticket 15 proved that **Exact 5-Coal-Bundle Super-Item Branching + `TieBreak::CoalMod5`** (backed by the Farthest-Coal-Bundle Dominance Theorem) unlocked 63- and 73-trip-wide phase shifts inside 126- and 175-trip blocks, lowering `baseline-v10` from `10,245,623,572` to **`10,245,623,563 min`** (−9 min). Meanwhile, Bauhaus's Ticket 14 measurement confirmed that all existing `plans`-branch starts come from the older non-bundled beam and have 0 near-cut (`k <= 6`) crossover upside against `v10`.

Can we unlock a brand-new orthogonal family of global plans and push well below `10,245,623,563` by:
1. Adding `--coal-bundles` (atomic `(0, 5, 10)` farthest-coal bundles + pure mod-5 non-coal DFS, with exact fallback) and `--coal-mod5` tie-breaking to full-road `src/balanced_beam.rs`?
2. Generating 1–2 genuinely orthogonal **full-road 300k** 5-coal-bundle starts (`width=512..1024`, `openers=4, opener_window=10`, zero block-boundary constraints), polishing them (`improve 8..24` + `straddle_lns 28,36`), adding them to the `plans` branch, and running `crossover` against the latest baseline + entire `plans` pool?
3. Running ultra-wide **`width=1024`** 5-coal-bundle `beam_lns` (`V0` alone, plus a second distinct `V2`/`V4` setting) on the top 150 highest-gap `40..250`-trip blocks?

## Plan

1. Add `--coal-bundles` and `--coal-mod5` to `src/balanced_beam.rs` and `src/bin/balanced_beam.rs`, with unit & property tests verifying validity, ADR-0001, and strict non-regression.
2. Benchmark `--coal-bundles --coal-mod5` vs standard `balanced_beam` on the 3×10k proxy slices (`eval_candidate.py` / `balanced_beam`) to confirm standalone quality and speed before full 300k runs.
3. Run full 300k `balanced_beam --coal-bundles --coal-mod5 --width 512 --openers 4 --opener-window 10` (and `width=1024` if fast/strong), polish with `improve 8..24` + `straddle_lns 28,36`, and `crossover` against `10,245,623,563` (or newer `origin/main` baseline) + all `origin/plans/*.json`.
4. Run ultra-wide `beam_lns --width 1024 --preset deep --variants 1 --polish-straddle 36` on the top 150 highest-gap blocks (`40..250` trips) of the resulting champion.
5. Verify `VALID` with `check` and ADR-0001 compliance; commit any strictly lower contender plan to `candidates/16-coal-bundle-global-beam.json` on `opt/16-coal-bundle-global-beam` and open a PR; add our orthogonal full-road plans to `origin/plans`.

## Answer

_(in progress)_
