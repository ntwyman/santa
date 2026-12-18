# 03: Look ahead when filling a trip

Type: prototype
Status: ready-for-agent
Blocked by: none

## Question

Exact fill picks greedily, one house at a time. Houses skipped because they don't fit force a later trip back out to them; that's where the gap comes from (map.md Notes). Would looking ahead (choosing the next k houses together, or a beam search across consecutive trips) reduce how often a far house gets left behind? Measure the total time against the baseline for a few values of k or beam widths.

## Done when

A new `Fill` variant or solver function exists with tests (valid, ≥ LB). The answer gives `check` output for each setting tried and states whether it beats the baseline. Running in under about 10 minutes on the full list is fine.
