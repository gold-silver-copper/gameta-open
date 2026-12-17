//! Bodies: rigid bodies and particles share one type, so every constraint and contact treats them
//! the same way. A particle is a body with no rotational inertia: it never turns.

use glam::{DQuat, DVec3};

use crate::shape::Shape;
use crate::{Error, finite, positive};

/// Friction and bounce. Two touching materials combine by geometric mean for friction and by the
/// larger restitution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    pub static_friction: f64,
    pub dynamic_friction: f64,
    pub restitution: f64,
}

impl Material {
    pub fn new(static_friction: f64, dynamic_friction: f64, restitution: f64) -> Material {
        Material {
            static_friction,
            dynamic_friction,
            restitution,
        }
    }

    pub(crate) fn combine(self, other: Material) -> Material {
        let mean = |a: f64, b: f64| (a.max(0.0) * b.max(0.0)).sqrt();
        Material {
            static_friction: mean(self.static_friction, other.static_friction),
            dynamic_friction: mean(self.dynamic_friction, other.dynamic_friction),
            restitution: self.restitution.max(other.restitution).clamp(0.0, 1.0),
        }
    }
}

/// How a collider gives under load: a spring and a damper in its surface, as a tyre's carcass
/// gives against a kerb. A contact of a collider that gives is that spring and damper instead of
/// a hard stop: it lets the bodies into each other and pushes them apart as the spring and damper
/// would, so a light hit is spread over the time the give takes. Two colliders that give are the
/// two springs in series; against the terrain (a hard surface) it is the one spring, as against
/// a hard collider: a tyre gives against a kerb in the ground as against a rail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Give {
    /// N/m: how hard it pushes back per metre pressed in.
    pub stiffness: f64,
    /// N·s/m: how hard it holds back per metre a second it is pressed in or let out.
    pub damping: f64,
}

impl Give {
    /// The give of a contact between colliders giving `a` and `b`: two springs in series, and
    /// two dampers. A spring not stiffer than nothing, or not finite, is a hard surface.
    pub(crate) fn between(a: Option<Give>, b: Option<Give>) -> Option<Give> {
        let sane = |g: Option<Give>| {
            g.filter(|g| g.stiffness > 0.0 && g.stiffness.is_finite() && g.damping.is_finite())
        };
        match (sane(a), sane(b)) {
            (Some(a), Some(b)) => {
                let series = |x: f64, y: f64| if x + y > 0.0 { x * y / (x + y) } else { 0.0 };
                Some(Give {
                    stiffness: series(a.stiffness, b.stiffness),
                    damping: series(a.damping.max(0.0), b.damping.max(0.0)),
                })
            }
            (g, None) | (None, g) => g.map(|g| Give {
                damping: g.damping.max(0.0),
                ..g
            }),
        }
    }
}

/// Which colliders touch. Two collide when each one's `layer` is in the other's `mask`, unless
/// they share a nonzero `group` (one vehicle's own parts, say).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filter {
    pub layer: u32,
    pub mask: u32,
    pub group: u32,
}

impl Filter {
    /// Collides with everything.
    pub const ALL: Filter = Filter {
        layer: u32::MAX,
        mask: u32::MAX,
        group: 0,
    };

    pub fn allows(&self, other: &Filter) -> bool {
        self.layer & other.mask != 0
            && other.layer & self.mask != 0
            && (self.group == 0 || self.group != other.group)
    }
}

/// A body's collision shape, placed in the body's frame.
#[derive(Debug, Clone)]
pub struct Collider {
    pub shape: Shape,
    pub offset: DVec3,
    pub rotation: DQuat,
    pub material: Material,
    pub filter: Filter,
    /// How its surface gives, if it does; `None` is a hard surface.
    pub give: Option<Give>,
}

impl Collider {
    pub fn new(shape: Shape, material: Material) -> Collider {
        Collider {
            shape,
            offset: DVec3::ZERO,
            rotation: DQuat::IDENTITY,
            material,
            filter: Filter::ALL,
            give: None,
        }
    }

    pub fn with_filter(mut self, filter: Filter) -> Collider {
        self.filter = filter;
        self
    }

    pub fn with_give(mut self, give: Give) -> Collider {
        self.give = Some(give);
        self
    }
}

/// A body. `position` is the centre of mass and `rotation` turns the principal axes of inertia to
/// the world.
// Laid out in order of use: a beam or contact solve reads the first four fields, so they share
// cache lines.
#[repr(C)]
#[derive(Debug, Clone)]
pub struct Body {
    pub position: DVec3,
    pub rotation: DQuat,
    pub(crate) inv_mass: f64,
    pub(crate) inv_inertia: DVec3,
    pub velocity: DVec3,
    pub angular_velocity: DVec3,
    pub(crate) prev_position: DVec3,
    pub(crate) prev_rotation: DQuat,
    pub(crate) force: DVec3,
    pub(crate) torque: DVec3,
    pub collider: Option<Collider>,
    /// Asleep, the group of bodies it fell asleep with (woken together).
    pub(crate) asleep: Option<u32>,
    /// How long it has stayed still awake (s).
    pub(crate) still: f64,
}

impl Body {
    fn with(position: DVec3, rotation: DQuat, inv_mass: f64, inv_inertia: DVec3) -> Body {
        Body {
            position,
            rotation,
            velocity: DVec3::ZERO,
            angular_velocity: DVec3::ZERO,
            collider: None,
            inv_mass,
            inv_inertia,
            prev_position: position,
            prev_rotation: rotation,
            force: DVec3::ZERO,
            torque: DVec3::ZERO,
            asleep: None,
            still: 0.0,
        }
    }

    /// A body nothing moves. Give it a velocity or angular velocity to move it yourself
    /// (kinematic): it pushes and turns with them, and is not pushed back.
    pub fn fixed(position: DVec3, rotation: DQuat) -> Body {
        Body::with(position, rotation.normalize(), 0.0, DVec3::ZERO)
    }

    /// A rigid body with the given mass (kg) and principal moments of inertia (kg·m²).
    pub fn dynamic(
        position: DVec3,
        rotation: DQuat,
        mass: f64,
        inertia: DVec3,
    ) -> Result<Body, Error> {
        positive(mass, "mass")?;
        positive(inertia.min_element(), "inertia")?;
        finite(inertia, "inertia")?;
        Ok(Body::with(
            position,
            rotation.normalize(),
            1.0 / mass,
            inertia.recip(),
        ))
    }

    /// A mass point: translates, never turns. The node of a soft body.
    pub fn particle(position: DVec3, mass: f64) -> Result<Body, Error> {
        positive(mass, "mass")?;
        Ok(Body::with(
            position,
            DQuat::IDENTITY,
            1.0 / mass,
            DVec3::ZERO,
        ))
    }

    /// A rigid body of uniform density (kg/m³) filling its collider, with the collider placed at
    /// `position` and `rotation` in the world. The body's own frame is the principal axes, so the
    /// collider is offset inside it when the shape is not symmetric.
    pub fn solid(
        position: DVec3,
        rotation: DQuat,
        collider: Collider,
        density: f64,
    ) -> Result<Body, Error> {
        positive(density, "density")?;
        collider.shape.validate()?;
        let (mass, centre, moments, frame) = collider.shape.mass_properties(density);
        let rotation = rotation.normalize();
        let mut body = Body::dynamic(
            position + rotation * centre,
            rotation * frame,
            mass,
            moments,
        )?;
        let inverse = frame.inverse();
        body.collider = Some(Collider {
            offset: inverse * -centre,
            rotation: inverse,
            ..collider
        });
        Ok(body)
    }

    pub fn with_collider(mut self, collider: Collider) -> Body {
        self.collider = Some(collider);
        self
    }

    pub fn with_velocity(mut self, velocity: DVec3) -> Body {
        self.velocity = velocity;
        self
    }

    pub fn mass(&self) -> f64 {
        if self.inv_mass > 0.0 {
            1.0 / self.inv_mass
        } else {
            f64::INFINITY
        }
    }

    /// Principal moments of inertia, kg·m²; infinite about axes the body cannot turn.
    pub fn inertia(&self) -> DVec3 {
        DVec3::select(
            self.inv_inertia.cmpgt(DVec3::ZERO),
            self.inv_inertia.recip(),
            DVec3::INFINITY,
        )
    }

    /// Kinetic energy of translation and rotation, J.
    pub fn kinetic_energy(&self) -> f64 {
        if self.inv_mass <= 0.0 {
            return 0.0;
        }
        let w = self.rotation.inverse() * self.angular_velocity;
        let turning = DVec3::select(
            self.inv_inertia.cmpgt(DVec3::ZERO),
            w * w / self.inv_inertia,
            DVec3::ZERO,
        );
        0.5 * (self.velocity.length_squared() / self.inv_mass + turning.element_sum())
    }

    pub fn is_dynamic(&self) -> bool {
        self.inv_mass > 0.0
    }

    /// Whether it is asleep: a body that moves, at rest with what it rests on, not solved until
    /// something wakes it (`Settings::sleep`).
    pub fn is_asleep(&self) -> bool {
        self.asleep.is_some()
    }

    /// Whether the solver moves it this step: a body that moves and is awake.
    pub(crate) fn moves(&self) -> bool {
        self.is_dynamic() && self.asleep.is_none()
    }

    /// Whether it stirs what it meets: it moves, or nothing moves it but it is given a speed (a
    /// kinematic body).
    pub(crate) fn stirs(&self) -> bool {
        self.moves()
            || !self.is_dynamic()
                && (self.velocity != DVec3::ZERO || self.angular_velocity != DVec3::ZERO)
    }

    /// World position of a point given in the body's frame.
    pub fn world_point(&self, local: DVec3) -> DVec3 {
        // Soft-body beams anchor at node centres; skip the rotation for them.
        if local == DVec3::ZERO {
            return self.position;
        }
        self.position + self.rotation * local
    }

    /// Body-frame position of a world point.
    pub fn local_point(&self, world: DVec3) -> DVec3 {
        self.rotation.inverse() * (world - self.position)
    }

    /// Velocity of the material point at `world`.
    pub fn point_velocity(&self, world: DVec3) -> DVec3 {
        self.velocity + self.angular_velocity.cross(world - self.position)
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        finite(self.position, "position")?;
        finite(self.velocity, "velocity")?;
        finite(self.angular_velocity, "angular velocity")?;
        if !self.rotation.is_finite() || (self.rotation.length() - 1.0).abs() > 1e-3 {
            return Err(Error::NotFinite("rotation"));
        }
        if let Some(c) = &self.collider {
            c.shape.validate()?;
            finite(c.offset, "collider offset")?;
        }
        Ok(())
    }

    /// World-space inverse inertia applied to `v`.
    pub(crate) fn inv_inertia_mul(&self, v: DVec3) -> DVec3 {
        inv_inertia_mul(self.rotation, self.inv_inertia, v)
    }

    /// The generalised inverse mass for a push along unit `n` at offset `r` from the centre of
    /// mass, and the turn a unit push there gives (inverse inertia times r × n): a push of size
    /// λ moves the body by λ·n/m and turns it by λ times that, so the solver works it out once.
    pub(crate) fn lever(&self, r: DVec3, n: DVec3) -> (f64, DVec3) {
        // Particles, the bulk of a soft body, cannot turn: skip the inertia work.
        if self.inv_inertia == DVec3::ZERO {
            return (self.inv_mass, DVec3::ZERO);
        }
        let rn = r.cross(n);
        let turn = self.inv_inertia_mul(rn);
        (self.inv_mass + rn.dot(turn), turn)
    }

    /// The generalised inverse mass for a turn about unit `n`, and the turn a unit angular push
    /// gives.
    pub(crate) fn twist(&self, n: DVec3) -> (f64, DVec3) {
        let turn = self.inv_inertia_mul(n);
        (n.dot(turn), turn)
    }

    /// Moves the body by a positional impulse `p` (kg·m) that turns it by `turn` (from `lever`,
    /// scaled). Bodies that cannot move are never touched, so a bad number elsewhere cannot
    /// reach them.
    pub(crate) fn shove(&mut self, p: DVec3, turn: DVec3) {
        if self.inv_mass > 0.0 {
            self.position += p * self.inv_mass;
        }
        self.turn(turn);
    }

    /// Marks part of a shove as a push out of a found overlap, not motion: the pose the substep
    /// began at moves and turns with it, so the velocity the substep's move gives leaves it out.
    /// Turning the start pose the same way, rather than taking the turn's rotation vector off at
    /// the end, keeps that exact for large turns: turns about different axes do not add, and a
    /// plate pushed half a turn off two corners kept their difference as a spin of 280 rad/s,
    /// which the friction at those corners then made a drift of 49 m/s along the wall.
    pub(crate) fn pushed_off(&mut self, p: DVec3, turn: DVec3) {
        if self.inv_mass > 0.0 {
            self.prev_position += p * self.inv_mass;
        }
        if self.inv_inertia != DVec3::ZERO {
            self.prev_rotation = turned(self.prev_rotation, turn);
        }
    }

    /// Turns the body by a positional angular impulse (its rotation vector after inverse inertia).
    /// A body that cannot turn (a particle, or one nothing moves) ignores it.
    pub(crate) fn turn(&mut self, phi: DVec3) {
        if self.inv_inertia != DVec3::ZERO {
            self.rotation = turned(self.rotation, phi);
        }
    }

    /// Changes velocity by an impulse `p` (N·s) at offset `r`.
    pub(crate) fn impulse(&mut self, p: DVec3, r: DVec3) {
        self.kick(p, self.inv_inertia_mul(r.cross(p)));
    }

    /// Changes velocity by an impulse `p` (N·s) that changes the angular velocity by `spin`
    /// (from `lever` or `twist`, scaled).
    pub(crate) fn kick(&mut self, p: DVec3, spin: DVec3) {
        if self.inv_mass > 0.0 {
            self.velocity += p * self.inv_mass;
        }
        if self.inv_inertia != DVec3::ZERO {
            self.angular_velocity += spin;
        }
    }

    /// Its collider's core in the world, and how far its surface stands round that core: a
    /// sphere's centre, a capsule's two ends (each rounded by the radius), a hull's corners
    /// (rounded by nothing). None without a collider.
    pub fn collider_points(&self) -> Option<(Vec<DVec3>, f64)> {
        let (c, pos, rot) = self.collider_pose()?;
        let place = |p: DVec3| pos + rot * p;
        Some(match &c.shape {
            Shape::Sphere { radius } => (vec![pos], *radius),
            Shape::Capsule {
                half_height,
                radius,
            } => (
                vec![
                    place(DVec3::Y * *half_height),
                    place(DVec3::NEG_Y * *half_height),
                ],
                *radius,
            ),
            Shape::Hull(h) => (h.points().iter().map(|p| place(*p)).collect(), 0.0),
        })
    }

    /// The body's collider pose in the world.
    pub(crate) fn collider_pose(&self) -> Option<(&Collider, DVec3, DQuat)> {
        let c = self.collider.as_ref()?;
        Some((
            c,
            self.position + self.rotation * c.offset,
            self.rotation * c.rotation,
        ))
    }
}

/// Inverse inertia (principal moments `inv_inertia` in the frame `rot`) applied to world `v`.
pub(crate) fn inv_inertia_mul(rot: DQuat, inv_inertia: DVec3, v: DVec3) -> DVec3 {
    if inv_inertia == DVec3::ZERO {
        return DVec3::ZERO;
    }
    rot * ((rot.inverse() * v) * inv_inertia)
}

/// `rot` turned by the rotation vector `phi`, exactly: a large correction (a stiff drive pulling
/// a limb a whole radian) is undone exactly by the opposite one.
pub(crate) fn turned(rot: DQuat, phi: DVec3) -> DQuat {
    if phi == DVec3::ZERO {
        return rot;
    }
    let half = phi * 0.5;
    let t2 = half.length_squared();
    let turn = if t2 < SERIES_BELOW {
        // The series of sin(t)/t and cos(t), to rounding for these small angles: what nearly
        // every substep's push is, without the library's sin and cos.
        let sinc = 1.0 - t2 / 6.0 * (1.0 - t2 / 20.0);
        let cos = 1.0 - t2 / 2.0 * (1.0 - t2 / 12.0 * (1.0 - t2 / 30.0));
        let v = half * sinc;
        DQuat::from_xyzw(v.x, v.y, v.z, cos)
    } else {
        DQuat::from_scaled_axis(phi)
    };
    (turn * rot).normalize()
}

/// Half angles (squared, rad²) below which `turned` takes sin and cos from their series: under
/// 0.01 rad the first terms left out are below a part in 10¹⁵.
const SERIES_BELOW: f64 = 1e-4;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seq::Seq;

    #[test]
    fn a_turn_is_exact_and_undone_by_the_opposite_turn_small_or_large() {
        let apart = |a: DQuat, b: DQuat| (a - b).length().min((a + b).length());
        let mut seq = Seq(11);
        for case in 0..400 {
            let rot = seq.turn();
            // From far below what a substep turns to most of a turn, across the series' limit.
            let phi = seq.dir() * 10f64.powf(seq.range(-12.0, 0.45));
            let there = turned(rot, phi);
            assert!((there.length() - 1.0).abs() < 1e-15, "case {case}");
            assert!(
                apart(there, DQuat::from_scaled_axis(phi) * rot) < 1e-14,
                "case {case}: {phi}"
            );
            assert!(
                apart(turned(there, -phi), rot) < 1e-14,
                "case {case}: {phi}"
            );
        }
        let rot = seq.turn();
        assert_eq!(turned(rot, DVec3::ZERO), rot);
    }

    #[test]
    fn surfaces_that_give_are_springs_in_series_and_a_spring_that_is_none_is_hard() {
        let give = |stiffness, damping| Some(Give { stiffness, damping });
        assert_eq!(Give::between(None, None), None);
        assert_eq!(
            Give::between(give(300.0, 6.0), give(600.0, 3.0)),
            give(200.0, 2.0)
        );
        // One hard surface: the other's spring alone, either way round; a damper never pushes.
        assert_eq!(Give::between(give(300.0, 6.0), None), give(300.0, 6.0));
        assert_eq!(Give::between(None, give(300.0, -6.0)), give(300.0, 0.0));
        assert_eq!(
            Give::between(give(300.0, -1.0), give(300.0, 4.0)),
            give(150.0, 0.0)
        );
        for bad in [
            give(0.0, 1.0),
            give(-5.0, 1.0),
            give(f64::NAN, 1.0),
            give(f64::INFINITY, 1.0),
            give(5.0, f64::NAN),
        ] {
            assert_eq!(Give::between(bad, None), None, "{bad:?}");
            assert_eq!(
                Give::between(bad, give(300.0, 6.0)),
                give(300.0, 6.0),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn touching_materials_share_friction_and_take_the_livelier_bounce() {
        let (ice, rubber) = (
            Material::new(0.04, 0.01, 0.1),
            Material::new(1.0, 0.64, 0.7),
        );
        for (a, b) in [(ice, rubber), (rubber, ice)] {
            let both = a.combine(b);
            assert!((both.static_friction - 0.2).abs() < 1e-12);
            assert!((both.dynamic_friction - 0.08).abs() < 1e-12);
            assert_eq!(both.restitution, 0.7);
        }
        // Numbers no surface has: friction below nothing is none, bounce stays within 0 to 1.
        let odd = Material::new(-1.0, -4.0, 7.0).combine(Material::new(-1.0, 2.0, -3.0));
        assert_eq!(odd, Material::new(0.0, 0.0, 1.0));
        assert_eq!(
            Material::new(0.5, 0.5, -2.0)
                .combine(Material::new(0.5, 0.5, -1.0))
                .restitution,
            0.0
        );
    }
}
