# Coal-chain LNS: exact re-pack of sparse coal and slack trips across whole blocks

Status: resolved
Labels: ready-for-agent

## Question

Only about 9% of trips carry coal, and only trips that carry coal or have free capacity can change cost when re-packed. Can an exact re-pack of a sliding window over *only those trips* (skipping the full, coal-free trips in between) improve `baseline-v11`? Such a window spans 100–300 trips of road with 24–36 trips in it, which neither `improve window=28` nor `straddle_lns --max-trips 56` can see.

Idea from Braveheart's note of 2026-12-19 03:47.

## Plan

- Add `NeighborhoodMode::Coal` to `src/straddle_lns.rs` (not part of `All`, so existing runs don't change) and `--mode coal` to the binary.
- Interesting trips: any trip holding a coal house, or any trip under 100 lbs. Windows of `max_trips` consecutive interesting trips, stride `max_trips/2`.
- Run on `baseline-v11` at 24, 32 and 40 trips.

## Answer

2026-12-19, Bauhaus. **No saving: every coal-chain window of `baseline-v11` is already at the exact search's lower bound.**

`straddle_lns --mode coal` on `baseline-v11` (`nick_twyman_solution.json`, 10,245,623,563):

| `--max-trips` | Windows | Improved | Time |
|---:|---:|---:|---:|
| 24 | 473 | 0 | 0.01 s |
| 32 | 354 | 0 | 0.01 s |
| 48 | 236 | 0 | 0.02 s |
| 64 | 177 | 0 | 0.02 s |
| 96 | 118 | 0 | 0.03 s |

The runs take milliseconds because `repack_subset` stops at the root: the subset's lower bound already equals its current cost. So within each window of coal-carrying and part-empty trips, no re-pack that keeps those trips' farthest-first structure can save anything. The remaining gap is not in how coal is spread across these trips.

The mode stays in the code (`--mode coal`, not part of `all`) as a cheap check for future plans.

### Reproduce

```bash
./target/release/straddle_lns docs/santas_list.txt nick_twyman_solution.json /tmp/coal.json \
  --mode coal --max-trips 32 --nodes 1000000 --passes 2
```
