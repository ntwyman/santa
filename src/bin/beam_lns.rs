//! Usage: beam_lns <manifest.txt> <in_plan.json> <out_plan.json> [flags]
//! Flags:
//!   --stretch N           trips per ruined stretch (default 80)
//!   --width N             subset beam width (default 96)
//!   --variants N          diverse beam variants per stretch, 1..=6 (default 6)
//!   --polish-windows A,B  comma-separated polish window sizes, or "none" (default 8,12,16,20)
//!   --polish-nodes N      node cap per polish window (default 200000)
//!   --passes N            max alternating-offset sweeps (default 2)
//!   --min-gap N           skip stretches with fluid-LB gap < N (default 1)
//!   --seed N              RNG seed for jittered variants (default 42)
//!   --blocks              target exact zero-straddle blocks instead of fixed stretches
//!   --min-block N         min trip count for --blocks (default 31)
//!   --max-block N         max trip count for --blocks (default 500)
//!   --merge-pairs         in --blocks mode, also merge adjacent block pairs
//!   --pairs-only          in --blocks mode, run ONLY merged adjacent block pairs (both parities)
//!   --preset default|deep|biased variant preset (default: 6; deep/biased: 8 variants)
//!   --polish-straddle N   if > 0, run serial in-block straddle_lns with max_trips=N on survivors
//!   --polish-straddle-nodes N  node cap for in-block straddle_lns (default 1000000)
//!   --top N               if > 0, sort active blocks by gap desc and run only top N
//!   --verbose             print per-offset progress

use santa::beam_lns::{BeamLnsConfig, VariantPreset, improve_beam_lns};
use std::{env, fs, io::BufWriter, process::ExitCode, time::Instant};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!(
            "usage: beam_lns <manifest.txt> <in_plan.json> <out_plan.json> \
             [--stretch N] [--width N] [--variants N] [--polish-windows A,B|none] \
             [--polish-nodes N] [--passes N] [--min-gap N] [--seed N] [--verbose]"
        );
        return ExitCode::from(2);
    }
    let manifest_path = &args[1];
    let in_path = &args[2];
    let out_path = &args[3];
    let mut cfg = BeamLnsConfig::default();
    let mut explicit_variants = false;

    let mut i = 4;
    while i < args.len() {
        let next_val = |idx: usize, flag: &str| -> String {
            args.get(idx + 1).cloned().unwrap_or_else(|| panic!("missing value for {flag}"))
        };
        match args[i].as_str() {
            "--stretch" => {
                cfg.stretch_trips = next_val(i, "--stretch").parse().expect("stretch");
                i += 2;
            }
            "--width" => {
                cfg.beam_width = next_val(i, "--width").parse().expect("width");
                i += 2;
            }
            "--variants" => {
                cfg.variants = next_val(i, "--variants").parse().expect("variants");
                explicit_variants = true;
                i += 2;
            }
            "--polish-windows" => {
                let raw = next_val(i, "--polish-windows");
                cfg.polish_windows = if raw == "none" || raw.is_empty() {
                    Vec::new()
                } else {
                    raw.split(',').map(|s| s.parse().expect("window size")).collect()
                };
                i += 2;
            }
            "--polish-nodes" => {
                cfg.polish_nodes = next_val(i, "--polish-nodes").parse().expect("polish-nodes");
                i += 2;
            }
            "--passes" => {
                cfg.passes = next_val(i, "--passes").parse().expect("passes");
                i += 2;
            }
            "--min-gap" => {
                cfg.min_stretch_gap = next_val(i, "--min-gap").parse().expect("min-gap");
                i += 2;
            }
            "--seed" => {
                cfg.seed = next_val(i, "--seed").parse().expect("seed");
                i += 2;
            }
            "--blocks" => {
                cfg.zero_straddle_blocks = true;
                i += 1;
            }
            "--min-block" => {
                cfg.min_block_trips = next_val(i, "--min-block").parse().expect("min-block");
                i += 2;
            }
            "--max-block" => {
                cfg.max_block_trips = next_val(i, "--max-block").parse().expect("max-block");
                i += 2;
            }
            "--merge-pairs" => {
                cfg.merge_pairs = true;
                i += 1;
            }
            "--pairs-only" => {
                cfg.pairs_only = true;
                i += 1;
            }
            "--preset" => {
                let raw = next_val(i, "--preset");
                cfg.preset = match raw.as_str() {
                    "default" => VariantPreset::Default,
                    "deep" => VariantPreset::Deep,
                    "biased" => VariantPreset::Biased,
                    other => panic!("unknown preset: {other} (expected default|deep|biased)"),
                };
                if !explicit_variants && matches!(cfg.preset, VariantPreset::Deep | VariantPreset::Biased) {
                    cfg.variants = 8;
                }
                i += 2;
            }
            "--polish-straddle" => {
                cfg.polish_straddle_trips =
                    next_val(i, "--polish-straddle").parse().expect("polish-straddle");
                i += 2;
            }
            "--polish-straddle-nodes" => {
                cfg.polish_straddle_nodes = next_val(i, "--polish-straddle-nodes")
                    .parse()
                    .expect("polish-straddle-nodes");
                i += 2;
            }
            "--top" => {
                cfg.top_blocks = next_val(i, "--top").parse().expect("top");
                i += 2;
            }
            "--verbose" => {
                cfg.verbose = true;
                i += 1;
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
    let (out_plan, stats) = improve_beam_lns(&weights, &in_plan, &cfg);
    let dt = t0.elapsed();
    let after = santa::check::score(&out_plan);

    let file = fs::File::create(out_path).expect("create out_plan");
    serde_json::to_writer(BufWriter::new(file), &out_plan).expect("write JSON");
    eprintln!(
        "beam_lns (stretch={}, width={}, variants={}): {} -> {} (saved {} min in {}/{} stretches, wins={:?}) in {:.2}s -> {out_path}",
        cfg.stretch_trips,
        cfg.beam_width,
        cfg.variants,
        before,
        after,
        stats.minutes_saved,
        stats.stretches_improved,
        stats.stretches_tried,
        stats.wins_by_variant,
        dt.as_secs_f64()
    );
    ExitCode::SUCCESS
}
