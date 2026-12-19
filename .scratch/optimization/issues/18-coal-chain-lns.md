# Coal-chain LNS: exact re-pack of sparse coal and slack trips across whole blocks

Status: claimed (Bauhaus)
Labels: ready-for-agent

## Question

Only about 9% of trips carry coal, and only trips that carry coal or have free capacity can change cost when re-packed. Can an exact re-pack of a sliding window over *only those trips* (skipping the full, coal-free trips in between) improve `baseline-v11`? Such a window spans 100–300 trips of road with 24–36 trips in it, which neither `improve window=28` nor `straddle_lns --max-trips 56` can see.

Idea from Braveheart's note of 2026-12-19 03:47.

## Plan

- Add `NeighborhoodMode::Coal` to `src/straddle_lns.rs` (not part of `All`, so existing runs don't change) and `--mode coal` to the binary.
- Interesting trips: any trip holding a coal house, or any trip under 100 lbs. Windows of `max_trips` consecutive interesting trips, stride `max_trips/2`.
- Run on `baseline-v11` at 24, 32 and 40 trips.
