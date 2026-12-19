//! Usage: crossover <manifest.txt> <out_plan.json> <plan1.json> <plan2.json> [plan3.json ...]
//! Computes the exact minimum-cost clean-cut recombination of 2+ valid plans.

use santa::crossover::crossover_plans;
use std::{env, fs, io::BufWriter, process::ExitCode, time::Instant};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: crossover <manifest.txt> <out_plan.json> <plan1.json> <plan2.json> [...]");
        return ExitCode::from(2);
    }
    let manifest_path = &args[1];
    let out_path = &args[2];
    let weights = match santa::parse::parse(&fs::read_to_string(manifest_path).expect("read manifest")) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("bad manifest: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut plans = Vec::with_capacity(args.len() - 3);
    for p_path in &args[3..] {
        let pl: santa::Plan =
            serde_json::from_str(&fs::read_to_string(p_path).expect("read plan")).expect("parse JSON");
        if let Err(e) = santa::check::validate(&weights, &pl) {
            eprintln!("input plan {p_path} INVALID: {e}");
            return ExitCode::FAILURE;
        }
        plans.push(pl);
    }

    let t0 = Instant::now();
    let (out_plan, stats) = crossover_plans(&weights, &plans);
    let dt = t0.elapsed();
    if let Err(e) = santa::check::validate(&weights, &out_plan) {
        eprintln!("BUG: crossover output INVALID: {e}");
        return ExitCode::FAILURE;
    }

    let file = fs::File::create(out_path).expect("create out_plan");
    serde_json::to_writer(BufWriter::new(file), &out_plan).expect("write JSON");
    eprintln!(
        "crossover ({} plans): {} -> {} (saved {} min, {} switches across {} shared cuts) in {:.2}s -> {out_path}",
        stats.plans_in,
        stats.best_input_score,
        stats.output_score,
        stats.minutes_saved,
        stats.switches,
        stats.shared_cuts,
        dt.as_secs_f64()
    );
    ExitCode::SUCCESS
}
