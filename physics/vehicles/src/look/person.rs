//! A person in riding gear, built in code: helmet with peak and goggles, jersey with trim, chest
//! protector, pants, gloves and tall boots, proportioned to the rider's ragdoll. The mesh is made
//! once in a standing rest pose and moved by the 11 bones of the ragdoll (or the game's walker),
//! each vertex blended between at most two bones, so knees, elbows, hips, shoulders and the waist
//! bend smoothly.
//!
//! The bones and their frames are `body`'s (`Skeleton::frames`), so the same rule gives the rest
//! pose, the ragdoll as built, and the walker as it strides.

use crate::body::{Bone, Skeleton};
use crate::look::forms::coloured;
use crate::look::{Finish, Mesh, Weight};
use ::mesh::build::{Build, oval, pod};
use glam::{DVec3, Vec3};
use std::f32::consts::{PI, TAU};

/// How far behind and above the ball of the foot the ankle is (m).
const ANKLE_BACK: f32 = 0.13;
const ANKLE_UP: f32 = 0.06;
/// The palm sits this far along the forearm bone; the wrist this far.
const WRIST_ALONG: f32 = 0.26;

/// A person's mesh in the rest pose, and each vertex's bones.
#[derive(Debug, Clone, Default)]
pub struct Figure {
    pub mesh: Mesh,
    pub weights: Vec<Weight>,
}

/// The share of the way `x` is from `a` to `b`, eased.
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn weight(a: Bone, b: Bone, share: f32) -> Weight {
    Weight {
        bones: [a as u8, b as u8],
        share,
    }
}

/// Points along a polyline at even spacing, with the distance along it of each.
fn along_path(path: &[Vec3], step: f32) -> Vec<(Vec3, f32)> {
    let total: f32 = path.windows(2).map(seg_len).sum();
    let n = (total / step).ceil().max(1.0) as usize;
    (0..=n)
        .map(|k| {
            let s = total * k as f32 / n as f32;
            (point_at(path, s), s)
        })
        .collect()
}

fn seg_len(w: &[Vec3]) -> f32 {
    match w {
        [a, b] => a.distance(*b),
        _ => 0.0,
    }
}

fn point_at(path: &[Vec3], s: f32) -> Vec3 {
    let mut left = s;
    for w in path.windows(2) {
        let l = seg_len(w);
        if let [a, b] = w
            && (left <= l || l <= 0.0)
        {
            return a.lerp(*b, if l > 0.0 { left / l } else { 0.0 });
        }
        left -= l;
    }
    path.last().copied().unwrap_or_default()
}

/// A value from a piecewise-linear table of (x, value).
fn table(t: &[(f32, f32)], x: f32) -> f32 {
    let mut prev: Option<(f32, f32)> = None;
    for &(tx, tv) in t {
        if x <= tx {
            return match prev {
                Some((px, pv)) if tx > px => pv + (tv - pv) * (x - px) / (tx - px),
                _ => tv,
            };
        }
        prev = Some((tx, tv));
    }
    prev.map_or(0.0, |p| p.1)
}

/// A round limb along `path`, its radius from `radii` by distance along it, its sections a
/// little flattened across `flat` (1 round).
fn limb(b: &mut Build, path: &[Vec3], radii: &[(f32, f32)], side: Vec3, flat: f32, sides: usize) {
    let rings = along_path(path, 0.04);
    let rows = rings.len();
    let tangent = |i: usize| {
        let p = |k: usize| rings.get(k.min(rows - 1)).map_or(Vec3::ZERO, |r| r.0);
        (p(i + 1) - p(i.saturating_sub(1))).normalize_or(Vec3::Y)
    };
    b.loft(rows, sides, |i, j| {
        let (c, s) = rings.get(i).copied().unwrap_or_default();
        let t = tangent(i);
        let u = (side - t * side.dot(t)).normalize_or(t.any_orthonormal_vector());
        let v = t.cross(u);
        let (sn, cs) = (j as f32 / sides as f32 * TAU).sin_cos();
        let r = table(radii, s);
        c + (u * cs * flat + v * sn) * r
    });
}

/// A pod along the foot (z) at `x`, from (z, y, half width, half height, power) stations.
fn along_foot(b: &mut Build, x: f32, stations: &[(f32, f32, f32, f32, f32)]) {
    let stations: Vec<(Vec3, Vec3)> = stations
        .iter()
        .map(|&(z, y, hx, hy, power)| (Vec3::new(x, y, z), Vec3::new(hx, hy, power)))
        .collect();
    pod(b, &stations, (Vec3::X, Vec3::Y), 12);
}

/// A body section for the trunk: half width, front and back depth, and its middle's z.
struct Section {
    y: f32,
    half: f32,
    front: f32,
    back: f32,
    z: f32,
}

fn trunk(b: &mut Build, sections: &[Section], cols: usize) {
    b.loft(sections.len(), cols, |i, j| {
        let Some(s) = sections.get(i) else {
            return Vec3::ZERO;
        };
        let o = oval(j as f32 / cols as f32 * TAU, 2.4);
        let depth = if o.y > 0.0 { s.back } else { s.front };
        Vec3::new(s.half * o.x, s.y, s.z + depth * o.y)
    });
}

/// Puts pieces together, each in one finish with its weights from where its vertices are.
#[derive(Default)]
struct Tailor(Figure);

impl Tailor {
    fn piece(
        &mut self,
        finish: Finish,
        weigh: impl Fn(Vec3) -> Weight,
        make: impl FnOnce(&mut Build),
    ) {
        let mut b = Build::default();
        make(&mut b);
        self.0.weights.extend(b.vertices.iter().map(|c| weigh(c.p)));
        self.0.mesh.join(&coloured(b, finish));
    }
}

/// The person in riding gear, standing in the rest pose of `Skeleton::rest`.
pub fn figure() -> Figure {
    let sk = Skeleton::rest();
    let v = |p: DVec3| p.as_vec3();
    let mut t = Tailor::default();
    let pelvis = v(sk.pelvis);
    let cz = pelvis.z;
    let (py, cy) = (pelvis.y, v(sk.chest).y);

    // The waist bends between the pelvis and the torso.
    let waist = move |p: Vec3| {
        weight(
            Bone::Pelvis,
            Bone::Torso,
            1.0 - smooth(py + 0.06, py + 0.2, p.y),
        )
    };
    let s = |y: f32, half: f32, front: f32, back: f32, z: f32| Section {
        y,
        half,
        front,
        back,
        z: cz + z,
    };
    // Pants: seat and hips, up to the belt.
    t.piece(Finish::Pants, waist, |b| {
        trunk(
            b,
            &[
                s(py - 0.10, 0.09, 0.07, 0.07, 0.0),
                s(py - 0.07, 0.15, 0.095, 0.10, 0.005),
                s(py - 0.01, 0.172, 0.105, 0.125, 0.01),
                s(py + 0.05, 0.168, 0.10, 0.115, 0.005),
                s(py + 0.11, 0.155, 0.095, 0.10, 0.0),
                s(py + 0.14, 0.15, 0.095, 0.098, 0.0),
            ],
            20,
        );
    });
    // Jersey: hanging loose over the belt, out over the chest and shoulders, in to the collar.
    t.piece(Finish::Jersey, waist, |b| {
        trunk(
            b,
            &[
                s(py + 0.08, 0.166, 0.108, 0.108, 0.0),
                s(py + 0.16, 0.156, 0.104, 0.10, 0.0),
                s(py + 0.26, 0.168, 0.115, 0.105, -0.005),
                s(py + 0.36, 0.188, 0.128, 0.112, -0.01),
                s(cy - 0.06, 0.2, 0.122, 0.112, -0.005),
                s(cy - 0.01, 0.175, 0.1, 0.1, 0.0),
                s(cy + 0.03, 0.1, 0.07, 0.075, 0.005),
                s(cy + 0.05, 0.065, 0.058, 0.062, 0.008),
            ],
            24,
        );
    });
    // The jersey's coloured side panels and hem band.
    t.piece(Finish::Trim, waist, |b| {
        trunk(
            b,
            &[
                s(py + 0.08, 0.168, 0.11, 0.11, 0.0),
                s(py + 0.12, 0.162, 0.107, 0.106, 0.0),
            ],
            24,
        );
        for side in [-1.0_f32, 1.0] {
            b.panel(8, 2, 0.004, |i, j| {
                let y = py + 0.15 + (cy - 0.12 - py - 0.15) * i as f32 / 7.0;
                let half = table(
                    &[
                        (py + 0.16, 0.157),
                        (py + 0.26, 0.169),
                        (py + 0.36, 0.189),
                        (cy - 0.06, 0.2),
                    ],
                    y,
                ) + 0.003;
                let z = cz + if j == 0 { -0.035 } else { 0.035 };
                Vec3::new(side * half, y, z)
            });
        }
    });
    // The collar and neck, up into the helmet.
    let neck_at = v(sk.chest);
    t.piece(
        Finish::Black,
        move |p| weight(Bone::Torso, Bone::Head, 1.0 - smooth(cy, cy + 0.1, p.y)),
        |b| {
            b.lathe(
                neck_at + Vec3::new(0.0, 0.0, 0.01),
                Vec3::Y,
                &[
                    (0.0, 0.002),
                    (0.0, 0.064),
                    (0.05, 0.06),
                    (0.16, 0.055),
                    (0.16, 0.002),
                ],
                16,
                false,
            )
        },
    );
    // The chest protector over the jersey: front and back plates and shoulder cups.
    t.piece(
        Finish::Armour,
        move |_| Weight::one(Bone::Torso as u8),
        |b| {
            for face in [-1.0_f32, 1.0] {
                b.panel(9, 7, 0.008, |i, j| {
                    let y = py + 0.2 + (cy - 0.02 - py - 0.2) * i as f32 / 8.0;
                    let across = -1.0 + 2.0 * j as f32 / 6.0;
                    let half = 0.15 - 0.03 * (i as f32 / 8.0).powi(3);
                    let depth = table(
                        &[
                            (py + 0.26, 0.122),
                            (py + 0.36, 0.136),
                            (cy - 0.06, 0.13),
                            (cy - 0.02, 0.11),
                        ],
                        y,
                    ) - if face > 0.0 { 0.012 } else { 0.0 };
                    let bow = (1.0 - across * across).sqrt();
                    Vec3::new(
                        across * half,
                        y,
                        cz + face * (depth * (0.55 + 0.45 * bow) + 0.008),
                    )
                });
            }
            for (side, sh) in [-1.0_f32, 1.0].into_iter().zip(sk.shoulders.map(v)) {
                b.panel(7, 7, 0.006, |i, j| {
                    let lat = 0.15 + 1.25 * i as f32 / 6.0;
                    let lon = -1.5 + 3.0 * j as f32 / 6.0;
                    let out = Vec3::new(side * lat.cos(), lat.sin(), 0.0) * 0.074;
                    sh + Vec3::new(out.x, out.y + 0.01, lon.sin() * 0.07 * lat.cos().max(0.3))
                });
            }
        },
    );

    // Arms: sleeves from inside the shoulder to the cuff, gloves past it.
    let arms = sk.shoulders.into_iter().zip(sk.elbows).zip(sk.palms);
    for (i, ((sh, el), pa)) in arms.enumerate() {
        let side = if i == 0 { -1.0_f32 } else { 1.0 };
        let (sh, el, pa) = (v(sh), v(el), v(pa));
        let (up_dir, fore_dir) = ((el - sh).normalize(), (pa - el).normalize());
        let wrist = el + fore_dir * WRIST_ALONG;
        let bend = (up_dir + fore_dir).normalize();
        let (upper, fore) = (Bone::upper_arm(i), Bone::forearm(i));
        let arm = move |p: Vec3| {
            let at_shoulder = (p - sh).dot(up_dir);
            if at_shoulder < 0.12 {
                weight(Bone::Torso, upper, 1.0 - smooth(-0.03, 0.09, at_shoulder))
            } else {
                weight(upper, fore, 1.0 - smooth(-0.045, 0.045, (p - el).dot(bend)))
            }
        };
        let start = sh - up_dir * 0.04 + Vec3::X * side * -0.01;
        let l_up = sh.distance(el) + 0.04;
        t.piece(Finish::Jersey, arm, |b| {
            limb(
                b,
                &[start, el, wrist],
                &[
                    (0.0, 0.058),
                    (0.05, 0.064),
                    (0.13, 0.056),
                    (0.25, 0.05),
                    (l_up, 0.046),
                    (l_up + 0.07, 0.048),
                    (l_up + 0.19, 0.039),
                    (l_up + 0.26, 0.036),
                ],
                Vec3::X,
                0.92,
                10,
            )
        });
        // A band at the cuff.
        t.piece(Finish::Trim, arm, |b| {
            limb(
                b,
                &[wrist - fore_dir * 0.07, wrist - fore_dir * 0.015],
                &[(0.0, 0.0395), (0.06, 0.038)],
                Vec3::X,
                0.92,
                10,
            )
        });
        // The glove: cuff, back of the hand and a closed fist round the palm point.
        let glove = move |_: Vec3| Weight::one(fore as u8);
        t.piece(Finish::Glove, glove, |b| {
            limb(
                b,
                &[wrist - fore_dir * 0.03, wrist + fore_dir * 0.025],
                &[(0.0, 0.039), (0.03, 0.04), (0.055, 0.033)],
                Vec3::X,
                0.85,
                12,
            );
            let across = (Vec3::X - fore_dir * Vec3::X.dot(fore_dir)).normalize();
            let wide = fore_dir.cross(across).normalize();
            let at = |d: f32| wrist + fore_dir * d;
            pod(
                b,
                &[
                    (at(0.02), Vec3::new(0.022, 0.036, 2.6)),
                    (at(0.05), Vec3::new(0.03, 0.046, 3.2)),
                    (at(0.085), Vec3::new(0.033, 0.048, 3.4)),
                    (at(0.11), Vec3::new(0.028, 0.044, 3.0)),
                    (at(0.122), Vec3::new(0.016, 0.03, 2.4)),
                ],
                (across, wide),
                10,
            );
            // The thumb, wrapped over the fist's front.
            let thumb = at(0.06) - across * side * 0.02 + wide * 0.035;
            b.tube(&[thumb, thumb + fore_dir * 0.04 + wide * 0.008], 8, |s| {
                0.012 - 0.003 * s
            });
        });
    }

    // Legs: pants from inside the hips to the boot tops, knee guards, then the boots.
    let legs = sk.hips.into_iter().zip(sk.knees).zip(sk.feet);
    for (i, ((hip, knee), foot)) in legs.enumerate() {
        let side = if i == 0 { -1.0_f32 } else { 1.0 };
        let (hip, knee, foot) = (v(hip), v(knee), v(foot));
        let ankle = foot + Vec3::new(0.0, ANKLE_UP, ANKLE_BACK);
        let (thigh_dir, shin_dir) = ((knee - hip).normalize(), (ankle - knee).normalize());
        let bend = (thigh_dir + shin_dir).normalize();
        let (thigh, shin) = (Bone::thigh(i), Bone::shin(i));
        let leg = move |p: Vec3| {
            let at_hip = (p - hip).dot(thigh_dir);
            if at_hip < 0.14 {
                weight(Bone::Pelvis, thigh, 1.0 - smooth(-0.04, 0.12, at_hip))
            } else {
                weight(thigh, shin, 1.0 - smooth(-0.05, 0.05, (p - knee).dot(bend)))
            }
        };
        let l_thigh = hip.distance(knee) + 0.06;
        let boot_top = 0.40;
        let shin_len = knee.distance(ankle);
        let boot_s = |y: f32| (knee.y - y) / (knee.y - ankle.y) * shin_len;
        let start = hip - thigh_dir * 0.06 + Vec3::X * side * -0.01;
        t.piece(Finish::Pants, leg, |b| {
            limb(
                b,
                &[start, knee, ankle],
                &[
                    (0.0, 0.088),
                    (0.08, 0.094),
                    (0.22, 0.083),
                    (l_thigh - 0.07, 0.066),
                    (l_thigh, 0.064),
                    (l_thigh + 0.08, 0.068),
                    (l_thigh + boot_s(boot_top) - 0.02, 0.068),
                    (l_thigh + boot_s(boot_top) + 0.02, 0.06),
                ],
                Vec3::X,
                0.95,
                10,
            )
        });
        // A knee guard's hard cup over the front of the knee.
        t.piece(Finish::Armour, leg, |b| {
            let front = (-Vec3::Z - bend * (-Vec3::Z).dot(bend)).normalize();
            let across = bend.cross(front).normalize();
            b.panel(7, 6, 0.008, |r, c| {
                let u = -0.12 + 0.24 * r as f32 / 6.0;
                let a = -1.2 + 2.4 * c as f32 / 5.0;
                let lean = if u < 0.0 { thigh_dir } else { shin_dir };
                let reach = 0.07 - 0.012 * (u / 0.12).powi(2);
                knee + lean * u + (front * a.cos() + across * a.sin()) * reach
            });
        });
        // The boot: a tall shaft round the shin, the foot with a thick sole and toe cap, and
        // four buckled straps.
        let boot = move |_: Vec3| Weight::one(shin as u8);
        let up = (knee - ankle).normalize();
        let shaft = |y: f32| ankle + up * ((y - ankle.y) / up.y);
        t.piece(Finish::Boot, boot, |b| {
            limb(
                b,
                &[shaft(boot_top + 0.02), shaft(0.07)],
                &[
                    (0.0, 0.074),
                    (0.06, 0.072),
                    (0.17, 0.066),
                    (0.28, 0.062),
                    (0.4, 0.06),
                ],
                Vec3::X,
                0.9,
                12,
            );
            let x = foot.x;
            along_foot(
                b,
                x,
                &[
                    (ankle.z + 0.05, 0.075, 0.045, 0.052, 3.0),
                    (ankle.z, 0.08, 0.052, 0.06, 3.0),
                    (foot.z + 0.02, 0.06, 0.054, 0.04, 3.0),
                    (foot.z - 0.05, 0.05, 0.048, 0.032, 3.0),
                    (foot.z - 0.085, 0.045, 0.034, 0.024, 2.6),
                ],
            );
        });
        t.piece(Finish::Black, boot, |b| {
            along_foot(
                b,
                foot.x,
                &[
                    (ankle.z + 0.055, 0.016, 0.044, 0.016, 4.0),
                    (ankle.z, 0.014, 0.05, 0.015, 4.0),
                    (foot.z - 0.06, 0.016, 0.05, 0.016, 4.0),
                    (foot.z - 0.095, 0.03, 0.03, 0.02, 3.0),
                ],
            );
        });
        t.piece(Finish::Buckle, boot, |b| {
            for y in [0.16, 0.23, 0.30, 0.37] {
                let c = shaft(y);
                let r = 0.069 + 0.008 * (0.37 - y);
                b.lathe(c, up, &[(-0.008, r), (0.008, r)], 16, true);
                b.block(
                    c + Vec3::X * side * (r + 0.004),
                    Vec3::new(0.006, 0.012, 0.02),
                );
            }
        });
    }

    // Helmet: a shell with a long chin bar and a peak, goggles over the eye port.
    let head = v(sk.head);
    let c = head + Vec3::new(0.0, 0.02, 0.005);
    let radii = Vec3::new(0.142, 0.152, 0.168);
    let dir =
        |lat: f32, lon: f32| Vec3::new(lon.sin() * lat.cos(), lat.sin(), -lon.cos() * lat.cos());
    let front = |lon: f32| lon.cos().max(0.0).powi(2);
    let shell = move |lat: f32, lon: f32, grow: f32| {
        // The chin bar: the shell's lower front drawn forward and down.
        let chin = front(lon) * ((-lat - 0.1) / 0.8).clamp(0.0, 1.0);
        let d = dir(lat, lon);
        c + d * radii * (1.0 + grow) + Vec3::new(0.0, -0.035, -0.085) * chin
    };
    let on_head = |_: Vec3| Weight::one(Bone::Head as u8);
    t.piece(Finish::Helmet, on_head, |b| {
        let (rows, cols) = (12, 24);
        b.loft(rows, cols, |i, j| {
            let lon = j as f32 / cols as f32 * TAU;
            let bottom = -0.75 - 0.55 * front(lon);
            let lat = bottom + (1.52 - bottom) * i as f32 / (rows - 1) as f32;
            shell(lat, lon, 0.0)
        });
    });
    t.piece(Finish::Trim, on_head, |b| {
        // A stripe over the crown, front to back.
        b.panel(12, 2, 0.003, |i, j| {
            let lat = 0.1 + (PI - 0.2) * i as f32 / 11.0;
            let lon = if j == 0 { -0.16 } else { 0.16 };
            let (l, o) = if lat > PI / 2.0 {
                (PI - lat, PI - lon)
            } else {
                (lat, lon)
            };
            shell(l, o, 0.012)
        });
        // The peak, sloping out over the goggles.
        b.panel(6, 9, 0.006, |i, j| {
            let out = i as f32 / 5.0;
            let lon = (-0.8 + 1.6 * j as f32 / 8.0) * (1.0 - 0.3 * out);
            let brow = shell(0.42, lon, 0.02);
            brow + Vec3::new(0.0, 0.05 * out - 0.03 * lon * lon, -0.17 * out)
        });
    });
    // The chin bar's vent.
    t.piece(Finish::Black, on_head, |b| {
        b.panel(3, 5, 0.006, |i, j| {
            shell(
                -0.78 + 0.16 * i as f32 / 2.0,
                -0.3 + 0.6 * j as f32 / 4.0,
                0.03,
            )
        });
    });
    t.piece(Finish::Black, on_head, |b| {
        b.panel(5, 11, 0.012, |i, j| {
            shell(
                -0.08 + 0.42 * i as f32 / 4.0,
                -1.05 + 2.1 * j as f32 / 10.0,
                0.045,
            )
        });
    });
    t.piece(Finish::Lens, on_head, |b| {
        b.panel(4, 11, 0.004, |i, j| {
            shell(
                -0.02 + 0.3 * i as f32 / 3.0,
                -0.92 + 1.84 * j as f32 / 10.0,
                0.066,
            )
        });
    });
    t.piece(Finish::Strap, on_head, |b| {
        b.panel(3, 13, 0.004, |i, j| {
            shell(
                0.06 + 0.2 * i as f32 / 2.0,
                1.0 + (TAU - 2.0) * j as f32 / 12.0,
                0.022,
            )
        });
    });
    t.0
}
