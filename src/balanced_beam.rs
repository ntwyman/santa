//! Parallel inventory-balanced & rollout-guided beam search (Line B).
//!
//! Extends `src/beam.rs` without modifying it:
//! - Uses 10-core `rayon` parallelism for per-trip state expansion and scoring.
//! - Adds O(1) frontier health features (pending-house lag, coal-mod-5 / local
//!   coal shortage skew, and heavy-vs-small filler imbalance near frontier `t`)
//!   that pure fluid LB cannot see.
//! - Supports short exact-fill greedy rollouts (`rollout_trips`) on top children
//!   to directly estimate multi-trip coupling cost.
//! - Supports optional relaxed opener (`allow_skip_opener`), allowing a trip to
//!   open at the 2nd-farthest remaining house when the farthest pairs poorly.

use std::collections::HashMap;

use rayon::prelude::*;

use crate::Plan;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BalancedBeamConfig {
    /// States kept per trip count.
    pub width: usize,
    /// Alternatives considered at each pick within a trip.
    pub branch: usize,
    /// Maximum candidate trips generated per state (per opener).
    pub children: usize,
    /// Also branch on opening at the 2nd-farthest remaining house.
    pub allow_skip_opener: bool,
    /// Penalty weight per unit of pending-house lag above frontier `t`.
    pub lag_weight: f64,
    /// Penalty weight on coal shortage / coal-mod-5 misalignment in `pend` + local band.
    pub coal_skew_weight: f64,
    /// Penalty weight on heavy (35/40/45) vs small filler (2/5/10) skew in `pend`.
    pub heavy_skew_weight: f64,
    /// Number of greedy exact-fill rollout trips used to re-rank top candidates (0 = off).
    pub rollout_trips: usize,
    /// How many top analytic candidates get rollout evaluation (defaults to 2 * width).
    pub rollout_top: usize,
}

impl Default for BalancedBeamConfig {
    fn default() -> Self {
        Self {
            width: 64,
            branch: 3,
            children: 32,
            allow_skip_opener: false,
            lag_weight: 0.0,
            coal_skew_weight: 0.0,
            heavy_skew_weight: 0.0,
            rollout_trips: 0,
            rollout_top: 0,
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
    /// `cnt[x][c]` = count of houses of class `c` in `0..x`.
    cnt: Vec<[u32; 10]>,
    class_w: [u32; 10],
}

#[derive(Clone)]
struct State {
    t: usize,
    pend: Vec<usize>,
    g: u64,
    node: u32,
}

impl State {
    #[inline]
    fn top(&self) -> Option<usize> {
        self.pend.first().copied().or(self.t.checked_sub(1))
    }

    #[inline]
    fn second_top(&self) -> Option<usize> {
        if self.pend.len() >= 2 {
            Some(self.pend[1])
        } else if self.pend.len() == 1 {
            self.t.checked_sub(1)
        } else if self.t >= 2 {
            Some(self.t - 2)
        } else {
            None
        }
    }
}

struct Child {
    parent: usize,
    picks: Vec<usize>,
    t: usize,
    pend: Vec<usize>,
    g: u64,
    score: f64,
}

fn options(
    ctx: &Ctx,
    t: usize,
    pend: &[usize],
    picks: &[usize],
    excluded: &[usize],
    cap: u32,
    out: &mut Vec<(usize, u32)>,
) {
    out.clear();
    let used = |p: usize| picks.contains(&p) || excluded.contains(&p);
    let mut found = [NONE; 10];
    for &p in pend {
        let c = class(ctx.w[p]);
        if found[c] == NONE && !used(p) {
            found[c] = p as u32;
        }
    }
    for c in 0..10 {
        let w = ctx.class_w[c];
        if w > cap {
            continue;
        }
        let mut p = found[c];
        if p == NONE {
            p = ctx.prev[t][c];
            while p != NONE && used(p as usize) {
                p = ctx.prev[p as usize][c];
            }
        }
        if p != NONE {
            out.push((p as usize, w));
        }
    }
    if out.iter().any(|&(_, w)| !matches!(cap - w, 1 | 3)) {
        out.retain(|&(_, w)| !matches!(cap - w, 1 | 3));
    }
    out.sort_unstable_by(|a, b| b.0.cmp(&a.0));
}

fn dfs(
    ctx: &Ctx,
    st: &State,
    branch: usize,
    max_out: usize,
    picks: &mut Vec<usize>,
    excluded: &mut Vec<usize>,
    cap: u32,
    out: &mut Vec<Vec<usize>>,
) {
    if out.len() >= max_out {
        return;
    }
    let mut opts = Vec::with_capacity(10);
    options(ctx, st.t, &st.pend, picks, excluded, cap, &mut opts);
    if opts.is_empty() {
        let mut trip = picks.clone();
        trip.sort_unstable_by(|a, b| b.cmp(a));
        out.push(trip);
        return;
    }
    let mark = excluded.len();
    for (i, &(p, w)) in opts.iter().take(branch).enumerate() {
        if i > 0 {
            excluded.push(opts[i - 1].0);
        }
        picks.push(p);
        dfs(ctx, st, branch, max_out, picks, excluded, cap - w, out);
        picks.pop();
        if out.len() >= max_out {
            break;
        }
    }
    excluded.truncate(mark);
}

fn apply_raw(t_in: usize, pend_in: &[usize], picks: &[usize]) -> (usize, Vec<usize>) {
    let lowest = *picks.last().unwrap();
    let mut pend: Vec<usize> = pend_in.iter().copied().filter(|p| !picks.contains(p)).collect();
    let mut t = t_in;
    if lowest < t {
        for x in lowest + 1..t {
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
fn fluid_heuristic(ctx: &Ctx, t: usize, pend: &[usize], l: usize) -> f64 {
    let n = ctx.w.len();
    let rem_total = ctx.pre[t] + pend.iter().map(|&p| u64::from(ctx.w[p])).sum::<u64>();
    let mut h = 0u64;
    let mut acc = 0u64;
    let mut pi = 0;
    let top = pend.first().copied().unwrap_or(t);
    let mut x = top;
    while x > t {
        while pi < pend.len() && pend[pi] >= x {
            acc += u64::from(ctx.w[pend[pi]]);
            pi += 1;
        }
        h += acc.div_ceil(100);
        x -= 1;
    }
    if t >= l && l < n {
        for &below in &ctx.pre[l..=t.min(n - 1)] {
            h += (rem_total - below).div_ceil(100);
        }
    }
    h as f64 + rem_total as f64 * l as f64 / 100.0
}

/// Frontier balance penalty: captures weight skew & coal depletion invisible to fluid LB.
fn frontier_penalty(ctx: &Ctx, t: usize, pend: &[usize], cfg: &BalancedBeamConfig) -> f64 {
    if cfg.lag_weight == 0.0 && cfg.coal_skew_weight == 0.0 && cfg.heavy_skew_weight == 0.0 {
        return 0.0;
    }
    let mut pen = 0.0;

    // 1. Pending-house lag above frontier `t` (weighted lightly by house weight).
    if cfg.lag_weight != 0.0 && !pend.is_empty() {
        let mut lag_acc = 0.0;
        for &p in pend {
            let d = (p - t) as f64;
            let w_fac = if ctx.w[p] == 2 { 0.35 } else { (ctx.w[p] as f64) / 25.0 };
            lag_acc += d * w_fac;
        }
        pen += cfg.lag_weight * lag_acc;
    }

    // 2. Coal shortage / mod-5 misalignment in the local 40-house frontier band.
    if cfg.coal_skew_weight != 0.0 {
        let band_lo = t.saturating_sub(40);
        let mut coal_band = (ctx.cnt[t][0] - ctx.cnt[band_lo][0]) as usize;
        let mut coal_pend = 0usize;
        for &p in pend {
            if ctx.w[p] == 2 {
                coal_pend += 1;
                coal_band += 1;
            }
        }
        // Penalize coal sitting stranded in `pend` (not yet paired into a 5-block)
        // and local coal drought (< 4 coals in the next 40 houses).
        let mod5_rem = (coal_pend % 5).min(5 - (coal_pend % 5)) as f64;
        let drought = if coal_band < 4 && t >= 40 { (4 - coal_band) as f64 } else { 0.0 };
        pen += cfg.coal_skew_weight * (mod5_rem + 1.5 * drought);
    }

    // 3. Heavy-item clump vs small fillers in `pend` + next 16 houses below `t`.
    if cfg.heavy_skew_weight != 0.0 {
        let band_lo = t.saturating_sub(16);
        let mut heavy = 0i32;
        let mut small = 0i32;
        for c in 7..=9 {
            heavy += (ctx.cnt[t][c] - ctx.cnt[band_lo][c]) as i32;
        }
        for c in 0..=2 {
            small += (ctx.cnt[t][c] - ctx.cnt[band_lo][c]) as i32;
        }
        for &p in pend {
            let c = class(ctx.w[p]);
            if c >= 7 {
                heavy += 2; // stranded heavy houses hurt twice as much
            } else if c <= 2 {
                small += 1;
            }
        }
        let excess_heavy = (heavy - small).max(0) as f64;
        pen += cfg.heavy_skew_weight * excess_heavy;
    }

    pen
}

/// Simulate `steps` greedy exact-fill trips from `(t, pend)` and return
/// `sim_cost + fluid_heuristic(sim_end, l)`.
fn rollout_score(ctx: &Ctx, t0: usize, pend0: &[usize], g0: u64, steps: usize, l_ref: usize) -> f64 {
    let mut t = t0;
    let mut pend = pend0.to_vec();
    let mut g = g0;
    let mut opts = Vec::with_capacity(10);
    let mut picks = Vec::with_capacity(12);
    let empty_excl: [usize; 0] = [];

    for _ in 0..steps {
        let top = pend.first().copied().or(t.checked_sub(1));
        let Some(start) = top else {
            break;
        };
        picks.clear();
        picks.push(start);
        let mut cap = crate::CAPACITY - ctx.w[start];
        while cap > 0 {
            options(ctx, t, &pend, &picks, &empty_excl, cap, &mut opts);
            let Some(&(p, w)) = opts.first() else {
                break;
            };
            picks.push(p);
            cap -= w;
        }
        picks.sort_unstable_by(|a, b| b.cmp(a));
        g += crate::LOAD_MINUTES + start as u64 + 1;
        let (nt, np) = apply_raw(t, &pend, &picks);
        t = nt;
        pend = np;
    }
    let l = l_ref.min(t);
    g as f64 + fluid_heuristic(ctx, t, &pend, l)
}

/// Build a plan via parallel inventory-balanced & rollout-guided beam search.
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

    let mut nodes: Vec<(u32, u32, u32)> = Vec::new();
    let mut flat: Vec<u32> = Vec::new();
    let mut beam = vec![State { t: n, pend: Vec::new(), g: 0, node: NONE }];

    while beam.iter().any(|s| s.top().is_some()) {
        // Parallel expansion across beam states (deterministic per-parent ordering).
        let per_parent: Vec<Vec<Child>> = beam
            .par_iter()
            .enumerate()
            .map(|(pi, st)| {
                let mut out = Vec::new();
                let Some(start) = st.top() else {
                    out.push(Child {
                        parent: pi,
                        picks: Vec::new(),
                        t: 0,
                        pend: Vec::new(),
                        g: st.g,
                        score: 0.0,
                    });
                    return out;
                };

                let mut leafs: Vec<Vec<usize>> = Vec::new();
                let mut excluded: Vec<usize> = Vec::new();
                let mut picks = vec![start];
                dfs(
                    &ctx,
                    st,
                    cfg.branch,
                    cfg.children,
                    &mut picks,
                    &mut excluded,
                    crate::CAPACITY - weights[start],
                    &mut leafs,
                );
                for picks in leafs.drain(..) {
                    let (t, pend) = apply_raw(st.t, &st.pend, &picks);
                    let g = st.g + crate::LOAD_MINUTES + start as u64 + 1;
                    out.push(Child { parent: pi, picks, t, pend, g, score: 0.0 });
                }

                // Optional relaxed opener: open at 2nd-farthest remaining house (excluding `start`).
                if cfg.allow_skip_opener {
                    if let Some(start2) = st.second_top() {
                        let skip_cap = (cfg.children / 4).max(2);
                        excluded.clear();
                        excluded.push(start);
                        picks.clear();
                        picks.push(start2);
                        dfs(
                            &ctx,
                            st,
                            cfg.branch.min(2),
                            skip_cap,
                            &mut picks,
                            &mut excluded,
                            crate::CAPACITY - weights[start2],
                            &mut leafs,
                        );
                        for picks in leafs.drain(..) {
                            let (t, pend) = apply_raw(st.t, &st.pend, &picks);
                            let g = st.g + crate::LOAD_MINUTES + start2 as u64 + 1;
                            out.push(Child { parent: pi, picks, t, pend, g, score: 0.0 });
                        }
                    }
                }
                out
            })
            .collect();

        let total_children: usize = per_parent.iter().map(|v| v.len()).sum();
        let mut children = Vec::with_capacity(total_children);
        for v in per_parent {
            children.extend(v);
        }

        // Dedup by remaining house set, keeping lowest `g` (tie-broken deterministically by order).
        let mut best_idx: HashMap<(usize, Vec<usize>), usize> = HashMap::with_capacity(children.len());
        let mut keep = vec![true; children.len()];
        for (i, c) in children.iter().enumerate() {
            let key = (c.t, c.pend.clone());
            match best_idx.get(&key) {
                Some(&j) if children[j].g <= c.g => keep[i] = false,
                Some(&j) => {
                    keep[j] = false;
                    best_idx.insert(key, i);
                }
                None => {
                    best_idx.insert(key, i);
                }
            }
        }
        let mut children: Vec<Child> =
            children.into_iter().zip(keep).filter(|(_, k)| *k).map(|(c, _)| c).collect();

        if children.len() > cfg.width {
            let l = children.iter().map(|c| c.t).min().unwrap();
            // Parallel analytic scoring.
            children.par_iter_mut().for_each(|c| {
                let h = fluid_heuristic(&ctx, c.t, &c.pend, l);
                let pen = frontier_penalty(&ctx, c.t, &c.pend, &cfg);
                c.score = c.g as f64 + h + pen;
            });
            children.sort_by(|a, b| {
                a.score
                    .total_cmp(&b.score)
                    .then_with(|| a.g.cmp(&b.g))
                    .then_with(|| a.t.cmp(&b.t))
            });

            // Optional short greedy rollout re-ranking on the top candidates.
            if cfg.rollout_trips > 0 {
                let r_top = if cfg.rollout_top > 0 {
                    cfg.rollout_top.min(children.len())
                } else {
                    (cfg.width * 3).min(children.len())
                };
                children.truncate(r_top);
                let l_roll = children.iter().map(|c| c.t).min().unwrap().saturating_sub(cfg.rollout_trips * 8);
                children.par_iter_mut().for_each(|c| {
                    let rs = rollout_score(&ctx, c.t, &c.pend, c.g, cfg.rollout_trips, l_roll);
                    let pen = frontier_penalty(&ctx, c.t, &c.pend, &cfg);
                    c.score = rs + pen;
                });
                children.sort_by(|a, b| {
                    a.score
                        .total_cmp(&b.score)
                        .then_with(|| a.g.cmp(&b.g))
                        .then_with(|| a.t.cmp(&b.t))
                });
            }
            children.truncate(cfg.width);
        }

        beam = children
            .into_iter()
            .map(|c| {
                if c.picks.is_empty() {
                    return beam[c.parent].clone();
                }
                let start = flat.len() as u32;
                flat.extend(c.picks.iter().map(|&p| p as u32));
                nodes.push((beam[c.parent].node, start, c.picks.len() as u32));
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
    // Ensure ADR-0001: farthest trip last (needed especially when allow_skip_opener is true).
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
    fn balanced_and_rollout_configs_are_valid_and_adr0001() {
        let configs = [
            BalancedBeamConfig {
                width: 8,
                branch: 2,
                children: 12,
                allow_skip_opener: true,
                lag_weight: 0.05,
                coal_skew_weight: 0.5,
                heavy_skew_weight: 0.25,
                rollout_trips: 0,
                rollout_top: 0,
            },
            BalancedBeamConfig {
                width: 6,
                branch: 2,
                children: 8,
                allow_skip_opener: true,
                lag_weight: 0.02,
                coal_skew_weight: 0.3,
                heavy_skew_weight: 0.1,
                rollout_trips: 2,
                rollout_top: 12,
            },
        ];
        let mut rng = Lcg(77);
        for cfg in configs {
            for _ in 0..100 {
                let len = 1 + (rng.next() % 250) as usize;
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
