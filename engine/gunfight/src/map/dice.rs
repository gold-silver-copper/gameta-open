//! The generator's rolls: seed's generator from the run's seed, so a seed
//! makes the same map and loadouts every time, and the few rolls the map
//! and the loadouts ask of it that it has not.

pub use seed::Rng;

use crate::content::plan::Span;

/// The map's and the loadouts' own rolls.
pub trait Roll {
    /// `low` up to `high` (`low` if they are the other way round).
    fn between(&mut self, low: f32, high: f32) -> f32;

    /// A count in the span, both ends held.
    fn count(&mut self, span: Span) -> u8;

    /// One of `choices` by weight; none if no weight is above 0.
    fn by_weight<T: Copy>(&mut self, choices: impl IntoIterator<Item = (T, f32)>) -> Option<T>;
}

impl Roll for Rng {
    fn between(&mut self, low: f32, high: f32) -> f32 {
        self.range(low, high.max(low))
    }

    fn count(&mut self, (least, most): Span) -> u8 {
        let n = usize::from(most.saturating_sub(least)) + 1;
        least.saturating_add(u8::try_from(self.below(n)).unwrap_or(0))
    }

    fn by_weight<T: Copy>(&mut self, choices: impl IntoIterator<Item = (T, f32)>) -> Option<T> {
        let (choices, weights): (Vec<T>, Vec<f32>) = choices.into_iter().unzip();
        choices.get(self.weighted(&weights)?).copied()
    }
}
