//! Beams: distance constraints between anchors on two bodies, the members of a soft-body truss.
//!
//! A beam is a spring of the given stiffness up to its yield force. Past it the beam flows: it
//! holds at the yield force and its rest length follows the deformation, so it stays bent when
//! the load goes. That is perfectly plastic metal, and the energy a crumple absorbs is the yield
//! force times how far it flowed. Once the rest length has changed by more than the break strain,
//! the beam snaps.
//!
//! A spring is only a spring if the substep can follow it. Stiffer than about one over
//! (2·w·h²), with w = 1/m_a + 1/m_b and h the substep, it would stop its nodes within one
//! substep, and the force in a crash would be set by the substep (m·v/h) rather than by the
//! material. So the solver never lets a beam be stiffer than that: past the limit it acts as the
//! limit. Choose stiffnesses at or under `Sim::beam_stiffness_limit` for the coarsest substep you
//! run, and yield and crash energy are the same whatever the substep count. A frame's overall
//! rigidity comes from its triangulated geometry, as a real space frame's does.

use glam::{DQuat, DVec3};

use crate::body::{inv_inertia_mul, turned};
use crate::slots::BodyId;
use crate::{Error, over_nought};

/// The solver keeps a beam's compliance at least this many times its inverse mass per substep²:
/// stiffness at most 1/(RESOLVE·w·h²), an oscillation of at most 1/√RESOLVE radians per substep.
pub(crate) const RESOLVE: f64 = 2.0;

/// The softest beam, N/m: anything softer is no beam at all, and its compliance would overflow.
pub const MIN_STIFFNESS: f64 = 1e-6;

/// How a beam behaves. Use `f64::INFINITY` for a beam as stiff as the substep allows, one that
/// never yields, or one that never breaks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamSpec {
    /// Axial stiffness, N/m (E·A/L for a tube), capped by what the substep resolves.
    pub stiffness: f64,
    /// Axial damping, N·s/m.
    pub damping: f64,
    /// Force at which the beam starts to flow, N, in tension or compression.
    pub yield_force: f64,
    /// Plastic strain (change of rest length over the original length) at which it snaps.
    pub break_strain: f64,
}

impl BeamSpec {
    pub(crate) fn validate(&self) -> Result<(), Error> {
        // Softer than this, compliance over the substep² overflows to infinity.
        if self.stiffness.is_nan() || self.stiffness < MIN_STIFFNESS {
            return Err(Error::OutOfRange("beam stiffness", self.stiffness));
        }
        over_nought(self.yield_force, "beam yield force")?;
        over_nought(self.break_strain, "beam break strain")?;
        if !(self.damping >= 0.0 && self.damping.is_finite()) {
            return Err(Error::OutOfRange("beam damping", self.damping));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Beam {
    pub(crate) a: BodyId,
    pub(crate) b: BodyId,
    pub(crate) local_a: DVec3,
    pub(crate) local_b: DVec3,
    pub(crate) rest: f64,
    pub(crate) original: f64,
    pub(crate) spec: BeamSpec,
    pub(crate) force: f64,
    pub(crate) absorbed: f64,
}

impl Beam {
    pub(crate) fn new(
        a: BodyId,
        b: BodyId,
        local_a: DVec3,
        local_b: DVec3,
        length: f64,
        spec: BeamSpec,
    ) -> Beam {
        Beam {
            a,
            b,
            local_a,
            local_b,
            rest: length,
            original: length,
            spec,
            force: 0.0,
            absorbed: 0.0,
        }
    }

    pub fn bodies(&self) -> (BodyId, BodyId) {
        (self.a, self.b)
    }

    /// Anchors in each body's frame.
    pub fn anchors(&self) -> (DVec3, DVec3) {
        (self.local_a, self.local_b)
    }

    pub fn spec(&self) -> BeamSpec {
        self.spec
    }

    pub fn rest_length(&self) -> f64 {
        self.rest
    }

    pub fn original_length(&self) -> f64 {
        self.original
    }

    /// Permanent change of length so far, as a fraction of the original.
    pub fn plastic_strain(&self) -> f64 {
        self.rest / self.original - 1.0
    }

    /// Mean axial force over the last step, N: positive in tension, negative in compression.
    pub fn force(&self) -> f64 {
        self.force
    }

    /// Energy the beam has absorbed by bending for good, J: yield force times plastic flow.
    pub fn absorbed(&self) -> f64 {
        self.absorbed
    }
}

/// A body's pose, copied out for the beam passes so they run over a small, dense array.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Node {
    pub pos: DVec3,
    pub rot: DQuat,
    pub prev: DVec3,
    pub prev_rot: DQuat,
    pub inv_mass: f64,
    pub inv_inertia: DVec3,
    pub body: u32,
}

impl Node {
    #[inline]
    fn point(&self, local: DVec3) -> DVec3 {
        if local == DVec3::ZERO {
            self.pos
        } else {
            self.pos + self.rot * local
        }
    }

    #[inline]
    fn prev_point(&self, local: DVec3) -> DVec3 {
        if local == DVec3::ZERO {
            self.prev
        } else {
            self.prev + self.prev_rot * local
        }
    }

    /// As `Body::lever`: the inverse mass along unit `n` at offset `r`, and a unit push's turn.
    fn lever(&self, r: DVec3, n: DVec3) -> (f64, DVec3) {
        if self.inv_inertia == DVec3::ZERO {
            return (self.inv_mass, DVec3::ZERO);
        }
        let rn = r.cross(n);
        let turn = inv_inertia_mul(self.rot, self.inv_inertia, rn);
        (self.inv_mass + rn.dot(turn), turn)
    }

    /// As `Body::shove`.
    fn shove(&mut self, p: DVec3, turn: DVec3) {
        if self.inv_mass > 0.0 {
            self.pos += p * self.inv_mass;
        }
        if self.inv_inertia != DVec3::ZERO {
            self.rot = turned(self.rot, turn);
        }
    }
}

/// A beam's working copy for one step, in solving order: the part every pass reads, kept small
/// (80 bytes) so a vehicle's beams stay in cache. The rest is in `Cold`, alongside it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Link {
    pub ka: u32,
    pub kb: u32,
    pub rest: f64,
    /// Tension impulse accumulated over this substep's passes (kg·m).
    pub lambda: f64,
    /// Inverse mass, effective compliance, 1/(w + compliance) and damper gain. For a plain beam
    /// (ends that cannot turn, anchored at their centres) they hold for the whole step.
    pub w: f64,
    pub alpha: f64,
    pub inv_den: f64,
    pub damp_gain: f64,
    /// The yield force times the substep², the most `lambda` may reach.
    pub cap: f64,
    pub sum_force: f64,
    pub plain: bool,
    pub broken: bool,
}

/// What a beam's solve needs only off the plain path, or when it yields.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cold {
    pub slot: u32,
    pub la: DVec3,
    pub lb: DVec3,
    pub original: f64,
    pub compliance: f64,
    pub damping: f64,
    pub yield_force: f64,
    pub break_strain: f64,
    pub absorbed: f64,
}

impl Link {
    /// The working copy of `beam`, between nodes `a` (index `ka`) and `b` (`kb`), for substeps `h`.
    pub fn new(
        beam: &Beam,
        ka: u32,
        kb: u32,
        slot: u32,
        a: &Node,
        b: &Node,
        h: f64,
    ) -> (Link, Cold) {
        let cold = Cold {
            slot,
            la: beam.local_a,
            lb: beam.local_b,
            original: beam.original,
            compliance: 1.0 / beam.spec.stiffness,
            damping: beam.spec.damping,
            yield_force: beam.spec.yield_force,
            break_strain: beam.spec.break_strain,
            absorbed: 0.0,
        };
        let plain = a.inv_inertia == DVec3::ZERO
            && b.inv_inertia == DVec3::ZERO
            && cold.la == DVec3::ZERO
            && cold.lb == DVec3::ZERO;
        let w = a.inv_mass + b.inv_mass;
        let (alpha, inv_den, damp_gain) = constants(&cold, w, h);
        let link = Link {
            ka,
            kb,
            rest: beam.rest,
            lambda: 0.0,
            w,
            alpha,
            inv_den,
            damp_gain,
            cap: beam.spec.yield_force * h * h,
            sum_force: 0.0,
            plain,
            broken: false,
        };
        (link, cold)
    }

    /// One XPBD pass over the beam, with the tension impulse accumulated over the substep's
    /// passes. The damper acts on the last pass only, so no later spring pass mistakes its push
    /// for stretch and undoes it.
    pub fn solve(
        &mut self,
        cold: &mut Cold,
        a: &mut Node,
        b: &mut Node,
        h: f64,
        inv_h2: f64,
        damp: bool,
    ) {
        let (pa, pb) = if self.plain {
            (a.pos, b.pos)
        } else {
            (a.point(cold.la), b.point(cold.lb))
        };
        let d = pb - pa;
        let len2 = d.length_squared();
        if len2 < 1e-18 {
            return;
        }
        let len = len2.sqrt();
        let n = d * len.recip();
        let (ra, rb) = (pa - a.pos, pb - b.pos);
        let ((wa, ta), (wb, tb)) = if self.plain {
            ((0.0, DVec3::ZERO), (0.0, DVec3::ZERO))
        } else {
            (a.lever(ra, n), b.lever(rb, n))
        };
        let (w, alpha, inv_den, damp_gain) = if self.plain {
            (self.w, self.alpha, self.inv_den, self.damp_gain)
        } else {
            let w = wa + wb;
            let (alpha, inv_den, damp_gain) = constants(cold, w, h);
            (w, alpha, inv_den, damp_gain)
        };
        if w <= 0.0 {
            return;
        }
        // The spring, held to the yield force. What it cannot hold back flows for good: always in
        // the direction the force pulls, so flow only ever absorbs energy.
        let free = self.lambda + (len - self.rest - alpha * self.lambda) * inv_den;
        let total = free.clamp(-self.cap, self.cap);
        if total != free {
            let flow = (w + alpha) * (free - total);
            self.rest = (self.rest + flow).max(1e-4 * cold.original);
            cold.absorbed += cold.yield_force * flow.abs();
            if (self.rest / cold.original - 1.0).abs() > cold.break_strain {
                self.broken = true;
            }
        }
        let mut delta = total - self.lambda;
        self.lambda = total;
        if damp && damp_gain > 0.0 {
            // An implicit damper on how far the ends moved apart this substep, after the spring's
            // push: rate c gives v / (1 + c·h·w), never past zero, however light the nodes.
            let (qa, qb) = if self.plain {
                (a.prev, b.prev)
            } else {
                (a.prev_point(cold.la), b.prev_point(cold.lb))
            };
            let moved = ((pb - qb) - (pa - qa)).dot(n) - w * delta;
            delta += damp_gain * moved;
        }
        let p = n * delta;
        if self.plain {
            // Ends that cannot turn only move.
            a.pos += p * a.inv_mass;
            b.pos -= p * b.inv_mass;
        } else {
            a.shove(p, ta * delta);
            b.shove(-p, -tb * delta);
        }
        self.sum_force += delta * inv_h2;
    }
}

/// Effective compliance (never under what the substep resolves), 1/(w + compliance) and the
/// implicit damper's gain, for inverse mass `w` and substep `h`.
fn constants(cold: &Cold, w: f64, h: f64) -> (f64, f64, f64) {
    let alpha = (cold.compliance / (h * h)).max(RESOLVE * w);
    let ch = cold.damping * h;
    let inv_den = if w + alpha > 0.0 {
        1.0 / (w + alpha)
    } else {
        0.0
    };
    (alpha, inv_den, ch / (1.0 + ch * w))
}
