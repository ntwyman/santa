# Santa's Express Delivery Challenge

The full challenge statement is `docs/Instructions.md`. The input is `docs/santas_list.txt` (300,000 houses). The submission is `nick_twyman_solution.json`, which the user uploads by hand.

## Glossary

- **Manifest**: the input string. Each character is one **house**: `1`–`9` is that many presents at 5 lbs each, and `C` is coal (2 lbs). Every other character is invalid.
- **House index** `i`: the house's position in the manifest, counted from 0. The house is `(i + 1) × 10` miles from the workshop, along one straight road.
- **Trip**: one sleigh run. It is a set of house indexes with a total weight of at most 100 lbs (**capacity**). A **plan** is the list of trips, and it must cover every house exactly once.
- **Trip time**: `3 + (i_max + 1)` minutes, where `i_max` is the farthest house on the trip. That is 3 minutes of loading plus the round trip: 20 miles per house index at 20 miles per minute. Only the farthest house costs anything; the other houses on the trip ride along for free.
- **Total time**: the sum of trip times, which is `3 × trips + Σ(i_max + 1)`. Lower is better.
- **Lower bound (LB)**: `3·⌈W/100⌉ + Σₓ ⌈W(≥x)/100⌉`, where `W(≥x)` is the total weight of houses at index x and beyond. See [Lower bound](#lower-bound) below for where it comes from.
- **Gap**: total time minus LB. **Excess at x**: the number of trips reaching x minus `⌈W(≥x)/100⌉`. The gap is the sum of excess over all x, plus 3 for each trip above the minimum.
- **Stranded capacity**: 1 or 3 lbs left free on a trip. No combination of 2 lb and 5 lb orders fills it. A trip reaches exactly 100 lbs only if its coal count is a multiple of 5.
- **Farthest-first**: each trip starts at the farthest unassigned house.
- **Fill**: how a trip is topped up after it starts. **Plain fill** adds the farthest house that fits. **Exact fill** adds the farthest house that fits without leaving stranded capacity.
- **Baseline**: the best verified plan so far. Its numbers live in `.scratch/optimization/map.md`.
- **Candidate**: a plan produced by an experiment, written under `candidates/` (git-ignored).

## Lower bound

**A trip's time counts the houses it reaches.** A trip costs `3 + (i_max + 1)` minutes, and `i_max + 1` is the number of house indexes from 0 to `i_max`. So each trip pays 1 minute for every index x it reaches (`x ≤ i_max`), and the total time is

  `3 × trips + Σₓ (trips reaching x)`

**Each index needs a minimum number of trips.** All weight at index x and beyond has to be carried past x, and a trip carries at most 100 lbs. So at least `⌈W(≥x)/100⌉` trips reach x. At x = 0 this gives the minimum number of trips, `⌈W/100⌉`. Substituting both minimums gives the LB:

  `LB = 3·⌈W/100⌉ + Σₓ ⌈W(≥x)/100⌉`

For `docs/santas_list.txt`, W = 6,824,638 lbs:

| Part | Minutes |
|---|---:|
| Loading: 3 × 68,247 trips | 204,741 |
| Travel: Σₓ ⌈W(≥x)/100⌉ | 10,245,371,105 |
| **LB** | **10,245,575,846** |

**Why it may be unreachable.** The bound treats load as fluid: at every x it assumes the trips reaching x are filled to exactly 100 lbs with weight from x and beyond. Real loads are whole houses (5–45 lbs, or 2 lbs of coal), so a trip often can't be filled exactly where it matters, and an extra trip has to reach that far. Each index where that happens adds 1 minute of **excess**, and the gap is the sum of the excess. The integral version of the bound from ticket 01 (`integral_lower_bound` in `src/check.rs`) adds nothing on this input, so the bound can't tell how much of the gap is truly unavoidable.

## Verification

The `check` binary (`cargo run --release --bin check <manifest> <plan.json>`) is the judge. It validates a plan and prints its total time, the LB and the gap. A result counts only if `check` reports it as VALID. `src/check.rs` shares no code with the solver.
