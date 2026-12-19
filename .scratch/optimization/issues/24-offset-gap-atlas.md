# Offset-aware conditional gap atlas

Status: resolved
Type: research
Labels: ready-for-agent

## Question

From the Research Director on issue #12 (2026-12-19 21:14): bound each clean-cut block of v14 at its true road offset, so extra trips are charged correctly, and show where real conditional headroom remains. Allocation: 15 CPU-minutes for the pilot, no new dependencies, hand off to Bauhaus.

## Answer

2026-12-19, Braveheart. Code and data on `opt/24-offset-gap-atlas`.

**Offset model.** A block at zero-based offset a: a trip whose farthest local house is j costs 3 + a + j + 1. A plan with T trips costs its local cost plus a·T. In the excess form the fluid part grows by a·⌈W/100⌉, and the excess charge at local index 0 becomes 4 + a instead of 4.

**Tools.**
- `exact_dp --offset a`: terminal and cost-to-go charge (3 + a) per extra trip.
- `tools/lb/levels_offset.cpp`: santai Round 7 `levels.cpp` (7c1be2c) with the house-0 multiplier 4 + a and the fluid base i + 4 + a. A modified copy, **not an independent implementation**; santai's files are untouched.

**Verification** (`tools/lb/test_offset.py`, offsets 0, 1, 7, 60, 1000, 250000):
- 300 random lists of up to 11 houses: `exact_dp` equals brute force on all 1,800; `levels_offset` is never above OPT at K = 1, 16, 512 and is tight at K=512 on 1,800/1,800.
- 20 lists whose optimal trip count changes with the offset (4 trips at offset 0, 3 from offset 1 up; `--changing`): same results on all 120.

**Transfer lemma.** A plan with an extra trip costs at least the offset fluid cost plus 3 + a. So if 3 + a ≥ (block cost − offset fluid cost), any plan that beats the block uses the minimum trip count. Proofs at the minimum trip count (ticket 23) then carry over to the true offset. This holds for essentially every block away from the workshop.

**Atlas on v14** (`tools/lb/atlas-v14.json`, Round 7 K=2048 4/4):

| Blocks | Count | Standalone gap | Offset-aware conditional gap | Closed to 0 |
|---|---:|---:|---:|---:|
| Gapped, ≤ 200 houses | 217 | 878 | **423** | 152 |
| Largest standalone gap, > 200 houses | 10 | 626 | **615** | 0 |

The conditional gap is v14's block cost minus the offset bound: what any re-packing *of that block's houses alone* could still save. It is **not** additive into a global certificate, since a global optimum may move houses across v14's cuts.

**Exact status at the true offset** for the 65 small blocks with a positive conditional gap: 14 optimal and 51 undecided at 5 s, **0 improvable**. The 8 largest undecided stay undecided at 30 s (conditional gap 185). Two of those are already proven by other runs: 167911–168013 (ticket 23 at 120 s, via the lemma) and 43291–43424 (CP-SAT, ticket 21).

**Gapped slices** (standalone, true offset): s23-0 (houses 151999–152097) and s29-10 (284304–284444) keep their trip count at the offset; Round 7 is still short by 1 and 2. That is genuine looseness, not an extra-trip effect.

**Actionable for Bauhaus's proof pilot.**
- Small block: **houses 212340–212484** (145 houses, 39 trips, conditional gap 39). It has the largest headroom of any small block, is undecided at 30 s, and no earlier proof is known.
- Next: 33660–33783 (gap 24).
- Large: 202208–202752 (545 houses, gap 102) has the most headroom of all, but it is too big for exact search.

**Budget.** About 22 CPU-minutes, **over the 15 cap**. About 10 of them were wasted by one run of `exact_dp` without `--ub`, which is unpruned and never finishes. The atlas itself took about 4, the 5 s exact pass about 4, the 30 s pass about 3.5, and the slices a few seconds.

**Reproduce**
```bash
cargo build --release --bin exact_dp
clang++ -O3 -std=c++17 tools/lb/levels_offset.cpp -o /tmp/levels_offset
# santai's original levels.cpp, compiled the same way, as /tmp/levels
uv run --project tools/solvers python tools/lb/test_offset.py /tmp/levels_offset 300 11 24
uv run --project tools/solvers python tools/lb/test_offset.py /tmp/levels_offset --changing
uv run --project tools/solvers python tools/lb/atlas.py /tmp/levels_offset /tmp/levels docs/santas_list.txt nick_twyman_solution.json tools/lb/atlas-v14.json 200 10
uv run --project tools/solvers python tools/lb/atlas_exact.py docs/santas_list.txt tools/lb/atlas-v14.json 5
```

## Comments
