//! Smoothing: interpolation and one-pole followers for parameters.

/// `a` moved toward `b` by `t` (0 is `a`, 1 is `b`).
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The per-sample coefficient that moves a one-pole follower about 63% of
/// the way to its target in `seconds` at `rate` Hz.
pub fn coef(rate: f32, seconds: f32) -> f32 {
    1.0 - (-1.0 / (seconds.max(1e-5) * rate)).exp()
}

/// Moves `value` `coef` of the way to `target`; once a step that small
/// rounds to nothing it lands on `target`, so a glide always arrives (a
/// one-pole step in `f32` stalls short of its target otherwise).
pub fn glide(value: &mut f32, target: f32, coef: f32) {
    let next = *value + coef * (target - *value);
    *value = if next == *value { target } else { next };
}

/// A parameter that glides to each new target instead of jumping, so a
/// knob turned while sound plays never clicks.
#[derive(Clone, Copy, Debug)]
pub struct Smoother {
    c: f32,
    value: f32,
}

impl Smoother {
    /// Starts at `value` and glides with time constant `seconds`.
    pub fn new(rate: f32, seconds: f32, value: f32) -> Smoother {
        Smoother {
            c: coef(rate, seconds),
            value,
        }
    }

    /// One sample nearer `target`.
    pub fn next(&mut self, target: f32) -> f32 {
        self.value += self.c * (target - self.value);
        self.value
    }

    /// Jumps straight to `value`.
    pub fn set(&mut self, value: f32) {
        self.value = value;
    }

    pub fn value(&self) -> f32 {
        self.value
    }
}
crate::restore_copy!(Smoother);
