# 13: Alternate window re-packs and straddle LNS until neither improves

Type: prototype
Status: claimed (Bauhaus)
Blocked by: none

## Question

`improve … window=` (07) re-packs runs of consecutive trips, and `straddle_lns` (10) re-packs groups of trips that aren't consecutive. Each stops when its own moves run out, but a change by one can open new moves for the other. Starting from the best plan available, does alternating the two passes until a full round saves nothing beat `baseline-v4` (10,245,623,781)? Also try running larger windows (28–40 trips) only where the excess is highest, instead of along the whole road.

## Done when

The answer has a table of each round's `check` result and runtime, and says whether alternating beats a single pass of each. Any plan that beats `origin/main` is promoted by the integrator (Bauhaus).

## Answer

2026-12-18, Bauhaus. **Alternating doesn't help: `baseline-v5` is already at a point where neither improver finds anything.**

| Round | `improve … window=8,12,16,20,24 states=500000 threads=10` | `straddle_lns --mode all --max-trips 28 --min-excess 1 --min-span 30 --nodes 1000000 --passes 4` |
|---|---|---|
| start | 10,245,623,735 | |
| 1 | 10,245,623,733 (708 s) | 10,245,623,733 (137 s) |
| 2 | 10,245,623,733 (697 s) | 10,245,623,733 (137 s) |

Two rounds saved 2 minutes in total, and the second saved nothing. Once both passes have run once, their moves are used up. Further gains have to come from a different starting plan (tickets 11 and 12) or from larger neighbourhoods. The second question, larger windows on their own, is being tested with 28-trip windows on ticket 11's plan, and the result will be added below.
