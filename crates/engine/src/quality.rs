//! The quality card: how good the result should be, worked out without looking at the real data again.
//!
//! It takes the private model and nothing else, so it cannot reveal anything the synthetic table doesn't already.
use crate::{Cell, Domain, Model, types::Role};
use serde::Serialize;
use std::f64::consts::PI;

const CLOSE: f64 = 0.05;
const FAIR: f64 = 0.15;
/// "Other" is worth mentioning once it holds more than this share of the rows.
const NOTICEABLE: f64 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Rating {
    Close,
    Fair,
    Rough,
}

/// What would help a rough column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub enum Advice {
    MoreRows,
    FewerColumns,
    MarkPublic,
    LessStrict,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct ColumnQuality {
    pub name: String,
    pub expected_error: f64,
    pub rating: Rating,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct LinkQuality {
    pub a: String,
    pub b: String,
    pub expected_error: f64,
    pub rating: Rating,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    pub columns: Vec<ColumnQuality>,
    pub links: Vec<LinkQuality>,
    /// Columns where small groups were joined into "Other".
    pub merged: Vec<String>,
    /// Columns left empty, because there were too few rows to find their range without weakening the guarantee.
    pub blank: Vec<String>,
    pub advice: Vec<Advice>,
}

pub fn quality_of(m: &Model) -> Quality {
    let columns: Vec<ColumnQuality> = m
        .domains
        .iter()
        .map(|d| {
            let expected_error = if is_blank(d) { 1.0 } else { expected_error(d.variance.iter().copied(), m.total) };
            ColumnQuality { name: d.spec.name.clone(), expected_error, rating: rate(expected_error) }
        })
        .collect();
    let name = |i: usize| m.domains.get(i).map_or_else(String::new, |d| d.spec.name.clone());
    let links = m.pairs.iter().map(|t| {
        let expected_error = expected_error(t.p.iter().map(|_| t.variance), m.total);
        LinkQuality { a: name(t.pair.a), b: name(t.pair.b), expected_error, rating: rate(expected_error) }
    });
    let other_share = |(d, shares): (&crate::Domain, &Vec<f64>)| {
        let other = d.cells.iter().zip(shares).find(|(cell, _)| **cell == Cell::Other);
        other.filter(|(_, share)| **share > NOTICEABLE).map(|_| d.spec.name.clone())
    };
    Quality {
        links: links.collect(),
        blank: m.domains.iter().filter(|d| is_blank(d)).map(|d| d.spec.name.clone()).collect(),
        merged: m.domains.iter().zip(&m.one_way).filter_map(other_share).collect(),
        advice: advice(m, &columns),
        columns,
    }
}

/// Numbers and dates with no range to draw from.
fn is_blank(d: &Domain) -> bool {
    d.spec.role != Role::Category && d.cells.iter().all(|c| *c == Cell::Missing)
}

/// The part of a table's rows that noise is expected to put in the wrong cell.
fn expected_error(variances: impl Iterator<Item = f64>, total: f64) -> f64 {
    // The average size of Gaussian noise is √(2/π) of its standard deviation. Halved, because a row in the wrong cell
    // is counted twice: once where it is and once where it should be.
    let noise: f64 = variances.map(f64::sqrt).sum::<f64>() * (2.0 / PI).sqrt();
    (noise / 2.0 / total).min(1.0)
}

fn rate(error: f64) -> Rating {
    if error < CLOSE {
        Rating::Close
    } else if error < FAIR {
        Rating::Fair
    } else {
        Rating::Rough
    }
}

fn advice(m: &Model, columns: &[ColumnQuality]) -> Vec<Advice> {
    let rough = |i: usize| columns.get(i).is_some_and(|c| c.rating == Rating::Rough);
    if !(0..columns.len()).any(rough) {
        return Vec::new();
    }
    let could_be_public = m.domains.iter().enumerate().any(|(i, d)| {
        let known = if d.spec.role == Role::Category { d.spec.public_values.is_some() } else { d.spec.range.is_some() };
        rough(i) && !known
    });
    let mut advice = vec![Advice::MoreRows, Advice::LessStrict];
    if columns.len() > 1 {
        advice.push(Advice::FewerColumns);
    }
    if could_be_public {
        advice.push(Advice::MarkPublic);
    }
    advice
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        Pair, PairTable,
        types::{ColumnSpec, Role},
    };

    /// Two linked columns of ten cells each, measured with the given ρ per table.
    pub fn model(rho: f64, total: f64) -> Model {
        let variance = 1.0 / (2.0 * rho);
        let domain = |name: &str| Domain {
            spec: ColumnSpec::new(name, Role::Category),
            cells: (0..9).map(|i| Cell::Value(i.to_string())).chain([Cell::Other]).collect(),
            one_way: vec![total / 10.0; 10],
            variance: vec![variance; 10],
        };
        Model {
            domains: vec![domain("job"), domain("area")],
            total,
            one_way: vec![vec![0.1; 10]; 2],
            pairs: vec![PairTable { pair: Pair { a: 0, b: 1 }, p: vec![0.01; 100], variance }],
        }
    }

    #[test]
    fn plenty_of_rows_rate_as_close() {
        let q = quality_of(&model(0.01, 10_000.0));
        assert!((q.columns[0].expected_error - 0.00282).abs() < 1e-5);
        assert_eq!((q.columns[0].name.as_str(), q.columns[0].rating), ("job", Rating::Close));
        assert_eq!((q.links[0].a.as_str(), q.links[0].b.as_str()), ("job", "area"));
        assert!(q.advice.is_empty());
    }

    #[test]
    fn too_few_rows_rate_as_rough_and_come_with_advice() {
        let q = quality_of(&model(0.01, 100.0));
        assert!((q.columns[0].expected_error - 0.2821).abs() < 1e-4);
        assert_eq!(q.columns[0].rating, Rating::Rough);
        assert!(q.advice.contains(&Advice::MoreRows) && q.advice.contains(&Advice::MarkPublic));
        assert!(quality_of(&model(1e-9, 1.0)).columns[0].expected_error <= 1.0);
    }

    #[test]
    fn a_larger_budget_lowers_the_expected_error() {
        let errors: Vec<f64> = [0.001, 0.01, 0.1, 1.0]
            .iter()
            .map(|rho| quality_of(&model(*rho, 10_000.0)).columns[0].expected_error)
            .collect();
        assert!(errors.is_sorted_by(|a, b| a > b), "{errors:?}");
    }

    #[test]
    fn columns_with_hidden_groups_are_listed() {
        let mut m = model(0.01, 10_000.0);
        m.one_way[1][9] = 0.001;
        assert_eq!(quality_of(&m).merged, ["job"]);
    }
}
