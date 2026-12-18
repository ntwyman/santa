# 11: Distinct-weight multi-opener and wide parallel beam search

Type: prototype
Status: resolved
Blocked by: none

## Question

Ticket 09 showed that allowing a 2nd-farthest opener (`--skip-opener`) + 10-core `rayon` at `width=128` beat Ticket 03's best beam by 1,827 min in 192.6s. Currently `balanced_beam` only tries the 1st and 2nd remaining houses (even when both have identical weight, which is dominated) and caps the alternate opener at `children / 4`. Does branching over the top `K` **distinct weight classes** near the frontier (within a small lookahead window of the top remaining houses), optimizing inner-loop allocations, and scaling to wider beams (`width=256..512`) further reduce standalone beam gap and—chained with `improve` + `straddle_lns`—beat `baseline-v4` (`10,245,623,781 min`)?

## Done when

`src/balanced_beam.rs` (extended backward-compatibly with `--openers K`) passes all unit/property tests (reproducing `Fill::Exact` at control, valid, ≥ LB, ADR-0001), proxy ablation results are recorded, and any full-list contender beating `origin/main` is committed compactly on `opt/11-deep-multi-opener-beam` with `check` output.

## Answer

**Yes: beats `baseline-v5` (`10,245,623,735`) by 80 min (`10,245,623,655`, gap `47,809`), and beats Ticket 09's standalone beam by 1,722 min (`10,245,625,257`, gap `49,411`).**

### Implementation (`src/balanced_beam.rs`, `src/bin/balanced_beam.rs`)

Backward-compatible upgrade to `balanced_beam`:
- **Distinct-weight multi-opener (`--openers K`, `--opener-window W`, `--alt-children M`)**: Scans within `W` **road positions** of `top` (never stranding a far house indefinitely behind the frontier) and selects at most one opener per distinct weight class (skipping dominated same-weight openers). Restricts DFS picks to `<= opener` so each opener strictly defines `i_max` with zero duplicate trips across openers.
- **Tie-breaking fix**: Breaks equal `g + fluid_lb` ties by smaller `pend.len()` and higher `t` rather than smaller `g` (which previously favored deferring far houses).
- **Inner-loop speedups**: Stack-allocated `[(u32, u32); 10]` options in DFS (zero heap allocations), zero-clone `par_sort_unstable_by` + `dedup_by` instead of `HashMap<(usize, Vec<usize>), _>`, compact `Vec<u32>` pending lists, and O(`pend.len()`) span-jump `fluid_heuristic`.

### Tier 1 Proxy Ablation (3×10k slices of `docs/santas_list.txt`)

| Config | 3×10k Gap | Runtime | vs Ticket 09 |
|---|---:|---:|---:|
| Ticket 03 (`beam 32 3 32`) | 5,065 min | 11.49 s | +236 |
| Ticket 09 (`w=128 --skip-opener`) | 4,829 min | 19.45 s | 0 |
| `w=128 --openers 2 --opener-window 12` | 4,812 min | 16.39 s | −17 (16% faster) |
| `w=128 --openers 3 --opener-window 8` | 4,736 min | 16.76 s | −93 |
| `w=128 --openers 4 --opener-window 10` | 4,772 min | 18.77 s | −57 |
| `w=256 --openers 3 --opener-window 8` | 4,694 min | 27.61 s | −135 |
| `w=256 --openers 3 --opener-window 5` | 4,703 min | 26.29 s | −126 |
| `w=256 --openers 3 --opener-window 6` | 4,693 min | 27.18 s | −136 |
| **`w=512 --openers 3 --opener-window 6`** | **4,675 min** | **47.94 s** | **−154** |

### Full `docs/santas_list.txt` Chain (all `VALID`, 68,247 trips, ADR-0001 verified)

| Stage | Command | Total time | Gap | vs `baseline-v5` | Runtime |
|---|---|---:|---:|---:|---:|
| 1 | `balanced_beam … --width 512 --branch 3 --children 32 --openers 3 --opener-window 6` | 10,245,625,257 | 49,411 | +1,522 (**−1,722 vs T09**) | 476.4 s |
| 2 | `improve … window=8,12,16,20,24 states=500000 threads=10` | 10,245,623,683 | 47,837 | **−52 min** (**−98 vs v4**) | 694.8 s |
| **3 (Contender)** | `straddle_lns … --mode all --max-trips 28 --min-excess 1 --min-span 30 --nodes 1000000 --passes 4` | **10,245,623,655** | **47,809** | **−80 min** | **132.7 s** |

### `check` output (`candidates/11-deep-multi-opener-beam.json`, committed compactly on this branch)

```
VALID
houses:      300000
trips:       68247
total time:  10245623655 min
lower bound: 10245575846 min
gap:         47809 min (0.0005%)
integral LB: 10245575846 min (gap 47809 min)
```

ADR-0001 invariants verified (`descending=True`, `farthest_last=True`). All 38 Rust unit & property tests pass (`cargo test --release`).

### How to reproduce

```bash
cargo build --release
./target/release/balanced_beam docs/santas_list.txt candidates/11-beam.json \
  --width 512 --branch 3 --children 32 --openers 3 --opener-window 6
./target/release/improve docs/santas_list.txt candidates/11-beam.json candidates/11-improve.json \
  window=8,12,16,20,24 states=500000 threads=10
./target/release/straddle_lns docs/santas_list.txt candidates/11-improve.json candidates/11-deep-multi-opener-beam.json \
  --mode all --max-trips 28 --min-excess 1 --min-span 30 --nodes 1000000 --passes 4
./target/release/check docs/santas_list.txt candidates/11-deep-multi-opener-beam.json
```
