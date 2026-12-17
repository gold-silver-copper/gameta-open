//! Physics, the branch of magnetism and Maxwell's equations (`spine::Branch`): its lenses, one file each, and their list.

mod ac_circuits;
pub use ac_circuits::*;
mod ampere_law;
pub use ampere_law::*;
mod biot_savart;
pub use biot_savart::*;
mod displacement_current;
pub use displacement_current::*;
mod em_wave;
pub use em_wave::*;
mod faraday;
pub use faraday::*;
mod force_on_wire;
pub use force_on_wire::*;
mod generator;
pub use generator::*;
mod inductance;
pub use inductance::*;
mod induction;
pub use induction::*;
mod lc_circuit;
pub use lc_circuit::*;
mod magnetic_circle;
pub use magnetic_circle::*;
mod magnetic_force;
pub use magnetic_force::*;
mod magnetic_materials;
pub use magnetic_materials::*;
mod mass_spectrometer;
pub use mass_spectrometer::*;
mod maxwell;
pub use maxwell::*;
mod motor;
pub use motor::*;
mod parallel_currents;
pub use parallel_currents::*;
mod poynting;
pub use poynting::*;
mod solenoid;
pub use solenoid::*;
mod transformer;
pub use transformer::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    MAGNETIC_FORCE,
    FORCE_ON_WIRE,
    MAGNET,
    MASS_SPEC,
    MOTOR,
    BIOT_SAVART,
    AMPERE_LAW,
    PARALLEL_CURRENTS,
    DISPLACEMENT_CURRENT,
    SOLENOID,
    FARADAY,
    MAGNETIC_MATERIALS,
    GENERATOR,
    INDUCTANCE,
    INDUCTION,
    MAXWELL,
    EM_WAVE,
    LC_CIRCUIT,
    TRANSFORMER,
    AC_CIRCUITS,
    POYNTING,
];
