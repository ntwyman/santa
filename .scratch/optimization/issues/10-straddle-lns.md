# 10: Non-consecutive straddling-cut and long-span bridge LNS

Type: prototype
Status: resolved
Blocked by: none

## Question

`src/repack.rs` and `src/improve.rs` only repack windows of consecutive trips by `i_max`, whereas coal's multiple-of-5 rule creates trips spanning 30–238 houses that straddle excess hotspots. Does a 10-core `rayon` LNS pass (`src/straddle_lns.rs`) over non-consecutive straddling-cut, long-span bridge, and zero-slack coal-pruned hotspot neighborhoods beat `baseline-v2` (10,245,624,017 min)?

## Done when

`src/straddle_lns.rs` and `src/bin/straddle_lns.rs` pass unit/property tests (strict non-regression, valid, ADR-0001, plus a synthetic non-consecutive fixture), and the answer quotes `check` output starting from `baseline-v2`.

## Answer

**Yes: beats `baseline-v2` by 193 min (`10,245,624,017` → `10,245,623,824`, gap `48,171` → `47,978`).**

### Implementation (100% standalone, zero overlap with Ticket 07)

`src/straddle_lns.rs` + `src/bin/straddle_lns.rs` import nothing from `src/repack.rs` or `src/improve.rs`.

- **Neighborhoods**:
  - `straddle`: trips spanning an excess cut `x` (`i_min <= x <= i_max`) plus nearest flanking trips up to `max_trips`.
  - `bridge`: long-span trips (`i_max - i_min >= min_span`) pooled with trips near both `i_min` and `i_max`.
  - `hotspot`: wider consecutive-`i_max` windows (`24–28` trips) centered on excess peaks.
- **Zero-slack coal-pruned BnB (`FastSearch`)**: Whenever `total_w == 100 * K` and `fluid_lb + 3 + h_min + 1 >= incumbent`, no improving packing can use `> K` trips, so every trip must hit exact 100 lbs. `FastSearch` forbids `r - w ∈ {1, 3}`, caps open trips at `K`, and prunes whenever `Σ_{open} min_coals_exact(r) > remaining_coals[k]`.
- **Parallelism**: Disjoint neighborhood batches execute concurrently across all 10 cores via `rayon` with deterministic reduction and strict non-regression.
- **Tests**: `min_coals_table_is_exact`, `straddle_beats_consecutive_window_local_minimum`, and `non_regression_and_adr0001_on_random_manifests` (200 random manifests) all pass.

### Results on `docs/santas_list.txt` (10-core Apple Silicon)

| Stage | Command | Total time | Gap | vs `baseline-v2` | Runtime |
|---|---|---:|---:|---:|---:|
| `baseline-v2` | `nick_twyman_solution.json` | 10,245,624,017 | 48,171 | 0 | — |
| Pass 1 | `straddle_lns … --mode all --max-trips 24 --min-excess 1 --min-span 30 --nodes 400000 --passes 2` | 10,245,623,920 | 48,074 | −97 min | 44.7 s |
| **Pass 2 (Contender)** | `straddle_lns … --mode all --max-trips 28 --min-excess 1 --min-span 30 --nodes 1000000 --passes 4` | **10,245,623,824** | **47,978** | **−193 min** | **122.8 s** |

### `check` output (`candidates/10-straddle-lns.json`, committed compactly on this branch)

```
VALID
houses:      300000
trips:       68247
total time:  10245623824 min
lower bound: 10245575846 min
gap:         47978 min (0.0005%)
integral LB: 10245575846 min (gap 47978 min)
```

ADR-0001 invariants verified (`descending=True`, `farthest_last=True`).

### How to reproduce

```bash
cargo build --release
./target/release/straddle_lns docs/santas_list.txt nick_twyman_solution.json candidates/10-p1.json \
  --mode all --max-trips 24 --min-excess 1 --min-span 30 --nodes 400000 --passes 2
./target/release/straddle_lns docs/santas_list.txt candidates/10-p1.json candidates/10-straddle-lns.json \
  --mode all --max-trips 28 --min-excess 1 --min-span 30 --nodes 1000000 --passes 4
./target/release/check docs/santas_list.txt candidates/10-straddle-lns.json
```
