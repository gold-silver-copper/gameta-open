//! Kestrel. The deck, threshold, furniture and approach share one local frame:
//! right / up / south in metres, origin on the linoleum. No interior scene swap.
use crate::chunks::scale_at;
use crate::cockpit::Shop;
use crate::render::{Finish, ThingVertex, View};
use crate::terrain::{Ground, Land};
use crate::traverse::{Line, START};
use crate::walker::{FOOTING, Walker};
use glam::{DVec2, Mat3, Vec3, dvec2, vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy)]
pub struct Hut {
    centre: DVec2,
    k: f64,
    floor: f32,
    drop: f32,
    pub line: Line,
    profile: [f32; 33],
}

pub enum Panel<'a> {
    Kit,
    Wind(&'a [f32]),
    Spires(&'a crate::spires::Trip),
}

const RADIO: DVec2 = DVec2::new(-1.5, -2.1);
const PORCH: DVec2 = DVec2::new(0., -9.);

impl Hut {
    pub fn build(s: &mut impl Land, line: Line) -> Self {
        let k = scale_at(START.x, START.y);
        let centre = START + dvec2(2.5, -15.) / k;
        let mut snow = |x: i32, z: i32| {
            let p = centre + dvec2(f64::from(x), f64::from(-z)) / k;
            s.ground(p.x, p.y, FOOTING).h
        };
        // Bearers sit above the highest point under the module. Sink the
        // last slat into the snow; walkers step on whichever is higher.
        let mut floor = snow(0, 0);
        for x in -3..=3 {
            for z in -3..=3 {
                floor = floor.max(snow(x, z));
            }
        }
        floor += 0.32;
        Self {
            centre,
            k,
            floor,
            drop: floor - snow(0, -8) + 0.18,
            line,
            profile: std::array::from_fn(|i| {
                let p = START.lerp(line.mast(), i as f64 / 32.);
                s.ground(p.x, p.y, FOOTING).h
            }),
        }
    }

    pub fn drop_to_mast(self) -> f32 {
        self.profile
            .first()
            .zip(self.profile.last())
            .map_or(0., |(a, b)| a - b)
    }

    /// Read the first slope too steep for the cat from the same section
    /// as the pinned chart. Allow stopping room even on level approaches.
    pub fn outside_leg(self, grade_limit: f64) -> f64 {
        let length = self.line.mast().distance(START) * self.k;
        let step = length / (self.profile.len() - 1) as f64;
        let safe = self
            .profile
            .iter()
            .zip(self.profile.iter().skip(1))
            .take_while(|(a, b)| f64::from((*a - *b).abs()) <= step * grade_limit)
            .count();
        (length - step * safe as f64).max(50.)
    }

    fn map(self, local: DVec2) -> DVec2 {
        self.centre + dvec2(local.x, -local.y) / self.k
    }

    fn local(self, p: DVec2) -> DVec2 {
        let d = (p - self.centre) * self.k;
        dvec2(d.x, -d.y)
    }

    fn at(self, w: Walker) -> DVec2 {
        self.local(dvec2(w.x(), w.y()))
    }

    pub fn start(self, s: &mut impl Land) -> Option<Walker> {
        let p = self.map(dvec2(0., -0.16));
        let mut w = Walker::set_down(&mut Deck(self, s, None), p.x, p.y, 0.)?;
        w.pitch = -0.21;
        Some(w)
    }

    pub fn inside(self, w: Walker) -> bool {
        self.at(w).abs().max_element() < 3.
    }

    pub fn at_radio(self, w: Walker) -> bool {
        self.inside(w) && self.at(w).distance(RADIO) < 2.55
    }

    pub fn map_exit(self) -> DVec2 {
        self.map(PORCH)
    }

    pub fn bearing_to_door(self, w: Walker) -> DVec2 {
        let p = self.at(w);
        self.map(if self.inside(w) {
            RADIO
        } else if p.x.abs() < 1.2 && p.y >= -9.6 && p.y < -2.9 {
            dvec2(0., -1.)
        } else {
            PORCH
        })
    }

    pub fn on_deck(self, w: Walker) -> bool {
        let p = self.at(w);
        self.inside(w) || (p.x.abs() < 1.1 && (-8.0..=-3.).contains(&p.y))
    }

    pub fn covers(self, p: DVec2, margin: f64) -> bool {
        let q = self.local(p);
        p.distance(self.line.mast()) * self.k < 0.55 + margin
            || q.abs().max_element() < 3.2 + margin
            || (q.x.abs() < 1.2 + margin && q.y > -8. - margin && q.y < margin)
    }

    pub fn origin(self, x: f64, y: f64, h: f64) -> Vec3 {
        let p = self.local(dvec2(x, y));
        vec3(-p.x as f32, (f64::from(self.floor) - h) as f32, -p.y as f32)
    }

    pub fn faces(
        self,
        out: &mut Vec<ThingVertex>,
        view: &View,
        panel: Panel<'_>,
        tension: f32,
        clip: &crate::render::Frustum,
    ) {
        let origin = self.origin(view.x, view.y, view.h);
        // Includes the aerial, its camera-facing halo and the entire ramp.
        if origin.length() > 2000. || !clip.sphere(origin, 20_f32.max(11. + self.drop.abs())) {
            return;
        }
        let mut m = Shop {
            origin,
            axes: Mat3::IDENTITY,
            out,
        };
        // A vermilion insulated shell and a cream fascia. The cutouts in
        // the north wall are real: the driver sees the radio from outside.
        m.part(vec3(0., -0.55, 0.), vec3(6.1, 1.07, 6.1), IRON);
        m.part(vec3(0., 1.4, 3.), vec3(6.1, 2.8, 0.16), RED);
        m.part(vec3(0., 2.82, 0.), vec3(6.46, 0.22, 6.46), CREAM);
        m.part(vec3(0., 3., 0.), vec3(6.38, 0.15, 6.38), SNOW);
        m.part(vec3(0., 2.52, -3.), vec3(6., 0.56, 0.16), RED);
        for side in [-1., 1.] {
            side_wall(&mut m, side);
            m.part(vec3(1.98 * side, 0.54, -3.), vec3(2.16, 1.08, 0.16), RED);
            for x in [1., 2.88] {
                m.part(vec3(x * side, 1.64, -3.), vec3(0.22, 1.24, 0.16), RED);
            }
            m.part(vec3(1.95 * side, 1.65, -3.), vec3(0.052, 1.2, 0.12), IRON);
            m.part(vec3(1.95 * side, 1.06, -3.), vec3(1.89, 0.075, 0.35), CREAM);
            m.part(vec3(0.92 * side, 1.12, -3.), vec3(0.11, 2.24, 0.31), CREAM);
            // Hooded door lamps and the black seals of the storm door.
            m.part(
                vec3(0.93 * side, 2.54, -3.16),
                vec3(0.31, 0.055, 0.19),
                IRON,
            );
            m.part(vec3(0.93 * side, 2.46, -3.12), vec3(0.21, 0.1, 0.11), LAMP);
            m.part(
                vec3(0.855 * side, 1.12, -3.09),
                vec3(0.027, 2.24, 0.072),
                IRON,
            );
            for y in [0.35, 1.88] {
                m.part(vec3(0.93 * side, y, -3.16), vec3(0.096, 0.16, 0.028), IRON);
                m.part(vec3(0.91 * side, y, -3.18), vec3(0.038, 0.16, 0.026), CREAM);
            }
            m.part(vec3(3.09 * side, 0.84, 0.), vec3(0.04, 0.22, 6.1), CREAM);
        }
        // No distance switch on the silhouette, windows or ramp: the
        // same geometry has to read all the way through the approach.
        aerial(&mut m);
        windsock(&mut m, view.wind, tension);
        // Inclined duckboard with captive rope handrails.
        let pitch = -(self.drop / 5.).atan();
        m.axes = Mat3::from_rotation_x(pitch);
        m.origin = origin + vec3(0., 0., -3.);
        let length = 5.0 / pitch.cos();
        for i in 0..23 {
            m.panelled(
                vec3(0., -0.054, -length * (i as f32 + 0.5) / 23.),
                vec3(2.14, 0.108, length / 23. - 0.014),
                if i % 2 == 0 { WOOD } else { PINE },
                Finish::Timber,
            );
        }
        for side in [-1., 1.] {
            for i in 0..=3 {
                let foot = vec3(side, 0., -i as f32 * length / 3.);
                m.part(foot + Vec3::Y * 0.32, vec3(0.07, 1.14, 0.07), RED);
                m.part(foot + Vec3::Y * 0.73, vec3(0.08, 0.14, 0.08), CREAM);
                if i == 3 {
                    // Paired guide lights mark the foot of the ramp.
                    m.part(foot + Vec3::Y * 0.92, vec3(0.16, 0.08, 0.16), IRON);
                    m.part(foot + Vec3::Y * 1.03, vec3(0.12, 0.16, 0.12), LAMP);
                    m.part(foot + Vec3::Y * 1.13, vec3(0.16, 0.04, 0.16), RED);
                }
            }
            m.part(
                vec3(side, 0.88, -length * 0.5),
                vec3(0.05, 0.05, length),
                CREAM,
            );
        }
        m.origin = origin;
        m.axes = Mat3::from_rotation_y(PI);
        m.part(vec3(0., 2.48, 3.09), vec3(1.49, 0.33, 0.039), IRON);
        m.legend(vec3(0., 2.48, 3.12), "KESTREL", 0.19, CREAM);
        m.axes = Mat3::IDENTITY;
        m.legend(vec3(0., 2.48, -2.9), "KESTREL", 0.19, CREAM);
        m.part(vec3(0., -0.03, 0.), vec3(6., 0.06, 6.), [0.078, 0.16, 0.15]);
        for i in -5..=5 {
            m.panelled(
                vec3(i as f32 * 0.51, 2.65, 0.),
                vec3(0.068, 0.13, 5.88),
                WOOD,
                Finish::Timber,
            );
        }
        for side in [-1., 1.] {
            for i in -9..=9 {
                m.panelled(
                    vec3(side * 2.91, 0.86, i as f32 * 0.3),
                    vec3(0.06, 1.72, 0.294),
                    if i % 3 == 0 { PINE } else { WOOD },
                    Finish::Timber,
                );
            }
            m.part(vec3(0., 2.46, side * 1.38), vec3(1.48, 0.08, 0.28), IRON);
            m.part(vec3(0., 2.38, side * 1.38), vec3(1.36, 0.095, 0.22), LAMP);
        }
        mittens(&mut m);
        // Two blankets, folded back above the pillows.
        m.part(vec3(0., 0.01, -2.1), vec3(1.24, 0.02, 1.43), IRON);
        for i in -5..=5 {
            m.part(
                vec3(0., 0.025, -2.1 + i as f32 * 0.12),
                vec3(1.2, 0.015, 0.074),
                [0.082, 0.093, 0.097],
            );
        }
        for h in [0.47, 1.5] {
            m.panelled(
                vec3(2.32, h - 0.12, 0.78),
                vec3(1.05, 0.13, 2.35),
                WOOD,
                Finish::Timber,
            );
            m.panelled(
                vec3(2.32, h, 0.78),
                vec3(0.99, 0.16, 2.27),
                CREAM,
                Finish::Wool,
            );
            m.panelled(
                vec3(2.32, h + 0.05, 0.54),
                vec3(1.03, 0.18, 1.65),
                TEAL,
                Finish::Wool,
            );
            for z in [-0.1, 0., 1.16, 1.26] {
                m.panelled(
                    vec3(2.32, h + 0.09, z),
                    vec3(1.04, 0.12, 0.051),
                    CREAM,
                    Finish::Wool,
                );
            }
            m.panelled(
                vec3(2.32, h + 0.13, 1.66),
                vec3(0.72, 0.14, 0.37),
                SNOW,
                Finish::Wool,
            );
        }
        for z in [-0.39, 1.95] {
            m.part(vec3(1.84, 1.01, z), vec3(0.072, 2.02, 0.072), IRON);
        }
        // The stove, flue and firebox at the back of the hut.
        m.part(vec3(-2.28, 0.48, 2.23), vec3(0.86, 0.96, 0.83), IRON);
        m.part(vec3(-2.28, 2.32, 2.3), vec3(0.2, 3., 0.2), IRON);
        for i in -3..=3 {
            m.part(
                vec3(-2.28 + i as f32 * 0.09, 0.52, 1.81),
                vec3(0.05, 0.31, 0.035),
                [4., 0.63, 0.025],
            );
        }
        let trace = if let Panel::Wind(trace) = panel {
            trace
        } else {
            &[]
        };
        bench(&mut m, matches!(panel, Panel::Kit), trace);
        if !matches!(panel, Panel::Spires(trip) if !trip.complete()) {
            camera(&mut m);
        }
        // Visible straight through the open door long before the threshold.
        m.axes = Mat3::from_rotation_y(PI);
        m.origin = origin + vec3(0., 1.51, 2.86);
        if let Panel::Spires(trip) = panel {
            trip.pin(&mut m);
        } else {
            section(&mut m, self.line, &self.profile);
        }
        m.origin = origin;
        m.axes = Mat3::IDENTITY;
        // The walls form a convex shell. A ray enters once and exits
        // once, so draw the inside faces first: even transparent panes
        // write depth. Sorting by wall or pane centre fails at corners.
        for outside in [false, true] {
            let mut pane = |centre: Vec3, right: Vec3, height: f32| {
                let up = Vec3::Y * height;
                let outward = right.cross(up);
                if (outward.dot(origin + centre) < 0.) == outside {
                    m.pane(
                        centre,
                        if outside { right } else { -right },
                        up,
                        Finish::Window,
                    );
                }
            };
            for side in [-1., 1.] {
                for x in [1.53, 2.37] {
                    pane(vec3(side * x, 1.66, -3.), -Vec3::X * 0.42, 0.58);
                }
                pane(vec3(3. * side, 2.11, 0.), -Vec3::Z * (1.8 * side), 0.39);
            }
        }
        // A soft point spread, on the lens itself. The depth buffer and
        // the same optical range as the land still cut off the light.
        let distance = (origin + BEACON).length();
        let radius = 1.08 + (distance * 0.007).min(3.5);
        m.pane(
            BEACON,
            view.axes.x_axis * radius,
            view.axes.y_axis * radius,
            Finish::Beacon,
        );
    }
}

// The east return sees the long side before it can see the open door.
// A high ribbon of glass looks over the top bunk, lit by the actual room.
fn side_wall(m: &mut Shop<'_>, side: f32) {
    let x = 3. * side;
    m.part(vec3(x, 0.86, 0.), vec3(0.16, 1.72, 6.1), RED);
    m.part(vec3(x, 2.65, 0.), vec3(0.16, 0.30, 6.1), RED);
    for end in [-1., 1.] {
        m.part(vec3(x, 2.11, end * 2.425), vec3(0.16, 0.78, 1.25), RED);
        m.part(
            vec3(x, 2.11 + end * 0.39, 0.),
            vec3(0.29, 0.068, 3.82),
            CREAM,
        );
    }
    for post in -2..=2 {
        m.part(
            vec3(x, 2.11, post as f32 * 0.90),
            vec3(0.20, 0.78, 0.062),
            IRON,
        );
    }
    // Clamping strips on the insulated panels, below the snow cap.
    for seam in -3..=3 {
        m.part(
            vec3(x + side * 0.09, 0.86, seam as f32 * 0.92),
            vec3(0.035, 1.68, 0.05),
            RED,
        );
    }
}

const BEACON: Vec3 = vec3(1.63, 12.1, -1.63);

// A tapered radio tower. Four legs carry the cross head; broad bands
// survive the drive better than the old single wire disappearing in snow.
fn aerial(m: &mut Shop<'_>) {
    let at = |i: i32, x: f32, z: f32| {
        let half = 1.04 - i as f32 * 0.158;
        vec3(
            BEACON.x + half * x,
            3.03 + i as f32 * 1.56,
            BEACON.z + half * z,
        )
    };
    for i in 0..5 {
        let paint = if i % 2 == 0 { RED } else { CREAM };
        for (x, z) in [(1., 1.), (1., -1.), (-1., -1.), (-1., 1.)] {
            let a = at(i, x, z);
            m.rod(a, at(i + 1, x, z), 0.086, paint);
            m.rod(a, at(i, z, -x), 0.064, paint);
            m.rod(a, at(i + 1, z, -x), 0.044, paint);
        }
    }
    m.part(BEACON - Vec3::Y * 1.23, vec3(1.36, 0.18, 1.36), IRON);
    m.part(BEACON - Vec3::Y * 0.79, vec3(0.57, 0.75, 0.57), CREAM);
    m.part(BEACON - Vec3::Y * 0.41, vec3(0.83, 0.1, 0.83), IRON);
    m.part(BEACON, vec3(0.70, 0.76, 0.70), [6., 0.44, 0.035]);
    m.part(BEACON + Vec3::Y * 0.42, vec3(0.84, 0.10, 0.84), RED);
}

// Set forward of the flue and clear of the tower even at full extension.
// The two silhouettes should read separately from the eastern approach.
const SOCK_POLE: Vec3 = vec3(0.22, 7.85, 2.83);

fn windsock(m: &mut Shop<'_>, [x, z]: [f32; 2], tension: f32) {
    let pole = SOCK_POLE;
    let downwind = vec3(x, 0., z).normalize_or(Vec3::X);
    let across = Vec3::Y.cross(downwind);
    m.rod(pole - Vec3::Y * 4.84, pole + Vec3::Y * 0.48, 0.072, IRON);
    let mouth = pole + downwind * 0.58;
    m.rod(pole, mouth, 0.048, CREAM);
    m.part(mouth, Vec3::splat(0.14), LAMP);
    let point = |i: i32, j: i32| {
        let u = i as f32 / 5.;
        let (s, c) = (j as f32 * TAU / 8.).sin_cos();
        let radius = 0.52 - 0.28 * u;
        let sag = (1. - tension * tension) * 2.96 * u * u;
        mouth + downwind * ((0.46 + 2.24 * tension) * u) - Vec3::Y * sag
            + (across * c + Vec3::Y * s) * radius
    };
    for i in 0..5 {
        // The lamp inside the throat shows through the fabric, dimmer
        // at the tail. Components above one carry light in the dark.
        let glow = 0.46 / (1. + 0.48 * i as f32);
        let stripe = if i % 2 == 0 {
            [1. + glow, 0.13, 0.015]
        } else {
            [1. + glow, 1. + 0.6 * glow, 0.91]
        };
        for j in 0..8 {
            m.face(
                [
                    point(i, j),
                    point(i, j + 1),
                    point(i + 1, j + 1),
                    point(i + 1, j),
                ],
                stripe,
                Finish::Wool,
            );
        }
    }
}

fn mittens(m: &mut Shop<'_>) {
    let origin = m.origin;
    // A pair left drying, tied together so one cannot go astray.
    m.panelled(
        vec3(1.93, 0.88, -2.88),
        vec3(1.77, 0.095, 0.08),
        WOOD,
        Finish::Timber,
    );
    for x in [1.29, 1.82, 2.35] {
        m.rod(vec3(x, 0.88, -2.85), vec3(x, 0.92, -2.74), 0.017, IRON);
    }
    for side in [-1., 1.] {
        m.origin = origin + vec3(1.82, 0.925, -2.75);
        m.axes = Mat3::from_rotation_z(side * 0.32);
        m.rod(Vec3::ZERO, vec3(0., -0.29, 0.), 0.008, CREAM);
        m.axes = Mat3::IDENTITY;
        m.origin += vec3(side * 0.09, -0.28, 0.);
        m.panelled(
            vec3(0., -0.126, 0.),
            vec3(0.15, 0.26, 0.092),
            TEAL,
            Finish::Wool,
        );
        m.panelled(
            vec3(0., -0.26, 0.),
            vec3(0.113, 0.044, 0.078),
            TEAL,
            Finish::Wool,
        );
        m.panelled(
            vec3(0., -0.018, 0.),
            vec3(0.163, 0.089, 0.106),
            IRON,
            Finish::Wool,
        );
        for y in [-0.014, -0.04] {
            m.part(vec3(0., y, 0.054), vec3(0.16, 0.012, 0.006), CREAM);
        }
        m.axes = Mat3::from_rotation_z(side * 0.52);
        m.panelled(
            vec3(side * 0.016, -0.169, 0.012),
            vec3(0.068, 0.118, 0.074),
            TEAL,
            Finish::Wool,
        );
    }
    m.origin = origin;
    m.axes = Mat3::IDENTITY;
}

/// Paper section pinned above the bunks. The descent is exaggerated, as on
/// a survey section, but the break of grade comes from this trip's ground.
fn section(m: &mut Shop<'_>, line: Line, profile: &[f32; 33]) {
    m.panelled(Vec3::ZERO, vec3(2.45, 1.47, 0.075), WOOD, Finish::Timber);
    m.part(vec3(0., 0., 0.045), vec3(2.31, 1.33, 0.015), CREAM);
    for i in -4..=4 {
        m.part(
            vec3(i as f32 * 0.25, -0.05, 0.055),
            vec3(0.006, 0.91, 0.003),
            PINE,
        );
        m.part(
            vec3(0., i as f32 * 0.1125 - 0.05, 0.055),
            vec3(2., 0.006, 0.003),
            PINE,
        );
    }
    m.legend(vec3(0., 0.515, 0.06), line.name(), 0.086, TEAL);
    let low = profile.iter().copied().fold(f32::INFINITY, f32::min);
    let high = profile.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let y = |h| -0.46 + 0.82 * (h - low) / (high - low).max(1.);
    for (i, (&a, &b)) in profile.iter().zip(profile.iter().skip(1)).enumerate() {
        let x = i as f32 / 16. - 1.;
        m.rod(
            vec3(x, y(a), 0.07),
            vec3(x + 0.0625, y(b), 0.07),
            0.009,
            TEAL,
        );
    }
    for side in [-1., 1.] {
        m.disc(vec3(side * 1.08, 0.59, 0.067), 0.025, RED);
    }
    m.legend(vec3(-0.68, -0.575, 0.06), "SNOWCAT", 0.059, IRON);
    m.legend(
        vec3(0.76, -0.575, 0.06),
        if line == Line::North { "SKIS" } else { "WALK" },
        0.059,
        RED,
    );
}

/// Ground queries for the boots, not the land renderer. The opening has room
/// for shoulders and the ramp walls have thickness even at ski speed.
pub struct Deck<'a, L>(pub Hut, pub &'a mut L, pub Option<DVec2>);
impl<L: Land> Land for Deck<'_, L> {
    fn ground(&mut self, x: f64, y: f64, spacing: f32) -> Ground {
        let mut g = self.1.ground(x, y, spacing);
        let p = self.0.local(dvec2(x, y));
        if p.abs().max_element() <= 3.2 || (p.x.abs() <= 1.24 && (-8.0..=-3.).contains(&p.y)) {
            let t = ((-p.y - 3.) / 5.).clamp(0., 1.) as f32;
            g.h = g.h.max(self.0.floor - self.0.drop * t);
        }
        g
    }

    fn blocked(&self, x: f64, y: f64) -> bool {
        let p = self.0.local(dvec2(x, y));
        let outer = p.abs().max_element();
        let side = p.x.abs();
        let wall = (2.67..3.32).contains(&outer) && !(side < 0.65 && p.y < 0.);
        let rail = (0.73..1.28).contains(&side) && (-8.15..-3.).contains(&p.y);
        let desk = p.x < -0.72 && p.y < -1.7;
        let stove = p.x < -1.57 && p.y > 1.55;
        let bunks = p.x > 1.5 && (-0.68..2.25).contains(&p.y);
        let mast = self
            .2
            .is_some_and(|at| dvec2(x, y).distance_squared(at) * self.0.k * self.0.k < 0.55 * 0.55);
        wall || rail || mast || (outer < 3. && (desk || stove || bunks)) || self.1.blocked(x, y)
    }
}

type Paint = [f32; 3];
const RED: Paint = [0.76, 0.062, 0.017];
const TEAL: Paint = [0.035, 0.21, 0.23];
const IRON: Paint = [0.035, 0.045, 0.051];
const WOOD: Paint = [0.49, 0.225, 0.096];
const PINE: Paint = [0.62, 0.33, 0.14];
const CREAM: Paint = [0.88, 0.76, 0.5];
const SNOW: Paint = [0.8, 0.89, 0.97];
const LAMP: Paint = [4., 2.6, 1.15];

// Folded plate camera on the receiver: vulcanite, brass and glass.
fn camera(m: &mut Shop<'_>) {
    let p = vec3(-2.12, 1.527, -2.52);
    let brass = [0.76, 0.45, 0.16];
    m.part(p, vec3(0.40, 0.24, 0.21), IRON);
    for side in [-1., 1.] {
        m.part(p + Vec3::Y * side * 0.108, vec3(0.41, 0.025, 0.22), brass);
        m.part(
            p + vec3(0.15 * side, 0.138, 0.),
            vec3(0.056, 0.035, 0.06),
            IRON,
        );
    }
    let lens = p + Vec3::Z * 0.109;
    m.disc(lens, 0.093, brass);
    m.disc(lens + Vec3::Z * 0.006, 0.078, IRON);
    m.disc(lens + Vec3::Z * 0.012, 0.058, [0.018, 0.10, 0.16]);
    m.disc(lens + vec3(-0.024, 0.022, 0.016), 0.012, CREAM);
}

fn bench(m: &mut Shop<'_>, kit: bool, trace: &[f32]) {
    m.part(vec3(-1.94, 0.42, -2.5), vec3(1.76, 0.83, 0.79), TEAL);
    m.panelled(
        vec3(-1.94, 0.87, -2.46),
        vec3(1.86, 0.09, 0.9),
        PINE,
        Finish::Timber,
    );
    for h in [0.17, 0.42, 0.67] {
        m.panelled(
            vec3(-1.94, h, -2.091),
            vec3(1.68, 0.23, 0.034),
            WOOD,
            Finish::Timber,
        );
        m.part(vec3(-1.94, h, -2.06), vec3(0.19, 0.034, 0.044), IRON);
    }
    // Hammered enamel receiver, slide-rule tuner and knurled knobs.
    m.part(vec3(-2.24, 1.16, -2.59), vec3(0.89, 0.49, 0.48), IRON);
    m.part(vec3(-2.24, 1.16, -2.34), vec3(0.85, 0.46, 0.026), TEAL);
    m.part(vec3(-2.24, 1.28, -2.32), vec3(0.65, 0.104, 0.023), LAMP);
    for i in -12..=12 {
        m.part(
            vec3(-2.24 + i as f32 * 0.025, 1.295, -2.304),
            vec3(0.005, if i % 3 == 0 { 0.06 } else { 0.03 }, 0.01),
            IRON,
        );
    }
    m.part(vec3(-2.14, 1.28, -2.30), vec3(0.009, 0.11, 0.01), RED);
    for i in [-1., 0., 1.] {
        let p = vec3(-2.24 + i * 0.28, 1.067, -2.29);
        m.disc(p, 0.089, IRON);
        m.disc(p + Vec3::Z * 0.002, 0.063, CREAM);
        m.part(p + vec3(0., 0.037, 0.006), vec3(0.008, 0.043, 0.01), IRON);
    }
    if kit {
        m.part(
            vec3(-1.46, 1.085, -2.34),
            vec3(0.54, 0.34, 0.32),
            [0.98, 0.35, 0.015],
        );
        m.part(vec3(-1.46, 1.12, -2.34), vec3(0.55, 0.027, 0.33), IRON);
        m.part(vec3(-1.46, 1.28, -2.34), vec3(0.21, 0.07, 0.054), IRON);
        m.legend(vec3(-1.46, 1.023, -2.17), "WIND", 0.065, IRON);
        // Enamel flask with screw cap, packed alongside the indicator.
        m.part(vec3(-1.14, 1.065, -2.67), vec3(0.117, 0.3, 0.117), RED);
        m.part(vec3(-1.14, 1.245, -2.67), vec3(0.123, 0.073, 0.123), CREAM);
        m.part(vec3(-1.14, 1.15, -2.67), vec3(0.12, 0.04, 0.12), CREAM);
    } else if !trace.is_empty() {
        // The strip chart on the wall is this outing's measured wind run.
        m.part(vec3(-1.45, 1.44, -2.63), vec3(0.69, 0.7, 0.03), CREAM);
        m.legend(vec3(-1.45, 1.71, -2.6), "M/S", 0.058, IRON);
        for i in 0..=8 {
            m.part(
                vec3(-1.45, 1.17 + 0.055 * i as f32, -2.61),
                vec3(0.63, 0.002, 0.004),
                WOOD,
            );
            m.part(
                vec3(-1.75 + 0.075 * i as f32, 1.39, -2.61),
                vec3(0.002, 0.44, 0.004),
                WOOD,
            );
        }
        let point = |i: usize, v: f32| {
            vec3(
                -1.75 + i as f32 * 0.6 / trace.len() as f32,
                1.17 + v.min(40.) * 0.011,
                -2.59,
            )
        };
        for (i, (&a, &b)) in trace.iter().zip(trace.iter().skip(1)).enumerate() {
            m.rod(point(i, a), point(i + 1, b), 0.005, RED);
        }
    }
}

/// A three-cup head. Driven by the integral of wind speed, not the clock.
pub fn recorder(out: &mut Vec<ThingVertex>, base: Vec3, phase: f32) {
    let mut m = Shop {
        origin: base,
        axes: Mat3::IDENTITY,
        out,
    };
    m.part(vec3(0., 1.37, 0.), vec3(0.57, 0.62, 0.53), CREAM);
    m.part(vec3(0., 1.37, 0.28), vec3(0.5, 0.54, 0.034), TEAL);
    m.legend(vec3(0., 1.53, 0.31), "M/S", 0.079, CREAM);
    m.disc(vec3(0., 1.31, 0.31), 0.13, IRON);
    m.disc(vec3(0., 1.31, 0.32), 0.105, CREAM);
    m.part(vec3(0., 2.5, 0.), vec3(1.8, 0.053, 0.05), IRON);
    m.part(vec3(-0.88, 2.82, 0.), vec3(0.04, 0.67, 0.04), IRON);
    m.origin += vec3(-0.88, 3.12, 0.);
    for i in 0..3 {
        m.axes = Mat3::from_rotation_y(phase + i as f32 * TAU / 3.);
        m.part(vec3(0.2, 0., 0.), vec3(0.4, 0.023, 0.023), IRON);
        m.part(vec3(0.4, 0., 0.), vec3(0.16, 0.16, 0.09), RED);
        m.disc(vec3(0.4, 0., 0.05), 0.072, IRON);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windsock_extends_downwind_and_lifts_clear_of_the_roof() {
        for i in 0..16 {
            let (x, z) = (i as f32 * TAU / 16.).sin_cos();
            let wind = vec3(x, 0., z);
            let (mut reach, mut low) = (0., 0.);
            for load in [0., 0.3, 0.6, 0.9, 1.] {
                let mut out = Vec::new();
                let mut m = Shop {
                    origin: Vec3::ZERO,
                    axes: Mat3::IDENTITY,
                    out: &mut out,
                };
                windsock(&mut m, [x, z], load);
                let mut far = 0.0_f32;
                let mut bottom = f32::INFINITY;
                for v in out.iter().filter(|v| v.finish == Finish::Wool as u32) {
                    let p = Vec3::from(v.pos);
                    let along = (p - SOCK_POLE).dot(wind);
                    assert!(along > 0. && p.y > 3.8);
                    assert!(Vec3::from(v.normal).is_normalized());
                    far = far.max(along);
                    bottom = bottom.min(p.y);
                }
                assert!(far > reach && bottom >= low);
                (reach, low) = (far, bottom);
            }
        }
    }
}
