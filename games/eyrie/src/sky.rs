//! The sky and its cumulus. Every cloud stands over a live thermal: its base
//! is flat at the condensation level, its top climbs with the thermal's
//! strength, and it leans downwind exactly as the rising column does. So the
//! sky is a map of lift: read it, and you know where to climb.

use crate::colour::mix;
use crate::gfx::rgb;
use crate::world::{CLOUD_BASE, World};
use glam::{Vec3, vec3};

/// The light of this frame, shared by sky, land and birds.
#[derive(Clone, Copy)]
pub struct Light {
    pub sun: Vec3,
    pub sun_color: (f32, f32, f32),
    pub ambient: (f32, f32, f32),
    pub haze: (f32, f32, f32),
    pub zenith: u32,
    pub horizon: u32,
    /// 1 at full day.
    pub day: f32,
}

impl Light {
    pub fn new(world: &World, dusk: f32) -> Light {
        let p = &world.palette;
        let dusk = dusk.clamp(0.0, 1.0);
        let warm = |c: u32, k: f32| mix(c, 0xFF9050, k);
        let dark = |c: u32, k: f32| mix(c, 0x141024, k);
        let sun = low_sun(world.sun);
        // The light has a long way through the air when the sun is low.
        let sun_c = warm(p.sun, dusk * 0.6 + (0.5 - sun.y).max(0.0) * 1.15);
        let zenith = dark(p.zenith, dusk * 0.7);
        let horizon = dark(warm(p.horizon, dusk * 0.5), dusk * 0.35);
        let haze = dark(warm(p.haze, dusk * 0.45), dusk * 0.4);
        let day = 1.0 - dusk * 0.62;
        let s = rgb(sun_c);
        let a = rgb(mix(zenith, horizon, 0.5));
        Light {
            sun,
            sun_color: (
                s.0 / 255.0 * day * 1.1,
                s.1 / 255.0 * day * 1.1,
                s.2 / 255.0 * day * 1.08,
            ),
            ambient: (a.0 / 255.0 * 0.68, a.1 / 255.0 * 0.68, a.2 / 255.0 * 0.74),
            haze: rgb(haze),
            zenith,
            horizon,
            day,
        }
    }
}

/// The sun as drawn: the world's sun lowered toward a long golden evening,
/// keeping each season's relative height. The simulation keeps `world.sun`
/// (thermal sites read it); this is only the light of the picture.
pub fn low_sun(s: Vec3) -> Vec3 {
    let el = s.y.clamp(-1.0, 1.0).asin();
    let target = el * 0.55 + 0.04;
    let flat = (s.x * s.x + s.z * s.z).sqrt().max(1e-5);
    let k = target.cos() / flat;
    vec3(s.x * k, target.sin(), s.z * k)
}

pub fn henyey_greenstein(cos_theta: f32, g: f32) -> f32 {
    let denom = 1.0 + g * g - 2.0 * g * cos_theta;
    (1.0 - g * g) / (4.0 * std::f32::consts::PI * denom * denom.sqrt().max(1e-4))
}

/// One ball of a cumulus.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub c: Vec3,
    pub r: f32,
}

/// One cumulus, standing over a thermal: a flat-based heap of puffs.
#[derive(Clone, Debug)]
pub struct Cumulus {
    pub puffs: Vec<Puff>,
}

/// The clouds the thermals build right now.
pub fn cumuli(world: &World) -> Vec<Cumulus> {
    world
        .thermals
        .iter()
        .filter(|t| t.vigour() > 0.12)
        .map(|t| {
            let (x, z) = t.centre_at(CLOUD_BASE, world.wind);
            let v = t.vigour();
            let s = t.strength();
            let radius = (t.radius * 2.2 + 80.0 * s) * (0.45 + 0.55 * v);
            let height = (70.0 + 200.0 * s * v).max(radius * 0.5);
            // The same thermal always builds the same heap.
            let mut rng =
                seed::Rng::new(((t.life * 977.0) as u64) ^ ((t.peak * 7919.0) as u64) << 20);
            let mut puffs = Vec::with_capacity(9);
            let lean = vec3(world.wind.x, 0.0, world.wind.z) * (3.0 / world.wind.length().max(1.0));
            for i in 0..12 {
                let top = i >= 5;
                let a = rng.range(0.0, std::f32::consts::TAU);
                let (r, d, y) = if top {
                    let f = rng.range(0.35, 0.9);
                    let r = radius * rng.range(0.25, 0.42) * (1.0 - 0.35 * f);
                    (r, radius * rng.range(0.0, 0.3), (height * f).max(r * 0.6))
                } else {
                    let r = radius * rng.range(0.32, 0.5);
                    (r, radius * rng.range(0.2, 0.7), r * 0.45)
                };
                let up = y / height.max(1.0);
                puffs.push(Puff {
                    c: vec3(
                        x + a.cos() * d + lean.x * up * 25.0,
                        CLOUD_BASE + y,
                        z + a.sin() * d + lean.z * up * 25.0,
                    ),
                    r,
                });
            }
            Cumulus { puffs }
        })
        .collect()
}

/// The light and the cumulus of a frame (drawn on the GPU).
pub struct Sky {
    pub clouds: Vec<Cumulus>,
    pub light: Light,
}

impl Sky {
    pub fn new() -> Sky {
        Sky {
            clouds: Vec::new(),
            light: Light {
                sun: vec3(0.0, 1.0, 0.0),
                sun_color: (1.0, 1.0, 1.0),
                ambient: (0.3, 0.3, 0.3),
                haze: (180.0, 190.0, 210.0),
                zenith: 0x3060B0,
                horizon: 0xC0D0E0,
                day: 1.0,
            },
        }
    }

    /// Rebuilds the light and the clouds for this frame.
    pub fn prepare(&mut self, world: &World, dusk: f32) {
        self.light = Light::new(world, dusk);
        self.clouds = cumuli(world);
    }

    /// How deep inside a cloud a point is (0 outside), for the white-out.
    pub fn inside(&self, p: Vec3) -> f32 {
        let mut most = 0.0f32;
        for c in &self.clouds {
            for puff in &c.puffs {
                let d = (p - puff.c).length() / puff.r;
                most = most.max((1.0 - d) * 3.0);
            }
        }
        most.clamp(0.0, 1.0)
    }
}
