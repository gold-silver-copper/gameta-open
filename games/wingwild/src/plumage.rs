use crate::flight::{Bird, Kind};
use crate::motion::anatomy::{self, Dye, Phenotype};
use crate::motion::{Care, Head, Pose, head_scale};
use crate::range::{Perch, Range, TREE_CELL, Tree, point};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::f32::consts::TAU;

#[path = "canopy.rs"]
mod canopy;
#[path = "copse.rs"]
mod copse;
#[path = "marsh.rs"]
mod marsh;
#[path = "stream.rs"]
mod stream;

pub enum Face {
    Free,
    Eyes(Head),
    Mirror(Head),
}

#[derive(Default)]
pub struct Mesh(pub Vec<[f32; 7]>);
pub fn tint(rgb: u32) -> Vec3 {
    vec3(
        (rgb >> 16) as f32,
        ((rgb >> 8) & 255) as f32,
        (rgb & 255) as f32,
    ) / 255.
}
fn cedar_tone(n: f32, height: f32) -> Vec3 {
    tint(if height > 26. {
        0x18332e
    } else if n > 0.93 {
        0xb37f3a
    } else if n > 0.68 {
        0x38563f
    } else {
        0x223a32
    })
}
const HEX_SIDE: f32 = 0.8660254;

fn grip_axis(p: Perch) -> Vec3 {
    (p.tip - p.joint).normalize_or(Vec3::X)
}

type Bank = ([f32; 7], f32);

// Four whole blocks across the last Vale ring. Even at half a block
// offset it encloses the previous (5120 m radius) ring with room to spare.
pub const BLOCK: f32 = 20. * 256.;

pub fn block_anchor(center: Vec2) -> Vec2 {
    (center / BLOCK).round() * BLOCK
}

// Rock is material 1. Its fraction carries half the Vale's red-bed weight
// (never reaching the sea's 2); light.wgsl decodes it per vertex.
fn rock(vale: Option<crate::drainage::Vale>, x: f32, z: f32) -> f32 {
    1. + 0.5 * vale.map_or(0., |v| v.gorge_strength(vec2(x, z)))
}

// Keep the same metre samples on both meshes. At distance, bisect cells
// around the drop down to four metres even if the ring spans the entire
// falls in one step. Padding by step - 4 keeps neighbours within 2:1.
#[derive(Clone, Copy)]
struct Sill {
    vale: crate::drainage::Vale,
    center: Vec2,
}

impl Sill {
    fn split(self, mid: Vec2, step: f32) -> bool {
        let gap = (mid - self.center).abs() - vec2(8., 96.);
        gap.max_element() < 1.5 * step - 4. && step > 4.
    }

    // At a ring seam, retain the fine midpoint if either coarse square
    // needs the point. Otherwise the usual linear collapse still applies.
    fn retain(self, p: Vec2, along: Vec2, step: f32) -> bool {
        let side = along.perp() * step;
        self.split(p + side, step * 2.) || self.split(p - side, step * 2.)
    }

    fn sample(self, r: Range, p: Vec2) -> Bank {
        let s = self.vale.surface(r, p);
        let slope = |d| self.vale.surface(r, p - d).bed - self.vale.surface(r, p + d).bed;
        let n = vec3(slope(Vec2::X), 2., slope(Vec2::Y)).normalize_or(Vec3::Y);
        ([p.x, s.bed, p.y, n.x, n.y, n.z, 1.], s.water_y)
    }

    fn emit(self, mesh: &mut Mesh, corners: &[Bank]) {
        mesh.0.extend(corners.iter().map(|&(v, _)| v));
        if corners.iter().any(|&([_, y, ..], h)| h > y && h > 0.) {
            mesh.0.extend(corners.iter().map(|&([x, y, z, ..], h)| {
                let flow = self.vale.current(vec2(x, z), h - y);
                [x, h, z, flow.x, flow.y, h - y, 7.]
            }));
        }
    }

    fn tile(self, mesh: &mut Mesh, r: Range, step: f32, [a, b, c, d]: [Bank; 4]) {
        let ([x, _, z, ..], _) = a;
        let half = step * 0.5;
        let mid = vec2(x, z) + half;
        let east = Vec2::X * half;
        let south = Vec2::Y * half;
        let at = |offset| self.sample(r, mid + offset);
        if self.split(mid, step) {
            let [n, e, s, w, m] = [-south, east, south, -east, Vec2::ZERO].map(at);
            for quad in [[a, n, m, w], [n, b, e, m], [m, e, c, s], [w, m, s, d]] {
                self.tile(mesh, r, half, quad);
            }
            return;
        }
        // One fan in the unsplit neighbour stitches all touching edges.
        let edges = [(a, b, -south), (b, c, east), (c, d, south), (d, a, -east)];
        let bisect = |v| self.split(mid + v * 2., step);
        if step > 4. && edges.iter().any(|&(_, _, v)| bisect(v)) {
            let m = at(Vec2::ZERO);
            for (u, v, side) in edges {
                if bisect(side) {
                    let h = at(side);
                    self.emit(mesh, &[u, h, m, h, v, m]);
                } else {
                    self.emit(mesh, &[u, v, m]);
                }
            }
        } else {
            self.emit(mesh, &[a, b, c, a, c, d]);
        }
    }

    // The vertex shader advects these impact puffs and finer droplets.
    // Material 8.75 is neither solid nor mirrored; no contact geometry.
    fn spray(self, mesh: &mut Mesh, r: Range) {
        for i in 0..288 {
            let k = i as f32;
            let lane = match i % 6 {
                0 => -40.,
                1 => 56.,
                _ => 0.,
            };
            let spread = if lane == 0. { 17. } else { 5. };
            let z = lane + spread * (2. * r.scatter(vec2(k, 38.)) - 1.);
            // Parcels 112..148 peel off the face instead of boiling up
            // from the pool. Use actual water, even at fractional x.
            let x = if (112..148).contains(&i) {
                -446. + 10. * r.scatter(vec2(k, 79.))
            } else {
                -432.
            };
            let p = self.vale.river(x) + vec2(0., z);
            let s = self.vale.surface(r, p);
            if s.wet() {
                let origin = point(p, s.water_y);
                let corner = |u, v| (origin, vec3(u, v, k), 8.75);
                mesh.shaded([
                    corner(-1., -1.),
                    corner(1., -1.),
                    corner(1., 1.),
                    corner(-1., 1.),
                ]);
            }
        }
    }
}

impl Mesh {
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Vec3, material: f32) {
        for p in [a, b, c] {
            self.0.push([p.x, p.y, p.z, col.x, col.y, col.z, material]);
        }
    }
    /// A foliage or bark triangle with a colour per vertex.
    fn paint(&mut self, v: [(Vec3, Vec3); 3]) {
        for (p, c) in v {
            self.0.push([p.x, p.y, p.z, c.x, c.y, c.z, 4.]);
        }
    }
    fn quad(&mut self, [a, b, c, d]: [Vec3; 4], color: Vec3, mat: f32) {
        self.tri(a, b, c, color, mat);
        self.tri(a, c, d, color, mat);
    }
    // Integer part counts facets, fraction carries metres along the wood.
    // The longest scaffold section is 33.35 m, leaving room for a seed offset.
    fn bark_vertex(p: Vec3, col: Vec3, facet: i32, along: f32) -> (Vec3, Vec3, f32) {
        (p, col, 12. + facet as f32 + along / 64.)
    }

    fn elder_arm(&mut self, p: Perch, rim: [Vec3; 7]) {
        let rise = p.root.distance(p.joint);
        let length = rise + p.joint.distance(p.tip);
        let bark = tint(0x684333);
        // Keep the six original grip edges. Roll the bark seam underneath
        // and pinch only the rising section, inside wood::hit's taper.
        for (i, pair) in rim.windows(2).enumerate() {
            let [a, b] = pair else { continue };
            let facet = (i as i32 + 3) % 6;
            let edge = |center: Vec3, radius: f32, along, shade: f32| {
                let corner = |ray: Vec3, j| {
                    let col = bark * (shade * (0.88 + 0.14 * ray.y));
                    Self::bark_vertex(center + ray * radius, col, j, along)
                };
                [corner(*a, facet), corner(*b, facet + 1)]
            };
            let mut ring = edge(p.root, p.radius * 1.8, 0., 0.46);
            for (t, waist, light) in [
                (0.19, 1., 0.64),
                (0.24, 0.99, 1.09),
                (0.31, 0.93, 0.84),
                (0.88, 0.94, 0.96),
                (1., 1., 0.85),
            ] {
                let r = p.radius * (1. + 0.8 * (1. - t)) * waist;
                let next = edge(p.root.lerp(p.joint, t), r, rise * t, light);
                let [u, v] = ring;
                let [s, w] = next;
                self.shaded([u, v, w, s]);
                ring = next;
            }
            let [u, v] = ring;
            let [s, w] = edge(p.tip, p.radius, length, 1.12);
            self.shaded([u, v, w, s]);
            // Recess the torn heartwood rather than extending the landing.
            let heart = p.tip - grip_axis(p) * (0.21 * p.radius);
            let grain = tint(0x997354) * (0.9 + 0.12 * (i as f32 * 2.4).sin());
            self.paint([(heart, grain * 0.53), (s.0, grain), (w.0, grain * 0.84)]);
        }
    }

    fn bough(&mut self, p: Perch, bark: Vec3) {
        let up = Vec3::Y;
        let side = grip_axis(p).cross(up) * HEX_SIDE;
        let half = up * 0.5;
        // Start each hexagon at its exact top, so the grip ridge matches contact.
        let rim = [
            up,
            half + side,
            -half + side,
            -up,
            -half - side,
            half - side,
            up,
        ];
        // Only the landmark cedar has the heavy grip (0.32 m vs 0.13 m).
        if p.radius > 0.2 {
            self.elder_arm(p, rim);
            return;
        }
        let ring = |center, radius| rim.map(|v| center + v * radius);
        let root = ring(p.root, p.radius * 1.8);
        let joint = ring(p.joint, p.radius);
        let tip = ring(p.tip, p.radius);
        let strips = root.windows(2).zip(joint.windows(2)).zip(tip.windows(2));
        for (i, (((r, j), t), shade)) in strips.zip([1.26, 1.08, 0.9, 0.9, 1.08, 1.26]).enumerate()
        {
            let ([a, b], [c, d], [e, f]) = (r, j, t) else {
                continue;
            };
            // Encode distance around the grip in the fractional part;
            // the shader can stretch bark fibres along any branch heading.
            let col = bark * shade;
            for (v, u) in [
                (a, 0.),
                (b, 1.),
                (d, 1.),
                (a, 0.),
                (d, 1.),
                (c, 0.),
                (c, 0.),
                (d, 1.),
                (f, 1.),
                (c, 0.),
                (f, 1.),
                (e, 0.),
            ] {
                self.0.push([
                    v.x,
                    v.y,
                    v.z,
                    col.x,
                    col.y,
                    col.z,
                    10. + (i as f32 + u) / 8.,
                ]);
            }
            self.tri(p.tip, *e, *f, bark * 1.36, 4.);
        }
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
    fn shaded(&mut self, [a, b, c, d]: [(Vec3, Vec3, f32); 4]) {
        for (p, col, vane) in [a, b, c, a, c, d] {
            self.0.push([p.x, p.y, p.z, col.x, col.y, col.z, vane]);
        }
    }
    // A bowed shaft, two vanes and a pale terminal fringe, shaded per vertex:
    // dark at the root, a soft band and a worn tip. Barbs angle toward the
    // tip, so the band reaches the vane edge later than the shaft (a
    // chevron), and the two vanes catch different light.
    pub(crate) fn quill(&mut self, base: Vec3, tip: Vec3, width: Vec3, tone: Vec3, bar: Vec3) {
        let shaft = tip - base;
        let bow = vec3(
            0.,
            (shaft.length() * 0.10).min(0.013),
            -0.35 * shaft.y.max(0.),
        );
        let mark = |s: f32| {
            let band = 0.8 * (1. - ((s - 0.62) / 0.2).powi(2)).max(0.) + 5. * (s - 0.9).max(0.);
            tone.lerp(bar, band.min(1.)) * (0.82 + 0.22 * s)
        };
        let edge = |t: f32, w: f32| {
            let mid = base.lerp(tip, t) + bow * (t * std::f32::consts::PI).sin();
            // Negative material IDs encode left, shaft, right and the
            // fractional distance along the quill (decoded before interpolation).
            [
                (mid - width * w, mark(t - 0.1) * 0.88, -1. - t * 0.5),
                (mid + Vec3::Y * (0.003 * w), mark(t), -2. - t * 0.5),
                (mid + width * w, mark(t - 0.1), -3. - t * 0.5),
            ]
        };
        let [mut a, mut b, mut c] = edge(0., 0.26);
        for (t, w) in [
            (0.22, 0.86),
            (0.42, 0.98),
            (0.62, 0.96),
            (0.82, 0.8),
            (0.95, 0.46),
            (1., 0.04),
        ] {
            let [d, e, f] = edge(t, w);
            self.shaded([a, b, e, d]);
            self.shaded([b, c, f, e]);
            [a, b, c] = [d, e, f];
        }
    }
    // A tapered bone as two crossed strips, so it reads round from any side.
    fn limb(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, color: Vec3) {
        let axis = (b - a).normalize_or(Vec3::NEG_Y);
        let u = axis.cross(Vec3::Z).normalize_or(Vec3::X);
        let v = axis.cross(u);
        for (w, shade) in [(u, 1.), (v, 0.86)] {
            self.quad(
                [a - w * ra, a + w * ra, b + w * rb, b - w * rb],
                color * shade,
                0.,
            );
        }
    }
    // A bird's visible "knee" is its ankle and bends backward. Two equal
    // bones from hip to foot put it behind the leg line, deeper as the leg
    // shortens: a crouch folds the leg instead of shrinking it.
    fn hock(hip: Vec3, foot: Vec3) -> Vec3 {
        let d = foot - hip;
        let len = d.length();
        let bone = (0.56 * len).max(0.04);
        let dir = d.normalize_or(Vec3::NEG_Y);
        let back = (Vec3::Z - dir * dir.z).normalize_or(Vec3::Y);
        hip + d * 0.5 + back * (bone * bone - 0.25 * len * len).max(0.).sqrt()
    }
    // Feathered thigh, bare tarsus and four toes: three forward, the hallux
    // behind. `grip` 0 lays the toes flat, 1 clenches them under a tucked leg.
    // Colours are thigh, tarsus, toes and claws.
    fn leg(&mut self, hip: Vec3, foot: Vec3, grip: f32, size: f32, colors: [Vec3; 4]) {
        let [thigh, shin, toe, claw] = colors;
        let ankle = Self::hock(hip, foot);
        let drum = (ankle - hip).abs() * 0.5;
        self.oval(
            hip.lerp(ankle, 0.42),
            vec3(0.013, 0.012 + drum.y, 0.013 + drum.z),
            thigh,
        );
        self.limb(hip, ankle, 0.009, 0.0065, thigh);
        self.limb(ankle, foot, 0.0062, 0.0048, shin);
        let curl = 0.15 + 1.25 * grip;
        for (angle, length) in [
            (-0.52_f32, 0.03),
            (0., 0.036),
            (0.52, 0.03),
            (std::f32::consts::PI, 0.022),
        ] {
            // Clenched toes close together as well as curling under.
            let (s, c) = (angle * (1. - 0.55 * grip)).sin_cos();
            let flat = if angle > 2. { Vec3::Z } else { vec3(s, 0., -c) };
            let length = length * size * (1. - 0.3 * grip);
            let w = flat.cross(Vec3::Y) * (0.0042 * size);
            let bend = |a: f32| flat * a.cos() - Vec3::Y * a.sin();
            let knuckle = foot + bend(curl) * (0.58 * length);
            let tip = knuckle + bend(curl + 0.9 * grip) * (0.42 * length);
            self.quad(
                [foot - w, foot + w, knuckle + w * 0.8, knuckle - w * 0.8],
                toe,
                0.,
            );
            self.quad(
                [
                    knuckle - w * 0.8,
                    knuckle + w * 0.8,
                    tip + w * 0.55,
                    tip - w * 0.55,
                ],
                toe * 0.9,
                0.,
            );
            self.tri(
                tip - w * 0.55,
                tip + w * 0.55,
                tip + bend(0.3 + curl + 0.9 * grip) * (0.011 * size),
                claw,
                0.,
            );
        }
    }
    // Narrow, cambered sail. The dark remiges show around the pale coverts;
    // stagger their boundary along the span rather than painting a straight stripe.
    fn albatross_wing(&mut self, wing: crate::motion::Wing, side: f32, fold: f32, pattern: f32) {
        let feather = |t, u| wing.sail(side, fold, t, u);
        let ash = tint(0x393936);
        let ivory = tint(0xf6f3e9);
        let bands = |t: f32| {
            [
                0.,
                0.07 + 0.055 * t,
                0.76 - 0.10 * t + 0.04 * (t * 43. + pattern).sin() + 0.04 * pattern,
                1.,
            ]
        };
        for i in 0..24 {
            let a = i as f32 / 24.;
            let b = (i + 1) as f32 / 24.;
            let tone = 0.96 + 0.04 * (a * 91.).cos();
            let hand = ((a - 0.64 - 0.048 * pattern) * 4.5).clamp(0., 1.);
            let coverts = ivory.lerp(ash, hand * hand);
            for ((lo, hi), color) in
                bands(a)
                    .windows(2)
                    .zip(bands(b).windows(2))
                    .zip([ash, coverts, ash * 0.73])
            {
                if let ([u, v], [s, t]) = (lo, hi) {
                    self.quad(
                        [
                            feather(a, *u),
                            feather(b, *s),
                            feather(b, *t),
                            feather(a, *v),
                        ],
                        color * tone,
                        0.,
                    );
                }
            }
        }
    }
    pub fn bird(&mut self, mut b: Bird, land: Range, time: f32, face: Face) {
        let intact = !matches!(face, Face::Eyes(_));
        // Landing give and idle care pose this drawn copy only.
        let care = Care::new(b);
        b = care.posed(b);
        // A tuck leaves some wing area exposed; the falcon's pose closes fully
        // into a tear-drop there, slimmer than the others in body and breast.
        let falcon = b.kind == Kind::Falcon;
        let albatross = b.kind == Kind::Albatross;
        let slim = if falcon {
            b.fold = (b.fold / crate::flight::TUCK).min(1.);
            vec3(0.84, 0.86, 1.)
        } else if albatross {
            vec3(0.77, 0.7, 1.)
        } else {
            Vec3::ONE
        };
        let mut pose = Pose::new(b, time);
        pose.heave -= care.crouch;
        // A walker leans over its stance foot while the other swings through.
        let stride = if b.walking { b.speed.min(1.) } else { 0. };
        let waddle = 0.045 * stride * b.phase.cos();
        let rotation = b.pose() * glam::Quat::from_rotation_z(pose.roll + waddle);
        let start = self.0.len();
        let (coat, pale, ink, tail, patch) = match b.kind {
            Kind::Albatross => (0xf1f0e6, 0xfffcf2, 0x272626, 0xd9d6ca, 0xc2beb0),
            Kind::Hawk => (0x94512c, 0xffdd9f, 0x382733, 0xcc5725, 0xd88a44),
            Kind::Kite => (0x95442a, 0xfff4de, 0x302434, 0xb45228, 0xe7c49b),
            Kind::Jay => (0x276fba, 0xdbf8ff, 0x112448, 0x398ded, 0x64deff),
            // Adult golden eagle: dark chocolate all over, tawny covert bar.
            Kind::Eagle => (0x3b2616, 0x4d3220, 0x1a120c, 0x45321f, 0x9a7040),
            // Adult peregrine: slate blue above, ivory below, barred pale slate.
            Kind::Falcon => (0x4a5c74, 0xf4ecd6, 0x12161d, 0x566a84, 0x93a7bd),
            // Barn owl: golden buff washed with grey above, near white below.
            Kind::Owl => (0xc9984f, 0xf7f1e4, 0x2b2019, 0xdcbb84, 0xb3aca4),
        };
        let owl = b.kind == Kind::Owl;
        let span = b.kind.span();
        let [coat, pale, ink, tail, patch] = [coat, pale, ink, tail, patch].map(tint);
        // Warm/cool pigment and the dimensions of the paired covert bars
        // are inherited across the whole bird. Smaller flecks vary per tract.
        let gene = |lane| b.gene(lane);
        let warmth = gene(0.);
        // Build, proportions, wear and moult: one phenotype for the whole
        // bird, so its silhouette is its own from any distance.
        let phenotype = Phenotype::new(b.kind, &gene);
        let slim = slim * vec3(phenotype.build, phenotype.build, 1.);
        let pattern = gene(1.);
        let pigment = vec3(1. + 0.075 * warmth, 1., 1. - 0.091 * warmth);
        let coat = coat * pigment * (1. + 0.105 * gene(2.));
        let patch = patch * pigment * (1. + 0.12 * gene(3.));
        let tail = tail * pigment * (1. + 0.09 * gene(4.));
        let band = (0.68 + 0.055 * pattern, 0.046 + 0.022 * gene(5.));
        let eagle = b.kind == Kind::Eagle;
        // Skull, bill and throat shrink about the head for a big-spanned bird.
        let hs = head_scale(b.kind);
        let throat = 0.5 + 0.5 * hs;
        let spread = 1. - b.fold;
        let step = b.phase.sin() * stride;
        let head = vec3(
            0.,
            0.034 + 0.027 * b.fold,
            // Two head thrusts per stride, one for each footfall.
            -0.159 - 0.009 * stride * (2. * b.phase).sin(),
        );
        self.oval(vec3(0., -0.014, 0.), vec3(0.061, 0.056, 0.144), pale);
        self.oval(vec3(0., 0.013, 0.012), vec3(0.065, 0.056, 0.155), coat);
        // Scalloped mantle, overlapping toward the tail.
        for row in (-2..6).rev() {
            let u = row as f32 / 5.;
            let z = u * 0.134 - 0.079;
            let radius = (1. - ((z - 0.012) / 0.155).powi(2)).max(0.).sqrt();
            for i in -3..=3 {
                let w = (i as f32 + 0.32 * (row % 2) as f32) / 3.;
                let x = w * 0.047 * radius;
                // Follow the same ellipsoid as the breast, even where it
                // rounds steeply away under the throat in a downward glance.
                let surface = |z: f32| {
                    let r = 1. - (x / 0.065).powi(2) - ((z - 0.012) / 0.155).powi(2);
                    vec3(x, 0.013 + 0.056 * r.max(0.).sqrt(), z)
                };
                let end = z + 0.062 + 0.006 * (w * 13.).sin();
                let tip = surface(end) + vec3(w * 0.005, 0.004, 0.);
                self.quill(
                    surface(z),
                    tip,
                    Vec3::X * 0.012,
                    coat * (0.76 + 0.21 * u),
                    patch * (0.72 + 0.16 * gene(40. + row as f32 * 7. + i as f32)),
                );
                if owl {
                    // Stipple: a dark fleck tipped with a white pearl.
                    let p = surface(z).lerp(tip, 0.78) + Vec3::Y * 0.01;
                    let (dx, dz) = (Vec3::X * 0.0022, Vec3::Z * 0.0042);
                    self.quad([p - dx, p - dz, p + dx, p + dz], ink, 0.);
                    let q = p + dz * 1.4;
                    let (dx, dz) = (dx * 0.7, dz * 0.5);
                    self.quad([q - dx, q - dz, q + dx, q + dz], Vec3::ONE, 0.);
                }
            }
        }
        // Taper the breast into the moving throat and break up the pale
        // underside with staggered dark streaks following its curvature.
        if let Face::Mirror(rig) = face {
            let end = (rotation.inverse() * (rig.center - b.pos) / b.kind.span()
                - Vec3::Y * pose.heave)
                / slim;
            for t in [0.33, 0.66] {
                self.oval(
                    vec3(0., 0.024, -0.08).lerp(end, t),
                    vec3(0.042, 0.046, 0.05) * throat,
                    coat,
                );
            }
        } else if intact {
            self.oval(head * 0.68, vec3(0.047, 0.047, 0.068) * throat, coat);
        }
        // Streaks run along the breast; the falcon's are short cross bars.
        let (bar, run) = if falcon {
            (0.011, 0.03)
        } else if owl {
            (0.004, 0.014)
        } else {
            (0.0028, 0.14)
        };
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
                    let mark = gene(100. + row as f32 * 7. + i as f32);
                    let edge = vec3(side * angle.cos(), angle.sin(), 0.) * bar * (1. + 0.38 * mark);
                    let root = surface(z);
                    self.tri(
                        root - edge,
                        root + edge,
                        surface(z + run * (1. + 0.25 * mark)),
                        if b.kind == Kind::Jay {
                            patch
                        } else if falcon || owl {
                            ink.lerp(coat, 0.35)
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
        let gold = if albatross {
            tint(0xf2c5b9)
        } else if jay {
            ink
        } else if owl {
            tint(0xe8d8c4)
        } else {
            tint(0xf3a32e)
        };
        let disc = head - Vec3::Z * 0.068;
        if intact {
            let crown = match b.kind {
                Kind::Albatross => pale,
                Kind::Kite => tint(0xb5aca2),
                Kind::Jay => coat,
                Kind::Hawk => coat * 0.78,
                // Golden crown and nape over the dark face.
                Kind::Eagle => tint(0xb47a38) * pigment,
                // Dark helmet over ivory cheeks.
                Kind::Falcon => ink.lerp(coat, 0.25),
                Kind::Owl => coat.lerp(patch, 0.35),
            };
            // Heart-shaped facial disc: radial white plumes dished back from
            // the bill to a dark ruff. Lifting y by |x| notches the brow and
            // points the chin.
            let plumes = if owl { 24 } else { 0 };
            for i in 0..plumes {
                let (s, k) = ((i as f32 + 0.5) * TAU / 24.).sin_cos();
                let stagger = 0.0015 * (i % 2) as f32;
                let rim = vec3(s * 0.043, (k + 0.45 * s.abs()) * 0.038, 0.026 + stagger);
                let w = vec3(k, -s, 0.) * 0.0075;
                let white = pale.lerp(Vec3::ONE, 0.5);
                self.quill(disc, disc + rim, w, white, pale.lerp(coat, 0.3));
                let back = disc + Vec3::Z * 0.003;
                self.quill(
                    back + rim * 0.93,
                    back + rim * 1.18,
                    w,
                    ink.lerp(coat, 0.4),
                    ink,
                );
            }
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
                // Owl eyes sit in the disc and face forward; the rest look out.
                let (eye, face) = if owl {
                    (disc + vec3(side * 0.0175, 0.009, 0.01), Vec3::NEG_Z)
                } else {
                    (head + out * 0.036 + vec3(0., 0.004, -0.022), out)
                };
                if !owl && !albatross {
                    self.oval(eye + Vec3::Z * 0.011, vec3(0.006, 0.011, 0.027), ink);
                }
                if falcon {
                    // Malar stripe dropping from the eye across the cheek.
                    let malar = head + out * 0.031 + vec3(0., -0.01, -0.02);
                    self.oval(malar, vec3(0.006, 0.016, 0.01), ink);
                }
                let iris = if eagle || albatross {
                    tint(0x6a3c16)
                } else if owl {
                    ink * 0.3
                } else {
                    gold
                };
                self.oval(eye + face * 0.004, Vec3::splat(0.0084), iris);
                self.oval(eye + face * 0.007, Vec3::splat(0.0064), ink * 0.22);
                self.oval(
                    eye + face * 0.012 + Vec3::Y * 0.003,
                    Vec3::splat(0.0017),
                    Vec3::ONE,
                );
                // The nictitating membrane sweeps the eye every few seconds.
                if (time * 0.31 + warmth).rem_euclid(1.) < 0.03 {
                    self.oval(eye + face * 0.009, Vec3::splat(0.0078), pale * 0.8);
                }
                let brow = head + out * 0.036 + vec3(0., 0.013, -0.034);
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
            let (s, c) = (i * TAU / 24.).sin_cos();
            let r = (1. - t).sqrt();
            // The owl's short pale bill drops out of the disc feathers.
            let (girth, base, length, hook) = if owl {
                (0.6, 0.062, 0.016, 0.02 * t * t)
            } else if albatross {
                (0.92, 0.042, 0.087, 0.021 * t.powi(7))
            } else {
                (1., 0.043, 0.042, if jay { 0. } else { 0.027 * t.powi(5) })
            };
            head + vec3(
                0.015 * c * r * girth,
                0.014 * s * r * girth - hook - 0.003,
                -base - length * phenotype.bill * t,
            )
        };
        for k in 0..6 {
            let t = k as f32 / 6.;
            let next = (k + 1) as f32 / 6.;
            for j in 0..24 {
                let f = j as f32;
                self.quad(
                    [
                        bill(t, f),
                        bill(t, f + 1.),
                        bill(next, f + 1.),
                        bill(next, f),
                    ],
                    gold.lerp(
                        ink,
                        (t * if albatross {
                            0.12
                        } else if owl {
                            0.5
                        } else {
                            2.6
                        })
                        .min(1.),
                    ) * (0.82 + 0.18 * (f * TAU / 24.).sin()),
                    0.,
                );
            }
        }
        let bill_end = self.0.len();
        if matches!(face, Face::Free) {
            for [x, y, z, ..] in self.0.iter_mut().skip(skull) {
                let neck = head + Vec3::Z * 0.025;
                let mut v = neck + pose.gaze * care.head * (vec3(*x, *y, *z) - neck) + care.shift;
                v.y -= pose.heave * 0.75;
                [*x, *y, *z] = v.to_array();
            }
        }
        // Six pairs of rectrices pivot on the pygostyle, so the
        // tail opens as a true fan: each shaft turns about its own root and
        // the tips sweep an arc instead of sliding apart. The central pair
        // lies on top and each outer feather tucks under its neighbour, which
        // is how the closed tail stacks to the width of one feather.
        // Touchdown throws the fan open and pumps it once for balance; a
        // perched bird lets it hang below the bough as a counterweight, and a
        // walker bobs it against each footfall.
        let give = b.settle - b.settle.powi(3);
        let hang = if b.perch.is_some() { 0.045 } else { 0. };
        let pump = 0.05 * give * (b.settle * 9.).sin() - hang * b.fold
            + 0.007 * stride * (2. * b.phase).sin();
        let open = (0.031 + 0.069 * spread + 0.093 * b.brake + pose.fan + 0.06 * give)
            * if albatross { 0.57 } else { 1. };
        // A hard-braking fan cups the air like a spoon.
        let cup = 0.013 + 0.02 * b.brake.min(1.) + 0.012 * give;
        let rectrix = |t: f32| {
            // The eagle's tail is long and nearly square, about 40 cm.
            let length = match b.kind {
                Kind::Albatross => 0.214 - 0.042 * t.abs(),
                Kind::Kite => 0.218 + t.abs() * 0.137,
                Kind::Eagle => 0.265 - t * t * 0.009,
                Kind::Falcon => 0.262 - t * t * 0.03,
                Kind::Owl => 0.21 - t * t * 0.02,
                _ => 0.322 - t * t * 0.041,
            };
            let root = vec3(t * 0.022, -0.005 * t.abs(), 0.058);
            // Sideslip swings every shaft by the same angle about its root.
            let angle = (4. * t * open * (1. + pose.skew * t)).clamp(-1.35, 1.35) + pose.yaw;
            let (s, c) = angle.sin_cos();
            let shaft = length * phenotype.tail - 0.058;
            let tip = vec3(
                root.x + s * shaft + pose.rudder,
                0.012 - t * t * cup
                    + b.brake * 0.067
                    + t * b.bank * 0.029
                    + pose.elevator
                    + t * pose.twist
                    + pump,
                root.z + c * shaft,
            );
            (root, tip, vec3(c, 0., -s))
        };
        for i in 0..12 {
            let t = (i as f32 - 5.5) / 5.5;
            let (root, tip, across) = rectrix(t);
            // Outer rectrices are narrower and a shade darker.
            self.quill(
                root,
                tip,
                across
                    * ((0.017 + b.brake * 0.013 + pose.fan * 0.08 + 0.01 * give)
                        * (1. - 0.16 * t.abs())),
                tail * (1. - 0.1 * t.abs()),
                pale.lerp(tail, 0.19 + 0.16 * gene(140. + (i as f32 - 5.5).abs())),
            );
        }
        // Tail coverts shingle off the rump and vent over the quill roots
        // and ride the fan, so no bare hinge shows when the tail works.
        for i in -2..=2 {
            let t = i as f32 / 2.5;
            let (root, tip, across) = rectrix(t * 0.8);
            let lap = 0.4 - 0.06 * t * t;
            self.quill(
                vec3(t * 0.028, 0.04 - 0.012 * t * t, 0.122),
                root.lerp(tip, lap) + Vec3::Y * 0.007,
                across * 0.015,
                coat * 0.9,
                patch * 0.8,
            );
            self.quill(
                vec3(t * 0.024, -0.036 + 0.008 * t * t, 0.118),
                root.lerp(tip, lap + 0.1) - Vec3::Y * 0.008,
                across * 0.014,
                pale * 0.96,
                pale * 0.82,
            );
        }
        for side in [-1., 1.] {
            let out = Vec3::X * side;
            let leg = out * 0.027 + vec3(0., -0.066 + 0.025 * spread, 0.042 - side * step * 0.044);
            let foot = if jay { tint(0x50647a) } else { gold };
            // Feathered "booted" tarsus on the eagle; bare yellow toes.
            let shin = if eagle { coat.lerp(patch, 0.3) } else { foot };
            if let Some(p) = b.perch {
                let span = b.kind.span();
                let length = p.tip.distance(p.joint);
                let axis = grip_axis(p);
                let flank = axis.cross(Vec3::Y);
                let inverse = rotation.inverse();
                let local = |v: Vec3| inverse * (v - b.pos) / span - Vec3::Y * pose.heave;
                let inset = (0.023 * span).min(0.5 * length);
                let along = (b.pos - p.joint + rotation * leg * span).dot(axis);
                let palm = p.joint
                    + axis * along.clamp(inset, length - inset)
                    + Vec3::Y * (p.radius + 0.009 * span);
                // Sit down onto the grip: thigh in its feathers, the ankle
                // folded back, the tarsus rising from the palm.
                let ankle = local(palm);
                let hock = Self::hock(leg, ankle);
                let thigh = if eagle { shin } else { pale.lerp(coat, 0.35) };
                let drum = (hock - leg).abs() * 0.5;
                self.oval(
                    leg.lerp(hock, 0.42),
                    vec3(0.013, 0.012 + drum.y, 0.013 + drum.z),
                    thigh,
                );
                self.limb(leg, hock, 0.009, 0.0065, thigh);
                self.limb(hock, ankle, 0.0065, 0.0055, shin);
                // Opposed toes follow the upper bevel, with reach in wingspans
                // (about 8 cm on the eagle, not a scaled-up hawk's 14 cm).
                let toe = if eagle { 0.04 } else { 0.069 };
                let reach = (HEX_SIDE * p.radius).min(toe * span);
                let w = axis * (0.0045 * span);
                // Three toes wrap the bough ahead of the bird and the hallux
                // locks behind it; the owl swings its outer toe back too.
                let fore = if (rotation * Vec3::NEG_Z).dot(flank) < 0. {
                    -flank
                } else {
                    flank
                };
                let (front, rear): (&[f32], &[f32]) = if owl {
                    (&[-0.013, 0.013], &[-0.013, 0.013])
                } else {
                    (&[-0.017, 0., 0.017], &[0.])
                };
                for (curl, toes) in [(fore, front), (-fore, rear)] {
                    for &splay in toes {
                        let fan = axis * (splay * span);
                        let heel = palm + fan * 0.4;
                        let knuckle = palm + fan + (curl - Vec3::Y * (0.5 / HEX_SIDE)) * reach;
                        let claw = knuckle + (curl * 0.009 - Vec3::Y * 0.012) * span;
                        let edge = w * 0.55;
                        self.quad(
                            [heel - w, heel + w, knuckle + edge, knuckle - edge].map(local),
                            foot,
                            0.,
                        );
                        self.tri(
                            local(knuckle - edge),
                            local(knuckle + edge),
                            local(claw),
                            ink,
                            0.,
                        );
                    }
                }
            } else {
                // Standing legs fold under a crouch, so the feet stay put
                // whatever the wings do. Each foot plants under the body,
                // then lifts with curled toes and swings through. In the
                // air the legs lie clenched along the belly, drop and open
                // their toes into a flare, and trail a launch.
                let (hip, sole, grip) = if b.walking {
                    let hip = vec3(leg.x, -0.066, 0.042 - side * step * 0.012);
                    let lift = (side * b.phase.cos()).max(0.) * stride;
                    // Plant each sole against the actual local terrain in
                    // world space. Clamp reach at a ledge and leave airborne
                    // hops, paddling and the top of a rock arch untouched.
                    let span = b.kind.span();
                    let mut sole = vec3(leg.x, -0.125 - pose.heave, 0.026 - side * step * 0.05);
                    let world = b.pos + rotation * (sole + Vec3::Y * pose.heave) * span;
                    let patch = land.surface(world.xz());
                    let correction = (patch.bed - world.y) / span + 0.008;
                    if !patch.wet() && correction.abs() < 0.075 {
                        sole += rotation.inverse() * (Vec3::Y * correction.clamp(-0.04, 0.04));
                    }
                    sole.y += 0.026 * lift;
                    (hip, sole, 0.55 * lift)
                } else {
                    let drop = 0.07 * b.reach;
                    let e = (drop / 0.05).min(1.);
                    let e = e * e * (3. - 2. * e);
                    let swing = b.reach * (0.04 - 0.075 * b.brake.min(1.));
                    // A closed wing lowers the hip: keep a stoop's feet in.
                    let tucked = vec3(0., -0.008 + 0.025 * b.fold, 0.046);
                    let out = vec3(0., -0.02 - drop, swing);
                    (leg, leg + tucked.lerp(out, e), 0.92 * (1. - e))
                };
                let thigh = if eagle { shin } else { pale.lerp(coat, 0.35) };
                let size = if eagle { 0.8 } else { 1. };
                self.leg(hip, sole, grip, size, [thigh, shin, foot, ink]);
            }
            let wing = pose.wing(b, side);
            if albatross {
                self.albatross_wing(wing, side, b.fold, pattern);
                continue;
            }
            // Skeleton, folding and every feather tract belong to `anatomy`.
            let dye = Dye {
                coat,
                pale,
                ink,
                patch,
                bar: band,
                pattern,
            };
            anatomy::feathers(
                &wing,
                b,
                side,
                phenotype,
                dye,
                &gene,
                &mut |q: anatomy::Quill| self.quill(q.base, q.tip, q.width, q.tone, q.bar),
            );
        }
        for (index, [x, y, z, ..]) in self.0.iter_mut().enumerate().skip(start) {
            let in_head = (skull..bill_end).contains(&index);
            let local = vec3(*x, *y, *z);
            let local = if in_head {
                head + (local - head) * hs
            } else if index < skull {
                local * slim
            } else {
                local
            };
            // Mirror and eye view share one skull pose, including the bill.
            let v = if let Face::Eyes(rig) | Face::Mirror(rig) = face
                && in_head
            {
                rig.center + rig.skull * (local - head) * b.kind.span()
            } else {
                b.pos + rotation * (local + Vec3::Y * pose.heave) * span
            };
            [*x, *y, *z] = v.to_array();
        }
    }
    // Same lattice, diagonal, halo normals, water and adaptive sill whether
    // a cell belongs to the moving mesh or an independently resident block.
    pub fn outer_block(&mut self, r: Range, corner: Vec2, scale: u8, seam: glam::IVec2) {
        self.grids::<10>(r, corner + BLOCK * 0.5 * f32::from(scale), scale, seam);
    }

    fn rings(&mut self, r: Range, center: Vec2) {
        self.grids::<40>(r, center, 0, glam::IVec2::ZERO);
    }

    fn grids<const N: i32>(&mut self, r: Range, center: Vec2, scale: u8, seam: glam::IVec2) {
        let block = scale != 0;
        // Replace every ring cell over the reach's block with a fixed patch,
        // when the block lies wholly inside the outermost ring.
        let far = (center / 512.).round() * 512.;
        let reach = r.reach.filter(|w| {
            if scale > 1 {
                return false;
            }
            let span = (N * 256) as f32;
            (w.block - far).min_element() >= -span && (w.block + 256. - far).max_element() <= span
        });
        let sill = r.vale.filter(|v| v.generated.is_none()).map(|vale| Sill {
            vale,
            center: vec2(-440., (vale.river(-440.).y / 16.).round() * 16.),
        });
        let host = r.vale;
        let woodland = !block && host.is_some();
        let stand = woodland.then(|| copse::Stand::sample(r, center));
        let mut rim = std::collections::HashMap::new();
        let mut seams = Vec::new();
        let mut inner = center;
        for level in (if block { 8 } else { 0 })..9 {
            let step = (1 << level) as f32 * f32::from(scale.max(1));
            let outer = level == 8 && host.is_some();
            let anchor = if block {
                center
            } else if outer {
                block_anchor(center)
            } else {
                (center / (2. * step)).round() * (2. * step)
            };
            let hollow = level > 0 && !block;
            let cut = ((inner - anchor) / step).as_ivec2();
            inner = anchor;
            let vertex = |x: i32, z: i32| {
                let p = anchor + vec2(x as f32, z as f32) * step;
                // Leave one row inside each cutout for the rim normals.
                // No emitted triangle or normal uses the remaining samples.
                if (hollow && (x - cut.x).abs().max((z - cut.y).abs()) < N / 2 - 1)
                    || reach
                        .is_some_and(|w| (p - (w.block + 128.)).abs().max_element() < 128. - step)
                {
                    return point(p, 0.).extend(0.);
                }
                // On a 2:1 boundary collapse odd edge samples onto the
                // adjacent coarse segment; same-resolution edges stay exact.
                let edge = if x.abs() == N && z % 2 != 0 && (!outer || x == seam.x * N) {
                    Vec2::Y
                } else if z.abs() == N && x % 2 != 0 && (!outer || z == seam.y * N) {
                    Vec2::X
                } else {
                    Vec2::ZERO
                };
                let sample = |q| {
                    if let Some(vale) = r.vale {
                        // Never bake a passing crest into a static river triangle.
                        let s = vale.surface(r, q);
                        vec2(s.bed, s.water_y)
                    } else {
                        vec2(r.base_bed(q), 0.)
                    }
                };
                let h = if edge == Vec2::ZERO
                    || (!block && sill.is_some_and(|s| s.retain(p, edge, step)))
                {
                    sample(p)
                } else {
                    (sample(p - edge * step) + sample(p + edge * step)) * 0.5
                };
                point(p, h.x).extend(h.y)
            };
            // Reuse the height field to shade the slopes smoothly. Terrain
            // vertices carry a normal in the colour channel.
            let grid: Vec<Vec<_>> = (-N - 1..=N + 1)
                .map(|z| (-N - 1..=N + 1).map(|x| vertex(x, z)).collect())
                .collect();
            if let Some(stand) = &stand
                && (16. ..=64.).contains(&step)
            {
                stand.draw(self, &grid, anchor, step, cut, center);
            }
            let mut prev: Vec<Bank> = Vec::new();
            let mut canopy: Vec<Option<copse::Cover>> = Vec::new();
            for (z, rows) in (-N - 1..N).zip(grid.windows(3)) {
                let [north, row, south] = rows else { continue };
                let next: Vec<_> = row
                    .windows(3)
                    .zip(north.iter().zip(south).skip(1))
                    .filter_map(|(line, (n, s))| {
                        let [l, p, r] = line else { return None };
                        let normal = (*s - *n)
                            .truncate()
                            .cross((*r - *l).truncate())
                            .normalize_or(Vec3::Y);
                        // Signed curvature from the same halo as the normal.
                        // A cup sees less sky; a convex blade catches the key.
                        let mat = if host.is_some_and(|v| v.generated.is_some()) {
                            let bend = (4. * p.y - n.y - s.y - l.y - r.y) / step;
                            1.5 + 0.45 * (bend * normal.y).clamp(-1., 1.)
                        } else {
                            rock(host, p.x, p.z)
                        };
                        Some(([p.x, p.y, p.z, normal.x, normal.y, normal.z, mat], p.w))
                    })
                    .collect();
                if woodland && step >= 16. {
                    let row: Vec<_> = next
                        .iter()
                        .zip(-N..=N)
                        .map(|(&v, x)| {
                            let offset = (x - cut.x).abs().max((z + 1 - cut.y).abs());
                            if offset < N / 2 {
                                return None;
                            }
                            // Reuse both height and species across the 2:1 seam.
                            let ([px, _, pz, ..], _) = v;
                            let key = vec2(px, pz).as_ivec2();
                            if offset == N / 2 && step > 16. {
                                return rim.get(&key).copied();
                            }
                            let sample = copse::Cover::sample(r, center, v)?;
                            if !outer && x.abs().max((z + 1).abs()) == N {
                                rim.insert(key, sample);
                            }
                            Some(sample)
                        })
                        .collect();
                    for (x, (ab, dc)) in (-N..N).zip(canopy.windows(2).zip(row.windows(2))) {
                        if (-N / 2..N / 2).contains(&(x - cut.x))
                            && (-N / 2..N / 2).contains(&(z - cut.y))
                        {
                            continue;
                        }
                        if let ([a, b], [d, c]) = (ab, dc) {
                            let gap = (2 * (x - cut.x) + 1).abs().max((2 * (z - cut.y) + 1).abs());
                            let seam = (step > 16. && gap == N + 1).then_some(&rim);
                            copse::Cover::emit(self, [*a, *b, *c, *d], seam);
                        }
                    }
                    canopy = row;
                }
                for (x, (ab, dc)) in (-N..N).zip(prev.windows(2).zip(next.windows(2))) {
                    if hollow
                        && (-N / 2..N / 2).contains(&(x - cut.x))
                        && (-N / 2..N / 2).contains(&(z - cut.y))
                    {
                        continue;
                    }
                    if let ([(a, wa), (b, wb)], [(d, wd), (c, wc)]) = (ab, dc) {
                        if let Some(w) = reach {
                            if stream::inside(w.block, a) && stream::inside(w.block, c) {
                                continue;
                            }
                            if stream::inside(w.block, a) || stream::inside(w.block, c) {
                                for [u, v] in [[a, b], [b, c], [d, c], [a, d]] {
                                    if stream::rim(w.block, u) && stream::rim(w.block, v) {
                                        seams.push([*u, *v]);
                                    }
                                }
                            }
                        }
                        if let Some(s) = sill
                            && scale <= 1
                            && seam == glam::IVec2::ZERO
                            && step >= 8.
                            && (anchor + vec2(x as f32, z as f32) * step - s.center)
                                .abs()
                                .max_element()
                                <= 96. + step * 3.
                        {
                            s.tile(self, r, step, [(*a, *wa), (*b, *wb), (*c, *wc), (*d, *wd)]);
                            continue;
                        }
                        self.0.extend([*a, *b, *c, *a, *c, *d]);
                        if let Some(vale) = r.vale {
                            // Same triangles on both surfaces: depth testing
                            // cuts the shoreline even through a steep chute.
                            let corners = [(*a, *wa), (*b, *wb), (*c, *wc), (*d, *wd)];
                            // Beyond the last riffle, carry velocity and depth
                            // on this same lattice down to slack water. The sea
                            // shader cedes exactly this patch (see water()).
                            // Downstream and side edges align even at 256 m.
                            let ([west, _, north, ..], [east, _, _, ..]) = (*a, *c);
                            let marsh =
                                east > 2010. && west < 3072. && (-1536. ..-256.).contains(&north);
                            if corners
                                .iter()
                                .any(|&([_, y, ..], h)| h > y && (h > 0. || marsh))
                            {
                                let [a, b, c, d] = corners.map(|([x, y, z, ..], h)| {
                                    let flow = vale.current(vec2(x, z), h - y);
                                    [x, h, z, flow.x, flow.y, h - y, 7.]
                                });
                                self.0.extend([a, b, c, a, c, d]);
                            }
                        }
                    }
                }
                prev = next;
            }
        }
        if let Some(s) = sill.filter(|_| !block) {
            s.spray(self, r);
        }
        if let Some(w) = reach {
            stream::patch(&mut self.0, r, w, &seams);
        }
    }
    pub fn landscape(&mut self, r: Range, center: Vec2) {
        if r.ocean {
            crate::ocean::draw(self);
            crate::coast::draw(self, r);
        } else if r.canyon {
            crate::canyon::draw(self, r);
            crate::arch::draw(self, r);
            crate::arroyo::draw(self, r);
        } else {
            // Let nearby opaque crowns reject hidden terrain and sky
            // fragments before evaluating either atmospheric shader.
            self.forest(r, center);
            if let Some(vale) = r.vale.filter(|v| v.generated.is_none()) {
                let start = self.0.len();
                crate::arch::draw(self, r);
                // The spans are cut from the same red beds as their abutments.
                for [x, _, z, .., mat] in self.0.iter_mut().skip(start) {
                    *mat = rock(Some(vale), *x, *z);
                }
                self.cedars(r, vale, center);
                marsh::draw(self, r, vale, center);
            }
            self.rings(r, center);
        }
        // The diamond walls' nearest point is radius / sqrt(2). Keep
        // them behind the entire visible terrain, even on the diagonals.
        let (cap, radius) = if r.vale.is_some() {
            (150000., 200000.)
        } else {
            (30000., 40000.)
        };
        for (altitude, size, mat) in [(0., 12000., 2.), (14000., cap, 3.), (-14000., cap, 3.)] {
            // The swell grid is the water here; the Vale's is drawn by render.rs.
            if mat == 2. && (r.ocean || r.vale.is_some()) {
                continue;
            }
            let at = |x, z| point(center + vec2(x, z) * size, altitude);
            self.quad(
                [at(-1., -1.), at(1., -1.), at(1., 1.), at(-1., 1.)],
                Vec3::ONE,
                mat,
            );
        }
        for i in 0..4 {
            let wall = |j: f32, y| point(center + Vec2::from_angle(j * TAU / 4.) * radius, y);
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
    }
    // The first box covers both moraine lobes. Cull a box only when even
    // its closest possible stem has finished fading.
    fn cedars(&mut self, r: Range, vale: crate::drainage::Vale, center: Vec2) {
        const LAST: f32 = 6100.;
        const FADE: f32 = 800.;
        let local = (center / TREE_CELL).floor();
        let [a, _, c] = vale.stands();
        for (anchor, half) in [(a, 38), (c, 20)] {
            let reach = (half + 1) as f32 * TREE_CELL * std::f32::consts::SQRT_2;
            if anchor.distance_squared(center) > (LAST + reach).powi(2) {
                continue;
            }
            let origin = (anchor / TREE_CELL).floor();
            for z in -half..=half {
                for x in -half..=half {
                    let cell = origin + vec2(x as f32, z as f32);
                    let offset = cell - local;
                    if offset.min_element() >= -70. && offset.max_element() < 70. {
                        continue;
                    }
                    let (site, n) = r.tree_site(cell);
                    if n < 0.27 || vale.stand(site) < 0.06 {
                        continue;
                    }
                    // Use elder's age roll before the terrain and competition
                    // queries. Keep veterans and the landmark until last.
                    let age = if r.elder_cell == Some(cell) {
                        1.
                    } else {
                        r.scatter(cell + vec2(83., 113.))
                    };
                    let d = site.distance(center);
                    let end = LAST - 2200. * (1. - age) - 400. * (1. - n);
                    if d >= end {
                        continue;
                    }
                    let Some(t) = r.tree(cell) else { continue };
                    // Grow the opaque silhouette inside the sprays, then
                    // contract the detail onto the stem under its cover.
                    let blend = (d - 1300. - 800. * age) / 320.;
                    if blend > 0. {
                        let width = blend.min(1.).min((end - d) / FADE);
                        self.cedar_outline(t, age, width);
                    }
                    if blend < 2. {
                        let start = self.0.len();
                        self.cedar(r, cell, t, center);
                        if blend > 1. {
                            for [x, _, z, ..] in self.0.iter_mut().skip(start) {
                                *x += (site.x - *x) * (blend - 1.);
                                *z += (site.y - *z) * (blend - 1.);
                            }
                        }
                    }
                }
            }
        }
    }
    // Four crown faces and a crossed bole. Fade breadth, never the
    // skyline height; sink the foot into the coarser terrain rings.
    fn cedar_outline(&mut self, t: Tree, age: f32, width: f32) {
        let h = t.height;
        let top = t.base + Vec3::Y * h;
        let skirt = top - Vec3::Y * (h * (0.45 + 0.12 * age));
        let span = h * (0.176 + 0.044 * t.n + 0.025 * age) * width;
        let tone = if !t.ancient() && t.n > 0.93 {
            tint(0xb38235)
        } else {
            tint(0x215247).lerp(tint(0x526d38), t.n)
        };
        let foot = t.base - Vec3::Y * 6.;
        for axis in [Vec3::X, Vec3::Z] {
            let r = axis * (t.radius() * width);
            self.tri(foot - r, foot + r, top, tint(0x54372a), 4.);
            for sign in [-1., 1.] {
                let a = skirt + axis * (span * sign);
                let b = skirt + axis.cross(Vec3::Y) * (span * sign);
                self.paint([(a, tone * 0.58), (b, tone * 0.72), (top, tone * 1.12)]);
            }
        }
    }
    // The section rings follow the same endpoints and taper as wood::hit.
    // Bleached fractures and cedar-red channels stay rigid in the wind.
    fn timber(&mut self, limb: &crate::elder::Limb, sides: i32) {
        let axis = (limb.b - limb.a).normalize_or(Vec3::Y);
        let u = axis.any_orthonormal_vector();
        let v = axis.cross(u);
        let length = limb.a.distance(limb.b);
        let seed = (limb.a.y * 1.71 + limb.b.x).rem_euclid(16.);
        let wood = if limb.silver {
            tint(0x887865)
        } else {
            tint(0x58392e).lerp(tint(0x524037), seed / 16.)
        };
        let branch = axis.y < 0.94 && !limb.silver;
        let elbow = branch && limb.fan == 0. && axis.y > 0.;
        let broken = limb.silver && limb.end < 0.2;
        let ray = |i: i32| {
            let (s, c) = (i as f32 * TAU / sides as f32).sin_cos();
            (u * c + v * s, (seed + i as f32 * 2.4).sin())
        };
        let mut left = ray(0);
        for j in 1..=sides {
            let right = ray(if j == sides { 0 } else { j });
            let edge = |t: f32, waist: f32, shade: f32| {
                let radius = limb.start + (limb.end - limb.start) * t;
                let center = limb.a.lerp(limb.b, t);
                let corner = |(dir, flute): (Vec3, f32), i| {
                    let inset = if broken && t == 1. {
                        limb.end * (0.58 + 0.56 * flute)
                    } else {
                        0.
                    };
                    let r = radius * waist * (0.973 + 0.027 * flute);
                    let pos = center + dir * r - axis * inset;
                    let col = wood * (shade * (0.94 + 0.13 * flute));
                    Self::bark_vertex(pos, col, i, seed + length * t - inset)
                };
                [corner(left, j - 1), corner(right, j)]
            };
            let mut ring = edge(0., 1., if branch { 0.49 } else { 0.83 });
            if sides > 6 && branch {
                // Compressed collar just outside the parent stem. No decals
                // above the collision surface or coincident bark ridges.
                let shoulder = if elbow { 0.21 } else { 0.11 };
                for (t, waist, shade) in [
                    (shoulder * 0.81, 0.97, 0.67),
                    (shoulder, 1., 1.18),
                    (shoulder * 1.32, 0.93, 0.94),
                ] {
                    let [a, b] = ring;
                    ring = edge(t, waist, shade);
                    let [c, d] = ring;
                    self.shaded([a, b, d, c]);
                }
            }
            let [a, b] = ring;
            let [c, d] = edge(1., 1., if elbow { 0.78 } else { 1.06 });
            self.shaded([a, b, d, c]);
            // The two cut planes diverge on the outside of a bent elbow.
            // Roll a blunt knuckle into the existing spherical end contact.
            if elbow && sides > 6 {
                let roll = |(pos, col, _): (Vec3, Vec3, f32)| {
                    let lip = limb.b.lerp(pos, 0.78) + axis * (0.56 * limb.end);
                    (lip, col * 1.17)
                };
                let low = roll(c);
                let high = roll(d);
                let end = limb.b + axis * (0.79 * limb.end);
                self.paint([(c.0, c.1), (d.0, d.1), high]);
                self.paint([(c.0, c.1), high, low]);
                self.paint([low, high, (end, wood * 0.77)]);
            } else if limb.end < 0.3 || sides > 6 {
                let center = if broken {
                    limb.b - axis * (limb.end * 0.74)
                } else {
                    limb.b
                };
                self.paint([(center, wood * 0.64), (c.0, c.1), (d.0, d.1)]);
            }
            left = right;
        }
    }

    // A secondary shoot rides just above the shoulder of its parent. Only
    // the split ends and trailing scales extend beyond the distant silhouette.
    fn spray(&mut self, crest: Vec3, hem: Vec3, tip: Vec3, tone: Vec3, skew: f32) {
        let twig = hem.lerp(tip, 0.43 + 0.19 * skew);
        let lift = Vec3::Y * (crest.y - twig.y);
        let root = crest.lerp(twig, 0.23);
        let ridge = crest.lerp(twig, 0.7) + lift * 0.19;
        let sun = tone * 1.26;
        let gold = tone.lerp(tint(0xb59c51), 0.21);
        for (edge, reach) in [(hem, 0.78), (tip, 0.61)] {
            let shoulder = crest.lerp(edge, 0.77) + lift * 0.11;
            let end = twig.lerp(edge, reach) + (twig - crest) * (0.12 + 0.05 * skew);
            self.paint([(root, tone * 0.73), (ridge, sun), (shoulder, tone)]);
            self.paint([(shoulder, tone), (ridge, sun), (end, gold)]);
            self.paint([(ridge, sun), (end, gold), (twig, tone * 0.63)]);
            let t = 0.57 + 0.16 * skew;
            let sag = 0.35 + 0.12 * skew;
            let hang = twig.lerp(end, t) + (end - ridge) * 0.18 - lift * sag;
            self.paint([
                (twig.lerp(end, t - 0.31), tone * 0.68),
                (twig.lerp(end, t + 0.27), gold),
                (hang, tone * 0.87),
            ]);
        }
    }

    // Five interlocking miniature crowns spiral down each live leader.
    // The broad shoulders wrap past the stem; the lower pair of faces
    // carries reflected light under each bough, even looking straight up.
    fn mantle(&mut self, bud: Vec3, span: Vec2, light: Vec2, tone: Vec3, fine: bool) {
        let phase = bud.y * 0.91 + bud.x * 0.37;
        let mut dir = Vec2::from_angle(phase);
        for j in 0..5 {
            let tier = j as f32 * 0.25;
            let skew = (phase * 2.3 + tier * 17.).sin();
            let exposure = dir.dot(light);
            let reach = span.x * (0.62 + 0.46 * tier) * (1. + 0.14 * exposure + 0.1 * skew);
            let out = point(dir, 0.) * reach;
            let side = point(dir.perp(), 0.) * reach;
            let down = Vec3::Y * span.y;
            let root = bud - down * (tier * (0.51 + 0.04 * skew));
            let fall = down * (0.39 + 0.08 * tier);
            let crest = root - out * 0.19 + side * (0.13 * skew);
            // Long, flat cedar sprays divide into drooping fingers at the
            // outer margin rather than closing into a continuous skirt.
            let keel = root - fall - out * 0.24;
            let tip = root + out + side * (0.23 * skew) - fall * (0.84 - 0.12 * skew);
            let col = tone * (1.18 - 0.39 * tier + 0.09 * exposure);
            let new = col * vec3(1.29, 1.18, 0.97);
            for sign in [-1., 1.] {
                let bend = sign * skew;
                let hem = root + out * (0.21 + 0.19 * bend) + side * (sign * 0.84 + 0.11 * skew)
                    - fall * (0.56 + 0.21 * bend);
                let edge = col * (0.93 - 0.17 * bend);
                let notch = hem.lerp(tip, 0.56 + 0.13 * bend).lerp(crest, 0.29);
                let fork = hem.lerp(tip, 0.32) + out * (0.13 + 0.08 * bend) - fall * 0.36;
                self.paint([(crest, col * 1.13), (hem, edge), (fork, edge * 0.88)]);
                self.paint([(crest, col * 1.13), (fork, edge), (notch, col * 0.58)]);
                self.paint([(crest, col * 1.13), (notch, edge), (tip, new)]);
                self.paint([(keel, col * 0.32), (tip, col * 0.76), (notch, edge * 0.54)]);
                self.paint([(keel, col * 0.32), (notch, edge * 0.54), (hem, edge * 0.64)]);
                if fine {
                    self.spray(crest, hem, tip, edge, bend);
                }
            }
            dir = dir.perp() * 0.67546 - dir * 0.73739;
        }
    }

    fn cedar(&mut self, r: Range, cell: Vec2, t: Tree, center: Vec2) {
        let Tree {
            base,
            height: h,
            n,
            perch,
            ..
        } = t;
        let distance = base.xz().distance_squared(center);
        let near = distance < (75. + 42. * n).powi(2);
        let old = t.ancient();
        let main = old && perch.is_some();
        let bark = tint(0x54372a);
        if let Some(p) = perch {
            self.bough(p, if main { tint(0xc78c51) } else { bark });
        }
        let tone = if !old && n > 0.93 {
            tint(0xb38235)
        } else {
            tint(0x215247).lerp(tint(0x526d38), r.noise(base.xz() * 0.021))
        };
        if old {
            let sides = if main { 9 } else { 5 };
            let green = tone.lerp(tint(0x196052), if main { 0.67 } else { 0. });
            r.scaffold(cell, t, |limb| {
                self.timber(&limb, sides);
                if limb.fan > 0. {
                    let light = (limb.b - base).xz().normalize_or(Vec2::X);
                    for (u, scale) in [(0., 1.), (0.53, 0.84)] {
                        let bud = limb.b.lerp(limb.a, u);
                        let width = limb.fan * scale;
                        let mut crown = bud + Vec3::Y * (width * 0.23);
                        let mut span = vec2(width, width * 1.41);
                        if let Some(p) = perch {
                            // Raise the skirt over the grip and keep the lateral
                            // fork compact behind it, out of the falls sightline.
                            let above = bud.y - p.joint.y;
                            if above > 5. {
                                span.y = span.y.min((above - 3.) * 0.86);
                            } else if above > -5. {
                                span *= 0.55;
                                crown = bud;
                            }
                        }
                        // Stagger the extra shoots across the giant's many forks.
                        let fine = distance < (60. + 7. * width).powi(2);
                        self.mantle(crown, span, light, green * (1. - 0.38 * u), fine);
                    }
                }
            });
        } else {
            let light = r.light_gap(cell, t);
            let top = base + Vec3::Y * h;
            let sides = if near { 6 } else { 4 };
            for j in 0..sides {
                let rim = |i: i32| {
                    let a = i as f32 * TAU / sides as f32;
                    base + point(Vec2::from_angle(a) * t.radius(), 0.)
                };
                let col = bark * (0.8 + 0.15 * (j % 3) as f32);
                self.tri(rim(j), rim(j + 1), top, col, 4.);
            }
            let age = r.scatter(cell + vec2(83., 113.));
            let width = h * (0.176 + 0.044 * n + 0.025 * age);
            let depth = h * (0.45 + 0.12 * age);
            let tone = tone.lerp(tint(0x788046), 0.17 * (1. - age));
            self.mantle(top, vec2(width, depth), light, tone, near);
        }
        if near {
            self.bracken(t, r);
        }
    }

    fn bracken(&mut self, t: Tree, r: Range) {
        let count = if t.ancient() { 7 } else { 2 };
        for i in 0..count {
            let a = t.n * 37. + i as f32 * 2.4;
            let patch = t.base.xz() + Vec2::from_angle(a) * (t.radius() + 0.93);
            let root = point(patch, r.bed(patch) - 0.07);
            let fern = tint(0x789449) * (0.82 + a.sin() * 0.22);
            for j in 0..6 {
                let angle = a + j as f32 * 2.4;
                let ray = Vec2::from_angle(angle);
                let tip = root + point(ray, 0.38 + 0.32 * angle.sin());
                let spine = root.lerp(tip, 0.59) + Vec3::Y * 0.54;
                for sign in [-1., 1.] {
                    let shoulder = spine + point(ray.perp() * (0.14 * sign), -0.12);
                    let leaf = (shoulder, fern * 0.71);
                    self.paint([(root, fern * 0.31), (spine, fern), leaf]);
                    self.paint([(spine, fern), leaf, (tip, fern * 1.11)]);
                }
            }
        }
    }

    fn forest(&mut self, r: Range, center: Vec2) {
        let forest = (center / TREE_CELL).floor();
        let bark = tint(0x4e382a);
        let moss = bark.lerp(tint(0x4a5a26), 0.45) * 0.8;
        let snag = tint(0x857b70);
        let fern = tint(0x4f6b2a);
        for z in -70..70 {
            for x in -70..70 {
                let cell = forest + vec2(x as f32, z as f32);
                let Some(
                    tree @ Tree {
                        base,
                        height: h,
                        n,
                        perch,
                        ..
                    },
                ) = r.tree(cell)
                else {
                    continue;
                };
                // Any tree with a habit is drawn from the growth skeleton.
                if let Some(habit) = tree.habit {
                    self.grown(r, tree, habit, center);
                    continue;
                }
                if r.vale.is_some_and(|v| v.stand(base.xz()) >= 0.06) {
                    self.cedar(r, cell, tree, center);
                    continue;
                }
                if let Some(p) = perch {
                    self.bough(p, bark);
                }
                let tone = cedar_tone(n, h);
                // Pure per-tree hash: a rebuild never reshapes a tree, and
                // near and far forms share breadth and crown lift.
                let hash = |k: f32| ((n * 91.7 + k * 12.99).sin() * 43758.55).rem_euclid(1.);
                let girth = 0.78 + 0.44 * hash(1.);
                let bole = 0.2 + 0.12 * hash(2.) * h.min(21.) / 15.;
                // Dither the detail radius so a rebuild never swaps a whole ring.
                let near = 88. + 36. * hash(3.);
                let close = base.xz().distance_squared(center) < near * near;
                let crown = base + Vec3::Y * h;
                // Faceted bark ridges, mossy at the foot.
                let sides = if close { 7 } else { 5 };
                let r0 = tree.radius();
                for j in 0..sides {
                    let rim =
                        |i: f32| base + point(Vec2::from_angle(i * TAU / sides as f32) * r0, 0.);
                    let shade = if j % 2 == 0 { 1.12 } else { 0.82 };
                    let foot = moss * shade;
                    let (a, b) = (rim(j as f32), rim(j as f32 + 1.));
                    self.paint([(a, foot), (b, foot), (crown, bark * shade)]);
                }
                let collar = r0 * (1. - 1.5 / h);
                if close {
                    // Buttress roots, then a fern skirt hugging the trunk so
                    // it needs no ground height beyond the tree's own.
                    for j in 0..5 {
                        let a = (j as f32 + hash(4.)) * TAU / 5.;
                        let at = |da: f32, d: f32, y: f32| {
                            base + point(Vec2::from_angle(a + da) * d, 1.5 + y)
                        };
                        let foot = at(0., collar + 0.45 + 0.6 * hash(j as f32 + 5.), -0.12);
                        for da in [-0.5, 0.5] {
                            let top = (at(0., collar * 0.9, 0.55), bark);
                            self.paint([(at(da, collar, -0.1), moss), top, (foot, moss * 0.8)]);
                        }
                    }
                    let fronds = if hash(6.) < 0.45 { 5 } else { 0 };
                    for j in 0..fronds {
                        let v = Vec2::from_angle(j as f32 * 2.4 + hash(7.) * TAU);
                        let foot = (base + point(v * collar, 1.25), fern * 0.45);
                        let tip = base + point(v * (collar + 0.8 + 0.4 * hash(j as f32)), 1.6);
                        let mid = foot.0.lerp(tip, 0.5) + Vec3::Y * 0.3;
                        let w = point(v.perp(), 0.) * 0.15;
                        self.paint([foot, (mid + w, fern), (tip, fern * 1.2)]);
                        self.paint([foot, (tip, fern * 1.2), (mid - w, fern * 0.8)]);
                    }
                }
                // Whorls of drooping, kinked sprays with uneven count, reach
                // and gaps; low on the bole some limbs are bare dead snags.
                let levels = if close { 10 } else { 3 };
                for k in 0..levels {
                    let u = k as f32 / levels as f32;
                    let kf = k as f32;
                    let tip_y = h * (bole + (0.96 - bole) * u);
                    let peak = base + Vec3::Y * (tip_y + h * (0.26 - 0.08 * u)).min(h);
                    let reach = h * (0.22 - 0.185 * u) * girth;
                    let count = if close {
                        5 + usize::from(hash(kf) > 0.5)
                    } else {
                        5
                    };
                    let angle = n * TAU + kf * 2.4;
                    let limb = |j: f32, s: f32| {
                        let theta = j * TAU / count as f32 + angle;
                        let variation = (theta * 7. + kf).sin();
                        base + point(
                            Vec2::from_angle(theta) * reach * s * (0.85 + 0.14 * variation),
                            tip_y + h * 0.026 * variation,
                        )
                    };
                    let color = tone * (0.64 + 0.55 * u);
                    for j in 0..count {
                        let jf = j as f32;
                        if !close {
                            self.tri(limb(jf, 1.), limb(jf + 1., 1.), peak, color, 4.);
                            continue;
                        }
                        let roll = hash(jf * 3.1 + kf * 17.);
                        let fate = hash(jf * 5.3 + kf * 11.);
                        let tip = limb(jf + 0.35 + 0.3 * roll, 0.8 + 0.5 * roll)
                            - Vec3::Y * (h * 0.04 * fate);
                        if fate < 0.5 - 1.5 * u {
                            let stem = base + Vec3::Y * (tip_y + 0.35);
                            let twig = (stem + Vec3::Y * 0.08, snag);
                            self.paint([(stem, snag * 0.7), twig, (tip, snag * 1.15)]);
                            continue;
                        }
                        if fate > 0.93 {
                            continue;
                        }
                        let side = (tip - peak).cross(Vec3::Y).normalize_or(Vec3::X) * reach * 0.32;
                        let mid = peak.lerp(tip, 0.55);
                        let inner = (peak.lerp(tip, 0.05), color * 0.5);
                        let end = (tip, color * 1.32);
                        let lift = Vec3::Y * (reach * 0.12);
                        // Split the flat skirt into drooping, overlapping tips.
                        for sign in [-1., 1.] {
                            let shoulder = mid + (side + lift) * sign;
                            let gap = shoulder.lerp(tip, 0.32) + lift * 0.45;
                            let tuft = shoulder
                                + (tip - mid) * (0.61 + 0.23 * roll)
                                + side * (sign * 0.23)
                                - lift * (0.8 + fate);
                            let edge = (shoulder, color * (0.92 + 0.18 * sign));
                            let seam = (gap, color * 0.69);
                            self.paint([inner, edge, seam]);
                            self.paint([inner, seam, end]);
                            self.paint([edge, (tuft, color * 1.19), seam]);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The shader paints red beds from the fraction of material 1 alone. Every
    // ring vertex must carry exactly the weight that carved the ground under it.
    #[test]
    fn ring_rock_carries_the_gorge_weight() {
        let land = Range::highlands(33);
        let vale = land.vale.unwrap();
        let mut mesh = Mesh::default();
        mesh.rings(land, vec2(vale.gorge_axis(288.), 288.));
        let mut walls = 0;
        for [x, _, z, .., mat] in mesh.0 {
            if (1. ..2.).contains(&mat) {
                let weight = vale.gorge_strength(vec2(x, z));
                assert_eq!(mat, 1. + 0.5 * weight);
                walls += usize::from(weight >= 1.);
            }
        }
        assert!(walls > 1000);
    }
}
