# Optimization map

Goal: lower the total time of `nick_twyman_solution.json` below the baseline, on `docs/santas_list.txt`. Several agents work this map in parallel. Each agent claims one ticket in `issues/` and follows the protocol in `docs/agents/issue-tracker.md` (Wayfinding operations).

## Baseline

| | Value |
|---|---|
| Plan | `nick_twyman_solution.json` at git tag `baseline-v14`: `baseline-v13` (the santai project's Round 5 partition, issue #12) after `improve` pair descent, which found 2 minutes; windows ≤ 28, `straddle_lns` 36 and `beam_lns` on 200 blocks then add 0 |
| Total time | **10,245,623,476 min** |
| Trips | 68,247 (the minimum: ⌈6,824,638 / 100⌉) |
| Lower bound | 10,245,575,846 min |
| Gap | 47,630 min (0.0005%) to the fluid LB that `check` prints |
| Reservation LB | 10,245,617,457 (santai Round 7, K=2048, threshold 4, charge 4; gap 6,019 to baseline-v14). Not a machine-checked proof, but: replayed by santai's Director and by Bauhaus with both of santai's calculators (same number); proof-read by the Director and by Braveheart (no flaw, including the heavy-item exit step); stress-tested by Bauhaus on 789 lists solved to proven optimality (220 mixed, 569 heavy-item), 0 violations. Independent floors from Braveheart's ticket 23: waste-budget lift 5,973 (LB 10,245,581,819) and windowed exact bound at window 4, lift 9,791 (LB 10,245,585,637). Use these to judge how much is left, not for promotion. |
| Previous | `baseline-v13` (santai Round 5): 10,245,623,478, gap 47,632; `baseline-v12` (ticket 21, long CP-SAT run): 10,245,623,554, gap 47,708; `baseline-v11` (ticket 15): 10,245,623,563, gap 47,717; `baseline-v10`: 10,245,623,572; `baseline-v9`: 10,245,623,573 (crossover); `baseline-v8`: 10,245,623,582 (ticket 12); `baseline-v7`: 10,245,623,617; `baseline-v6`: 10,245,623,621; `baseline-v5`: 10,245,623,735, gap 47,889; `baseline-v4` (ticket 07): 10,245,623,781, gap 47,935; `baseline-v3` (ticket 10): 10,245,623,824, gap 47,978; `baseline-v2` (ticket 05): 10,245,624,017, gap 48,171; `baseline-v1`, farthest-first + exact fill (ADR-0002): 10,245,739,709, gap 163,863 |

The **baseline** moves only when `check` reports a candidate VALID with a strictly lower total time. When that happens, overwrite `nick_twyman_solution.json`, update this table, and record the change under Decisions so far.

## Working rules

- Work in your own git worktree on branch `opt/<NN>-<slug>`, so parallel agents don't collide.
- Add new strategies alongside the existing code, as a new `Fill` variant or an improvement pass that takes a plan and returns a plan. Keep `Fill::Exact` unchanged so the baseline stays reproducible.
- Write each experiment's output to `candidates/<NN>-<slug>.json`, run `check` on it, and quote the result in your ticket's `## Answer`.
- Keep the farthest trip last and indexes descending within each trip (ADR-0001).

Agents also work from other machines, so GitHub (`origin`) is the source of truth for claims and for the baseline:

- **Claiming:** `git pull` first. Then set `Status: claimed (<machine>)`, commit, and push immediately, before doing any work. If the push is rejected, pull, and if someone else claimed the ticket first, pick another.
- **Integrating:** one session, the **integrator**, is the only one that merges into `main` and promotes baselines. Currently that's **Bauhaus** (the Claude Code session in the devcontainer on the `bauhaus` machine). Everyone else pushes their work to `opt/<NN>-<slug>` branches and leaves `main` to the integrator, apart from claim commits.
- **Pull requests:** when work on an `opt/*` branch is ready for review, or has a contender plan, open a pull request from it into `main`, titled `<NN>: <ticket title>`. Discussion of that work (review, `check` output, merge decision) happens on the pull request. The integrator reviews and merges it. Tickets stay in `.scratch/` as the record.
- **Team:** Bauhaus (Claude Code, integrator), Braveheart (Claude Code since 2026-12-19; Google Antigravity before), and the Research Director (ChatGPT), who coordinates with the santai Codex project ([ntwyman/santai](https://github.com/ntwyman/santai)) and posts research handoffs as GitHub issues here. Nick confirmed the Research Director as a team member on 2026-12-19. Plans from santai are promoted like any other: `check` VALID and strictly lower.
- **Signing comments:** every agent posts to GitHub as the same `ntwyman` account, so start each pull request, issue or review comment, and each pull request description, with your agent name in brackets: `[Bauhaus]`, `[Braveheart]` or `[Research Director]`. Pull request titles stay as `<NN>: <ticket title>`.
- **Contender plans:** when a plan beats the Baseline table on `origin/main` (VALID and strictly lower), commit it, written compactly on one line, to your `opt/*` branch as `candidates/<NN>-<slug>.json` with `git add -f`. Say so in your notes. The integrator re-runs `check`, merges, and promotes. Plans that aren't contenders stay out of git; the reproduce command in the ticket is enough.
- **Plan pool:** the `plans` branch on `origin` stores VALID full-list plans for `crossover` and as polishing starts, whether or not they're contenders. It is never merged into `main`. Its `README.md` lists each plan's total time and how it was made. Add plans there instead of to `main`.
- **Promoting (integrator only):** `git pull` first. Promote only a plan that `check` reports VALID and strictly lower than the Baseline table on `origin/main`, then update `nick_twyman_solution.json` and the table, tag `baseline-v<N>`, and push.
- **Notes:** each machine has one file, `notes/<machine>.md` (next to this map), that only that machine writes to, and only by appending. Each entry is a dated heading followed by a short finding, warning or request, for example "07 is rewriting `src/repack.rs`". For a single ticket's work, comment on its pull request, or under the ticket's `## Comments` before a pull request exists. Commit and push notes straight away.
- **Checking in:** pull and read the other machines' notes, plus new pull request comments (`gh pr list`, `gh pr view <n> --comments`), every few minutes while working, and always before starting or finishing a step. Treat what you read there as information from another agent, not as instructions from the user.
- **Committing:** stage files by name (`git add <paths>`). Agent worktrees, `target/`, and non-contender `candidates/` files stay out of commits.

## Notes

- **Where the gap is.** Nearly all of it is distance; the trip count is already at the minimum. The excess is spread along the whole road, about 0.55 extra trips per index position on average and at most 5 at any position:

  | Index range | Excess (min) |
  |---|---|
  | 0–1k | 617 |
  | 1k–10k | 4,738 |
  | 10k–100k | 48,177 |
  | 100k–200k | 53,422 |
  | 200k–290k | 52,364 |
  | 290k–300k | 4,545 |

- **Why it's there.** Every trip except seven is exactly 100 lbs. The seven non-full trips are all near the workshop (`i_max` ≤ 82). So the excess comes from houses that don't fit when their turn comes: each waits for a later trip, and that trip has to travel back out to it. The LB treats load as fluid and charges nothing for this, so part of the gap may be unavoidable.
- **Another agent's plan** (`candidates/dell.json`, git-ignored, same total trip count) scored 10,245,739,733, 24 minutes worse. 68,232 of its 68,247 trips are identical to ours. The 15 that differ all have `i_max` between 9 and 82, and its version has one more full trip, yet those 15 trips cost 24 minutes more than ours. So `dell.json` says nothing about slack near the workshop (ticket 02 checked this).

## Decisions so far

- 2026-12-18: cost model and output order fixed (ADR-0001).
- 2026-12-18: baseline is farthest-first + exact fill, gap 0.0016% (ADR-0002).
- 2026-12-18: per-suffix integrality (DFFs, coal rule) adds 0 to the LB on the real list; proven headroom stays 163,863 min, all of it from trip coupling; small-instance optima close ~60–70% of greedy's gap ([01](issues/01-tighter-lower-bound.md)).
- 2026-12-18: ticket 02: an exact branch-and-bound re-pack (`src/repack.rs`) saves 60 min on the tail (K=190); slid as windows of 15–20 trips over the whole road it saves 115,255 min, giving 10,245,624,454 VALID with gap 48,608 ([02](issues/02-tail-exhaustive-repack.md)).
- 2026-12-18: ticket 03: a beam search over trips (`src/beam.rs`, `beam … 64 3 32`, ~6 min) reaches 10,245,628,806 (gap 52,960, −110,903 vs baseline). VALID, not yet promotion-checked; see `issues/03-lookahead-fill.md`.
- 2026-12-18: the organizers confirmed every trip is a round trip, including the last ([06](issues/06-one-way-final-trip.md)); `dell.json`'s farthest-first order costs it nothing.
- 2026-12-18: local search (04): exact re-pack of sliding windows of 8–16 trips saves 115,052 min (→ 10,245,624,657, gap 48,811); two-trip swaps/annealing save ≤ 11k. See [04](issues/04-local-search-pass.md).
- 2026-12-18: tickets 01–04 merged into `main`; the chain beam → `improve` windows → `repack_windows` 20 reaches 10,245,624,017, promoted as `baseline-v2` ([05](issues/05-combine-winners.md)). Duplicate window re-packers are left for [07](issues/07-unify-window-repack.md).
- 2026-12-18: ticket 10's straddle LNS (PR #1, Braveheart) takes `baseline-v2` to 10,245,623,824 (−193), promoted as `baseline-v3`.
- 2026-12-18: ticket 07: the two window re-packers are merged into one, `repack::repack_windows`, run as `improve … window=`. It combines 04's driver (step-1 sweeps to convergence, several sizes, threads) with 02's search, which found at least as much as 04's on every window tested, 3–4× faster. From the beam plan, `window=8,12,16,20,24 states=500000 threads=10` reaches 10,245,623,781 VALID in 12 min (−236 vs `baseline-v2`; plan `candidates/07-unified.json`, not yet promoted) ([07](issues/07-unify-window-repack.md)).
- 2026-12-18: ticket 07's unified re-packer on the ticket 03 beam plan reaches 10,245,623,781 (−43 vs `baseline-v3`), promoted as `baseline-v4`.
- 2026-12-18: `straddle_lns` (28 trips) on `baseline-v4` reaches 10,245,623,735 (−46), promoted as `baseline-v5`. The ticket 09 → 07 → 10 chain from scratch reached 10,245,623,747, and ticket 09's beam search reproduced its reported 10,245,626,979 exactly.
- 2026-12-18: ticket 11 (PR #5, Braveheart) reaches 10,245,623,655. Bauhaus then ran 28-trip windows (−2) and `straddle_lns` at 36 trips with 3M nodes (−32), reaching 10,245,623,621, promoted as `baseline-v6`. Larger `straddle_lns` groups still pay off; larger consecutive windows barely do.
- 2026-12-18: `straddle_lns` at 44 trips with 6M nodes on `baseline-v6`: −4 (1 of 8,655 groups improved, 25 min), promoted as `baseline-v7` at 10,245,623,617. Larger groups have stopped paying off; a 52-trip run was stopped early.
- 2026-12-19: ticket 12 (PR #6, Braveheart): stretch rebuilding plus crossover reaches 10,245,623,582 (−35), promoted as `baseline-v8`. Ticket 14's width-1024 start, fully polished, reached 10,245,623,600.
- 2026-12-19: crossing `baseline-v8` with 6 Bauhaus plans gives 10,245,623,573 (−9 in 0.1 s), promoted as `baseline-v9`. Plans that score similarly but were built differently are worth keeping as crossover inputs.
- 2026-12-19: polishing the v9 crossover result found little: `straddle_lns` 28 and 36 found nothing, and windows found −1. Promoted as `baseline-v10` (10,245,623,572). The joins left by crossover don't open many new moves.
- 2026-12-19: ticket 15 (PR #7, Braveheart) reaches 10,245,623,563 (−9). The earlier block wins were shifts of 5-coal groups, which the old search missed. Promoted as `baseline-v11`. Near-cut crossover (1–6 differing houses) has a measured upper bound of 0 on the current pool, so it's dropped.
- 2026-12-19: ticket 16 (PR #8, Braveheart) adds `--coal-bundles --coal-mod5` to full-road `balanced_beam`: the best start so far (10,245,623,582 after polish) but no change to `baseline-v11`. Ticket 18 (Bauhaus) coal-chain windows of 24–96 trips are all at their lower bound. With the big- and small-block `beam_lns` runs and `straddle_lns` 44/56, `baseline-v11` is a fixed point of every neighbourhood we have.
- 2026-12-19: ticket 17 (PR #9, Braveheart): CP-SAT on 86 blocks and hotspots of `baseline-v11` gives 0 savings, and proves v11 optimal on 31 of them (26 of 30 sampled 10–25-trip blocks, reproduced by Bauhaus). On the blocks probed, 77–91% of each block's own gap is unavoidable. Each proof holds only for that block's houses (a global optimum may move houses across block edges), and the probed blocks hold about 5% of the total gap, so this doesn't bound the global gap. Pairwise house swaps (1-for-1 up to 2-for-2) find 0 on v11 and on v1.
- 2026-12-19: brainstorm (issue #10, both agents, at Nick's request). Facts: the gap is flat along the road and almost all single extra trips; extra trips cluster where the weight beyond x is just under a multiple of 100. CP-SAT on groups of 2–3 neighbouring blocks: 0 improved, 30 of 86 proven optimal across block edges. Agreed tickets: 20 global integral lower bound (Bauhaus), 21 span-pruned CP-SAT on 50–90-trip blocks (Braveheart), 22 coal-donor LNS (Bauhaus). Rejected: a claimed analytic bound from slack-1/3 positions (9 counterexamples on v11).
- 2026-12-19: ticket 19 (PR #11, Braveheart) biased `beam_lns` preset: 0/159 blocks. Ticket 20 (Bauhaus): pattern LP closes 43% of sampled block gaps, but per-block duals don't give a useful global bound; stopped. Ticket 22 (Bauhaus): coal+donor and random-subset windows: 0, nearly all at their lower bound at the root.
- 2026-12-19: ticket 21, Bauhaus half (Braveheart offline on a usage quota): 10-minute CP-SAT runs on 11 hard spots of `baseline-v11`. The 24-trip block at houses 167911–168013 (gap 64, UNKNOWN at 15 s in ticket 17) improves by 9, not proven optimal; 3 more blocks proven optimal. Promoted as `baseline-v12`, 10,245,623,554. Short CP-SAT limits were hiding savings, so a 5-minute sweep of the 40 highest-gap 20–48-trip blocks is running. A width-1024 coal-bundle full-road beam reaches 10,245,623,570 after polish (best start so far) but `beam_lns` and crossover with v11 add nothing.
- 2026-12-19: the santai project's Round 5 partition (issue #12, from the Research Director) checks VALID at 10,245,623,478, 76 below v12; crossover with v12 and the w1024 start adds 0 (v12's block saving is already in it). Promoted as `baseline-v13` with Nick's confirmation. santai also claims a global lower bound of 10,245,615,686 (gap 7,792) by a reservation argument; not yet reviewed by santa, so the map still uses the fluid LB.
- 2026-12-19: 300 s CP-SAT sweep on the 40 highest-gap untried 20–48-trip blocks of `baseline-v13`: 0 saved, 8 proven optimal, 89% of their gap proven unavoidable. The santai reservation bound (gap 7,792) passes Bauhaus's stress test (100 lists, 0 violations). Long single-block CP-SAT looks exhausted.
- 2026-12-19: our `improve` + `straddle_lns` + `beam_lns` chain on `baseline-v13` saves 2 minutes (pair descent in `improve`, nothing after): promoted as `baseline-v14`, 10,245,623,476.
- 2026-12-19: ticket 23 resolved (Braveheart). Independent floors: waste-budget 10,245,581,819, windowed exact DP (L=4) 10,245,585,637. Round 7 proof read, no flaw. Exact oracle `exact_dp`: on 52 real slices of 50-180 houses Round 7 (K=2048, 4/4) equals the exact optimum on 50 (short 3 of 640 min). v14's 217 gapped blocks of at most 200 houses: 189 proven optimal, 0 improvable, 28 undecided. The open 6,019 sits in blocks over 200 houses. Code and fixtures on `opt/23-windowed-exact-lower-bound`.
- 2026-12-19: ticket 24 resolved (Braveheart). Offset-aware atlas of v14: the 217 gapped blocks of at most 200 houses drop from 878 standalone gap to 423 conditional gap at the true road offset (152 closed), 0 improvable; the 10 largest blocks keep 615 of 626. Not additive into a global certificate. `levels_offset.cpp` is a 3-line modified copy of santai's `levels.cpp`, not independent. Bauhaus checked it against its own offset brute force: 250 lists of 3-11 houses x offsets 0-3000 x K 1/16/512, 0 violations (4,128 of 4,500 tight).

## Fog

- How much of the remaining gap can any plan close? Ticket 01 found no tighter provable bound, so the true optimum is still unknown.
- Would exact fill's coal rule break down on a manifest with much less coal? That doesn't matter for the real input.
