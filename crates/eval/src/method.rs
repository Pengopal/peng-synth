//! The numbers on the Method page, worked out by the engine so that the page can't promise something else.
use peng_synth_engine::{
    accountant::{Budget, DELTA, Epsilon, Total, rho_for, split_budget, total_after, worst_case_guess},
    smallest_group,
    types::{ColumnSpec, Plan, Role},
};
use serde::Serialize;
use std::error::Error;

/// Strict, Balanced and Detailed.
const LEVELS: [f64; 3] = [1.0, 3.0, 8.0];
const BALANCED: f64 = 3.0;
/// The size of file the page uses as its example.
const COLUMNS: usize = 15;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Method {
    delta: f64,
    levels: Vec<Level>,
    /// How the budget is shared, in parts of 1.
    shares: Shares,
    /// What pairs get when no range has to be found.
    pairs_without_ranges: f64,
    columns: usize,
    /// Two Balanced runs on the same file.
    twice: Total,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Level {
    epsilon: f64,
    rho: f64,
    worst_case_guess: f64,
    /// About how many rows a category needs to keep its name, in a file with this many category columns.
    smallest_group: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shares {
    ranges: f64,
    columns: f64,
    choosing: f64,
    pairs: f64,
}

pub fn run() -> Result<String, Box<dyn Error>> {
    let columns = (0..COLUMNS).map(|i| ColumnSpec::new(format!("column {i}"), Role::Category)).collect();
    let plan = Plan { columns, person: None };
    let level = |epsilon: f64| {
        let e = Epsilon::new(epsilon)?;
        let rho = rho_for(e);
        Ok(Level {
            epsilon,
            rho: round(rho),
            worst_case_guess: round(worst_case_guess(rho)),
            smallest_group: smallest_group(&plan, e).map(round),
        })
    };
    let balanced = Epsilon::new(BALANCED)?;
    let Budget { range, one_way, select, pairs } = share_of(balanced, true);
    let twice = total_after(&[balanced, balanced]);
    let method = Method {
        delta: DELTA,
        levels: LEVELS.into_iter().map(level).collect::<Result<_, Box<dyn Error>>>()?,
        shares: Shares { ranges: range, columns: one_way, choosing: select, pairs },
        pairs_without_ranges: share_of(balanced, false).pairs,
        columns: COLUMNS,
        twice: Total { epsilon: round(twice.epsilon), ..twice },
    };
    Ok(serde_json::to_string_pretty(&method)?)
}

/// To six decimals. The last digits of a logarithm differ between computers, and the test below runs on several.
fn round(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

/// The budget of a level, as parts of 1 instead of ρ.
fn share_of(e: Epsilon, needs_ranges: bool) -> Budget {
    let (b, rho) = (split_budget(e, needs_ranges), rho_for(e));
    Budget {
        range: round(b.range / rho),
        one_way: round(b.one_way / rho),
        select: round(b.select / rho),
        pairs: round(b.pairs / rho),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_method_page_has_the_engines_own_numbers() {
        let on_the_page: serde_json::Value =
            serde_json::from_str(include_str!("../../../web/src/content/method-data.json")).unwrap();
        let now: serde_json::Value = serde_json::from_str(&super::run().unwrap()).unwrap();
        assert_eq!(on_the_page, now, "run `peng-synth-eval method` again and save it");
    }
}
