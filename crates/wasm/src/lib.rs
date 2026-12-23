//! The only part of the project that knows it runs in a browser. It passes messages between the page and the engine and
//! decides nothing itself.
use peng_synth_engine::{
    Certificate, Chart, EngineError, Quality, RealTable, Rows, Stage,
    accountant::{self, Epsilon, Total},
    almost_numbers, charts, clinic_csv, data_sheet, first_row_looks_like_data, infer_plan,
    mechanisms::noisy_counts,
    quality_of,
    random::RandomSource,
    read_csv, read_csv_without_names, readings, smallest_group, synthesize,
    types::{ColumnSpec, FakeKind, Person, Plan, Role},
    write_csv,
};
use random::BrowserRandom;
use serde::Serialize;
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::*;

mod random;

const PREVIEW_ROWS: usize = 20;
const EXAMPLES: usize = 3;
/// How many rows to look through for examples.
const LOOK_THROUGH: usize = 200;
const SAMPLE_ROWS: usize = 20_000;
const SAMPLE_NAME: &str = "clinic_visits.csv";
/// A value in fewer rows than this gets a warning before it can be made public.
const FEW_ROWS: usize = 10;
/// The engine's own limit on a public list.
const MOST_PUBLIC_VALUES: usize = 250;
const USUAL_ROWS_PER_PERSON: u32 = 5;

/// What the person sees about their own file, on their own screen, before anything runs.
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub file_name: String,
    pub rows: usize,
    pub plan: Plan,
    /// Every way each column could be read. The one in `plan` is the best guess.
    pub readings: Vec<Vec<ColumnSpec>>,
    /// A few different values from each column.
    pub examples: Vec<Vec<String>>,
    /// How many rows have nothing in each column. If it tells people apart, those rows are left out.
    pub gaps: Vec<usize>,
    /// Columns of amounts, such as `$52,300`, that can't be read as numbers until the symbols are gone.
    pub almost_numbers: Vec<bool>,
    /// The column names look like somebody's details, so the file may have no names.
    pub names_look_like_data: bool,
}

/// The different values in a column, to start a public list from.
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub values: Vec<String>,
    /// The ones only a few rows have. Making one public could point at somebody.
    pub rare: Vec<String>,
}

/// Everything about a result except the file itself. All of it is safe to share.
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub rows: usize,
    pub names: Vec<String>,
    pub preview: Vec<Vec<String>>,
    pub charts: Vec<Chart>,
    pub certificate: Certificate,
    pub quality: Quality,
    pub data_sheet: String,
}

/// One open file.
#[wasm_bindgen]
pub struct Session {
    table: RealTable,
    file_name: String,
}

#[wasm_bindgen]
impl Session {
    /// `has_names` is false if the first row is already data.
    pub fn open(bytes: &[u8], file_name: String, has_names: bool) -> Result<Session, JsError> {
        let table = if has_names { read_csv(bytes)? } else { read_csv_without_names(bytes)? };
        Ok(Session { table, file_name })
    }

    pub fn sample() -> Result<Session, JsError> {
        Self::open(&clinic_csv(SAMPLE_ROWS), SAMPLE_NAME.into(), true)
    }

    pub fn overview(&self) -> Result<Ts<Overview>, JsError> {
        let mut plan = infer_plan(&self.table);
        // An ID that appears twice means one person has several rows. Names are left out: two people can share one.
        let is_id = |kind: Option<FakeKind>| !matches!(kind, None | Some(FakeKind::Name));
        plan.person = plan
            .columns
            .iter()
            .find(|c| c.role == Role::Identifier && is_id(c.fake) && self.table.repeats(&c.name))
            .map(|c| Person { column: c.name.clone(), max_rows: USUAL_ROWS_PER_PERSON });
        let overview = Overview {
            file_name: self.file_name.clone(),
            rows: self.table.rows(),
            examples: examples(&self.table),
            readings: readings(&self.table),
            gaps: self.table.names().iter().map(|n| self.table.gaps(n)).collect(),
            almost_numbers: almost_numbers(&self.table),
            names_look_like_data: first_row_looks_like_data(&self.table),
            plan,
        };
        Ok(overview.into_ts()?)
    }

    /// The different values in a column. Undefined if there are too many.
    pub fn values(&self, column: &str) -> Result<Option<Ts<Listed>>, JsError> {
        Ok(listed(&self.table, column).map(|l| l.into_ts()).transpose()?)
    }

    pub fn run(
        &self,
        plan: Ts<Plan>,
        epsilon: f64,
        rows: Option<u32>,
        on_progress: &js_sys::Function,
    ) -> Result<Run, JsError> {
        let plan = plan.to_rust()?;
        let mut report = |stage: Stage, done: f64| {
            // A page that can't show progress is no reason to stop.
            if let Ok(stage) = stage.into_js() {
                let _ = on_progress.call2(&JsValue::NULL, &stage, &done.into());
            }
        };
        let rows = rows.map_or(Rows::Auto, Rows::Exactly);
        let rng = &mut BrowserRandom::new();
        let made = synthesize(&self.table, &plan, Epsilon::new(epsilon)?, rows, rng, &mut report)?;
        let quality = quality_of(&made.model);
        let summary = Summary {
            rows: made.table.rows(),
            names: made.table.names().to_vec(),
            preview: made.table.preview(PREVIEW_ROWS),
            charts: charts(&made.table, &plan),
            data_sheet: data_sheet(&made.certificate, &quality, &plan, &synthetic_name(&self.file_name)),
            certificate: made.certificate,
            quality,
        };
        Ok(Run { csv: write_csv(&made.table), summary })
    }
}

/// A finished run.
#[wasm_bindgen]
pub struct Run {
    csv: Vec<u8>,
    summary: Summary,
}

#[wasm_bindgen]
impl Run {
    pub fn summary(&self) -> Result<Ts<Summary>, JsError> {
        Ok(self.summary.into_ts()?)
    }

    /// The synthetic file, and the end of this run.
    pub fn into_csv(self) -> Vec<u8> {
        self.csv
    }
}

/// What several runs on the same file add up to.
#[wasm_bindgen(js_name = totalAfter)]
pub fn total_after(epsilons: Vec<f64>) -> Result<Ts<Total>, JsError> {
    let runs = epsilons.into_iter().map(Epsilon::new).collect::<Result<Vec<_>, _>>()?;
    Ok(accountant::total_after(&runs).into_ts()?)
}

/// What a privacy level means for one plan, before anything runs.
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub epsilon: f64,
    pub worst_case_guess: f64,
    /// About how many rows a category needs to keep its name. Null if no category can be hidden.
    pub smallest_group: Option<f64>,
}

#[wasm_bindgen(js_name = levelFor)]
pub fn level_for(plan: Ts<Plan>, epsilon: f64) -> Result<Ts<Level>, JsError> {
    let e = Epsilon::new(epsilon)?;
    let worst_case_guess = accountant::worst_case_guess(accountant::rho_for(e));
    Ok(Level { epsilon, worst_case_guess, smallest_group: smallest_group(&plan.to_rust()?, e) }.into_ts()?)
}

/// One count, published several times over, for the guessing game on the landing page.
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct Published {
    pub counts: Vec<f64>,
    pub worst_case_guess: f64,
}

#[wasm_bindgen(js_name = publish)]
pub fn publish(count: u32, epsilon: f64, times: usize) -> Result<Ts<Published>, JsError> {
    Ok(published(count, epsilon, times, &mut BrowserRandom::new())?.into_ts()?)
}

/// Each count gets the whole privacy budget, as if it were the only thing ever published. In the tool, counts share it.
fn published(count: u32, epsilon: f64, times: usize, rng: &mut impl RandomSource) -> Result<Published, EngineError> {
    let rho = accountant::rho_for(Epsilon::new(epsilon)?);
    let counts = noisy_counts(&vec![count; times], rho, 1, rng)?.values;
    Ok(Published { counts, worst_case_guess: accountant::worst_case_guess(rho) })
}

fn listed(t: &RealTable, column: &str) -> Option<Listed> {
    let values = t.values(column, MOST_PUBLIC_VALUES)?;
    let rare = values.iter().filter(|(_, rows)| *rows < FEW_ROWS).map(|(v, _)| (*v).to_owned()).collect();
    Some(Listed { values: values.into_iter().map(|(v, _)| v.to_owned()).collect(), rare })
}

/// `visits.csv` becomes `visits-synthetic.csv`.
fn synthetic_name(file_name: &str) -> String {
    let stem = file_name.rsplit_once('.').map_or(file_name, |(stem, _)| stem);
    format!("{stem}-synthetic.csv")
}

fn examples(t: &RealTable) -> Vec<Vec<String>> {
    let mut examples = vec![Vec::new(); t.names().len()];
    for row in t.preview(LOOK_THROUGH) {
        for (found, value) in examples.iter_mut().zip(row) {
            if found.len() < EXAMPLES && !value.is_empty() && !found.contains(&value) {
                found.push(value);
            }
        }
    }
    examples
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_output_is_named_after_the_input() {
        assert_eq!(synthetic_name("visits.csv"), "visits-synthetic.csv");
        assert_eq!(synthetic_name("2024.q1.csv"), "2024.q1-synthetic.csv");
        assert_eq!(synthetic_name("visits"), "visits-synthetic.csv");
    }

    #[test]
    fn a_published_count_is_noisy_but_centred_on_the_truth() {
        let p = published(30, 1.0, 4000, &mut BrowserRandom::new()).unwrap();
        assert_eq!(p.counts.len(), 4000);
        assert!(p.counts.iter().any(|c| *c != p.counts[0]));
        // The noise has a standard deviation of 5.5, so the average of 4,000 is within 0.5 of the truth.
        let mean = p.counts.iter().sum::<f64>() / 4000.0;
        assert!((mean - 30.0).abs() < 0.5, "{mean}");
        assert_eq!((p.worst_case_guess * 100.0).round(), 55.0);
        assert!(published(30, 0.0, 1, &mut BrowserRandom::new()).is_err());
    }

    #[test]
    fn values_that_few_rows_have_are_pointed_out() {
        let t = read_csv(format!("job\n{}astronaut\n", "nurse\n".repeat(10)).as_bytes()).unwrap();
        let l = listed(&t, "job").unwrap();
        assert_eq!((l.values, l.rare), (vec!["astronaut".into(), "nurse".into()], vec!["astronaut".to_owned()]));
    }

    #[test]
    fn examples_are_different_and_never_blank() {
        let t = read_csv(b"job,note\nnurse,\nnurse,\njudge,\nclerk,\nbaker,\n").unwrap();
        assert_eq!(examples(&t), [vec!["nurse", "judge", "clerk"], vec![]]);
    }
}
