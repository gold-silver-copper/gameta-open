//! What is made of a value, made anew only where the value moves: a level's
//! power, a bend's ratio. Most stand still for thousands of samples, and a power
//! costs more than what is done with it.

/// The last value asked about, and what was made of it. (One and the same for the
/// same value always, so what it holds never shows.)
#[derive(Clone, Copy, Debug, Default)]
pub struct Anew(Option<(u32, f32)>);

crate::restore_copy!(Anew);

impl Anew {
    /// `make` of `x`: as it was, if `x` is to the bit what it was.
    #[inline]
    pub fn of(&mut self, x: f32, make: impl FnOnce(f32) -> f32) -> f32 {
        match self.0 {
            Some((bits, made)) if bits == x.to_bits() => made,
            _ => {
                let made = make(x);
                self.0 = Some((x.to_bits(), made));
                made
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// To the bit what is made each time, of values that stand, move, are nothing
    /// from either side and are no number; made as often as they move.
    #[test]
    fn it_is_what_is_made_each_time_and_made_when_it_moves() {
        let power = |x: f32| 10f32.powf(x / 20.0);
        let (mut anew, mut made) = (Anew::default(), 0);
        let all = [
            -6.0,
            -6.0,
            -6.0,
            0.0,
            -0.0,
            f32::NAN,
            f32::NAN,
            3.0,
            -6.0,
            -6.0,
        ];
        for x in all {
            let got = anew.of(x, |x| {
                made += 1;
                power(x)
            });
            assert_eq!(got.to_bits(), power(x).to_bits(), "{x}");
        }
        assert_eq!(made, 6, "not as often as it moved");
    }
}
