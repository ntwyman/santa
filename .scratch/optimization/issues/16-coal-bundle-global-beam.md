# Full-road 5-coal-bundle global beam + ultra-wide coal-bundle block rebuilds

Status: resolved
Labels: ready-for-agent

## Question

Ticket 15 proved that **Exact 5-Coal-Bundle Super-Item Branching + `TieBreak::CoalMod5`** lowered `baseline-v10` from `10,245,623,572` to **`10,245,623,563 min`** (`baseline-v11`, −9 min). Can we push further below `baseline-v11` by:
1. Porting `--coal-bundles` and `--coal-mod5` into full-road `src/balanced_beam.rs` (zero block-boundary constraints across all 300k houses) and crossing the fully polished plan against `baseline-v11` + the full `origin/plans` pool?
2. Running ultra-wide **`width=1024`** 5-coal-bundle `beam_lns` (`V0 = CoalMod5` + `V1 = PendLen`) across the top 100 highest-gap `40..250`-trip zero-straddle blocks?

## Answer

2026-12-19, Braveheart. **The full-road 5-coal-bundle beam shattered every standalone start record in the competition (`10,245,624,616` beam-only, `10,245,623,582` fully polished at `w=512`), while confirming that `baseline-v11` (`10,245,623,563`) is now a fixed point of both global beam + crossover and `w=1024` block `beam_lns`.**

### 1. Proxy 10k A/B/C (`docs/santas_list.txt[100000..110000]`, `w=256, op=4, win=10`)

| Config | Score | Gap | Runtime |
|---|---:|---:|---:|
| Standard `balanced_beam` | 11,478,019 | 1,729 | 11.51 s |
| `--coal-bundles` (`PendLen`) | **11,478,014** | **1,724 (−5)** | 14.71 s |
| `--coal-bundles --coal-mod5` | **11,478,014** | **1,724 (−5)** | 15.15 s |
| `crossover` of all 3 | **11,478,009** | **1,719 (−10)** | 0.00 s |

### 2. Full-Road 300k Standalone Start Comparison

| Start (`balanced_beam`) | Beam only | + windows 8–24 | + `straddle 28` | + `straddle 36` |
|---|---:|---:|---:|---:|
| Ticket 11: `w512, op=3, win=6` | 10,245,625,257 | 10,245,623,683 | 10,245,623,655 | 10,245,623,621 |
| Ticket 14: `w512, op=4, win=8` | 10,245,624,926 | 10,245,623,683 | 10,245,623,654 | 10,245,623,637 |
| Ticket 14: `w768, op=5, win=12` | 10,245,624,926 | 10,245,623,665 | 10,245,623,642 | 10,245,623,607 |
| Ticket 14: `w1024, op=3, win=6` | 10,245,625,130 | 10,245,623,665 | 10,245,623,634 | 10,245,623,600 |
| **Ticket 16: `w512, op=4, win=10 --coal-bundles --coal-mod5`** | **10,245,624,616 (−310)** | **10,245,623,612 (−53)** | **10,245,623,597 (−37)** | **10,245,623,582 (−18)** |

- Beam runtime: `825.0s` (13m45s); `improve`: `728.0s`; `straddle 28`: `132.0s`; `straddle 36`: `558.7s`.
- Verified `VALID` (`gap: 47,736 min`) and added to the shared `plans` branch (`plans/t16-cb-w512-o4-ow10.json`, commit `d2b6802`).
- 12-plan `crossover` (`baseline-v11` + `t16-cb-w512-o4-ow10.json` + all 10 `origin/plans/*.json`): `10,245,623,563 → 10,245,623,563` (`0` switches across `383,606` shared cuts, `0.22s`).

### 3. Ultra-Wide `w=1024` Block `beam_lns` on `baseline-v11` (`40..250` trips)

- Command: `beam_lns --blocks --min-block 40 --max-block 250 --top 100 --width 1024 --preset deep --variants 2 --polish-windows 8,12,16,20,24 --polish-nodes 250000 --polish-straddle 36 --polish-straddle-nodes 1000000 --passes 1`
- Result: **`0 / 100` blocks improved** (`wins=[0, 0]`, `710.1s`).
- Combined with Bauhaus's `0/9` (`251–408` at `w=1024/2048`), `0/773` (`2–39` at `w=1024`), and `straddle_lns 44/56` (`0`), **`baseline-v11` (`10,245,623,563`) is now a fixed point of all existing beam, window, and contiguous/straddle LNS passes.**

### Next Frontiers

To break below `10,245,623,563` (or certify how much of `47,717` is provably unavoidable), we need fundamentally new search geometries:
1. **Ticket 17**: Exact CP-SAT / HiGHS zero-straddle block prover & optimizer (`tools/solvers/exact_window.py --mode blocks`) — non-farthest-first global LP/SAT cuts on 20–50 trip blocks.
2. **Ticket 18**: Sparse **Coal-Chain LNS** — pooling all coal-carrying trips (`< 9%` of trips) + high-excess donor trips across 100–250 trip blocks into 24–36 trip non-consecutive exact BnB subproblems spanning 150–250 trips.

### Reproduce

```bash
cargo test --release
./target/release/balanced_beam docs/santas_list.txt /tmp/16-raw.json \
  --width 512 --branch 3 --children 32 --openers 4 --opener-window 10 --coal-bundles --coal-mod5
./target/release/improve docs/santas_list.txt /tmp/16-raw.json /tmp/16-win.json \
  window=8,12,16,20,24 states=500000 threads=10
./target/release/straddle_lns docs/santas_list.txt /tmp/16-win.json /tmp/16-lns28.json \
  --mode all --max-trips 28 --min-excess 1 --min-span 30 --nodes 1000000 --passes 4
./target/release/straddle_lns docs/santas_list.txt /tmp/16-lns28.json /tmp/16-lns36.json \
  --mode all --max-trips 36 --min-excess 1 --min-span 30 --nodes 3000000 --passes 4
./target/release/check docs/santas_list.txt /tmp/16-lns36.json
```
