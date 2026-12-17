use crate::flight::{Bird, Kind};
use crate::motion::Pose;
use crate::range::{Range, point};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::f32::consts::TAU;

#[derive(Default)]
pub struct Mesh(pub Vec<[f32; 7]>);
pub fn tint(rgb: u32) -> Vec3 {
    vec3(
        (rgb >> 16) as f32,
        ((rgb >> 8) & 255) as f32,
        (rgb & 255) as f32,
    ) / 255.
}
impl Mesh {
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Vec3, material: f32) {
        for p in [a, b, c] {
            self.0.push([p.x, p.y, p.z, col.x, col.y, col.z, material]);
        }
    }
    fn quad(&mut self, [a, b, c, d]: [Vec3; 4], color: Vec3, mat: f32) {
        self.tri(a, b, c, color, mat);
        self.tri(a, c, d, color, mat);
    }
    pub fn oval(&mut self, p: Vec3, r: Vec3, c: Vec3) {
        let at = |i: f32, j: f32| {
            let (s, t) = (i * TAU / 12.).sin_cos();
            let (u, v) = (j * TAU / 16.).sin_cos();
            p + r * vec3(s * v, u, t * v)
        };
        for j in -4..4 {
            for i in 0..12 {
                let (x, y) = (i as f32, j as f32);
                self.quad(
                    [at(x, y), at(x + 1., y), at(x + 1., y + 1.), at(x, y + 1.)],
                    c,
                    0.,
                );
            }
        }
    }
    // A bowed shaft, two vanes and a pale terminal fringe. The two sides
    // catch different light as the wrist rolls through the upstroke.
    fn quill(&mut self, base: Vec3, tip: Vec3, width: Vec3, tone: Vec3, bar: Vec3) {
        let edge = |t: f32, w: f32| {
            let mid = base.lerp(tip, t)
                + Vec3::Y
                    * (base.distance(tip) * 0.10).min(0.013)
                    * (t * std::f32::consts::PI).sin();
            [
                mid - width * w,
                mid + Vec3::Y * (0.003 * w),
                mid + width * w,
            ]
        };
        let [mut a, mut b, mut c] = edge(0., 0.46);
        for (t, w, color) in [
            (0.48, 1., tone),
            (0.60, 0.96, bar),
            (0.84, 0.77, tone),
            (0.96, 0.44, tone * 0.78),
            (1., 0.04, bar),
        ] {
            let [d, e, f] = edge(t, w);
            self.quad([a, b, e, d], color * 0.87, 0.);
            self.quad([b, c, f, e], color, 0.);
            [a, b, c] = [d, e, f];
        }
    }
    pub fn bird(&mut self, b: Bird, time: f32, eyes: Option<(Vec3, glam::Quat)>) {
        let pose = Pose::new(b, time);
        let start = self.0.len();
        let (coat, pale, ink, tail, patch) = match b.kind {
            Kind::Hawk => (0x94512c, 0xffdd9f, 0x382733, 0xcc5725, 0xd88a44),
            Kind::Kite => (0x95442a, 0xfff4de, 0x302434, 0xb45228, 0xe7c49b),
            Kind::Jay => (0x276fba, 0xdbf8ff, 0x112448, 0x398ded, 0x64deff),
        };
        let [coat, pale, ink, tail, patch] = [coat, pale, ink, tail, patch].map(tint);
        let spread = 1. - b.fold;
        let step = if b.walking {
            b.phase.sin() * b.speed.min(1.)
        } else {
            0.
        };
        let peck = if b.walking {
            (b.strike * 9.8).sin()
        } else {
            0.
        };
        let head = vec3(
            0.,
            0.034 + 0.027 * b.fold - 0.116 * peck,
            -0.159 - 0.02 * peck,
        );
        self.oval(vec3(0., -0.014, 0.), vec3(0.061, 0.056, 0.144), pale);
        self.oval(vec3(0., 0.013, 0.012), vec3(0.065, 0.056, 0.155), coat);
        // Scalloped mantle, overlapping toward the tail.
        for row in (0..6).rev() {
            let u = row as f32 / 5.;
            for i in -3..=3 {
                let w = i as f32 / 3.;
                let p = vec3(
                    w * 0.045,
                    0.069 - 0.013 * w * w - 0.014 * (u - 0.4).powi(2),
                    u * 0.134 - 0.079,
                );
                self.quill(
                    p,
                    p + vec3(w * 0.005, -0.012, 0.062),
                    Vec3::X * 0.012,
                    coat * (0.76 + 0.21 * u),
                    patch * 0.77,
                );
            }
        }
        // Taper the breast into the moving throat and break up the pale
        // underside with staggered dark streaks following its curvature.
        if eyes.is_none() {
            self.oval(head * 0.68, vec3(0.047, 0.047, 0.068), coat);
        }
        for side in [-1., 1.] {
            for row in 0..4 {
                let angle = 0.36 + row as f32 * 0.31;
                let normal = vec3(side * angle.sin(), -angle.cos(), 0.);
                for i in 0..7 {
                    let z = -0.78 + i as f32 * 0.19 + (row % 2) as f32 * 0.084;
                    let surface = |t: f32| {
                        normal * vec3(0.062, 0.057, 0.) * (1. - t * t).sqrt()
                            + vec3(0., -0.014, 0.144 * t)
                    };
                    let edge = vec3(side * angle.cos(), angle.sin(), 0.) * 0.0028;
                    let root = surface(z);
                    self.tri(
                        root - edge,
                        root + edge,
                        surface(z + 0.14),
                        if b.kind == Kind::Jay {
                            patch
                        } else {
                            coat.lerp(pale, 0.25)
                        },
                        0.,
                    );
                }
            }
        }
        let skull = self.0.len();
        let jay = b.kind == Kind::Jay;
        let gold = if jay { ink } else { tint(0xf3a32e) };
        if eyes.is_none() {
            let crown = match b.kind {
                Kind::Kite => tint(0xb5aca2),
                Kind::Jay => coat,
                Kind::Hawk => coat * 0.78,
            };
            self.oval(head, vec3(0.04, 0.041, 0.056), pale * 0.91);
            self.oval(head + Vec3::Y * 0.014, vec3(0.041, 0.034, 0.055), crown);
            if jay {
                for i in -4..=4 {
                    let x = i as f32 * 0.006;
                    self.quill(
                        head + vec3(x, 0.036, -0.02),
                        head + vec3(x, 0.084 - x.abs(), 0.078),
                        Vec3::X * 0.006,
                        coat,
                        patch,
                    );
                }
            }
            for side in [-1., 1.] {
                let out = Vec3::X * side;
                let eye = head + out * 0.036 + vec3(0., 0.004, -0.022);
                self.oval(eye + Vec3::Z * 0.011, vec3(0.006, 0.011, 0.027), ink);
                self.oval(eye + out * 0.004, Vec3::splat(0.0084), gold);
                self.oval(eye + out * 0.007, Vec3::splat(0.0064), ink * 0.22);
                self.oval(
                    eye + out * 0.012 + Vec3::Y * 0.003,
                    Vec3::splat(0.0017),
                    Vec3::ONE,
                );
                let brow = eye + vec3(0., 0.009, -0.012);
                self.quill(
                    brow,
                    head + out * 0.041 + vec3(0., 0.017, 0.041),
                    Vec3::Y * 0.006,
                    crown,
                    patch,
                );
                for i in 0..6 {
                    let y = i as f32 * 0.006 - 0.006;
                    self.quill(
                        head + out * 0.039 + vec3(0., y, 0.005),
                        head + out * 0.036 + vec3(0., y - 0.018, 0.073),
                        Vec3::Y * 0.005,
                        crown * 0.81,
                        if jay { ink } else { pale * 0.66 },
                    );
                }
            }
        }
        // Tapered mandible. The raptors have a hooked tip, the jay a straight bill.
        let bill = |t: f32, i: f32| {
            let (s, c) = (i * TAU / 10.).sin_cos();
            let r = (1. - t).sqrt();
            let hook = if jay { 0. } else { 0.027 * t.powi(5) };
            head + vec3(
                0.019 * c * r,
                0.014 * s * r - hook - 0.003,
                -0.043 - 0.042 * t,
            )
        };
        for k in 0..6 {
            let t = k as f32 / 6.;
            let next = (k + 1) as f32 / 6.;
            for j in 0..10 {
                let f = j as f32;
                self.quad(
                    [
                        bill(t, f),
                        bill(t, f + 1.),
                        bill(next, f + 1.),
                        bill(next, f),
                    ],
                    if k < 2 { gold } else { ink },
                    0.,
                );
            }
        }
        let bill_end = self.0.len();
        if eyes.is_none() {
            for [x, y, z, ..] in self.0.iter_mut().skip(skull) {
                let neck = head + Vec3::Z * 0.025;
                let mut v = neck + pose.gaze * (vec3(*x, *y, *z) - neck);
                v.y -= pose.heave * 0.75;
                [*x, *y, *z] = v.to_array();
            }
        }
        for i in -6..=6 {
            let t = i as f32 / 6.;
            let length = if b.kind == Kind::Kite {
                0.218 + t.abs() * 0.137
            } else {
                0.322 - t * t * 0.041
            };
            self.quill(
                vec3(t * 0.025, 0., 0.058),
                vec3(
                    t * (0.031 + 0.069 * spread + 0.093 * b.brake + pose.fan) + pose.rudder,
                    0.012 - t * t * 0.013 + b.brake * 0.067 + t * b.bank * 0.029 + pose.elevator,
                    length,
                ),
                Vec3::X * (0.017 + b.brake * 0.013 + pose.fan * 0.08),
                tail,
                pale,
            );
        }
        for side in [-1., 1.] {
            let out = Vec3::X * side;
            let leg = out * 0.027 + vec3(0., -0.066 + 0.025 * spread, 0.042 - side * step * 0.044);
            let reach = if b.walking { 0.059 } else { 0.19 * b.strike };
            self.oval(leg, vec3(0.009, 0.012 + reach, 0.011), gold);
            self.oval(leg - Vec3::Y * reach, vec3(0.015, 0.008, 0.025), gold);
            let wing = pose.wing(b, side);
            let shoulder = vec3(side * 0.031, 0.027, -0.078);
            let wrist = vec3(side * 0.234, 0.038, -0.113);
            let palm = vec3(side * 0.39, 0.026, -0.05);
            for i in (0..24).rev() {
                let t = i as f32 / 23.;
                let (root, folded) = if t < 0.62 {
                    (
                        shoulder.lerp(wrist, t / 0.62),
                        shoulder.lerp(vec3(side * 0.073, 0.054, -0.02), t / 0.62),
                    )
                } else {
                    let f = (t - 0.62) / 0.38;
                    (
                        wrist.lerp(palm, f),
                        vec3(side * 0.073, 0.054, -0.02).lerp(vec3(side * 0.071, 0.044, 0.099), f),
                    )
                };
                let joint = wing.bend(root, 0.).lerp(folded, b.fold);
                let finger = ((t - 0.59) / 0.41).max(0.);
                let chord = match b.kind {
                    Kind::Jay => 0.188,
                    Kind::Kite => 0.154,
                    Kind::Hawk => 0.205,
                };
                let end = vec3(
                    side * (0.059 + 0.358 * t + 0.103 * finger - 0.054 * finger.powi(5)),
                    root.y - 0.044 + finger * finger * 0.069 + b.brake * 0.029
                        - 0.024 * (t * 4.9).sin(),
                    chord * (1. - 0.92 * finger * finger) - 0.087 + 0.044 * (t * 4.1).sin()
                        - 0.021 * (t * 8.2).sin(),
                );
                let tip = wing.bend(end, end.z - root.z).lerp(
                    vec3(
                        side * (0.039 + 0.024 * t),
                        0.012 + t * 0.018,
                        0.161 + t * 0.05,
                    ),
                    b.fold,
                );
                let width = (out * (1. - finger * 0.7) + Vec3::Z * finger)
                    * ((0.019 - 0.003 * finger) * spread + 0.004);
                self.quill(
                    joint,
                    tip,
                    width,
                    if t > 0.74 { ink } else { coat * 0.8 },
                    if t > 0.74 { coat } else { patch },
                );
                for (layer, color) in [(0.72, patch * 0.84), (0.51, coat), (0.28, coat * 1.12)] {
                    let base = joint + Vec3::Y * (0.017 * (1. - layer));
                    self.quill(
                        base,
                        base.lerp(tip, layer + 0.043 * (i as f32 * 2.).sin()) + Vec3::Y * 0.018,
                        out * (0.015 * spread + 0.004),
                        color,
                        if jay && i % 3 == 0 {
                            ink
                        } else if i % 3 == 0 {
                            pale * 0.84
                        } else {
                            color * 1.2
                        },
                    );
                }
            }
        }
        let rotation = b.pose() * glam::Quat::from_rotation_z(pose.roll);
        for (index, [x, y, z, ..]) in self.0.iter_mut().enumerate().skip(start) {
            let local = vec3(*x, *y, *z);
            // The bill turns with the player's gaze. Omit the surrounding
            // skull but keep the entire flight rig in body space.
            let v = if let Some((eye, aim)) = eyes
                && (skull..bill_end).contains(&index)
            {
                eye + aim * (local - head - Vec3::Y * 0.054) * b.kind.span()
            } else {
                b.pos + rotation * (local + Vec3::Y * pose.heave) * b.kind.span()
            };
            [*x, *y, *z] = v.to_array();
        }
    }
    pub fn landscape(&mut self, r: Range, center: Vec2) {
        // At an outer boundary collapse odd samples onto the next ring's edge.
        const N: i32 = 40;
        let mut inner = center;
        for level in 0..9 {
            let step = (1 << level) as f32;
            let anchor = (center / (2. * step)).round() * (2. * step);
            let cut = ((inner - anchor) / step).as_ivec2();
            inner = anchor;
            let vertex = |x: i32, z: i32| {
                let p = anchor + vec2(x as f32, z as f32) * step;
                let edge = if x.abs() == N && z % 2 != 0 {
                    Vec2::Y
                } else if z.abs() == N && x % 2 != 0 {
                    Vec2::X
                } else {
                    Vec2::ZERO
                };
                let y = if edge == Vec2::ZERO {
                    r.bed(p)
                } else {
                    (r.bed(p - edge * step) + r.bed(p + edge * step)) * 0.5
                };
                point(p, y)
            };
            // Reuse the height field to shade the slopes smoothly. Terrain
            // vertices carry a normal in the colour channel.
            let grid: Vec<Vec<_>> = (-N - 1..=N + 1)
                .map(|z| (-N - 1..=N + 1).map(|x| vertex(x, z)).collect())
                .collect();
            let mut prev = Vec::new();
            for (z, rows) in (-N - 1..N).zip(grid.windows(3)) {
                let [north, row, south] = rows else { continue };
                let next: Vec<_> = row
                    .windows(3)
                    .zip(north.iter().zip(south).skip(1))
                    .filter_map(|(line, (n, s))| {
                        let [l, p, r] = line else { return None };
                        let normal = (*s - *n).cross(*r - *l).normalize_or(Vec3::Y);
                        Some([p.x, p.y, p.z, normal.x, normal.y, normal.z, 1.])
                    })
                    .collect();
                for (x, (ab, dc)) in (-N..N).zip(prev.windows(2).zip(next.windows(2))) {
                    if level > 0
                        && (-N / 2..N / 2).contains(&(x - cut.x))
                        && (-N / 2..N / 2).contains(&(z - cut.y))
                    {
                        continue;
                    }
                    if let ([a, b], [d, c]) = (ab, dc) {
                        self.0.extend([*a, *b, *c, *a, *c, *d]);
                    }
                }
                prev = next;
            }
        }
        for (altitude, size, mat) in [
            (0., 12000., 2.),
            (14000., 30000., 3.),
            (-14000., 30000., 3.),
        ] {
            let at = |x, z| point(center + vec2(x, z) * size, altitude);
            self.quad(
                [at(-1., -1.), at(1., -1.), at(1., 1.), at(-1., 1.)],
                Vec3::ONE,
                mat,
            );
        }
        for i in 0..4 {
            let wall = |j: f32, y| point(center + Vec2::from_angle(j * TAU / 4.) * 40000., y);
            let j = i as f32;
            self.quad(
                [
                    wall(j, 24000.),
                    wall(j, -24000.),
                    wall(j + 1., -24000.),
                    wall(j + 1., 24000.),
                ],
                Vec3::ONE,
                3.,
            );
        }
        for z in -70..70 {
            for x in -70..70 {
                let cell = (center / 6.).floor() + vec2(x as f32, z as f32);
                let n = r.scatter(cell);
                let p = (cell + vec2(n, r.scatter(cell * 3.))) * 6.;
                if n < 0.27 || p.length() < 52. {
                    continue;
                }
                let y = r.bed(p);
                if !(5.0..245.).contains(&y) || (p.x * 0.032 + (p.y * 0.07).sin()).cos() + n < 0.33
                {
                    continue;
                }
                let base = point(p, y - 1.5);
                let h = 6. + 9. * r.scatter(cell * 7.);
                let tone = tint(if n > 0.93 {
                    0xd5882f
                } else if n > 0.68 {
                    0x356254
                } else {
                    0x204343
                });
                // Golden-angle spacing breaks up the silhouette without a
                // stored tree mesh. Drop the smaller boughs in the distance.
                let close = p.distance_squared(center) < 160. * 160.;
                let levels = if close { 13 } else { 3 };
                let crown = base + Vec3::Y * h;
                for j in 0..5 {
                    let root =
                        |i: f32| base + point(Vec2::from_angle(i * TAU / 5.) * h * 0.022, 0.);
                    self.tri(
                        root(j as f32),
                        root(j as f32 + 1.),
                        crown,
                        tint(0x4e382a),
                        4.,
                    );
                }
                for k in 0..levels {
                    let u = k as f32 / levels as f32;
                    let peak = base.lerp(crown, (0.46 + 0.68 * u).min(1.));
                    let radius = h * (0.22 - 0.185 * u);
                    let angle = n * TAU + k as f32 * 2.4;
                    let limb = |j: f32| {
                        let theta = j * TAU / 5. + angle;
                        let variation = (theta * 7. + k as f32).sin();
                        base + point(
                            Vec2::from_angle(theta) * radius * (0.85 + 0.14 * variation),
                            h * (0.20 + 0.76 * u + 0.026 * variation),
                        )
                    };
                    let color = tone * (0.64 + 0.55 * u);
                    for j in 0..5 {
                        let left = limb(j as f32);
                        let right = limb(j as f32 + 1.);
                        if close {
                            let tip = left.lerp(right, 0.5);
                            let point = tip + (tip - peak) * 0.32;
                            self.tri(left.lerp(peak, 0.24), point, peak, color * 1.22, 4.);
                            self.tri(right.lerp(peak, 0.24), point, peak, color * 0.86, 4.);
                        } else {
                            self.tri(left, right, peak, color, 4.);
                        }
                    }
                }
            }
        }
    }
    pub fn grass(&mut self, r: Range, pos: Vec3) {
        if pos.y > r.floor(pos.xz()) + 18. {
            return;
        }
        for i in -24..24 {
            for j in -24..24 {
                let tile = (pos.xz() * 4.).round() + vec2(i as f32, j as f32);
                let f = r.scatter(tile);
                let p = (tile + vec2(f, r.scatter(tile * 5.))) * 0.25;
                let y = r.bed(p);
                if !(0.25..230.).contains(&y) {
                    continue;
                }
                let root = point(p, y - 0.027);
                let green = tint(0x5b782c).lerp(tint(0xd7b043), f * f);
                for blade in 0..6 {
                    let v = Vec2::from_angle(blade as f32 * 2.4 + f * TAU);
                    let edge = point(v, 0.) * 0.012;
                    let tip = root + point(v.perp() * 0.079, 0.08 + 0.14 * f + v.x * 0.04);
                    self.tri(root - edge, root + edge, tip, green * (1. + v.y * 0.28), 5.);
                }
                if f > 0.97 {
                    let bud = root + Vec3::Y * 0.23;
                    for petal in 0..5 {
                        let v = Vec2::from_angle(petal as f32 * TAU / 5.);
                        let tip = bud + point(v * 0.036, 0.016);
                        let w = point(v.perp(), 0.) * 0.019;
                        self.tri(
                            bud,
                            tip + w,
                            tip - w,
                            tint(if i % 2 == 0 { 0xffdda4 } else { 0xe796df }),
                            0.,
                        );
                    }
                }
            }
        }
    }
}
