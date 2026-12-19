//! Usage: balanced_beam <manifest.txt> <output.json> [flags]
//! Flags:
//!   --width N          beam width (default 64)
//!   --branch N         branching factor per pick (default 3)
//!   --children N       max candidate trips per state for primary opener (default 32)
//!   --skip-opener      alias for --openers 2
//!   --openers K        distinct-weight candidate openers per state (default 1)
//!   --opener-window W  farthest remaining houses scanned for openers (default 12)
//!   --alt-children M   max candidate trips per alternate opener (default children/2)
//!   --lag-w F          pending-house lag penalty weight (default 0.0)
//!   --coal-w F         coal skew/drought penalty weight (default 0.0)
//!   --heavy-w F        heavy-vs-small filler skew penalty weight (default 0.0)
//!   --rollout N        greedy exact-fill rollout trips for re-ranking (default 0)
//!   --rollout-top N    candidates to evaluate with rollout (default 3*width)
//!   --coal-bundles     branch explicitly over atomic 0/5/10 farthest-coal bundles
//!   --coal-mod5        break g+h ties by unserved coal in pend, then Reverse(g)

use santa::balanced_beam::{BalancedBeamConfig, solve_balanced_beam};
use std::{env, fs, io::BufWriter, process::ExitCode, time::Instant};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "usage: balanced_beam <manifest.txt> <output.json> [--width N] [--branch N] [--children N] \
             [--skip-opener] [--openers K] [--opener-window W] [--alt-children M] \
             [--lag-w F] [--coal-w F] [--heavy-w F] [--rollout N] [--rollout-top N]"
        );
        return ExitCode::from(2);
    }
    let input = &args[1];
    let output = &args[2];
    let mut cfg = BalancedBeamConfig::default();

    let mut i = 3;
    while i < args.len() {
        let next_val = |idx: usize, flag: &str| -> String {
            args.get(idx + 1).cloned().unwrap_or_else(|| panic!("missing value for {flag}"))
        };
        match args[i].as_str() {
            "--width" => {
                cfg.width = next_val(i, "--width").parse().expect("width");
                i += 2;
            }
            "--branch" => {
                cfg.branch = next_val(i, "--branch").parse().expect("branch");
                i += 2;
            }
            "--children" => {
                cfg.children = next_val(i, "--children").parse().expect("children");
                i += 2;
            }
            "--skip-opener" => {
                cfg.allow_skip_opener = true;
                i += 1;
            }
            "--openers" => {
                cfg.openers = next_val(i, "--openers").parse().expect("openers");
                i += 2;
            }
            "--opener-window" => {
                cfg.opener_window = next_val(i, "--opener-window").parse().expect("opener-window");
                i += 2;
            }
            "--alt-children" => {
                cfg.alt_children = next_val(i, "--alt-children").parse().expect("alt-children");
                i += 2;
            }
            "--lag-w" => {
                cfg.lag_weight = next_val(i, "--lag-w").parse().expect("lag-w");
                i += 2;
            }
            "--coal-w" => {
                cfg.coal_skew_weight = next_val(i, "--coal-w").parse().expect("coal-w");
                i += 2;
            }
            "--heavy-w" => {
                cfg.heavy_skew_weight = next_val(i, "--heavy-w").parse().expect("heavy-w");
                i += 2;
            }
            "--rollout" => {
                cfg.rollout_trips = next_val(i, "--rollout").parse().expect("rollout");
                i += 2;
            }
            "--rollout-top" => {
                cfg.rollout_top = next_val(i, "--rollout-top").parse().expect("rollout-top");
                i += 2;
            }
            "--coal-bundles" => {
                cfg.coal_bundles = true;
                i += 1;
            }
            "--coal-mod5" => {
                cfg.coal_mod5 = true;
                i += 1;
            }
            other => {
                eprintln!("unknown flag: {other}");
                return ExitCode::from(2);
            }
        }
    }

    let weights = match santa::parse::parse(&fs::read_to_string(input).expect("read manifest")) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("bad manifest: {e}");
            return ExitCode::FAILURE;
        }
    };
    let t0 = Instant::now();
    let plan = solve_balanced_beam(&weights, cfg);
    let dt = t0.elapsed();
    let file = fs::File::create(output).expect("create output");
    serde_json::to_writer(BufWriter::new(file), &plan).expect("write JSON");
    eprintln!(
        "balanced_beam ({cfg:?}): {} trips, score {} in {:.2}s -> {output}",
        plan.len(),
        santa::check::score(&plan),
        dt.as_secs_f64()
    );
    ExitCode::SUCCESS
}
