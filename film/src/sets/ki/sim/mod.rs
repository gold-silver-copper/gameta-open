//! The algorithms LERNEN runs: one Sim a scene. A Sim is deterministic:
//! stepped to the same time from a fresh start it is in the same state, so
//! the score (which runs its own copies) hears exactly what is shown.
//! Stepping backwards (a skip) starts it again from the beginning.

/// What the learning measures now, for the shader's uniform and the score.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Metrics {
    /// The loss (or error, or energy): high while it is wrong.
    pub loss: f32,
    /// How right it is now, 0..1.
    pub accuracy: f32,
    /// Updates made so far.
    pub step: f32,
    /// 1 just after an update, falling to 0: a pulse to see and hear.
    pub event: f32,
    /// Four more numbers the scene and the score agree on.
    pub extra: [f32; 4],
}

/// Smooth Hermite interpolation from `a` to `b`.
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub trait Sim: Send {
    /// Runs the algorithm on to `t` seconds into a shot `len` long.
    fn step_to(&mut self, t: f32, len: f32);
    /// Writes the state the shader draws into `out` (up to film::DATA floats).
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> Metrics;
}

super::film::define_science_sim!(
    @dispatch
    0 => s00,
    2 => s02,
    3 => s03,
    4 => s04,
    5 => s05,
    6 => s06,
    7 => s07,
    9 => s09,
    10 => s10,
    11 => s11,
);
