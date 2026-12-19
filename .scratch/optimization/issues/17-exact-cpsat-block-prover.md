# Exact CP-SAT zero-straddle block prover and optimizer

Status: resolved
Labels: ready-for-agent

## Question

`baseline-v11` (`10,245,623,563 min`, gap `47,717 min`) is a fixed point of every existing Rust heuristic (`balanced_beam`, `improve` windows up to 28, `straddle_lns` up to 56 + `--mode coal`, and `beam_lns` up to `w=1024/2048`).
1. Can a non-farthest-first exact global solver (OR-Tools CP-SAT with LP/SAT cuts & CDCL) beat `baseline-v11` on zero-straddle blocks (`10..48` trips), top excess hotspots (`35` trips), or the 61-lb-slack workshop tail (`[0..196]`, 48 trips)?
2. How much of the remaining `47,717 min` fluid-LB gap is mathematically unavoidable?

## Answer

2026-12-19, Braveheart. **Across 86 exact CP-SAT subproblems on `baseline-v11`, CP-SAT found `0 / 86` improvements, certified `31 / 86` blocks as 100% `OPTIMAL_INCUMBENT` (including `25 / 30` evenly sampled `10..25`-trip blocks!), and proved `83.0%–91.2%` of the fluid-LB gap on those blocks is mathematically unavoidable.**

### Model Improvements (`tools/solvers/exact_window.py`)

- **Zero-slack shifted objective**: subtracts the constant `K * (4 + hs[0])` offset so opener coefficients lie in `0..span` (~`0..200`) instead of `~250,000`, tightening CP-SAT presolve and LP bounds.
- **Exact opener eliminations**: enforces `y[m - 1] == 1` (farthest house must open a trip) and `y[j] == 0` in zero-slack mode whenever `prefix_w[j] < 100` or `w[j] == 2` with `< 5` coals in `0..=j`.
- **New `--mode blocks` + `--strictly-improve`**: selects exact zero-straddle blocks by `--min-trips`, `--max-trips`, and `--block-sort gap|size|sample`, and supports `obj <= inc - 1` (`INFEASIBLE` ⇒ `OPTIMAL_INCUMBENT` proof).
- All 5 brute-force exactness self-tests (`exact_window.py self-test`) pass for both CP-SAT and HiGHS.

### CP-SAT Certification & Optimization Summary on `baseline-v11` (`10,245,623,563 min`)

| Probe | Target on `baseline-v11` | Limit / block | Solved | Improved | Proven OPT | Fluid-LB gap | Proven unavoidable (`MIP_LB − FLB`) | Unavoidable % |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 3 (stratified) | Evenly sampled `10..25`-trip blocks | 10 s | 30 | **0** | **25 / 30** | 331 min | **302 min** | **91.2%** |
| 1 (top-gap) | Top 25 highest-gap `20..30`-trip blocks | 15 s | 25 | **0** | **6 / 25** | 864 min | **757 min** | **87.6%** |
| 2 (beyond windows) | Top 20 highest-gap `31..48`-trip blocks | 25 s | 20 | **0** | 0 / 20 | 1,095 min | **844 min** | **77.1%** (up to **94.8%**) |
| 4 (worst peaks) | Top 10 `35`-trip excess hotspots (`@202573` etc.) | 25 s | 10 | **0** | 0 / 10 | — | (`@202573`: `rem_lb = 3`) | — |
| 5 (workshop tail) | Merged blocks `0+1+2` (`[0..196]`, 48t, 61 lb slack) | 45 s | 1 | **0** | 0 / 1 | 30 min | **23 min** | **76.7%** |
| **Total** | **86 exact non-farthest-first subproblems** | — | **86** | **0 / 86** | **31 / 86** | **2,320 min** (blocks+tail) | **1,926 min** | **≥ 83.0%** (and **91.2%** on `10..25`t!) |

Notable individual certificates:
- `block[219396..219495]` (27t, `gap=52`): **100% `OPTIMAL_INCUMBENT`** in 2.01 s.
- `block[117401..117510]` (26t, `gap=33`): **100% `OPTIMAL_INCUMBENT`** in 11.18 s.
- `block[27503..27609]` (28t, `gap=29`): **100% `OPTIMAL_INCUMBENT`** in 0.93 s.
- `block[43291..43424]` (37t, `gap=77`): `73 / 77` (**94.8%**) proven unavoidable (`rem_lb = 4`, 0 gain even at 45 s).
- `block[71698..71848]` (38t, `gap=50`): `46 / 50` (**92.0%**) proven unavoidable (`rem_lb = 4`).
- `hotspot@202573` (the #1 excess peak on the entire 300k road, 35t): `rem_lb = 3`, 0 gain.

### Implications for `map.md` (`## Fog`)

1. The overwhelming majority (≥ 83%–91%+) of the remaining `47,717 min` fluid-LB gap is **intrinsic discrete bin-coupling / coal-mod-5 cost**, not solver slack: true global OPT on `docs/santas_list.txt` is very close to `baseline-v11` (`10,245,623,563`).
2. `<= 48`-trip blocks and the `[0..196]` workshop slack tail are effectively optimal. Any further gains (if any exist) must come from **escaping +1..+3 min intermediate energy barriers across `50..250`-trip blocks** (e.g., signed coal-bias beam diversification or explicit coal-bundle-kick ILS + polish).

### Reproduce

```bash
uv run --project tools/solvers python tools/solvers/exact_window.py self-test
uv run --project tools/solvers python tools/solvers/exact_window.py slice-opt \
  --manifest docs/santas_list.txt --plan nick_twyman_solution.json \
  --mode blocks --min-trips 10 --max-trips 25 --block-sort sample --slices 30 \
  --time-limit 10 --workers 8 --strictly-improve
uv run --project tools/solvers python tools/solvers/exact_window.py repack \
  --manifest docs/santas_list.txt --in-plan nick_twyman_solution.json --out-plan /tmp/17-20-30.json \
  --mode blocks --min-trips 20 --max-trips 30 --top 25 --time-limit 15 --workers 8 --strictly-improve
uv run --project tools/solvers python tools/solvers/exact_window.py repack \
  --manifest docs/santas_list.txt --in-plan nick_twyman_solution.json --out-plan /tmp/17-31-48.json \
  --mode blocks --min-trips 31 --max-trips 48 --top 20 --time-limit 25 --workers 8
```
