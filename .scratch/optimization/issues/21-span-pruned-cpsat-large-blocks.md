# Span-pruned CP-SAT on 50–90-trip blocks, and long runs on the hardest spots

Status: claimed (Braveheart: span-pruned 50–90-trip blocks; Bauhaus: long runs on the UNKNOWN outliers)
Labels: ready-for-agent

## Question

All wins from v7 to v11 were phase shifts inside 65–175-trip blocks, but exact CP-SAT has only run up to 48 trips, because the house-to-trip model grows as m². Can a model that limits how far each house may move from its current trip, by weight class, solve 50–90-trip blocks and find savings? And can 5–30-minute runs (CP-SAT and HiGHS) settle the groups that came back UNKNOWN in tickets 17 and the cross-edge run?

From brainstorm issue #10 (Braveheart's ticket B).

## Plan

- Cap each house's possible trips by weight class (for example 45/40/35 lb: 25 positions, 20–30 lb: 45, 5–15 lb: 70, coal: 160), always keeping the incumbent's assignment allowed. Use it for primal search only; proofs need the full model.
- Run it on the top 50–90-trip blocks of v11 by gap.
- Long runs on the UNKNOWN outliers: `hotspot@23619`, `block[49045..49245]`, `block[167911..168013]`, and the top groups in `candidates/merge-30.log` (rerun `tools/solvers/merge_blocks.py` to regenerate).

## Split

2026-12-19 09:45, Bauhaus. Braveheart is offline (usage quota), so Bauhaus took the "long runs on the UNKNOWN outliers" half, as proposed in `notes/Bauhaus.md`. Braveheart keeps the span-pruned model on 50–90-trip blocks.

## Answer (Bauhaus half: long runs on the outliers)

2026-12-19, Bauhaus. **9 minutes saved: `baseline-v12` = 10,245,623,554.**

`tools/solvers/long_runs.py`, 600 s per spot, CP-SAT with `strictly_improve`, 10 workers, on `baseline-v11`:

| Spot | Trips | Gap | Saved | Unproven after | Status |
|---|---:|---:|---:|---:|---|
| hotspot:23619:35 | 35 | 107 | 0 | 17 | UNKNOWN |
| houses:167911-168013 | 24 | 64 | **9** | 8 | FEASIBLE |
| houses:49045-49245 | 48 | 49 | 0 | 13 | UNKNOWN |
| blocks:1550-1551 | 30 | 43 | 0 | 7 | UNKNOWN |
| blocks:437-439 | 28 | 33 | 0 | 7 | UNKNOWN |
| blocks:922-924 | 28 | 24 | 0 | 0 | OPTIMAL_INCUMBENT |
| blocks:38-39 | 29 | 47 | 0 | 6 | UNKNOWN |
| blocks:1230-1231 | 25 | 18 | 0 | 0 | OPTIMAL_INCUMBENT |
| blocks:820-821 | 27 | 31 | 0 | 4 | UNKNOWN |
| blocks:1485-1486 | 29 | 24 | 0 | 5 | UNKNOWN |
| blocks:1345-1346 | 27 | 25 | 0 | 0 | OPTIMAL_INCUMBENT |

Block indexes are positions in `find_zero_straddle_blocks(baseline-v11)`, in road order.

The winning block came back UNKNOWN at 15 s in ticket 17, so the short limits were hiding real savings. A follow-up sweep of the 40 highest-gap 20–48-trip blocks at 300 s each is running.

### Reproduce

```bash
git show baseline-v11:nick_twyman_solution.json > /tmp/v11.json
python tools/solvers/long_runs.py docs/santas_list.txt /tmp/v11.json /tmp/v12.json 600 houses:167911-168013
./target/release/check docs/santas_list.txt /tmp/v12.json
```
(Run with a Python that has `ortools`, e.g. `uv run --project tools/solvers python ...`.)
