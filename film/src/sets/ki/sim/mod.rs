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

pub trait Sim: Send {
    /// Runs the algorithm on to `t` seconds into a shot `len` long.
    fn step_to(&mut self, t: f32, len: f32);
    /// Writes the state the shader draws into `out` (up to film::DATA floats).
    fn data(&self, out: &mut [f32]);
    fn metrics(&self) -> Metrics;
}

pub mod s00;
pub mod s01;
pub mod s02;
pub mod s03;
pub mod s04;
pub mod s05;
pub mod s06;
pub mod s07;
pub mod s08;
pub mod s09;
pub mod s10;
pub mod s11;

/// The GPU Compute of scene `i`, if its algorithm trains on the GPU
/// (each sNN.rs may define `pub fn compute() -> Option<Box<dyn Compute>>`).
pub fn compute(i: usize) -> Option<Box<dyn super::compute::Compute>> {
    match i {
        0 => s00::compute(),
        1 => s01::compute(),
        2 => s02::compute(),
        3 => s03::compute(),
        4 => s04::compute(),
        5 => s05::compute(),
        6 => s06::compute(),
        7 => s07::compute(),
        8 => s08::compute(),
        9 => s09::compute(),
        10 => s10::compute(),
        11 => s11::compute(),
        _ => None,
    }
}

/// The Sim of scene `i`: each scene's algorithm is its own file, sNN.rs.
pub fn make(i: usize) -> Box<dyn Sim> {
    match i {
        1 => s01::new(),
        2 => s02::new(),
        3 => s03::new(),
        4 => s04::new(),
        5 => s05::new(),
        6 => s06::new(),
        7 => s07::new(),
        8 => s08::new(),
        9 => s09::new(),
        10 => s10::new(),
        11 => s11::new(),
        _ => s00::new(),
    }
}
