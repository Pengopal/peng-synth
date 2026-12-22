//! Counting pairs of columns. These are true counts, so nothing here may leave the engine.
use crate::domain::Encoded;

/// Two columns, by position among the modelled columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pair {
    pub a: usize,
    pub b: usize,
}

/// How many rows have each combination of values. Row `i`, column `j` of the table is at `i * cells_of_b + j`.
pub(crate) fn count_pair(e: &Encoded, p: Pair) -> Vec<u32> {
    let cells = |i: usize| e.domains.get(i).map_or(0, |d| d.cells.len());
    let codes = |i: usize| e.codes.get(i).map_or(&[][..], Vec::as_slice);
    let across = cells(p.b);
    let mut counts = vec![0u32; cells(p.a) * across];
    for (a, b) in codes(p.a).iter().zip(codes(p.b)) {
        if let Some(n) = counts.get_mut(usize::from(*a) * across + usize::from(*b)) {
            *n += 1;
        }
    }
    counts
}

/// How far a pair is from unrelated: the total gap between the true table and the one expected if the two columns had
/// nothing to do with each other. Adding or removing one row changes this by less than 4.
pub(crate) fn dependence(e: &Encoded, p: Pair) -> f64 {
    let counts = count_pair(e, p);
    let across = e.domains.get(p.b).map_or(0, |d| d.cells.len());
    if e.rows == 0 || across == 0 {
        return 0.0;
    }
    let n = e.rows as f64;
    let mut down = vec![0.0; across];
    for row in counts.chunks_exact(across) {
        down.iter_mut().zip(row).for_each(|(d, c)| *d += f64::from(*c));
    }
    let gap = |row: &[u32]| {
        let in_row: f64 = row.iter().map(|c| f64::from(*c)).sum();
        row.iter().zip(&down).map(|(c, d)| (f64::from(*c) - in_row * d / n).abs()).sum::<f64>()
    };
    counts.chunks_exact(across).map(gap).sum()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        domain::{Cell, Domain, Estimate},
        random::RandomSource,
        testing::seeded,
        types::{ColumnSpec, Role},
    };

    /// Encoded rows with the given number of cells per column, for testing the later steps on their own.
    pub fn encoded(cells: &[usize], codes: Vec<Vec<u16>>) -> Encoded {
        let rows = codes[0].len();
        let domain = |(i, n): (usize, &usize)| {
            let one_way = tally_one(&codes[i], *n);
            Domain {
                spec: ColumnSpec::new(format!("c{i}"), Role::Category),
                cells: (0..*n).map(|v| Cell::Value(v.to_string())).collect(),
                variance: vec![1.0; *n],
                one_way,
            }
        };
        let domains = cells.iter().enumerate().map(domain).collect();
        Encoded { domains, codes, rows, total: Estimate { value: rows as f64, variance: 1.0 } }
    }
    fn tally_one(codes: &[u16], n: usize) -> Vec<f64> {
        let mut t = vec![0.0; n];
        codes.iter().for_each(|c| t[*c as usize] += 1.0);
        t
    }

    #[test]
    fn pairs_are_counted_row_by_row() {
        let e = encoded(&[2, 3], vec![vec![0, 0, 1, 1], vec![2, 2, 0, 1]]);
        assert_eq!(count_pair(&e, Pair { a: 0, b: 1 }), [0, 0, 2, 1, 1, 0]);
    }

    #[test]
    fn dependence_is_zero_for_unrelated_columns_and_large_for_copies() {
        let half: Vec<u16> = (0..400).map(|i| i % 2).collect();
        let other: Vec<u16> = (0..400).map(|i| (i / 2) % 2).collect();
        let e = encoded(&[2, 2, 2], vec![half.clone(), other, half]);
        assert_eq!(dependence(&e, Pair { a: 0, b: 1 }), 0.0);
        assert_eq!(dependence(&e, Pair { a: 0, b: 2 }), 400.0);
        assert_eq!(dependence(&encoded(&[2, 2], vec![vec![], vec![]]), Pair { a: 0, b: 1 }), 0.0);
    }

    /// The noise on pair scores is sized for a change of less than 4 per row. If this fails, the guarantee is false.
    #[test]
    fn one_row_changes_dependence_by_less_than_four() {
        let mut rng = seeded(1);
        let mut largest: f64 = 0.0;
        for _ in 0..10_000 {
            let (a, b) = (1 + rng.index(5), 1 + rng.index(5));
            let n = rng.index(200);
            let lean = 1 + rng.index(4);
            let mut draw = |cells: usize| (0..=n).map(|_| (rng.index(cells) / lean) as u16).collect::<Vec<_>>();
            let (x, y) = (draw(a), draw(b));
            let with = encoded(&[a, b], vec![x.clone(), y.clone()]);
            let without = encoded(&[a, b], vec![x[..n].to_vec(), y[..n].to_vec()]);
            let p = Pair { a: 0, b: 1 };
            largest = largest.max((dependence(&with, p) - dependence(&without, p)).abs());
        }
        assert!(largest < 4.0 && largest > 2.0, "largest change {largest}");
    }
}
