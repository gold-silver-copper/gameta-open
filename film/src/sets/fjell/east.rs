//! Two shots of the East in the winter of 1942-43, on a plain made of
//! fjell's world: the lowest broad ground found near the middle, its
//! hollows filled level with snow (the frozen sea raised to the ground and
//! buried). The retreat: a column of men in greatcoats, carts and a dead
//! truck trudging into a blizzard. Stalingrad's sky: the frozen steppe at
//! dusk, a burning city's smoke on the horizon, transports crossing low.

use fjell::person::{self, Skeleton};
use fjell::render::gear::{Builder, Mat, TrackPoint};
use fjell::render::{Extra, Particle, Renderer, Scene};
use fjell::sky::Sky;
use fjell::world::Terrain;
use glam::{Vec2, Vec3};
use gpu::Gpu;
use gpu::wgpu;
use crate::stage::Cam;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Retreat,
    Dusk,
}

/// Where the plain is: the track's start, its way, its right, the level
/// the snow lies at.
struct Plain {
    at: Vec3,
    along: Vec3,
    side: Vec3,
    level: f32,
}

struct Shot {
    kind: Kind,
    terrain: Terrain,
    dir: Vec2,
    plain: Option<Plain>,
    renderer: Option<Renderer>,
}

/// Winter 1942-43, the retreat in the East: a column of bent men in
/// greatcoats, horse carts and an abandoned truck, trudging away into a
/// blizzard along a line of leaning telegraph poles.
pub fn ostfront() -> Box<dyn crate::stage::Scene> {
    Box::new(Shot::new(Kind::Retreat, 5, Vec2::new(0.6, -0.8)))
}

/// January 1943, dusk: the frozen steppe, a burning city's smoke on the
/// horizon, a few transports crossing low in the last light.
pub fn stalingrad_sky() -> Box<dyn crate::stage::Scene> {
    Box::new(Shot::new(Kind::Dusk, 6, Vec2::new(-0.7, 0.71)))
}

/// A small fixed random stream.
struct Rng(u32);

impl Rng {
    /// -0.5 .. 0.5.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) - 0.5
    }
}

/// A superellipsoid in its own frame (`ax`: its x, y and z, unit).
fn oblob(b: &mut Builder, c: Vec3, ax: [Vec3; 3], r: Vec3, e: f32, mat: Mat) {
    let sp = |x: f32, p: f32| x.signum() * x.abs().powf(p);
    let [x, y, z] = ax;
    b.surface(12, 18, mat, Vec2::new(r.x.max(r.z) * 2.0, r.y * 2.0), |u, v| {
        let lat = (u - 0.5) * PI;
        let lon = v * TAU;
        let (cl, sl) = (lat.cos(), lat.sin());
        c + x * (sp(cl, e) * sp(lon.cos(), e) * r.x) + y * (sp(sl, e) * r.y) + z * (sp(cl, e) * sp(lon.sin(), e) * r.z)
    });
}

/// A frame from a heading (level) and an up.
fn frame(ahead: Vec3, up: Vec3) -> [Vec3; 3] {
    let up = up.normalize_or(Vec3::Y);
    let z = (ahead - up * ahead.dot(up)).normalize_or(Vec3::Z);
    let x = up.cross(z).normalize_or(Vec3::X);
    [x, up, z]
}

/// A point in frame `f` at `c`.
fn at(c: Vec3, f: &[Vec3; 3], p: Vec3) -> Vec3 {
    c + f[0] * p.x + f[1] * p.y + f[2] * p.z
}

/// How long the column is, its people and carts: (place behind the head, what).
#[derive(Clone, Copy)]
enum Who {
    Man(u32),
    Cart(u32),
}

const SPEED: f32 = 0.85;

impl Shot {
    fn new(kind: Kind, seed: u32, dir: Vec2) -> Shot {
        Shot { kind, terrain: Terrain::new(seed), dir: dir.normalize_or(Vec2::X), plain: None, renderer: None }
    }

    /// The broadest low ground near the world's middle: where the heights
    /// around a point spread least. The snow is laid level over the track.
    fn find(&self) -> Plain {
        let t = &self.terrain;
        let mut best = (f32::MAX, Vec2::ZERO);
        for i in -14..=14 {
            for j in -14..=14 {
                let c = Vec2::new(i as f32, j as f32) * 1400.0;
                let mut lo = f32::MAX;
                let mut hi = f32::MIN;
                for a in -3..=3 {
                    for b in -3..=3 {
                        let h = t.raw(c.x + a as f32 * 700.0, c.y + b as f32 * 700.0);
                        lo = lo.min(h);
                        hi = hi.max(h);
                    }
                }
                if hi - lo < best.0 {
                    best = (hi - lo, c);
                }
            }
        }
        let c = best.1;
        let along = Vec3::new(self.dir.x, 0.0, self.dir.y);
        let side = Vec3::new(-along.z, 0.0, along.x);
        let start = Vec3::new(c.x, 0.0, c.y) - along * 150.0;
        // the snow lies over the track and the ground near it
        let mut plain = Plain { at: start, along, side, level: 0.0 };
        let mut level = f32::MIN;
        for k in -8..60 {
            for o in [-25.0f32, 0.0, 25.0] {
                let q = Self::track(&plain, k as f32 * 10.0) + side * o;
                level = level.max(t.raw(q.x, q.z));
            }
        }
        if self.kind == Kind::Dusk {
            // the steppe: everything out to the horizon's first miles buried level
            for k in 0..40 {
                for o in -12..=12 {
                    let q = start + along * (k as f32 * 110.0) + side * (o as f32 * 160.0);
                    level = level.max(t.raw(q.x, q.z));
                }
            }
        }
        plain.level = level + 0.5;
        plain.at.y = plain.level;
        plain
    }

    fn ground(&self, p: &Plain, x: f32, z: f32) -> f32 {
        self.terrain.raw(x, z).max(p.level)
    }

    /// The track at `s` metres along: a slow bend.
    fn track(p: &Plain, s: f32) -> Vec3 {
        let s2 = s.max(0.0);
        p.at + p.along * s - p.side * (s2 * s2 * 0.0018 + 2.0 * (s / 70.0).sin())
    }

    fn heading(p: &Plain, s: f32) -> Vec3 {
        let v = Self::track(p, s + 0.5) - Self::track(p, s - 0.5);
        Vec3::new(v.x, 0.0, v.z).normalize_or(p.along)
    }

    fn cam(&self, p: &Plain, t: f32, length: f32) -> Cam {
        let k = t / length.max(0.1);
        match self.kind {
            Kind::Retreat => {
                let s = -9.0 + 1.25 * t;
                let sway = (t * 0.7).sin() * 0.06;
                let eye = Self::track(p, s) + p.side * (4.6 + sway) + Vec3::Y * (1.25 + 0.1 * k);
                let look = Self::track(p, s + 45.0) + p.side * 1.0 + Vec3::Y * (2.0 + 0.08 * (t * 0.5).sin());
                Cam { eye: eye.to_array(), at: look.to_array() }
            }
            Kind::Dusk => {
                let eye = Self::track(p, -6.0 + 0.6 * t) + p.side * 3.0 + Vec3::Y * 1.6;
                let look = eye + p.along * 100.0 + p.side * (-14.0 + 10.0 * k) + Vec3::Y * (3.2 + 2.0 * k);
                Cam { eye: eye.to_array(), at: look.to_array() }
            }
        }
    }

    fn sky(&self, p: &Plain, t: f32, length: f32) -> Sky {
        let k = t / length.max(0.1);
        match self.kind {
            Kind::Retreat => {
                let w = p.along * 11.0 + p.side * 7.0;
                Sky {
                    sun: (p.along * 0.4 - p.side * 0.5 + Vec3::Y * 0.5).normalize_or(Vec3::Y),
                    sun_color: Vec3::new(0.16, 0.16, 0.165),
                    zenith: Vec3::new(0.12, 0.125, 0.13),
                    horizon: Vec3::new(0.16, 0.165, 0.17),
                    daylight: 0.4,
                    storm: 0.8 + 0.2 * k,
                    wind: Vec2::new(w.x, w.z),
                    fog: 0.006 + 0.006 * k * k,
                    aurora: 0.0,
                }
            }
            Kind::Dusk => Sky {
                sun: (p.along * 0.9 - p.side * 0.45 + Vec3::Y * 0.035).normalize_or(Vec3::Y),
                sun_color: Vec3::new(0.42, 0.17, 0.07),
                zenith: Vec3::new(0.01, 0.016, 0.04),
                horizon: Vec3::new(0.2, 0.085, 0.04),
                daylight: 0.07,
                storm: 0.03,
                wind: {
                    let w = -p.side * 6.0 + p.along * 2.0;
                    Vec2::new(w.x, w.z)
                },
                fog: 0.00022,
                aurora: 0.0,
            },
        }
    }

    /// Telegraph poles down the track's left, leaning every way, their
    /// wires sagging between them, some down.
    fn poles(&self, p: &Plain, body: &mut Builder, from: f32, to: f32) {
        let mut rng = Rng(0x2545_f491);
        let mut last: Option<(Vec3, Vec3)> = None;
        let mut s = from;
        while s < to {
            let lean = Vec3::new(rng.next() * 0.3, 0.0, rng.next() * 0.3) + p.side * (rng.next() * 0.25);
            let broken = rng.next() > 0.3;
            let base = Self::track(p, s) - p.side * (7.5 + rng.next() * 1.5);
            let base = Vec3::new(base.x, self.ground(p, base.x, base.z) - 0.3, base.z);
            let up = (Vec3::Y + lean).normalize_or(Vec3::Y);
            let top = base + up * 6.4;
            person::limb(body, base, top, 0.12, 0.09, Mat::Wood);
            let across = p.along.cross(up).normalize_or(p.side);
            let arm = top - up * 0.35;
            person::limb(body, arm - across * 0.75, arm + across * 0.75, 0.05, 0.05, Mat::Wood);
            let ends = (arm - across * 0.65 + up * 0.08, arm + across * 0.65 + up * 0.08);
            for e in [ends.0, ends.1] {
                body.blob(e, Vec3::new(0.04, 0.06, 0.04), 1.0, Mat::Cane, Vec2::new(0.1, 0.1));
            }
            // a cap of snow on the arm
            person::limb(body, arm - across * 0.7 + up * 0.06, arm + across * 0.7 + up * 0.06, 0.035, 0.035, Mat::Snow);
            if let Some((a, b)) = last {
                for (k, (from, to)) in [(a, ends.0), (b, ends.1)].into_iter().enumerate() {
                    if broken && k == 1 {
                        // down: hanging from the pole into the snow
                        let g = Vec3::new(to.x, self.ground(p, to.x, to.z), to.z) - p.along * 3.0;
                        wire(body, to, g + Vec3::Y * 0.02, 0.4);
                        continue;
                    }
                    wire(body, from, to, 0.9);
                }
            }
            last = Some(ends);
            s += 48.0 + rng.next() * 6.0;
        }
    }

    /// The column, head to tail: (metres behind the head, who).
    fn column() -> Vec<(f32, Who)> {
        let mut rng = Rng(0x1234_5677);
        let mut out = Vec::new();
        let mut back = 0.0;
        for i in 0..64u32 {
            if i % 9 == 4 && i > 10 {
                back += 2.5;
                out.push((back + 2.4, Who::Cart(i)));
                back += 6.0;
                continue;
            }
            // they bunch and straggle
            back += 0.9 + (rng.next() + 0.5) * 1.1 + if rng.next() > 0.3 { 2.2 } else { 0.0 };
            out.push((back, Who::Man(i)));
        }
        out
    }

    fn retreat(&self, p: &Plain, t: f32, body: &mut Builder, tracks: &mut Vec<TrackPoint>) {
        let tail = 6.0 + SPEED * t;
        let column = Self::column();
        let length = column.last().map_or(0.0, |c| c.0);
        let head = tail + length;
        // the trodden way: from behind the camera to the head
        let mut s = -30.0;
        let mut first = true;
        while s < head {
            let q = Self::track(p, s);
            let pos = Vec3::new(q.x, self.ground(p, q.x, q.z), q.z);
            let side = Self::heading(p, s).cross(Vec3::Y).normalize_or(p.side);
            tracks.push(TrackPoint { pos, side, normal: Vec3::Y, start: first, width: 0.1 });
            first = false;
            s += 0.8;
        }
        // (a second pair of ruts, the carts' wheels)
        let n = tracks.len();
        for k in 0..n {
            if let Some(q) = tracks.get(k).copied() {
                tracks.push(TrackPoint { pos: q.pos + q.side * 0.62, start: k == 0, width: 0.07, ..q });
            }
        }
        for &(back, who) in &column {
            let mut rng = Rng(0x9e37_79b9 ^ (back.to_bits()).wrapping_mul(2654435761));
            let lane = rng.next() * 1.6;
            let s = head - back + (t * 0.8 + back).sin() * 0.15;
            let q = Self::track(p, s) + Self::heading(p, s).cross(Vec3::Y).normalize_or(p.side) * lane;
            let pos = Vec3::new(q.x, self.ground(p, q.x, q.z), q.z);
            let ahead = Self::heading(p, s);
            match who {
                Who::Man(i) => self.man(p, pos, ahead, s, i, body),
                Who::Cart(i) => self.cart(p, pos, ahead, s, i, body),
            }
        }
        self.truck(p, body);
    }

    /// One man walking, bent into the wind: a greatcoat to the calf, the
    /// hood of a toque under a helmet or a cap, a rifle slung.
    fn man(&self, p: &Plain, pos: Vec3, ahead: Vec3, s: f32, i: u32, body: &mut Builder) {
        let mut rng = Rng(0x7f4a_7c15 ^ i.wrapping_mul(0x9e37_79b9));
        let _ = rng.next();
        let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
        let stride = 0.55 + rng.next() * 0.08;
        let phase = s / (2.0 * stride) * TAU + i as f32;
        let bob = (phase * 2.0).cos().abs() * 0.03;
        let bend = 0.42 + rng.next() * 0.35;
        let limp = if i % 7 == 3 { 0.08 } else { 0.0 };
        let pelvis = pos + Vec3::Y * (0.92 - bob - limp * phase.sin().max(0.0));
        let trunk = (Vec3::Y + ahead * bend + right * (rng.next() * 0.12)).normalize_or(Vec3::Y);
        let neck = pelvis + trunk * 0.55;
        let head_up = (Vec3::Y + ahead * (bend + 0.5)).normalize_or(Vec3::Y);
        let head = neck + trunk * 0.12 + head_up * 0.1 + ahead * 0.04;
        let mut sk = Skeleton {
            pelvis,
            neck,
            ahead,
            head: Some((head, head_up)),
            shoulders: [-1.0f32, 1.0].map(|k| neck - trunk * 0.06 + right * (0.2 * k)),
            elbows: [pelvis; 2],
            wrists: [None; 2],
            hips: [-1.0f32, 1.0].map(|k| pelvis + right * (0.1 * k)),
            knees: [pelvis; 2],
            ankles: [pos; 2],
            toes: [ahead; 2],
            on_skis: false,
        };
        let hands_in = rng.next() > -0.1;
        for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let ph = phase + if side > 0.0 { PI } else { 0.0 };
            let fore = ph.sin();
            let lift = ph.cos().max(0.0) * 0.07;
            let foot = pos + right * (0.11 * side) + ahead * (0.26 * fore);
            let ankle = Vec3::new(foot.x, self.ground(p, foot.x, foot.z) + 0.09 + lift, foot.z);
            let hip = sk.hips.get(k).copied().unwrap_or(pelvis);
            let knee = vehicles::body::two_bone(hip.as_dvec3(), ankle.as_dvec3(), 0.46, 0.47, (ahead + right * (0.1 * side)).as_dvec3()).as_vec3();
            let ankle = knee + (ankle - knee).normalize_or(Vec3::NEG_Y) * 0.47;
            let shoulder = sk.shoulders.get(k).copied().unwrap_or(neck);
            // the hands held in at the chest against the cold, or swinging a little
            let hand = if hands_in {
                neck - trunk * 0.3 + ahead * 0.17 - right * (0.04 * side)
            } else {
                shoulder - trunk * 0.55 + ahead * (0.08 - 0.12 * fore) + right * (0.04 * side)
            };
            let elbow = shoulder.lerp(hand, 0.5) - ahead * 0.1 + right * (0.1 * side) - trunk * 0.05;
            for (slot, v) in [(&mut sk.elbows, elbow), (&mut sk.knees, knee), (&mut sk.ankles, ankle)] {
                if let Some(x) = slot.get_mut(k) {
                    *x = v;
                }
            }
            if let Some(w) = sk.wrists.get_mut(k) {
                *w = Some(hand);
            }
        }
        person::figure(body, &sk);
        // the greatcoat's skirt, down to the calf, flaring as he walks
        let hem = pelvis + trunk * 0.12;
        let swing = phase.sin() * 0.03;
        body.sweep(
            (8, 16),
            Mat::Wool,
            Vec2::new(1.0, 1.0),
            ahead,
            |u| hem + (pos + Vec3::Y * 0.38 - ahead * (0.05 + swing) - hem) * u,
            |u, ang| {
                let r = 0.235 + 0.02 * u;
                Vec2::new(ang.cos() * r * 1.05, ang.sin() * r * 0.9)
            },
        );
        // a blanket over the shoulders on some
        if i % 3 != 0 {
            oblob(body, neck - trunk * 0.1 - ahead * 0.04, frame(ahead, trunk), Vec3::new(0.29, 0.22, 0.2), 0.7, Mat::Wool);
        }
        // the steel helmet over the toque, or a field cap
        let hf = frame(ahead, head_up);
        if i % 4 != 2 {
            let c = head + head_up * 0.02;
            body.sweep(
                (8, 16),
                Mat::Steel,
                Vec2::new(0.4, 0.6),
                hf[2],
                |u| c + head_up * (0.13 - 0.2 * u),
                |u, ang| {
                    let r = if u < 0.75 { 0.15 * (1.0 - (1.0 - u / 0.75).powi(2)).max(0.0).sqrt() } else { 0.15 + 0.03 * (u - 0.75) / 0.25 };
                    Vec2::new(ang.cos() * r, ang.sin() * r * 1.08)
                },
            );
        } else {
            oblob(body, head + head_up * 0.09 - hf[2] * 0.01, hf, Vec3::new(0.12, 0.06, 0.13), 0.6, Mat::Wool);
        }
        // the rifle slung over the shoulder, muzzle up
        if i % 2 == 0 {
            let back = neck - trunk * 0.2 - ahead * 0.17 + right * 0.08;
            person::limb(body, back - trunk * 0.5 + right * 0.06, back + trunk * 0.55 - right * 0.05, 0.022, 0.016, Mat::Wood);
        } else {
            body.blob(neck - trunk * 0.26 - ahead * 0.19, Vec3::new(0.16, 0.18, 0.1), 0.6, Mat::Leather, Vec2::new(0.3, 0.3));
        }
    }

    /// A light farm cart, its load under a tarpaulin and snow, drawn by one
    /// tired horse, a man walking at its head.
    fn cart(&self, p: &Plain, pos: Vec3, ahead: Vec3, s: f32, i: u32, body: &mut Builder) {
        let f = frame(ahead, Vec3::Y);
        let g = pos.y;
        let c = Vec3::new(pos.x, g, pos.z);
        let roll = (s * 1.3).sin() * 0.03;
        let bed = frame(ahead, Vec3::Y + f[0] * roll);
        oblob(body, at(c, &bed, Vec3::new(0.0, 0.72, 0.0)), bed, Vec3::new(0.52, 0.16, 1.15), 0.25, Mat::Wood);
        oblob(body, at(c, &bed, Vec3::new(0.0, 1.02, -0.05)), bed, Vec3::new(0.48, 0.28, 1.0), 0.55, Mat::Wool);
        oblob(body, at(c, &bed, Vec3::new(0.08, 1.27, -0.1)), bed, Vec3::new(0.44, 0.09, 0.9), 0.7, Mat::Snow);
        let turn = s / 0.4;
        for (x, z) in [(-0.62f32, 0.72f32), (0.62, 0.72), (-0.62, -0.72), (0.62, -0.72)] {
            let w = at(c, &f, Vec3::new(x, 0.36, z));
            let wf = [f[2] * turn.cos() + f[1] * turn.sin(), f[0], f[1] * turn.cos() - f[2] * turn.sin()];
            oblob(body, w, wf, Vec3::new(0.38, 0.035, 0.38), 0.9, Mat::Tar);
        }
        // the shafts to the horse
        let horse = c + ahead * 2.55;
        for x in [-0.42f32, 0.42] {
            person::limb(body, at(c, &f, Vec3::new(x, 0.75, 1.1)), at(horse, &f, Vec3::new(x * 0.9, 1.15, 0.3)), 0.035, 0.03, Mat::Wood);
        }
        self.horse(p, horse, &f, s, body);
        // the driver at the horse's head
        let d = c + ahead * 2.9 - f[0] * 0.8;
        self.man(p, Vec3::new(d.x, self.ground(p, d.x, d.z), d.z), ahead, s + 0.7, i + 100, body);
    }

    fn horse(&self, p: &Plain, c: Vec3, f: &[Vec3; 3], s: f32, body: &mut Builder) {
        let phase = s / 1.6 * TAU;
        let bob = (phase * 2.0).sin() * 0.02;
        let barrel = at(c, f, Vec3::new(0.0, 1.22 + bob, 0.0));
        oblob(body, barrel, *f, Vec3::new(0.3, 0.33, 0.78), 0.85, Mat::Leather);
        // neck and head hung low
        let withers = at(c, f, Vec3::new(0.0, 1.38 + bob, 0.55));
        let poll = at(c, f, Vec3::new(0.0, 1.35 + bob, 1.15));
        let muzzle = at(c, f, Vec3::new(0.0, 0.95 + bob, 1.4));
        person::limb(body, withers, poll, 0.2, 0.12, Mat::Leather);
        person::limb(body, poll, muzzle, 0.11, 0.07, Mat::Leather);
        for x in [-0.05f32, 0.05] {
            person::limb(body, poll + f[0] * x, poll + f[0] * x + f[1] * 0.14 - f[2] * 0.03, 0.025, 0.01, Mat::Leather);
        }
        // a blanket over its back, snow on it
        oblob(body, at(c, f, Vec3::new(0.0, 1.42 + bob, -0.1)), *f, Vec3::new(0.34, 0.16, 0.55), 0.7, Mat::Wool);
        // the tail
        person::limb(body, at(c, f, Vec3::new(0.0, 1.3, -0.75)), at(c, f, Vec3::new(0.05, 0.7, -0.9)), 0.06, 0.04, Mat::Tar);
        for (k, (x, z)) in [(-0.17f32, 0.5f32), (0.17, 0.5), (-0.17, -0.5), (0.17, -0.5)].into_iter().enumerate() {
            let ph = phase + [0.0, PI, PI * 0.5, PI * 1.5].get(k).copied().unwrap_or(0.0);
            let top = at(c, f, Vec3::new(x, 1.05 + bob, z));
            let mut hoof = at(c, f, Vec3::new(x, 0.0, z + 0.22 * ph.sin()));
            hoof.y = self.ground(p, hoof.x, hoof.z) + 0.05 + ph.cos().max(0.0) * 0.1;
            let bendto = if z > 0.0 { f[2] } else { -f[2] };
            let knee = vehicles::body::two_bone(top.as_dvec3(), hoof.as_dvec3(), 0.5, 0.55, bendto.as_dvec3()).as_vec3();
            person::limb(body, top, knee, 0.09, 0.06, Mat::Leather);
            person::limb(body, knee, hoof, 0.05, 0.055, Mat::Leather);
        }
    }

    /// A lorry left in the snow off the track's right: nose down in a
    /// drift, half buried, snow on its cab and canvas.
    fn truck(&self, p: &Plain, body: &mut Builder) {
        let c = Self::track(p, 24.0) + p.side * 8.5;
        let c = Vec3::new(c.x, p.level - 0.5, c.z);
        // slewed off the road, its nose down in the ditch's drift
        let ahead = (p.along * 0.55 + p.side * 0.83).normalize_or(p.along);
        let side0 = ahead.cross(Vec3::Y).normalize_or(p.side);
        let f = frame(ahead - Vec3::Y * 0.1, Vec3::Y - side0 * 0.08);
        let paint = Mat::Steel;
        let canvas = Mat::Rope;
        // the chassis and the cargo bed's sides
        oblob(body, at(c, &f, Vec3::new(0.0, 0.75, 0.0)), f, Vec3::new(0.55, 0.12, 3.0), 0.3, paint);
        oblob(body, at(c, &f, Vec3::new(0.0, 1.1, -1.35)), f, Vec3::new(1.12, 0.28, 1.75), 0.12, paint);
        // the canvas over its hoops: a round-topped tilt
        body.sweep(
            (6, 18),
            canvas,
            Vec2::new(3.0, 3.0),
            f[1],
            |u| at(c, &f, Vec3::new(0.0, 1.38, -3.05 + 3.4 * u)),
            |_, ang| {
                let (x, y) = (ang.cos(), ang.sin());
                let y = if y < 0.0 { y * 0.05 } else { y.powf(0.6) * 0.95 };
                Vec2::new(x.signum() * x.abs().powf(0.35) * 1.1, y)
            },
        );
        // the cab: square, its roof rounded, the hood long before it
        oblob(body, at(c, &f, Vec3::new(0.0, 1.62, 0.95)), f, Vec3::new(0.98, 0.68, 0.62), 0.22, paint);
        oblob(body, at(c, &f, Vec3::new(0.0, 1.88, 1.36)), f, Vec3::new(0.82, 0.22, 0.04), 0.2, Mat::Tar);
        for x in [-0.99f32, 0.99] {
            oblob(body, at(c, &f, Vec3::new(x, 1.88, 1.0)), f, Vec3::new(0.03, 0.2, 0.32), 0.2, Mat::Tar);
        }
        oblob(body, at(c, &f, Vec3::new(0.0, 1.32, 2.3)), f, Vec3::new(0.55, 0.36, 0.78), 0.3, paint);
        oblob(body, at(c, &f, Vec3::new(0.0, 1.28, 3.06)), f, Vec3::new(0.52, 0.38, 0.05), 0.15, Mat::Tar);
        for x in [-0.85f32, 0.85] {
            // the fenders over the wheels
            oblob(body, at(c, &f, Vec3::new(x, 0.95, 2.25)), f, Vec3::new(0.28, 0.22, 0.6), 0.55, paint);
            oblob(body, at(c, &f, Vec3::new(x * 1.15, 0.92, 1.3)), f, Vec3::new(0.18, 0.04, 0.35), 0.4, paint);
            body.blob(at(c, &f, Vec3::new(x * 0.55, 1.2, 3.12)), Vec3::splat(0.1), 1.0, Mat::Steel, Vec2::new(0.1, 0.1));
        }
        let wf = [f[2], f[0], f[1]];
        for (x, z) in [(-0.92f32, 2.25f32), (0.92, 2.25), (-0.95, -1.75), (0.95, -1.75), (-0.95, -0.7), (0.95, -0.7)] {
            oblob(body, at(c, &f, Vec3::new(x, 0.5, z)), wf, Vec3::new(0.48, 0.16, 0.48), 0.6, Mat::Tar);
        }
        // snow on it and drifted against it, deep on the windward side
        oblob(body, at(c, &f, Vec3::new(0.0, 2.29, 0.95)), f, Vec3::new(0.92, 0.08, 0.55), 0.6, Mat::Snow);
        oblob(body, at(c, &f, Vec3::new(0.0, 2.3, -1.35)), f, Vec3::new(0.85, 0.1, 1.6), 0.6, Mat::Snow);
        oblob(body, at(c, &f, Vec3::new(0.0, 1.68, 2.3)), f, Vec3::new(0.5, 0.06, 0.7), 0.6, Mat::Snow);
        let flat = frame(ahead, Vec3::Y);
        oblob(body, at(c, &flat, Vec3::new(0.2, 0.3, 3.4)), flat, Vec3::new(1.7, 1.2, 1.4), 0.9, Mat::Snow);
        oblob(body, at(c, &flat, Vec3::new(1.6, 0.3, -0.4)), flat, Vec3::new(1.0, 1.1, 3.6), 0.9, Mat::Snow);
        oblob(body, at(c, &flat, Vec3::new(-1.2, 0.2, -0.3)), flat, Vec3::new(0.7, 0.62, 3.3), 0.9, Mat::Snow);
    }

    /// The burning city on the horizon: columns of smoke leaning with the
    /// wind, firelight under them.
    fn city(&self, p: &Plain, t: f32, parts: &mut Vec<Particle>) {
        let base = p.at + p.along * 4800.0 + p.side * 500.0;
        let lean = -p.side * 1.0 + p.along * 0.2;
        let mut rng = Rng(0x0bad_5eed);
        for c in 0..14 {
            let x = rng.next() * 3200.0;
            let z = rng.next() * 600.0;
            let foot = base + p.side * x + p.along * z;
            let foot = Vec3::new(foot.x, p.level + 10.0, foot.z);
            let tall = 0.6 + rng.next() + 0.5;
            let n = 26;
            for k in 0..n {
                let u = k as f32 / n as f32;
                let rise = u * 900.0 * tall;
                let drift = lean * (u * u * 1600.0 * tall) + p.side * ((t * 0.3 + k as f32 * 0.7 + c as f32).sin() * 25.0 * u);
                let q = foot + Vec3::Y * rise + drift;
                let size = 70.0 + 260.0 * u * tall;
                let dark = 0.06 + 0.05 * u;
                parts.push(Particle { pos: q.to_array(), size, color: [dark, dark * 0.93, dark * 0.9, 0.55 - 0.3 * u] });
            }
            // the fire under it
            let flick = 0.8 + 0.2 * (t * 5.0 + c as f32 * 3.1).sin() * (t * 3.3 + c as f32).sin();
            parts.push(Particle { pos: (foot + Vec3::Y * 15.0).to_array(), size: 90.0, color: [9.0 * flick, 3.0 * flick, 0.8 * flick, 0.7] });
            parts.push(Particle { pos: (foot + Vec3::Y * 60.0).to_array(), size: 260.0, color: [1.8, 0.7, 0.25, 0.25] });
        }
    }

    /// Three-engined transports, low and slow over the steppe toward the
    /// smoke, unpainted shapes.
    fn planes(&self, p: &Plain, t: f32, body: &mut Builder) {
        let heading = (p.along * 0.75 - p.side * 0.66).normalize_or(p.along);
        for (k, (start, height, delay)) in [(Vec3::new(330.0, 0.0, 380.0), 70.0, 0.0f32), (Vec3::new(420.0, 0.0, 470.0), 85.0, 1.4), (Vec3::new(560.0, 0.0, 600.0), 95.0, 3.0)].into_iter().enumerate() {
            let tt = t - delay;
            let c = p.at + p.side * start.x + p.along * start.z + heading * (62.0 * tt) + Vec3::Y * (height + (tt * 0.4 + k as f32).sin() * 2.0);
            let bank = (tt * 0.3 + k as f32).sin() * 0.05;
            let f = frame(heading, Vec3::Y + heading.cross(Vec3::Y).normalize_or(p.side) * bank);
            plane(body, c, &f);
        }
    }
}

/// A sagging wire from `a` to `b`.
fn wire(body: &mut Builder, a: Vec3, b: Vec3, sag: f32) {
    let pt = |u: f32| a.lerp(b, u) - Vec3::Y * (sag * 4.0 * u * (1.0 - u));
    for k in 0..6 {
        let (u0, u1) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
        person::limb(body, pt(u0), pt(u1), 0.014, 0.014, Mat::Steel);
    }
}

/// A trimotor transport in frame `f` (z forward), about 19 m long.
fn plane(body: &mut Builder, c: Vec3, f: &[Vec3; 3]) {
    let m = Mat::Steel;
    // the boxy fuselage, tapering to the tail
    body.sweep(
        (16, 12),
        m,
        Vec2::new(4.0, 2.0),
        f[1],
        |u| at(c, f, Vec3::new(0.0, 0.6 * u * u, 9.0 - 18.5 * u)),
        |u, ang| {
            let r = if u < 0.12 { 0.55 + 0.6 * (u / 0.12).sqrt() } else { 1.15 * (1.0 - (u - 0.12) / 0.88 * 0.82) };
            let sp = |x: f32| x.signum() * x.abs().powf(0.6);
            Vec2::new(sp(ang.cos()) * r * 0.85, sp(ang.sin()) * r)
        },
    );
    // the low wing, the tail
    oblob(body, at(c, f, Vec3::new(0.0, -0.75, 1.6)), *f, Vec3::new(14.5, 0.22, 2.0), 0.35, m);
    oblob(body, at(c, f, Vec3::new(0.0, 0.75, -8.4)), *f, Vec3::new(3.4, 0.1, 0.85), 0.4, m);
    oblob(body, at(c, f, Vec3::new(0.0, 1.9, -8.6)), *f, Vec3::new(0.1, 1.5, 1.0), 0.4, m);
    // three engines: the nose and one on each wing
    for p in [Vec3::new(0.0, 0.0, 9.0), Vec3::new(-4.6, -0.55, 3.6), Vec3::new(4.6, -0.55, 3.6)] {
        person::limb(body, at(c, f, p - Vec3::Z * 2.0), at(c, f, p + Vec3::Z * 0.6), 0.5, 0.58, m);
        oblob(body, at(c, f, p + Vec3::Z * 0.8), [f[0], f[2], f[1]], Vec3::new(1.6, 0.03, 1.6), 0.9, Mat::Tar);
    }
    // the fixed undercarriage
    for x in [-2.4f32, 2.4] {
        person::limb(body, at(c, f, Vec3::new(x, -0.8, 2.2)), at(c, f, Vec3::new(x, -2.1, 2.4)), 0.12, 0.1, m);
        oblob(body, at(c, f, Vec3::new(x, -2.2, 2.4)), [f[1], f[0], f[2]], Vec3::new(0.45, 0.2, 0.45), 0.8, Mat::Tar);
    }
}

impl crate::stage::Scene for Shot {
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, size: [u32; 2]) -> Result<(), String> {
        self.plain = Some(self.find());
        self.renderer = Some(Renderer::offscreen(gpu, self.terrain, format, size).map_err(String::from)?);
        Ok(())
    }

    fn ready(&mut self, _gpu: &Gpu, _target: &wgpu::TextureView, _size: [u32; 2]) -> Result<bool, String> {
        let Some(p) = &self.plain else { return Ok(true) };
        let eye = Vec3::from(self.cam(p, 0.0, 14.0).eye);
        let Some(r) = self.renderer.as_mut() else { return Ok(true) };
        r.stream(eye);
        let done = r.loaded(eye);
        if !done {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Ok(done)
    }

    fn draw(&mut self, _gpu: &Gpu, target: &wgpu::TextureView, size: [u32; 2], t: f32, length: f32) -> Result<(), String> {
        let Some(p) = &self.plain else { return Ok(()) };
        let cam = self.cam(p, t, length);
        let (yaw, pitch) = cam.yaw_pitch();
        let eye = view::Eye { pos: Vec3::from(cam.eye), yaw, pitch, roll: 0.0 };
        let sky = self.sky(p, t, length);
        let mut body = Builder::default();
        let mut tracks = Vec::new();
        let mut particles = Vec::new();
        match self.kind {
            Kind::Retreat => {
                self.retreat(p, t, &mut body, &mut tracks);
                self.poles(p, &mut body, -40.0, 520.0);
            }
            Kind::Dusk => {
                self.poles(p, &mut body, -20.0, 1400.0);
                self.city(p, t, &mut particles);
                self.planes(p, t, &mut body);
            }
        }
        let level = p.level;
        let Some(r) = self.renderer.as_mut() else { return Ok(()) };
        r.stream(eye.pos);
        let unseen = Builder::default();
        let hud = gpu::Paint::default();
        let scene = Scene {
            eye,
            fov: if self.kind == Kind::Retreat { 0.66 } else { 0.75 },
            sky,
            time: 300.0 + t,
            rocks: &[],
            gear: &[],
            rope: &[],
            tracks: &tracks,
            body: &body,
            unseen: &unseen,
            point_shade: false,
            particles: &particles,
            danger: 0.0,
            hurt: 0.0,
            cold: 0.0,
            hud: &hud,
            extra: Extra {
                wool: if self.kind == Kind::Retreat { [0.13, 0.14, 0.12] } else { [0.2, 0.2, 0.18] },
                flash: [0.0; 4],
                water: -1.0,
                sea: level,
                haze: if self.kind == Kind::Retreat { [0.01 + 0.014 * t / length.max(1.0), 55.0 - 15.0 * t / length.max(1.0)] } else { [0.0004, 4400.0] },
                exposure: 1.0,
            },
        };
        r.render_to(target, size, &scene);
        Ok(())
    }
}
