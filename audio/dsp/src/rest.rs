//! Coming to rest. A level that shrinks by a factor a sample, or what goes
//! round in a filter or a tube with nothing put in, never comes to nothing by
//! itself: it gets ever smaller, until it is a number that some machines
//! (Intel's) reckon with a hundred times as slowly, and there it stays. So
//! everything that dies away does it by one of these two, and is nothing once it
//! is next to nothing: so far down that a song is the same without it to the last
//! bit of every sample (what is heard beside it is rounded far over it).

/// A level under this is none (-360 dB: its square is still a whole number to a
/// float).
const LEVEL: f64 = 1e-18;
/// What is kept of a sound is nothing under this (-480 dB: one that dies away
/// alone, and is then played into again, must not know the difference).
pub(crate) const SOUND: f64 = 1e-24;

/// What can come to rest: a number, single or double.
pub trait Rests: Copy + std::ops::Mul<Output = Self> {
    /// `self`, or nothing where it is under `floor`.
    fn over(self, floor: f64) -> Self;
}

impl Rests for f32 {
    #[inline]
    fn over(self, floor: f64) -> f32 {
        if self.abs() < floor as f32 { 0.0 } else { self }
    }
}

impl Rests for f64 {
    #[inline]
    fn over(self, floor: f64) -> f64 {
        if self.abs() < floor { 0.0 } else { self }
    }
}

/// A level a sample on: `by` times itself.
#[inline]
pub fn fallen<T: Rests>(level: T, by: T) -> T {
    (level * by).over(LEVEL)
}

/// What a filter or a feedback path keeps for the next sample.
#[inline]
pub fn kept<T: Rests>(state: T) -> T {
    state.over(SOUND)
}

/// `x` where it is about to be squared: nothing once its square would be next
/// to nothing.
#[inline]
pub fn squarable<T: Rests>(x: T) -> T {
    x.over(LEVEL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_dies_away_comes_to_nothing_and_nothing_heard_is_touched() {
        let (mut level, mut wide, mut sound) = (1.0f32, 1.0f64, 1.0f32);
        for _ in 0..1_000_000 {
            level = fallen(level, 0.999);
            wide = fallen(wide, 0.999);
            sound = kept(0.999 * sound);
            assert!(level == 0.0 || (level * level).is_normal());
            assert!(sound == 0.0 || sound.is_normal());
        }
        assert!(level == 0.0 && wide == 0.0 && sound == 0.0);
        for down in 0..380 {
            let x = squarable(10f32.powf(-0.1 * down as f32));
            assert!(x == 0.0 || (0.125 * x * x).is_normal(), "{down}: {x:e}");
        }
        // (-440 dB, and what is no number, pass as they are.)
        for x in [1.0f32, -1e-10, 1e-22] {
            assert_eq!(kept(x).to_bits(), x.to_bits());
        }
        assert!(kept(f32::NAN).is_nan());
    }
}
