//! Repeatable draws for generated test inputs within a run.

use std::hash::{DefaultHasher, Hash, Hasher};

pub struct Dice(u64, u64);

// Not every test file uses every draw.
#[allow(dead_code)]
impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed, 0)
    }

    /// A number under `n` (0 when `n` is 0).
    pub fn below(&mut self, n: usize) -> usize {
        self.1 += 1;
        let mut hasher = DefaultHasher::new();
        (self.0, self.1).hash(&mut hasher);
        let draw = hasher.finish();
        ((draw >> 16) % (n.max(1) as u64)) as usize
    }

    /// One of `items`.
    pub fn pick<T: Copy + Default>(&mut self, items: &[T]) -> T {
        items
            .get(self.below(items.len()))
            .copied()
            .unwrap_or_default()
    }

    /// True `per_cent` times in a hundred.
    pub fn chance(&mut self, per_cent: usize) -> bool {
        self.below(100) < per_cent
    }
}
