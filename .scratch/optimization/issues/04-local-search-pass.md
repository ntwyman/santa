# 04: Improve a finished plan by swapping houses between trips

Type: prototype
Status: ready-for-agent
Blocked by: none

## Question

The baseline is never revisited after it's built. Write a pass that starts from a valid plan and repeatedly applies moves that lower some trip's `i_max` without breaking capacity. For example: swap a trip's farthest house with a nearer house of equal or lower weight from a trip that goes further out, or move a house into a trip that already reaches past it and has room. Possibly add simulated annealing on top. How much does that save starting from the baseline?

## Done when

An improvement pass with tests (plans stay valid, and the score never goes up for a strict-descent version). The answer has `check` output starting from the baseline plan, plus a note on which kinds of move actually produced savings.
