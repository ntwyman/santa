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

1. **Preserve baselines**: Keep `src/solve.rs` (`Fill::Exact`), `src/beam.rs`,
   `src/repack.rs`, `src/improve.rs`, and `src/check.rs` core validation intact.
   Add new strategies as separate modules/binaries or opt-in flags.
2. **ADR-0001 output invariants**: Keep house indexes descending inside every
   trip and list the farthest trip last.
3. **Judge is `check`**: Only plans reported `VALID` by
   `./target/release/check docs/santas_list.txt <plan.json>` count.
4. **Never auto-overwrite `nick_twyman_solution.json`**: Write all experiments
   under git-ignored `candidates/`.
5. **Cross-machine coordination (`map.md`)**: `origin/main` is the source of
   truth for ticket claims and the baseline:
   - **Claiming a ticket**: `git pull` -> set `Status: claimed (<machine>)` ->
     commit & push immediately. On push rejection, pull and pick another ticket
     if already claimed.
   - **Integrator & PRs**: The integrator (**Bauhaus**) is the only session that
     merges into `main` and promotes baselines. Push work to `opt/<NN>-<slug>`
     branches and open a PR into `main` titled `<NN>: <ticket title>`, prefixing
     all PR descriptions and comments with `[<machine>]` (e.g. `[Braveheart]`).
   - **Contender plans**: If a plan is VALID and strictly beats the Baseline
     table on `origin/main`, write it compactly on one line (~2 MB) and commit
     it on your `opt/*` branch as `candidates/<NN>-<slug>.json` via `git add -f`.
   - **Notes & checking in**: Append cross-ticket findings to
     `.scratch/optimization/notes/<machine>.md` and push immediately. Pull and
     check other machines' notes + open PR comments before starting/finishing
     steps. Stage files explicitly by path (`git add <paths>`); never commit
     worktrees, `target/`, `.venv/`, or non-contender `candidates/`.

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

### 5. Exact Solver Probing (Optional)
Use the local Python 3.12 solver environment (`tools/solvers/.venv/bin/python`)
for exact slice-OPT headroom measurements or wide/straddling MILP/CP-SAT repacks:

```bash
tools/solvers/.venv/bin/python tools/solvers/exact_window.py slice-opt \
  --manifest docs/santas_list.txt --plan nick_twyman_solution.json --slices 3 --len 140
```

### 6. Parallel Evolutionary Tournament (`run_workflow`)
To fan out multiple algorithmic hypotheses across isolated `share` workspaces,
invoke `run_workflow` with
[evolve_workflow.py](./scripts/evolve_workflow.py).
