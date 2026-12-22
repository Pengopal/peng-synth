//! Choosing which pairs of columns to keep.
//!
//! Every pair kept has to share the noise budget, so keeping them all would drown each one. A pair is worth keeping
//! when losing its link would hurt more than the extra noise it brings to the others.
use crate::{
    EngineError,
    domain::Encoded,
    marginals::{Pair, count_pair, dependence},
    mechanisms::{noisy_counts, noisy_scores},
    random::RandomSource,
};
use std::f64::consts::PI;

/// A private table of counts for one pair, and the variance of the noise in each cell.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NoisyPair {
    pub pair: Pair,
    pub counts: Vec<f64>,
    pub variance: f64,
}

pub(crate) fn all_pairs(columns: usize) -> Vec<Pair> {
    (0..columns).flat_map(|a| (a + 1..columns).map(move |b| Pair { a, b })).collect()
}

fn cells_in(e: &Encoded, p: Pair) -> usize {
    [p.a, p.b].iter().map(|i| e.domains.get(*i).map_or(0, |d| d.cells.len())).product()
}

/// Scores every pair privately, then keeps the ones worth their noise.
pub(crate) fn choose_pairs(
    e: &Encoded,
    rho_select: f64,
    rho_pairs: f64,
    k: u32,
    rng: &mut impl RandomSource,
) -> Result<Vec<Pair>, EngineError> {
    let pairs = all_pairs(e.domains.len());
    let scores: Vec<f64> = pairs.iter().map(|p| dependence(e, *p)).collect();
    let mut noisy = noisy_scores(&scores, rho_select, k, rng)?;
    // From here on everything is private.
    noisy.iter_mut().zip(&pairs).for_each(|(score, p)| *score -= expected_by_luck(e, *p));
    let cells: Vec<usize> = pairs.iter().map(|p| cells_in(e, *p)).collect();
    Ok(worth_keeping(&noisy, &cells, rho_pairs, k).into_iter().filter_map(|i| pairs.get(i).copied()).collect())
}

/// The score two unrelated columns would get anyway, because real rows never spread out perfectly evenly. Without this,
/// budget goes on links that don't exist. It uses private counts only, so it costs nothing.
fn expected_by_luck(e: &Encoded, p: Pair) -> f64 {
    let spread = |i: usize| {
        let counts = e.domains.get(i).map_or(&[][..], |d| d.one_way.as_slice());
        let total = counts.iter().map(|v| v.max(0.0)).sum::<f64>().max(1.0);
        counts.iter().map(|v| v.max(0.0) / total).map(|q| (q * (1.0 - q)).sqrt()).sum::<f64>()
    };
    (2.0 / PI * e.total.value.max(0.0)).sqrt() * spread(p.a) * spread(p.b)
}

/// How much of the budget a table gets, relative to others. Larger tables get more, though less than in proportion.
/// This split gives the least total noise.
fn weight(cells: usize) -> f64 {
    (cells as f64).powf(2.0 / 3.0)
}

/// Starting from none, keeps adding the pair that most reduces the total error: the noise in the pairs kept, plus the
/// links lost with the pairs left out. Stops when no pair helps.
fn worth_keeping(noisy_scores: &[f64], cells: &[usize], rho: f64, k: u32) -> Vec<usize> {
    // Expected total noise when the kept tables' weights add up to `w`. The budget has to appear here, or the privacy
    // level would have no effect on the choice.
    let noise = |w: f64| f64::from(k) * w.powf(1.5) / (PI * rho).sqrt();
    let mut left: Vec<(usize, f64, f64)> =
        noisy_scores.iter().zip(cells).enumerate().map(|(i, (s, c))| (i, *s, weight(*c))).collect();
    let mut kept = Vec::new();
    let mut total = 0.0;
    loop {
        let gain = |(_, score, w): &(usize, f64, f64)| score - (noise(total + w) - noise(total));
        let best = left.iter().enumerate().max_by(|x, y| gain(x.1).total_cmp(&gain(y.1))).map(|(at, c)| (at, gain(c)));
        let Some((at, gained)) = best else { return kept };
        if gained <= 0.0 {
            return kept;
        }
        let (i, _, w) = left.swap_remove(at);
        kept.push(i);
        total += w;
    }
}

/// Counts the chosen pairs and adds noise, sharing the budget between them.
pub(crate) fn measure_pairs(
    e: &Encoded,
    chosen: &[Pair],
    rho: f64,
    k: u32,
    rng: &mut impl RandomSource,
) -> Result<Vec<NoisyPair>, EngineError> {
    let total: f64 = chosen.iter().map(|p| weight(cells_in(e, *p))).sum();
    let measure = |p: &Pair| {
        let noisy = noisy_counts(&count_pair(e, *p), rho * weight(cells_in(e, *p)) / total, k, rng)?;
        Ok(NoisyPair { pair: *p, counts: noisy.values, variance: noisy.sigma.powi(2) })
    };
    chosen.iter().map(measure).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        accountant::{Epsilon, split_budget},
        marginals::tests::encoded,
        testing::seeded,
    };

    fn random_columns(n: usize, cells: usize, rows: usize, seed: u64) -> Vec<Vec<u16>> {
        let mut rng = seeded(seed);
        (0..n).map(|_| (0..rows).map(|_| rng.index(cells) as u16).collect()).collect()
    }

    #[test]
    fn a_copied_column_is_noticed_among_unrelated_ones() {
        let mut codes = random_columns(8, 6, 20_000, 1);
        codes.push(codes[3].clone());
        let e = encoded(&[6; 9], codes);
        let b = split_budget(Epsilon::new(3.0).unwrap(), false);
        for seed in 0..20 {
            let mut rng = seeded(seed);
            let chosen = choose_pairs(&e, b.select, b.pairs, 1, &mut rng).unwrap();
            assert!(chosen.contains(&Pair { a: 3, b: 8 }));
            assert!(chosen.len() < 10, "kept {} of 36 pairs", chosen.len());
        }
    }

    #[test]
    fn luck_explains_the_score_of_unrelated_columns() {
        let e = encoded(&[6; 9], random_columns(9, 6, 20_000, 7));
        for p in all_pairs(9) {
            let (score, luck) = (dependence(&e, p), expected_by_luck(&e, p));
            assert!((score / luck - 1.0).abs() < 0.5, "{score} against {luck}");
        }
    }

    #[test]
    fn a_larger_budget_never_keeps_fewer_pairs() {
        let mut rng = seeded(2);
        for _ in 0..200 {
            let n = 1 + rng.index(30);
            let scores: Vec<f64> = (0..n).map(|_| rng.unit() * 8000.0 - 500.0).collect();
            let cells: Vec<usize> = (0..n).map(|_| 4 + rng.index(900)).collect();
            let counts: Vec<usize> =
                [0.001, 0.01, 0.1, 1.0].iter().map(|rho| worth_keeping(&scores, &cells, *rho, 1).len()).collect();
            assert!(counts.is_sorted(), "{counts:?}");
        }
    }

    #[test]
    fn measuring_spends_exactly_the_budget() {
        let e = encoded(&[4, 9, 30], random_columns(3, 4, 1000, 3));
        let pairs = all_pairs(3);
        let measured = measure_pairs(&e, &pairs, 0.05, 1, &mut seeded(4)).unwrap();
        let spent: f64 = measured.iter().map(|m| 1.0 / (2.0 * m.variance)).sum();
        assert!(spent <= 0.05 && spent > 0.0499, "spent {spent}");
        assert_eq!(measured.iter().map(|m| m.counts.len()).collect::<Vec<_>>(), [36, 120, 270]);
    }

    #[test]
    fn one_column_has_no_pairs() {
        let e = encoded(&[4], random_columns(1, 4, 100, 5));
        assert!(choose_pairs(&e, 0.1, 0.1, 1, &mut seeded(6)).unwrap().is_empty());
        assert!(measure_pairs(&e, &[], 0.1, 1, &mut seeded(6)).unwrap().is_empty());
    }
}
