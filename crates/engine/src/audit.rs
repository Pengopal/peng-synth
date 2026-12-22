//! An attack on the engine itself. It plays an attacker who knows everyone's row but one, and tries to tell whether
//! that last person was in the file. If they could do better than the guarantee allows, the guarantee would be false.
use crate::{
    RealTable,
    accountant::{Budget, Epsilon, split_budget},
    synthesize::{Rows, run},
    table::Table,
    testing::seeded,
    types::{ColumnSpec, Plan, Role},
};
use statrs::distribution::{Beta, ContinuousCDF};

const RUNS: u64 = 2000;
const CONFIDENCE: f64 = 0.999;

/// 200 ordinary rows, and perhaps one person with a value nobody else has.
fn file(with_target: bool) -> RealTable {
    let mut job: Vec<String> = (0..200).map(|i| ["nurse", "teacher"][i % 2].into()).collect();
    let mut shift: Vec<String> = (0..200).map(|i| ["day", "night", "late"][i % 3].into()).collect();
    if with_target {
        job.push("astronaut".into());
        shift.push("never".into());
    }
    RealTable(Table { names: vec!["job".into(), "shift".into()], rows: job.len(), columns: vec![job, shift] })
}

/// How often the target's value comes out, over many runs. Marked public, so that the threshold can't hide it and only
/// the noise protects it.
fn outputs(with_target: bool, budget: &Budget) -> Vec<usize> {
    let public = |name: &str, values: &[&str]| ColumnSpec {
        public_values: Some(values.iter().map(|v| (*v).into()).collect()),
        ..ColumnSpec::new(name, Role::Category)
    };
    let columns =
        vec![public("job", &["nurse", "teacher", "astronaut"]), public("shift", &["day", "night", "late", "never"])];
    let (plan, table) = (Plan { columns, person: None }, file(with_target));
    let once = |seed: u64| {
        let rng = &mut seeded(seed * 2 + u64::from(with_target));
        let (out, _) = run(&table, &plan, budget, Rows::Exactly(5000), rng, &mut |_, _| {}).unwrap();
        out.0.columns[0].iter().filter(|v| *v == "astronaut").count()
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2)) as u64;
    std::thread::scope(|s| {
        let once = &once;
        let work = |t| s.spawn(move || (t..RUNS).step_by(threads as usize).map(once).collect::<Vec<_>>());
        let handles: Vec<_> = (0..threads).map(work).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// A lower bound on a proportion that is right 99.9% of the time (Clopper–Pearson).
fn at_least(hits: usize, n: usize) -> f64 {
    if hits == 0 { 0.0 } else { Beta::new(hits as f64, (n - hits + 1) as f64).unwrap().inverse_cdf(1.0 - CONFIDENCE) }
}

/// The privacy level that an attack proves was used up. The attack says "they were in the file" when the count is on
/// the given side of the threshold.
fn proven_epsilon(with: &[usize], without: &[usize], attack: (usize, bool)) -> f64 {
    let yes = |n: &&usize| (**n >= attack.0) == attack.1;
    let hits = |runs: &[usize]| runs.iter().filter(yes).count();
    let right = at_least(hits(with), with.len());
    let wrong = 1.0 - at_least(without.len() - hits(without), without.len());
    ((right - 1e-6) / wrong).max(f64::MIN_POSITIVE).ln()
}

/// Finds the best attack on half the runs and measures it on the other half, so that luck doesn't count as skill.
fn audit(budget: &Budget) -> f64 {
    let (with, without) = (outputs(true, budget), outputs(false, budget));
    let ((train_with, test_with), (train_without, test_without)) =
        (with.split_at(with.len() / 2), without.split_at(without.len() / 2));
    let attacks = train_with.iter().chain(train_without).flat_map(|n| [(*n, true), (*n, false)]);
    let best = attacks.max_by(|a, b| {
        proven_epsilon(train_with, train_without, *a).total_cmp(&proven_epsilon(train_with, train_without, *b))
    });
    proven_epsilon(test_with, test_without, best.unwrap())
}

#[test]
fn the_best_attack_stays_within_the_guarantee() {
    let budget = split_budget(Epsilon::new(1.0).unwrap(), false);
    let proven = audit(&budget);
    eprintln!("proven epsilon {proven:.3} of 1");
    assert!(proven <= 1.0, "the attack proves ε ≥ {proven}");
}

/// The same attack on an engine that adds almost no noise. If this didn't succeed, the test above would mean nothing.
#[test]
fn the_same_attack_catches_an_engine_without_noise() {
    let b = split_budget(Epsilon::new(1.0).unwrap(), false);
    let broken = Budget { range: 0.0, one_way: b.one_way * 1e6, select: b.select * 1e6, pairs: b.pairs * 1e6 };
    let proven = audit(&broken);
    eprintln!("proven epsilon without noise {proven:.3}");
    assert!(proven > 1.0, "the attack only proves ε ≥ {proven}");
}
