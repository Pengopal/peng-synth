//! Guessing what each column holds, so the person only has to check rather than fill in a form.
use crate::{
    RealTable,
    types::{ColumnSpec, DateFormat, DateOrder, FakeKind, Plan, Role},
};
use std::collections::HashSet;

const MAX_DECIMALS: usize = 6;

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

fn present(values: &[String]) -> Vec<&str> {
    values.iter().map(String::as_str).filter(|v| !is_gap(v)).collect()
}

fn as_identifier(name: &str, fake: FakeKind) -> ColumnSpec {
    ColumnSpec { fake: Some(fake), ..ColumnSpec::new(name, Role::Identifier) }
}

fn as_number(name: &str, present: &[&str]) -> Option<ColumnSpec> {
    let decimals = present.iter().map(|v| decimals_in(v)).max()?.min(MAX_DECIMALS) as u8;
    let fits = present.iter().all(|v| parse_number(v).is_some());
    fits.then(|| ColumnSpec { decimals, ..ColumnSpec::new(name, Role::Number) })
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
        None if present.len() >= 20 && distinct * 10 > present.len() * 9 => identifier(FakeKind::Sequence),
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

fn decimals_in(v: &str) -> usize {
    v.split_once('.').map_or(0, |(_, after)| after.bytes().take_while(u8::is_ascii_digit).count())
}

fn is_email(v: &str) -> bool {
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
