//! A crash: the skier's body as a ragdoll in the `xpbd` solver, tumbling
//! down the same ground the skiing runs on, striking the same trees. It is
//! built at the moment of the crash where the skier is, moving as they
//! were, and it lives until it lies still; then the skier gets up there.

use crate::body::{self, Body, Limb, Stance};
use crate::chunks::Patch;
use crate::world::Terrain;
use glam::{Quat, Vec3};
use ::world::terrain::Ground as _;
use xpbd::{Collider, DQuat, DVec3, Filter, Material, Settings, Shape, Sim, Statics};

/// The solver's substeps for each of the game's steps (120 a second): contacts are found
/// once a step and solved this many times.
/// Dragging hands and heels (S in a fall) grips this many times as hard as
/// a body that has dug in by itself.
const ARREST: f64 = 2.0;
const SUBSTEPS: u32 = 6;
/// It gets up after this long whatever it is doing, s.
const LONGEST: f32 = 6.0;

/// The mountain as the solver wants it: the ground as it is drawn (the
/// triangles of `patch`), so a fallen body lies on the snow that is seen.
struct Field<'a> {
    terrain: Terrain,
    /// None: every question goes to the height function itself (how it was before the
    /// patch; kept to measure against).
    patch: Option<&'a Patch>,
}

impl Field<'_> {
    fn ground(&self, x: f64, z: f64) -> (f32, Vec3) {
        let (x, z) = (x as f32, z as f32);
        let Some(patch) = self.patch else {
            return (self.terrain.height(x, z), self.terrain.normal(x, z));
        };
        patch.ground(&self.terrain, x, z)
    }
}

impl xpbd::Terrain for Field<'_> {
    fn height(&self, at: DVec3) -> f64 {
        let (x, z) = (at.x, at.z);
        f64::from(self.ground(x, z).0)
    }
    fn material(&self, _at: DVec3) -> Material {
        Material::new(0.7, 0.6, 0.0)
    }
    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        let (x, z) = (at.x, at.z);
        let (h, n) = self.ground(x, z);
        (f64::from(h), n.as_dvec3())
    }
}

/// How far round the body the ground is kept, and how near its edge the body may come
/// before it is kept afresh round where the body is, m.
const REACH: f32 = 60.0;
const MARGIN: f32 = 12.0;

pub struct Ragdoll {
    sim: Sim,
    body: Body,
    trees: Statics<(i32, i32)>,
    patch: Patch,
    /// Whether the ground is asked of the patch (always, but for the measuring trial).
    pub patched: bool,
    /// The fastest any part moved after the last step, m/s.
    fastest: f64,
    /// Seconds since the crash, and for how long it has lain still.
    pub age: f32,
    still: f32,
    steps: u32,
}

impl Ragdoll {
    /// The body standing on the snow at `feet`, facing `forward`, every
    /// part of it moving at `velocity`, and already let go.
    pub fn new(t: &Terrain, feet: Vec3, forward: Vec3, velocity: Vec3) -> Result<Ragdoll, String> {
        let text = |e: xpbd::Error| e.to_string();
        // No part of a body turns faster than a few turns a second, or falls faster than a
        // body falls: bounds on what a bad contact can do.
        let mut sim = Sim::new(Settings {
            substeps: SUBSTEPS,
            max_speed: 90.0,
            max_angular_speed: 30.0,
            ..Settings::default()
        });
        let ground = crate::chunks::drawn_height(t, feet.x, feet.z);
        let at = Vec3::new(feet.x, feet.y.max(ground) + 0.02, feet.z).as_dvec3();
        let forward = Vec3::new(forward.x, 0.0, forward.z)
            .normalize_or(Vec3::NEG_Z)
            .as_dvec3();
        let stance = Stance::default();
        let mut body = Body::build(&mut sim, at, DVec3::Y, forward, &stance).map_err(text)?;
        // The feet are stopped short and the body goes on over them.
        let over = forward.cross(DVec3::Y) * -1.2;
        for id in body.parts {
            if let Some(b) = sim.body_mut(id) {
                let lever = b.position - at;
                b.velocity = velocity.as_dvec3() + over.cross(lever);
                b.angular_velocity = over;
            }
        }
        body.throw(&mut sim).map_err(text)?;
        Ok(Ragdoll {
            sim,
            body,
            trees: Statics::default(),
            patch: Patch::round(feet.x, feet.z, REACH),
            patched: true,
            fastest: f64::from(velocity.length()) + 4.0,
            age: 0.0,
            still: 0.0,
            steps: 0,
        })
    }

    /// Trunks near the body stand in the solver; those left behind are taken out.
    fn stand_trees(&mut self, t: &Terrain) -> Result<(), String> {
        let (at, _) = self.pelvis();
        let cell = crate::world::TREE_CELL;
        let (ci, cj) = ((at.x / cell).floor() as i32, (at.z / cell).floor() as i32);
        let near = (cj - 3..=cj + 3).flat_map(|j| (ci - 3..=ci + 3).map(move |i| (i, j)));
        // Not where the body is: a trunk stands in the solver once the body is clear of it (the
        // solver throws what is set down inside another body), and is asked for again until then.
        let clear = !self.sim.overlapping(&self.body.parts);
        let added = self
            .trees
            .keep(&mut self.sim, near, |(i, j)| {
                Ok(t.tree(i, j).map(|tree| {
                    let trunk = Shape::Capsule {
                        half_height: 2.0,
                        radius: f64::from(tree.trunk()).max(0.05),
                    };
                    xpbd::Body::fixed((tree.pos + Vec3::Y * 1.6).as_dvec3(), DQuat::IDENTITY)
                        .with_collider(
                            Collider::new(trunk, Material::new(0.8, 0.7, 0.0))
                                .with_filter(Filter::ALL),
                        )
                }))
            })
            .map_err(|e| e.to_string())?;
        for (key, id) in added {
            if clear && self.sim.overlap(&[id], &self.body.parts) {
                self.trees.remove(&mut self.sim, key);
            }
        }
        Ok(())
    }

    /// One of the game's steps. `arrest`: the skier drags hands and heels to
    /// stop the slide (S held): the body digs in at once.
    pub fn step(&mut self, t: &Terrain, dt: f32, arrest: bool) -> Result<(), String> {
        if self.steps.is_multiple_of(20) {
            self.stand_trees(t)?;
        }
        self.steps += 1;
        let (at, _) = self.pelvis();
        if self.patched && self.patch.inside(at.x, at.z) < MARGIN {
            self.patch.centre_on(at.x, at.z);
        }
        let field = Field {
            terrain: *t,
            patch: self.patched.then_some(&self.patch),
        };
        // After a second of sliding the body digs in (on the snow, not in the air).
        let low = field.ground(f64::from(at.x), f64::from(at.z)).0 + 0.7 > at.y;
        let dig = if low {
            f64::from(((self.age - 0.8) / 1.6).clamp(0.0, 1.0)).max(if arrest {
                ARREST
            } else {
                0.0
            })
        } else {
            0.0
        };
        if dig > 0.0 {
            for i in [body::PELVIS, body::TORSO] {
                if let Some((id, b)) = self
                    .body
                    .parts
                    .get(i)
                    .and_then(|id| Some((*id, self.sim.body(*id)?)))
                {
                    let (v, at) = (b.velocity, b.position);
                    self.sim
                        .apply_force(id, -v * 180.0 * dig, at)
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        self.sim
            .step(f64::from(dt), Some(&field))
            .map_err(|e| e.to_string())?;
        // A heightfield meets a cliff's face late: a body flung into one is
        // then deep inside it and the solver throws it out. No part of a
        // falling body gains more than a few metres a second in one step by
        // any honest means, so none is let.
        let limit = self.fastest + 2.5;
        let mut fastest = 0f64;
        for id in self.body.parts {
            if let Some(b) = self.sim.body_mut(id) {
                let speed = b.velocity.length();
                if speed > limit {
                    b.velocity *= limit / speed;
                }
                fastest = fastest.max(b.velocity.length());
            }
        }
        self.fastest = fastest;
        self.body.check(&self.sim);
        self.age += dt;
        let (_, v) = self.pelvis();
        self.still = if v.length() < 0.4 {
            self.still + dt
        } else {
            0.0
        };
        Ok(())
    }

    /// Whether it has come to rest (or lain long enough) and the skier may get up.
    pub fn at_rest(&self) -> bool {
        self.still > 0.5 || self.age > LONGEST
    }

    /// Where the pelvis is and how it moves.
    pub fn pelvis(&self) -> (Vec3, Vec3) {
        self.body
            .part(&self.sim, body::PELVIS)
            .map_or((Vec3::ZERO, Vec3::ZERO), |b| {
                (b.position.as_vec3(), b.velocity.as_vec3())
            })
    }

    /// The eyes in the world, and the head's turn (its own frame: x left, y up, z ahead).
    pub fn eyes(&self) -> (Vec3, Quat) {
        self.body
            .part(&self.sim, body::HEAD)
            .map_or((Vec3::ZERO, Quat::IDENTITY), |b| {
                // The head body's frame is the shared skeleton's (x right, z behind): half a
                // turn about its up makes it the body's own.
                let turn = b.rotation * DQuat::from_rotation_y(std::f64::consts::PI);
                let eye = b.position + turn * body::EYES;
                (eye.as_vec3(), turn.as_quat())
            })
    }

    pub fn limbs(&self) -> impl Iterator<Item = Limb> {
        self.body.limbs(&self.sim)
    }

    /// Ski `i`'s middle, its up and the way it points.
    pub fn ski(&self, i: usize) -> Option<(Vec3, Vec3, Vec3)> {
        let b = self.body.part(&self.sim, body::SKI + i)?;
        Some((
            b.position.as_vec3(),
            (b.rotation * DVec3::Y).as_vec3(),
            (b.rotation * DVec3::Z).as_vec3(),
        ))
    }

    /// The energy of the body's motion and height, J.
    #[cfg(test)]
    pub fn energy(&self) -> f64 {
        self.body.energy(&self.sim)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place to fall: the top of a face a skier can run in world `seed`
    /// (`route::Slope`, found without the search for a start).
    fn slope(seed: u32) -> Result<(Terrain, Vec3), String> {
        let t = Terrain::new(seed);
        let slope = crate::route::Slope::of(&t, false).ok_or(format!("no face in world {seed}"))?;
        Ok((t, slope.top))
    }

    /// A skier who falls at a tree (it is what felled them) is not set down
    /// inside its trunk: the trunk joins the solver once the body is clear of
    /// it. The solver throws what is set down inside another body.
    #[test]
    fn a_fall_at_a_tree_does_not_begin_inside_its_trunk() -> Result<(), String> {
        let t = Terrain::new(4);
        // the nearest such tree to the middle, ring by ring of forest cells
        let tree = (0..400)
            .flat_map(|r: i32| {
                (-r..=r)
                    .flat_map(move |i| (-r..=r).map(move |j| (i, j)))
                    .filter(move |(i, j)| i.abs().max(j.abs()) == r)
            })
            .filter_map(|(i, j)| t.tree(i, j))
            .find(|tree| tree.trunk() > 0.1)
            .ok_or("no tree")?;
        let mut r = Ragdoll::new(&t, tree.pos, Vec3::NEG_Z, Vec3::ZERO)?;
        r.stand_trees(&t)?;
        assert!(
            !r.sim.overlapping(&r.body.parts),
            "the body begins inside the trunk"
        );
        Ok(())
    }

    /// Over three worlds a body thrown down the mountain at 15 m/s comes to
    /// rest, never gains energy on the way, its eyes are never under the
    /// ground, and the view from them is always over the snow as drawn.
    #[test]
    fn a_fall_comes_to_rest_above_the_snow() -> Result<(), String> {
        for seed in [1, 7, 42] {
            let (t, at) = slope(seed)?;
            let n = t.normal(at.x, at.z);
            let down = Vec3::new(n.x, 0.0, n.z).normalize_or(Vec3::Z);
            let mut r = Ragdoll::new(&t, at, down, down * 15.0)?;
            let mut least = f64::MAX;
            let mut worst = 0f64;
            let mut k = 0;
            while !r.at_rest() {
                r.step(&t, 1.0 / 120.0, false)?;
                let (eye, _) = r.eyes();
                // The head itself stays out of the ground the fall runs on; the view is then
                // kept a hand over the snow as it is drawn, which never moves it far.
                let over = eye.y - crate::chunks::drawn_height(&t, eye.x, eye.z);
                let seen =
                    crate::person::eye_above(&|x, z| crate::chunks::drawn_height(&t, x, z), eye);
                let drawn = crate::chunks::drawn_height(&t, seen.x, seen.z);
                if over < 0.0 || seen.y < drawn + 0.2 || seen.y - eye.y > 0.6 {
                    return Err(format!(
                        "world {seed}: the eyes are {over:.2} m over the ground, the view {:.2} m over the snow, lifted {:.2} m",
                        seen.y - drawn,
                        seen.y - eye.y
                    ));
                }
                // (Checked from a quarter of a second in, once the stance has let go.)
                if k > 30 {
                    let e = r.energy();
                    worst = worst.max(e - least);
                    least = least.min(e);
                }
                k += 1;
            }
            let (p, _) = r.pelvis();
            if !p.is_finite() || p.distance(at) > 600.0 {
                return Err(format!("world {seed}: it ended at {p}"));
            }
            // (Its muscles curling it up and the solver's own drift add a little: tens of joules
            // to a body with ten thousand. Hundreds would be the solver throwing it.)
            if worst > 400.0 {
                return Err(format!("world {seed}: the fall gained {worst:.0} J"));
            }
        }
        Ok(())
    }

    /// The head is drawn the way the head body is turned, not the way the trunk points: a head
    /// tilted on its neck over an upright trunk is drawn tilted.
    #[test]
    fn a_tilted_head_is_drawn_tilted() -> Result<(), String> {
        let (t, at) = slope(42)?;
        let mut r = Ragdoll::new(&t, at, Vec3::NEG_Z, Vec3::ZERO)?;
        let head = r.body.parts.get(body::HEAD).copied().ok_or("no head")?;
        let tilt = DQuat::from_rotation_x(0.6);
        let b = r.sim.body_mut(head).ok_or("no head body")?;
        b.rotation = (tilt * b.rotation).normalize();
        let up = (b.rotation * DVec3::Y).as_vec3();
        let (_, drawn) = crate::person::fallen(&r, true)
            .head
            .ok_or("no head drawn")?;
        let off = drawn.angle_between(up);
        if off > 0.01 {
            return Err(format!("the head is drawn {off:.2} rad off its body's up"));
        }
        Ok(())
    }
}
