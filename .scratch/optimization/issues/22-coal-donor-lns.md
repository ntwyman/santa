# Coal + flanking-donor sparse LNS, and random-subset ruin-and-polish in blocks

Status: resolved
Labels: ready-for-agent

## Question

Ticket 18's coal-chain windows hit the lower bound at the root because they hold only coal-carrying and part-empty trips, so a 5-coal bundle has nowhere to move. Does adding the 2–3 nearest non-coal trips carrying 10 lbs or 5+5 lbs on each side of every coal trip open real moves? And does ruining a random 35% of a 60–180-trip block and re-polishing find anything our right-to-left builders miss?

From brainstorm issue #10 (Braveheart's ticket C). Starts after ticket 20's first step.

## Plan

- Extend `straddle_lns --mode coal` with a donor option rather than adding a binary.
- Random-subset ruin-and-polish inside blocks, accept only strict improvements, check with `check`.

## Answer

2026-12-19, Bauhaus. **No saving.** Both new neighbourhoods sit at their lower bound almost everywhere on `baseline-v11`.

New `straddle_lns` options (off by default, so existing runs are unchanged):
- `--mode coal --donors N`: windows of coal-carrying or part-empty trips, plus the N nearest full, coal-free trips holding a 5 or 10 lb house next to each one.
- `--mode random --seed N`: `max_trips` trips sampled at random from a stretch of `3 × max_trips` consecutive trips.

| Run on v11 | Windows tried | Improved | Time |
|---|---:|---:|---:|
| coal, donors 2, 24 trips | 1,419 | 0 | 0.5 s |
| coal, donors 2, 30 trips | 1,135 | 0 | 0.8 s |
| coal, donors 3, 32 trips | 1,419 | 0 | 1.5 s |
| coal, donors 3, 36 trips | 1,418 | 0 | 2.3 s |
| random, 24 trips, seeds 1–3 | about 2,900 each | 0 | < 0.3 s each |
| random, 32 trips, seed 7 | 2,125 | 0 | 0.2 s |

The runs are fast because the exact search stops at the root: each subset's lower bound already equals its cost. Giving coal groups donor trips to move into doesn't create slack; v11's coal is already where it needs to be.

### Reproduce

```bash
./target/release/straddle_lns docs/santas_list.txt nick_twyman_solution.json /tmp/cd.json \
  --mode coal --donors 3 --max-trips 36 --nodes 1000000 --passes 2
./target/release/straddle_lns docs/santas_list.txt nick_twyman_solution.json /tmp/rnd.json \
  --mode random --seed 7 --max-trips 32 --nodes 1000000 --passes 1
```
