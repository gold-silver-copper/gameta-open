//! Field tractor. Local axes are right, up, aft; origin between the tracks.
use crate::render::{Finish, ThingVertex, View};
use crate::terrain::Land;
use crate::traverse::Cat;
use glam::{DVec2, DVec3, Mat3, Vec3, vec3};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

use crate::fleet::{ALLOY, GLASS, IVORY, LAMP, Model, ORANGE, RUBBER, STEEL};

const WHIP: f32 = 0.62;
pub const AERIAL_TOP: f32 = 2.83 + WHIP * 0.5;

impl Model<'_> {
    fn track(&mut self, side: f32, travel: f64) {
        let x = 0.9 * side;
        // The black web behind the road wheels and the end sprockets.
        self.part([x, 0.46, 0.], [0.54, 0.73, 3.38], RUBBER);
        for wheel in -2..=2 {
            let centre = vec3(1.18 * side, 0.46, wheel as f32 * 0.845);
            let spoke = |i: f32| {
                let (s, c) = (i * TAU / 12.).sin_cos();
                vec3(0., c, s * side)
            };
            for i in 0..12 {
                let a = spoke(i as f32);
                let b = spoke((i + 1) as f32);
                for (inner, outer, depth, color) in [
                    (0.28, 0.403, 0., RUBBER),
                    (0.21, 0.28, 0.01, STEEL),
                    (0.09, 0.21, 0.02, ALLOY),
                ] {
                    let p = centre + Vec3::X * depth * side;
                    self.quad(
                        [p + a * inner, p + a * outer, p + b * outer, p + b * inner],
                        color,
                    );
                }
            }
            self.part([1.2 * side, 0.46, centre.z], [0.06, 0.19, 0.19], STEEL);
        }
        // Continuous shoes. On the contact patch the belt moves aft at road speed.
        let pitch = BELT / SHOES as f32;
        let phase = travel.rem_euclid(f64::from(pitch)) as f32;
        for i in 0..SHOES {
            let (pos, n) = belt(i as f32 * pitch + phase);
            let p = pos + vec3(x, 0.46, 0.);
            let along = Vec3::X.cross(n);
            self.solid(p, Vec3::X * 0.324, n * 0.038, along * pitch * 0.50, RUBBER);
            self.solid(
                p + n * 0.048,
                Vec3::X * 0.35,
                n * 0.017,
                along * 0.032,
                STEEL,
            );
        }
    }

    fn body(&mut self, pulse: f32) {
        // Roller fairlead, tow cable drum and two bearing blocks.
        self.part([0., 0.86, -2.32], [0.89, 0.18, 0.12], RUBBER);
        self.tube(
            vec3(-0.34, 0.86, -2.34),
            vec3(0.34, 0.86, -2.34),
            0.095,
            ALLOY,
        );
        for s in [-1., 1.] {
            self.part([s * 0.37, 0.86, -2.34], [0.09, 0.26, 0.20], STEEL);
            self.part([s * 0.59, 0.86, -2.30], [0.09, 0.154, 0.04], IVORY);
            // Boot steps and hand holds project over, not through, the belts.
            self.part([s * 1.16, 1.11, -0.23], [0.26, 0.055, 0.68], STEEL);
            for k in -3..=3 {
                self.part(
                    [s * 1.16, 1.145, -0.23 + k as f32 * 0.09],
                    [0.23, 0.016, 0.026],
                    ALLOY,
                );
            }
            for y in [1.32, 1.81] {
                self.part([s * 1.075, y, -0.78], [0.13, 0.045, 0.045], STEEL);
            }
            self.part([s * 1.13, 1.565, -0.78], [0.04, 0.53, 0.04], IVORY);
        }
        // Outside exhaust stack; perforated heat shield clears the load.
        self.tube(vec3(-1., 1.19, 0.83), vec3(-1., 2.85, 0.83), 0.068, RUBBER);
        self.tube(vec3(-1., 2.82, 0.83), vec3(-1., 2.96, 1.04), 0.066, STEEL);
        self.tube(vec3(-1., 1.45, 0.83), vec3(-1., 2.51, 0.83), 0.097, ALLOY);
        for k in 0..9 {
            let y = 1.52 + k as f32 * 0.11;
            self.tube(vec3(-1., y, 0.83), vec3(-1., y + 0.04, 0.83), 0.102, STEEL);
        }
        self.part([0., 0.68, 0.], [1.5, 0.59, 4.08], STEEL);
        self.part([0., 1.02, 0.], [2.46, 0.14, 4.38], ORANGE);
        self.part([0., 1.34, -0.29], [2.02, 0.52, 3.76], ORANGE);
        self.part([0., 1.16, -0.29], [2.04, 0.09, 3.78], IVORY);
        // Raked panoramic cab, rubber gaskets and a split windscreen.
        let rake = vec3(0., 0.43, 0.136);
        self.solid(vec3(0., 2., -0.61), Vec3::X, rake, Vec3::Z * 1.24, RUBBER);
        for s in [-1., 1.] {
            for (z, len) in [(-1.28, 0.89), (-0.24, 1.02), (0.46, 0.18)] {
                self.solid(
                    vec3(s, 2., z),
                    Vec3::X * 0.013,
                    rake * 0.88,
                    Vec3::Z * len * 0.5,
                    GLASS,
                );
            }
            for z in [-1.81, -0.79, 0.58] {
                self.solid(
                    vec3(s, 2., z),
                    Vec3::X * 0.032,
                    rake,
                    Vec3::Z * 0.041,
                    ORANGE,
                );
            }
            for end in [-1., 1.] {
                self.solid(
                    vec3(0.48 * s, 2., -0.61 + end * 1.24),
                    Vec3::X * 0.44,
                    rake * 0.88,
                    Vec3::Z * 0.012,
                    GLASS,
                );
            }
            self.part([s * 1.11, 1.93, -1.54], [0.28, 0.036, 0.036], STEEL);
            self.part([s * 1.23, 2., -1.54], [0.14, 0.26, 0.072], RUBBER);
            // Removable engine screen ahead of the door. A chalk-white
            // service stencil lives on the sliding panel, below the glass.
            self.part([s * 1.013, 1.394, -1.472], [0.024, 0.316, 0.849], RUBBER);
            for k in -4..=4 {
                self.part(
                    [s * 1.035, 1.394, -1.472 + k as f32 * 0.09],
                    [0.035, 0.277, 0.038],
                    STEEL,
                );
            }
            self.part([s * 1.015, 1.393, -0.201], [0.024, 0.367, 1.067], RUBBER);
            self.part([s * 1.026, 1.393, -0.201], [0.019, 0.334, 1.019], ORANGE);
            self.stencil(vec3(s * 1.042, 1.39, -0.32), "T 12", 0.164, IVORY);
            self.part([s * 1.043, 1.452, 0.155], [0.051, 0.069, 0.178], STEEL);
            self.part([s * 1.068, 1.452, 0.155], [0.026, 0.035, 0.147], ALLOY);
            self.sill(vec3(s * 1.239, 1.01, -0.388), 3.499);
            self.part([s * 1.032, 1.98, -1.067], [0.033, 0.704, 0.034], STEEL);
            self.part([s * 0.904, 2.576, -1.724], [0.261, 0.079, 0.137], RUBBER);
            self.part(
                [s * 0.904, 2.576, -1.798],
                [0.211, 0.042, 0.038],
                ([1.3, 0.21, 0.04], Finish::Enamel),
            );
            self.part([s * 0.79, 1.36, -2.17], [0.36, 0.23, 0.06], RUBBER);
            self.part([s * 0.79, 1.36, -2.21], [0.28, 0.16, 0.04], LAMP);
            // Deck tie rails, stop lamps, rear work lights.
            for z in [0.86, 1.47, 2.02] {
                self.part([s * 1.12, 1.42, z], [0.045, 0.68, 0.045], STEEL);
            }
            self.part([s * 1.12, 1.76, 1.44], [0.048, 0.048, 1.25], ALLOY);
            self.part([s * 0.9, 1.04, 2.2], [0.43, 0.18, 0.08], RUBBER);
            self.part(
                [s * 0.9, 1.04, 2.25],
                [0.32, 0.106, 0.048],
                ([1.52, 0.018, 0.005], Finish::Enamel),
            );
            self.part([s * 0.81, 2.61, 0.59], [0.24, 0.15, 0.18], STEEL);
            self.part([s * 0.81, 2.61, 0.69], [0.18, 0.10, 0.04], LAMP);
        }
        for i in -4..=4 {
            self.part([i as f32 * 0.112, 1.37, -2.18], [0.062, 0.28, 0.04], STEEL);
        }
        self.part([0., 0.86, -2.2], [2.19, 0.15, 0.19], STEEL);
        self.part([0., 0.72, 2.14], [0.32, 0.14, 0.29], ALLOY);
        self.part([0., 2.48, -0.49], [2.2, 0.135, 2.72], IVORY);
        self.part([0., 2.58, -0.91], [1.04, 0.09, 0.84], ALLOY);
        self.part([0., 2.63, -0.91], [0.89, 0.048, 0.73], IVORY);
        self.part([0., 2.61, 0.28], [0.23, 0.13, 0.23], STEEL);
        self.part(
            [0., 2.76, 0.28],
            [0.186, 0.19, 0.186],
            (
                [2.1 + 12.0 * pulse, 0.55 + 4.0 * pulse, 0.01],
                Finish::Enamel,
            ),
        );
        self.part(
            [-0.91, AERIAL_TOP - WHIP * 0.5, -0.24],
            [0.024, WHIP, 0.024],
            STEEL,
        );
        // Strapped sample case and two fuel cans on the aft deck.
        self.part([0., 1.32, 1.87], [1.86, 0.49, 0.58], STEEL);
        self.part(
            [-0.36, 1.79, 1.41],
            [1.05, 0.41, 1.15],
            ([0.046, 0.218, 0.262], Finish::Enamel),
        );
        self.part([-0.36, 2., 1.41], [1.08, 0.08, 1.18], ALLOY);
        for x in [-0.69, -0.03] {
            self.part([x, 1.81, 1.41], [0.076, 0.48, 1.21], RUBBER);
        }
        for x in [0.46, 0.79] {
            self.part(
                [x, 1.83, 1.64],
                [0.3, 0.51, 0.64],
                ([0.86, 0.41, 0.018], Finish::Enamel),
            );
            self.part([x, 2.1, 1.6], [0.078, 0.084, 0.38], STEEL);
        }
        for y in [1.22, 1.33, 1.44] {
            self.part([0., y, 2.17], [1.27, 0.046, 0.064], RUBBER);
        }
    }
}

const HULL_RADIUS: f32 = 4.;
const HALF_BELT: f32 = 3.38 + PI * 0.4;
pub const BELT: f32 = 2. * HALF_BELT;
pub const SHOES: usize = 48;

fn belt(distance: f32) -> (Vec3, Vec3) {
    let d = distance.rem_euclid(HALF_BELT);
    let side = if distance.rem_euclid(BELT) < HALF_BELT {
        1.
    } else {
        -1.
    };
    let (s, c) = ((d - 3.38).max(0.) / 0.4).sin_cos();
    let n = vec3(0., -c, s) * side;
    (Vec3::Z * (d.min(3.38) - 1.69) * side + n * 0.4, n)
}

pub fn faces(
    out: &mut Vec<ThingVertex>,
    view: &View,
    cat: &Cat,
    pulse: f32,
    clip: &crate::render::Frustum,
) {
    let offset = cat.offset(view.x, view.y).as_vec2();
    let origin = vec3(offset.x, (cat.h - view.h) as f32, offset.y);
    // Includes the raked glass, roof lamps and moving belt shoes.
    if origin.length() > 2000. || !clip.sphere(origin, HULL_RADIUS) {
        return;
    }
    let axes = Mat3::from_rotation_y(-cat.yaw as f32)
        * Mat3::from_rotation_x(cat.pitch as f32)
        * Mat3::from_rotation_z(cat.roll as f32);
    let start = out.len();
    let mut model = Model { out, origin, axes };
    model.body(pulse);
    for side in [-1., 1.] {
        model.track(side, cat.belt_travel(side));
    }
    if let Some(speed) = cat.impact {
        model.crumple(start, speed, -cat.roll as f32);
    }
}

// Keep the four edges in map precision. Each cross-section costs four
// ground samples once, even if we spend a long time skiing back along it.
struct Print {
    at: DVec2,
    metres: f64,
    tracks: Option<[[DVec3; 2]; 2]>,
}

#[derive(Default)]
pub struct Trail(VecDeque<Print>);

impl Trail {
    pub fn step(&mut self, s: &mut impl Land, cat: &Cat, blue: bool) {
        self.record(s, DVec2::new(cat.x, cat.y), cat.yaw, blue);
    }

    fn record(&mut self, s: &mut impl Land, at: DVec2, yaw: f64, blue: bool) {
        let k = crate::chunks::scale_at(at.x, at.y);
        let metres = if let Some(last) = self.0.back() {
            let d = at.distance(last.at) * k;
            if d < 0.36 {
                return;
            }
            last.metres + d
        } else {
            0.
        };
        let right = DVec2::new(yaw.cos(), -yaw.sin()) / k;
        let mut snow = !blue;
        let tracks = (!blue).then(|| {
            [-0.9, 0.9].map(|centre| {
                [-0.36, 0.36].map(|edge| {
                    let p = at + right * (centre + edge);
                    let g = s.ground(p.x, p.y, crate::walker::FOOTING);
                    snow &= !g.sea && g.rock < 0.5;
                    DVec3::new(p.x, f64::from(g.h) + 0.015, -p.y)
                })
            })
        });
        self.0.push_back(Print {
            at,
            metres,
            tracks: tracks.filter(|_| snow),
        });
        while self.0.front().is_some_and(|p| metres - p.metres > 800.) {
            self.0.pop_front();
        }
    }

    pub fn faces(&self, out: &mut Vec<ThingVertex>, view: &View) {
        let k = crate::chunks::scale_at(view.x, view.y);
        let eye = DVec3::new(view.x, view.h, -view.y);
        let local = |p: DVec3| ((p - eye) * DVec3::new(k, 1., k)).as_vec3();
        for (a, b) in self.0.iter().zip(self.0.iter().skip(1)) {
            let (Some(start), Some(end)) = (&a.tracks, &b.tracks) else {
                continue;
            };
            let range = a.at.distance_squared(DVec2::new(view.x, view.y)) * k * k;
            if range > 240. * 240. {
                continue;
            }
            for (&from, &to) in start.iter().zip(end) {
                let [l, r] = from.map(local);
                let [u, v] = to.map(local);
                let n = (r - l).cross(u - l).normalize_or_zero();
                // Don't draw twisted ribbons after a stationary pivot.
                if n.y.abs() < 0.7 || (v - u).dot(r - l) < 0.3 {
                    continue;
                }
                let normal = (n * n.y.signum()).to_array();
                let mut strip = |[a, b, c, d]: [Vec3; 4], color: [f32; 3]| {
                    let corners = if n.y > 0. {
                        [a, b, c, a, c, d]
                    } else {
                        [a, d, c, a, c, b]
                    };
                    out.extend(corners.map(|p| ThingVertex {
                        pos: p.to_array(),
                        normal,
                        color,
                        finish: Finish::Track as u32,
                        ..Default::default()
                    }));
                };
                // At walking distance pick out the transverse grouser marks
                // and the lips of loose powder pushed up beside the belts.
                let packed = [0.57, 0.68, 0.79];
                if range < 32. * 32. {
                    let rib = Vec3::Y * 0.012;
                    let a = l.lerp(u, 0.78);
                    let b = r.lerp(v, 0.78);
                    strip([l, r, b, a], packed);
                    strip([a, b, v, u], [0.39, 0.5, 0.62]);
                    strip(
                        [l + (l - r) * 0.1 + rib, l, u, u + (u - v) * 0.1 + rib],
                        [0.92, 0.96, 1.],
                    );
                    strip(
                        [r, r + (r - l) * 0.1 + rib, v + (v - u) * 0.1 + rib, v],
                        [0.92, 0.96, 1.],
                    );
                } else {
                    strip([l, r, v, u], packed);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trail_follows_snow_without_bridging_bare_ground_or_resampling_at_rest()
    -> Result<(), &'static str> {
        #[derive(Default)]
        struct Slope(usize);
        impl Land for Slope {
            fn ground(&mut self, x: f64, y: f64, _: f32) -> crate::terrain::Ground {
                self.0 += 1;
                crate::terrain::Ground {
                    h: (0.1 * x + 0.2 * y) as f32,
                    rock: if y < 0. { 1. } else { 0. },
                    ..Default::default()
                }
            }
        }
        let mut land = Slope::default();
        let mut trail = Trail::default();
        for y in -1..=1 {
            trail.record(&mut land, DVec2::new(0., y as f64), 0., y == 0);
        }
        assert!(trail.0.iter().take(2).all(|p| p.tracks.is_none()));
        let calls = land.0;
        trail.record(&mut land, DVec2::Y, 0., false);
        assert_eq!(calls, land.0);
        for y in 2..1200 {
            trail.record(&mut land, DVec2::new(0., y as f64), 0., false);
        }
        let first = trail.0.front().ok_or("missing first print")?;
        let last = trail.0.back().ok_or("missing last print")?;
        assert!(first.at.y > 0. && (798.0..=800.).contains(&(last.metres - first.metres)));
        let [left, right] = last.tracks.ok_or("missing tracks on snow")?;
        for p in left {
            assert!(p.x < 0.);
        }
        for p in right {
            assert!(p.x > 0.);
        }
        for p in left.into_iter().chain(right) {
            assert!((0.0..0.03).contains(&(p.y - (0.1 * p.x - 0.2 * p.z))));
        }
        Ok(())
    }

    #[test]
    fn shoes_run_backwards_at_road_speed_and_close_the_loop() {
        let (p, n) = belt(1.);
        assert!((belt(2.).0 - p - Vec3::Z).length() < 1e-5);
        assert!(n.dot(Vec3::Y) < -0.99);
        for i in 0..100 {
            let d = i as f32 / 10.;
            let (p, n) = belt(d);
            assert!((belt(d + BELT).0 - p).length() < 1e-5);
            assert!((belt(d + 0.001).0 - p).length() < 0.0011);
            assert!(n.is_normalized());
        }
    }

    #[test]
    fn tilted_tractor_has_valid_lit_faces_and_ground_contact() {
        let mut out = Vec::new();
        let axes = Mat3::from_rotation_x(0.34) * Mat3::from_rotation_z(-0.18);
        let mut model = Model {
            out: &mut out,
            origin: Vec3::ZERO,
            axes,
        };
        model.body(0.0);
        model.track(-1., -9.);
        model.track(1., 10.);
        assert!(out.iter().all(|v| Vec3::from(v.pos).length() < HULL_RADIUS));
        let mut low = f32::INFINITY;
        for [a, b, c] in out.as_chunks::<3>().0 {
            let p = Vec3::from(a.pos);
            low = low.min(p.dot(axes.y_axis));
            let normal = (Vec3::from(b.pos) - p)
                .cross(Vec3::from(c.pos) - p)
                .normalize();
            assert!(normal.dot(a.normal.into()) > 0.999);
        }
        assert!(low.abs() < 0.02);
    }
}
