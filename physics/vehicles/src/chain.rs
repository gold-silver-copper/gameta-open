//! The bike's chain: the path round its two sprockets, rebuilt each frame from where the
//! countershaft and the rear axle have got to, its links moving with the wheel (ported from
//! vectorcraft's chain).

use crate::body::Frame;
use crate::look::forms::coloured;
use crate::look::{Finish, Mesh};
use ::mesh::build::Build;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};
use xpbd::{BodyId, DVec3};

/// How far the rear axle may move from the countershaft, as a share of the chain's built
/// gap, before the chain has come off.
const THROWN: f32 = 1.15;

/// The chain's path in the bike's side plane (z, y): round the rear sprocket and the front one,
/// with straight runs between.
pub(crate) struct Belt {
    front: Vec2,
    rear: Vec2,
    radii: (f32, f32),
    /// Along the line from rear to front, and across it upwards.
    along: Vec2,
    across: Vec2,
    /// How far the tangents tilt to cover the sprockets' size difference.
    tilt: f32,
    /// The straight runs' length.
    pub(crate) run: f32,
}

impl Belt {
    pub(crate) fn new(front: Vec2, rear: Vec2, radii: (f32, f32)) -> Self {
        let gap = front - rear;
        let length = gap.length();
        let along = gap.normalize_or(Vec2::NEG_X);
        // A quarter turn from `along`: upwards with the front sprocket ahead.
        let across = Vec2::new(along.y, -along.x);
        let tilt = ((radii.1 - radii.0) / length.max(1e-3))
            .clamp(-1.0, 1.0)
            .asin();
        Self {
            front,
            rear,
            radii,
            along,
            across,
            tilt,
            run: length * tilt.cos(),
        }
    }

    /// The way out of a sprocket's centre at a clock angle: 0 is across the line, a quarter
    /// turn is along it to the front.
    fn radial(&self, clock: f32) -> Vec2 {
        self.along * clock.sin() + self.across * clock.cos()
    }

    pub(crate) fn arcs(&self) -> (f32, f32) {
        (
            self.radii.0 * (PI - 2.0 * self.tilt),
            self.radii.1 * (PI + 2.0 * self.tilt),
        )
    }

    fn length(&self) -> f32 {
        let (front, rear) = self.arcs();
        2.0 * self.run + front + rear
    }

    /// The point `s` metres along the loop: from the top of the rear sprocket, forward along
    /// the top run, as the chain moves when the wheel drives.
    pub(crate) fn at(&self, s: f32) -> Vec2 {
        let (rf, rr) = self.radii;
        let s = s.rem_euclid(self.length());
        let (front_arc, _) = self.arcs();
        let start_top = self.radial(self.tilt);
        let end_bottom = self.radial(PI - self.tilt);
        if s < self.run {
            let top = self.rear + start_top * rr;
            let front = self.front + start_top * rf;
            top.lerp(front, s / self.run.max(1e-3))
        } else if s < self.run + front_arc {
            self.front + self.radial(self.tilt + (s - self.run) / rf) * rf
        } else if s < 2.0 * self.run + front_arc {
            let t = (s - self.run - front_arc) / self.run.max(1e-3);
            (self.front + end_bottom * rf).lerp(self.rear + end_bottom * rr, t)
        } else {
            let turned = (s - 2.0 * self.run - front_arc) / rr;
            self.rear + self.radial(PI - self.tilt + turned) * rr
        }
    }
}

/// The bike's chain: which bodies move it and its fixed shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Chain {
    /// The engine, whose frame the chain's plane is in (and the countershaft's point in it).
    pub engine: BodyId,
    pub front: DVec3,
    /// The rear hub (its centre is the axle) and the swingarm it turns in.
    pub hub: BodyId,
    pub arm: BodyId,
    /// The chain's side in the engine's frame.
    pub x: f32,
    /// The sprockets' radii, front and rear, and the link pitch (m).
    pub radii: (f32, f32),
    pub pitch: f32,
    /// How many links, fixed from the gap as built: a real chain's count does not change.
    pub links: usize,
    pub gap: f32,
}

impl Chain {
    /// A chain for this gap between sprockets, `links` rounded to an even count.
    pub fn links_for(gap: f32, radii: (f32, f32), pitch: f32) -> usize {
        let belt = Belt::new(Vec2::new(gap, 0.0), Vec2::ZERO, radii);
        (belt.length() / pitch / 2.0).round() as usize * 2
    }

    /// Whether the axle, with the engine and hub at these poses, has gone so far from the
    /// countershaft (in any direction) that the chain has come off.
    pub fn thrown(&self, engine: &Frame, hub: &Frame) -> bool {
        // The sprockets' centres lie in the bike's middle plane as built.
        let rear = engine.inverse().apply(hub.at);
        rear.distance(self.front) as f32 > self.gap * THROWN
    }

    /// The chain's mesh in the world, with the engine, hub and swingarm at these poses.
    pub fn mesh(&self, engine: &Frame, hub: &Frame, arm: &Frame) -> Mesh {
        let side = |p: DVec3| Vec2::new(p.z as f32, p.y as f32);
        let front = side(self.front);
        let rear = side(engine.inverse().apply(hub.at));
        let belt = Belt::new(front, rear, self.radii);
        let pitch = belt.length() / self.links.max(1) as f32;
        // How far the wheel has turned the chain on. Forward rolling is a negative turn about
        // the swingarm's X. A whole turn of the sprocket is a whole, even number of links, so
        // the pose alone says where the links are.
        let turned = arm.turn.inverse() * hub.turn;
        let angle = 2.0 * (turned.x as f32).atan2(turned.w as f32);
        let travel = (-angle / TAU * (TAU * self.radii.1)).rem_euclid(2.0 * self.pitch);
        let phase = travel / self.pitch * pitch;
        let place = |p: Vec2| Vec3::new(self.x, p.y, p.x);
        let mut b = Build::default();
        for link in 0..self.links {
            let s = phase + link as f32 * pitch;
            let (a, z) = (belt.at(s), belt.at(s + pitch));
            // Plates overlap at their pins, inner and outer links by turns.
            let line = (z - a).normalize_or(Vec2::X);
            let lap = pitch * 0.15;
            let (a, z) = (a - line * lap, z + line * lap);
            let (gap, tall) = if link % 2 == 0 {
                (0.0085, 0.0058)
            } else {
                (0.0115, 0.0064)
            };
            let height = Vec3::new(0.0, line.x, -line.y) * tall;
            b.beam(place(a), place(z), Vec3::X * gap, height);
        }
        crate::look::place(coloured(b, Finish::Chain), engine.at, engine.turn)
    }
}
