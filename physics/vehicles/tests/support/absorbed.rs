//! The work a crash did bending things for good, shared by the tests and `examples/crashes.rs`.

use xpbd::Sim;

/// Work the beams and joints absorbed bending for good over a run (J): what still stands, plus
/// what snapped, whose break events carry the work it did.
#[derive(Default)]
pub struct Absorbed {
    snapped: f64,
}

impl Absorbed {
    /// Call after every step.
    pub fn after_step(&mut self, sim: &Sim) {
        let e = sim.events();
        self.snapped += e.broken_beams.iter().map(|b| b.absorbed).sum::<f64>()
            + e.broken_joints.iter().map(|j| j.absorbed).sum::<f64>();
    }

    pub fn total(&self, sim: &Sim) -> f64 {
        self.snapped
            + sim.beams().map(|(_, b)| b.absorbed()).sum::<f64>()
            + sim.joints().map(|(_, j)| j.absorbed()).sum::<f64>()
    }
}
