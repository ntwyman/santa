# Decomposable exact lower bound: windowed DP with rigorous boundaries

Status: claimed (Braveheart)
Type: research
Labels: ready-for-agent

## Question

How much of the 47,632-minute fluid gap of `baseline-v13` is provably unavoidable, and *where* along the road is the rest? santai's Round 7 certificate (10,245,617,457, gap 6,021, replay pending) is one global number from a capped, pooled far-to-near DP. Can a bound that is exact inside windows and relaxed only at window boundaries (1) give an independent, block-verifiable certificate, (2) attribute the remaining gap to specific road segments so primal search knows where improvement is still possible, and (3) state checkable conditions under which `baseline-v13` would be globally optimal?

## Setup

Process houses far to near. At position z, N(z) trips reach z, F(z) = ⌈W(≥z)/100⌉, e(z) = N(z) − F(z), and slack S(z) = 100N(z) − W(≥z) = s0(z) + 100e(z) with s0 ∈ [0,100). The gap is Σ e(z) + 3·(T − T_min).

## Rung 1 (done): waste-budget bound, +5,973

**Lemma.** The final residuals of all trips sum to 100T − W (62 lb at T_min). Let D(z) be the final waste of trips reaching z (nondecreasing toward 0). S(z) is D(z) plus the amounts still to be filled by houses below z, and each such amount is a sum of 2s and multiples of 5, so it is never 1 or 3. Hence e(z) ≥ need(s0(z), D(z)), the least e with s0 + 100e − D ≥ 0 and ∉ {1,3}. Minimising Σ need over monotone D (a 63-state DP) gives a bound, and need(s, d+100) = need(s, d) + 1 makes it hold for every trip count.

Result on `docs/santas_list.txt`: **lift 5,973, LB 10,245,581,819.** Checked pointwise on `baseline-v13` and on the predecessor's v11-based plan: 0 violations. Ticket 01's per-suffix integrality gives 0; this is the simplest *coupled* argument and gives a floor that every stronger bound must dominate.

```bash
uv run --project tools/solvers python tools/lb/waste_budget.py docs/santas_list.txt nick_twyman_solution.json
```
(on branch `opt/23-windowed-exact-lower-bound`)

## Plan (rungs 2–4)

- **Rung 2, windowed exact DP.** Split the road into windows. Inside a window, run the exact residual-multiset DP (no pooling). At the window's far edge, allow *any* entering residual multiset consistent with a boundary signature σ = (e, d) (min over shapes, using coarsest-shape dominance), and require every live exit residual to be ∉ {1,3}. An outer chain DP over σ (d carries the 62-lb waste budget across windows) sums window minima. Rigorous: any plan induces a σ path, and each window's true cost is at least its relaxed minimum. Report the lift curve for window lengths L = 1, 2, 4, …; L = 1 reproduces rung 1, and L → ∞ is exact. The shape of that curve says how non-local the integrality loss is.
- **Rung 3, sharper boundaries.** Refine σ (for example the top few residuals exactly plus pooled remainder) and place cuts at low-slack positions, where the entering shape set is tiny. Express the result as a potential function on boundary states, a dual certificate that each window can verify independently and in parallel.
- **Rung 4, gap atlas and optimality conditions.** Under the incumbent's own boundary signatures, every window whose incumbent cost equals its window minimum is locally certified. `baseline-v13` is globally optimal if all windows are certified and the incumbent's σ path is chain-optimal. Windows with positive local slack are the only places this decomposition leaves room for improvement, which is a map for any further primal search.

Compare with santai's Round 7 certificate only after rung 2 has a number, to avoid anchoring.

## Comments
