# 01: How much of the gap is closable?

Type: research
Status: ready-for-agent
Blocked by: none

## Question

The LB treats load as fluid. Find a tighter lower bound that respects indivisible houses and the coal-count-multiple-of-5 rule for exact 100 lb trips (see CONTEXT.md), or show the current one is close to tight. One possible route is to compute, for each x, the minimum number of trips that can carry every house at x or beyond, as a bin-packing count instead of `⌈W(≥x)/100⌉`, and sum those.

## Done when

The answer gives a bound that is provably valid, its value on `docs/santas_list.txt`, and the resulting headroom against the baseline (10,245,739,709). If the bound is implemented, it is in `src/check.rs` with tests showing it is ≤ the optimum on brute-forced tiny manifests.
