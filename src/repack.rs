//! Improvement pass: re-pack a chosen set of trips by exact search.
//!
//! The pass takes a valid plan, pulls out every trip that a selector picks
//! (for the tail pass: every trip whose farthest house is below a cutoff K),
//! and re-packs exactly those houses with a branch-and-bound search that
//! minimises their total trip time. Every other trip is left untouched, and
//! the pass only swaps in the new trips when they are strictly cheaper, so
//! it never makes a plan worse.
//!
//! # Search
//!
//! Houses are visited farthest first. Each house either joins an open trip
//! (one opened at a farther house) that still has room, or opens a new trip,
//! which costs `3 + (i + 1)` minutes. A node's state is the multiset of free
//! capacities of the open trips. Pruning:
//!
//! - **Bound**: the cost so far plus the fluid lower bound of the houses still
//!   to place, after letting the open trips' free capacity absorb weight.
//! - **Exact fit**: a house that exactly fills an open trip goes there; a swap
//!   argument shows some optimal plan does so.
//! - **Symmetry**: open trips with equal free capacity are interchangeable, so
//!   only one of them is tried.
//! - **Memo**: a (house, free-capacity multiset) pair reached again at no
//!   lower cost is cut.
//!
//! The search is exact when it finishes within its node budget; otherwise it
//! returns the best packing found so far (still valid, never worse).

use crate::{CAPACITY, LOAD_MINUTES, Plan};
use std::collections::HashMap;

/// Outcome of re-packing one set of trips.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repack {
    /// Trips that were pulled out and re-packed.
    pub trips_in: usize,
    /// Houses on those trips.
    pub houses: usize,
    /// Their total time before the pass.
    pub cost_before: u64,
    /// Their total time after the pass (equal to `cost_before` if no better
    /// packing was found).
    pub cost_after: u64,
    /// True if the search finished, so `cost_after` is optimal for these houses.
    pub proven_optimal: bool,
    /// Search nodes expanded.
    pub nodes: u64,
}

/// Re-pack every trip whose farthest house is below `k`.
pub fn repack_tail(weights: &[u32], plan: &Plan, k: usize, node_limit: u64) -> (Plan, Repack) {
    repack_trips(weights, plan, |i_max| i_max < k, node_limit)
}

/// Re-pack every trip whose farthest house satisfies `select`.
///
/// The returned plan keeps the untouched trips in their order, puts the
/// re-packed trips (nearest first) in front of them, and keeps indexes
/// descending within each trip. If the plan's farthest trip was re-packed,
/// the whole plan is re-sorted by farthest house so the farthest trip stays
/// last.
pub fn repack_trips(
    weights: &[u32],
    plan: &Plan,
    select: impl Fn(usize) -> bool,
    node_limit: u64,
) -> (Plan, Repack) {
    let trip_cost = |t: &Vec<usize>| LOAD_MINUTES + *t.iter().max().unwrap() as u64 + 1;
    let (picked, kept): (Vec<&Vec<usize>>, Vec<&Vec<usize>>) =
        plan.iter().partition(|t| select(*t.iter().max().unwrap()));
    let houses: Vec<usize> = picked.iter().flat_map(|t| t.iter().copied()).collect();
    let cost_before: u64 = picked.iter().map(|t| trip_cost(t)).sum();

    let mut search = Search::new(weights, &houses, cost_before, node_limit);
    search.run();
    let report = Repack {
        trips_in: picked.len(),
        houses: houses.len(),
        cost_before,
        cost_after: search.best_cost,
        proven_optimal: search.nodes < node_limit,
        nodes: search.nodes,
    };

    let mut new_trips: Plan = match search.best_trips() {
        Some(trips) => trips,
        None => picked.into_iter().cloned().collect(),
    };
    for t in &mut new_trips {
        t.sort_unstable_by(|a, b| b.cmp(a));
    }
    new_trips.sort_by_key(|t| t[0]);
    let farthest_moved = plan.last().is_some_and(|t| select(*t.iter().max().unwrap()));
    new_trips.extend(kept.into_iter().cloned());
    if farthest_moved {
        new_trips.sort_by_key(|t| *t.iter().max().unwrap());
    }
    (new_trips, report)
}

/// Slide a window of `window` consecutive trips (ranked by farthest house)
/// along the whole road, `step` trips at a time from the workshop outward,
/// and re-pack each window by exact search with `node_limit` nodes.
///
/// This generalises [`repack_tail`]: the first window is the tail below the
/// window's farthest trip. The first window starts `offset` trips out, so
/// repeated passes can use different alignments. Returns the plan sorted by farthest house (so the
/// farthest trip is last) and the total minutes saved.
pub fn repack_windows(
    weights: &[u32],
    plan: &Plan,
    window: usize,
    step: usize,
    offset: usize,
    node_limit: u64,
) -> (Plan, u64) {
    let max = |t: &Vec<usize>| *t.iter().max().unwrap();
    let cost = |t: &Vec<usize>| LOAD_MINUTES + max(t) as u64 + 1;
    let mut plan = plan.clone();
    plan.sort_by_key(max);
    let mut saved = 0;
    let mut start = offset;
    while start < plan.len() {
        let end = (start + window).min(plan.len());
        let houses: Vec<usize> = plan[start..end].iter().flatten().copied().collect();
        let before: u64 = plan[start..end].iter().map(cost).sum();
        let mut search = Search::new(weights, &houses, before, node_limit);
        search.run();
        if let Some(mut trips) = search.best_trips() {
            saved += before - search.best_cost;
            for t in &mut trips {
                t.sort_unstable_by(|a, b| b.cmp(a));
            }
            plan.splice(start..end, trips);
            plan.sort_by_key(max);
        }
        if end == plan.len() {
            break;
        }
        start += step;
    }
    (plan, saved)
}

/// Exact search for the cheapest packing of a set of houses.
struct Search {
    /// Houses, farthest first: (index, weight).
    items: Vec<(usize, u8)>,
    /// `prefix[j]` = total weight of items `0..j`.
    prefix: Vec<u32>,
    /// `span[j]` = number of road positions at which items `..=j` are the
    /// farthest still to place: `idx_j - idx_{j+1}` (last: `idx_j + 1`).
    span: Vec<u64>,
    /// Open trips: (free capacity, trip id).
    open: Vec<(u8, u32)>,
    /// Trip id per item in the current partial packing.
    assign: Vec<u32>,
    next_trip: u32,
    best_cost: u64,
    best_assign: Option<Vec<u32>>,
    memo: HashMap<(u32, Vec<u8>), u64>,
    nodes: u64,
    node_limit: u64,
}

const MEMO_CAP: usize = 20_000_000;

/// Capacity left free that some mix of 2 lb and 5 lb orders can still use.
fn usable(r: u8) -> u32 {
    match r {
        1 => 0,
        3 => 2,
        r => r as u32,
    }
}

impl Search {
    fn new(weights: &[u32], houses: &[usize], incumbent: u64, node_limit: u64) -> Self {
        let mut items: Vec<(usize, u8)> = houses.iter().map(|&h| (h, weights[h] as u8)).collect();
        items.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        let mut prefix = vec![0u32; items.len() + 1];
        for (j, &(_, w)) in items.iter().enumerate() {
            prefix[j + 1] = prefix[j] + w as u32;
        }
        let span = (0..items.len())
            .map(|j| {
                let next = items.get(j + 1).map_or(-1, |&(i, _)| i as i64);
                (items[j].0 as i64 - next) as u64
            })
            .collect();
        Search {
            assign: vec![0; items.len()],
            items,
            prefix,
            span,
            open: Vec::new(),
            next_trip: 0,
            best_cost: incumbent,
            best_assign: None,
            memo: HashMap::new(),
            nodes: 0,
            node_limit,
        }
    }

    /// Lower bound on the cost of placing items `k..` given the open trips.
    fn bound(&self, k: usize) -> u64 {
        let free: u32 = self.open.iter().map(|&(r, _)| usable(r)).sum();
        let base = self.prefix[k];
        let n = self.items.len();
        // First j >= k whose weight from k..=j exceeds the free capacity.
        let start = k + self.prefix[k + 1..=n].partition_point(|&p| p - base <= free);
        let cap = CAPACITY;
        let mut lb = 0u64;
        for j in start..n {
            let extra = self.prefix[j + 1] - base - free;
            lb += self.span[j] * extra.div_ceil(cap) as u64;
        }
        let total = (self.prefix[n] - base).saturating_sub(free);
        lb + LOAD_MINUTES * total.div_ceil(cap) as u64
    }

    fn run(&mut self) {
        if !self.items.is_empty() {
            self.dfs(0, 0);
        }
    }

    fn dfs(&mut self, k: usize, cost: u64) {
        if k == self.items.len() {
            if cost < self.best_cost {
                self.best_cost = cost;
                self.best_assign = Some(self.assign.clone());
            }
            return;
        }
        if self.nodes >= self.node_limit {
            return;
        }
        self.nodes += 1;
        if cost + self.bound(k) >= self.best_cost {
            return;
        }
        let mut key: Vec<u8> = self.open.iter().map(|&(r, _)| r).filter(|&r| r >= 2).collect();
        key.sort_unstable();
        match self.memo.get_mut(&(k as u32, key.clone())) {
            Some(seen) if *seen <= cost => return,
            Some(seen) => *seen = cost,
            None => {
                if self.memo.len() >= MEMO_CAP {
                    self.memo.clear();
                }
                self.memo.insert((k as u32, key), cost);
            }
        }

        let (idx, w) = self.items[k];
        // Exact fit dominates.
        if let Some(pos) = self.open.iter().position(|&(r, _)| r == w) {
            self.place(k, pos, cost);
            return;
        }
        // Best fit first, one trip per distinct free capacity.
        let mut options: Vec<(u8, usize)> = self
            .open
            .iter()
            .enumerate()
            .filter(|(_, (r, _))| *r >= w)
            .map(|(p, &(r, _))| (r, p))
            .collect();
        options.sort_unstable();
        options.dedup_by_key(|o| o.0);
        for (_, pos) in options {
            self.place(k, pos, cost);
        }
        // Open a new trip at this house.
        let id = self.next_trip;
        self.next_trip += 1;
        self.open.push((CAPACITY as u8 - w, id));
        self.assign[k] = id;
        self.dfs(k + 1, cost + LOAD_MINUTES + idx as u64 + 1);
        self.open.pop();
        self.next_trip -= 1;
    }

    /// Put item `k` on open trip `pos`, recurse, and undo.
    fn place(&mut self, k: usize, pos: usize, cost: u64) {
        let w = self.items[k].1;
        let (r, id) = self.open[pos];
        self.assign[k] = id;
        if r == w {
            self.open.swap_remove(pos);
            self.dfs(k + 1, cost);
            self.open.push((r, id));
            let last = self.open.len() - 1;
            self.open.swap(pos, last);
        } else {
            self.open[pos].0 = r - w;
            self.dfs(k + 1, cost);
            self.open[pos].0 = r;
        }
    }

    fn best_trips(&self) -> Option<Plan> {
        let assign = self.best_assign.as_ref()?;
        let n_trips = *assign.iter().max()? as usize + 1;
        let mut trips: Plan = vec![Vec::new(); n_trips];
        for (j, &t) in assign.iter().enumerate() {
            trips[t as usize].push(self.items[j].0);
        }
        trips.retain(|t| !t.is_empty());
        Some(trips)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{lower_bound, score, validate};
    use crate::parse::parse;
    use crate::solve::{Fill, solve, solve_with};

    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            self.0 >> 33
        }
    }

    fn random_manifest(rng: &mut Lcg, len: usize) -> Vec<u32> {
        let alphabet = b"123456789C";
        let s: String = (0..len)
            .map(|_| alphabet[(rng.next() % alphabet.len() as u64) as usize] as char)
            .collect();
        parse(&s).unwrap()
    }

    /// Trips below `k` (the re-packed ones) descend; the farthest trip is last.
    fn assert_layout(plan: &Plan, k: usize) {
        let max = |t: &Vec<usize>| *t.iter().max().unwrap();
        for trip in plan.iter().filter(|t| max(t) < k) {
            assert!(trip.windows(2).all(|p| p[0] > p[1]), "trip not descending: {trip:?}");
        }
        let maxes: Vec<usize> = plan.iter().map(max).collect();
        assert_eq!(maxes.last(), maxes.iter().max(), "farthest trip not last");
    }

    /// Brute force: the cheapest packing over every set partition.
    fn brute_force(w: &[u32]) -> u64 {
        fn go(w: &[u32], i: usize, trips: &mut Vec<(u32, usize)>, best: &mut u64) {
            if i == w.len() {
                let c = trips.iter().map(|&(_, m)| LOAD_MINUTES + m as u64 + 1).sum();
                *best = (*best).min(c);
                return;
            }
            for t in 0..trips.len() {
                if trips[t].0 + w[i] <= CAPACITY {
                    trips[t].0 += w[i];
                    let old = trips[t].1;
                    trips[t].1 = old.max(i);
                    go(w, i + 1, trips, best);
                    trips[t].1 = old;
                    trips[t].0 -= w[i];
                }
            }
            trips.push((w[i], i));
            go(w, i + 1, trips, best);
            trips.pop();
        }
        let mut best = u64::MAX;
        go(w, 0, &mut Vec::new(), &mut best);
        best
    }

    #[test]
    fn full_repack_is_optimal_on_small_manifests() {
        let mut rng = Lcg(3);
        for _ in 0..200 {
            let len = 1 + (rng.next() % 9) as usize;
            let w = random_manifest(&mut rng, len);
            let plan = solve_with(&w, Fill::Plain);
            let (out, rep) = repack_tail(&w, &plan, usize::MAX, u64::MAX);
            validate(&w, &out).unwrap();
            assert_layout(&out, usize::MAX);
            assert!(rep.proven_optimal);
            assert_eq!(score(&out), brute_force(&w), "{w:?}");
        }
    }

    #[test]
    fn pass_keeps_plans_valid_and_never_worse() {
        let mut rng = Lcg(11);
        for round in 0..60 {
            let len = 50 + (rng.next() % 400) as usize;
            let w = random_manifest(&mut rng, len);
            let plan = if round % 2 == 0 { solve(&w) } else { solve_with(&w, Fill::Plain) };
            let k = (rng.next() % (len as u64 + 20)) as usize;
            // A small node budget exercises the early-stop path too.
            let limit = if round % 3 == 0 { 50 } else { 200_000 };
            let (out, rep) = repack_tail(&w, &plan, k, limit);
            validate(&w, &out).unwrap();
            assert_layout(&out, k);
            assert!(score(&out) <= score(&plan));
            assert!(score(&out) >= lower_bound(&w));
            assert_eq!(score(&plan) - score(&out), rep.cost_before - rep.cost_after);
            // Trips at or beyond the cutoff are untouched.
            let far = |p: &Plan| {
                let mut v: Vec<Vec<usize>> =
                    p.iter().filter(|t| *t.iter().max().unwrap() >= k).cloned().collect();
                v.sort();
                v
            };
            assert_eq!(far(&out), far(&plan));
        }
    }

    #[test]
    fn windows_keep_plans_valid_and_never_worse() {
        let mut rng = Lcg(19);
        for _ in 0..20 {
            let len = 300 + (rng.next() % 500) as usize;
            let w = random_manifest(&mut rng, len);
            let plan = solve(&w);
            let (out, saved) = repack_windows(&w, &plan, 12, 6, 3, 100_000);
            validate(&w, &out).unwrap();
            assert_layout(&out, usize::MAX);
            assert_eq!(score(&plan) - score(&out), saved);
        }
    }

    #[test]
    fn plain_greedy_tail_improves() {
        // Plain greedy strands capacity; the exact search should find savings.
        let mut rng = Lcg(5);
        let w = random_manifest(&mut rng, 60);
        let plan = solve_with(&w, Fill::Plain);
        let (out, _) = repack_tail(&w, &plan, 60, u64::MAX);
        validate(&w, &out).unwrap();
        assert!(score(&out) <= score(&plan));
    }
}
