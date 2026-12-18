# Exact Solver Companion (`tools/solvers`)

Separate Python 3.12 toolchain for Ticket 08 (`exact_window.py`) using
**OR-Tools CP-SAT** (`ortools`) and **HiGHS** (`highspy`). The Rust crate and
`cargo build` do **not** depend on this directory.

## Setup

Requires [`uv`](https://docs.astral.sh/uv/):

```bash
uv sync --project tools/solvers
```

This creates a local, git-ignored virtual environment at `tools/solvers/.venv/`
pinned to Python 3.12 (`>=3.12,<3.13`).

## Usage

```bash
# Exactness self-test against brute-force OPT on small manifests
tools/solvers/.venv/bin/python tools/solvers/exact_window.py self-test

# Measure closable headroom (exact OPT & MIP lower bound) on baseline-v2 windows
tools/solvers/.venv/bin/python tools/solvers/exact_window.py slice-opt \
  --manifest docs/santas_list.txt --plan nick_twyman_solution.json \
  --mode hotspots --trips 30 --slices 5 --time-limit 15 --workers 8

# Repack hotspot, straddle, or long-span windows of an existing plan
tools/solvers/.venv/bin/python tools/solvers/exact_window.py repack \
  --manifest docs/santas_list.txt --in-plan nick_twyman_solution.json \
  --out-plan candidates/08-repack.json --mode hotspots --trips 30 --top 15
```
