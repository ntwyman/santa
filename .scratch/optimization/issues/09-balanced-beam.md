# 09: Parallel inventory-balanced and rollout-guided beam search

Type: prototype
Status: resolved
Blocked by: none

## Question

`src/beam.rs` (ticket 03) runs single-threaded, ranks states purely by `g + fluid_lb` (blind to local coal-mod-5 depletion and heavy-vs-small weight skew), and always opens at the farthest remaining house. Does a 10-core `rayon` beam search (`src/balanced_beam.rs`) with frontier balance penalties, short exact-fill rollouts, and optional 2nd-farthest opener—followed by existing window repacks—produce a better global phase and beat `baseline-v2` (10,245,624,017 min)?

## Done when

`src/balanced_beam.rs` and `src/bin/balanced_beam.rs` pass unit/property tests (reproducing `Fill::Exact` at control settings, valid, ≥ LB, ADR-0001), and the answer records `check` results on `docs/santas_list.txt` both standalone and chained with window repacking.

## Answer

**Yes: `--skip-opener` + 10-core `rayon` beats Ticket 03's best beam by 1,827 min in ~45% less runtime (`10,245,628,806` → `10,245,626,979`, gap `51,133`, 192.6s), and chained with `improve` + `straddle_lns` beats `baseline-v2` by 74 min (`10,245,623,943`).**

### Implementation

`src/balanced_beam.rs` + `src/bin/balanced_beam.rs` (`src/beam.rs` untouched):
- Parallelizes per-trip state expansion and scoring across all cores with `rayon`.
- Adds O(1) prefix weight-class count tables (`cnt[x][10]`) for optional analytic frontier penalties (`--lag-w`, `--coal-w`, `--heavy-w`) and optional short exact-fill greedy rollouts (`--rollout`).
- Adds `--skip-opener`: branches on opening a trip at the **2nd-farthest** remaining house when the farthest pairs poorly with the local frontier.
- Tests (`control_matches_exact_fill` on 200 random manifests, `balanced_and_rollout_configs_are_valid_and_adr0001` on 200 random manifests) all pass.

### Tier 1 Proxy Ablation (3×10k slices of `docs/santas_list.txt`)

| Experiment | 3×10k Gap | Runtime | Finding |
|---|---:|---:|---|
| `solve` (`Fill::Exact`) | 15,642 min | 0.50 s | Control |
| `beam 32 3 32` (single-threaded) | 5,065 min | 11.49 s | Ticket 03 control |
| `balanced_beam w=32 --skip-opener --lag-w 0.03 --coal-w 0.4 --heavy-w 0.2` | 6,292 min | 6.35 s | **Falsified**: non-admissible penalties hurt ranking |
| `balanced_beam w=32 --rollout 2 --rollout-top 96` | 5,285 min | 6.24 s | **Falsified**: myopic greedy rollout hurts vs fluid LB |
| `balanced_beam w=128` (pure fluid LB, 10-core) | 4,961 min | 17.03 s | −104 min from 4× beam width |
| **`balanced_beam w=128 --skip-opener`** | **4,829 min** | **19.45 s** | **−236 min vs control (−132 min from `--skip-opener` alone)** |

### Full `docs/santas_list.txt` Results (all `VALID`, 68,247 trips, ADR-0001 verified)

| Pipeline | Total time | Gap | vs `baseline-v2` | Runtime |
|---|---:|---:|---:|---:|
| Ticket 03 (`beam 64 3 32`) | 10,245,628,806 | 52,960 | +4,789 | 348.9 s |
| **`balanced_beam w=128 --branch 3 --children 32 --skip-opener`** | **10,245,626,979** | **51,133** | +2,962 (**−1,827 vs T03**) | **192.6 s** |
| + `improve window=8,12,16 states=500000 threads=8` | 10,245,624,177 | 48,331 | +160 (**−19 vs T05 stage 2**) | 324.0 s |
| + `straddle_lns --max-trips 24 --nodes 500000 --passes 4` | **10,245,623,943** | **48,097** | **−74 min** | 54.0 s |

Standalone `check` output:
```
VALID
houses:      300000
trips:       68247
total time:  10245626979 min
lower bound: 10245575846 min
gap:         51133 min (0.0005%)
integral LB: 10245575846 min (gap 51133 min)
```

### How to reproduce

```bash
cargo build --release
./target/release/balanced_beam docs/santas_list.txt candidates/09-bbeam-w128-skip.json \
  --width 128 --branch 3 --children 32 --skip-opener
./target/release/check docs/santas_list.txt candidates/09-bbeam-w128-skip.json
```

(Once Ticket 07's unified repacker merges, chaining `balanced_beam --skip-opener` → unified repacker → `straddle_lns` is a strong candidate for pushing further below `10,245,623,824`.)
