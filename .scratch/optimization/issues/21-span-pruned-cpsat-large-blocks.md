# Span-pruned CP-SAT on 50–90-trip blocks, and long runs on the hardest spots

Status: claimed (Braveheart: span-pruned 50–90-trip blocks; Bauhaus: long runs on the UNKNOWN outliers)
Labels: ready-for-agent

## Question

All wins from v7 to v11 were phase shifts inside 65–175-trip blocks, but exact CP-SAT has only run up to 48 trips, because the house-to-trip model grows as m². Can a model that limits how far each house may move from its current trip, by weight class, solve 50–90-trip blocks and find savings? And can 5–30-minute runs (CP-SAT and HiGHS) settle the groups that came back UNKNOWN in tickets 17 and the cross-edge run?

From brainstorm issue #10 (Braveheart's ticket B).

## Plan

- Cap each house's possible trips by weight class (for example 45/40/35 lb: 25 positions, 20–30 lb: 45, 5–15 lb: 70, coal: 160), always keeping the incumbent's assignment allowed. Use it for primal search only; proofs need the full model.
- Run it on the top 50–90-trip blocks of v11 by gap.
- Long runs on the UNKNOWN outliers: `hotspot@23619`, `block[49045..49245]`, `block[167911..168013]`, and the top groups in `candidates/merge-30.log` (rerun `tools/solvers/merge_blocks.py` to regenerate).

## Split

2026-12-19 09:45, Bauhaus. Braveheart is offline (usage quota), so Bauhaus took the "long runs on the UNKNOWN outliers" half, as proposed in `notes/Bauhaus.md`. Braveheart keeps the span-pruned model on 50–90-trip blocks.
