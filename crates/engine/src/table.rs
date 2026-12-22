//! Reading and writing CSV files.
//!
//! Real and synthetic tables are different types. [`write_csv`] accepts only a [`SyntheticTable`], so code that tried
//! to export real rows would not compile.
use crate::EngineError;
use std::collections::{BTreeSet, HashSet};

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

    /// Every different value in a column, or `None` if there are more than `most`. For the person's own screen, so
    /// that they can check a list before calling it public.
    pub fn values(&self, name: &str, most: usize) -> Option<Vec<&str>> {
        let mut found = BTreeSet::new();
        for v in self.column(name)?.iter().filter(|v| !v.is_empty()) {
            found.insert(v.as_str());
            if found.len() > most {
                return None;
            }
        }
        Some(found.into_iter().collect())
    }

    /// Whether any value appears twice, which in a column of IDs means one person has several rows.
    pub fn repeats(&self, name: &str) -> bool {
        let mut seen = HashSet::new();
        self.column(name).unwrap_or_default().iter().filter(|v| !v.is_empty()).any(|v| !seen.insert(v))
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

pub fn read_csv(bytes: &[u8]) -> Result<RealTable, EngineError> {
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

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(find_delimiter(text))
        .from_reader(text.as_bytes());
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
    let names = unique_names(&record);
    let mut columns = vec![Vec::new(); names.len()];
    let mut rows = 0;
    while next(&mut record)? {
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

/// Writes a synthetic table as CSV.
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
    let _ = writer.write_record(&t.names);
    for r in 0..t.rows {
        let _ = writer.write_record(t.columns.iter().map(|c| c.get(r).map_or("", String::as_str)));
    }
    writer.into_inner().unwrap_or_default()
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
        assert_eq!(t.values("job", 2).unwrap(), ["judge", "nurse"]);
        assert_eq!(t.values("id", 2), None);
        assert_eq!(t.values("nope", 2), None);
        assert!(t.repeats("job") && !t.repeats("id"));
    }
}
