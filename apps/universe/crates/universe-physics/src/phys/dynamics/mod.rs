//! Physics, the branch of forces and Newton's laws (`spine::Branch`): its lenses, one file each, and their list.

mod centripetal_force;
pub use centripetal_force::*;
mod drag;
pub use drag::*;
mod force;
pub use force::*;
mod free_body;
pub use free_body::*;
mod friction;
pub use friction::*;
mod hooke;
pub use hooke::*;
mod newton_first;
pub use newton_first::*;
mod newton_second;
pub use newton_second::*;
mod newton_third;
pub use newton_third::*;
mod normal_tension;
pub use normal_tension::*;
mod pulley;
pub use pulley::*;
mod ramp;
pub use ramp::*;
mod terminal_speed;
pub use terminal_speed::*;
mod weight;
pub use weight::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    FORCE,
    NEWTON_FIRST,
    NEWTON_SECOND,
    NEWTON_THIRD,
    WEIGHT,
    NORMAL_TENSION,
    FREE_BODY,
    HOOKE,
    FRICTION,
    RAMP,
    ATWOOD,
    DRAG,
    FALL,
    CENTRIPETAL_FORCE,
];
