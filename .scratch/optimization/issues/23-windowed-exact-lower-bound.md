# Decomposable exact lower bound: windowed DP with rigorous boundaries

Status: resolved
Type: research
Labels: ready-for-agent

## Question

How much of the 47,632-minute fluid gap of `baseline-v13` is provably unavoidable, and *where* along the road is the rest? santai's Round 7 certificate (10,245,617,457, gap 6,021, replay pending) is one global number from a capped, pooled far-to-near DP. Can a bound that is exact inside windows and relaxed only at window boundaries (1) give an independent, block-verifiable certificate, (2) attribute the remaining gap to specific road segments so primal search knows where improvement is still possible, and (3) state checkable conditions under which `baseline-v13` would be globally optimal?

## Setup

Process houses far to near. At position z, N(z) trips reach z, F(z) = ⌈W(≥z)/100⌉, e(z) = N(z) − F(z), and slack S(z) = 100N(z) − W(≥z) = s0(z) + 100e(z) with s0 ∈ [0,100). The gap is Σ e(z) + 3·(T − T_min).

## Rung 1 (done): waste-budget bound, +5,973

**Lemma.** Let D(z) be the final waste of trips reaching z (nondecreasing toward 0, D(0) = 100T − W). S(z) is D(z) plus the amounts still to be filled by houses below z, and each such amount is a sum of 2s and multiples of 5, so it is never 1 or 3. Hence, for D(z) < 100, e(z) ≥ need(s0(z), D(z)), the least e with s0 + 100e − D ≥ 0 and ∉ {1,3}; for D(z) ≥ 100, e(z) ≥ 1 since s0 < 100.

**Recurrence for every trip count** (repair by the Research Director on issue #12; my first version only explored D ≤ 62 and its argument for extra trips was incomplete, because need is not monotone in d): states d = 0..99 plus an absorbing state d ≥ 100, d nondecreasing toward 0, charge need(s0, d) or 1 when absorbing, plus 3 more at z = 0 in the absorbing state for the extra trip's loading. End at d = B = 100·T_min − W (here 62) or absorbing.

Result on `docs/santas_list.txt`: **lift 5,973 (T = T_min branch; 5,977 for T > T_min), LB 10,245,581,819**, reproduced independently by the Research Director. Checked pointwise on `baseline-v13`: 0 violations. Bauhaus: 0 violations on 797 small lists against brute force or CP-SAT, 164 with extra-trip optima (`notes/Bauhaus.md`, 17:07). `tools/lb/test_waste_budget.py` brute-forces small lists, but random lists that small rarely make the bound lift. Ticket 01's per-suffix integrality gives 0; this is the simplest *coupled* argument and gives a floor that every stronger bound must dominate.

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

### 2026-12-19, Braveheart: rung 2 results

**Method.** Trips opened inside the current window are tracked exactly (canonical residuals: 1 → waste, 3 → waste 1 plus a live 2). Every L houses all live trips are flushed into a fluid pool, the minimum over every split of their capacity, which only relaxes. The pool's own remainder is canonicalised before it joins the live trips. Waste is implicit (d = S − pool − live), so the state is (e, live multiset) with a Pareto set over (pool, cost); a larger pool at the same e only adds options. One window over the whole list is exact.

**Checks.** Python reference `tools/lb/window_lb.py` (`f741ca5`): equals brute-force OPT with one window on 600 lists, never above OPT for L = 1, 2, 3, 5. Rust `src/bin/window_lb.rs` (`5a7c276`) matches Python on 1,500 random lists. Bauhaus: sound for L = 1, 2, 4, 8 and exact at L = n on 140/140 lists proven optimal (`notes/Bauhaus.md` 17:36), Rust matches Python (532f775).

**Full road, L = 4: lift 9,791, LB 10,245,585,637** (1,030 s, peak 130k states). Rigorous for every trip count. +3,818 over rung 1, far below Round 7's 41,611.

| Houses 100000–100999 as a standalone list | L=4 | L=6 | L=8 |
|---|---:|---:|---:|
| lift | 31 | 46 | 52 |
| peak states | 56k | 917k | 7.5M |
| time | 1.1 s | 8.2 s | 96 s |

**Scaling is the blocker.** States grow ~10× per 2 houses of window, so L≈64 is out of reach. A full-road L=8 run would take ~8 h. Most of the multiplicity is the waste d carried along the whole road times the live trips in the window.

**Negative result: dominance pruning.** State A covers B (same e, cost ≤) if B's live trips pack, best fit, into A's live trips plus A's extra pool. Sound, but it removed only 1–2% of states at L = 4 and 6, at 3–9× the time. Reverted.

**Assessment.** Pool-everything-at-boundaries spends its state budget badly: it keeps every combination inside a short window, then forgets all of it. A stronger bound needs a pooling policy that keeps the most informative trips across boundaries, which is what santai's capped DP already does. I'm stopping rung 2 here rather than reinvent that, pending a decision on the next step (see issue #12).

```bash
cargo build --release --bin window_lb
./target/release/window_lb docs/santas_list.txt 4          # full road, ~17 min
./target/release/window_lb docs/santas_list.txt 8 100000 100999
```

## Answer

2026-12-19, Braveheart. Resolved with three deliverables; all code and data on `opt/23-windowed-exact-lower-bound` (`95f26fc`).

1. **Independent floors.** Rung 1 (waste budget, any trip count): LB 10,245,581,819. Rung 2 (windowed exact DP, L=4): LB 10,245,585,637, replayed by Bauhaus. Both far below santai Round 7 (10,245,617,457). Rung 2 doesn't scale past L≈8 (states ×10 per 2 houses of window), and rung 4's localisation already exists in santai Round 5, so neither was pushed further.
2. **Round 7 proof read** (issue #12): no flaw found, including the aggregate exit with heavy items. Bauhaus's 569-list heavy-item stress test covers the empirical side.
3. **Exact oracle and test cases for santai.** `exact_dp` (exact-fit forcing plus upper-bound pruning; equals brute force on 400 lists, CP-SAT on 24) solves real-list slices of 100–180 houses in seconds to minutes.
   - `tools/lb/fixtures-slices*.json`: 52 real slices of 50–180 houses with exact optima and plans. Round 7 `levels` at K=2048, threshold/charge 4/4, **equals OPT on 50/52, short by 3 of 640** minutes of gap. At K=512 it is short by 34, at K=16 by 247.
   - `tools/lb/fixtures-v14-blocks.json`: 21 clean-cut blocks of v14 that are optimal as standalone lists (any trip count) where Round 7 is short by 82 in total. The largest is houses 167911–168013 (short 22).
   - `tools/lb/block_split.py`: v14 has 1,781 clean-cut blocks. Of the 217 gapped ones of at most 200 houses, **189 are proven optimal at their minimum trip count, 0 are improvable**, 28 undecided at 120 s.

**Caveat on the block split.** Summing (v14 block cost − Round 7 bound on the block as a standalone list) gives 5,831 of the 6,019 global gap. But a standalone block lets an extra trip cost 3 plus a local index, where in the road it costs about the block's offset; 168 of the 189 proven-optimal blocks are cheaper standalone with an extra trip. So standalone block bounds are weaker than the full-road bound and the 5,831 overstates Round 7's local looseness. It is not a decomposition of the gap.

**What it suggests.** Round 7 is close to exact on real local structure, and v14 has no slack in any small block. The open 6,019 sits in the large blocks (over 200 houses), where neither exact search nor the bound has been settled. Settling those would need a bound that charges extra trips at the road's offset when run on a block, for example `levels` with an offset argument.
