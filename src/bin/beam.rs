//! Usage: beam <manifest.txt> <output.json> <width> <branch> <children>
//!
//! Look-ahead solver (ticket 03). `1 1 1` reproduces exact fill.
use std::{env, fs, io::BufWriter, process::ExitCode, time::Instant};

use santa::beam::{BeamConfig, solve_beam};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let [_, input, output, width, branch, children] = args.as_slice() else {
        eprintln!("usage: beam <manifest.txt> <output.json> <width> <branch> <children>");
        return ExitCode::from(2);
    };
    let cfg = BeamConfig {
        width: width.parse().expect("width"),
        branch: branch.parse().expect("branch"),
        children: children.parse().expect("children"),
    };
    let text = fs::read_to_string(input).expect("read manifest");
    let weights = match santa::parse::parse(&text) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("bad manifest: {e}");
            return ExitCode::FAILURE;
        }
    };
    let started = Instant::now();
    let plan = solve_beam(&weights, cfg);
    eprintln!("solved in {:.1}s", started.elapsed().as_secs_f64());
    let file = fs::File::create(output).expect("create output");
    serde_json::to_writer(BufWriter::new(file), &plan).expect("write JSON");
    eprintln!("wrote {} trips to {output}", plan.len());
    ExitCode::SUCCESS
}
