# Deep high-opener block Beam-in-LNS with in-block straddle polish and cut-breaking pair merges

Status: resolved
Labels: ready-for-agent

## Question

In Ticket 12, `beam_lns --blocks` at `width=256` saved **−31 min** across 3 large zero-straddle blocks on `baseline-v7`, and **all 3 wins (~10.3 min/block)** came from a single variant (`openers=4, opener_window=10`). The other 5 variants (`openers=2..3, opener_window=5..8`) had zero wins because `baseline-v7`/`v9` were already built with `w=512..1024` at `openers=3, opener_window=6` and polished with `straddle_lns 36/44`.

Can we push `baseline-v9`/`v10` (`10,245,623,572 min`) significantly further by:
1. Adding a `--preset deep` variant bank focused on wider opener diversity (`openers=4..6, opener_window=10..16`) and wider packing fanout (`branch=4, children=48`)?
2. Adding **in-block `straddle_lns` polish** (Bauhaus's suggestion: polishing Stage-2 survivors with `straddle 36` before comparing and crossing over)?
3. Fixing the structural coal-bundle blind spots in `sub_dfs` via **Exact 5-Coal-Bundle Super-Item Branching** + **`TieBreak::CoalMod5`**?
4. Running **`--blocks --pairs-only`** to test whether merging adjacent zero-straddle blocks breaks suboptimal cuts?

## Answer

2026-12-19, Braveheart. **Yes — `10,245,623,563 min` VALID (gap `47,717 min`, −9 min below `baseline-v10`, −10 min below `baseline-v9`)**, powered by **Exact 5-Coal-Bundle Super-Item Branching + `TieBreak::CoalMod5`**, which unlocked **63- and 73-trip-wide phase shifts** inside 126- and 175-trip zero-straddle blocks.

### Key Algorithmic Finding: Farthest-Coal-Bundle Dominance + `CoalMod5`

Diagnosing Ticket 12's −15/−18 min block wins showed they were ~40-trip **5-coal bundle phase shifts** (`coal_lag` −195). Our earlier `sub_dfs` had two blind spots:
1. **Coal-bundle blindness**: `sub_dfs` branched over the top `branch=3` farthest individual classes, so whenever coal (`2 lb`, 10% of houses) lay behind 3 other classes—or required 5 levels of recursion without `mod 5` pruning—5-coal fills (`10 lb`) were never even generated.
2. **Tie-break eviction**: when a 5-coal bundle reached 30–40 houses below `t`, `sub_apply` lowered `t` and placed ~35 non-coal houses in `pend`, causing `TieBreak::PendLen` and `Reverse(t)` to evict the state on any `g + h` tie.

**Farthest-Coal-Bundle Dominance Theorem**: For any fixed opener `h_open` and any exact-100 trip containing `5m` coal houses (`m >= 0`), replacing any non-farthest coal house `< h_open` with a farther available coal house `< h_open` leaves all trip weights identical (`2 lb`) and can only reduce or preserve every future trip's `i_max`. Hence taking the `5m - 1_{w[h_open]==2}` **farthest available coal houses** `< h_open` is provably dominant.

Implementing explicit atomic `(0, 5, 10)` coal-bundle branching (or `(4, 9)` extra coals for coal openers) + pure mod-5 non-coal DFS + `TieBreak::CoalMod5` (penalizing only `coal_in_pend` and breaking remaining ties by `Reverse(g)` before `Reverse(t)`) immediately broke `baseline-v10`:

### Experimental Progression (`docs/santas_list.txt`)

| Stage | Config | Input | Output | Saved | Improved / Tried | Wall time |
|---|---|---:|---:|---:|---:|---:|
| A1 (pre-coal-bundle) | `--blocks --min-block 80 --top 60 --width 512 --preset deep --variants 8 --polish-straddle 36` | 10,245,623,573 (`v9`) | 10,245,623,573 | 0 | 0 / 60 | 1,035.2 s |
| **C1 (5-coal-bundle + `CoalMod5`)** | `--blocks --min-block 40 --max-block 180 --top 150 --width 384 --preset deep --variants 6 --polish-straddle 36` | 10,245,623,572 (`v10`) | **10,245,623,569** | **−3** | 1 / 150 (`V0` won) | 1,153.4 s |
| **C2 (5-coal-bundle `V0` wide)** | `--blocks --min-block 30 --max-block 450 --width 512 --preset deep --variants 1 --polish-straddle 36` | 10,245,623,569 | **10,245,623,563** | **−6** | 2 / 762 (`V0` won) | 866.7 s |
| C3 (cut-breaking pairs) | `--blocks --pairs-only --min-block 30 --max-block 280 --top 250 --width 384 --preset deep --variants 1 --polish-straddle 36` | 10,245,623,563 | 10,245,623,563 | 0 | 0 / 500 | 977.1 s |

Winning blocks (`v10` → `15-deep-block-beam-lns.json`, **−9 min total**):
- `[14002..14763]` (175 trips): `2,517,405 → 2,517,401` (**−4 min**, `diff_trips = 73`)
- `[46405..46950]` (126 trips): `5,881,628 → 5,881,623` (**−5 min**, `diff_trips = 63`)

Note on zero-straddle cuts: across all 1,779 blocks of `baseline-v10`, the sum of per-block fluid LBs is `47,725` vs global `47,726` (only 1 min of fluid LB loss across 1,778 cuts), consistent with Stage C3's `0/500` result on merged adjacent pairs.

### `check` Output (`candidates/15-deep-block-beam-lns.json`, compact 2.0 MB JSON)

```
VALID
houses:      300000
trips:       68247
total time:  10245623563 min
lower bound: 10245575846 min
gap:         47717 min (0.0005%)
integral LB: 10245575846 min (gap 47717 min)
```

ADR-0001 verified (`descending=True`, `farthest_last=True`); all 43 unit & property tests pass (`cargo test --release`).

### Reproduce

```bash
cargo build --release --bins
./target/release/beam_lns docs/santas_list.txt nick_twyman_solution.json /tmp/15-c1.json \
  --blocks --min-block 40 --max-block 180 --top 150 --width 384 --preset deep --variants 6 \
  --polish-windows 8,12,16,20,24 --polish-nodes 250000 --polish-straddle 36 --polish-straddle-nodes 1000000 --passes 1 --verbose
./target/release/beam_lns docs/santas_list.txt /tmp/15-c1.json candidates/15-deep-block-beam-lns.json \
  --blocks --min-block 30 --max-block 450 --width 512 --preset deep --variants 1 \
  --polish-windows 8,12,16,20,24 --polish-nodes 250000 --polish-straddle 36 --polish-straddle-nodes 1000000 --passes 1 --verbose
./target/release/check docs/santas_list.txt candidates/15-deep-block-beam-lns.json
```
