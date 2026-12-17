//! Building a vehicle in a `Sim`: heavy frame nodes, rigid parts, beams and joints, every id kept
//! so the vehicle can be removed whole.
//!
//! Frames are few heavy nodes placed where the mass is (engine, tank, rider points), joined by a
//! triangulated web of beams. A beam is never stiffer than the substep resolves, about
//! 1/(2·w·h²) for inverse mass w, so heavy nodes buy stiffness: the bike's frame bends under
//! 0.3 mm in a 1 g bump with the rider aboard (measured by examples/frames.rs; examples/
//! frame_study.rs compares heavy nodes with a lattice of 0.6 kg ones). Every beam is given the stiffness the coarsest substep
//! resolves, worked out here with the turning of rigid ends counted, so a crash dents the same at
//! any finer substep count.

use xpbd::{
    BeamId, BeamSpec, Body, BodyId, Collider, DQuat, DVec3, Error, Filter, JointId, JointKind,
    Material, Plastic, Shape, Sim,
};

use crate::body::Frame;
use crate::look::{End, Look, Mesh, Strut, place};

/// Collision layers: vehicle parts, riders, seats, and the rider's seat bones, the one part of
/// a rider a seat holds up (thighs pass through the seat's sides, as they straddle it).
pub const VEHICLE: u32 = 1;
pub const RIDER: u32 = 2;
pub const SEAT: u32 = 4;
pub const SITTING: u32 = 8;

/// Steel on dirt, and the frictionless sphere a tyre's own model grips through.
pub const STEEL: Material = Material {
    static_friction: 0.5,
    dynamic_friction: 0.4,
    restitution: 0.05,
};
pub const TYRE: Material = Material {
    static_friction: 0.0,
    dynamic_friction: 0.0,
    restitution: 0.0,
};

/// A frame member's strength: the force it flows at (N) and the plastic strain it snaps at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Member {
    pub yield_force: f64,
    pub break_strain: f64,
    /// Axial damping (N·s/m): steel frames ring with little damping, as real ones do.
    pub damping: f64,
}

/// Everything one vehicle put in the sim, in vehicle-local coordinates until placed.
pub struct Rig<'a> {
    pub sim: &'a mut Sim,
    /// World pose of the vehicle's origin.
    pub at: DVec3,
    pub turn: DQuat,
    pub group: u32,
    /// The step and substep count the stiffness is chosen for: the coarsest the game runs.
    pub h: f64,
    pub bodies: Vec<BodyId>,
    pub looks: Vec<Look>,
}

impl<'a> Rig<'a> {
    /// Builds for steps of `dt` at the sim's current substep count.
    pub fn new(sim: &'a mut Sim, at: DVec3, heading: f64, group: u32, dt: f64) -> Rig<'a> {
        let h = dt / f64::from(sim.settings.substeps.max(1));
        Rig::with_substep(sim, at, heading, group, h)
    }

    /// `built`, a failed build taking back what it had put in, so nothing is left orphaned.
    pub fn or_undo<T>(&mut self, built: Result<T, Error>) -> Result<T, Error> {
        if built.is_err() {
            for b in self.bodies.drain(..) {
                self.sim.remove_body(b);
            }
        }
        built
    }

    /// Builds for a substep of `h` seconds.
    pub fn with_substep(sim: &'a mut Sim, at: DVec3, heading: f64, group: u32, h: f64) -> Rig<'a> {
        Rig {
            sim,
            at,
            turn: DQuat::from_rotation_y(heading),
            group,
            h,
            bodies: Vec::new(),
            looks: Vec::new(),
        }
    }

    /// A vehicle-local point in the world.
    pub fn world(&self, local: DVec3) -> DVec3 {
        self.at + self.turn * local
    }

    /// A body's pose now in vehicle-local coordinates.
    pub fn local_pose(&self, id: BodyId) -> Option<(DVec3, DQuat)> {
        let b = self.sim.body(id)?;
        let back = self.turn.inverse();
        Some((back * (b.position - self.at), back * b.rotation))
    }

    pub fn dir(&self, local: DVec3) -> DVec3 {
        self.turn * local
    }

    pub fn filter(&self, layer: u32, mask: u32) -> Filter {
        Filter {
            layer,
            mask,
            group: self.group,
        }
    }

    /// A frame node of `mass` at vehicle-local `p`, with a small collider so it scrapes.
    pub fn node(&mut self, p: DVec3, mass: f64) -> Result<BodyId, Error> {
        let c = Collider::new(Shape::Sphere { radius: 0.03 }, STEEL)
            .with_filter(self.filter(VEHICLE, u32::MAX));
        let id = self
            .sim
            .add_body(Body::particle(self.world(p), mass)?.with_collider(c))?;
        self.bodies.push(id);
        Ok(id)
    }

    /// A rigid part of `mass` and principal `inertia` at vehicle-local `p`, turned by `rot`
    /// (vehicle-local), with an optional collider in its own frame.
    pub fn part(
        &mut self,
        p: DVec3,
        rot: DQuat,
        mass: f64,
        inertia: DVec3,
        collider: Option<Collider>,
    ) -> Result<BodyId, Error> {
        let mut body = Body::dynamic(self.world(p), self.turn * rot, mass, inertia)?;
        body.collider = collider;
        let id = self.sim.add_body(body)?;
        self.bodies.push(id);
        Ok(id)
    }

    /// A solid box of `mass` with half extents `half`, at vehicle-local `p` turned by `rot`,
    /// colliding as that box: a part that can come off and must keep colliding.
    pub fn block(&mut self, p: DVec3, rot: DQuat, mass: f64, half: DVec3) -> Result<BodyId, Error> {
        let sq = half * half;
        let inertia = DVec3::new(sq.y + sq.z, sq.x + sq.z, sq.x + sq.y) * (mass / 3.0);
        let collider =
            Collider::new(Shape::cuboid(half)?, STEEL).with_filter(self.filter(VEHICLE, u32::MAX));
        self.part(p, rot, mass, inertia, Some(collider))
    }

    /// A body the solver does not move, at vehicle-local `p`: the vehicle sets it each step
    /// (a steering wheel, turned as far as the steering has gone).
    pub fn fixed_part(&mut self, p: DVec3, rot: DQuat) -> Result<BodyId, Error> {
        let id = self
            .sim
            .add_body(Body::fixed(self.world(p), self.turn * rot))?;
        self.bodies.push(id);
        Ok(id)
    }

    /// The inverse mass a beam between these anchors (world) sees, rigid ends' turning counted.
    fn inverse_mass(&self, a: BodyId, pa: DVec3, b: BodyId, pb: DVec3) -> f64 {
        let n = (pb - pa).normalize_or_zero();
        let side = |id: BodyId, p: DVec3| {
            self.sim.body(id).map_or(0.0, |body| {
                if !body.is_dynamic() {
                    return 0.0;
                }
                let inertia = body.inertia();
                let rn = body.rotation.inverse() * (p - body.position).cross(n);
                let turning = if inertia.is_finite() {
                    (rn * rn / inertia).element_sum()
                } else {
                    0.0
                };
                1.0 / body.mass() + turning
            })
        };
        side(a, pa) + side(b, pb)
    }

    /// The stiffest spring across inverse mass or inertia `w` the coarsest substep resolves, a
    /// little under the cap (a rigid end's lever changes as it turns); with none, any will do.
    fn stiffest(&self, w: f64) -> f64 {
        if w > 0.0 {
            0.7 / (2.0 * w * self.h * self.h)
        } else {
            1.0e9
        }
    }

    /// A beam between vehicle-local points on a and b, as stiff as the coarsest substep resolves.
    pub fn beam(
        &mut self,
        a: BodyId,
        pa: DVec3,
        b: BodyId,
        pb: DVec3,
        m: Member,
    ) -> Result<BeamId, Error> {
        let (pa, pb) = (self.world(pa), self.world(pb));
        let w = self.inverse_mass(a, pa, b, pb);
        self.spring(a, pa, b, pb, self.stiffest(w), m)
    }

    /// A beam of the given stiffness between world points.
    pub fn spring(
        &mut self,
        a: BodyId,
        pa: DVec3,
        b: BodyId,
        pb: DVec3,
        stiffness: f64,
        m: Member,
    ) -> Result<BeamId, Error> {
        self.sim.add_beam(
            a,
            b,
            pa,
            pb,
            BeamSpec {
                stiffness,
                damping: m.damping,
                yield_force: m.yield_force,
                break_strain: m.break_strain,
            },
        )
    }

    /// Beams between every pair of `nodes` (with their vehicle-local points) closer than `reach`:
    /// the frame's triangulated web.
    pub fn web(&mut self, nodes: &[(BodyId, DVec3)], reach: f64, m: Member) -> Result<(), Error> {
        for (i, &(a, pa)) in nodes.iter().enumerate() {
            for &(b, pb) in nodes.iter().skip(i + 1) {
                if pa.distance(pb) < reach {
                    self.beam(a, pa, b, pb, m)?;
                }
            }
        }
        Ok(())
    }

    /// Mounts a rigid part to frame nodes: from each bracket point on the part (vehicle-local)
    /// a beam to each of the `count` nearest nodes. Brackets off a line through the part let it
    /// carry torque about every axis.
    pub fn mount(
        &mut self,
        part: BodyId,
        brackets: &[DVec3],
        nodes: &[(BodyId, DVec3)],
        count: usize,
        m: Member,
    ) -> Result<Vec<BeamId>, Error> {
        let mut beams = Vec::new();
        for &p in brackets {
            let mut near: Vec<(f64, BodyId, DVec3)> = nodes
                .iter()
                .map(|&(id, q)| (q.distance(p), id, q))
                .filter(|(d, _, _)| *d > 0.02)
                .collect();
            near.sort_by(|x, y| x.0.total_cmp(&y.0));
            for &(_, id, q) in near.iter().take(count) {
                beams.push(self.beam(part, p, id, q, m)?);
            }
        }
        Ok(beams)
    }

    /// A joint at vehicle-local `p` whose frame's X axis is the vehicle-local `axis`.
    pub fn joint(
        &mut self,
        a: BodyId,
        b: BodyId,
        p: DVec3,
        axis: DVec3,
        kind: JointKind,
    ) -> Result<JointId, Error> {
        let frame = DQuat::from_rotation_arc(DVec3::X, self.dir(axis).normalize_or(DVec3::X));
        self.sim.add_joint(a, b, self.world(p), frame, kind)
    }

    /// Makes a joint's locked turning plastic: it bends for good past `yield_torque` (N·m) and
    /// snaps past `break_angle` (rad) of bending. Its stiffness up to yield is, like a beam's,
    /// as much as the coarsest substep resolves for the two parts' turning (about their
    /// lightest axes): stiffer, and the torque it reads in a crash is the substep's, not the
    /// material's, and it bends more or less with the substep count (measured by
    /// examples/crashes.rs).
    pub fn plastic(
        &mut self,
        joint: JointId,
        yield_torque: f64,
        break_angle: f64,
    ) -> Result<(), Error> {
        let (a, b) = self.sim.joint(joint).ok_or(Error::UnknownId)?.bodies();
        let turning = |id: BodyId| {
            self.sim.body(id).map_or(0.0, |body| {
                let i = body.inertia();
                if body.is_dynamic() && i.is_finite() {
                    1.0 / i.min_element()
                } else {
                    0.0
                }
            })
        };
        let w = turning(a) + turning(b);
        let stiffness = self.stiffest(w);
        // A fifth of critical damping for the lighter part: a bend rings a few times and stops.
        let damping = if w > 0.0 {
            0.2 * 2.0 * (stiffness / w).sqrt()
        } else {
            0.0
        };
        self.sim.set_joint_plastic(
            joint,
            Some(Plastic {
                stiffness,
                damping,
                yield_torque,
                break_angle,
            }),
        )
    }

    /// A mesh given in vehicle-local coordinates, carried by `body`.
    pub fn rigid(&mut self, body: BodyId, mesh: Mesh) {
        let Some(b) = self.sim.body(body) else {
            return;
        };
        // Vehicle-local to world, then world to the body's own frame.
        let (inv, pos) = (b.rotation.inverse(), b.position);
        let mesh = place(place(mesh, self.at, self.turn), -(inv * pos), inv);
        self.looks.push(Look::Rigid { body, mesh });
    }

    /// A mesh given in vehicle-local coordinates, skinned to `nodes`.
    pub fn skinned(&mut self, nodes: Vec<BodyId>, mesh: Mesh) {
        let mesh = place(mesh, self.at, self.turn);
        self.looks.push(Look::Skinned { nodes, mesh });
    }

    /// A strut between two bodies' points (vehicle-local), its mesh given in vehicle-local
    /// coordinates: `shares` says how much each vertex rides the first end, the rest the
    /// second.
    pub fn strut(&mut self, ends: [(BodyId, DVec3); 2], mesh: Mesh, shares: Vec<f32>) {
        let end = |rig: &Rig, (id, p): (BodyId, DVec3)| {
            let b = rig.sim.body(id)?;
            Some(End {
                body: id,
                rest: rig.world(p),
                spawn: Frame {
                    at: b.position,
                    turn: b.rotation,
                },
            })
        };
        let [first, second] = ends;
        if let (Some(a), Some(b)) = (end(self, first), end(self, second)) {
            self.looks.push(Look::Strut(Strut {
                ends: [a, b],
                mesh: place(mesh, self.at, self.turn),
                shares,
            }));
        }
    }

    /// Rods along beams.
    pub fn rods(&mut self, beams: Vec<BeamId>, radius: f32, colour: [u8; 4]) {
        if !beams.is_empty() {
            self.looks.push(Look::Rods {
                beams,
                radius,
                colour,
            });
        }
    }
}
