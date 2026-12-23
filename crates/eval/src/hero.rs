//! The data behind the landing page's opening: the fictional clinic, and a real run of the engine on it.
use crate::{metrics::Csv, rng::seeded};
use peng_synth_engine::{Rows, accountant::Epsilon, clinic_csv, infer_plan, read_csv, synthesize, write_csv};
use serde::Serialize;
use std::error::Error;

const ROWS: usize = 20_000;
/// Balanced, the level the tool starts on.
const LEVEL: f64 = 3.0;
/// Picked once and never changed to get a nicer result.
const SEED: u64 = 1;
/// The most rows the page draws.
const DRAWN: usize = 200;
const NAME: &str = "patient_name";
/// What the visitor knows about Nadia, in the order the page says it.
const FACTS: [(&str, &str); 3] = [("area", "M4C"), ("birth_year", "1987"), ("sex", "F")];
const EVERY_FACT: usize = (1 << FACTS.len()) - 1;

#[derive(Serialize)]
struct Hero {
    epsilon: f64,
    facts: Vec<Fact>,
    /// Without the names, as in the story.
    columns: Vec<String>,
    real: Side,
    synthetic: Side,
}

#[derive(Serialize)]
struct Fact {
    column: &'static str,
    value: &'static str,
}

#[derive(Serialize)]
struct Side {
    /// How many rows match each combination of facts. Bit 0 of the position stands for the first fact, and so on.
    counts: Vec<usize>,
    /// Every row that fits all the facts or all but the last, and others spread evenly through the file.
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    /// Where the row is in its file, counting from 1.
    number: usize,
    values: Vec<String>,
}

pub fn run() -> Result<String, Box<dyn Error>> {
    let file = clinic_csv(ROWS);
    let real = read_csv(&file)?;
    let rng = &mut seeded(SEED);
    let made = synthesize(&real, &infer_plan(&real), Epsilon::new(LEVEL)?, Rows::Auto, rng, &mut |_, _| {})?;
    let (real, synthetic) = (Csv::parse(&file)?, Csv::parse(&write_csv(&made.table))?);
    let hero = Hero {
        epsilon: LEVEL,
        facts: FACTS.iter().map(|&(column, value)| Fact { column, value }).collect(),
        columns: real.names.iter().filter(|n| *n != NAME).cloned().collect(),
        real: side(&real),
        synthetic: side(&synthetic),
    };
    Ok(serde_json::to_string(&hero)?)
}

fn side(file: &Csv) -> Side {
    let known: Vec<usize> = (0..file.rows()).map(|r| facts_true_of(file, r)).collect();
    let counts = (0..=EVERY_FACT).map(|asked| known.iter().filter(|k| *k & asked == asked).count()).collect();

    // Every match, then every row that only the last fact rules out, then an even spread.
    let mut drawn: Vec<usize> = (0..file.rows()).filter(|r| known.get(*r) == Some(&EVERY_FACT)).collect();
    let near = (0..file.rows()).filter(|r| known.get(*r).is_some_and(|k| k & 0b11 == 0b11 && *k != EVERY_FACT));
    drawn.extend(near);
    let left = DRAWN.saturating_sub(drawn.len());
    let spread: Vec<usize> =
        (0..left).map(|i| (2 * i + 1) * file.rows() / (2 * left)).filter(|r| !drawn.contains(r)).collect();
    drawn.extend(spread);
    drawn.sort_unstable();
    Side { counts, rows: drawn.into_iter().map(|r| Row { number: r + 1, values: values(file, r) }).collect() }
}

fn facts_true_of(file: &Csv, row: usize) -> usize {
    FACTS
        .iter()
        .enumerate()
        .filter(|(_, (column, value))| file.column(column).and_then(|c| c.get(row)).is_some_and(|v| v == value))
        .map(|(bit, _)| 1 << bit)
        .sum()
}

fn values(file: &Csv, row: usize) -> Vec<String> {
    let kept = file.names.iter().zip(&file.columns).filter(|(name, _)| *name != NAME);
    kept.filter_map(|(_, column)| column.get(row).cloned()).collect()
}
