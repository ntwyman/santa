# 08: Symmetry-free opener-indexed MILP/CP-SAT for headroom and wide/straddling repacks

Type: research
Status: claimed (Braveheart)
Blocked by: none

## Question

`baseline-v2` (gap 48,171 min) uses per-suffix fluid bounds and pure-Rust branch-and-bound on consecutive-`i_max` windows up to 20 trips. Using a symmetry-free opener-indexed formulation (`x_{i,j} ∈ {0,1}`: house `i` rides on the trip opened at `j`, with exact-100 and `coal == 5·c5_j` cuts in OR-Tools CP-SAT / HiGHS), how much of the remaining 48,171-min gap is provably unavoidable vs. closable on wide (25–60 trip) and straddling-cut windows, and can exact repacking save minutes below `baseline-v2`?

## Done when

`tools/solvers/exact_window.py` passes brute-force exactness self-tests, reports MIP lower bounds and savings across hotspot, straddling, and long-span windows of `baseline-v2`, and any improved candidate is verified VALID by `check`.
