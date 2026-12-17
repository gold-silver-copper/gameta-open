//! A person on foot: the feet kept on the ground found under them, a body of balls carried over
//! them pushed out of walls, and ground too steep to stand on refused uphill and slid down. Y is
//! up, metres and seconds; f64, so a walker far out on a big map keeps its place to the
//! millimetre.

use glam::{DVec2, DVec3};

use crate::grid::Solid;

/// A surface to stand on: its height, and the way up from it (its unit normal).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    pub y: f64,
    pub up: DVec3,
}

/// What the walker walks on and against. The game's ground: a heightfield, the triangles that are
/// drawn ([`Solid`]), or both.
pub trait Ground {
    /// The highest surface looking up under `(x, z)` between the heights `low` and `top`.
    fn ground(&mut self, x: f64, z: f64, low: f64, top: f64) -> Option<Foot>;
    /// Whether a foot may be set at `(x, z)` at all (open water, the face of a cliff over it: no).
    /// Where it may not, the walker does not go.
    fn stands(&mut self, _x: f64, _z: f64) -> bool {
        true
    }
    /// Moves a ball of radius `r` at `centre` out of what it is in: the way to move it, and the
    /// way out of the last face met. None when it is in nothing (on open ground, never).
    fn push(&mut self, _centre: DVec3, _r: f64) -> Option<(DVec3, DVec3)> {
        None
    }
}

/// How a walker is built and goes. Each game says its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// The balls of the body, carried a step's height over the feet up to its height, pushed out
    /// of walls (0: a body that meets only the ground).
    pub radius: f64,
    pub height: f64,
    /// The tallest step taken without jumping, up or down: ground further below drops away.
    pub step: f64,
    /// How far round the middle the ground is felt under the feet (0: under the middle alone).
    pub feet: f64,
    /// Speeds over the ground walking and running, m/s.
    pub walk: f64,
    pub run: f64,
    pub gravity: f64,
    /// Speed up given by a jump, m/s.
    pub jump: f64,
    /// How fast the walker's speed over the ground goes to what it wants, m/s each second: on
    /// the ground, and in the air.
    pub grip: f64,
    pub air: f64,
    /// How fast the feet follow the ground up or down a stair, m/s (infinite: at once).
    pub follow: f64,
    /// The steepest ground stood on, as the least upward part of its normal: steeper ground is
    /// not walked up, and what stands on it slides down.
    pub steepest: f64,
    /// How fast it slides down ground too steep to stand on: m/s for each unit of slope (rise
    /// over run) past the steepest, at most three.
    pub slide: f64,
    /// A push it holds against standing still (wind on a braced person), m/s of push.
    pub braced: f64,
}

/// What the walker wants this step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wish {
    /// Sideways (right positive) and ahead, each -1..1.
    pub go: DVec2,
    pub run: bool,
    /// Jump was asked for since the last step.
    pub jump: bool,
    /// What pushes it along the ground besides its legs (the wind), m/s in x and z.
    pub push: DVec2,
}

/// Seconds a jump is held for ground to push off from, and ground is felt after leaving it, to
/// jump.
const GRACE: f64 = 0.12;
/// The fastest it falls, m/s.
const FALLING: f64 = 45.0;
/// How far off what stops it a walker sliding along it is kept (m).
const SKIN: f64 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walker {
    /// The feet.
    pub pos: DVec3,
    pub before: DVec3,
    pub vel: DVec3,
    /// Which way it faces: 0 looks along -z, a quarter turn right looks along +x.
    pub yaw: f64,
    pub grounded: bool,
    /// Metres walked on the ground.
    pub stride: f64,
    /// Seconds since ground was last underfoot, and since a jump was last asked for.
    since_ground: f64,
    since_jump: f64,
    /// Whether the ground last underfoot could be stood on (not too steep).
    footing: bool,
}

impl Walker {
    /// Standing at `pos` (the feet), facing `yaw`. Not on the ground until it has felt it.
    pub fn new(pos: DVec3, yaw: f64) -> Walker {
        Walker {
            pos,
            before: pos,
            vel: DVec3::ZERO,
            yaw,
            grounded: false,
            stride: 0.0,
            since_ground: 1.0,
            since_jump: 1.0,
            footing: false,
        }
    }

    /// The way it faces, level.
    pub fn ahead(&self) -> DVec3 {
        DVec3::new(self.yaw.sin(), 0.0, -self.yaw.cos())
    }

    /// The ground under the feet at `at`: the highest found under the middle and the points the
    /// feet reach round it, from `top` down to `low`.
    fn foot(body: &Body, ground: &mut impl Ground, at: DVec3, low: f64, top: f64) -> Option<Foot> {
        let d = body.feet;
        let round: &[(f64, f64)] = if d > 0.0 {
            &[(0.0, 0.0), (d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)]
        } else {
            &[(0.0, 0.0)]
        };
        round
            .iter()
            .filter_map(|&(x, z)| ground.ground(at.x + x, at.z + z, low, top))
            .reduce(|a, b| if b.y > a.y { b } else { a })
    }

    /// One step of `dt` seconds. Non-positive or non-finite `dt` is a no-op.
    pub fn step(&mut self, body: &Body, ground: &mut impl Ground, wish: &Wish, dt: f64) {
        if !(dt > 0.0 && dt.is_finite()) {
            return;
        }
        self.before = self.pos;
        self.since_ground += dt;
        self.since_jump = if wish.jump { 0.0 } else { self.since_jump + dt };

        // Speed over the ground goes towards what is wished for, and what pushes it.
        let ahead = self.ahead();
        let right = DVec3::new(-ahead.z, 0.0, ahead.x);
        let go = wish.go.clamp_length_max(1.0);
        let speed = if wish.run { body.run } else { body.walk };
        let mut push = if self.grounded {
            wish.push
        } else {
            DVec2::ZERO
        };
        if go.length() < 1e-3 {
            // Standing still, braced, it holds against all but a storm.
            let p = push.length();
            push *= (p - body.braced).max(0.0) / p.max(1e-9);
        }
        let want = (ahead * go.y + right * go.x) * speed + DVec3::new(push.x, 0.0, push.y);
        let level = self.vel.with_y(0.0);
        let rate = if self.grounded { body.grip } else { body.air };
        let level = level + (want - level).clamp_length_max(rate * dt);
        self.vel = level.with_y(self.vel.y);

        // A jump needs ground to push off: not a slope too steep to stand on.
        if self.since_jump < GRACE && self.since_ground < GRACE && self.footing {
            self.vel.y = body.jump;
            self.grounded = false;
            self.since_jump = 1.0;
            self.since_ground = 1.0;
        }
        if !self.grounded {
            self.vel.y = (self.vel.y - body.gravity * dt).max(-FALLING);
        }

        // Move in pieces shorter than the body is thick, pushed out of walls after each.
        let travel = self.vel * dt;
        let piece = (body.radius * 0.5).max(0.05);
        let pieces = (travel.length() / piece).ceil();
        if !pieces.is_finite() {
            return;
        }
        let pieces = pieces.clamp(1.0, 10_000.0);
        for _ in 0..pieces as usize {
            let next = self.pos + travel / pieces;
            self.pos = self.go_to(body, ground, next);
            if body.radius > 0.0 {
                for h in [
                    body.step + body.radius,
                    (body.step + body.height) * 0.5,
                    body.height - body.radius,
                ] {
                    if let Some((push, away)) = ground.push(self.pos + DVec3::Y * h, body.radius) {
                        self.pos += push;
                        let into = self.vel.dot(away);
                        if into < 0.0 {
                            self.vel -= away * into;
                        }
                    }
                }
            }
            // In the air: land on what the feet have reached, falling onto it, or ground at or
            // over the feet (a slope run up into), as high as the feet were when the step began
            // and a step more; a walker with no body meets nothing but the ground, so all of it.
            if !self.grounded {
                let top = self.over(body, self.pos.y.max(self.before.y) + body.step);
                if let Some(f) = Walker::foot(body, ground, self.pos, self.pos.y - 0.02, top)
                    && (self.vel.y <= 0.0 || f.y >= self.pos.y)
                {
                    self.pos.y = self.pos.y.max(f.y);
                    self.vel.y = self.vel.y.min(0.0);
                    self.grounded = true;
                }
            }
        }
        if self.grounded {
            let reach = body.step;
            match Walker::foot(
                body,
                ground,
                self.pos,
                self.pos.y - reach,
                self.pos.y + reach,
            ) {
                Some(f) => {
                    let follow = body.follow * dt;
                    // (Not `clamp`: at once over no time, infinity times nought, is no bound.)
                    self.pos.y += (f.y - self.pos.y).max(-follow).min(follow);
                    self.vel.y = 0.0;
                    self.since_ground = 0.0;
                    self.footing = f.up.y >= body.steepest;
                    self.stride += (self.pos - self.before).with_y(0.0).length();
                    if !self.footing {
                        self.slide(body, ground, f, dt);
                    }
                }
                None => {
                    self.grounded = false;
                    self.footing = false;
                }
            }
        }
    }

    /// How high over the feet ground still counts as met, from `top`: for a walker with a body,
    /// up to `top`, its balls meeting what is higher; for one with none, the ground is all it
    /// meets, so any height.
    fn over(&self, body: &Body, top: f64) -> f64 {
        if body.radius > 0.0 {
            top
        } else {
            f64::INFINITY
        }
    }

    /// Where it goes moving to `next`: there if it may; else as far as it may, and on from there
    /// along what stops it (collide and slide): the way out of what stops it is found round the
    /// point it stopped at, and the move and the speed into it are taken away.
    fn go_to(&mut self, body: &Body, ground: &mut impl Ground, next: DVec3) -> DVec3 {
        let from = self.pos;
        if self.may_go(body, ground, from, next) {
            return next;
        }
        // As far as it may go: halving the way to what stops it.
        let d = next - from;
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..12 {
            let mid = 0.5 * (lo + hi);
            if self.may_go(body, ground, from, from + d * mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let at = from + d * lo;
        // The way out: the mean of the ways round it a little out that it may go.
        let r = d.with_y(0.0).length().max(0.02);
        let out: DVec2 = (0..16)
            .map(|k| {
                let a = std::f64::consts::TAU * f64::from(k) / 16.0;
                DVec2::new(a.cos(), a.sin())
            })
            .filter(|w| {
                let p = at + DVec3::new(w.x, 0.0, w.y) * r;
                self.may_go(body, ground, at, p)
            })
            .sum();
        let Some(rough) = out.try_normalize() else {
            self.vel = DVec3::new(0.0, self.vel.y, 0.0);
            return at;
        };
        // The edge itself, from where it is a little either side (the way out round the point
        // is only as fine as its samples): halving the way across it at each.
        let rough = DVec3::new(rough.x, 0.0, rough.y);
        let side = DVec3::new(-rough.z, 0.0, rough.x);
        let mut edge = [DVec3::ZERO; 2];
        let mut found = 0;
        for (k, s) in [-1.0, 1.0].into_iter().enumerate() {
            let (mut free, mut stopped) = (
                at + side * (s * r) + rough * r,
                at + side * (s * r) - rough * r,
            );
            if !(self.may_go(body, ground, at, free) && !self.may_go(body, ground, at, stopped)) {
                continue;
            }
            for _ in 0..16 {
                let mid = (free + stopped) * 0.5;
                if self.may_go(body, ground, at, mid) {
                    free = mid;
                } else {
                    stopped = mid;
                }
            }
            if let Some(e) = edge.get_mut(k) {
                *e = free;
                found += 1;
            }
        }
        let n = match (found, (edge[1] - edge[0]).with_y(0.0).try_normalize()) {
            (2, Some(t)) => {
                let n = DVec3::new(t.z, 0.0, -t.x);
                if n.dot(rough) < 0.0 { -n } else { n }
            }
            _ => rough,
        };
        let into = |v: DVec3| v.dot(n).min(0.0);
        self.vel -= n * into(self.vel);
        // (Kept a skin off the edge: on it, rounding would take it across.)
        let at = at + n * SKIN;
        let left = next - at;
        let along = at + left - n * into(left);
        if self.may_go(body, ground, at, along) {
            along
        } else {
            at
        }
    }

    /// Whether it may go from `from` on to `next`: where a foot may be set (or out of where one
    /// may not, if it is there); not into ground over the step it can take (for a walker with a
    /// body, up to its height); on the ground not up a slope too steep to stand on; in the air,
    /// not into ground over the feet too steep to land on.
    fn may_go(&self, body: &Body, ground: &mut impl Ground, from: DVec3, next: DVec3) -> bool {
        if !ground.stands(next.x, next.z) && ground.stands(from.x, from.z) {
            return false;
        }
        let rise = next.y + body.step;
        if Walker::foot(
            body,
            ground,
            next,
            rise,
            self.over(body, next.y + body.height),
        )
        .is_some_and(|f| f.y > rise)
        {
            return false;
        }
        let Some(f) = Walker::foot(body, ground, next, next.y - body.step, rise) else {
            return true;
        };
        let rises = f.y > from.y + 1e-3;
        if self.grounded {
            !(rises && f.up.y < body.steepest)
        } else {
            f.y <= next.y || f.up.y >= body.steepest
        }
    }

    /// Down the fall line of ground `f` too steep to stand on, as fast as `Body::slide` says.
    fn slide(&mut self, body: &Body, ground: &mut impl Ground, f: Foot, dt: f64) {
        let down = DVec2::new(f.up.x, f.up.z);
        let Some(way) = down.try_normalize() else {
            return;
        };
        let tan = |c: f64| (1.0 - c * c).max(0.0).sqrt() / c.max(1e-6);
        let past = (tan(f.up.y) - tan(body.steepest)).clamp(0.0, 3.0);
        let next = self.pos + DVec3::new(way.x, 0.0, way.y) * body.slide * past * dt;
        if !ground.stands(next.x, next.z) {
            return;
        }
        if let Some(g) = Walker::foot(body, ground, next, next.y - body.step, next.y + body.step) {
            self.pos = next.with_y(g.y);
        }
    }
}

/// A heightfield as ground: `height` under each point, and its normal over `reach` either way
/// (a stride's: the slope a walker feels, not the bumps between its feet).
pub struct Field<F> {
    pub height: F,
    pub reach: f64,
}

impl<F: FnMut(f64, f64) -> f64> Ground for Field<F> {
    fn ground(&mut self, x: f64, z: f64, low: f64, top: f64) -> Option<Foot> {
        let y = (self.height)(x, z);
        if !(y.is_finite() && y >= low && y <= top) {
            return None;
        }
        let d = self.reach.max(1e-3);
        let gx = ((self.height)(x + d, z) - (self.height)(x - d, z)) / (2.0 * d);
        let gz = ((self.height)(x, z + d) - (self.height)(x, z - d)) / (2.0 * d);
        let up = DVec3::new(-gx, 1.0, -gz).normalize_or(DVec3::Y);
        Some(Foot { y, up })
    }
}

impl<K: PartialEq, T> Ground for &Solid<K, T> {
    fn ground(&mut self, x: f64, z: f64, low: f64, top: f64) -> Option<Foot> {
        self.surface(x as f32, z as f32, low as f32, top as f32)
            .map(|(y, n)| Foot {
                y: f64::from(y),
                up: n.as_dvec3(),
            })
    }
    fn push(&mut self, centre: DVec3, r: f64) -> Option<(DVec3, DVec3)> {
        Solid::push(self, centre.as_vec3(), r as f32).map(|(m, a)| (m.as_dvec3(), a.as_dvec3()))
    }
}
