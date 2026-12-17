//! Physics, the branch of quantum mechanics (`spine::Branch`): its lenses, one file each, and their list.

mod blackbody;
pub use blackbody::*;
mod compton;
pub use compton::*;
mod de_broglie;
pub use de_broglie::*;
mod finite_well;
pub use finite_well::*;
pub(crate) mod kernel;
mod matter_wave;
pub use matter_wave::*;
mod measurement;
pub use measurement::*;
mod operators;
pub use operators::*;
mod photoelectric;
pub use photoelectric::*;
mod quantum_angular_momentum;
pub use quantum_angular_momentum::*;
mod quantum_oscillator;
pub use quantum_oscillator::*;
mod schrodinger;
pub use schrodinger::*;
mod spin;
pub use spin::*;
mod tunnelling;
pub use tunnelling::*;
mod uncertainty;
pub use uncertainty::*;
mod wavefunction;
pub use wavefunction::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    BLACKBODY,
    PHOTO,
    COMPTON,
    DE_BROGLIE,
    UNCERTAINTY,
    WAVEFUNCTION,
    SCHRODINGER,
    MATTER_WAVE,
    QUANTUM_OSCILLATOR,
    FINITE_WELL,
    TUNNELLING,
    OPERATORS,
    MEASUREMENT,
    QUANTUM_ANGULAR_MOMENTUM,
    SPIN,
];
