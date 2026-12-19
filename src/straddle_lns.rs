//! Parallel non-consecutive Large Neighborhood Search (Line C).
//!
//! Complements `src/repack.rs` and `src/improve.rs` (which only pool consecutive
//! `i_max` windows) in two ways:
//! 1. **Non-consecutive neighborhood geometries**:
//!    - `Straddle`: all trips spanning an excess cut `x` (`i_min <= x <= i_max`)
//!      plus nearest flanking trips.
//!    - `Bridge`: a long-span trip (`i_max - i_min >= min_span`) pooled with
//!      trips near its `i_min` AND trips near its `i_max`, enabling coal/small
//!      fillers to transfer across 30-240 house spans.
//!    - `Hotspot`: wider consecutive windows (`22..32` trips) around excess peaks.
//! 2. **Proven zero-slack coal-pruned branch-and-bound**:
//!    Whenever `total_w == 100 * K` and `fluid_lb + 3 + h_min + 1 >= incumbent`,
//!    no improving packing can use `> K` trips, so every trip must hit exact 100 lbs:
//!    - Never leave `r == 1` or `r == 3` lbs free.
//!    - Never open more than `K` trips.
//!    - Prune whenever `sum_{open} min_coals_needed(r) > remaining_coals[k]`.

use std::collections::{HashMap, HashSet};

use rayon::prelude::*;

use crate::{CAPACITY, LOAD_MINUTES, Plan};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeighborhoodMode {
    Straddle,
    Bridge,
    Hotspot,
    /// Sliding windows over only the trips that carry coal or have free
    /// capacity, skipping the full coal-free trips between them. Not part of
    /// `All`, so existing runs are unchanged.
    Coal,
    /// Random spread subsets: `max_trips` trips sampled from a stretch of
    /// `3 * max_trips` consecutive trips, seeded by `seed`. Not part of `All`.
    Random,
    All,
}

#[derive(Clone, Copy, Debug)]
pub struct StraddleLnsConfig {
    pub mode: NeighborhoodMode,
    /// Target number of trips pooled in each neighborhood.
    pub max_trips: usize,
    /// Minimum suffix excess `e_x` required to trigger Straddle / Hotspot centers.
    pub min_excess: i64,
    /// Minimum trip span (`i_max - i_min`) required to trigger Bridge neighborhoods.
    pub min_span: usize,
    /// Maximum BnB search nodes per neighborhood.
    pub node_limit: u64,
    /// Number of outer sweeps (stops early if a sweep saves 0 minutes).
    pub passes: usize,
    /// `Coal` mode only: how many nearby donor trips (full, coal-free, holding a
    /// 5 or 10 lb house) to add next to each coal-carrying or part-empty trip.
    /// 0 keeps the ticket 18 windows.
    pub donors: usize,
    /// `Random` mode only: seed for the subset sampler.
    pub seed: u64,
}

impl Default for StraddleLnsConfig {
    fn default() -> Self {
        Self {
            mode: NeighborhoodMode::All,
            max_trips: 18,
            min_excess: 1,
            min_span: 25,
            node_limit: 250_000,
            passes: 2,
            donors: 0,
            seed: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct LnsStats {
    pub neighborhoods_tried: usize,
    pub neighborhoods_improved: usize,
    pub minutes_saved: u64,
}

#[inline]
fn trip_max(t: &[usize]) -> usize {
    *t.iter().max().expect("empty trip")
}

#[inline]
fn trip_min(t: &[usize]) -> usize {
    *t.iter().min().expect("empty trip")
}

#[inline]
fn trip_cost(t: &[usize]) -> u64 {
    LOAD_MINUTES + trip_max(t) as u64 + 1
}

/// Minimum number of 2-lb coal houses required to fill `r` lbs exactly using
/// 2-lb and 5-lb orders. Returns `u8::MAX` if impossible (`r == 1` or `r == 3`).
#[inline]
fn min_coals_exact(r: u8) -> u8 {
    match r {
        1 | 3 => u8::MAX,
        _ => match r % 5 {
            0 => 0,
            2 => 1,
            4 => 2,
            1 => 3, // r >= 6
            3 => 4, // r >= 8
            _ => unreachable!(),
        },
    }
}

/// Capacity left free that some mix of 2 lb and 5 lb orders can still use.
#[inline]
fn usable(r: u8) -> u32 {
    match r {
        1 => 0,
        3 => 2,
        r => r as u32,
    }
}

/// Exact fluid lower bound on an arbitrary subset of houses (road-relative).
fn fluid_lb_items(items: &[(usize, u8)], prefix: &[u32], span: &[u64]) -> u64 {
    let n = items.len();
    let mut lb = 0u64;
    for j in 0..n {
        lb += span[j] * prefix[j + 1].div_ceil(CAPACITY) as u64;
    }
    lb + LOAD_MINUTES * prefix[n].div_ceil(CAPACITY) as u64
}

const MEMO_CAP: usize = 2_000_000;

/// Fast exact branch-and-bound over an arbitrary house pool, with proven
/// zero-slack exact-fill + coal-feasibility cuts.
struct FastSearch {
    items: Vec<(usize, u8)>,
    prefix: Vec<u32>,
    /// `rem_coals[k]` = count of coal (2-lb) houses in `items[k..]`.
    rem_coals: Vec<u16>,
    span: Vec<u64>,
    open: Vec<(u8, u32)>,
    assign: Vec<u32>,
    next_trip: u32,
    /// When `Some(k)`, every improving packing MUST use exactly `k` full 100-lb trips.
    exact_trips: Option<u32>,
    best_cost: u64,
    best_assign: Option<Vec<u32>>,
    memo: HashMap<(u32, Vec<u8>), u64>,
    nodes: u64,
    node_limit: u64,
}

impl FastSearch {
    fn new(weights: &[u32], houses: &[usize], trips_in: usize, incumbent: u64, node_limit: u64) -> Self {
        let mut items: Vec<(usize, u8)> = houses.iter().map(|&h| (h, weights[h] as u8)).collect();
        items.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        let n = items.len();

        let mut prefix = vec![0u32; n + 1];
        for (j, &(_, w)) in items.iter().enumerate() {
            prefix[j + 1] = prefix[j] + w as u32;
        }
        let mut rem_coals = vec![0u16; n + 1];
        for j in (0..n).rev() {
            rem_coals[j] = rem_coals[j + 1] + u16::from(items[j].1 == 2);
        }
        let span: Vec<u64> = (0..n)
            .map(|j| {
                let next = items.get(j + 1).map_or(-1, |&(i, _)| i as i64);
                (items[j].0 as i64 - next) as u64
            })
            .collect();

        let total_w = prefix[n];
        let flb = fluid_lb_items(&items, &prefix, &span);
        let h_min = items.last().map_or(0, |&(i, _)| i as u64);
        let exact_trips = if total_w > 0
            && total_w % CAPACITY == 0
            && trips_in == (total_w / CAPACITY) as usize
            && flb + LOAD_MINUTES + h_min + 1 >= incumbent
        {
            Some(trips_in as u32)
        } else {
            None
        };

        Self {
            assign: vec![0; n],
            items,
            prefix,
            rem_coals,
            span,
            open: Vec::with_capacity(trips_in + 2),
            next_trip: 0,
            exact_trips,
            best_cost: incumbent,
            best_assign: None,
            memo: HashMap::new(),
            nodes: 0,
            node_limit,
        }
    }

    fn bound(&self, k: usize) -> u64 {
        let free: u32 = self.open.iter().map(|&(r, _)| usable(r)).sum();
        let base = self.prefix[k];
        let n = self.items.len();
        let start = k + self.prefix[k + 1..=n].partition_point(|&p| p - base <= free);
        let mut lb = 0u64;
        for j in start..n {
            let extra = self.prefix[j + 1] - base - free;
            lb += self.span[j] * extra.div_ceil(CAPACITY) as u64;
        }
        let total = (self.prefix[n] - base).saturating_sub(free);
        lb + LOAD_MINUTES * total.div_ceil(CAPACITY) as u64
    }

    fn run(&mut self) {
        if !self.items.is_empty() {
            self.dfs(0, 0, 0);
        }
    }

    fn dfs(&mut self, k: usize, cost: u64, coal_need: u16) {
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
        if self.exact_trips.is_some() && coal_need > self.rem_coals[k] {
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
        let is_exact = self.exact_trips.is_some();

        // Exact fit dominates.
        if let Some(pos) = self.open.iter().position(|&(r, _)| r == w) {
            self.place(k, pos, cost, coal_need);
            return;
        }

        // Best-fit first, one trip per distinct free capacity.
        let mut options: Vec<(u8, usize)> = self
            .open
            .iter()
            .enumerate()
            .filter(|(_, (r, _))| *r >= w && (!is_exact || min_coals_exact(*r - w) != u8::MAX))
            .map(|(p, &(r, _))| (r, p))
            .collect();
        options.sort_unstable();
        options.dedup_by_key(|o| o.0);
        for (_, pos) in options {
            self.place(k, pos, cost, coal_need);
        }

        // Open a new trip at this house (respecting exact_trips cap when proven).
        if self.exact_trips.is_none_or(|cap_t| self.next_trip < cap_t) {
            let rem = CAPACITY as u8 - w;
            let add_coal = if is_exact {
                let mc = min_coals_exact(rem);
                if mc == u8::MAX {
                    return;
                }
                u16::from(mc)
            } else {
                0
            };
            let id = self.next_trip;
            self.next_trip += 1;
            self.open.push((rem, id));
            self.assign[k] = id;
            self.dfs(k + 1, cost + LOAD_MINUTES + idx as u64 + 1, coal_need + add_coal);
            self.open.pop();
            self.next_trip -= 1;
        }
    }

    fn place(&mut self, k: usize, pos: usize, cost: u64, coal_need: u16) {
        let w = self.items[k].1;
        let (r, id) = self.open[pos];
        let is_exact = self.exact_trips.is_some();
        let old_mc = if is_exact { u16::from(min_coals_exact(r)) } else { 0 };
        self.assign[k] = id;
        if r == w {
            self.open.swap_remove(pos);
            self.dfs(k + 1, cost, coal_need - old_mc);
            self.open.push((r, id));
            let last = self.open.len() - 1;
            self.open.swap(pos, last);
        } else {
            let nr = r - w;
            let new_mc = if is_exact { u16::from(min_coals_exact(nr)) } else { 0 };
            self.open[pos].0 = nr;
            self.dfs(k + 1, cost, coal_need + new_mc - old_mc);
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
        for t in &mut trips {
            t.sort_unstable_by(|a, b| b.cmp(a));
        }
        Some(trips)
    }
}

/// Repack a single subset of trips using FastSearch; returns `Some((new_trips, saved))`
/// only when strictly cheaper.
pub fn repack_subset(
    weights: &[u32],
    trips: &[&Vec<usize>],
    node_limit: u64,
) -> Option<(Plan, u64)> {
    if trips.len() < 2 {
        return None;
    }
    let houses: Vec<usize> = trips.iter().flat_map(|t| t.iter().copied()).collect();
    let before: u64 = trips.iter().map(|t| trip_cost(t)).sum();
    let mut search = FastSearch::new(weights, &houses, trips.len(), before, node_limit);
    search.run();
    let new_trips = search.best_trips()?;
    let saved = before - search.best_cost;
    if saved > 0 { Some((new_trips, saved)) } else { None }
}

/// Compute per-index suffix excess `n_x - ceil(W(>=x)/100)`.
fn suffix_excess(weights: &[u32], plan: &Plan) -> Vec<i64> {
    let n = weights.len();
    let mut at_max = vec![0u64; n];
    for t in plan {
        at_max[trip_max(t)] += 1;
    }
    let mut ex = vec![0i64; n];
    let mut sw = 0u64;
    let mut st = 0u64;
    let cap = u64::from(CAPACITY);
    for x in (0..n).rev() {
        sw += u64::from(weights[x]);
        st += at_max[x];
        ex[x] = st as i64 - sw.div_ceil(cap) as i64;
    }
    ex
}

/// Build candidate neighborhoods (lists of trip indexes into `plan`, which is sorted by `i_max`).
fn build_neighborhoods(
    weights: &[u32],
    plan: &Plan,
    mode: NeighborhoodMode,
    cfg: &StraddleLnsConfig,
) -> Vec<Vec<usize>> {
    let m = plan.len();
    if m < 2 {
        return Vec::new();
    }
    let imaxes: Vec<usize> = plan.iter().map(|t| trip_max(t)).collect();
    let imins: Vec<usize> = plan.iter().map(|t| trip_min(t)).collect();
    let max_t = cfg.max_trips.min(m);

    // Helper: nearest trip index in `plan` (sorted by i_max) to road position `x`.
    let nearest_pos = |x: usize| -> usize { imaxes.partition_point(|&mx| mx < x).min(m - 1) };

    let mut raw: Vec<Vec<usize>> = Vec::new();

    if matches!(mode, NeighborhoodMode::Straddle | NeighborhoodMode::Hotspot) {
        let ex = suffix_excess(weights, plan);
        // Find local peak centers of contiguous runs where ex >= min_excess.
        let mut centers: Vec<(i64, usize)> = Vec::new();
        let mut in_run = false;
        let mut best_x = 0usize;
        let mut best_e = 0i64;
        let mut acc = 0i64;
        for (x, &e) in ex.iter().enumerate() {
            if e >= cfg.min_excess {
                if !in_run {
                    in_run = true;
                    best_x = x;
                    best_e = e;
                    acc = e;
                } else {
                    acc += e;
                    if e > best_e {
                        best_e = e;
                        best_x = x;
                    }
                }
            } else if in_run {
                centers.push((acc, best_x));
                in_run = false;
            }
        }
        if in_run {
            centers.push((acc, best_x));
        }
        // Highest excess hotspots first!
        centers.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        if mode == NeighborhoodMode::Straddle {
            // Maximum trip span across plan bounds how far right we must scan for straddlers.
            let max_span_all = (0..m).map(|i| imaxes[i] - imins[i]).max().unwrap_or(0);
            for &(_, cx) in &centers {
                let lo_t = imaxes.partition_point(|&mx| mx < cx);
                let hi_t = imaxes.partition_point(|&mx| mx <= cx + max_span_all);
                let mut straddlers: Vec<usize> = (lo_t..hi_t)
                    .filter(|&tid| imins[tid] <= cx && cx <= imaxes[tid])
                    .collect();
                // Prefer straddlers whose span reaches deepest / closest to cx.
                straddlers.sort_unstable_by_key(|&tid| {
                    let mid = (imins[tid] + imaxes[tid]) / 2;
                    mid.abs_diff(cx)
                });
                straddlers.truncate(max_t);
                let mut seen: HashSet<usize> = straddlers.iter().copied().collect();
                // Pad with nearest flanking trips around `cx` up to `max_t`.
                let base = nearest_pos(cx);
                let mut rad = 0usize;
                while straddlers.len() < max_t && rad < m {
                    for cand in [base.saturating_sub(rad), (base + rad).min(m - 1)] {
                        if seen.insert(cand) {
                            straddlers.push(cand);
                            if straddlers.len() >= max_t {
                                break;
                            }
                        }
                    }
                    rad += 1;
                }
                if straddlers.len() >= 2 {
                    straddlers.sort_unstable();
                    raw.push(straddlers);
                }
            }
        } else {
            // Hotspot: wide consecutive-i_max window centered at each excess peak.
            for &(_, cx) in &centers {
                let c_tid = nearest_pos(cx);
                let start = c_tid.saturating_sub(max_t / 2).min(m - max_t);
                raw.push((start..start + max_t).collect());
            }
        }
    }

    if mode == NeighborhoodMode::Bridge {
        let mut by_span: Vec<(usize, usize)> = (0..m)
            .filter_map(|tid| {
                let sp = imaxes[tid] - imins[tid];
                (sp >= cfg.min_span).then_some((sp, tid))
            })
            .collect();
        by_span.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        let half = ((max_t.saturating_sub(1)) / 2).max(1);
        for &(_, tid) in &by_span {
            let mut chosen = vec![tid];
            let mut seen = HashSet::with_capacity(max_t);
            seen.insert(tid);
            for (target_x, quota) in [(imins[tid], half), (imaxes[tid], max_t - 1 - half)] {
                let base = nearest_pos(target_x);
                let mut added = 0usize;
                let mut rad = 0usize;
                while added < quota && rad < m {
                    for cand in [base.saturating_sub(rad), (base + rad).min(m - 1)] {
                        if seen.insert(cand) {
                            chosen.push(cand);
                            added += 1;
                            if added >= quota {
                                break;
                            }
                        }
                    }
                    rad += 1;
                }
            }
            if chosen.len() >= 2 {
                chosen.sort_unstable();
                raw.push(chosen);
            }
        }
    }

    if mode == NeighborhoodMode::Coal {
        let has_coal = |t: &Vec<usize>| t.iter().any(|&h| weights[h] == 2);
        let load = |t: &Vec<usize>| t.iter().map(|&h| weights[h]).sum::<u32>();
        let interesting: Vec<usize> =
            (0..m).filter(|&tid| load(&plan[tid]) < CAPACITY || has_coal(&plan[tid])).collect();
        if cfg.donors == 0 {
            if interesting.len() >= 2 {
                let w = max_t.min(interesting.len());
                let stride = (w / 2).max(1);
                let mut start = 0usize;
                loop {
                    let end = (start + w).min(interesting.len());
                    raw.push(interesting[end - w..end].to_vec());
                    if end == interesting.len() {
                        break;
                    }
                    start += stride;
                }
            }
        } else {
            let is_int: Vec<bool> = {
                let mut v = vec![false; m];
                for &t in &interesting {
                    v[t] = true;
                }
                v
            };
            let donor: Vec<usize> = (0..m)
                .filter(|&tid| !is_int[tid] && plan[tid].iter().any(|&h| weights[h] <= 10))
                .collect();
            // Each group of `g` interesting trips gets `donors` nearest donors per member.
            let g = (max_t / (1 + cfg.donors)).max(1).min(interesting.len());
            let stride = (g / 2).max(1);
            let mut start = 0usize;
            while g >= 1 && start < interesting.len() {
                let end = (start + g).min(interesting.len());
                let mut chosen: Vec<usize> = interesting[start..end].to_vec();
                let mut seen: HashSet<usize> = chosen.iter().copied().collect();
                for &tid in &interesting[start..end] {
                    // nearest donors by position in the i_max order
                    let p = donor.partition_point(|&d| d < tid);
                    let (mut lo, mut hi) = (p, p);
                    let mut added = 0usize;
                    while added < cfg.donors && (lo > 0 || hi < donor.len()) {
                        let pick_lo = lo > 0
                            && (hi >= donor.len() || tid - donor[lo - 1] <= donor[hi] - tid);
                        let d = if pick_lo {
                            lo -= 1;
                            donor[lo]
                        } else {
                            hi += 1;
                            donor[hi - 1]
                        };
                        if seen.insert(d) {
                            chosen.push(d);
                            added += 1;
                        }
                    }
                }
                if chosen.len() >= 2 {
                    chosen.sort_unstable();
                    raw.push(chosen);
                }
                if end == interesting.len() {
                    break;
                }
                start += stride;
            }
        }
    }

    if mode == NeighborhoodMode::Random && m > max_t {
        let span = (3 * max_t).min(m);
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15 ^ cfg.seed.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) as usize
        };
        let n_hoods = 2 * m / max_t;
        for _ in 0..n_hoods {
            let start = next() % (m - span + 1);
            let mut pool: Vec<usize> = (start..start + span).collect();
            for i in 0..max_t {
                let j = i + next() % (span - i);
                pool.swap(i, j);
            }
            let mut chosen = pool[..max_t].to_vec();
            chosen.sort_unstable();
            raw.push(chosen);
        }
    }

    raw
}

/// Greedily pack candidate neighborhoods into mutually disjoint batches so
/// each batch can execute safely in parallel via `rayon` with deterministic merge.
fn pack_disjoint_batches(candidates: Vec<Vec<usize>>, n_trips: usize) -> Vec<Vec<Vec<usize>>> {
    // Only keep up to 4 disjoint layers per pass (covers high-priority peaks without redundant overlap).
    let mut remaining = candidates;
    let mut batches: Vec<Vec<Vec<usize>>> = Vec::new();
    let max_batches = 4;

    while !remaining.is_empty() && batches.len() < max_batches {
        let mut used = vec![false; n_trips];
        let mut batch = Vec::new();
        let mut next_rem = Vec::new();
        for hood in remaining {
            if hood.iter().all(|&tid| !used[tid]) {
                for &tid in &hood {
                    used[tid] = true;
                }
                batch.push(hood);
            } else {
                next_rem.push(hood);
            }
        }
        if batch.is_empty() {
            break;
        }
        batches.push(batch);
        remaining = next_rem;
    }
    batches
}

/// Run parallel non-consecutive LNS on a valid plan.
/// Returns a valid plan (ADR-0001: descending within trips, farthest trip last)
/// that never scores worse than its input.
pub fn improve_straddle_lns(
    weights: &[u32],
    plan: &Plan,
    cfg: StraddleLnsConfig,
) -> (Plan, LnsStats) {
    improve_straddle_lns_impl(weights, plan, cfg, true)
}

/// Single-threaded variant of [`improve_straddle_lns`] for use inside outer
/// parallel workers (e.g., per-block `beam_lns` polish) without nested rayon contention.
pub fn improve_straddle_lns_serial(
    weights: &[u32],
    plan: &Plan,
    cfg: StraddleLnsConfig,
) -> (Plan, LnsStats) {
    improve_straddle_lns_impl(weights, plan, cfg, false)
}

fn improve_straddle_lns_impl(
    weights: &[u32],
    plan: &Plan,
    cfg: StraddleLnsConfig,
    parallel: bool,
) -> (Plan, LnsStats) {
    let mut cur = plan.clone();
    for t in &mut cur {
        t.sort_unstable_by(|a, b| b.cmp(a));
    }
    cur.sort_by_key(|t| t[0]);

    let modes: &[NeighborhoodMode] = match cfg.mode {
        NeighborhoodMode::All => &[
            NeighborhoodMode::Straddle,
            NeighborhoodMode::Bridge,
            NeighborhoodMode::Hotspot,
        ],
        NeighborhoodMode::Straddle => &[NeighborhoodMode::Straddle],
        NeighborhoodMode::Bridge => &[NeighborhoodMode::Bridge],
        NeighborhoodMode::Hotspot => &[NeighborhoodMode::Hotspot],
        NeighborhoodMode::Coal => &[NeighborhoodMode::Coal],
        NeighborhoodMode::Random => &[NeighborhoodMode::Random],
    };

    let mut stats = LnsStats::default();
    let mut dead_hashes: HashSet<Vec<usize>> = HashSet::new();

    for _pass in 0..cfg.passes {
        let pass_start_saved = stats.minutes_saved;
        for &mode in modes {
            let candidates = build_neighborhoods(weights, &cur, mode, &cfg);
            let batches = pack_disjoint_batches(candidates, cur.len());

            for batch in batches {
                // Filter out neighborhoods whose sorted house set was already proven unimprovable.
                let active: Vec<(Vec<usize>, Vec<usize>)> = batch
                    .into_iter()
                    .filter_map(|tids| {
                        let mut hkey: Vec<usize> =
                            tids.iter().flat_map(|&tid| cur[tid].iter().copied()).collect();
                        hkey.sort_unstable();
                        if dead_hashes.contains(&hkey) {
                            None
                        } else {
                            Some((tids, hkey))
                        }
                    })
                    .collect();

                if active.is_empty() {
                    continue;
                }

                let outcomes: Vec<Option<(Plan, u64)>> = if parallel {
                    active
                        .par_iter()
                        .map(|(tids, _)| {
                            let picked: Vec<&Vec<usize>> =
                                tids.iter().map(|&tid| &cur[tid]).collect();
                            repack_subset(weights, &picked, cfg.node_limit)
                        })
                        .collect()
                } else {
                    active
                        .iter()
                        .map(|(tids, _)| {
                            let picked: Vec<&Vec<usize>> =
                                tids.iter().map(|&tid| &cur[tid]).collect();
                            repack_subset(weights, &picked, cfg.node_limit)
                        })
                        .collect()
                };

                stats.neighborhoods_tried += active.len();

                let mut any_changed = false;
                let mut count_changed = false;
                let mut remove_mask = vec![false; cur.len()];
                let mut added_trips: Plan = Vec::new();

                for ((tids, hkey), out) in active.into_iter().zip(outcomes) {
                    if let Some((new_trips, saved)) = out {
                        any_changed = true;
                        stats.neighborhoods_improved += 1;
                        stats.minutes_saved += saved;
                        if new_trips.len() == tids.len() && !count_changed {
                            for (tid, tr) in tids.into_iter().zip(new_trips) {
                                cur[tid] = tr;
                            }
                        } else {
                            count_changed = true;
                            for tid in tids {
                                remove_mask[tid] = true;
                            }
                            added_trips.extend(new_trips);
                        }
                    } else {
                        dead_hashes.insert(hkey);
                    }
                }

                if count_changed {
                    let mut next_plan: Plan = cur
                        .into_iter()
                        .enumerate()
                        .filter(|(i, _)| !remove_mask[*i])
                        .map(|(_, t)| t)
                        .collect();
                    next_plan.extend(added_trips);
                    next_plan.sort_by_key(|t| t[0]);
                    cur = next_plan;
                    // Remaining batches hold indexes from before `cur` shrank/re-sorted.
                    break;
                }
                let _ = any_changed;
            }
            cur.sort_by_key(|t| t[0]);
        }
        if stats.minutes_saved == pass_start_saved {
            break;
        }
    }

    // Ensure ADR-0001 invariants.
    for t in &mut cur {
        t.sort_unstable_by(|a, b| b.cmp(a));
    }
    cur.sort_by_key(|t| t[0]);
    (cur, stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{score, validate};
    use crate::parse::parse;
    use crate::solve::{Fill, solve_with};

    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            self.0 >> 33
        }
    }

    fn random_manifest(rng: &mut Lcg, len: usize) -> String {
        let alphabet = b"123456789C";
        (0..len).map(|_| alphabet[(rng.next() % alphabet.len() as u64) as usize] as char).collect()
    }

    #[test]
    fn min_coals_table_is_exact() {
        for r in 0u8..=100 {
            let mut brute = u8::MAX;
            for c in 0..=50u8 {
                if 2 * c <= r && (r - 2 * c) % 5 == 0 {
                    brute = c;
                    break;
                }
            }
            assert_eq!(min_coals_exact(r), brute, "mismatch at r={r}");
        }
    }

    #[test]
    fn non_regression_and_adr0001_on_random_manifests() {
        let mut rng = Lcg(31);
        let cfg = StraddleLnsConfig {
            mode: NeighborhoodMode::All,
            max_trips: 10,
            min_excess: 1,
            min_span: 6,
            node_limit: 50_000,
            passes: 2,
            donors: 0,
            seed: 0,
        };
        let mut total_saved = 0u64;
        for _ in 0..200 {
            let len = 15 + (rng.next() % 250) as usize;
            let s = random_manifest(&mut rng, len);
            let w = parse(&s).unwrap();
            let base = solve_with(&w, Fill::Exact);
            let before = score(&base);
            let (after_plan, stats) = improve_straddle_lns(&w, &base, cfg);
            validate(&w, &after_plan).unwrap_or_else(|e| panic!("{s}: {e}"));
            let after = score(&after_plan);
            assert!(after <= before, "{s}: regressed {before} -> {after}");
            assert_eq!(before - after, stats.minutes_saved);
            assert_eq!(trip_max(after_plan.last().unwrap()), w.len() - 1);
            for t in &after_plan {
                assert!(t.windows(2).all(|p| p[0] > p[1]));
            }
            total_saved += stats.minutes_saved;
        }
        assert!(total_saved > 0, "expected strict savings across 200 random manifests");
    }

    #[test]
    fn coal_mode_never_regresses_and_keeps_adr0001() {
        let mut rng = Lcg(0xC0A1);
        let cfg = StraddleLnsConfig {
            mode: NeighborhoodMode::Coal,
            max_trips: 10,
            node_limit: 50_000,
            ..Default::default()
        };
        for _ in 0..200 {
            let len = 15 + (rng.next() % 250) as usize;
            let s = random_manifest(&mut rng, len);
            let w = parse(&s).unwrap();
            let base = solve_with(&w, Fill::Plain);
            let before = score(&base);
            let (after_plan, stats) = improve_straddle_lns(&w, &base, cfg);
            validate(&w, &after_plan).unwrap_or_else(|e| panic!("{s}: {e}"));
            assert_eq!(before - score(&after_plan), stats.minutes_saved, "{s}");
            assert_eq!(trip_max(after_plan.last().unwrap()), w.len() - 1);
            for t in &after_plan {
                assert!(t.windows(2).all(|p| p[0] > p[1]));
            }
        }
    }

    #[test]
    fn coal_donor_mode_never_regresses_and_keeps_adr0001() {
        let mut rng = Lcg(0xD0D0);
        let cfg = StraddleLnsConfig {
            mode: NeighborhoodMode::Coal,
            max_trips: 12,
            node_limit: 50_000,
            donors: 2,
            ..Default::default()
        };
        for _ in 0..200 {
            let len = 15 + (rng.next() % 250) as usize;
            let s = random_manifest(&mut rng, len);
            let w = parse(&s).unwrap();
            let base = solve_with(&w, Fill::Plain);
            let before = score(&base);
            let (after_plan, stats) = improve_straddle_lns(&w, &base, cfg);
            validate(&w, &after_plan).unwrap_or_else(|e| panic!("{s}: {e}"));
            assert_eq!(before - score(&after_plan), stats.minutes_saved, "{s}");
            assert_eq!(trip_max(after_plan.last().unwrap()), w.len() - 1);
        }
    }

    #[test]
    fn straddle_beats_consecutive_window_local_minimum() {
        // Construct a plan where a long-span trip straddles middle trips:
        // Trip 0 (i_max=1): [1, 0] -> w=50+50? Let's use weights <= 45:
        // Manifest of 14 houses (all exact 100-lb trips):
        // Houses: 0:5(1), 1:45(9), 2:45(9), 3:45(9), 4:45(9), 5:10(2), 6:45(9), 7:45(9),
        //         8:10(2), 9:45(9), 10:45(9), 11:10(2), 12:45(9), 13:45(9)
        // Wait: total weight = 5 + 10*45 + 3*10 = 485 -> let's add 0:15(3) so total = 500 (5 trips)!
        // Houses 0..14:
        // 0:10(2), 1:45(9), 2:45(9), 3:10(2), 4:45(9), 5:45(9), 6:10(2),
        // 7:45(9), 8:45(9), 9:10(2), 10:45(9), 11:45(9), 12:10(2), 13:45(9), 14:45(9) -> total 500 (5 trips)
        // Suppose a bad long-span trip at i_max=14 grabs house 0 (10 lb) while trip at i_max=12 carries 12(10), 1(45), 2(45):
        // Consecutive 2-trip windows cannot see trip[0] + trip[4], whereas Bridge/Straddle pools them!
        let w = parse("299299299299299").unwrap(); // len 15, total = 500
        let plan = vec![
            vec![5, 4, 3],    // i_max=5, w=100
            vec![8, 7, 6],    // i_max=8, w=100
            vec![11, 10, 9],  // i_max=11, w=100
            vec![12, 2, 1],   // i_max=12, w=100 (badly stretched! carries 1 & 2 all the way to 12)
            vec![14, 13, 0],  // i_max=14, w=100 (long span 14..0!)
        ];
        validate(&w, &plan).unwrap();
        let before = score(&plan);
        // Any 2-trip consecutive window has cost >= before except [3,4] which swaps 0 & 12:
        // [14,13,12] (i_max=14) + [2,1,0] (i_max=2) saves 10 minutes!
        let cfg = StraddleLnsConfig {
            mode: NeighborhoodMode::Bridge,
            max_trips: 3,
            min_excess: 1,
            min_span: 10,
            node_limit: 50_000,
            passes: 2,
            donors: 0,
            seed: 0,
        };
        let (after_plan, stats) = improve_straddle_lns(&w, &plan, cfg);
        validate(&w, &after_plan).unwrap();
        assert_eq!(stats.minutes_saved, 10);
        assert_eq!(score(&after_plan), before - 10);
    }
}
