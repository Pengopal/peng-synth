//! A small random forest, enough to ask "can a model learn the same things from the synthetic rows?"

// Row and column numbers here all come from the training table itself.
#![allow(clippy::indexing_slicing)]

use crate::rng::{Seeded, seeded};
use peng_synth_engine::random::RandomSource;

const TREES: usize = 50;
const DEPTH: usize = 8;
const MOST_ROWS: usize = 10_000;
const SMALLEST_LEAF: usize = 5;

enum Node {
    Leaf(usize),
    Split { feature: usize, at: f64, low: Box<Node>, high: Box<Node> },
}

pub struct Forest {
    trees: Vec<Node>,
    classes: usize,
}

impl Forest {
    /// `x` is a list of columns.
    pub fn train(x: &[Vec<f64>], y: &[usize], classes: usize, seed: u64) -> Self {
        let rng = &mut seeded(seed);
        let mut order: Vec<usize> = (0..y.len()).collect();
        rng.shuffle(&mut order);
        order.truncate(MOST_ROWS);
        let mut grow_one = |_| {
            if order.is_empty() {
                return Node::Leaf(0);
            }
            let rows: Vec<usize> = (0..order.len()).map(|_| order[rng.index(order.len())]).collect();
            grow(x, y, classes, rows, DEPTH, rng)
        };
        Self { trees: (0..TREES).map(&mut grow_one).collect(), classes }
    }

    pub fn predict(&self, x: &[Vec<f64>]) -> Vec<usize> {
        let vote = |row: usize| {
            let mut votes = vec![0; self.classes];
            for mut node in &self.trees {
                while let Node::Split { feature, at, low, high } = node {
                    node = if x[*feature][row] <= *at { low } else { high };
                }
                if let Node::Leaf(class) = node {
                    votes[*class] += 1;
                }
            }
            most_common(&votes)
        };
        (0..x.first().map_or(0, Vec::len)).map(vote).collect()
    }
}

fn most_common(counts: &[usize]) -> usize {
    counts.iter().enumerate().max_by_key(|(_, n)| **n).map_or(0, |(i, _)| i)
}

/// How mixed a group is, times its size.
fn impurity(counts: &[usize], n: usize) -> f64 {
    n as f64 - counts.iter().map(|c| (*c as f64).powi(2)).sum::<f64>() / n as f64
}

fn grow(x: &[Vec<f64>], y: &[usize], classes: usize, mut rows: Vec<usize>, depth: usize, rng: &mut Seeded) -> Node {
    let mut counts = vec![0; classes];
    rows.iter().for_each(|r| counts[y[*r]] += 1);
    let leaf = Node::Leaf(most_common(&counts));
    if depth == 0 || rows.len() < 2 * SMALLEST_LEAF || counts.contains(&rows.len()) {
        return leaf;
    }

    // Each split may only look at a few columns, which makes the trees differ.
    let mut features: Vec<usize> = (0..x.len()).collect();
    rng.shuffle(&mut features);
    features.truncate((x.len() as f64).sqrt().ceil() as usize);
    let mut best: Option<(f64, usize, f64)> = None;
    for f in features {
        rows.sort_unstable_by(|a, b| x[f][*a].total_cmp(&x[f][*b]));
        let (mut low, mut high) = (vec![0; classes], counts.clone());
        for i in 1..rows.len() {
            let class = y[rows[i - 1]];
            low[class] += 1;
            high[class] -= 1;
            let (before, after) = (x[f][rows[i - 1]], x[f][rows[i]]);
            if before == after || i < SMALLEST_LEAF || rows.len() - i < SMALLEST_LEAF {
                continue;
            }
            let mixed = impurity(&low, i) + impurity(&high, rows.len() - i);
            if best.is_none_or(|b| mixed < b.0) {
                best = Some((mixed, f, before));
            }
        }
    }
    let Some((_, feature, at)) = best else { return leaf };
    let (low, high) = rows.into_iter().partition(|r| x[feature][*r] <= at);
    Node::Split {
        feature,
        at,
        low: Box::new(grow(x, y, classes, low, depth - 1, rng)),
        high: Box::new(grow(x, y, classes, high, depth - 1, rng)),
    }
}
