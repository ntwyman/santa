//! Exact optimum and an optimal plan by DP over trip residuals (ticket 23 oracle).
//!
//! Usage: exact_dp [--force] [--dominance] [--ub <lift>] [--min-trips] [--offset <a>] [--list <houses>]
//!        (without --list, reads "n w0 w1 ..." from stdin, house 0 first, as santai's tools do)
//!
//! Scans houses far to near. State: excess e over the volume count and the
//! sorted canonical residuals of open trips (1 is dead; 3 is a live 2, since
//! only a coal fits and it leaves 1). Each house goes into a trip with room or
//! opens one. This is window_lb with one window over the whole list.
//! --force: if a residual equals the house's weight, only that placement is
//!   tried (exact-fit exchange: the slot's future contents fit where the house went).
//! --dominance: drop a state whose trips pack (best fit) into the trips of a
//!   cheaper-or-equal state with the same e.
//! --ub: drop states whose cost plus a cost-to-go floor exceeds this lift. The
//!   floor: excess falls by at most 1 per volume step, so e(z') >= e(z) - (F(z') - F(z)),
//!   and each extra trip at the end costs 3 more. Exits with an error if no
//!   plan within the bound exists.
//! --min-trips: only plans with the minimum trip count. Use it when the list is
//!   a block of a longer road: there an extra trip costs about its block's
//!   offset, not 3 plus a local index.
//! --offset: the list is a block at zero-based offset a of a longer road, so a
//!   trip costs 3 + a + local farthest index + 1. The fluid part grows by
//!   a * min trips and each extra trip costs 3 + a more at the end. Lift,
//!   fluid and opt are reported in these shifted terms.
//! Prints one JSON line: n, weights, fluid, opt, lift, trips, excess per house,
//! peak states, seconds. The plan is rescored independently before printing.
use std::collections::HashMap;
use std::io::Read;
use std::{env, process::ExitCode};

struct Node {
    e: u8,
    live: Vec<u8>,
    cost: i64,
    prev: u32,
    /// 0 = opened a trip, otherwise the residual the house was placed into.
    act: u8,
}

fn canon(r: u16) -> u16 {
    match r {
        1 => 0,
        3 => 2,
        _ => r,
    }
}

fn with_part(live: &[u8], drop: Option<usize>, part: u16) -> Vec<u8> {
    let mut v: Vec<u8> = live.iter().enumerate().filter(|&(i, _)| Some(i) != drop).map(|(_, &r)| r).collect();
    if part > 0 {
        let pos = v.partition_point(|&r| r < part as u8);
        v.insert(pos, part as u8);
    }
    v
}

fn covers(a: &[u8], b: &[u8]) -> bool {
    let mut cap: Vec<u16> = a.iter().map(|&r| r as u16).collect();
    for &x in b.iter().rev() {
        match cap.iter_mut().filter(|c| **c >= x as u16).min() {
            Some(c) => *c -= x as u16,
            None => return false,
        }
    }
    true
}

/// Cost-to-go floor for a state with excess e after house z.
fn togo(e: i64, z: usize, vol: &[i64], extra: i64) -> i64 {
    let mut h = 0;
    for zz in (0..z).rev() {
        let left = e - (vol[zz] - vol[z]);
        if left <= 0 {
            return h;
        }
        h += left;
    }
    h + extra * (e - (vol[0] - vol[z])).max(0)
}

fn solve(w: &[u16], force: bool, dominance: bool, ub: i64, min_trips: bool, offset: i64) -> Option<(i64, Vec<Vec<usize>>, usize)> {
    let n = w.len();
    let mut suf = vec![0i64; n + 1];
    for z in (0..n).rev() {
        suf[z] = suf[z + 1] + w[z] as i64;
    }
    let s0: Vec<i64> = suf.iter().map(|&s| (100 - s % 100) % 100).collect();
    let vol: Vec<i64> = suf.iter().map(|&s| (s + 99) / 100).collect();
    let mut layers: Vec<Vec<Node>> = vec![vec![Node { e: 0, live: vec![], cost: 0, prev: 0, act: 0 }]];
    let mut peak = 1;
    for z in (0..n).rev() {
        let wz = w[z];
        let mut index: HashMap<(u8, Vec<u8>), u32> = HashMap::new();
        let mut next: Vec<Node> = Vec::new();
        for (pi, node) in layers.last().unwrap().iter().enumerate() {
            let s_prev = s0[z + 1] + 100 * node.e as i64;
            let mut succ: Vec<(i64, Vec<u8>, u8)> = Vec::new();
            let exact = force && node.live.contains(&(wz as u8));
            let mut last = 0u8;
            for (i, &r) in node.live.iter().enumerate() {
                if (r as u16) < wz || r == last || (exact && r as u16 != wz) {
                    continue;
                }
                last = r;
                succ.push((s_prev - wz as i64, with_part(&node.live, Some(i), canon(r as u16 - wz)), r));
            }
            if !exact {
                succ.push((s_prev + 100 - wz as i64, with_part(&node.live, None, canon(100 - wz)), 0));
            }
            for (s, live, act) in succ {
                let e = (s - s0[z]) / 100;
                let cost = node.cost + e;
                if cost + togo(e, z, &vol, 3 + offset) > ub {
                    continue;
                }
                let key = (e as u8, live);
                match index.get(&key) {
                    Some(&j) if next[j as usize].cost <= cost => {}
                    Some(&j) => {
                        let nd = &mut next[j as usize];
                        nd.cost = cost;
                        nd.prev = pi as u32;
                        nd.act = act;
                    }
                    None => {
                        index.insert(key.clone(), next.len() as u32);
                        next.push(Node { e: key.0, live: key.1, cost, prev: pi as u32, act });
                    }
                }
            }
        }
        if dominance {
            let mut order: Vec<usize> = (0..next.len()).collect();
            order.sort_by_key(|&i| (next[i].e, next[i].cost, next[i].live.len()));
            let mut keep = vec![false; next.len()];
            let mut kept: Vec<usize> = Vec::new();
            for &i in &order {
                let dominated = kept.iter().any(|&k| {
                    next[k].e == next[i].e && next[k].cost <= next[i].cost && covers(&next[k].live, &next[i].live)
                });
                if !dominated {
                    keep[i] = true;
                    kept.push(i);
                }
            }
            let mut j = 0;
            next.retain(|_| {
                j += 1;
                keep[j - 1]
            });
        }
        peak = peak.max(next.len());
        layers.push(next);
    }
    // best terminal: travel excess plus 3 per extra trip
    let last = layers.last().unwrap();
    let (mut at, best) = last
        .iter()
        .enumerate()
        .filter(|(_, nd)| !min_trips || nd.e == 0)
        .map(|(i, nd)| (i, nd.cost + (3 + offset) * nd.e as i64))
        .min_by_key(|&(_, c)| c)?;
    if best > ub {
        return None;
    }
    // recover actions, then replay to assign houses to trips
    let mut acts = vec![0u8; n];
    for step in (1..=n).rev() {
        let nd = &layers[step][at];
        acts[step - 1] = nd.act;
        at = nd.prev as usize;
    }
    let mut trips: Vec<Vec<usize>> = Vec::new();
    let mut room: Vec<u16> = Vec::new(); // canonical residual per trip
    for (step, &a) in acts.iter().enumerate() {
        let z = n - 1 - step;
        if a == 0 {
            trips.push(vec![z]);
            room.push(canon(100 - w[z]));
        } else {
            let t = room.iter().position(|&r| r == a as u16).expect("replay: residual not found");
            trips[t].push(z);
            room[t] = canon(a as u16 - w[z]);
        }
    }
    Some((best, trips, peak))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let force = args.iter().any(|a| a == "--force");
    let dominance = args.iter().any(|a| a == "--dominance");
    let w: Vec<u16> = match args.iter().position(|a| a == "--list") {
        Some(i) => args[i + 1]
            .chars()
            .map(|c| if c == 'C' { 2 } else { 5 * c.to_digit(10).expect("house") as u16 })
            .collect(),
        None => {
            let mut s = String::new();
            std::io::stdin().read_to_string(&mut s).unwrap();
            let v: Vec<u16> = s.split_whitespace().map(|t| t.parse().unwrap()).collect();
            v[1..].to_vec()
        }
    };
    if w.iter().any(|&x| x == 0 || x > 100 || (x != 2 && x % 5 != 0)) {
        eprintln!("weights must be 2 or multiples of 5 up to 100");
        return ExitCode::FAILURE;
    }
    let ub: i64 = args.iter().position(|a| a == "--ub").map_or(i64::MAX / 4, |i| args[i + 1].parse().expect("ub"));
    let t = std::time::Instant::now();
    let min_trips = args.iter().any(|a| a == "--min-trips");
    let offset: i64 = args.iter().position(|a| a == "--offset").map_or(0, |i| args[i + 1].parse().expect("offset"));
    let Some((lift, trips, peak)) = solve(&w, force, dominance, ub, min_trips, offset) else {
        eprintln!("no plan with lift <= {ub}");
        return ExitCode::FAILURE;
    };
    // independent rescoring
    let total: i64 = w.iter().map(|&x| x as i64).sum();
    let mut covered = vec![false; w.len()];
    let mut score = 0i64;
    for trip in &trips {
        assert!(trip.iter().map(|&i| w[i] as i64).sum::<i64>() <= 100);
        for &i in trip {
            assert!(!covered[i]);
            covered[i] = true;
        }
        score += 3 + offset + *trip.iter().max().unwrap() as i64 + 1;
    }
    assert!(covered.iter().all(|&c| c));
    let mut suf = 0i64;
    let mut travel = 0i64;
    for &x in w.iter().rev() {
        suf += x as i64;
        travel += (suf + 99) / 100;
    }
    let fluid = (3 + offset) * ((total + 99) / 100) + travel;
    assert_eq!(score, fluid + lift, "rescored plan disagrees with DP");
    let mut opened = vec![0i64; w.len()];
    for trip in &trips {
        opened[*trip.iter().max().unwrap()] += 1;
    }
    let (mut n_reach, mut suf) = (0i64, 0i64);
    let mut excess = vec![0i64; w.len()];
    for z in (0..w.len()).rev() {
        n_reach += opened[z];
        suf += w[z] as i64;
        excess[z] = n_reach - (suf + 99) / 100;
    }
    println!(
        "{{\"n\":{},\"weights\":{:?},\"fluid\":{},\"opt\":{},\"lift\":{},\"trips\":{:?},\"excess\":{:?},\"peak_states\":{},\"seconds\":{:.3}}}",
        w.len(),
        w,
        fluid,
        score,
        lift,
        trips,
        excess,
        peak,
        t.elapsed().as_secs_f64()
    );
    ExitCode::SUCCESS
}
