//! Usage: improve <manifest.txt> <plan.json> <output.json> [key=value ...]
//! Runs the improvement pass on an existing plan: pair re-splits, and with
//! `window=` the exact window re-pack (the one window re-pack binary).
//! Keys: radius, sideways, seed, moves, t0, t1, window (comma-separated
//! sizes), states (node budget per window), threads (see
//! `santa::improve::Options` and `santa::repack::repack_windows`).
use santa::improve::{Options, improve};
use std::{env, fs, io::BufWriter, process::ExitCode, time::Instant};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!(
            "usage: improve <manifest.txt> <plan.json> <output.json> [radius=N sideways=N seed=N moves=N t0=F t1=F window=N,N.. states=N threads=N]"
        );
        return ExitCode::from(2);
    }
    let weights = santa::parse::parse(&fs::read_to_string(&args[1]).expect("read manifest"))
        .expect("bad manifest");
    let plan: santa::Plan =
        serde_json::from_str(&fs::read_to_string(&args[2]).expect("read plan")).expect("bad plan");
    let mut opts = Options::default();
    for kv in &args[4..] {
        let (k, v) = kv.split_once('=').expect("expected key=value");
        match k {
            "radius" => opts.radius = v.parse().expect("radius"),
            "sideways" => opts.sideways_rounds = v.parse().expect("sideways"),
            "seed" => opts.seed = v.parse().expect("seed"),
            "moves" => opts.anneal_moves = v.parse().expect("moves"),
            "t0" => opts.t_start = v.parse().expect("t0"),
            "t1" => opts.t_end = v.parse().expect("t1"),
            "window" => {
                opts.windows = v.split(',').map(|x| x.parse().expect("window")).collect();
            }
            "threads" => opts.threads = v.parse().expect("threads"),
            "states" => opts.window_states = v.parse().expect("states"),
            _ => panic!("unknown key {k}"),
        }
    }
    opts.verbose = true;
    let before = santa::check::score(&plan);
    let start = Instant::now();
    eprintln!("{opts:?}");
    let (plan, stats) = improve(&weights, plan, opts);
    let after = santa::check::score(&plan);
    eprintln!("{stats:?}");
    eprintln!(
        "score {before} -> {after} (saved {}) in {:.1?}",
        before - after,
        start.elapsed()
    );
    let file = fs::File::create(&args[3]).expect("create output");
    serde_json::to_writer(BufWriter::new(file), &plan).expect("write JSON");
    ExitCode::SUCCESS
}
