# 03: Look ahead when filling a trip

Type: prototype
Status: resolved
Blocked by: none

## Question

Exact fill picks greedily, one house at a time. Houses skipped because they don't fit force a later trip back out to them; that's where the gap comes from (map.md Notes). Would looking ahead (choosing the next k houses together, or a beam search across consecutive trips) reduce how often a far house gets left behind? Measure the total time against the baseline for a few values of k or beam widths.

## Done when

A new `Fill` variant or solver function exists with tests (valid, ≥ LB). The answer gives `check` output for each setting tried and states whether it beats the baseline. Running in under about 10 minutes on the full list is fine.

## Answer

**Yes: look-ahead beats the baseline by up to 110,903 min (gap 163,863 → 52,960, −68%).** Every setting tried except the greedy control beats it. All runs keep 68,247 trips, the farthest trip last and indexes descending within trips.

### What it does

`src/beam.rs`, `solve_beam(weights, BeamConfig { width, branch, children })`, with a CLI in `src/bin/beam.rs`. `Fill::Exact` is untouched.

- Each trip still starts at the farthest unassigned house. Each pick still follows the exact-fill rule: only houses that leave no 1 or 3 lbs stranded, unless none exists.
- At each pick, the search can branch to the `branch` farthest candidates (the farthest unassigned house of each weight class that fits). It does this depth-first with the greedy choice first, and stops after `children` candidate trips per state. Taking alternative *i* rules out options 0..i for the rest of that branch, so each house set is generated only once.
- The beam keeps the `width` best states after each trip. States are deduplicated by their remaining house set and ranked by minutes so far plus the fluid lower bound of the remaining houses. The remaining set is stored as "every index below `t`, plus a short `pend` list above it", so states are cheap to copy.
- `1 1 1` reproduces exact fill exactly, and a test asserts this on random manifests. More tests check that beam plans are valid, at or above the LB, farthest trip last, and descending.

### Results (`./target/release/check docs/santas_list.txt candidates/03-w<W>b<B>c<C>.json`)

| width | branch | children | runtime | total time | gap | vs baseline |
|---|---|---|---|---|---|---|
| 1 | 1 | 1 | 0.2 s | 10,245,739,709 | 163,863 | 0 (control) |
| 1 | 2 | 8 | 1.0 s | 10,245,665,229 | 89,383 | −74,480 |
| 1 | 3 | 32 | 6.1 s | 10,245,660,275 | 84,429 | −79,434 |
| 4 | 2 | 8 | 3.8 s | 10,245,639,655 | 63,809 | −100,054 |
| 8 | 2 | 32 | 15.7 s | 10,245,633,163 | 57,317 | −106,546 |
| 16 | 2 | 16 | 22.8 s | 10,245,631,769 | 55,923 | −107,940 |
| 32 | 2 | 8 | 31.6 s | 10,245,633,034 | 57,188 | −106,675 |
| 16 | 3 | 32 | 93.5 s | 10,245,630,730 | 54,884 | −108,979 |
| 64 | 2 | 16 | 94.4 s | 10,245,630,580 | 54,734 | −109,129 |
| 16 | 4 | 64 | 253.7 s | 10,245,631,522 | 55,676 | −108,187 |
| 128 | 2 | 16 | 181.3 s | 10,245,630,404 | 54,558 | −109,305 |
| **64** | **3** | **32** | **348.9 s** | **10,245,628,806** | **52,960** | **−110,903** |

`check` output for the best run (all runs reported VALID with 68,247 trips):

```
VALID
houses:      300000
trips:       68247
total time:  10245628806 min
lower bound: 10245575846 min
gap:         52960 min (0.0005%)
```

Run times are single-threaded, measured with several runs going in parallel on a 10-core machine.

### How to reproduce

```
cargo build --release
./target/release/beam docs/santas_list.txt candidates/03-w64b3c32.json 64 3 32
./target/release/check docs/santas_list.txt candidates/03-w64b3c32.json
```

### Observations

- Most of the gain comes from a one-trip look-ahead (width 1): −74k. A small beam (width 4) brings the total to −100k. Beyond that, returns fall off sharply: the gap levels out around 53–55k whether the beam is wider or the branching larger.
- The remaining ~53k may be close to what this move set can reach. Two things could close more: a ranking that looks further ahead than the fluid LB (e.g. greedy rollouts), or letting the trip opener be something other than the farthest house. Ticket 01's bound would say whether more is worth chasing.
- Promotion candidate for ticket 05: `candidates/03-w64b3c32.json` (regenerate with the command above; deterministic).
