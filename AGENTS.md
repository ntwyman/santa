## Project

This is a solver for Santa's Express Delivery Challenge, written in Rust.

- **Domain and cost model**: read `CONTEXT.md` before changing the solver or the checker.
- **Optimization work**: read `.scratch/optimization/map.md` before you start. It holds the baseline score, what's been learned, and the working rules. Then claim one ticket in `.scratch/optimization/issues/`.
- **Baseline**: `nick_twyman_solution.json` is the submission. Replace it only with a plan that `check` reports VALID with a strictly lower total time.

## Agent skills

### Issue tracker

Issues are tracked as local markdown files under `.scratch/<feature>/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Uses the five default triage labels (needs-triage, needs-info, ready-for-agent, ready-for-human, wontfix). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `CONTEXT.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
