//! Windowed exact lower bound (ticket 23, rung 2). Port of tools/lb/window_lb.py.
//!
//! Usage: window_lb <manifest.txt> <L> [first last]
//!        window_lb --list <houses> <L>
//!
//! Houses are scanned far to near. S(z) = s0(z) + 100 e(z) is the spare
//! capacity of the trips reaching z. Trips opened in the current window are
//! tracked exactly (canonical residuals: 1 becomes waste, 3 becomes waste 1
//! plus a live 2). Every L houses all live trips are flushed into a fluid pool:
//! the minimum over every split of their capacity, which only relaxes. Waste
//! d = S - pool - live is implicit, so the state is (e, live multiset) with a
//! Pareto set over (pool, cost): a larger pool at the same S means less waste
//! and only adds options. One window over the whole list is exact.
//! Prints the lift over the fluid LB: min of sum e(z) + 3 e(0).
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::{env, fs, process::ExitCode};

#[derive(Default)]
struct Fnv(u64);
impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        let mut h = if self.0 == 0 { 0xcbf29ce484222325 } else { self.0 };
        for b in bytes {
            h = (h ^ *b as u64).wrapping_mul(0x100000001b3);
        }
        self.0 = h;
    }
}

/// Key: e followed by the sorted live residuals. Value: Pareto list of (pool, cost).
type States = HashMap<Vec<u8>, Vec<(u16, i64)>, BuildHasherDefault<Fnv>>;

fn canon(r: u16) -> (u16, u16) {
    match r {
        1 => (0, 1),
        3 => (2, 1),
        _ => (r, 0),
    }
}

fn insert(states: &mut States, key: Vec<u8>, q: u16, cost: i64) {
    let list = states.entry(key).or_default();
    if list.iter().any(|&(q1, c1)| q1 >= q && c1 <= cost) {
        return;
    }
    list.retain(|&(q1, c1)| !(q >= q1 && cost <= c1));
    list.push((q, cost));
}

fn with_part(live: &[u8], drop: Option<usize>, part: u16) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::with_capacity(live.len() + 1);
    for (i, &r) in live.iter().enumerate() {
        if Some(i) != drop {
            v.push(r);
        }
    }
    if part > 0 {
        let pos = v.partition_point(|&r| r < part as u8);
        v.insert(pos, part as u8);
    }
    v
}

/// Returns (lift, peak number of (key, pool) points).
fn lift(w: &[u16], l: usize) -> (i64, usize) {
    let n = w.len();
    let mut suf = vec![0i64; n + 1];
    for z in (0..n).rev() {
        suf[z] = suf[z + 1] + w[z] as i64;
    }
    let s0: Vec<i64> = suf.iter().map(|&s| (100 - s % 100) % 100).collect();
    let mut states = States::default();
    states.insert(vec![0], vec![(0, 0)]);
    let mut peak = 1;
    for z in (0..n).rev() {
        if z != n - 1 && (n - 1 - z) % l == 0 {
            let mut flushed = States::default();
            for (key, list) in &states {
                let sum: u16 = key[1..].iter().map(|&r| r as u16).sum();
                for &(q, c) in list {
                    // The pool's remainder is spare room in entering trips, so
                    // a remainder of 1 or 3 is waste before it joins the live trips.
                    insert(&mut flushed, vec![key[0]], canon(canon(q).0 + sum).0, c);
                }
            }
            states = flushed;
        }
        let wz = w[z];
        let mut next = States::default();
        for (key, list) in &states {
            let s_prev = s0[z + 1] + 100 * key[0] as i64;
            let live = &key[1..];
            let step = |next: &mut States, s: i64, live: Vec<u8>, q: u16, c: i64| {
                let diff = s - s0[z];
                debug_assert!(diff >= 0 && diff % 100 == 0);
                let e = diff / 100;
                let mut k = Vec::with_capacity(live.len() + 1);
                k.push(e as u8);
                k.extend_from_slice(&live);
                insert(next, k, q, c + e);
            };
            for &(q, c) in list {
                if q >= wz {
                    step(&mut next, s_prev - wz as i64, live.to_vec(), q - wz, c);
                }
                let mut last = 0u8;
                for (i, &r) in live.iter().enumerate() {
                    if (r as u16) < wz || r == last {
                        continue;
                    }
                    last = r;
                    let (part, _) = canon(r as u16 - wz);
                    step(&mut next, s_prev - wz as i64, with_part(live, Some(i), part), q, c);
                }
                let (part, _) = canon(100 - wz);
                step(&mut next, s_prev + 100 - wz as i64, with_part(live, None, part), q, c);
            }
        }
        states = next;
        peak = peak.max(states.values().map(|v| v.len()).sum());
    }
    let best = states
        .iter()
        .flat_map(|(k, v)| v.iter().map(move |&(_, c)| c + 3 * k[0] as i64))
        .min()
        .unwrap();
    (best, peak)
}

fn weights(s: &str) -> Result<Vec<u16>, char> {
    s.trim()
        .chars()
        .map(|c| match c {
            'C' => Ok(2),
            '1'..='9' => Ok(5 * c.to_digit(10).unwrap() as u16),
            _ => Err(c),
        })
        .collect()
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let (text, rest) = match args.get(1).map(String::as_str) {
        Some("--list") if args.len() == 4 => (args[2].clone(), &args[3..]),
        Some(path) if args.len() == 3 || args.len() == 5 => {
            (fs::read_to_string(path).expect("read manifest"), &args[2..])
        }
        _ => {
            eprintln!("usage: window_lb <manifest.txt> <L> [first last] | window_lb --list <houses> <L>");
            return ExitCode::from(2);
        }
    };
    let mut w = match weights(&text) {
        Ok(w) => w,
        Err(c) => {
            eprintln!("bad house {c:?}");
            return ExitCode::FAILURE;
        }
    };
    let l: usize = rest[0].parse().expect("L");
    if rest.len() == 3 {
        let (a, b): (usize, usize) = (rest[1].parse().unwrap(), rest[2].parse().unwrap());
        w = w[a..=b].to_vec();
    }
    let t = std::time::Instant::now();
    let (best, peak) = lift(&w, l);
    println!(
        "houses {}  L {}  lift over fluid {}  peak states {}  {:.1}s",
        w.len(),
        l,
        best,
        peak,
        t.elapsed().as_secs_f64()
    );
    ExitCode::SUCCESS
}
