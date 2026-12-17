//! Pressure in the snow, not geometry above it. Keep the last few hundred
//! metres of impressions in map coordinates. Only the square under the eye
//! is rasterised, in independently replaceable tiles of a wrapping texture.
use crate::chunks::scale_at;
use crate::explorer::{Gait, Stance};
use crate::rover::{self, Rover};
use crate::walker::Walker;
use glam::{DVec2, IVec2, Vec2, Vec3};
use std::collections::{HashSet, VecDeque};

const HISTORY: usize = 1536;
const TILE: f64 = 2.;
const COUNT: i32 = 16;
pub const SIDE: u32 = 96;
pub const SIZE: u32 = SIDE * COUNT as u32;
const WIDTH: f64 = TILE * COUNT as f64;

#[derive(Clone, Copy)]
struct Stamp {
    at: DVec2,
    // Ground metres per map metre, oriented along the boot or groove.
    axis: DVec2,
    tool: Tool,
}

#[derive(Clone, Copy)]
enum Tool {
    Boot,
    Ski { half: f32 },
    Tyre { half: f32, phase: f32, depth: f32 },
}

impl Stamp {
    fn radius(self) -> f64 {
        let width = match self.tool {
            Tool::Boot => 0.25,
            Tool::Ski { half } => half + 0.09,
            Tool::Tyre { half, .. } => half + 0.17,
        };
        f64::from(width) / self.axis.length()
    }

    fn press(self, across: f32, along: f32) -> f32 {
        let x = across.abs();
        if let Tool::Tyre { half, phase, depth } = self.tool {
            let pitch = std::f32::consts::TAU * rover::RADIUS / rover::LUGS as f32;
            let groove = (along + phase + x * 0.6).rem_euclid(pitch) < pitch * 0.4;
            let d = x.hypot((along.abs() - half).max(0.));
            return depth * if groove { 1. } else { 0.59 } * ((0.158 - d) / 0.045).clamp(0., 1.);
        }
        if let Tool::Ski { half } = self.tool {
            let d = x.hypot((along.abs() - half).max(0.));
            // The edges cut deeper, but not across the joins between segments.
            return (0.53 + 0.32 * (x / 0.05).powi(2).min(1.))
                * ((0.069 - d) / 0.023).clamp(0., 1.);
        }
        // Separate heel and forefoot, narrowing under the instep. The
        // transverse tread stops short of the continuous outer welt.
        let heel = x.hypot((along + 0.108).abs() * 1.36) - 0.069;
        let toe = x.hypot((along - along.clamp(0.044, 0.084)) * 1.08) - 0.079;
        let depth = if x < 0.052 && along.rem_euclid(0.053) < 0.019 {
            0.57
        } else {
            1.
        };
        depth * (0.5 - heel.min(toe) / 0.021).clamp(0., 1.)
    }

    fn paint(self, tile: IVec2, pixels: &mut [u8]) {
        let texel = TILE / f64::from(SIDE);
        let p = ((self.at - tile.as_dvec2() * TILE) / texel).as_vec2();
        let r = (self.radius() / texel) as f32;
        let axis = (self.axis * texel).as_vec2();
        let [left, bottom] = (p - r).max(Vec2::ZERO).as_uvec2().to_array();
        let [right, top] = (p + r).max(Vec2::ZERO).ceil().as_uvec2().to_array();
        for y in bottom..top.min(SIDE) {
            for x in left..right.min(SIDE) {
                let q = Vec2::new(x as f32, y as f32) + 0.5 - p;
                let pressure = self.press(q.perp_dot(axis), q.dot(axis));
                if let Some(v) = pixels.get_mut((y * SIDE + x) as usize) {
                    *v = (*v).max((pressure * 255.) as u8);
                }
            }
        }
    }
}

fn tile(at: DVec2) -> IVec2 {
    (at / TILE).floor().as_ivec2()
}

fn slot(t: IVec2) -> IVec2 {
    t.rem_euclid(IVec2::splat(COUNT))
}

fn map(v: Vec3) -> DVec2 {
    DVec2::new(f64::from(v.x), -f64::from(v.z))
}

#[derive(Default)]
pub struct Tracks {
    marks: VecDeque<Stamp>,
    previous: Option<(DVec2, f64, [DVec2; 2])>,
    axle: Option<(DVec2, [DVec2; 2], f32)>,
    corner: Option<IVec2>,
    dirty: HashSet<IVec2>,
}

impl Tracks {
    fn invalidate(&mut self, mark: Stamp) {
        let lo = tile(mark.at - mark.radius());
        let hi = tile(mark.at + mark.radius());
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                self.dirty.insert(slot(IVec2::new(x, y)));
            }
        }
    }

    fn add(&mut self, mark: Stamp) {
        if self.marks.len() == HISTORY
            && let Some(old) = self.marks.pop_front()
        {
            self.invalidate(old);
        }
        self.invalidate(mark);
        self.marks.push_back(mark);
    }

    /// Same ground contact and alternating side as the audible footfall.
    pub fn boot(&mut self, w: &Walker, gait: Gait, up: Vec3) {
        let at = DVec2::new(w.x(), w.y());
        let k = scale_at(at.x, at.y);
        let stance = Stance::new(*w, gait, up);
        self.add(Stamp {
            at: at + map(stance.center(gait.planted())) / k,
            axis: map(stance.facing * -stance.ground.z_axis).normalize() * k,
            tool: Tool::Boot,
        });
    }

    pub fn break_line(&mut self) {
        self.previous = None;
        self.axle = None;
    }

    /// The rear wheels leave two cuts. Follow the ground path, including
    /// lateral slip, and carry the tread phase through segment boundaries.
    fn press_axle(&mut self, at: DVec2, right: DVec2, depth: f32) {
        let k = scale_at(at.x, at.y);
        let pair = [-0.5, 0.5].map(|side| at + right * (side * f64::from(rover::TRACK) / k));
        let mut travelled = 0.;
        if let Some((last, wheels, phase)) = self.axle {
            let metres = (last.distance(at) * k) as f32;
            if metres < 0.25 {
                return;
            }
            if metres < 2. {
                travelled = phase + metres;
                for (a, b) in wheels.into_iter().zip(pair) {
                    if let Some(axis) = (b - a).try_normalize() {
                        self.add(Stamp {
                            at: (a + b) * 0.5,
                            axis: axis * k,
                            tool: Tool::Tyre {
                                half: (a.distance(b) * k * 0.5) as f32,
                                phase: phase + 0.5 * metres,
                                depth,
                            },
                        });
                    }
                }
            }
        }
        self.axle = Some((at, pair, travelled));
    }

    pub fn drive(&mut self, r: &Rover, blue: bool) {
        if blue || r.on_rock() {
            self.break_line();
            return;
        }
        let fore = crate::traverse::heading(r.yaw.into());
        let at = r.at - fore * (0.5 * f64::from(rover::WHEELBASE) / scale_at(r.at.x, r.at.y));
        self.press_axle(at, -fore.perp(), 1.);
    }

    /// Earlier supply runs, half filled with drift. Use the same pressure
    /// map as live tyres so fresh tracks cross and eventually retire them.
    pub fn apron(&mut self) {
        use glam::vec2;
        for [a, b, c, d] in [
            [
                vec2(-34., 23.),
                vec2(3., 23.),
                vec2(1., 21.),
                vec2(0., -13.),
            ],
            [
                vec2(38., 24.),
                vec2(8., 21.),
                vec2(5., 25.),
                vec2(-29., 20.),
            ],
            [
                vec2(21., 16.),
                vec2(20., 28.),
                vec2(3., 18.),
                vec2(-1., -12.),
            ],
        ] {
            for i in 0..=112 {
                let t = i as f32 / 112.;
                let m = b.lerp(c, t);
                let from = a.lerp(b, t).lerp(m, t);
                let to = m.lerp(c.lerp(d, t), t);
                let p = from.lerp(to, t);
                let right = (to - from).normalize().perp();
                let drift = 0.53 + 0.18 * (p.x * 2.3 + p.y * 1.4).sin();
                self.press_axle(
                    crate::port::map(p.x, p.y),
                    DVec2::new(right.x.into(), (-right.y).into()),
                    drift,
                );
            }
            self.break_line();
        }
    }

    /// Called even on the shortest airborne substep. Sample the plane only
    /// at a new cross-section; landings start a new line.
    pub fn ski(&mut self, w: &Walker, blue: bool, up: impl FnOnce() -> Vec3) {
        if !w.skis || !w.on.grounded || blue {
            self.break_line();
            return;
        }
        let at = DVec2::new(w.x(), w.y());
        if self
            .previous
            .is_some_and(|(last, ..)| at.distance(last) < 0.32)
        {
            return;
        }
        let k = scale_at(at.x, at.y);
        let stance = Stance::new(*w, Gait::default(), up());
        let pair = [-1., 1.].map(|side| at + map(stance.center(side)) / k);
        let Some((last, yaw, from)) = self.previous.replace((at, w.on.yaw, pair)) else {
            return;
        };
        if at.distance(last) > 1. || (yaw - w.on.yaw).cos() < 0.7 {
            return;
        }
        for (a, b) in from.into_iter().zip(pair) {
            let Some(axis) = (b - a).try_normalize() else {
                continue;
            };
            self.add(Stamp {
                at: (a + b) * 0.5,
                axis: axis * k,
                tool: Tool::Ski {
                    half: (a.distance(b) * k * 0.5) as f32,
                },
            });
        }
    }

    /// Replay only changed tiles and strips entering view. The GPU wraps
    /// at WIDTH map metres, so the other tiles never have to move.
    pub fn update(&mut self, x: f64, y: f64, mut upload: impl FnMut([u32; 2], &[u8])) -> [f32; 4] {
        if self.marks.is_empty() {
            return [0.; 4];
        }
        let corner = tile(DVec2::new(x, y)) - COUNT / 2;
        let previous = self.corner.replace(corner);
        if previous != Some(corner) || !self.dirty.is_empty() {
            let mut pixels = [0; (SIDE * SIDE) as usize];
            for j in 0..COUNT {
                for i in 0..COUNT {
                    let t = corner + IVec2::new(i, j);
                    let here = slot(t);
                    if previous.is_some_and(|p| {
                        (t - p).min_element() >= 0 && (t - p).max_element() < COUNT
                    }) && !self.dirty.contains(&here)
                    {
                        continue;
                    }
                    pixels.fill(0);
                    let center = (t.as_dvec2() + 0.5) * TILE;
                    for mark in &self.marks {
                        if (mark.at - center).abs().max_element() < TILE * 0.5 + mark.radius() {
                            mark.paint(t, &mut pixels);
                        }
                    }
                    upload((here.as_uvec2() * SIDE).to_array(), &pixels);
                }
            }
            self.dirty.clear();
        }
        [
            x.rem_euclid(WIDTH) as f32,
            y.rem_euclid(WIDTH) as f32,
            WIDTH.recip() as f32,
            (WIDTH * 0.5 - TILE) as f32,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person() -> Walker {
        let mut on = walk::Walker::new(glam::DVec3::ZERO, 0.);
        on.grounded = true;
        Walker {
            on,
            pitch: 0.,
            ski: Default::default(),
            skis: false,
        }
    }

    #[test]
    fn contact_matches_the_end_of_each_carved_groove() {
        let mut trail = Tracks::default();
        let mut w = person();
        w.skis = true;
        w.on.vel = glam::dvec3(4., 0., -12.);
        trail.ski(&w, false, || Vec3::Y);
        w.on.pos += w.on.vel * 0.04;
        trail.ski(&w, false, || Vec3::Y);
        let pose = crate::explorer::on_foot(
            &mut Vec::new(),
            w,
            0.,
            Vec3::Y,
            Gait::default(),
            None,
            &crate::render::Frustum::ALL,
        );
        let k = scale_at(w.x(), w.y());
        for [x, _, z, _] in pose.soles {
            let sole = DVec2::new(f64::from(x), -f64::from(z));
            assert!(
                trail.marks.iter().any(|m| {
                    let Tool::Ski { half } = m.tool else {
                        return false;
                    };
                    let end = (m.at - DVec2::new(w.x(), w.y())) * k
                        + m.axis.normalize() * f64::from(half);
                    end.distance(sole) < 0.015
                }),
                "no cut under {sole:?}"
            );
        }
    }

    #[test]
    fn each_boot_follows_its_own_contact_even_far_from_the_origin() {
        let mut trail = Tracks::default();
        let mut w = person();
        w.on.pos.x = -1_738_291.;
        let mut painted = HashSet::new();
        let mut gait = Gait::default();
        for side in [-1., 1.] {
            trail.boot(&w, gait, Vec3::Y);
            assert!(
                trail
                    .marks
                    .back()
                    .is_some_and(|m| (m.at.x - w.x()) * side > 0.1)
            );
            trail.update(w.x(), w.y(), |p, bytes| {
                if bytes.iter().any(|v| *v > 0) {
                    painted.insert(p);
                }
            });
            let before = w;
            w.on.pos.z -= 0.72;
            w.on.stride += 0.72;
            assert!(gait.advance(before, w));
        }
        assert!(!painted.is_empty());
        let mut touched = 0;
        trail.update(w.x(), w.y(), |_, _| touched += 1);
        assert_eq!(touched, 0, "moving the eye within a tile must not repaint");
        // A texture's width away, the same slots must show untouched snow.
        trail.update(w.x() + WIDTH, w.y(), |_, bytes| {
            assert!(bytes.iter().all(|v| *v == 0))
        });
        trail.update(w.x(), w.y(), |p, bytes| {
            if bytes.iter().any(|v| *v > 0) {
                painted.remove(&p);
            }
        });
        assert!(painted.is_empty(), "walking back lost a print");
    }

    #[test]
    fn a_jump_ice_or_change_of_kit_breaks_even_a_short_glide() {
        for (grounded, skis, blue) in [
            (false, true, false),
            (true, true, true),
            (true, false, false),
        ] {
            let mut trail = Tracks::default();
            let mut w = person();
            w.skis = true;
            trail.ski(&w, false, || Vec3::Y);
            w.on.grounded = grounded;
            w.skis = skis;
            w.on.pos.z -= 0.1;
            trail.ski(&w, blue, || Vec3::Y);
            w.on.grounded = true;
            w.skis = true;
            w.on.pos.z -= 0.4;
            trail.ski(&w, false, || Vec3::Y);
            assert!(trail.marks.is_empty());
            w.on.pos.z -= 0.5;
            trail.ski(&w, false, || Vec3::Y);
            assert_eq!(trail.marks.len(), 2);
            for side in [-1., 1.] {
                assert!(
                    trail
                        .marks
                        .iter()
                        .any(|m| m.at.x * side > 0.1 && m.at.y > 0.5)
                );
            }
        }
    }

    #[test]
    fn long_crossing_retires_oldest_marks_even_before_rendering() {
        let mut trail = Tracks::default();
        let mut w = person();
        for _ in 0..2 * HISTORY {
            trail.boot(&w, Gait::default(), Vec3::Y);
            w.on.pos.z -= 1.;
        }
        assert!(trail.marks.len() <= HISTORY && trail.dirty.len() <= (COUNT * COUNT) as usize);
        assert!(trail.marks.front().is_some_and(|m| m.at.y > 1.));
    }
}
