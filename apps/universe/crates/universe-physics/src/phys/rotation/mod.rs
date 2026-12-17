//! Physics, the branch of rotation (`spine::Branch`): its lenses, one file each, and their list.

mod angular_momentum;
pub use angular_momentum::*;
mod angular_motion;
pub use angular_motion::*;
mod inertia_tensor;
pub use inertia_tensor::*;
mod moment_of_inertia;
pub use moment_of_inertia::*;
mod precession;
pub use precession::*;
mod rolling;
pub use rolling::*;
mod rotational_second_law;
pub use rotational_second_law::*;
mod seesaw;
pub use seesaw::*;
mod torque;
pub use torque::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    ANGULAR_MOTION,
    TORQUE,
    SEESAW,
    MOMENT_OF_INERTIA,
    ROTATIONAL_SECOND_LAW,
    ANGULAR_MOMENTUM,
    ROLLING,
    PRECESSION,
    INERTIA_TENSOR,
];
