//! land: the one renderer every future shot uses. fjell's endless streamed
//! terrain, sky, fog, shadows and weather, seen in cathedra's look (a small
//! picture of about 300 rows pressed to a 64-colour palette and shown in
//! big square pixels), with what stands and moves on it drawn as plain
//! meshes in the same pass: a gothic town and its great church, armour,
//! lorries, aircraft, ships, men and carts; and fires, smoke, flak, shell
//! bursts and searchlights.
//!
//! A shot is data ([`Shot`]): its place (a world's seed, where in it, how
//! the land is shaped there), its hour and weather, its props and their
//! paths, its effects and its camera move. Everything is given in the
//! place's own frame: x to the right, y up from the ground at the origin,
//! z ahead along `facing`.
//!
//! ```ignore
//! Shot {
//!     place: Place { seed: 6, find: Find::Plain, ..Place::default() },
//!     hour: Hour::Dusk,
//!     light: 0.4,
//!     props: vec![Prop::new(Kind::Tank, vec![v(0.0, 0.0, 0.0), v(0.0, 0.0, 900.0)]).speed(4.0).dust(1.0)],
//!     effects: vec![Effect::Smoke { at: v(-900.0, 0.0, 4000.0), size: 12.0 }],
//!     camera: Camera::new(v(8.0, 2.0, -30.0), v(0.0, 3.0, 200.0)).to(v(20.0, 6.0, 60.0), v(0.0, 4.0, 500.0)),
//!     ..Shot::default()
//! }
//! ```

mod chunks;
mod extras;
mod palette;
pub mod props;
mod render;
pub mod scenes;
mod shots;
pub mod sky;
mod town;
mod world;

pub use shots::{valley_place, fjord_dawn, ostfront, reservoir, ruins, steppe_armour, town_burning, trek, valley_1939, valley_1945};

use glam::{Mat3, Mat4, Vec2, Vec3};
use gpu::{Gpu, wgpu};
use props::{Mesh, STEPS};
pub use render::{Fx, Particle};
use render::{Beam, Light, Placed, Renderer};
use sky::{Hour, Sky};
use std::cell::RefCell;
use std::collections::HashMap;
use world::{Shape, Terrain};

/// A point in the place's frame.
pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// How a place is found in its world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Find {
    /// Just there.
    At,
    /// The broadest low ground near `at`.
    Plain,
    /// A valley floor near `at`, dry land under hills: a town's place.
    Valley,
}

/// Where a shot is, and how its land is shaped.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub seed: u32,
    /// Where in the world to look (metres), and the way the place faces.
    pub at: Vec2,
    pub facing: Vec2,
    pub find: Find,
    /// Times the land's height about the ground at the origin.
    pub relief: f32,
    /// The land pressed flat round the origin to this radius, rising again by the second (0: none).
    pub plain: [f32; 2],
    /// A town and its church at this point (local x, z), on a levelled pad: (seed, rings of cells).
    pub town: Option<(Vec2, u64, i32)>,
    /// The sea's level (metres, None: the world's own at 0), and whether it is open water.
    /// The origin is never under it.
    pub sea: Option<f32>,
    pub open_water: bool,
    /// Snow cover 0..1, the snowline over the origin's ground (m), bare ground 0 grass .. 1 earth.
    pub snow: [f32; 3],
    pub trees: f32,
}

impl Default for Place {
    fn default() -> Place {
        Place {
            seed: 1,
            at: Vec2::ZERO,
            facing: Vec2::new(0.0, 1.0),
            find: Find::At,
            relief: 1.0,
            plain: [0.0; 2],
            town: None,
            sea: None,
            open_water: false,
            snow: [1.0, 0.0, 0.5],
            trees: 1.0,
        }
    }
}

/// What a prop is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Tank,
    Truck,
    Halftrack,
    /// A four-engined night bomber.
    Bomber,
    /// A twin-engined bomber.
    Twin,
    Fighter,
    /// The fighter without its airscrew, and the airscrew alone (a game spins it).
    Airframe,
    Airscrew,
    Destroyer,
    Freighter,
    /// A man in a greatcoat walking (helmet or cap by his number).
    Man,
    /// A horse and cart.
    Cart,
    Searchlight,
    /// One of extras.rs's meshes, by its number there.
    Extra(u8),
}

/// A prop and its way: the points it goes through (the place's frame),
/// how fast, from how far along at the start.
#[derive(Clone, Debug)]
pub struct Prop {
    pub kind: Kind,
    pub path: Vec<Vec3>,
    pub speed: f32,
    pub start: f32,
    /// Its y is over the ground under it, and it leans with the ground.
    pub ground: bool,
    /// Dust thrown up behind it, 0 none .. 1.
    pub dust: f32,
    /// Times its paint.
    pub tint: Vec3,
    /// How far it banks into a turn (aircraft), and how much it sways (ships).
    pub bank: f32,
    /// Its number: varies the walk, the helmet.
    pub id: u32,
}

impl Prop {
    pub fn new(kind: Kind, path: Vec<Vec3>) -> Prop {
        let ground = !matches!(kind, Kind::Bomber | Kind::Twin | Kind::Fighter | Kind::Airframe | Kind::Airscrew | Kind::Destroyer | Kind::Freighter);
        Prop { kind, path, speed: 0.0, start: 0.0, ground, dust: 0.0, tint: Vec3::ONE, bank: 0.0, id: 0 }
    }
    pub fn speed(mut self, s: f32) -> Prop {
        self.speed = s;
        self
    }
    pub fn start(mut self, s: f32) -> Prop {
        self.start = s;
        self
    }
    pub fn dust(mut self, d: f32) -> Prop {
        self.dust = d;
        self
    }
    pub fn tint(mut self, t: Vec3) -> Prop {
        self.tint = t;
        self
    }
    pub fn id(mut self, id: u32) -> Prop {
        self.id = id;
        self
    }
}

/// Something burning, bursting or shining.
#[derive(Clone, Copy, Debug)]
pub enum Effect {
    /// Flames `size` metres across, lighting round them, and their smoke.
    Fire { at: Vec3, size: f32 },
    /// A column of smoke only.
    Smoke { at: Vec3, size: f32 },
    /// Flak bursting in a box round `at` (half sizes `spread`), `rate` a second.
    Flak { at: Vec3, spread: Vec3, rate: f32 },
    /// Shells bursting on the ground round `at`.
    Shells { at: Vec3, spread: Vec3, rate: f32 },
    /// A searchlight at `at` aimed along `aim`, sweeping `sweep` radians either side.
    Searchlight { at: Vec3, aim: Vec3, sweep: f32 },
}

/// The camera's move: from one view to another over the shot, eased.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub from: (Vec3, Vec3),
    pub to: (Vec3, Vec3),
    pub fov: f32,
    /// The eye's height is over the ground under it.
    pub ground: bool,
    /// A breath of hand-held drift (metres).
    pub drift: f32,
}

impl Camera {
    pub fn new(eye: Vec3, at: Vec3) -> Camera {
        Camera { from: (eye, at), to: (eye, at), fov: 0.75, ground: false, drift: 0.0 }
    }
    pub fn to(mut self, eye: Vec3, at: Vec3) -> Camera {
        self.to = (eye, at);
        self
    }
    pub fn fov(mut self, f: f32) -> Camera {
        self.fov = f;
        self
    }
    pub fn grounded(mut self) -> Camera {
        self.ground = true;
        self
    }
}

/// The weather over the hour's own: storm (falling snow), the air's
/// density, a wall of haze (thickening by `haze[0]` a metre past `haze[1]`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Weather {
    pub storm: Option<f32>,
    pub fog: Option<f32>,
    pub haze: [f32; 2],
    pub wind: Option<Vec2>,
}

/// One shot of land.
#[derive(Clone, Debug)]
pub struct Shot {
    pub place: Place,
    pub hour: Hour,
    /// Where the light comes from, radians round from the place's +z toward +x.
    pub light: f32,
    pub weather: Weather,
    pub props: Vec<Prop>,
    pub effects: Vec<Effect>,
    pub camera: Camera,
    pub exposure: f32,
    /// How much colour is kept (1 all), and a lift of the darks.
    pub grade: [f32; 2],
    /// Gunfire in the clouds: a light at this point (local) flashing now and then.
    pub gunfire: Option<Vec3>,
}

impl Default for Shot {
    fn default() -> Shot {
        Shot {
            place: Place::default(),
            hour: Hour::Dawn,
            light: 0.0,
            weather: Weather::default(),
            props: Vec::new(),
            effects: Vec::new(),
            camera: Camera::new(v(0.0, 10.0, 0.0), v(0.0, 10.0, 100.0)),
            exposure: 1.0,
            grade: [0.85, 0.0],
            gunfire: None,
        }
    }
}

/// A shot's place once found: its origin and axes in the world.
struct Frame {
    origin: Vec3,
    right: Vec3,
    ahead: Vec3,
}

impl Frame {
    fn world(&self, p: Vec3) -> Vec3 {
        self.origin + self.right * p.x + Vec3::Y * p.y + self.ahead * p.z
    }
    fn dir(&self, d: Vec3) -> Vec3 {
        self.right * d.x + Vec3::Y * d.y + self.ahead * d.z
    }
}

/// The meshes of the library, in order: what each kind draws.
struct Library {
    meshes: Vec<Mesh>,
    men: usize,
    extras: usize,
    carts: usize,
    town: Option<usize>,
}

fn kind_mesh(k: Kind) -> usize {
    match k {
        Kind::Tank => 0,
        Kind::Truck => 1,
        Kind::Halftrack => 2,
        Kind::Bomber => 3,
        Kind::Twin => 4,
        Kind::Fighter => 5,
        Kind::Destroyer => 6,
        Kind::Freighter => 7,
        Kind::Searchlight => 8,
        Kind::Airframe => 9,
        Kind::Airscrew => 10,
        Kind::Extra(_) => 0,
        Kind::Man | Kind::Cart => 0,
    }
}

impl Library {
    fn new(town: Option<(u64, i32)>) -> Library {
        let mut meshes = vec![
            props::tank(0x4a4c38, 0x34362a),
            props::truck(0x4a4a38, 0x6a6650),
            props::halftrack(0x50503c, 0x3a3a2c),
            props::bomber(props::NIGHT),
            props::twin(props::GREY),
            props::fighter(props::RAF),
            props::destroyer(),
            props::freighter(),
            props::searchlight(),
            props::airframe(props::RAF),
            props::airscrew(),
        ];
        let extras = meshes.len();
        meshes.extend(extras::all());
        let men = meshes.len();
        for helmet in [true, false] {
            for k in 0..STEPS {
                meshes.push(props::man(k, if helmet { 0x5a5a48 } else { 0x4e4a3e }, 0.3, helmet));
            }
        }
        let carts = meshes.len();
        for k in 0..STEPS {
            meshes.push(props::cart(k));
        }
        let town = town.map(|(seed, rings)| {
            meshes.push(town::town(seed, rings));
            meshes.len() - 1
        });
        Library { meshes, men, extras, carts, town }
    }
}

/// Small fixed dice: the same for the same numbers.
fn dice(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFF_FFFF) as f32 / 16_777_216.0
}

#[derive(Default)]
struct FrameScratch {
    placed: Vec<Placed>,
    particles: Vec<Particle>,
    lights: Vec<Light>,
    beams: Vec<Beam>,
}

/// A shot being played: its data, its world, its GPU side.
pub struct Land {
    shot: Shot,
    terrain: Terrain,
    frame: Option<Frame>,
    renderer: Option<Renderer>,
    library: Option<Library>,
    /// Heights met so far, on a 2 m grid.
    heights: RefCell<HashMap<(i32, i32), f32>>,
    /// The water's level: nothing stands below it.
    sea: f32,
    /// The demoscene effects (clouds, rays, flare, dither, palette
    /// cycling, beat and flash); a game may set them each frame.
    pub fx: Fx,
    scratch: FrameScratch,
}

impl Land {
    pub fn new(shot: Shot) -> Land {
        let terrain = Terrain::new(shot.place.seed);
        Land {
            shot,
            terrain,
            frame: None,
            renderer: None,
            library: None,
            heights: RefCell::new(HashMap::new()),
            sea: world::SEA,
            fx: Fx::default(),
            scratch: FrameScratch::default(),
        }
    }

    /// The ground's height at world (x, z), from the grid.
    fn ground(&self, x: f32, z: f32) -> f32 {
        let (gx, gz) = (x / 2.0, z / 2.0);
        let (i, j) = (gx.floor() as i32, gz.floor() as i32);
        let (fx, fz) = (gx - i as f32, gz - j as f32);
        let mut cache = self.heights.borrow_mut();
        let mut h = |a: i32, b: i32| *cache.entry((a, b)).or_insert_with(|| self.terrain.height(a as f32 * 2.0, b as f32 * 2.0));
        let (h00, h10, h01, h11) = (h(i, j), h(i + 1, j), h(i, j + 1), h(i + 1, j + 1));
        let top = h00 + (h10 - h00) * fx;
        let bottom = h01 + (h11 - h01) * fx;
        (top + (bottom - top) * fz).max(self.sea)
    }

    /// Finds the place in its world, and shapes the land there.
    fn settle(&mut self) -> Frame {
        let p = self.shot.place;
        let raw = Terrain::new(p.seed);
        let at = match p.find {
            Find::At => p.at,
            Find::Plain => shots::broadest(&raw, p.at),
            Find::Valley => shots::valley(&raw, p.at),
        };
        self.sea = p.sea.unwrap_or(world::SEA);
        let level = raw.height(at.x, at.y).max(self.sea);
        let ahead = Vec3::new(p.facing.x, 0.0, p.facing.y).normalize_or(Vec3::Z);
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let mut shape = Shape { relief: p.relief, level, trees: p.trees, ..Shape::NONE };
        if p.plain[1] > 0.0 {
            shape.flat = [at.x, at.y, p.plain[0], p.plain[1]];
        }
        let origin = Vec3::new(at.x, level, at.y);
        if let Some((c, _, rings)) = p.town {
            let w = origin + right * c.x + ahead * c.y;
            let h = raw.shaped(shape).height(w.x, w.z);
            shape.pad = [w.x, w.z, (rings as f32 + 1.5) * town::CELL, h];
        }
        self.terrain = raw.shaped(shape);
        let (mut right, mut ahead) = (right, ahead);
        if p.find == Find::Valley {
            let c = Vec3::new(at.x, self.terrain.height(at.x, at.y), at.y);
            let back = -self.shot.camera.from.0.z;
            let (d, dist) = shots::vantage(&self.terrain, c, back, self.shot.camera.from.0.y);
            let k = dist / back.max(1.0);
            let cam = &mut self.shot.camera;
            cam.from.0.z *= k;
            cam.to.0.z *= k;
            cam.from.0.x *= k;
            cam.to.0.x *= k;
            ahead = Vec3::new(d.x, 0.0, d.y);
            right = Vec3::new(-ahead.z, 0.0, ahead.x);
        }
        let origin = Vec3::new(at.x, self.terrain.height(at.x, at.y).max(self.sea), at.y);
        eprintln!("land: the place at ({:.0}, {:.0}), its ground {:.0} m", at.x, at.y, origin.y);
        Frame { origin, right, ahead }
    }

    fn cam(&self, f: &Frame, k: f32) -> (Vec3, Vec3) {
        let c = &self.shot.camera;
        let e = k * k * (3.0 - 2.0 * k);
        let eye = c.from.0.lerp(c.to.0, e);
        let at = c.from.1.lerp(c.to.1, e);
        let drift = Vec3::new((k * 7.1).sin(), (k * 5.3).cos() * 0.5, (k * 6.2).sin()) * c.drift;
        let mut eye = f.world(eye + drift);
        if c.ground {
            eye.y += self.ground(eye.x, eye.z) - f.origin.y;
        }
        (eye, f.world(at))
    }

    fn sky(&self, f: &Frame) -> Sky {
        let az = self.shot.light;
        let d = f.dir(Vec3::new(az.sin(), 0.0, az.cos()));
        let mut sky = Sky::at(self.shot.hour, d.x.atan2(d.z));
        let w = &self.shot.weather;
        if let Some(s) = w.storm {
            sky.storm = s;
        }
        if let Some(fog) = w.fog {
            sky.fog = fog;
        }
        if let Some(wind) = w.wind {
            let wd = f.dir(Vec3::new(wind.x, 0.0, wind.y));
            sky.wind = Vec2::new(wd.x, wd.z);
        }
        sky
    }

    /// Where a prop is at time `t`, and its model matrix.
    fn pose(&self, f: &Frame, prop: &Prop, t: f32) -> (Vec3, Mat3) {
        let s = prop.start + prop.speed * t;
        let (p, d) = props::along(&prop.path, s);
        let mut pos = f.world(p);
        let mut ahead = f.dir(d);
        let mut up = Vec3::Y;
        if prop.ground {
            pos.y += self.ground(pos.x, pos.z) - f.origin.y;
            // lean with the ground under it
            let fl = props::level(ahead);
            let side = Vec3::new(-fl.z, 0.0, fl.x);
            let (a, b) = (pos + fl * 2.0, pos - fl * 2.0);
            let (l, r) = (pos - side * 1.2, pos + side * 1.2);
            let pitch = (self.ground(a.x, a.z) - self.ground(b.x, b.z)) / 4.0;
            let roll = (self.ground(r.x, r.z) - self.ground(l.x, l.z)) / 2.4;
            ahead = (fl + Vec3::Y * pitch).normalize_or(fl);
            up = (Vec3::Y - side * roll - fl * pitch).normalize_or(Vec3::Y);
        }
        match prop.kind {
            Kind::Bomber | Kind::Twin | Kind::Fighter => {
                let (_, d2) = props::along(&prop.path, s + 40.0);
                let turn = d.cross(d2).y;
                let right = props::level(f.dir(d)).cross(Vec3::Y);
                up = (Vec3::Y - right * turn * 8.0 * prop.bank.max(0.4)).normalize_or(Vec3::Y);
            }
            Kind::Destroyer | Kind::Freighter => {
                pos.y = self.sea + ((t * 0.5 + prop.id as f32).sin() * 0.25);
                let roll = (t * 0.37 + prop.id as f32 * 1.7).sin() * 0.015;
                up = (Vec3::Y + props::level(ahead).cross(Vec3::Y) * roll).normalize_or(Vec3::Y);
                ahead = props::level(ahead);
            }
            _ => {}
        }
        (pos, props::frame(ahead, up))
    }

    /// The props as drawn at `t`.
    fn placed(&self, f: &Frame, lib: &Library, t: f32, wind: Vec2, out: &mut Vec<Placed>, dust: &mut Vec<Particle>) {
        if let (Some(m), Some((c, _, _))) = (lib.town, self.shot.place.town) {
            let w = f.world(Vec3::new(c.x, 0.0, c.y));
            let h = self.terrain.shape.pad[3];
            let turn = Mat3::from_cols(f.right, Vec3::Y, f.ahead);
            out.push(Placed {
                mesh: m,
                model: Mat4::from_translation(Vec3::new(w.x, h, w.z)) * Mat4::from_mat3(turn),
                tint: [1.0, 1.0, 1.0, if self.shot.hour == Hour::Night { 1.0 } else { 0.0 }],
            });
        }
        for prop in &self.shot.props {
            let (pos, axes) = self.pose(f, prop, t);
            let s = prop.start + prop.speed * t;
            let mesh = match prop.kind {
                Kind::Man => {
                    let stride = 1.4 + dice(prop.id, 3) * 0.2;
                    let k = ((s / stride + dice(prop.id, 4)) * STEPS as f32) as usize % STEPS;
                    lib.men + (prop.id as usize % 3).min(1) * STEPS + k
                }
                Kind::Cart => lib.carts + ((s / 2.2) * STEPS as f32) as usize % STEPS,
                Kind::Extra(n) => lib.extras + n as usize,
                k => kind_mesh(k),
            };
            out.push(Placed {
                mesh,
                model: Mat4::from_translation(pos) * Mat4::from_mat3(axes),
                tint: [prop.tint.x, prop.tint.y, prop.tint.z, 1.0],
            });
            if prop.dust > 0.0 && prop.speed > 0.0 {
                for k in 1..18u32 {
                    let back = k as f32 * 3.0;
                    let age = back / prop.speed;
                    let (p, _) = props::along(&prop.path, s - back - 3.0);
                    let mut q = f.world(p);
                    q.y = self.ground(q.x, q.z);
                    let j = Vec3::new(dice(prop.id, k) - 0.5, 0.0, dice(k, prop.id) - 0.5) * (1.0 + age * 0.6);
                    let q = q + j + Vec3::new(wind.x, 0.0, wind.y) * age * 0.25 + Vec3::Y * (0.8 + age * 0.55);
                    let fade = (1.0 - k as f32 / 18.0) * prop.dust;
                    dust.push(Particle { pos: q.to_array(), size: 0.9 + age * 0.45, color: [0.24, 0.2, 0.15, 0.2 * fade] });
                }
            }
        }
    }

    /// The effects at `t`: their particles, lights and beams.
    fn effects(&self, f: &Frame, t: f32, parts: &mut Vec<Particle>, lights: &mut Vec<Light>, beams: &mut Vec<Beam>, flash: &mut [f32; 4]) {
        let wind = self.sky(f).wind;
        let wind = Vec3::new(wind.x, 0.0, wind.y);
        let on_ground = |p: Vec3| {
            let w = f.world(p);
            Vec3::new(w.x, self.ground(w.x, w.z) + p.y, w.z)
        };
        let column = |parts: &mut Vec<Particle>, base: Vec3, size: f32, n: u32, salt: u32, dark: f32| {
            for i in 0..n {
                let period = 22.0 + dice(i, salt) * 10.0;
                let age = ((t + dice(salt, i) * period) / period).fract();
                let rise = age * size * 45.0;
                let spread = size * (0.6 + age * 3.5);
                let j = Vec3::new(dice(i, salt + 1) - 0.5, 0.0, dice(i, salt + 2) - 0.5) * spread;
                let p = base + Vec3::Y * (rise + size) + j + wind * age * period * 0.5;
                let fade = (1.0 - age) * (age * 8.0).min(1.0);
                parts.push(Particle { pos: p.to_array(), size: size * (0.8 + age * 3.2), color: [0.05 * dark, 0.045 * dark, 0.04 * dark, 0.75 * fade] });
            }
        };
        for (n, e) in self.shot.effects.iter().enumerate() {
            let salt = n as u32 * 977 + 13;
            match *e {
                Effect::Fire { at, size } => {
                    let base = on_ground(at);
                    for i in 0..18u32 {
                        let age = ((t * 1.6 + dice(i, salt)) % 1.0 + 1.0) % 1.0;
                        let j = Vec3::new(dice(i, salt + 3) - 0.5, 0.0, dice(i, salt + 4) - 0.5) * size;
                        let p = base + j * (1.0 - age * 0.6) + Vec3::Y * (age * size * 1.6) + wind * age * 0.15;
                        let hot = 1.0 - age;
                        parts.push(Particle { pos: p.to_array(), size: size * 0.32 * (1.0 - age * 0.7), color: [4.0 * hot + 1.2, 1.3 * hot + 0.3, 0.25 * hot, 1.0] });
                    }
                    column(parts, base, size * 0.7, 26, salt, 1.6);
                    // the light jumps between three strengths, eight times a second
                    let step = 0.8 + 0.12 * (dice(salt, (t * 8.0) as u32) * 3.0).floor();
                    lights.push(Light { pos: base + Vec3::Y * size, reach: size * 9.0, color: Vec3::new(1.0, 0.42, 0.12) * step * 3.0 });
                }
                Effect::Smoke { at, size } => column(parts, on_ground(at), size, 40, salt, 1.0),
                Effect::Flak { at, spread, rate } => {
                    let slots = (rate * 5.0).ceil() as u32;
                    for j in 0..slots {
                        let period = slots as f32 / rate.max(0.01);
                        let shift = dice(j, salt) * period;
                        let round = ((t + shift) / period).floor() as u32;
                        let age = (t + shift) % period;
                        let r = Vec3::new(dice(round, j * 3 + salt) - 0.5, dice(round, j * 3 + 1 + salt) - 0.5, dice(round, j * 3 + 2 + salt) - 0.5) * 2.0;
                        let p = f.world(at + r * spread) + wind * age;
                        if age < 0.3 {
                            parts.push(Particle { pos: p.to_array(), size: 9.0 * (1.0 - age), color: [9.0, 6.0, 2.5, 1.0] });
                            lights.push(Light { pos: p, reach: 400.0, color: Vec3::new(1.0, 0.7, 0.35) * 2.0 });
                        }
                        if age < 5.0 {
                            let fade = 1.0 - age / 5.0;
                            parts.push(Particle { pos: p.to_array(), size: 6.0 + age * 2.0, color: [0.3, 0.28, 0.26, 0.8 * fade] });
                        }
                    }
                }
                Effect::Shells { at, spread, rate } => {
                    let slots = (rate * 6.0).ceil() as u32;
                    for j in 0..slots {
                        let period = slots as f32 / rate.max(0.01);
                        let shift = dice(j, salt) * period;
                        let round = ((t + shift) / period).floor() as u32;
                        let age = (t + shift) % period;
                        let r = Vec3::new(dice(round, j * 3 + salt) - 0.5, 0.0, dice(round, j * 3 + 2 + salt) - 0.5) * 2.0;
                        let p = on_ground(at + r * spread);
                        if age < 0.12 {
                            parts.push(Particle { pos: (p + Vec3::Y * 3.0).to_array(), size: 9.0, color: [9.0, 5.0, 1.8, 1.0] });
                            lights.push(Light { pos: p + Vec3::Y * 6.0, reach: 250.0, color: Vec3::new(1.0, 0.6, 0.3) * 3.0 });
                            if flash[3] < 1.0 {
                                *flash = [p.x, p.y + 300.0, p.z, 1.0];
                            }
                        }
                        if age < 6.0 {
                            for k in 0..5u32 {
                                let a = age + k as f32 * 0.3;
                                let up = Vec3::Y * (a * 6.0 + 2.0) + Vec3::new(dice(k, round) - 0.5, 0.0, dice(round, k) - 0.5) * 6.0;
                                parts.push(Particle { pos: (p + up + wind * a * 0.4).to_array(), size: 3.0 + a * 1.2, color: [0.12, 0.1, 0.085, 0.7 * (1.0 - age / 6.0)] });
                            }
                        }
                    }
                }
                Effect::Searchlight { at, aim, sweep } => {
                    let base = on_ground(at) + Vec3::Y * 1.5;
                    let a = f.dir(aim).normalize_or(Vec3::Y);
                    let turn = sweep * (t * 0.11 + dice(salt, 1) * 6.0).sin();
                    let d = Mat3::from_rotation_y(turn) * a;
                    let d = (d + Vec3::Y * 0.12 * (t * 0.07 + n as f32).sin()).normalize_or(Vec3::Y);
                    beams.push(Beam { a: [base.x, base.y, base.z, 1.5], b: [base.x + d.x * 6000.0, base.y + d.y * 6000.0, base.z + d.z * 6000.0, 260.0], color: [0.3, 0.32, 0.36, 0.0] });
                    lights.push(Light { pos: base + d * 2.0, reach: 30.0, color: Vec3::splat(1.5) });
                }
            }
        }
        // the brightest lights first, as many as the renderer takes
        lights.sort_by(|a, b| (b.color.length() * b.reach).total_cmp(&(a.color.length() * a.reach)));
        lights.truncate(render::LIGHTS);
    }
}

/// A body a game places itself, in the place's frame: where it is, the
/// way its nose and its top point (its sides follow), its tint.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub kind: Kind,
    pub pos: Vec3,
    pub ahead: Vec3,
    pub up: Vec3,
    pub tint: [f32; 4],
}

/// One frame a game draws over the shot's own place, hour and effects;
/// everything in the place's frame.
pub struct Live<'a> {
    pub eye: Vec3,
    pub look: Vec3,
    pub up: Vec3,
    pub fov: f32,
    /// The shot's clock: its effects (fires, flak, searchlights) move by it.
    pub t: f32,
    pub bodies: &'a [Body],
    pub particles: &'a [Particle],
    /// A flash lighting the clouds: a point and its strength.
    pub flash: [f32; 4],
    /// The sky to draw instead of the shot's hour (see [`Land::world_dir`] for its directions).
    pub sky: Option<Sky>,
    /// The water instead of the place's: 1 open, 0 ice, -1 ice buried in snow.
    pub water: Option<f32>,
}

impl Land {
    /// The shot, for a game that changes its hour, weather and effects as it plays.
    pub fn shot_mut(&mut self) -> &mut Shot {
        &mut self.shot
    }

    /// The ground's height (or the sea's) under (x, z), all in the place's frame.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let Some(f) = &self.frame else { return 0.0 };
        let w = f.world(Vec3::new(x, 0.0, z));
        self.ground(w.x, w.z) - f.origin.y
    }

    /// A direction in the place's frame, in the world's (what a [`Sky`] holds).
    pub fn world_dir(&self, d: Vec3) -> Vec3 {
        self.frame.as_ref().map_or(d, |f| f.dir(d))
    }

    /// The water's level in the place's frame.
    pub fn water_level(&self) -> f32 {
        self.sea - self.frame.as_ref().map_or(0.0, |f| f.origin.y)
    }

    fn render_frame(&mut self, target: &wgpu::TextureView, size: [u32; 2], view: (view::Eye, f32, Sky, f32, [f32; 4], f32), scratch: &FrameScratch) {
        let Some(f) = &self.frame else { return };
        let (eye, fov, sky, t, flash, water) = view;
        let w = self.shot.weather;
        let pl = self.shot.place;
        let scene = render::Scene {
            eye,
            fov,
            sky,
            time: 300.0 + t,
            rocks: &[],
            props: &scratch.placed,
            beams: &scratch.beams,
            lights: &scratch.lights,
            particles: &scratch.particles,
            flash,
            water,
            sea: self.sea,
            haze: w.haze,
            snow: [pl.snow[0], f.origin.y + pl.snow[1], pl.snow[2]],
            exposure: self.shot.exposure,
            grade: self.shot.grade,
        };
        let Some(r) = self.renderer.as_mut() else { return };
        r.fx = self.fx;
        r.resize(size);
        r.stream(eye.pos);
        r.render(target, &scene);
    }

    fn default_water(&self) -> f32 {
        let pl = self.shot.place;
        if pl.open_water { 1.0 } else if pl.snow[0] > 0.5 { -1.0 } else { 0.0 }
    }

    /// Draws a game's frame into `target`.
    pub fn live(&mut self, target: &wgpu::TextureView, size: [u32; 2], live: &Live) {
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.placed.clear();
        scratch.particles.clear();
        scratch.lights.clear();
        scratch.beams.clear();
        if let (Some(f), Some(lib)) = (&self.frame, &self.library) {
            scratch.particles.extend(
                live.particles
                    .iter()
                    .map(|p| Particle { pos: f.world(Vec3::from_array(p.pos)).to_array(), ..*p }),
            );
            let sky = live.sky.unwrap_or_else(|| self.sky(f));
            self.placed(f, lib, live.t, sky.wind, &mut scratch.placed, &mut scratch.particles);
            for b in live.bodies {
                let mesh = match b.kind {
                    Kind::Extra(n) => lib.extras + n as usize,
                    k => kind_mesh(k),
                };
                let axes = props::frame(f.dir(b.ahead), f.dir(b.up));
                scratch.placed.push(Placed {
                    mesh,
                    model: Mat4::from_translation(f.world(b.pos)) * Mat4::from_mat3(axes),
                    tint: b.tint,
                });
            }
            let mut flash = [0.0f32; 4];
            if live.flash[3] > 0.0 {
                let p = f.world(Vec3::new(live.flash[0], live.flash[1], live.flash[2]));
                flash = [p.x, p.y, p.z, live.flash[3]];
            }
            self.effects(f, live.t, &mut scratch.particles, &mut scratch.lights, &mut scratch.beams, &mut flash);
            let eye = f.world(live.eye);
            let eye_pos = Vec3::new(eye.x, eye.y.max(self.ground(eye.x, eye.z) + 1.2), eye.z);
            let eye = view::Eye::facing(eye_pos, f.dir(live.look), f.dir(live.up));
            let water = live.water.unwrap_or_else(|| self.default_water());
            self.render_frame(target, size, (eye, live.fov, sky, live.t, flash, water), &scratch);
        }
        self.scratch = scratch;
    }
}

impl crate::stage::Scene for Land {
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, size: [u32; 2]) -> Result<(), String> {
        let frame = self.settle();
        let lib = Library::new(self.shot.place.town.map(|(_, s, r)| (s, r)));
        self.renderer = Some(Renderer::new(gpu, self.terrain, format, size, &lib.meshes).map_err(String::from)?);
        self.library = Some(lib);
        self.frame = Some(frame);
        Ok(())
    }

    fn ready(&mut self, _gpu: &Gpu, _target: &wgpu::TextureView, _size: [u32; 2]) -> Result<bool, String> {
        let Some(f) = &self.frame else { return Ok(true) };
        let (eye, _) = self.cam(f, 0.0);
        let Some(r) = self.renderer.as_mut() else { return Ok(true) };
        r.stream(eye);
        Ok(r.loaded(eye))
    }

    fn draw(&mut self, _gpu: &Gpu, target: &wgpu::TextureView, size: [u32; 2], t: f32, length: f32) -> Result<(), String> {
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.placed.clear();
        scratch.particles.clear();
        scratch.lights.clear();
        scratch.beams.clear();
        if let (Some(f), Some(lib)) = (&self.frame, &self.library) {
            let k = (t / length.max(0.1)).clamp(0.0, 1.0);
            let (eye, at) = self.cam(f, k);
            let eye_pos = Vec3::new(eye.x, eye.y.max(self.ground(eye.x, eye.z) + 1.2), eye.z);
            let look = (at - eye_pos).normalize_or(Vec3::Z);
            let eye = view::Eye { pos: eye_pos, yaw: look.x.atan2(-look.z), pitch: look.y.asin(), roll: 0.0 };
            let sky = self.sky(f);
            let mut flash = [0.0f32; 4];
            self.placed(f, lib, t, sky.wind, &mut scratch.placed, &mut scratch.particles);
            self.effects(f, t, &mut scratch.particles, &mut scratch.lights, &mut scratch.beams, &mut flash);
            if let Some(g) = self.shot.gunfire {
                let p = f.world(g);
                let beat = (t * 1.3).floor() as u32;
                let age = (t * 1.3).fract();
                if dice(beat, 7) > 0.45 && age < 0.25 {
                    flash = [p.x, p.y, p.z, 3.0 * (1.0 - age / 0.25)];
                }
            }
            let water = self.default_water();
            self.render_frame(target, size, (eye, self.shot.camera.fov, sky, t, flash, water), &scratch);
        }
        self.scratch = scratch;
        Ok(())
    }
}
