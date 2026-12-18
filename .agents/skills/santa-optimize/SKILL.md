---
name: santa-optimize
description: >-
  Iterative algorithmic optimization harness for Santa's Express Delivery Challenge.
  Use when diagnosing remaining lower-bound gaps, running proxy/full benchmark
  evaluations against the check binary, evolving new solver heuristics or
  improvement passes, or coordinating cross-machine optimization experiments.
---

# Santa Iterative Optimization (`santa-optimize`)

Disciplined *Diagnose -> Hypothesize -> Mutate -> Gate -> Keep/Revert* loop for
pushing `docs/santas_list.txt` below the current `origin/main` baseline.

## Hard Rules

1. **Preserve baselines**: Keep `Fill::Exact` in `src/solve.rs` and the
   validation in `src/check.rs` unchanged; other passes change only through their
   tickets. Add new strategies as separate modules/binaries or opt-in flags.
2. **ADR-0001 output invariants**: Keep house indexes descending inside every
   trip and list the farthest trip last.
3. **Judge is `check`**: Only plans reported `VALID` by
   `./target/release/check docs/santas_list.txt <plan.json>` count.
4. **Never auto-overwrite `nick_twyman_solution.json`**: Write all experiments
   under git-ignored `candidates/`.
5. **Cross-machine coordination**: Follow the Working rules in
   `.scratch/optimization/map.md` (single source of truth for ticket claims,
   integrator/PR flow, comment signing, contender plans, notes, and staging).

## Optimization Loop

### 1. Diagnose the Incumbent Plan
Inspect where and why the current best plan loses minutes against the fluid LB:

```bash
python3 .agents/skills/santa-optimize/scripts/analyze_gap.py \
  docs/santas_list.txt nick_twyman_solution.json
```

Use `--json` for structured output (top excess hotspots, long-span straddling
trips, per-weight lag/stranding statistics, coal-mod-5 profile).

### 2. Formulate One Falsifiable Hypothesis
Target a specific bottleneck exposed by `analyze_gap.py`—for example:
- Non-consecutive straddling trips across excess peaks (`src/straddle_lns.rs`).
- Frontier weight-class skew or rollout ranking (`src/balanced_beam.rs`).
- Wide exact opener-indexed MILP/CP-SAT windows (`tools/solvers/exact_window.py`).

### 3. Implement Additively & Unit-Test
Build and verify invariants on random manifests before running 300k benchmarks:

```bash
cargo test --release
```

### 4. Evaluate Through the Two-Tier Gate
Run Tier 1 (fast 3x10k proxy slices, <3s) before spending minutes on the full
300,000-house manifest:

```bash
# Constructive solver (proxy only first)
python3 .agents/skills/santa-optimize/scripts/eval_candidate.py \
  --name my-beam-v1 \
  --cmd "./target/release/balanced_beam {manifest} {out} --width 32 --branch 2 --children 16" \
  --proxy-only

# Improvement pass over nick_twyman_solution.json (full 300k gate)
python3 .agents/skills/santa-optimize/scripts/eval_candidate.py \
  --name my-straddle-v1 \
  --improve-cmd "./target/release/straddle_lns {manifest} {in_plan} {out} --max-trips 16 --nodes 250000" \
  --base-plan nick_twyman_solution.json
```

Every run logs to `candidates/experiments.tsv` (git-ignored).

### 5. Exact Solver Probing (Optional — requires Ticket 08 / PR #3)
Once `tools/solvers/exact_window.py` (Ticket 08) is present and its optional
`uv` Python 3.12 environment is set up (`tools/solvers/README.md`), you can run
window headroom probes or MILP/CP-SAT repacks:

```bash
tools/solvers/.venv/bin/python tools/solvers/exact_window.py slice-opt \
  --manifest docs/santas_list.txt --plan nick_twyman_solution.json \
  --mode hotspots --trips 30 --slices 5
```

### 6. Parallel Evolutionary Tournament (Antigravity-only)
`scripts/evolve_workflow.py` is **Antigravity-only** (it relies on Antigravity's
`run_workflow` tool and ephemeral `share` workspaces, which are not available in
Claude Code sessions). In Antigravity, invoke `run_workflow` with
[evolve_workflow.py](./scripts/evolve_workflow.py) to fan out parallel
algorithmic hypotheses.
