# 14: Sweep balanced_beam settings, polishing every start fully

Type: prototype
Status: claimed (Bauhaus)
Blocked by: none

## Question

The improvers are exhausted on `baseline-v7` (ticket 13), and the starting plan decides where polishing ends up: ticket 11's start ended 60 minutes below ticket 03's after the same polishing. Do other `balanced_beam` settings (width, `--openers`, `--opener-window`) give starts that, after the full polish (`improve window=8,12,16,20,24`, then `straddle_lns` at 28 and then 36 trips), finish below `baseline-v7` (10,245,623,617)?

## Done when

The answer has a table of each setting's beam-only score and polished score, with runtimes. Anything below `origin/main` is promoted. The sweep leaves Braveheart's ticket 12 (ruin-and-recreate) alone.
