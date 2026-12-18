# 02: Re-pack the trips nearest the workshop exactly

Type: prototype
Status: ready-for-agent
Blocked by: none

## Question

Every non-full trip, and every trip where `candidates/dell.json` differs from ours, has `i_max` ≤ 82. The houses there are few enough for an exact search: DP, branch-and-bound, or an ILP. Take every trip with `i_max` below some cutoff K, re-pack those houses optimally, and leave the rest of the plan unchanged. How much does that save, and how does the saving grow with K?

## Done when

A pass that takes a plan, re-packs the trips below K, and returns a VALID plan. The answer has a table of K, total time, and runtime. It must save at least 24 minutes, since `candidates/dell.json` shows that's possible.
