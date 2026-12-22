//! How close a synthetic table is to the real one. This compares with real rows, so it can leak them. That is fine for
//! public datasets, and the reason none of it is in the tool itself.
use crate::forest::Forest;
use peng_synth_engine::random::RandomSource;
use std::{collections::HashMap, error::Error};

const NUMBER_BINS: usize = 20;
/// A number column with fewer different values than this is compared value by value.
const FEW_VALUES: usize = 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Csv {
    pub names: Vec<String>,
    pub columns: Vec<Vec<String>>,
}

impl Csv {
    pub fn parse(bytes: &[u8]) -> Result<Self, Box<dyn Error>> {
        let mut reader = csv::Reader::from_reader(bytes);
        let names: Vec<String> = reader.headers()?.iter().map(String::from).collect();
        let mut columns = vec![Vec::new(); names.len()];
        for record in reader.records() {
            columns.iter_mut().zip(record?.iter()).for_each(|(c, v)| c.push(v.trim().to_owned()));
        }
        Ok(Self { names, columns })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer.write_record(&self.names)?;
        for r in 0..self.rows() {
            writer.write_record(self.columns.iter().filter_map(|c| c.get(r)))?;
        }
        Ok(writer.into_inner()?)
    }

    pub fn rows(&self) -> usize {
        self.columns.first().map_or(0, Vec::len)
    }

    pub fn column(&self, name: &str) -> Option<&[String]> {
        self.names.iter().position(|n| n == name).and_then(|i| self.columns.get(i)).map(Vec::as_slice)
    }

    /// The same columns with every link between them broken.
    pub fn with_columns_shuffled(&self, rng: &mut impl RandomSource) -> Self {
        let mut out = self.clone();
        out.columns.iter_mut().for_each(|c| rng.shuffle(c));
        out
    }

    /// Splits the rows at random. The first part gets `first` rows.
    pub fn split(&self, first: usize, rng: &mut impl RandomSource) -> (Self, Self) {
        let mut order: Vec<usize> = (0..self.rows()).collect();
        rng.shuffle(&mut order);
        let (a, b) = order.split_at(first.min(order.len()));
        let take = |rows: &[usize]| {
            let pick = |c: &Vec<String>| rows.iter().filter_map(|r| c.get(*r).cloned()).collect();
            Self { names: self.names.clone(), columns: self.columns.iter().map(pick).collect() }
        };
        (take(a), take(b))
    }
}

/// How to turn a column into a short list of groups that two tables can be compared on.
enum Groups {
    Values(HashMap<String, usize>),
    /// Upper ends of ranges that each hold about the same number of real rows.
    Ranges(Vec<f64>),
}

impl Groups {
    fn of(real: &[String]) -> Self {
        let numbers: Option<Vec<f64>> = real.iter().filter(|v| !v.is_empty()).map(|v| v.parse().ok()).collect();
        let mut values: Vec<&String> = real.iter().collect();
        values.sort_unstable();
        values.dedup();
        match numbers {
            Some(mut n) if values.len() > FEW_VALUES => {
                n.sort_unstable_by(f64::total_cmp);
                let mut ends: Vec<f64> =
                    (1..NUMBER_BINS).filter_map(|i| n.get(i * n.len() / NUMBER_BINS).copied()).collect();
                ends.dedup();
                Self::Ranges(ends)
            }
            _ => Self::Values(values.into_iter().enumerate().map(|(i, v)| (v.clone(), i)).collect()),
        }
    }

    fn len(&self) -> usize {
        match self {
            Self::Values(v) => v.len() + 1,
            Self::Ranges(r) => r.len() + 2,
        }
    }

    /// The last group is for anything that doesn't fit the others.
    fn group(&self, v: &str) -> usize {
        match self {
            Self::Values(known) => known.get(v).copied().unwrap_or(known.len()),
            Self::Ranges(ends) => v.parse().map_or(ends.len() + 1, |x: f64| ends.partition_point(|e| *e < x)),
        }
    }
}

/// 1 minus the share of rows that would have to move for the two to match.
fn overlap(a: &[usize], b: &[usize], groups: usize) -> f64 {
    let shares = |codes: &[usize]| {
        let mut shares = vec![0.0; groups];
        for c in codes {
            if let Some(s) = shares.get_mut(*c) {
                *s += 1.0 / codes.len() as f64;
            }
        }
        shares
    };
    1.0 - shares(a).iter().zip(shares(b)).map(|(x, y)| (x - y).abs()).sum::<f64>() / 2.0
}

struct Grouped {
    name: String,
    real: Vec<usize>,
    synthetic: Vec<usize>,
    groups: usize,
}

fn grouped(real: &Csv, synthetic: &Csv) -> Vec<Grouped> {
    let group = |(name, column): (&String, &Vec<String>)| {
        let g = Groups::of(column);
        let codes = |c: &[String]| c.iter().map(|v| g.group(v)).collect();
        Some(Grouped {
            name: name.clone(),
            real: codes(column),
            synthetic: codes(synthetic.column(name)?),
            groups: g.len(),
        })
    };
    real.names.iter().zip(&real.columns).filter_map(group).collect()
}

/// For each column: 1 is identical and 0 has nothing in common.
pub fn column_similarity(real: &Csv, synthetic: &Csv) -> Vec<(String, f64)> {
    grouped(real, synthetic).into_iter().map(|g| (g.name, overlap(&g.real, &g.synthetic, g.groups))).collect()
}

/// The same measure for every pair of columns, averaged.
pub fn link_similarity(real: &Csv, synthetic: &Csv) -> f64 {
    let columns = grouped(real, synthetic);
    let mut scores = Vec::new();
    for (i, a) in columns.iter().enumerate() {
        for b in columns.iter().skip(i + 1) {
            let join = |x: &[usize], y: &[usize]| x.iter().zip(y).map(|(x, y)| x * b.groups + y).collect::<Vec<_>>();
            scores.push(overlap(&join(&a.real, &b.real), &join(&a.synthetic, &b.synthetic), a.groups * b.groups));
        }
    }
    scores.iter().sum::<f64>() / scores.len().max(1) as f64
}

/// How well a model trained on `train`, real or synthetic, predicts `target` for real people it hasn't seen (macro F1).
pub fn score(train: &Csv, test: &Csv, target: &str) -> Option<f64> {
    let truth = test.column(target)?;
    let mut classes: Vec<&String> = truth.iter().collect();
    classes.sort_unstable();
    classes.dedup();
    let class_of = |v: &String| classes.binary_search(&v).ok();

    // Rows whose target was merged into "Other" can't teach the model anything.
    let labels: Vec<Option<usize>> = train.column(target)?.iter().map(class_of).collect();
    let known: Vec<usize> = labels.iter().flatten().copied().collect();
    let (mut train_x, mut test_x) = (Vec::new(), Vec::new());
    for name in test.names.iter().filter(|n| *n != target) {
        // Some tools leave columns out. Their models simply have to do without.
        let Some(column) = train.column(name) else { continue };
        let encoder = Encoder::new(column, &labels);
        train_x.push(column.iter().zip(&labels).filter(|(_, l)| l.is_some()).map(|(v, _)| encoder.encode(v)).collect());
        test_x.push(test.column(name)?.iter().map(|v| encoder.encode(v)).collect());
    }
    let forest = Forest::train(&train_x, &known, classes.len(), 1);
    let truth: Vec<usize> = truth.iter().filter_map(class_of).collect();
    Some(macro_f1(&truth, &forest.predict(&test_x), classes.len()))
}

/// Turns values into numbers a tree can split on. Numbers stay as they are, and categories become their average label.
enum Encoder {
    Number,
    Average(HashMap<String, f64>, f64),
}

impl Encoder {
    fn new(column: &[String], labels: &[Option<usize>]) -> Self {
        if column.iter().all(|v| v.is_empty() || v.parse::<f64>().is_ok()) {
            return Self::Number;
        }
        let mut sums: HashMap<String, (f64, f64)> = HashMap::new();
        let (mut sum, mut n) = (0.0, 0.0);
        for (v, label) in column.iter().zip(labels).filter_map(|(v, l)| Some((v, (*l)? as f64))) {
            let entry = sums.entry(v.clone()).or_default();
            *entry = (entry.0 + label, entry.1 + 1.0);
            (sum, n) = (sum + label, n + 1.0);
        }
        let overall = if n > 0.0 { sum / n } else { 0.0 };
        Self::Average(sums.into_iter().map(|(v, (s, n))| (v, s / n)).collect(), overall)
    }

    fn encode(&self, v: &str) -> f64 {
        match self {
            Self::Number => v.parse().unwrap_or(f64::MIN),
            Self::Average(known, overall) => known.get(v).copied().unwrap_or(*overall),
        }
    }
}

fn macro_f1(truth: &[usize], predicted: &[usize], classes: usize) -> f64 {
    let f1 = |class: usize| {
        let count = |test: fn(bool, bool) -> bool| {
            truth.iter().zip(predicted).filter(|(t, p)| test(**t == class, **p == class)).count() as f64
        };
        let (hits, wrong) = (count(|t, p| t && p), count(|t, p| t != p));
        if hits == 0.0 { 0.0 } else { 2.0 * hits / (2.0 * hits + wrong) }
    };
    (0..classes).map(f1).sum::<f64>() / classes as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::seeded;

    /// Pay depends on job and age, in a way that needs both.
    fn people(n: usize, seed: u64) -> Csv {
        let rng = &mut seeded(seed);
        let mut columns = vec![Vec::new(), Vec::new(), Vec::new()];
        for _ in 0..n {
            let (job, age) = (["nurse", "clerk", "judge"][rng.index(3)], 20 + rng.index(50));
            let high = job == "judge" || (job == "nurse" && age > 45);
            columns[0].push(job.to_owned());
            columns[1].push(age.to_string());
            columns[2].push(if high { "high" } else { "low" }.to_owned());
        }
        Csv { names: ["job", "age", "pay"].map(String::from).to_vec(), columns }
    }

    #[test]
    fn a_table_is_identical_to_itself() {
        let t = people(2000, 1);
        assert!(column_similarity(&t, &t).iter().all(|c| (c.1 - 1.0).abs() < 1e-9));
        assert!((link_similarity(&t, &t) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn shuffling_keeps_columns_but_loses_links_and_usefulness() {
        let (train, test) = (people(4000, 1), people(2000, 2));
        let shuffled = train.with_columns_shuffled(&mut seeded(3));
        assert!(column_similarity(&train, &shuffled).iter().all(|c| (c.1 - 1.0).abs() < 1e-9));
        assert!(link_similarity(&train, &shuffled) < 0.9);
        let [real, broken] = [&train, &shuffled].map(|t| score(t, &test, "pay").unwrap());
        assert!(real > 0.95, "{real}");
        assert!(broken < 0.65, "{broken}");
    }

    #[test]
    fn different_columns_score_lower() {
        let mut other = people(2000, 1);
        other.columns[0].iter_mut().for_each(|v| *v = "nurse".into());
        assert!(column_similarity(&people(2000, 1), &other)[0].1 < 0.5);
    }

    #[test]
    fn macro_f1_counts_every_class_equally() {
        let f1 = macro_f1(&[0, 0, 0, 1], &[0, 0, 0, 0], 2);
        assert!((f1 - (6.0 / 7.0) / 2.0).abs() < 1e-9, "{f1}");
    }
}
