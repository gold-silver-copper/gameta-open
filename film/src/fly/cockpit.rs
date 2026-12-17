//! The cockpit: the pilot's head (where it looks, how it sways) and what
//! is drawn round it in pixels: the canopy's frame and bow, the gunsight's
//! glass, the instrument panel and its working dials, sun glare in the
//! canopy's scratches. Everything is placed in the plane's own frame and
//! projected through the head's view, so it stays put as the head turns.

use super::sim::Plane;
use glam::Vec3;
use gpu::{Color, Paint, rgb};
use std::f32::consts::{PI, TAU};

/// How far the head turns: either way (over the shoulder to the tail), down, up.
const YAW: f32 = 2.6;
const DOWN: f32 = -1.05;
const UP: f32 = 1.4;

/// The pilot's head.
pub struct Head {
    pub yaw: f32,
    pub pitch: f32,
    /// Its sway and bumps, eased.
    sway: Vec3,
    lean: f32,
}

/// The view from the head.
#[derive(Clone, Copy)]
pub struct View {
    pub eye: Vec3,
    pub look: Vec3,
    pub up: Vec3,
    pub fov: f32,
}

impl Head {
    pub fn new() -> Head {
        Head { yaw: 0.0, pitch: 0.0, sway: Vec3::ZERO, lean: 0.0 }
    }

    /// Turns the head by (dx, dy) radians; past the limits it springs back softly.
    pub fn turn(&mut self, dx: f32, dy: f32, dt: f32) {
        self.yaw += dx;
        self.pitch -= dy;
        let soft = |v: f32, lo: f32, hi: f32| {
            let v = v.clamp(lo - 0.25, hi + 0.25);
            if v > hi { v - (v - hi) * (6.0 * dt).min(1.0) } else if v < lo { v + (lo - v) * (6.0 * dt).min(1.0) } else { v }
        };
        self.yaw = soft(self.yaw, -YAW, YAW);
        self.pitch = soft(self.pitch, DOWN, UP);
    }

    /// Back to looking ahead.
    pub fn front(&mut self) {
        self.yaw = 0.0;
        self.pitch = 0.0;
    }

    /// The view for the plane now: the head sways with the g, bumps in rough
    /// air and at speed, leans into the turn and to the side to look back.
    pub fn view(&mut self, p: &Plane, roll: f32, rough: f32, t: f32, dt: f32) -> View {
        let (f, u, s) = (p.fwd(), p.up(), p.side());
        let n = |k: f32| (t * 11.3 + k).sin() * 0.5 + (t * 23.1 + k * 2.3).sin() * 0.3 + (t * 37.9 + k * 4.1).sin() * 0.2;
        let bump = rough + ((p.speed() - 150.0) / 60.0).clamp(0.0, 1.0) * 0.4;
        let want = Vec3::new(n(1.0) * 0.012, -(p.load - 0.2).max(0.0) * 0.07 + n(2.0) * 0.016, 0.0) * (1.0 + bump * 2.0);
        self.sway = self.sway.lerp(want, (8.0 * dt).min(1.0));
        self.lean += (roll * 0.06 - self.lean) * (3.0 * dt).min(1.0);
        let behind = self.yaw.abs() / YAW;
        // the head leans out toward where it looks, to see past the sill and the armour
        let out = self.yaw.sin() * 0.16 + self.yaw.signum() * behind * 0.04;
        let eye = p.pos + u * (0.88 + self.sway.y + self.yaw.sin().abs() * 0.04) - f * 0.95 + s * (self.sway.x + out);
        let flat = f * self.yaw.cos() + s * self.yaw.sin();
        let look = flat * self.pitch.cos() + u * self.pitch.sin();
        let up = u * self.pitch.cos() - flat * self.pitch.sin();
        let up = (up + s * self.lean).normalize_or(u);
        View { eye, look, up, fov: 1.0 }
    }
}

/// Points in the plane's frame (x to the side, y up, z ahead, from the pilot's seat) drawn through a view.
pub struct Pit<'a> {
    pub view: View,
    pub plane: &'a Plane,
    pub w: f32,
    pub h: f32,
    /// The pilot's seat in the world.
    seat: Vec3,
}

/// A point in the camera's own frame: to the right, up, ahead.
#[derive(Clone, Copy)]
struct Cam3 {
    x: f32,
    y: f32,
    z: f32,
}

const NEAR: f32 = 0.05;

const FRAME: u32 = 0x1c1b17;
const FRAME_LIT: u32 = 0x3a382f;
const PANEL: u32 = 0x24261e;
const FACE: u32 = 0x0e0e0c;
const MARK: u32 = 0xd8d0b4;
const NEEDLE: u32 = 0xf0e8d0;

impl<'a> Pit<'a> {
    pub fn new(view: View, plane: &'a Plane, w: f32, h: f32) -> Pit<'a> {
        let (f, u) = (plane.fwd(), plane.up());
        Pit { view, plane, w, h, seat: plane.pos + u * 0.88 - f * 0.95 }
    }

    fn world(&self, p: Vec3) -> Vec3 {
        let pl = self.plane;
        self.seat + pl.side() * p.x + pl.up() * p.y + pl.fwd() * p.z
    }

    fn cam(&self, w: Vec3) -> Cam3 {
        let f = self.view.look.normalize_or(Vec3::Z);
        let up = (self.view.up - f * self.view.up.dot(f)).normalize_or(Vec3::Y);
        // the place's frame is mirrored in x against the world's, so its right is up x forward
        let right = up.cross(f);
        let d = w - self.view.eye;
        Cam3 { x: d.dot(right), y: d.dot(up), z: d.dot(f) }
    }

    fn focal(&self) -> f32 {
        self.h * 0.5 / (self.view.fov * 0.5).tan()
    }

    fn screen(&self, c: Cam3) -> (f32, f32) {
        let k = self.focal() / c.z.max(NEAR);
        (self.w * 0.5 + c.x * k, self.h * 0.5 - c.y * k)
    }

    /// A point of the plane's frame on the screen, if in front of the eye.
    fn at(&self, p: Vec3) -> Option<(f32, f32)> {
        let c = self.cam(self.world(p));
        (c.z > NEAR).then(|| self.screen(c))
    }

    /// A world point (far away things: the sun) on the screen.
    pub fn sky_at(&self, dir: Vec3) -> Option<(f32, f32)> {
        let c = self.cam(self.view.eye + dir * 10000.0);
        (c.z > NEAR).then(|| self.screen(c))
    }

    /// A bar `width` metres thick from `a` to `b`, cut at the eye's near plane.
    fn bar(&self, paint: &mut Paint, a: Vec3, b: Vec3, width: f32, color: Color) {
        let (mut ca, mut cb) = (self.cam(self.world(a)), self.cam(self.world(b)));
        if ca.z < NEAR && cb.z < NEAR {
            return;
        }
        let cut = |p: Cam3, q: Cam3| {
            let k = (NEAR - p.z) / (q.z - p.z);
            Cam3 { x: p.x + (q.x - p.x) * k, y: p.y + (q.y - p.y) * k, z: NEAR }
        };
        if ca.z < NEAR {
            ca = cut(ca, cb);
        } else if cb.z < NEAR {
            cb = cut(cb, ca);
        }
        let z = (ca.z + cb.z) * 0.5;
        let px = (width * self.focal() / z.max(NEAR)).clamp(1.0, self.h * 0.2);
        paint.line(self.screen(ca), self.screen(cb), px, color);
    }

    fn polyline(&self, paint: &mut Paint, pts: &[Vec3], width: f32, color: Color) {
        for w in pts.windows(2) {
            if let [a, b] = w {
                self.bar(paint, *a, *b, width, color);
            }
        }
    }

    /// A polygon, cut at the near plane.
    fn fill(&self, paint: &mut Paint, pts: &[Vec3], color: Color) {
        let cams: Vec<Cam3> = pts.iter().map(|p| self.cam(self.world(*p))).collect();
        let mut out = Vec::new();
        for (i, a) in cams.iter().enumerate() {
            let Some(b) = cams.get((i + 1) % cams.len()) else { continue };
            if a.z >= NEAR {
                out.push(self.screen(*a));
            }
            if (a.z >= NEAR) != (b.z >= NEAR) {
                let k = (NEAR - a.z) / (b.z - a.z);
                out.push(self.screen(Cam3 { x: a.x + (b.x - a.x) * k, y: a.y + (b.y - a.y) * k, z: NEAR }));
            }
        }
        if out.len() >= 3 {
            paint.poly(&out, color);
        }
    }

    /// A fast airscrew seen over the nose: a pale disc whose tones cycle,
    /// the blur of its blades turning slowly backwards as the eye catches them.
    pub fn airscrew(&self, paint: &mut Paint, t: f32) {
        let p = self.plane;
        if p.rpm < super::sim::SPIN {
            return;
        }
        let k = ((p.rpm - super::sim::SPIN) / 600.0).clamp(0.0, 1.0);
        let hub = Vec3::new(0.0, 0.05 - 0.88, 4.05 + 0.95);
        let ring = |r: f32| -> Vec<(f32, f32)> { (0..40).filter_map(|i| self.at(hub + Vec3::new((i as f32 / 40.0 * TAU).cos() * r, (i as f32 / 40.0 * TAU).sin() * r, 0.0))).collect() };
        const TONES: [u32; 4] = [0xd8d0c0, 0xc8ccd4, 0xdcc8a8, 0xccd0c4];
        let tone = |i: usize| rgb(TONES.get((i + (t * 10.0) as usize) % TONES.len()).copied().unwrap_or(0xd0d0d0));
        // the disc: plainly there at full throttle, pale against sky and ground alike
        let outer = ring(1.6);
        if outer.len() == 40 {
            paint.poly(&outer, tone(0).with_alpha(0.3 + 0.18 * k));
        }
        let inner = ring(0.9);
        if inner.len() == 40 {
            paint.poly(&inner, tone(1).with_alpha(0.1 + 0.06 * k));
        }
        // the blades' blur: three soft broad smears creeping backwards, a bright tip ring
        let seen = -t * (0.8 + p.rpm / 1500.0);
        for b in 0..3 {
            let a = seen + b as f32 / 3.0 * TAU;
            let fan: Vec<(f32, f32)> = (0..=8)
                .filter_map(|j| {
                    let w = a + (j as f32 / 8.0 - 0.5) * 0.5;
                    self.at(hub + Vec3::new(w.cos(), w.sin(), 0.0) * 1.55)
                })
                .chain(self.at(hub))
                .collect();
            if fan.len() == 10 {
                paint.poly(&fan, tone(b + 2).with_alpha(0.14 + 0.06 * k));
            }
        }
        for (i, a) in outer.iter().enumerate() {
            if let Some(b) = outer.get((i + 1) % outer.len()) {
                paint.line(*a, *b, 1.5, rgb(0xf0e8d8).with_alpha(0.25 + 0.15 * k));
            }
        }
    }

    /// The canopy's frame and bow, the panel and its dials, the gunsight.
    pub fn draw(&self, paint: &mut Paint, sky: Color, alt: f32) {
        let frame = rgb(FRAME);
        let arch = |z: f32, k: f32| -> Vec<Vec3> {
            [(-0.43, -0.06), (-0.42, 0.12), (-0.32, 0.27), (-0.16, 0.34), (0.0, 0.36), (0.16, 0.34), (0.32, 0.27), (0.42, 0.12), (0.43, -0.06)]
                .iter()
                .map(|(x, y)| Vec3::new(x * k, y * k, z))
                .collect()
        };
        // the panel under the windscreen, its coaming lit along the top
        let p = self.plane;
        self.fill(paint, &[Vec3::new(-0.5, -0.07, 0.72), Vec3::new(0.5, -0.07, 0.72), Vec3::new(0.5, -0.62, 0.6), Vec3::new(-0.5, -0.62, 0.6)], rgb(PANEL));
        self.bar(paint, Vec3::new(-0.5, -0.07, 0.72), Vec3::new(0.5, -0.07, 0.72), 0.03, rgb(FRAME_LIT));
        // the cockpit's sides, below the sills
        for x in [-0.45f32, 0.45] {
            self.fill(paint, &[Vec3::new(x, -0.16, 0.75), Vec3::new(x, -0.16, -0.7), Vec3::new(x, -0.8, -0.7), Vec3::new(x, -0.8, 0.65)], rgb(0x1a1b15));
        }
        // the frame: the windscreen's arch and posts, the sills, the hoops of the hood
        self.polyline(paint, &arch(0.78, 1.0), 0.035, frame);
        for x in [-0.19f32, 0.19] {
            self.bar(paint, Vec3::new(x, -0.06, 0.8), Vec3::new(x * 0.85, 0.33, 0.74), 0.03, frame);
        }
        self.bar(paint, Vec3::new(-0.19, 0.33, 0.74), Vec3::new(0.19, 0.33, 0.74), 0.03, frame);
        for x in [-0.44f32, 0.44] {
            self.bar(paint, Vec3::new(x, -0.06, 0.8), Vec3::new(x, -0.06, -0.75), 0.025, frame);
        }
        self.polyline(paint, &arch(-0.45, 1.04), 0.02, rgb(FRAME_LIT));
        self.polyline(paint, &arch(-0.75, 1.0), 0.05, frame);
        // the armour behind the head
        self.fill(paint, &[Vec3::new(-0.2, -0.15, -0.78), Vec3::new(0.2, -0.15, -0.78), Vec3::new(0.17, 0.2, -0.78), Vec3::new(-0.17, 0.2, -0.78)], rgb(0x202119));
        // the gunsight: its glass catching the sky, the ring in it
        let glass = [Vec3::new(-0.07, 0.0, 0.6), Vec3::new(0.07, 0.0, 0.6), Vec3::new(0.07, 0.13, 0.59), Vec3::new(-0.07, 0.13, 0.59)];
        self.bar(paint, Vec3::new(0.0, -0.07, 0.62), Vec3::new(0.0, 0.0, 0.6), 0.05, frame);
        self.fill(paint, &glass, sky.with_alpha(0.28));
        if let (Some(c), Some(e)) = (self.at(Vec3::new(0.0, 0.065, 0.595)), self.at(Vec3::new(0.035, 0.065, 0.595))) {
            let r = (e.0 - c.0).hypot(e.1 - c.1);
            let ring = rgb(0xffa040).with_alpha(0.8);
            paint.arc(c, r * 0.85, r, 0.0, TAU, ring);
            paint.disc(c, (r * 0.08).max(1.0), ring);
        }
        // the dials
        let kmh = p.speed() * 3.6;
        let f = p.fwd();
        let heading = f.x.atan2(f.z);
        let bank = p.side().y.asin();
        let pitch = f.y.asin();
        self.dial(paint, -0.21, -0.2, Some(kmh / 700.0 * 0.85), None, 14);
        self.horizon(paint, 0.0, -0.2, bank, pitch);
        self.dial(paint, 0.21, -0.2, Some((alt / 1000.0).fract()), Some(alt / 10000.0), 10);
        self.dial(paint, -0.21, -0.4, Some(p.rpm / 3200.0 * 0.85), None, 8);
        self.dial(paint, 0.0, -0.4, Some(heading / TAU), None, 4);
        self.dial(paint, 0.21, -0.4, Some(0.5 + (p.vel.y / 40.0).clamp(-0.45, 0.45) * 0.8), None, 6);
    }

    /// The panel's depth at height `y`.
    fn panel_z(y: f32) -> f32 {
        0.72 - (-0.07 - y) / 0.55 * 0.12
    }

    /// A round dial at (x, y) on the panel: `turn` of a full sweep, a short second hand.
    fn dial(&self, paint: &mut Paint, x: f32, y: f32, turn: Option<f32>, short: Option<f32>, ticks: u32) {
        let z = Self::panel_z(y) - 0.005;
        // a dial seen from the side (the head turned away) is not drawn
        if self.cam(self.world(Vec3::new(x, y, z))).z < 0.3 {
            return;
        }
        let (Some(c), Some(e)) = (self.at(Vec3::new(x, y, z)), self.at(Vec3::new(x + 0.065, y, z))) else { return };
        let r = (e.0 - c.0).hypot(e.1 - c.1);
        if r < 2.0 || r > self.h * 0.2 {
            return;
        }
        paint.disc(c, r, rgb(FRAME_LIT));
        paint.disc(c, r * 0.88, rgb(FACE));
        for k in 0..ticks {
            let a = k as f32 / ticks as f32 * TAU;
            let (s, co) = a.sin_cos();
            paint.line((c.0 + s * r * 0.7, c.1 - co * r * 0.7), (c.0 + s * r * 0.84, c.1 - co * r * 0.84), (r * 0.06).max(1.0), rgb(MARK));
        }
        let hand = |paint: &mut Paint, t: f32, len: f32, width: f32| {
            let a = t * TAU;
            paint.line(c, (c.0 + a.sin() * r * len, c.1 - a.cos() * r * len), (r * width).max(1.0), rgb(NEEDLE));
        };
        if let Some(t) = turn {
            hand(paint, t, 0.78, 0.08);
        }
        if let Some(t) = short {
            hand(paint, t, 0.48, 0.13);
        }
        paint.disc(c, (r * 0.1).max(1.0), rgb(MARK));
    }

    /// The artificial horizon: sky over earth, tipped with the bank, raised with the pitch.
    fn horizon(&self, paint: &mut Paint, x: f32, y: f32, bank: f32, pitch: f32) {
        let z = Self::panel_z(y) - 0.005;
        // a dial seen from the side (the head turned away) is not drawn
        if self.cam(self.world(Vec3::new(x, y, z))).z < 0.3 {
            return;
        }
        let (Some(c), Some(e)) = (self.at(Vec3::new(x, y, z)), self.at(Vec3::new(x + 0.065, y, z))) else { return };
        let r = (e.0 - c.0).hypot(e.1 - c.1);
        if r < 2.0 || r > self.h * 0.2 {
            return;
        }
        paint.disc(c, r, rgb(FRAME_LIT));
        paint.disc(c, r * 0.88, rgb(0x4a3420));
        let shift = (pitch / 0.6).clamp(-0.9, 0.9) * r * 0.88;
        let (sn, cs) = bank.sin_cos();
        let sky: Vec<(f32, f32)> = (0..=32)
            .map(|k| {
                let a = k as f32 / 32.0 * TAU;
                (c.0 + a.cos() * r * 0.88, c.1 + a.sin() * r * 0.88)
            })
            .filter(|(px, py)| {
                // over the tipped line through the middle (lowered as the nose rises)
                let (dx, dy) = (px - c.0, py - c.1);
                dx * sn - dy * cs > -shift
            })
            .collect();
        if sky.len() >= 3 {
            paint.poly(&sky, rgb(0x5a7896));
        }
        let wing = rgb(0xffa040);
        paint.line((c.0 - r * 0.5, c.1), (c.0 - r * 0.15, c.1), (r * 0.08).max(1.0), wing);
        paint.line((c.0 + r * 0.15, c.1), (c.0 + r * 0.5, c.1), (r * 0.08).max(1.0), wing);
        paint.disc(c, (r * 0.07).max(1.0), wing);
    }

    /// The sun caught in the canopy's scratches when the head looks toward it.
    pub fn glare(&self, paint: &mut Paint, sun: Vec3, strength: f32) {
        if strength <= 0.0 {
            return;
        }
        let facing = self.view.look.normalize_or(Vec3::Z).dot(sun);
        if facing < 0.7 {
            return;
        }
        let Some((x, y)) = self.sky_at(sun) else { return };
        let k = ((facing - 0.7) / 0.3).clamp(0.0, 1.0) * strength;
        paint.disc((x, y), self.h * 0.09, rgb(0xfff0d0).with_alpha(0.12 * k));
        // fine scratches round the sun, each a short bright arc of the polish marks
        for i in 0..18u32 {
            let a = i as f32 * 2.399 + 0.3;
            let d = self.h * (0.04 + (i as f32 * 0.618).fract() * 0.16);
            let (cx, cy) = (x + a.cos() * d, y + a.sin() * d);
            let len = self.h * (0.02 + (i as f32 * 0.37).fract() * 0.05);
            let t = a + PI * 0.5 + (i as f32 * 0.9).sin() * 0.3;
            let alpha = 0.45 * k * (1.0 - d / (self.h * 0.22));
            paint.line((cx - t.cos() * len, cy - t.sin() * len), (cx + t.cos() * len, cy + t.sin() * len), 1.5, rgb(0xfff4dc).with_alpha(alpha));
        }
    }
}
