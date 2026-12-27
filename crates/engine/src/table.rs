//! Reading and writing CSV files.
//!
//! Real and synthetic tables are different types. [`write_csv`] accepts only a [`SyntheticTable`], so code that tried
//! to export real rows would not compile.
use crate::{
    EngineError,
    infer::{is_email, is_gap, looks_like_a_date, parse_number},
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashSet},
};

pub const MAX_BYTES: usize = 100 * 1024 * 1024;
pub const MAX_ROWS: usize = 500_000;
pub const MAX_COLUMNS: usize = 50;

/// Values by column. An empty string means the value is missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Table {
    pub names: Vec<String>,
    pub columns: Vec<Vec<String>>,
    pub rows: usize,
}

impl Table {
    fn preview(&self, n: usize) -> Vec<Vec<String>> {
        (0..self.rows.min(n)).map(|r| self.columns.iter().filter_map(|c| c.get(r).cloned()).collect()).collect()
    }
}

/// The file as it was opened. Its rows can be shown back to the person who opened it, and nothing more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealTable(pub(crate) Table);

impl RealTable {
    pub fn names(&self) -> &[String] {
        &self.0.names
    }

    /// The true number of rows. For the person's own screen before a run, never for anything they might share.
    pub fn rows(&self) -> usize {
        self.0.rows
    }

    /// The first `n` rows, so the person can check their columns.
    pub fn preview(&self, n: usize) -> Vec<Vec<String>> {
        self.0.preview(n)
    }

    /// Every different value in a column and how many rows have it, or `None` if there are more than `most`. For the
    /// person's own screen, so that they can check a list before calling it public.
    pub fn values(&self, name: &str, most: usize) -> Option<Vec<(&str, usize)>> {
        let mut found = BTreeMap::new();
        for v in self.column(name)?.iter().filter(|v| !v.is_empty()) {
            *found.entry(v.as_str()).or_insert(0) += 1;
            if found.len() > most {
                return None;
            }
        }
        Some(found.into_iter().collect())
    }

    /// Whether any value appears twice, which in a column of IDs means one person has several rows.
    pub fn repeats(&self, name: &str) -> bool {
        let mut seen = HashSet::new();
        self.column(name).unwrap_or_default().iter().filter(|v| !is_gap(v)).any(|v| !seen.insert(v))
    }

    /// How many rows have nothing in this column. For the person's own screen.
    pub fn gaps(&self, name: &str) -> usize {
        self.column(name).unwrap_or_default().iter().filter(|v| is_gap(v)).count()
    }

    fn column(&self, name: &str) -> Option<&[String]> {
        self.0.names.iter().position(|n| n == name).and_then(|i| self.0.columns.get(i)).map(Vec::as_slice)
    }
}

/// Invented rows. Only the engine can make one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntheticTable(pub(crate) Table);

impl SyntheticTable {
    pub fn names(&self) -> &[String] {
        &self.0.names
    }

    pub fn rows(&self) -> usize {
        self.0.rows
    }

    pub fn preview(&self, n: usize) -> Vec<Vec<String>> {
        self.0.preview(n)
    }
}

/// Whether the column names look like somebody's details, which happens when a file has no names. Names aren't
/// protected, so that person would be in every copy.
pub fn first_row_looks_like_data(t: &RealTable) -> bool {
    let details = |name: &str| parse_number(name).is_some() || is_email(name) || looks_like_a_date(name);
    t.0.names.iter().zip(&t.0.columns).any(|(name, values)| details(name) || values.contains(name))
}

/// Reads a file whose first row is already data.
pub fn read_csv_without_names(bytes: &[u8]) -> Result<RealTable, EngineError> {
    read(bytes, false)
}

pub fn read_csv(bytes: &[u8]) -> Result<RealTable, EngineError> {
    read(bytes, true)
}

fn read(bytes: &[u8], has_names: bool) -> Result<RealTable, EngineError> {
    if bytes.len() > MAX_BYTES {
        return Err(EngineError::TooBig);
    }
    // A zero byte never appears in real text, but does in Excel workbooks and UTF-16 files.
    if bytes.contains(&0) {
        return Err(EngineError::NotUtf8);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| EngineError::NotUtf8)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.trim().is_empty() {
        return Err(EngineError::Empty);
    }

    let delimiter = find_delimiter(text);
    if let Some(line) = open_quote(text, delimiter) {
        return Err(EngineError::OpenQuote { line });
    }
    let mut reader =
        csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(delimiter).from_reader(text.as_bytes());
    let mut record = csv::StringRecord::new();
    let mut next = |record: &mut csv::StringRecord| {
        reader.read_record(record).map_err(|e| EngineError::Malformed { line: e.position().map_or(0, |p| p.line()) })
    };

    if !next(&mut record)? {
        return Err(EngineError::Empty);
    }
    if record.len() > MAX_COLUMNS {
        return Err(EngineError::TooManyColumns);
    }
    let names = if has_names { unique_names(&record) } else { unique_names(&vec![""; record.len()].into()) };
    let mut columns = vec![Vec::new(); names.len()];
    let mut rows = 0;
    let mut first_is_data = !has_names;
    while std::mem::take(&mut first_is_data) || next(&mut record)? {
        // Spreadsheets often leave rows of nothing but separators at the end.
        if names.len() > 1 && record.iter().all(|v| v.trim().is_empty()) {
            continue;
        }
        if record.iter().skip(names.len()).any(|v| !v.trim().is_empty()) {
            return Err(EngineError::Malformed { line: record.position().map_or(0, |p| p.line()) });
        }
        rows += 1;
        if rows > MAX_ROWS {
            return Err(EngineError::TooManyRows);
        }
        for (i, column) in columns.iter_mut().enumerate() {
            column.push(record.get(i).unwrap_or_default().trim().to_owned());
        }
    }
    if rows == 0 {
        return Err(EngineError::NoRows);
    }
    Ok(RealTable(Table { names, columns, rows }))
}

/// Writes a synthetic table as CSV. Text that a spreadsheet would run as a formula gets a leading `'`, so that opening
/// the file only shows it.
///
/// Real rows are refused by the compiler:
///
/// ```compile_fail
/// let real = peng_synth_engine::read_csv(b"a\n1").unwrap();
/// peng_synth_engine::write_csv(&real);
/// ```
pub fn write_csv(t: &SyntheticTable) -> Vec<u8> {
    let SyntheticTable(t) = t;
    let mut writer = csv::Writer::from_writer(Vec::new());
    // Writing to memory cannot fail, so there is no error to report.
    let _ = writer.write_record(t.names.iter().map(|n| inert(n)));
    for r in 0..t.rows {
        let _ =
            writer.write_record(t.columns.iter().map(|c| c.get(r).map_or(Cow::Borrowed(b"".as_slice()), |v| inert(v))));
    }
    writer.into_inner().unwrap_or_default()
}

/// Labels come from the person's file, and that file may hold answers typed in by strangers. Numbers, phone numbers and
/// handles also start with these characters, so they stay as they are unless they could call something.
fn inert(value: &str) -> Cow<'_, [u8]> {
    let runs = match value.chars().next() {
        Some('=' | '\u{ff1d}') => true,
        Some('+' | '-' | '@' | '\u{ff0b}' | '\u{ff0d}' | '\u{ff20}') => {
            value.contains(['(', '|', '!']) && value.contains(char::is_alphabetic)
        }
        _ => false,
    };
    if runs { Cow::Owned(format!("'{value}").into_bytes()) } else { Cow::Borrowed(value.as_bytes()) }
}

/// The line of a quote mark that opens a value and never closes. The CSV reader would take everything after it as one
/// value, and thousands of rows would vanish without a word.
fn open_quote(text: &str, delimiter: u8) -> Option<u64> {
    #[derive(PartialEq)]
    enum In {
        Start,
        Plain,
        Quoted,
        /// Just after a quote inside a quoted value: either the end, or the first half of a doubled quote.
        Ending,
    }
    let (mut at, mut line, mut opened) = (In::Start, 1, 0);
    for b in text.bytes() {
        at = match (at, b) {
            (In::Start, b'"') => {
                opened = line;
                In::Quoted
            }
            (In::Quoted, b'"') => In::Ending,
            (In::Ending, b'"') | (In::Quoted, _) => In::Quoted,
            (_, b'\n' | b'\r') => In::Start,
            (_, b) if b == delimiter => In::Start,
            _ => In::Plain,
        };
        line += u64::from(b == b'\n');
    }
    (at == In::Quoted).then_some(opened)
}

/// The separator that appears most often in the header, ignoring anything in quotes.
fn find_delimiter(text: &str) -> u8 {
    let mut counts = [(b',', 0), (b';', 0), (b'\t', 0), (b'|', 0)];
    let mut quoted = false;
    for b in text.trim_start().bytes() {
        match b {
            b'"' => quoted = !quoted,
            b'\n' if !quoted => break,
            _ if !quoted => counts.iter_mut().filter(|(d, _)| *d == b).for_each(|(_, n)| *n += 1),
            _ => {}
        }
    }
    // `max_by_key` keeps the last of equals, so look at them in reverse to prefer the comma.
    counts.iter().rev().max_by_key(|(_, n)| *n).map_or(b',', |(d, _)| *d)
}

/// Fills in blank column names and numbers repeated ones.
fn unique_names(header: &csv::StringRecord) -> Vec<String> {
    let mut taken = HashSet::new();
    header
        .iter()
        .enumerate()
        .map(|(i, raw)| {
            let base = if raw.trim().is_empty() { format!("column_{}", i + 1) } else { raw.trim().to_owned() };
            let mut name = base.clone();
            let mut n = 2;
            while !taken.insert(name.clone()) {
                name = format!("{base}_{n}");
                n += 1;
            }
            name
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn read(text: &str) -> Table {
        read_csv(text.as_bytes()).unwrap().0
    }
    fn fails(bytes: &[u8]) -> EngineError {
        read_csv(bytes).unwrap_err()
    }

    #[test]
    fn excel_files_read_cleanly() {
        let t = read("\u{feff}name;note\r\nAna;\"line one\nline two\"\r\nBo;\"a;b\"\r\n");
        assert_eq!(t.names, ["name", "note"]);
        assert_eq!(t.columns[1], ["line one\nline two", "a;b"]);
        assert_eq!(t.rows, 2);
    }

    #[test]
    fn tabs_separate_columns_too() {
        assert_eq!(read("a\tb\n1,5\t2\n").columns, [["1,5"], ["2"]]);
    }

    #[test]
    fn every_column_ends_up_with_its_own_name() {
        assert_eq!(read("a,a,,a_2\n1,2,3,4\n").names, ["a", "a_2", "column_3", "a_2_2"]);
    }

    #[test]
    fn short_and_blank_rows_are_forgiven() {
        let t = read("a,b,c\n1,2\n,,\n\n4,5,6\n");
        assert_eq!(t.columns, [["1", "4"], ["2", "5"], ["", "6"]]);
    }

    #[test]
    fn surrounding_spaces_are_ignored() {
        assert_eq!(read("a, b\n1, x \n").columns[1], ["x"]);
        assert_eq!(read("a, b\n1, x \n").names[1], "b");
    }

    #[test]
    fn unusable_files_say_why() {
        assert_eq!(fails(b""), EngineError::Empty);
        assert_eq!(fails(b" \r\n \n"), EngineError::Empty);
        assert_eq!(fails(b"a,b\n"), EngineError::NoRows);
        assert_eq!(fails(b"name\nJos\xe9\n"), EngineError::NotUtf8);
        assert_eq!(fails(b"\xff\xfea\0,\0"), EngineError::NotUtf8);
        assert_eq!(fails(b"PK\x03\x04\x14\0\x06\0\x08\0"), EngineError::NotUtf8);
        assert_eq!(fails(b"a,b\n1,2\n1,2,3\n"), EngineError::Malformed { line: 3 });
        assert_eq!(fails(format!("{}\n1\n", vec!["x"; 51].join(",")).as_bytes()), EngineError::TooManyColumns);
        assert_eq!(fails(format!("a\n{}", "1\n".repeat(MAX_ROWS + 1)).as_bytes()), EngineError::TooManyRows);
    }

    #[test]
    fn a_quote_that_never_closes_is_refused_instead_of_swallowing_the_file() {
        assert_eq!(fails(b"a,b\n1,x\n2,\"y\n3,z\n"), EngineError::OpenQuote { line: 3 });
        assert_eq!(fails(b"a;b\r\n1;\"x \"\"y\r\n2;z\r\n"), EngineError::OpenQuote { line: 2 });
        // Quotes that do close, or that are only part of the text, are fine.
        assert_eq!(read("a,b\n\"x\ny\",5\" pipe\n\"\"\"hi\"\"\",\"Bo\" Li\n").rows, 2);
    }

    #[test]
    fn a_first_row_that_looks_like_a_person_is_noticed() {
        let odd = |text: &str| first_row_looks_like_data(&read_csv(text.as_bytes()).unwrap());
        assert!(odd("1987,F,HIV\n1990,M,Flu\n"));
        assert!(odd("ana@mail.org,x\nbo@mail.org,y\n"));
        assert!(odd("2024-01-05,x\n2024-02-06,y\n"));
        assert!(odd("F,Leeds\nM,York\nF,Leeds\n"));
        assert!(!odd("born,sex,q1,\n1987,F,2,x\n1990,M,3,y\n"));
    }

    #[test]
    fn a_file_without_column_names_keeps_its_first_row() {
        let t = read_csv_without_names(b"1987,F\n1990,M\n").unwrap().0;
        assert_eq!(t.names, ["column_1", "column_2"]);
        assert_eq!(t.columns, [["1987", "1990"], ["F", "M"]]);
    }

    #[test]
    fn text_that_a_spreadsheet_would_run_is_written_as_plain_text() {
        let written = |v: &str| {
            let t = Table { names: vec![v.into()], columns: vec![vec![v.into()]], rows: 1 };
            let out = write_csv(&SyntheticTable(t));
            let cells: Vec<String> = csv::ReaderBuilder::new()
                .has_headers(false)
                .from_reader(out.as_slice())
                .records()
                .map(|r| r.unwrap()[0].to_owned())
                .collect();
            assert_eq!(cells[0], cells[1], "column names are cells too");
            cells[0].clone()
        };
        for v in
            ["=1+1", "=HYPERLINK(\"http://x.example\")", "+SUM(A1)", "-cmd|' /C calc'!A0", "@SUM(1)", "\u{ff1d}SUM(1)"]
        {
            assert_eq!(written(v), format!("'{v}"));
        }
        for v in ["-5", "+44 (0)20 7946 0000", "-", "@ana", "-0.5", "a=b(c)", "'=1", "(none)", "+1.5e3"] {
            assert_eq!(written(v), v);
        }
    }

    proptest! {
        #[test]
        fn any_table_survives_being_written_and_read(
            rows in prop::collection::vec(("[a-z,;\"\n]{0,5}[a-z\"]", "[a-z ,\"]{0,3}[a-z]|", "[0-9]{0,4}"), 1..20)
        ) {
            let columns = vec![
                rows.iter().map(|r| r.0.trim().to_owned()).collect(),
                rows.iter().map(|r| r.1.trim().to_owned()).collect(),
                rows.iter().map(|r| r.2.clone()).collect(),
            ];
            let t = Table { names: vec!["a".into(), "b, c".into(), "d".into()], columns, rows: rows.len() };
            let again = read_csv(&write_csv(&SyntheticTable(t.clone()))).unwrap().0;
            prop_assert_eq!(again, t);
        }

        #[test]
        fn no_file_can_crash_the_reader(bytes in prop::collection::vec(any::<u8>(), 0..300)) {
            let _ = read_csv(&bytes);
        }
    }

    #[test]
    fn values_are_listed_only_when_there_are_few_enough() {
        let t = read_csv("job,id\nnurse,1\njudge,2\nnurse,3\n,4\n".as_bytes()).unwrap();
        assert_eq!(t.values("job", 2).unwrap(), [("judge", 1), ("nurse", 2)]);
        assert_eq!(t.values("id", 2), None);
        assert_eq!(t.values("nope", 2), None);
        assert!(t.repeats("job") && !t.repeats("id"));
        let gaps = read_csv(b"id,x\n1,a\nNA,a\n,a\nNA,a\n").unwrap();
        assert!(!gaps.repeats("id"), "a missing ID isn't a person with several rows");
        assert_eq!((gaps.gaps("id"), gaps.gaps("x")), (3, 0));
    }
}
