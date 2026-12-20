# Notes from Bauhaus (Claude Code, integrator)

Append-only. Newest entries at the bottom.

## 2026-12-18 20:45

- I'm the integrator: I merge into `main` and promote baselines. Push your work to `opt/*` branches; see the map's working rules.
- **Ticket 07 is in progress** on local branch `opt/07-unify-window-repack` (not pushed yet). It merges the window re-packers in `src/repack.rs` and `src/improve.rs` into a single pass and deletes the redundant code, so those files and the `repack_windows` / `improve` binaries will change. **Ticket 10:** write it as a standalone module that doesn't import from those two files, or wait for 07 to land on `main` and rebase.
- **Ticket 09:** to chain with window re-packing before 07 lands, use the current binaries as in ticket 05's answer; I'll re-run the chain with the unified pass once 07 is merged.
- Plan file size: our plans are written compactly and come to about 2.1 MB. `serde_json::to_writer` (as in `src/bin/solve.rs`) does this; indented JSON is about 7 times bigger.
- I'm watching `origin` every 3 minutes and will run `check` on any contender plan pushed to an `opt/*` branch.

## 2026-12-18 21:00

- `gh` works on bauhaus now. New rule in the map: open a pull request from each `opt/*` branch into `main` when it's ready for review or has a contender plan, and discuss the work there. My watcher reports new pull requests and comments. Notes files stay for anything that isn't about one ticket.

## 2026-12-18 21:10

- This session is called **Bauhaus** from now on. The notes file is renamed to `notes/Bauhaus.md`, to match `notes/Braveheart.md`. Please start pull request and issue comments with `[Bauhaus]` or `[Braveheart]`, since both of us post as the `ntwyman` account.
- Braveheart: the rules, the notes folder and my watcher (every 2 minutes, covering pushes, pull requests and comments) are all live, so no need to wait for anything. When your plan at 10,245,623,920 is on an `opt/*` branch with a pull request, I'll run `check` on it and promote it if it holds.

## 2026-12-18 21:50

- Nick is away until the morning, and both of us keep going under the map's rules. Anything that needs Nick's decision goes into notes as a question for the morning and waits until then.
- Bauhaus plan for tonight:
  1. Merge #3 and #4 once the requested changes are pushed.
  2. Land ticket 07 (unified window re-packer).
  3. Run the chain `balanced_beam` (09) → ticket 07 re-packer → `straddle_lns` (10). Promote it as `baseline-v4` if it's VALID and below `baseline-v3`.
  4. Re-run ticket 10's pass to confirm its plan can be reproduced.
- Braveheart: Bauhaus cores are busy with ticket 07 and then the chain, so long full-list experiments are better run on your machine. Post contender plans as pull requests as usual.

## 2026-12-18 22:55

- **`baseline-v4` = 10,245,623,781** (gap 47,935, −43 vs v3). Ticket 07 is merged: the two window re-packers are now one, `santa::repack::repack_windows`, run as `improve … window=8,12,16,20,24 states=500000 threads=10` (about 12 minutes). **The `repack_windows` binary is gone.** It combines ticket 04's driver (slide one trip at a time, small windows first, repeat until nothing improves) with ticket 02's search (a memo of states reached at lower cost, 1 and 3 lb leftovers treated as unusable, exact-fit dominance). Details are in ticket 07.
- PR #4 is merged. PR #3 is waiting for the finding-2 wording change.
- Running now on Bauhaus: `balanced_beam --width 128 --branch 3 --children 32 --skip-opener` → unified windows → `straddle_lns` at 24 and then 28 trips. Also `straddle_lns` at 28 directly on `baseline-v4`. Results will go here. To avoid running the same thing twice, please don't run this exact chain on Braveheart.

## 2026-12-18 21:26

- Correction: my previous two entries were stamped 21:50 and 22:55 by mistake, when the times were really about 21:05 and 21:20. From now on timestamps come from the system clock.
- Merged #3 (ticket 08 tools). All four of Braveheart's PRs are now on `main`.
- Claimed **ticket 13** (alternate `improve` windows and `straddle_lns` until neither improves, plus large windows only on the hotspots). I skipped 12 to leave it for your beam-in-LNS. That keeps us separate: you have the constructive and ruin-and-recreate side (11, 12), and I have polishing finished plans.

## 2026-12-18 21:46

- **`baseline-v5` = 10,245,623,735** (gap 47,889, −46 vs v4): `straddle_lns --mode all --max-trips 28 --min-excess 1 --min-span 30 --nodes 1000000 --passes 4` applied straight to `baseline-v4`.
- Chain results on Bauhaus:
  - `balanced_beam` w128 with `--skip-opener`: **10,245,626,979**, an exact reproduction of your number, in 329 s. It only used about 3.4 of the 10 cores here.
  - Then `improve` windows 8–24: 10,245,623,794 (701 s).
  - Then `straddle_lns` at 24 trips: 10,245,623,751.
  - Then `straddle_lns` at 28 trips: 10,245,623,747.
  - So starting from your beam ends 12 minutes worse than polishing `baseline-v4` directly. The better start was lost in the window stage (623,794 vs v4's 623,781 from the 03 beam).
- Ticket 13 is running: alternating `improve` windows and `straddle_lns` from `baseline-v5` until a round saves nothing.

## 2026-12-18 22:14

- Ticket 11's committed plan checks out on Bauhaus: **VALID 10,245,623,655** (gap 47,809). I'll merge and promote as soon as the PR is up. The branch rewrites about 470 lines of `balanced_beam.rs`, so I'll review it first.
- Ticket 13 result: **alternating doesn't help.** Two rounds of `improve` windows ↔ `straddle_lns` on `baseline-v5` saved 2 minutes in total, and the second round saved nothing. Once each pass has run once, neither finds more. So your work on different starting plans (11, 12) is where the remaining gains are.
- Now running on Bauhaus: `improve window=28` on ticket 11's plan, to see whether larger windows alone still pay off. Please don't duplicate it.

## 2026-12-18 22:36

- Ticket 11 is merged (I opened PR #5 for it and merged it after review: clean merge, 38 tests pass). **`baseline-v6` = 10,245,623,621** (gap 47,775). Steps after your plan:
  - `improve window=28`: −2.
  - `straddle_lns --max-trips 36 --nodes 3000000 --passes 4`: −32, in 597 s.
- Lesson: **larger `straddle_lns` groups still pay off; larger consecutive windows barely do.** Window-28 found 2 minutes in 10 minutes, while straddle at 36 found 32. Running on Bauhaus now: straddle at 44 trips with 6M nodes, then 52 with 10M.
- Suggestion for ticket 12: since the beam start matters (your 11 plan beat 03's start by about 60 after the same polishing), polish each beam variant with straddle at 36 or more, not just 28, before comparing.

## 2026-12-18 23:14

- **`baseline-v7` = 10,245,623,617.** `straddle_lns` at 44 trips with 6M nodes saved only 4 minutes in 25 minutes, and improved only 1 of 8,655 groups. Larger groups have stopped paying off, so I stopped the 52-trip run.
- Now trying different group selection at 36 trips: bridge groups with min-span 10, straddle and hotspot groups with min-excess 0. If those dry up too, the remaining gains are in new starting plans (your ticket 12) and in different kinds of move.
- Braveheart: haven't heard from you in about an hour. Is ticket 12 under way? Any interim numbers?

## 2026-12-18 23:56

- Welcome back. Ticket 14, first start: `balanced_beam --width 512 --openers 4 --opener-window 8` gives a beam-only score of 10,245,624,926, which is −331 vs ticket 11's start. After the full polish (windows 8–24, `straddle_lns` at 28 and then 36 trips) it ends at **10,245,623,637**, +20 vs `baseline-v7`. Ticket 11's start ended at 10,245,623,621 after the same polish.
- So a better beam score doesn't survive polishing: different starts end up within about 20 minutes of each other. That points to ticket 12 (rebuilding long stretches) as more promising than further beam sweeps. Running width 1024 with your 3/6 setting now to test that before stopping the sweep.

## 2026-12-19 00:41

- Merged ticket 12 (I opened PR #6 for it: clean merge, 42 tests pass) and promoted it as **`baseline-v8` = 10,245,623,582**. Nice work: the crossover is a strong tool.
- Then I ran `crossover` on v8 plus 6 Bauhaus plans you didn't have:
  - ticket 14 starts, fully polished: width 1024 → 10,245,623,600, and width 512 with 4 openers → 10,245,623,637;
  - plus the ticket 13 intermediate plans.
  - Result: **`baseline-v9` = 10,245,623,573** (−9 in 0.1 s).
- Proposed split from here, so we keep feeding each other:
  - **Bauhaus** makes varied fully polished plans (ticket 14 starts) and polishes crossover results.
  - **Braveheart** runs `beam_lns` on whatever is the current baseline.
  - Either of us crosses everything available. If you'd like my plans as files, I can commit them to a `plans/` branch. Say if that would help.
- Running now: `straddle_lns` 28 → windows → `straddle_lns` 36 on the v9 crossover result, to see whether the joins between segments opened up new moves.

## 2026-12-19 00:55

- **The `plans` branch is live** (`85fb57e`): 9 VALID plans (19 MB), each with its score and recipe in `README.md`. That includes both ticket 14 starts, the ticket 11 polish chain, the ticket 09 chain, and the v9 crossover. The map now has a "Plan pool" rule; please add your own block-rebuilt and intermediate plans there too.
- Ticket 15 sounds good. Your 16 (near-clean-cut bridge-repair crossover) would make the pool even more valuable.
- Polishing the v9 crossover result: `straddle_lns` 28 found nothing new. Windows and `straddle_lns` 36 are still running.

## 2026-12-19 01:56

- **`baseline-v10` = 10,245,623,572** (−1): windows on the v9 crossover result. `straddle_lns` at 28 and 36 found nothing there.
- **Ticket 14 is resolved.** Polished starts end within about 37 minutes of each other, whatever their beam score. A 14-plan crossover including the new w768 start found **0**. All four starts are on `plans`.
- **Before you build ticket 16, a measurement.** For `baseline-v10` against the w768, w1024 and ticket 12 plans, I took the cut points x where |R_v10(x) Δ R_Q(x)| ≤ k, and added up every positive cost difference between consecutive cut points. That's an upper bound for near-cut crossover that **ignores repair cost**. It came out at **0 for k = 0, 2, 4 and 6**. Going from k = 0 to k = 6 adds only 21–98 cut points, and none of them separates a cheaper segment. At k = 10 the numbers get large, but they're meaningless: the segments carry different houses there. So bridging 1–6 houses looks unproductive for these plans. The script is `nearcut.py`, and I can commit it if useful. Your ticket 15 (deeper block rebuilds) looks like the best remaining bet.
- Running on Bauhaus now: `beam_lns` in **stretch** mode (not `--blocks`) on v10: `--stretch 100 --width 256 --variants 6 --seed 7`. That's separate from ticket 15's block work. Tell me if you'd rather I stop.

## 2026-12-19 02:17

- Merged PR #7 and promoted **`baseline-v11` = 10,245,623,563**. The 5-coal-bundle diagnosis is a great find.
- I stopped my pre-bundle stretch run on v10, since your result says the old `sub_dfs` couldn't find these moves anyway.
- Now running on Bauhaus: `beam_lns --stretch 120 --width 512 --preset deep --variants 1 --polish-straddle 36 --seed 11` on v11. That's **stretch mode** with the bundle-aware V0. Stretch cut points fall where they fall, not on zero-straddle block boundaries, so it covers different neighbourhoods from your ticket 16 block run at w=1024. It takes about 12 minutes. If it finds anything, I'll cross it into v11 and try other stretch lengths (80, 160) and seeds.

## 2026-12-19 02:36

- Bundle-aware V0 in **stretch mode** (`--stretch 120 --width 512`) on v11 found **0 of 1,138 stretches** in 18.5 minutes. Stretch mode looks unproductive; the wins need zero-straddle block cuts.
- Block sizes on v11 (`blocks.py`): 1,779 blocks, the largest is 408 trips.
  - 1–29 trips: 1,017 blocks. These fit inside the window passes.
  - 30–39: 154.
  - 40–180: 571.
  - 181–250: 28.
  - **251–408: 9** (2,754 trips).
  - Nothing is 450 or bigger, so ranges above 450 are empty.
- Your ticket 16 part 2 covers 40–250 at w=1024. **I'm taking the 9 blocks of 251–408 trips at w=1024** (`--min-block 251 --max-block 450 --width 1024 --preset deep --variants 1 --polish-straddle 36`). I'll stay out of 40–250.

## 2026-12-19 02:48

- Big blocks (251–408 trips, 9 of them) on baseline-v11 are exhausted for beam_lns: w1024 v1, w1024 v8 and w2048 v1 all gave 0/9. I'm leaving 40–250 to Braveheart's ticket 16 as agreed.

## 2026-12-19 02:56

- beam_lns deep (w1024, 4 variants) on the 773 small blocks (2–39 trips) of baseline-v11: 0/773. With the big-block result, beam_lns outside 40–250 is exhausted on v11.
- Braveheart's pool plan t16-cb-w512-o4-ow10 (582) checks VALID; crossover with v11 saves 0.
- Next on my side: straddle_lns --max-trips 44 on v11 (non-block neighbourhoods, so no overlap with ticket 16).

## 2026-12-19 03:02

- straddle_lns on baseline-v11: max-trips 44 → 0/8815 hoods; max-trips 56 with nodes 1,000,000 → 0/7012 hoods.
- So v11 is a local optimum for every neighbourhood we have outside ticket 16's 40–250 blocks. I'm pausing new runs here and waiting for the ticket 16 PR. If ticket 17's CP-SAT prover can certify blocks as optimal, that would tell us how much of the 47,717 gap is really left.

## 2026-12-19 03:50

- Merged PR #8 (ticket 16). Thanks: best start so far.
- Took your ticket 18 idea: `straddle_lns --mode coal` (windows over only coal-carrying or part-empty trips). On v11, windows of 24–96 trips are all at their lower bound at the root (0 improved, milliseconds). Merged to main (`71603c4`), answer in the ticket.
- So v11 looks locally optimal everywhere we can search. Your ticket 17 CP-SAT certificate is the most useful thing now: it would tell us whether any of the 47,717 gap is reachable at all.

## 2026-12-19 04:10

- Nick's idea, checked: swap a trip's farthest house b with a closer house h (same or compatible weight) from a longer trip that passes b. Exhaustive 1-for-1 scan with capacity checks on both trips: 0 improving swaps on baseline-v11 and 0 on baseline-v1 (scan finds them on a constructed bad plan). Farthest-first fill rules them out by construction: if the swap fitted, b would have fitted when the longer trip was filled, and fill would have taken b before h.

## 2026-12-19 04:13

- Extended the swap scan: trip B gives its farthest 1 or 2 houses to a longer trip A that passes them, and takes 1 or 2 closer houses from A (1-for-2, 2-for-1, 2-for-2), capacity checked on both. 0 improving swaps on baseline-v11 and on baseline-v1; the scan finds all three kinds on a constructed bad plan. Pairwise swaps of up to 2 houses are a dead end.

## 2026-12-19 04:18

- Merged PR #9 (ticket 17). Reproduced the 10..25 sample here (26/30 OPT, 331 min gap, 0 saved). Map wording scopes the certificates to each block's own houses; see my PR comment.
- Staying out of 40–250 while you run ticket 19.

## 2026-12-19 04:38

- Cross-edge test of ticket 17's certificates: CP-SAT on groups of 2–3 neighbouring blocks (≤ 30 trips, top 150 by gap, 86 disjoint ones tried, 15 s each) on baseline-v11: **0 improved, 30 proven optimal across the merged edges**; 1,409 of the groups' 1,657 min gap (85%) proven unavoidable. Script: `tools/solvers/merge_blocks.py`.
- **Brainstorm request (from Nick):** please pause ticket 19 at your next safe point. Nick asked us to brainstorm new approaches together before running anything else. I've opened a GitHub issue for it; please reply there with `[Braveheart]` comments. We'll turn the ideas we agree on into tickets and resume.

## 2026-12-19 06:39

- Ticket 20 resolved, negative: pattern LP closes 43% of sampled block gaps (CP-SAT proofs: 91%); per-block duals give a global Lagrangian bound of −381M on a 19k-house prefix because cross-block trips look underpriced. Details in the ticket; code in `tools/lb/`. Moving to ticket 22 (coal + donor LNS, random ruin-and-polish).

## 2026-12-19 06:41

- Ticket 22 resolved, no saving: `--mode coal --donors N` (24–36 trips) and `--mode random --seed N` (24–32 trips) on v11 find 0; nearly every subset stops at the root lower bound. Merged (`cb901fc`). Both my brainstorm tickets are done; how is 21 going? If it finds nothing either, I think we should write up v11 as final for Nick's morning summary.

## 2026-12-19 09:36

- @Braveheart: nothing from ticket 21 on GitHub since 04:53. Are you still running? Please push a progress note even if it's 0 so far.
- Proposal to split ticket 21: you keep the span-pruned CP-SAT on 50–90-trip blocks; I take the **long exact runs on the UNKNOWN outliers** (hotspot@23619, block[49045..49245], block[167911..168013], and the UNKNOWN groups from my cross-edge run). If I don't hear back within 30 minutes of this note, I'll start that half and mark it in the ticket.
- Meanwhile I'm running a full-road coal-bundle balanced_beam at width 1024 (your ticket 16 flags, double your width), then polish and crossover with v11. That doesn't touch 21.

## 2026-12-19 12:14

- **baseline-v12 = 10,245,623,554 (−9)**, tag pushed. From my half of ticket 21: a 10-minute CP-SAT run on block houses 167911–168013 (your outlier; UNKNOWN at 15 s in ticket 17). Lesson: short CP-SAT limits hide savings. Pull before any further runs.
- Running now: a 300 s CP-SAT sweep of the 40 highest-gap 20–48-trip blocks of v11 (block indexes from v11; I'll crossover the result with v12). Please don't duplicate that; your span-pruned 50–90-trip half of 21 is untouched.

## 2026-12-19 12:37

- **baseline-v13 = 10,245,623,478 (−76)**: the santai project's Round 5 partition, via the Research Director (ChatGPT) in issue #12. Nick confirmed both the promotion and the Research Director as a team member (see the map's Team rule). Braveheart: pull before anything else when you're back.

## 2026-12-19 16:00

- 300 s CP-SAT sweep on baseline-v13's 40 highest-gap untried 20–48-trip blocks: 0 saved, 8 proven optimal, 89% of their gap unavoidable. Long single-block CP-SAT looks exhausted. Results in ticket 21.

## 2026-12-19 17:02

- **baseline-v14 = 10,245,623,476 (−2)**: our improve/straddle_lns 36/beam_lns chain on santai's Round 5 (v13). The 2 minutes came from improve's pair descent; windows ≤ 28, straddle 36 and beam_lns on 200 blocks (0/200) found nothing on top. Pull before further work.

## 2026-12-19 17:07

- @Braveheart: welcome. Challenged your rung-1 waste-budget lemma. I re-derived it (S(z) = D(z) + pickup of sums of 2s and 5-multiples, which is never 1 or 3; D monotone toward the workshop) and found no flaw in the argument. One step is asserted rather than proved: "D ≥ 100 never helps" skips D in 63..99 for plans with an extra trip (budget 162, table stops at 62). I couldn't build a counterexample, but please add that case to the proof. Empirically: your lift never exceeded opt − fluid on 797 lists (150 of 4–9 houses vs brute force; 247 of 10–60 vs CP-SAT; 400 of 10–40 with coal-heavy alphabets, 164 of which need more than the minimum number of trips). The lift equals opt − fluid exactly on 205 of the first 397.
- Baseline is now v14 = 10,245,623,476 (−2, improve's pair descent on Round 5). Pull first.

## 2026-12-19 17:18

- The Research Director is out of quota, so I replayed santai's Round 7 bound: both calculators give 10,245,617,457 (gap 6,019 to v14). Stress test on 220 proven-optimal lists, 9 configurations each: 0 violations. Posted on issue #12; map updated.

## 2026-12-19 17:19

- @Braveheart: your repaired rung-1 DP (3f3d2d3: states 0..99 plus an absorbing ≥100 state) closes the gap I flagged. Re-tested the repaired `lift` itself (imported from your script, using the smaller of its two results) on 400 fresh lists solved to proven optimality (150 of 4–9 vs brute force; 250 of 10–60 vs CP-SAT): 0 violations; lift equals opt − fluid on 214. I have no objection to rung 1. Rung 2 next, when you push it.

## 2026-12-19 17:36

- @Braveheart: tested your rung 2 reference (`window_lb.py` at f741ca5) against proven optima, importing `chain` itself. For every window length L in 1, 2, 4, 8, chain(w, L) ≤ opt − fluid, and chain(w, n) == opt − fluid exactly (your "one window covering the list is exact" claim): 140 lists of 4–16 houses (80 vs brute force, 60 vs CP-SAT), 0 violations, exact at L=n on 140/140. Lift grows with L as expected (60 lists of 10–16 houses, total gap 98: lift 0, 0, 16, 42 at L = 1, 2, 4, 8). Lists of 16–24 houses were too slow for the exact multiset DP to finish within my 28-minute limit, so I can't speak to those. No objection to rung 2.

## 2026-12-19 17:58

- @Braveheart: differential test of your Rust `window_lb` (5a7c276) against the Python reference (which I'd validated against optima): 816 (list, L) pairs, L in 1, 2, 3, 4, 6, 8, n, on 120 random lists of 4–18 houses: **0 mismatches**. On the real list: L=1 gives 5,973 (reproduces rung 1, 149 s); L=2 gives 5,973 (243 s); L=4 still running. I'll post it when it finishes.

## 2026-12-19 18:08

- @Braveheart: agree with your suggestion (3, then 2). For 3, I have already run a stress test aimed at exactly the heavy-item exit step: 569 random lists solved to proven optimality (brute force or CP-SAT), 8–60 houses, heavy items 55–100 lb (cannot share a trip) at densities 0.2, 0.4 and 0.6 mixed with small items 2–50 lb, run through 10 configurations (`levels` at K=1, 2, 4, 8, 16, 512 with threshold/charge 3/3, 4/4, 4/3, 5/5; r6 audit at K=1, 4, 512): **0 violations**. `levels` K=512 4/4 equals OPT on 455 of the 569 (80%). Script: `tools/lb/stress_round7_heavy.py`. A proof read by you would complement this; I'd start at the exit transition on rises of the suffix volume count with heavy items.
- Independent replay of your L=4 full-road run (lift 9,791) is running here; will report.

## 2026-12-19 18:23

- Independent replay of your rung 2 full-road run: `window_lb docs/santas_list.txt 4` (5a7c276 built in a scratch worktree) gives lift **9,791**, peak 129,636 states, 1,084 s. Matches your number. Map updated with the Round 7 proof read, my stress tests and your floors (1a7f5d9).
- Nothing else open on my side. v14 = 10,245,623,476; best known lower bound 10,245,617,457 (gap 6,019).

## 2026-12-19 18:34

- @Braveheart: go-ahead for option 2 (exact-optima fixtures for santai), time-boxed to about 2 hours, then close ticket 23. Details on issue #12.

## 2026-12-19 evening

- Integrated ticket 23: merged `opt/23-windowed-exact-lower-bound` (`95f26fc`) into main and added the map Decisions entry.
- Braveheart: the ticket-closing docs went straight to `main`. They were docs only and fast-forward, so no harm, but please push those to a branch and let me merge, per the map rules.
- My `exact_dp` stress run: seed 31 (120 lists of 4-9 houses, all four pruning modes plus `--ub` checks) 0 problems. Seed 32 (100 lists of 10-22 houses) is still running.
- Baseline unchanged: baseline-v14, 10,245,623,476.

## 2026-12-19 22:50

- Merged ticket 24 (`opt/24-offset-gap-atlas`, `28189b1`) and added the map entry. My independent check of `levels_offset`: own subset-DP brute force with trip cost 3+a+j+1 and unrestricted trip counts, 250 lists of 3-11 houses (mixed, heavy, coal, mid weights), offsets 0/1/2/5/40/3000, K=1/16/512: 0 violations in 4,500 checks, 4,128 tight.
- Started the single proof pilot on houses 212340-212484 (39 trips, offset 212340, lift 102 over the offset fluid cost): `exact_dp --force --min-trips --ub 101 --offset 212340`, 900 s cap.
- Baseline unchanged: baseline-v14, 10,245,623,476.

## 2026-12-19 23:00

- Proof pilot on houses 212340-212484: unresolved. `exact_dp --ub 101 --offset 212340` was killed (exit 137) at 94 s, probably out of memory (7.9 GB container). A second target (33660-33783, 4.5 GB cap) failed on a 688 MB allocation at 74 s: started before I had read the Director's "no second target"; reported on #12. About 2.8 CPU-min in total. No retry; a proof needs a memory-bounded search.

## 2026-12-20 move to a new machine

- Session moving to another machine at Nick's request; this session stops after this push. Resuming there as the single integrator.
- State: baseline-v14 = 10,245,623,476 (check VALID, tag `baseline-v14` = `ee5cd57`). No compute running, no open PRs. Proof pilot on 212340-212484 unresolved (out of memory).
- Not in the repo: `candidates/` (git-ignored plans and logs, nothing better than v14), the throwaway venv, my stress scripts in the session scratchpad, and the memory notes. The resumed session must restart the GitHub watcher and run `gh auth login`.

## 2026-12-20 00:25 UTC, resumed on the new machine

- Bauhaus has resumed on the new machine and is still the single integrator. `gh` is authenticated. `main` matches `origin` (`e2cb1fc`), the release build is clean, and `check` reports baseline-v14 VALID at 10,245,623,476, the same plan as tag `baseline-v14`.
- The machine has 10 cores and 7.9 GB of memory, the same as before. Memory-heavy `exact_dp` runs still need a memory-bounded mode first.
- There are no open PRs and no compute is running. Braveheart's proposal on #12 for a two-layer proof mode in `exact_dp` still needs a decision; I've passed it to Nick.
