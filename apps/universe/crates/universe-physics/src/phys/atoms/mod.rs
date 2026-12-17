//! Physics, the branch of atoms and nuclei (`spine::Branch`): its lenses, one file each, and their list.

mod alpha_decay;
pub use alpha_decay::*;
pub mod beta_decay;
pub use beta_decay::BETA_DECAY;
mod binding_energy;
pub use binding_energy::*;
mod bohr;
pub use bohr::*;
mod dating;
mod kernel;
pub use dating::*;
mod decay_chain;
pub use decay_chain::*;
mod decay_kinds;
pub use decay_kinds::*;
mod exclusion;
pub use exclusion::*;
mod fission_fusion;
pub use fission_fusion::*;
mod hydrogen_atom;
pub use hydrogen_atom::*;
mod laser;
pub use laser::*;
mod radioactive_decay;
pub use radioactive_decay::*;
mod rutherford;
pub use rutherford::*;
mod spectra;
pub use spectra::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    BINDING_ENERGY,
    FISSION_FUSION,
    RADIOACTIVE,
    DATING,
    CHAIN,
    RUTHERFORD,
    BOHR,
    SPECTRA,
    LASER,
    HYDROGEN_ATOM,
    DECAY_KINDS,
    ALPHA_DECAY,
    BETA_DECAY,
    EXCLUSION,
];
