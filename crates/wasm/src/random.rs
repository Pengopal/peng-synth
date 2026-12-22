//! Randomness from the browser's cryptographic generator.
use peng_synth_engine::random::RandomSource;

/// Asking the browser for every number would be slow, so this asks for 4 KB at a time.
const NUMBERS: usize = 512;

pub struct BrowserRandom {
    bytes: [u8; NUMBERS * 8],
    used: usize,
}

impl BrowserRandom {
    pub fn new() -> Self {
        Self { bytes: [0; NUMBERS * 8], used: NUMBERS }
    }
}

impl RandomSource for BrowserRandom {
    fn next_u64(&mut self) -> u64 {
        if self.used == NUMBERS {
            // Without good randomness there is no privacy, so stop everything.
            if getrandom::fill(&mut self.bytes).is_err() {
                wasm_bindgen::throw_str("no-randomness");
            }
            self.used = 0;
        }
        let number = self.bytes.as_chunks().0.get(self.used).map_or(0, |b| u64::from_le_bytes(*b));
        self.used += 1;
        number
    }
}
