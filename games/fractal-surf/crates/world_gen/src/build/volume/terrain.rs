//! Fractal terrain's octaves: the fractal sums the terrain worlds raise
//! their mountains and mesas from (`terrain.wgsl`), each octave on a lattice
//! laid over world space in `f64` (`GpuFrame::octaves`), so the terrain
//! never repeats and a point tens of kilometres out is as exact as one at
//! home.

/// A fractal sum of gradient noise: octaves from `wavelength` down, each half
/// the last and `gain` its height, each turned off the last so their grain
/// never lines up.
#[derive(Clone, Copy, Debug)]
pub struct Octaves {
    pub wavelength: f64,
    pub count: u32,
    pub gain: f32,
    pub salt: u32,
}

/// How many octaves past its own count a fractal sum's frames hold: those a
/// world built up to four times larger than authored (`Visit::grow`) takes
/// so its finest octave keeps its authored wavelength (`octaves_grown` in
/// `terrain.wgsl`).
pub const GROWN: u32 = 2;
