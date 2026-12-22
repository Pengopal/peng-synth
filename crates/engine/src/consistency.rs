//! Making the noisy tables agree with each other.
//!
//! After noise, some counts are below zero, and two tables that share a column disagree about it. Everything here works
//! on numbers that are already private, so it costs no privacy.
use crate::{
    domain::{Cell, Domain, Estimate},
    marginals::Pair,
    select::NoisyPair,
};

const ROUNDS: usize = 10;
/// How far above its noise the count of zeros, gaps or other values must be before any are invented.
const SURELY_THERE: f64 = 3.0;

/// One pair's table as probabilities. The variance is of the original noisy counts.
#[derive(Debug, Clone, PartialEq)]
pub struct PairTable {
    pub pair: Pair,
    pub p: Vec<f64>,
    pub variance: f64,
}

/// Everything the engine knows when it starts inventing rows. All of it is private.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub domains: Vec<Domain>,
    /// The private estimate of how many rows there were.
    pub total: f64,
    /// Each column's distribution, in the order of its cells.
    pub one_way: Vec<Vec<f64>>,
    pub pairs: Vec<PairTable>,
}

pub(crate) fn make_consistent(domains: Vec<Domain>, total: Estimate, pairs: Vec<NoisyPair>) -> Model {
    let total = combine_totals(total, &pairs);
    let mut one_way: Vec<Vec<f64>> = domains.iter().map(|d| d.one_way.clone()).collect();
    let mut pairs = pairs;
    let absent: Vec<Vec<bool>> = domains.iter().map(absent_cells).collect();
    let is_absent = |column: usize, cell: usize| absent.get(column).and_then(|c| c.get(cell)).is_some_and(|a| *a);
    for _ in 0..ROUNDS {
        for (column, (domain, own)) in domains.iter().zip(&mut one_way).enumerate() {
            agree_on_column(column, domain, own, &mut pairs);
        }
        for (column, table) in one_way.iter_mut().enumerate() {
            make_valid(table, total, |i| is_absent(column, i));
        }
        for NoisyPair { pair, counts, .. } in &mut pairs {
            let across = one_way.get(pair.b).map_or(1, Vec::len);
            make_valid(counts, total, |i| is_absent(pair.a, i / across) || is_absent(pair.b, i % across));
        }
    }
    let share = |t: Vec<f64>| t.into_iter().map(|v| v / total).collect::<Vec<_>>();
    Model {
        one_way: one_way.into_iter().map(share).collect(),
        pairs: pairs
            .into_iter()
            .map(|p| PairTable { pair: p.pair, p: share(p.counts), variance: p.variance })
            .collect(),
        domains,
        total,
    }
}

/// "Zero", "missing" and "other" are counted for every column that could have them, whether or not any row does. Without
/// this, noise alone would give a few people a birth year of 0.
fn absent_cells(d: &Domain) -> Vec<bool> {
    let counts = d.one_way.iter().zip(&d.variance);
    let absent = |(cell, (count, variance)): (&Cell, (&f64, &f64))| {
        matches!(cell, Cell::Zero | Cell::Missing | Cell::Other) && *count < SURELY_THERE * variance.sqrt()
    };
    let cells: Vec<bool> = d.cells.iter().zip(counts).map(absent).collect();
    // A column has to hold something, even if there are too few rows to be sure what.
    if cells.iter().all(|a| *a) { vec![false; cells.len()] } else { cells }
}

/// Every pair table is also a noisy count of all rows. Averages them, trusting the less noisy ones more.
fn combine_totals(own: Estimate, pairs: &[NoisyPair]) -> f64 {
    let from_pairs = pairs.iter().map(|p| (p.counts.iter().sum::<f64>(), p.variance * p.counts.len() as f64));
    weighted_mean(std::iter::once((own.value, own.variance)).chain(from_pairs)).max(1.0)
}

fn weighted_mean(estimates: impl Iterator<Item = (f64, f64)>) -> f64 {
    let (sum, weight) =
        estimates.fold((0.0, 0.0), |(s, w), (value, variance)| (s + value / variance, w + 1.0 / variance));
    sum / weight
}

/// Averages what every table says about one column, then nudges each table to match.
fn agree_on_column(column: usize, domain: &Domain, own: &mut [f64], pairs: &mut [NoisyPair]) {
    let cells = own.len();
    let mut views: Vec<(&mut NoisyPair, Vec<f64>)> = pairs
        .iter_mut()
        .filter(|p| p.pair.a == column || p.pair.b == column)
        .map(|p| {
            let view = sum_over_other(&p.counts, cells, p.pair.a == column);
            (p, view)
        })
        .collect();
    for (i, (own, own_variance)) in own.iter_mut().zip(&domain.variance).enumerate() {
        let others = views.iter().map(|(p, view)| {
            let summed = (p.counts.len() / cells) as f64;
            (view.get(i).copied().unwrap_or_default(), p.variance * summed)
        });
        *own = weighted_mean(std::iter::once((*own, *own_variance)).chain(others));
    }
    for (table, view) in &mut views {
        let is_a = table.pair.a == column;
        let across = table.counts.len() / cells;
        let change: Vec<f64> = own.iter().zip(view.iter()).map(|(want, have)| (want - have) / across as f64).collect();
        for (at, v) in table.counts.iter_mut().enumerate() {
            let i = if is_a { at / across } else { at % cells };
            *v += change.get(i).copied().unwrap_or_default();
        }
    }
}

/// One column's counts, read off a pair table by adding up over the other column.
fn sum_over_other(counts: &[f64], cells: usize, is_a: bool) -> Vec<f64> {
    if is_a {
        return counts.chunks(counts.len() / cells).map(|row| row.iter().sum()).collect();
    }
    let mut sums = vec![0.0; cells];
    for row in counts.chunks(cells) {
        sums.iter_mut().zip(row).for_each(|(s, v)| *s += v);
    }
    sums
}

/// Moves a table to the nearest one that has no negative counts, nothing in its absent cells, and adds up to `total`:
/// takes the same amount off every other cell and stops at zero.
fn make_valid(table: &mut [f64], total: f64, absent: impl Fn(usize) -> bool) {
    let mut present: Vec<&mut f64> = Vec::with_capacity(table.len());
    for (i, v) in table.iter_mut().enumerate() {
        if absent(i) {
            *v = 0.0;
        } else {
            present.push(v);
        }
    }
    let mut largest_first: Vec<f64> = present.iter().map(|v| **v).collect();
    largest_first.sort_unstable_by(|a, b| b.total_cmp(a));
    let (mut sum, mut take) = (0.0, 0.0);
    for (i, v) in largest_first.iter().enumerate() {
        sum += v;
        let level = (sum - total) / (i + 1) as f64;
        if *v <= level {
            break;
        }
        take = level;
    }
    present.iter_mut().for_each(|v| **v = (**v - take).max(0.0));
    // Remove the last trace of rounding error.
    let sum: f64 = present.iter().map(|v| **v).sum();
    present.iter_mut().for_each(|v| **v *= total / sum);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        marginals::tests::encoded,
        random::RandomSource,
        select::{all_pairs, measure_pairs},
        testing::seeded,
    };

    fn sums(t: &PairTable, across: usize) -> (Vec<f64>, Vec<f64>) {
        let rows = t.p.chunks(across).map(|r| r.iter().sum()).collect();
        let columns = (0..across).map(|j| t.p.iter().skip(j).step_by(across).sum()).collect();
        (rows, columns)
    }

    #[test]
    fn tables_that_share_a_column_agree_about_it() {
        let mut rng = seeded(1);
        let codes = (0..3).map(|_| (0..20_000).map(|_| rng.index(5) as u16).collect()).collect();
        let e = encoded(&[5; 3], codes);
        let pairs = measure_pairs(&e, &all_pairs(3), 0.01, 1, &mut rng).unwrap();
        let m = make_consistent(e.domains, e.total, pairs);
        assert!((m.total - 20_000.0).abs() < 100.0);
        let (from_01, _) = sums(&m.pairs[0], 5);
        let (from_02, _) = sums(&m.pairs[1], 5);
        for ((a, b), c) in from_01.iter().zip(&from_02).zip(&m.one_way[0]) {
            assert!((a - b).abs() < 0.01 && (a - c).abs() < 0.01, "{a} {b} {c}");
        }
    }

    #[test]
    fn whatever_the_noise_does_the_tables_stay_valid() {
        let mut rng = seeded(2);
        for case in 0..300 {
            let rows = rng.index(50);
            let codes = (0..3).map(|_| (0..rows).map(|_| rng.index(4) as u16).collect()).collect();
            let mut e = encoded(&[4, 7, 5], codes);
            if case % 3 == 0 {
                e.domains.iter_mut().for_each(|d| d.one_way.iter_mut().for_each(|v| *v = -40.0));
                e.total.value = -10.0;
            }
            let pairs = measure_pairs(&e, &all_pairs(3), 0.0001, 1, &mut rng).unwrap();
            let m = make_consistent(e.domains, e.total, pairs);
            assert!(m.total >= 1.0);
            for table in m.one_way.iter().chain(m.pairs.iter().map(|p| &p.p)) {
                assert!(table.iter().all(|v| *v >= 0.0 && v.is_finite()));
                assert!((table.iter().sum::<f64>() - 1.0).abs() < 1e-9);
            }
        }
    }
}
