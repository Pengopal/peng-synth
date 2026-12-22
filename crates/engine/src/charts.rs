//! One small chart per column, counted from the invented rows only.
use crate::{
    SyntheticTable,
    decode::show_units,
    domain::to_units,
    types::{ColumnSpec, Plan, Role},
};
use serde::Serialize;
use std::collections::HashMap;

const MOST_BARS: usize = 5;
const HISTOGRAM_BARS: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct Bar {
    pub label: String,
    pub rows: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase")]
pub struct Chart {
    pub column: String,
    pub bars: Vec<Bar>,
    /// True when the bars follow a scale, as in a histogram, and false when they are separate categories.
    pub ordered: bool,
    /// The ends of the scale, or empty for categories.
    pub low: String,
    pub high: String,
    pub missing: u32,
    /// How many further categories there are.
    pub not_shown: u32,
}

pub fn charts(t: &SyntheticTable, plan: &Plan) -> Vec<Chart> {
    let kept = plan.columns.iter().filter(|c| c.role != Role::Drop);
    kept.zip(&t.0.columns)
        .filter(|(spec, _)| spec.is_modelled())
        .map(
            |(spec, values)| {
                if spec.role == Role::Category { categories(spec, values) } else { histogram(spec, values) }
            },
        )
        .collect()
}

fn categories(spec: &ColumnSpec, values: &[String]) -> Chart {
    let mut counts: HashMap<&str, u32> = HashMap::new();
    values.iter().for_each(|v| *counts.entry(v).or_insert(0) += 1);
    let missing = counts.remove("").unwrap_or(0);
    let other = counts.remove("Other");
    let mut bars: Vec<Bar> = counts.into_iter().map(|(v, rows)| Bar { label: v.to_owned(), rows }).collect();
    bars.sort_by(|a, b| b.rows.cmp(&a.rows).then_with(|| a.label.cmp(&b.label)));
    let not_shown = bars.len().saturating_sub(MOST_BARS) as u32;
    bars.truncate(MOST_BARS);
    // These two are not categories like the rest, so they always come last.
    bars.extend(other.map(|rows| Bar { label: "Other".into(), rows }));
    if missing > 0 {
        bars.push(Bar { label: "Missing".into(), rows: missing });
    }
    Chart {
        column: spec.name.clone(),
        bars,
        ordered: false,
        low: String::new(),
        high: String::new(),
        missing,
        not_shown,
    }
}

fn histogram(spec: &ColumnSpec, values: &[String]) -> Chart {
    let units: Vec<i64> = values.iter().filter_map(|v| to_units(v, spec)).collect();
    let missing = (values.len() - units.len()) as u32;
    let (lo, hi) = (units.iter().min().copied().unwrap_or(0), units.iter().max().copied().unwrap_or(0));
    let span = hi - lo + 1;
    let width = (span + HISTOGRAM_BARS as i64 - 1) / HISTOGRAM_BARS as i64;
    let mut counts = vec![0; if units.is_empty() { 0 } else { ((span + width - 1) / width) as usize }];
    for u in &units {
        if let Some(n) = counts.get_mut(((u - lo) / width) as usize) {
            *n += 1;
        }
    }
    let label = |from: i64| {
        let to = (from + width - 1).min(hi);
        let from = show_units(from, spec);
        if to <= lo || width == 1 { from } else { format!("{from} to {}", show_units(to, spec)) }
    };
    let bars = (0i64..).zip(counts).map(|(i, rows)| Bar { label: label(lo + i * width), rows }).collect();
    let end = |u: i64| if units.is_empty() { String::new() } else { show_units(u, spec) };
    Chart { column: spec.name.clone(), bars, ordered: true, low: end(lo), high: end(hi), missing, not_shown: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        table::Table,
        types::{ColumnSpec, DateFormat, DateOrder},
    };

    fn chart(spec: ColumnSpec, values: &[&str]) -> Vec<Chart> {
        let column: Vec<String> = values.iter().map(|v| (*v).into()).collect();
        let t = SyntheticTable(Table { names: vec![spec.name.clone()], rows: column.len(), columns: vec![column] });
        charts(&t, &Plan { columns: vec![spec], person: None })
    }
    fn rows(c: &Chart) -> Vec<(&str, u32)> {
        c.bars.iter().map(|b| (b.label.as_str(), b.rows)).collect()
    }

    #[test]
    fn categories_are_counted_most_common_first_with_the_rest_named() {
        let c = chart(ColumnSpec::new("job", Role::Category), &["a", "b", "b", "", "Other", "Other", "Other"]);
        assert_eq!(rows(&c[0]), [("b", 2), ("a", 1), ("Other", 3), ("Missing", 1)]);
        assert!(!c[0].ordered);
        let many: Vec<String> = (0..30).flat_map(|i| vec![format!("v{i:02}"); 31 - i]).collect();
        let c = chart(ColumnSpec::new("job", Role::Category), &many.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(c[0].bars.len(), MOST_BARS);
        assert_eq!(c[0].not_shown, 30 - MOST_BARS as u32);
    }

    #[test]
    fn numbers_become_a_histogram_with_round_labels() {
        let spec = ColumnSpec { decimals: 2, ..ColumnSpec::new("cost", Role::Number) };
        let c = chart(spec, &["0.00", "1.50", "99.99", "100.00", ""]);
        assert!(c[0].ordered && c[0].bars.len() <= HISTOGRAM_BARS);
        assert_eq!(c[0].bars.iter().map(|b| b.rows).sum::<u32>(), 4);
        assert_eq!((c[0].low.as_str(), c[0].high.as_str(), c[0].missing), ("0.00", "100.00", 1));
    }

    #[test]
    fn dates_keep_their_layout_and_a_single_value_still_draws() {
        let format = DateFormat { order: DateOrder::Ymd, separator: '-' };
        let spec = ColumnSpec { date_format: Some(format), ..ColumnSpec::new("seen", Role::Date) };
        let c = chart(spec, &["2024-02-01", "2024-02-01"]);
        assert_eq!((c[0].low.as_str(), c[0].high.as_str()), ("2024-02-01", "2024-02-01"));
        assert_eq!(rows(&c[0]), [("2024-02-01", 2)]);
    }

    #[test]
    fn invented_identifiers_have_no_chart() {
        assert!(chart(ColumnSpec::new("email", Role::Identifier), &["a@example.com"]).is_empty());
    }
}
