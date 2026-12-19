# Coal + flanking-donor sparse LNS, and random-subset ruin-and-polish in blocks

Status: claimed (Bauhaus)
Labels: ready-for-agent

## Question

Ticket 18's coal-chain windows hit the lower bound at the root because they hold only coal-carrying and part-empty trips, so a 5-coal bundle has nowhere to move. Does adding the 2–3 nearest non-coal trips carrying 10 lbs or 5+5 lbs on each side of every coal trip open real moves? And does ruining a random 35% of a 60–180-trip block and re-polishing find anything our right-to-left builders miss?

From brainstorm issue #10 (Braveheart's ticket C). Starts after ticket 20's first step.

## Plan

- Extend `straddle_lns --mode coal` with a donor option rather than adding a binary.
- Random-subset ruin-and-polish inside blocks, accept only strict improvements, check with `check`.
