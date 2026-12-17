//! The hook: hyper-surf's one tool, with its numbers (there in metres,
//! here in Source units). Throw casts a claw from the eye along the aim,
//! falling, with no drag and none of the player's own speed, so the same
//! throw from the same spot lands in the same place; it bites the first
//! thing its arc meets in the field itself, which is what is drawn. Bitten,
//! the rope reels the player in to a rest and holds them swinging until
//! they let go, and letting go keeps every unit of speed.
//!
//! The rope only ever changes the velocity, before the body's tick moves
//! it: it never sets a position, so it cannot snap.

use crate::sets::fractal_surf::body::Body;
use glam::Vec3;

/// Source units in a metre.
pub const M: f32 = 1.0 / crate::sets::fractal_surf::body::U2M;
/// The throw: 110 m/s, falling at 7 m/s², for 2.5 s (about 275 m).
pub const SPEED: f32 = 110.0 * M;
pub const FALL: f32 = 7.0 * M;
pub const LIFE: f32 = 2.5;
/// The claw's ball.
pub const RADIUS: f32 = 0.18 * M;
/// The reel: 70 m/s² toward the bite, up to 40 m/s, a ceiling and never a
/// brake.
const PULL: f32 = 70.0 * M;
pub const PULL_SPEED: f32 = 40.0 * M;
/// Where the reel comes to rest, short of the bite.
pub const REST: f32 = 3.0 * M;
/// The reel eases to the rest over this long.
const SETTLE: f32 = 0.125;
/// Past its length the rope draws back at this much speed per unit over.
const TAKE_UP: f32 = 8.0;
/// The rope ties on this far above the hull's middle.
const TIE: f32 = 0.9 * M;
/// A rope pulling at least this much upward takes a standing player off
/// their feet (Source holds a slow riser to the ground).
const LIFTS: f32 = 0.5;
const LIFT_SPEED: f32 = 141.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hook {
    Stowed,
    /// In the air: where and how it left, and for how long.
    Flying {
        from: Vec3,
        vel: Vec3,
        t: f32,
    },
    /// Holding: the bite, and the rope's length (it only shortens).
    Bitten {
        anchor: Vec3,
        length: Option<f32>,
    },
}

/// Where a throw is `t` seconds on.
pub fn arc(from: Vec3, vel: Vec3, t: f32) -> Vec3 {
    from + vel * t - Vec3::Y * (0.5 * FALL * t * t)
}

/// The ball swept along its arc from `t0` to `t1` through the world
/// (`sweep`: a box of half-size `r` from a point by a displacement): when
/// and where it bites. The world it is swept through is the one drawn,
/// triangle for triangle, so a bite is always on something seen.
pub fn flight(
    sweep: &impl Fn(Vec3, Vec3, Vec3) -> crate::sets::fractal_surf::body::Trace,
    from: Vec3,
    vel: Vec3,
    t0: f32,
    t1: f32,
) -> Option<(f32, Vec3)> {
    // The arc in chords of at most a hundredth of a second.
    let steps = ((t1 - t0) / 0.01).ceil().max(1.0) as u32;
    for k in 0..steps {
        let (a, b) = (
            t0 + (t1 - t0) * k as f32 / steps as f32,
            t0 + (t1 - t0) * (k + 1) as f32 / steps as f32,
        );
        let (p, q) = (arc(from, vel, a), arc(from, vel, b));
        let t = sweep(p, q - p, Vec3::splat(RADIUS));
        if t.fraction < 1.0 || t.start_solid {
            return Some((a + (b - a) * t.fraction, t.end));
        }
    }
    None
}

/// How far along its arc a throw from `eye` along `aim` would bite, if it
/// would (the zoom's ring).
pub fn would_bite(
    sweep: &impl Fn(Vec3, Vec3, Vec3) -> crate::sets::fractal_surf::body::Trace,
    eye: Vec3,
    aim: Vec3,
) -> Option<f32> {
    flight(sweep, eye, aim * SPEED, 0.0, LIFE).map(|(t, _)| t * SPEED)
}

impl Hook {
    /// Throws from `eye` along `aim`, replacing whatever it was doing.
    pub fn throw(&mut self, eye: Vec3, aim: Vec3) {
        *self = Hook::Flying {
            from: eye,
            vel: aim.normalize_or(Vec3::NEG_Z) * SPEED,
            t: 0.0,
        };
    }

    pub fn let_go(&mut self) {
        *self = Hook::Stowed;
    }

    /// Where the claw is now, if it is out.
    pub fn claw(&self) -> Option<Vec3> {
        match *self {
            Hook::Stowed => None,
            Hook::Flying { from, vel, t } => Some(arc(from, vel, t)),
            Hook::Bitten { anchor, .. } => Some(anchor),
        }
    }

    pub fn bitten(&self) -> bool {
        matches!(self, Hook::Bitten { .. })
    }

    /// One tick, before the body's: the claw flies on, or the rope pulls.
    /// Returns true on the tick it bites.
    pub fn tick(
        &mut self,
        sweep: &impl Fn(Vec3, Vec3, Vec3) -> crate::sets::fractal_surf::body::Trace,
        body: &mut Body,
        dt: f32,
    ) -> bool {
        match *self {
            Hook::Stowed => false,
            Hook::Flying { from, vel, t } => {
                let t1 = (t + dt).min(LIFE);
                if let Some((_, anchor)) = flight(sweep, from, vel, t, t1) {
                    *self = Hook::Bitten {
                        anchor,
                        length: None,
                    };
                    true
                } else if t1 >= LIFE {
                    *self = Hook::Stowed;
                    false
                } else {
                    *self = Hook::Flying { from, vel, t: t1 };
                    false
                }
            }
            Hook::Bitten { anchor, length } => {
                let to_anchor = anchor - tie(body);
                let (v, length) = rope_step(body.vel, to_anchor, length, dt);
                body.vel = v;
                let up = to_anchor.normalize_or_zero().y;
                if body.ground.is_some() && up > LIFTS && to_anchor.length() > REST {
                    body.ground = None;
                    body.vel.y = body.vel.y.max(LIFT_SPEED);
                }
                *self = Hook::Bitten { anchor, length };
                false
            }
        }
    }
}

/// Where the rope ties on to the body.
pub fn tie(body: &Body) -> Vec3 {
    body.pos + Vec3::Y * (body.maxs().y * 0.5 + TIE)
}

/// One tick of the rope: the velocity after it, and the rope's length.
/// `to_anchor` runs from where the rope ties on to the bite.
fn rope_step(
    mut velocity: Vec3,
    to_anchor: Vec3,
    length: Option<f32>,
    dt: f32,
) -> (Vec3, Option<f32>) {
    let distance = to_anchor.length();
    if distance < 1e-3 {
        return (velocity, length);
    }
    let direction = to_anchor / distance;
    let length = length.map_or(distance, |l| l.min(distance)).max(REST);
    // Reel: the speed toward the bite is raised to the pull's ceiling, and
    // near the rest eased down to what arrives there rather than through.
    let along = velocity.dot(direction);
    let ceiling = PULL_SPEED.min((distance - REST).max(0.0) / SETTLE);
    if distance > REST {
        let pulled = (along + PULL * dt).min(ceiling);
        velocity += direction * (pulled - along).max(0.0);
    }
    if along > ceiling && distance < REST + SETTLE * PULL_SPEED {
        velocity -= direction * (along - ceiling);
    }
    // Taut: the player can swing round the bite and come closer, never
    // fall away. A fast swing drifts past the rope's length a hair a tick,
    // which is drawn back gently rather than in one tick.
    let along = velocity.dot(direction);
    let taut = (distance - length).max(0.0) * TAKE_UP;
    if distance >= length && along < taut {
        velocity += direction * (taut - along);
    }
    (velocity, Some(length))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    const DT: f32 = 0.01;
    const G: f32 = 800.0;

    /// A point under gravity on the rope: (distance to the bite, speed)
    /// each tick.
    fn swing(mut p: Vec3, mut v: Vec3, anchor: Vec3, secs: f32) -> Vec<(f32, f32)> {
        let mut length = None;
        let mut out = Vec::new();
        for _ in 0..(secs / DT) as usize {
            v.y -= G * DT;
            (v, length) = rope_step(v, anchor - p, length, DT);
            p += v * DT;
            out.push(((anchor - p).length(), v.length()));
        }
        out
    }

    /// Thrown straight up at a bite 30 m overhead, the reel arrives in
    /// well under two seconds, stops short of the bite rather than through
    /// it, and then hangs there.
    #[test]
    fn a_reel_arrives_and_hangs() {
        let ticks = swing(Vec3::ZERO, Vec3::ZERO, Vec3::Y * 30.0 * M, 6.0);
        let arrived = ticks.iter().position(|(d, _)| *d < REST + 0.5 * M);
        let arrived = arrived.unwrap_or(usize::MAX);
        assert!((arrived as f32) * DT < 1.6, "arrived after {arrived} ticks");
        for (d, _) in ticks.iter().skip(arrived) {
            assert!(
                (REST - M..REST + M).contains(d),
                "the hang drifted to {} m",
                d / M
            );
        }
    }

    /// Swinging in sideways under a bite, the rope never lets the player
    /// fall away from it, and the swing keeps its speed.
    #[test]
    fn a_swing_holds_and_keeps_its_speed() {
        let anchor = vec3(20.0, 20.0, 0.0) * M;
        let ticks = swing(Vec3::ZERO, Vec3::X * 40.0 * M, anchor, 4.0);
        let mut farthest = anchor.length();
        for (d, _) in &ticks {
            assert!(*d <= farthest + 0.5 * M, "fell away to {} m", d / M);
            farthest = farthest.min(d.max(REST));
        }
        let slowest = ticks.iter().map(|t| t.1).fold(f32::MAX, f32::min);
        assert!(slowest > 20.0 * M, "the swing bled to {} m/s", slowest / M);
    }

    /// A throw bites the surface its arc meets and nothing before it: a
    /// level throw at a wall 100 m off lands on the wall, a little under
    /// the aim (it falls 7 m/s²); one at open sky comes back.
    #[test]
    fn a_throw_bites_what_its_arc_meets() {
        use crate::sets::fractal_surf::body::{Brush, Solid};
        let wall = [Brush::cuboid(
            vec3(-1e5, -1e5, 100.0 * M),
            vec3(1e5, 1e5, 101.0 * M),
        )];
        let sweep = |a: Vec3, d: Vec3, r: Vec3| wall.trace(a, d, -r, r);
        let mut hook = Hook::Stowed;
        let mut body = Body::at(Vec3::ZERO);
        let eye = vec3(0.0, 64.0, 0.0);
        hook.throw(eye, Vec3::Z);
        let mut bit = None;
        for k in 0..300 {
            if hook.tick(&sweep, &mut body, DT) {
                bit = Some(k);
                break;
            }
        }
        let anchor = match hook {
            Hook::Bitten { anchor, .. } => anchor,
            _ => Vec3::NAN,
        };
        assert!(anchor.is_finite(), "no bite: {hook:?}");
        let secs = 100.0 / 110.0;
        assert!((bit.unwrap_or(0) as f32 * DT - secs).abs() < 0.03);
        assert!((anchor.z - (100.0 * M - RADIUS)).abs() < 1.0, "{anchor}");
        let drop = 0.5 * FALL * secs * secs;
        assert!((eye.y - anchor.y - drop).abs() < 0.05 * M, "{anchor}");
        assert_eq!(
            would_bite(&sweep, eye, Vec3::Z).map(|d| (d / M).round()),
            Some(100.0)
        );
        let none: [Brush; 0] = [];
        let sky = |a: Vec3, d: Vec3, r: Vec3| none.trace(a, d, -r, r);
        hook.throw(eye, Vec3::Y);
        for _ in 0..300 {
            hook.tick(&sky, &mut body, DT);
        }
        assert_eq!(hook, Hook::Stowed);
        assert_eq!(would_bite(&sky, eye, Vec3::Y), None);
    }
}
