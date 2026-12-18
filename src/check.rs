//! Independent verification: validity, total time, and lower bound.
//! Deliberately shares no code with the solver.

use crate::Plan;

/// Check that every house appears exactly once, indexes are in range,
/// no trip is empty, and no trip exceeds capacity.
pub fn validate(weights: &[u32], plan: &Plan) -> Result<(), String> {
    let mut seen = vec![false; weights.len()];
    for (t, trip) in plan.iter().enumerate() {
        if trip.is_empty() {
            return Err(format!("trip {t} is empty"));
        }
        let mut load = 0u32;
        for &h in trip {
            let w = *weights
                .get(h)
                .ok_or_else(|| format!("trip {t}: house {h} out of range"))?;
            if std::mem::replace(&mut seen[h], true) {
                return Err(format!("trip {t}: house {h} visited more than once"));
            }
            load += w;
        }
        if load > crate::CAPACITY {
            return Err(format!("trip {t}: load {load} lbs exceeds capacity"));
        }
    }
    if let Some(h) = seen.iter().position(|&s| !s) {
        return Err(format!("house {h} never visited"));
    }
    Ok(())
}

/// Total minutes for a plan: sum over trips of `3 + (max index + 1)`.
/// Assumes the plan is valid (non-empty trips).
pub fn score(plan: &Plan) -> u64 {
    plan.iter()
        .map(|trip| crate::LOAD_MINUTES + *trip.iter().max().expect("empty trip") as u64 + 1)
        .sum()
}

/// Lower bound on total minutes for any valid plan:
/// `3 * ceil(W / 100) + sum_x ceil(W(>= x) / 100)`, where `W(>= x)` is the
/// total weight of houses at index x and beyond. At least that many trips
/// must reach x, and each trip reaching x pays one minute for that house step.
pub fn lower_bound(weights: &[u32]) -> u64 {
    let cap = u64::from(crate::CAPACITY);
    let mut suffix = 0u64;
    let mut distance = 0u64;
    for &w in weights.iter().rev() {
        suffix += u64::from(w);
        distance += suffix.div_ceil(cap);
    }
    // `suffix` now holds the total weight: the minimum number of trips.
    crate::LOAD_MINUTES * suffix.div_ceil(cap) + distance
}

/// The distinct house weights: coal, then 1..=9 presents.
const SIZES: [u32; 10] = [2, 5, 10, 15, 20, 25, 30, 35, 40, 45];

fn size_index(w: u32) -> usize {
    SIZES.iter().position(|&s| s == w).expect("weight is not a house weight")
}

/// A dual feasible function over the house weights, scaled to integers:
/// item of weight `SIZES[k]` counts `g[k] / d` of a trip. It is valid when
/// every load that fits in one trip counts at most 1, i.e.
/// `max { sum a_k g[k] : sum a_k SIZES[k] <= 100, a_k >= 0 integer } <= d`.
/// Then any set of houses needs at least `ceil(sum g / d)` trips.
#[derive(Clone, Copy, Debug)]
struct Dff {
    g: [u64; 10],
    d: u64,
}

impl Dff {
    /// Largest scaled value one trip can carry: an unbounded knapsack over
    /// capacity 100. Exact, so the validity check below is a proof.
    fn max_per_trip(&self) -> u64 {
        let cap = crate::CAPACITY as usize;
        let mut best = vec![0u64; cap + 1];
        for c in 1..=cap {
            for (k, &s) in SIZES.iter().enumerate() {
                let s = s as usize;
                if s <= c {
                    best[c] = best[c].max(best[c - s] + self.g[k]);
                }
            }
        }
        best[cap]
    }

    fn is_valid(&self) -> bool {
        self.d > 0 && self.max_per_trip() <= self.d
    }
}

/// Candidate dual feasible functions. Each is kept only if the exact
/// knapsack check proves it valid, so a wrong candidate can't inflate the bound.
fn valid_dffs() -> Vec<Dff> {
    let cap = u64::from(crate::CAPACITY);
    let mut out = Vec::new();
    let mut push = |dff: Dff| {
        if dff.is_valid() {
            out.push(dff);
        }
    };
    // Identity: the fluid bound ceil(W / 100).
    push(Dff { g: SIZES.map(u64::from), d: cap });
    // Counting: at most floor(100 / t) houses of weight >= t fit in a trip.
    for &t in &SIZES {
        push(Dff { g: SIZES.map(|s| u64::from(s >= t)), d: cap / u64::from(t) });
    }
    for k in 1..=60u64 {
        // Rounding down: floor(s k / 100), at most k per trip.
        push(Dff { g: SIZES.map(|s| u64::from(s) * k / cap), d: k });
        // Fekete-Schepers u^(k), scaled by k: s k if (k+1) s is a multiple of
        // 100, else floor((k+1) s / 100) * 100.
        push(Dff {
            g: SIZES.map(|s| {
                let s = u64::from(s);
                if (k + 1) * s % cap == 0 { s * k } else { (k + 1) * s / cap * cap }
            }),
            d: cap * k,
        });
    }
    out
}

/// Lower bound on total minutes that respects indivisible houses:
/// `3 * L(S_0) + sum_x L(S_x)`, where `S_x` is the set of houses at index
/// x and beyond and `L(S)` is a lower bound on the number of trips that can
/// carry `S` (the best of several proven dual feasible functions, which
/// includes `ceil(W / 100)`). The trips reaching x carry all of `S_x`, so
/// there are at least `L(S_x)` of them. Never below [`lower_bound`].
pub fn integral_lower_bound(weights: &[u32]) -> u64 {
    let dffs = valid_dffs();
    let mut sums = vec![0u64; dffs.len()];
    let mut distance = 0u64;
    let mut trips_at_0 = 0u64;
    for &w in weights.iter().rev() {
        let k = size_index(w);
        let mut need = 0u64;
        for (sum, dff) in sums.iter_mut().zip(&dffs) {
            *sum += dff.g[k];
            need = need.max(sum.div_ceil(dff.d));
        }
        distance += need;
        trips_at_0 = need;
    }
    crate::LOAD_MINUTES * trips_at_0 + distance
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;

    #[test]
    fn sample_one_scores_10() {
        let w = parse("21C441C").unwrap();
        let plan = vec![vec![0, 1, 2, 3, 4, 5, 6]];
        validate(&w, &plan).unwrap();
        assert_eq!(score(&plan), 10);
    }

    #[test]
    fn sample_two_scores_18() {
        let w = parse("99999").unwrap();
        let plan = vec![vec![4, 3], vec![2, 1], vec![0]];
        validate(&w, &plan).unwrap();
        assert_eq!(score(&plan), 18);
    }

    #[test]
    fn worse_pairing_scores_20() {
        assert_eq!(score(&vec![vec![4, 0], vec![3, 2], vec![1]]), 20);
    }

    #[test]
    fn rejects_overweight_trip() {
        let w = parse("99999").unwrap();
        let plan = vec![vec![4, 3, 2], vec![1, 0]];
        assert!(validate(&w, &plan).is_err());
    }

    #[test]
    fn rejects_missing_house() {
        let w = parse("99999").unwrap();
        assert!(validate(&w, &vec![vec![4, 3], vec![2, 1]]).is_err());
    }

    #[test]
    fn rejects_duplicate_house() {
        let w = parse("99999").unwrap();
        let plan = vec![vec![4, 3], vec![2, 1], vec![0, 1]];
        assert!(validate(&w, &plan).is_err());
    }

    #[test]
    fn rejects_out_of_range_and_empty_trip() {
        let w = parse("11").unwrap();
        assert!(validate(&w, &vec![vec![0, 1, 2]]).is_err());
        assert!(validate(&w, &vec![vec![0, 1], vec![]]).is_err());
    }

    #[test]
    fn lower_bound_matches_samples() {
        // Both sample answers are optimal and meet the bound exactly.
        assert_eq!(lower_bound(&parse("21C441C").unwrap()), 10);
        // 99999: suffix weights 225,180,135,90,45 -> 3+2+2+1+1 = 9, plus 3*3.
        assert_eq!(lower_bound(&parse("99999").unwrap()), 18);
    }

    #[test]
    fn every_dff_candidate_that_matters_is_valid() {
        let dffs = valid_dffs();
        // Identity and the counting functions must survive the check.
        assert!(dffs.len() > 10);
        assert!(dffs.iter().all(Dff::is_valid));
        // An invalid candidate is rejected: 1 per coal, 50 coal fit in a trip.
        assert!(!Dff { g: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0], d: 49 }.is_valid());
    }

    #[test]
    fn integral_bound_counts_large_houses() {
        // Five 35 lb houses: only two fit per trip, so suffixes from index
        // 0..=4 need 3,2,2,1,1 trips: 3*3 + 9 = 18, which is optimal.
        // The fluid bound sees 175,140,105,70,35 lbs: 3*2 + 2+2+2+1+1 = 14.
        let w = parse("77777").unwrap();
        assert_eq!(lower_bound(&w), 14);
        assert_eq!(integral_lower_bound(&w), 18);
        assert_eq!(brute_force_optimum(&w), 18);
    }

    /// Exact optimum by search over subsets: the farthest remaining house
    /// starts a trip, which takes any subset of the remaining houses that fits.
    pub(super) fn brute_force_optimum_pub(w: &[u32]) -> u64 {
        brute_force_optimum(w)
    }

    fn brute_force_optimum(w: &[u32]) -> u64 {
        fn best(mask: u32, w: &[u32], memo: &mut std::collections::HashMap<u32, u64>) -> u64 {
            if mask == 0 {
                return 0;
            }
            if let Some(&v) = memo.get(&mask) {
                return v;
            }
            let top = 31 - mask.leading_zeros();
            let rest = mask & !(1 << top);
            let mut result = u64::MAX;
            let mut sub = rest;
            loop {
                let load: u32 = (0..32).filter(|b| sub >> b & 1 == 1).map(|b| w[b as usize]).sum();
                if load + w[top as usize] <= crate::CAPACITY {
                    let cost = crate::LOAD_MINUTES + u64::from(top) + 1 + best(rest & !sub, w, memo);
                    result = result.min(cost);
                }
                if sub == 0 {
                    break;
                }
                sub = (sub - 1) & rest;
            }
            memo.insert(mask, result);
            result
        }
        assert!(w.len() <= 16);
        best(((1u64 << w.len()) - 1) as u32, w, &mut Default::default())
    }

    #[test]
    fn integral_bound_never_exceeds_optimum_on_all_short_manifests() {
        let alphabet = b"123456789C";
        for len in 1..=4u32 {
            for code in 0..10usize.pow(len) {
                let s: String = (0..len)
                    .map(|p| alphabet[code / 10usize.pow(p) % 10] as char)
                    .collect();
                let w = parse(&s).unwrap();
                let (fluid, integral, opt) = (lower_bound(&w), integral_lower_bound(&w), brute_force_optimum(&w));
                assert!(fluid <= integral && integral <= opt, "{s}: {fluid} {integral} {opt}");
            }
        }
    }

    #[test]
    fn integral_bound_never_exceeds_optimum_on_random_manifests() {
        let mut rng: u64 = 7;
        let mut next = || {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            rng >> 33
        };
        // Uniform alphabet, plus a large-house-heavy one where indivisibility bites.
        for alphabet in [&b"123456789C"[..], &b"6789"[..], &b"789C"[..]] {
            for _ in 0..150 {
                let len = 5 + (next() % 7) as usize;
                let s: String = (0..len)
                    .map(|_| alphabet[(next() % alphabet.len() as u64) as usize] as char)
                    .collect();
                let w = parse(&s).unwrap();
                let (fluid, integral, opt) = (lower_bound(&w), integral_lower_bound(&w), brute_force_optimum(&w));
                assert!(fluid <= integral && integral <= opt, "{s}: {fluid} {integral} {opt}");
            }
        }
    }
}

#[cfg(test)]
mod survey {
    /// How tight is the bound on small uniform manifests? Prints, does not assert.
    /// Run with `cargo test --release survey -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn tightness_on_small_uniform_manifests() {
        use super::*;
        let mut rng: u64 = 11;
        let mut next = || {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            rng >> 33
        };
        let alphabet = b"123456789C";
        for len in [8usize, 10, 12, 14, 16] {
            let (mut n, mut opt_eq_lb, mut sum_opt_gap, mut sum_greedy_gap) = (0, 0, 0, 0);
            for _ in 0..200 {
                let s: String = (0..len).map(|_| alphabet[(next() % 10) as usize] as char).collect();
                let w = crate::parse::parse(&s).unwrap();
                let lb = integral_lower_bound(&w);
                let opt = tests::brute_force_optimum_pub(&w);
                let greedy = score(&crate::solve::solve(&w));
                n += 1;
                opt_eq_lb += usize::from(opt == lb);
                sum_opt_gap += opt - lb;
                sum_greedy_gap += greedy - lb;
            }
            println!("len {len}: OPT==LB {opt_eq_lb}/{n}, mean OPT-LB {:.3}, mean greedy-LB {:.3}",
                sum_opt_gap as f64 / n as f64, sum_greedy_gap as f64 / n as f64);
        }
    }
}
