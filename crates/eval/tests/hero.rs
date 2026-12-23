//! The landing page's numbers have to be true: counted from the sample, and made by the engine rather than by hand.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use peng_synth_engine::clinic_csv;
use serde_json::Value;
use std::process::Command;

const FACTS: [(&str, &str); 3] = [("area", "M4C"), ("birth_year", "1987"), ("sex", "F")];

fn fresh() -> String {
    let run = Command::new(env!("CARGO_BIN_EXE_peng-synth-eval")).arg("hero").output().unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    String::from_utf8(run.stdout).unwrap()
}

/// The real file, one map-like row at a time.
fn sample_rows() -> (Vec<String>, Vec<Vec<String>>) {
    let bytes = clinic_csv(20_000);
    let mut csv = csv::Reader::from_reader(bytes.as_slice());
    let names = csv.headers().unwrap().iter().map(String::from).collect();
    (names, csv.records().map(|r| r.unwrap().iter().map(String::from).collect()).collect())
}

#[test]
fn every_count_is_the_count_in_the_data() {
    let data: Value = serde_json::from_str(&fresh()).unwrap();
    let (names, rows) = sample_rows();
    let at = |name: &str| names.iter().position(|n| n == name).unwrap();
    // Bit 0 is the first fact, bit 1 the second, bit 2 the third.
    for picked in 0..8_usize {
        let expected = rows
            .iter()
            .filter(|r| FACTS.iter().enumerate().all(|(i, (c, v))| picked >> i & 1 == 0 || r[at(c)] == *v))
            .count();
        assert_eq!(data["real"]["counts"][picked], expected, "facts {picked:03b}");
    }
    assert_eq!(data["real"]["counts"][0], 20_000);
    assert_eq!(data["real"]["counts"][7], 1);
}

#[test]
fn both_tables_show_every_match_and_no_names() {
    let data: Value = serde_json::from_str(&fresh()).unwrap();
    for side in ["real", "synthetic"] {
        let columns: Vec<&str> = data["columns"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
        assert!(!columns.contains(&"patient_name"));
        let rows = data[side]["rows"].as_array().unwrap();
        assert!(rows.len() <= 200, "{side}: {}", rows.len());
        let at = |name: &str| columns.iter().position(|c| *c == name).unwrap();
        let matches = |r: &Value| FACTS.iter().all(|(c, v)| r["values"][at(c)] == *v);
        assert_eq!(data[side]["counts"][7], rows.iter().filter(|r| matches(r)).count(), "{side}");
    }
}

#[test]
fn the_committed_file_is_what_the_engine_makes() {
    let committed = include_str!("../../../web/src/content/hero-data.json").replace("\r\n", "\n");
    assert!(
        committed == fresh(),
        "run: cargo run --release -p peng-synth-eval -- hero > web/src/content/hero-data.json"
    );
}
