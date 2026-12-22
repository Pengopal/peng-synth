//! Repeatable randomness, so that a benchmark can be run again and give the same numbers.
use peng_synth_engine::random::RandomSource;
use rand_chacha::{
    ChaCha20Rng,
    rand_core::{RngCore, SeedableRng},
};

pub struct Seeded(ChaCha20Rng);

pub fn seeded(seed: u64) -> Seeded {
    Seeded(ChaCha20Rng::seed_from_u64(seed))
}

impl RandomSource for Seeded {
    fn next_u64(&mut self) -> u64 {
        self.0.next_u64()
    }
}
