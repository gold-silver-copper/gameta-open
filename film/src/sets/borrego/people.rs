//! People: a rider's figure blended over the bones of its ragdoll, and the player on foot, a
//! figure in the same gear walking where the player goes.
//!
//! The walker's legs follow its real motion: each foot stays planted where it landed while the
//! body passes over it, then swings to land ahead, so steps lengthen and quicken with speed and
//! stop when the player stops. The knees come from the hip and the planted foot (the same
//! two-bone rule the ragdoll is built with), the arms swing against the legs, and the trunk
//! leans into the speed.

use crate::sets::borrego::look::{Poses, lay_out};
use crate::sets::borrego::render::{Bent, BentVertex, Vertex};
use glam::{DVec3, Vec3};
use seed::num::{angle_delta, smoothstep};
use std::sync::Arc;
use vehicles::body::Frame;
use vehicles::body::{BONES, Bone, Skeleton, two_bone};
use vehicles::look::person::{self, Figure};
use vehicles::look::{self as draw, Dual, Mesh, Weight};
use xpbd::BodyId;

/// A figure moved by bodies: each bone a body and where the rest pose sits in its frame.
#[derive(Clone, Debug)]
pub struct Blend {
    pub bones: Vec<(BodyId, Frame)>,
    pub mesh: Mesh,
    pub weights: Vec<Weight>,
    /// What the GPU knows it by, and its vertices at rest for the GPU, made when first wanted.
    id: u64,
    rest_vertices: std::sync::OnceLock<Arc<[BentVertex]>>,
}

impl Blend {
    pub fn new(bones: Vec<(BodyId, Frame)>, mesh: Mesh, weights: Vec<Weight>) -> Blend {
        Blend {
            bones,
            mesh,
            weights,
            id: crate::sets::borrego::look::next_id(),
            rest_vertices: std::sync::OnceLock::new(),
        }
    }

    /// Bent on the GPU with its bones at `poses`: each bone's move as a dual quaternion. None if
    /// a bone is gone.
    pub fn bent(&self, poses: &Poses) -> Option<Bent> {
        let mut moves = Vec::with_capacity(self.bones.len() * 2);
        for (body, place) in &self.bones {
            let p = poses.get(*body)?;
            let pose = Frame {
                at: p.pos,
                turn: p.rot,
            };
            let d = Dual::new(&pose.after(place));
            moves.push(d.real.to_array());
            moves.push(d.dual.to_array());
        }
        let bones = self.bones.len() as u32;
        let rest = self.rest_vertices.get_or_init(|| {
            let m = &self.mesh;
            let corner = |i: u32| {
                let i = i as usize;
                let w = self.weights.get(i).copied().unwrap_or(Weight::one(0));
                // A bone it does not have is the other one, as `draw::blend` takes it.
                let [a, b] = w.bones.map(u32::from);
                let (a, b) = match (a < bones, b < bones) {
                    (true, true) => (a, b),
                    (true, false) => (a, a),
                    (false, true) => (b, b),
                    (false, false) => (0, 0),
                };
                let v = m.vertices.get(i).copied();
                BentVertex::new(
                    v.map_or(Vec3::ZERO, |v| v.p),
                    v.map_or(Vec3::Y, |v| v.n),
                    v.map_or([0; 4], |v| v.colour),
                    [a, b],
                    w.share,
                )
            };
            m.indices.as_chunks::<3>().0.iter().flat_map(|t| t.map(corner)).collect()
        });
        Some(Bent {
            id: self.id,
            revision: 0,
            rest: Arc::clone(rest),
            moves,
        })
    }

    pub fn drawn(&self, sim: &xpbd::Sim) -> bool {
        self.bones.iter().any(|(b, _)| sim.body(*b).is_some())
    }

    pub fn draw(&self, poses: &Poses, out: &mut Vec<Vertex>) {
        let moves: Option<Vec<Dual>> = self
            .bones
            .iter()
            .map(|(body, place)| {
                let p = poses.get(*body)?;
                let pose = Frame {
                    at: p.pos,
                    turn: p.rot,
                };
                Some(Dual::new(&pose.after(place)))
            })
            .collect();
        if let Some(moves) = moves {
            emit(&self.mesh, &self.weights, &moves, None, out);
        }
    }
}

/// How near the eye a figure seen through its own eyes is left out (m): the collar.
const OWN_HEAD: f32 = 0.22;

/// Appends the mesh's triangles with its vertices moved by `moves`; seen from `eye`, without
/// the head.
fn emit(mesh: &Mesh, weights: &[Weight], moves: &[Dual], eye: Option<Vec3>, out: &mut Vec<Vertex>) {
    let moved = draw::blend(mesh, weights, moves);
    // Seen through its own eyes: the helmet (anything the head moves) and what is right at
    // the eyes are left out.
    let head = Bone::Head as u8;
    let hidden = |i: u32| {
        eye.is_some_and(|e| {
            let on_head = weights
                .get(i as usize)
                .is_some_and(|w| w.bones.contains(&head));
            on_head
                || moved
                    .get(i as usize)
                    .is_some_and(|(p, _)| p.distance(e) < OWN_HEAD)
        })
    };
    let vertices: Vec<Vertex> = moved
        .iter()
        .zip(&mesh.vertices)
        .map(|((p, n), v)| Vertex::new(*p, *n, v.colour))
        .collect();
    let tris = mesh.indices.as_chunks::<3>().0;
    if eye.is_none() {
        lay_out(&vertices, tris, out);
        return;
    }
    // What is left out of the view still casts its shadow.
    let (shown, hidden): (Vec<[u32; 3]>, Vec<[u32; 3]>) = tris
        .iter()
        .partition(|t| !t.iter().any(|&i| hidden(i)));
    lay_out(&vertices, &shown, out);
    let ghosts: Vec<Vertex> = moved
        .iter()
        .zip(&mesh.vertices)
        .map(|((p, n), v)| {
            let [r, g, b, _] = v.colour;
            Vertex::new(*p, *n, [r, g, b, draw::SHADOW_ONLY])
        })
        .collect();
    lay_out(&ghosts, &hidden, out);
}

/// Below this speed (m/s) the walker stands, finishing the step it is in.
const STILL: f32 = 0.25;
/// Each foot's part of a stride spent on the ground, walking and running.
const DUTY: (f32, f32) = (0.62, 0.38);
/// The speed (m/s) at which the gait has become a run.
const RUN: f32 = 6.0;
/// How high a swinging foot lifts (m), walking and running.
const LIFT: (f32, f32) = (0.1, 0.22);
/// A foot this far from where it belongs, standing (m), steps again.
const RESTLESS: f32 = 0.35;
/// The furthest a foot lands ahead of the body (m): past this the legs could not reach it.
const LEAD_MOST: f32 = 0.5;
/// How much of a leg's whole length it stretches to at most.
const REACH: f32 = 0.985;
/// How far below where they want to ride the hips would have to drop (m) to keep a planted foot
/// in reach before that foot lifts (the body turned back and left it behind), and the most they
/// ever drop.
const DROP_LIFTS: f32 = 0.1;
const DROP_MOST: f32 = 0.14;

/// A foot: where it stands, or where it left the ground; and while it swings, how far through
/// the stride it lifted.
#[derive(Clone, Copy, Debug)]
struct Foot {
    at: Vec3,
    lifted: Option<f32>,
}

/// A walker's lengths, from the figure's rest skeleton.
#[derive(Clone, Copy, Debug)]
struct Stature {
    thigh: f32,
    shin: f32,
    upper: f32,
    fore: f32,
    /// How high the ball of a standing foot is, its home from the body, the hips' half spacing.
    foot_y: f32,
    foot_x: f32,
    foot_ahead: f32,
    hip_x: f32,
    shoulder_x: f32,
    shoulder_down: f32,
    hip_y: f32,
    spine_up: f32,
    chest_up: f32,
    head_up: f32,
}

impl Stature {
    fn of(rest: &Skeleton) -> Stature {
        let [_, hip] = rest.hips;
        let [_, knee] = rest.knees;
        let [_, foot] = rest.feet;
        let [_, shoulder] = rest.shoulders;
        let [_, elbow] = rest.elbows;
        let [_, palm] = rest.palms;
        Stature {
            thigh: hip.distance(knee) as f32,
            shin: knee.distance(foot) as f32,
            upper: shoulder.distance(elbow) as f32,
            fore: elbow.distance(palm) as f32,
            foot_y: foot.y as f32,
            foot_x: foot.x as f32,
            foot_ahead: -foot.z as f32 - 0.03,
            hip_x: hip.x as f32,
            shoulder_x: shoulder.x as f32,
            shoulder_down: (rest.chest.y - shoulder.y) as f32,
            hip_y: rest.pelvis.y as f32,
            spine_up: (rest.spine.y - rest.pelvis.y) as f32,
            chest_up: (rest.chest.y - rest.pelvis.y) as f32,
            head_up: (rest.head.y - rest.chest.y) as f32,
        }
    }
}

/// One step's length (m) and the share of a stride a foot stays down, at `speed`: steps lengthen
/// with speed, and a foot is down only for as long as the legs can reach it.
fn gait(speed: f32) -> (f32, f32) {
    let step = (0.3 + 0.15 * speed).min(1.9);
    let t = (speed / RUN).clamp(0.0, 1.0);
    let duty = (DUTY.0 + (DUTY.1 - DUTY.0) * t).min(LEAD_MOST / step);
    (step, duty)
}

/// The player on foot.
#[derive(Clone, Debug)]
pub struct Walker {
    figure: Figure,
    rest: [Frame; BONES],
    build: Stature,
    /// Where the body is (the ground under the pelvis), its heading (radians, as the eye's
    /// yaw), and its smoothed velocity over the ground.
    at: Vec3,
    yaw: f32,
    velocity: Vec3,
    /// How far through the stride (0..1, a stride being two steps).
    phase: f32,
    /// Left, right.
    feet: [Foot; 2],
    /// `Skeleton::rest`, whose fields are overwritten as it walks.
    rest_sk: Skeleton,
}

impl Default for Walker {
    fn default() -> Self {
        let rest_sk = Skeleton::rest();
        let foot = Foot {
            at: Vec3::ZERO,
            lifted: None,
        };
        Walker {
            figure: person::figure(),
            rest: rest_sk.frames(),
            build: Stature::of(&rest_sk),
            at: Vec3::ZERO,
            yaw: 0.0,
            velocity: Vec3::ZERO,
            phase: 0.0,
            feet: [foot; 2],
            rest_sk,
        }
    }
}

impl Walker {
    pub fn at(&self) -> Vec3 {
        self.at
    }

    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Stands the walker at `at` facing `yaw`, both feet down.
    pub fn place(&mut self, at: Vec3, yaw: f32, ground: &impl Fn(f32, f32) -> f32) {
        self.at = at;
        self.yaw = yaw;
        self.velocity = Vec3::ZERO;
        // At this point of the stride both feet are in their stance, so neither lifts at once.
        self.phase = 0.0;
        self.feet = [0, 1].map(|side| Foot {
            at: self.home(side, ground),
            lifted: None,
        });
    }

    /// Moves the walker to stand at `at` facing `yaw` over `dt` seconds, its feet on `ground`.
    pub fn follow(&mut self, at: Vec3, yaw: f32, dt: f32, ground: &impl Fn(f32, f32) -> f32) {
        let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
        let moved = flat(at - self.at);
        // A jump (a new game, coming back from a stall) puts the walker there standing.
        if moved.length() > 3.0 {
            self.place(at, yaw, ground);
            return;
        }
        if dt <= 0.0 {
            return;
        }
        let k = 1.0 - (-dt * 10.0).exp();
        self.velocity = self.velocity.lerp(moved / dt, k);
        let turned = angle_delta(self.yaw, yaw);
        self.at = at;
        self.yaw = yaw;
        let speed = self.velocity.length();
        let (step, duty) = gait(speed);
        // The stride goes on with distance covered and with turning on the spot; standing, it
        // runs on only to finish a step, until both feet are down at their places.
        let mut advance = (moved.length() + turned.abs() * 0.25) / (2.0 * step);
        let both_down = self.feet.iter().all(|f| f.lifted.is_none());
        let restless = [0, 1]
            .iter()
            .zip(&self.feet)
            .any(|(&side, f)| f.at.distance(self.home(side, ground)) > RESTLESS);
        if speed < STILL && (!both_down || restless) {
            advance = advance.max(dt * 1.6);
        }
        let was = self.phase;
        self.phase = (was + advance).rem_euclid(1.0);
        let dir = if speed > 0.05 {
            self.velocity / speed
        } else {
            self.forward()
        };
        for side in 0..2 {
            let q0 = (was + 0.5 * side as f32).rem_euclid(1.0);
            let q = (self.phase + 0.5 * side as f32).rem_euclid(1.0);
            let wrapped = q < q0;
            let Some(foot) = self.feet.get(side).copied() else {
                continue;
            };
            let foot = match foot.lifted {
                // A swing ends only when its stride comes round, however the gait has changed
                // meanwhile: the foot lands where the swing was headed.
                Some(_) if wrapped => Foot {
                    at: self.landing(side, dir, step, duty, 0.0, ground),
                    lifted: None,
                },
                None if (q >= duty && !wrapped) || self.left_behind(side, foot.at, ground) => {
                    Foot {
                        lifted: Some(q),
                        ..foot
                    }
                }
                _ => foot,
            };
            if let Some(slot) = self.feet.get_mut(side) {
                *slot = foot;
            }
        }
    }

    fn forward(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(s, 0.0, -c)
    }

    fn right(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(c, 0.0, s)
    }

    /// How high the hips want to ride now, above sea level.
    fn hips_wanted(&self, ground: &impl Fn(f32, f32) -> f32) -> f32 {
        let run = (self.velocity.length() / RUN).clamp(0.0, 1.0);
        let bob = (self.phase * 2.0 * std::f32::consts::TAU).cos();
        ground(self.at.x, self.at.z) + self.build.hip_y
            - 0.02
            - 0.06 * run
            - (0.012 + 0.02 * run) * bob
    }

    /// The highest the hips can be with the body over `flat` and leg `side` still reaching
    /// `foot`.
    fn hips_reaching(&self, side: usize, foot: Vec3, flat: Vec3) -> f32 {
        let b = self.build;
        let s = if side == 0 { -1.0 } else { 1.0 };
        let hip = flat + self.right() * (s * b.hip_x);
        let reach = (b.thigh + b.shin) * REACH;
        let across = Vec3::new(foot.x - hip.x, 0.0, foot.z - hip.z).length();
        foot.y + (reach * reach - across * across).max(0.0).sqrt()
    }

    /// Whether a planted foot has been left so far behind that the hips could only keep it by
    /// dropping: a body that turns back goes away from a foot it had just landed ahead of it.
    fn left_behind(&self, side: usize, foot: Vec3, ground: &impl Fn(f32, f32) -> f32) -> bool {
        self.hips_wanted(ground) - self.hips_reaching(side, foot, self.at) > DROP_LIFTS
    }

    /// Where foot `side` stands at ease under the body.
    fn home(&self, side: usize, ground: &impl Fn(f32, f32) -> f32) -> Vec3 {
        let s = if side == 0 { -1.0 } else { 1.0 };
        let p = self.at
            + self.right() * (s * self.build.foot_x)
            + self.forward() * self.build.foot_ahead;
        Vec3::new(p.x, ground(p.x, p.z) + self.build.foot_y, p.z)
    }

    /// Where foot `side` lands, `left` of a stride still to swing: ahead of where the body will
    /// be by then, by the share of a step it will pass over while that foot is down.
    fn landing(
        &self,
        side: usize,
        dir: Vec3,
        step: f32,
        duty: f32,
        left: f32,
        ground: &impl Fn(f32, f32) -> f32,
    ) -> Vec3 {
        // Slowing to a stop, the landing eases in to the foot's place: no sudden change of aim.
        let moving = smoothstep(STILL * 0.4, STILL * 2.5, self.velocity.length());
        let lead = (left * 2.0 * step + duty * step) * moving;
        let p = self.home(side, ground) + dir * lead;
        Vec3::new(p.x, ground(p.x, p.z) + self.build.foot_y, p.z)
    }

    /// The skeleton now, in the world.
    fn skeleton(&self, ground: &impl Fn(f32, f32) -> f32) -> Skeleton {
        let b = self.build;
        let speed = self.velocity.length();
        let run = (speed / RUN).clamp(0.0, 1.0);
        let (step, duty) = gait(speed);
        let (fwd, right) = (self.forward(), self.right());
        let dir = if speed > 0.05 {
            self.velocity / speed
        } else {
            fwd
        };
        let up = Vec3::Y;
        let d = |v: Vec3| v.as_dvec3();
        let sign = |side: usize| if side == 0 { -1.0_f32 } else { 1.0 };
        // Feet: planted, or swinging from where they left towards where they will land; and
        // how much each still holds the hips down (a foot in mid-swing does not).
        let mut feet = [(Vec3::ZERO, 1.0_f32); 2];
        for (side, (slot, foot)) in feet.iter_mut().zip(&self.feet).enumerate() {
            let q = (self.phase + 0.5 * side as f32).rem_euclid(1.0);
            *slot = match foot.lifted {
                None => (foot.at, 1.0),
                Some(lifted) => {
                    let u = ((q - lifted) / (1.0 - lifted)).clamp(0.0, 1.0);
                    let left = (1.0 - u) * (1.0 - lifted);
                    let to = self.landing(side, dir, step, duty, left, ground);
                    let lift = LIFT.0 + (LIFT.1 - LIFT.0) * run;
                    let at = foot.at.lerp(to, smoothstep(0.0, 1.0, u))
                        + up * (lift * (u * std::f32::consts::PI).sin());
                    (
                        at,
                        (1.0 - smoothstep(0.0, 0.35, u)).max(smoothstep(0.65, 1.0, u)),
                    )
                }
            };
        }
        // The pelvis rides highest over a foot in mid-stance, lower in a run, and low enough
        // for both legs to reach their feet.
        let reach = (b.thigh + b.shin) * REACH;
        let sway = (self.phase * std::f32::consts::TAU).sin() * 0.02 * (1.0 - run);
        let flat = self.at + right * sway;
        let wanted = self.hips_wanted(ground);
        let mut hip_y = wanted;
        for (side, (foot, holds)) in feet.iter().enumerate() {
            let highest = self.hips_reaching(side, *foot, flat);
            hip_y = hip_y.min(wanted + (highest - wanted) * holds);
        }
        let hip_y = hip_y.max(wanted - DROP_MOST);
        let pelvis = Vec3::new(flat.x, hip_y, flat.z);
        // The body leans into the speed.
        let lean = 0.05 + 0.25 * run;
        let trunk = (up * lean.cos() + dir * lean.sin()).normalize();
        let chest = pelvis + trunk * b.chest_up;
        let mut sk = Skeleton {
            pelvis: d(pelvis),
            right: d(right),
            forward: d(fwd),
            spine: d(pelvis + trunk * b.spine_up),
            chest: d(chest),
            head: d(chest + (up * 0.97 + fwd * 0.03).normalize() * b.head_up),
            ..self.rest_sk
        };
        for (side, (foot, _)) in feet.iter().enumerate() {
            let s = sign(side);
            let q = (self.phase + 0.5 * side as f32).rem_euclid(1.0);
            let hip = pelvis + right * (s * b.hip_x);
            // A foot trailing in its swing bends up behind the hip rather than overreaching.
            let to_foot = *foot - hip;
            let foot = hip + to_foot.clamp_length_max(reach);
            let knee = two_bone(
                d(hip),
                d(foot),
                f64::from(b.thigh),
                f64::from(b.shin),
                d(fwd + right * (s * 0.1)),
            );
            // Arms swing against the leg on their side, wider and more bent in a run.
            let shoulder = chest - trunk * b.shoulder_down + right * (s * b.shoulder_x);
            let swing =
                -(q * std::f32::consts::TAU).cos() * (0.15 + 0.45 * run) * (speed / 1.5).min(1.0);
            let bend = 0.3 + run;
            let turn = |a: f32| glam::Quat::from_axis_angle(right, a);
            let hang = (-up + right * (s * 0.12)).normalize();
            let elbow = shoulder + turn(swing) * hang * b.upper;
            let palm =
                elbow + turn(swing + bend) * (hang - right * (s * 0.08)).normalize() * b.fore;
            let set = |a: &mut [DVec3; 2], v: DVec3| {
                if let Some(slot) = a.get_mut(side) {
                    *slot = v;
                }
            };
            set(&mut sk.hips, d(hip));
            set(&mut sk.knees, knee);
            set(&mut sk.feet, d(foot));
            set(&mut sk.shoulders, d(shoulder));
            set(&mut sk.elbows, d(elbow));
            set(&mut sk.palms, d(palm));
        }
        sk
    }

    /// Appends the walker's triangles; seen through its own eyes at `eye`, its head casts its
    /// shadow but is not drawn.
    pub fn draw(
        &self,
        ground: &impl Fn(f32, f32) -> f32,
        eye: Option<Vec3>,
        out: &mut Vec<Vertex>,
    ) {
        let sk = self.skeleton(ground);
        let mut moves = [Dual::new(&Frame::IDENTITY); BONES];
        for ((m, now), rest) in moves.iter_mut().zip(sk.frames()).zip(&self.rest) {
            *m = Dual::new(&now.after(&rest.inverse()));
        }
        emit(&self.figure.mesh, &self.figure.weights, &moves, eye, out);
    }

    /// Where its eyes are and which way it faces, standing `height` tall.
    pub fn eye(&self, height: f32) -> (Vec3, f32) {
        (self.at + Vec3::Y * height + self.forward() * 0.1, self.yaw)
    }

    /// The ground point under the eye, for a walker seen through its own eyes at `eye`.
    pub fn under(eye: Vec3, yaw: f32, height: f32) -> Vec3 {
        // The eyes are a little ahead of the head's centre.
        let (s, c) = yaw.sin_cos();
        eye - Vec3::Y * height - Vec3::new(s, 0.0, -c) * 0.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn flat(_: f32, _: f32) -> f32 {
        0.0
    }

    /// A walker going straight at `speed` for `frames`, `each` shown its skeleton every frame.
    fn walked(
        speed: f32,
        frames: usize,
        ground: &impl Fn(f32, f32) -> f32,
        mut each: impl FnMut(&Walker, &Skeleton),
    ) -> Walker {
        let mut w = Walker::default();
        let mut at = Vec3::new(0.0, ground(0.0, 0.0), 0.0);
        w.place(at, 0.0, ground);
        for _ in 0..frames {
            at.z -= speed * DT;
            at.y = ground(at.x, at.z);
            w.follow(at, 0.0, DT, ground);
            each(&w, &w.skeleton(ground));
        }
        w
    }

    #[test]
    fn a_planted_foot_stays_put_while_the_body_walks_over_it() {
        let mut planted: [Option<Vec3>; 2] = [None; 2];
        let mut steps = 0;
        let mut w = walked(1.5, 240, &flat, |w, _| {
            for (slot, foot) in planted.iter_mut().zip(&w.feet) {
                match (*slot, foot.lifted) {
                    (Some(was), None) => {
                        assert!(was.distance(foot.at) < 1e-5, "a planted foot slid")
                    }
                    (None, None) => {
                        *slot = Some(foot.at);
                        steps += 1;
                    }
                    (_, Some(_)) => *slot = None,
                }
            }
        });
        // 6 m at 1.5 m/s: steps of about 0.5 m, so about a dozen of them.
        assert!((8..=15).contains(&steps), "{steps} steps");
        // Stopped, it finishes its step and stands on both feet near the body.
        let at = w.at;
        for _ in 0..120 {
            w.follow(at, 0.0, DT, &flat);
        }
        assert!(
            w.feet.iter().all(|f| f.lifted.is_none()),
            "a foot stayed up"
        );
        for f in w.feet {
            assert!(
                f.at.distance(at) < 0.4,
                "a foot was left behind at {}",
                f.at
            );
        }
    }

    #[test]
    fn at_every_speed_legs_reach_their_feet_and_planted_feet_are_on_the_ground() {
        let hill = |x: f32, z: f32| 0.1 * x - 0.05 * z;
        for speed in [1.0, 1.5, 4.0, 9.0] {
            walked(speed, 300, &hill, |w, sk| {
                for (i, foot) in w.feet.iter().enumerate() {
                    let thigh = sk.hips[i].distance(sk.knees[i]) as f32;
                    let shin = sk.knees[i].distance(sk.feet[i]) as f32;
                    assert!(
                        (thigh - w.build.thigh).abs() < 1e-3,
                        "{speed}: thigh {thigh}"
                    );
                    assert!((shin - w.build.shin).abs() < 1e-3, "{speed}: shin {shin}");
                    let f = sk.feet[i].as_vec3();
                    if foot.lifted.is_none() {
                        assert!(
                            (f.y - hill(f.x, f.z) - w.build.foot_y).abs() < 1e-3,
                            "{speed}: a planted foot left the ground"
                        );
                        assert!(
                            f.distance(foot.at) < 1e-3,
                            "{speed}: the boot slid off its plant"
                        );
                    }
                }
            });
        }
    }

    #[test]
    fn turning_back_just_after_a_step_lands_lifts_the_foot_left_behind() {
        for speed in [4.0, 9.0] {
            // Reversed at each moment through a stride.
            for frames in (60..100).step_by(3) {
                let mut w = walked(speed, frames, &flat, |_, _| {});
                let mut at = w.at;
                for _ in 0..60 {
                    at.z += speed * DT;
                    w.follow(at, 0.0, DT, &flat);
                    let sk = w.skeleton(&flat);
                    let rides = sk.pelvis.y as f32;
                    assert!(
                        rides > w.build.hip_y - 0.32,
                        "{speed} m/s: the hips dropped to {rides}"
                    );
                    for (foot, drawn) in w.feet.iter().zip(sk.feet) {
                        if foot.lifted.is_none() {
                            let off = foot.at.distance(drawn.as_vec3());
                            assert!(off < 1e-3, "{speed} m/s: a boot slid {off} m off its plant");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn stopping_mid_swing_the_foot_finishes_its_swing_without_a_jump() {
        let mut w = walked(1.5, 95, &flat, |_, _| {});
        assert!(
            w.feet.iter().any(|f| f.lifted.is_some()),
            "pick a frame in mid-swing"
        );
        let at = w.at;
        let mut was = w.skeleton(&flat).feet;
        for _ in 0..180 {
            w.follow(at, 0.0, DT, &flat);
            let now = w.skeleton(&flat).feet;
            for (a, b) in was.iter().zip(&now) {
                assert!(a.distance(*b) < 0.12, "a foot jumped {} m", a.distance(*b));
            }
            was = now;
        }
    }

    #[test]
    fn arms_swing_against_their_leg_and_elbows_fold_forward() {
        let fwd = DVec3::NEG_Z;
        walked(4.0, 200, &flat, |w, sk| {
            for i in 0..2 {
                let (s, e, p) = (sk.shoulders[i], sk.elbows[i], sk.palms[i]);
                let (up, fo) = ((e - s).normalize(), (p - e).normalize());
                assert!(fo.dot(fwd) > up.dot(fwd), "an elbow bent backward");
                // With its own foot well ahead of the hip, this arm swings behind the shoulder.
                let ahead = (w.feet[i].at.as_dvec3() - sk.hips[i]).dot(fwd);
                if w.feet[i].lifted.is_none() && ahead > 0.3 {
                    assert!((e - s).dot(fwd) < 0.0, "the arm swings with its own leg");
                }
            }
        });
    }

    #[test]
    fn its_own_eyes_hide_the_head_but_keep_every_triangle_for_the_shadow() {
        let w = walked(1.5, 30, &flat, |_, _| {});
        let (mut seen, mut whole) = (Vec::new(), Vec::new());
        let (eye, _) = w.eye(1.7);
        w.draw(&flat, Some(eye), &mut seen);
        w.draw(&flat, None, &mut whole);
        assert_eq!(seen.len(), whole.len());
        let ghosts = |v: &[Vertex]| v.iter().filter(|x| x.alpha() == draw::SHADOW_ONLY).count();
        assert!(ghosts(&seen) > 0, "nothing was hidden from its own eyes");
        assert_eq!(ghosts(&whole), 0);
    }
}
