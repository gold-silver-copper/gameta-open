//! The ground's height at any point: the one function both the renderer and
//! the physics sample.
//!
//! The baked 32 m grid gives the land's shape through a spline that passes
//! through every sample, so one-cell river beds and cliffs keep their depth.
//! On top lies detail that follows what is there: rough worn crags and ledges
//! on bare rock, soft swells on soil, gullies down dry soft slopes, dunes in
//! blown sand, and river channels cut along their lines. Flats under sand,
//! flood gravel or lake clay stay flat, and nothing stands in water.
//!
//! Every frequency is bounded: nothing has a wavelength under two `FINEST`
//! cells, and patterns are laid along frames anchored per bake cell, so their
//! scale is their own however far from the origin they lie. A coarser
//! `footprint` fades out what it cannot carry instead of aliasing it. A mesh
//! of 1 m cells still cuts corners off the finest bumps by up to about
//! 0.15 m; at 0.5 m it follows them within a few centimetres.

use crate::borrego_world::climate::{SAND_RANGE, SOIL_RANGE};
use crate::borrego_world::geology::{CONGLOMERATE, LIMESTONE, MUDSTONE, SANDSTONE, SHALE};
use crate::borrego_world::town::Town;
use crate::borrego_world::{CELL, World};
use glam::{Vec2, Vec3, Vec4};
use seed::Noise;
use seed::num::smoothstep;

/// The finest detail cell, metres: the ground holds no wavelength under twice
/// this.
pub const FINEST: f32 = 1.0;
const DETAIL_OCTAVES: u32 = 8;
const DETAIL_SEED: u64 = 977;
/// How far bare rock's relief is drawn into crests, and how worn they are.
const CRAG_SHARE: f32 = 0.7;
const CREST_ROUNDING: f32 = 0.03;
/// How far a river's surface lies below its banks.
pub(crate) const FREEBOARD: f32 = 0.3;
/// Length of a dune from crest to crest, and the tallest a slip face as steep
/// as sand stands lets one be, metres.
const DUNE_LENGTH: f32 = 110.0;
const DUNE_TALLEST: f32 = 11.0;
/// A ledge's riser spans at least this many cells of the footprint across the
/// ground, so a mesh of that spacing draws it and a wheel meets what is drawn.
const RISER_CELLS: f32 = 8.0;
/// Spacing of the largest gullies in badlands, and their depth, metres.
const GULLY_SPACING: f32 = 30.0;
const GULLY_DEPTH: f32 = 7.0;
/// How far gully crests are worn round.
const GULLY_ROUNDING: f32 = 0.12;
/// The mean of one gully pattern (measured over two million points), taken
/// off so that blending patterns keeps the ground at its height.
const GULLY_MIDDLE: f32 = 0.54;

/// How far a climate of this moisture (the site map's byte, 0 to 1) is
/// desert, 0 to 1. It ends before ground starts to read damp (0.35), so a mild
/// climate is neither.
pub(crate) fn parched(moisture: f32) -> f32 {
    1.0 - smoothstep(0.2, 0.34, moisture)
}

/// The bake cell at or below `p` (counting from cell centres) and how far
/// across it `p` lies, 0 to 1 each way. The fraction is taken before the
/// offset to the map's corner is added, so it is as exact as `p` itself:
/// adding 32 km first would round every position to 4 mm.
pub(crate) fn locate(p: Vec2) -> ([i64; 2], Vec2) {
    let g = within(p) / CELL - 0.5;
    let f = g.floor();
    let corner = (crate::borrego_world::BAKE_SIZE / 2) as i64;
    ([f.x as i64 + corner, f.y as i64 + corner], g - f)
}

/// `p` brought inside twice the map's reach, beyond which all is clamped sea
/// floor anyway, so no position, however large or not a number, can overflow
/// what is computed from it.
pub(crate) fn within(p: Vec2) -> Vec2 {
    let reach = Vec2::splat(crate::borrego_world::WORLD_SIZE);
    // `f32::max` and `min` pass over NaN, so it lands on an edge.
    p.max(-reach).min(reach)
}

/// The bake cell `p` lies in, counted from the map's corner.
pub(crate) fn containing_cell(p: Vec2) -> [i64; 2] {
    let g = (within(p) / CELL).floor();
    let corner = (crate::borrego_world::BAKE_SIZE / 2) as i64;
    [g.x as i64 + corner, g.y as i64 + corner]
}

/// The four cells around a point, `(0,0), (1,0), (0,1), (1,1)` from
/// `locate`, with their bilinear weights.
pub(crate) fn corners(p: Vec2) -> [([i64; 2], f32); 4] {
    let ([x, z], t) = locate(p);
    [
        ([x, z], (1.0 - t.x) * (1.0 - t.y)),
        ([x + 1, z], t.x * (1.0 - t.y)),
        ([x, z + 1], (1.0 - t.x) * t.y),
        ([x + 1, z + 1], t.x * t.y),
    ]
}

fn bilinear(p: Vec2, value: impl Fn(i64, i64) -> f32) -> f32 {
    corners(p)
        .into_iter()
        .map(|([x, z], w)| w * value(x, z))
        .sum()
}

/// A baked map of four bytes a cell, blended between cells.
pub(crate) fn filtered(map: &[u8], p: Vec2) -> Vec4 {
    corners(p)
        .into_iter()
        .map(|(cell, w)| w * texel(map, cell))
        .sum()
}

/// One cell of a four-byte map, each byte as 0 to 1.
pub(crate) fn texel(map: &[u8], [x, z]: [i64; 2]) -> Vec4 {
    let at = cell_index(x, z) * 4;
    let byte = |k: usize| map.get(at + k).copied().unwrap_or(0) as f32 / 255.0;
    Vec4::new(byte(0), byte(1), byte(2), byte(3))
}

/// Index of a cell, clamped to the map.
pub(crate) fn cell_index(x: i64, z: i64) -> usize {
    let last = crate::borrego_world::BAKE_SIZE as i64 - 1;
    z.clamp(0, last) as usize * crate::borrego_world::BAKE_SIZE + x.clamp(0, last) as usize
}

/// Catmull-Rom weights for one axis.
fn spline(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        (-t3 + 2.0 * t2 - t) * 0.5,
        (3.0 * t3 - 5.0 * t2 + 2.0) * 0.5,
        (-3.0 * t3 + 4.0 * t2 + t) * 0.5,
        (t3 - t2) * 0.5,
    ]
}

/// The slope of `spline` at `t`.
fn spline_slope(t: f32) -> [f32; 4] {
    let t2 = t * t;
    [
        (-3.0 * t2 + 4.0 * t - 1.0) * 0.5,
        (9.0 * t2 - 10.0 * t) * 0.5,
        (-9.0 * t2 + 8.0 * t + 1.0) * 0.5,
        (3.0 * t2 - 2.0 * t) * 0.5,
    ]
}

/// The smooth baked surface at a point.
pub(crate) struct Base {
    pub height: f32,
    pub water: f32,
    /// Steepness, rise over run.
    pub slope: f32,
}

/// The nearest river line.
#[derive(Clone, Copy)]
pub(crate) struct River {
    pub distance: f32,
    /// Half the river's width; zero where no river is near.
    pub half: f32,
}

impl River {
    /// How much of a river there is here, 0 to 1. The narrowest river is
    /// 1.2 m across its half; one fading out (see `World::river`) takes its
    /// channel with it gradually, so the ground has no step where it ends.
    pub(crate) fn presence(self) -> f32 {
        smoothstep(0.0, 1.2, self.half)
    }

    /// How much of the channel a mesh of `cell` spacing draws, 0 to 1: its
    /// presence, faded out where it is narrower than two cells.
    fn drawn(self, cell: f32) -> f32 {
        let width = 2.8 * self.half.max(0.0) + 2.0;
        (width / (2.0 * cell)).log2().clamp(0.0, 1.0) * self.presence()
    }

    /// How far the channel drops below the ground around it, at `cell`.
    fn cut(self, cell: f32) -> f32 {
        let depth = 0.33 * (self.half.max(0.0) / 1.5).powf(0.89);
        self.drawn(cell)
            * (FREEBOARD + depth)
            * (1.0 - smoothstep(0.6 * self.half, 1.4 * self.half + 1.0, self.distance))
    }

    /// Detail fades towards a river, so no bump stands in the water.
    fn calm(self) -> f32 {
        1.0 - self.presence() * (1.0 - smoothstep(self.half, self.half + 24.0, self.distance))
    }
}

/// Desert ground at a point.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Desert {
    /// Depth of blown sand, metres.
    pub sand: f32,
    /// Shares of the bed of a wash, the clay of a dry lake and desert pavement.
    pub wash: f32,
    pub playa: f32,
    pub pavement: f32,
}

impl Desert {
    /// How much of the ground lies flat under sand, flood gravel or lake clay,
    /// where the rock's relief is buried.
    fn buried(self) -> f32 {
        smoothstep(0.2, 2.0, self.sand)
            .max(self.wash)
            .max(self.playa)
    }
}

/// Dunes in blown sand `depth` metres deep, with the wind blowing towards
/// `wind`: ridges across it with a long gentle back and a steep slip face,
/// wandering along their crests, broken into separate dunes where sand is
/// thin. They start from nothing as the sand deepens, so there is no step.
/// Where `cell` is too coarse for the slip face, they flatten to their mean,
/// keeping the sand's volume.
fn dune(p: Vec2, wind: Vec2, depth: f32, cell: f32) -> f32 {
    let sheet = (2.0 * depth - 0.1).clamp(0.0, DUNE_TALLEST);
    if sheet <= 0.0 {
        return 0.0;
    }
    let s = p.dot(wind);
    let t = p.dot(wind.perp());
    let along = s + 30.0 * Noise::value(0, DETAIL_SEED + 40).at(t / 230.0, s / 410.0);
    let f = (along / DUNE_LENGTH).rem_euclid(1.0);
    let crest = 0.75;
    let fine = (DUNE_LENGTH * (1.0 - crest) / (2.0 * cell))
        .log2()
        .clamp(0.0, 1.0);
    let shape = if f < crest {
        0.5 - 0.5 * (std::f32::consts::PI * f / crest).cos()
    } else {
        0.5 + 0.5 * (std::f32::consts::PI * (f - crest) / (1.0 - crest)).cos()
    };
    let whole = smoothstep(
        -0.35,
        0.35,
        Noise::value(0, DETAIL_SEED + 41).at(t / 150.0, s / 260.0) + 0.12 * depth - 0.3,
    );
    sheet * whole * (0.5 + fine * (shape - 0.5))
}

/// Beds crop out in stretches along the hillside, not in unbroken lines.
fn outcrop(p: Vec2) -> f32 {
    smoothstep(
        -0.25,
        0.3,
        Noise::value(0, DETAIL_SEED + 16).at(p.x / 90.0, p.y / 90.0),
    )
}

/// Where beds `bed` metres thick crop out at height `coord` through their
/// layering, hard layers stand as ledges over soft ones: the slope is remapped
/// to stairs. `slope` is how fast `coord` changes across the ground. Each
/// riser is kept at least `RISER_CELLS` cells of `cell` wide on the ground,
/// taking more of the tread where the layering is steep; where even most of
/// the tread is too narrow, the ledges fade. The height offset.
fn ledge(coord: f32, bed: f32, cell: f32, slope: f32) -> f32 {
    if bed > 20.0 {
        return 0.0;
    }
    let tread = (bed * 3.0).clamp(4.0, 16.0);
    let needed = RISER_CELLS * cell * slope / tread;
    let riser = needed.clamp(0.3, 0.85);
    let fade =
        (tread / (cell * 2.0)).log2().clamp(0.0, 1.0) * (1.0 - smoothstep(0.6, 0.85, needed));
    let t = coord / tread;
    let f = t - t.floor();
    // Every bed has its own strength: most weather back, a few stand out.
    let strong = seed::unit(seed::cell(0, 211, t.floor() as i32, 7));
    let stand = smoothstep(0.5, 0.9, strong);
    let rise = smoothstep(0.85 - riser, 0.85, f);
    fade * stand * tread * (rise - f) * 0.7
}

/// Where a point lies in the frame of gullies laid along `down`, in units of
/// the largest gullies' spacing across and length along.
fn gully_frame(p: Vec2, down: Vec2) -> Vec2 {
    Vec2::new(
        p.dot(down.perp()) / GULLY_SPACING,
        p.dot(down) / (GULLY_SPACING * 3.0),
    )
}

/// Gullies laid along one fixed fall `down`: straight down it, round-crested
/// between them, in two sizes, fading out below `cell`. Measured from the
/// world's origin along a direction the same over a whole bake cell, so their
/// scale is their own and neighbouring cells' gullies line up.
fn gully_pattern(p: Vec2, down: Vec2, cell: f32) -> f32 {
    let (a, b) = (p.dot(down.perp()), p.dot(down));
    let mut height = 0.0;
    let (mut width, mut amp) = (GULLY_SPACING, 1.0);
    for k in 0..2 {
        let fade = (width / (cell * 2.0)).log2().clamp(0.0, 1.0);
        let n = Noise::value(0, DETAIL_SEED + 50 + k).at(a / width, b / (width * 3.0));
        // Crests worn round, gullies cut to a V.
        let round = (n * n + GULLY_ROUNDING).sqrt();
        height += fade * amp * (GULLY_MIDDLE - round);
        width *= 0.45;
        amp *= 0.25;
    }
    height
}

/// Smooth weights of the four cells around `p`, in `corners` order: the blend
/// has no crease where it crosses a cell's centre.
fn smooth_weights(p: Vec2) -> [f32; 4] {
    let (_, t) = locate(p);
    let s = t * t * (Vec2::splat(3.0) - 2.0 * t);
    [
        (1.0 - s.x) * (1.0 - s.y),
        s.x * (1.0 - s.y),
        (1.0 - s.x) * s.y,
        s.x * s.y,
    ]
}

/// Sandstone, shale, limestone, conglomerate and mudstone, from a cell's
/// packed rock.
fn soft(packed: f32) -> f32 {
    let id = (packed / 64.0) as u32;
    if matches!(id, SANDSTONE | SHALE | LIMESTONE | CONGLOMERATE | MUDSTONE) {
        1.0
    } else {
        0.0
    }
}

impl World {
    /// Ground height at a point, metres, with all its detail: what the physics
    /// collides with and the nearest meshes draw.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.surface(x, z, FINEST)
    }

    /// The ground's unit normal at a point, from the slope of [`World::height`].
    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        self.normal_at(x, z, FINEST)
    }

    /// Ground height with detail down to `footprint` metres: detail finer
    /// than a mesh of that spacing can carry fades out instead of aliasing.
    /// At `FINEST` or below this is [`World::height`].
    pub fn surface(&self, x: f32, z: f32, footprint: f32) -> f32 {
        self.surface_with(self.town.as_ref(), x, z, footprint)
    }

    /// [`World::surface`] with `town` laid on the land: graded smooth where
    /// it says so, sidewalks a curb higher. The curb fades out of meshes too
    /// coarse to carry its ramp.
    pub(crate) fn surface_with(&self, town: Option<&Town>, x: f32, z: f32, footprint: f32) -> f32 {
        let cell = footprint.max(FINEST);
        let p = within(Vec2::new(x, z));
        let g = self.base(p);
        let grade = town.and_then(|t| t.grade(p)).unwrap_or_default();
        let raise = grade.raise * (1.0 - smoothstep(1.0, 4.0, cell));
        if grade.level >= 1.0 {
            return g.height + raise;
        }
        let wild = self.wild(p, &g, cell);
        wild + grade.level * (g.height - wild) + raise
    }

    /// The land's own surface at `footprint` `cell`, with all its relief.
    fn wild(&self, p: Vec2, g: &Base, cell: f32) -> f32 {
        let river = self.river(p);
        let soil = self.soil(p);
        let bare = 1.0 - smoothstep(0.1, 0.9, soil);
        let desert = self.desert(p);
        let sand = river.calm() * dune(p, self.wind(), desert.sand, cell);
        let open = 1.0 - desert.buried();
        let calm = river.calm() * open;
        let bad = self.badland(g, soil, p) * calm;
        let cut = if bad > 0.0 {
            bad * self.gullies(p, cell)
        } else {
            0.0
        };
        // How much rock and soil relief shows here: none under water, at the
        // shore, by rivers, under sand, gravel or clay, or in badlands.
        let shown = smoothstep(0.0, 6.0, g.height)
            * (1.0 - smoothstep(-7.0, -2.0, g.water))
            * calm
            * (1.0 - bad);
        let amount = shown * smoothstep(0.015, 0.3, g.slope) * (0.3 + 0.7 * bare);
        // Long wavelengths only break up bare crags; elsewhere they would
        // compete with the valleys the bake carved.
        let crag = bare * smoothstep(0.3, 0.7, g.slope) * open;
        let mut relief = 0.0;
        if amount > 0.0 {
            let (mut sum, mut d) = (0.0, Vec2::ZERO);
            let (mut wavelength, mut amplitude) = (128.0f32, 16.0f32);
            for octave in 0..DETAIL_OCTAVES {
                if wavelength <= cell * 2.0 {
                    break;
                }
                let fade = (wavelength / (cell * 2.0)).log2().clamp(0.0, 1.0);
                let (n, nx, nz) = Noise::value(0, DETAIL_SEED + u64::from(octave))
                    .sloped(p.x / wavelength, p.y / wavelength);
                let reach = if octave < 2 { crag } else { 1.0 };
                // Bare rock breaks along worn crests; soil lies in soft swells.
                let round = (n * n + CREST_ROUNDING).sqrt();
                let shape = n + CRAG_SHARE * crag * (1.0 - 2.0 * round - n);
                let bend = 1.0 + CRAG_SHARE * crag * (-2.0 * n / round - 1.0);
                d += Vec2::new(nx, nz) * bend * reach;
                sum += reach * fade * amplitude * shape / (1.0 + 0.06 * (1.0 - crag) * d.dot(d));
                wavelength *= 0.5;
                amplitude *= 0.5;
            }
            relief = amount * sum;
        }
        let ledged = shown * crag;
        let stairs = if ledged > 0.0 {
            ledged * outcrop(p) * self.ledges(p, cell)
        } else {
            0.0
        };
        g.height + relief + stairs + sand + cut - river.cut(cell)
    }

    /// The unit normal of [`World::surface`] at `footprint`, by central
    /// differences: a step a quarter of the finest wavelength left in it.
    pub fn normal_at(&self, x: f32, z: f32, footprint: f32) -> Vec3 {
        let h = 0.25 * footprint.max(FINEST);
        let dx = self.surface(x + h, z, footprint) - self.surface(x - h, z, footprint);
        let dz = self.surface(x, z + h, footprint) - self.surface(x, z - h, footprint);
        Vec3::new(-dx, 2.0 * h, -dz).normalize_or(Vec3::Y)
    }

    /// The height of the water standing at a point, if any: the sea, a lake
    /// or a river. A river's surface lies below its banks by the same share
    /// of the freeboard as its channel is cut at full detail, so a river
    /// fading out sinks no deeper than its bed. Water stands only where it
    /// lies above the ground [`World::height`] gives, so it is never drawn
    /// or felt underground.
    pub fn water(&self, x: f32, z: f32) -> Option<f32> {
        let p = within(Vec2::new(x, z));
        let g = self.base(p);
        let river = self.river(p);
        let level = if g.water > 0.0 {
            g.height + g.water
        } else if g.height < 0.0 {
            0.0
        } else if river.distance < river.half {
            g.height - FREEBOARD * river.drawn(FINEST)
        } else {
            return None;
        };
        (level >= self.height(p.x, p.y)).then_some(level)
    }

    /// The smooth baked surface at a point.
    pub(crate) fn base(&self, p: Vec2) -> Base {
        let ([ix, iz], t) = locate(p);
        let (wx, wz) = (spline(t.x), spline(t.y));
        let (dx, dz) = (spline_slope(t.x), spline_slope(t.y));
        let (mut height, mut water, mut slope) = (0.0, 0.0, Vec2::ZERO);
        for (j, (w_z, d_z)) in wz.into_iter().zip(dz).enumerate() {
            for (i, (w_x, d_x)) in wx.into_iter().zip(dx).enumerate() {
                let (sx, sz) = (ix + i as i64 - 1, iz + j as i64 - 1);
                let h = self.height.at(sx, sz);
                height += h * w_x * w_z;
                water += self.water.at(sx, sz) * w_x * w_z;
                slope += h * Vec2::new(d_x * w_z, w_x * d_z);
            }
        }
        Base {
            height,
            water,
            slope: slope.length() / CELL,
        }
    }

    /// The nearest river line, from the blended river map. The stored vector
    /// stays exact between cells however thin the river is; the stored
    /// distance fades out the false channel that the vectors of two rivers
    /// blend into halfway between them, smoothly so the ground has no step.
    pub(crate) fn river(&self, p: Vec2) -> River {
        let mut blend = [0.0f32; 4];
        for ([x, z], w) in corners(p) {
            let texel = self
                .rivers
                .texels
                .get(cell_index(x, z))
                .copied()
                .unwrap_or_default();
            for (sum, value) in blend.iter_mut().zip(texel) {
                *sum += w * value;
            }
        }
        let [to_x, to_z, half, far] = blend;
        River {
            distance: to_x.hypot(to_z),
            // Over the same 24 m as the calm around a river, so what the
            // calm holds down (dunes metres tall) rises no steeper.
            half: half * (1.0 - smoothstep(CELL * 0.75 + half, CELL * 1.5 + half, far)),
        }
    }

    /// Depth of loose ground over rock, metres.
    pub(crate) fn soil(&self, p: Vec2) -> f32 {
        let v = filtered(&self.cover.plants, p).w;
        v * v * SOIL_RANGE
    }

    /// Desert ground at a point.
    pub(crate) fn desert(&self, p: Vec2) -> Desert {
        let v = filtered(&self.cover.ground, p);
        Desert {
            sand: v.x * v.x * SAND_RANGE,
            wash: v.y,
            playa: v.z,
            pavement: v.w,
        }
    }

    /// How rainy the climate is at a point, 0 (the driest desert) to 1, for
    /// tinting what grows.
    pub fn moisture(&self, x: f32, z: f32) -> f32 {
        filtered(&self.cover.site, Vec2::new(x, z)).z
    }

    /// The share of the ground at a point that is badlands: soft rock, or old
    /// fill `soil` metres deep, under a dry sky, which rain cuts into gullies
    /// down every slope.
    fn badland(&self, g: &Base, soil: f32, p: Vec2) -> f32 {
        let dry = parched(self.moisture(p.x, p.y));
        // Old basin fill lifted into slopes gullies like the soft beds under it.
        let soft = self.softness(p).max(smoothstep(1.0, 5.0, soil));
        dry * soft * smoothstep(0.06, 0.2, g.slope) * smoothstep(0.0, 6.0, g.height)
    }

    /// How readily the rock gullies, blended between cells.
    pub(crate) fn softness(&self, p: Vec2) -> f32 {
        bilinear(p, |x, z| soft(self.fabric.at(x, z)))
    }

    /// The way a bake cell's ground falls: one fixed direction per cell.
    fn fall(&self, x: i64, z: i64) -> Vec2 {
        let h = &self.height;
        let g = Vec2::new(
            h.at(x + 1, z) - h.at(x - 1, z),
            h.at(x, z + 1) - h.at(x, z - 1),
        );
        g / g.length().max(1e-4)
    }

    /// Gullies running down every slope: each of the four nearest cells lays
    /// them along its own fall, blended smoothly. Patterns laid along the
    /// same fall line up and add as one; patterns along different falls are
    /// unrelated and partly cancel. The blend is divided by its own spread,
    /// from how far each pair's frames have drifted apart at this point, so
    /// gullies stand as deep at cell corners as at centres either way.
    fn gullies(&self, p: Vec2, cell: f32) -> f32 {
        let weights = smooth_weights(p);
        let mut falls = [Vec2::ZERO; 4];
        let mut sum = 0.0;
        for ((([x, z], _), w), fall) in corners(p).into_iter().zip(weights).zip(&mut falls) {
            *fall = self.fall(x, z);
            sum += w * gully_pattern(p, *fall, cell);
        }
        let mut spread = 0.0;
        for (wj, fj) in weights.iter().zip(&falls) {
            for (wk, fk) in weights.iter().zip(&falls) {
                // Value noise is unrelated a whole lattice step away.
                let apart = (gully_frame(p, *fj) - gully_frame(p, *fk)).abs();
                let related = (1.0 - apart.x).max(0.0) * (1.0 - apart.y).max(0.0);
                spread += wj * wk * related;
            }
        }
        sum / spread.max(1e-4).sqrt() * GULLY_DEPTH
    }

    /// Ledges where the rock's beds crop out. Each of the four nearest cells
    /// lays its own beds' stairs on the blended height through the layering,
    /// and the stairs are blended by the same weights, so the ground has no
    /// step where cells of different rock meet. Across a contact the
    /// layering means different things on each side, and the stairs fade.
    fn ledges(&self, p: Vec2, cell: f32) -> f32 {
        let s = &self.strata;
        let coord = bilinear(p, |x, z| s.at(x, z));
        // How fast the layering climbs across the ground, at most: each cell
        // takes the steeper of its two differences each way, which bounds how
        // fast the blended layering climbs on the cell edges it shares, and
        // the bounds are blended so they have no jumps.
        let slope = bilinear(p, |x, z| {
            let here = s.at(x, z);
            let steeper = |a: f32, b: f32| (a - here).abs().max((here - b).abs());
            Vec2::new(
                steeper(s.at(x + 1, z), s.at(x - 1, z)),
                steeper(s.at(x, z + 1), s.at(x, z - 1)),
            )
            .length()
                / CELL
        });
        corners(p)
            .into_iter()
            .map(|([x, z], w)| {
                let calm = 1.0 - smoothstep(64.0, 128.0, (s.at(x, z) - coord).abs());
                w * calm * ledge(coord, self.fabric.at(x, z) % 64.0, cell, slope)
            })
            .sum()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::borrego_world::bake::Grid;
    use crate::borrego_world::climate::Cover;
    use crate::borrego_world::geology::MATERIALS;
    use crate::borrego_world::river::RiverMap;
    use crate::borrego_world::{BAKE_SIZE, WORLD_SIZE};

    /// A world with something of everything in every cell, varying from cell
    /// to cell more wildly than any bake: hills, rock of every kind and bed,
    /// soil, climate, sand, washes, dry lakes and a river line through each
    /// cell's corner. If the ground has a step anywhere, it is here.
    pub fn rough_world() -> World {
        let n = BAKE_SIZE;
        let cells = n * n;
        let mut height = Grid::new(n);
        let (mut strata, mut fabric, mut water) = (Grid::new(n), Grid::new(n), Grid::new(n));
        let byte = |i: usize, k: u32| (seed::cell(5, 0, i as i32, k) >> 56) as u8;
        let mut cover = Cover {
            plants: vec![0; cells * 4],
            site: vec![0; cells * 4],
            ground: vec![0; cells * 4],
            wind: [0.6, 0.8],
        };
        let mut rivers = RiverMap::empty(cells);
        for i in 0..cells {
            let (x, z) = ((i % n) as f32, (i / n) as f32);
            let h = 60.0
                + 150.0 * Noise::value(0, 1).at(x / 9.0, z / 9.0)
                + 8.0 * Noise::value(0, 2).at(x, z);
            height.put(i, h);
            water.put(i, -12.0 + byte(i, 1) as f32 / 16.0);
            strata.put(i, h + 20.0 * Noise::value(0, 3).at(x / 5.0, z / 5.0));
            let id = byte(i, 2) as usize % MATERIALS;
            fabric.put(i, id as f32 * 64.0 + (byte(i, 3) % 30) as f32);
            for k in 0..4 {
                cover.plants[i * 4 + k] = byte(i, 10 + k as u32);
                cover.ground[i * 4 + k] = byte(i, 20 + k as u32);
            }
            cover.site[i * 4] = ((byte(i, 30) % 9) << 4) | (byte(i, 31) % 9);
            cover.site[i * 4 + 1] = byte(i, 32);
            cover.site[i * 4 + 2] = byte(i, 33) / 2;
            cover.site[i * 4 + 3] = byte(i, 34);
            let t = byte(i, 40) as f32;
            rivers.texels[i] = [t / 8.0 - 16.0, 10.0 - t / 12.0, 1.0 + t / 20.0, t / 4.0];
        }
        World {
            seed: 3,
            height,
            water,
            strata,
            fabric,
            cover,
            rivers,
            town: None,
        }
    }

    /// Points spread over a square `reach` metres out from the origin.
    fn spots(count: u32, reach: f32) -> impl Iterator<Item = Vec2> {
        (0..count).map(move |i| {
            let h = seed::cell(17, 9, i, 0);
            (Vec2::new((h & 0xffff) as f32, ((h >> 16) & 0xffff) as f32) / 32_768.0 - 1.0) * reach
        })
    }

    /// The ground is continuous: a millimetre over, it moves no more than its
    /// steepest slope allows, even where every map changes from cell to cell.
    /// A step would be a wall a wheel hits from nowhere. (Near the origin,
    /// where f32 positions are exact to well under a millimetre.)
    #[test]
    fn the_ground_has_no_steps() {
        let world = rough_world();
        // Steeper than any face this ground has, by a wide margin.
        let steepest = 10.0;
        let step = 0.001;
        for p in spots(200_000, 2_000.0) {
            for d in [Vec2::X, Vec2::Y] {
                let there = p + d * step;
                let rise = (world.height(there.x, there.y) - world.height(p.x, p.y)).abs();
                assert!(rise < steepest * step + 0.001, "{rise} m step at {p}");
            }
        }
    }

    /// Walking straight lines a millimetre at a time across every kind of
    /// boundary the rough world has (river banks, shores, sea level, the edge
    /// of badlands, sand and rock), the ground never jumps.
    #[test]
    fn the_ground_has_no_steps_along_a_line() {
        let world = rough_world();
        let step = 0.001;
        for (k, start) in spots(16, 1_500.0).enumerate() {
            let angle = k as f32 * 0.7;
            let d = Vec2::new(angle.cos(), angle.sin());
            let mut before = world.height(start.x, start.y);
            for i in 1..100_000 {
                let p = start + d * (i as f32 * step);
                let here = world.height(p.x, p.y);
                let rise = (here - before).abs();
                assert!(rise < 10.0 * step + 0.001, "{rise} m step at {p}");
                before = here;
            }
        }
    }

    /// Ledges fade with the rest of the rock's relief: walking up out of a
    /// lake across bare bedded rock, past where the relief starts to show,
    /// the ground never jumps.
    #[test]
    fn ledges_rise_out_of_the_water_without_a_step() {
        let mut world = landform(
            |at| 300.0 + 0.8 * at.x + 0.5 * at.y,
            SANDSTONE as f32 * 64.0 + 5.0,
            88,
        );
        let n = BAKE_SIZE;
        // Water from 12 m below the ground to above it, rising along x: the
        // relief starts where it lies 2 m below.
        let x0 = 1_000.0;
        for i in 0..n * n {
            let x = ((i % n) as f32 + 0.5) * CELL - WORLD_SIZE * 0.5;
            world.water.put(i, -12.0 + 0.1 * (x - x0));
        }
        let mut stood = 0.0f32;
        for line in 0..16 {
            let z = line as f32 * 37.0;
            let mut before = world.height(x0 + 98.0, z);
            for i in 1..4_000 {
                let x = x0 + 98.0 + i as f32 * 0.001;
                let here = world.height(x, z);
                let rise = (here - before).abs();
                assert!(rise < 10.0 * 0.001 + 0.001, "{rise} m step at {x}, {z}");
                before = here;
            }
            stood = stood.max(world.ledges(Vec2::new(x0 + 100.0, z), FINEST).abs());
        }
        assert!(stood > 0.5, "no ledges where the relief starts: {stood} m");
    }

    /// A river fading out along its length keeps its water above its bed
    /// and above the ground wherever it stands, however narrow it gets; and
    /// over the rough world, no water anywhere lies under the ground.
    #[test]
    fn water_never_lies_under_the_ground() {
        let mut world = landform(|_| 50.0, SANDSTONE as f32 * 64.0 + 30.0, 88);
        let n = BAKE_SIZE;
        // A river along z = 0 whose half width grows from nothing to 2 m
        // over 2 km of x.
        for (i, texel) in world.rivers.texels.iter_mut().enumerate().take(n * n) {
            let at =
                Vec2::new((i % n) as f32 + 0.5, (i / n) as f32 + 0.5) * CELL - WORLD_SIZE * 0.5;
            if at.y.abs() < 100.0 {
                let half = (at.x / 1_000.0).clamp(0.0, 2.0);
                *texel = [0.0, -at.y, half, at.y.abs()];
            }
        }
        for k in 1..2_000 {
            let x = k as f32;
            let river = world.river(Vec2::new(x, 0.0));
            if river.half < 0.01 {
                continue;
            }
            let water = world.water(x, 0.0);
            let ground = world.height(x, 0.0);
            assert!(
                water.is_some_and(|w| w >= ground),
                "half {} m: water {water:?} over ground {ground}",
                river.half
            );
        }
        let rough = rough_world();
        let mut wet = 0;
        for p in spots(100_000, 30_000.0) {
            if let Some(w) = rough.water(p.x, p.y) {
                assert!(w >= rough.height(p.x, p.y), "water under the ground at {p}");
                wet += 1;
            }
        }
        assert!(wet > 1_000, "only {wet} wet points");
    }

    /// Strata that zigzag from one column of cells to the next climb fast
    /// across the ground though every cell's neighbours on either side
    /// agree: ledges there are no finer than the cell either.
    #[test]
    fn ledges_on_zigzag_layering_are_no_finer_than_the_cell() {
        let mut world = landform(|at| 300.0 + 0.3 * at.x, SANDSTONE as f32 * 64.0 + 5.0, 88);
        let n = BAKE_SIZE;
        for i in 0..n * n {
            world.strata.put(
                i,
                if (i % n).is_multiple_of(2) {
                    300.0
                } else {
                    364.0
                },
            );
        }
        for cell in [FINEST, 4.0] {
            let stairs = |x: f32| world.ledges(Vec2::new(x, 2_345.0), cell);
            let (worst, _) = straying(stairs, 1_000.0, cell);
            assert!(
                worst < 0.15 * cell,
                "{worst} m between samples {cell} m apart"
            );
        }
    }

    /// Any position, however large or not a number, gives a finite ground.
    #[test]
    fn any_position_gives_a_finite_ground() {
        let world = rough_world();
        for v in [
            f32::MAX,
            f32::MIN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            1e30,
        ] {
            for (x, z) in [(v, 0.0), (0.0, v), (v, v)] {
                assert!(world.height(x, z).is_finite(), "{x}, {z}");
                assert!(world.normal(x, z).is_finite(), "{x}, {z}");
                assert!(world.surface(x, z, 64.0).is_finite(), "{x}, {z}");
                assert!(world.water(x, z).is_none_or(f32::is_finite));
                let ground = world.ground(x, z);
                assert!(ground.surface.grip.is_finite() && ground.surface.colour.is_finite());
            }
            if !v.is_finite() {
                assert_eq!(world.plants_near(Vec2::new(v, 0.0), 30.0).count(), 0);
                assert_eq!(world.plants_near(Vec2::ZERO, v).count(), 0);
            }
        }
    }

    /// The rough world laid with one landform: bare rock of `fabric`, no
    /// soil, sand or rivers, in a climate of this `moisture` byte.
    fn landform(height: impl Fn(Vec2) -> f32, fabric: f32, moisture: u8) -> World {
        let mut world = rough_world();
        let n = BAKE_SIZE;
        for i in 0..n * n {
            let at =
                Vec2::new((i % n) as f32 + 0.5, (i / n) as f32 + 0.5) * CELL - WORLD_SIZE * 0.5;
            world.height.put(i, height(at));
            world.strata.put(i, height(at));
        }
        world.water.data.fill(-12.0);
        world.fabric.data.fill(fabric);
        world.cover.site.fill(0);
        for texel in world.cover.site.as_chunks_mut::<4>().0 {
            texel[2] = moisture;
        }
        world.cover.ground.fill(0);
        world.cover.plants.fill(0);
        world.rivers = RiverMap::empty(n * n);
        world
    }

    /// How far `f` strays, between samples `cell` apart along a line, from
    /// the straight line through them; and its range along the line.
    fn straying(f: impl Fn(f32) -> f32, from: f32, cell: f32) -> (f32, f32) {
        let (mut worst, mut low, mut high) = (0.0f32, f32::MAX, f32::MIN);
        for sample in 0..300 {
            let x = from + sample as f32 * cell;
            let (a, b) = (f(x), f(x + cell));
            low = low.min(a);
            high = high.max(a);
            for k in 1..8 {
                let t = k as f32 / 8.0;
                worst = worst.max((f(x + t * cell) - (a + (b - a) * t)).abs());
            }
        }
        (worst, high - low)
    }

    /// Badland gullies keep their own scale far from the world's origin, so
    /// the ground has nothing finer in it than `FINEST` cells carry: between
    /// metre samples it bends no further than a smooth curve, while the
    /// gullies themselves stand metres deep.
    #[test]
    fn badlands_are_no_finer_than_the_finest_cell() {
        // Dry mudstone hills curving round a point 12 km from the origin.
        let world = landform(
            |at| 100.0 + 0.25 * at.distance(Vec2::splat(12_000.0)),
            MUDSTONE as f32 * 64.0 + 2.0,
            0,
        );
        let detail = |x: f32| world.height(x, 11_900.0) - world.base(Vec2::new(x, 11_900.0)).height;
        let (worst, range) = straying(detail, 12_300.0, 1.0);
        assert!(range > 2.0, "no gullies: {range} m");
        assert!(worst < 0.15, "{worst} m between metre samples");
    }

    /// Gullies stand as deep where four cells meet as at a cell's centre,
    /// both on an even slope, where every cell lays the same pattern, and on
    /// a curved one far out, where neighbouring patterns are unrelated.
    #[test]
    fn gullies_are_as_deep_between_cells_as_on_them() {
        let mudstone = MUDSTONE as f32 * 64.0 + 2.0;
        let even = landform(|at| 100.0 + 0.25 * at.x, mudstone, 0);
        let curved = landform(
            |at| 100.0 + 0.25 * at.distance(Vec2::splat(12_000.0)),
            mudstone,
            0,
        );
        for (world, middle) in [(&even, Vec2::ZERO), (&curved, Vec2::splat(12_500.0))] {
            let depth = |offset: f32| {
                let squares: f32 = (0..3_000)
                    .map(|i| {
                        let h = seed::cell(21, 4, i, 0);
                        let m = Vec2::new((h & 0xff) as f32, ((h >> 8) & 0xff) as f32);
                        let p = (middle / CELL).floor() * CELL + m * CELL + offset;
                        world.gullies(p, FINEST).powi(2)
                    })
                    .sum();
                (squares / 3_000.0).sqrt()
            };
            // Cell centres lie half a cell off the grid of cell corners.
            let (on, between) = (depth(CELL * 0.5), depth(0.0));
            assert!(
                (0.8..1.25).contains(&(between / on)),
                "{between} m between cells against {on} m on them"
            );
        }
    }

    /// Ledges on bare bedded rock are no finer than the cells they are drawn
    /// at, however thin the beds and steep the slope: between samples a cell
    /// apart they stray no further than a smooth curve, while on gentler
    /// slopes they still stand metres tall.
    #[test]
    fn ledges_are_no_finer_than_the_cell_they_are_drawn_at() {
        for bed in [1.5, 3.0, 5.0] {
            for slope in [0.4, 1.0, 2.0] {
                let world = landform(|at| 300.0 + slope * at.x, SANDSTONE as f32 * 64.0 + bed, 88);
                for cell in [FINEST, 4.0] {
                    let stairs = |x: f32| world.ledges(Vec2::new(x, 2_345.0), cell);
                    let (worst, range) = straying(stairs, 1_000.0, cell);
                    assert!(
                        worst < 0.15 * cell,
                        "{worst} m between samples {cell} m apart, beds {bed} m, slope {slope}"
                    );
                    // Where the risers have room on the ground.
                    if [(3.0, 0.4), (5.0, 0.4), (5.0, 1.0)].contains(&(bed, slope))
                        && cell == FINEST
                    {
                        assert!(range > 2.0, "no ledges: beds {bed} m, slope {slope}");
                    }
                }
            }
        }
    }

    /// A coarse footprint fades out detail instead of aliasing it, and the
    /// finest footprint is the height itself.
    #[test]
    fn a_coarse_footprint_is_smoother_and_the_finest_is_the_height() {
        let mut world = rough_world();
        // Sand 6 m deep everywhere: the rough world's sand jumps from cell to
        // cell, which no footprint smooths, and the dunes are what is tested.
        for texel in world.cover.ground.as_chunks_mut::<4>().0 {
            texel[0] = 140;
        }
        // How sharply the detail on top of the baked surface bends.
        let roughness = |footprint: f32| {
            spots(2_000, 30_000.0)
                .map(|p| {
                    let h = |x: f32| {
                        world.surface(p.x + x, p.y, footprint)
                            - world.base(Vec2::new(p.x + x, p.y)).height
                    };
                    (h(-1.0) - 2.0 * h(0.0) + h(1.0)).abs()
                })
                .sum::<f32>()
        };
        let (fine, coarse) = (roughness(FINEST), roughness(16.0));
        assert!(
            coarse < 0.5 * fine,
            "{coarse} at 16 m against {fine} at the finest"
        );
        for p in spots(100, 30_000.0) {
            assert_eq!(world.surface(p.x, p.y, 0.25), world.height(p.x, p.y));
        }
    }
}
