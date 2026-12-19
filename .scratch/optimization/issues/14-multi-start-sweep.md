# 14: Sweep balanced_beam settings, polishing every start fully

Type: prototype
Status: resolved
Blocked by: none

## Question

The improvers are exhausted on `baseline-v7` (ticket 13), and the starting plan decides where polishing ends up: ticket 11's start ended 60 minutes below ticket 03's after the same polishing. Do other `balanced_beam` settings (width, `--openers`, `--opener-window`) give starts that, after the full polish (`improve window=8,12,16,20,24`, then `straddle_lns` at 28 and then 36 trips), finish below `baseline-v7` (10,245,623,617)?

## Done when

The answer has a table of each setting's beam-only score and polished score, with runtimes. Anything below `origin/main` is promoted. The sweep leaves Braveheart's ticket 12 (ruin-and-recreate) alone.

## Answer

2026-12-19, Bauhaus. **No single start beats the baseline once polished, and after three starts more of them stop helping crossover too.** Each start was polished with windows 8–24, then `straddle_lns` 28, then `straddle_lns` 36.

| `balanced_beam` setting | Beam only | + windows | + `straddle_lns` 28 | + `straddle_lns` 36 | Runtime |
|---|---|---|---|---|---|
| Ticket 11: w512, 3 openers from 6 (Braveheart) | 10,245,625,257 | 10,245,623,683 | 10,245,623,655 | 10,245,623,621 | |
| w512, 4 openers from 8 | 10,245,624,926 | 10,245,623,683 | 10,245,623,654 | 10,245,623,637 | about 37 min |
| w1024, 3 openers from 6 | 10,245,625,130 | 10,245,623,665 | 10,245,623,634 | 10,245,623,600 | about 45 min |
| w768, 5 openers from 12 | 10,245,624,926 | 10,245,623,665 | 10,245,623,642 | 10,245,623,607 | about 45 min |

- **A better beam score doesn't carry through polishing.** Beam-only scores span 331 minutes, but polished results span only 37, and the order changes along the way.
- **The plans really are different.** They differ in 7,800–10,600 trips. The identical totals in the table are coincidences.
- **Crossover:** the first two starts, crossed with `baseline-v8`, gave −9 (that's `baseline-v9`). Adding the w768 start to a 14-plan crossover gave 0. At every crossover switch point (a point on the road where two plans have delivered exactly the same houses), the cheaper segment is already in use.
- **Conclusion:** more starts aren't worth about 45 minutes each. What should pay off is crossover that can also join plans where they differ by a few houses (ticket 16).

All four polished starts are on the `plans` branch.
