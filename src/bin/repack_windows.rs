//! Usage: repack_windows <manifest.txt> <in.json> <out.json> <window> <step> <node_limit> [passes]
//! Slides an exact re-pack window of `window` trips along the whole road,
//! repeating up to `passes` times (default 1) with shifted alignment, and
//! stopping early once a pass saves nothing.
use std::{env, fs, io::BufWriter, process::ExitCode, time::Instant};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let (input, plan_in, plan_out, window, step, limit, passes) = match args.as_slice() {
        [_, a, b, c, w, s, l] => (a, b, c, w, s, l, "1"),
        [_, a, b, c, w, s, l, p] => (a, b, c, w, s, l, p.as_str()),
        _ => {
            eprintln!("usage: repack_windows <manifest.txt> <in.json> <out.json> <window> <step> <node_limit> [passes]");
            return ExitCode::from(2);
        }
    };
    let num = |s: &str| -> u64 { s.parse().expect("numeric argument") };
    let (window, step, limit, passes) = (num(window) as usize, num(step) as usize, num(limit), num(passes));
    let weights = santa::parse::parse(&fs::read_to_string(input).expect("read manifest")).expect("bad manifest");
    let mut plan: santa::Plan =
        serde_json::from_str(&fs::read_to_string(plan_in).expect("read plan")).expect("bad plan JSON");
    let start = Instant::now();
    for pass in 0..passes {
        let offset = (pass as usize * (step / 2 + 1)) % step;
        let (out, saved) = santa::repack::repack_windows(&weights, &plan, window, step, offset, limit);
        plan = out;
        println!(
            "pass={pass} window={window} step={step} offset={offset} nodes={limit} saved={saved} total={} secs={:.1}",
            santa::check::score(&plan),
            start.elapsed().as_secs_f64()
        );
        if saved == 0 {
            break;
        }
    }
    let file = fs::File::create(plan_out).expect("create output");
    serde_json::to_writer(BufWriter::new(file), &plan).expect("write JSON");
    ExitCode::SUCCESS
}
