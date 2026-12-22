//! Where randomness comes from. The engine asks for it through a trait, so the browser can supply its cryptographic
//! generator and the tests can supply a repeatable one.

pub trait RandomSource {
    /// 64 independent, evenly distributed random bits.
    fn next_u64(&mut self) -> u64;

    /// A whole number from 0 up to but not including `n`, with every value exactly equally likely.
    fn below(&mut self, n: u128) -> u128 {
        if n <= 1 {
            return 0;
        }
        // Keep just enough random bits to cover n, and draw again when the result is too large. Taking a remainder
        // instead would make small numbers slightly more likely.
        let bits = u128::BITS - (n - 1).leading_zeros();
        let mask = u128::MAX >> (u128::BITS - bits);
        loop {
            let mut x = u128::from(self.next_u64());
            if bits > 64 {
                x = (x << 64) | u128::from(self.next_u64());
            }
            if x & mask < n {
                return x & mask;
            }
        }
    }

    /// The same as [`below`](Self::below), for positions in a list.
    fn index(&mut self, len: usize) -> usize {
        self.below(len as u128) as usize
    }

    /// A number in [0, 1). For shaping output only, never for privacy noise.
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Puts a list in a random order.
    fn shuffle<T>(&mut self, items: &mut [T])
    where
        Self: Sized,
    {
        for i in (1..items.len()).rev() {
            items.swap(i, self.index(i + 1));
        }
    }
}
