# 13: Alternate window re-packs and straddle LNS until neither improves

Type: prototype
Status: claimed (Bauhaus)
Blocked by: none

## Question

`improve … window=` (07) re-packs runs of consecutive trips, and `straddle_lns` (10) re-packs groups of trips that aren't consecutive. Each stops when its own moves run out, but a change by one can open new moves for the other. Starting from the best plan available, does alternating the two passes until a full round saves nothing beat `baseline-v4` (10,245,623,781)? Also try running larger windows (28–40 trips) only where the excess is highest, instead of along the whole road.

## Done when

The answer has a table of each round's `check` result and runtime, and says whether alternating beats a single pass of each. Any plan that beats `origin/main` is promoted by the integrator (Bauhaus).
