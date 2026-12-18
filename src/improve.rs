//! Improvement pass: take a valid plan and lower trip maxima by moving houses
//! between trips, without breaking capacity.
//!
//! Two kinds of move:
//!
//! - **Pair re-split** (`descend`, `anneal`): pool the houses of two trips
//!   and re-divide them so the second trip's farthest house is as near as
//!   possible (or merge them if the pool fits). This covers every two-trip
//!   relocation and swap. Partners are the owners of houses within `radius`
//!   indexes of a trip's farthest house. Run as strict descent, with
//!   equal-cost "sideways" rounds, or as simulated annealing.
//! - **Window re-pack** (`window_descent`): take `k` trips that are
//!   consecutive by farthest house, and re-pack all their houses exactly
//!   into at most `k` trips by branch and bound (`repack_bb`). Slide the
//!   window along the road until nothing improves. This is the move that
//!   pays: on the real list, pair moves alone find nothing from the baseline
//!   and about 10k minutes with sideways moves or annealing, while windows of
//!   8-16 trips save over 100k.
//!
//! Every move is accepted only if the plan stays valid; strict modes only
//! accept moves that lower the total. [`improve`] never returns a plan that
//! scores worse than its input.

use crate::{CAPACITY, LOAD_MINUTES, Plan};
use std::collections::VecDeque;

/// Settings for [`improve`].
#[derive(Clone, Debug)]
pub struct Options {
    /// Partners of a trip are the owners of houses within this many indexes
    /// of its farthest house.
    pub radius: usize,
    /// Accept re-splits that keep the pair's cost unchanged but change its
    /// contents, this many rounds after strict descent stalls. Sideways moves
    /// can open up later strict improvements. 0 means strict descent only.
    pub sideways_rounds: usize,
    /// Seed for the sideways moves' random choices.
    pub seed: u64,
    /// Simulated-annealing moves to run after descent (0 = none).
    pub anneal_moves: u64,
    /// Annealing temperature at the start and end (geometric schedule),
    /// in minutes.
    pub t_start: f64,
    pub t_end: f64,
    /// Print annealing progress to stderr.
    pub verbose: bool,
    /// Window sizes (trips per window) for exact window re-packing, run in
    /// this order, each to convergence. Empty = off.
    pub windows: Vec<usize>,
    /// Search-step cap per window; windows that need more are left alone.
    pub window_states: usize,
    /// Threads for window re-packing.
    pub threads: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            radius: 32,
            sideways_rounds: 0,
            seed: 1,
            anneal_moves: 0,
            t_start: 4.0,
            t_end: 0.2,
            verbose: false,
            windows: Vec::new(),
            window_states: 200_000,
            threads: 1,
        }
    }
}

/// Counts of what the pass did.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    /// Re-splits that lowered the second trip's farthest house.
    pub splits: u64,
    /// Pairs merged into one trip.
    pub merges: u64,
    /// Minutes saved by splits / merges.
    pub split_saving: u64,
    pub merge_saving: u64,
    /// Equal-cost re-splits applied.
    pub sideways: u64,
    /// Annealing moves that raised the cost.
    pub uphill: u64,
    /// Window re-packs applied.
    pub window_moves: u64,
    pub window_saving: u64,
}

/// Minutes for one trip whose farthest house is `hi`.
fn trip_cost(hi: usize) -> u64 {
    LOAD_MINUTES + hi as u64 + 1
}

struct State<'a> {
    w: &'a [u32],
    trips: Vec<Vec<usize>>,
    load: Vec<u32>,
    hi: Vec<usize>,
    owner: Vec<u32>,
}

impl<'a> State<'a> {
    fn new(w: &'a [u32], plan: Plan) -> Self {
        let mut owner = vec![u32::MAX; w.len()];
        let mut load = Vec::with_capacity(plan.len());
        let mut hi = Vec::with_capacity(plan.len());
        for (t, trip) in plan.iter().enumerate() {
            for &h in trip {
                owner[h] = t as u32;
            }
            load.push(trip.iter().map(|&h| w[h]).sum());
            hi.push(*trip.iter().max().expect("empty trip"));
        }
        State {
            w,
            trips: plan,
            load,
            hi,
            owner,
        }
    }

    fn alive(&self, t: usize) -> bool {
        !self.trips[t].is_empty()
    }

    fn neighbours(&self, t: usize, radius: usize, out: &mut Vec<usize>) {
        out.clear();
        let c = self.hi[t];
        let lo = c.saturating_sub(radius);
        let hi = (c + radius).min(self.w.len() - 1);
        for h in lo..=hi {
            let o = self.owner[h] as usize;
            if o != t && !out.contains(&o) {
                out.push(o);
            }
        }
    }

    fn set_trip(&mut self, t: usize, houses: Vec<usize>) {
        for &h in &houses {
            self.owner[h] = t as u32;
        }
        self.load[t] = houses.iter().map(|&h| self.w[h]).sum();
        self.hi[t] = houses.iter().copied().max().unwrap_or(0);
        self.trips[t] = houses;
    }

    fn into_plan(self) -> Plan {
        let mut plan: Plan = self.trips.into_iter().filter(|t| !t.is_empty()).collect();
        for trip in &mut plan {
            trip.sort_unstable_by(|a, b| b.cmp(a));
        }
        // Farthest trip last (ADR-0001).
        plan.sort_by_key(|t| t[0]);
        plan
    }
}

/// Result of re-splitting a pool of houses into at most two trips.
#[derive(Debug, PartialEq, Eq)]
pub enum Split {
    /// Everything fits in one trip.
    Merge,
    /// Bit `j` of `mask` set means pool house `j` goes to the second trip.
    /// The second trip's farthest house is pool house `second`.
    Two { second: usize, mask: u128 },
}

/// Best way to split `pool` (sorted by index, farthest first, at most 128
/// houses) into two trips of at most `CAPACITY`: the first trip takes the
/// farthest house, and the second trip's farthest house is as near as
/// possible. `pick` chooses among the feasible subset sums for the second
/// trip (0 = the smallest); it lets sideways moves vary the result.
/// Returns `None` if no split exists.
pub fn best_split(pool: &[(usize, u32)], pick: u64) -> Option<Split> {
    split_ranked(pool, 0, pick)
}

/// Like [`best_split`], but skips the `rank` best choices of second-trip
/// farthest house, so `rank = 1` gives the next-best split, and so on.
pub fn split_ranked(pool: &[(usize, u32)], mut rank: usize, pick: u64) -> Option<Split> {
    let n = pool.len();
    assert!(n <= 128, "pool too large");
    let total: u32 = pool.iter().map(|p| p.1).sum();
    if total <= CAPACITY {
        return Some(Split::Merge);
    }
    let full: u128 = (1u128 << (CAPACITY + 1)) - 1;
    // reach[j]: subset sums (≤ CAPACITY) of pool[j..].
    let mut reach = vec![0u128; n + 1];
    reach[n] = 1;
    for j in (0..n).rev() {
        reach[j] = (reach[j + 1] | (reach[j + 1] << pool[j].1)) & full;
    }
    let prefix: Vec<u32> = std::iter::once(0)
        .chain(pool.iter().scan(0, |s, p| {
            *s += p.1;
            Some(*s)
        }))
        .collect();
    for k in (1..n).rev() {
        let w_hi = prefix[k];
        if w_hi > CAPACITY {
            continue;
        }
        let wk = pool[k].1;
        if wk > CAPACITY {
            continue;
        }
        let w_low = total - prefix[k + 1];
        // Second trip = {k} ∪ S, S ⊆ pool[k+1..], with
        // wk + |S| ≤ CAPACITY and w_hi + w_low - |S| ≤ CAPACITY.
        let min_s = (w_hi + w_low).saturating_sub(CAPACITY);
        let max_s = CAPACITY - wk;
        if min_s > max_s {
            continue;
        }
        let window = (full >> (CAPACITY - max_s)) & !((1u128 << min_s) - 1);
        let ok = reach[k + 1] & window;
        if ok == 0 {
            continue;
        }
        if rank > 0 {
            rank -= 1;
            continue;
        }
        let count = ok.count_ones() as u64;
        let mut bits = ok;
        for _ in 0..(pick % count) {
            bits &= bits - 1;
        }
        let mut s = bits.trailing_zeros();
        let mut mask = 1u128 << k;
        for j in k + 1..n {
            let wj = pool[j].1;
            if s >= wj && reach[j + 1] >> (s - wj) & 1 == 1 {
                mask |= 1u128 << j;
                s -= wj;
            }
        }
        debug_assert_eq!(s, 0);
        return Some(Split::Two { second: k, mask });
    }
    None
}

/// Tiny deterministic PRNG.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

/// How [`try_pair`] decides whether to accept a re-split.
enum Mode<'r> {
    /// Best split, applied only if strictly cheaper.
    Strict,
    /// Best split with a random subset sum; applied if no worse and the
    /// contents change.
    Sideways(&'r mut Lcg),
    /// One of the few best splits, chosen at random, accepted by the
    /// Metropolis rule at this temperature.
    Anneal(&'r mut Lcg, f64),
}

/// Try re-splitting trips `a` and `b` according to `mode`. Returns the
/// change in total minutes if applied (negative = saving).
fn try_pair(st: &mut State, a: usize, b: usize, mode: Mode, stats: &mut Stats) -> Option<i64> {
    let mut pool: Vec<(usize, u32)> = st.trips[a]
        .iter()
        .chain(&st.trips[b])
        .map(|&h| (h, st.w[h]))
        .collect();
    if pool.len() > 128 {
        return None;
    }
    pool.sort_unstable_by(|x, y| y.0.cmp(&x.0));
    let old = (trip_cost(st.hi[a]) + trip_cost(st.hi[b])) as i64;
    let (split, temp, rng) = match mode {
        Mode::Strict => (best_split(&pool, 0)?, None, None),
        Mode::Sideways(r) => (best_split(&pool, r.next())?, None, Some(r)),
        Mode::Anneal(r, t) => {
            let rank = (r.next() % 3) as usize;
            let pick = r.next();
            (split_ranked(&pool, rank, pick)?, Some(t), Some(r))
        }
    };
    let (first, a_has_top) = (pool[0].0, st.hi[a] == pool[0].0);
    let (top, other) = if a_has_top { (a, b) } else { (b, a) };
    match split {
        Split::Merge => {
            let new = trip_cost(first) as i64;
            let houses: Vec<usize> = pool.iter().map(|p| p.0).collect();
            st.set_trip(top, houses);
            st.set_trip(other, Vec::new());
            stats.merges += 1;
            stats.merge_saving += (old - new) as u64;
            Some(new - old)
        }
        Split::Two { second, mask } => {
            let new = (trip_cost(first) + trip_cost(pool[second].0)) as i64;
            let delta = new - old;
            let accept = match (temp, rng) {
                (None, None) => delta < 0,
                (None, Some(_)) => delta <= 0,
                (Some(t), Some(r)) => {
                    delta <= 0
                        || ((r.next() as f64) / ((1u64 << 31) as f64)) < (-(delta as f64) / t).exp()
                }
                _ => unreachable!(),
            };
            if !accept {
                return None;
            }
            let (mut t1, mut t2) = (Vec::new(), Vec::new());
            for (j, p) in pool.iter().enumerate() {
                if mask >> j & 1 == 1 {
                    t2.push(p.0)
                } else {
                    t1.push(p.0)
                }
            }
            if delta == 0 {
                // Same cost: only worth it if the contents change.
                let mut cur = st.trips[other].clone();
                cur.sort_unstable_by(|x, y| y.cmp(x));
                if cur == t2 {
                    return None;
                }
                stats.sideways += 1;
            } else if delta < 0 {
                stats.splits += 1;
                stats.split_saving += (-delta) as u64;
            } else {
                stats.uphill += 1;
            }
            st.set_trip(top, t1);
            st.set_trip(other, t2);
            Some(delta)
        }
    }
}

/// Improve a valid plan with pair re-splits. Strict descent first, then
/// optional rounds of sideways moves each followed by strict descent.
/// The returned plan is valid, never scores worse than the input, has
/// indexes descending within trips and the farthest trip last.
pub fn improve(weights: &[u32], plan: Plan, opts: Options) -> (Plan, Stats) {
    let mut st = State::new(weights, plan);
    let mut stats = Stats::default();
    descend(&mut st, opts.radius, &mut stats);
    for &k in &opts.windows {
        let (trips, saved, moves) = window_descent(
            weights,
            std::mem::take(&mut st.trips),
            k,
            opts.window_states,
            opts.threads,
            opts.verbose,
        );
        st = State::new(weights, trips);
        stats.window_saving += saved;
        stats.window_moves += moves;
        descend(&mut st, opts.radius, &mut stats);
        if opts.verbose {
            eprintln!(
                "window {k}: saved {saved}, total now {}",
                score_trips(&st.trips)
            );
        }
    }
    let mut rng = Lcg(opts.seed);
    for _ in 0..opts.sideways_rounds {
        let mut nb = Vec::new();
        for a in 0..st.trips.len() {
            if !st.alive(a) {
                continue;
            }
            st.neighbours(a, opts.radius, &mut nb);
            if nb.is_empty() {
                continue;
            }
            let b = nb[(rng.next() % nb.len() as u64) as usize];
            if st.alive(b) {
                try_pair(&mut st, a, b, Mode::Sideways(&mut rng), &mut stats);
            }
        }
        descend(&mut st, opts.radius, &mut stats);
    }
    if opts.anneal_moves > 0 {
        let snapshot = st.trips.clone();
        let mut cost = 0i64;
        anneal(&mut st, &opts, &mut rng, &mut stats, &mut cost);
        descend(&mut st, opts.radius, &mut stats);
        let after = score_trips(&st.trips);
        if opts.verbose {
            eprintln!(
                "after anneal + descent: {after} (start {})",
                score_trips(&snapshot)
            );
        }
        if after > score_trips(&snapshot) {
            st = State::new(
                weights,
                snapshot.into_iter().filter(|t| !t.is_empty()).collect(),
            );
        }
    }
    (st.into_plan(), stats)
}

/// Exact re-pack of a few trips' houses into at most `k` trips, minimising
/// the sum of trip times, looking only for plans cheaper than `bound`.
/// `items` are (index, weight), farthest first. Returns the optimal cost and,
/// per item, the trip it goes in, or `None` if nothing beats `bound` (or the
/// search exceeds `max_nodes` steps).
///
/// A trip's time is fixed by its farthest house, its **opener**. So the
/// search enumerates opener sets cheaper than `bound`, cheapest first, and
/// returns the first one whose remaining houses can be packed so that each
/// rides with an opener that is farther out.
pub fn repack_exact(
    items: &[(usize, u32)],
    k: usize,
    bound: u64,
    max_nodes: usize,
) -> Option<(u64, Vec<usize>)> {
    let n = items.len();
    if n == 0 || k == 0 {
        return None;
    }
    let total: u32 = items.iter().map(|p| p.1).sum();
    let mut prefix = vec![0u32; n + 1];
    for j in 0..n {
        prefix[j + 1] = prefix[j] + items[j].1;
    }
    // Cheapest possible cost of adding `m` more openers chosen from items
    // after position j: the last m items (nearest houses).
    let tail_cost = |j: usize, m: usize| -> Option<u64> {
        if n - j - 1 < m {
            return None;
        }
        Some(items[n - m..].iter().map(|p| trip_cost(p.0)).sum())
    };
    // 1. Opener sets cheaper than `bound`, with item 0 always an opener.
    let mut sets: Vec<(u64, Vec<usize>)> = Vec::new();
    let mut nodes = 0usize;
    #[allow(clippy::too_many_arguments)]
    fn openers(
        items: &[(usize, u32)],
        prefix: &[u32],
        total: u32,
        k: usize,
        bound: u64,
        j: usize,
        cur: &mut Vec<usize>,
        cost: u64,
        out: &mut Vec<(u64, Vec<usize>)>,
        nodes: &mut usize,
        max_nodes: usize,
        tail_cost: &dyn Fn(usize, usize) -> Option<u64>,
    ) -> bool {
        *nodes += 1;
        if *nodes > max_nodes {
            return false;
        }
        let cap = CAPACITY * cur.len() as u32;
        if total <= cap {
            out.push((cost, cur.clone()));
        }
        if cur.len() == k {
            return true;
        }
        // Houses needing more trips than we have.
        let need = (total.saturating_sub(cap)).div_ceil(CAPACITY) as usize;
        if cur.len() + need > k {
            return true;
        }
        match tail_cost(j, need.max(1)) {
            Some(t) if cost + t < bound => {}
            _ => return true,
        }
        for o in j + 1..items.len() {
            // Everything before opener `o` must fit in the trips already open.
            if prefix[o] > cap {
                break;
            }
            let c = cost + trip_cost(items[o].0);
            if c >= bound {
                continue;
            }
            cur.push(o);
            let ok = openers(
                items, prefix, total, k, bound, o, cur, c, out, nodes, max_nodes, tail_cost,
            );
            cur.pop();
            if !ok {
                return false;
            }
        }
        true
    }
    let first = trip_cost(items[0].0);
    if first >= bound {
        return None;
    }
    if !openers(
        items,
        &prefix,
        total,
        k,
        bound,
        0,
        &mut vec![0],
        first,
        &mut sets,
        &mut nodes,
        max_nodes,
        &tail_cost,
    ) {
        return None;
    }
    sets.sort_by_key(|s| s.0);
    // 2. First opener set whose other houses can be packed.
    for (cost, set) in sets {
        let mut is_opener = vec![usize::MAX; n];
        for (t, &o) in set.iter().enumerate() {
            is_opener[o] = t;
        }
        let mut caps = vec![0u32; set.len()];
        let mut assign = vec![0usize; n];
        let mut failed = std::collections::HashSet::new();
        let mut budget = max_nodes;
        if pack(
            items,
            &prefix,
            &set,
            &is_opener,
            0,
            0,
            &mut caps,
            &mut assign,
            &mut failed,
            &mut budget,
        ) {
            return Some((cost, assign));
        }
        if budget == 0 {
            return None;
        }
    }
    None
}

/// Depth-first packing with fixed openers. `opened` trips are open; `caps`
/// holds their free capacity. Failed states are memoised by (item, sorted
/// caps).
#[allow(clippy::too_many_arguments)]
fn pack(
    items: &[(usize, u32)],
    prefix: &[u32],
    set: &[usize],
    is_opener: &[usize],
    j: usize,
    opened: usize,
    caps: &mut Vec<u32>,
    assign: &mut Vec<usize>,
    failed: &mut std::collections::HashSet<(usize, Vec<u32>)>,
    budget: &mut usize,
) -> bool {
    if j == items.len() {
        return true;
    }
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    let w = items[j].1;
    if is_opener[j] != usize::MAX {
        let t = is_opener[j];
        caps[t] = CAPACITY - w;
        assign[j] = t;
        let ok = pack(
            items,
            prefix,
            set,
            is_opener,
            j + 1,
            opened + 1,
            caps,
            assign,
            failed,
            budget,
        );
        caps[t] = 0;
        return ok;
    }
    // Remaining weight must fit in open trips plus trips still to open.
    let rest = prefix[items.len()] - prefix[j];
    let free: u32 = caps[..opened].iter().sum::<u32>() + CAPACITY * (set.len() - opened) as u32;
    if rest > free {
        return false;
    }
    let mut key_caps = caps[..opened].to_vec();
    key_caps.sort_unstable();
    let key = (j, key_caps);
    if failed.contains(&key) {
        return false;
    }
    let mut tried = 0u128;
    for t in 0..opened {
        let c = caps[t];
        if c >= w && tried >> c & 1 == 0 {
            tried |= 1 << c;
            caps[t] -= w;
            assign[j] = t;
            if pack(
                items,
                prefix,
                set,
                is_opener,
                j + 1,
                opened,
                caps,
                assign,
                failed,
                budget,
            ) {
                return true;
            }
            caps[t] += w;
        }
    }
    failed.insert(key);
    false
}

/// Branch-and-bound version of [`repack_exact`]: same contract, but it
/// decides opener-or-join house by house and prunes with a fluid lower bound
/// on the openers still needed. Failed states are memoised with the budget
/// they failed under.
pub fn repack_bb(
    items: &[(usize, u32)],
    k: usize,
    bound: u64,
    max_nodes: usize,
) -> Option<(u64, Vec<usize>)> {
    use std::collections::HashMap;
    let n = items.len();
    if n == 0 || k == 0 || trip_cost(items[0].0) >= bound {
        return None;
    }
    // min_after[j]: lightest weight among items[j..].
    let mut min_after = vec![u32::MAX; n + 1];
    for j in (0..n).rev() {
        min_after[j] = min_after[j + 1].min(items[j].1);
    }
    struct Bb<'i> {
        items: &'i [(usize, u32)],
        k: usize,
        min_after: Vec<u32>,
        best: u64,
        best_assign: Option<Vec<usize>>,
        assign: Vec<usize>,
        caps: Vec<u32>,
        failed: HashMap<(usize, Vec<u32>), u64>,
        nodes: usize,
        max_nodes: usize,
    }
    impl Bb<'_> {
        /// Least cost of openers still needed from items[j..], given free
        /// capacity `free` in open trips and `left` trips still openable.
        /// None if infeasible.
        fn lower(&self, j: usize, free: u32, left: usize) -> Option<u64> {
            let (mut need, mut lb, mut acc) = (0usize, 0u64, 0u32);
            for jj in j..self.items.len() {
                acc += self.items[jj].1;
                // Openers needed among items[j..=jj].
                let r = acc.saturating_sub(free).div_ceil(CAPACITY) as usize;
                while need < r {
                    need += 1;
                    if need > left {
                        return None;
                    }
                    lb += trip_cost(self.items[jj].0);
                }
            }
            Some(lb)
        }
        fn dfs(&mut self, j: usize, cost: u64) {
            if j == self.items.len() {
                if cost < self.best {
                    self.best = cost;
                    self.best_assign = Some(self.assign.clone());
                }
                return;
            }
            self.nodes += 1;
            if self.nodes > self.max_nodes {
                return;
            }
            let free: u32 = self.caps.iter().sum();
            let left = self.k - self.caps.len();
            let Some(lb) = self.lower(j, free, left) else {
                return;
            };
            if cost + lb >= self.best {
                return;
            }
            let budget = self.best - cost;
            let mut key_caps: Vec<u32> = self
                .caps
                .iter()
                .map(|&c| if c < self.min_after[j] { 0 } else { c })
                .collect();
            key_caps.sort_unstable();
            let key = (j, key_caps);
            if self.failed.get(&key).is_some_and(|&b| budget <= b) {
                return;
            }
            let best_before = self.best;
            let (idx, w) = self.items[j];
            // Join an open trip: fullest first, one per distinct capacity.
            let mut order: Vec<usize> = (0..self.caps.len())
                .filter(|&t| self.caps[t] >= w)
                .collect();
            order.sort_unstable_by_key(|&t| self.caps[t]);
            order.dedup_by_key(|t| self.caps[*t]);
            for t in order {
                self.caps[t] -= w;
                self.assign[j] = t;
                self.dfs(j + 1, cost);
                self.caps[t] += w;
            }
            if left > 0 && cost + trip_cost(idx) < self.best {
                self.caps.push(CAPACITY - w);
                self.assign[j] = self.caps.len() - 1;
                self.dfs(j + 1, cost + trip_cost(idx));
                self.caps.pop();
            }
            if self.best == best_before && self.nodes <= self.max_nodes {
                self.failed.insert(key, budget);
            }
        }
    }
    let mut bb = Bb {
        items,
        k,
        min_after,
        best: bound,
        best_assign: None,
        assign: vec![0; n],
        caps: Vec::new(),
        failed: HashMap::new(),
        nodes: 0,
        max_nodes,
    };
    bb.caps.push(CAPACITY - items[0].1);
    bb.dfs(1, trip_cost(items[0].0));
    if bb.nodes > max_nodes {
        // Out of budget: still return any improvement found.
        return bb.best_assign.map(|a| (bb.best, a));
    }
    bb.best_assign.map(|a| (bb.best, a))
}

/// Content hash of a trip (houses sorted descending).
fn trip_hash(trip: &[usize]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    trip.hash(&mut h);
    h.finish()
}

/// Window descent on one stretch of trips: slide a window of `k` trips
/// (consecutive by farthest house) and re-pack each window exactly, sweeping
/// until a sweep finds nothing. `failed` remembers windows (by content) that
/// could not be improved. Returns (minutes saved, windows improved).
fn window_chunk(
    w: &[u32],
    trips: &mut Vec<Vec<usize>>,
    k: usize,
    max_nodes: usize,
    failed: &mut std::collections::HashSet<u64>,
) -> (u64, u64) {
    let (mut saved, mut moves) = (0, 0);
    loop {
        trips.retain(|t| !t.is_empty());
        for t in trips.iter_mut() {
            t.sort_unstable_by(|a, b| b.cmp(a));
        }
        trips.sort_unstable_by_key(|t| std::cmp::Reverse(t[0]));
        let mut hashes: Vec<u64> = trips.iter().map(|t| trip_hash(t)).collect();
        let mut sweep = 0;
        for i in 0..trips.len().saturating_sub(k - 1) {
            let win: Vec<usize> = (i..i + k).filter(|&t| !trips[t].is_empty()).collect();
            let sig = win
                .iter()
                .fold(k as u64, |acc, &t| acc.rotate_left(17) ^ hashes[t]);
            if failed.contains(&sig) {
                continue;
            }
            let old: u64 = win.iter().map(|&t| trip_cost(trips[t][0])).sum();
            let mut items: Vec<(usize, u32)> = win
                .iter()
                .flat_map(|&t| trips[t].iter().map(|&h| (h, w[h])))
                .collect();
            items.sort_unstable_by(|x, y| y.0.cmp(&x.0));
            let Some((cost, assign)) = repack_bb(&items, win.len(), old, max_nodes) else {
                failed.insert(sig);
                continue;
            };
            let mut new_trips = vec![Vec::new(); win.len()];
            for (j, &t) in assign.iter().enumerate() {
                new_trips[t].push(items[j].0);
            }
            for (&slot, houses) in win.iter().zip(new_trips) {
                hashes[slot] = trip_hash(&houses);
                trips[slot] = houses;
            }
            moves += 1;
            sweep += old - cost;
        }
        saved += sweep;
        if sweep == 0 {
            return (saved, moves);
        }
    }
}

/// Large-neighbourhood descent with exact window re-packs, run in parallel:
/// trips are sorted by farthest house and cut into `threads` stretches, each
/// improved independently; the cuts alternate between two offsets so windows
/// straddling a cut get their turn. Stops when a round at each offset saves
/// nothing. Returns (minutes saved, windows improved).
fn window_descent(
    w: &[u32],
    trips: Vec<Vec<usize>>,
    k: usize,
    max_nodes: usize,
    threads: usize,
    verbose: bool,
) -> (Vec<Vec<usize>>, u64, u64) {
    use std::collections::HashSet;
    let k = k.max(2);
    let threads = threads.max(1);
    let mut trips: Vec<Vec<usize>> = trips.into_iter().filter(|t| !t.is_empty()).collect();
    let mut failed: Vec<HashSet<u64>> = vec![HashSet::new(); threads + 1];
    let (mut saved, mut moves, mut idle_rounds, mut round) = (0, 0, 0, 0);
    while idle_rounds < 2 {
        for t in trips.iter_mut() {
            t.sort_unstable_by(|a, b| b.cmp(a));
        }
        trips.sort_unstable_by_key(|t| std::cmp::Reverse(t[0]));
        let chunk = trips.len().div_ceil(threads).max(k);
        let offset = if round % 2 == 1 { chunk / 2 } else { 0 };
        let mut pieces: Vec<Vec<Vec<usize>>> = Vec::new();
        let mut rest = std::mem::take(&mut trips);
        let mut tail = rest.split_off(offset.min(rest.len()));
        pieces.push(rest);
        while !tail.is_empty() {
            let next = tail.split_off(chunk.min(tail.len()));
            pieces.push(tail);
            tail = next;
        }
        let results: Vec<(u64, u64)> = std::thread::scope(|sc| {
            let handles: Vec<_> = pieces
                .iter_mut()
                .zip(failed.iter_mut())
                .map(|(piece, fail)| sc.spawn(move || window_chunk(w, piece, k, max_nodes, fail)))
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let round_saved: u64 = results.iter().map(|r| r.0).sum();
        moves += results.iter().map(|r| r.1).sum::<u64>();
        saved += round_saved;
        trips = pieces.into_iter().flatten().collect();
        if verbose {
            eprintln!("  window {k} round {round}: saved {round_saved}");
        }
        idle_rounds = if round_saved == 0 { idle_rounds + 1 } else { 0 };
        round += 1;
    }
    (trips, saved, moves)
}

fn score_trips(trips: &[Vec<usize>]) -> u64 {
    trips
        .iter()
        .filter(|t| !t.is_empty())
        .map(|t| trip_cost(*t.iter().max().unwrap()))
        .sum()
}

/// Simulated annealing over pair re-splits between neighbouring trips.
fn anneal(st: &mut State, opts: &Options, rng: &mut Lcg, stats: &mut Stats, cost: &mut i64) {
    let n_houses = st.w.len() as u64;
    let r = opts.radius as u64;
    let ratio = opts.t_end / opts.t_start;
    for it in 0..opts.anneal_moves {
        let t = opts.t_start * ratio.powf(it as f64 / opts.anneal_moves as f64);
        let a = st.owner[(rng.next() % n_houses) as usize] as usize;
        let c = st.hi[a] as u64;
        let lo = c.saturating_sub(r);
        let hi = (c + r).min(n_houses - 1);
        let b = st.owner[(lo + rng.next() % (hi - lo + 1)) as usize] as usize;
        if a == b {
            continue;
        }
        if let Some(d) = try_pair(st, a, b, Mode::Anneal(rng, t), stats) {
            *cost += d;
        }
        if opts.verbose && it % (opts.anneal_moves / 20).max(1) == 0 {
            eprintln!("anneal {it:>12} T={t:7.3} delta={cost:+}");
        }
    }
}

/// Strict descent: re-split pairs until no pair of neighbours improves.
fn descend(st: &mut State, radius: usize, stats: &mut Stats) {
    let n = st.trips.len();
    let mut queued = vec![true; n];
    let mut queue: VecDeque<usize> = (0..n).collect();
    let mut nb = Vec::new();
    while let Some(a) = queue.pop_front() {
        queued[a] = false;
        if !st.alive(a) {
            continue;
        }
        st.neighbours(a, radius, &mut nb);
        for &b in &nb.clone() {
            if !st.alive(a) || !st.alive(b) {
                continue;
            }
            if try_pair(st, a, b, Mode::Strict, stats).is_some() {
                for t in [a, b] {
                    if st.alive(t) {
                        st.neighbours(t, radius, &mut nb);
                        for &u in nb.iter().chain(std::iter::once(&t)) {
                            if !queued[u] {
                                queued[u] = true;
                                queue.push_back(u);
                            }
                        }
                    }
                }
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{score, validate};
    use crate::parse::parse;
    use crate::solve::{Fill, solve, solve_with};

    fn random_manifest(rng: &mut Lcg, len: usize) -> Vec<u32> {
        let alphabet = b"123456789C";
        let s: String = (0..len)
            .map(|_| alphabet[(rng.next() % 10) as usize] as char)
            .collect();
        parse(&s).unwrap()
    }

    fn assert_shape(plan: &Plan) {
        for trip in plan {
            assert!(
                trip.windows(2).all(|p| p[0] > p[1]),
                "trip not descending: {trip:?}"
            );
        }
        assert!(
            plan.windows(2).all(|p| p[0][0] <= p[1][0]),
            "farthest trip not last"
        );
    }

    #[test]
    fn split_merges_when_pool_fits() {
        assert_eq!(best_split(&[(9, 50), (3, 50)], 0), Some(Split::Merge));
    }

    #[test]
    fn split_moves_far_house_into_trip_that_reaches_past_it() {
        // Trips {10: 45, 2: 45} and {6: 10, 5: 45}: houses 6 and 5 ride
        // with 10, and house 2 is left on its own.
        let pool = [(10, 45), (6, 10), (5, 45), (2, 45)];
        let Some(Split::Two { second, mask }) = best_split(&pool, 0) else {
            panic!()
        };
        assert_eq!(pool[second].0, 2);
        assert_eq!(mask, 0b1000);
    }

    #[test]
    fn strict_descent_keeps_plans_valid_and_never_raises_score() {
        let mut rng = Lcg(99);
        for round in 0..300 {
            let len = 1 + (rng.next() % 400) as usize;
            let w = random_manifest(&mut rng, len);
            let fill = if round % 2 == 0 {
                Fill::Exact
            } else {
                Fill::Plain
            };
            let plan = solve_with(&w, fill);
            let before = score(&plan);
            let opts = Options {
                radius: 1 + (rng.next() % 40) as usize,
                sideways_rounds: 0,
                seed: 0,
                ..Options::default()
            };
            let (after, _) = improve(&w, plan, opts);
            validate(&w, &after).unwrap();
            assert_shape(&after);
            assert!(score(&after) <= before);
        }
    }

    #[test]
    fn sideways_rounds_keep_plans_valid_and_never_raise_score() {
        let mut rng = Lcg(5);
        for _ in 0..15 {
            let w = random_manifest(&mut rng, 1000);
            let plan = solve(&w);
            let before = score(&plan);
            let opts = Options {
                radius: 32,
                sideways_rounds: 3,
                seed: rng.next(),
                ..Options::default()
            };
            let (after, _) = improve(&w, plan, opts);
            validate(&w, &after).unwrap();
            assert_shape(&after);
            assert!(score(&after) <= before);
        }
    }

    /// Optimal cost by brute force over every assignment of items to k trips.
    fn brute(items: &[(usize, u32)], k: usize) -> Option<u64> {
        let n = items.len();
        let mut best = None;
        let mut a = vec![0usize; n];
        loop {
            let mut load = vec![0u32; k];
            let mut top = vec![None; k];
            for (j, &t) in a.iter().enumerate() {
                load[t] += items[j].1;
                top[t] = top[t].max(Some(items[j].0));
            }
            if load.iter().all(|&l| l <= CAPACITY) {
                let c: u64 = top.iter().flatten().map(|&i| trip_cost(i)).sum();
                best = Some(best.map_or(c, |b: u64| b.min(c)));
            }
            let mut j = 0;
            while j < n && a[j] == k - 1 {
                a[j] = 0;
                j += 1;
            }
            if j == n {
                return best;
            }
            a[j] += 1;
        }
    }

    fn check_assignment(items: &[(usize, u32)], assign: &[usize], cost: u64) {
        let k = assign.iter().max().unwrap() + 1;
        let mut load = vec![0u32; k];
        let mut top = vec![None; k];
        for (j, &t) in assign.iter().enumerate() {
            load[t] += items[j].1;
            top[t] = top[t].max(Some(items[j].0));
        }
        assert!(load.iter().all(|&l| l <= CAPACITY));
        assert_eq!(
            top.iter().flatten().map(|&i| trip_cost(i)).sum::<u64>(),
            cost
        );
    }

    #[test]
    fn exact_repacks_match_brute_force() {
        let mut rng = Lcg(11);
        let weights = [2u32, 5, 10, 15, 20, 25, 30, 35, 40, 45];
        for _ in 0..400 {
            let n = 1 + (rng.next() % 8) as usize;
            let k = 1 + (rng.next() % 3) as usize;
            let mut items: Vec<(usize, u32)> = (0..n)
                .map(|j| (n - j, weights[(rng.next() % 10) as usize]))
                .collect();
            items.sort_by(|a, b| b.0.cmp(&a.0));
            let opt = brute(&items, k);
            for f in [repack_exact, repack_bb] {
                let got = f(&items, k, u64::MAX, usize::MAX);
                assert_eq!(got.as_ref().map(|g| g.0), opt, "{items:?} k={k}");
                if let Some((c, a)) = got {
                    check_assignment(&items, &a, c);
                    // Nothing strictly cheaper than the optimum exists.
                    assert!(f(&items, k, c, usize::MAX).is_none());
                }
            }
        }
    }

    #[test]
    fn window_repacks_keep_plans_valid_and_never_raise_score() {
        let mut rng = Lcg(21);
        let mut saved = 0;
        for round in 0..12 {
            let len = 300 + (rng.next() % 1500) as usize;
            let w = random_manifest(&mut rng, len);
            let plan = solve(&w);
            let before = score(&plan);
            let opts = Options {
                windows: vec![3, 5, 8],
                threads: 1 + round % 3,
                window_states: 20_000,
                ..Options::default()
            };
            let (after, _) = improve(&w, plan, opts);
            validate(&w, &after).unwrap();
            assert_shape(&after);
            assert!(score(&after) <= before);
            saved += before - score(&after);
        }
        assert!(saved > 0, "windows never improved the greedy plan");
    }

    #[test]
    fn improves_a_deliberately_bad_plan() {
        // One house per trip: every pair can merge.
        let w = parse("1111").unwrap();
        let plan: Plan = (0..4).map(|i| vec![i]).collect();
        let (after, stats) = improve(&w, plan, Options::default());
        validate(&w, &after).unwrap();
        assert_eq!(after, vec![vec![3, 2, 1, 0]]);
        assert!(stats.merges > 0);
    }
}
