//! Guessing what each column holds, so the person only has to check rather than fill in a form.
use crate::{
    RealTable,
    types::{ColumnSpec, DateFormat, DateOrder, FakeKind, Plan, Role},
};
use std::collections::HashSet;

/// The most decimals a column gets, unless that would wipe out what tells its values apart.
const USUAL_DECIMALS: usize = 6;
/// `f64` can't be relied on for more than this.
const MOST_DECIMALS: usize = 15;
/// 1000-01-01 and 9999-12-31, the dates that four digits of year can write.
pub(crate) const FIRST_DAY: i64 = -354_285;
pub(crate) const LAST_DAY: i64 = 2_932_896;

pub fn infer_plan(t: &RealTable) -> Plan {
    let columns = t.0.names.iter().zip(&t.0.columns).map(|(name, values)| infer_column(name, values)).collect();
    Plan { columns, person: None }
}

/// Every way each column could sensibly be read, for the person to choose from. A type that some values don't fit is not
/// offered, because those values would silently go missing.
pub fn readings(t: &RealTable) -> Vec<Vec<ColumnSpec>> {
    let read = |(name, values): (&String, &Vec<String>)| {
        let present = present(values);
        let guess = infer_column(name, values);
        let identifier = if guess.role == Role::Identifier { guess } else { as_identifier(name, FakeKind::Sequence) };
        [
            Some(ColumnSpec::new(name, Role::Category)),
            as_number(name, &present),
            as_date(name, &present),
            Some(identifier),
            Some(ColumnSpec::new(name, Role::Drop)),
        ]
        .into_iter()
        .flatten()
        .collect()
    };
    t.0.names.iter().zip(&t.0.columns).map(read).collect()
}

/// Which columns hold amounts that a symbol or separator stops us reading, such as `$52,300` or `30,15`.
pub fn almost_numbers(t: &RealTable) -> Vec<bool> {
    t.0.columns.iter().map(|values| are_amounts(&present(values))).collect()
}

fn are_amounts(present: &[&str]) -> bool {
    present.iter().any(|v| parse_number(v).is_none())
        && present
            .iter()
            .all(|v| parse_number(v).is_some() || plain_amount(v).is_some_and(|p| parse_number(&p).is_some()))
}

/// `$52,300` as `52300` and `1.234,50 €` as `1234.50`. `None` if the separators don't make sense.
fn plain_amount(v: &str) -> Option<String> {
    let bare = v.replace(['$', '€', '£', '¥', '₹', '%'], "");
    let bare = bare.trim().replace(['\u{a0}', '\u{202f}', '\''], " ");
    // The last comma or full stop marks the decimals, unless it only groups thousands.
    let last = bare.rfind([',', '.']);
    let (whole, part) = match last.and_then(|at| bare.split_at_checked(at)) {
        Some((whole, rest)) => {
            let mark = rest.get(..1)?;
            let groups = rest.len() == 4 && mark == "," && !whole.contains('.');
            if groups || whole.contains(mark) { (bare.as_str(), "") } else { (whole, rest.get(1..)?) }
        }
        None => (bare.as_str(), ""),
    };
    let mut groups = whole.split([',', '.', ' ']);
    let first = groups.next()?;
    let rest: Vec<&str> = groups.collect();
    if !rest.is_empty() && (first.trim_start_matches('-').len() > 3 || rest.iter().any(|g| g.len() != 3)) {
        return None;
    }
    let point = if part.is_empty() { "" } else { "." };
    Some(format!("{first}{}{point}{part}", rest.concat()))
}

fn present(values: &[String]) -> Vec<&str> {
    values.iter().map(String::as_str).filter(|v| !is_gap(v)).collect()
}

fn as_identifier(name: &str, fake: FakeKind) -> ColumnSpec {
    ColumnSpec { fake: Some(fake), ..ColumnSpec::new(name, Role::Identifier) }
}

fn as_number(name: &str, present: &[&str]) -> Option<ColumnSpec> {
    let numbers = present.iter().map(|v| parse_number(v)).collect::<Option<Vec<f64>>>()?;
    let needed = present.iter().map(|v| decimals_in(v)).max()?;
    let decimals = if needed <= USUAL_DECIMALS {
        needed
    } else {
        let different = |scale: f64| numbers.iter().map(|x| (x * scale).round() as i64).collect::<HashSet<_>>().len();
        let all = numbers.iter().map(|x| x.to_bits()).collect::<HashSet<_>>().len();
        (USUAL_DECIMALS..=needed.min(MOST_DECIMALS)).find(|d| different(10f64.powi(*d as i32)) * 2 > all)?
    };
    Some(ColumnSpec { decimals: decimals as u8, ..ColumnSpec::new(name, Role::Number) })
}

fn as_date(name: &str, present: &[&str]) -> Option<ColumnSpec> {
    let format = date_format(present)?;
    Some(ColumnSpec { date_format: Some(format), ..ColumnSpec::new(name, Role::Date) })
}

fn infer_column(name: &str, values: &[String]) -> ColumnSpec {
    let present = present(values);
    let identifier = |fake| as_identifier(name, fake);
    let category = ColumnSpec::new(name, Role::Category);
    if present.is_empty() {
        return category;
    }
    let all = |test: fn(&str) -> bool| present.iter().all(|v| test(v));
    if all(is_email) {
        return identifier(FakeKind::Email);
    }
    if all(is_uuid) {
        return identifier(FakeKind::Uuid);
    }
    if all(is_phone) {
        return identifier(FakeKind::Phone);
    }

    let distinct = present.iter().collect::<HashSet<_>>().len();
    // "department name" repeats a short list. "customer name" mostly doesn't.
    if let Some(fake) = fake_for_header(name)
        && (distinct > 100 || distinct * 5 > present.len())
    {
        return identifier(fake);
    }
    if let Some(date) = as_date(name, &present) {
        return date;
    }
    match as_number(name, &present) {
        // Two different numbers are nearly always a yes and a no.
        Some(number) if distinct > 2 => number,
        None if present.len() >= 20 && !are_amounts(&present) && distinct * 10 > present.len() * 9 => {
            identifier(FakeKind::Sequence)
        }
        _ => category,
    }
}

/// Empty, or one of the ways spreadsheets and statistics tools write "no value".
pub(crate) fn is_gap(v: &str) -> bool {
    matches!(v, "" | "NA" | "N/A" | "NaN" | "nan" | "null" | "NULL" | "None")
}

/// Reads a plain number. Codes with a leading zero, such as the postcode 02139, are not numbers.
pub(crate) fn parse_number(v: &str) -> Option<f64> {
    let digits = v.strip_prefix(['-', '+']).unwrap_or(v);
    let mut chars = digits.chars();
    let (first, second) = (chars.next()?, chars.next());
    let coded = first == '0' && second.is_some_and(|c| c.is_ascii_digit());
    if coded || !(first.is_ascii_digit() || first == '.') {
        return None;
    }
    v.parse().ok().filter(|x: &f64| x.is_finite())
}

/// Digits after the decimal point once any exponent is written out: `1.5e-3` is 0.0015, so four.
fn decimals_in(v: &str) -> usize {
    let (digits, exponent) = v.split_once(['e', 'E']).unwrap_or((v, "0"));
    let written = digits.split_once('.').map_or(0, |(_, after)| after.len()) as i64;
    let exponent = exponent.parse::<i64>().unwrap_or(0);
    usize::try_from(written.saturating_sub(exponent)).unwrap_or(0)
}

pub(crate) fn is_email(v: &str) -> bool {
    v.split_once('@').is_some_and(|(user, domain)| {
        !user.is_empty() && domain.contains('.') && !v.contains(char::is_whitespace) && !domain.contains('@')
    })
}

fn is_uuid(v: &str) -> bool {
    v.len() == 36
        && v.bytes()
            .enumerate()
            .all(|(i, b)| if [8, 13, 18, 23].contains(&i) { b == b'-' } else { b.is_ascii_hexdigit() })
}

fn is_phone(v: &str) -> bool {
    let digits = v.bytes().filter(u8::is_ascii_digit).count();
    (10..=15).contains(&digits) && digits < v.len() && v.chars().all(|c| c.is_ascii_digit() || " ()+-.".contains(c))
}

/// What to invent for a column whose name says it identifies someone.
fn fake_for_header(name: &str) -> Option<FakeKind> {
    // Treats "PassengerId", "passenger_id" and "Passenger ID" the same way: the last word is what counts.
    let mut words = vec![String::new()];
    let mut after_lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() || (c.is_uppercase() && after_lower) {
            words.push(String::new());
        }
        if c.is_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.push(c);
        }
        after_lower = c.is_lowercase();
    }
    let last = words.into_iter().rfind(|w| !w.is_empty())?;
    match last.to_lowercase().as_str() {
        "name" | "firstname" | "lastname" | "fullname" | "surname" | "username" => Some(FakeKind::Name),
        "email" => Some(FakeKind::Email),
        "phone" | "mobile" | "telephone" => Some(FakeKind::Phone),
        "uuid" => Some(FakeKind::Uuid),
        "id" | "ssn" | "address" => Some(FakeKind::Sequence),
        _ => None,
    }
}

/// The layout that fits every value, if there is one.
fn date_format(values: &[&str]) -> Option<DateFormat> {
    let separator = values.first()?.chars().find(|c| !c.is_ascii_digit()).filter(|c| "-/.".contains(*c))?;
    // American order is tried first; one day above 12 rules it out.
    [DateOrder::Ymd, DateOrder::Mdy, DateOrder::Dmy]
        .into_iter()
        .map(|order| DateFormat { order, separator })
        .find(|f| values.iter().all(|v| parse_date(v, *f).is_some()))
}

pub(crate) fn looks_like_a_date(v: &str) -> bool {
    date_format(&[v]).is_some()
}

/// Days since 1 January 1970. A time of day after the date is ignored.
pub(crate) fn parse_date(v: &str, f: DateFormat) -> Option<i64> {
    let date = v.split([' ', 'T']).next()?;
    let mut parts = date.split(f.separator).map(|p| if p.len() <= 4 { p.parse::<u32>().ok() } else { None });
    let (a, b, c) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() {
        return None;
    }
    let (y, m, d) = match f.order {
        DateOrder::Ymd => (a, b, c),
        DateOrder::Mdy => (c, a, b),
        DateOrder::Dmy => (c, b, a),
    };
    if y < 1000 { None } else { to_days(y.into(), m, d) }
}

pub(crate) fn format_date(days: i64, f: DateFormat) -> String {
    let (y, m, d) = from_days(days);
    let s = f.separator;
    match f.order {
        DateOrder::Ymd => format!("{y:04}{s}{m:02}{s}{d:02}"),
        DateOrder::Mdy => format!("{m:02}{s}{d:02}{s}{y:04}"),
        DateOrder::Dmy => format!("{d:02}{s}{m:02}{s}{y:04}"),
    }
}

/// Calendar date to day number. The year is treated as starting in March, so the leap day comes last and every month
/// before it has a fixed offset.
fn to_days(y: i64, m: u32, d: u32) -> Option<i64> {
    if !(1..=12).contains(&m) || d == 0 {
        return None;
    }
    let (year, month) = if m > 2 { (y, i64::from(m) - 3) } else { (y - 1, i64::from(m) + 9) };
    let days = 365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + (153 * month + 2) / 5;
    let days = days + i64::from(d) - 1 - 719_468;
    // Converting back catches dates that don't exist, such as 30 February.
    (from_days(days) == (y, m, d)).then_some(days)
}

fn from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let (m, carry) = if month < 10 { (month + 3, 0) } else { (month - 9, 1) };
    (year_of_era + era * 400 + carry, m as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{read_csv, types::DateOrder};

    /// The plan for a single column holding these values.
    fn guess(name: &str, values: &[&str]) -> ColumnSpec {
        let quoted: Vec<_> = values.iter().map(|v| format!("\"{v}\"\n")).collect();
        let t = read_csv(format!("{name}\n{}", quoted.concat()).as_bytes()).unwrap();
        infer_plan(&t).columns.remove(0)
    }
    fn many(f: impl Fn(usize) -> String) -> Vec<String> {
        (0..40).map(f).collect()
    }
    fn guess_many(name: &str, f: impl Fn(usize) -> String) -> ColumnSpec {
        guess(name, &many(f).iter().map(String::as_str).collect::<Vec<_>>())
    }

    #[test]
    fn numbers_are_numbers_only_when_all_of_them_are() {
        assert_eq!(guess("cost", &["1.5", "-2", "3e2"]).role, Role::Number);
        assert_eq!(guess("cost", &["1,234", "$5", "n/a"]).role, Role::Category);
        assert_eq!(guess("cost", &["12", "13", "14", "about 15"]).role, Role::Category);
    }

    #[test]
    fn gaps_written_as_na_do_not_stop_a_column_being_numbers() {
        assert_eq!(guess("cost", &["1", "NA", "3", "4"]).role, Role::Number);
    }

    #[test]
    fn decimals_follow_the_file() {
        assert_eq!(guess("cost", &["1.50", "2.255", "3"]).decimals, 3);
        assert_eq!(guess("age", &["41", "42", "43"]).decimals, 0);
    }

    #[test]
    fn small_numbers_in_scientific_notation_keep_their_detail() {
        assert_eq!(guess("dose", &["1.5E-03", "9.9e-05", "2"]).decimals, 6);
        assert_eq!(guess("dose", &["1e-3", "2e-3", "1.25E+02"]).decimals, 3);
        assert_eq!(guess("dose", &["3e2", "4e2", "5.1e1"]).decimals, 0);
        // Six decimals would turn all of these into zero.
        let tiny = guess_many("mass", |i| format!("{}e-10", i + 1));
        assert_eq!((tiny.role, tiny.decimals), (Role::Number, 10));
        // One speck of rounding error is no reason to write every number out in full.
        assert_eq!(guess("x", &["0.25", "0.5", "0.75", "1.2e-17"]).decimals, 6);
        // Too small to hold at all, so not offered as a number.
        assert_ne!(guess_many("mass", |i| format!("{}e-30", i + 1)).role, Role::Number);
    }

    #[test]
    fn amounts_with_symbols_are_noticed_and_never_taken_for_ids() {
        for f in [
            |i: usize| format!("${},{:03}", 40 + i, 300 + i),
            |i: usize| format!("{},{:02}", 30 + i, i),
            |i: usize| format!("1.{:03},50 €", 100 + i),
            |i: usize| format!("{i}%"),
        ] {
            assert_eq!(guess_many("salary", f).role, Role::Category);
            let quoted: String = many(f).iter().map(|v| format!("\"{v}\"\n")).collect();
            assert_eq!(almost_numbers(&read_csv(format!("salary\n{quoted}").as_bytes()).unwrap()), [true]);
        }
        let t = read_csv(b"zip,cost,job,seen\n02139,1.5,nurse,2024-01-05\n10001,2,judge,2024-01-06\n").unwrap();
        assert_eq!(almost_numbers(&t), [false; 4]);
    }

    #[test]
    fn yes_no_flags_and_codes_are_categories() {
        assert_eq!(guess("smoker", &["0", "1", "1"]).role, Role::Category);
        assert_eq!(guess("zip", &["02139", "10001", "94105"]).role, Role::Category);
    }

    #[test]
    fn dates_are_recognised_with_their_layout() {
        let iso = guess("seen", &["2020-01-31", "2021-12-01"]);
        assert_eq!((iso.role, iso.date_format.unwrap().separator), (Role::Date, '-'));
        assert_eq!(guess("seen", &["03/04/2020"]).date_format.unwrap().order, DateOrder::Mdy);
        assert_eq!(guess("seen", &["03/04/2020", "13/04/2020"]).date_format.unwrap().order, DateOrder::Dmy);
        assert_eq!(guess("seen", &["2024-01-05 13:22:11", "2024-01-06T09:00:00Z"]).role, Role::Date);
        assert_eq!(guess("seen", &["2020-13-45", "2020-01-01"]).role, Role::Category);
        assert_eq!(guess("seen", &["13/13/2020", "01/01/2020"]).role, Role::Category);
    }

    #[test]
    fn things_that_identify_people_are_replaced() {
        let fake = |c: ColumnSpec| (c.role, c.fake);
        assert_eq!(
            fake(guess_many("contact", |i| format!("p{i}@mail.org"))),
            (Role::Identifier, Some(FakeKind::Email))
        );
        assert_eq!(
            fake(guess_many("call", |i| format!("(416) 555-{:04}", i))),
            (Role::Identifier, Some(FakeKind::Phone))
        );
        assert_eq!(
            fake(guess_many("ref", |i| format!("123e4567-e89b-12d3-a456-4266141740{i:02}"))),
            (Role::Identifier, Some(FakeKind::Uuid))
        );
        assert_eq!(fake(guess_many("Full Name", |i| format!("Person {i}"))), (Role::Identifier, Some(FakeKind::Name)));
        assert_eq!(fake(guess_many("PassengerId", |i| i.to_string())), (Role::Identifier, Some(FakeKind::Sequence)));
        assert_eq!(
            fake(guess_many("notes", |i| format!("free text {i}"))),
            (Role::Identifier, Some(FakeKind::Sequence))
        );
    }

    #[test]
    fn a_short_repeating_list_is_not_mistaken_for_people() {
        assert_eq!(guess_many("department name", |i| ["Cardiology", "Surgery"][i % 2].into()).role, Role::Category);
        assert_eq!(guess_many("paid", |i| i.to_string()).role, Role::Number);
    }

    #[test]
    fn an_empty_column_is_allowed() {
        let t = read_csv(b"a,b\n1,\n2,\n").unwrap();
        assert_eq!(infer_plan(&t).columns[1].role, Role::Category);
    }

    #[test]
    fn days_convert_both_ways() {
        for (y, m, d) in [(1970, 1, 1), (2000, 2, 29), (1899, 12, 31), (2024, 12, 31), (1600, 3, 1)] {
            assert_eq!(from_days(to_days(y, m, d).unwrap()), (y, m, d));
        }
        assert_eq!((to_days(1000, 1, 1), to_days(9999, 12, 31)), (Some(FIRST_DAY), Some(LAST_DAY)));
        assert_eq!(to_days(1970, 1, 2), Some(1));
        assert_eq!(to_days(2023, 2, 29), None);
    }

    #[test]
    fn only_readings_that_fit_every_value_are_offered() {
        let t = read_csv(b"zip,seen,mixed,cost\n02139,2024-01-05,1,1.50\n10001,2024-02-05,x,2\n").unwrap();
        let roles: Vec<Vec<Role>> = readings(&t).iter().map(|c| c.iter().map(|s| s.role).collect()).collect();
        use Role::*;
        assert_eq!(roles[0], [Category, Identifier, Drop]);
        assert_eq!(roles[1], [Category, Date, Identifier, Drop]);
        assert_eq!(roles[2], [Category, Identifier, Drop]);
        assert_eq!(roles[3], [Category, Number, Identifier, Drop]);
        assert_eq!(readings(&t)[3][1].decimals, 2);
        assert!(readings(&t)[1][1].date_format.is_some());
    }

    #[test]
    fn the_guess_is_always_one_of_the_readings() {
        let t = read_csv(&crate::clinic_csv(500)).unwrap();
        for (guess, offered) in infer_plan(&t).columns.iter().zip(readings(&t)) {
            assert!(offered.contains(guess), "{guess:?}");
        }
    }
}
