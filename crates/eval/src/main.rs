//! `cargo run --release -p peng-synth-eval -- benchmark --data adult.csv [--target income] [--also name=file.csv]…`
//! `cargo run --release -p peng-synth-eval -- hero > web/src/content/hero-data.json`
//! `cargo run --release -p peng-synth-eval -- method > web/src/content/method-data.json`
mod benchmark;
mod forest;
mod hero;
mod method;
mod metrics;
mod rng;

use metrics::Csv;
use std::{env, error::Error, fs, process::ExitCode};

fn main() -> ExitCode {
    match run(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<bool, Box<dyn Error>> {
    let values = |flag: &str| {
        args.windows(2)
            .filter_map(|w| if let [f, v] = w { (f == flag).then(|| v.clone()) } else { None })
            .collect::<Vec<_>>()
    };
    let one = |flag: &str| values(flag).into_iter().next();
    match args.first().map(String::as_str) {
        Some("benchmark") => {
            let data = one("--data").ok_or("say which CSV to use with --data")?;
            let mut others = Vec::new();
            for other in values("--also") {
                let (name, path) = other.split_once('=').ok_or("write --also as name=file.csv")?;
                others.push((name.to_owned(), Csv::parse(&fs::read(path)?)?));
            }
            let target = one("--target").unwrap_or_else(|| "income".into());
            let (report, passed) = benchmark::run(&fs::read(data)?, &target, &others)?;
            println!("{report}");
            Ok(passed)
        }
        Some("hero") => {
            println!("{}", hero::run()?);
            Ok(true)
        }
        Some("method") => {
            println!("{}", method::run()?);
            Ok(true)
        }
        _ => Err("usage: peng-synth-eval benchmark --data <file.csv>, peng-synth-eval hero, or peng-synth-eval method"
            .into()),
    }
}
