//! A one-page record of how the synthetic file was made, to send along with it.
use crate::{
    Certificate,
    quality::{Quality, Rating},
    types::{Plan, Role},
};
use std::fmt::Write;

const STYLE: &str = "body{font:16px/1.6 system-ui,sans-serif;max-width:44rem;margin:3rem auto;padding:0 1rem;color:#14213d;background:#fff}\
h1{font-size:1.75rem;line-height:1.25}h2{font-size:1.15rem;margin-top:2.25rem}table{border-collapse:collapse;width:100%}\
th,td{text-align:left;padding:.4rem .75rem .4rem 0;border-bottom:1px solid #d9deea;overflow-wrap:anywhere}@media print{body{margin:0}}";

/// A complete HTML page. It has no scripts and loads nothing.
pub fn data_sheet(c: &Certificate, q: &Quality, plan: &Plan, file_name: &str) -> String {
    let file = escape(file_name);
    let mut out = format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width\"><title>Data sheet: {file}</title><style>{STYLE}</style></head><body>\n\
         <h1>{file}</h1>\n<p>Every row in this file is invented. It was made from real records with {by}, which adds \
         noise so that no single person’s record noticeably changes the result.</p>\n",
        by = escape(&c.created_with),
    );

    let people = match c.rows_per_person {
        1 => "One row per person. If someone appeared in several rows, their protection is weaker.".to_owned(),
        k => format!("Up to {k} rows per person. Any more were left out before starting, and so were rows with no ID."),
    };
    // Writing to a string cannot fail, so the results below are ignored.
    let _ = write!(
        out,
        "<h2>The guarantee</h2>\n<table>\n<tr><th>Privacy level</th><td>ε = {}, δ = {} (differential privacy)</td></tr>\n\
         <tr><th>In plain words</th><td>Someone who already knows every other record, and guesses whether one person is \
         in the data, is right at most {}% of the time. A coin flip is right 50% of the time.</td></tr>\n\
         <tr><th>Covers</th><td>{people}</td></tr>\n\
         <tr><th>Method</th><td>PrivSyn, with exact discrete Gaussian noise. Total ρ = {:.6} (zCDP).</td></tr>\n</table>\n\
         <p>This is for one file. If other versions were made from the same records, the levels add up. Column names, \
         column types, decimal places and any values marked as public are not protected.</p>\n",
        c.epsilon,
        c.delta,
        // Rounded up, so that it never promises more than is true.
        (c.worst_case_guess * 100.0).ceil(),
        c.rho,
    );

    out.push_str(
        "<h2>Columns</h2>\n<table>\n<tr><th>Column</th><th>What it holds</th><th>Expected error from noise</th></tr>\n",
    );
    for spec in &plan.columns {
        let holds = match (spec.role, spec.public_values.is_some() || spec.range.is_some()) {
            (Role::Identifier, _) => "Identifier, invented without looking at the real values",
            (Role::Drop, _) => "Nothing. This column was left out",
            (Role::Category, false) => "Category",
            (Role::Category, true) => "Category, values marked as public",
            (Role::Number, false) => "Number",
            (Role::Number, true) => "Number, range marked as public",
            (Role::Date, false) => "Date",
            (Role::Date, true) => "Date, range marked as public",
        };
        let quality = q.columns.iter().find(|c| c.name == spec.name);
        let error = quality.map_or_else(|| "–".to_owned(), |c| rated(c.expected_error, c.rating));
        let _ = writeln!(out, "<tr><td>{}</td><td>{holds}</td><td>{error}</td></tr>", escape(&spec.name));
    }
    out.push_str("</table>\n");

    if !q.blank.is_empty() {
        let names: Vec<String> = q.blank.iter().map(|n| escape(n)).collect();
        let _ = writeln!(
            out,
            "<p>Left empty, because there were too few rows to find a range safely: {}.</p>",
            names.join(", ")
        );
    }
    if !q.merged.is_empty() {
        let names: Vec<String> = q.merged.iter().map(|n| escape(n)).collect();
        let _ = writeln!(out, "<p>Small groups were joined into “Other” in: {}.</p>", names.join(", "));
    }
    out.push_str("<h2>Links kept between columns</h2>\n");
    if q.links.is_empty() {
        out.push_str("<p>None. Each column is realistic on its own, but they are not related to each other.</p>\n");
    } else {
        out.push_str("<table>\n<tr><th>Columns</th><th>Expected error from noise</th></tr>\n");
        for l in &q.links {
            let error = rated(l.expected_error, l.rating);
            let _ = writeln!(out, "<tr><td>{} and {}</td><td>{error}</td></tr>", escape(&l.a), escape(&l.b));
        }
        out.push_str("</table>\n");
    }
    out.push_str(
        "<h2>What to keep in mind</h2>\n<ul>\n<li>Patterns across three or more columns, and rare groups, are mostly lost.</li>\n\
         <li>The expected errors come from the noise alone. They were not measured against the real data, because that \
         could reveal it.</li>\n<li>Synthetic data can still fall under privacy law. This page isn’t legal advice.</li>\n\
         </ul>\n</body></html>\n",
    );
    out
}

fn rated(error: f64, rating: Rating) -> String {
    let word = match rating {
        Rating::Close => "Close",
        Rating::Fair => "Fair",
        Rating::Rough => "Rough",
    };
    format!("{word} ({:.1}%)", error * 100.0)
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{quality::tests::model, quality_of, types::ColumnSpec};

    fn sheet(names: [&str; 2]) -> String {
        let mut m = model(0.01, 10_000.0);
        m.domains.iter_mut().zip(names).for_each(|(d, n)| d.spec.name = n.into());
        let mut columns: Vec<ColumnSpec> = m.domains.iter().map(|d| d.spec.clone()).collect();
        columns.push(ColumnSpec::new("email", Role::Identifier));
        columns.push(ColumnSpec::new("notes", Role::Drop));
        let c = Certificate {
            epsilon: 3.0,
            delta: 1e-6,
            rho: 0.140859,
            worst_case_guess: 0.6327,
            rows_per_person: 1,
            created_with: "PengSynth 0.1.0".into(),
        };
        data_sheet(&c, &quality_of(&m), &Plan { columns, person: None }, "visits & more.csv")
    }

    #[test]
    fn it_states_the_guarantee_and_every_column() {
        let html = sheet(["job", "area"]);
        for text in
            ["ε = 3", "δ = 0.000001", "64%", "job", "area", "email", "invented", "left out", "visits &amp; more.csv"]
        {
            assert!(html.contains(text), "missing {text}");
        }
        assert!(html.starts_with("<!doctype html>") && html.contains("PengSynth 0.1.0"));
    }

    #[test]
    fn a_column_name_cannot_run_code() {
        let html = sheet(["<script>alert(1)</script>", "\"><img src=x onerror=alert(1)>"]);
        assert!(!html.contains("<script") && !html.contains("<img"));
        assert!(html.contains("&lt;script&gt;"));
    }

    #[test]
    fn it_loads_nothing_from_anywhere() {
        let html = sheet(["job", "area"]);
        assert!(!html.contains("http") && !html.contains("src=") && !html.contains("url("));
    }
}
