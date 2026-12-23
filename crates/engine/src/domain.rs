//! Deciding, privately, which values each column can take, and rewriting every row in those terms.
//!
//! The values themselves can give people away: a job title only one person has, or the salary of the highest earner. So
//! categories must be common enough to show, and number ranges are found from noisy counts rather than from the true
//! smallest and largest values.
use crate::{
    EngineError, RealTable,
    accountant::{Budget, DELTA_K, Epsilon, split_budget},
    infer::{is_gap, parse_date, parse_number},
    mechanisms::{noisy_counts, release_threshold, released_keys},
    random::RandomSource,
    table::Table,
    types::{ColumnSpec, Person, Plan, Role},
};
use std::collections::{BTreeMap, HashMap};

/// Numbers are counted in at most this many equal steps, to keep the shape of the column.
const FINE_CELLS: i64 = 256;
/// Those steps are then joined into about this many cells, so that links with other columns stay above the noise.
const COARSE_CELLS: f64 = 32.0;
/// The second look for a number's range uses this many steps.
const RANGE_CELLS: i64 = 64;
/// Powers of two used for the first look, enough for any whole number a browser can hold exactly.
const MAGNITUDES: usize = 53;
/// How far above its noise a count must be before it is taken as a sign of real rows.
const CLEAR_OF_NOISE: f64 = 4.5;
const MAX_CATEGORIES: usize = 100;
const MAX_PUBLIC_VALUES: usize = 250;
/// The part of the one-way budget that buys a private count of all rows.
const TOTAL_SHARE: f64 = 0.02;

/// One of the values a column can take.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Value(String),
    /// Everything too rare to show.
    Other,
    Missing,
    /// Exactly zero, which many number columns contain far more often than any other value.
    Zero,
    /// Whole units from `lo`, in steps of `width`, with a noisy count for each step. A unit is the last decimal place.
    Range {
        lo: i64,
        width: i64,
        fine: Vec<f64>,
    },
}

/// A private number and the variance of its noise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    pub value: f64,
    pub variance: f64,
}

/// What may be known about one column. Everything here is already private.
#[derive(Debug, Clone, PartialEq)]
pub struct Domain {
    pub spec: ColumnSpec,
    pub cells: Vec<Cell>,
    pub one_way: Vec<f64>,
    pub variance: Vec<f64>,
}

/// The real rows, rewritten as positions in each column's list of cells. This is real data, so it stays in the engine.
pub(crate) struct Encoded {
    pub domains: Vec<Domain>,
    pub codes: Vec<Vec<u16>>,
    pub rows: usize,
    pub total: Estimate,
}

/// Limits how many rows any one person has, choosing which to keep at random.
///
/// Rows with no ID are left out. Nobody can say whose they are, and treating them as one person would let strangers push
/// each other's rows in and out, so one person could change more than the noise is sized for.
pub(crate) fn cap_rows(
    t: &RealTable,
    person: Option<&Person>,
    rng: &mut impl RandomSource,
) -> Result<RealTable, EngineError> {
    let Some(person) = person else { return Ok(t.clone()) };
    if !(1..=1000).contains(&person.max_rows) {
        return Err(EngineError::BadPlan("rows per person must be between 1 and 1,000".into()));
    }
    let t = &t.0;
    let who = t.names.iter().position(|n| *n == person.column).and_then(|i| t.columns.get(i));
    let who = who.ok_or_else(|| EngineError::BadPlan(format!("there is no column called {}", person.column)))?;

    let mut order: Vec<usize> = (0..t.rows).collect();
    rng.shuffle(&mut order);
    let mut seen: HashMap<&str, u32> = HashMap::new();
    let mut kept: Vec<usize> = order
        .into_iter()
        .filter(|r| {
            let Some(id) = who.get(*r).filter(|id| !is_gap(id)) else { return false };
            let n = seen.entry(id).or_insert(0);
            *n += 1;
            *n <= person.max_rows
        })
        .collect();
    kept.sort_unstable();
    let pick = |c: &Vec<String>| kept.iter().filter_map(|r| c.get(*r).cloned()).collect();
    let columns = t.columns.iter().map(pick).collect();
    Ok(RealTable(Table { names: t.names.clone(), columns, rows: kept.len() }))
}

/// Whether part of the budget has to be spent on finding number ranges.
pub(crate) fn needs_ranges(plan: &Plan) -> bool {
    plan.columns.iter().any(needs_range)
}

fn needs_range(c: &ColumnSpec) -> bool {
    matches!(c.role, Role::Number | Role::Date) && c.range.is_none()
}

fn has_hidden_categories(c: &ColumnSpec) -> bool {
    c.role == Role::Category && c.public_values.is_none()
}

/// Builds the list of cells for every modelled column and encodes the rows. `k` is the most rows one person can have.
pub(crate) fn build_domains(
    t: &RealTable,
    plan: &Plan,
    budget: &Budget,
    k: u32,
    rng: &mut impl RandomSource,
) -> Result<Encoded, EngineError> {
    let t = &t.0;
    if !t.names.iter().eq(plan.columns.iter().map(|c| &c.name)) {
        return Err(EngineError::BadPlan("the columns don't match the file".into()));
    }
    let share = Share::of(plan, budget, k);

    let rows = u32::try_from(t.rows).map_err(|_| EngineError::TooManyRows)?;
    let noisy = noisy_counts(&[rows], budget.one_way * TOTAL_SHARE, k, rng)?;
    let total = Estimate { value: noisy.values.iter().sum(), variance: noisy.sigma.powi(2) };

    let (mut domains, mut codes) = (Vec::new(), Vec::new());
    for (spec, values) in plan.columns.iter().zip(&t.columns).filter(|(c, _)| c.is_modelled()) {
        let (domain, code) = match spec.role {
            Role::Category => category_domain(spec, values, &share, total, rng)?,
            _ => number_domain(spec, values, &share, rng)?,
        };
        domains.push(domain);
        codes.push(code);
    }
    Ok(Encoded { domains, codes, rows: t.rows, total })
}

/// One column's part of each allowance.
struct Share {
    range: f64,
    one_way: f64,
    delta: f64,
    k: u32,
}

impl Share {
    fn of(plan: &Plan, budget: &Budget, k: u32) -> Self {
        let count = |test: fn(&ColumnSpec) -> bool| plan.columns.iter().filter(|c| test(c)).count().max(1) as f64;
        Self {
            range: budget.range / count(needs_range),
            one_way: budget.one_way * (1.0 - TOTAL_SHARE) / count(ColumnSpec::is_modelled),
            delta: DELTA_K / count(has_hidden_categories),
            k,
        }
    }
}

/// About how many rows a category needs to keep its name at this privacy level. Smaller ones usually become "Other".
/// Depends on the plan alone, so it can be shown before anything runs. `None` if no category can be hidden.
pub fn smallest_group(plan: &Plan, e: Epsilon) -> Option<f64> {
    if !plan.columns.iter().any(has_hidden_categories) {
        return None;
    }
    let k = plan.person.as_ref().map_or(1, |p| p.max_rows);
    let share = Share::of(plan, &split_budget(e, needs_ranges(plan)), k);
    let sigma = f64::from(k) / (2.0 * share.one_way).sqrt();
    Some(release_threshold(sigma, k, share.delta))
}

fn category_domain(
    spec: &ColumnSpec,
    values: &[String],
    share: &Share,
    total: Estimate,
    rng: &mut impl RandomSource,
) -> Result<(Domain, Vec<u16>), EngineError> {
    let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
    values.iter().for_each(|v| *counts.entry(v).or_insert(0) += 1);
    let missing = counts.remove("").unwrap_or(0);

    let (shown, one_way, variance) = if let Some(public) = &spec.public_values {
        // The list is public, so every value on it can be counted directly, along with everything that isn't on it.
        let mut shown: Vec<&str> = public.iter().map(|v| v.trim()).filter(|v| !v.is_empty()).collect();
        shown.sort_unstable();
        shown.dedup();
        if shown.len() > MAX_PUBLIC_VALUES {
            return Err(EngineError::BadPlan(format!("{} has more than {MAX_PUBLIC_VALUES} public values", spec.name)));
        }
        let mut table: Vec<u32> = shown.iter().map(|v| counts.remove(v).unwrap_or(0)).collect();
        table.push(counts.values().sum());
        table.push(missing);
        let noisy = noisy_counts(&table, share.one_way, share.k, rng)?;
        let variance = vec![noisy.sigma.powi(2); table.len()];
        (shown, noisy.values, variance)
    } else {
        let keys: Vec<&str> = counts.keys().copied().collect();
        let mut noisy = noisy_counts(&counts.values().copied().collect::<Vec<_>>(), share.one_way, share.k, rng)?;
        let var = noisy.sigma.powi(2);
        let mut released: Vec<(&str, f64)> = released_keys(&noisy, share.k, share.delta)
            .into_iter()
            .filter_map(|i| Some((*keys.get(i)?, *noisy.values.get(i)?)))
            .collect();
        released.sort_by(|a, b| b.1.total_cmp(&a.1));
        released.truncate(MAX_CATEGORIES);
        released.sort_unstable_by_key(|r| r.0);

        // Missing values are one more cell of the same table: same noise, no extra cost.
        noisy = noisy_counts(&[missing], share.one_way, share.k, rng)?;
        let missing: f64 = noisy.values.iter().sum();
        // How many groups were hidden is itself a secret, so "Other" is worked out from the private total and never by
        // adding up the hidden groups.
        let known = released.iter().map(|r| r.1).sum::<f64>() + missing;
        let n = released.len();
        let mut one_way: Vec<f64> = released.iter().map(|r| r.1).collect();
        one_way.extend([total.value - known, missing]);
        let mut variance = vec![var; n];
        variance.extend([total.variance + var * (n + 1) as f64, var]);
        (released.into_iter().map(|r| r.0).collect(), one_way, variance)
    };

    let other = shown.len();
    let position: HashMap<&str, usize> = shown.iter().enumerate().map(|(i, v)| (*v, i)).collect();
    let code = |v: &String| if v.is_empty() { other + 1 } else { *position.get(v.as_str()).unwrap_or(&other) } as u16;
    let codes = values.iter().map(code).collect();
    let mut cells: Vec<Cell> = shown.into_iter().map(|v| Cell::Value(v.to_owned())).collect();
    cells.extend([Cell::Other, Cell::Missing]);
    Ok((Domain { spec: spec.clone(), cells, one_way, variance }, codes))
}

fn number_domain(
    spec: &ColumnSpec,
    values: &[String],
    share: &Share,
    rng: &mut impl RandomSource,
) -> Result<(Domain, Vec<u16>), EngineError> {
    let units: Vec<Option<i64>> = values.iter().map(|v| to_units(v, spec)).collect();
    // Zero is only special for amounts. Day zero is just a date.
    let has_zero = spec.role == Role::Number;
    let is_zero = |u: i64| has_zero && u == 0;
    let range = match spec.range {
        Some(range) => Some(public_range(spec, range)?),
        None => {
            let amounts: Vec<i64> = units.iter().flatten().copied().filter(|u| !is_zero(*u)).collect();
            private_range(&amounts, share, rng)?
        }
    };

    // Without a range, there is no way to say anything about the values, so they all count as missing.
    let (lo, hi, span) = range.map_or((0, 0, 0), |(lo, hi)| (lo, hi, hi - lo + 1));
    let width = divide_up(span, FINE_CELLS).max(1);
    let steps = divide_up(span, width) as usize;
    let step_of = |u: i64| ((u.clamp(lo, hi) - lo) / width) as usize;

    // One table: every step of the range, then zero, then missing.
    let (zero, missing) = (steps, steps + 1);
    let slot = |u: &Option<i64>| {
        u.map_or(missing, |u| {
            if is_zero(u) {
                zero
            } else if steps == 0 {
                missing
            } else {
                step_of(u)
            }
        })
    };
    let mut counts = vec![0u32; steps + 2];
    for u in &units {
        if let Some(n) = counts.get_mut(slot(u)) {
            *n += 1;
        }
    }
    let noisy = noisy_counts(&counts, share.one_way, share.k, rng)?;
    let var = noisy.sigma.powi(2);
    let (fine, rest) = noisy.values.split_at(steps);

    let mut domain = Domain { spec: spec.clone(), cells: Vec::new(), one_way: Vec::new(), variance: Vec::new() };
    let mut cell_of_slot = Vec::with_capacity(steps + 2);
    // The range is only rough, so some steps at either end may hold nothing but noise. Leave those out, and count any
    // stray row there with the nearest step that stays.
    let (before, after) = empty_ends(fine, noisy.sigma);
    let fine = fine.get(before..steps - after).unwrap_or(fine);
    let mut start = before as i64;
    cell_of_slot.extend(std::iter::repeat_n(0, before));
    for group in join_steps(fine) {
        cell_of_slot.extend(std::iter::repeat_n(domain.cells.len() as u16, group.len()));
        domain.one_way.push(group.iter().sum());
        domain.variance.push(var * group.len() as f64);
        let fine = group.iter().map(|v| v.max(0.0)).collect();
        domain.cells.push(Cell::Range { lo: lo + start * width, width, fine });
        start += group.len() as i64;
    }
    cell_of_slot.extend(std::iter::repeat_n(domain.cells.len().saturating_sub(1) as u16, after));
    for (cell, value) in [Cell::Zero, Cell::Missing].into_iter().zip(rest) {
        // Dates have no zero. Neither does a column with no range, unless it is plainly full of them. Either way, that
        // slot then counts as missing.
        cell_of_slot.push(domain.cells.len() as u16);
        let unsure = range.is_none() && *value < CLEAR_OF_NOISE * noisy.sigma;
        if cell == Cell::Zero && (!has_zero || unsure) {
            continue;
        }
        domain.cells.push(cell);
        domain.one_way.push(*value);
        domain.variance.push(var);
    }
    let codes = units.iter().map(|u| cell_of_slot.get(slot(u)).copied().unwrap_or_default()).collect();
    Ok((domain, codes))
}

/// Joins neighbouring steps until each group holds a similar share of the rows. Works from noisy counts only.
fn join_steps(fine: &[f64]) -> Vec<&[f64]> {
    let target = fine.iter().map(|v| v.max(0.0)).sum::<f64>() / COARSE_CELLS;
    let mut groups = Vec::new();
    let (mut rest, mut len, mut held) = (fine, 0, 0.0);
    for v in fine {
        len += 1;
        held += v.max(0.0);
        if held >= target
            && let Some((group, after)) = rest.split_at_checked(len)
        {
            groups.push(group);
            (rest, len, held) = (after, 0, 0.0);
        }
    }
    if !rest.is_empty() {
        groups.push(rest);
    }
    groups
}

/// A value as a whole number of its last decimal place, or as a day number. `None` if missing or unreadable.
pub(crate) fn to_units(v: &str, spec: &ColumnSpec) -> Option<i64> {
    if is_gap(v) {
        return None;
    }
    match spec.role {
        Role::Date => parse_date(v, spec.date_format?),
        _ => Some(scale(parse_number(v)?, spec.decimals)),
    }
}

/// Largest whole number that floating point holds exactly.
const MAX_UNITS: f64 = 9_007_199_254_740_991.0;

fn scale(x: f64, decimals: u8) -> i64 {
    (x * 10f64.powi(decimals.into())).round().clamp(-MAX_UNITS, MAX_UNITS) as i64
}

fn public_range(spec: &ColumnSpec, (lo, hi): (f64, f64)) -> Result<(i64, i64), EngineError> {
    if !(lo.is_finite() && hi.is_finite() && lo < hi) {
        return Err(EngineError::BadPlan(format!("the range for {} is not valid", spec.name)));
    }
    let decimals = if spec.role == Role::Date { 0 } else { spec.decimals };
    Ok((scale(lo, decimals), scale(hi, decimals)))
}

/// Finds roughly where a column's values lie. First by size, in powers of two, then in equal steps. `None` if there are
/// too few rows to tell the values from the noise.
fn private_range(
    values: &[i64],
    share: &Share,
    rng: &mut impl RandomSource,
) -> Result<Option<(i64, i64)>, EngineError> {
    // Buckets run from the most negative to the most positive: −2^52 … −1, then 1 … 2^52. Zero joins the first
    // positive bucket.
    let bucket = |v: i64| {
        let size = v.unsigned_abs().max(1).ilog2() as usize;
        if v < 0 { MAGNITUDES - 1 - size } else { MAGNITUDES + size }
    };
    let ends = |b: usize| {
        if b < MAGNITUDES {
            let size = MAGNITUDES - 1 - b;
            (-((1i64 << (size + 1)) - 1), -(1i64 << size))
        } else {
            let size = b - MAGNITUDES;
            (if size == 0 { 0 } else { 1i64 << size }, (1i64 << (size + 1)) - 1)
        }
    };
    let rho = share.range / 2.0;
    let noisy = noisy_counts(&tally(values.iter().map(|v| bucket(*v)), 2 * MAGNITUDES), rho, share.k, rng)?;
    let clear = |(_, v): &(usize, &f64)| **v > CLEAR_OF_NOISE * noisy.sigma;
    let found: Vec<usize> = noisy.values.iter().enumerate().filter(clear).map(|(b, _)| b).collect();
    let (Some(first), Some(last)) = (found.first().copied(), found.last().copied()) else { return Ok(None) };
    let (lo, hi) = (ends(first).0, ends(last).1);

    let width = divide_up(hi - lo + 1, RANGE_CELLS);
    let steps = values.iter().filter(|v| (lo..=hi).contains(*v)).map(|v| ((v - lo) / width) as usize);
    let noisy = noisy_counts(&tally(steps, RANGE_CELLS as usize), rho, share.k, rng)?;
    let (before, after) = empty_ends(&noisy.values, noisy.sigma);
    Ok(Some((lo + before as i64 * width, hi.min(lo + (RANGE_CELLS - after as i64) * width - 1))))
}

/// How many steps at the start and at the end hold no sign of real rows.
fn empty_ends(counts: &[f64], sigma: f64) -> (usize, usize) {
    let reversed: Vec<f64> = counts.iter().rev().copied().collect();
    let (before, after) = (first_clear_step(counts, sigma), first_clear_step(&reversed, sigma));
    if before + after >= counts.len() { (0, 0) } else { (before, after) }
}

/// Where the rows seem to begin. Sparse edges are found by looking at runs of 1, 2, 4… steps, whose noise partly cancels.
fn first_clear_step(counts: &[f64], sigma: f64) -> usize {
    for end in 1..=counts.len() {
        for len in std::iter::successors(Some(1usize), |l| Some(l * 2)).take_while(|l| *l <= end) {
            let held: f64 = counts.get(end - len..end).unwrap_or_default().iter().sum();
            if held > CLEAR_OF_NOISE * sigma * (len as f64).sqrt() {
                return end - len;
            }
        }
    }
    0
}

/// Divides two positive numbers, rounding up.
fn divide_up(a: i64, b: i64) -> i64 {
    (a + b - 1) / b
}

fn tally(positions: impl Iterator<Item = usize>, len: usize) -> Vec<u32> {
    let mut counts = vec![0; len];
    for p in positions {
        if let Some(n) = counts.get_mut(p) {
            *n += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        infer_plan, read_csv,
        testing::{Seeded, seeded},
        types::Role,
    };
    use proptest::prelude::*;

    fn table(columns: &[(&str, Vec<String>)]) -> RealTable {
        RealTable(Table {
            names: columns.iter().map(|c| c.0.to_owned()).collect(),
            rows: columns[0].1.len(),
            columns: columns.iter().map(|c| c.1.clone()).collect(),
        })
    }
    fn build(t: &RealTable, plan: &Plan, e: f64, rng: &mut Seeded) -> Encoded {
        let budget = split_budget(Epsilon::new(e).unwrap(), needs_ranges(plan));
        build_domains(t, plan, &budget, 1, rng).unwrap()
    }
    fn plan(specs: &[(&str, Role)]) -> Plan {
        Plan { columns: specs.iter().map(|s| ColumnSpec::new(s.0, s.1)).collect(), person: None }
    }
    fn labels(d: &Domain) -> Vec<&str> {
        d.cells.iter().filter_map(|c| if let Cell::Value(v) = c { Some(v.as_str()) } else { None }).collect()
    }
    /// The lowest and highest number a column can produce.
    fn span(d: &Domain) -> (i64, i64) {
        let ends = d.cells.iter().filter_map(|c| match c {
            Cell::Range { lo, width, fine } => Some((*lo, lo + width * fine.len() as i64 - 1)),
            _ => None,
        });
        ends.fold((i64::MAX, i64::MIN), |s, e| (s.0.min(e.0), s.1.max(e.1)))
    }
    fn ages(n: usize) -> Vec<String> {
        (0..n).map(|i| (18 + (i * 37) % 72).to_string()).collect()
    }

    #[test]
    fn something_only_one_person_has_is_never_shown() {
        let mut job: Vec<_> = (0..2000).map(|i| ["nurse", "teacher"][i % 2].to_owned()).collect();
        job.push("astronaut".into());
        let t = table(&[("job", job)]);
        for seed in 0..500 {
            let e = build(&t, &plan(&[("job", Role::Category)]), 8.0, &mut seeded(seed));
            assert_eq!(labels(&e.domains[0]), ["nurse", "teacher"]);
        }
    }

    #[test]
    fn one_extreme_person_does_not_stretch_the_range() {
        let mut values = ages(5000);
        values.push("1000000000".into());
        let t = table(&[("age", values)]);
        let stretched = (0..100)
            .filter(|seed| {
                span(&build(&t, &plan(&[("age", Role::Number)]), 3.0, &mut seeded(*seed)).domains[0]).1 > 256
            })
            .count();
        assert!(stretched <= 1, "stretched {stretched} times");
    }

    #[test]
    fn ranges_are_found_closely() {
        let years: Vec<_> = (0..20_000).map(|i| (1930 + (i * 31) % 79).to_string()).collect();
        let e = build(&table(&[("born", years)]), &plan(&[("born", Role::Number)]), 3.0, &mut seeded(1));
        let (lo, hi) = span(&e.domains[0]);
        assert!((1900..=1935).contains(&lo) && (2003..=2047).contains(&hi), "{lo}..{hi}");
    }

    #[test]
    fn a_public_list_is_kept_even_when_nobody_has_the_value() {
        let t = table(&[("province", vec!["ON".into(), "QC".into(), "Atlantis".into()])]);
        let mut p = plan(&[("province", Role::Category)]);
        p.columns[0].public_values = Some(vec!["ON".into(), "QC".into(), "YT".into()]);
        let e = build(&t, &p, 1.0, &mut seeded(2));
        let d = &e.domains[0];
        assert_eq!(labels(d), ["ON", "QC", "YT"]);
        assert_eq!(d.cells[e.codes[0][2] as usize], Cell::Other);
    }

    #[test]
    fn a_public_range_is_used_as_given() {
        let t = table(&[("score", ages(100))]);
        let mut p = plan(&[("score", Role::Number)]);
        p.columns[0].range = Some((0.0, 100.0));
        assert!(!needs_ranges(&p));
        assert_eq!(span(&build(&t, &p, 1.0, &mut seeded(3)).domains[0]), (0, 100));
    }

    #[test]
    fn noisy_counts_are_close_and_know_how_noisy_they_are() {
        let job: Vec<_> = (0..9000).map(|i| ["a", "b", "c"][i % 3].to_owned()).collect();
        let e = build(&table(&[("job", job)]), &plan(&[("job", Role::Category)]), 3.0, &mut seeded(4));
        let d = &e.domains[0];
        for (cell, (count, var)) in d.cells.iter().zip(d.one_way.iter().zip(&d.variance)) {
            let truth = if matches!(cell, Cell::Value(_)) { 3000.0 } else { 0.0 };
            assert!((count - truth).abs() < 5.0 * var.sqrt(), "{cell:?}: {count} ± {}", var.sqrt());
        }
        assert!((e.total.value - 9000.0).abs() < 5.0 * e.total.variance.sqrt());
    }

    #[test]
    fn gaps_and_zeros_have_their_own_place() {
        let mut gain: Vec<String> = vec!["0".into(); 5000];
        gain.extend((0..5000).map(|i| (3000 + i % 900).to_string()));
        gain.extend(vec![String::new(); 1000]);
        let e = build(&table(&[("gain", gain)]), &plan(&[("gain", Role::Number)]), 3.0, &mut seeded(5));
        let cell = |row: usize| &e.domains[0].cells[e.codes[0][row] as usize];
        assert_eq!(cell(0), &Cell::Zero);
        assert_eq!(cell(10_500), &Cell::Missing);
        assert!(matches!(cell(7000), Cell::Range { .. }));
    }

    #[test]
    fn nobody_keeps_more_rows_than_agreed() {
        let who: Vec<_> = (0..300).map(|i| format!("p{}", if i < 200 { 0 } else { i % 50 })).collect();
        let visit: Vec<_> = (0..300).map(|i| i.to_string()).collect();
        let t = table(&[("who", who), ("visit", visit)]);
        let person = Person { column: "who".into(), max_rows: 3 };
        let a = cap_rows(&t, Some(&person), &mut seeded(6)).unwrap();
        let b = cap_rows(&t, Some(&person), &mut seeded(7)).unwrap();
        for capped in [&a, &b] {
            let mut seen = std::collections::HashMap::new();
            capped.0.columns[0].iter().for_each(|w| *seen.entry(w.clone()).or_insert(0) += 1);
            assert_eq!(seen.len(), 50);
            assert!(seen.values().all(|n| *n <= 3));
            assert_eq!(seen["p0"], 3);
        }
        assert_ne!(a, b, "which rows are kept should be random");
        assert!(cap_rows(&t, Some(&Person { column: "nope".into(), max_rows: 3 }), &mut seeded(8)).is_err());
    }

    #[test]
    fn rows_without_an_id_are_left_out_so_nobody_can_affect_anyone_elses() {
        // Five strangers whose ID is missing, in every way a file can say so, and someone who may or may not be there.
        let strangers = ["", "NA", "", "null", "N/A"];
        let with = |visits: usize| {
            let ids =
                strangers.iter().map(|s| (*s).to_owned()).chain((0..visits).map(|_| "p1".into())).chain(["p2".into()]);
            let ids: Vec<String> = ids.collect();
            table(&[("who", ids)])
        };
        let person = Person { column: "who".into(), max_rows: 3 };
        for seed in 0..50 {
            let kept = |visits| cap_rows(&with(visits), Some(&person), &mut seeded(seed)).unwrap().0.columns.remove(0);
            assert_eq!(kept(0), ["p2"]);
            assert_eq!(kept(10), ["p1", "p1", "p1", "p2"]);
        }
    }

    #[test]
    fn a_plan_that_does_not_fit_the_file_is_refused() {
        let t = table(&[("a", ages(10))]);
        let budget = split_budget(Epsilon::new(1.0).unwrap(), true);
        let mut bad_range = plan(&[("a", Role::Number)]);
        bad_range.columns[0].range = Some((5.0, 1.0));
        for p in [plan(&[("b", Role::Number)]), plan(&[]), bad_range] {
            assert!(matches!(build_domains(&t, &p, &budget, 1, &mut seeded(9)), Err(EngineError::BadPlan(_))));
        }
    }

    #[test]
    fn the_smallest_group_kept_matches_the_real_threshold() {
        let names: Vec<String> = (0..15).map(|i| format!("c{i}")).collect();
        let specs: Vec<_> = names.iter().map(|n| (n.as_str(), Role::Category)).collect();
        let size = |e: f64| smallest_group(&plan(&specs), Epsilon::new(e).unwrap()).unwrap();
        let sizes = [size(1.0), size(3.0), size(8.0)];
        for (got, expected) in sizes.iter().zip([258.0, 90.0, 37.0]) {
            assert!((got / expected - 1.0).abs() < 0.03, "{sizes:?}");
        }
        assert_eq!(smallest_group(&plan(&[("age", Role::Number)]), Epsilon::new(1.0).unwrap()), None);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]
        #[test]
        fn every_row_lands_in_a_real_cell(
            rows in prop::collection::vec(("[ab]?", "-?[0-9]{0,9}(\\.[0-9]{1,3})?", "(20[0-2][0-9]-0[1-9]-1[0-9])?"), 1..40),
            seed: u64
        ) {
            let text: String = rows.iter().map(|r| format!("x{},{},{}\n", r.0, r.1, r.2)).collect();
            let t = read_csv(format!("a,b,c\n{text}").as_bytes()).unwrap();
            let e = build(&t, &infer_plan(&t), 1.0, &mut seeded(seed));
            for (d, codes) in e.domains.iter().zip(&e.codes) {
                prop_assert_eq!(codes.len(), rows.len());
                prop_assert!(codes.iter().all(|c| (*c as usize) < d.cells.len()));
                prop_assert_eq!(d.cells.len(), d.one_way.len());
                prop_assert_eq!(d.cells.len(), d.variance.len());
                prop_assert!(d.one_way.iter().chain(&d.variance).all(|v| v.is_finite()));
            }
        }
    }
}
