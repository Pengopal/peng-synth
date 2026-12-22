//! Privacy arithmetic: what a privacy level allows, how it is shared out, and what several runs add up to.
//!
//! The guarantee people see is (ε, δ)-differential privacy. Inside, the engine counts in ρ (zero-concentrated
//! differential privacy), because the ρ of separate steps simply add up.
use crate::EngineError;
use serde::Serialize;

/// The chance, one in a million, that the guarantee doesn't hold as stated.
pub const DELTA: f64 = 1e-6;
/// The half of [`DELTA`] spent on turning ρ into ε.
pub const DELTA_C: f64 = 5e-7;
/// The half of [`DELTA`] spent on deciding which categories are common enough to show.
pub const DELTA_K: f64 = 5e-7;

/// A privacy level that is known to be a positive, finite number.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Epsilon(f64);

impl Epsilon {
    pub fn new(value: f64) -> Result<Self, EngineError> {
        if value.is_finite() && value > 0.0 {
            Ok(Self(value))
        } else {
            Err(EngineError::BadPlan("the privacy level must be above zero".into()))
        }
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

/// How ρ is shared between the four steps that look at real rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Budget {
    pub range: f64,
    pub one_way: f64,
    pub select: f64,
    pub pairs: f64,
}

/// The ρ that a privacy level allows.
pub fn rho_for(e: Epsilon) -> f64 {
    let l = -DELTA_C.ln();
    ((e.0 + l).sqrt() - l.sqrt()).powi(2)
}

/// The privacy level that a total ρ amounts to.
pub fn epsilon_for(rho: f64) -> f64 {
    rho + 2.0 * (rho * -DELTA_C.ln()).sqrt()
}

pub fn split_budget(e: Epsilon, needs_ranges: bool) -> Budget {
    let rho = rho_for(e);
    let range = if needs_ranges { 0.05 * rho } else { 0.0 };
    let one_way = 0.20 * rho;
    let select = 0.10 * rho;
    Budget { range, one_way, select, pairs: rho - range - one_way - select }
}

/// How often an attacker can be right when guessing, from a 50/50 start, whether one person is in the file, even if they
/// already know everyone else's row. From Pinsker's inequality.
pub fn worst_case_guess(rho: f64) -> f64 {
    ((1.0 + (rho / 2.0).sqrt() + DELTA) / 2.0).min(1.0)
}

/// The combined guarantee for several runs on the same file.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
pub struct Total {
    pub epsilon: f64,
    pub delta: f64,
}

pub fn total_after(runs: &[Epsilon]) -> Total {
    let rho = runs.iter().map(|e| rho_for(*e)).sum();
    Total { epsilon: epsilon_for(rho), delta: runs.len() as f64 * DELTA_K + DELTA_C }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn eps(e: f64) -> Epsilon {
        Epsilon::new(e).unwrap()
    }
    fn close(a: f64, b: f64, tolerance: f64) {
        assert!((a - b).abs() <= tolerance, "{a} is not within {tolerance} of {b}");
    }

    #[test]
    fn each_privacy_level_has_the_published_budget() {
        close(rho_for(eps(1.0)), 0.016662, 1e-6);
        close(rho_for(eps(3.0)), 0.140859, 1e-6);
        close(rho_for(eps(8.0)), 0.874797, 1e-6);
    }

    #[test]
    fn converting_there_and_back_changes_nothing() {
        close(epsilon_for(rho_for(eps(3.0))), 3.0, 1e-9);
    }

    #[test]
    fn worst_case_guess_matches_the_figures_shown_to_people() {
        close(worst_case_guess(rho_for(eps(3.0))), 0.6327, 1e-4);
        close(worst_case_guess(1e9), 1.0, 0.0);
    }

    #[test]
    fn two_runs_cost_more_than_one_and_less_than_double() {
        let total = total_after(&[eps(3.0), eps(3.0)]);
        close(total.epsilon, 4.32515, 1e-5);
        close(total.delta, 1.5e-6, 1e-15);
    }

    #[test]
    fn nonsense_privacy_levels_are_refused() {
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(Epsilon::new(bad).is_err(), "{bad} was accepted");
        }
    }

    proptest! {
        #[test]
        fn the_shares_add_up_to_the_whole_budget(e in 0.01..20.0f64, ranges: bool) {
            let b = split_budget(eps(e), ranges);
            prop_assert!((b.range + b.one_way + b.select + b.pairs - rho_for(eps(e))).abs() < 1e-12);
            prop_assert_eq!(b.range > 0.0, ranges);
        }
    }
}
