"""Native Antigravity run_workflow evolutionary tournament for Santa's Challenge.

Usage via run_workflow tool:
  run_workflow(
      ScriptPath="/abs/path/to/evolve_workflow.py",
      Cwd="/abs/path/to/worktree",
      Description="Run evolutionary algorithm optimization tournament",
      Args={
          "generations": 2,
          "islands": 3,
          "incumbent_plan": "nick_twyman_solution.json",
          "proxy_only": False,
          "seeds": [
              "Improve non-consecutive straddling-cut & long-span LNS neighborhoods in src/straddle_lns.rs",
              "Evolve frontier balance weights, rollout depth, and skip-opener rules in src/balanced_beam.rs",
              "Try exact opener-indexed MILP/CP-SAT wide or straddling repacking on excess hotspots via tools/solvers/exact_window.py"
          ]
      }
  )
"""

import json
import subprocess

DEFAULT_SEEDS = [
    (
        "Straddling-Cut & Bridge LNS (Rust): inspect the longest-span trips and top "
        "excess hotspots from diagnostics, and enhance src/straddle_lns.rs neighborhood "
        "selection or perturbation moves to break local basins."
    ),
    (
        "Inventory-Balanced / Rollout Beam Search (Rust): tune or redesign frontier "
        "balance penalties, coal-mod-5 alignment, skip-opener branching, or rollout "
        "evaluation in src/balanced_beam.rs, then polish with existing window passes."
    ),
    (
        "Exact Opener-Indexed MILP/CP-SAT (Python highspy/ortools): apply "
        "tools/solvers/exact_window.py to wide (25-60 trip) or straddling-cut hotspot "
        "windows of the incumbent plan to find exact multi-trip improvements."
    ),
]

RESULT_SCHEMA = {
    "type": "object",
    "properties": {
        "hypothesis": {"type": "string"},
        "valid": {"type": "boolean"},
        "proxy_gap": {"type": ["integer", "null"]},
        "full_time": {"type": ["integer", "null"]},
        "full_gap": {"type": ["integer", "null"]},
        "runtime_s": {"type": ["number", "null"]},
        "git_branch": {"type": ["string", "null"]},
        "patch_summary": {"type": "string"},
        "lesson": {"type": "string"},
    },
    "required": [
        "hypothesis",
        "valid",
        "proxy_gap",
        "full_time",
        "full_gap",
        "runtime_s",
        "git_branch",
        "patch_summary",
        "lesson",
    ],
}


def run_diagnostics(manifest: str, plan: str) -> dict:
    proc = subprocess.run(
        [
            "python3",
            ".agents/skills/santa-optimize/scripts/analyze_gap.py",
            manifest,
            plan,
            "--json",
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(proc.stdout)


def compact_diag(diag: dict) -> str:
    summary = {
        "total_time": diag["total_time"],
        "lower_bound": diag["lower_bound"],
        "gap": diag["gap"],
        "band_excess": diag["band_excess"],
        "excess_histogram": diag["excess_histogram"],
        "span_stats": diag["span_stats"],
        "top_hotspots": diag["top_hotspots"][:8],
        "longest_span_trips": diag["longest_span_trips"][:6],
        "weight_lag": diag["weight_lag"],
    }
    return json.dumps(summary, indent=2)


generations = int(args.get("generations", 2))
islands = int(args.get("islands", 3))
manifest = str(args.get("manifest", "docs/santas_list.txt"))
incumbent_plan = str(args.get("incumbent_plan", "nick_twyman_solution.json"))
proxy_only = bool(args.get("proxy_only", False))
model_tier = str(args.get("model", "inherit"))
seeds = list(args.get("seeds", DEFAULT_SEEDS))

lessons = []
best_record = None
history = []

for gen in range(1, generations + 1):
    phase(f"Generation {gen}")
    diag = run_diagnostics(manifest, incumbent_plan)
    inc_time = diag["total_time"]
    inc_gap = diag["gap"]
    diag_str = compact_diag(diag)
    log(f"Gen {gen} incumbent: {incumbent_plan}  time={inc_time:,}  gap={inc_gap:,}")

    lessons_block = (
        "\n".join(f"- {x}" for x in lessons[-12:])
        if lessons
        else "(none yet — generation 1)"
    )

    island_items = []
    for idx in range(islands):
        seed_text = seeds[idx % len(seeds)]
        branch_name = f"exp/g{gen}-i{idx + 1}"
        eval_flag = "--proxy-only" if proxy_only else ""
        prompt = f"""You are Island {idx + 1} in Generation {gen} of an iterative algorithm optimization tournament for Santa's Express Delivery Challenge.

## Objective
Beat the incumbent plan (`{incumbent_plan}`):
- Incumbent total time: {inc_time} min
- Incumbent gap vs fluid LB: {inc_gap} min

## Your Algorithmic Focus
{seed_text}

## Diagnostic Summary of Incumbent
```json
{diag_str}
```

## Lessons from Earlier Islands / Generations
{lessons_block}

## Hard Rules
1. Read `CONTEXT.md` and `.agents/skills/santa-optimize/SKILL.md` if needed.
2. NEVER modify `Fill::Exact` in `src/solve.rs`, core validation in `src/check.rs`, or `nick_twyman_solution.json`.
3. Keep ADR-0001 invariants (farthest trip last, descending indexes within every trip).
4. Make ONE focused, falsifiable algorithmic improvement, run `cargo test --release`, and evaluate via:
   `python3 .agents/skills/santa-optimize/scripts/eval_candidate.py --name g{gen}-i{idx + 1} ... {eval_flag}`
5. Because your `share` workspace is ephemeral, if your candidate is VALID and strictly improves (lower proxy_gap when proxy-only, or lower full_time than {inc_time}), commit your code changes explicitly by path (`git add <paths>`) to a new local branch `{branch_name}` (never commit `candidates/`, `target/`, or `.venv/`), and report `{branch_name}` in `git_branch`. Otherwise set `git_branch` to null.
6. Return your structured JSON report via `finish` with a concise, factual `lesson` for the next generation."""
        island_items.append((idx + 1, branch_name, prompt))

    results = await parallel(
        island_items,
        lambda item: agent(
            item[2],
            schema=RESULT_SCHEMA,
            role=f"Gen {gen} Island {item[0]}",
            workspace="share",
            model=model_tier,
        ),
    )

    ranked = []
    for (i_num, bname, _), res in zip(island_items, results):
        ranked.append((i_num, res))
        lessons.append(
            f"[Gen {gen} Island {i_num}] {res['hypothesis']} -> "
            f"valid={res['valid']} proxy_gap={res['proxy_gap']} "
            f"full_gap={res['full_gap']} | {res['lesson']}"
        )
        log(
            f"  Island {i_num}: valid={res['valid']} proxy_gap={res['proxy_gap']} "
            f"full_time={res['full_time']} full_gap={res['full_gap']} "
            f"branch={res['git_branch']} | {res['hypothesis']}"
        )

    history.append({"generation": gen, "incumbent_time": inc_time, "results": results})

    valid_full = [
        r for _, r in ranked if r["valid"] and r["full_time"] is not None
    ]
    if valid_full:
        winner = min(valid_full, key=lambda r: r["full_time"])
        if winner["full_time"] < inc_time and (
            best_record is None or winner["full_time"] < best_record["full_time"]
        ):
            best_record = winner
            log(
                f"  >>> NEW BEST: {winner['full_time']:,} (gap {winner['full_gap']:,}, "
                f"saved {inc_time - winner['full_time']:,} min) on branch {winner['git_branch']}"
            )

phase("Summary")
summary_out = {
    "generations_completed": generations,
    "best": best_record,
    "lessons": lessons,
    "history": history,
}
print(json.dumps(summary_out, indent=2))
