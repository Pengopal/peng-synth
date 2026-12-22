//! The whole pipeline, from a table of real people to a synthetic one.
use crate::{
    EngineError, RealTable, SyntheticTable, VERSION,
    accountant::{Budget, DELTA, Epsilon, rho_for, split_budget, worst_case_guess},
    consistency::{Model, make_consistent},
    decode::decode,
    domain::{build_domains, cap_rows, needs_ranges},
    gum::build_rows,
    random::RandomSource,
    select::{choose_pairs, measure_pairs},
    table::MAX_ROWS,
    types::{Plan, Role},
};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    ReadingColumns,
    AddingNoise,
    ChoosingLinks,
    BuildingRows,
}

/// What was promised, for the screen and the data sheet.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct Certificate {
    pub epsilon: f64,
    pub delta: f64,
    pub rho: f64,
    pub worst_case_guess: f64,
    pub rows_per_person: u32,
    pub created_with: String,
}

/// The result. It never includes the real number of rows, or anything else that wasn't made private first.
#[derive(Debug, Clone, PartialEq)]
pub struct Synthetic {
    pub table: SyntheticTable,
    pub certificate: Certificate,
    pub model: Model,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rows {
    /// About as many as the original, from a private count.
    Auto,
    Exactly(u32),
}

pub fn synthesize(
    t: &RealTable,
    plan: &Plan,
    e: Epsilon,
    rows: Rows,
    rng: &mut impl RandomSource,
    on_progress: &mut dyn FnMut(Stage, f64),
) -> Result<Synthetic, EngineError> {
    let budget = split_budget(e, needs_ranges(plan));
    let (table, model) = run(t, plan, &budget, rows, rng, on_progress)?;
    let rho = rho_for(e);
    let certificate = Certificate {
        epsilon: e.get(),
        delta: DELTA,
        rho,
        worst_case_guess: worst_case_guess(rho),
        rows_per_person: rows_per_person(plan),
        created_with: format!("PengSynth {VERSION}"),
    };
    Ok(Synthetic { table, certificate, model })
}

fn rows_per_person(plan: &Plan) -> u32 {
    plan.person.as_ref().map_or(1, |p| p.max_rows)
}

/// Spends exactly the budget it is given. Real rows are used up to `measure_pairs` and never after.
pub(crate) fn run(
    t: &RealTable,
    plan: &Plan,
    budget: &Budget,
    rows: Rows,
    rng: &mut impl RandomSource,
    on_progress: &mut dyn FnMut(Stage, f64),
) -> Result<(SyntheticTable, Model), EngineError> {
    if plan.columns.iter().all(|c| c.role == Role::Drop) {
        return Err(EngineError::BadPlan("keep at least one column".into()));
    }
    if let Rows::Exactly(n) = rows
        && !(1..=MAX_ROWS).contains(&(n as usize))
    {
        return Err(EngineError::BadPlan(format!("the number of rows must be between 1 and {MAX_ROWS}")));
    }
    let k = rows_per_person(plan);

    on_progress(Stage::ReadingColumns, 0.0);
    let capped = cap_rows(t, plan.person.as_ref(), rng)?;
    on_progress(Stage::AddingNoise, 0.0);
    let encoded = build_domains(&capped, plan, budget, k, rng)?;
    on_progress(Stage::ChoosingLinks, 0.0);
    let chosen = choose_pairs(&encoded, budget.select, budget.pairs, k, rng)?;
    let pairs = measure_pairs(&encoded, &chosen, budget.pairs, k, rng)?;

    // Everything below works from private numbers only.
    let model = make_consistent(encoded.domains, encoded.total, pairs);
    let rows = match rows {
        Rows::Auto => (model.total.round() as usize).clamp(1, MAX_ROWS),
        Rows::Exactly(n) => n as usize,
    };
    on_progress(Stage::BuildingRows, 0.0);
    let codes = build_rows(&model, rows, rng, &mut |f| on_progress(Stage::BuildingRows, f));
    Ok((decode(&codes, rows, &model.domains, plan, rng), model))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{infer_plan, read_csv, testing::seeded, types::Role, write_csv};

    fn run(csv: &str, e: f64, rows: Rows, seed: u64) -> Result<Synthetic, EngineError> {
        let t = read_csv(csv.as_bytes()).unwrap();
        synthesize(&t, &infer_plan(&t), Epsilon::new(e).unwrap(), rows, &mut seeded(seed), &mut |_, _| {})
    }
    fn people(n: usize) -> String {
        let row = |i: usize| format!("{},{},2024-0{}-15\n", ["nurse", "teacher"][i % 2], 20 + (i * 7) % 50, 1 + i % 9);
        format!("job,age,seen\n{}", (0..n).map(row).collect::<String>())
    }

    #[test]
    fn the_result_has_the_rows_and_columns_that_were_asked_for() {
        let s = run(&people(1000), 3.0, Rows::Exactly(5000), 1).unwrap();
        assert_eq!(s.table.rows(), 5000);
        assert_eq!(s.table.names(), ["job", "age", "seen"]);
        assert_eq!(read_csv(&write_csv(&s.table)).unwrap().rows(), 5000);
        let c = &s.certificate;
        assert_eq!((c.epsilon, c.delta, c.rows_per_person), (3.0, 1e-6, 1));
        assert!((c.rho - 0.140859).abs() < 1e-6 && (c.worst_case_guess - 0.6327).abs() < 1e-4);
    }

    #[test]
    fn by_default_the_number_of_rows_is_close_but_not_exact() {
        let sizes: Vec<usize> = (0..20).map(|s| run(&people(1000), 1.0, Rows::Auto, s).unwrap().table.rows()).collect();
        assert!(sizes.iter().all(|n| (700..1300).contains(n)), "{sizes:?}");
        assert!(sizes.iter().any(|n| *n != 1000));
    }

    #[test]
    fn awkward_files_still_work() {
        let gaps = format!("job,note\n{}", "nurse,\n".repeat(50));
        for csv in ["age\n30\n40\n50\n", "job,age\nnurse,30\n", &gaps, "id\n1\n2\n3\n"] {
            for seed in 0..20 {
                let s = run(csv, 1.0, Rows::Exactly(100), seed).unwrap();
                assert_eq!(s.table.rows(), 100, "{csv}");
                assert!(s.table.preview(100).iter().all(|r| r.len() == s.table.names().len()));
            }
        }
    }

    #[test]
    fn impossible_requests_are_refused() {
        for n in [0, 500_001] {
            assert!(matches!(run(&people(10), 1.0, Rows::Exactly(n), 1), Err(EngineError::BadPlan(_))));
        }
        let t = read_csv(b"a\n1\n").unwrap();
        let plan = Plan { columns: vec![crate::types::ColumnSpec::new("a", Role::Drop)], person: None };
        let e = Epsilon::new(1.0).unwrap();
        assert!(synthesize(&t, &plan, e, Rows::Auto, &mut seeded(1), &mut |_, _| {}).is_err());
    }

    #[test]
    fn every_run_is_different() {
        let table = |seed| run(&people(1000), 3.0, Rows::Exactly(100), seed).unwrap().table;
        assert_ne!(table(1), table(2));
        assert_eq!(table(1), table(1));
    }

    #[test]
    fn a_planted_secret_never_comes_out() {
        let csv = people(1000) + "SECRET-7731,34,2024-02-15\n";
        for seed in 0..200 {
            let out = write_csv(&run(&csv, 8.0, Rows::Exactly(1000), seed).unwrap().table);
            assert!(!String::from_utf8(out).unwrap().contains("SECRET"), "seed {seed}");
        }
    }

    #[test]
    fn progress_goes_through_every_stage_in_order() {
        let t = read_csv(people(500).as_bytes()).unwrap();
        let mut seen = Vec::new();
        let e = Epsilon::new(3.0).unwrap();
        synthesize(&t, &infer_plan(&t), e, Rows::Auto, &mut seeded(1), &mut |s, f| seen.push((s, f))).unwrap();
        assert!(seen.is_sorted_by(|a, b| a <= b), "{seen:?}");
        assert_eq!(seen.first().unwrap().0, Stage::ReadingColumns);
        assert_eq!(seen.last(), Some(&(Stage::BuildingRows, 1.0)));
    }
}
