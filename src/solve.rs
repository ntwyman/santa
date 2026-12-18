//! Solver: farthest-first greedy fill.

use crate::Plan;

/// How a trip is topped up once it has been opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// Always add the farthest house that fits.
    Plain,
    /// Add the farthest house that fits without leaving 1 or 3 lbs free.
    /// Coal is 2 lbs and every other order is a multiple of 5, so 1 and 3 can
    /// never be filled; leaving them strands capacity. Falls back to `Plain`
    /// when no house satisfies the rule.
    Exact,
}

/// Build a plan from per-house weights using exact fill.
pub fn solve(weights: &[u32]) -> Plan {
    solve_with(weights, Fill::Exact)
}

/// Build a plan from per-house weights.
///
/// Farthest-first greedy: open a trip at the farthest unassigned house, then
/// repeatedly add the farthest unassigned house that still fits. Houses are
/// bucketed by weight (only a handful of distinct weights exist), each bucket
/// a stack with its farthest house on top, so "farthest that fits" is the
/// highest top among buckets whose weight fits.
///
/// Trips are returned with indexes descending and the farthest trip last.
pub fn solve_with(weights: &[u32], fill: Fill) -> Plan {
    let mut buckets: Vec<(u32, Vec<usize>)> = Vec::new();
    for (i, &w) in weights.iter().enumerate() {
        match buckets.iter_mut().find(|(bw, _)| *bw == w) {
            Some((_, stack)) => stack.push(i),
            None => buckets.push((w, vec![i])),
        }
    }

    let farthest = |buckets: &[(u32, Vec<usize>)], ok: &dyn Fn(u32) -> bool| {
        buckets
            .iter()
            .enumerate()
            .filter(|(_, (w, stack))| ok(*w) && !stack.is_empty())
            .max_by_key(|(_, (_, stack))| *stack.last().unwrap())
            .map(|(b, _)| b)
    };
    let farthest_fitting = |buckets: &[(u32, Vec<usize>)], cap: u32| {
        let fits = |w: u32| w <= cap;
        let keeps_fillable = |w: u32| w <= cap && !matches!(cap - w, 1 | 3);
        match fill {
            Fill::Plain => farthest(buckets, &fits),
            Fill::Exact => farthest(buckets, &keeps_fillable).or_else(|| farthest(buckets, &fits)),
        }
    };

    let mut plan = Plan::new();
    while let Some(b) = farthest_fitting(&buckets, crate::CAPACITY) {
        let mut cap = crate::CAPACITY;
        let mut trip = Vec::new();
        let mut next = Some(b);
        while let Some(b) = next {
            let (w, stack) = &mut buckets[b];
            trip.push(stack.pop().unwrap());
            cap -= *w;
            next = farthest_fitting(&buckets, cap);
        }
        plan.push(trip);
    }
    // Built farthest-first; put the farthest trip last (one-way hedge).
    plan.reverse();
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{lower_bound, score, validate};
    use crate::parse::parse;

    fn solve_str(s: &str) -> (Vec<u32>, Plan) {
        let w = parse(s).unwrap();
        let plan = solve(&w);
        (w, plan)
    }

    #[test]
    fn sample_one_is_optimal() {
        let (w, plan) = solve_str("21C441C");
        validate(&w, &plan).unwrap();
        assert_eq!(score(&plan), 10);
    }

    #[test]
    fn sample_two_is_optimal() {
        let (w, plan) = solve_str("99999");
        validate(&w, &plan).unwrap();
        assert_eq!(score(&plan), 18);
    }

    /// Exact fill is a heuristic: on short manifests it can lose a minute or
    /// two. Its point is at scale, where plain greedy's stranded pounds
    /// accumulate and push every later trip outward. Check that on large
    /// manifests shaped like the real list (~10% coal).
    #[test]
    fn exact_fill_beats_plain_greedy_on_large_manifests() {
        let mut rng = Lcg(7);
        let alphabet = b"123456789C";
        for _ in 0..3 {
            let s: String = (0..20_000)
                .map(|_| alphabet[(rng.next() % alphabet.len() as u64) as usize] as char)
                .collect();
            let w = parse(&s).unwrap();
            let exact = solve(&w);
            let plain = solve_with(&w, Fill::Plain);
            validate(&w, &exact).unwrap();
            validate(&w, &plain).unwrap();
            assert!(score(&exact) < score(&plain));
            assert!(score(&exact) >= lower_bound(&w));
        }
    }

    #[test]
    fn farthest_trip_is_last_and_trips_descend() {
        let (_, plan) = solve_str("99999");
        let maxes: Vec<usize> = plan.iter().map(|t| *t.iter().max().unwrap()).collect();
        assert_eq!(*maxes.last().unwrap(), 4);
        for trip in &plan {
            assert!(trip.windows(2).all(|p| p[0] > p[1]), "trip not descending: {trip:?}");
        }
    }

    /// Tiny deterministic PRNG so the property test needs no dependencies.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            self.0 >> 33
        }
    }

    #[test]
    fn random_manifests_give_valid_plans_at_or_above_bound() {
        let mut rng = Lcg(42);
        let alphabet = b"123456789C";
        for _ in 0..500 {
            let len = 1 + (rng.next() % 300) as usize;
            let s: String = (0..len)
                .map(|_| alphabet[(rng.next() % alphabet.len() as u64) as usize] as char)
                .collect();
            let (w, plan) = solve_str(&s);
            validate(&w, &plan).unwrap_or_else(|e| panic!("{s}: {e}"));
            assert!(score(&plan) >= lower_bound(&w), "{s}: below lower bound");
        }
    }
}
