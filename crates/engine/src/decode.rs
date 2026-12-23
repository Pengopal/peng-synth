//! Turning positions back into values people can read.
use crate::{
    SyntheticTable,
    domain::{Cell, Domain},
    fakes::fake_column,
    infer::{FIRST_DAY, LAST_DAY, format_date},
    random::RandomSource,
    table::Table,
    types::{ColumnSpec, FakeKind, Plan, Role},
};

/// Writes the synthetic table with the original column names and order. Dropped columns are left out.
pub(crate) fn decode(
    codes: &[Vec<u16>],
    rows: usize,
    domains: &[Domain],
    plan: &Plan,
    rng: &mut impl RandomSource,
) -> SyntheticTable {
    let mut modelled = domains.iter().zip(codes);
    let (mut names, mut columns) = (Vec::new(), Vec::new());
    for spec in plan.columns.iter().filter(|c| c.role != Role::Drop) {
        let column = if spec.role == Role::Identifier {
            fake_column(spec.fake.unwrap_or(FakeKind::Sequence), rows, rng)
        } else if let Some((domain, codes)) = modelled.next() {
            codes
                .iter()
                .map(|c| domain.cells.get(usize::from(*c)).map_or_else(String::new, |v| show(v, spec, rng)))
                .collect()
        } else {
            vec![String::new(); rows]
        };
        names.push(spec.name.clone());
        columns.push(column);
    }
    SyntheticTable(Table { names, columns, rows })
}

fn show(cell: &Cell, spec: &ColumnSpec, rng: &mut impl RandomSource) -> String {
    match cell {
        Cell::Value(v) => v.clone(),
        Cell::Other => "Other".into(),
        Cell::Missing => String::new(),
        Cell::Zero => show_units(0, spec),
        Cell::Range { lo, width, fine } => {
            let step = pick_step(fine, rng) as i64;
            let units = lo + step * width + rng.below(*width as u128) as i64;
            show_units(units, spec)
        }
    }
}

/// Picks a step in proportion to its noisy count, or evenly if noise left nothing to go on.
fn pick_step(fine: &[f64], rng: &mut impl RandomSource) -> usize {
    let total: f64 = fine.iter().sum();
    if total <= 0.0 {
        return rng.index(fine.len());
    }
    let mut left = rng.unit() * total;
    for (i, v) in fine.iter().enumerate() {
        if left < *v {
            return i;
        }
        left -= v;
    }
    // Only rounding can bring us here.
    fine.iter().rposition(|v| *v > 0.0).unwrap_or(0)
}

/// Writes a whole number of units as a date, or as a number with the column's usual decimals.
pub(crate) fn show_units(units: i64, spec: &ColumnSpec) -> String {
    let is_date = spec.role == Role::Date;
    let unit = if is_date { 1 } else { 10i64.pow(u32::from(spec.decimals.min(15))) };
    // The last step of a range can reach a little past the end the person gave.
    let units = spec.range.map_or(units, |(lo, hi)| {
        let end = |x: f64| (x * unit as f64).round() as i64;
        units.clamp(end(lo).min(end(hi)), end(hi))
    });
    if let (true, Some(format)) = (is_date, spec.date_format) {
        return format_date(units.clamp(FIRST_DAY, LAST_DAY), format);
    }
    if spec.decimals == 0 {
        return units.to_string();
    }
    let sign = if units < 0 { "-" } else { "" };
    let (whole, part) = (units.unsigned_abs() / unit as u64, units.unsigned_abs() % unit as u64);
    format!("{sign}{whole}.{part:0width$}", width = usize::from(spec.decimals))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        testing::seeded,
        types::{DateFormat, DateOrder, FakeKind},
    };

    fn domain(spec: ColumnSpec, cells: Vec<Cell>) -> Domain {
        let n = cells.len();
        Domain { spec, cells, one_way: vec![1.0; n], variance: vec![1.0; n] }
    }
    fn decoded(d: Domain, codes: Vec<u16>) -> Vec<String> {
        let rows = codes.len();
        let plan = Plan { columns: vec![d.spec.clone()], person: None };
        decode(&[codes], rows, &[d], &plan, &mut seeded(1)).0.columns.remove(0)
    }

    #[test]
    fn categories_and_gaps_read_as_people_expect() {
        let d = domain(
            ColumnSpec::new("job", Role::Category),
            vec![Cell::Value("nurse".into()), Cell::Other, Cell::Missing],
        );
        assert_eq!(decoded(d, vec![0, 1, 2]), ["nurse", "Other", ""]);
    }

    #[test]
    fn numbers_keep_their_decimals_and_stay_in_range() {
        let spec = ColumnSpec { decimals: 2, range: Some((-1.0, 1.0)), ..ColumnSpec::new("x", Role::Number) };
        let d = domain(spec, vec![Cell::Range { lo: -100, width: 30, fine: vec![1.0; 7] }, Cell::Zero]);
        let out = decoded(d, [vec![0; 2000], vec![1]].concat());
        assert_eq!(out.last().unwrap(), "0.00");
        for v in &out {
            assert_eq!(v.split_once('.').unwrap().1.len(), 2, "{v}");
            assert!((-1.0..=1.0).contains(&v.parse::<f64>().unwrap()), "{v}");
        }
        assert!(out.iter().any(|v| v.starts_with("-0.")), "small negatives keep their sign");
    }

    #[test]
    fn numbers_follow_the_fine_shape_inside_a_cell() {
        let d = domain(
            ColumnSpec::new("x", Role::Number),
            vec![Cell::Range { lo: 10, width: 1, fine: vec![0.0, 3.0, 1.0] }],
        );
        let out = decoded(d, vec![0; 8000]);
        let count = |v: &str| out.iter().filter(|o| *o == v).count() as f64 / 8000.0;
        assert_eq!(count("10"), 0.0);
        assert!((count("11") - 0.75).abs() < 0.03);
        let flat =
            domain(ColumnSpec::new("x", Role::Number), vec![Cell::Range { lo: 10, width: 1, fine: vec![0.0, 0.0] }]);
        let out = decoded(flat, vec![0; 100]);
        assert!(out.contains(&"10".into()) && out.contains(&"11".into()));
    }

    #[test]
    fn dates_come_back_in_the_same_layout() {
        let format = DateFormat { order: DateOrder::Dmy, separator: '/' };
        let spec = ColumnSpec { date_format: Some(format), ..ColumnSpec::new("seen", Role::Date) };
        assert_eq!(
            decoded(domain(spec, vec![Cell::Range { lo: 0, width: 1, fine: vec![1.0] }]), vec![0]),
            ["01/01/1970"]
        );
    }

    #[test]
    fn dates_stay_inside_a_public_range_and_the_calendar() {
        let format = Some(DateFormat { order: DateOrder::Ymd, separator: '-' });
        let spec = ColumnSpec { date_format: format, ..ColumnSpec::new("seen", Role::Date) };
        let public = ColumnSpec { range: Some((0.0, 9.0)), ..spec.clone() };
        let past_the_end = vec![Cell::Range { lo: 0, width: 7, fine: vec![1.0; 2] }];
        let out = decoded(domain(public, past_the_end), vec![0; 500]);
        assert!(out.iter().all(|d| d.as_str() <= "1970-01-10"), "{:?}", out.iter().max());
        // 9999-12-31 is a common way to say "no end date".
        let far = vec![Cell::Range { lo: 2_932_800, width: 5000, fine: vec![1.0] }];
        let out = decoded(domain(spec, far), vec![0; 500]);
        assert!(out.iter().all(|d| d.len() == 10 && d.as_str() <= "9999-12-31"), "{:?}", out.iter().max());
    }

    #[test]
    fn columns_keep_their_order_and_dropped_ones_disappear() {
        let id = ColumnSpec { fake: Some(FakeKind::Sequence), ..ColumnSpec::new("id", Role::Identifier) };
        let job = ColumnSpec::new("job", Role::Category);
        let plan = Plan { columns: vec![id, ColumnSpec::new("secret", Role::Drop), job.clone()], person: None };
        let t = decode(&[vec![0, 0]], 2, &[domain(job, vec![Cell::Value("nurse".into())])], &plan, &mut seeded(2)).0;
        assert_eq!(t.names, ["id", "job"]);
        assert_eq!(t.columns, [["1", "2"], ["nurse", "nurse"]]);
        assert_eq!(t.rows, 2);
    }
}
