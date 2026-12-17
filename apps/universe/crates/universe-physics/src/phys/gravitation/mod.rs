//! Physics, the branch of gravitation (`spine::Branch`): its lenses, one file each, and their list.

mod gravitational_field;
pub use gravitational_field::*;
mod gravitational_potential;
pub use gravitational_potential::*;
pub mod orbit;
mod shell_theorem;
pub use shell_theorem::*;
mod universal_gravitation;
pub use universal_gravitation::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    UNIVERSAL_GRAVITATION,
    GRAVITATIONAL_FIELD,
    GRAVITATIONAL_POTENTIAL,
    SHELL_THEOREM,
    orbit::ORBIT,
];
