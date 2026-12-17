//! The coastal valley and the air over it. Everything is grown from the
//! prompt's seed: the coastline, the sea cliffs, the long ridge, the river
//! that cuts through it to the sea, the woods, and the weather.
//!
//! The air is one function, [`World::air`], that the flight model samples at
//! every wing panel and the renderer draws: a sheared sea breeze, lift where
//! the wind meets a slope, thermals under the cumulus they build, and
//! divergence-free curl-noise eddies. What you see is what you fly in.
//!
//! Axes: x east, y up, z south. The sea lies to the south.

use crate::colour::mix;
use crate::flock::random_unit;
use glam::{Vec2, Vec3, vec3};
use seed::num::smoothstep;
use seed::{Fractal, Noise, Rng};
use ::world::terrain::Grid;

/// Half the side of the baked height grid, metres.
pub const HALF: f32 = 4096.0;
const CELL: f32 = 16.0;
const GRID: usize = (2.0 * HALF / CELL) as usize + 1;
/// Base of the cumulus: thermals fade out just above it.
pub const CLOUD_BASE: f32 = 1050.0;
pub const RHO: f32 = 1.225;
pub const G: f32 = 9.81;

/// What covers the ground at a point.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ground {
    Sea,
    Beach,
    Reeds,
    Meadow,
    Wood,
    Rock,
    Scree,
}

/// One rising column of warm air. It drifts downwind, leans with height,
/// grows, peaks and dies, and builds a cumulus whose size follows its strength.
#[derive(Clone, Copy, Debug)]
pub struct Thermal {
    /// Where the column leaves the ground, now.
    pub x: f32,
    pub z: f32,
    /// The height of the ground it rose from, metres above sea: it leans
    /// from there up.
    pub base: f32,
    /// Core radius, metres.
    pub radius: f32,
    /// Peak updraft at full strength, m/s.
    pub peak: f32,
    /// Age and lifetime, seconds.
    pub age: f32,
    pub life: f32,
}

impl Thermal {
    /// 0..1: how strong it is at this point of its life.
    pub fn vigour(&self) -> f32 {
        let t = (self.age / self.life.max(1.0)).clamp(0.0, 1.0);
        // Builds over the first fifth, decays over the last third.
        let rise = (t / 0.2).min(1.0);
        let fall = ((1.0 - t) / 0.33).min(1.0);
        (rise * fall).max(0.0)
    }

    /// Updraft now, m/s.
    pub fn strength(&self) -> f32 {
        self.peak * self.vigour()
    }

    /// The column's centre at height `y` above sea: it leans downwind, the
    /// more the higher above its ground.
    pub fn centre_at(&self, y: f32, wind: Vec3) -> (f32, f32) {
        let lean = ((y - self.base).max(0.0) / self.peak.max(0.5)).min(600.0);
        (self.x + wind.x * lean * 0.6, self.z + wind.z * lean * 0.6)
    }
}

/// One plane-wave mode of a vector potential; its curl has zero divergence.
#[derive(Clone, Copy)]
struct Mode {
    k: Vec3,
    k_cross_a: Vec3,
    omega: f32,
    phase: f32,
}

/// Colours of this world's light and land.
#[derive(Clone, Copy)]
pub struct Palette {
    pub sun: u32,
    pub zenith: u32,
    pub horizon: u32,
    pub haze: u32,
    pub sea_deep: u32,
    pub sea_shallow: u32,
    pub meadow: u32,
    pub wood: u32,
    pub rock: u32,
    pub sand: u32,
    pub reeds: u32,
    pub snow: f32,
}

pub struct World {
    pub seed: u64,
    /// The valley's heights, every [`CELL`] metres over the baked square
    /// (empty when a row of it could not be worked out: then the landscape
    /// is worked out directly everywhere).
    heights: Grid<f32>,
    /// Smoothed slope over about 60 m, for ridge lift: (dh/dx, dh/dz).
    slopes: Grid<Vec2>,
    /// Tree cover, 0 to 255, at each point of the heights.
    wood: Grid<u8>,
    coast_a: f32,
    coast_b: f32,
    ridge_z: f32,
    river_phase: f32,
    cliff_seed: u64,
    /// Steady wind at 10 m over the sea, m/s (blowing toward).
    pub wind: Vec3,
    modes: Vec<Mode>,
    pub thermals: Vec<Thermal>,
    sites: Vec<(f32, f32, f32)>,
    rng: Rng,
    pub time: f32,
    pub sun: Vec3,
    pub palette: Palette,
    /// 0 spring, 1 summer, 2 autumn, 3 winter.
    pub season: usize,
    /// Physics switches for the calibration tests.
    pub calm: bool,
    /// Chalk downland: low rolling hills behind sheer cliffs all along
    /// the shore (instead of a mountain ridge and a broken coast).
    pub downs: bool,
}

/// One value per season.
fn pick(values: [f32; 4], season: usize) -> f32 {
    values.get(season).copied().unwrap_or(0.0)
}

/// Rolling noise, -1..1: `octaves` layers, each a little over twice as fine.
fn fbm(x: f32, z: f32, octaves: u32, seed: u64) -> f32 {
    let (lacunarity, gain) = (2.03, 0.5);
    Fractal {
        octaves,
        lacunarity,
        gain,
    }
    .fbm(&Noise::value(seed, 0), x, z)
}

/// Ridged noise: sharp crests, 0..1.
fn ridged(x: f32, z: f32, octaves: u32, seed: u64) -> f32 {
    let (lacunarity, gain) = (2.1, 0.5);
    Fractal {
        octaves,
        lacunarity,
        gain,
    }
    .ridged(&Noise::value(seed, 0), x, z)
}

pub const SEASONS: [&str; 4] = ["SPRING", "SUMMER", "AUTUMN", "WINTER"];

impl World {
    pub fn new(seed: u64, season: usize) -> World {
        World::shaped(seed, season, false)
    }

    /// A world, as chalk downland if `downs`.
    pub fn shaped(seed: u64, season: usize, downs: bool) -> World {
        let mut rng = Rng::new(seed ^ 0xE1_E1);
        let season = season % 4;
        let coast_a = rng.range(0.0, std::f32::consts::TAU);
        let coast_b = rng.range(0.0, std::f32::consts::TAU);
        let ridge_z = rng.range(-1500.0, -1100.0);
        let river_phase = rng.range(0.0, std::f32::consts::TAU);
        // An onshore breeze, mostly from the south-west to south-east.
        let from = rng.range(-0.7, 0.7);
        let strength = pick([5.5, 4.5, 7.0, 8.0], season) + rng.range(-1.0, 1.5);
        let wind = vec3(from.sin(), 0.0, -from.cos()) * strength;
        let modes = (0..6)
            .map(|i| {
                let unit = random_unit(&mut rng);
                let wavelength = 420.0 / (1.0 + i as f32 * 0.6);
                let k = unit * (std::f32::consts::TAU / wavelength);
                let a = random_unit(&mut rng);
                let amp = 0.9 / (1.0 + i as f32 * 0.7);
                Mode {
                    k,
                    k_cross_a: k.cross(a).normalize_or_zero() * amp,
                    omega: rng.range(0.02, 0.12),
                    phase: rng.range(0.0, std::f32::consts::TAU),
                }
            })
            .collect();
        let sun_az = rng.range(-0.6, 0.6) + std::f32::consts::PI * 0.15;
        let sun_el = pick([0.42, 0.62, 0.30, 0.20], season) + rng.range(-0.05, 0.08);
        let sun = vec3(
            sun_az.sin() * sun_el.cos(),
            sun_el.sin(),
            sun_az.cos() * sun_el.cos(),
        )
        .normalize_or_zero();
        let palette = palette_for(season, &mut rng);
        let mut w = World {
            seed,
            heights: Grid::default(),
            slopes: Grid::default(),
            wood: Grid::default(),
            coast_a,
            coast_b,
            ridge_z,
            river_phase,
            cliff_seed: seed ^ 0xC11F,
            wind,
            modes,
            thermals: Vec::new(),
            sites: Vec::new(),
            rng,
            time: 0.0,
            sun,
            palette,
            season,
            calm: false,
            downs,
        };
        w.bake();
        w.seed_thermals();
        w
    }

    /// A world with no wind at all: calibration tests, and the aces' forge.
    pub fn still(seed: u64) -> World {
        let mut w = World::new(seed, 1);
        w.calm = true;
        w.wind = vec3(0.0, 0.0, 0.0);
        w.thermals.clear();
        w
    }

    /// Where the shore is, as z, for this x.
    pub fn coast(&self, x: f32) -> f32 {
        900.0 + 380.0 * (x / 1700.0 + self.coast_a).sin() + 160.0 * (x / 610.0 + self.coast_b).sin()
    }

    /// The river's x where it crosses this z.
    pub fn river(&self, z: f32) -> f32 {
        -350.0 + 260.0 * (z / 900.0 + self.river_phase).sin() + 90.0 * (z / 310.0).cos()
    }

    pub fn ridge_line(&self, x: f32) -> f32 {
        self.ridge_z + 300.0 * (x / 1900.0 + self.coast_b).sin()
    }

    /// The landscape, worked out from scratch. Slow: baked once.
    fn shape(&self, x: f32, z: f32) -> f32 {
        let s = self.seed;
        let inland = self.coast(x) - z;
        if inland < 0.0 {
            return (-3.0 + inland * 0.06).max(-45.0) + fbm(x / 300.0, z / 300.0, 2, s) * 2.0;
        }
        let cliffness = if self.downs {
            0.85 + 0.15 * Noise::value(self.cliff_seed, 0).at(x / 700.0, 3.7)
        } else {
            smoothstep(
                0.15,
                0.5,
                0.5 + 0.5 * Noise::value(self.cliff_seed, 0).at(x / 1400.0, 3.7),
            )
        };
        let tall = if self.downs { 150.0 } else { 95.0 };
        let cliff = cliffness
            * (tall + 25.0 * Noise::value(s, 0).at(x / 300.0, 1.0))
            * smoothstep(0.0, 45.0, inland);
        let shore = 6.0 * smoothstep(0.0, 120.0, inland) + 22.0 * smoothstep(80.0, 700.0, inland);
        let hills = (fbm(x / 900.0, z / 900.0, 5, s ^ 0x11) * 0.5 + 0.5)
            * 140.0
            * smoothstep(100.0, 900.0, inland);
        let dz = z - self.ridge_line(x);
        let crest = 360.0 + 260.0 * ridged(x / 1300.0, z / 1300.0, 4, s ^ 0x22);
        // A steep sea-facing (south) scarp and a gentler back slope.
        let width = if dz > 0.0 { 520.0 } else { 900.0 };
        let ridge = crest * (-(dz / width) * (dz / width)).exp();
        let peaks =
            ridged(x / 520.0, z / 520.0, 3, s ^ 0x33) * 90.0 * smoothstep(200.0, 1500.0, inland);
        let mut h = if self.downs {
            shore + cliff + hills * 0.8 + ridge * 0.3 + peaks * 0.15
        } else {
            shore + cliff + hills + ridge + peaks
        };
        // The river valley cuts through the ridge and opens at the sea.
        let dv = (x - self.river(z)).abs();
        let valley = (-(dv / 330.0) * (dv / 330.0)).exp();
        let floor = 2.0 + 0.004 * inland.max(0.0);
        h = h * (1.0 - 0.92 * valley) + floor * 0.92 * valley;
        let channel = (-(dv / 22.0) * (dv / 22.0)).exp();
        h = h * (1.0 - channel) + (-1.5) * channel;
        h + fbm(x / 120.0, z / 120.0, 3, s ^ 0x44) * 6.0 * smoothstep(0.0, 200.0, inland)
    }

    /// The heights, the slopes and the woods of the baked square, each on
    /// the process's share of the cores.
    fn bake(&mut self) {
        let lo = Vec2::splat(-HALF);
        let me = &*self;
        let Ok(heights) = Grid::bake(lo, CELL, GRID, GRID, |p| me.shape(p.x, p.y)) else {
            return;
        };
        // The slope over 4 cells either side (held to the square at its edges).
        let r = 4;
        let h = |i: usize, j: usize| {
            let at = heights.get(i.min(GRID - 1), j.min(GRID - 1));
            at.copied().unwrap_or(0.0)
        };
        let Ok(slopes) = heights.derive(|i, j| {
            let dx = h(i + r, j) - h(i.saturating_sub(r), j);
            let dz = h(i, j + r) - h(i, j.saturating_sub(r));
            Vec2::new(dx, dz) / (2.0 * r as f32 * CELL)
        }) else {
            return;
        };
        let seed = self.seed;
        let Ok(wood) = heights.derive(|i, j| {
            let p = heights.point(i, j);
            let (x, z) = (p.x, p.y);
            let h = h(i, j);
            let steep = slopes.get(i, j).map_or(0.0, |s| s.length());
            let n = fbm(x / 420.0, z / 420.0, 4, seed ^ 0x77) * 0.5 + 0.5;
            let near_river = (x - me.river(z)).abs() < 70.0 && h > 1.0;
            let ok = h > 8.0 && h < 520.0 && steep < 0.75;
            if (ok && n > 0.52) || (near_river && n > 0.35) {
                (((n - 0.35) * 600.0).clamp(1.0, 255.0)) as u8
            } else {
                0
            }
        }) else {
            return;
        };
        (self.heights, self.slopes, self.wood) = (heights, slopes, wood);
    }

    /// Ground or sea-floor height, metres. Beyond the baked map the
    /// landscape is worked out directly (slower, but only far rings need it).
    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.heights
            .at(Vec2::new(x, z))
            .unwrap_or_else(|| self.shape(x, z))
    }

    /// The ground or the sea surface, whichever is higher.
    pub fn surface(&self, x: f32, z: f32) -> f32 {
        self.height(x, z).max(0.0)
    }

    fn slope(&self, x: f32, z: f32) -> (f32, f32) {
        self.slopes
            .at(Vec2::new(x, z))
            .map_or((0.0, 0.0), |s| (s.x, s.y))
    }

    /// 0..1 tree cover.
    pub fn woodland(&self, x: f32, z: f32) -> f32 {
        let cell = self.wood.cell_of(Vec2::new(x, z));
        cell.and_then(|((i, j), _)| self.wood.get(i, j))
            .map_or(0.0, |w| f32::from(*w) / 255.0)
    }

    pub fn ground(&self, x: f32, z: f32) -> Ground {
        let h = self.height(x, z);
        if h <= 0.0 {
            return Ground::Sea;
        }
        let (dx, dz) = self.slope(x, z);
        let steep = (dx * dx + dz * dz).sqrt();
        let inland = self.coast(x) - z;
        if steep > 0.9 {
            Ground::Rock
        } else if h > 560.0 {
            Ground::Scree
        } else if inland < 70.0 && h < 9.0 {
            Ground::Beach
        } else if (x - self.river(z)).abs() < 160.0 && h < 7.0 {
            Ground::Reeds
        } else if self.woodland(x, z) > 0.0 {
            Ground::Wood
        } else {
            Ground::Meadow
        }
    }

    /// The colour of the ground before light and haze.
    pub fn albedo(&self, x: f32, z: f32, h: f32, n: Vec3) -> u32 {
        let p = &self.palette;
        let speck = 0.5 + 0.5 * Noise::value(self.seed ^ 5, 0).at(x / 23.0, z / 23.0);
        let c = match self.ground(x, z) {
            Ground::Sea => p.sea_shallow,
            Ground::Beach => mix(p.sand, 0xFFFFFF, speck * 0.15),
            Ground::Reeds => mix(p.reeds, p.sand, speck * 0.4),
            Ground::Meadow => mix(p.meadow, mix(p.meadow, p.sand, 0.5), speck * 0.6),
            Ground::Wood => mix(p.wood, 0x000000, speck * 0.35),
            Ground::Rock => mix(p.rock, 0x2A2420, speck * 0.4),
            Ground::Scree => mix(p.rock, 0xC8C0B8, 0.3 + speck * 0.2),
        };
        // Snow on high, flat-ish ground in cold seasons.
        let snowline = 620.0 - p.snow * 520.0;
        let snow =
            smoothstep(snowline, snowline + 80.0, h + speck * 40.0) * smoothstep(0.55, 0.85, n.y);
        mix(c, 0xF4F6FA, snow * p.snow.min(1.0))
    }

    fn seed_thermals(&mut self) {
        // Thermal sites: warm, open, sun-facing ground.
        let mut sites = Vec::new();
        let mut rng = Rng::new(self.seed ^ 0x7E);
        let mut tries = 0;
        while sites.len() < 60 && tries < 4000 {
            tries += 1;
            let x = rng.range(-HALF * 0.85, HALF * 0.85);
            let z = rng.range(-HALF * 0.85, HALF * 0.6);
            let h = self.height(x, z);
            if h < 6.0 {
                continue;
            }
            let n = ::world::terrain::Ground::normal(&*self, x, z);
            let heat = (n.dot(self.sun) * 1.2 - 0.2) * (1.0 - 0.6 * self.woodland(x, z));
            if heat > 0.55 {
                sites.push((x, z, heat));
            }
        }
        self.sites = sites;
        let count = pick([16.0, 22.0, 12.0, 6.0], self.season) as usize;
        self.thermals = (0..count).map(|_| self.new_thermal(true)).collect();
    }

    fn new_thermal(&mut self, any_age: bool) -> Thermal {
        let i = self.rng.below(self.sites.len());
        let (x, z, heat) = self.sites.get(i).copied().unwrap_or((0.0, 0.0, 0.6));
        let life = self.rng.range(180.0, 420.0);
        let peak = pick([2.6, 3.4, 2.0, 1.4], self.season)
            * (0.6 + 0.6 * heat)
            * self.rng.range(0.7, 1.25);
        Thermal {
            x,
            z,
            base: self.surface(x, z),
            radius: self.rng.range(55.0, 120.0),
            peak,
            age: if any_age {
                self.rng.range(0.0, life * 0.8)
            } else {
                0.0
            },
            life,
        }
    }

    /// Moves the weather on: thermals drift downwind, age, die and are reborn.
    pub fn step(&mut self, dt: f32) {
        self.time += dt;
        if self.calm {
            return;
        }
        let drift = self.wind * 0.7;
        let mut reborn = Vec::new();
        for (i, t) in self.thermals.iter_mut().enumerate() {
            t.age += dt;
            t.x += drift.x * dt;
            t.z += drift.z * dt;
            if t.age > t.life {
                reborn.push(i);
            }
        }
        for i in reborn {
            let fresh = self.new_thermal(false);
            if let Some(t) = self.thermals.get_mut(i) {
                *t = fresh;
            }
        }
    }

    /// The breeze at height `agl` above the surface: a log profile, stronger
    /// over the smooth sea. At these wind speeds the shear (about a quarter
    /// of the 10 m wind between 1 and 15 m) is too weak for a skua or gull to
    /// live on dynamic soaring; an albatross's glide ratio would be needed.
    fn breeze(&self, x: f32, z: f32, agl: f32) -> Vec3 {
        let over_sea = self.height(x, z) <= 0.0;
        let z0 = if over_sea { 0.0002 } else { 0.08 };
        let h = agl.clamp(0.5, 400.0);
        let profile = ((h + z0) / z0).ln() / ((10.0 + z0) / z0).ln();
        self.wind * profile.clamp(0.0, 1.7)
    }

    /// Vertical air from all thermals at `p`.
    pub fn thermal_lift(&self, p: Vec3, agl: f32) -> f32 {
        if p.y > CLOUD_BASE + 150.0 {
            return 0.0;
        }
        let base = smoothstep(0.0, 60.0, agl);
        let top = 1.0 - smoothstep(CLOUD_BASE - 80.0, CLOUD_BASE + 150.0, p.y);
        let mut w = 0.0;
        for t in &self.thermals {
            let (cx, cz) = t.centre_at(p.y, self.wind);
            let (dx, dz) = (p.x - cx, p.z - cz);
            let r2 = (dx * dx + dz * dz) / (t.radius * t.radius);
            if r2 > 9.0 {
                continue;
            }
            // A core with a ring of sinking air around it (Allen-style).
            w += t.strength() * (1.0 - r2 * 0.55) * (-r2).exp();
        }
        w * base * top
    }

    /// Ridge lift: the wind pushed up the slope, w = U . grad h, fading with
    /// height. The lee side sinks, less strongly.
    fn ridge_lift(&self, p: Vec3, wind: Vec3, agl: f32) -> f32 {
        let (dx, dz) = self.slope(p.x, p.z);
        let w = wind.x * dx + wind.z * dz;
        let w = if w > 0.0 { w } else { w * 0.5 };
        let ground = self.height(p.x, p.z);
        let reach = 90.0 + 0.5 * ground.max(0.0);
        w * (-agl / reach).exp()
    }

    /// The air's velocity at `p`, m/s.
    pub fn air(&self, p: Vec3) -> Vec3 {
        if self.calm {
            return vec3(0.0, 0.0, 0.0);
        }
        let ground = self.surface(p.x, p.z);
        let agl = (p.y - ground).max(0.0);
        let mut u = self.breeze(p.x, p.z, agl);
        let t = self.time;
        let near = smoothstep(0.0, 40.0, agl);
        let mut eddy = vec3(0.0, 0.0, 0.0);
        for m in &self.modes {
            eddy += m.k_cross_a * (m.k.dot(p) + m.omega * t + m.phase).cos();
        }
        // Eddies are flattened near the ground: the air cannot blow into it.
        u += vec3(eddy.x, eddy.y * near, eddy.z) * (0.4 + 0.6 * near);
        u.y += self.ridge_lift(p, u, agl) + self.thermal_lift(p, agl);
        u
    }

    /// Where the nearest live thermal is, from `p`: (centre at p's height, strength).
    pub fn nearest_thermal(&self, p: Vec3) -> Option<(Vec3, f32)> {
        self.thermals
            .iter()
            .filter(|t| t.vigour() > 0.3)
            .map(|t| {
                let (x, z) = t.centre_at(p.y, self.wind);
                (vec3(x, p.y, z), t.strength())
            })
            .min_by(|a, b| {
                let da = (a.0 - p).length();
                let db = (b.0 - p).length();
                da.total_cmp(&db)
            })
    }

    /// A good soaring line along the ridge's windward face at this x.
    pub fn ridge_face(&self, x: f32) -> Vec3 {
        let z = self.ridge_line(x) + 380.0;
        vec3(x, self.height(x, z) + 70.0, z)
    }

    /// The highest point of the ridge near this x, for nests and eyries.
    pub fn crag(&self, x: f32) -> Vec3 {
        let mut best = vec3(x, 0.0, self.ridge_line(x));
        for i in 0..40 {
            let z = self.ridge_line(x) - 300.0 + i as f32 * 20.0;
            let h = self.height(x, z);
            if h > best.y {
                best = vec3(x, h, z);
            }
        }
        best
    }

    /// A point over the sea off the river mouth.
    pub fn sea_point(&self, dx: f32, out: f32) -> Vec3 {
        let x = self.river(self.coast(-350.0)) + dx;
        vec3(x, 0.0, self.coast(x) + out)
    }

    /// The river mouth, at the shore.
    pub fn mouth(&self) -> Vec3 {
        let mut z = self.coast(-350.0);
        let mut x = self.river(z);
        for _ in 0..4 {
            z = self.coast(x);
            x = self.river(z);
        }
        vec3(x, 0.0, z)
    }
}

fn palette_for(season: usize, rng: &mut Rng) -> Palette {
    let shift = rng.range(-0.08, 0.08);
    let tint = |c: u32| {
        mix(
            c,
            if shift > 0.0 { 0xFFB060 } else { 0x6080FF },
            shift.abs(),
        )
    };
    match season {
        0 => Palette {
            sun: 0xFFF2D8,
            zenith: tint(0x2E62B8),
            horizon: tint(0xBFD6EE),
            haze: tint(0xB8C8DC),
            sea_deep: 0x0B2E48,
            sea_shallow: 0x2C7C88,
            meadow: 0x5E9A3C,
            wood: 0x2C5A2A,
            rock: 0x7A7268,
            sand: 0xD8C8A0,
            reeds: 0x8A9A50,
            snow: 0.25,
        },
        1 => Palette {
            sun: 0xFFF6E0,
            zenith: tint(0x2858B0),
            horizon: tint(0xC8DCF0),
            haze: tint(0xC4D2E2),
            sea_deep: 0x0A3050,
            sea_shallow: 0x2A8A90,
            meadow: 0x7A9A40,
            wood: 0x2E5428,
            rock: 0x847A6C,
            sand: 0xE2D2A8,
            reeds: 0x9AA058,
            snow: 0.0,
        },
        2 => Palette {
            sun: 0xFFD8A0,
            zenith: tint(0x34508C),
            horizon: tint(0xE8C8A0),
            haze: tint(0xD8BC9C),
            sea_deep: 0x10283C,
            sea_shallow: 0x3A6A70,
            meadow: 0x9A8A48,
            wood: 0x8A4A1E,
            rock: 0x6E665E,
            sand: 0xCCB890,
            reeds: 0xA88A50,
            snow: 0.1,
        },
        _ => Palette {
            sun: 0xFFE0C8,
            zenith: tint(0x3A4A78),
            horizon: tint(0xD8D0D4),
            haze: tint(0xC8C8D0),
            sea_deep: 0x12222E,
            sea_shallow: 0x42606A,
            meadow: 0x7A7E60,
            wood: 0x34402E,
            rock: 0x6A6870,
            sand: 0xB8B0A0,
            reeds: 0x8A8060,
            snow: 1.0,
        },
    }
}

/// The valley as a bird feels it: its normal over 6 m either side.
impl ::world::terrain::Ground for World {
    fn height(&self, x: f32, z: f32) -> f32 {
        World::height(self, x, z)
    }

    fn span(&self) -> f32 {
        6.0
    }
}
