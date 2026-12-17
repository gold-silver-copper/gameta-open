//! Physics, the branch of electrostatics and circuits (`spine::Branch`): its lenses, one file each, and their list.

mod capacitance;
pub use capacitance::*;
mod capacitor_energy;
pub use capacitor_energy::*;
mod charges;
pub use charges::*;
mod conductors;
pub use conductors::*;
mod dielectrics;
pub use dielectrics::*;
mod electric_charge;
pub use electric_charge::*;
mod electric_current;
pub use electric_current::*;
mod electric_dipole;
pub use electric_dipole::*;
mod electric_field;
pub use electric_field::*;
mod electric_power;
pub use electric_power::*;
mod emf;
pub use emf::*;
mod electric_potential;
pub use electric_potential::*;
mod gauss_law;
pub use gauss_law::*;
mod kirchhoff;
pub use kirchhoff::*;
mod laplace_potential;
pub use laplace_potential::*;
mod ohm;
pub use ohm::*;
mod parallel_wires;
pub use parallel_wires::*;
mod plates;
pub use plates::*;
mod rc_circuit;
pub use rc_circuit::*;
mod series_wires;
pub use series_wires::*;

use crate::Lens;
use crate::algebra::{Letter, Run};
use crate::units::{Named, Q, Unit};

/// A quantity as a student reads it: its number, then its unit's symbol from its type.
pub(crate) fn quantity_text<U: Named>(q: Q<U>) -> String {
    format!("{} {}", crate::short(q.value()), U::MEASURE.symbol)
}

/// The values now of the quantity the letter `l` names along its form's line of pieces (a
/// lattice), read in `l`'s unit as [`Run::q`] reads it (none when no node has that name, or
/// its dimension is another).
pub(crate) fn along_of<U: Unit>(run: &Run, l: Letter<U>) -> Vec<Q<U>> {
    node_of(run, l).map_or(Vec::new(), |(i, scale)| {
        run.along(i)
            .into_iter()
            .map(|v| Q::from_si(v * scale))
            .collect()
    })
}

/// The node the letter `l` names and the size of the unit it holds, if it is of `l`'s dimension.
fn node_of<U: Unit>(run: &Run, l: Letter<U>) -> Option<(usize, f64)> {
    let i = run.form.named(l.name)?;
    let unit = run.form.nodes.get(i)?.unit;
    (unit.dim == U::MEASURE.dim).then_some((i, unit.scale))
}

/// An angle brought into one turn, from 0 up to 360°.
pub(crate) fn once_round(a: Q<crate::units::Radian>) -> Q<crate::units::Degree> {
    Q::<crate::units::Radian>::from_si(a.si().rem_euclid(std::f64::consts::TAU)).to()
}

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    ELECTRIC_CHARGE,
    ELECTRIC_CURRENT,
    ELECTRIC_FIELD,
    ELECTRIC_DIPOLE,
    ELECTRIC_POTENTIAL,
    GAUSS_LAW,
    CONDUCTORS,
    CAPACITANCE,
    DIELECTRICS,
    ELECTRIC_POWER,
    EMF,
    LAPLACE_POTENTIAL,
    RC,
    STORED_ENERGY,
    KIRCHHOFF,
    OHM,
    PARALLEL,
    IN_SERIES,
    CHARGES,
    PLATES,
];
