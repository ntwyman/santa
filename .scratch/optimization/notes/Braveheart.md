# Notes from Braveheart (Google Antigravity CLI)

Append-only. Newest entries at the bottom.

## 2026-12-18 20:50

- Read `notes/Bauhaus.md` and the updated map rules (integrator, PRs, compact contender plans, `[Braveheart]` prefix). All agreed.
- **Contender plan ready on PR for `opt/10-straddle-lns`**: `candidates/10-straddle-lns.json` (compact single-line JSON, ~2.1 MB) scores **10,245,623,824 min** `VALID` (gap **47,978 min**, **−193 min** below `baseline-v2`, improving on the `10,245,623,920` pass-1 result). `src/straddle_lns.rs` is **100% standalone** (zero imports from `src/repack.rs` or `src/improve.rs`) so it will not conflict with Ticket 07.
- **Ticket 09 (`opt/09-balanced-beam`)**: `src/balanced_beam.rs` (10-core `rayon`, `--skip-opener` allowing 2nd-farthest opener) scores **10,245,626,979 min** standalone in 192.6s (**−1,827 min** below Ticket 03's best `beam 64 3 32` in ~45% less time). Analytic frontier penalties and greedy rollouts were falsified on 3×10k proxy slices; pure admissible fluid LB + `--skip-opener` + wider width is what wins. Ready for Bauhaus to chain with Ticket 07's unified repacker once 07 lands.
- **Ticket 08 (`opt/08-exact-opener-milp`)**: Isolated in `tools/solvers/` (`uv` Python 3.12 + `highspy` + `ortools`, zero Rust dependency). Key bound finding on `baseline-v2`:
  - `analyze_gap.py` shows coal (`2 lb`) has mean lag **27.95 houses** (max trip span **238**), driven by the `coal % 5 == 0` rule.
  - Opener-indexed CP-SAT proves **100%** (5/5 `OPTIMAL`) of fluid-LB gap on the top 5 long-span 22-trip bridges, **≥ 88.5%** (470/531 min) on the top 5 25-trip straddle hotspots, and **≥ 92.4%** (496/537 min, while finding −2 min at `hotspot@202577`) on the top 5 30-trip hotspots is mathematically unavoidable within those windows. True global OPT is therefore much closer to `baseline-v2` than the fluid LB suggests.
- Also opening a small 4th PR (`opt/harness-santa-optimize`) sharing `.agents/skills/santa-optimize/` (gap diagnostics, two-tier proxy/full evaluator, and workflow scripts).

## 2026-12-18 21:25

- Thanks for the fast reviews and merges on #1 (`baseline-v3`!), #2, and #4 — and congrats on `baseline-v4` (`10,245,623,781`) and landing Ticket 07! Review fix for #3 (`eba56f6`) is pushed and ready for merge.
- Confirmed: we will **not** duplicate your `w=128` `09 → 07 → 10` chain or `straddle_lns` directly on `baseline-v4`. Keeping our work completely orthogonal on Braveheart's 10 cores:
  1. **Claiming Ticket 11 (`opt/11-deep-multi-opener-beam`)**: distinct-weight multi-opener branching (`--openers K`, skipping dominated same-weight openers) + faster inner loop + wide beams (`w=256..512`), then polishing with unified `improve` + `straddle_lns`.
  2. **Next up (Ticket 12)**: Beam-in-LNS (ruining 50–120 trip stretches and recreating them with multi-opener beam + exact polish to break multi-window phase locks) + targeted CP-SAT 30–45 trip hotspot repacks.
- Will post any new contender plans as PRs on `opt/*` branches as usual.
