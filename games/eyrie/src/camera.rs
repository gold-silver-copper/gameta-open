//! The chase camera: behind and a little above, aimed close to the flight
//! path so the sky stays in view. The offset (not the position) is smoothed,
//! so it never falls back at 90 m/s; it rolls part of the bird's bank, widens
//! with speed, and never goes through the ground.

use crate::flight::Bird;
use crate::world::World;
use glam::{Vec3, vec3};

/// How high the camera sits for each metre behind the bird.
const BOOM_RISE: f32 = 0.3;
/// How far below the flight path the camera aims, radians (5 degrees).
const TILT: f32 = 0.087;

/// The chase camera: behind and a little above, the offset (not the
/// position) smoothed, so it never falls back at 90 m/s; rolls part of the
/// bird's bank; widens with speed; never goes through the ground.
pub struct Chase {
    pub pos: Vec3,
    offset: Vec3,
    look: Vec3,
    pub roll: f32,
    pub fov: f32,
    t: f32,
    up_hint: Vec3,
    /// A jolt from a hit, decaying.
    jolt: f32,
    /// Heading held while locked in a fall, so the view does not spin.
    held_dir: Vec3,
}

impl Chase {
    pub fn new(bird: &Bird) -> Chase {
        let d = bird.path();
        let offset =
            d * -(1.8 + bird.sp.span * 3.2) + Vec3::Y * ((1.8 + bird.sp.span * 3.2) * BOOM_RISE);
        Chase {
            pos: bird.pos + offset,
            offset,
            look: bird.pos + d * 20.0,
            roll: 0.0,
            fov: 74.0,
            t: 0.0,
            up_hint: Vec3::Y,
            jolt: 0.0,
            held_dir: vec3(d.x, 0.0, d.z),
        }
    }

    /// A hit lands: the view jolts and settles.
    pub fn kick(&mut self, amount: f32) {
        self.jolt = self.jolt.max(amount);
    }

    /// Follows the bird, keeping `look_at` (a target, or a point behind you
    /// for a look back) in view beyond the bird.
    pub fn follow_look(
        &mut self,
        world: &World,
        bird: &Bird,
        pos: Vec3,
        look_at: Option<Vec3>,
        dt: f32,
    ) {
        self.t += dt;
        let speed = bird.tele.airspeed.max(bird.vel.length() * 0.5);
        let path = if bird.perched {
            bird.fwd()
        } else {
            (bird.path() * 0.7 + bird.fwd() * 0.3).normalize_or_zero()
        };
        // Closer when tucked: a teardrop is a third of the spread bird's size.
        let behind =
            (1.8 + bird.sp.span * 3.2 + (speed * 0.03).min(2.5)) * (1.0 - 0.45 * bird.tuck);
        let path = if bird.grip.is_some() {
            // Locked and falling: hold a steady heading, tilted down at the pair.
            let held = self.held_dir;
            let f = if vec3(held.x, 0.0, held.z).length() > 1e-3 {
                held
            } else {
                vec3(0.0, 0.0, -1.0)
            };
            (f.normalize_or_zero() * 0.86 + Vec3::Y * -0.5).normalize_or_zero()
        } else {
            let h = vec3(path.x, 0.0, path.z);
            if h.length() > 0.2 {
                self.held_dir = h;
            }
            path
        };
        let dir = match look_at {
            Some(t) if (t - pos).length() > 1.0 => (t - pos).normalize_or_zero(),
            _ => path,
        };
        let lift = behind * BOOM_RISE;
        // Diving steeply, "above" is the bird's back, not the sky: sit there,
        // so a stoop shows the teardrop's planform rather than its tail.
        let steep = dir.y.abs().powi(2);
        let up_ref = (Vec3::Y * (1.0 - steep) + bird.body_up() * steep).normalize_or_zero();
        self.up_hint = up_ref;
        let want = dir * -behind + up_ref * lift;
        let k = 1.0 - (-dt * 6.0).exp();
        self.offset = self.offset + (want - self.offset) * k;
        // Keep the boom length steady while it swings.
        let len = self.offset.length().max(1e-3);
        let boom = behind.hypot(lift);
        self.offset *= (len + (boom - len) * k) / len;
        let mut p = pos + self.offset;
        // Shake from the flight: buffeting grows with dynamic pressure.
        self.jolt = (self.jolt - dt * 2.5).max(0.0);
        let buffet = self.jolt * 0.35
            + ((speed - 30.0) / 60.0).clamp(0.0, 1.0).powi(2) * 0.12
            + bird
                .tele
                .panels
                .iter()
                .map(|q| q.stalled)
                .fold(0.0, f32::max)
                * 0.05;
        p += vec3(
            (self.t * 37.0).sin(),
            (self.t * 43.0).cos(),
            (self.t * 29.0).sin(),
        ) * buffet;
        let ground = world.surface(p.x, p.z) + 1.5;
        if p.y < ground {
            p.y = ground;
        }
        self.pos = p;
        let target = match look_at {
            Some(t) => t,
            None => {
                // Aim just under the flight path. The boom's rise, not the aim,
                // puts the bird low in frame, so the horizon and the sky stay
                // on screen and a rival above you is in view.
                p + (dir * TILT.cos() - self.up_hint * TILT.sin()) * 30.0
            }
        };
        self.look = self.look + (target - self.look) * (1.0 - (-dt * 9.0).exp());
        let roll_want = (bird.bank() * 0.35).clamp(-0.6, 0.6);
        self.roll += (roll_want - self.roll) * (1.0 - (-dt * 4.0).exp());
        let fov_want = 74.0 + ((speed - 15.0) * 0.3).clamp(0.0, 20.0);
        self.fov += (fov_want - self.fov) * (1.0 - (-dt * 3.0).exp());
    }

    /// Where it looks from, banked with the bird (the shared eye).
    pub fn eye(&self) -> view::Eye {
        let fwd = (self.look - self.pos).normalize_or_zero();
        let up = if fwd.y.abs() > 0.9 {
            self.up_hint
        } else {
            Vec3::Y
        };
        let e = view::Eye::facing(self.pos, fwd, up);
        view::Eye {
            roll: e.roll + self.roll,
            ..e
        }
    }

    /// The chase's picture (`fov` is degrees, as the chase keeps it).
    pub fn cam(&self) -> Cam {
        Cam::from_eye(self.eye(), self.fov.to_radians())
    }
}

/// What the world is drawn from: a position, a right-handed basis (`fwd`
/// ahead, `up`, `right` = `fwd` x `up`) and `fov`, the horizontal angle in
/// radians. The shared [`view::Eye`] says where a camera looks; this adds
/// the angle the picture spans, which the drawing and the HUD's markers
/// project with.
#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub pos: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub fwd: Vec3,
    pub fov: f32,
}

/// The nearest a point may be ahead of the camera and still land on the
/// picture, metres.
const NEAR: f32 = 0.04;

impl Cam {
    /// A camera at `pos` looking along `fwd`, rolled so `up` is up as far
    /// as it can be: neither need be exact, they are made perpendicular.
    pub fn from_axes(pos: Vec3, fwd: Vec3, up: Vec3, fov_degrees: f32) -> Cam {
        let fwd = fwd.normalize_or_zero();
        let right = fwd.cross(up).normalize_or_zero();
        Cam {
            pos,
            right,
            up: right.cross(fwd),
            fwd,
            fov: fov_degrees.to_radians(),
        }
    }

    /// The camera for `eye`, `fov_radians` wide: the one place the shared
    /// eye becomes the drawing's camera.
    pub fn from_eye(eye: view::Eye, fov_radians: f32) -> Cam {
        let (fwd, up) = (eye.forward(), eye.up());
        Cam {
            pos: eye.pos,
            right: fwd.cross(up).normalize_or(eye.right()),
            up,
            fwd,
            fov: fov_radians,
        }
    }

    /// Where a world position lands on a `width` x `height` picture:
    /// (x, y, distance), or None if it is behind the camera. For HUD markers.
    pub fn project_point(&self, p: Vec3, width: usize, height: usize) -> Option<(f32, f32, f32)> {
        let d = p - self.pos;
        let z = d.dot(self.fwd);
        if z < NEAR {
            return None;
        }
        let focal = (width as f32 / 2.0) / (self.fov / 2.0).tan();
        Some((
            width as f32 / 2.0 + d.dot(self.right) / z * focal,
            height as f32 / 2.0 - d.dot(self.up) / z * focal,
            z,
        ))
    }
}
