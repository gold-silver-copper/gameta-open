//! The scenes: one world (every region holding to its kit), cut down to
//! one wall over open water, a scripted camera, the light and grade set
//! for the shot, and the finish's effects (`post.wgsl`'s `fx`).

use super::render::{FX, Renderer, Shape, View};
use fractal_surf::look::{self, Look};
use fractal_surf::render::{WorldLight, build_chunks};
use glam::{DVec3, Vec3, vec3};
use gpu::{Gpu, wgpu};
use std::sync::Arc;
use world_gen::content::BiomeKit;
use world_gen::explore::gpu::Table;
use world_gen::explore::view::View as WorldView;
use world_gen::explore::{Chosen, Lens, WorldMap, WorldService, spawn_near, wanted};

/// A shot's camera: where it is (metres from the spawn), its yaw, pitch
/// and roll, and its field of view across, degrees.
struct Shot {
    pos: Vec3,
    yaw: f32,
    pitch: f32,
    roll: f32,
    fov: f32,
}

/// What a scene is: its world, where the wall and the water stand
/// (metres from the spawn), its camera, light and effects.
struct Kind {
    kit: BiomeKit,
    seed: u64,
    /// The wall's face: solid where z < this.
    wall: f32,
    /// The wall's top over the water, and the water's height.
    top: f32,
    water: f32,
    camera: fn(f32, f32) -> Shot,
    light: fn(&mut WorldLight),
    /// The effects at `t` of `length` (water and moon set by `fx_base`).
    fx: fn(&mut [[f32; 4]; FX], f32, f32),
    /// The span along the wall (x) and toward it (z) the camera sees, for
    /// the chunks built.
    reach: [f32; 2],
    /// A breach in the wall (`Shape::breach`, its middle from the spawn).
    breach: [f32; 4],
}

struct World {
    renderer: Renderer,
    /// The spawn, counted from the view's origin.
    home: Vec3,
    look: Look,
    size: [u32; 2],
}

pub struct Scene {
    kind: Kind,
    world: Option<World>,
}

fn open(kind: &Kind, gpu: &Gpu, format: wgpu::TextureFormat, size: [u32; 2]) -> Result<World, String> {
    let map = WorldMap::chosen(
        kind.seed,
        Chosen {
            kit: Some(kind.kit),
            grow: None,
        },
    );
    let cpu = Arc::new(world_cpu::Cpu::default());
    let lens = Lens {
        tall: 1.0,
        wide: 16.0 / 9.0,
    };
    let spawn = spawn_near(&mut WorldService::new(cpu.clone()), &map, DVec3::ZERO, lens)?
        .ok_or("no place to stand near where this world starts")?;
    let origin = (spawn.at / 256.0).round() * 256.0;
    let home = (spawn.at - origin).as_vec3();
    let mut renderer = Renderer::new(gpu, format, size);
    renderer.shape = Shape {
        cut: [0.0, 0.0, 1.0, home.z + kind.wall],
        top: home.y + kind.water + kind.top,
        breach: [home.x + kind.breach[0], kind.breach[1], kind.breach[2], kind.breach[3]],
    };
    renderer.seen = Some(Arc::new(WorldView::new(&map, origin, Table::NEAR)?));
    // The chunks of the wall's face the camera sees.
    let mut seen_keys = std::collections::HashSet::new();
    let mut keys = Vec::new();
    let [along, toward] = kind.reach;
    let mut x = -along;
    while x <= along {
        let mut z = 0.0;
        while z <= toward {
            for y in [0.0, kind.top * 0.5] {
                let at = spawn.at + DVec3::new(f64::from(x), f64::from(kind.water + y), f64::from(kind.wall - z));
                for k in wanted(at) {
                    let c = k.corner() - origin;
                    let under = c.y < f64::from(home.y + kind.water + kind.top) + 8.0;
                    let behind = c.z < f64::from(home.z + kind.wall) + 8.0;
                    if under && behind && seen_keys.insert(k) {
                        keys.push(k);
                    }
                }
            }
            z += 250.0;
        }
        x += 250.0;
    }
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 3));
    for chunk in build_chunks(&cpu, &map, &keys, threads) {
        if let Some(mesh) = &chunk.mesh {
            let family = chunk.region.as_ref().map(|r| r.family()).unwrap_or_default();
            renderer.chunk_put(gpu, chunk.key, chunk.key.corner(), mesh, family);
        }
    }
    let region = map.region_at(spawn.at);
    let mut light = WorldLight::of(&region.look());
    (kind.light)(&mut light);
    renderer.light = Some(light);
    Ok(World {
        renderer,
        home,
        look: look::at(Vec3::ZERO).0,
        size,
    })
}

impl crate::stage::Scene for Scene {
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, size: [u32; 2]) -> Result<(), String> {
        self.world = Some(open(&self.kind, gpu, format, size)?);
        Ok(())
    }

    fn ready(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: [u32; 2]) -> Result<bool, String> {
        let Some(w) = self.world.as_mut() else { return Ok(false) };
        if !w.renderer.world_ready(gpu) {
            return Ok(false);
        }
        // Gather the far march's picture at the first frame.
        for _ in 0..90 {
            self.draw(gpu, target, size, 0.0, 14.0)?;
        }
        Ok(true)
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: [u32; 2], t: f32, length: f32) -> Result<(), String> {
        let Some(w) = self.world.as_mut() else { return Ok(()) };
        if w.size != size {
            w.renderer.resize(gpu, size);
            w.size = size;
        }
        let k = &self.kind;
        let s = (k.camera)(t, length);
        let mut fx = [[0.0; 4]; FX];
        fx[0] = [w.home.y + k.water, 1.0, 1.0 / 2600.0, t];
        fx[4] = [0.0, 0.0, 0.0, 1.0];
        (k.fx)(&mut fx, t, length);
        // The effects' places are counted from the spawn: from the view's
        // origin for the finish.
        fx[6][0] += w.home.x;
        fx[6][1] += w.home.z;
        fx[7][0] += w.home.x;
        fx[7][1] += w.home.z;
        fx[8][0] += w.home.x;
        fx[8][1] += w.home.z;
        fx[12][0] += w.home.x;
        fx[12][1] += w.home.z;
        if let Some(l) = w.renderer.light {
            fx[4] = l.haze.extend(fx[4][3]).to_array();
        }
        w.renderer.fx = fx;
        let v = View {
            eye: view::Eye {
                pos: w.home + s.pos,
                yaw: s.yaw,
                pitch: s.pitch,
                roll: s.roll,
            },
            fov: s.fov,
            time: t,
            look: w.look,
        };
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        w.renderer.draw(gpu, &mut enc, target, &v);
        w.renderer.submit(gpu, enc);
        Ok(())
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

// ---- Operation Chastise ----

const DAM_WALL: f32 = -1700.0;
const DAM_WATER: f32 = -30.0;
/// Toward the moon: low over the dam, a little right of the line of flight.
const MOON: Vec3 = vec3(0.2, 0.3, -1.0);
const MOON_COL: Vec3 = vec3(0.55, 0.64, 0.85);

/// How far from the wall the flight is at `u` (0..1 of the shot).
fn dam_z(u: f32) -> f32 {
    DAM_WALL + 1500.0 - 1200.0 * u - 40.0 * u * u
}

fn dam_camera(t: f32, length: f32) -> Shot {
    let u = t / length;
    let bob = (t * 0.9).sin() * 0.8 + (t * 2.3).sin() * 0.25;
    Shot {
        pos: vec3((t * 0.21).sin() * 6.0, DAM_WATER + 24.0 + bob, dam_z(u)),
        yaw: (t * 0.17).sin() * 0.025,
        // Down a little to the water, lifting to the dam at the end.
        pitch: -0.07 + 0.05 * smooth((u - 0.55) / 0.45),
        roll: (t * 0.37).sin() * 0.03,
        fov: 72.0,
    }
}

fn night(l: &mut WorldLight) {
    let moon = MOON.normalize();
    l.sun = moon;
    l.sun_col = MOON_COL * 0.9;
    l.fill_col = vec3(0.09, 0.11, 0.16);
    l.ambient = vec3(0.035, 0.045, 0.07);
    l.zenith = vec3(0.004, 0.006, 0.014);
    l.horizon = vec3(0.03, 0.04, 0.065);
    l.ground = vec3(0.006, 0.008, 0.012);
    l.env *= 0.3;
    l.haze = vec3(0.05, 0.062, 0.095);
    l.fog_end = 9_000.0;
    l.saturation = 0.55;
    l.contrast = 1.12;
    l.balance = glam::Mat3::IDENTITY;
    l.sky[0] = [0.012, 0.016, 0.03, 0.15];
    l.sky[1] = [0.006, 0.008, 0.014, l.sky[1][3]];
    l.sky[4] = [0.03, 0.04, 0.065, 0.0];
    l.sky[5] = moon.extend(0.0).to_array();
    l.sky[6] = (MOON_COL * 0.12).extend(0.0).to_array();
}

fn dam_fx(fx: &mut [[f32; 4]; FX], t: f32, length: f32) {
    let u = t / length;
    fx[0][2] = 1.0 / 3200.0;
    fx[1] = MOON.normalize().extend(0.022).to_array();
    fx[2] = (MOON_COL * 0.35).extend(2.5).to_array();
    fx[3] = [0.006, 0.008, 0.016, 1.0];
    fx[4][3] = 1.0;
    // The aircraft 70 m ahead, swaying; its spotlights meet under it.
    let ahead = dam_z(u) - 75.0;
    fx[5] = [
        0.5 + (t * 0.31).sin() * 0.025,
        0.6 + (t * 0.53).sin() * 0.012,
        0.36,
        (t * 0.41).sin() * 0.05,
    ];
    let meet = smooth((u - 0.15) / 0.3);
    let off = 9.0 * (1.0 - meet);
    fx[6] = [-off, ahead - 4.0, 5.5, 0.3];
    fx[7] = [off, ahead + 4.0, 5.5, 0.3];
    // The bomb let go at two thirds: it skips on toward the wall.
    let drop = 0.64 * length;
    fx[8] = [0.0, dam_z(0.64) - 110.0, -95.0, drop + 0.4];
    fx[9] = [5.0, 0.7, 3.6, 40.0];
    fx[10] = [0.006, 0.009, 0.016, 0.0];
    fx[11] = [0.0, 1.5, 1.0, 0.0];
}

/// 16-17 May 1943, Operation Chastise: skimming moonlit water at a dam.
/// Plays best at 15 s.
pub fn dambusters() -> Box<dyn crate::stage::Scene> {
    Box::new(Scene {
        kind: Kind {
            kit: BiomeKit::Dam,
            seed: 1943,
            wall: DAM_WALL,
            top: 120.0,
            water: DAM_WATER,
            camera: dam_camera,
            light: night,
            fx: dam_fx,
            reach: [1100.0, 300.0],
            breach: [0.0; 4],
        },
        world: None,
    })
}

// ---- The Atlantic Wall ----

const WALL: f32 = -700.0;
const SEA: f32 = -25.0;

fn wall_camera(t: f32, length: f32) -> Shot {
    let u = t / length;
    // A landing craft's view: low, rolling in the swell, running in.
    Shot {
        pos: vec3(-260.0 + 90.0 * u, SEA + 5.0 + (t * 1.1).sin() * 0.6, WALL + 620.0 - 260.0 * u),
        yaw: 0.25 - 0.12 * u + (t * 0.5).sin() * 0.02,
        pitch: 0.02 + (t * 1.3).sin() * 0.012,
        roll: (t * 0.9).sin() * 0.04,
        fov: 70.0,
    }
}

fn dawn(l: &mut WorldLight) {
    let sun = vec3(-0.85, 0.16, 0.25).normalize();
    l.sun = sun;
    l.sun_col = vec3(0.5, 0.48, 0.46) * 1.6;
    l.fill_col = vec3(0.3, 0.32, 0.35) * 1.5;
    l.ambient = vec3(0.45, 0.46, 0.48);
    l.zenith = vec3(0.16, 0.17, 0.19);
    l.horizon = vec3(0.36, 0.36, 0.37);
    l.ground = vec3(0.08, 0.08, 0.085);
    l.haze = vec3(0.34, 0.345, 0.355);
    l.fog_end = 4_000.0;
    l.saturation = 0.3;
    l.contrast = 1.1;
    l.balance = glam::Mat3::IDENTITY;
    l.sky[0] = [0.3, 0.31, 0.33, 0.05];
    l.sky[1] = [0.05, 0.05, 0.05, l.sky[1][3]];
    l.sky[4] = [0.36, 0.36, 0.37, 0.0];
    l.sky[5] = sun.extend(0.0).to_array();
    l.sky[6] = [0.3, 0.28, 0.25, 0.0];
}

fn wall_fx(fx: &mut [[f32; 4]; FX], _t: f32, length: f32) {
    fx[0][2] = 1.0 / 1500.0;
    fx[2] = [0.32, 0.29, 0.25, 0.0];
    fx[3] = [0.2, 0.21, 0.23, 0.0];
    fx[4][3] = 1.0;
    fx[1] = vec3(-0.85, 0.16, 0.25).normalize().extend(0.0).to_array();
    // The naval guns' shells bursting along the foot of the wall.
    fx[8] = [-60.0, WALL + 50.0, 12.0, length * 0.15];
    fx[11] = [420.0, 1.0, 2.0, 0.0];
    fx[9] = [4.0, 2.1, 3.0, 45.0];
    fx[10] = [0.04, 0.045, 0.05, 0.0];
}

/// 1944, the Atlantic Wall: concrete fortifications over a grey sea at
/// dawn. Plays best at 14 s.
pub fn atlantic_wall() -> Box<dyn crate::stage::Scene> {
    Box::new(Scene {
        kind: Kind {
            kit: BiomeKit::Citadel,
            seed: 1944,
            wall: WALL,
            top: 140.0,
            water: SEA,
            camera: wall_camera,
            light: dawn,
            fx: wall_fx,
            reach: [600.0, 250.0],
            breach: [0.0; 4],
        },
        world: None,
    })
}

// ---- The Möhne, breached ----

const MOEHNE_WALL: f32 = -1700.0;
const FLOOD: f32 = -30.0;
const MOEHNE_TOP: f32 = 110.0;
/// The breach: half its width at the floor, how deep under the crest.
const BREACH: [f32; 2] = [42.0, 52.0];
/// The pre-dawn glow: low behind the dam, a little left.
const GLOW: Vec3 = vec3(-0.35, 0.06, -1.0);

fn moehne_camera(t: f32, length: f32) -> Shot {
    let u = smooth(t / length * 0.85 + 0.075);
    let bob = (t * 0.7).sin() * 0.5 + (t * 1.9).sin() * 0.2;
    Shot {
        pos: vec3(18.0 - 22.0 * u + (t * 0.19).sin() * 3.0, FLOOD + 11.0 + bob, MOEHNE_WALL + 700.0 - 420.0 * u),
        yaw: (t * 0.13).sin() * 0.015,
        pitch: 0.07 + 0.06 * u,
        roll: (t * 0.31).sin() * 0.012,
        fov: 64.0,
    }
}

fn predawn(l: &mut WorldLight) {
    let glow = GLOW.normalize();
    l.sun = vec3(-0.3, 0.45, 0.8).normalize();
    l.sun_col = vec3(0.16, 0.18, 0.22);
    l.fill_col = vec3(0.12, 0.14, 0.18);
    l.ambient = vec3(0.1, 0.115, 0.14);
    l.zenith = vec3(0.05, 0.065, 0.1);
    l.horizon = vec3(0.2, 0.21, 0.23);
    l.ground = vec3(0.02, 0.022, 0.025);
    l.env *= 0.5;
    l.haze = vec3(0.17, 0.18, 0.2);
    l.fog_end = 6_000.0;
    l.saturation = 0.5;
    l.contrast = 1.1;
    l.balance = glam::Mat3::IDENTITY;
    l.sky[0] = [0.08, 0.1, 0.14, 0.1];
    l.sky[1] = [0.03, 0.035, 0.045, l.sky[1][3]];
    l.sky[4] = [0.2, 0.21, 0.23, 0.0];
    l.sky[5] = glow.extend(0.0).to_array();
    l.sky[6] = [0.12, 0.1, 0.08, 0.0];
}

fn moehne_fx(fx: &mut [[f32; 4]; FX], _t: f32, _length: f32) {
    fx[0][2] = 1.0 / 2400.0;
    // No disc: the glow's direction and colour, for the sky and the mist.
    fx[1] = GLOW.normalize().extend(0.0).to_array();
    fx[2] = [0.62, 0.46, 0.32, 0.6];
    fx[3] = [0.045, 0.06, 0.09, 0.0];
    // A heavy, churned swell on the flood.
    fx[4][3] = 0.45;
    fx[10] = [0.035, 0.032, 0.026, 0.0];
    fx[11] = [0.0, 1.0, 3.0, MOEHNE_TOP];
    // The breach: its middle, the wall's face, its floor's half width and
    // height over the flood; the reservoir's level, the torrent's speed
    // out of the gap, the mist, and the flood's speed down the valley.
    fx[12] = [0.0, MOEHNE_WALL, BREACH[0], MOEHNE_TOP - BREACH[1]];
    fx[13] = [MOEHNE_TOP - BREACH[1] + 26.0, 16.0, 1.0, 7.0];
}

/// 17 May 1943, just before dawn: the Möhne dam from the flooded valley
/// below, breached, the torrent pouring through. Plays best at 14 s.
pub fn moehne() -> Box<dyn crate::stage::Scene> {
    Box::new(Scene {
        kind: Kind {
            kit: BiomeKit::Dam,
            seed: 1943,
            wall: MOEHNE_WALL,
            top: MOEHNE_TOP,
            water: FLOOD,
            camera: moehne_camera,
            light: predawn,
            fx: moehne_fx,
            reach: [1000.0, 300.0],
            breach: [0.0, BREACH[0], BREACH[1], 45.0],
        },
        world: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "slow GPU render of all 3 WW2 scenes (~90s)"]
    fn ww2_scenes_render_cleanly() -> Result<(), String> {
        let Ok(gpu) = Gpu::headless(&gpu::Options::default()) else {
            return Ok(());
        };
        let size = [160, 90];
        let pic = gpu::Picture::with_format(&gpu, size, crate::stage::FORMAT);
        for (name, mut scene) in [
            ("dambusters", dambusters()),
            ("atlantic_wall", atlantic_wall()),
            ("moehne", moehne()),
        ] {
            scene.open(&gpu, pic.format(), size)?;
            while !scene.ready(&gpu, &pic.view, size)? {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            scene.draw(&gpu, &pic.view, size, 7.0, 14.0)?;
            gpu.check().map_err(|e| format!("{name}: {e}"))?;
            let px = pic.pixels(&gpu).map_err(|e| format!("{name}: {e}"))?;
            let lit = px
                .as_chunks::<4>()
                .0
                .iter()
                .any(|&[r, g, b, _]| r > 4 || g > 4 || b > 4);
            assert!(lit, "{name} rendered completely black");
        }
        Ok(())
    }
}
