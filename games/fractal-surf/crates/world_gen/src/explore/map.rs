//! The world map: which world is where, and how it is seen.
//!
//! Space is cut into regions in three dimensions. The plane is cut into
//! columns round jittered centres a couple of kilometres apart (a Voronoi
//! map, in `f64` so it holds far out), and each column into layers as tall,
//! staggered column to column so no floor runs through the world. Each
//! region -- a layer of a column -- takes a world (one of the kits, its
//! field and look) and a visit of it: its parameters, tint, time of day and
//! openness rolled from the region's seed. Near a frontier, beside a
//! neighbour or over and under one, both regions stand: each reaches past
//! the frontier into the other by a band wavering in all three dimensions,
//! its world thinning out toward the band's far edge and melting into the
//! other's, so two worlds grow into each other instead of meeting at a
//! wall.

use glam::{DVec2, DVec3, IVec2, IVec3};
use crate::art::field::Noise;

use crate::build::volume::{Interior, Visit, interior_of};
use crate::build::{Dials, WorldStyle};
use crate::content::{BiomeKit, SubStyle};
use crate::rng::{pick, unit_hash};

/// How far apart column centres stand, metres.
pub const REGION: f64 = 2_200.0;

/// How tall a column's layers are, metres.
pub const LAYER: f64 = 2_200.0;

/// How far past the frontier a region reaches into its neighbour, metres:
/// half the width of the band two worlds share.
pub const REACH: f32 = 240.0;

/// How far the frontier wavers either way, metres, and over how long: a
/// noise in all three dimensions, so a frontier is neither a wall extruded
/// up nor a flat lid, its octaves `WAVER_LACUNARITY` times finer each, down
/// to 78 m. The noise repeats every `WAVER_TILE` spans (45 km),
/// so a point far out is wrapped into the first tile, exact in `f32`.
pub const WAVER: f32 = 110.0;
pub const WAVER_SPAN: f32 = 700.0;
pub const WAVER_OCTAVES: u32 = 3;
pub const WAVER_LACUNARITY: i32 = 3;
pub const WAVER_GAIN: f32 = 0.5;
pub const WAVER_TILE: i32 = 64;

/// The most the waver stretches the mask's distances: what a mask is
/// divided by to stay a bound. One for the frontier's own distance, and the
/// waver's steepest slope: 0.86 m a metre where 200,000 points were sampled
/// (`the_waver_is_no_steeper_than_its_stretch`), with room to spare. Its
/// worst case, every octave at its steepest (`Noise::value`) along one way
/// at once, is 2.2: no point of the noise comes near it.
pub const WAVER_STRETCH: f32 = 2.0;

/// How a region's world ends toward the edge of its reach, in its mask's
/// metres: over the last `FADE` its field grows by `FADE_SLOPE` a metre, so
/// its bodies thin out and end in their own shapes; what is left the mask
/// cuts with its edges rounded `ROUND` round (a smooth maximum). Where the
/// worlds of two regions meet, their union is smooth too, over `MELT`: one
/// world's bodies melt into the other's.
pub const FADE: f32 = 50.0;
pub const FADE_SLOPE: f32 = 1.0;
pub const ROUND: f32 = 15.0;
pub const MELT: f32 = 20.0;

/// How far inside its mask a region's world is wholly its own: past the
/// fade and the rounding of its edge.
pub const INSET: f32 = if FADE > ROUND { FADE } else { ROUND };

/// The regions that may stand at a point (`Near`): beside and over and
/// under one another, at a corner of three columns, two layers each.
pub const NEAR: usize = 6;

/// One column of the map: its cell, its centre, and where its layers start,
/// as a share of a layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    pub id: IVec2,
    pub centre: DVec2,
    pub phase: f64,
}

impl Column {
    /// The column of cell `id` in the world `seed`.
    pub fn of(seed: u64, id: IVec2) -> Self {
        let column_seed = seed
            ^ (u64::from(crate::num::bits32(id.x)) << 32 | u64::from(crate::num::bits32(id.y)))
                .wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let roll = |salt: u64| unit_hash(column_seed, salt);
        let jitter = DVec2::new(f64::from(roll(1)), f64::from(roll(2))) * 0.7 + DVec2::splat(0.15);
        Self {
            id,
            centre: (id.as_dvec2() + jitter) * REGION,
            phase: f64::from(roll(5)),
        }
    }

    /// The layer holding the height `y`, and how far up it `y` is, as a
    /// share of it.
    pub fn layer_at(&self, y: f64) -> (i32, f64) {
        let along = y / LAYER - self.phase;
        let layer = along.floor();
        (crate::num::floor_i32_f64(layer), along - layer)
    }

    /// The bottom of layer `layer`, metres.
    pub fn floor(&self, layer: i32) -> f64 {
        (f64::from(layer) + self.phase) * LAYER
    }

    /// Which way the frontier round the column wavers (+1 or -1): opposite
    /// to its neighbours'.
    pub fn sign(&self) -> f32 {
        if (self.id.x ^ self.id.y) & 1 == 0 {
            1.0
        } else {
            -1.0
        }
    }
}

/// One region of the map: a layer of a column.
#[derive(Clone, Debug)]
pub struct Region {
    /// Its column's cell (x and z) and its layer (y).
    pub id: IVec3,
    pub column: Column,
    pub kit: BiomeKit,
    /// One uninterrupted fractal rather than a rolled atlas patch.
    fractal: bool,
    pub sub: SubStyle,
    pub dials: Dials,
    pub visit: Visit,
    pub interior: Interior,
    /// The world's palette as this visit paints it.
    pub palette: crate::art::field::Palette,
    /// How open its world is cut (`structure::OPENNESS`).
    pub open: f32,
}

/// These landscapes use colour as a cue: keep the values of the dark
/// banks and the pale lips when varying the hues.
fn riding_landscape(kit: BiomeKit) -> bool {
    matches!(kit, BiomeKit::Silk | BiomeKit::Volute | BiomeKit::Pleat)
}

impl Region {
    /// The region `id` of the world `seed`, as its seed rolls it: its kit
    /// rolled unless `chosen` names one (`WorldMap::chosen`).
    pub fn of(seed: u64, id: IVec3, chosen: Chosen) -> Self {
        let column = Column::of(seed, IVec2::new(id.x, id.z));
        let region_seed = seed
            ^ (u64::from(crate::num::bits32(id.x)) << 32 | u64::from(crate::num::bits32(id.z)))
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ u64::from(crate::num::bits32(id.y)).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        // A chosen course spans the entire map. Each view gets an anchor
        // close to the camera but the same layout, paint and light.
        let region_seed = if chosen.course() { seed } else { region_seed };
        let roll = |salt: u64| unit_hash(region_seed, salt);
        // Extend the draw without reshuffling the entire atlas. Each new
        // kit takes one region in n when it brings the count to n; all n
        // stay equally likely. A seed changes only where a new kit wins.
        let kit = chosen.kit.unwrap_or_else(|| {
            let base = BiomeKit::Silk as usize;
            let first = pick(BiomeKit::SURVEY.get(..base).unwrap_or_default(), roll(3))
                .unwrap_or(BiomeKit::Julia);
            BiomeKit::SURVEY
                .iter()
                .enumerate()
                .skip(base)
                .fold(first, |held, (i, &next)| {
                    if roll(0xA71A_0000 + u64::from(crate::num::index32(i)))
                        * crate::num::count(i + 1)
                        < 1.0
                    {
                        next
                    } else {
                        held
                    }
                })
        });
        let sub = SubStyle::at(crate::num::cell_index(roll(4) * 3.0, 3));
        // Every region a rolled visit: never the authored one.
        let mut dials = Dials::of(region_seed);
        let fractal = chosen.kit.is_some_and(BiomeKit::is_fractal);
        if fractal {
            // Keep the orbit colours in their authored range, even in the
            // recesses. Variation comes from the light and a small hue shift.
            dials.tint = crate::build::Tint {
                hue: dials.tint.hue * 0.24,
                ..crate::build::Tint::NONE
            };
        } else if riding_landscape(kit) {
            dials.tint = crate::build::Tint {
                hue: dials.tint.hue * 0.15,
                drift: dials.tint.drift,
                ..crate::build::Tint::NONE
            };
        }
        let interior = interior_of(kit);
        let visit = Visit::of(
            region_seed,
            sub,
            dials,
            chosen.grow.unwrap_or(interior.grow),
        );
        let style = WorldStyle::of(kit, sub);
        let palette = chosen.kit.and_then(BiomeKit::fractal_palette).map_or_else(
            || style.painted(sub, dials.tint),
            |p| p.turned(dials.tint.hue),
        );
        let (least, most) = super::structure::OPENNESS;
        let open = visit.vary(0x0FE7_0001, 0.0, least, most);
        Self {
            id,
            column,
            kit,
            fractal,
            sub,
            dials,
            visit,
            interior,
            palette,
            open,
        }
    }

    /// The middle of the region, in the world.
    pub fn centre(&self) -> DVec3 {
        let c = self.column.centre;
        DVec3::new(c.x, self.column.floor(self.id.y) + LAYER * 0.5, c.y)
    }

    /// Where its world's GPU block is anchored (`explore::gpu`): its middle
    /// on the floating origin's grid, so the origin less it is exact.
    pub fn anchor(&self) -> DVec3 {
        let step = f64::from(super::ORIGIN_STEP);
        (self.centre() / step).round() * step
    }

    /// Which way the frontier with the layers over and under it wavers (+1
    /// or -1): opposite to theirs.
    pub fn layer_sign(&self) -> f32 {
        if self.id.y.rem_euclid(2) == 0 {
            1.0
        } else {
            -1.0
        }
    }

    /// The material family its world is drawn in for its sub-style: the
    /// meshes' material and the far march's albedo.
    pub fn family(&self) -> crate::art::MaterialFamily {
        if self.fractal && self.kit.is_archipelago() {
            return crate::art::MaterialFamily::Wet;
        }
        if self.fractal && !matches!(self.kit, BiomeKit::Bulbs | BiomeKit::Kleinian) {
            return crate::art::MaterialFamily::Crystal;
        }
        self.sub.pick(self.interior.family)
    }

    /// The world's style here: its palette, light and grade.
    pub fn style(&self) -> WorldStyle {
        WorldStyle::of(self.kit, self.sub)
    }

    /// The name a player reads for the region: its world and the time of
    /// day it is seen at ("Mandelbulb by night").
    pub fn name(&self) -> String {
        use crate::build::TimeOfDay;
        let world = self.kit.def().name;
        let time = match self.dials.time {
            TimeOfDay::Authored => "",
            TimeOfDay::Dawn => " at dawn",
            TimeOfDay::Noon => " at noon",
            TimeOfDay::Golden => " at golden hour",
            TimeOfDay::Dusk => " at dusk",
            TimeOfDay::BlueHour => " at blue hour",
            TimeOfDay::Night => " by night",
        };
        format!("{world}{time}")
    }

    /// What its creatures are like (`build::Life`).
    pub fn life(&self) -> crate::build::Life {
        crate::build::Life::of(self.kit, &self.dials)
    }

    /// How the region is seen: its kit's light and grade at the region's
    /// time of day, as its visit rolled them, and its sky, made from its
    /// palette under that light.
    pub fn look(&self) -> Look {
        let light = self.dials.light(self.kit.lighting());
        // A visit seed can be shared by every world in the picker.
        // Give each its own dome instead of duplicating the same pattern.
        let sky_seed = if self.fractal {
            self.dials.seed ^ (self.kit as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        } else {
            self.dials.seed
        };
        let mut sky = crate::build::Sky::of(&self.palette, &light, sky_seed);
        let mut grade = self.dials.grade(self.style().grade(self.sub));
        if self.fractal {
            grade.tint = 0.0;
            grade.contrast = 0.99;
        }
        if self.fractal || riding_landscape(self.kit) {
            // The camera uses temperature as a CIE x offset, not a
            // normalized slider. Let the sun and fill carry the hour.
            grade.temperature *= 0.08;
            // Let the fractal breathe between the zenith and the light
            // on the horizon rather than cycling through unrelated hues.
            // The same colours light the surfaces and the distant haze.
            let mut low = glam::Vec3::from(light.sky_zenith).max(glam::Vec3::ZERO);
            let mut high = glam::Vec3::from(light.sky_horizon).max(glam::Vec3::ZERO) * 0.68;
            let mut swing = 0.5;
            sky.palette.d = [0.0; 3];
            if self.fractal {
                // A darker zenith leaves room for the filaments to catch
                // light. Keep a little of the region colour in the vault.
                let base = self.palette.at(0.14).map(crate::art::field::srgb_to_linear);
                let tint = glam::Vec3::from(base);
                high = high * 0.8 + tint * 0.35;
                low = low * 0.09 + tint * 0.25;
                // Turn the outer filaments towards the world's hue without
                // taking the whole spectrum across a single fold.
                sky.palette.d = [0.10, 0., -0.105];
                if self.kit == BiomeKit::Planets {
                    // Keep negative space around both horizons. The real
                    // fractal silhouettes must be brighter than the sky.
                    high = glam::Vec3::new(0.033, 0.048, 0.139);
                    low = high * 0.08;
                    sky.glow *= 0.19;
                    swing = 0.22;
                }
                if self.kit == BiomeKit::Kaleidoscope {
                    // Reserve the brightest edges for the crystal branches.
                    sky.glow *= 0.5;
                    swing = 0.3;
                }
                low = low.min(high * 0.65);
            }
            sky.palette.a = ((high + low) * 0.5).to_array();
            sky.palette.b = ((high - low) * swing).to_array();
            sky.horizon = high.to_array();
        }
        Look { light, sky, grade }
    }
}

/// What a map holds to rather than rolling it, for the landscape menu
/// and `fractal-surf --measure-worlds`: one world in every region, and every
/// world's layout grown alike. As rolled: neither.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chosen {
    pub kit: Option<BiomeKit>,
    pub grow: Option<f32>,
}

impl Chosen {
    /// One continuous riding field, not a patch in the atlas.
    pub fn course(self) -> bool {
        self.kit
            .is_some_and(|kit| kit.is_fractal() || riding_landscape(kit))
    }
}

/// How a region is seen (`Region::look`).
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub light: crate::content::BiomeLighting,
    pub sky: crate::build::Sky,
    pub grade: crate::build::WorldGrade,
}

/// The regions nearest a point and how much of each stands there.
pub struct Near {
    /// The regions that may stand there, the most inside first, each with
    /// its mask: a signed bound on the distance to where it stands
    /// (negative inside; infinite for a slot holding none).
    pub regions: [(std::sync::Arc<Region>, f32); NEAR],
}

/// The world map of a seed: its regions, built once each and kept.
pub struct WorldMap {
    pub seed: u64,
    pub chosen: Chosen,
    noise: Noise,
    regions: crate::cache::Cache<IVec3, Region>,
}

impl WorldMap {
    pub fn new(seed: u64) -> Self {
        Self::chosen(seed, Chosen::default())
    }

    /// The map of `seed` holding to `chosen` (`Chosen`).
    pub fn chosen(seed: u64, chosen: Chosen) -> Self {
        Self {
            seed,
            chosen,
            noise: Noise::new(crate::num::low32(seed) ^ 0xF00D),
            regions: crate::cache::Cache::new(1024),
        }
    }

    pub fn region(&self, id: IVec3) -> std::sync::Arc<Region> {
        self.regions
            .get(id, || Region::of(self.seed, id, self.chosen))
    }

    /// The column of cell `id`.
    pub fn column(&self, id: IVec2) -> Column {
        Column::of(self.seed, id)
    }

    /// The region a point is in: the one it is most inside.
    pub fn region_at(&self, p: DVec3) -> std::sync::Arc<Region> {
        let [(nearest, _), ..] = self.near(p).regions;
        nearest
    }

    /// Whether the box `reach` round `p` is all `region`'s own world: under
    /// the roof, inside its frontiers past their fade (`INSET`) and out of
    /// every other world's melt (`MELT`), and outside every hollow, so a
    /// surface there is its own field's, not a cut.
    pub fn is_own(&self, region: &Region, p: DVec3, reach: f64) -> bool {
        if self.chosen.course() {
            return true;
        }
        let seed = crate::num::low32(self.seed);
        p.y + reach < super::structure::ROOF
            && self.near(p).regions.iter().all(|(other, mask)| {
                if other.id == region.id {
                    f64::from(*mask + INSET) < -reach
                } else {
                    f64::from(*mask - MELT) > reach
                }
            })
            && super::structure::SCALES
                .iter()
                .zip(super::structure::growth(region.open))
                .all(|(scale, grown)| scale.outside(p, seed, grown) > reach)
    }

    /// The regions that can stand anywhere in the box from `min` to `max`:
    /// every layer reaching within a layer of it, of every column whose
    /// centre lies within a column's spacing of it.
    pub fn candidates(&self, min: DVec3, max: DVec3) -> Vec<std::sync::Arc<Region>> {
        let lo = (DVec2::new(min.x, min.z) / REGION).floor().as_ivec2();
        let hi = (DVec2::new(max.x, max.z) / REGION).floor().as_ivec2();
        let mut out = Vec::new();
        for x in lo.x.saturating_sub(1)..=hi.x.saturating_add(1) {
            for z in lo.y.saturating_sub(1)..=hi.y.saturating_add(1) {
                let column = self.column(IVec2::new(x, z));
                let (bottom, _) = column.layer_at(min.y);
                let (top, _) = column.layer_at(max.y);
                for layer in bottom.saturating_sub(1)..=top.saturating_add(1) {
                    out.push(self.region(IVec3::new(x, layer, z)));
                }
            }
        }
        out
    }

    /// The regions that may stand at `p` and each one's mask there.
    pub fn near(&self, p: DVec3) -> Near {
        let home = (DVec2::new(p.x, p.z) / REGION).floor().as_ivec2();
        let found: Vec<std::sync::Arc<Region>> = (-1..=1)
            .filter_map(|dx| home.x.checked_add(dx))
            .flat_map(|x| {
                (-1..=1).filter_map(move |dz| home.y.checked_add(dz).map(|z| IVec2::new(x, z)))
            })
            .flat_map(|id| {
                let column = self.column(id);
                let (layer, _) = column.layer_at(p.y);
                (layer.saturating_sub(1)..=layer.saturating_add(1))
                    .map(move |y| IVec3::new(id.x, y, id.y))
            })
            .map(|id| self.region(id))
            .collect();
        self.near_among(p, &found)
    }

    /// The regions of `candidates` that may stand at `p` and each one's mask
    /// there: `candidates` must hold every region within a column's spacing
    /// and a layer of `p`.
    ///
    /// A region stands inside both its column, past the bisectors with the
    /// columns round it, and its layer, past its floor and ceiling, each
    /// reaching `REACH` past them by a wavering band: its mask is the
    /// greater of the two masks.
    pub fn near_among(&self, p: DVec3, candidates: &[std::sync::Arc<Region>]) -> Near {
        let flat = DVec2::new(p.x, p.z);
        // The four nearest columns, by distance: the three that may stand,
        // and the rival of the third.
        let mut best: [(f64, Option<Column>); 4] = [(f64::INFINITY, None); 4];
        for region in candidates {
            let column = region.column;
            if best
                .iter()
                .any(|(_, c)| c.is_some_and(|c| c.id == column.id))
            {
                continue;
            }
            let d = column.centre.distance(flat);
            if d < best[3].0 {
                best[3] = (d, Some(column));
                best.sort_by(|a, b| a.0.total_cmp(&b.0));
            }
        }
        // One waver for the frontiers beside and over and under: one noise
        // a point, and the two frontiers' shapes are unlike enough that
        // they never read as one.
        let waver = self.waver(p);
        let find = |id: IVec3| candidates.iter().find(|r| r.id == id).cloned();
        let mut out: Vec<(std::sync::Arc<Region>, f32)> = Vec::with_capacity(NEAR);
        for rank in 0..3 {
            let (Some((d, Some(column))), Some(rival)) = (
                best.get(rank).copied(),
                if rank == 0 { best.get(1) } else { best.first() }.map(|(d, _)| *d),
            ) else {
                continue;
            };
            let inside = crate::num::narrow((rival - d) * 0.5);
            let side = (-(inside + REACH + column.sign() * waver)) / WAVER_STRETCH;
            let (layer, up) = column.layer_at(p.y);
            let adjacent = if up < 0.5 {
                layer.checked_sub(1)
            } else {
                layer.checked_add(1)
            };
            for layer in [Some(layer), adjacent].into_iter().flatten() {
                let Some(region) = find(IVec3::new(column.id.x, layer, column.id.y)) else {
                    continue;
                };
                let floor = column.floor(layer);
                let inside = crate::num::narrow((p.y - floor).min(floor + LAYER - p.y));
                let level = (-(inside + REACH + region.layer_sign() * waver)) / WAVER_STRETCH;
                out.push((region, side.max(level)));
            }
        }
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        let Some(first) = out
            .first()
            .map(|(region, _)| region.clone())
            .or_else(|| candidates.first().cloned())
        else {
            // No candidates at all: the home region alone.
            let home = self.region(IVec3::new(
                crate::num::floor_i32_f64((p.x / REGION).floor()),
                0,
                crate::num::floor_i32_f64((p.z / REGION).floor()),
            ));
            return Near {
                regions: std::array::from_fn(|k| {
                    (home.clone(), if k == 0 { -1.0 } else { f32::INFINITY })
                }),
            };
        };
        if out.is_empty() {
            out.push((first.clone(), -1.0));
        }
        Near {
            regions: std::array::from_fn(|k| {
                out.get(k)
                    .cloned()
                    .unwrap_or_else(|| (first.clone(), f32::INFINITY))
            }),
        }
    }

    /// The seed of the noise the frontiers waver by.
    pub fn waver_seed(&self) -> u32 {
        self.noise.seed
    }

    /// How far the frontiers waver at `p`, metres.
    fn waver(&self, p: DVec3) -> f32 {
        let tile = f64::from(WAVER_TILE);
        let q = (p / f64::from(WAVER_SPAN)).rem_euclid(DVec3::splat(tile));
        let q = glam::Vec3::new(
            crate::num::narrow(q.x),
            crate::num::narrow(q.y),
            crate::num::narrow(q.z),
        );
        self.noise
            .fbm(q, WAVER_OCTAVES, WAVER_LACUNARITY, WAVER_GAIN, WAVER_TILE)
            * WAVER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dim bank and the pale lip both need to survive the grade.
    /// Contrast over one clips the low end of the camera's S-curve;
    /// a large white-point offset can discard a whole channel.
    #[test]
    fn riding_colours_hold_from_noon_to_night() {
        use crate::build::TimeOfDay::*;
        let luminance = |c: [f32; 3]| {
            let [r, g, b] = c;
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        for kit in BiomeKit::FRACTALS.into_iter().chain([
            BiomeKit::Silk,
            BiomeKit::Volute,
            BiomeKit::Pleat,
        ]) {
            let chosen = Chosen {
                kit: Some(kit),
                grow: None,
            };
            for seed in 0..32 {
                let mut region = Region::of(seed, IVec3::ZERO, chosen);
                let value =
                    |t| luminance(region.palette.at(t).map(crate::art::field::srgb_to_linear));
                assert!(
                    value(0.1) > 0.02 && value(0.95) > 3.0 * value(0.1),
                    "{kit:?}"
                );
                for time in [Authored, Dawn, Noon, Golden, Dusk, BlueHour, Night] {
                    region.dials.time = time;
                    let Look { sky, grade, .. } = region.look();
                    assert!(grade.temperature.abs() < 0.02 && grade.tint.abs() < 0.02);
                    assert!(grade.contrast <= 1.0);
                    let horizon = luminance(sky.horizon);
                    assert!(
                        horizon > 0.04 && horizon > luminance(sky.zenith()),
                        "{kit:?} {time:?}"
                    );
                }
            }
        }
    }

    /// The waver's slope, sampled finely over a few tens of kilometres, is
    /// never steeper than `WAVER_STRETCH` allows for: a mask divided by it
    /// stays a bound.
    #[test]
    fn the_waver_is_no_steeper_than_its_stretch() {
        let map = WorldMap::new(7);
        let mut draws = seed::Rng::new(0x9E37_79B9);
        let mut roll = || f64::from(draws.unit()) - 0.5;
        // A quarter metre either way: a slope over half a metre.
        let step = 0.25;
        let mut steepest = 0.0f32;
        for _ in 0..200_000 {
            let p = DVec3::new(roll(), roll(), roll()) * 40_000.0;
            let slope =
                |axis: DVec3| (map.waver(p + axis * step) - map.waver(p - axis * step)) / 0.5;
            let gradient = glam::Vec3::new(slope(DVec3::X), slope(DVec3::Y), slope(DVec3::Z));
            steepest = steepest.max(gradient.length());
        }
        println!("the waver's steepest slope sampled: {steepest:.3}");
        assert!(
            1.0 + steepest <= WAVER_STRETCH,
            "the waver's slope {steepest} stretches a mask past {WAVER_STRETCH}"
        );
    }

    #[test]
    fn extreme_coordinates_do_not_overflow() {
        let map = WorldMap::new(0);
        assert_eq!(Column::of(0, IVec2::new(i32::MAX, 1)).sign(), 1.0);
        assert_eq!(Column::of(0, IVec2::new(i32::MIN, 1)).sign(), -1.0);
        for p in [
            DVec3::new(0.0, 5.0e12, 0.0),
            DVec3::new(0.0, -5.0e12, 0.0),
            DVec3::new(5.0e12, 5.0e12, -5.0e12),
        ] {
            let near = map.near(p);
            assert!(near.regions.iter().all(|(_, m)| !m.is_nan()));
            let active: Vec<_> = near
                .regions
                .iter()
                .filter(|(_, m)| m.is_finite())
                .map(|(r, _)| r.id)
                .collect();
            let unique: std::collections::HashSet<_> = active.iter().copied().collect();
            assert_eq!(unique.len(), active.len(), "duplicate region ids at {p}");
            assert!(!active.is_empty());
        }
    }
}
