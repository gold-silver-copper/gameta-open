//! Physics, the branch of heat, kinetic theory and statistical mechanics (`spine::Branch`): its lenses, one file each, and their list.

mod adiabatic;
pub use adiabatic::*;
mod boltzmann_entropy;
pub use boltzmann_entropy::*;
mod boltzmann_factor;
pub use boltzmann_factor::*;
mod conduction;
pub use conduction::*;
mod cooling;
pub use cooling::*;
mod diffusion;
pub use diffusion::*;
mod equipartition;
pub use equipartition::*;
mod fick;
pub use fick::*;
mod first_law;
pub use first_law::*;
pub mod gas_demo;
mod gas_speeds;
pub use gas_speeds::*;
mod heat_capacity;
pub use heat_capacity::*;
mod heat_engine;
pub use heat_engine::*;
mod helmholtz;
pub use helmholtz::*;
pub mod meetings;
mod molecules;
pub use molecules::*;
mod partition_function;
pub use partition_function::*;
mod phase_change;
pub use phase_change::*;
mod pressure;
pub use pressure::*;
mod second_law;
pub use second_law::*;
mod settling;
pub use settling::*;
mod spreading_gas;
pub use spreading_gas::*;
mod temperature;
pub use temperature::*;
mod thermal_contact;
pub use thermal_contact::*;
mod thermal_expansion;
pub use thermal_expansion::*;
mod thermal_radiation;
pub use thermal_radiation::*;

use crate::Lens;

/// How long after `start` a quantity closing on nothing, its values over time `seen` (time,
/// value), came to half what it was at `start` (its last value then): between the two values
/// either side, along the line through them. None before it has, or once `seen` no longer
/// reaches back to `start`.
pub(crate) fn halfway(seen: &[[f64; 2]], start: f64) -> Option<f64> {
    let at = seen.iter().rposition(|p| p[0] <= start)?;
    let [_, from] = *seen.get(at)?;
    if from == 0. {
        return None;
    }
    let half = from / 2.;
    seen.get(at..)?.windows(2).find_map(|w| match w {
        [[ta, a], [tb, b]] if (a - half) * from > 0. && (b - half) * from <= 0. => {
            Some(ta + (tb - ta) * (a - half) / (a - b) - start)
        }
        _ => None,
    })
}

/// How many of the walkers at `pos` stand at each whole step deep, from 0 to `bins` − 1.
pub fn depths(pos: &[[f64; 2]], bins: usize) -> Vec<f64> {
    let mut count = vec![0.; bins];
    for p in pos {
        if let Some(c) = count.get_mut(p[0] as usize) {
            *c += 1.;
        }
    }
    count
}

/// A scale's end in `q`'s own unit: `q` rounded up to 1, 2 or 5 times a power of ten of it.
pub fn nice_end<U: crate::units::Unit>(q: crate::units::Q<U>) -> crate::units::Q<U> {
    crate::units::Q::new(nice(q.value()))
}

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    TEMPERATURE,
    EXPANSION,
    RADIATION,
    HEAT_CAPACITY,
    PHASE_CHANGE,
    GAS_SPEEDS,
    PRESSURE,
    SQUEEZE,
    CONTACT,
    meetings::MEETINGS,
    EQUIPARTITION,
    DIFFUSION,
    SPREADING,
    FIRST_LAW,
    FICK,
    CONDUCTION,
    HEAT_ENGINE,
    COOLING,
    SECOND_LAW,
    BOLTZMANN_ENTROPY,
    BOLTZMANN_FACTOR,
    PARTITION_FUNCTION,
    SETTLE,
    HELMHOLTZ,
];
