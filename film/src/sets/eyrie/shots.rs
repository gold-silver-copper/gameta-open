//! The two shots: a [`Show`] drives eyrie's renderer from a [`Script`], a
//! pure function of the time that fills a [`Shot`] (so any frame can be
//! drawn at any moment).

use crate::sets::eyrie::air::{self, Kind, Pose, Sun, pose, spline};
use eyrie::Cam;
use eyrie::gfx::{COVER, Gfx, HEAP, Land, Lighting, Shot, Vert};
use eyrie::world::{HALF, World};
use glam::{Vec3 as V3, vec3 as v3};
use gpu::Gpu;
use seed::Rng;
use std::sync::Arc;
use std::thread::JoinHandle;

pub trait Script {
    /// The world's seed and season, and the sun to bake its shadows by.
    fn world(&self) -> (u64, usize, V3);
    fn frame(&self, shot: &mut Shot, t: f32, length: f32);
    /// Chalk downland instead of mountains behind the shore.
    fn downs(&self) -> bool {
        false
    }
}

pub struct Show<S: Script> {
    script: S,
    gfx: Option<Gfx>,
    land: Option<Arc<Land>>,
    job: Option<JoinHandle<Option<Land>>>,
    shot: Shot,
}

impl<S: Script> Show<S> {
    pub fn new(script: S) -> Show<S> {
        Show { script, gfx: None, land: None, job: None, shot: Shot::default() }
    }
}

impl<S: Script + Send> crate::stage::Scene for Show<S> {
    fn open(&mut self, gpu: &Gpu, format: gpu::wgpu::TextureFormat, _size: [u32; 2]) -> Result<(), String> {
        self.gfx = Some(Gfx::offscreen(gpu.clone(), format)?);
        let (seed, season, sun) = self.script.world();
        let downs = self.script.downs();
        self.job = Some(
            std::thread::Builder::new()
                .name("eyrie land".into())
                .spawn(move || {
                    let mut w = World::shaped(seed, season, downs);
                    w.sun = sun;
                    Land::bake_with_sun(&w, sun)
                })
                .map_err(|e| e.to_string())?,
        );
        Ok(())
    }

    fn ready(&mut self, _gpu: &Gpu, _target: &gpu::wgpu::TextureView, _size: [u32; 2]) -> Result<bool, String> {
        if let Some(job) = self.job.take() {
            if !job.is_finished() {
                self.job = Some(job);
                return Ok(false);
            }
            let land = job.join().map_err(|_| "the land's bake failed".to_string())?;
            self.land = land.map(Arc::new);
        }
        Ok(true)
    }

    fn draw(&mut self, _gpu: &Gpu, target: &gpu::wgpu::TextureView, size: [u32; 2], t: f32, length: f32) -> Result<(), String> {
        let Some(gfx) = &mut self.gfx else { return Ok(()) };
        let shot = &mut self.shot;
        shot.clear();
        shot.unshadowed_tris = true;
        shot.t = t;
        shot.land = self.land.clone();
        self.script.frame(shot, t, length);
        gfx.draw(target, size, shot, &gpu::Paint::default())
    }
}

pub(crate) fn lin(c: u32) -> [f32; 3] {
    let f = |v: u32| ((v & 255) as f32 / 255.0).powf(2.2);
    [f(c >> 16), f(c >> 8), f(c)]
}

pub(crate) fn lerp(a: V3, b: V3, k: f32) -> V3 {
    a + (b - a) * k
}

pub(crate) fn ease(a: f32, b: f32, t: f32) -> f32 {
    crate::stage::ease(a, b, t)
}

pub(crate) fn look(pos: V3, at: V3, up: V3, fov: f32) -> Cam {
    Cam::from_axes(pos, at - pos, up, fov)
}

/// A cumulus heap: twelve puffs over a flat base, towering `height`.
pub(crate) fn heap(rng: &mut Rng, x: f32, z: f32, base: f32, width: f32, height: f32) -> Vec<[f32; 4]> {
    let mut puffs = Vec::with_capacity(12);
    for k in 0..4 {
        let a = k as f32 * 1.57 + rng.range(-0.4, 0.4);
        let r = width * rng.range(0.42, 0.55);
        let d = width * rng.range(0.25, 0.45);
        puffs.push([x + a.cos() * d, base + r * 0.5, z + a.sin() * d, r]);
    }
    let lean = rng.range(-1.0, 1.0);
    for k in 0..8 {
        let f = (k + 1) as f32 / 8.0;
        let r = width * (0.52 - 0.26 * f) * rng.range(0.8, 1.1);
        let a = rng.range(0.0, std::f32::consts::TAU);
        let d = width * 0.22 * rng.range(0.0, 1.0);
        puffs.push([x + a.cos() * d + lean * f * width * 0.3, base + height * f * 0.85 + r * 0.3, z + a.sin() * d, r]);
    }
    puffs
}

/// Puts heaps into the shot, and their shadows on the cover map.
pub(crate) fn clouds(shot: &mut Shot, heaps: &[Vec<[f32; 4]>]) {
    shot.cover.resize(COVER * COVER, 0);
    let texel = 2.0 * HALF / COVER as f32;
    for h in heaps {
        let n = h.len().max(1) as f32;
        let mid = h.iter().fold(v3(0.0, 0.0, 0.0), |a, p| a + v3(p[0], p[1], p[2])) * (1.0 / n);
        let reach = h.iter().map(|p| (v3(p[0], p[1], p[2]) - mid).length() + p[3] * 1.2).fold(0.0, f32::max);
        shot.puffs.push([mid.x, mid.y, mid.z, reach]);
        for k in 0..HEAP - 1 {
            shot.puffs.push(h.get(k).copied().unwrap_or([0.0; 4]));
        }
        for p in h {
            let r = p[3] * 1.1;
            let (gx, gz) = ((p[0] + HALF) / texel, (p[2] + HALF) / texel);
            let reach = (r / texel).ceil() as i32 + 1;
            for j in -reach..=reach {
                for i in -reach..=reach {
                    let (x, z) = (gx as i32 + i, gz as i32 + j);
                    if x < 0 || z < 0 || x >= COVER as i32 || z >= COVER as i32 {
                        continue;
                    }
                    let (dx, dz) = (x as f32 + 0.5 - gx, z as f32 + 0.5 - gz);
                    let d = (dx * dx + dz * dz).sqrt() * texel / r;
                    let k = ((1.0 - d) * 2.0).clamp(0.0, 1.0);
                    if let Some(t) = shot.cover.get_mut(z as usize * COVER + x as usize) {
                        *t = (*t).max((k * 255.0) as u8);
                    }
                }
            }
        }
    }
}

pub(crate) fn glow(shot: &mut Shot, a: V3, b: V3, c: [f32; 3]) {
    shot.glow.push(Vert::new(a, (c[0], c[1], c[2]), 1.0));
    shot.glow.push(Vert::new(b, (c[0], c[1], c[2]), 1.0));
}

pub(crate) fn sprite(shot: &mut Shot, p: V3, size: f32, c: [f32; 3], a: f32) {
    if a > 0.003 {
        shot.sprites.push([p.x, p.y, p.z, size, c[0], c[1], c[2], a]);
    }
}

pub(crate) fn hash(k: u32) -> f32 {
    let mut x = k.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Tracer from `path`'s guns while `from <= tau < to`, seen at `t`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tracer(shot: &mut Shot, path: &dyn Fn(f32) -> V3, guns: &[V3], from: f32, to: f32, t: f32, speed: f32, aim: Option<&dyn Fn(f32) -> V3>, seed: u32) {
    let every = 0.045;
    let first = ((t - 1.1).max(from) / every).ceil() as i32;
    let last = (t.min(to) / every).floor() as i32;
    for k in first..=last {
        let tk = k as f32 * every;
        let age = t - tk;
        if !(0.0..1.1).contains(&age) {
            continue;
        }
        let p = pose(path, tk);
        let gun = guns.get(k.unsigned_abs() as usize % guns.len().max(1)).copied().unwrap_or(v3(0.0, 0.0, 0.0));
        let start = p.at(gun);
        let jit = v3(hash(seed ^ k as u32) - 0.5, hash(seed ^ (k as u32) << 3) - 0.5, hash(seed ^ (k as u32) << 7) - 0.5) * 0.02;
        let dir = match aim {
            Some(f) => (f(tk) - start).normalize_or_zero(),
            None => p.fwd,
        };
        let dir = (dir + jit).normalize_or_zero();
        let v = p.vel + dir * speed;
        let at = start + v * age + v3(0.0, -4.9 * age * age, 0.0);
        let tail = at - v.normalize_or_zero() * 16.0;
        let fade = (1.0 - age / 1.1).max(0.0);
        glow(shot, tail, at, [420.0 * fade, 150.0 * fade, 35.0 * fade]);
    }
}

// ---------------------------------------------------------------------------
// The Battle of Britain.

pub struct Britain {
    spit: Kind,
    hurri: Kind,
    heinkel: Kind,
    heaps: Vec<Vec<[f32; 4]>>,
    sun: Sun,
    light: Lighting,
}

const SUN_BOB: [f32; 3] = [-0.42, 0.6, 0.68];

fn sun_bob() -> V3 {
    v3(SUN_BOB[0], SUN_BOB[1], SUN_BOB[2]).normalize_or_zero()
}

/// The bombers' formation: vics of vics, 18 aircraft, flying north.
const VICS: [(f32, f32, f32); 6] = [(0.0, 0.0, 0.0), (-75.0, -8.0, 55.0), (75.0, 8.0, 55.0), (-150.0, -15.0, 110.0), (150.0, 14.0, 110.0), (0.0, -22.0, 130.0)];
const IN_VIC: [(f32, f32, f32); 3] = [(0.0, 0.0, 0.0), (-28.0, -2.0, 20.0), (28.0, 2.0, 20.0)];
/// The bomber that is hit, and when.
const HIT: usize = 4;
const HIT_T: f32 = 5.6;

fn bomber_bob(i: usize, t: f32) -> V3 {
    let g = VICS.get(i / 3).copied().unwrap_or((0.0, 0.0, 0.0));
    let v = IN_VIC.get(i % 3).copied().unwrap_or((0.0, 0.0, 0.0));
    let f = i as f32;
    let mut p = v3(g.0 + v.0 + (t * 0.35 + f).sin() * 3.0, 3000.0 + g.1 + v.1 + (t * 0.5 + f * 2.0).sin() * 1.5, 2600.0 - 88.0 * t + g.2 + v.2);
    if i == HIT {
        let s = (t - HIT_T).max(0.0);
        p = p + v3(s * s * 2.0, -s * s * 3.0, s * s * 1.2);
    }
    p
}

const SPIT_LEAD: [[f32; 3]; 10] = [
    [-560.0, 3640.0, 3850.0],
    [-450.0, 3500.0, 3400.0],
    [-320.0, 3330.0, 2950.0],
    [-170.0, 3150.0, 2500.0],
    [-20.0, 2990.0, 2050.0],
    [150.0, 2820.0, 1620.0],
    [420.0, 2730.0, 1400.0],
    [680.0, 2850.0, 1480.0],
    [780.0, 3060.0, 1780.0],
    [720.0, 3270.0, 2100.0],
];
/// Each Spitfire: offset, lag.
const SPITS: [(f32, f32, f32, f32); 6] = [(0.0, 0.0, 0.0, 0.0), (38.0, 6.0, 30.0, 0.3), (-40.0, 9.0, 42.0, 0.55), (-160.0, 70.0, 140.0, 1.3), (-125.0, 76.0, 170.0, 1.55), (-200.0, 80.0, 180.0, 1.75)];

const HURRI_LEAD: [[f32; 3]; 10] = [
    [70.0, 3062.0, 400.0],
    [65.0, 3058.0, 700.0],
    [60.0, 3054.0, 1000.0],
    [55.0, 3050.0, 1300.0],
    [50.0, 3047.0, 1600.0],
    [40.0, 3044.0, 1900.0],
    [-60.0, 2950.0, 2190.0],
    [-280.0, 2760.0, 2370.0],
    [-540.0, 2600.0, 2380.0],
    [-760.0, 2520.0, 2230.0],
];
const HURRIS: [(f32, f32, f32, f32); 4] = [(0.0, 0.0, 0.0, 0.0), (42.0, 8.0, -25.0, 0.15), (-44.0, 14.0, -28.0, 0.25), (95.0, 18.0, -50.0, 0.4)];

fn path(lead: &[[f32; 3]; 10], off: (f32, f32, f32, f32), t: f32) -> V3 {
    let pts: Vec<V3> = lead.iter().map(|p| v3(p[0], p[1], p[2])).collect();
    spline(&pts, -2.0, 2.0, t - off.3) + v3(off.0, off.1, off.2)
}

impl Britain {
    pub fn new() -> Britain {
        let mut rng = Rng::new(1940);
        let base = 1250.0;
        let mut heaps = vec![
            heap(&mut rng, -2100.0, 1500.0, base, 720.0, 2700.0),
            heap(&mut rng, 1450.0, 2700.0, base, 650.0, 2300.0),
            heap(&mut rng, -700.0, -500.0, base, 560.0, 2100.0),
            heap(&mut rng, 900.0, 600.0, base, 480.0, 1500.0),
            heap(&mut rng, -2300.0, 3300.0, base, 600.0, 1800.0),
        ];
        while heaps.len() < 70 {
            let (x, z) = (rng.range(-11000.0, 11000.0), rng.range(-9000.0, 11000.0));
            if x.abs() < 1700.0 && (200.0..4600.0).contains(&z) {
                continue;
            }
            let w = rng.range(280.0, 680.0);
            let h = w * rng.range(0.6, 3.2);
            heaps.push(heap(&mut rng, x, z, base, w, h));
        }
        let s = sun_bob();
        let sun_col = [1.95, 1.82, 1.62];
        let ambient = [0.3, 0.37, 0.48];
        let light = Lighting {
            sun: [s.x, s.y, s.z],
            day: 1.0,
            sun_col,
            ambient,
            haze: lin(0xB4C6DC),
            zenith: lin(0x2456A8),
            horizon: lin(0xC2D6EC),
            sea_deep: lin(0x0A3050),
            sea_shallow: lin(0x2A8A90),
            rock: lin(0x847A6C),
            sand: lin(0xE2D2A8),
            snow: 0.0,
        };
        Britain {
            spit: air::spitfire(),
            hurri: air::hurricane(),
            heinkel: air::heinkel(),
            heaps,
            sun: Sun { dir: s, col: sun_col, sky: [0.36, 0.44, 0.58], ground: [0.16, 0.2, 0.2] },
            light,
        }
    }
}

impl Script for Britain {
    fn world(&self) -> (u64, usize, V3) {
        (19400915, 1, sun_bob())
    }

    fn frame(&self, shot: &mut Shot, t: f32, _length: f32) {
        shot.light = self.light;
        shot.cloud_base = 1250.0;
        shot.wind = [3.0, -2.0];
        shot.season = 1;
        shot.vignette = 0.3;
        clouds(shot, &self.heaps);

        let lead = |t: f32| path(&SPIT_LEAD, (0.0, 0.0, 0.0, 0.0), t);
        let lp = pose(&lead, t);
        // The camera: over the lead Spitfire's shoulder as it dives into
        // the bombers, then pulling back to the whole melee.
        let chase_pos = lp.pos - lp.fwd * 28.0 + v3(0.0, 7.0, 0.0) + lp.right * 9.0;
        let toward = (bomber_bob(7, t) - lp.pos).normalize_or_zero();
        let chase_at = lp.pos + (lp.fwd * 0.7 + toward * 0.3).normalize_or_zero() * 120.0;
        let chase_up = lerp(v3(0.0, 1.0, 0.0), lp.up, 0.3).normalize_or_zero();
        let mid = bomber_bob(0, t) + v3(120.0, -70.0, 40.0);
        let a = 2.25 + t * 0.045;
        let r = 700.0;
        let wide_pos = mid + v3(a.cos() * r, 110.0, a.sin() * r);
        let k = ease(6.5, 11.5, t);
        let pos = lerp(chase_pos, wide_pos, k);
        let at = lerp(chase_at, mid, k);
        let up = lerp(chase_up, v3(0.0, 1.0, 0.0), k).normalize_or_zero();
        let cam = look(pos, at, up, 58.0 - 10.0 * k);
        let eye = cam.pos;
        shot.cam = Some(cam);
        shot.focus = [lp.pos.x * (1.0 - k) + mid.x * k, lp.pos.y * (1.0 - k) + mid.y * k, lp.pos.z * (1.0 - k) + mid.z * k];

        for i in 0..18 {
            let p = pose(&|t| bomber_bob(i, t), t);
            air::draw(shot, &self.heinkel, &p, &self.sun, eye, t, 1.0 + i as f32 * 0.01);
        }
        for (i, off) in SPITS.iter().enumerate() {
            let f = |t: f32| path(&SPIT_LEAD, *off, t);
            let p = pose(&f, t);
            air::draw(shot, &self.spit, &p, &self.sun, eye, t, 1.1);
            vapour(shot, &f, self.spit.span, t);
            tracer(shot, &f, &self.spit.guns, 3.3 + off.3, 4.9 + off.3, t, 740.0, None, i as u32 * 77);
        }
        for (i, off) in HURRIS.iter().enumerate() {
            let f = |t: f32| path(&HURRI_LEAD, *off, t);
            let p = pose(&f, t);
            air::draw(shot, &self.hurri, &p, &self.sun, eye, t, 1.0);
            vapour(shot, &f, self.hurri.span, t);
            tracer(shot, &f, &self.hurri.guns, 6.0 + off.3, 7.6 + off.3, t, 740.0, None, 900 + i as u32 * 31);
        }
        // Return fire from the bombers' gunners at the diving fighters.
        for (i, (b, s)) in [(9usize, 0usize), (12, 1), (6, 2), (3, 0), (13, 3)].into_iter().enumerate() {
            let bp = |t: f32| bomber_bob(b, t);
            let off = SPITS.get(s).copied().unwrap_or((0.0, 0.0, 0.0, 0.0));
            let target = move |t: f32| path(&SPIT_LEAD, off, t + 0.3);
            tracer(shot, &bp, &self.heinkel.guns, 2.6 + i as f32 * 0.4, 6.8, t, 600.0, Some(&target), 4000 + i as u32 * 13);
        }
        // The hit Heinkel: strikes flashing on it, then fire and smoke from
        // its engine as it falls out of the formation.
        let hb = |t: f32| bomber_bob(HIT, t);
        let hp = pose(&hb, t);
        for k in 0..60 {
            let tk = 4.5 + k as f32 * 0.03;
            let age = t - tk;
            if (0.0..0.08).contains(&age) {
                let l = v3((hash(k) - 0.5) * 16.0, (hash(k + 99) - 0.5) * 1.5, (hash(k + 7) - 0.5) * 10.0);
                sprite(shot, hp.at(l), 1.6, [30.0, 22.0, 10.0], 1.0);
            }
        }
        if t > HIT_T - 0.4 {
            let engine = v3(-3.9, 0.2, 1.4);
            let n = 260;
            for k in 0..n {
                let tk = HIT_T - 0.4 + k as f32 * 0.03;
                let age = t - tk;
                if age < 0.0 {
                    break;
                }
                let p = pose(&hb, tk);
                let wobble = v3(hash(k) - 0.5, hash(k + 5) - 0.5, hash(k + 9) - 0.5) * (2.0 + age * 2.5);
                let at = p.at(engine) + v3(3.0, 1.2, -2.0) * age + wobble;
                let size = 2.5 + age * 5.5;
                let fade = (1.0 - age / 7.8).max(0.0);
                if age < 0.35 {
                    let f = 1.0 - age / 0.35;
                    sprite(shot, at, 1.4 + age * 3.0, [9.0 * f + 0.3, 3.4 * f + 0.1, 0.8 * f], 0.9);
                } else {
                    sprite(shot, at, size, [0.035, 0.032, 0.03], 0.42 * fade * fade);
                }
            }
            let flick = 0.8 + 0.2 * (t * 41.0).sin();
            sprite(shot, hp.at(engine), 2.4 * flick, [14.0, 5.5, 1.2], 1.0);
        }
        // Contrails of a fight far above, curling over the sky.
        for c in 0..5u32 {
            let cx = -3000.0 + hash(c) * 6000.0;
            let cz = -1500.0 + hash(c + 10) * 5000.0;
            let r = 900.0 + hash(c + 20) * 900.0;
            let w = (0.05 + hash(c + 30) * 0.05) * if c % 2 == 0 { 1.0 } else { -1.0 };
            let ph = hash(c + 40) * std::f32::consts::TAU;
            let y = 7600.0 + hash(c + 50) * 900.0;
            for k in 0..140 {
                let age = k as f32 * 0.3;
                let tau = t - age + 40.0;
                let a = ph + w * tau;
                let p = v3(cx + a.cos() * r + tau * 8.0, y + (tau * 0.2).sin() * 150.0, cz + a.sin() * r * 0.7);
                let fade = (1.0 - age / 42.0).max(0.0) * ease(0.0, 1.5, age);
                sprite(shot, p, 9.0 + age * 1.4, [0.82, 0.84, 0.88], 0.55 * fade);
            }
        }
    }
}

/// Wingtip vapour where `path` pulls hard.
fn vapour(shot: &mut Shot, path: &dyn Fn(f32) -> V3, span: f32, t: f32) {
    let steps = 14;
    let mut prev: Option<(V3, V3)> = None;
    for k in (0..=steps).rev() {
        let age = k as f32 * 0.05;
        let p: Pose = pose(path, t - age);
        let s = ((p.load - 2.3) / 2.5).clamp(0.0, 1.0) * (1.0 - age / 0.75);
        let tips = (p.at(v3(-span * 0.5, 0.0, -0.4)), p.at(v3(span * 0.5, 0.0, -0.4)));
        if let Some((l, r)) = prev
            && s > 0.01
        {
            let c = [220.0 * s, 225.0 * s, 235.0 * s];
            glow(shot, l, tips.0, c);
            glow(shot, r, tips.1, c);
        }
        prev = Some(tips);
    }
}

// ---------------------------------------------------------------------------
// The bomber stream.

pub struct Stream {
    olive: Kind,
    silver: Kind,
    heaps: Vec<Vec<[f32; 4]>>,
    bursts: Vec<(f32, V3)>,
    sun: Sun,
    light: Lighting,
}

const ALT: f32 = 5600.0;
const SPEED: f32 = 92.0;
const BOXES: usize = 4;

fn sun_dawn() -> V3 {
    v3(0.62, 0.07, -0.78).normalize_or_zero()
}

/// Squadrons of a combat box (back, up, left), and the vics in each.
const SQUADRONS: [(f32, f32, f32); 3] = [(0.0, 0.0, 0.0), (-70.0, 48.0, -110.0), (-130.0, -46.0, 110.0)];
const SHIPS: [(f32, f32, f32); 6] = [(0.0, 0.0, 0.0), (-28.0, -4.0, 40.0), (-28.0, 4.0, -40.0), (-62.0, -14.0, 0.0), (-90.0, -18.0, 40.0), (-90.0, -10.0, -40.0)];

fn ship(i: usize, t: f32) -> V3 {
    let b = i / 18;
    let s = SQUADRONS.get((i / 6) % 3).copied().unwrap_or((0.0, 0.0, 0.0));
    let v = SHIPS.get(i % 6).copied().unwrap_or((0.0, 0.0, 0.0));
    let f = i as f32;
    let x = -720.0 * b as f32 + s.0 + v.0 + SPEED * t;
    let z = (b as f32 * 1.3).sin() * 50.0 + s.2 + v.2 + (t * 0.3 + f).sin() * 2.5;
    v3(x, ALT + s.1 + v.1 + (t * 0.45 + f * 1.7).sin() * 1.8 - b as f32 * 35.0, z)
}

impl Stream {
    pub fn new() -> Stream {
        let mut rng = Rng::new(1944);
        let heaps = Vec::new();
        let mut bursts = Vec::new();
        for k in 0..170 {
            let tb = rng.range(-6.0, 16.0);
            let near = k % 3 == 0;
            let cam = camera_stream(tb.clamp(0.0, 16.0)).0;
            let p = if near {
                cam + v3(rng.range(200.0, 900.0), rng.range(-100.0, 140.0), rng.range(-420.0, -60.0))
            } else {
                v3(SPEED * tb + rng.range(-2600.0, 900.0), ALT + rng.range(-200.0, 160.0), rng.range(-450.0, 450.0))
            };
            bursts.push((tb, p));
        }
        let s = sun_dawn();
        let sun_col = [2.3, 1.2, 0.55];
        let ambient = [0.15, 0.17, 0.27];
        let light = Lighting {
            sun: [s.x, s.y, s.z],
            day: 0.9,
            sun_col,
            ambient,
            haze: lin(0x8A7A8C),
            zenith: lin(0x16285E),
            horizon: lin(0xE8A070),
            sea_deep: lin(0x10202E),
            sea_shallow: lin(0x2A4A58),
            rock: lin(0x6E665E),
            sand: lin(0xA89880),
            snow: 0.0,
        };
        Stream {
            olive: air::fortress(false),
            silver: air::fortress(true),
            heaps,
            bursts,
            sun: Sun { dir: s, col: [sun_col[0] * 0.9, sun_col[1] * 0.9, sun_col[2] * 0.9], sky: [0.2, 0.22, 0.36], ground: [0.34, 0.3, 0.34] },
            light,
        }
    }
}

/// The camera running back to front along the stream's flank.
fn camera_stream(t: f32) -> (V3, V3) {
    let k = t / 16.0;
    let rel = -1150.0 + 1000.0 * (k * 0.8 + 0.2 * k * k);
    let pos = v3(SPEED * t + rel, ALT - 30.0 + 50.0 * k * k, 182.0 + 30.0 * k);
    let at = v3(pos.x + 300.0, ALT - 15.0, 40.0);
    (pos, at)
}

impl Script for Stream {
    fn world(&self) -> (u64, usize, V3) {
        (19440306, 2, sun_dawn())
    }

    fn frame(&self, shot: &mut Shot, t: f32, _length: f32) {
        shot.light = self.light;
        shot.cloud_base = 1800.0;
        shot.wind = [6.0, 1.0];
        shot.season = 2;
        shot.vignette = 0.35;
        shot.exposure = 0.85;
        shot.deck = [2600.0, 170.0, 0.9, t * 6.0];
        clouds(shot, &self.heaps);
        let (pos, at) = camera_stream(t);
        let cam = look(pos, at, v3(0.04, 1.0, 0.0), 54.0);
        let eye = cam.pos;
        shot.cam = Some(cam);
        shot.focus = [at.x, at.y, at.z];
        let wind = v3(4.0, 0.0, 1.5);
        for i in 0..BOXES * 18 {
            let f = |t: f32| ship(i, t);
            let p = pose(&f, t);
            if (p.pos - eye).length() > 9000.0 {
                continue;
            }
            let kind = if hash(i as u32 * 3 + 1) < 0.25 { &self.silver } else { &self.olive };
            air::draw(shot, kind, &p, &self.sun, eye, t, 0.9 + hash(i as u32) * 0.2);
            // Four contrails, forming a little behind each engine.
            for (e, hub) in kind.props.iter().enumerate() {
                for k in 1..44 {
                    let age = k as f32 * 0.28;
                    let q = pose(&f, t - age);
                    let c = q.at(*hub) + wind * age + v3(0.0, -0.3 * age, 0.0);
                    let wob = v3(hash((i * 97 + e * 13 + k) as u32) - 0.5, hash((i * 31 + e * 7 + k) as u32) - 0.5, 0.0) * (age * 0.6);
                    let a = 0.85 * ease(0.2, 1.2, age) * (1.0 - age / 12.5);
                    sprite(shot, c + wob, 1.8 + age * 1.5, [1.0, 0.95, 0.95], a);
                }
            }
        }
        // Flak: a flash, then a dark puff that blooms and drifts.
        for (n, &(tb, p)) in self.bursts.iter().enumerate() {
            let age = t - tb;
            if !(0.0..10.0).contains(&age) {
                continue;
            }
            let n = n as u32 * 11;
            let grow = 1.0 - (-age * 1.8).exp();
            let drift = wind * age + v3(0.0, 0.6 * age, 0.0);
            let fade = (1.0 - age / 10.0).powf(1.4);
            for j in 0..6u32 {
                let o = v3(hash(n + j) - 0.5, hash(n + j + 40) - 0.5, hash(n + j + 80) - 0.5) * (14.0 * grow + 1.0);
                sprite(shot, p + drift + o, 3.0 + 11.0 * grow, [0.028, 0.025, 0.024], 0.9 * fade);
            }
            if age < 0.22 {
                let f = 1.0 - age / 0.22;
                sprite(shot, p, 6.0 + 12.0 * age, [40.0 * f, 18.0 * f, 5.0 * f], 1.0);
                for j in 0..8u32 {
                    let d = v3(hash(n + j + 200) - 0.5, hash(n + j + 300) - 0.5, hash(n + j + 400) - 0.5).normalize_or_zero();
                    glow(shot, p, p + d * (8.0 + 60.0 * age), [3000.0 * f, 1400.0 * f, 400.0 * f]);
                }
            }
        }
    }
}
