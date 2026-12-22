//! A made-up clinic, for trying the tool without a file of your own. Nobody in it exists.

// Every index comes from `weighted`, which stays inside the list it was given.
#![allow(clippy::indexing_slicing)]

use crate::{fakes::fake_column, random::RandomSource, types::FakeKind};
use std::fmt::Write;

/// A small repeatable generator (SplitMix64), so the sample is the same every time. Never used for privacy noise.
struct Fixed(u64);

impl RandomSource for Fixed {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

/// The start of real Toronto postcodes, busiest first.
const AREAS: [&str; 40] = [
    "M5V", "M4C", "M6K", "M1B", "M9V", "M2N", "M3A", "M4L", "M6H", "M5A", "M1E", "M8V", "M2J", "M4K", "M6P", "M9C",
    "M1K", "M3H", "M4E", "M6N", "M5G", "M1V", "M2R", "M9W", "M4S", "M6J", "M3N", "M1C", "M4Y", "M5T", "M8Z", "M6E",
    "M2M", "M4P", "M1S", "M5R", "M9B", "M3C", "M4W", "M2H",
];

struct Department {
    name: &'static str,
    /// Diagnoses, most common first, each with a typical cost.
    diagnoses: [(&'static str, f64); 3],
    /// How likely a visit is, given age and whether the patient is a woman.
    likely: fn(u32, bool) -> f64,
}

const DEPARTMENTS: [Department; 7] = [
    Department {
        name: "General",
        diagnoses: [("Checkup", 85.0), ("Flu", 95.0), ("High blood pressure", 120.0)],
        likely: |_, _| 3.0,
    },
    Department {
        name: "Pediatrics",
        diagnoses: [("Ear infection", 90.0), ("Vaccination", 45.0), ("Asthma", 160.0)],
        likely: |age, _| if age < 18 { 9.0 } else { 0.0 },
    },
    Department {
        name: "Maternity",
        diagnoses: [("Pregnancy", 420.0), ("Fertility", 640.0), ("Postnatal care", 210.0)],
        likely: |age, woman| if woman && (20..45).contains(&age) { 3.0 } else { 0.0 },
    },
    Department {
        name: "Cardiology",
        diagnoses: [("Irregular heartbeat", 520.0), ("Heart disease", 890.0), ("Chest pain", 380.0)],
        likely: |age, _| f64::from(age.saturating_sub(35)) / 12.0,
    },
    Department {
        name: "Orthopedics",
        diagnoses: [("Back pain", 230.0), ("Fracture", 610.0), ("Arthritis", 280.0)],
        likely: |age, _| 0.6 + f64::from(age) / 50.0,
    },
    Department {
        name: "Dermatology",
        diagnoses: [("Eczema", 140.0), ("Acne", 110.0), ("Skin cancer", 980.0)],
        likely: |_, _| 1.0,
    },
    Department {
        name: "Mental health",
        diagnoses: [("Anxiety", 190.0), ("Depression", 200.0), ("Bipolar disorder", 260.0)],
        likely: |age, _| if age >= 14 { 1.5 } else { 0.1 },
    },
];

/// Clinic visits as CSV. Exactly one woman born in 1987 lives in M4C, and her name is Nadia.
pub fn clinic_csv(rows: usize) -> Vec<u8> {
    let rng = &mut Fixed(2);
    let names = fake_column(FakeKind::Name, rows, rng);
    let nadia = rows / 3;
    let mut out = String::from("patient_name,area,birth_year,sex,visit_date,department,diagnosis,cost\n");
    for (i, name) in names.iter().enumerate() {
        let woman = rng.unit() < 0.53;
        // Areas further down the list are less common, like real ones.
        let area = AREAS[weighted(&AREAS, |at, _| 1.0 / (at as f64 + 4.0), rng)];
        let mut born = 2025 - (rng.unit().powf(0.85) * 92.0) as u32;
        if woman && area == "M4C" && born == 1987 {
            born = 1988;
        }
        let (name, area, born, woman) =
            if i == nadia { ("Nadia Rahman", "M4C", 1987, true) } else { (name.as_str(), area, born, woman) };
        let age = 2025 - born;
        let department = &DEPARTMENTS[weighted(&DEPARTMENTS, |_, d| (d.likely)(age, woman), rng)];
        let (diagnosis, typical) =
            department.diagnoses[weighted(&department.diagnoses, |at, _| 1.0 / (at as f64 + 1.0), rng)];
        let (diagnosis, typical) = if i == nadia { ("Depression", 200.0) } else { (diagnosis, typical) };
        let department = if i == nadia { "Mental health" } else { department.name };
        let (month, day) = (1 + rng.index(12), 1 + rng.index(28));
        let cost = if rng.unit() < 0.03 {
            String::new()
        } else {
            format!("{:.2}", typical * (0.6 + rng.unit().powi(2) * 1.6))
        };
        let sex = if woman { "F" } else { "M" };
        // Writing to a string cannot fail.
        let _ = writeln!(out, "{name},{area},{born},{sex},2025-{month:02}-{day:02},{department},{diagnosis},{cost}");
    }
    out.into_bytes()
}

/// A position in the list, chosen in proportion to the weights.
fn weighted<T>(items: &[T], weight: impl Fn(usize, &T) -> f64, rng: &mut Fixed) -> usize {
    let weights = || items.iter().enumerate().map(|(at, item)| weight(at, item));
    let mut left = rng.unit() * weights().sum::<f64>();
    weights()
        .position(|w| {
            left -= w;
            left < 0.0
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RealTable, infer_plan, read_csv, types::Role};

    fn sample() -> RealTable {
        read_csv(&clinic_csv(20_000)).unwrap()
    }
    fn matching(t: &RealTable, facts: &[(&str, &str)]) -> Vec<Vec<String>> {
        let at = |name: &str| t.names().iter().position(|n| n == name).unwrap();
        t.preview(20_000).into_iter().filter(|r| facts.iter().all(|(c, v)| r[at(c)] == *v)).collect()
    }

    #[test]
    fn three_ordinary_facts_leave_only_nadia() {
        let t = sample();
        assert_eq!(t.rows(), 20_000);
        let facts = [("area", "M4C"), ("birth_year", "1987"), ("sex", "F")];
        let counts: Vec<usize> = (1..=3).map(|n| matching(&t, &facts[..n]).len()).collect();
        assert!(counts[0] > 200 && (4..30).contains(&counts[1]), "{counts:?}");
        assert_eq!(counts[2], 1);
        assert!(matching(&t, &facts)[0][0].starts_with("Nadia "));
    }

    #[test]
    fn columns_are_recognised_without_help() {
        let roles: Vec<Role> = infer_plan(&sample()).columns.iter().map(|c| c.role).collect();
        use Role::*;
        assert_eq!(roles, [Identifier, Category, Number, Category, Date, Category, Category, Number]);
    }

    #[test]
    fn the_sample_is_always_the_same() {
        assert_eq!(clinic_csv(300), clinic_csv(300));
    }
}
