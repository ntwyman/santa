# 1. Every trip is a round trip; farthest trip listed last

Status: accepted (2026-12-18); confirmed by the organizers the same day

## Context

The rules say Santa "flies back and forth". They don't say whether the final trip returns to the workshop. If it doesn't, the last trip in the array costs `3 + (i_max + 1)/2`, and scheduling the farthest trip last saves about 150,000 minutes. The organizers have since confirmed that the final trip is timed until Santa gets home, so every trip is a round trip (ticket 06).

## Decision

Score every trip as a full round trip, and list the trip to the farthest house last in the output. Under the round-trip reading, order costs nothing. Under the one-way reading, this order is the best possible. Indexes within a trip are listed in descending order, like the sample answers.

## Consequences

Every optimization keeps the farthest trip last. The `check` binary scores round trips, which matches the official rules. Listing the farthest trip last is no longer a hedge, just a convention that keeps output stable.
