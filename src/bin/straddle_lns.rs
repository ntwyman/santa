//! Usage: straddle_lns <manifest.txt> <in_plan.json> <out_plan.json> [flags]
//! Flags:
//!   --mode straddle|bridge|hotspot|coal|random|all  neighborhood family (default all)
//!   --max-trips N                       trips per neighborhood (default 18)
//!   --min-excess N                      min suffix excess for straddle/hotspot (default 1)
//!   --min-span N                        min trip span for bridge (default 25)
//!   --donors N                          coal mode: nearby donor trips per coal trip (default 0)
//!   --seed N                            random mode: sampler seed (default 0)
//!   --nodes N                           BnB node cap per neighborhood (default 250000)
//!   --passes N                          max outer sweeps (default 2)

use santa::straddle_lns::{NeighborhoodMode, StraddleLnsConfig, improve_straddle_lns};
use std::{env, fs, io::BufWriter, process::ExitCode, time::Instant};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!(
            "usage: straddle_lns <manifest.txt> <in_plan.json> <out_plan.json> \
             [--mode straddle|bridge|hotspot|coal|random|all] [--max-trips N] [--min-excess N] \
             [--min-span N] [--nodes N] [--passes N] [--donors N] [--seed N]"
        );
        return ExitCode::from(2);
    }
    let manifest_path = &args[1];
    let in_path = &args[2];
    let out_path = &args[3];
    let mut cfg = StraddleLnsConfig::default();

    let mut i = 4;
    while i < args.len() {
        let next_val = |idx: usize, flag: &str| -> String {
            args.get(idx + 1).cloned().unwrap_or_else(|| panic!("missing value for {flag}"))
        };
        match args[i].as_str() {
            "--mode" => {
                cfg.mode = match next_val(i, "--mode").as_str() {
                    "straddle" => NeighborhoodMode::Straddle,
                    "bridge" => NeighborhoodMode::Bridge,
                    "hotspot" => NeighborhoodMode::Hotspot,
                    "coal" => NeighborhoodMode::Coal,
                    "random" => NeighborhoodMode::Random,
                    "all" => NeighborhoodMode::All,
                    other => {
                        eprintln!("unknown mode: {other}");
                        return ExitCode::from(2);
                    }
                };
                i += 2;
            }
            "--max-trips" => {
                cfg.max_trips = next_val(i, "--max-trips").parse().expect("max-trips");
                i += 2;
            }
            "--min-excess" => {
                cfg.min_excess = next_val(i, "--min-excess").parse().expect("min-excess");
                i += 2;
            }
            "--min-span" => {
                cfg.min_span = next_val(i, "--min-span").parse().expect("min-span");
                i += 2;
            }
            "--nodes" => {
                cfg.node_limit = next_val(i, "--nodes").parse().expect("nodes");
                i += 2;
            }
            "--donors" => {
                cfg.donors = next_val(i, "--donors").parse().expect("donors");
                i += 2;
            }
            "--seed" => {
                cfg.seed = next_val(i, "--seed").parse().expect("seed");
                i += 2;
            }
            "--passes" => {
                cfg.passes = next_val(i, "--passes").parse().expect("passes");
                i += 2;
            }
            other => {
                eprintln!("unknown flag: {other}");
                return ExitCode::from(2);
            }
        }
    }

    let weights = match santa::parse::parse(&fs::read_to_string(manifest_path).expect("read manifest")) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("bad manifest: {e}");
            return ExitCode::FAILURE;
        }
    };
    let in_plan: santa::Plan =
        serde_json::from_str(&fs::read_to_string(in_path).expect("read in_plan")).expect("parse JSON");
    if let Err(e) = santa::check::validate(&weights, &in_plan) {
        eprintln!("input plan INVALID: {e}");
        return ExitCode::FAILURE;
    }

    let before = santa::check::score(&in_plan);
    let t0 = Instant::now();
    let (out_plan, stats) = improve_straddle_lns(&weights, &in_plan, cfg);
    let dt = t0.elapsed();
    let after = santa::check::score(&out_plan);

    let file = fs::File::create(out_path).expect("create out_plan");
    serde_json::to_writer(BufWriter::new(file), &out_plan).expect("write JSON");
    eprintln!(
        "straddle_lns ({:?}, max_trips={}, nodes={}): {} -> {} (saved {} min across {}/{} hoods) in {:.2}s -> {out_path}",
        cfg.mode,
        cfg.max_trips,
        cfg.node_limit,
        before,
        after,
        stats.minutes_saved,
        stats.neighborhoods_improved,
        stats.neighborhoods_tried,
        dt.as_secs_f64()
    );
    ExitCode::SUCCESS
}
