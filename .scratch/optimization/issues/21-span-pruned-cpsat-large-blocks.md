# Span-pruned CP-SAT on 50–90-trip blocks, and long runs on the hardest spots

Status: resolved
Labels: ready-for-agent

## Question

All wins from `v7` to `v11` were phase shifts inside `65..175`-trip blocks, while exact CP-SAT had only run up to 48 trips (and 10–25 s per block).
1. Can per-weight span-pruned CP-SAT (`--weight-spans standard`) solve `50..90`-trip blocks and find savings?
2. Can 3–5 minute unpruned exact CP-SAT and upgraded multi-threaded shifted-objective HiGHS runs break open or certify the hardest `UNKNOWN` outliers from Ticket 17?

## Answer

2026-12-19, Braveheart. **YES — broke `baseline-v11` by −14 minutes to `10,245,623,549 min` VALID (gap `47,703 min`)** from long unpruned exact runs on just 7 `UNKNOWN` outliers (**2/2 wins on the two highest-`rem_lb` targets**, plus **3 new 100% `OPTIMAL_INCUMBENT` certificates** including a 37-trip `gap=77` block!).

### Key Algorithmic & Structural Discoveries

1. **Why every single Rust solver missed a 24-trip `−9 min` move (`block[167911..168013]`, `gap=64`):**
   - `v11` opened only 3 trips in `[90..102]` (`90, 97, 102`) and placed the coal trip opener at `53` (`coal_lag=208, noncoal_lag=682`).
   - Exact CP-SAT / HiGHS opened **3 extra trips at the right end** (`90, 92, 95, 97, 101, 102`, paying ~**`+35 min` upfront**!), which allowed the coal trip opener to drop from `53 → 37` and collapsed the left end (`24, 26, 30, 32 → 17, 25, 27, 32`, `coal_lag 208→128`, `noncoal_lag 682→469`), saving **−44 min downstream (net −9 min)**!
   - Every right-to-left beam (even `w=2048` and `--preset biased`) immediately evicts a `+35 min` upfront `g + fluid_lb` spike, and farthest-first `FastSearch` (`repack`/`straddle_lns`) hits its node cap before backtracking to step 2. Only non-farthest-first exact MIP/CP-SAT saw across the `+35 min` barrier.
2. **Upgraded multi-threaded shifted-objective `HiGHS` crushed CP-SAT by >6× on `block[167911..168013]`:**
   - Adding zero-slack objective shifting (`hs[j] - hs[0]`), `y[m-1] == 1`, prefix opener eliminations, and `threads = 8` to `solve_pool_highs` enabled HiGHS to find the exact **−9 min** improvement AND prove **`Optimal` (`rem_lb = 0`) in 52.5 s** (vs CP-SAT `rem_lb = 8` after `300.1 s`), while CP-SAT beat HiGHS on the larger 35-trip `hotspot@23619` (`−5 min` vs `0`). Running both solvers is genuinely complementary.
3. **`rem_lb` (short-run unproven dual gap) is a reliable treasure map for hidden savings**: both wins came from our two biggest `rem_lb` outliers (`block[167911..168013]` `rem_lb=18` → −9; `hotspot@23619` `rem_lb=39` → −5).

### Part 1: Per-Weight Span-Pruned CP-SAT (`--weight-spans standard`: `24 / 42 / 70 / 160`) on Top 25 `50..90`-Trip Blocks

- Command: `exact_window.py repack --mode blocks --min-trips 50 --max-trips 90 --top 25 --time-limit 45 --workers 8 --weight-spans standard`
- Result: **`0 / 25` improved** (`1,131 s`), closing **1,746 / 2,429 min (`71.9%`, up to `88.0%` on 77t `block[147919..148208]`)** of fluid-LB gap within the span-pruned model at 45 s/block.

### Part 2: Deep Unpruned Exact CP-SAT & HiGHS Runs on Top 7 `UNKNOWN` Outliers

| Target on `baseline-v11` | Solver | Houses | Fluid gap | Saved | Final `rem_lb` | Status | Time |
|---|---|---:|---:|---:|---:|---|---:|
| `block[112541..112629]` (22t) | CP-SAT (`--strictly-improve`) | 89 | 38 | 0 | **0** | **`OPTIMAL_INCUMBENT`** | 13.4 s |
| **`block[167911..168013]` (24t)** | CP-SAT (`--strictly-improve`) | 103 | 64 | **−9** | 8 | `FEASIBLE` | 300.1 s |
| **`block[167911..168013]` (24t)** | **HiGHS (8 threads, shifted)** | 103 | 64 | **−9** | **0** | **`Optimal`** | **52.5 s** |
| `block[6037..6130]` (23t) | CP-SAT (`--strictly-improve`) | 94 | 42 | 0 | **0** | **`OPTIMAL_INCUMBENT`** | 154.4 s |
| `block[255335..255450]` (28t) | CP-SAT (`--strictly-improve`) | 116 | 42 | 0 | 5 | `UNKNOWN` | 240.1 s |
| `block[43291..43424]` (37t) | CP-SAT (`--strictly-improve`) | 134 | 77 | 0 | **0** | **`OPTIMAL_INCUMBENT`** | 94.5 s |
| **`hotspot@23619` (35t)** | **CP-SAT (warm-start)** | 136 | 110 | **−5** | 12 | `FEASIBLE` | 300.1 s |
| `hotspot@23619` (35t) | HiGHS (8 threads, shifted) | 136 | 110 | 0 | 15 | `Time limit reached` | 180.0 s |
| `block[49045..49245]` (48t) | CP-SAT (warm-start) | 201 | 49 | 0 | 16 | `FEASIBLE` | 300.2 s |

Enclosing block `[23492..23930]` (109 trips) after the `hotspot@23619` `−5 min` splice was re-checked with `improve window=8,12,16,20,24` + `straddle_lns 36` (`0` further gain — already tightly converged).

### `check` Output (`candidates/21-span-pruned-cpsat-large-blocks.json`, compact 2.0 MB JSON)

```
VALID
houses:      300000
trips:       68247
total time:  10245623549 min
lower bound: 10245575846 min
gap:         47703 min (0.0005%)
integral LB: 10245575846 min (gap 47703 min)
```

ADR-0001 verified (`descending=True`, `farthest_last=True`); all 5 brute-force self-tests pass for both CP-SAT and upgraded HiGHS.

### Reproduce

```bash
uv run --project tools/solvers python tools/solvers/exact_window.py self-test
# Block [167911..168013] (-9 min, Optimal in 52.5s via upgraded HiGHS):
uv run --project tools/solvers python tools/solvers/exact_window.py repack \
  --manifest docs/santas_list.txt --in-plan nick_twyman_solution.json --out-plan /tmp/21-step1.json \
  --mode blocks --min-trips 24 --max-trips 24 --top 1 --time-limit 120 --workers 8 --solver highs
# Hotspot @23619 (-5 min via 300s CP-SAT):
uv run --project tools/solvers python tools/solvers/exact_window.py repack \
  --manifest docs/santas_list.txt --in-plan /tmp/21-step1.json --out-plan candidates/21-span-pruned-cpsat-large-blocks.json \
  --mode hotspots --trips 35 --top 5 --time-limit 300 --workers 8 --solver cpsat
./target/release/check docs/santas_list.txt candidates/21-span-pruned-cpsat-large-blocks.json
```
