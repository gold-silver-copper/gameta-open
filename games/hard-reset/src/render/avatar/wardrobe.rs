//! The exposed garment is the surface, not a second competing skin. Each
//! leg, sleeve and finger has a common cross section through its joint.

use super::{Avatar, Cloth, Gait, Look, Mat, Pen, Quat, Ring, Vec3, cloth, finish, v};
use crate::api::{Base, Belt, Weave};
use std::f32::consts::FRAC_PI_2;

// Match the existing object-space surface responses in scene.wgsl.
fn fabric(weave: Weave, auto: Look) -> Look {
    let mat = match weave {
        Weave::Auto => return auto,
        Weave::Cotton => 21,
        Weave::Canvas => Mat::Fabric as u8,
        Weave::Nylon => Mat::Plastic as u8,
        Weave::Wool => Mat::Carpet as u8,
        Weave::Denim => 20,
        Weave::Leather => Mat::Leather as u8,
        Weave::Rubber => Mat::Rubber as u8,
    };
    Look { mat, ..auto }
}

#[derive(Clone, Copy)]
pub struct Suit<'a> {
    pub av: &'a Avatar,
    pub h: f32,
    pub build: f32,
    pub rot: Quat,
    pub spine: Quat,
    pub pelvis: Vec3,
    pub neck: Vec3,
    pub hip: f32,
    pub gait: Gait,
}

pub struct Foot {
    pub goal: Vec3,
    pub q: Quat,
    pub side: f32,
}

/// Transport a section along the limb without introducing twist at a bend.
fn along(q: Quat, to: Vec3) -> Quat {
    let from = q * Vec3::Y;
    Quat::from_rotation_arc(from, to.normalize_or(from)) * q
}

impl Suit<'_> {
    pub fn shoulder(&self) -> f32 {
        self.h * (0.091 + 0.021 * self.build)
    }

    fn base(&self) -> Look {
        let av = self.av;
        let auto = match av.outfit.base {
            Base::Shirt if av.jacket == 0 => Look::new(cloth(av.textile), av.shirt),
            Base::Sweater => Look::new(Mat::Carpet, av.shirt),
            _ => finish(21, av.shirt),
        };
        fabric(av.outfit.top, auto)
    }

    fn coat(&self) -> Look {
        if self.av.jacket == 0 {
            self.base()
        } else {
            Look::new(cloth(self.av.textile), self.av.coat)
        }
    }

    fn trim(&self) -> Look {
        Look::new(Mat::Leather, self.av.trim)
    }

    fn thigh(&self) -> f32 {
        self.h * (0.041 + self.build * 0.012)
    }

    fn waist(&self, t: f32, width: f32, depth: f32) -> Ring {
        let q = self
            .rot
            .slerp(self.spine, (t * 2.0 + self.gait.prone).clamp(0.0, 1.0));
        let size = (self.hip + self.thigh()) * 1.03;
        Ring::new(
            self.pelvis.lerp(self.neck, t),
            q,
            size * width,
            depth * self.h * (0.051 + self.build * 0.019),
        )
    }

    fn belt(&self) -> Ring {
        self.waist(0.10, 0.93, 1.0)
    }

    pub fn sole_scale(av: &Avatar) -> f32 {
        if av.outfit.shoes { 0.91 } else { 1.0 }
    }

    pub fn leg(&self, mesh: &mut Cloth, p: &mut Pen, foot: Foot, knee: Vec3, ankle: Vec3) {
        let hip = self.pelvis + self.rot * Vec3::X * (foot.side * self.hip);
        let a = along(self.rot, hip - knee);
        let b = along(a, knee - ankle);
        let r = self.thigh();
        let outfit = self.av.outfit;
        let pants = fabric(outfit.bottom, finish(20, self.av.pants));
        let dark = pants.toward(Vec3::ZERO, 0.33);
        let shin = |t, w: f32, d: f32| Ring::new(ankle.lerp(knee, t), b, w * r, d * r);
        let thigh = |t, w: f32, d: f32| Ring::new(knee.lerp(hip, t), a, w * r, d * r);
        let ankle_cut = if outfit.shoes { 0.084 } else { 0.20 };
        let cuff = shin(ankle_cut, 0.58, 0.63);
        let belt = self.belt();
        // Only one surface between each pair of sections. For shorts the
        // lower leg ends inside a folded hem, not a second pair of trousers.
        let joint = b.slerp(a, 0.5);
        let seam = if outfit.shorts {
            let sock = shin(ankle_cut + 0.075, 0.52, 0.55);
            mesh.loft(
                &[cuff, shin(ankle_cut + 0.064, 0.57, 0.59), sock],
                32,
                finish(21, self.av.trim),
            );
            let edge = thigh(0.26, 0.73, 0.80);
            mesh.loft(
                &[
                    sock,
                    shin(0.42, 0.55, 0.60),
                    shin(0.64, 0.69, 0.75),
                    shin(0.78, 0.66, 0.70),
                    shin(0.90, 0.61, 0.64),
                    Ring::new(knee, joint, 0.63 * r, 0.71 * r),
                    thigh(0.12, 0.66, 0.72),
                    edge,
                ],
                32,
                finish(18, self.av.skin),
            );
            let hem = thigh(0.31, 0.88, 0.94);
            mesh.loft(&[edge, thigh(0.25, 0.89, 0.95), hem], 32, dark);
            hem
        } else {
            let edge = thigh(0.20, 0.76, 0.80);
            mesh.loft(
                &[
                    cuff,
                    shin(0.26, 0.66, 0.66),
                    shin(0.29, 0.60, 0.62),
                    shin(0.41, 0.64, 0.69),
                    shin(0.66, 0.76, 0.84),
                    shin(0.82, 0.69, 0.78),
                    shin(0.91, 0.71, 0.73),
                    Ring::new(knee, joint, 0.72 * r, 0.8 * r),
                    thigh(0.10, 0.74, 0.79),
                    thigh(0.16, 0.78, 0.83),
                    edge,
                ],
                32,
                pants,
            );
            edge
        };
        let rings = [
            seam,
            thigh(0.36, 0.82, 0.89),
            thigh(0.65, 0.93, 1.02),
            thigh(0.78, 0.99, 1.08),
            self.waist(-0.016, 1.0, 1.07),
            belt,
        ];
        // Split the waistband into two D-shaped cuts. Each outer arc shares
        // the belt's angular samples; the two inner arcs meet along the same
        // dipped inseam. No separate pelvis or capped hip under the coat.
        let down = (self.pelvis - self.neck).normalize_or(Vec3::NEG_Y);
        mesh.cut(&rings, 32, pants, |row, j, s, c| {
            let edge = if s * foot.side < 0.0 {
                belt.at(0.0, c) + down * (s.abs() * r * 1.48)
            } else {
                belt.at(s, c)
            };
            match rings.len() - j {
                1 => edge,
                2 => {
                    let full = thigh(0.78, 0.99, 1.08).at(s, c);
                    let side = (s * foot.side * 2.0).clamp(0.0, 1.0);
                    full.lerp(edge, 0.55).lerp(row.at(s, c), side * 0.74)
                }
                _ => row.at(s, c),
            }
        });
        let pocket = knee.lerp(hip, if outfit.shorts { 0.52 } else { 0.45 })
            + a * Vec3::X * (r * foot.side * 0.84);
        if self.av.jacket != 2 {
            p.cube(pocket, v(0.13, 0.68, 0.52) * r, a, dark);
            p.cube(
                pocket + a * v(0.07 * foot.side, 0.55, 0.0) * r,
                v(0.12, 0.14, 0.54) * r,
                a,
                pants,
            );
        }
        let shoe = outfit.shoes;
        let upper = if shoe { Mat::Fabric } else { Mat::Leather };
        let boot = fabric(outfit.footwear, Look::new(upper, self.av.boots));
        let sole = Look::new(Mat::Rubber, if shoe { 0xdedcca } else { 0x20232c });
        let h = self.h;
        let q = foot.q;
        let length = Self::sole_scale(self.av);
        let row = |y, z: f32, w: f32, d: f32| {
            Ring::new(
                ankle + q * v(0.0, y, z * length) * h,
                q,
                w * h,
                d * h * length,
            )
        };
        let welt = row(-0.038, -0.036, 0.033, 0.08);
        let base = row(-0.05, -0.036, 0.033, 0.08);
        let sole_shape = |r: Ring, _: usize, s: f32, c: f32| r.at(s * (1.0 + c * c * 0.35), c);
        mesh.cut(
            &[row(-0.05, -0.036, 0.001, 0.001), base, welt],
            32,
            sole,
            sole_shape,
        );
        let rim = shin(ankle_cut - 0.01, 0.69, 0.71);
        let vamp = if shoe {
            let stripe = row(-0.027, -0.036, 0.034, 0.08);
            mesh.cut(&[welt, stripe], 32, self.trim(), sole_shape);
            stripe
        } else {
            welt
        };
        mesh.cut(
            &[
                vamp,
                row(if shoe { -0.024 } else { -0.029 }, -0.036, 0.032, 0.079),
                row(-0.019, -0.035, 0.031, 0.075),
                row(-0.012, -0.028, 0.030, 0.064),
                row(-0.005, -0.014, 0.029, 0.047),
                row(0.006, -0.005, 0.028, 0.038),
                Ring::new(
                    ankle.lerp(knee, ankle_cut * 0.55),
                    b.slerp(q, 0.45),
                    r * 0.65,
                    r * 0.71,
                ),
                rim,
            ],
            32,
            boot,
            sole_shape,
        );
        mesh.cut(
            &[rim, shin(ankle_cut + 0.013, 0.69, 0.73), cuff],
            32,
            self.trim(),
            |row, j, s, c| {
                if j == 0 {
                    sole_shape(row, j, s, c)
                } else {
                    row.at(s, c)
                }
            },
        );
        for i in 0..4 {
            let t = i as f32;
            let z = (-0.042 - 0.012 * t) * length;
            let twist = if shoe {
                0.28 * (1.0 - 2.0 * (i % 2) as f32)
            } else {
                0.0
            };
            p.cube(
                ankle + q * v(0.0, 0.005 - t * 0.0058, z) * h,
                v(0.016, 0.002, 0.003) * h,
                q * Quat::from_rotation_y(twist),
                sole,
            );
        }
        if self.gait.ski > 0.015 {
            self.ski(mesh, p, q, ankle);
        }
    }

    fn ski(&self, mesh: &mut Cloth, p: &mut Pen, q: Quat, ankle: Vec3) {
        let h = self.h;
        let t = self.gait.ski;
        let runner = q * Quat::from_rotation_x(-FRAC_PI_2);
        let section = |z: f32, y: f32, w: f32| {
            let at = ankle + q * v(0.0, -0.05 + (y - 0.018) * t, -z * t) * h;
            Ring::new(at, runner, h * w * t, h * 0.005 * t)
        };
        let tip = section(0.41, 0.004, 0.038);
        mesh.loft(
            &[
                section(-0.38, 0.018, 0.001),
                section(-0.36, 0.003, 0.033),
                section(-0.31, 0.0, 0.036),
                section(0.0, 0.0, 0.029),
                section(0.31, 0.0, 0.036),
                tip,
            ],
            12,
            Look::new(Mat::Plastic, self.av.trim),
        );
        mesh.loft(
            &[
                tip,
                section(0.46, 0.019, 0.032),
                section(0.49, 0.047, 0.001),
            ],
            12,
            Look::new(Mat::Plastic, self.av.coat),
        );
        for z in [0.038, -0.107] {
            p.cube(
                ankle + q * v(0.0, -0.051, z * Self::sole_scale(self.av)) * h,
                v(0.033, 0.014, 0.017) * h * t,
                q,
                Look::new(Mat::Metal, 0x6b7889),
            );
        }
    }

    fn waistband(
        &self,
        mesh: &mut Cloth,
        p: &mut Pen,
        belt: Ring,
        high: Ring,
        metal: Look,
    ) -> Ring {
        let Self {
            av, h, rot, spine, ..
        } = *self;
        let trim = self.trim();
        let utility = av.outfit.belt == Belt::Utility;
        if av.outfit.belt == Belt::Bare {
            mesh.loft(
                &[belt, high],
                32,
                fabric(av.outfit.bottom, finish(20, av.pants)),
            );
            high
        } else if av.jacket == 2 && !utility {
            belt
        } else {
            let buckle = if utility {
                let band = self.waist(0.135, 0.97, 1.08);
                mesh.loft(&[belt, band, high], 32, trim.toward(Vec3::ZERO, 0.45));
                let axis = rot.slerp(spine, (0.27 + self.gait.prone).min(1.0));
                for side in [-1.0, 1.0] {
                    let q = axis * Quat::from_rotation_y(-side * 0.46);
                    let anchor = band.at(0.61 * side, 0.793) - q * Vec3::Z * h * 0.011;
                    let row = |y: f32, w: f32, d: f32| {
                        Ring::new(anchor + q * Vec3::Y * h * y, q, w * h, d * h)
                    };
                    let lip = row(0.012, 0.023, 0.017);
                    mesh.loft(
                        &[
                            row(-0.03, 0.001, 0.001),
                            row(-0.026, 0.021, 0.014),
                            row(-0.016, 0.023, 0.016),
                            lip,
                        ],
                        12,
                        trim.toward(Vec3::ZERO, 0.30),
                    );
                    mesh.loft(
                        &[
                            lip,
                            row(0.014, 0.024, 0.019),
                            row(0.023, 0.022, 0.017),
                            row(0.026, 0.001, 0.001),
                        ],
                        12,
                        trim,
                    );
                    p.cube(
                        anchor + q * v(0.0, 0.009, -0.017) * h,
                        v(0.005, 0.008, 0.002) * h,
                        q,
                        metal,
                    );
                }
                band.at(0.0, 1.0)
            } else {
                mesh.loft(&[belt, high], 32, trim);
                belt.at(0.0, 1.0).lerp(high.at(0.0, 1.0), 0.5)
            };
            p.cube(buckle, v(0.016, 0.009, 0.004) * h, spine, metal);
            high
        }
    }

    pub fn trunk(&self, mesh: &mut Cloth, p: &mut Pen, knees: [Vec3; 2]) {
        let Self {
            h,
            av,
            spine,
            rot,
            neck,
            pelvis,
            ..
        } = *self;
        let wide = self.shoulder();
        let depth = h * (0.051 + self.build * 0.019);
        let waist = (self.hip + self.thigh()) * 1.03;
        let line = |t: f32, w: f32, d: f32| {
            let q = rot.slerp(spine, (t * 2.0 + self.gait.prone).clamp(0.0, 1.0));
            Ring::new(pelvis.lerp(neck, t), q, w, d * depth)
        };
        let belt = self.belt();
        let high = self.waist(0.17, 0.91, 0.98);
        let yoke = line(0.87, wide * 1.07, 0.98);
        let lapel = line(0.96, wide * 0.75, 0.72);
        let collar = line(1.0, h * 0.039, 0.63);
        let style = self.coat();
        let shade = style.toward(Vec3::ZERO, 0.32);
        let trim = self.trim();
        let metal = Look::new(Mat::Metal, 0xc3c7ce);
        if av.jacket == 2 {
            // Cut the front up to the zip and leave the back long. The
            // two tails fit around the thighs even on a high step.
            let [left, right] = knees;
            let mid = (left + right) * 0.5;
            let q = along(rot, pelvis - mid);
            let delta = (right - left) * 0.5;
            let hem = |t: f32| {
                let axis = rot.slerp(q, (t * 2.7 + self.gait.prone).min(1.0));
                let side = (rot * Vec3::X * self.hip).lerp(delta, t);
                let radius = self.thigh() * (1.22 + t * 0.26);
                let width = side.dot(axis * Vec3::X).abs() + radius;
                let depth = side.dot(axis * Vec3::Z).abs() + radius * 1.10;
                Ring::new(pelvis.lerp(mid, t), axis, width, depth)
            };
            let hemline = |row: Ring, s: f32, c: f32| {
                let ripple = 0.018 * (s * 16.0 + self.gait.phase.sin() * self.gait.walk).cos();
                let corner = row.at(s, c * (1.0 + s * s * 0.36 + ripple));
                let cut = super::super::smooth(-0.42, 1.0, c);
                corner.lerp(belt.at(s, c), cut * (1.0 - 0.2 * s.abs()))
            };
            mesh.cut(&[hem(0.54), hem(0.49)], 32, shade, |row, _, s, c| {
                hemline(row, s, c)
            });
            mesh.cut(
                &[hem(0.49), hem(0.25), hem(0.0), belt],
                32,
                style,
                |row, j, s, c| {
                    if j == 3 {
                        row.at(s, c)
                    } else {
                        hemline(row, s, c)
                    }
                },
            );
        }
        let bottom = self.waistband(mesh, p, belt, high, metal);
        let knitted = av.outfit.base == Base::Sweater;
        let plain = av.jacket == 0 && av.outfit.base != Base::Shirt;
        let hem = if plain && knitted {
            let edge = line(0.255, waist * 0.93, 1.01);
            mesh.ribbed(&[bottom, line(0.205, waist * 0.94, 1.02), edge], 32, shade);
            edge
        } else {
            bottom
        };
        let ease = if knitted {
            1.08
        } else if plain {
            0.95
        } else {
            1.0
        };
        let body = [
            hem,
            line(
                if plain && knitted { 0.266 } else { 0.21 },
                waist * 0.96,
                1.01,
            ),
            line(
                if plain && knitted { 0.31 } else { 0.27 },
                waist * 0.91 * ease,
                0.99 * ease,
            ),
            line(0.40, wide * 0.84 * ease, 0.95 * ease),
            line(0.56, wide * 0.91 * ease, 1.06),
            line(0.72, wide, 1.13),
            yoke,
            lapel,
            collar,
        ];
        mesh.loft(&body, 32, style);
        let zip = if av.jacket == 0 { shade } else { metal };
        let front = |r: Ring| r.at(0.0, 1.0);
        if !plain {
            for (&a, &b) in body.iter().zip(body.iter().skip(1)) {
                p.rod(front(a), front(b), h * 0.0024, zip);
            }
        }
        let up = spine * Vec3::Y;
        let neckband =
            |rise: f32, width: f32| Ring::new(neck + up * h * rise, spine, h * width, h * width);
        let lining = if av.jacket > 0 { self.base() } else { shade };
        let rim = match av.outfit.base {
            Base::Sweater => {
                let fold = neckband(0.012, 0.042);
                let edge = neckband(0.031, 0.037);
                mesh.loft(&[collar, fold], 32, shade);
                mesh.ribbed(
                    &[fold, neckband(0.015, 0.045), neckband(0.027, 0.043), edge],
                    32,
                    self.base(),
                );
                edge
            }
            Base::Undershirt => {
                let edge = neckband(0.005, 0.038);
                mesh.loft(&[collar, edge], 32, lining);
                edge
            }
            Base::Shirt => {
                let edge = neckband(0.017, 0.036);
                mesh.loft(&[collar, edge], 32, shade);
                edge
            }
        };
        mesh.loft(
            &[rim, Ring::new(rim.center, spine, h * 0.025, h * 0.025)],
            32,
            lining,
        );
        for side in [-1.0, 1.0] {
            if !plain {
                let at = |t: f32| line(t, wide, 1.10).at(side * 0.46, 0.90);
                let angle = spine * Quat::from_rotation_y(-side * 0.29);
                let chest = at(0.694);
                p.cube(chest, v(0.022, 0.023, 0.004) * h, angle, shade);
                p.cube(
                    chest + angle * v(0.0, 0.019, -0.004) * h,
                    v(0.023, 0.006, 0.003) * h,
                    angle,
                    style,
                );
                p.cube(
                    chest + angle * v(0.011 * side, 0.013, -0.008) * h,
                    v(0.004, 0.004, 0.001) * h,
                    angle,
                    trim,
                );
            }
            if av.jacket > 0 {
                let fold = spine * Quat::from_rotation_z(side * 0.40);
                p.cube(
                    lapel.at(0.27 * side, 1.02),
                    v(0.011, 0.021, 0.006) * h,
                    fold,
                    shade,
                );
            }
            if av.pack {
                let strap = |r: Ring| r.at(0.69 * side, 0.73);
                for (&a, &b) in body.iter().zip(body.iter().skip(1)).skip(2).take(5) {
                    p.rod(strap(a), strap(b), 0.0065 * h, trim);
                }
                p.rod(strap(lapel), yoke.at(side * 0.56, -1.0), h * 0.007, trim);
            }
        }
        if av.jacket == 4 {
            let hood = |t: f32, w: f32, d: f32| {
                let mut r = line(t, wide * w, d);
                r.center += spine * Vec3::Z * depth * 0.96;
                r
            };
            mesh.loft(
                &[
                    hood(0.69, 0.16, 0.12),
                    hood(0.83, 0.58, 0.52),
                    hood(1.02, 0.52, 0.54),
                    hood(1.03, 0.39, 0.39),
                ],
                20,
                style,
            );
        }
        if av.pack {
            let bag = Look::new(Mat::Fabric, av.trim).toward(Vec3::ZERO, 0.35);
            let at = pelvis.lerp(neck, 0.56) + spine * Vec3::Z * (depth + h * 0.036);
            p.cube(at, v(0.071, 0.104, 0.043) * h, spine, bag);
            p.cube(
                at + spine * v(0.0, -0.031, 0.048) * h,
                v(0.053, 0.044, 0.017) * h,
                spine,
                bag,
            );
        }
    }

    pub fn sleeve(&self, mesh: &mut Cloth, root: Vec3, elbow: Vec3, wrist: Vec3) {
        let a = along(self.spine, root - elbow);
        let b = along(a, elbow - wrist);
        let r = self.h * (0.025 + 0.009 * self.build);
        let upper = |t, w: f32| Ring::new(elbow.lerp(root, t), a, r * w, r * w * 1.05);
        let fore = |t, w: f32| Ring::new(wrist.lerp(elbow, t), b, r * w, r * w * 1.04);
        let base = self.av.outfit.base;
        let short = base == Base::Undershirt;
        let knit = base == Base::Sweater;
        let cuff = fore(0.13, if short { 0.61 } else { 0.77 });
        let shell = if self.av.jacket == 3 {
            self.base()
        } else {
            self.coat()
        };
        let cap = |t: f32, w: f32| Ring::new(root + a * Vec3::Y * t * r, a, r * w, r * w);
        let wristband = if base == Base::Shirt && self.av.outfit.top != Weave::Auto {
            self.base()
        } else {
            self.trim()
        };
        mesh.loft(&[fore(-0.035, 0.62), fore(0.08, 0.82), cuff], 16, wristband);
        // Roll the outer sleeves over a light base; a sweater instead
        // shows a long gathered knit cuff through the jacket opening.
        let seam = if short {
            let edge = upper(0.35, 0.86);
            mesh.loft(
                &[
                    cuff,
                    fore(0.24, 0.65),
                    fore(0.48, 0.79),
                    fore(0.71, 0.87),
                    fore(0.87, 0.80),
                    Ring::new(elbow, b.slerp(a, 0.5), r * 0.78, r * 0.81),
                    upper(0.16, 0.80),
                    edge,
                ],
                16,
                finish(18, self.av.skin),
            );
            let roll = upper(0.43, 1.13);
            mesh.loft(
                &[edge, upper(0.33, 1.10), upper(0.37, 1.15), roll],
                16,
                self.base(),
            );
            roll
        } else {
            let start = if knit {
                let band = fore(0.30, 0.85);
                mesh.ribbed(
                    &[
                        cuff,
                        fore(0.15, 0.85),
                        fore(0.19, 0.81),
                        fore(0.27, 0.82),
                        band,
                    ],
                    16,
                    self.base().toward(Vec3::ZERO, 0.18),
                );
                band
            } else {
                cuff
            };
            let fullness = if knit { 1.12 } else { 1.0 };
            let edge = upper(0.37, 1.03 * fullness);
            mesh.loft(
                &[
                    start,
                    fore(if knit { 0.33 } else { 0.16 }, 0.84 * fullness),
                    fore(if knit { 0.36 } else { 0.24 }, 0.78 * fullness),
                    fore(0.45, 0.87 * fullness),
                    fore(0.70, 0.99 * fullness),
                    fore(0.88, 0.93),
                    fore(0.92, 0.96),
                    Ring::new(elbow, b.slerp(a, 0.5), r * 0.92, r * 0.98),
                    upper(0.09, 0.96),
                    upper(0.14, 0.91),
                    edge,
                ],
                16,
                shell,
            );
            edge
        };
        mesh.loft(
            &[
                seam,
                upper(0.64, 1.10),
                upper(0.84, 1.17),
                cap(0.0, 1.15),
                cap(0.46, 1.02),
                cap(0.81, 0.73),
                cap(1.05, 0.31),
                cap(1.09, 0.01),
            ],
            16,
            shell,
        );
    }

    pub fn hand(&self, mesh: &mut Cloth, wrist: Vec3, q: Quat, curl: f32) {
        let glove = Look::new(Mat::Leather, self.av.gloves);
        let at = |x, y, z| wrist + q * v(x, y, z);
        let row = |y, w, d| Ring::new(at(0.0, y, 0.0), q, w, d);
        mesh.loft(
            &[
                row(-0.018, 0.021, 0.02),
                row(0.02, 0.035, 0.021),
                row(0.06, 0.042, 0.019),
                row(0.084, 0.041, 0.014),
                row(0.091, 0.03, 0.002),
            ],
            12,
            glove,
        );
        let finger = |mesh: &mut Cloth, a: Vec3, b: Vec3, c: Vec3, r| {
            let first = along(q, b - a);
            let last = along(first, c - b);
            mesh.loft(
                &[
                    Ring::new(a, first, r, r),
                    Ring::new(b, first.slerp(last, 0.5), r * 0.97, r),
                    Ring::new(b.lerp(c, 0.78), last, r * 0.84, r * 0.86),
                    Ring::new(c, last, 0.001, 0.001),
                ],
                8,
                glove,
            );
        };
        for i in 0..4 {
            let i = i as f32;
            let len = 0.041 - (i - 1.2).abs() * 0.004;
            let a = at((i - 1.5) * 0.019, 0.078, 0.0);
            let b = a + q * Quat::from_rotation_x(-curl) * Vec3::Y * len;
            let c = b + q * Quat::from_rotation_x(-curl * 2.2) * Vec3::Y * len * 0.85;
            finger(mesh, a, b, c, 0.010);
        }
        let a = at(-0.029, 0.032, -0.006);
        let b = a + q * v(-0.018, 0.029, -0.01 - 0.019 * curl);
        finger(mesh, a, b, b + q * v(0.013, 0.02, -0.023), 0.013);
    }
}
