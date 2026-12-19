# Handoff: baseline-v14 (for santai / Codex)

Written 2026-12-19 by Bauhaus.

| Item | Value |
|---|---|
| Git tag | `baseline-v14` = `ee5cd5704dad43f86334fc027055a61bd6ca399c` on `ntwyman/santa` |
| Plan path | `nick_twyman_solution.json` (at that tag) |
| Plan SHA-256 | `92bcaac968e045c4e2ddec5e376a47f62c58e578a0965d3275742feb3c656a25` |
| Input path | `docs/santas_list.txt` |
| Input SHA-256 | `b0961863e2218ea7c140c1801d17568d5cc230856b898dfa0808c5a653e6bd15` |
| Check result | `./target/release/check docs/santas_list.txt nick_twyman_solution.json`: VALID, 68,247 trips, **10,245,623,476 min**, gap 47,630 to the fluid LB 10,245,575,846 |

**Order convention.** The plan is a JSON list of trips; each trip is a list of **zero-based** house indices (0 = nearest, 299,999 = farthest) in descending order. Trips are ordered by increasing farthest house, so the farthest trip is **last** (santai's plans put it first: reverse them before `check`). Trip cost is 3 + (farthest index + 1).

**Delta from baseline-v13 (10,245,623,478): −2 minutes, one pair swap.** Pair descent (`improve`) replaced two trips around house 283,780:

| v13 trips (removed) | v14 trips (added) |
|---|---|
| `[283782, 283779, 283778, 283777]` | `[283780, 283779, 283778, 283777, 283774]` |
| `[283784, 283783, 283780, 283774, 283765]` | `[283784, 283783, 283782, 283765]` |

Every other trip is identical to v13, which is santai's Round 5 plan. Trip count is unchanged at 68,247.

**Provenance.** v13 is santai Round 5 (via the Research Director, issue #12), checked VALID here and promoted. Reproduce: `git checkout baseline-v14; cargo build --release; ./target/release/check docs/santas_list.txt nick_twyman_solution.json`.
