//! Beam-in-LNS: large-stretch ruin-and-recreate with road-exact multi-opener
//! beam search + immediate local exact window polishing (Ticket 12).
//!
//! Motivation:
//! Consecutive window re-packs (up to 24-28 trips) and straddle LNS (up to 44
//! trips) converge to local weight-pairing / coal-mod-5 phase basins.
//! Ruining a large stretch of 60-140 consecutive trips (~260-620 houses),
//! recreating it from scratch with multiple diverse road-exact multi-opener
//! beam configs (varied widths, opener counts, coal/heavy tie-breaks, and tiny
//! seeded score jitter), and immediately polishing each recreated stretch with
//! `repack::repack_windows` lets us stitch together the strictly best phase
//! independently on every segment of the road.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use rayon::prelude::*;

use crate::crossover::crossover_plans;
use crate::repack::{WindowOptions, repack_windows};
use crate::straddle_lns::{NeighborhoodMode, StraddleLnsConfig, improve_straddle_lns_serial};
use crate::{CAPACITY, LOAD_MINUTES, Plan};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VariantPreset {
    /// Original Ticket 12 6-variant bank.
    Default,
    /// Ticket 15 high-opener / wide-fanout 8-variant bank aimed at escaping
    /// `openers=3, opener_window=6` and `openers=4, opener_window=8` basins.
    Deep,
    /// Ticket 19 signed non-admissible barrier-crossing 8-variant bank
    /// (eager/patient coal biases, mod-5 alignment, heavy bias, high-temp jitter),
    /// all with exact 5-coal-bundle super-item branching.
    Biased,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TieBreak {
    /// Prefer fewer pending houses and higher frontier `t` (default).
    PendLen,
    /// Prefer clearing coal (2 lb) houses from `pend` first (explores alternate coal-mod-5 phases).
    CoalFirst,
    /// Prefer clearing heavy (35/40/45 lb) houses from `pend` first.
    HeavyFirst,
    /// Prefer 0 / mod-5 coal houses in `pend` without penalizing non-coal `pend`
    /// created by deep-reaching 5-coal bundles.
    CoalMod5,
}

#[derive(Clone, Copy, Debug)]
pub struct SubsetBeamConfig {
    pub width: usize,
    pub branch: usize,
    pub children: usize,
    pub openers: usize,
    pub opener_window: usize,
    pub alt_children: usize,
    pub tie_break: TieBreak,
    /// Tiny deterministic score jitter in minutes (0.0 = exact deterministic fluid LB).
    pub jitter: f64,
    pub seed: u64,
    /// When true and stretch total weight is a multiple of 100, prefer exact-100 leaf trips.
    pub prefer_exact_100: bool,
    /// When true (and exact-100 applies), branch explicitly over atomic 0/5/10 farthest-coal
    /// bundles (or 4/9 extra coals for a coal opener) + non-coal mod-5 DFS.
    pub coal_bundles: bool,
    /// Signed score bias (minutes) per coal (2 lb) house in `pend` (+ = eager flush, - = patient hold).
    pub coal_bias: f64,
    /// Score bias (minutes) per unit of `(coal_in_pend % 5)` (encourages mod-5 clean frontiers).
    pub mod5_bias: f64,
    /// Signed score bias (minutes) per heavy (>= 35 lb) house in `pend`.
    pub heavy_bias: f64,
}

#[derive(Clone, Debug)]
pub struct BeamLnsConfig {
    /// Number of consecutive trips ruined per stretch (e.g., 60..140).
    pub stretch_trips: usize,
    /// Beam width used inside each stretch recreation.
    pub beam_width: usize,
    /// Number of diverse recreation variants tried per stretch (1..=6).
    pub variants: usize,
    /// Window sizes used by `repack_windows` to polish each recreated stretch.
    pub polish_windows: Vec<usize>,
    /// Node budget per window during local stretch polish.
    pub polish_nodes: u64,
    /// Number of full alternating-offset sweeps over the road (stops early on 0 gain).
    pub passes: usize,
    /// Only run stretches whose internal fluid-LB gap is at least this many minutes (0 = all).
    pub min_stretch_gap: u64,
    /// Base RNG seed for jittered variants.
    pub seed: u64,
    /// When true, ruin exact zero-straddle blocks instead of fixed-size stretches.
    pub zero_straddle_blocks: bool,
    /// Minimum trip count of a zero-straddle block to target (skips tiny already-optimal blocks).
    pub min_block_trips: usize,
    /// Maximum trip count of a single (or merged-pair) block to target.
    pub max_block_trips: usize,
    /// In zero-straddle mode, also try merging adjacent block pairs (breaking old cuts).
    pub merge_pairs: bool,
    /// In zero-straddle mode, run ONLY merged adjacent block pairs (both parities).
    pub pairs_only: bool,
    /// Variant preset (`Default` = 6 variants, `Deep` = 8 high-opener variants).
    pub preset: VariantPreset,
    /// If > 0, run serial in-block `straddle_lns` with this `max_trips` on Stage-2
    /// survivors and winning crossover hybrids.
    pub polish_straddle_trips: usize,
    /// Node budget per neighborhood for in-block `straddle_lns` polish.
    pub polish_straddle_nodes: u64,
    /// If > 0, sort active blocks by internal fluid-LB gap descending and run only top N.
    pub top_blocks: usize,
    /// Print progress to stderr.
    pub verbose: bool,
}

impl Default for BeamLnsConfig {
    fn default() -> Self {
        Self {
            stretch_trips: 80,
            beam_width: 96,
            variants: 6,
            polish_windows: vec![8, 12, 16, 20],
            polish_nodes: 200_000,
            passes: 2,
            min_stretch_gap: 1,
            seed: 42,
            zero_straddle_blocks: false,
            min_block_trips: 31,
            max_block_trips: 500,
            merge_pairs: false,
            pairs_only: false,
            preset: VariantPreset::Default,
            polish_straddle_trips: 0,
            polish_straddle_nodes: 1_000_000,
            top_blocks: 0,
            verbose: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct BeamLnsStats {
    pub stretches_tried: usize,
    pub stretches_improved: usize,
    pub minutes_saved: u64,
    pub wins_by_variant: Vec<usize>,
}

const NONE: u32 = u32::MAX;

#[inline]
fn class(w: u32) -> usize {
    if w == 2 { 0 } else { (w / 5) as usize }
}

#[inline]
fn trip_max(t: &[usize]) -> usize {
    *t.iter().max().expect("empty trip")
}

#[inline]
fn trip_cost(t: &[usize]) -> u64 {
    LOAD_MINUTES + trip_max(t) as u64 + 1
}

/// Fast deterministic hash to [-1.0, 1.0] for subtle tie/near-tie diversification.
#[inline]
fn state_jitter(seed: u64, t: u32, pend: &[u32]) -> f64 {
    let mut h = seed ^ (u64::from(t).wrapping_mul(0x9e3779b97f4a7c15));
    for &p in pend {
        h ^= u64::from(p).wrapping_add(0x517cc1b727220a95);
        h = h.rotate_left(13).wrapping_mul(0xbf58476d1ce4e5b9);
    }
    h ^= h >> 30;
    h = h.wrapping_mul(0x94d049bb133111eb);
    h ^= h >> 31;
    // Map to [-1.0, 1.0]
    ((h >> 11) as f64) * (2.0 / ((1u64 << 53) as f64)) - 1.0
}

struct SubCtx {
    /// Original road indexes (sorted ascending).
    road: Vec<u32>,
    /// Per-local-house weights.
    w: Vec<u32>,
    /// `prev[y][c]`: largest local index `< y` with class `c`, or NONE.
    prev: Vec<[u32; 10]>,
    /// Prefix weight sums: `pre[x] = sum(w[..x])`.
    pre: Vec<u64>,
    /// Road span owned by local index `j`: `road[j] - road[j-1]` (or `road[0] + 1` for j=0).
    pos_span: Vec<u64>,
    class_w: [u32; 10],
}

#[derive(Clone)]
struct SubState {
    t: u32,
    pend: Vec<u32>,
    g: u64,
    node: u32,
}

impl SubState {
    #[inline]
    fn top(&self) -> Option<u32> {
        self.pend.first().copied().or(self.t.checked_sub(1))
    }

    /// Pick up to `max_openers` farthest remaining local houses of distinct weight classes
    /// within `window` **road positions** of `road[top]`.
    fn distinct_openers(
        &self,
        ctx: &SubCtx,
        max_openers: usize,
        window: usize,
        out: &mut [u32; 10],
    ) -> usize {
        let Some(top) = self.top() else {
            return 0;
        };
        let min_road = ctx.road[top as usize].saturating_sub(window as u32);
        let mut count = 0usize;
        let mut seen_mask = 0u16;
        let limit = max_openers.min(10);

        for &p in &self.pend {
            if ctx.road[p as usize] < min_road || count >= limit {
                break;
            }
            let bit = 1u16 << class(ctx.w[p as usize]);
            if (seen_mask & bit) == 0 {
                seen_mask |= bit;
                out[count] = p;
                count += 1;
            }
        }
        let mut x = self.t;
        while x > 0 && count < limit {
            x -= 1;
            if ctx.road[x as usize] < min_road {
                break;
            }
            let bit = 1u16 << class(ctx.w[x as usize]);
            if (seen_mask & bit) == 0 {
                seen_mask |= bit;
                out[count] = x;
                count += 1;
            }
        }
        count
    }
}

struct SubChild {
    parent: u32,
    picks: Vec<u32>,
    t: u32,
    pend: Vec<u32>,
    g: u64,
    score: f64,
    tie: u32,
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn sub_options(
    ctx: &SubCtx,
    t: u32,
    pend: &[u32],
    max_local: u32,
    picks: &[u32],
    excluded: &[u32],
    cap: u32,
    out: &mut [(u32, u32); 10],
) -> usize {
    let mut found = [NONE; 10];
    for &p in pend {
        if p > max_local {
            continue;
        }
        let c = class(ctx.w[p as usize]);
        if found[c] == NONE && !picks.contains(&p) && !excluded.contains(&p) {
            found[c] = p;
        }
    }
    let t_cap = t.min(max_local + 1) as usize;
    let mut len = 0usize;
    let mut any_fillable = false;
    for c in 0..10 {
        let w = ctx.class_w[c];
        if w > cap {
            continue;
        }
        let mut p = found[c];
        if p == NONE {
            p = ctx.prev[t_cap][c];
            while p != NONE && (picks.contains(&p) || excluded.contains(&p)) {
                p = ctx.prev[p as usize][c];
            }
        }
        if p != NONE {
            if !matches!(cap - w, 1 | 3) {
                any_fillable = true;
            }
            out[len] = (p, w);
            len += 1;
        }
    }
    if any_fillable {
        let mut write = 0usize;
        for i in 0..len {
            let item = out[i];
            if !matches!(cap - item.1, 1 | 3) {
                out[write] = item;
                write += 1;
            }
        }
        len = write;
    }
    out[..len].sort_unstable_by(|a, b| b.0.cmp(&a.0));
    len
}

/// Collect the `need` farthest available coal houses (`w == 2`, class 0) strictly
/// below `max_local`. By the Farthest-Coal-Bundle Dominance Theorem, when a trip
/// with fixed opener `max_local` takes `k` additional coal houses, taking the `k`
/// farthest available coal houses `< max_local` is provably dominant.
fn farthest_coals(
    ctx: &SubCtx,
    t: u32,
    pend: &[u32],
    max_local: u32,
    need: usize,
    out: &mut Vec<u32>,
) -> bool {
    out.clear();
    if need == 0 {
        return true;
    }
    for &p in pend {
        if p < max_local && ctx.w[p as usize] == 2 {
            out.push(p);
            if out.len() == need {
                return true;
            }
        }
    }
    let mut cur = t.min(max_local);
    while out.len() < need {
        let c = ctx.prev[cur as usize][0];
        if c == NONE {
            return false;
        }
        out.push(c);
        cur = c;
    }
    true
}

/// Non-coal variant of [`sub_options`] (classes `1..10`, all multiples of 5 lbs)
/// used after an exact 0/5/10-coal bundle has been pre-selected.
#[allow(clippy::too_many_arguments)]
fn sub_options_noncoal(
    ctx: &SubCtx,
    t: u32,
    pend: &[u32],
    max_local: u32,
    picks: &[u32],
    excluded: &[u32],
    cap: u32,
    out: &mut [(u32, u32); 10],
) -> usize {
    let mut found = [NONE; 10];
    for &p in pend {
        if p >= max_local {
            continue;
        }
        let c = class(ctx.w[p as usize]);
        if c == 0 {
            continue;
        }
        if found[c] == NONE && !picks.contains(&p) && !excluded.contains(&p) {
            found[c] = p;
        }
    }
    let t_cap = t.min(max_local) as usize;
    let mut len = 0usize;
    for c in 1..10 {
        let w = ctx.class_w[c];
        if w > cap {
            continue;
        }
        let mut p = found[c];
        if p == NONE {
            p = ctx.prev[t_cap][c];
            while p != NONE && (picks.contains(&p) || excluded.contains(&p)) {
                p = ctx.prev[p as usize][c];
            }
        }
        if p != NONE {
            out[len] = (p, w);
            len += 1;
        }
    }
    out[..len].sort_unstable_by(|a, b| b.0.cmp(&a.0));
    len
}

/// Exact-100 non-coal DFS after a coal bundle (0, 5, or 10 total coals) is fixed.
#[allow(clippy::too_many_arguments)]
fn sub_dfs_noncoal(
    ctx: &SubCtx,
    st: &SubState,
    max_local: u32,
    branch: usize,
    max_total_exact: usize,
    picks: &mut Vec<u32>,
    excluded: &mut Vec<u32>,
    cap: u32,
    exact_leaves: &mut Vec<Vec<u32>>,
) {
    if exact_leaves.len() >= max_total_exact {
        return;
    }
    if cap == 0 {
        let mut trip = picks.clone();
        trip.sort_unstable_by(|a, b| b.cmp(a));
        exact_leaves.push(trip);
        return;
    }
    let mut opts = [(0u32, 0u32); 10];
    let n_opts =
        sub_options_noncoal(ctx, st.t, &st.pend, max_local, picks, excluded, cap, &mut opts);
    if n_opts == 0 {
        return;
    }
    let mark = excluded.len();
    let take = n_opts.min(branch);
    for i in 0..take {
        let (p, w) = opts[i];
        if i > 0 {
            excluded.push(opts[i - 1].0);
        }
        picks.push(p);
        sub_dfs_noncoal(
            ctx,
            st,
            max_local,
            branch,
            max_total_exact,
            picks,
            excluded,
            cap - w,
            exact_leaves,
        );
        picks.pop();
        if exact_leaves.len() >= max_total_exact {
            break;
        }
    }
    excluded.truncate(mark);
}

#[allow(clippy::too_many_arguments)]
fn sub_dfs(
    ctx: &SubCtx,
    st: &SubState,
    max_local: u32,
    branch: usize,
    max_out: usize,
    picks: &mut Vec<u32>,
    excluded: &mut Vec<u32>,
    cap: u32,
    exact_leaves: &mut Vec<Vec<u32>>,
    other_leaves: &mut Vec<Vec<u32>>,
    prefer_exact_100: bool,
) {
    let total_found = if prefer_exact_100 {
        exact_leaves.len()
    } else {
        exact_leaves.len() + other_leaves.len()
    };
    if total_found >= max_out {
        return;
    }
    let mut opts = [(0u32, 0u32); 10];
    let n_opts = sub_options(ctx, st.t, &st.pend, max_local, picks, excluded, cap, &mut opts);
    if n_opts == 0 {
        let mut trip = picks.clone();
        trip.sort_unstable_by(|a, b| b.cmp(a));
        if cap == 0 {
            exact_leaves.push(trip);
        } else {
            other_leaves.push(trip);
        }
        return;
    }
    let mark = excluded.len();
    let take = n_opts.min(branch);
    for i in 0..take {
        let (p, w) = opts[i];
        if i > 0 {
            excluded.push(opts[i - 1].0);
        }
        picks.push(p);
        sub_dfs(
            ctx,
            st,
            max_local,
            branch,
            max_out,
            picks,
            excluded,
            cap - w,
            exact_leaves,
            other_leaves,
            prefer_exact_100,
        );
        picks.pop();
        let cur_found = if prefer_exact_100 {
            exact_leaves.len()
        } else {
            exact_leaves.len() + other_leaves.len()
        };
        if cur_found >= max_out {
            break;
        }
    }
    excluded.truncate(mark);
}

#[inline]
fn sub_apply(t_in: u32, pend_in: &[u32], picks: &[u32]) -> (u32, Vec<u32>) {
    let lowest = *picks.last().unwrap();
    let mut pend = Vec::with_capacity(pend_in.len() + t_in.saturating_sub(lowest) as usize);
    for &p in pend_in {
        if !picks.contains(&p) {
            pend.push(p);
        }
    }
    let mut t = t_in;
    if lowest < t {
        for x in (lowest + 1)..t {
            if !picks.contains(&x) {
                pend.push(x);
            }
        }
        t = lowest;
    }
    pend.sort_unstable_by(|a, b| b.cmp(a));
    while pend.last() == Some(&t) {
        pend.pop();
        t += 1;
    }
    (t, pend)
}

/// Exact road-position fluid LB for remaining houses `(t, pend)` in `ctx`,
/// evaluated integrally above local index `l` and continuously below `l`.
#[inline]
fn sub_fluid_heuristic(ctx: &SubCtx, t: u32, pend: &[u32], l: u32) -> f64 {
    let m = ctx.w.len();
    let t_us = t as usize;
    let l_us = l as usize;
    let mut pend_w = 0u64;
    let mut h = 0u64;

    // Above `t`: road intervals between consecutive `pend` entries down to `road[t-1]` (or -1).
    let t_road_prev: i64 = if t_us > 0 { i64::from(ctx.road[t_us - 1]) } else { -1 };
    for (i, &p) in pend.iter().enumerate() {
        pend_w += u64::from(ctx.w[p as usize]);
        let next_road: i64 = pend
            .get(i + 1)
            .map_or(t_road_prev, |&np| i64::from(ctx.road[np as usize]));
        let span = (i64::from(ctx.road[p as usize]) - next_road) as u64;
        h += span * pend_w.div_ceil(100);
    }

    let rem_total = ctx.pre[t_us] + pend_w;
    // Exact steps for local indexes `j` in `l..t` (note: local index `j` has `w[j]` still remaining).
    if t_us > l_us && l_us < m {
        for j in l_us..t_us {
            h += ctx.pos_span[j] * (rem_total - ctx.pre[j]).div_ceil(100);
        }
    }
    // Continuous road distance below `l`: covers road positions `0..=road[l-1]`.
    let below_road = if l_us == 0 { 0u64 } else { u64::from(ctx.road[l_us - 1]) + 1 };
    // Include loading minutes for remaining trips.
    let rem_trips_load = LOAD_MINUTES * rem_total.div_ceil(100);
    rem_trips_load as f64 + h as f64 + (rem_total as f64) * (below_road as f64) / 100.0
}

#[inline]
fn tie_metric(ctx: &SubCtx, pend: &[u32], tb: TieBreak) -> u32 {
    match tb {
        TieBreak::PendLen => pend.len() as u32,
        TieBreak::CoalFirst => pend.iter().filter(|&&p| ctx.w[p as usize] == 2).count() as u32 * 4 + pend.len() as u32,
        TieBreak::HeavyFirst => pend.iter().filter(|&&p| ctx.w[p as usize] >= 35).count() as u32 * 4 + pend.len() as u32,
        TieBreak::CoalMod5 => {
            let coals = pend.iter().filter(|&&p| ctx.w[p as usize] == 2).count() as u32;
            coals * 16 + (coals % 5) * 8
        }
    }
}

/// Road-exact single-threaded beam search over an arbitrary sorted subset of
/// road house indexes `houses_sorted`.
pub fn solve_subset_beam(weights: &[u32], houses_sorted: &[usize], cfg: SubsetBeamConfig) -> Plan {
    let m = houses_sorted.len();
    if m == 0 {
        return Vec::new();
    }
    let mut class_w = [0u32; 10];
    class_w[0] = 2;
    for (k, cw) in class_w.iter_mut().enumerate().skip(1) {
        *cw = 5 * k as u32;
    }

    let mut road = Vec::with_capacity(m);
    let mut w = Vec::with_capacity(m);
    let mut prev = Vec::with_capacity(m + 1);
    let mut cur = [NONE; 10];
    prev.push(cur);
    let mut pre = Vec::with_capacity(m + 1);
    pre.push(0u64);
    let mut pos_span = Vec::with_capacity(m);

    for (j, &h) in houses_sorted.iter().enumerate() {
        let wt = weights[h];
        road.push(h as u32);
        w.push(wt);
        cur[class(wt)] = j as u32;
        prev.push(cur);
        pre.push(pre.last().unwrap() + u64::from(wt));
        let sp = if j == 0 {
            h as u64 + 1
        } else {
            (h - houses_sorted[j - 1]) as u64
        };
        pos_span.push(sp);
    }

    let total_w = *pre.last().unwrap();
    let prefer_exact_100 = cfg.prefer_exact_100 && total_w.is_multiple_of(u64::from(CAPACITY));
    let ctx = SubCtx { road, w, prev, pre, pos_span, class_w };

    let mut nodes: Vec<(u32, u32, u32)> = Vec::new();
    let mut flat: Vec<u32> = Vec::new();
    let mut beam = vec![SubState { t: m as u32, pend: Vec::new(), g: 0, node: NONE }];

    let mut exact_leaves: Vec<Vec<u32>> = Vec::new();
    let mut other_leaves: Vec<Vec<u32>> = Vec::new();
    let mut excluded: Vec<u32> = Vec::new();
    let mut picks: Vec<u32> = Vec::with_capacity(16);
    let mut coal_buf: Vec<u32> = Vec::with_capacity(12);
    let mut op_buf = [0u32; 10];

    while beam.iter().any(|s| s.top().is_some()) {
        let mut children: Vec<SubChild> = Vec::with_capacity(beam.len() * cfg.children.min(32));
        for (pi, st) in beam.iter().enumerate() {
            if st.top().is_none() {
                children.push(SubChild {
                    parent: pi as u32,
                    picks: Vec::new(),
                    t: 0,
                    pend: Vec::new(),
                    g: st.g,
                    score: st.g as f64,
                    tie: 0,
                });
                continue;
            }
            let op_cnt = st.distinct_openers(&ctx, cfg.openers.max(1), cfg.opener_window.max(1), &mut op_buf);
            for (oi, &opener) in op_buf[..op_cnt].iter().enumerate() {
                exact_leaves.clear();
                other_leaves.clear();
                excluded.clear();
                picks.clear();
                picks.push(opener);
                let (br, max_c) = if oi == 0 {
                    (cfg.branch, cfg.children)
                } else {
                    (cfg.branch.min(2), cfg.alt_children.max(4))
                };
                let open_w = ctx.w[opener as usize];
                if cfg.coal_bundles && prefer_exact_100 {
                    let rem_after_open = CAPACITY - open_w;
                    let bundles: &[(usize, usize)] = if open_w == 2 {
                        // Coal opener: must add 4 or 9 more coals for coal % 5 == 0.
                        &[(4, (max_c * 2 / 3).max(4)), (9, (max_c / 3).max(2))]
                    } else {
                        // Non-coal opener: explicitly try 0, 5, and 10 farthest coals!
                        &[
                            (0, (max_c / 2).max(4)),
                            (5, (max_c / 2).max(4)),
                            (10, (max_c / 4).max(2)),
                        ]
                    };
                    for &(extra_c, budget) in bundles {
                        let cw = 2 * extra_c as u32;
                        if cw > rem_after_open {
                            continue;
                        }
                        if !farthest_coals(&ctx, st.t, &st.pend, opener, extra_c, &mut coal_buf) {
                            continue;
                        }
                        picks.truncate(1);
                        picks.extend_from_slice(&coal_buf);
                        excluded.clear();
                        let cap_target = exact_leaves.len() + budget;
                        sub_dfs_noncoal(
                            &ctx,
                            st,
                            opener,
                            br,
                            cap_target,
                            &mut picks,
                            &mut excluded,
                            rem_after_open - cw,
                            &mut exact_leaves,
                        );
                    }
                    picks.truncate(1);
                    excluded.clear();
                }
                if exact_leaves.is_empty() {
                    sub_dfs(
                        &ctx,
                        st,
                        opener,
                        br,
                        max_c,
                        &mut picks,
                        &mut excluded,
                        CAPACITY - open_w,
                        &mut exact_leaves,
                        &mut other_leaves,
                        prefer_exact_100,
                    );
                }
                let trip_g = st.g + LOAD_MINUTES + u64::from(ctx.road[opener as usize]) + 1;
                let use_exact_only = prefer_exact_100 && !exact_leaves.is_empty();
                let iter_a = exact_leaves.drain(..);
                for trip in iter_a {
                    let (t, pend) = sub_apply(st.t, &st.pend, &trip);
                    children.push(SubChild {
                        parent: pi as u32,
                        picks: trip,
                        t,
                        pend,
                        g: trip_g,
                        score: 0.0,
                        tie: 0,
                    });
                }
                if !use_exact_only {
                    for trip in other_leaves.drain(..) {
                        let (t, pend) = sub_apply(st.t, &st.pend, &trip);
                        children.push(SubChild {
                            parent: pi as u32,
                            picks: trip,
                            t,
                            pend,
                            g: trip_g,
                            score: 0.0,
                            tie: 0,
                        });
                    }
                } else {
                    other_leaves.clear();
                }
            }
        }

        children.sort_unstable_by(|a, b| {
            a.t.cmp(&b.t)
                .then_with(|| a.pend.cmp(&b.pend))
                .then_with(|| a.g.cmp(&b.g))
                .then_with(|| a.parent.cmp(&b.parent))
        });
        children.dedup_by(|b, a| a.t == b.t && a.pend == b.pend);

        if children.len() > cfg.width {
            let l = children.iter().map(|c| c.t).min().unwrap();
            let use_bias = cfg.coal_bias != 0.0 || cfg.mod5_bias != 0.0 || cfg.heavy_bias != 0.0;
            for c in &mut children {
                let h = sub_fluid_heuristic(&ctx, c.t, &c.pend, l);
                let jit = if cfg.jitter > 0.0 {
                    cfg.jitter * state_jitter(cfg.seed, c.t, &c.pend)
                } else {
                    0.0
                };
                let bias = if use_bias {
                    let mut coals = 0usize;
                    let mut heavies = 0usize;
                    for &p in &c.pend {
                        let wp = ctx.w[p as usize];
                        if wp == 2 {
                            coals += 1;
                        } else if wp >= 35 {
                            heavies += 1;
                        }
                    }
                    let mod5 = (coals % 5).min(5 - (coals % 5));
                    cfg.coal_bias * (coals as f64)
                        + cfg.mod5_bias * (mod5 as f64)
                        + cfg.heavy_bias * (heavies as f64)
                } else {
                    0.0
                };
                c.score = c.g as f64 + h + jit + bias;
                c.tie = tie_metric(&ctx, &c.pend, cfg.tie_break);
            }
            let coal_mod5 = cfg.tie_break == TieBreak::CoalMod5;
            children.sort_unstable_by(|a, b| {
                a.score
                    .total_cmp(&b.score)
                    .then_with(|| a.tie.cmp(&b.tie))
                    .then_with(|| {
                        if coal_mod5 {
                            b.g.cmp(&a.g).then_with(|| b.t.cmp(&a.t))
                        } else {
                            b.t.cmp(&a.t).then_with(|| b.g.cmp(&a.g))
                        }
                    })
                    .then_with(|| a.pend.cmp(&b.pend))
            });
            children.truncate(cfg.width);
        }

        beam = children
            .into_iter()
            .map(|c| {
                if c.picks.is_empty() {
                    return beam[c.parent as usize].clone();
                }
                let start = flat.len() as u32;
                flat.extend_from_slice(&c.picks);
                nodes.push((beam[c.parent as usize].node, start, c.picks.len() as u32));
                SubState { t: c.t, pend: c.pend, g: c.g, node: (nodes.len() - 1) as u32 }
            })
            .collect();
    }

    let best = beam.iter().min_by_key(|s| s.g).unwrap();
    let mut plan = Plan::new();
    let mut node = best.node;
    while node != NONE {
        let (parent, start, len) = nodes[node as usize];
        let mut trip: Vec<usize> = flat[start as usize..(start + len) as usize]
            .iter()
            .map(|&local| ctx.road[local as usize] as usize)
            .collect();
        trip.sort_unstable_by(|a, b| b.cmp(a));
        plan.push(trip);
        node = parent;
    }
    plan.sort_unstable_by_key(|t| t[0]);
    plan
}

fn fluid_lb_subset(weights: &[u32], houses_sorted: &[usize]) -> u64 {
    let m = houses_sorted.len();
    if m == 0 {
        return 0;
    }
    let mut suf = vec![0u64; m];
    let mut acc = 0u64;
    for k in (0..m).rev() {
        acc += u64::from(weights[houses_sorted[k]]);
        suf[k] = acc;
    }
    let cap = u64::from(CAPACITY);
    let mut dist = 0u64;
    for k in 0..m {
        let step = if k == 0 {
            houses_sorted[0] as u64 + 1
        } else {
            (houses_sorted[k] - houses_sorted[k - 1]) as u64
        };
        dist += step * suf[k].div_ceil(cap);
    }
    LOAD_MINUTES * suf[0].div_ceil(cap) + dist
}

fn variant_configs(
    preset: VariantPreset,
    w: usize,
    seed: u64,
    n_variants: usize,
) -> Vec<SubsetBeamConfig> {
    let mk = |branch, children, openers, opener_window, alt_children, tie_break, jitter, s, prefer_exact_100, coal_bundles, coal_bias, mod5_bias, heavy_bias| {
        SubsetBeamConfig {
            width: w,
            branch,
            children,
            openers,
            opener_window,
            alt_children,
            tie_break,
            jitter,
            seed: s,
            prefer_exact_100,
            coal_bundles,
            coal_bias,
            mod5_bias,
            heavy_bias,
        }
    };
    let all: Vec<SubsetBeamConfig> = match preset {
        VariantPreset::Default => vec![
            mk(3, 32, 3, 6, 16, TieBreak::PendLen, 0.0, seed, true, false, 0.0, 0.0, 0.0),
            mk(3, 32, 4, 10, 16, TieBreak::PendLen, 0.0, seed.wrapping_add(1), true, false, 0.0, 0.0, 0.0),
            mk(4, 48, 3, 8, 20, TieBreak::CoalFirst, 0.0, seed.wrapping_add(2), true, false, 0.0, 0.0, 0.0),
            mk(3, 32, 2, 5, 16, TieBreak::HeavyFirst, 0.0, seed.wrapping_add(3), false, false, 0.0, 0.0, 0.0),
            mk(3, 32, 3, 8, 16, TieBreak::PendLen, 0.35, seed.wrapping_mul(6364136223846793005).wrapping_add(11), true, false, 0.0, 0.0, 0.0),
            mk(3, 32, 4, 9, 16, TieBreak::CoalFirst, 0.65, seed.wrapping_mul(2862933555777941757).wrapping_add(29), true, false, 0.0, 0.0, 0.0),
        ],
        VariantPreset::Deep => vec![
            // V0: Exact 5-coal-bundle super-item + CoalMod5 tie-break (4 openers, window 10)
            mk(3, 32, 4, 10, 16, TieBreak::CoalMod5, 0.0, seed, true, true, 0.0, 0.0, 0.0),
            // V1: Exact 5-coal-bundle + PendLen tie-break (4 openers, window 10)
            mk(3, 32, 4, 10, 16, TieBreak::PendLen, 0.0, seed.wrapping_add(1), true, true, 0.0, 0.0, 0.0),
            // V2: Exact 5-coal-bundle + CoalMod5 (5 openers, window 12)
            mk(3, 36, 5, 12, 18, TieBreak::CoalMod5, 0.0, seed.wrapping_add(2), true, true, 0.0, 0.0, 0.0),
            // V3: Exact 5-coal-bundle + CoalMod5 (5 openers, deep window 16)
            mk(3, 36, 5, 16, 20, TieBreak::CoalMod5, 0.0, seed.wrapping_add(3), true, true, 0.0, 0.0, 0.0),
            // V4: Exact 5-coal-bundle + wide fanout (branch=4, children=48, 4 openers, window 12)
            mk(4, 48, 4, 12, 20, TieBreak::CoalMod5, 0.0, seed.wrapping_add(4), true, true, 0.0, 0.0, 0.0),
            // V5: Exact 5-coal-bundle + PendLen + wide fanout (5 openers, window 14)
            mk(4, 48, 5, 14, 20, TieBreak::PendLen, 0.0, seed.wrapping_add(5), true, true, 0.0, 0.0, 0.0),
            // V6: Jittered 5-coal-bundle + CoalMod5 (4/10)
            mk(3, 32, 4, 10, 16, TieBreak::CoalMod5, 0.35, seed.wrapping_mul(6364136223846793005).wrapping_add(11), true, true, 0.0, 0.0, 0.0),
            // V7: Ticket 12 champion control (non-bundled 4/10 PendLen)
            mk(3, 32, 4, 10, 16, TieBreak::PendLen, 0.0, seed.wrapping_add(7), true, false, 0.0, 0.0, 0.0),
        ],
        VariantPreset::Biased => vec![
            // V0: Mild eager coal flush (+0.6 min per coal in pend)
            mk(3, 32, 4, 10, 16, TieBreak::CoalMod5, 0.0, seed, true, true, 0.6, 0.0, 0.0),
            // V1: Strong eager coal flush (+1.8 min per coal in pend)
            mk(3, 32, 4, 10, 16, TieBreak::CoalMod5, 0.0, seed.wrapping_add(1), true, true, 1.8, 0.0, 0.0),
            // V2: Mild patient coal hold (-0.6 min per coal in pend)
            mk(3, 32, 4, 10, 16, TieBreak::CoalMod5, 0.0, seed.wrapping_add(2), true, true, -0.6, 0.0, 0.0),
            // V3: Strong patient coal hold (-1.5 min per coal in pend)
            mk(3, 32, 4, 10, 16, TieBreak::CoalMod5, 0.0, seed.wrapping_add(3), true, true, -1.5, 0.0, 0.0),
            // V4: Strong mod-5 barrier alignment (+2.5 min per |coal%5|)
            mk(3, 32, 4, 12, 16, TieBreak::CoalMod5, 0.0, seed.wrapping_add(4), true, true, 0.0, 2.5, 0.0),
            // V5: Heavy-clear phase bias (+1.2 min per heavy >= 35 lb in pend)
            mk(3, 32, 4, 12, 16, TieBreak::CoalMod5, 0.0, seed.wrapping_add(5), true, true, 0.0, 0.0, 1.2),
            // V6: High-temperature barrier-crossing jitter (±2.5 min)
            mk(3, 32, 4, 10, 16, TieBreak::CoalMod5, 2.5, seed.wrapping_mul(6364136223846793005).wrapping_add(41), true, true, 0.0, 0.0, 0.0),
            // V7: Deep-opener eager coal (5 openers, window 16, +1.0 coal_bias)
            mk(3, 36, 5, 16, 20, TieBreak::CoalMod5, 0.0, seed.wrapping_add(7), true, true, 1.0, 0.0, 0.0),
        ],
    };
    let take = n_variants.clamp(1, all.len());
    all.into_iter().take(take).collect()
}

/// Run serial `straddle_lns` on a contiguous road block `[lo_road..=hi_road]`
/// by shifting indices down to `0..=(hi_road - lo_road)`.
fn polish_block_straddle(
    weights: &[u32],
    plan: Plan,
    lo_road: usize,
    hi_road: usize,
    max_trips: usize,
    node_limit: u64,
) -> Plan {
    let sub_w = &weights[lo_road..=hi_road];
    let shifted: Plan = plan
        .into_iter()
        .map(|tr| tr.into_iter().map(|h| h - lo_road).collect())
        .collect();
    let scfg = StraddleLnsConfig {
        mode: NeighborhoodMode::All,
        max_trips,
        min_excess: 1,
        min_span: 25,
        node_limit,
        passes: 2,
        donors: 0,
        seed: 0,
    };
    let (pol_shifted, _) = improve_straddle_lns_serial(sub_w, &shifted, scfg);
    pol_shifted
        .into_iter()
        .map(|tr| tr.into_iter().map(|h| h + lo_road).collect())
        .collect()
}

/// Ruin & recreate a single stretch of trips with diverse multi-opener beams +
/// immediate local `repack_windows` (and optional in-block `straddle_lns`) polish.
/// Returns `Some((new_trips, saved, winner_variant))` only when strictly cheaper
/// than the incumbent stretch.
fn recreate_stretch(
    weights: &[u32],
    trips: &[Vec<usize>],
    cfg: &BeamLnsConfig,
    pass_seed: u64,
) -> Option<(Plan, u64, usize)> {
    let mut houses: Vec<usize> = trips.iter().flat_map(|t| t.iter().copied()).collect();
    houses.sort_unstable();
    let before: u64 = trips.iter().map(|t| trip_cost(t)).sum();
    let flb = fluid_lb_subset(weights, &houses);
    if before.saturating_sub(flb) < cfg.min_stretch_gap {
        return None;
    }

    let lo_road = houses[0];
    let hi_road = *houses.last().unwrap();
    let is_contiguous = hi_road - lo_road + 1 == houses.len();

    let variants = variant_configs(cfg.preset, cfg.beam_width, pass_seed, cfg.variants);
    // Two-stage polish: fast 8,12 polish on all variants, then deep polish
    // (16, 20, 24 + optional straddle_lns) on the top 3 Stage-1 survivors close to `before`.
    let fast_sizes: Vec<usize> = cfg.polish_windows.iter().copied().filter(|&k| k <= 12).collect();
    let deep_sizes: Vec<usize> = cfg.polish_windows.iter().copied().filter(|&k| k > 12).collect();
    let fast_opts = WindowOptions {
        sizes: fast_sizes,
        node_limit: cfg.polish_nodes.min(30_000),
        threads: 1,
        verbose: false,
    };
    let deep_opts = WindowOptions {
        sizes: deep_sizes,
        node_limit: cfg.polish_nodes,
        threads: 1,
        verbose: false,
    };

    let mut stage1: Vec<(u64, usize, Plan)> = Vec::with_capacity(variants.len());
    for (vi, vcfg) in variants.into_iter().enumerate() {
        let candidate = solve_subset_beam(weights, &houses, vcfg);
        let (polished, _, _) = if fast_opts.sizes.is_empty() {
            (candidate, 0, 0)
        } else {
            repack_windows(weights, candidate, &fast_opts)
        };
        let c: u64 = polished.iter().map(|t| trip_cost(t)).sum();
        stage1.push((c, vi, polished));
        if c == flb {
            break;
        }
    }
    stage1.sort_unstable_by_key(|&(c, vi, _)| (c, vi));

    let mut best_cost = before;
    let mut best_plan: Option<Plan> = None;
    let mut best_vi = 0usize;
    let mut pool_for_xover: Vec<Plan> = Vec::with_capacity(stage1.len() + 1);
    pool_for_xover.push(trips.to_vec());

    let (deep_k, deep_margin) = if cfg.preset == VariantPreset::Biased {
        (4usize, 60u64)
    } else {
        (3usize, 40u64)
    };
    for (idx, (c1, vi, plan1)) in stage1.into_iter().enumerate() {
        let mut final_plan = plan1;
        let mut final_cost = c1;
        // Deep window polish on top survivors within margin of incumbent.
        if !deep_opts.sizes.is_empty() && idx < deep_k && c1 <= best_cost + deep_margin {
            let (polished2, _, _) = repack_windows(weights, final_plan, &deep_opts);
            let c2: u64 = polished2.iter().map(|t| trip_cost(t)).sum();
            final_plan = polished2;
            final_cost = c2;
        }
        // Optional in-block straddle_lns polish on close survivors before comparing / crossing.
        if cfg.polish_straddle_trips > 0
            && is_contiguous
            && idx < deep_k
            && final_cost <= best_cost + 20
            && final_cost > flb
        {
            final_plan = polish_block_straddle(
                weights,
                final_plan,
                lo_road,
                hi_road,
                cfg.polish_straddle_trips,
                cfg.polish_straddle_nodes,
            );
            final_cost = final_plan.iter().map(|t| trip_cost(t)).sum();
        }
        if final_cost < best_cost {
            best_cost = final_cost;
            best_plan = Some(final_plan.clone());
            best_vi = vi;
            if best_cost == flb {
                break;
            }
        }
        pool_for_xover.push(final_plan);
    }

    // In-block exact clean-cut crossover across incumbent + all recreated variants!
    // Only valid when the block is a contiguous road interval `[a..b)` (zero-straddle block).
    if best_cost > flb && is_contiguous && pool_for_xover.len() >= 2 {
        let sub_w = &weights[lo_road..=hi_road];
        let shifted: Vec<Plan> = pool_for_xover
            .iter()
            .map(|pl| {
                pl.iter()
                    .map(|tr| tr.iter().map(|&h| h - lo_road).collect())
                    .collect()
            })
            .collect();
        let (x_shifted, x_stats) = crossover_plans(sub_w, &shifted);
        // Convert shifted score back to full-road score: each trip shifts by +lo_road.
        let x_plan: Plan = x_shifted
            .into_iter()
            .map(|tr| tr.into_iter().map(|h| h + lo_road).collect())
            .collect();
        let x_cost: u64 = x_plan.iter().map(|t| trip_cost(t)).sum();
        if x_cost < best_cost && x_stats.switches > 0 {
            // Polish the stitched crossover boundary with windows + optional straddle_lns!
            let (mut x_pol, _, _) = if !cfg.polish_windows.is_empty() {
                repack_windows(
                    weights,
                    x_plan,
                    &WindowOptions {
                        sizes: cfg.polish_windows.clone(),
                        node_limit: cfg.polish_nodes.min(150_000),
                        threads: 1,
                        verbose: false,
                    },
                )
            } else {
                (x_plan, 0, 0)
            };
            if cfg.polish_straddle_trips > 0 {
                x_pol = polish_block_straddle(
                    weights,
                    x_pol,
                    lo_road,
                    hi_road,
                    cfg.polish_straddle_trips,
                    cfg.polish_straddle_nodes,
                );
            }
            let xc2: u64 = x_pol.iter().map(|t| trip_cost(t)).sum();
            if xc2 < best_cost {
                best_cost = xc2;
                best_plan = Some(x_pol);
            }
        }
    }

    best_plan.map(|p| (p, before - best_cost, best_vi))
}

/// Find exact zero-straddle block trip-ranges `[lo..hi)` in `cur` (sorted by `i_max`).
fn find_zero_straddle_blocks(cur: &Plan) -> Vec<(usize, usize)> {
    let m = cur.len();
    if m == 0 {
        return Vec::new();
    }
    // Since `cur` is sorted ascending by `i_max`:
    // A cut between trip `i-1` and trip `i` is zero-straddle iff
    // `max_{j < i} i_max(j) < min_{j >= i} i_min(j)`!
    let mut suf_min = vec![usize::MAX; m + 1];
    for i in (0..m).rev() {
        let lo = *cur[i].iter().min().unwrap();
        suf_min[i] = suf_min[i + 1].min(lo);
    }
    let mut blocks = Vec::new();
    let mut start = 0usize;
    let mut pref_max = 0usize;
    for i in 0..m {
        pref_max = pref_max.max(trip_max(&cur[i]));
        if i + 1 == m || pref_max < suf_min[i + 1] {
            blocks.push((start, i + 1));
            start = i + 1;
        }
    }
    blocks
}

/// Run parallel Beam-in-LNS sweeps over a valid plan.
/// Returns a valid plan (ADR-0001: descending within trips, farthest trip last)
/// that never scores worse than its input.
pub fn improve_beam_lns(
    weights: &[u32],
    plan: &Plan,
    cfg: &BeamLnsConfig,
) -> (Plan, BeamLnsStats) {
    let mut cur = plan.clone();
    for t in &mut cur {
        t.sort_unstable_by(|a, b| b.cmp(a));
    }
    cur.sort_unstable_by_key(|t| t[0]);

    let max_v = match cfg.preset {
        VariantPreset::Default => 6,
        VariantPreset::Deep | VariantPreset::Biased => 8,
    };
    let mut stats = BeamLnsStats {
        wins_by_variant: vec![0; cfg.variants.clamp(1, max_v)],
        ..Default::default()
    };
    let mut dead_keys: HashSet<Vec<usize>> = HashSet::new();
    let s = cfg.stretch_trips.max(4);

    for pass in 0..cfg.passes {
        let pass_start_saved = stats.minutes_saved;
        let round_kinds: Vec<usize> = if cfg.zero_straddle_blocks {
            if cfg.pairs_only {
                vec![1, 2]
            } else if cfg.merge_pairs {
                vec![0, 1, 2]
            } else {
                vec![0]
            }
        } else {
            vec![0, s / 2]
        };

        for (oi, &offset) in round_kinds.iter().enumerate() {
            let m = cur.len();
            if m < 4 {
                break;
            }
            let ranges: Vec<(usize, usize)> = if cfg.zero_straddle_blocks {
                let blocks = find_zero_straddle_blocks(&cur);
                if offset == 0 {
                    blocks
                        .into_iter()
                        .filter(|&(lo, hi)| {
                            let nt = hi - lo;
                            nt >= cfg.min_block_trips && nt <= cfg.max_block_trips
                        })
                        .collect()
                } else {
                    // Merge disjoint adjacent block pairs (parity offset 1 => (0,1),(2,3)...; offset 2 => (1,2),(3,4)...).
                    let start_b = offset - 1;
                    let mut pairs = Vec::new();
                    let mut bi = start_b;
                    while bi + 1 < blocks.len() {
                        let lo = blocks[bi].0;
                        let hi = blocks[bi + 1].1;
                        let nt = hi - lo;
                        if nt >= cfg.min_block_trips && nt <= cfg.max_block_trips {
                            pairs.push((lo, hi));
                        }
                        bi += 2;
                    }
                    pairs
                }
            } else {
                let mut r = Vec::new();
                let mut pos = offset.min(m);
                while pos < m {
                    let end = (pos + s).min(m);
                    if end - pos >= 4 {
                        r.push((pos, end));
                    }
                    if end == m {
                        break;
                    }
                    pos = end;
                }
                r
            };

            let mut active: Vec<(usize, usize, Vec<usize>, u64)> = ranges
                .into_iter()
                .filter_map(|(lo, hi)| {
                    let mut hkey: Vec<usize> =
                        cur[lo..hi].iter().flat_map(|t| t.iter().copied()).collect();
                    hkey.sort_unstable();
                    if dead_keys.contains(&hkey) {
                        None
                    } else {
                        let before: u64 = cur[lo..hi].iter().map(|t| trip_cost(t)).sum();
                        let gap = before.saturating_sub(fluid_lb_subset(weights, &hkey));
                        if gap < cfg.min_stretch_gap {
                            None
                        } else {
                            Some((lo, hi, hkey, gap))
                        }
                    }
                })
                .collect();

            if active.is_empty() {
                continue;
            }

            // Priority / LPT ordering: largest gap (or largest block) first for
            // `--top N` selection and optimal multi-core load balancing.
            if cfg.top_blocks > 0 {
                active.sort_unstable_by_key(|&(lo, hi, _, gap)| {
                    std::cmp::Reverse((gap, hi - lo))
                });
                active.truncate(cfg.top_blocks);
            } else {
                active.sort_unstable_by_key(|&(lo, hi, _, gap)| {
                    std::cmp::Reverse((hi - lo, gap))
                });
            }

            let pass_seed = cfg
                .seed
                .wrapping_add((pass as u64) * 1009 + (oi as u64) * 137);

            let done_cnt = AtomicUsize::new(0);
            let total_cnt = active.len();
            let report_every = if total_cnt <= 200 { 20 } else if total_cnt <= 600 { 50 } else { 150 };
            let verbose = cfg.verbose;

            let outcomes: Vec<Option<(Plan, u64, usize)>> = active
                .par_iter()
                .map(|(lo, hi, _, _)| {
                    let res = recreate_stretch(weights, &cur[*lo..*hi], cfg, pass_seed ^ (*lo as u64));
                    if verbose {
                        let d = done_cnt.fetch_add(1, Ordering::Relaxed) + 1;
                        if d.is_multiple_of(report_every) || d == total_cnt {
                            eprintln!("    pass {pass} offset {offset}: {d}/{total_cnt} stretches done");
                        }
                    }
                    res
                })
                .collect();

            stats.stretches_tried += active.len();

            let mut any_changed = false;
            let mut remove_mask = vec![false; m];
            let mut added: Plan = Vec::new();
            let mut round_saved = 0u64;
            let mut round_wins = 0usize;

            for ((lo, hi, hkey, _), out) in active.into_iter().zip(outcomes) {
                if let Some((new_trips, saved, vi)) = out {
                    any_changed = true;
                    round_saved += saved;
                    round_wins += 1;
                    stats.stretches_improved += 1;
                    stats.minutes_saved += saved;
                    if vi < stats.wins_by_variant.len() {
                        stats.wins_by_variant[vi] += 1;
                    }
                    for r in &mut remove_mask[lo..hi] {
                        *r = true;
                    }
                    added.extend(new_trips);
                } else {
                    dead_keys.insert(hkey);
                }
            }

            if any_changed {
                let mut next: Plan = cur
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| !remove_mask[*i])
                    .map(|(_, t)| t)
                    .collect();
                next.extend(added);
                for t in &mut next {
                    t.sort_unstable_by(|a, b| b.cmp(a));
                }
                next.sort_unstable_by_key(|t| t[0]);
                cur = next;
            }

            if cfg.verbose {
                let cur_score: u64 = cur.iter().map(|t| trip_cost(t)).sum();
                eprintln!(
                    "  pass {pass} offset {offset}: saved {round_saved} in {round_wins} stretches, total now {cur_score}"
                );
            }
        }

        if stats.minutes_saved == pass_start_saved {
            break;
        }
    }

    for t in &mut cur {
        t.sort_unstable_by(|a, b| b.cmp(a));
    }
    cur.sort_unstable_by_key(|t| t[0]);
    (cur, stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{lower_bound, score, validate};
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
    fn subset_beam_valid_and_at_least_lb_on_gapped_subsets() {
        let mut rng = Lcg(101);
        let cfg = SubsetBeamConfig {
            width: 16,
            branch: 3,
            children: 16,
            openers: 3,
            opener_window: 8,
            alt_children: 8,
            tie_break: TieBreak::CoalFirst,
            jitter: 0.25,
            seed: 7,
            prefer_exact_100: true,
            coal_bundles: true,
            coal_bias: 0.6,
            mod5_bias: 0.5,
            heavy_bias: 0.0,
        };
        for _ in 0..80 {
            let len = 40 + (rng.next() % 180) as usize;
            let w = parse(&random_manifest(&mut rng, len)).unwrap();
            // Pick a gapped subset of ~70% of the houses.
            let subset: Vec<usize> = (0..len).filter(|_| (rng.next() % 10) < 7).collect();
            let sub_plan = solve_subset_beam(&w, &subset, cfg);
            let mut seen: Vec<usize> = sub_plan.iter().flatten().copied().collect();
            seen.sort_unstable();
            assert_eq!(seen, subset);
            for t in &sub_plan {
                let load: u32 = t.iter().map(|&h| w[h]).sum();
                assert!(load <= CAPACITY);
                assert!(t.windows(2).all(|p| p[0] > p[1]));
            }
            let cost: u64 = sub_plan.iter().map(|t| trip_cost(t)).sum();
            assert!(cost >= fluid_lb_subset(&w, &subset));
        }
    }

    #[test]
    fn beam_lns_non_regression_and_strict_savings_on_random_manifests() {
        let mut rng = Lcg(202);
        let cfg = BeamLnsConfig {
            stretch_trips: 24,
            beam_width: 24,
            variants: 4,
            polish_windows: vec![8, 12],
            polish_nodes: 20_000,
            passes: 1,
            min_stretch_gap: 1,
            seed: 13,
            verbose: false,
            ..Default::default()
        };
        let mut total_saved = 0u64;
        for _ in 0..50 {
            let len = 80 + (rng.next() % 220) as usize;
            let s = random_manifest(&mut rng, len);
            let w = parse(&s).unwrap();
            let base = solve_with(&w, Fill::Exact);
            let before = score(&base);
            let (after_plan, stats) = improve_beam_lns(&w, &base, &cfg);
            validate(&w, &after_plan).unwrap_or_else(|e| panic!("{s}: {e}"));
            let after = score(&after_plan);
            assert!(after <= before);
            assert!(after >= lower_bound(&w));
            assert_eq!(before - after, stats.minutes_saved);
            assert_eq!(trip_max(after_plan.last().unwrap()), w.len() - 1);
            for t in &after_plan {
                assert!(t.windows(2).all(|p| p[0] > p[1]));
            }
            total_saved += stats.minutes_saved;
        }
        assert!(total_saved > 0);
    }

    #[test]
    fn deep_preset_with_straddle_polish_and_pairs_only_is_valid() {
        let mut rng = Lcg(303);
        let cfg = BeamLnsConfig {
            beam_width: 24,
            variants: 8,
            preset: VariantPreset::Deep,
            polish_windows: vec![8, 12],
            polish_nodes: 20_000,
            polish_straddle_trips: 12,
            polish_straddle_nodes: 30_000,
            passes: 1,
            min_stretch_gap: 1,
            zero_straddle_blocks: true,
            min_block_trips: 4,
            max_block_trips: 80,
            pairs_only: true,
            top_blocks: 10,
            seed: 77,
            verbose: false,
            ..Default::default()
        };
        let mut total_saved = 0u64;
        for _ in 0..20 {
            let len = 140 + (rng.next() % 180) as usize;
            let s = random_manifest(&mut rng, len);
            let w = parse(&s).unwrap();
            let base = solve_with(&w, Fill::Exact);
            let before = score(&base);
            let (after_plan, stats) = improve_beam_lns(&w, &base, &cfg);
            validate(&w, &after_plan).unwrap_or_else(|e| panic!("{s}: {e}"));
            let after = score(&after_plan);
            assert!(after <= before);
            assert!(after >= lower_bound(&w));
            assert_eq!(before - after, stats.minutes_saved);
            assert_eq!(stats.wins_by_variant.len(), 8);
            total_saved += stats.minutes_saved;
        }
        assert!(total_saved > 0);
    }

    #[test]
    fn biased_preset_is_valid_and_non_regressing() {
        let mut rng = Lcg(404);
        let cfg = BeamLnsConfig {
            beam_width: 24,
            variants: 8,
            preset: VariantPreset::Biased,
            polish_windows: vec![8, 12],
            polish_nodes: 20_000,
            polish_straddle_trips: 12,
            polish_straddle_nodes: 20_000,
            passes: 1,
            min_stretch_gap: 1,
            zero_straddle_blocks: true,
            min_block_trips: 8,
            max_block_trips: 80,
            seed: 99,
            verbose: false,
            ..Default::default()
        };
        let mut total_saved = 0u64;
        for _ in 0..15 {
            let len = 140 + (rng.next() % 180) as usize;
            let s = random_manifest(&mut rng, len);
            let w = parse(&s).unwrap();
            let base = solve_with(&w, Fill::Exact);
            let before = score(&base);
            let (after_plan, stats) = improve_beam_lns(&w, &base, &cfg);
            validate(&w, &after_plan).unwrap_or_else(|e| panic!("{s}: {e}"));
            let after = score(&after_plan);
            assert!(after <= before);
            assert!(after >= lower_bound(&w));
            assert_eq!(before - after, stats.minutes_saved);
            assert_eq!(stats.wins_by_variant.len(), 8);
            total_saved += stats.minutes_saved;
        }
        assert!(total_saved > 0);
    }
}
