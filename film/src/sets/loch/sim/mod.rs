//! SCHWARZES LOCH's simulations: one a scene, sNN.rs, each a ki::sim::Sim, and
//! optionally a GPU Compute (ki::compute).

pub use crate::sets::ki::sim::{Metrics, Sim};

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
pub fn compute(i: usize) -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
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
