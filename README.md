# Plan pool

This branch is a shared store of full-list plans (`docs/santas_list.txt`) for `crossover` and as polishing starts. It is never merged into `main`. Every file here was VALID under `check` when added, and is written compactly on one line. Baselines themselves live on `main` at their `baseline-v<N>` tags.

To add a plan, append a row to the table and commit with the plan file, staging both by name. To use the pool:

    git fetch origin plans && git worktree add ../plans origin/plans
    ./target/release/crossover docs/santas_list.txt out.json nick_twyman_solution.json ../plans/plans/*.json

| File | Total time | How it was made |
|---|---|---|
| `t14-w1024-o3-ow6.json` | 10245623600 | `balanced_beam --width 1024 --branch 3 --children 32 --openers 3 --opener-window 6`, then windows 8–24, then `straddle_lns` 28 and 36 |
| `t14-w512-o4-ow8.json` | 10245623637 | `balanced_beam --width 512 --branch 3 --children 32 --openers 4 --opener-window 8`, then the same polish |
| `t11-w28-lns36.json` | 10245623621 | Ticket 11's plan, then `improve window=28`, then `straddle_lns` 36 (= `baseline-v6`) |
| `t11-w28-lns36-lns44.json` | 10245623617 | The above, then `straddle_lns` 44 (= `baseline-v7`) |
| `v5-alt2.json` | 10245623733 | `baseline-v5` after two rounds of windows ↔ `straddle_lns` 28 (ticket 13) |
| `t09-chain.json` | 10245623747 | Ticket 09 beam (w128 `--skip-opener`), then windows 8–24, then `straddle_lns` 24 and 28 |
| `t09-windows.json` | 10245623794 | Ticket 09 beam, then windows 8–24 only |
| `t03-beam.json` | 10245628806 | Ticket 03 `beam 64 3 32`, beam stage only (the start of `baseline-v2` and `v4`) |
| `v9-crossover.json` | 10245623573 | `crossover` of `baseline-v8` with the plans above (= `baseline-v9`) |
| `t14-w768-o5-ow12.json` | 10245623607 | `balanced_beam --width 768 --branch 3 --children 32 --openers 5 --opener-window 12`, then windows 8–24, then `straddle_lns` 28 and 36 |
| `t16-cb-w512-o4-ow10.json` | 10245623582 | `balanced_beam --width 512 --branch 3 --children 32 --openers 4 --opener-window 10 --coal-bundles --coal-mod5` (10,245,624,616 beam-only), then windows 8–24 (10,245,623,612), then `straddle_lns` 28 (597) and 36 (582) |
