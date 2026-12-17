//! Physics, the branch of kinematics (`spine::Branch`): its lenses, one file each, and their list.

mod acceleration;
pub use acceleration::*;
mod circular_motion;
pub use circular_motion::*;
mod constant_acceleration;
pub use constant_acceleration::*;
mod dimensions;
pub use dimensions::*;
mod free_fall;
pub use free_fall::*;
pub(crate) mod measure;
mod position;
pub use position::*;
mod projectile;
pub use projectile::*;
mod quantities;
pub use quantities::*;
mod relative_motion;
pub use relative_motion::*;
mod velocity;
pub use velocity::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    QUANTITIES,
    DIMENSIONS,
    POSITION,
    VELOCITY,
    ACCELERATION,
    RELATIVE_MOTION,
    CIRCULAR_MOTION,
    CONSTANT_ACCELERATION,
    FREE_FALL,
    PROJECTILE,
];
