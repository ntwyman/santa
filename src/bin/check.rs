//! Usage: check <manifest.txt> <plan.json>
//! Validates the plan and reports total time, lower bound and gap.
use santa::check::{integral_lower_bound, lower_bound, score, validate};
use std::{env, fs, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let [_, input, plan_path] = args.as_slice() else {
        eprintln!("usage: check <manifest.txt> <plan.json>");
        return ExitCode::from(2);
    };
    let weights = match santa::parse::parse(&fs::read_to_string(input).expect("read manifest")) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("bad manifest: {e}");
            return ExitCode::FAILURE;
        }
    };
    let plan: santa::Plan = match serde_json::from_str(&fs::read_to_string(plan_path).expect("read plan")) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("INVALID: plan is not an array of arrays of non-negative integers: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = validate(&weights, &plan) {
        eprintln!("INVALID: {e}");
        return ExitCode::FAILURE;
    }
    let (time, lb) = (score(&plan), lower_bound(&weights));
    let gap = time - lb;
    println!("VALID");
    println!("houses:      {}", weights.len());
    println!("trips:       {}", plan.len());
    println!("total time:  {time} min");
    println!("lower bound: {lb} min");
    println!("gap:         {gap} min ({:.4}%)", 100.0 * gap as f64 / lb as f64);
    let ilb = integral_lower_bound(&weights);
    println!("integral LB: {ilb} min (gap {} min)", time - ilb);
    ExitCode::SUCCESS
}
