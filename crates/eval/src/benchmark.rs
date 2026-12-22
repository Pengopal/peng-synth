//! Runs the engine on a public dataset at each privacy level and checks the results are good enough to release.
use crate::{
    metrics::{Csv, column_similarity, link_similarity, score},
    rng::seeded,
};
use peng_synth_engine::{
    Cell, Domain, Rows, accountant::Epsilon, infer_plan, quality_of, read_csv, synthesize, write_csv,
};
use std::{error::Error, fmt::Write, thread, time::Instant};

const LEVELS: [(&str, f64); 3] = [("Strict", 1.0), ("Balanced", 3.0), ("Detailed", 8.0)];
const SEEDS: u64 = 5;
/// The size of the usual training part of Adult. The rest is held back to test on.
const TRAIN_ROWS: usize = 29_305;

/// Averages over the seeds, for one privacy level.
#[derive(Default)]
struct Level {
    f1: f64,
    f1_without_links: f64,
    columns: f64,
    links: f64,
    kept: f64,
    expected_error: f64,
    true_error: f64,
    seconds: f64,
}

pub fn run(bytes: &[u8], target: &str, others: &[(String, Csv)]) -> Result<(String, bool), Box<dyn Error>> {
    let (train, test) = Csv::parse(bytes)?.split(TRAIN_ROWS, &mut seeded(1));
    let real_f1 = score(&train, &test, target).ok_or("the target column is missing")?;
    let levels: Vec<Level> = thread::scope(|s| {
        let work = |(_, e): &(&str, f64)| {
            let (train, test, e) = (&train, &test, *e);
            s.spawn(move || measure(train, test, target, e).map_err(|e| e.to_string()))
        };
        let handles: Vec<_> = LEVELS.iter().map(work).collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("a run crashed".into()))).collect::<Result<_, _>>()
    })?;

    let mut out = format!(
        "Trained on {} real rows and tested on {} others. Each line is the average of {SEEDS} runs.\n\n\
         | Privacy | ε | Usefulness (F1) | F1 without links | Columns match | Pairs match | Pairs kept | Expected error | True error | Seconds |\n\
         |---|---|---|---|---|---|---|---|---|---|\n| Real data | – | {real_f1:.3} | | 100% | 100% | | | | |\n",
        train.rows(),
        test.rows(),
    );
    for ((name, e), l) in LEVELS.iter().zip(&levels) {
        writeln!(
            out,
            "| {name} | {e} | {:.3} | {:.3} | {:.1}% | {:.1}% | {:.1} | {:.2}% | {:.2}% | {:.1} |",
            l.f1,
            l.f1_without_links,
            l.columns * 100.0,
            l.links * 100.0,
            l.kept,
            l.expected_error * 100.0,
            l.true_error * 100.0,
            l.seconds
        )?;
    }
    for (name, csv) in others {
        let f1 = score(csv, &test, target).ok_or("the target column is missing")?;
        let columns = column_similarity(&train, csv);
        let mean = columns.iter().map(|c| c.1).sum::<f64>() / columns.len() as f64;
        writeln!(
            out,
            "| {name} | | {f1:.3} | | {:.1}% | {:.1}% | | | | |",
            mean * 100.0,
            link_similarity(&train, csv) * 100.0
        )?;
    }

    let gates = [
        ("More budget never makes results worse", levels.is_sorted_by(|a, b| b.f1 >= a.f1 - 0.01)),
        ("Keeping links beats not keeping them", levels.iter().all(|l| l.f1 > l.f1_without_links)),
        (
            "The quality card's estimate is within a factor of 2",
            levels.iter().all(|l| (0.5..=2.0).contains(&(l.expected_error / l.true_error))),
        ),
    ];
    out.push('\n');
    for (gate, passed) in gates {
        writeln!(out, "- {gate}: {}", if passed { "pass" } else { "FAIL" })?;
    }
    Ok((out, gates.iter().all(|g| g.1)))
}

fn measure(train: &Csv, test: &Csv, target: &str, e: f64) -> Result<Level, Box<dyn Error>> {
    let real = read_csv(&train.to_bytes()?)?;
    let plan = infer_plan(&real);
    let mut sum = Level::default();
    let missing = "the target column is missing";
    for seed in 0..SEEDS {
        let started = Instant::now();
        let rng = &mut seeded(100 + seed);
        let s = synthesize(&real, &plan, Epsilon::new(e)?, Rows::Auto, rng, &mut |_, _| {})?;
        sum.seconds += started.elapsed().as_secs_f64();

        let out = Csv::parse(&write_csv(&s.table))?;
        let quality = quality_of(&s.model);
        let columns = column_similarity(train, &out);
        sum.f1 += score(&out, test, target).ok_or(missing)?;
        sum.f1_without_links += score(&out.with_columns_shuffled(rng), test, target).ok_or(missing)?;
        sum.columns += columns.iter().map(|c| c.1).sum::<f64>() / columns.len() as f64;
        sum.links += link_similarity(train, &out);
        sum.kept += quality.links.len() as f64;
        sum.expected_error +=
            quality.columns.iter().map(|c| c.expected_error).sum::<f64>() / quality.columns.len() as f64;
        sum.true_error +=
            s.model.domains.iter().map(|d| true_error(d, train, &out)).sum::<f64>() / s.model.domains.len() as f64;
    }
    let n = SEEDS as f64;
    Ok(Level {
        f1: sum.f1 / n,
        f1_without_links: sum.f1_without_links / n,
        columns: sum.columns / n,
        links: sum.links / n,
        kept: sum.kept / n,
        expected_error: sum.expected_error / n,
        true_error: sum.true_error / n,
        seconds: sum.seconds / n,
    })
}

/// The share of rows in the wrong cell, using the engine's own cells, so it can be compared with the quality card.
fn true_error(d: &Domain, real: &Csv, synthetic: &Csv) -> f64 {
    let shares = |csv: &Csv| {
        let column = csv.column(&d.spec.name).unwrap_or_default();
        let mut shares = vec![0.0; d.cells.len()];
        for v in column {
            if let Some(s) = cell_of(d, v).and_then(|i| shares.get_mut(i)) {
                *s += 1.0 / column.len() as f64;
            }
        }
        shares
    };
    shares(real).iter().zip(shares(synthetic)).map(|(a, b)| (a - b).abs()).sum::<f64>() / 2.0
}

fn cell_of(d: &Domain, v: &str) -> Option<usize> {
    let find = |test: &dyn Fn(&Cell) -> bool| d.cells.iter().position(test);
    if v.is_empty() {
        return find(&|c| *c == Cell::Missing);
    }
    if let Some(i) = find(&|c| matches!(c, Cell::Value(x) if x == v)) {
        return Some(i);
    }
    let units = v.parse::<f64>().ok().map(|x| (x * 10f64.powi(d.spec.decimals.into())).round() as i64);
    units
        .filter(|u| *u == 0)
        .and_then(|_| find(&|c| *c == Cell::Zero))
        .or_else(|| {
            let ends = |c: &Cell| {
                if let Cell::Range { lo, width, fine } = c { Some(lo + width * fine.len() as i64) } else { None }
            };
            let last = d.cells.iter().filter_map(ends).max()? - 1;
            let u = units?.min(last);
            find(&|c| ends(c).is_some_and(|end| u < end))
        })
        .or_else(|| find(&|c| *c == Cell::Other))
}
