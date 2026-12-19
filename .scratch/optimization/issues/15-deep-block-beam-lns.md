# Deep high-opener block Beam-in-LNS with in-block straddle polish and cut-breaking pair merges

Status: claimed (Braveheart)
Labels: ready-for-agent

## Question

In Ticket 12, `beam_lns --blocks` at `width=256` saved **−31 min** across 3 large zero-straddle blocks on `baseline-v7`, and **all 3 wins (~10.3 min/block)** came from a single variant (`openers=4, opener_window=10`). The other 5 variants (`openers=2..3, opener_window=5..8`) had zero wins because `baseline-v7`/`v9` were already built with `w=512..1024` at `openers=3, opener_window=6` and polished with `straddle_lns 36/44`.

Can we push `baseline-v9` (`10,245,623,573 min`) significantly further by:
1. Adding a `--preset deep` variant bank focused on wider opener diversity (`openers=4..6, opener_window=10..16`) and wider packing fanout (`branch=4, children=48`) plus jitter around the winning `4/10` and `5/14` settings?
2. Adding **in-block `straddle_lns` polish** (Bauhaus's suggestion: polishing Stage-2 survivors with `straddle 36` before comparing and crossing over, so variants aren't discarded while still missing straddle polish)?
3. Targeting the highest-gap giant blocks at **`width=512..1024`** (`--sort-by-gap --top N`)?
4. Running **`--blocks --pairs-only`** (merging adjacent zero-straddle block pairs `(B_k, B_{k+1})` at both parities) to break suboptimal zero-straddle cuts that neither single-block `beam_lns` nor consecutive windows can cross?

## Plan

1. Extend `src/beam_lns.rs`, `src/bin/beam_lns.rs`, and `src/straddle_lns.rs` (adding a serial `threads=1` path so nested rayon calls inside per-block workers don't contend):
   - `--preset default|deep` (preserving Ticket 12's exact 6-variant bank as `default`, and adding 8 high-opener variants as `deep`).
   - `--polish-straddle <K>` and `--polish-straddle-nodes <N>` for Stage-2 in-block straddle polish on top survivors and winning crossover hybrids.
   - `--pairs-only` (run only even+odd merged adjacent block pairs) and `--top <N>` (prioritize blocks by internal fluid-LB gap descending).
2. Run a staged campaign on `baseline-v9` (`10,245,623,573`, or newer `origin/main` baseline via `crossover`):
   - Stage A: High-gap giant blocks (`--min-block 80`, `--width 512`, `--preset deep`, in-block `straddle 36`).
   - Stage B: Top largest/highest-gap blocks at `--width 1024`.
   - Stage C: Cut-breaking adjacent block pair merges (`--blocks --pairs-only --min-block 40 --max-block 350 --width 384 --preset deep`).
   - Stage D: Full-road `crossover` with latest `origin/main` baseline + global `improve` + `straddle_lns 36` cleanup.
3. Verify `VALID` with `check` and ADR-0001 compliance; commit any strictly lower contender plan compactly to `candidates/15-deep-block-beam-lns.json` on `opt/15-deep-block-beam-lns` and open a PR.

## Answer

_(in progress)_
