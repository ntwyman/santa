# 08: Symmetry-free opener-indexed MILP/CP-SAT for headroom and wide/straddling repacks

Type: research
Status: resolved
Blocked by: none

## Question

`baseline-v2` (gap 48,171 min) uses per-suffix fluid bounds and pure-Rust branch-and-bound on consecutive-`i_max` windows up to 20 trips. Using a symmetry-free opener-indexed formulation (`x_{i,j} ∈ {0,1}`: house `i` rides on the trip opened at `j`, with exact-100 and `coal == 5·c5_j` cuts in OR-Tools CP-SAT / HiGHS), how much of the remaining 48,171-min gap is provably unavoidable vs. closable on wide (25–60 trip) and straddling-cut windows, and can exact repacking save minutes below `baseline-v2`?

## Done when

`tools/solvers/exact_window.py` passes brute-force exactness self-tests, reports MIP lower bounds and savings across hotspot, straddling, and long-span windows of `baseline-v2`, and any improved candidate is verified VALID by `check`.

## Answer

**Over 88–100% of the fluid-LB gap at `baseline-v2`'s worst windows is mathematically unavoidable within those windows; small savings exist (`−2 min` at `hotspot@202577` on a 30-trip window).**

### Isolated Python Toolchain (`tools/solvers/`)

Completely decoupled from the Rust crate (`cargo build` does not depend on `tools/solvers/`):
- `tools/solvers/pyproject.toml` + `uv.lock` + `README.md` (`uv sync --project tools/solvers`, Python 3.12, `highspy 1.16.1`, `ortools 9.15.6755`).
- `tools/solvers/exact_window.py`: symmetry-free opener-indexed formulation (`x_{i,j} ∈ {0,1}` for `i <= j`, `y_j = x_{j,j}`, objective `Σ (3 + j + 1) y_j`, zero big-M, suffix fluid-LB cuts, and exact-pool `coal == 5·c5_j` cuts + warm-start hints).
- `exact_window.py self-test`: **5/5 matched brute-force OPT** (`21C441C`, `99999`, `77777`, `98C76C54C3`, `9C897C6C87`) on both CP-SAT and HiGHS.

### Coupled MIP Lower-Bound Probes on `baseline-v2` (`exact_window.py slice-opt`, CP-SAT, 8 workers)

| Window family | Windows probed | Total fluid-LB gap | Saved vs `baseline-v2` | Max remaining gap to MIP LB | Proven unavoidable share |
|---|---:|---:|---:|---:|---:|
| `long-span` (22 trips, spans 171–238) | 5 | 61 min | 0 | **0 min** (5/5 `OPTIMAL`) | **100.0%** |
| `straddle` (25 trips around top excess peaks) | 5 | 531 min | 0 | **61 min** | **≥ 88.5%** (470/531) |
| `hotspots` (30 consecutive trips around top peaks) | 5 | 537 min | **2 min** (`@202577`) | **39 min** | **≥ 92.4%** (496/537) |

### Key Conclusions

1. **Coal-mod-5 drives long spans**: `baseline-v2` has `68,245 / 68,247` trips with `coal % 5 == 0`, giving coal (`2 lb`) a mean lag of **27.95 houses** (max trip span 238), yet the 5 longest-span 22-trip bridge windows are already proven **100% optimal**.
2. **Local window headroom is small (not a global bound)**: Within each probed window, holding the rest of `baseline-v2` fixed, ≥ 88–100% of that window's fluid-LB gap is unavoidable—so further window re-packing of these hotspots has little headroom. This does **not** bound the global optimum, because a different global plan elsewhere can change which houses fall into each window.
3. **Wider windows still find small wins** (`−2 min` at `hotspot@202577`), which motivated the faster 10-core zero-slack coal-pruned Rust BnB in Ticket 10 (`−193 min` across the whole road in ~2.8 min).

### How to reproduce

```bash
uv sync --project tools/solvers
tools/solvers/.venv/bin/python tools/solvers/exact_window.py self-test
tools/solvers/.venv/bin/python tools/solvers/exact_window.py slice-opt \
  --manifest docs/santas_list.txt --plan nick_twyman_solution.json \
  --mode hotspots --trips 30 --slices 5 --time-limit 12 --workers 8
```
