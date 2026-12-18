//! Usage: repack <manifest.txt> <in.json> <out.json> <K> [node_limit]
//! Re-packs every trip whose farthest house is below K by exact search
//! (see `santa::repack`) and writes the improved plan.
use std::{env, fs, io::BufWriter, process::ExitCode, time::Instant};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let (input, plan_in, plan_out, k, limit) = match args.as_slice() {
        [_, a, b, c, k] => (a, b, c, k, None),
        [_, a, b, c, k, l] => (a, b, c, k, Some(l)),
        _ => {
            eprintln!("usage: repack <manifest.txt> <in.json> <out.json> <K> [node_limit]");
            return ExitCode::from(2);
        }
    };
    let k: usize = k.parse().expect("K must be a number");
    let limit: u64 = limit.map_or(2_000_000_000, |l| l.parse().expect("node_limit must be a number"));
    let weights = santa::parse::parse(&fs::read_to_string(input).expect("read manifest")).expect("bad manifest");
    let plan: santa::Plan =
        serde_json::from_str(&fs::read_to_string(plan_in).expect("read plan")).expect("bad plan JSON");
    let start = Instant::now();
    let (out, r) = santa::repack::repack_tail(&weights, &plan, k, limit);
    let secs = start.elapsed().as_secs_f64();
    let file = fs::File::create(plan_out).expect("create output");
    serde_json::to_writer(BufWriter::new(file), &out).expect("write JSON");
    println!(
        "K={k} trips={} houses={} before={} after={} saved={} optimal={} nodes={} secs={secs:.2} total={}",
        r.trips_in,
        r.houses,
        r.cost_before,
        r.cost_after,
        r.cost_before - r.cost_after,
        r.proven_optimal,
        r.nodes,
        santa::check::score(&out),
    );
    ExitCode::SUCCESS
}
