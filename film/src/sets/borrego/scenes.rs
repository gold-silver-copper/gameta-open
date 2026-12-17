//! The two shots and the stage plumbing they share: the world baked or loaded once on a worker
//! thread, a renderer per shot made when it is in, and each frame's things handed to it.

use crate::sets::borrego::look::Placed;
use crate::sets::borrego::render::{FxVertex, Renderer, Sun, View};
use crate::sets::borrego::war::{self, Plume, Puff, dice};
use crate::sets::borrego::World;
use borrego_world::Form;

/// Trees of a wetter country than the Western Desert.
fn tree(f: Form) -> bool {
    matches!(f, Form::Evergreen | Form::Beech | Form::Pine | Form::Spruce | Form::Cypress)
}
use glam::{Vec2, Vec3};
use crate::stage::{Cam, Scene, dolly, ease};
use std::collections::HashSet;
use std::sync::{Arc, Once, OnceLock};
use std::time::Duration;
use view::Eye;

static WORLD: OnceLock<Result<Arc<World>, String>> = OnceLock::new();
static LOAD: Once = Once::new();

/// Starts loading the world (baking it into the cache first, about a minute, if need be).
fn load() {
    LOAD.call_once(|| {
        std::thread::spawn(|| {
            let got = window::cache_dir("borrego")
                .ok_or_else(|| "neither XDG_CACHE_HOME nor HOME is set".to_string())
                .and_then(|dir| {
                    crate::sets::borrego::open_world(&dir.join("world-7.bin"), 7).map_err(|e| e.to_string())
                })
                .map(Arc::new);
            let _ = WORLD.set(got);
        });
    });
}

/// What a shot draws this frame.
#[derive(Default)]
struct Things {
    carried: Vec<Placed>,
    puffs: Vec<Puff>,
}

trait Plan {
    fn sun(&self) -> Sun;
    /// Chooses where it all happens, once the world is in.
    fn place(&mut self, world: &World);
    fn cam(&self, world: &World, t: f32, length: f32) -> Cam;
    fn fill(&self, world: &World, t: f32, length: f32, out: &mut Things);
}

struct Shot<P> {
    plan: P,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    renderer: Option<Renderer>,
    world: Option<Arc<World>>,
    things: Things,
    effects: Vec<FxVertex>,
}

fn eye(c: Cam) -> Eye {
    let (yaw, pitch) = c.yaw_pitch();
    Eye { pos: Vec3::from(c.eye), yaw, pitch, roll: 0.0 }
}

impl<P: Plan + Send> Scene for Shot<P> {
    fn open(&mut self, _gpu: &gpu::Gpu, format: wgpu::TextureFormat, size: [u32; 2]) -> Result<(), String> {
        self.format = format;
        self.size = size;
        load();
        Ok(())
    }

    fn ready(&mut self, gpu: &gpu::Gpu, _target: &wgpu::TextureView, size: [u32; 2]) -> Result<bool, String> {
        self.build(gpu, size)
    }

    fn draw(
        &mut self,
        gpu: &gpu::Gpu,
        target: &wgpu::TextureView,
        size: [u32; 2],
        t: f32,
        length: f32,
    ) -> Result<(), String> {
        // Built here if the stage started before asking this shot to load.
        if self.renderer.is_none() {
            self.build(gpu, size)?;
        }
        self.render(gpu, target, size, t, length)
    }
}

impl<P: Plan> Shot<P> {
    fn build(&mut self, gpu: &gpu::Gpu, size: [u32; 2]) -> Result<bool, String> {
        if self.renderer.is_some() {
            return Ok(true);
        }
        // The stage gives up on loading after so many frames, which come fast offscreen: the
        // world (a minute's bake the first time, cached after) is waited for here instead.
        let started = std::time::Instant::now();
        while WORLD.get().is_none() && started.elapsed() < Duration::from_secs(240) {
            std::thread::sleep(Duration::from_millis(50));
        }
        let Some(got) = WORLD.get() else { return Ok(false) };
        let world = Arc::clone(got.as_ref().map_err(|e| format!("borrego world: {e}"))?);
        self.plan.place(&world);
        self.size = size;
        let mut r = Renderer::new(gpu, self.format, (size[0], size[1]), Arc::clone(&world), self.plan.sun())
            .map_err(|e| e.to_string())?;
        r.settle(&eye(self.plan.cam(&world, 0.0, 14.0)), Duration::from_secs(120)).map_err(|e| e.to_string())?;
        self.renderer = Some(r);
        self.world = Some(world);
        Ok(true)
    }

    fn render(
        &mut self,
        gpu: &gpu::Gpu,
        target: &wgpu::TextureView,
        size: [u32; 2],
        t: f32,
        length: f32,
    ) -> Result<(), String> {
        let (Some(r), Some(world)) = (&mut self.renderer, &self.world) else {
            // Never loaded: a black picture rather than none.
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            let _ = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("borrego black"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            gpu.queue.submit([enc.finish()]);
            return Ok(());
        };
        r.resize((size[0], size[1]));
        let e = eye(self.plan.cam(world, t, length));
        r.update(&e);
        self.things.carried.clear();
        self.things.puffs.clear();
        self.plan.fill(world, t, length, &mut self.things);
        self.effects.clear();
        war::draw_puffs(&mut self.things.puffs, e.pos, &mut self.effects);
        let overlay = gpu::Paint::new(gpu::Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32), 1.0);
        let trampled = HashSet::new();
        let view = View {
            eye: e,
            solids: &[],
            carried: &self.things.carried,
            bent: &[],
            effects: &self.effects,
            overlay: &overlay,
            hidden: (&[], &[], 0),
            stems: &[],
            trampled: &trampled,
        };
        r.draw(&view, target);
        Ok(())
    }
}

fn shot(plan: impl Plan + Send + 'static) -> Box<dyn Scene> {
    Box::new(Shot {
        plan,
        size: [1, 1],
        format: crate::stage::FORMAT,
        renderer: None,
        world: None,
        things: Things::default(),
        effects: Vec::new(),
    })
}

fn ground(world: &World, p: Vec2) -> Vec3 {
    Vec3::new(p.x, world.height(p.x, p.y), p.y)
}

fn wind(world: &World) -> Vec3 {
    let w = world.wind();
    Vec3::new(w.x, 0.0, w.y)
}

// ---------------------------------------------------------------------------------------------
// El Alamein, October 1942.

/// The column's speed (m/s) and the gap between its vehicles (m).
const SPEED: f32 = 5.5;
const GAP: f32 = 26.0;

struct Alamein {
    /// The middle of the open ground the column crosses, and the way it drives.
    centre: Vec2,
    dir: Vec2,
    vehicles: Vec<war::Vehicle>,
    /// Guns firing beyond the horizon: where, and when (s into the shot).
    guns: Vec<(Vec3, f32)>,
}

/// A column vehicle: its lane offset, how far along it starts, and whether it is a tank.
fn column() -> Vec<(f32, f32, bool)> {
    let mut v = Vec::new();
    for i in 0..12 {
        v.push((0.0, 70.0 - i as f32 * GAP, i % 3 != 2));
    }
    for i in 0..9 {
        v.push((-42.0, 40.0 - i as f32 * GAP * 1.2, i % 2 == 0));
    }
    v
}

impl Alamein {
    fn at(&self, lane: f32, s: f32, k: u32) -> Vec2 {
        let side = Vec2::new(-self.dir.y, self.dir.x);
        let wobble = 1.2 * (s * 0.045 + k as f32 * 1.7).sin();
        self.centre + self.dir * s + side * (lane + wobble)
    }

    /// The way the column faces at `s`: along the line, turned by the wobble's slope.
    fn heading(&self, lane: f32, s: f32, k: u32) -> Vec2 {
        (self.at(lane, s + 1.0, k) - self.at(lane, s - 1.0, k)).normalize_or(self.dir)
    }
}

pub fn alamein() -> Box<dyn Scene> {
    shot(Alamein { centre: Vec2::ZERO, dir: Vec2::X, vehicles: Vec::new(), guns: Vec::new() })
}

/// The flattest open ground near `near`, away from the town: a strip `long` by `wide` along x.
fn flattest(world: &World, near: Vec2, avoid: Vec2) -> Vec2 {
    let mut best = (f32::MAX, near);
    for i in -12..=12 {
        for j in -12..=12 {
            let c = near + Vec2::new(i as f32, j as f32) * 250.0;
            if c.distance(avoid) < 1600.0 {
                continue;
            }
            let mut hs = Vec::with_capacity(60);
            let mut wet = false;
            for a in -6..=6 {
                for b in -2..=2 {
                    let p = c + Vec2::new(a as f32 * 50.0, b as f32 * 40.0);
                    hs.push(world.height(p.x, p.y));
                    wet |= world.water(p.x, p.y).is_some_and(|w| w > world.height(p.x, p.y) - 0.5);
                }
            }
            if wet {
                continue;
            }
            let mean = hs.iter().sum::<f32>() / hs.len() as f32;
            let rough = hs.iter().map(|h| (h - mean).abs()).sum::<f32>() / hs.len() as f32;
            if rough < best.0 {
                best = (rough, c);
            }
        }
    }
    best.1
}

impl Plan for Alamein {
    fn sun(&self) -> Sun {
        Sun { dir: Vec3::new(-0.9, 0.12, 0.42), haze: 6.0e-5, exposure: 0.7, plants: |f| !tree(f) }
    }

    fn place(&mut self, world: &World) {
        let town = world.town().map_or(Vec2::new(crate::sets::borrego::LOOKOUT.0, crate::sets::borrego::LOOKOUT.1), |t| t.centre());
        self.centre = flattest(world, Vec2::new(crate::sets::borrego::LOOKOUT.0, crate::sets::borrego::LOOKOUT.1), town);
        eprintln!("alamein: the column crosses {:?}", self.centre);
        self.vehicles = column()
            .iter()
            .map(|&(_, _, tank)| if tank { war::Vehicle::tank(false) } else { war::Vehicle::truck(false) })
            .collect();
        // Shells landing on the open ground to the north, half a kilometre out and more,
        // all through the shot and before it.
        let north = Vec2::new(self.dir.y, -self.dir.x);
        for k in 0..60u32 {
            let p = self.centre + north * (450.0 + 1000.0 * dice(k, 1)) + self.dir * (dice(k, 2) * 1600.0 - 500.0);
            let when = -20.0 + k as f32 * 0.6 + dice(k, 3) * 0.4;
            self.guns.push((ground(world, p), when));
        }
    }

    fn cam(&self, world: &World, t: f32, length: f32) -> Cam {
        let side = Vec2::new(-self.dir.y, self.dir.x);
        let track = |along: f32, out: f32, up: f32| {
            let p = self.centre + self.dir * along + side * out;
            [p.x, world.height(p.x, p.y) + up, p.y]
        };
        // Low beside the column, running with it, then up and back over it.
        let s = SPEED * t;
        let a = Cam { eye: track(18.0 + s, 11.0, 1.6), at: track(32.0 + s, 0.0, 1.6) };
        let b = Cam { eye: track(30.0 + s * 0.8, 30.0, 16.0), at: track(-40.0 + s, -90.0, 0.0) };
        let k = ease(0.35 * length, length, t);
        dolly(a, b, k)
    }

    fn fill(&self, world: &World, t: f32, _length: f32, out: &mut Things) {
        // A steady breeze off the sea to the north-east, carrying the dust off the column.
        let wind = Vec3::new(-1.2, 0.0, -3.0) * 0.8;
        for (k, (&(lane, start, is_tank), v)) in column().iter().zip(&self.vehicles).enumerate() {
            let k = k as u32;
            let s = start + SPEED * t;
            let p = self.at(lane, s, k);
            let d = self.heading(lane, s, k);
            let (turn, y) = war::on_ground(world, p, d, 2.8, 1.2);
            let bob = 0.03 * (t * 7.0 + k as f32).sin();
            let at = Vec3::new(p.x, y + bob, p.y);
            v.place(&mut out.carried, turn, at, s / 0.5);
            // Dust off the tracks: let go on a fixed beat, each puff where the vehicle was.
            let every = 0.11;
            let life = 9.0;
            let now = (t / every).floor() as i32;
            for j in 0..=(life / every) as i32 {
                let i = now - j;
                let born = i as f32 * every;
                let age = t - born;
                if !(0.0..=life).contains(&age) {
                    continue;
                }
                let u = i as u32 ^ (k << 20);
                let sb = start + SPEED * born;
                let pb = self.at(lane, sb, k);
                let db = self.heading(lane, sb, k);
                let side = Vec2::new(-db.y, db.x) * if dice(u, 9) < 0.5 { -1.2 } else { 1.2 };
                let from = pb - db * 3.2 + side;
                let base = ground(world, from);
                let spread = Vec3::new(dice(u, 1) - 0.5, 0.0, dice(u, 2) - 0.5) * 2.0 * age.sqrt() * 2.2;
                let at = base
                    + Vec3::Y * (0.6 + 2.2 * age.sqrt() + 0.3 * age)
                    + wind * age * 0.5
                    + spread;
                let left = 1.0 - age / life;
                let fade_in = (age / 0.4).min(1.0);
                let tone = 0.9 + 0.2 * dice(u, 3);
                let c = [214.0 * tone, 180.0 * tone, 134.0 * tone].map(|v: f32| v.min(255.0) as u8);
                let a = (if is_tank { 0.32 } else { 0.22 }) * left.powf(1.6) * fade_in;
                out.puffs.push(Puff {
                    at,
                    size: 0.9 + 1.25 * age.powf(0.85),
                    colour: [c[0], c[1], c[2], (a * 255.0) as u8],
                    glow: false,
                });
            }
        }
        // Shells bursting: a flash, a fountain of dust, then smoke going up and leaning over.
        for (g, &(at, when)) in self.guns.iter().enumerate() {
            let age = t - when;
            if !(0.0..30.0).contains(&age) {
                continue;
            }
            let g = g as u32;
            if age < 0.3 {
                let f = 1.0 - age / 0.3;
                out.puffs.push(Puff {
                    at: at + Vec3::Y * 4.0,
                    size: 10.0 + 14.0 * f,
                    colour: [255, 180, 90, (f * 255.0) as u8],
                    glow: true,
                });
            }
            Plume {
                base: at,
                spread: 6.0,
                every: 0.1,
                life: 22.0,
                rise: 4.0,
                size: 4.0,
                grow: 3.0,
                colour: [92, 80, 68],
                thick: 0.5,
                heat: 0.0,
                seed: g * 31,
            }
            .window(age, 0.0, 5.0, wind, &mut out.puffs);
        }
        // Guns firing beyond the ridge: flashes over it, far off.
        for k in 0..40u32 {
            let when = k as f32 * 0.37 + dice(k, 40) * 0.2;
            let age = t - when;
            if !(0.0..0.25).contains(&age) {
                continue;
            }
            let north = Vec2::new(self.dir.y, -self.dir.x);
            let p = self.centre + north * (3500.0 + 1500.0 * dice(k, 41)) + self.dir * (dice(k, 42) * 6000.0 - 3000.0);
            let f = 1.0 - age / 0.25;
            out.puffs.push(Puff {
                at: ground(world, p) + Vec3::Y * 60.0,
                size: 60.0 + 60.0 * f,
                colour: [255, 200, 130, (f * 200.0) as u8],
                glow: true,
            });
        }
    }
}


// ---------------------------------------------------------------------------------------------
// Tobruk, 1941.

struct Tobruk {
    centre: Vec2,
    along: Vec2,
    street: Vec2,
    plumes: Vec<Plume>,
    wreck: Option<war::Vehicle>,
    tank: Option<war::Vehicle>,
}

pub fn tobruk() -> Box<dyn Scene> {
    shot(Tobruk {
        centre: Vec2::ZERO,
        along: Vec2::X,
        street: Vec2::ZERO,
        plumes: Vec::new(),
        wreck: None,
        tank: None,
    })
}

impl Plan for Tobruk {
    fn sun(&self) -> Sun {
        Sun { dir: Vec3::new(0.35, 0.8, -0.45), haze: 1.2e-4, exposure: 0.19, plants: |f| f == Form::Palm }
    }

    fn place(&mut self, world: &World) {
        let Some(town) = world.town() else {
            eprintln!("tobruk: the world has no town");
            return;
        };
        eprintln!("tobruk: the town stands at {:?}, {} buildings", town.centre(), town.buildings().len());
        self.centre = town.centre();
        self.along = town.along();
        // The street point nearest the middle: the wreck stands there.
        let mut best = (f32::MAX, self.centre);
        for s in town.streets() {
            let ab = s.b - s.a;
            let k = ((self.centre - s.a).dot(ab) / ab.length_squared().max(1.0)).clamp(0.0, 1.0);
            let p = s.a + ab * k;
            let d = p.distance(self.centre);
            if d < best.0 {
                best = (d, p);
                self.along = ab.normalize_or(self.along);
            }
        }
        self.street = best.1;
        // Burning buildings: some of those nearest the wreck.
        let mut near: Vec<_> = town.buildings().iter().collect();
        near.sort_by(|a, b| a.front.distance(self.street).total_cmp(&b.front.distance(self.street)));
        let mut n = 0u32;
        for (i, b) in near.iter().enumerate().take(30) {
            if n >= 6 || (i > 1 && dice(i as u32, 77) > 0.4) {
                continue;
            }
            let Some(top) = b.blocks.iter().max_by(|x, y| (x.centre.y + x.half.y).total_cmp(&(y.centre.y + y.half.y)))
            else {
                continue;
            };
            n += 1;
            self.plumes.push(Plume {
                base: top.centre + Vec3::Y * top.half.y,
                spread: top.half.x.min(top.half.z) * 1.4,
                every: 0.22,
                life: 28.0,
                rise: 4.5,
                size: 2.5,
                grow: 1.7,
                colour: [52, 47, 43],
                thick: 0.6,
                heat: 0.9,
                seed: i as u32 * 13 + 5,
            });
        }
        // The wreck's own fire, and big columns from beyond the town.
        let side = Vec2::new(-self.along.y, self.along.x);
        let wreck = self.street + self.along * 6.0;
        self.plumes.push(Plume {
            base: ground(world, wreck) + Vec3::Y * 1.5,
            spread: 1.5,
            every: 0.15,
            life: 16.0,
            rise: 3.0,
            size: 1.4,
            grow: 2.0,
            colour: [44, 40, 37],
            thick: 0.8,
            heat: 1.0,
            seed: 999,
        });
        for k in 0..7u32 {
            let p = self.street + self.along * (350.0 + dice(k, 5) * 1500.0) + side * (dice(k, 6) * 1400.0 - 700.0);
            self.plumes.push(Plume {
                base: ground(world, p),
                spread: 25.0,
                every: 0.5,
                life: 60.0,
                rise: 6.0,
                size: 12.0,
                grow: 3.2,
                colour: [60, 55, 50],
                thick: 0.55,
                heat: 0.0,
                seed: 4000 + k * 17,
            });
        }
        self.wreck = Some(war::Vehicle::truck(true));
        self.tank = Some(war::Vehicle::tank(true));
    }

    fn cam(&self, world: &World, t: f32, length: f32) -> Cam {
        let side = Vec2::new(-self.along.y, self.along.x);
        let base = world.height(self.street.x, self.street.y);
        let at = |along: f32, out: f32, up: f32| {
            let p = self.street + self.along * along + side * out;
            [p.x, base + up, p.y]
        };
        let a = Cam { eye: at(-38.0, 3.0, 1.8), at: at(10.0, 0.0, 3.0) };
        let b = Cam { eye: at(-75.0, 10.0, 24.0), at: at(40.0, -10.0, 12.0) };
        dolly(a, b, t / length)
    }

    fn fill(&self, world: &World, t: f32, _length: f32, out: &mut Things) {
        // A sea breeze down the main street, leaning the smoke away from the camera.
        let side = Vec2::new(-self.along.y, self.along.x);
        let w = self.along * 3.2 - side * 1.2;
        let wind = Vec3::new(w.x, 0.0, w.y);
        for p in &self.plumes {
            p.puffs(t, wind, &mut out.puffs);
        }
        let (Some(wreck), Some(tank)) = (&self.wreck, &self.tank) else { return };
        let dir = Vec2::from_angle(0.5).rotate(self.along);
        let p = self.street + self.along * 6.0;
        let (turn, y) = war::on_ground(world, p, dir, 2.5, 1.0);
        // Down on its rims, nose in the dirt.
        let sag = glam::Quat::from_rotation_z(0.08) * glam::Quat::from_rotation_x(0.06);
        wreck.place(&mut out.carried, turn * sag, Vec3::new(p.x, y - 0.25, p.y), 0.0);
        let q = self.street + self.along * 26.0 - Vec2::new(-self.along.y, self.along.x) * 5.0;
        let (turn, y) = war::on_ground(world, q, Vec2::from_angle(-2.4).rotate(self.along), 2.8, 1.2);
        tank.place(&mut out.carried, turn, Vec3::new(q.x, y, q.y), 0.0);
    }
}

// ---------------------------------------------------------------------------------------------
// Libya, 1941-42: a panzer column halted at the end of the day.

/// The way the halted column points, and the side the camera looks to (across it, west).
fn across(dir: Vec2) -> Vec2 {
    Vec2::new(-dir.y, dir.x)
}

struct Afrika {
    centre: Vec2,
    dir: Vec2,
    /// What stands: the mesh, where (along, out from the camera's line), facing (radians off
    /// the column's way).
    still: Vec<(war::Vehicle, Vec2, f32)>,
    fires: Vec<Plume>,
}

pub fn afrika() -> Box<dyn Scene> {
    shot(Afrika { centre: Vec2::ZERO, dir: Vec2::X, still: Vec::new(), fires: Vec::new() })
}

impl Afrika {
    fn spot(&self, p: Vec2) -> Vec2 {
        self.centre + self.dir * p.x + across(self.dir) * p.y
    }

    /// The sun, a few degrees under the horizon beyond the column, off to the left.
    fn sun_dir(&self) -> Vec3 {
        let h = Vec2::from_angle(0.45).rotate(across(self.dir));
        Vec3::new(h.x, -0.035, h.y)
    }
}

impl Plan for Afrika {
    fn sun(&self) -> Sun {
        Sun { dir: self.sun_dir(), haze: 4.0e-5, exposure: 2.5, plants: |f| !tree(f) }
    }

    fn place(&mut self, world: &World) {
        // A spot on open ground whose horizon one way is lowest, so the column stands against
        // the sky: the camera looks across it that way.
        let town = world.town().map_or(Vec2::new(crate::sets::borrego::LOOKOUT.0, crate::sets::borrego::LOOKOUT.1), |t| t.centre());
        let near = Vec2::new(crate::sets::borrego::LOOKOUT.0 - 3000.0, crate::sets::borrego::LOOKOUT.1 + 2500.0);
        let mut best = (f32::MAX, near, Vec2::Y);
        for i in -14..=14 {
            for j in -14..=14 {
                let c = near + Vec2::new(i as f32, j as f32) * 300.0;
                if c.distance(town) < 1600.0 || world.water(c.x, c.y).is_some() {
                    continue;
                }
                let h0 = world.height(c.x, c.y);
                // Flat underfoot: the column's strip.
                let rough = [-60.0f32, -30.0, 30.0, 60.0]
                    .iter()
                    .flat_map(|&a| [Vec2::new(a, 0.0), Vec2::new(0.0, a * 0.4)])
                    .map(|q| (world.height(c.x + q.x, c.y + q.y) - h0).abs())
                    .fold(0.0f32, f32::max);
                if rough > 2.5 {
                    continue;
                }
                for k in 0..24 {
                    let l = Vec2::from_angle(k as f32 / 24.0 * std::f32::consts::TAU);
                    let mut top = f32::MIN;
                    for d in [60.0, 120.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 7000.0] {
                        for off in [-0.6f32, -0.3, 0.0, 0.3, 0.6] {
                            let q = c + Vec2::from_angle(off).rotate(l) * d;
                            top = top.max((world.height(q.x, q.y) - h0 - 1.2) / d);
                        }
                    }
                    if top < best.0 {
                        best = (top, c, l);
                    }
                }
            }
        }
        self.centre = best.1;
        self.dir = Vec2::new(best.2.y, -best.2.x);
        eprintln!("afrika: the column halts at {:?}, looking {:?} (horizon {:.3})", self.centre, best.2, best.0);
        // The column pulled off the track in a loose line, tanks and half-tracks.
        for i in 0..11u32 {
            let along = -60.0 + i as f32 * 13.0 + dice(i, 1) * 4.0;
            let out = 14.0 + dice(i, 2) * 9.0;
            let turn = (dice(i, 3) - 0.5) * 0.7;
            let v = if i % 3 == 1 { war::Vehicle::halftrack(false) } else { war::Vehicle::panzer(false) };
            self.still.push((v, Vec2::new(along, out), turn));
            // Here and there a man standing by his vehicle, looking out the way the sun went.
            if dice(i, 4) < 0.45 {
                let p = Vec2::new(along + 3.5 + dice(i, 8) * 2.0, out - 3.0);
                self.still.push((war::Vehicle::still(war::man(false, i)), p, std::f32::consts::FRAC_PI_2 + dice(i, 9) - 0.5));
            }
        }
        // Crews' fires on the near side of their vehicles, men round them.
        for f in 0..5u32 {
            let along = -48.0 + f as f32 * 27.0 + dice(f, 5) * 6.0;
            let out = 8.0 + dice(f, 6) * 3.0;
            let at = Vec2::new(along, out);
            self.fires.push(Plume {
                base: ground(world, self.spot(at)) + Vec3::Y * 0.1,
                spread: 0.25,
                every: 0.12,
                life: 9.0,
                rise: 0.9,
                size: 0.16,
                grow: 0.5,
                colour: [70, 62, 58],
                thick: 0.07,
                heat: 0.0,
                seed: 700 + f * 11,
            });
            let n = 2 + (dice(f, 7) * 3.0) as u32;
            for m in 0..n {
                let a = m as f32 / n as f32 * std::f32::consts::TAU + dice(f, 20 + m);
                let sitting = dice(f, 40 + m) < 0.65;
                let r = if sitting { 1.1 } else { 1.5 };
                let p = at + Vec2::from_angle(a) * r;
                // Facing the fire.
                let face = (at - p).normalize_or(Vec2::X);
                let turn = Vec2::new(face.dot(self.dir), face.dot(across(self.dir))).to_angle();
                self.still.push((war::Vehicle::still(war::man(sitting, f + m)), p, turn));
            }
        }
    }

    fn cam(&self, world: &World, t: f32, length: f32) -> Cam {
        let base = world.height(self.centre.x, self.centre.y);
        let at = |p: Vec2, up: f32| {
            let q = self.spot(p);
            [q.x, base.max(world.height(q.x, q.y)) + up, q.y]
        };
        // A slow walk sideways past the halted column, turning a little ahead at the end as
        // the front lights up.
        let s = t / length;
        let eye = Vec2::new(-46.0 + 34.0 * s, 0.0);
        let look = Vec2::from_angle(-0.25 + 0.6 * ease(0.45 * length, length, t));
        Cam { eye: at(eye, 1.45), at: at(eye + Vec2::new(look.y, look.x) * 100.0, 5.5) }
    }

    fn fill(&self, world: &World, t: f32, _length: f32, out: &mut Things) {
        for (v, p, turn) in &self.still {
            let q = self.spot(*p);
            let d = Vec2::from_angle(*turn).rotate(self.dir);
            let (turn, y) = war::on_ground(world, q, d, 2.5, 1.0);
            v.place(&mut out.carried, turn, Vec3::new(q.x, y, q.y), 0.0);
        }
        let wind = Vec3::new(0.3, 0.0, 0.5);
        for f in &self.fires {
            f.puffs(t, wind, &mut out.puffs);
            // The embers' glow on the ground.
            let flick = 0.75 + 0.25 * (t * 9.0 + f.seed as f32).sin() * (t * 13.0).cos();
            for (n, (up, size)) in [(0.08, 0.24), (0.18, 0.15), (0.28, 0.09)].into_iter().enumerate() {
                let w = 0.8 + 0.2 * (t * (11.0 + n as f32 * 4.0) + f.seed as f32 * 0.3).sin();
                out.puffs.push(Puff {
                    at: f.base + Vec3::Y * up,
                    size: size * w,
                    colour: [40, 14, 3, (220.0 * flick * w) as u8],
                    glow: true,
                });
            }
        }
        // A column still moving, far off beyond the halted one: a thin line of dust.
        let side = across(self.dir);
        for k in 0..30u32 {
            let start = -1500.0 + k as f32 * 60.0;
            let every = 0.4;
            let life = 30.0;
            let now = (t / every).floor() as i32;
            for j in 0..=(life / every) as i32 {
                let i = now - j;
                let born = i as f32 * every;
                let age = t - born;
                if !(0.0..=life).contains(&age) {
                    continue;
                }
                let u = i as u32 ^ (k << 20) ^ 0x55;
                let p = self.centre + side * 2400.0 + self.dir * (start + 6.0 * born) + side * (dice(u, 3) * 10.0);
                let at = ground(world, p) + Vec3::Y * (2.0 + 1.5 * age.sqrt() + 0.15 * age) + Vec3::new(4.0, 0.0, 1.0) * age * 0.3;
                let left = 1.0 - age / life;
                out.puffs.push(Puff {
                    at,
                    size: 6.0 + 3.0 * age.powf(0.7),
                    colour: [196, 132, 96, (0.05 * left.powf(1.5) * (age / 2.0).min(1.0) * 255.0) as u8],
                    glow: false,
                });
            }
        }
        // Late in the shot, the front lights up on the horizon ahead: guns, far off.
        let front = Vec2::from_angle(-0.4).rotate(side);
        for k in 0..60u32 {
            let when = 7.0 + k as f32 * 0.13 + dice(k, 50) * 0.3;
            let age = t - when;
            if !(0.0..0.35).contains(&age) {
                continue;
            }
            let p = self.centre + front * (3500.0 + 2000.0 * dice(k, 51)) + front.perp() * (dice(k, 52) * 3000.0 - 1500.0);
            let f = 1.0 - age / 0.35;
            let g = ground(world, p);
            out.puffs.push(Puff { at: g + Vec3::Y * 12.0, size: 14.0 + 16.0 * f, colour: [130, 92, 52, (f * 240.0) as u8], glow: true });
            // The sky over it lit for a moment.
            out.puffs.push(Puff { at: g + Vec3::Y * 200.0, size: 500.0, colour: [40, 18, 8, (f * f * 80.0) as u8], glow: true });
        }
    }
}

// ---------------------------------------------------------------------------------------------
// November 1942: the road west after El Alamein.

struct Retreat {
    centre: Vec2,
    dir: Vec2,
    /// The wrecks: mesh, where (along the track, off it), facing (radians off the track's
    /// way), and how it lies (roll, pitch, sunk).
    wrecks: Vec<(war::Vehicle, Vec2, f32, Vec3)>,
    plumes: Vec<Plume>,
}

pub fn retreat() -> Box<dyn Scene> {
    shot(Retreat { centre: Vec2::ZERO, dir: Vec2::X, wrecks: Vec::new(), plumes: Vec::new() })
}

impl Retreat {
    fn spot(&self, p: Vec2) -> Vec2 {
        self.centre + self.dir * p.x + across(self.dir) * p.y
    }
}

impl Plan for Retreat {
    fn sun(&self) -> Sun {
        Sun { dir: Vec3::new(0.25, 0.92, 0.3), haze: 9.0e-5, exposure: 0.24, plants: |f| !tree(f) }
    }

    fn place(&mut self, world: &World) {
        let town = world.town().map_or(Vec2::new(crate::sets::borrego::LOOKOUT.0, crate::sets::borrego::LOOKOUT.1), |t| t.centre());
        self.centre = flattest(world, Vec2::new(crate::sets::borrego::LOOKOUT.0 + 2500.0, crate::sets::borrego::LOOKOUT.1 - 2500.0), town);
        eprintln!("retreat: the track runs through {:?}", self.centre);
        // Abandoned where they stopped: out of fuel, shot up from the air, pushed off the track.
        let mut along = -40.0;
        for i in 0..26u32 {
            along += 12.0 + dice(i, 1) * 15.0;
            let off = (dice(i, 2) - 0.5) * 9.0 + if dice(i, 3) < 0.25 { 9.0 } else { 0.0 };
            let turn = (dice(i, 4) - 0.5) * if off.abs() > 6.0 { 2.4 } else { 0.5 };
            let lie = Vec3::new((dice(i, 5) - 0.5) * 0.14, (dice(i, 6) - 0.5) * 0.1, 0.1 + dice(i, 7) * 0.25);
            let kind = dice(i, 8);
            let v = if kind < 0.3 {
                war::Vehicle::panzer(true)
            } else if kind < 0.55 {
                war::Vehicle::halftrack(true)
            } else {
                war::Vehicle::truck(true)
            };
            let p = Vec2::new(along, off);
            if dice(i, 9) < 0.22 {
                self.plumes.push(Plume {
                    base: ground(world, self.spot(p)) + Vec3::Y * 1.6,
                    spread: 1.2,
                    every: 0.2,
                    life: 26.0,
                    rise: 2.8,
                    size: 0.6,
                    grow: 0.9,
                    colour: [84, 78, 72],
                    thick: 0.2 + 0.12 * dice(i, 10),
                    heat: 0.0,
                    seed: 50 + i * 7,
                });
            }
            self.wrecks.push((v, p, turn, lie));
            // What was thrown off: cans and crates.
            for k in 0..3u32 {
                let u = i * 16 + k;
                if dice(u, 11) < 0.5 {
                    continue;
                }
                let mut m = crate::sets::borrego::look::Mesh::default();
                let can = dice(u, 12) < 0.6;
                let h = if can { Vec3::new(0.08, 0.17, 0.24) } else { Vec3::new(0.4, 0.25, 0.3) };
                crate::sets::borrego::mesh::cuboid(&mut m, Vec3::Y * h.y * 0.8, h, glam::Mat3::IDENTITY, if can { [96, 84, 62, 255] } else { [110, 92, 66, 255] });
                let q = p + Vec2::new(dice(u, 13) - 0.5, dice(u, 14) - 0.5) * 9.0;
                self.wrecks.push((war::Vehicle::still(m), q, dice(u, 15) * 6.0, Vec3::new(0.0, 0.0, 0.0)));
            }
        }
    }

    fn cam(&self, world: &World, t: f32, length: f32) -> Cam {
        let base = world.height(self.centre.x, self.centre.y);
        let at = |p: Vec2, up: f32| {
            let q = self.spot(p);
            [q.x, base.max(world.height(q.x, q.y)) + up, q.y]
        };
        // From down beside the first wrecks, up and along the line until it runs out of sight.
        let a = Cam { eye: at(Vec2::new(-10.0, -9.0), 1.4), at: at(Vec2::new(40.0, 2.0), 1.6) };
        let b = Cam { eye: at(Vec2::new(70.0, -24.0), 22.0), at: at(Vec2::new(240.0, 4.0), 0.0) };
        dolly(a, b, t / length)
    }

    fn fill(&self, world: &World, t: f32, _length: f32, out: &mut Things) {
        for (v, p, turn, lie) in &self.wrecks {
            let q = self.spot(*p);
            let d = Vec2::from_angle(*turn).rotate(self.dir);
            let (rot, y) = war::on_ground(world, q, d, 2.0, 1.0);
            let sag = glam::Quat::from_rotation_z(lie.x) * glam::Quat::from_rotation_x(lie.y);
            v.place(&mut out.carried, rot * sag, Vec3::new(q.x, y - lie.z, q.y), 0.0);
        }
        let side = across(self.dir);
        let w = self.dir * 1.6 + side * 1.0;
        let wind = Vec3::new(w.x, 0.0, w.y);
        for p in &self.plumes {
            p.puffs(t, wind, &mut out.puffs);
        }
    }
}
