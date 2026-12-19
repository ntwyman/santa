//! Parallel distinct-weight multi-opener & wide beam search (Tickets 09 & 11).
//!
//! Extends `src/beam.rs` without modifying it:
//! - Uses 10-core `rayon` parallelism for per-trip state expansion and scoring.
//! - Supports distinct-weight multi-opener branching (`openers >= 2`), picking
//!   the farthest remaining house of up to `openers` distinct weight classes
//!   within the top `opener_window` remaining houses (avoiding dominated
//!   same-weight skips and duplicate trip generation).
//! - Uses stack-allocated option arrays in DFS, zero-clone sort+dedup, compact
//!   `Vec<u32>` pending lists, and O(`pend.len()`) fluid-LB scoring so wide
//!   beams (`width = 256..512`) run fast on 300k houses.
//! - Keeps optional frontier health penalties and short greedy rollouts for
//!   experimentation / ablation.

use rayon::prelude::*;

use crate::Plan;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BalancedBeamConfig {
    /// States kept per trip count.
    pub width: usize,
    /// Alternatives considered at each pick within a trip.
    pub branch: usize,
    /// Maximum candidate trips generated per state for the primary opener.
    pub children: usize,
    /// Legacy alias: when true and `openers <= 1`, behaves as `openers = 2`.
    pub allow_skip_opener: bool,
    /// Number of distinct-weight candidate openers considered per state (1 = farthest only).
    pub openers: usize,
    /// How many farthest remaining houses to scan when selecting distinct-weight openers.
    pub opener_window: usize,
    /// Maximum candidate trips generated per alternate opener (0 = `children / 2`).
    pub alt_children: usize,
    /// Penalty weight per unit of pending-house lag above frontier `t`.
    pub lag_weight: f64,
    /// Penalty weight on coal shortage / coal-mod-5 misalignment in `pend` + local band.
    pub coal_skew_weight: f64,
    /// Penalty weight on heavy (35/40/45) vs small filler (2/5/10) skew in `pend`.
    pub heavy_skew_weight: f64,
    /// Number of greedy exact-fill rollout trips used to re-rank top candidates (0 = off).
    pub rollout_trips: usize,
    /// How many top analytic candidates get rollout evaluation (0 = 3 * width).
    pub rollout_top: usize,
    /// When true (for `opener >= 600`, with automatic fallback if empty), branch
    /// explicitly over atomic 0/5/10 farthest-coal bundles (or 4/9 extra coals
    /// for a coal opener) + pure mod-5 non-coal exact-100 DFS.
    pub coal_bundles: bool,
    /// When true, break `g + h` ties by unserved coal in `pend` (`coals*16 + (coals%5)*8`)
    /// then `Reverse(g)` before `Reverse(t)`, preventing deep-reaching 5-coal bundles
    /// from being evicted by `pend.len()` / `Reverse(t)`.
    pub coal_mod5: bool,
}

impl Default for BalancedBeamConfig {
    fn default() -> Self {
        Self {
            width: 64,
            branch: 3,
            children: 32,
            allow_skip_opener: false,
            openers: 1,
            opener_window: 12,
            alt_children: 0,
            lag_weight: 0.0,
            coal_skew_weight: 0.0,
            heavy_skew_weight: 0.0,
            rollout_trips: 0,
            rollout_top: 0,
            coal_bundles: false,
            coal_mod5: false,
        }
    }
}

impl BalancedBeamConfig {
    #[inline]
    fn effective_openers(&self) -> usize {
        if self.openers >= 2 {
            self.openers
        } else if self.allow_skip_opener {
            2
        } else {
            1
        }
    }

    #[inline]
    fn effective_alt_children(&self) -> usize {
        if self.alt_children > 0 {
            self.alt_children
        } else {
            (self.children / 2).max(4)
        }
    }
}

const NONE: u32 = u32::MAX;

#[inline]
fn class(w: u32) -> usize {
    if w == 2 { 0 } else { (w / 5) as usize }
}

struct Ctx<'a> {
    w: &'a [u32],
    prev: Vec<[u32; 10]>,
    pre: Vec<u64>,
    cnt: Vec<[u32; 10]>,
    class_w: [u32; 10],
}

#[derive(Clone)]
struct State {
    t: u32,
    pend: Vec<u32>,
    g: u64,
    node: u32,
}

impl State {
    #[inline]
    fn top(&self) -> Option<u32> {
        self.pend.first().copied().or(self.t.checked_sub(1))
    }

    /// Collect up to `max_openers` farthest remaining houses with **distinct**
    /// weight classes within `window` **road positions** of `self.top()`.
    /// Enforcing road distance `top - p <= window` guarantees no far house in
    /// `pend` can ever be stranded indefinitely behind the frontier.
    fn distinct_openers(
        &self,
        w: &[u32],
        max_openers: usize,
        window: usize,
        out: &mut [u32; 10],
    ) -> usize {
        let Some(top) = self.top() else {
            return 0;
        };
        let min_pos = top.saturating_sub(window as u32);
        let mut count = 0usize;
        let mut seen_mask = 0u16;
        let limit = max_openers.min(10);

        for &p in &self.pend {
            if p < min_pos || count >= limit {
                break;
            }
            let bit = 1u16 << class(w[p as usize]);
            if (seen_mask & bit) == 0 {
                seen_mask |= bit;
                out[count] = p;
                count += 1;
            }
        }
        let mut x = self.t;
        while x > min_pos && count < limit {
            x -= 1;
            let bit = 1u16 << class(w[x as usize]);
            if (seen_mask & bit) == 0 {
                seen_mask |= bit;
                out[count] = x;
                count += 1;
            }
        }
        count
    }
}

struct Child {
    parent: u32,
    picks: Vec<u32>,
    t: u32,
    pend: Vec<u32>,
    g: u64,
    score: f64,
    tie: u32,
}

/// Fill stack-allocated `opts` with up to 10 candidate next houses `<= max_idx`
/// (one per weight class, farthest first), applying the exact-fill rule.
#[inline]
#[allow(clippy::too_many_arguments)]
fn options(
    ctx: &Ctx,
    t: u32,
    pend: &[u32],
    max_idx: u32,
    picks: &[u32],
    excluded: &[u32],
    cap: u32,
    out: &mut [(u32, u32); 10],
) -> usize {
    let mut found = [NONE; 10];
    for &p in pend {
        if p > max_idx {
            continue;
        }
        let c = class(ctx.w[p as usize]);
        if found[c] == NONE && !picks.contains(&p) && !excluded.contains(&p) {
            found[c] = p;
        }
    }

    let t_cap = t.min(max_idx + 1) as usize;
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
/// below `max_idx` (provably dominant by the Farthest-Coal-Bundle Dominance Theorem).
fn farthest_coals(
    ctx: &Ctx,
    t: u32,
    pend: &[u32],
    max_idx: u32,
    need: usize,
    out: &mut Vec<u32>,
) -> bool {
    out.clear();
    if need == 0 {
        return true;
    }
    for &p in pend {
        if p < max_idx && ctx.w[p as usize] == 2 {
            out.push(p);
            if out.len() == need {
                return true;
            }
        }
    }
    let mut cur = t.min(max_idx);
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

/// Non-coal variant of [`options`] (classes `1..10`, all multiples of 5 lbs)
/// used after an exact 0/5/10-coal bundle is fixed.
#[inline]
#[allow(clippy::too_many_arguments)]
fn options_noncoal(
    ctx: &Ctx,
    t: u32,
    pend: &[u32],
    max_idx: u32,
    picks: &[u32],
    excluded: &[u32],
    cap: u32,
    out: &mut [(u32, u32); 10],
) -> usize {
    let mut found = [NONE; 10];
    for &p in pend {
        if p >= max_idx {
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
    let t_cap = t.min(max_idx) as usize;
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
fn dfs_noncoal(
    ctx: &Ctx,
    st: &State,
    max_idx: u32,
    branch: usize,
    max_total_out: usize,
    picks: &mut Vec<u32>,
    excluded: &mut Vec<u32>,
    cap: u32,
    out: &mut Vec<Vec<u32>>,
) {
    if out.len() >= max_total_out {
        return;
    }
    if cap == 0 {
        let mut trip = picks.clone();
        trip.sort_unstable_by(|a, b| b.cmp(a));
        out.push(trip);
        return;
    }
    let mut opts = [(0u32, 0u32); 10];
    let n_opts = options_noncoal(ctx, st.t, &st.pend, max_idx, picks, excluded, cap, &mut opts);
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
        dfs_noncoal(ctx, st, max_idx, branch, max_total_out, picks, excluded, cap - w, out);
        picks.pop();
        if out.len() >= max_total_out {
            break;
        }
    }
    excluded.truncate(mark);
}

#[allow(clippy::too_many_arguments)]
fn dfs(
    ctx: &Ctx,
    st: &State,
    max_idx: u32,
    branch: usize,
    max_out: usize,
    picks: &mut Vec<u32>,
    excluded: &mut Vec<u32>,
    cap: u32,
    out: &mut Vec<Vec<u32>>,
) {
    if out.len() >= max_out {
        return;
    }
    let mut opts = [(0u32, 0u32); 10];
    let n_opts = options(ctx, st.t, &st.pend, max_idx, picks, excluded, cap, &mut opts);
    if n_opts == 0 {
        let mut trip = picks.clone();
        trip.sort_unstable_by(|a, b| b.cmp(a));
        out.push(trip);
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
        dfs(ctx, st, max_idx, branch, max_out, picks, excluded, cap - w, out);
        picks.pop();
        if out.len() >= max_out {
            break;
        }
    }
    excluded.truncate(mark);
}

#[inline]
fn apply_raw(t_in: u32, pend_in: &[u32], picks: &[u32]) -> (u32, Vec<u32>) {
    let lowest = *picks.last().unwrap();
    let mut pend: Vec<u32> = Vec::with_capacity(pend_in.len() + t_in.saturating_sub(lowest) as usize);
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

/// Exact fluid LB of remaining houses above `l`, plus continuous term below `l`.
/// O(`pend.len() + (t - l)`) using span jumps across `pend`.
#[inline]
fn fluid_heuristic(ctx: &Ctx, t: u32, pend: &[u32], l: u32) -> f64 {
    let n = ctx.w.len();
    let t_us = t as usize;
    let l_us = l as usize;
    let mut pend_w = 0u64;
    let mut h = 0u64;

    // `pend` is sorted descending, all entries > t.
    // For x in (next_x ..= pend[i]], suffix weight above x is constant = `pend_w`.
    for (i, &p) in pend.iter().enumerate() {
        pend_w += u64::from(ctx.w[p as usize]);
        let next_x = pend.get(i + 1).copied().unwrap_or(t);
        let span = u64::from(p - next_x);
        h += span * pend_w.div_ceil(100);
    }

    let rem_total = ctx.pre[t_us] + pend_w;
    if t_us >= l_us && l_us < n {
        for &below in &ctx.pre[l_us..=t_us.min(n - 1)] {
            h += (rem_total - below).div_ceil(100);
        }
    }
    h as f64 + rem_total as f64 * f64::from(l) / 100.0
}

/// Optional frontier balance penalty (off by default when weights are 0.0).
fn frontier_penalty(ctx: &Ctx, t: u32, pend: &[u32], cfg: &BalancedBeamConfig) -> f64 {
    if cfg.lag_weight == 0.0 && cfg.coal_skew_weight == 0.0 && cfg.heavy_skew_weight == 0.0 {
        return 0.0;
    }
    let t_us = t as usize;
    let mut pen = 0.0;

    if cfg.lag_weight != 0.0 && !pend.is_empty() {
        let mut lag_acc = 0.0;
        for &p in pend {
            let d = f64::from(p - t);
            let w = ctx.w[p as usize];
            let w_fac = if w == 2 { 0.35 } else { f64::from(w) / 25.0 };
            lag_acc += d * w_fac;
        }
        pen += cfg.lag_weight * lag_acc;
    }

    if cfg.coal_skew_weight != 0.0 {
        let band_lo = t_us.saturating_sub(40);
        let mut coal_band = (ctx.cnt[t_us][0] - ctx.cnt[band_lo][0]) as usize;
        let mut coal_pend = 0usize;
        for &p in pend {
            if ctx.w[p as usize] == 2 {
                coal_pend += 1;
                coal_band += 1;
            }
        }
        let mod5_rem = (coal_pend % 5).min(5 - (coal_pend % 5)) as f64;
        let drought = if coal_band < 4 && t_us >= 40 { (4 - coal_band) as f64 } else { 0.0 };
        pen += cfg.coal_skew_weight * (mod5_rem + 1.5 * drought);
    }

    if cfg.heavy_skew_weight != 0.0 {
        let band_lo = t_us.saturating_sub(16);
        let mut heavy = 0i32;
        let mut small = 0i32;
        for c in 7..=9 {
            heavy += (ctx.cnt[t_us][c] - ctx.cnt[band_lo][c]) as i32;
        }
        for c in 0..=2 {
            small += (ctx.cnt[t_us][c] - ctx.cnt[band_lo][c]) as i32;
        }
        for &p in pend {
            let c = class(ctx.w[p as usize]);
            if c >= 7 {
                heavy += 2;
            } else if c <= 2 {
                small += 1;
            }
        }
        let excess_heavy = (heavy - small).max(0) as f64;
        pen += cfg.heavy_skew_weight * excess_heavy;
    }

    pen
}

fn rollout_score(ctx: &Ctx, t0: u32, pend0: &[u32], g0: u64, steps: usize, l_ref: u32) -> f64 {
    let mut t = t0;
    let mut pend = pend0.to_vec();
    let mut g = g0;
    let mut opts = [(0u32, 0u32); 10];
    let mut picks = Vec::with_capacity(12);
    let empty_excl: [u32; 0] = [];

    for _ in 0..steps {
        let top = pend.first().copied().or(t.checked_sub(1));
        let Some(start) = top else {
            break;
        };
        picks.clear();
        picks.push(start);
        let mut cap = crate::CAPACITY - ctx.w[start as usize];
        while cap > 0 {
            let n_opts = options(ctx, t, &pend, start, &picks, &empty_excl, cap, &mut opts);
            if n_opts == 0 {
                break;
            }
            let (p, w) = opts[0];
            picks.push(p);
            cap -= w;
        }
        picks.sort_unstable_by(|a, b| b.cmp(a));
        g += crate::LOAD_MINUTES + u64::from(start) + 1;
        let (nt, np) = apply_raw(t, &pend, &picks);
        t = nt;
        pend = np;
    }
    let l = l_ref.min(t);
    g as f64 + fluid_heuristic(ctx, t, &pend, l)
}

/// Build a plan via parallel distinct-weight multi-opener beam search.
/// Returns trips with descending indexes and farthest trip last (ADR-0001).
pub fn solve_balanced_beam(weights: &[u32], cfg: BalancedBeamConfig) -> Plan {
    let n = weights.len();
    let mut class_w = [0u32; 10];
    class_w[0] = 2;
    for (k, cw) in class_w.iter_mut().enumerate().skip(1) {
        *cw = 5 * k as u32;
    }

    let mut prev = Vec::with_capacity(n + 1);
    let mut cur = [NONE; 10];
    prev.push(cur);

    let mut cnt = Vec::with_capacity(n + 1);
    let mut cur_cnt = [0u32; 10];
    cnt.push(cur_cnt);

    let mut pre = Vec::with_capacity(n + 1);
    pre.push(0u64);

    for (i, &w) in weights.iter().enumerate() {
        let c = class(w);
        cur[c] = i as u32;
        prev.push(cur);
        cur_cnt[c] += 1;
        cnt.push(cur_cnt);
        pre.push(pre.last().unwrap() + u64::from(w));
    }

    let ctx = Ctx { w: weights, prev, pre, cnt, class_w };
    let n_openers = cfg.effective_openers();
    let alt_children = cfg.effective_alt_children();
    let opener_window = cfg.opener_window.max(n_openers);

    let mut nodes: Vec<(u32, u32, u32)> = Vec::new();
    let mut flat: Vec<u32> = Vec::new();
    let mut beam = vec![State { t: n as u32, pend: Vec::new(), g: 0, node: NONE }];

    while beam.iter().any(|s| s.top().is_some()) {
        let per_parent: Vec<Vec<Child>> = beam
            .par_iter()
            .enumerate()
            .map(|(pi, st)| {
                let mut out = Vec::new();
                if st.top().is_none() {
                    out.push(Child {
                        parent: pi as u32,
                        picks: Vec::new(),
                        t: 0,
                        pend: Vec::new(),
                        g: st.g,
                        score: 0.0,
                        tie: 0,
                    });
                    return out;
                }

                let mut op_buf = [0u32; 10];
                let op_cnt = st.distinct_openers(weights, n_openers, opener_window, &mut op_buf);

                let mut leafs: Vec<Vec<u32>> = Vec::new();
                let mut excluded: Vec<u32> = Vec::new();
                let mut picks: Vec<u32> = Vec::with_capacity(16);
                let mut coal_buf: Vec<u32> = Vec::with_capacity(12);

                for (oi, &opener) in op_buf[..op_cnt].iter().enumerate() {
                    leafs.clear();
                    excluded.clear();
                    picks.clear();
                    picks.push(opener);
                    let (br, max_c) = if oi == 0 {
                        (cfg.branch, cfg.children)
                    } else {
                        (cfg.branch.min(2), alt_children)
                    };
                    let open_w = weights[opener as usize];
                    // Away from the workshop tail (`opener >= 600`, where 1 lb of slack
                    // costs >= 6 min in fluid LB), branch explicitly over exact 0/5/10
                    // farthest-coal bundles + pure mod-5 non-coal exact-100 fills.
                    if cfg.coal_bundles && opener >= 600 {
                        let rem_after_open = crate::CAPACITY - open_w;
                        let bundles: &[(usize, usize)] = if open_w == 2 {
                            &[(4, (max_c * 2 / 3).max(4)), (9, (max_c / 3).max(2))]
                        } else {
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
                            if !farthest_coals(&ctx, st.t, &st.pend, opener, extra_c, &mut coal_buf)
                            {
                                continue;
                            }
                            picks.truncate(1);
                            picks.extend_from_slice(&coal_buf);
                            excluded.clear();
                            let cap_target = leafs.len() + budget;
                            dfs_noncoal(
                                &ctx,
                                st,
                                opener,
                                br,
                                cap_target,
                                &mut picks,
                                &mut excluded,
                                rem_after_open - cw,
                                &mut leafs,
                            );
                        }
                        picks.truncate(1);
                        excluded.clear();
                    }
                    // Restrict picks to `<= opener` so `opener` is strictly `i_max`
                    // and different openers never generate duplicate house sets.
                    if leafs.is_empty() {
                        dfs(
                            &ctx,
                            st,
                            opener,
                            br,
                            max_c,
                            &mut picks,
                            &mut excluded,
                            crate::CAPACITY - open_w,
                            &mut leafs,
                        );
                    }
                    let trip_g = st.g + crate::LOAD_MINUTES + u64::from(opener) + 1;
                    for trip in leafs.drain(..) {
                        let (t, pend) = apply_raw(st.t, &st.pend, &trip);
                        out.push(Child {
                            parent: pi as u32,
                            picks: trip,
                            t,
                            pend,
                            g: trip_g,
                            score: 0.0,
                            tie: 0,
                        });
                    }
                }
                out
            })
            .collect();

        let total_children: usize = per_parent.iter().map(Vec::len).sum();
        let mut children = Vec::with_capacity(total_children);
        for v in per_parent {
            children.extend(v);
        }

        // Zero-clone deduplication by `(t, pend)`, keeping minimum `g` deterministically.
        children.par_sort_unstable_by(|a, b| {
            a.t.cmp(&b.t)
                .then_with(|| a.pend.cmp(&b.pend))
                .then_with(|| a.g.cmp(&b.g))
                .then_with(|| a.parent.cmp(&b.parent))
        });
        children.dedup_by(|b, a| a.t == b.t && a.pend == b.pend);

        if children.len() > cfg.width {
            let l = children.iter().map(|c| c.t).min().unwrap();
            let coal_mod5 = cfg.coal_mod5;
            children.par_iter_mut().for_each(|c| {
                let h = fluid_heuristic(&ctx, c.t, &c.pend, l);
                let pen = frontier_penalty(&ctx, c.t, &c.pend, &cfg);
                c.score = c.g as f64 + h + pen;
                c.tie = if coal_mod5 {
                    let coals = c.pend.iter().filter(|&&p| weights[p as usize] == 2).count() as u32;
                    coals * 16 + (coals % 5) * 8
                } else {
                    c.pend.len() as u32
                };
            });
            children.par_sort_unstable_by(|a, b| {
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

            if cfg.rollout_trips > 0 {
                let r_top = if cfg.rollout_top > 0 {
                    cfg.rollout_top.min(children.len())
                } else {
                    (cfg.width * 3).min(children.len())
                };
                children.truncate(r_top);
                let l_roll = children
                    .iter()
                    .map(|c| c.t)
                    .min()
                    .unwrap()
                    .saturating_sub((cfg.rollout_trips * 8) as u32);
                children.par_iter_mut().for_each(|c| {
                    let rs = rollout_score(&ctx, c.t, &c.pend, c.g, cfg.rollout_trips, l_roll);
                    let pen = frontier_penalty(&ctx, c.t, &c.pend, &cfg);
                    c.score = rs + pen;
                });
                children.par_sort_unstable_by(|a, b| {
                    a.score
                        .total_cmp(&b.score)
                        .then_with(|| a.g.cmp(&b.g))
                        .then_with(|| a.t.cmp(&b.t))
                        .then_with(|| a.pend.cmp(&b.pend))
                });
            }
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
                State { t: c.t, pend: c.pend, g: c.g, node: (nodes.len() - 1) as u32 }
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
            .map(|&p| p as usize)
            .collect();
        trip.sort_unstable_by(|a, b| b.cmp(a));
        plan.push(trip);
        node = parent;
    }
    plan.sort_by_key(|t| t[0]);
    plan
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
    fn control_matches_exact_fill() {
        let cfg = BalancedBeamConfig {
            width: 1,
            branch: 1,
            children: 1,
            ..Default::default()
        };
        let mut rng = Lcg(19);
        for _ in 0..200 {
            let len = 1 + (rng.next() % 300) as usize;
            let w = parse(&random_manifest(&mut rng, len)).unwrap();
            let exact = solve_with(&w, Fill::Exact);
            let got = solve_balanced_beam(&w, cfg);
            validate(&w, &got).unwrap();
            assert_eq!(score(&got), score(&exact));
        }
    }

    #[test]
    fn multi_opener_and_rollout_configs_are_valid_and_adr0001() {
        let configs = [
            BalancedBeamConfig {
                width: 8,
                branch: 2,
                children: 12,
                openers: 3,
                opener_window: 10,
                alt_children: 6,
                ..Default::default()
            },
            BalancedBeamConfig {
                width: 6,
                branch: 2,
                children: 8,
                openers: 4,
                opener_window: 12,
                alt_children: 4,
                lag_weight: 0.02,
                coal_skew_weight: 0.3,
                heavy_skew_weight: 0.1,
                rollout_trips: 2,
                rollout_top: 12,
                ..Default::default()
            },
            BalancedBeamConfig {
                width: 8,
                branch: 3,
                children: 16,
                openers: 4,
                opener_window: 10,
                alt_children: 8,
                coal_bundles: true,
                coal_mod5: true,
                ..Default::default()
            },
        ];
        let mut rng = Lcg(77);
        for cfg in configs {
            for _ in 0..80 {
                let len = 1 + (rng.next() % 750) as usize;
                let s = random_manifest(&mut rng, len);
                let w = parse(&s).unwrap();
                let plan = solve_balanced_beam(&w, cfg);
                validate(&w, &plan).unwrap_or_else(|e| panic!("{s}: {e}"));
                assert!(score(&plan) >= lower_bound(&w));
                assert_eq!(*plan.last().unwrap().iter().max().unwrap(), w.len() - 1);
                for trip in &plan {
                    assert!(trip.windows(2).all(|p| p[0] > p[1]));
                }
            }
        }
    }
}
