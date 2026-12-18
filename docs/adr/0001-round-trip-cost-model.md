# 1. Every trip is a round trip; farthest trip listed last

Status: accepted (2026-12-18)

## Context

The rules say Santa "flies back and forth". They don't say whether the final trip returns to the workshop. If it doesn't, the last trip in the array costs `3 + (i_max + 1)/2`, and scheduling the farthest trip last saves about 150,000 minutes. The organizers haven't been asked.

## Decision

Score every trip as a full round trip, and list the trip to the farthest house last in the output. Under the round-trip reading, order costs nothing. Under the one-way reading, this order is the best possible. Indexes within a trip are listed in descending order, like the sample answers.

## Consequences

Every optimization keeps the farthest trip last. The `check` binary scores round trips only, so a claimed one-way saving has to be shown separately.
