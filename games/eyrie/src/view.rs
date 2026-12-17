//! Turns a [`Scene`] into a GPU [`Shot`]: the light and the land baked for
//! the GPU, the birds as lit triangles from their own flight state, the
//! murmuration as soft dots, the cumulus as puffs, and the effects (rings,
//! the air itself when asked, thermal motes, wingtip vapour, the stoop's
//! speed) as lines. `gfx` draws it.

use crate::birdmesh::{draw_bird, draw_item};
use crate::colour::mix;
use crate::gfx::{COVER, HEAP, Land, Lighting, Shot, linear, rgb};
use crate::raster::Eye;
use crate::scene::Scene;
use crate::sky::Sky;
use crate::world::{HALF, World};
use glam::{Vec3, vec3};
use seed::Rng;
use std::sync::Arc;

const COMPANIONS: usize = 6;
const STREAKS: usize = 90;
/// Drawn span of a starling (real 0.39 m), widened so a distant flock reads.
const STARLING_SPAN: f32 = 0.55;

/// A land being baked on a worker thread.
type Baking = std::thread::JoinHandle<Option<Land>>;

pub struct View {
    pub sky: Sky,
    /// What the GPU draws next.
    pub shot: Shot,
    /// Lands baked lately (the menu's and the sortie's), newest last.
    lands: Vec<Arc<Land>>,
    offsets: Vec<Vec3>,
    streaks: Vec<Vec3>,
    /// Recent wingtip positions and how hard each was pulling (vapour).
    tips: Vec<(Vec3, Vec3, f32, f32)>,
    rng: Rng,
    last_t: f32,
    last_focus: Option<Vec3>,
    vel: Vec3,
    /// Overall brightness of the next frame (the intro fades in).
    pub exposure: f32,
    /// Spray and dust the player's wings throw up skimming low:
    /// position, velocity, age, and whether it is sea spray.
    splash: Vec<(Vec3, Vec3, f32, bool)>,
    /// Whether lands are baked at all (there is a GPU to draw them).
    pub bake: bool,
    /// A land being baked, and for which world.
    pending: Option<((u64, usize), Baking)>,
}

impl View {
    pub fn new(seed: u64) -> View {
        let mut rng = Rng::new(seed ^ 0x0FF5);
        let offsets = (0..64)
            .map(|_| {
                let u = vec3(
                    rng.range(-1.0, 1.0),
                    rng.range(-1.0, 1.0),
                    rng.range(-1.0, 1.0),
                );
                vec3(u.x * 1.6, u.y * 2.4, u.z * 0.9)
            })
            .collect();
        View {
            sky: Sky::new(),
            shot: Shot::default(),
            lands: Vec::new(),
            offsets,
            streaks: Vec::new(),
            tips: Vec::new(),
            rng,
            last_t: 0.0,
            last_focus: None,
            vel: vec3(0.0, 0.0, 0.0),
            exposure: 1.0,
            splash: Vec::new(),
            bake: false,
            pending: None,
        }
    }

    /// The land of `world`, baked once and kept while it is in use.
    /// The land of `world` for the GPU, or `None` while it is baked on a
    /// worker thread (from its seed and season, which is all the land
    /// depends on): never another world's land, which would show hills
    /// that are not there. One bake runs at a time; a world asked for
    /// meanwhile is baked next. Nothing is baked without a GPU (`bake`
    /// false: the headless runner).
    fn land(&mut self, world: &World) -> Option<Arc<Land>> {
        if !self.bake {
            return None;
        }
        let key = (world.seed, world.season);
        if let Some((k, job)) = self.pending.take() {
            if job.is_finished() {
                if let Ok(Some(l)) = job.join() {
                    self.keep(l);
                }
            } else {
                self.pending = Some((k, job));
            }
        }
        if let Some(l) = self.lands.iter().find(|l| l.key == key) {
            return Some(l.clone());
        }
        if self.pending.is_none() {
            let (seed, season) = key;
            match std::thread::Builder::new()
                .name("eyrie land".into())
                .spawn(move || Land::bake(&World::new(seed, season)))
            {
                Ok(job) => self.pending = Some((key, job)),
                Err(_) => {
                    if let Some(l) = Land::bake(world) {
                        self.keep(l);
                    }
                    return self.lands.last().cloned();
                }
            }
        }
        None
    }

    fn keep(&mut self, land: Land) {
        self.lands.push(Arc::new(land));
        if self.lands.len() > 2 {
            self.lands.remove(0);
        }
    }

    /// Bakes `world`'s land now (tests that draw a frame).
    #[cfg(test)]
    pub fn bake_now(&mut self, world: &World) {
        self.bake = true;
        if let Some(l) = Land::bake(world) {
            self.keep(l);
        }
    }

    /// Describes `scene`, seen on a `w` x `h` window, for the GPU.
    pub fn render(&mut self, w: usize, h: usize, scene: &Scene) {
        let world = scene.world;
        let eye = Eye::new(&scene.cam, w, h);
        self.sky.prepare(world, scene.dusk);
        let dt = (scene.t - self.last_t).clamp(0.0, 0.1);
        self.last_t = scene.t;
        if let Some(f) = self.last_focus
            && dt > 0.0
        {
            let v = (scene.focus - f) * (1.0 / dt);
            if v.length() < 200.0 {
                self.vel = self.vel + (v - self.vel) * (1.0 - (-dt * 10.0).exp());
            }
        }
        self.last_focus = Some(scene.focus);

        let land = self.land(world);
        let l = self.sky.light;
        let p = &world.palette;
        let mut shot = std::mem::take(&mut self.shot);
        shot.clear();
        shot.cam = Some(scene.cam);
        shot.t = scene.t;
        shot.exposure = self.exposure;
        self.exposure = 1.0;
        shot.light = Lighting {
            sun: [l.sun.x, l.sun.y, l.sun.z],
            day: l.day,
            sun_col: [l.sun_color.0, l.sun_color.1, l.sun_color.2].map(|v| v * 1.6),
            ambient: [l.ambient.0, l.ambient.1, l.ambient.2],
            haze: linear(l.haze),
            zenith: linear(rgb(l.zenith)),
            horizon: linear(rgb(l.horizon)),
            sea_deep: linear(rgb(p.sea_deep)),
            sea_shallow: linear(rgb(p.sea_shallow)),
            rock: linear(rgb(p.rock)),
            sand: linear(rgb(p.sand)),
            snow: p.snow.min(1.0),
        };
        shot.land = land;
        shot.focus = [scene.focus.x, scene.focus.y, scene.focus.z];
        shot.wind = [world.wind.x, world.wind.z];
        shot.season = world.season;
        // Mist in the hollows: most in autumn and at dusk.
        let season_mist = [0.45, 0.15, 0.9, 0.55];
        shot.mist =
            (season_mist.get(world.season).copied().unwrap_or(0.3) + scene.dusk * 0.6).min(1.0);
        let agl = scene.cam.pos.y - world.surface(scene.cam.pos.x, scene.cam.pos.z);
        shot.grass = (1.0 - (agl - 40.0) / 80.0).clamp(0.0, 1.0);
        shot.cloud_base = crate::world::CLOUD_BASE;
        shot.cover.resize(COVER * COVER, 0);
        let texel = 2.0 * HALF / COVER as f32;
        for c in &self.sky.clouds {
            let n = c.puffs.len().max(1) as f32;
            let mid = c.puffs.iter().fold(vec3(0.0, 0.0, 0.0), |a, p| a + p.c) * (1.0 / n);
            let reach = c
                .puffs
                .iter()
                .map(|p| (p.c - mid).length() + p.r * 1.2)
                .fold(0.0, f32::max);
            shot.puffs.push([mid.x, mid.y, mid.z, reach]);
            for k in 0..HEAP - 1 {
                let p = c.puffs.get(k);
                shot.puffs
                    .push(p.map_or([0.0; 4], |p| [p.c.x, p.c.y, p.c.z, p.r]));
            }
            for puff in &c.puffs {
                // Its shadow: a soft disc on the cover map.
                let r = puff.r * 1.1;
                let (gx, gz) = ((puff.c.x + HALF) / texel, (puff.c.z + HALF) / texel);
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
        for d in scene.birds {
            draw_bird(&mut shot, &eye, &l, d.bird, d.pos, d.mark, d.carrying);
        }
        for it in scene.loose {
            draw_item(&mut shot, &l, it.pos, it.vel, it.fish);
        }
        self.feathers(&mut shot, &eye, scene);
        self.flock(&mut shot, &eye, scene);
        for r in scene.rings {
            ring(&mut shot, r, scene.t);
        }
        if scene.show_air {
            air(&mut shot, world, scene);
        }
        thermal_motes(&mut shot, world, scene);
        self.vapour(&mut shot, scene, dt);
        self.splash(&mut shot, world, scene, dt);
        self.speed(&mut shot, &eye, scene);
        shot.inside = (self.sky.inside(scene.cam.pos) * 1.3).min(0.92);
        shot.vignette = 0.35 + 0.5 * scene.stoop;
        self.shot = shot;
    }

    /// The murmuration: every bird and its companions as a soft dot the
    /// GPU sizes to the screen; near ones as wing strokes.
    fn flock(&self, shot: &mut Shot, eye: &Eye, scene: &Scene) {
        let dark = 0x1E1B22;
        for b in scene.flock {
            let (_, _, z) = eye.cam_space(b.p);
            if z < 0.5 {
                continue;
            }
            let fwd = b.v.normalize_or_zero();
            let side0 = fwd.cross(Vec3::Y).normalize_or_zero();
            let up0 = side0.cross(fwd);
            let (s, c) = b.bank.sin_cos();
            let up = up0 * c + side0 * s;
            let side = side0 * c - up0 * s;
            // Seen broadside the wings are dark, edge-on they thin out to
            // almost nothing: that is what makes a turning flock ripple.
            let view = (eye.pos - b.p).normalize_or_zero();
            let face = (0.38 + 0.62 * up.dot(view).abs()).min(1.0);
            for k in 0..COMPANIONS {
                let o = if k == 0 {
                    vec3(0.0, 0.0, 0.0)
                } else {
                    self.offsets
                        .get((b.id as usize * 7 + k * 13) % 64)
                        .copied()
                        .unwrap_or(vec3(0.0, 0.0, 0.0))
                };
                let q = b.p + fwd * o.x + side * o.y + up * o.z;
                let (_, _, zq) = eye.cam_space(q);
                if zq < 0.3 {
                    continue;
                }
                let px = STARLING_SPAN * eye.focal / zq;
                let phase = b.phase + k as f32 * 1.7;
                if px > 3.0 {
                    let flap = phase.sin();
                    let span = STARLING_SPAN * 0.5;
                    let upv = side.cross(fwd).normalize_or_zero();
                    let el = q - side * (span * 0.45) + upv * (0.03 + flap * 0.06);
                    let er = q + side * (span * 0.45) + upv * (0.03 + flap * 0.06);
                    let tl = q - side * span - fwd * 0.07 + upv * (flap * 0.15);
                    let tr = q + side * span - fwd * 0.07 + upv * (flap * 0.15);
                    for (a, b) in [
                        (q, el),
                        (el, tl),
                        (q, er),
                        (er, tr),
                        (q + fwd * 0.1, q - fwd * 0.12),
                    ] {
                        shot.line(a, b, dark, false);
                    }
                    continue;
                }
                let flap = 0.62 + 0.38 * phase.sin().abs();
                let size = STARLING_SPAN * 0.5 * (face * flap).sqrt();
                shot.dots.push([q.x, q.y, q.z, size]);
            }
        }
    }

    /// Wingtip vapour: when the wings are pulling hard at speed, the air
    /// over them drops in pressure and streams off the tips. Drawn from the
    /// player's real wing position and load, fading over about a second.
    fn vapour(&mut self, shot: &mut Shot, scene: &Scene, dt: f32) {
        for tip in &mut self.tips {
            tip.3 += dt;
        }
        self.tips.retain(|t| t.3 < 1.1);
        if let Some(d) = scene
            .birds
            .iter()
            .find(|d| d.mark == 0 && (d.pos - scene.focus).length() < 1.0)
        {
            let b = d.bird;
            let load = (b.tele.load.abs() - 2.2).max(0.0) / 3.0;
            let fast = ((b.tele.airspeed - 20.0) / 45.0).clamp(0.0, 1.0);
            let strength = (load * fast).clamp(0.0, 1.0);
            if strength > 0.02 && dt > 0.0 {
                let half = b.sp.span * 0.5 * (1.0 - 0.55 * b.tuck);
                let right = b.fwd().cross(b.body_up()).normalize_or_zero();
                let aft = -b.fwd() * (b.sp.span * 0.08);
                self.tips.push((
                    d.pos - right * half + aft,
                    d.pos + right * half + aft,
                    strength,
                    0.0,
                ));
            } else if self.tips.last().is_some_and(|t| t.3 > 0.2) {
                self.tips.clear();
            }
        }
        for (pair, next) in self.tips.iter().zip(self.tips.iter().skip(1)) {
            let (lp, rp, s, age) = *pair;
            let (ln, rn, _, _) = *next;
            let k = s * (1.0 - age / 1.1).max(0.0);
            let c = mix(0, 0xCFD8E8, (k * 0.9).min(1.0));
            shot.line(lp, ln, c, true);
            shot.line(rp, rn, c, true);
        }
    }

    /// Skimming low and fast, the downwash throws up spray from the sea and
    /// dust from dry ground; it drifts with the wind, slows and settles.
    fn splash(&mut self, shot: &mut Shot, world: &World, scene: &Scene, dt: f32) {
        for p in &mut self.splash {
            p.1 = p.1 * (-dt * 1.8).exp() + (world.wind * 0.3 + vec3(0.0, -1.2, 0.0)) * dt;
            p.0 += p.1 * dt;
            p.2 += dt;
        }
        self.splash.retain(|p| p.2 < 2.2);
        if let Some(d) = scene
            .birds
            .iter()
            .find(|d| d.mark == 0 && (d.pos - scene.focus).length() < 1.0)
            && dt > 0.0
        {
            let b = d.bird;
            let ground = world.height(d.pos.x, d.pos.z);
            let sea = ground <= 0.0;
            let agl = d.pos.y - ground.max(0.0);
            let speed = b.vel.length();
            let reach = b.sp.span * 4.0;
            let strength =
                ((reach - agl) / reach).clamp(0.0, 1.0) * ((speed - 8.0) / 25.0).clamp(0.0, 1.0);
            let dry = sea || world.woodland(d.pos.x, d.pos.z) < 0.1;
            if strength > 0.0 && dry && self.splash.len() < 600 {
                let n = (strength * 90.0 * dt).ceil() as usize;
                for _ in 0..n {
                    let at = vec3(
                        d.pos.x + self.rng.range(-1.0, 1.0) * b.sp.span,
                        ground.max(0.0) + 0.2,
                        d.pos.z + self.rng.range(-1.0, 1.0) * b.sp.span,
                    );
                    let out = vec3(self.rng.range(-1.0, 1.0), 0.0, self.rng.range(-1.0, 1.0));
                    let vel = b.vel * 0.25
                        + out * 2.5
                        + vec3(0.0, self.rng.range(1.5, 4.0) * strength, 0.0);
                    self.splash.push((at, vel, 0.0, sea));
                }
            }
        }
        for &(p, _, age, sea) in &self.splash {
            let life = 1.0 - age / 2.2;
            let size = 0.25 + age * 0.9;
            let c = if sea {
                [0.85, 0.9, 0.95]
            } else {
                [0.42, 0.36, 0.28]
            };
            let a = life * if sea { 0.55 } else { 0.35 };
            shot.sprites
                .push([p.x, p.y, p.z, size, c[0], c[1], c[2], a]);
        }
    }

    /// Feathers from a strike: small lit quads that tumble and glide,
    /// each two triangles either side of its shaft.
    fn feathers(&self, shot: &mut Shot, eye: &Eye, scene: &Scene) {
        let light = self.sky.light;
        for (i, f) in scene.feathers.iter().enumerate() {
            let life = (1.0 - f.age / 2.6).clamp(0.0, 1.0);
            if life <= 0.0 {
                continue;
            }
            let (_, _, z) = eye.cam_space(f.pos);
            if !(0.15..=140.0).contains(&z) {
                continue;
            }
            // Each feather tumbles at its own rate, from its index.
            let a1 = i as f32 * 2.399 + f.age * (3.0 + 2.0 * ((i * 7 % 5) as f32));
            let a2 = i as f32 * 1.13 + f.age * (5.0 + ((i * 3 % 7) as f32));
            let axis = vec3(a1.cos() * a2.cos(), a2.sin(), a1.sin() * a2.cos()).normalize_or_zero();
            let across = axis
                .cross(vec3(a2.sin(), 0.3, a1.cos()))
                .normalize_or_zero();
            // Twice life size, more when far, so a burst reads.
            let len = (0.2 + 0.1 * ((i * 11 % 3) as f32 / 2.0))
                * life.sqrt()
                * (1.0 + (z - 15.0).max(0.0) * 0.012);
            let (tip, tail) = (f.pos + axis * len, f.pos - axis * len);
            let wide = across * (len * 0.3);
            let normal = axis.cross(across).normalize_or_zero();
            // Lit from the sun on the side seen, glowing a little through
            // when the sun is behind it.
            let view = (eye.pos - f.pos).normalize_or_zero();
            let seen = if normal.dot(view) >= 0.0 {
                normal
            } else {
                -normal
            };
            let lam = seen.dot(light.sun).max(0.0);
            let through = (-seen.dot(light.sun)).max(0.0) * 0.55;
            let c = rgb(f.color);
            let k = (
                light.ambient.0 * 1.4 + light.sun_color.0 * (lam * 1.25 + through),
                light.ambient.1 * 1.4 + light.sun_color.1 * (lam * 1.2 + through * 0.9),
                light.ambient.2 * 1.4 + light.sun_color.2 * (lam * 1.1 + through * 0.75),
            );
            let col = |g: f32| {
                (
                    c.0 * k.0 * g + 8.0,
                    c.1 * k.1 * g + 8.0,
                    c.2 * k.2 * g + 8.0,
                )
            };
            let (l, r) = (f.pos - wide, f.pos + wide);
            shot.tri([tip, l, tail], [col(1.1), col(0.9), col(0.8)]);
            shot.tri([tip, tail, r], [col(1.1), col(0.8), col(1.0)]);
        }
    }

    /// Speed: streaks in the air, and a radial blur toward the direction of travel.
    fn speed(&mut self, shot: &mut Shot, eye: &Eye, scene: &Scene) {
        let fast = ((scene.speed - 22.0) / 50.0).clamp(0.0, 1.0);
        let amount = (fast * 0.6 + scene.stoop * 0.6).min(1.0);
        if amount <= 0.01 {
            self.streaks.clear();
            return;
        }
        let v = self.vel;
        let vs = v.length().max(1.0);
        let dir = v * (1.0 / vs);
        let c = eye.pos;
        if self.streaks.len() != STREAKS {
            self.streaks = (0..STREAKS)
                .map(|_| {
                    c + vec3(
                        self.rng.range(-30.0, 30.0),
                        self.rng.range(-20.0, 20.0),
                        self.rng.range(-30.0, 30.0),
                    )
                })
                .collect();
        }
        for s in &mut self.streaks {
            let d = *s - c;
            if d.length() > 34.0 || d.dot(dir) < -8.0 {
                // Reborn ahead, off the centre line.
                let side = vec3(
                    self.rng.range(-1.0, 1.0),
                    self.rng.range(-1.0, 1.0),
                    self.rng.range(-1.0, 1.0),
                );
                let off = side - dir * side.dot(dir);
                *s = c
                    + dir * self.rng.range(10.0, 32.0)
                    + off.normalize_or_zero() * self.rng.range(2.5, 14.0);
            }
        }
        let len = (vs * 0.035).clamp(0.5, 4.0);
        let col = mix(0, 0xB8C4D0, amount * 0.7);
        for s in &self.streaks {
            shot.line(*s, *s - dir * len, col, true);
        }
        if let Some((x, y, _)) = eye.project(eye.pos + dir * 50.0) {
            shot.blur = 0.06 * amount;
            shot.blur_at = [x / eye.w, y / eye.h];
        }
    }
}

/// A gate in the air: a pulsing double hoop.
fn ring(shot: &mut Shot, r: &crate::scene::Ring, t: f32) {
    let n = r.normal.normalize_or_zero();
    let a = n
        .cross(if n.y.abs() > 0.9 {
            vec3(1.0, 0.0, 0.0)
        } else {
            Vec3::Y
        })
        .normalize_or_zero();
    let b = n.cross(a).normalize_or_zero();
    let segs = 48;
    let pulse = 0.75 + 0.25 * (t * 4.0).sin();
    let c = mix(0, r.color, pulse);
    let at = |i: i32, k: f32| {
        let ang = i as f32 / segs as f32 * std::f32::consts::TAU;
        r.pos + (a * ang.cos() + b * ang.sin()) * (r.radius * k)
    };
    for i in 0..segs {
        shot.line(at(i, 1.0), at(i + 1, 1.0), c, true);
        shot.line(at(i, 0.93), at(i + 1, 0.93), mix(0, c, 0.5), true);
    }
}

/// A faint hint of thermals in the air near the player: pale motes
/// riding the real lift, where there is lift. Air you can see without
/// asking for it.
fn thermal_motes(shot: &mut Shot, world: &World, scene: &Scene) {
    let f = scene.focus;
    let Some((c, _)) = world.nearest_thermal(f) else {
        return;
    };
    let reach = (c - f).length();
    if reach > 900.0 {
        return;
    }
    let strength = (1.0 - reach / 900.0).clamp(0.0, 1.0);
    for i in 0..96u32 {
        let mut mote = seed::Rng::stream(0x307E, u64::from(i), 0);
        let (u, v, w) = (mote.unit(), mote.unit(), mote.unit());
        let a = u * std::f32::consts::TAU + scene.t * (0.08 + 0.1 * v);
        let r = 8.0 + w.sqrt() * 95.0;
        let base = vec3(c.x + a.cos() * r, 0.0, c.z + a.sin() * r);
        let ground = world.surface(base.x, base.z);
        // Rises through the column, wraps at the top.
        let span = 280.0;
        let phase = (scene.t * (2.0 + 2.5 * v) + w * span).rem_euclid(span);
        let p = vec3(base.x, ground + phase + 3.0, base.z);
        let lift = world.air(p).y;
        if lift < 0.3 {
            continue;
        }
        let k = (strength * (lift / 3.0).min(1.0) * (1.0 - phase / span).min(0.8) * 0.42).min(1.0);
        shot.line(p, p + vec3(0.0, 0.5, 0.0), mix(0, 0xF0C080, k), true);
    }
}

/// Streamlines of the real air around the player, flowing: warm where it
/// rises, blue where it sinks.
fn air(shot: &mut Shot, world: &World, scene: &Scene) {
    let f = scene.focus;
    let mut seeds: Vec<Vec3> = Vec::with_capacity(160);
    let grid = 6;
    let spacing = 45.0;
    let snap = |v: f32| (v / spacing).floor() * spacing;
    for k in 0..3 {
        for j in -grid..=grid {
            for i in -grid..=grid {
                let p = vec3(
                    snap(f.x) + i as f32 * spacing,
                    f.y + (k as f32 - 1.0) * 30.0,
                    snap(f.z) + j as f32 * spacing,
                );
                if (i + j + k) % 2 == 0 {
                    seeds.push(p);
                }
            }
        }
    }
    if let Some((c, _)) = world.nearest_thermal(f)
        && (c - f).length() < 900.0
    {
        for k in 0..24 {
            let a = k as f32 * 0.9;
            let r = 20.0 + (k % 6) as f32 * 22.0;
            seeds.push(vec3(
                c.x + a.cos() * r,
                f.y - 120.0 + (k / 6) as f32 * 60.0,
                c.z + a.sin() * r,
            ));
        }
    }
    for (n, s) in seeds.iter().enumerate() {
        let mut p = *s;
        let ground = world.surface(p.x, p.z);
        if p.y < ground + 3.0 {
            p.y = ground + 3.0;
        }
        for step in 0..22 {
            let u = world.air(p);
            let sp = u.length().max(0.3);
            let next = p + u * (6.0 / sp);
            let wv = u.y;
            let flow =
                ((step as f32 * 0.55 - scene.t * 5.0 + n as f32 * 1.3).sin() * 0.5 + 0.5).powi(2);
            let fade = (1.0 - step as f32 / 22.0) * (0.3 + 0.7 * flow);
            let c = if wv > 0.0 {
                mix(0x7090B0, 0xFFA040, (wv / 2.5).min(1.0))
            } else {
                mix(0x7090B0, 0x3070FF, (-wv / 1.5).min(1.0))
            };
            // A bright head runs along each streamline, so the flow can be
            // read in a still frame as well as in motion.
            let c = mix(c, 0xFFFFFF, (flow * flow * flow).min(1.0) * 0.5);
            shot.line(p, next, mix(0, c, fade * 0.9), true);
            p = next;
        }
    }
}
