//! Physics, the branch of special relativity (`spine::Branch`): its lenses, one file each, and their list.

pub(crate) mod kernel;
pub mod law;
mod light_postulate;
pub use light_postulate::*;
mod length_contraction;
pub use length_contraction::*;
mod lorentz;
pub use lorentz::*;
mod mass_energy;
pub use mass_energy::*;
mod relativistic_doppler;
pub use relativistic_doppler::*;
mod relativistic_momentum;
pub use relativistic_momentum::*;
mod simultaneity;
pub use simultaneity::*;
mod spacetime;
mod spacetime_interval;
pub use spacetime_interval::*;
mod time_dilation;
pub use time_dilation::*;
mod velocity_addition;
pub use velocity_addition::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    LIGHT_POSTULATE,
    TIME_DILATION,
    LENGTH_CONTRACTION,
    LORENTZ,
    SIMULTANEITY,
    VELOCITY_ADDITION,
    SPACETIME_INTERVAL,
    RELATIVISTIC_MOMENTUM,
    MASS_ENERGY,
    RELATIVISTIC_DOPPLER,
];
