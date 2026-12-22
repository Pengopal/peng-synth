//! Building rows that match the private tables: PrivSyn's Gradually Update Method (Zhang et al., 2021, section 5).
//!
//! Start with random rows. Then take each pair's table in turn, find combinations with too many rows and combinations
//! with too few, and move rows from one to the other. Fixing one table disturbs the others a little, so go round many
//! times, changing less and less.

// Every index here is a code or a row number this file made itself, inside loops that run hundreds of millions of times.
#![allow(clippy::indexing_slicing)]

use crate::{
    consistency::{Model, PairTable},
    random::RandomSource,
};

const ROUNDS: usize = 100;
/// The step shrinks by this much every [`ROUNDS_PER_STEP`] rounds.
const STEP_DECAY: f64 = 0.84;
const ROUNDS_PER_STEP: usize = 20;
/// Stop once this many rounds together improve the fit by less than [`WORTHWHILE`].
const PATIENCE: usize = 5;
const WORTHWHILE: f64 = 1e-4;

/// Builds `rows` rows, column by column, as positions in each column's list of cells.
pub(crate) fn build_rows(
    m: &Model,
    rows: usize,
    rng: &mut impl RandomSource,
    on_progress: &mut dyn FnMut(f64),
) -> Vec<Vec<u16>> {
    let mut data: Vec<Vec<u16>> = m.one_way.iter().map(|p| spread(p, rows, rng)).collect();
    let mut order: Vec<(usize, f64)> = (0..m.pairs.len()).map(|i| (i, f64::INFINITY)).collect();
    let mut history: Vec<f64> = Vec::new();
    let mut work = Workspace::default();
    for round in 0..if m.pairs.is_empty() { 0 } else { ROUNDS } {
        let step = STEP_DECAY.powi((round / ROUNDS_PER_STEP) as i32);
        order.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (i, error) in &mut order {
            *error = work.improve(&m.pairs[*i], m.domains[m.pairs[*i].pair.b].cells.len(), &mut data, step, rng);
        }
        history.push(order.iter().map(|o| o.1).sum::<f64>() / order.len() as f64);
        on_progress((round + 1) as f64 / ROUNDS as f64);
        if round >= PATIENCE && history[round - PATIENCE] - history[round] < WORTHWHILE {
            break;
        }
    }
    // Copying whole rows slowly changes columns that no table keeps in check. They depend on nothing, so draw them again.
    for (column, p) in m.one_way.iter().enumerate() {
        if !m.pairs.iter().any(|t| t.pair.a == column || t.pair.b == column) {
            data[column] = spread(p, rows, rng);
        }
    }
    on_progress(1.0);
    data
}

/// Hands out `rows` places in proportion to `p`, as exactly as whole rows allow, in random order.
fn spread(p: &[f64], rows: usize, rng: &mut impl RandomSource) -> Vec<u16> {
    let mut codes = Vec::with_capacity(rows);
    let mut sum = 0.0;
    for (i, share) in p.iter().enumerate() {
        sum += share;
        let end = if i + 1 == p.len() { rows } else { ((sum * rows as f64).round() as usize).min(rows) };
        codes.resize(end.max(codes.len()), i as u16);
    }
    rng.shuffle(&mut codes);
    codes
}

/// Rounds up or down at random, so that small amounts are right on average instead of always lost.
fn round_fairly(x: f64, rng: &mut impl RandomSource) -> usize {
    x as usize + usize::from(rng.unit() < x.fract())
}

/// Lists reused from one table to the next, to avoid allocating millions of them.
#[derive(Default)]
struct Workspace {
    /// Row numbers, grouped by which combination they have.
    grouped: Vec<u32>,
    /// Where each combination's rows start in `grouped`.
    starts: Vec<usize>,
    freed: Vec<u32>,
}

impl Workspace {
    /// Moves rows towards one table. Returns how far off it was beforehand: 0 is a perfect match and 2 is the worst.
    fn improve(
        &mut self,
        table: &PairTable,
        across: usize,
        data: &mut [Vec<u16>],
        step: f64,
        rng: &mut impl RandomSource,
    ) -> f64 {
        let (a, b) = (table.pair.a, table.pair.b);
        self.group(&data[a], &data[b], across, table.p.len());
        let rows = data[a].len() as f64;
        let have = |cell: usize| (self.starts[cell + 1] - self.starts[cell]) as f64;
        let want = |cell: usize| table.p[cell] * rows;

        let (mut error, mut wanted, mut spare) = (0.0, 0.0, 0.0);
        let growth = |have: f64, want: f64| if have > 0.0 { (want - have).min(step * have) } else { step * want };
        for cell in 0..table.p.len() {
            let (h, w) = (have(cell), want(cell));
            error += (h - w).abs();
            if w > h {
                wanted += growth(h, w);
            } else {
                spare += h - w;
            }
        }
        if wanted <= 0.0 || spare <= 0.0 {
            return error / rows;
        }

        // Free as many rows as are wanted, from the combinations that have too many.
        self.freed.clear();
        let part = (wanted / spare).min(1.0);
        for cell in 0..table.p.len() {
            let (start, end) = (self.starts[cell], self.starts[cell + 1]);
            let extra = have(cell) - want(cell);
            if extra > 0.0 {
                let take = round_fairly(extra * part, rng).min(end - start);
                for i in start..start + take {
                    let pick = i + rng.index(end - i);
                    self.grouped.swap(i, pick);
                    self.freed.push(self.grouped[i]);
                }
            }
        }
        rng.shuffle(&mut self.freed);

        // Give each freed row to a combination that has too few.
        for cell in 0..table.p.len() {
            let (start, end) = (self.starts[cell], self.starts[cell + 1]);
            let (h, w) = ((end - start) as f64, want(cell));
            if w <= h {
                continue;
            }
            for i in 0..round_fairly(growth(h, w), rng) {
                let Some(row) = self.freed.pop() else { return error / rows };
                if i % 2 == 0 && end > start {
                    // Copy a whole row that already has this combination, which keeps its other links intact.
                    let like = self.grouped[start + rng.index(end - start)] as usize;
                    data.iter_mut().for_each(|column| column[row as usize] = column[like]);
                } else {
                    // Change only the two columns, which brings in new combinations with the rest of the row.
                    data[a][row as usize] = (cell / across) as u16;
                    data[b][row as usize] = (cell % across) as u16;
                }
            }
        }
        error / rows
    }

    /// Sorts row numbers by combination, by counting.
    fn group(&mut self, a: &[u16], b: &[u16], across: usize, cells: usize) {
        let cell_of = |(a, b): (&u16, &u16)| usize::from(*a) * across + usize::from(*b);
        self.starts.clear();
        self.starts.resize(cells + 1, 0);
        a.iter().zip(b).for_each(|r| self.starts[cell_of(r) + 1] += 1);
        for cell in 0..cells {
            self.starts[cell + 1] += self.starts[cell];
        }
        let mut next = self.starts.clone();
        self.grouped.resize(a.len(), 0);
        for (row, r) in a.iter().zip(b).enumerate() {
            let place = &mut next[cell_of(r)];
            self.grouped[*place] = row as u32;
            *place += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        consistency::make_consistent,
        marginals::{Pair, tests::encoded},
        select::{NoisyPair, all_pairs},
        testing::seeded,
    };

    /// Rows where each column leans on the one before, with exact (noise-free) tables for every pair.
    fn exact_model(columns: usize, cells: usize, rows: usize) -> Model {
        let mut rng = seeded(1);
        let mut codes: Vec<Vec<u16>> = vec![(0..rows).map(|_| rng.index(cells) as u16).collect()];
        for c in 1..columns {
            let next =
                codes[c - 1].iter().map(|v| if rng.unit() < 0.7 { *v } else { rng.index(cells) as u16 }).collect();
            codes.push(next);
        }
        let e = encoded(&vec![cells; columns], codes);
        let pairs = all_pairs(columns).into_iter().map(|pair| NoisyPair {
            pair,
            counts: crate::marginals::count_pair(&e, pair).into_iter().map(f64::from).collect(),
            variance: 1e-6,
        });
        let pairs = pairs.collect();
        make_consistent(e.domains, e.total, pairs)
    }
    /// The gap between one pair's table and the rows built to match it. 0 is a perfect match and 2 is the worst.
    fn error(m: &Model, rows: &[Vec<u16>], t: &PairTable) -> f64 {
        let across = m.domains[t.pair.b].cells.len();
        let mut seen = vec![0.0; t.p.len()];
        let n = rows[0].len() as f64;
        rows[t.pair.a]
            .iter()
            .zip(&rows[t.pair.b])
            .for_each(|(a, b)| seen[*a as usize * across + *b as usize] += 1.0 / n);
        seen.iter().zip(&t.p).map(|(s, p)| (s - p).abs()).sum()
    }

    #[test]
    fn rows_reproduce_the_links_they_were_built_from() {
        let m = exact_model(5, 8, 20_000);
        let rows = build_rows(&m, 20_000, &mut seeded(2), &mut |_| {});
        let mean = m.pairs.iter().map(|t| error(&m, &rows, t)).sum::<f64>() / m.pairs.len() as f64;
        assert!(mean < 0.05, "mean error {mean}");
    }

    #[test]
    fn any_number_of_rows_can_be_built() {
        let m = exact_model(3, 4, 500);
        for n in [1, 7, 100_000] {
            let rows = build_rows(&m, n, &mut seeded(3), &mut |_| {});
            assert!(rows.len() == 3 && rows.iter().all(|c| c.len() == n && c.iter().all(|v| *v < 4)));
        }
    }

    #[test]
    fn columns_with_no_links_still_follow_their_own_table() {
        let mut m = exact_model(2, 4, 1000);
        m.pairs.clear();
        m.one_way[0] = vec![0.9, 0.1, 0.0, 0.0];
        let rows = build_rows(&m, 1000, &mut seeded(4), &mut |_| {});
        assert_eq!(rows[0].iter().filter(|v| **v == 0).count(), 900);
    }

    #[test]
    fn an_unlinked_column_does_not_drift_while_others_are_matched() {
        let mut m = exact_model(4, 8, 5000);
        m.pairs.retain(|t| t.pair.a != 3 && t.pair.b != 3);
        m.one_way[3] = vec![0.125; 8];
        let rows = build_rows(&m, 8000, &mut seeded(7), &mut |_| {});
        for cell in 0..8 {
            assert_eq!(rows[3].iter().filter(|v| **v == cell).count(), 1000);
        }
    }

    #[test]
    fn progress_only_moves_forward_and_finishes() {
        let mut seen = vec![0.0];
        build_rows(&exact_model(3, 4, 500), 500, &mut seeded(5), &mut |f| seen.push(f));
        assert!(seen.is_sorted() && seen.last() == Some(&1.0));
    }

    #[test]
    fn a_link_between_the_same_two_columns_is_followed_in_both_directions() {
        let m = exact_model(2, 3, 9000);
        assert_eq!(m.pairs[0].pair, Pair { a: 0, b: 1 });
        let rows = build_rows(&m, 9000, &mut seeded(6), &mut |_| {});
        let same = rows[0].iter().zip(&rows[1]).filter(|(a, b)| a == b).count();
        assert!((same as f64 / 9000.0 - 0.8).abs() < 0.03, "{same} of 9000 agree");
    }
}
