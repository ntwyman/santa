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
}
