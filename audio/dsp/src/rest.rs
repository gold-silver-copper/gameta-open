//! Coming to rest. A level that shrinks by a factor a sample, or what goes
//! round in a filter or a tube with nothing put in, never comes to nothing by
//! itself: it gets ever smaller, until it is a number that some machines
//! (Intel's) reckon with a hundred times as slowly, and there it stays. So
//! everything that dies away does it by one of these two, and is nothing once it
//! is under [`FLOOR`].

/// Under this there is nothing (-300 dB: far under anything heard; and what is
/// over it can be turned down 70 dB and squared, as a clip or a level does,
/// and is still a whole number to a float).
pub(crate) const FLOOR: f64 = 1e-15;

/// What can come to rest: a number, single or double.
pub(crate) trait Rests: Copy + std::ops::Mul<Output = Self> {
    /// `self`, or nothing once it is next to nothing.
    fn rested(self) -> Self;
}

impl Rests for f32 {
    #[inline]
    fn rested(self) -> f32 {
        if self.abs() < FLOOR as f32 { 0.0 } else { self }
    }
}

impl Rests for f64 {
    #[inline]
    fn rested(self) -> f64 {
        if self.abs() < FLOOR { 0.0 } else { self }
    }
}

/// A level a sample on: `by` times itself.
#[inline]
pub(crate) fn fallen<T: Rests>(level: T, by: T) -> T {
    (level * by).rested()
}

/// What a filter or a feedback path keeps for the next sample.
#[inline]
pub(crate) fn kept<T: Rests>(state: T) -> T {
    state.rested()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_dies_away_comes_to_nothing_and_nothing_heard_is_touched() {
        let (mut level, mut wide) = (1.0f32, 1.0f64);
        for _ in 0..1_000_000 {
            level = fallen(level, 0.999);
            wide = fallen(wide, 0.999);
            let turned_down = 3e-4 * level;
            assert!(level == 0.0 || (turned_down * turned_down).is_normal());
        }
        assert!(level == 0.0 && wide == 0.0);
        // (-280 dB, and what is no number, pass as they are.)
        for x in [1.0f32, -1e-10, 1e-14] {
            assert_eq!(kept(x).to_bits(), x.to_bits());
        }
        assert!(kept(f32::NAN).is_nan());
    }
}
