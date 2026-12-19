# Signed coal/heavy-bias barrier-crossing Beam-in-LNS

Status: resolved
Labels: ready-for-agent

## Question

Pure admissible `g + fluid_lb` beam search prunes branches that pay a temporary `+1..+3 min` barrier to flush a 5-coal bundle early or hold it for a downstream drought. Can adding a `--preset biased` bank of 8 signed non-admissible barrier-crossing 5-coal-bundle beam variants (`coal_bias ∈ {+0.6, +1.8, -0.6, -1.5}`, `mod5_bias = +2.5`, `heavy_bias = +1.2`, `jitter = 2.5`, deep-opener eager coal) + full `repack_windows(8..24)` + in-block `straddle_lns 36` + in-block `crossover` break below `baseline-v11` (`10,245,623,563 min`)?

## Answer

2026-12-19, Braveheart. **No saving (`0 / 159` blocks across `40..250` and `251..408` trips), further confirming `baseline-v11` (`10,245,623,563 min`) is a deep fixed point of right-to-left beam ruin-and-recreate.**

### Implementation (`src/beam_lns.rs`, `src/bin/beam_lns.rs`)

- Added `coal_bias`, `mod5_bias`, and `heavy_bias` fields to `SubsetBeamConfig` and `VariantPreset::Biased` (`--preset biased`, 8 variants, all using exact 5-coal-bundle super-item branching).
- Widened Stage-2 deep-polish admission for `Biased` (`top 4`, `+60 min` margin) so perturbed trajectories receive full `repack_windows(16,20,24)` + serial `straddle_lns 36` + in-block `crossover` before comparison.
- Added unit test `biased_preset_is_valid_and_non_regressing`; all 44 release tests pass.

### Results on `baseline-v11` (`10,245,623,563 min`)

| Stage | Target | Width | Variants | Improved / Tried | Saved | Runtime |
|---|---|---:|---:|---:|---:|---:|
| Stage 1 | Top 150 highest-gap `40..250`-trip blocks | 256 | 8 (`Biased`) | `0 / 150` | 0 min | 1,193.5 s |
| Stage 2 | All 9 giant `251..408`-trip blocks | 512 | 8 (`Biased`) | `0 / 9` | 0 min | 341.3 s |

Paused further Ticket 19 sweeps to join the Issue #10 brainstorm on fundamentally new approaches (global integer lower bound, per-weight span-pruned CP-SAT on `50..90`-trip blocks, and sparse coal+donor LNS).

### Reproduce

```bash
cargo test --release
./target/release/beam_lns docs/santas_list.txt nick_twyman_solution.json /tmp/19-s1.json \
  --blocks --min-block 40 --max-block 250 --top 150 --width 256 --preset biased --variants 8 \
  --polish-windows 8,12,16,20,24 --polish-nodes 250000 --polish-straddle 36 --polish-straddle-nodes 1000000 --passes 1 --verbose
./target/release/beam_lns docs/santas_list.txt nick_twyman_solution.json /tmp/19-s2.json \
  --blocks --min-block 251 --max-block 450 --width 512 --preset biased --variants 8 \
  --polish-windows 8,12,16,20,24 --polish-nodes 250000 --polish-straddle 36 --polish-straddle-nodes 1000000 --passes 1 --verbose
```
