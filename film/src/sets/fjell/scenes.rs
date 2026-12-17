//! The two shots: where in which world, the cameras, the light, and the
//! people and fires in them.

use fjell::Ground as _;
use fjell::chunks::Patch;
use fjell::person::{self, Skeleton};
use fjell::render::gear::{Builder, Mat, TrackPoint};
use fjell::render::{Extra, GearInstance, Particle, Piece, Renderer, Scene};
use fjell::sky::Sky;
use fjell::world::Terrain;
use glam::{Mat4, Vec2, Vec3};
use gpu::Gpu;
use gpu::wgpu;
use crate::stage::{Cam, ease};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    HeavyWater,
    Narvik,
}

/// Where a shot is: worked out from its world once it opens.
struct Place {
    /// Heavy water: the track's middle, its way, the way to the gorge, the
    /// plant down in it. Narvik: the camera's start over the fjord, the
    /// fjord's way, the ships' place down it.
    at: Vec3,
    along: Vec3,
    out: Vec3,
    far: Vec3,
    /// Lights: (place, colour and size).
    lamps: Vec<(Vec3, f32)>,
}

struct Shot {
    kind: Kind,
    x: f32,
    z: f32,
    dir: Vec2,
    terrain: Terrain,
    place: Option<Place>,
    patch: Option<Patch>,
    renderer: Option<Renderer>,
}

/// February 1943, Operation Gunnerside: a line of ski troops in white
/// crossing the moonlit plateau above Vemork under the aurora.
pub fn heavy_water() -> Box<dyn crate::stage::Scene> {
    Box::new(Shot::new(Kind::HeavyWater, 1, -1200.0, 4800.0, Vec2::new(-0.866, -0.5)))
}

/// Spring 1940, Narvik: a snowstorm over the fjord, gunfire in the clouds.
pub fn narvik() -> Box<dyn crate::stage::Scene> {
    Box::new(Shot::new(Kind::Narvik, 3, 22200.0, -13800.0, Vec2::new(-0.866, 0.5)))
}

const SKIERS: usize = 7;
/// Narvik's fjord: the water stands this high in the valley.
const NARVIK_SEA: f32 = 906.0;
const GAP: f32 = 6.5;
const SPEED: f32 = 2.6;

impl Shot {
    fn new(kind: Kind, seed: u32, x: f32, z: f32, dir: Vec2) -> Shot {
        Shot {
            kind,
            x,
            z,
            dir: dir.normalize_or(Vec2::X),
            terrain: Terrain::new(seed),
            place: None,
            patch: None,
            renderer: None,
        }
    }

    fn ground(&self, x: f32, z: f32) -> (f32, Vec3) {
        match &self.patch {
            Some(p) if p.inside(x, z) > 1.0 => p.ground(&self.terrain, x, z),
            _ => (self.terrain.height(x, z), self.terrain.normal(x, z)),
        }
    }

    fn find(&self) -> Place {
        let t = &self.terrain;
        let start = Vec3::new(self.x, t.height(self.x, self.z), self.z);
        let g = Vec3::new(self.dir.x, 0.0, self.dir.y);
        let side = Vec3::new(-g.z, 0.0, g.x);
        match self.kind {
            Kind::HeavyWater => {
                // the rim: walk out toward the gorge until the ground falls away
                let mut rim = start;
                for k in 0..200 {
                    let p = start + g * (k as f32 * 10.0);
                    let h = t.height(p.x, p.z);
                    if h < start.y - 30.0 {
                        break;
                    }
                    rim = Vec3::new(p.x, h, p.z);
                }
                // the gorge floor: the lowest ground out along the way
                let mut low = rim;
                for k in 1..120 {
                    let p = rim + g * (k as f32 * 35.0);
                    let h = t.height(p.x, p.z);
                    if h < low.y {
                        low = Vec3::new(p.x, h, p.z);
                    }
                }
                Place {
                    at: rim - g * 40.0,
                    along: side,
                    out: g,
                    far: low,
                    lamps: Vec::new(),
                }
            }
            Kind::Narvik => {
                let at = Vec3::new(start.x, NARVIK_SEA, start.z) - g * 1500.0;
                // the ships: out on the water, short of the fjord's bend
                let mut reach = 0.0;
                while reach < 2400.0 && t.raw(at.x + g.x * (reach + 150.0), at.z + g.z * (reach + 150.0)) < NARVIK_SEA {
                    reach += 50.0;
                }
                let ships = at + g * reach.min(1900.0) * 0.85;
                Place {
                    at,
                    along: g,
                    out: side,
                    far: Vec3::new(ships.x, NARVIK_SEA, ships.z),
                    lamps: Vec::new(),
                }
            }
        }
    }

    /// Vemork: the lowest ground in the gorge the first camera sees, its
    /// lit windows in a cluster there and a line of lamps up the penstocks.
    fn plant(&self, p: &Place) -> Vec<(Vec3, f32)> {
        let t = &self.terrain;
        let c = self.cam(p, 0.0, 15.0);
        let eye = Vec3::from(c.eye);
        let look = Vec3::from(c.at) - eye;
        let look = Vec3::new(look.x, 0.0, look.z).normalize_or(p.out);
        let mut best: Option<Vec3> = None;
        for a in -6..=6 {
            let dir = glam::Quat::from_rotation_y(a as f32 * 0.05) * look;
            for k in 8..28 {
                let q = eye + dir * (k as f32 * 100.0);
                let q = Vec3::new(q.x, t.height(q.x, q.z) + 6.0, q.z);
                if q.y < 40.0 || best.is_some_and(|b| b.y <= q.y) {
                    continue;
                }
                // (seen over the rim: the plateau's edge does not hide it)
                let to = q - eye;
                let dist = to.length();
                if t.ray(eye + Vec3::Y * 30.0, (to - Vec3::Y * 30.0).normalize_or(to), dist - 60.0).is_none() {
                    best = Some(q);
                }
            }
        }
        let Some(low) = best else { return Vec::new() };
        let side = Vec3::new(-look.z, 0.0, look.x);
        let mut rng = 0x9e37_79b9u32;
        let mut r = || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng as f32 / u32::MAX as f32) - 0.5
        };
        let mut lamps = Vec::new();
        for _ in 0..26 {
            let q = low + side * (r() * 140.0) + look * (r() * 50.0);
            lamps.push((Vec3::new(q.x, t.height(q.x, q.z) + 4.0 + r().abs() * 24.0, q.z), 1.0));
        }
        for k in 0..10 {
            let q = low + look * (60.0 + k as f32 * 40.0) + side * 70.0;
            lamps.push((Vec3::new(q.x, t.height(q.x, q.z) + 3.0, q.z), 0.6));
        }
        lamps
    }

    fn cam(&self, p: &Place, t: f32, length: f32) -> Cam {
        let k = t / length.max(0.1);
        match self.kind {
            Kind::HeavyWater => {
                let ground = |v: Vec3| v.y.max(self.ground(v.x, v.z).0);
                // low over the snow ahead of the line, looking back along
                // it and out over the gorge; then a crane up to the aurora
                let base = p.at + p.along * 3.0 - p.out * 9.0;
                let lift = ease(0.45, 1.0, k);
                let mut eye = base + p.out * (10.0 * lift) + p.along * (5.0 * k);
                eye.y = ground(eye) + 0.7 + 26.0 * lift * lift;
                let look_low = p.at - p.along * 8.0 + p.out * 90.0;
                let look_low = Vec3::new(look_low.x, ground(look_low) + 3.0, look_low.z);
                let look_up = eye + p.out * 400.0 + p.along * 20.0 + Vec3::Y * 95.0;
                let at = look_low.lerp(look_up, ease(0.5, 1.0, k));
                Cam { eye: eye.to_array(), at: at.to_array() }
            }
            Kind::Narvik => {
                let eye = p.at + p.along * (450.0 * k) + Vec3::Y * (22.0 + 10.0 * k) + p.out * (30.0 * k);
                let at = p.far + p.along * 800.0 + Vec3::Y * 160.0 - p.out * 60.0;
                Cam { eye: eye.to_array(), at: at.to_array() }
            }
        }
    }

    fn sky(&self, p: &Place, t: f32) -> Sky {
        match self.kind {
            Kind::HeavyWater => {
                // the moon low behind the camera, to one side
                let moon = (-p.out * 0.6 + p.along * 0.7 + Vec3::Y * 0.42).normalize_or(Vec3::Y);
                Sky {
                    sun: moon,
                    sun_color: Vec3::new(0.11, 0.135, 0.19),
                    zenith: Vec3::new(0.002, 0.004, 0.011),
                    horizon: Vec3::new(0.008, 0.014, 0.022),
                    daylight: 0.0,
                    storm: 0.0,
                    wind: Vec2::new(1.5, 0.5),
                    fog: 0.00012,
                    aurora: 0.9 + 0.2 * (t * 0.3).sin(),
                }
            }
            Kind::Narvik => {
                let w = Vec2::new(p.out.x, p.out.z) * 16.0 + Vec2::new(p.along.x, p.along.z) * 9.0;
                Sky {
                    sun: (-p.along + p.out * 0.3 + Vec3::Y * 0.25).normalize_or(Vec3::Y),
                    sun_color: Vec3::new(0.12, 0.12, 0.14),
                    zenith: Vec3::new(0.05, 0.055, 0.065),
                    horizon: Vec3::new(0.08, 0.085, 0.095),
                    daylight: 0.25,
                    storm: 0.9,
                    wind: w,
                    fog: 0.0042,
                    aurora: 0.0,
                }
            }
        }
    }

    /// The gunfire: (where the light is, how bright) at `t`, and the
    /// muzzle flashes and bursts to draw.
    fn guns(&self, p: &Place, t: f32, parts: &mut Vec<Particle>) -> [f32; 4] {
        // (seconds, which: 0 a ship's broadside, 1 a burst on the cliffs)
        const SHOTS: [(f32, u8, f32); 14] = [
            (1.2, 0, 0.0),
            (1.5, 0, 300.0),
            (2.9, 1, 0.0),
            (4.1, 0, -400.0),
            (4.3, 0, -200.0),
            (5.6, 1, 1.0),
            (6.8, 0, 500.0),
            (7.0, 0, 650.0),
            (8.4, 1, 2.0),
            (9.5, 0, 0.0),
            (10.6, 1, 3.0),
            (11.4, 0, -300.0),
            (12.6, 0, 200.0),
            (13.4, 1, 4.0),
        ];
        let mut best = [0.0f32; 4];
        for (at, which, x) in SHOTS {
            let age = t - at;
            if !(0.0..3.0).contains(&age) {
                continue;
            }
            let (pos, power) = if which == 0 {
                let ship = ship(p, if x > 0.0 { 1 } else { 0 });
                (ship + Vec3::new((x * 0.37) % 40.0, 9.0, 0.0), 4.0)
            } else {
                // a shell bursting high on the fjord's side
                let s = if (x as i32) % 2 == 0 { 1.0 } else { -1.0 };
                let mut q = p.far - p.along * (400.0 + x * 250.0) + p.out * (s * 700.0);
                q.y = self.terrain.height(q.x, q.z).max(NARVIK_SEA) + 20.0;
                (q, 3.0)
            };
            let glow = power * (-age * 6.0).exp() * (1.0 + 0.4 * (age * 60.0).sin());
            let light = pos + Vec3::Y * 150.0;
            if glow > best[3] {
                best = [light.x, light.y, light.z, glow];
            }
            let core = (-age * 2.5).exp() * (0.7 + 0.3 * (age * 40.0).sin());
            parts.push(Particle {
                pos: (pos + Vec3::Y * 6.0).to_array(),
                size: 10.0 + 30.0 * age,
                color: [30.0 * core + 1.01, 14.0 * core + 0.6, 4.0 * core + 0.2, core],
            });
            if which == 1 {
                // the smoke left
                parts.push(Particle {
                    pos: (pos + Vec3::Y * (10.0 + 15.0 * age)).to_array(),
                    size: 30.0 + 25.0 * age,
                    color: [0.15, 0.14, 0.13, 0.5 * (1.0 - age / 3.0)],
                });
            }
        }
        best
    }

    /// The destroyers: grey hulls low on the black water, their bridges,
    /// funnels and guns.
    fn ships(&self, p: &Place, t: f32, body: &mut Builder) {
        for k in 0..2 {
            let c = ship(p, k) + Vec3::Y * (0.6 * (t * 0.9 + k as f32).sin());
            let m = Mat::Steel;
            let uv = Vec2::new(1.0, 1.0);
            body.blob(c, Vec3::new(56.0, 4.5, 5.5), 0.55, m, uv);
            body.blob(c + Vec3::new(8.0, 3.5, 0.0), Vec3::new(30.0, 2.5, 4.6), 0.4, m, uv);
            body.blob(c + Vec3::new(24.0, 8.0, 0.0), Vec3::new(5.0, 5.0, 3.6), 0.35, m, uv);
            body.blob(c + Vec3::new(25.0, 14.0, 0.0), Vec3::new(0.4, 8.0, 0.4), 0.6, m, uv);
            for f in [6.0f32, -6.0] {
                body.blob(c + Vec3::new(f, 10.0, 0.0), Vec3::new(2.0, 5.5, 1.8), 0.5, m, uv);
            }
            for g in [40.0f32, 33.0, -30.0, -40.0] {
                body.blob(c + Vec3::new(g, 6.5, 0.0), Vec3::new(2.4, 1.6, 2.2), 0.4, m, uv);
            }
        }
    }

    /// The skiers: their bodies, skis and poles, and the track they break.
    fn skiers(&self, p: &Place, t: f32, body: &mut Builder, gear: &mut Vec<(Piece, GearInstance)>, tracks: &mut Vec<TrackPoint>) {
        let d = p.along;
        let lead = -14.0 + SPEED * t;
        let point = |s: f32| {
            // a gentle bend in the line, as a track follows the snow
            let q = p.at + d * s + p.out * (6.0 * (s / 60.0).sin());
            let (h, n) = self.ground(q.x, q.z);
            (Vec3::new(q.x, h, q.z), n)
        };
        let heading = |s: f32| {
            let (a, _) = point(s - 0.5);
            let (b, _) = point(s + 0.5);
            let v = b - a;
            Vec3::new(v.x, 0.0, v.z).normalize_or(d)
        };
        let mut s = lead - 260.0;
        let mut first = true;
        while s < lead + 0.3 {
            let (pos, n) = point(s);
            let side = heading(s).cross(n).normalize_or(Vec3::X);
            tracks.push(TrackPoint { pos, side, normal: n, start: first, width: 0.07 });
            first = false;
            s += 0.6;
        }
        let drawn = |x: f32, z: f32| self.ground(x, z).0;
        let place = |origin: Vec3, y: Vec3, z: Vec3| {
            let y = y.normalize_or(Vec3::Y);
            let z = (z - y * z.dot(y)).normalize_or(Vec3::Z);
            let x = y.cross(z);
            GearInstance {
                model: Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), origin.extend(1.0)).to_cols_array_2d(),
                tint: [1.0; 4],
            }
        };
        for i in 0..SKIERS {
            let s = lead - i as f32 * GAP - (i as f32 * 1.7).sin() * 0.8;
            let (pos, _) = point(s);
            let ahead = heading(s);
            let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
            // the diagonal stride: one ski slides ahead as the other's
            // arm reaches; a cycle every 2.4 m
            let phase = s / 2.4 * std::f32::consts::TAU + i as f32;
            let swing = phase.sin();
            let bob = (phase * 2.0).cos() * 0.025;
            let pelvis = pos + Vec3::Y * (0.92 + bob) + ahead * 0.05;
            let trunk = (Vec3::Y + ahead * 0.32).normalize_or(Vec3::Y);
            let neck = pelvis + trunk * 0.55;
            let mut sk = Skeleton {
                pelvis,
                neck,
                ahead,
                head: Some((neck + trunk * 0.2 + ahead * 0.03, Vec3::Y)),
                shoulders: [-1.0f32, 1.0].map(|k| neck - trunk * 0.05 + right * (0.2 * k)),
                elbows: [pelvis; 2],
                wrists: [None; 2],
                hips: [-1.0f32, 1.0].map(|k| pelvis + right * (0.1 * k)),
                knees: [pelvis; 2],
                ankles: [pos; 2],
                toes: [ahead; 2],
                on_skis: true,
            };
            for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                let fore = swing * side;
                let under = pos + right * (0.13 * side) + ahead * (0.38 * fore);
                let (seat, along) = person::ski_seat(&drawn, under, ahead);
                let across = along.cross(Vec3::Y).normalize_or(right);
                let up = across.cross(along).normalize_or(Vec3::Y);
                gear.push((Piece::Ski, place(seat + Vec3::Y * 0.012, up, along)));
                let ankle = seat + up * 0.1 + Vec3::Y * (0.03 * (-fore).max(0.0));
                let hip = sk.hips.get(k).copied().unwrap_or(pelvis);
                let knee = vehicles::body::two_bone(
                    hip.as_dvec3(),
                    ankle.as_dvec3(),
                    0.46,
                    0.47,
                    (ahead + right * (0.12 * side)).as_dvec3(),
                )
                .as_vec3();
                let foot = knee + (ankle - knee).normalize_or(Vec3::NEG_Y) * 0.47;
                // the arm opposite the leg reaches forward and plants
                let reach = -fore;
                let shoulder = sk.shoulders.get(k).copied().unwrap_or(neck);
                let hand = shoulder + ahead * (0.12 + 0.32 * reach) - Vec3::Y * (0.5 - 0.12 * reach.max(0.0)) + right * (0.06 * side);
                let elbow = shoulder.lerp(hand, 0.5) - ahead * 0.08 + right * (0.06 * side);
                let tip = {
                    let q = pos + right * (0.35 * side) + ahead * (0.1 + 0.7 * reach) - ahead * 0.5;
                    Vec3::new(q.x, drawn(q.x, q.z) + 0.02, q.z)
                };
                gear.push((Piece::Pole, place(hand, hand - tip, ahead)));
                for (slot, v) in [(&mut sk.elbows, elbow), (&mut sk.knees, knee), (&mut sk.ankles, foot)] {
                    if let Some(x) = slot.get_mut(k) {
                        *x = v;
                    }
                }
                if let Some(w) = sk.wrists.get_mut(k) {
                    *w = Some(hand);
                }
            }
            person::figure(body, &sk);
            // the rucksack, and the rifle slung across it
            let back = neck - trunk * 0.24 - ahead * 0.19;
            body.blob(back, Vec3::new(0.2, 0.23, 0.12), 0.5, Mat::Leather, Vec2::new(0.3, 0.3));
            let sling = back - ahead * 0.13;
            person::limb(body, sling - right * 0.35 - trunk * 0.3, sling + right * 0.3 + trunk * 0.45, 0.022, 0.018, Mat::Wood);
        }
    }
}

/// Where destroyer `k` lies.
fn ship(p: &Place, k: usize) -> Vec3 {
    let (a, o) = if k == 0 { (-250.0, -110.0) } else { (420.0, 140.0) };
    p.far + p.along * a + p.out * o
}

impl crate::stage::Scene for Shot {
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, size: [u32; 2]) -> Result<(), String> {
        let mut place = self.find();
        if self.kind == Kind::HeavyWater {
            self.patch = Some(Patch::round(place.at.x, place.at.z, 320.0));
            place.lamps = self.plant(&place);
        }
        self.place = Some(place);
        self.renderer = Some(Renderer::offscreen(gpu, self.terrain, format, size).map_err(String::from)?);
        Ok(())
    }

    fn ready(&mut self, _gpu: &Gpu, _target: &wgpu::TextureView, _size: [u32; 2]) -> Result<bool, String> {
        let Some(p) = &self.place else { return Ok(true) };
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
        let Some(p) = &self.place else { return Ok(()) };
        let cam = self.cam(p, t, length);
        let (yaw, pitch) = cam.yaw_pitch();
        let eye = view::Eye { pos: Vec3::from(cam.eye), yaw, pitch, roll: 0.0 };
        let sky = self.sky(p, t);
        let mut body = Builder::default();
        let mut gear = Vec::new();
        let mut tracks = Vec::new();
        let mut particles = Vec::new();
        let mut flash = [0.0; 4];
        match self.kind {
            Kind::HeavyWater => {
                self.skiers(p, t, &mut body, &mut gear, &mut tracks);
                for (k, &(at, size)) in p.lamps.iter().enumerate() {
                    let flicker = 0.85 + 0.15 * ((t * 3.0 + k as f32 * 7.3).sin() * (t * 7.1 + k as f32).sin());
                    particles.push(Particle { pos: at.to_array(), size: 4.0 * size, color: [14.0 * flicker, 9.0 * flicker, 3.5 * flicker, 1.0] });
                    particles.push(Particle { pos: at.to_array(), size: 26.0 * size, color: [1.6, 1.05, 0.45, 0.3] });
                }
            }
            Kind::Narvik => {
                flash = self.guns(p, t, &mut particles);
                self.ships(p, t, &mut body);
            }
        }
        let Some(r) = self.renderer.as_mut() else { return Ok(()) };
        r.stream(eye.pos);
        let unseen = Builder::default();
        let hud = gpu::Paint::default();
        let scene = Scene {
            eye,
            fov: if self.kind == Kind::HeavyWater { 0.95 } else { 0.8 },
            sky,
            time: 300.0 + t,
            rocks: &[],
            gear: &gear,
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
                wool: [0.78, 0.8, 0.82],
                flash,
                water: if self.kind == Kind::Narvik { 1.0 } else { 0.0 },
                sea: if self.kind == Kind::Narvik { NARVIK_SEA } else { 0.0 },
                haze: [0.0, 0.0],
                exposure: if self.kind == Kind::HeavyWater { 0.9 } else { 1.0 },
            },
        };
        r.render_to(target, size, &scene);
        Ok(())
    }
}
