//! Exact Clean-Cut Plan Crossover via Dynamic Programming (Ticket 12).
//!
//! Given `K` valid plans `P_0, ..., P_{K-1}` for the same manifest of length `n`:
//! For any plan `P` and cut position `x in 0..=n`, define the boundary residual
//! set `R_P(x)` as the set of houses `< x` carried by trips in `P` with
//! `i_max >= x`. Whenever two plans `P_a` and `P_b` satisfy `R_{P_a}(x) == R_{P_b}(x)`,
//! the prefix trips (`i_max < x`) of `P_a` and suffix trips (`i_max >= x`) of `P_b`
//! partition `0..n` with zero missing or duplicate houses.
//!
//! Using a 128-bit Zobrist hash (verified by exact residual-set comparison on
//! every candidate switch), an O(n * K) DP computes the **exact minimum-cost
//! recombination** of `P_0, ..., P_{K-1}` across all shared boundary states
//! (including zero-straddle cuts `R_P(x) == ∅`).

use std::collections::HashMap;

use crate::{LOAD_MINUTES, Plan};

#[derive(Clone, Debug, Default)]
pub struct CrossoverStats {
    pub plans_in: usize,
    pub best_input_score: u64,
    pub output_score: u64,
    pub minutes_saved: u64,
    pub switches: usize,
    pub shared_cuts: usize,
}

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

#[inline]
fn zobrist128(i: usize) -> u128 {
    let a = splitmix64((i as u64).wrapping_mul(2).wrapping_add(1));
    let b = splitmix64((i as u64).wrapping_mul(2).wrapping_add(2));
    ((a as u128) << 64) | (b as u128)
}

#[inline]
fn trip_max(t: &[usize]) -> usize {
    *t.iter().max().expect("empty trip")
}

/// Extract the exact sorted set of houses `< x` carried by trips with `i_max >= x`.
fn exact_residual(trips_by_max: &[Vec<&Vec<usize>>], x: usize, max_span: usize) -> Vec<usize> {
    let hi = (x + max_span + 1).min(trips_by_max.len());
    let mut res = Vec::new();
    for bucket in &trips_by_max[x..hi] {
        for tr in bucket {
            for &h in *tr {
                if h < x {
                    res.push(h);
                }
            }
        }
    }
    res.sort_unstable();
    res
}

/// Compute the exact optimal clean-cut recombination of `plans`.
/// All input plans must be valid for `weights`.
/// Output plan satisfies ADR-0001 (descending within trips, farthest trip last)
/// and scores `<= min_k score(plans[k])`.
pub fn crossover_plans(weights: &[u32], plans: &[Plan]) -> (Plan, CrossoverStats) {
    assert!(!plans.is_empty(), "crossover_plans requires at least one plan");
    let n = weights.len();
    let k = plans.len();

    let zob: Vec<u128> = (0..n).map(zobrist128).collect();

    // Per-plan precomputation: trips bucketed by i_max, per-x cost, per-x boundary signature.
    let mut trips_by_max: Vec<Vec<Vec<&Vec<usize>>>> = Vec::with_capacity(k);
    let mut max_spans: Vec<usize> = Vec::with_capacity(k);
    let mut cost_at: Vec<Vec<u64>> = Vec::with_capacity(k);
    let mut sigs: Vec<Vec<u128>> = Vec::with_capacity(k);
    let mut input_scores: Vec<u64> = Vec::with_capacity(k);

    for plan in plans {
        let mut by_max: Vec<Vec<&Vec<usize>>> = vec![Vec::new(); n];
        let mut diff_xor = vec![0u128; n + 1];
        let mut cat = vec![0u64; n];
        let mut mspan = 0usize;
        let mut tot = 0u64;

        for tr in plan {
            let m = trip_max(tr);
            let lo = *tr.iter().min().unwrap();
            mspan = mspan.max(m - lo);
            let tc = LOAD_MINUTES + m as u64 + 1;
            cat[m] += tc;
            tot += tc;
            by_max[m].push(tr);
            for &h in tr {
                if h < m {
                    diff_xor[h + 1] ^= zob[h];
                    diff_xor[m + 1] ^= zob[h];
                }
            }
        }

        let mut sig = vec![0u128; n + 1];
        let mut cur = 0u128;
        for x in 0..=n {
            cur ^= diff_xor[x];
            sig[x] = cur;
        }

        trips_by_max.push(by_max);
        max_spans.push(mspan);
        cost_at.push(cat);
        sigs.push(sig);
        input_scores.push(tot);
    }

    let best_input_score = *input_scores.iter().min().unwrap();

    // Forward DP:
    // `dp[p]` = minimum cost of covering prefix `[0..x)` (plus any residual houses at x)
    // ending in plan `p`'s boundary state at `x`.
    // `parent_switch[x]` stores any switch `(to_plan, from_plan)` applied at cut `x`.
    let mut dp = vec![0u64; k];
    // For backtracking: store sparse switch events `(x, to_p, from_p)`.
    let mut switch_events: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n + 1];
    let mut shared_cuts = 0usize;

    let mut groups: HashMap<u128, Vec<usize>> = HashMap::with_capacity(k);

    for x in 0..n {
        groups.clear();
        for p in 0..k {
            groups.entry(sigs[p][x]).or_default().push(p);
        }
        for grp in groups.values() {
            if grp.len() <= 1 {
                continue;
            }
            shared_cuts += 1;
            // Verify exact residual equality before allowing a switch (defends against any hash collision).
            // Fast path: if sig == 0 and all spans verified empty, still check cheaply when a strictly better dp exists.
            let mut best_p = grp[0];
            for &p in &grp[1..] {
                if dp[p] < dp[best_p] {
                    best_p = p;
                }
            }
            let best_val = dp[best_p];
            let mut best_res: Option<Vec<usize>> = None;
            for &p in grp {
                if dp[p] > best_val {
                    let br = best_res.get_or_insert_with(|| exact_residual(&trips_by_max[best_p], x, max_spans[best_p]));
                    let pr = exact_residual(&trips_by_max[p], x, max_spans[p]);
                    if *br == pr {
                        dp[p] = best_val;
                        switch_events[x].push((p, best_p));
                    }
                }
            }
        }
        // Advance x -> x + 1: add trips with i_max == x from each plan.
        for p in 0..k {
            dp[p] += cost_at[p][x];
        }
    }

    // Pick best ending plan at x = n (all plans have empty residual at n).
    let mut cur_p = (0..k).min_by_key(|&p| dp[p]).unwrap();
    let output_score = dp[cur_p];

    // Backtrack x = n-1 down to 0 to assemble the exact optimal plan!
    let mut out_plan: Plan = Vec::new();
    let mut switches = 0usize;
    for x in (0..n).rev() {
        for tr in &trips_by_max[cur_p][x] {
            let mut copy = (*tr).clone();
            copy.sort_unstable_by(|a, b| b.cmp(a));
            out_plan.push(copy);
        }
        // Apply reverse switch at cut `x` if `cur_p` switched from `from_p` at cut `x`.
        if let Some(&(_, from_p)) = switch_events[x].iter().find(|&&(to_p, _)| to_p == cur_p) {
            cur_p = from_p;
            switches += 1;
        }
    }
    // Backtracking emitted descending i_max; sort ascending so farthest trip is last (ADR-0001).
    out_plan.sort_unstable_by_key(|t| t[0]);

    let stats = CrossoverStats {
        plans_in: k,
        best_input_score,
        output_score,
        minutes_saved: best_input_score.saturating_sub(output_score),
        switches,
        shared_cuts,
    };
    (out_plan, stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{score, validate};
    use crate::parse::parse;
    use crate::solve::{Fill, solve_with};

    #[test]
    fn crossover_beats_both_parents_on_synthetic_clean_cut() {
        // Two independent 5-house halves ("99999" + "99999", len 10):
        // Plan A is optimal on left half [0..5) and suboptimal on right half [5..10).
        // Plan B is suboptimal on left half [0..5) and optimal on right half [5..10).
        // Crossover at clean cut x = 5 should beat BOTH!
        let w = parse("9999999999").unwrap();
        let plan_a = vec![
            vec![0], vec![2, 1], vec![4, 3],       // left OPT: 4+6+8 = 18
            vec![6], vec![8, 7], vec![9, 5],       // right subopt: 10+12+13 = 35 -> total 53
        ];
        let plan_b = vec![
            vec![1], vec![3, 2], vec![4, 0],       // left subopt: 5+7+8 = 20
            vec![5], vec![7, 6], vec![9, 8],       // right OPT: 9+11+13 = 33 -> total 53
        ];
        validate(&w, &plan_a).unwrap();
        validate(&w, &plan_b).unwrap();
        let (out, stats) = crossover_plans(&w, &[plan_a, plan_b]);
        validate(&w, &out).unwrap();
        assert_eq!(score(&out), 51);
        assert_eq!(stats.output_score, 51);
        assert_eq!(stats.minutes_saved, 2);
        assert_eq!(trip_max(out.last().unwrap()), 9);
    }

    #[test]
    fn crossover_is_valid_and_never_worse_on_random_manifests() {
        struct Lcg(u64);
        impl Lcg {
            fn next(&mut self) -> u64 {
                self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                self.0 >> 33
            }
        }
        let mut rng = Lcg(555);
        let alphabet = b"123456789C";
        for _ in 0..100 {
            let len = 30 + (rng.next() % 250) as usize;
            let s: String = (0..len)
                .map(|_| alphabet[(rng.next() % 10) as usize] as char)
                .collect();
            let w = parse(&s).unwrap();
            let p1 = solve_with(&w, Fill::Exact);
            let p2 = solve_with(&w, Fill::Plain);
            let best_in = score(&p1).min(score(&p2));
            let (out, stats) = crossover_plans(&w, &[p1, p2]);
            validate(&w, &out).unwrap();
            assert_eq!(score(&out), stats.output_score);
            assert!(stats.output_score <= best_in);
            assert_eq!(trip_max(out.last().unwrap()), len - 1);
            for t in &out {
                assert!(t.windows(2).all(|p| p[0] > p[1]));
            }
        }
    }
}
