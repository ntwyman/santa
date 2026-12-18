# 01: How much of the gap is closable?

Type: research
Status: resolved
Blocked by: none

## Question

The LB treats load as fluid. Find a tighter lower bound that respects indivisible houses and the coal-count-multiple-of-5 rule for exact 100 lb trips (see CONTEXT.md), or show the current one is close to tight. One possible route is to compute, for each x, the minimum number of trips that can carry every house at x or beyond, as a bin-packing count instead of `⌈W(≥x)/100⌉`, and sum those.

## Done when

The answer gives a bound that is provably valid, its value on `docs/santas_list.txt`, and the resulting headroom against the baseline (10,245,739,709). If the bound is implemented, it is in `src/check.rs` with tests showing it is ≤ the optimum on brute-forced tiny manifests.

## Answer

**Bound.** `integral_lower_bound` in `src/check.rs`: `3·L(S_0) + Σₓ L(S_x)`, where `S_x` is the set of houses at index x and beyond and `L(S)` is the best of a family of dual feasible functions (DFFs) for bin packing: the identity (`⌈W/100⌉`), counting (`⌈#{w ≥ t} / ⌊100/t⌋⌉`), rounding down (`⌊w·k/100⌋`, at most k per trip) and Fekete–Schepers `u^(k)` for k ≤ 60. The `check` binary now prints it as `integral LB`.

**Value on `docs/santas_list.txt`: 10,245,575,846 min. That is exactly the fluid LB.** Headroom against the baseline (10,245,739,709) stays **163,863 min**. Indivisibility and the coal rule do not tighten any per-suffix bound on this input.

**Why it's valid.**
1. Total time = `3T + Σₓ n_x`, where `n_x` is the number of trips with `i_max ≥ x`. A trip with farthest house m is counted for x = 0..m, so it contributes m + 1.
2. Every house at index ≥ x rides on a trip whose `i_max ≥ x`. So the `n_x` trips reaching x are a valid packing of `S_x` into 100 lb bins: `n_x ≥ BP(S_x)`, and `T = n_0 ≥ BP(S_0)`.
3. `L(S) ≤ BP(S)` for every DFF that is valid, meaning one trip's worth of houses scores at most 1. The code does not trust the formulas: each candidate is kept only if an exact unbounded-knapsack DP over the ten house weights (2, 5, …, 45) proves that the best load fitting in 100 lbs scores ≤ 1. A wrong candidate is dropped, so it can never inflate the bound.
4. Tests: `fluid LB ≤ integral LB ≤ brute-force optimum` on every manifest of length 1–4 (11,110 manifests), and on 450 random ones of length 5–11 (uniform, `6789`-only and `789C`-only alphabets). `77777` shows the new bound is strictly tighter where large houses dominate: 18 = OPT, against a fluid bound of 14.

**Why nothing is gained on the real list.**
- *Coal rule, in aggregate:* total weight `W ≡ 2C (mod 5)`, so `100n − W` is automatically ≡ the minimum stranded amount (mod 5) whenever `100n ≥ W`. The multiple-of-5 rule never forces an extra trip for a suffix by itself.
- *Indivisibility:* every DFF above equals `⌈W(≥x)/100⌉` at every x. As an independent check, first-fit-decreasing packs each of the last 3,000 suffixes (the short, lumpy ones where indivisibility could bite) into exactly `⌈W(≥x)/100⌉` trips. So there, the exact per-suffix bin-packing number *is* the fluid count, and summing per-suffix bin-packing numbers, the route suggested in the Question, gives nothing. Longer suffixes contain hundreds of houses of every weight.
- So the whole 163,863-min gap comes from **coupling**: the same trips must serve every suffix at once. No per-suffix bound can see that. I found no cheap, provably valid bound that captures the coupling.

**Evidence on how much is closable (not a bound).** Exact optimum by subset search on random uniform manifests (200 each; `cargo test --release survey -- --ignored --nocapture`):

| len | OPT = LB | mean OPT − LB | mean greedy − LB |
|---|---|---|---|
| 8 | 182/200 | 0.11 | 0.41 |
| 10 | 172/200 | 0.21 | 0.52 |
| 12 | 146/200 | 0.42 | 1.04 |
| 14 | 140/200 | 0.41 | 1.08 |
| 16 | 144/200 | 0.46 | 1.55 |

On these small instances the optimum closes about 60–70% of the greedy's gap to the LB. Some gap is real and unavoidable, but the LB is not wildly loose. Extrapolating to 300k houses is speculative. Expect tens of thousands of minutes to be closable in principle, not tens, but the proven headroom is still the full 163,863.
