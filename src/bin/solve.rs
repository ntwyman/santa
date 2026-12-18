//! Usage: solve <manifest.txt> <output.json>
use std::{env, fs, io::BufWriter, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let [_, input, output] = args.as_slice() else {
        eprintln!("usage: solve <manifest.txt> <output.json>");
        return ExitCode::from(2);
    };
    let text = fs::read_to_string(input).expect("read manifest");
    let weights = match santa::parse::parse(&text) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("bad manifest: {e}");
            return ExitCode::FAILURE;
        }
    };
    let plan = santa::solve::solve(&weights);
    let file = fs::File::create(output).expect("create output");
    serde_json::to_writer(BufWriter::new(file), &plan).expect("write JSON");
    eprintln!("wrote {} trips to {output}", plan.len());
    ExitCode::SUCCESS
}
