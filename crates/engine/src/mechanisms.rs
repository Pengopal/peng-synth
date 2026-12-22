//! Every function that adds privacy noise. Nothing learned from real rows may leave the engine without passing through
//! one of these.
//!
//! The noise is the *discrete Gaussian*, drawn exactly with whole-number arithmetic (Canonne, Kamath and Steinke,
//! "The Discrete Gaussian for Differential Privacy", 2020). Drawing ordinary Gaussian noise with floating-point numbers
//! leaves tell-tale gaps that can give away the value underneath.
use crate::{EngineError, random::RandomSource};
use statrs::distribution::{ContinuousCDF, Normal};

/// An exact fraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ratio {
    pub num: u128,
    pub den: u128,
}

impl Ratio {
    /// The nearest fraction that is not smaller, so rounding can only add noise and never remove it.
    fn at_least(x: f64) -> Result<Self, EngineError> {
        if !x.is_finite() || x <= 0.0 || x > 1e18 {
            return Err(EngineError::Arithmetic);
        }
        let den: u32 = if x < 1_048_576.0 { 1024 } else { 1 };
        Ok(Self { num: (x * f64::from(den)).ceil() as u128 + 1, den: u128::from(den) })
    }
}

/// Multiplies, or reports that the numbers have grown too large to stay exact.
fn times(factors: &[u128]) -> Result<u128, EngineError> {
    factors.iter().try_fold(1u128, |product, f| product.checked_mul(*f)).ok_or(EngineError::Arithmetic)
}

/// True with probability exactly `num / den`.
fn chance(num: u128, den: u128, rng: &mut (impl RandomSource + ?Sized)) -> bool {
    rng.below(den) < num
}

/// True with probability exactly exp(−num/den), for a fraction no larger than 1.
fn chance_exp_small(num: u128, den: u128, rng: &mut (impl RandomSource + ?Sized)) -> Result<bool, EngineError> {
    let mut k = 1;
    while chance(num, times(&[den, k])?, rng) {
        k += 1;
    }
    Ok(k % 2 == 1)
}

/// True with probability exactly exp(−num/den).
fn chance_exp(mut num: u128, den: u128, rng: &mut (impl RandomSource + ?Sized)) -> Result<bool, EngineError> {
    while num > den {
        if !chance_exp_small(1, 1, rng)? {
            return Ok(false);
        }
        num -= den;
    }
    chance_exp_small(num, den, rng)
}

/// A whole number whose probability falls off as exp(−|x|/t), returned as (is negative, size).
fn discrete_laplace(t: u128, rng: &mut (impl RandomSource + ?Sized)) -> Result<(bool, u128), EngineError> {
    loop {
        let u = rng.below(t);
        if !chance_exp_small(u, t, rng)? {
            continue;
        }
        let mut v = 0;
        while chance_exp_small(1, 1, rng)? {
            v += 1;
        }
        let size = times(&[t, v])?.checked_add(u).ok_or(EngineError::Arithmetic)?;
        let negative = chance(1, 2, rng);
        // Zero would otherwise come up twice as often as it should, once with each sign.
        if !(negative && size == 0) {
            return Ok((negative, size));
        }
    }
}

/// One exact draw of whole-number Gaussian noise with the given variance.
pub fn discrete_gaussian(variance: Ratio, rng: &mut (impl RandomSource + ?Sized)) -> Result<i64, EngineError> {
    let Ratio { num, den } = variance;
    let t = num.checked_div(den).ok_or(EngineError::Arithmetic)?.isqrt() + 1;
    let scale = times(&[2, num, t, t, den])?;
    loop {
        let (negative, size) = discrete_laplace(t, rng)?;
        let distance = times(&[size, t, den])?.abs_diff(num);
        if chance_exp(times(&[distance, distance])?, scale, rng)? {
            let size = i64::try_from(size).map_err(|_| EngineError::Arithmetic)?;
            return Ok(if negative { -size } else { size });
        }
    }
}

/// Private counts, with the size of the noise that was added.
#[derive(Debug, Clone, PartialEq)]
pub struct Noisy {
    pub values: Vec<f64>,
    pub sigma: f64,
}

/// Adds noise to one table of counts. One person adds at most `k` to it, so this costs ρ.
pub fn noisy_counts(
    counts: &[u32],
    rho: f64,
    k: u32,
    rng: &mut (impl RandomSource + ?Sized),
) -> Result<Noisy, EngineError> {
    let k = f64::from(k);
    let variance = Ratio::at_least(k * k / (2.0 * rho))?;
    let values = counts
        .iter()
        .map(|n| Ok(f64::from(*n) + discrete_gaussian(variance, rng)? as f64))
        .collect::<Result<_, EngineError>>()?;
    Ok(Noisy { values, sigma: (variance.num as f64 / variance.den as f64).sqrt() })
}

/// Scores are rounded to this grid so that whole-number noise can be added to them.
const GRID: f64 = 64.0;

/// Adds noise to the scores that say how strongly each pair of columns is linked. One row changes a score by less than
/// 4, plus one grid step for the rounding. Costs ρ for the whole list.
pub fn noisy_scores(
    scores: &[f64],
    rho: f64,
    k: u32,
    rng: &mut (impl RandomSource + ?Sized),
) -> Result<Vec<f64>, EngineError> {
    if scores.is_empty() {
        return Ok(Vec::new());
    }
    let sensitivity = 4.0 * f64::from(k) * GRID + 1.0;
    let variance = Ratio::at_least(scores.len() as f64 * sensitivity * sensitivity / (2.0 * rho))?;
    scores.iter().map(|s| Ok(((s * GRID).round() + discrete_gaussian(variance, rng)? as f64) / GRID)).collect()
}

/// The noisy count a category must beat to be shown. One that only a single person has gets through with probability at
/// most `delta_column`.
pub fn release_threshold(sigma: f64, k: u32, delta_column: f64) -> f64 {
    let k = f64::from(k);
    let tail = -Normal::standard().inverse_cdf(delta_column / k);
    // The extra 1 covers the gap between whole-number noise and the smooth curve used for the tail.
    k + 1.0 + sigma * tail
}

/// The categories common enough to show.
pub fn released_keys(noisy: &Noisy, k: u32, delta_column: f64) -> Vec<usize> {
    let threshold = release_threshold(noisy.sigma, k, delta_column);
    noisy.values.iter().enumerate().filter(|(_, v)| **v > threshold).map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accountant::DELTA_K;
    use crate::testing::seeded;

    const DRAWS: usize = 200_000;

    fn draws(variance: Ratio, seed: u64) -> Vec<f64> {
        let mut rng = seeded(seed);
        (0..DRAWS).map(|_| discrete_gaussian(variance, &mut rng).unwrap() as f64).collect()
    }

    #[test]
    fn noise_has_the_right_centre_and_spread() {
        for sigma in [5u128, 67] {
            let x = draws(Ratio { num: sigma * sigma, den: 1 }, 1);
            let n = DRAWS as f64;
            let mean = x.iter().sum::<f64>() / n;
            let sd = (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt();
            assert!(mean.abs() < 4.0 * sigma as f64 / n.sqrt(), "mean {mean}");
            assert!((sd / sigma as f64 - 1.0).abs() < 0.01, "sd {sd} for {sigma}");
        }
    }

    #[test]
    fn noise_follows_the_exact_bell_curve() {
        let x = draws(Ratio { num: 1, den: 1 }, 2);
        let weight = |v: i32| (-f64::from(v * v) / 2.0).exp();
        let total: f64 = (-20..=20).map(weight).sum();
        let mut chi = 0.0;
        let mut rest = (DRAWS as f64, DRAWS as f64);
        for v in -3..=3 {
            let expected = DRAWS as f64 * weight(v) / total;
            let seen = x.iter().filter(|d| **d == f64::from(v)).count() as f64;
            chi += (seen - expected).powi(2) / expected;
            rest = (rest.0 - seen, rest.1 - expected);
        }
        chi += (rest.0 - rest.1).powi(2) / rest.1;
        assert!(chi < 24.32, "chi-squared {chi} is too high for 7 degrees of freedom at p = 0.001");
    }

    #[test]
    fn counts_get_noise_sized_to_the_budget_and_rows_per_person() {
        let mut rng = seeded(3);
        let zeros = vec![0u32; 50_000];
        for k in [1u32, 5] {
            let noisy = noisy_counts(&zeros, 0.02, k, &mut rng).unwrap();
            let expected = f64::from(k) * 5.0;
            let sd = (noisy.values.iter().map(|v| v * v).sum::<f64>() / 50_000.0).sqrt();
            assert!((noisy.sigma / expected - 1.0).abs() < 1e-3);
            assert!((sd / expected - 1.0).abs() < 0.02, "sd {sd}, expected {expected}");
        }
    }

    #[test]
    fn pair_scores_get_real_noise() {
        // Sensitivity 4 + 1/64 for each of 100 scores, at rho = 0.5: sigma is 40.16.
        let mut rng = seeded(4);
        let mut all = Vec::new();
        for _ in 0..200 {
            all.extend(noisy_scores(&[0.0; 100], 0.5, 1, &mut rng).unwrap());
        }
        let sd = (all.iter().map(|v| v * v).sum::<f64>() / all.len() as f64).sqrt();
        assert!((sd / 40.156 - 1.0).abs() < 0.02, "sd {sd}");
    }

    #[test]
    fn small_groups_stay_hidden() {
        let noisy = Noisy { values: vec![88.0, 91.0, -4.0], sigma: 16.32 };
        assert_eq!(released_keys(&noisy, 1, DELTA_K / 15.0), vec![1]);
    }

    #[test]
    fn the_widest_file_at_the_strictest_level_does_not_overflow() {
        let mut rng = seeded(5);
        let rho = crate::accountant::rho_for(crate::accountant::Epsilon::new(0.1).unwrap()) * 0.1;
        for _ in 0..200 {
            assert!(noisy_scores(&[0.0; 1225], rho, 5, &mut rng).is_ok());
        }
    }

    #[test]
    fn a_budget_of_zero_is_an_error_not_infinite_noise() {
        assert!(noisy_counts(&[1], 0.0, 1, &mut seeded(6)).is_err());
    }
}
