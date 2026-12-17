//! Physics, the branch of fluids (`spine::Branch`): its lenses, one file each, and their list.

mod bernoulli;
pub use bernoulli::*;
mod buoyancy;
pub use buoyancy::*;
mod density_pressure;
pub use density_pressure::*;
mod depth;
pub use depth::*;
mod draining_tank;
pub use draining_tank::*;
mod flow_continuity;
pub use flow_continuity::*;
mod hydraulic_press;
pub use hydraulic_press::*;
mod navier_stokes;
pub use navier_stokes::*;
mod pipe_flow;
pub use pipe_flow::*;
mod surface_tension;
pub use surface_tension::*;
mod venturi;
pub use venturi::*;
mod viscosity;
pub use viscosity::*;

use crate::Lens;

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    DENSITY_PRESSURE,
    DEPTH,
    HYDRAULIC_PRESS,
    FLOW_CONTINUITY,
    BERNOULLI,
    PIPE,
    VENTURI,
    DRAINING,
    VISCOSITY,
    NAVIER_STOKES,
    FLOAT,
    SURFACE_TENSION,
];
