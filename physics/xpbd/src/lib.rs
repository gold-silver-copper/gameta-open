//! The physics: one substepped position-based solver (XPBD) for rigid bodies, particles, joints,
//! beams, contacts and ragdolls. See docs/architecture.md.
//!
//! The method is Müller et al., "Detailed Rigid Body Simulation with Extended Position Based
//! Dynamics" (2020), run as "Small Steps" (Macklin et al. 2019): each step is split into many
//! substeps, each substep solves every constraint once. Springs, dampers and motors live inside the
//! solver as compliance and implicit damping, so a stiff spring or a strong damper on a light part
//! stays stable instead of overshooting.
//!
//! Conventions: Y is up, SI units (m, kg, s, N), angles in radians. A contact normal points from
//! body `b` to body `a`. A joint's reported force and torque act on body `b`; `a` feels the opposite.

mod beam;
mod body;
mod broad;
mod collide;
mod grid;
mod island;
mod joint;
mod math;
mod query;
mod shape;
mod sim;
mod slots;
mod statics;
mod terrain;

#[cfg(test)]
#[path = "../tests/common/seq.rs"]
mod seq;

pub use beam::{Beam, BeamSpec, MIN_STIFFNESS};
pub use body::{Body, Collider, Filter, Give, Material};
pub use joint::{Drive, Joint, JointKind, Plastic};
pub use query::RayHit;
pub use shape::{Hull, Shape};
pub use sim::{BrokenBeam, BrokenJoint, ContactReport, Events, Settings, Sim};
pub use slots::{BeamId, BodyId, JointId};
pub use statics::Statics;
pub use terrain::{Plane, Terrain};

pub use glam::{DQuat, DVec3};

/// Why the solver refused an input. Each carries the value it refused.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// A number that must be finite was not (NaN or infinite).
    NotFinite(&'static str),
    /// A number was outside the range it must lie in.
    OutOfRange(&'static str, f64),
    /// The id does not name a live body, joint or beam.
    UnknownId,
    /// A joint or beam would join a body to itself.
    SameBody,
    /// A convex hull needs at least four points not all in one plane.
    FlatHull,
    /// A joint that constrains turning was asked of a particle, which cannot turn.
    ParticleCannotTurn(BodyId),
    /// A ball joint locks no turning, so it has none to make plastic.
    PlasticBall,
    /// A convex hull is limited to `Hull::MAX_POINTS` distinct points; it carries the count given.
    TooManyPoints(usize),
    /// A game found nowhere clear to set something down (`Sim::overlapping`): it would lie in
    /// another body.
    NoRoom,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotFinite(what) => write!(f, "{what} must be finite"),
            Error::OutOfRange(what, v) => write!(f, "{what} is out of range: {v}"),
            Error::UnknownId => write!(f, "no such body, joint or beam"),
            Error::SameBody => write!(f, "cannot join a body to itself"),
            Error::ParticleCannotTurn(id) => {
                write!(
                    f,
                    "body {id:?} is a particle and cannot take a joint that turns it"
                )
            }
            Error::FlatHull => write!(f, "a hull needs four points not in one plane"),
            Error::PlasticBall => write!(f, "a ball joint locks no turning to make plastic"),
            Error::TooManyPoints(n) => {
                write!(
                    f,
                    "a hull takes at most {} points, got {n}",
                    Hull::MAX_POINTS
                )
            }
            Error::NoRoom => write!(f, "no room to set it down clear of what is there"),
        }
    }
}

impl std::error::Error for Error {}

pub(crate) fn finite(v: DVec3, what: &'static str) -> Result<(), Error> {
    if v.is_finite() {
        Ok(())
    } else {
        Err(Error::NotFinite(what))
    }
}

/// `v` finite and over nought.
pub(crate) fn positive(v: f64, what: &'static str) -> Result<(), Error> {
    if !v.is_finite() {
        Err(Error::NotFinite(what))
    } else {
        over_nought(v, what)
    }
}

/// `v` over nought, infinite or not (a strength never reached).
pub(crate) fn over_nought(v: f64, what: &'static str) -> Result<(), Error> {
    if v > 0.0 {
        Ok(())
    } else {
        Err(Error::OutOfRange(what, v))
    }
}
