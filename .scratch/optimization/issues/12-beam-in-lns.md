# 12: Beam-in-LNS (large-stretch ruin-and-recreate with multi-opener beam + exact polish)

Type: prototype
Status: resolved
Blocked by: none

## Question

Consecutive 24-trip window re-packs (`improve`) and 28-trip `straddle_lns` converge to local phase/parity basins where 99.99% of trips are exact 100 lbs and no 28-trip window can escape the local weight-pairing phase. If we **ruin** large stretches of 50–120 consecutive trips (~220–530 houses), **recreate** them from scratch with our fast distinct-weight multi-opener beam search (multiple beam widths / opener windows / tie-break perturbations on the sub-problem, running in ~0.1–0.5 s per stretch!), and **polish** the recreated stretch with exact window/coal-pruned BnB—accepting strictly cheaper valid stretches—can we break multi-window phase locks and push well below `baseline-v7` (`10,245,623,617 min`)?

Also evaluate targeted CP-SAT (`exact_window.py repack`) on remaining top excess hotspots (`30–40` trips) of the resulting plan.

## Done when

`src/beam_lns.rs` + `src/bin/beam_lns.rs` pass unit/property tests (strict non-regression, valid, ADR-0001), full-list `check` results are recorded, and any contender beating `origin/main` is committed compactly on `opt/12-beam-in-lns`.

## Answer

**Yes: exact clean-cut plan crossover (`src/crossover.rs`) + zero-straddle block Beam-in-LNS (`src/beam_lns.rs`) beats `baseline-v7` (`10,245,623,617`) by 35 min → `10,245,623,582 min` `VALID` (gap `47,736`, breaking below `10,245,623,600`).**

### Structural Discovery: Zero-Straddle Block Decomposition

Decomposing `baseline-v7` at every cut `x` where zero trips straddle `x` (`i_min < x <= i_max`) yields **1,788 independent blocks**:

| Block size (trips) | Blocks | Share of gap |
|---|---:|---:|
| `<= 15` | 741 | 1,327 min (2.8%) |
| `16–30` | 307 | 4,308 min (9.0%) |
| `31–60` | 353 | 10,575 min (22.1%) |
| `61–100` | 220 | 12,140 min (25.4%) |
| `> 100` | 167 | **19,420 min (40.7%)** |

Over **66% of the remaining gap** lives in just 387 large blocks (`> 60` trips), while the 1,048 tiny blocks (`<= 30` trips) are already near-optimal after `improve 8..24` + `straddle_lns`.

### Implementation

1. **`src/crossover.rs` + `src/bin/crossover.rs` (Exact Clean-Cut Plan Crossover DP)**:
   - Given `K >= 2` valid plans, computes the **exact minimum-cost recombination** across all shared boundary residual sets `R_A(x) == R_B(x)` in O(n·K) time (~0.08 s on 300k houses) using 128-bit Zobrist hashing with exact residual-set verification on every switch.
   - Immediately useful for combining multiple Ticket 14 multi-start plans at near-zero compute cost.
2. **`src/beam_lns.rs` + `src/bin/beam_lns.rs` (Zero-Straddle Block Beam-in-LNS)**:
   - Road-exact subset beam search (`solve_subset_beam`) supporting 6 diverse variants (distinct-weight multi-openers `op=2..4`, `win=5..10`, `PendLen` / `CoalFirst` / `HeavyFirst` tie-breaks, exact-100 leaf filtering, and subtle seeded score jitter).
   - Two-stage local polish (`repack_windows` 8,12 @ 30k on all variants → deep 16,20,24 @ 250k on top 2 survivors) followed by **in-block exact `crossover_plans`** across `[incumbent, variant_0..variant_5]` so partial wins on different sub-segments of a large block combine automatically.
   - `--blocks` mode focuses all 10 cores via `rayon` exclusively on high-gap zero-straddle blocks (`>= min_block_trips`, plus optional `--merge-pairs`).

### Full `docs/santas_list.txt` Results (all `VALID`, 68,247 trips, ADR-0001 verified)

| Stage | Command | Total time | Gap | vs `baseline-v7` | Runtime |
|---|---|---:|---:|---:|---:|
| `baseline-v7` | `nick_twyman_solution.json` | 10,245,623,617 | 47,771 | 0 | — |
| 1. `crossover` | `crossover … v7 v5 v4 v2 t09` (5 plans, 311,280 shared cuts, 4 switches) | 10,245,623,613 | 47,767 | −4 min | **0.08 s** |
| **2. `beam_lns --blocks` (Contender)** | `beam_lns … --blocks --min-block 50 --max-block 500 --width 256 --variants 6 --polish-windows 8,12,16,20,24 --polish-nodes 250000 --passes 1` | **10,245,623,582** | **47,736** | **−35 min** | 1,100.4 s |
| 3. `straddle_lns 36` check | `straddle_lns … --max-trips 36 --nodes 3000000 --passes 4` | 10,245,623,582 | 47,736 | −35 min (0 more) | 512.2 s |

All 3 block wins (−31 min total, ~10.3 min/block) came from Variant 1 (`openers=4, opener_window=10` + in-block crossover), breaking deep phase locks in large blocks that `baseline-v7`'s `openers=3, win=6` constructor + `straddle 44` could not escape.

### `check` output (`candidates/12-beam-in-lns.json`, committed compactly on this branch)

```
VALID
houses:      300000
trips:       68247
total time:  10245623582 min
lower bound: 10245575846 min
gap:         47736 min (0.0005%)
integral LB: 10245575846 min (gap 47736 min)
```

ADR-0001 invariants verified (`descending=True`, `farthest_last=True`). All 42 Rust unit & property tests pass (`cargo test --release`).

### How to reproduce

```bash
cargo build --release
git show baseline-v5:nick_twyman_solution.json > candidates/v5.json
git show baseline-v4:nick_twyman_solution.json > candidates/v4.json
git show baseline-v2:nick_twyman_solution.json > candidates/v2.json
./target/release/crossover docs/santas_list.txt candidates/12-xover.json \
  nick_twyman_solution.json candidates/v5.json candidates/v4.json candidates/v2.json
./target/release/beam_lns docs/santas_list.txt candidates/12-xover.json candidates/12-beam-in-lns.json \
  --blocks --min-block 50 --max-block 500 --width 256 --variants 6 \
  --polish-windows 8,12,16,20,24 --polish-nodes 250000 --passes 1 --verbose
./target/release/check docs/santas_list.txt candidates/12-beam-in-lns.json
```
