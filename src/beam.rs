//! Look-ahead solver: beam search across consecutive trips (ticket 03).
//!
//! Every trip still starts at the farthest unassigned house, and its houses
//! are still chosen in descending index order under the exact-fill rule
//! (prefer houses that leave no 1 or 3 lbs stranded). The difference from
//! `solve::solve_with(_, Fill::Exact)` is that at each pick the search may
//! branch over the `branch` farthest candidates (one per weight class)
//! instead of taking only the farthest. Each trip therefore yields up to
//! `children` alternative house sets; the greedy (exact-fill) set is always
//! the first. The `width` best states per trip count survive, ranked by
//! minutes spent so far plus the fluid lower bound of the houses left.
//!
//! With `width = 1, branch = 1, children = 1` this reproduces exact fill.

use std::collections::HashMap;

use crate::Plan;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeamConfig {
    /// States kept per trip count.
    pub width: usize,
    /// Alternatives considered at each pick within a trip.
    pub branch: usize,
    /// Maximum candidate trips generated from one state.
    pub children: usize,
}

const NONE: u32 = u32::MAX;

/// Weight class: coal (2 lbs) is 0, `k` presents (5k lbs) is k.
fn class(w: u32) -> usize {
    if w == 2 { 0 } else { (w / 5) as usize }
}

struct Ctx<'a> {
    w: &'a [u32],
    /// `prev[y][c]`: largest index `< y` with class `c`, or NONE.
    prev: Vec<[u32; 10]>,
    /// Prefix sums of weights: `pre[x] = Σ w[..x]`.
    pre: Vec<u64>,
    class_w: [u32; 10],
}

/// Remaining houses: every index `< t` plus `pend` (indexes `>= t`, descending).
/// Canonical: `t` is the smallest assigned index (or `n`), so `t ∉ pend`.
#[derive(Clone)]
struct State {
    t: usize,
    pend: Vec<usize>,
    g: u64,
    node: u32,
}

impl State {
    fn top(&self) -> Option<usize> {
        self.pend.first().copied().or(self.t.checked_sub(1))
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

/// Candidate picks: the farthest unassigned house of each class that fits
/// (skipping houses already picked or excluded on this branch), farthest
/// first, restricted to exact-fill-safe ones when any exist. Option 0 is
/// exactly what exact fill would pick.
fn options(
    ctx: &Ctx,
    st: &State,
    picks: &[usize],
    excluded: &[usize],
    cap: u32,
    out: &mut Vec<(usize, u32)>,
) {
    out.clear();
    let used = |p: usize| picks.contains(&p) || excluded.contains(&p);
    let mut found = [NONE; 10];
    for &p in &st.pend {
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
            p = ctx.prev[st.t][c];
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

/// Enumerate trips depth-first, greedy branch first. Taking alternative `i`
/// at a pick excludes options `0..i` from the rest of that branch, so each
/// house set is generated once.
fn dfs(
    ctx: &Ctx,
    st: &State,
    cfg: &BeamConfig,
    picks: &mut Vec<usize>,
    excluded: &mut Vec<usize>,
    cap: u32,
    out: &mut Vec<Vec<usize>>,
) {
    if out.len() >= cfg.children {
        return;
    }
    let mut opts = Vec::new();
    options(ctx, st, picks, excluded, cap, &mut opts);
    if opts.is_empty() {
        let mut trip = picks.clone();
        trip.sort_unstable_by(|a, b| b.cmp(a));
        out.push(trip);
        return;
    }
    let mark = excluded.len();
    for (i, &(p, w)) in opts.iter().take(cfg.branch).enumerate() {
        if i > 0 {
            excluded.push(opts[i - 1].0);
        }
        picks.push(p);
        dfs(ctx, st, cfg, picks, excluded, cap - w, out);
        picks.pop();
        if out.len() >= cfg.children {
            break;
        }
    }
    excluded.truncate(mark);
}

/// Apply a trip (descending picks) to a state's remaining set.
fn apply(st: &State, picks: &[usize]) -> (usize, Vec<usize>) {
    let lowest = *picks.last().unwrap();
    let mut pend: Vec<usize> = st.pend.iter().copied().filter(|p| !picks.contains(p)).collect();
    let mut t = st.t;
    if lowest < t {
        for x in lowest + 1..t {
            if !picks.contains(&x) {
                pend.push(x);
            }
        }
        t = lowest;
    }
    pend.sort_unstable_by(|a, b| b.cmp(a));
    // Canonicalize: absorb pend entries sitting at t.
    while pend.last() == Some(&t) {
        pend.pop();
        t += 1;
    }
    (t, pend)
}

/// Build a plan by beam search over trips. Trips come out with indexes
/// descending and the farthest trip last.
pub fn solve_beam(weights: &[u32], cfg: BeamConfig) -> Plan {
    let n = weights.len();
    let mut class_w = [0u32; 10];
    class_w[0] = 2;
    for (k, cw) in class_w.iter_mut().enumerate().skip(1) {
        *cw = 5 * k as u32;
    }
    let mut prev = Vec::with_capacity(n + 1);
    let mut cur = [NONE; 10];
    prev.push(cur);
    for (i, &w) in weights.iter().enumerate() {
        cur[class(w)] = i as u32;
        prev.push(cur);
    }
    let mut pre = Vec::with_capacity(n + 1);
    pre.push(0u64);
    for &w in weights {
        pre.push(pre.last().unwrap() + u64::from(w));
    }
    let ctx = Ctx { w: weights, prev, pre, class_w };

    // Arena of surviving trips: (parent node, start, len) into `flat`.
    let mut nodes: Vec<(u32, u32, u32)> = Vec::new();
    let mut flat: Vec<u32> = Vec::new();

    let mut beam = vec![State { t: n, pend: Vec::new(), g: 0, node: NONE }];
    let mut leafs: Vec<Vec<usize>> = Vec::new();
    let mut excluded: Vec<usize> = Vec::new();
    while beam.iter().any(|s| s.top().is_some()) {
        let mut children: Vec<Child> = Vec::new();
        for (pi, st) in beam.iter().enumerate() {
            let Some(start) = st.top() else {
                // Finished early (fewer trips): carry it along unchanged.
                children.push(Child { parent: pi, picks: Vec::new(), t: 0, pend: Vec::new(), g: st.g, score: 0.0 });
                continue;
            };
            leafs.clear();
            let mut picks = vec![start];
            dfs(&ctx, st, &cfg, &mut picks, &mut excluded, crate::CAPACITY - weights[start], &mut leafs);
            for picks in leafs.drain(..) {
                let (t, pend) = apply(st, &picks);
                let g = st.g + crate::LOAD_MINUTES + start as u64 + 1;
                children.push(Child { parent: pi, picks, t, pend, g, score: 0.0 });
            }
        }
        // Dedup by remaining set, keeping the cheapest.
        let mut best: HashMap<(usize, Vec<usize>), usize> = HashMap::new();
        let mut keep = vec![true; children.len()];
        for (i, c) in children.iter().enumerate() {
            match best.get(&(c.t, c.pend.clone())) {
                Some(&j) if children[j].g <= c.g => keep[i] = false,
                Some(&j) => {
                    keep[j] = false;
                    best.insert((c.t, c.pend.clone()), i);
                }
                None => {
                    best.insert((c.t, c.pend.clone()), i);
                }
            }
        }
        let mut children: Vec<Child> =
            children.into_iter().zip(keep).filter(|(_, k)| *k).map(|(c, _)| c).collect();
        if children.len() > cfg.width {
            // Score: g + fluid LB of the remaining houses, exact above L.
            let l = children.iter().map(|c| c.t).min().unwrap();
            for c in &mut children {
                let rem_total = ctx.pre[c.t] + c.pend.iter().map(|&p| u64::from(weights[p])).sum::<u64>();
                let mut h = 0u64;
                let mut acc = 0u64;
                let mut pi = 0;
                // x above t: only pend contributes.
                let top = c.pend.first().copied().unwrap_or(c.t);
                let mut x = top;
                while x > c.t {
                    while pi < c.pend.len() && c.pend[pi] >= x {
                        acc += u64::from(weights[c.pend[pi]]);
                        pi += 1;
                    }
                    h += acc.div_ceil(100);
                    x -= 1;
                }
                for &below in &ctx.pre[l..=c.t.min(n - 1)] {
                    h += (rem_total - below).div_ceil(100);
                }
                c.score = c.g as f64 + h as f64 + rem_total as f64 * l as f64 / 100.0;
            }
            children.sort_by(|a, b| a.score.total_cmp(&b.score));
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
        plan.push(flat[start as usize..(start + len) as usize].iter().map(|&p| p as usize).collect());
        node = parent;
    }
    // Walking back from the last trip gives nearest-first: farthest trip last.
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

    const GREEDY: BeamConfig = BeamConfig { width: 1, branch: 1, children: 1 };

    #[test]
    fn width_one_reproduces_exact_fill() {
        let mut rng = Lcg(3);
        for _ in 0..300 {
            let len = 1 + (rng.next() % 400) as usize;
            let s = random_manifest(&mut rng, len);
            let w = parse(&s).unwrap();
            let mut exact = solve_with(&w, Fill::Exact);
            for trip in &mut exact {
                trip.sort_unstable_by(|a, b| b.cmp(a));
            }
            assert_eq!(solve_beam(&w, GREEDY), exact, "{s}");
        }
    }

    #[test]
    fn beam_plans_are_valid_and_above_bound() {
        let mut rng = Lcg(11);
        for cfg in [
            BeamConfig { width: 4, branch: 2, children: 8 },
            BeamConfig { width: 8, branch: 3, children: 16 },
        ] {
            for _ in 0..200 {
                let len = 1 + (rng.next() % 300) as usize;
                let s = random_manifest(&mut rng, len);
                let w = parse(&s).unwrap();
                let plan = solve_beam(&w, cfg);
                validate(&w, &plan).unwrap_or_else(|e| panic!("{s}: {e}"));
                assert!(score(&plan) >= lower_bound(&w), "{s}: below bound");
                let maxes: Vec<usize> = plan.iter().map(|t| *t.iter().max().unwrap()).collect();
                assert_eq!(*maxes.last().unwrap(), w.len() - 1);
                for trip in &plan {
                    assert!(trip.windows(2).all(|p| p[0] > p[1]), "{s}: {trip:?}");
                }
            }
        }
    }
}
