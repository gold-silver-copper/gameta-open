//! Physics, the branch of oscillations (`spine::Branch`): its lenses, one file each, and their list.

mod coupled;
pub use coupled::*;
mod damped;
pub use damped::*;
mod hanging_spring;
pub use hanging_spring::*;
mod oscillation_energy;
pub use oscillation_energy::*;
mod pendulum;
pub use pendulum::*;
mod physical_pendulum;
pub use physical_pendulum::*;
mod resonance;
pub use resonance::*;
mod simple_harmonic;
pub use simple_harmonic::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    SIMPLE_HARMONIC,
    OSCILLATION_ENERGY,
    HANGING_SPRING,
    PENDULUM,
    COUPLED,
    PHYSICAL_PENDULUM,
    DAMPED,
    RESONANCE,
];
