//! The world's field on the CPU. The library the GPU draws
//! (`world_gen::explore::gpu::library`) is compiled to native Rust by the
//! build script, and asked here with the same words a view gives the
//! GPU's buffers (`world_gen::explore::view::View`): one source and one
//! set of numbers for the picture, the collision, the hook and the tests.

use std::sync::{Arc, Mutex, PoisonError};

use glam::{DVec3, UVec4, Vec3, Vec4};
use world_gen::explore::WorldMap;
use world_gen::explore::chunks::{BuiltChunk, ChunkKey};
use world_gen::explore::gpu::{NO_WORLD, Table};
use world_gen::explore::mesher::{self, Local, Met};
use world_gen::explore::service::{Field, Probe};
use world_gen::explore::view::View;

mod library {
    include!(concat!(env!("OUT_DIR"), "/library.rs"));
}

/// How far from its origin a view answers, metres: past it another view
/// is made, so `f32` stays fine wherever the points are. The table
/// (`Table::NEAR`) holds every region a point this near may ask.
const VIEW_REACH: f64 = 3_000.0;
/// The step a view's origin stands on, metres.
const VIEW_STEP: f64 = 1_024.0;
/// Views kept.
const VIEWS: usize = 4;

/// Neighbouring launches in one real atlas. Selecting one moves the
/// player, not the origin of the field or the seed of the visit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Coast {
    #[default]
    Lagoon,
    Sunwheel,
    Grove,
    Rime,
    Loom,
}

impl Coast {
    pub const ALL: [Self; 5] = [
        Self::Lagoon,
        Self::Sunwheel,
        Self::Grove,
        Self::Rime,
        Self::Loom,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Lagoon => "Lagoon",
            Self::Sunwheel => "Sunwheel",
            Self::Grove => "Hanging Grove",
            Self::Rime => "Rime",
            Self::Loom => "Violet Loom",
        }
    }

    /// Invert the field's actual `cell_in` frame, packed at zero. A
    /// survey's --grow scales both the pitch and the lagoon's offset,
    /// but not the height of the coast or the lip within it.
    fn centre(self, map: &WorldMap) -> Result<DVec3, String> {
        if map.chosen.kit != Some(world_gen::content::BiomeKit::Atlas) {
            return Err("landfalls require Mixed Atlas".into());
        }
        let region = map.region(glam::IVec3::ZERO);
        let params = (region.interior.gpu.params)(&region.visit, DVec3::ZERO);
        let frame = params
            .frames
            .get(library::ATLAS_ISLANDS as usize)
            .ok_or("missing island grid")?;
        let tile = match self {
            Self::Lagoon => glam::IVec3::ZERO,
            Self::Sunwheel => library::SUN_PORT,
            Self::Grove => library::GROVE_PORT,
            Self::Rime => library::RIME_PORT,
            Self::Loom => library::LOOM_PORT,
        };
        let island = tile * library::PROVINCE_CELLS - frame.index;
        Ok((island.as_dvec3() + 0.5) * frame.size.as_dvec3() - frame.offset.as_dvec3())
    }

    /// A point over the launch to probe with `stand_at`.
    pub fn berth(self, map: &WorldMap) -> Result<DVec3, String> {
        let centre = self.centre(map)?;
        let at = match self {
            Self::Lagoon => DVec3::ZERO,
            _ => centre + library::COAST_ORIGIN.as_dvec3() + DVec3::Z * f64::from(library::BERTH),
        };
        Ok(at + DVec3::Y * 3.)
    }
}

/// The view origin in province widths and the reciprocal width. The
/// near mesh has no field bindings: give it the same chart as the march
/// without a table lookup per fragment. Five provinces repeat laterally;
/// height is absolute (below the top layer only the sea remains).
/// The Chasm instead counts galleries, with depth positive downwards
/// and the western arm on the positive x side of the chart.
pub fn atlas_chart(view: &View) -> Option<Vec4> {
    use world_gen::content::BiomeKit;
    let kit = view.chosen.kit.filter(|k| k.is_mixed())?;
    if kit == BiomeKit::Planets {
        return None;
    }
    // A dedicated course packs just one region. Ask at the view's own
    // origin so even a long flight never needs large f32 coordinates.
    let region = view.regions.iter().flatten().next()?;
    let params = (region.interior.gpu.params)(&region.visit, view.origin);
    if kit == BiomeKit::Chasm {
        let frame = params.frames.get(library::CHASM_GALLERY as usize)?;
        let q = frame.index.as_vec3() + frame.offset / frame.size - 0.5;
        return Some((-q).extend(-frame.size.y.recip()));
    }
    let frame = params.frames.get(library::ATLAS_ISLANDS as usize)?;
    let span = library::PROVINCE_CELLS;
    let mut cell = frame.index;
    cell.x = cell.x.rem_euclid(5 * span);
    cell.z = cell.z.rem_euclid(5 * span);
    let q = cell.as_vec3() + frame.offset / frame.size - 0.5;
    Some((q / span as f32).extend((span as f32 * frame.size.x).recip()))
}

/// A place at the rider's feet. Names change at the border; reflected
/// light enters gradually, slipping back to neutral over open water.
#[derive(Default)]
pub struct Locality {
    pub name: String,
    pub coast: Coast,
    pub inland: f32,
}

/// A view with its words read into the library's own types.
pub struct Seen {
    pub view: Arc<View>,
    world: library::World,
    regions: Vec<library::Region>,
    columns: Vec<Vec4>,
    heads: Vec<UVec4>,
}

impl Seen {
    pub fn new(view: Arc<View>) -> Seen {
        Seen {
            world: library::World::from_words(&view.uniform),
            regions: library::regions_from_words(&view.records),
            columns: library::columns_from_words(&view.columns),
            heads: library::region_heads_from_words(&view.heads),
            view,
        }
    }

    fn globals(&self) -> library::Globals<'_> {
        library::Globals {
            world: &self.world,
            regions: &self.regions,
            columns: &self.columns,
            region_heads: &self.heads,
        }
    }

    /// Name the closest planet or island from the actual field.
    pub fn island(&self, p: Vec3) -> Option<Locality> {
        let kit = self.view.chosen.kit.filter(|k| k.is_mixed())?;
        let g = self.globals();
        let slot = self.world.seeds.w.checked_sub(1)?;
        let at = p + library::region_head(&g, slot);
        if kit == world_gen::content::BiomeKit::Planets {
            let name = match library::planet_at(&g, slot, at).body {
                library::ORBIT_JULIA => "Julia",
                library::ORBIT_MENGER => "Menger",
                library::ORBIT_BULB => "Mandelbulb",
                library::ORBIT_HOME => "Mandelbrot",
                library::ORBIT_TETRA => "Sierpinski",
                library::ORBIT_GYROID => "Gyroid",
                library::ORBIT_BOX => "Mandelbox",
                library::ORBIT_GASKET => "Apollonian",
                library::ORBIT_HYBRID => "Boxbulb",
                library::ORBIT_VICSEK => "Vicsek",
                library::ORBIT_VAULTS => "Recursive Vaults",
                library::ORBIT_DIAMOND => "Schwarz Diamond",
                library::ORBIT_FOAM => "Sea Foam",
                library::ORBIT_HALO => "Inversion Halo",
                library::ORBIT_OCTA => "Octaflake",
                library::ORBIT_LOTUS => "Ring Lotus",
                library::ORBIT_ARC => "Transfer",
                _ => return None,
            };
            return Some(Locality {
                name: name.into(),
                ..Default::default()
            });
        }
        if kit == world_gen::content::BiomeKit::Chasm {
            let cell = library::chasm_gallery(&g, slot, at, library::chasm_growth(&g, slot));
            let name = match cell.index.y {
                0 if cell.index.z == 0 && (-4..=-1).contains(&cell.index.x) => "Tetracosm",
                0 => "Linked Suns",
                -1 => "Rose Vaults",
                _ => "Quasi Caves",
            };
            return Some(Locality {
                name: name.into(),
                ..Default::default()
            });
        }
        let cell = library::island_cell(&g, slot, library::ATLAS_ISLANDS, at);
        let island = match library::island_kind(&g, cell.index) {
            library::ISLE_APOLLONIAN => "Apollonian",
            library::ISLE_GYROID => "Gyroid",
            library::ISLE_JULIA => "Julia Reef",
            library::ISLE_TETRA => "Sierpinski",
            library::ISLE_BOX => "Mandelbox",
            _ => return None,
        };
        let grow = library::atlas_growth(&g, slot);
        let province = library::province(&g, cell, grow);
        let coast = match library::atlas_colour(&g, province.index, 0) {
            library::COAST_SUN => Coast::Sunwheel,
            library::COAST_GROVE => Coast::Grove,
            library::COAST_RIME => Coast::Rime,
            library::COAST_LOOM => Coast::Loom,
            _ => Coast::Lagoon,
        };
        if coast == Coast::Lagoon || cell.index.y != 0 {
            return Some(Locality {
                name: island.to_owned(),
                ..Default::default()
            });
        }
        let name = if cell.index == province.index * library::PROVINCE_CELLS {
            coast.name().to_owned()
        } else {
            format!("{}  {island}", coast.name())
        };
        let q = province.local / grow;
        let inland = library::PROVINCE * 0.5 - q.x.abs().max(q.z.abs());
        let t = (inland.min(q.y + 112.) / 128.).clamp(0., 1.);
        Some(Locality {
            name,
            coast,
            inland: t * t * (3. - 2. * t),
        })
    }

    /// The world at `p`, metres from the view's origin, resolved to `cell`.
    pub fn met(&self, p: Vec3, cell: f32) -> Met {
        let w = library::world_at(&self.globals(), p, cell);
        Met {
            probe: Probe {
                d: w.s.d,
                tone: w.s.tone,
                glow: w.s.glow,
            },
            region: w.region,
            other: w.other,
            share: w.share,
        }
    }

    /// A surface's colour as the march shades it: its paint times its
    /// material's albedo, linear, and `1 - glow` in alpha.
    pub fn colour(&self, paint: &Met, ao: f32) -> [f32; 4] {
        let g = self.globals();
        let s = library::Sample {
            d: paint.probe.d,
            tone: paint.probe.tone,
            glow: paint.probe.glow,
        };
        let c = library::surface_between(&g, s, ao, paint.region, paint.other, paint.share);
        let albedo_of = |slot: u32| {
            usize::try_from(slot)
                .ok()
                .and_then(|i| self.regions.get(i))
                .map_or(0.25, |r| r.look.x)
        };
        let mut albedo = albedo_of(paint.region);
        if paint.other != NO_WORLD {
            albedo += (albedo_of(paint.other) - albedo) * paint.share;
        }
        [c.x * albedo, c.y * albedo, c.z * albedo, c.w]
    }
}

/// The field of any map at any point: it keeps a few views and asks the
/// one a point is near.
#[derive(Default)]
pub struct Cpu {
    views: Mutex<Vec<Arc<Seen>>>,
}

impl Cpu {
    /// A view of `map` holding `at` well inside its reach.
    pub fn seen(&self, map: &WorldMap, at: DVec3) -> Result<Arc<Seen>, String> {
        let mut views = self.views.lock().unwrap_or_else(PoisonError::into_inner);
        let near = |s: &Arc<Seen>| {
            s.view.seed == map.seed
                && s.view.chosen == map.chosen
                && (at - s.view.origin).abs().max_element() < VIEW_REACH
        };
        if let Some(k) = views.iter().position(near) {
            let seen = views.remove(k);
            views.insert(0, seen.clone());
            return Ok(seen);
        }
        let origin = (at / VIEW_STEP).round() * VIEW_STEP;
        let seen = Arc::new(Seen::new(Arc::new(View::new(map, origin, Table::NEAR)?)));
        views.insert(0, seen.clone());
        views.truncate(VIEWS);
        Ok(seen)
    }

    /// One chunk of `map`, meshed: its mesh in its own frame (metres from
    /// its corner) and the region most of it is painted by.
    pub fn chunk(&self, map: &WorldMap, key: ChunkKey) -> Result<BuiltChunk, String> {
        let seen = self.seen(map, key.centre())?;
        let field = Corner::new(&seen, key.corner());
        let (mesh, slot) = mesher::mesh(&field, key.cell());
        Ok(BuiltChunk {
            key,
            mesh,
            region: slot.and_then(|s| seen.view.region(s).cloned()),
        })
    }
}

impl Field for Cpu {
    fn probe(&self, map: &WorldMap, at: DVec3, cell: f32) -> Probe {
        match self.seen(map, at) {
            Ok(seen) => seen.met((at - seen.view.origin).as_vec3(), cell).probe,
            // No view could be made (a record that does not fit its
            // layout): nothing stands there.
            Err(_) => Probe {
                d: f32::MAX,
                tone: 0.5,
                glow: 0.0,
            },
        }
    }
}

/// A view's field round one chunk's corner.
struct Corner<'a> {
    seen: &'a Seen,
    atlas: Option<Atlas>,
    corner: Vec3,
}

/// A one-entry memo of the generated field's cell-local constants. A
/// chunk usually needs one or two plans; normal taps may alternate
/// between them freely. Neither locks nor a global cache are needed.
#[derive(Default)]
struct Last<T>(std::cell::Cell<Option<(glam::IVec3, T)>>);

impl<T: Copy> Last<T> {
    fn at(&self, key: glam::IVec3, prepare: impl FnOnce() -> T) -> T {
        if let Some((id, value)) = self.0.get()
            && id == key
        {
            return value;
        }
        let value = prepare();
        self.0.set(Some((key, value)));
        value
    }
}

enum Chart {
    Islands(Last<library::AtlasCell>),
    Depths(Last<library::GalleryPlan>),
}

struct Atlas {
    slot: u32,
    head: Vec3,
    grow: f32,
    chart: Chart,
}

impl Atlas {
    fn of(seen: &Seen) -> Option<Self> {
        use world_gen::content::BiomeKit;
        let slot = seen.world.seeds.w.checked_sub(1)?;
        let g = seen.globals();
        let (grow, chart) = match seen.view.chosen.kit? {
            BiomeKit::Atlas => (
                library::atlas_growth(&g, slot),
                Chart::Islands(Last::default()),
            ),
            BiomeKit::Chasm => (
                library::chasm_growth(&g, slot),
                Chart::Depths(Last::default()),
            ),
            _ => return None,
        };
        Some(Self {
            slot,
            head: library::region_head(&g, slot),
            grow,
            chart,
        })
    }

    fn at(&self, g: &library::Globals<'_>, p: Vec3) -> library::Sample {
        let p = p + self.head;
        match &self.chart {
            Chart::Islands(last) => {
                let c = library::island_cell(g, self.slot, library::ATLAS_ISLANDS, p);
                let plan = last.at(c.index, || library::atlas_prepare(g, c.index, self.grow));
                library::atlas_at(g, c, self.grow, plan)
            }
            Chart::Depths(last) => {
                let c = library::chasm_gallery(g, self.slot, p, self.grow);
                let plan = last.at(c.index, || library::chasm_prepare(g, c.index));
                library::chasm_at(g, self.slot, p, self.grow, c, plan)
            }
        }
    }
}

impl<'a> Corner<'a> {
    fn new(seen: &'a Seen, corner: DVec3) -> Self {
        let atlas = Atlas::of(seen);
        Self {
            seen,
            atlas,
            corner: (corner - seen.view.origin).as_vec3(),
        }
    }
}

impl Local for Corner<'_> {
    fn met(&self, p: Vec3, cell: f32) -> Met {
        let p = self.corner + p;
        let Some(atlas) = &self.atlas else {
            return self.seen.met(p, cell);
        };
        let s = atlas.at(&self.seen.globals(), p);
        Met {
            probe: Probe {
                d: s.d,
                tone: s.tone,
                glow: s.glow,
            },
            region: atlas.slot,
            other: NO_WORLD,
            share: 0.,
        }
    }

    fn colour(&self, paint: &Met, ao: f32) -> [f32; 4] {
        self.seen.colour(paint, ao)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_gen::explore::{Chosen, TEST_LENS, WorldService, spawn_near, stand_at};

    /// A fractal built `grow` times its authored size (its world's
    /// growth) keeps its finest feature no larger than the authored
    /// world's: the folds counted for the larger size shrink it at least as
    /// far as the authored count shrank the authored size, for every growth,
    /// every shrink a fold the worlds use, every size and every cell. (Counted
    /// on the larger size alone they often did not, and the finest feature
    /// grew.) A cap is raised by exactly the folds the larger size needs.
    #[test]
    fn a_larger_fractal_keeps_its_finest_detail() {
        let cpu = Cpu::default();
        let map = WorldMap::new(3);
        let seen = cpu.seen(&map, DVec3::ZERO);
        assert!(seen.is_ok(), "{:?}", seen.as_ref().err());
        let Ok(seen) = seen else { return };
        let g = seen.globals();
        // The authored count.
        let authored = |size: f32, cell: f32, s: f32| {
            ((size / cell).max(1.0).ln() / s.max(1.01).ln()).ceil() as i32 + 1
        };
        let mut checked = 0;
        for grow in [1.0f32, 1.25, 1.5, 2.0, 3.0] {
            for s in [2.0f32, 2.2, 2.5, 2.6, 3.0, 4.0] {
                for size in [24.0f32, 90.0, 240.0, 405.0, 1215.0, 3400.0] {
                    for cell in [0.5f32, 2.0, 6.0, 8.0, 32.0] {
                        let n = library::iterations_for(&g, size * grow, cell, s, grow) as i32;
                        let finest = size * grow / s.powi(n - 1);
                        let was = size / s.powi(authored(size, cell, s) - 1);
                        assert!(
                            finest <= was * 1.0001,
                            "grow {grow}, shrink {s}, {size} m, cell {cell}: {finest} m against {was} m"
                        );
                        if grow == 1.0 {
                            assert_eq!(n, authored(size, cell, s), "as authored at growth 1");
                        }
                        checked += 1;
                    }
                }
            }
            for s in [2.0f32, 3.0] {
                let need = (grow.ln() / s.ln()).ceil() as u32;
                assert_eq!(
                    library::grown_levels(&g, grow, s),
                    need,
                    "grow {grow}, shrink {s}"
                );
            }
        }
        assert_eq!(checked, 900);
    }

    /// Probe the compiled field across tiled seams and through the
    /// curves and folds: the march steps at most the available room.
    #[test]
    fn landscapes_are_bounds_across_their_seams() -> Result<(), String> {
        use world_gen::content::BiomeKit::{Pleat, Silk, Volute};
        let cpu = Cpu::default();
        for kit in [Silk, Volute, Pleat] {
            for seed in 0..4 {
                let map = WorldMap::chosen(
                    seed,
                    Chosen {
                        kit: Some(kit),
                        grow: None,
                    },
                );
                let seen = cpu.seen(&map, DVec3::ZERO)?;
                let g = seen.globals();
                let region = map.region(glam::IVec3::ZERO);
                let slot = seen.view.table.slot(region.id) as u32;
                let params = (region.interior.gpu.params)(&region.visit, region.anchor());
                let frame = params.frames[0];
                let sample = |p| library::world_field(&g, slot, p, 2.0);
                let mut inside = false;
                let mut outside = false;
                for x in [-1.0, 0.0, 0.2, 0.42, 0.5, 0.58, 0.75, 1.0] {
                    for y in 0..=32 {
                        for z in 0..=12 {
                            let q = Vec3::new(x, y as f32 / 32.0, z as f32 / 12.0);
                            let mut p = q * frame.size - frame.offset;
                            // Only the plan repeats. The sky is open above
                            // the course, not another copy one tier up.
                            p.y = (q.y - 0.5) * frame.size.y - region.anchor().as_vec3().y;
                            let s = sample(p);
                            inside |= s.d < -1.0;
                            outside |= s.d > 1.0;
                            assert!((0.0..=1.0).contains(&s.tone));
                            assert!((0.0..=1.0).contains(&s.glow));
                            for way in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::ONE.normalize()] {
                                let delta = way * 0.1;
                                let jump = (sample(p - delta).d - sample(p + delta).d).abs();
                                assert!(
                                    jump <= 0.201,
                                    "{kit:?} at {q}: {jump} m in 20 cm along {way}"
                                );
                            }
                        }
                    }
                }
                assert!(inside && outside, "{kit:?} has no surface");
            }
        }
        Ok(())
    }

    /// A launch is part of the fractal itself, with a usable hook and
    /// a surf face in view. Try both handednesses and different spacings.
    #[test]
    fn fractal_openings_have_footing_a_hold_and_a_bank() -> Result<(), String> {
        use world_gen::content::BiomeKit;
        let cpu = Arc::new(Cpu::default());
        let mut service = WorldService::new(cpu.clone());
        for kit in BiomeKit::FRACTALS {
            let mut fields = Vec::new();
            for seed in 0..4 {
                let chosen = Chosen {
                    kit: Some(kit),
                    grow: None,
                };
                let map = WorldMap::chosen(seed, chosen);
                let spawn = spawn_near(&mut service, &map, DVec3::ZERO, TEST_LENS)?
                    .ok_or_else(|| format!("{kit:?} seed {seed} has nowhere to stand"))?;
                let score = spawn.score;
                assert!(
                    score.own && score.hold && score.ride,
                    "{kit:?} seed {seed}: {score}"
                );
                let again = stand_at(&mut service, &map, spawn.at)?;
                assert!(
                    again.is_some_and(|p| p.distance(spawn.at) < 0.5),
                    "{kit:?}: {again:?}"
                );
                let seen = cpu.seen(&map, DVec3::ZERO)?;
                let distances: Vec<_> = (-80..=80)
                    .map(|i| {
                        let at = Vec3::new(29.0, -3.5, -15.0) * i as f32;
                        let near = seen.met(at, 2.0).probe;
                        let far = seen.met(at, 8.0).probe;
                        assert_eq!(near, far, "{kit:?} at {at}");
                        assert!(
                            near.d.is_finite()
                                && (0.0..=1.0).contains(&near.tone)
                                && (0.0..=1.0).contains(&near.glow)
                        );
                        near.d
                    })
                    .collect();
                fields.push(distances);
            }
            assert!(
                fields.windows(2).any(|pair| pair[0]
                    .iter()
                    .zip(&pair[1])
                    .any(|(a, b)| (a - b).abs() > 1.0)),
                "{kit:?} only changes colour"
            );
        }
        Ok(())
    }

    /// The folded Apollonian sector must produce all three kissing
    /// discs, including their smaller neighbours. Rotate the actual field
    /// around its axis; the light can vary with height, the distance cannot.
    #[test]
    fn the_pearl_packing_has_threefold_symmetry() -> Result<(), String> {
        let map = WorldMap::chosen(
            0,
            Chosen {
                kit: Some(world_gen::content::BiomeKit::Apollonian),
                grow: None,
            },
        );
        let seen = Cpu::default().seen(&map, DVec3::ZERO)?;
        let g = seen.globals();
        let radius = 80.;
        let distance = |p| library::pearls(&g, p, radius).d;
        let mut draws = seed::Rng::new(29);
        let centre = Vec3::Y * (radius * (4. - 2. * 3_f32.sqrt()));
        assert!(distance(centre) < -0.4 * radius);
        let points =
            std::iter::once(centre)
                .chain((0..256).map(|_| {
                    Vec3::new(draws.bipolar(), draws.bipolar(), draws.bipolar()) * radius
                }));
        for p in points {
            let d = distance(p);
            for sign in [-1., 1.] {
                let turn = glam::Quat::from_rotation_z(sign * std::f32::consts::TAU / 3.);
                let rotated = distance(turn * p);
                assert!((rotated - d).abs() < 0.001, "{p}: {d} vs {rotated}");
            }
        }
        Ok(())
    }

    /// Measuring a wider layout moves an island but not the scale of
    /// its banks. Look above the connecting waves and away from launch.
    #[test]
    fn growth_moves_islands_without_inflating_them() -> Result<(), String> {
        use world_gen::content::BiomeKit::{Apollonian, Atlas, Gyroid, Julia};
        let cpu = Cpu::default();
        for kit in [Gyroid, Julia, Apollonian, Atlas] {
            let view = |grow| {
                cpu.seen(
                    &WorldMap::chosen(
                        311,
                        Chosen {
                            kit: Some(kit),
                            grow: Some(grow),
                        },
                    ),
                    DVec3::ZERO,
                )
            };
            let original = view(1.)?;
            let wider = view(2.)?;
            let mut moved = false;
            for island in 1..=3 {
                let centre = Vec3::new(island as f32 * 224., -36., 72.);
                for x in -6..=6 {
                    for z in -6..=6 {
                        let p = centre + Vec3::new(x as f32 * 12., 40., z as f32 * 12.);
                        let d = original.met(p, 2.).probe.d;
                        if d.abs() < 2. {
                            moved |= (wider.met(p, 2.).probe.d - d).abs() > 5.;
                            let translated = wider.met(p + centre, 2.).probe.d;
                            assert!(
                                (translated - d).abs() < 0.01,
                                "{kit:?} at {p}: {d} vs {translated}"
                            );
                        }
                    }
                }
            }
            assert!(moved, "{kit:?} growth moved no surface");
        }
        Ok(())
    }

    /// A vertical miss gets another bank in the next layer. Ask the
    /// complete field at mesh vertices, including both orientations and
    /// the boundaries between cells, without assuming where a catch lies.
    #[test]
    fn atlas_layers_cover_each_others_gaps() -> Result<(), String> {
        let cpu = Cpu::default();
        for seed in 0..6 {
            let map = WorldMap::chosen(
                seed,
                Chosen {
                    kit: Some(world_gen::content::BiomeKit::Atlas),
                    grow: None,
                },
            );
            let seen = cpu.seen(&map, DVec3::ZERO)?;
            for level in [0., -448.] {
                for x in -18..=18 {
                    for z in -18..=18 {
                        let from = Vec3::new(x as f32 * 16., level, z as f32 * 16.);
                        assert!(
                            (0..47).any(|k| {
                                let p = from - Vec3::Y * (k as f32 * 8.);
                                seen.met(p, 8.).probe.d < -2.
                            }),
                            "seed {seed}: open shaft below {from}"
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Leaving by any of the four sides should give a different family,
    /// even across the negative axes; territory names follow the field.
    #[test]
    fn atlas_has_a_choice_at_each_frontier() -> Result<(), String> {
        let cpu = Cpu::default();
        for seed in 0..8 {
            let map = WorldMap::chosen(
                seed,
                Chosen {
                    kit: Some(world_gen::content::BiomeKit::Atlas),
                    grow: None,
                },
            );
            let seen = cpu.seen(&map, DVec3::ZERO)?;
            for x in -4..=4 {
                for z in -4..=4 {
                    let p = Vec3::new(x as f32, 0., z as f32) * 224.;
                    let mut islands = std::collections::HashSet::new();
                    for way in [Vec3::ZERO, Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
                        let name = seen.island(p + way * 224.).ok_or("unnamed island")?.name;
                        assert!(
                            islands.insert(name.clone()),
                            "seed {seed} near {p}: repeated {name}"
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// The specialised query is local to one view, not one territory:
    /// border samples, neighbouring cells and normal taps interleave.
    #[test]
    fn a_chunk_crossing_a_frontier_sees_the_whole_map() -> Result<(), String> {
        let cpu = Cpu::default();
        use world_gen::content::BiomeKit;
        for kit in [BiomeKit::Atlas, BiomeKit::Chasm] {
            for grow in [1., 1.5, 3.] {
                let map = WorldMap::chosen(
                    41,
                    Chosen {
                        kit: Some(kit),
                        grow: Some(grow),
                    },
                );
                for centre in [DVec3::ZERO, DVec3::new(-4096., -2048., 7168.)] {
                    let seen = cpu.seen(&map, centre)?;
                    let corner = Corner::new(&seen, centre);
                    let mut draws = seed::Rng::new(179);
                    for _ in 0..512 {
                        let p =
                            Vec3::new(draws.bipolar(), draws.bipolar(), draws.bipolar()) * 1000.;
                        for tap in [p, p + Vec3::ONE * 0.2, -p, p] {
                            let a = corner.met(tap, 2.);
                            let b = seen.met(corner.corner + tap, 2.);
                            assert_eq!((a.region, a.other), (b.region, b.other));
                            assert!((a.probe.d - b.probe.d).abs() < 0.001, "{centre} + {tap}");
                            assert!((a.probe.tone - b.probe.tone).abs() < 0.001);
                            assert!((a.probe.glow - b.probe.glow).abs() < 0.001);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// A compass works on both sides of the origin. The menu names
    /// actual berths on the field, and crossing in any cardinal direction
    /// reaches a different province without a step in the local light.
    #[test]
    fn landfalls_are_neighbours_not_separate_maps() -> Result<(), String> {
        let cpu = Arc::new(Cpu::default());
        let mut service = WorldService::new(cpu.clone());
        for seed in 0..16 {
            for grow in [None, Some(1.5), Some(3.)] {
                let map = WorldMap::chosen(
                    seed,
                    Chosen {
                        kit: Some(world_gen::content::BiomeKit::Atlas),
                        grow,
                    },
                );
                let seen = cpu.seen(&map, DVec3::ZERO)?;
                let here = |p| seen.island(p).ok_or("no province");
                let stride = library::PROVINCE * grow.unwrap_or(1.);
                // A change of view origin must not move the artist's
                // chart relative to the physical berths (mod five).
                let home = Coast::Lagoon.centre(&map)?;
                for origin in [DVec3::ZERO, DVec3::new(-56128., 512., 13721.)] {
                    let view = View::new(&map, origin, Table::NEAR)?;
                    let chart = atlas_chart(&view).ok_or("no chart")?;
                    let q = chart.truncate() + (home - origin).as_vec3() * chart.w;
                    assert!((chart.w * stride - 1.).abs() < 1e-5);
                    assert!((q / 5. - (q / 5.).round()).length() < 1e-5 && q.y.abs() < 1e-5);
                }
                for coast in Coast::ALL {
                    let lip = coast.berth(&map)?;
                    assert_eq!(here(lip.as_vec3())?.coast, coast);
                    assert!(
                        stand_at(&mut service, &map, lip)?.is_some(),
                        "{coast:?} {seed}"
                    );
                    let centre = coast.centre(&map)?.as_vec3();
                    let mut neighbours = vec![coast];
                    for axis in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
                        let next = here(centre + axis * stride)?.coast;
                        assert!(!neighbours.contains(&next), "{coast:?} repeats {next:?}");
                        neighbours.push(next);
                        let edge = centre + axis * (stride * 0.5);
                        for p in [edge - axis, edge + axis] {
                            assert!(here(p)?.inland < 0.01, "light pops at {p}");
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Every family has its own solid geometry on a kilometre scale, as
    /// opposed to a colour variant of a solid bounding sphere.
    #[test]
    fn every_orbit_has_structure_inside_its_envelope() -> Result<(), String> {
        let map = WorldMap::chosen(
            17,
            Chosen {
                kit: Some(world_gen::content::BiomeKit::Planets),
                grow: None,
            },
        );
        let seen = Cpu::default().seen(&map, DVec3::ZERO)?;
        let g = seen.globals();
        for kind in (0..=library::ORBIT_LOTUS).filter(|&k| k != library::ORBIT_ARC) {
            let mut lo = Vec3::splat(f32::INFINITY);
            let mut hi = -lo;
            let mut open = false;
            for i in -10..=10 {
                for j in -10..=10 {
                    for k in -10..=10 {
                        let p = Vec3::new(i as f32, j as f32, k as f32) * 185.;
                        if p.length() > 2000. {
                            continue;
                        }
                        let s = library::deep_body(&g, kind, p, 0.5);
                        assert!(
                            s.d.is_finite() && s.tone.is_finite() && s.glow.is_finite(),
                            "{kind} {p}: {s:?}"
                        );
                        open |= s.d > 2.;
                        if s.d < 0. {
                            lo = lo.min(p);
                            hi = hi.max(p);
                        }
                    }
                }
            }
            assert!(
                open && (hi - lo).max_element() > 1000.,
                "family {kind} spans {lo}..{hi}, open: {open}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_join_fills_a_gap_but_does_not_change_a_distant_surface() -> Result<(), String> {
        let map = WorldMap::chosen(
            43,
            Chosen {
                kit: Some(world_gen::content::BiomeKit::Planets),
                grow: None,
            },
        );
        let seen = Cpu::default().seen(&map, DVec3::ZERO)?;
        let g = seen.globals();
        let a = library::Sample {
            d: 20.,
            tone: 0.1,
            glow: 0.,
        };
        let b = library::Sample { tone: 0.8, ..a };
        let join = |left, right, phase| {
            library::confluence(
                &g,
                library::PlanetHit {
                    surface: left,
                    body: library::ORBIT_BOX,
                },
                right,
                phase,
            )
            .surface
        };
        let throat = join(a, b, Vec3::ZERO);
        assert!(throat.d < 0. && throat.tone > a.tone && throat.tone < b.tone);
        assert_eq!(throat, join(b, a, Vec3::ZERO));
        assert!(join(a, b, Vec3::splat(0.75)).d < throat.d);
        assert_eq!(
            join(
                a,
                library::Sample {
                    d: a.d + library::JOIN,
                    ..b
                },
                Vec3::ZERO
            ),
            a
        );
        Ok(())
    }

    /// Leaving the launch in any direction must keep finding whole new
    /// planets, including beyond the precision of absolute f32 metres.
    #[test]
    fn planets_fill_distant_space_and_survive_reanchoring() -> Result<(), String> {
        use world_gen::content::BiomeKit;
        let map = WorldMap::chosen(
            43,
            Chosen {
                kit: Some(BiomeKit::Planets),
                grow: None,
            },
        );
        let mut kinds = std::collections::HashSet::new();
        for axis in [DVec3::X, DVec3::Y, DVec3::Z] {
            for n in [-250_000, -512, -9, 9, 512, 250_000] {
                let origin = axis * (f64::from(n) * 5120.0);
                let seen = Seen::new(Arc::new(View::new(&map, origin, Table::NEAR)?));
                let offset = DVec3::new(-1024., 256., 1024.);
                let other = Seen::new(Arc::new(View::new(&map, origin + offset, Table::NEAR)?));
                let mut lo = Vec3::splat(f32::INFINITY);
                let mut hi = -lo;
                let mut body = None;
                for i in -12..=12 {
                    for j in -12..=12 {
                        for k in -12..=12 {
                            let p = Vec3::new(i as f32, j as f32, k as f32) * 160.;
                            let a = seen.met(p, 2.).probe;
                            let b = other.met(p - offset.as_vec3(), 8.).probe;
                            assert!((a.d - b.d).abs() < 0.1, "{origin} + {p}: {a:?} vs {b:?}");
                            if a.d < 0. {
                                lo = lo.min(p);
                                hi = hi.max(p);
                                body = Some(p);
                            }
                        }
                    }
                }
                assert!(
                    (hi - lo).max_element() > 1000.,
                    "no giant at {origin}: {lo}..{hi}"
                );
                let name = seen.island(body.unwrap()).unwrap().name;
                assert_ne!(name, "Transfer");
                kinds.insert(name);
            }
        }
        assert!(kinds.len() >= 3, "{kinds:?}");
        Ok(())
    }

    /// Extended traversal law: kilometres out horizontally and down into
    /// mirrored layers, every curated fractal stays finite, cell-consistent
    /// (`2 m == 8 m`), and contains both navigable open air and solid forms.
    /// Probe local distance changes in the Kleinian folds as a smoke test,
    /// not a global Lipschitz proof.
    #[test]
    fn curated_fractals_sustain_extended_traversal_and_bounds() -> Result<(), String> {
        use world_gen::content::BiomeKit;
        let cpu = Cpu::default();
        for kit in BiomeKit::FRACTALS {
            let chosen = Chosen {
                kit: Some(kit),
                grow: None,
            };
            let map = WorldMap::chosen(19, chosen);
            // Cross all three launch bodies, not the empty space between.
            let centres: &[DVec3] = if kit == BiomeKit::Planets {
                let view = cpu.seen(&map, DVec3::ZERO)?;
                let g = view.globals();
                let slot = view.world.seeds.w - 1;
                let d = f64::from(library::planets_drop(&g, slot));
                let x =
                    f64::from(library::planets_reach(&g, slot)) * std::f64::consts::FRAC_1_SQRT_2;
                &[
                    DVec3::new(0.0, -400.0, -750.0),
                    DVec3::new(x, 0.0, -x),
                    DVec3::new(0.0, -d, -4_600.0),
                ]
            } else {
                &[
                    DVec3::new(1_536.0, 0.0, -2_048.0),
                    DVec3::new(-2_048.0, -1_024.0, 1_536.0),
                ]
            };
            for &centre in centres {
                let seen = cpu.seen(&map, centre)?;
                let offset = if kit == BiomeKit::Planets {
                    (centre - seen.view.origin).as_vec3()
                } else {
                    Vec3::ZERO
                };
                let mut solid = false;
                let mut open = false;
                for ix in -4..=4 {
                    for iy in -3..=3 {
                        for iz in -4..=4 {
                            let p = offset
                                + Vec3::new(ix as f32 * 96.0, iy as f32 * 96.0, iz as f32 * 96.0);
                            let near = seen.met(p, 2.0).probe;
                            let far = seen.met(p, 8.0).probe;
                            assert_eq!(near, far, "{kit:?} at {centre} + {p}");
                            assert!(
                                near.d.is_finite()
                                    && (0.0..=1.0).contains(&near.tone)
                                    && (0.0..=1.0).contains(&near.glow),
                                "{kit:?} invalid sample {near:?}"
                            );
                            solid |= near.d < -1.0;
                            open |= near.d > 12.0;
                        }
                    }
                }
                assert!(
                    solid && open,
                    "{kit:?} at {centre}: solid={solid}, open={open}"
                );
            }
        }
        // Sample both axis-aligned and diagonal steps across the folds.
        let chosen = Chosen {
            kit: Some(BiomeKit::Kleinian),
            grow: None,
        };
        for seed in 0..4 {
            let map = WorldMap::chosen(seed, chosen);
            let seen = cpu.seen(&map, DVec3::ZERO)?;
            for ix in -6..=6 {
                for iy in -4..=4 {
                    for iz in -6..=6 {
                        let p = Vec3::new(ix as f32 * 85.0, iy as f32 * 85.0, iz as f32 * 85.0);
                        for way in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::ONE.normalize()] {
                            let delta = way * 0.1;
                            let jump = (seen.met(p - delta, 2.0).probe.d
                                - seen.met(p + delta, 2.0).probe.d)
                                .abs();
                            assert!(
                                jump <= 0.201,
                                "Kleinian seed {seed} at {p}: {jump} m in 20 cm along {way}"
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Courses must stand whole over atlas frontiers. Compare two
    /// independently packed views with different anchors, checking both
    /// the distance and the paint on the near and far rendering paths.
    #[test]
    fn courses_do_not_change_when_the_view_moves() -> Result<(), String> {
        use world_gen::content::BiomeKit::{self, Pleat, Silk, Volute};
        for kit in BiomeKit::FRACTALS.into_iter().chain([Silk, Volute, Pleat]) {
            let chosen = Chosen {
                kit: Some(kit),
                grow: None,
            };
            let map = WorldMap::chosen(73, chosen);
            let from = |origin| -> Result<Seen, String> {
                Ok(Seen::new(Arc::new(View::new(&map, origin, Table::NEAR)?)))
            };
            let a = from(DVec3::ZERO)?;
            let b = from(DVec3::new(3072.0, -1024.0, -4096.0))?;
            for k in -128..=128 {
                let p = Vec3::new(23.0, 0.75, -36.0) * k as f32;
                let near = a.met(p, 2.0);
                let far = b.met(p - b.view.origin.as_vec3(), 8.0);
                assert!(near.region != NO_WORLD && far.region != NO_WORLD);
                assert!((near.probe.d - far.probe.d).abs() < 0.01, "{kit:?} at {p}");
                for (x, y) in a.colour(&near, 1.0).into_iter().zip(b.colour(&far, 1.0)) {
                    assert!((x - y).abs() < 0.01, "{kit:?} at {p}");
                }
            }
        }
        Ok(())
    }

    /// Off the launch the two slopes must face one another with an
    /// uninterrupted run between them. Sample the composed field (not
    /// just the kit), so a hollow cutting the ride fails this check too.
    #[test]
    fn the_first_banks_are_one_ride() -> Result<(), String> {
        use world_gen::content::BiomeKit::{Pleat, Silk, Volute};
        let cpu = Cpu::default();
        for kit in [Silk, Volute, Pleat] {
            for seed in 0..4 {
                let map = WorldMap::chosen(
                    seed,
                    Chosen {
                        kit: Some(kit),
                        grow: None,
                    },
                );
                let seen = cpu.seen(&map, DVec3::ZERO)?;
                let d = |x, y, z| seen.met(Vec3::new(x, y, z), 2.0).probe.d;
                for z in [-24.0, -32.0, -40.0] {
                    let mut last = None;
                    for x in 0..=44 {
                        let at = x as f32;
                        let h = (-90..=10)
                            .rev()
                            .find(|y| d(at, *y as f32, z) < 0.0)
                            .ok_or_else(|| format!("{kit:?} seed {seed}: gap at {x}, {z}"))?;
                        if let Some(prev) = last {
                            assert!(i32::abs(h - prev) <= 2, "{kit:?}: step at {x}, {z}");
                        }
                        last = Some(h);
                        if x == 0 || x == 44 {
                            let y = h as f32;
                            let dx = d(at + 1.0, y, z) - d(at - 1.0, y, z);
                            let dy = d(at, y + 1.0, z) - d(at, y - 1.0, z);
                            let slope = if x == 0 { dx } else { -dx } / dy;
                            assert!(
                                (1.1..2.0).contains(&slope),
                                "{kit:?}: slope {slope} at {x}, {z}"
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Read transverse silhouettes from the composed field. Silk and
    /// Pleat need two distinct chutes between three crests. Volute's
    /// inner shortcut must be separated from the main orbit by daylight
    /// all the way down. Ignore anything narrower than a landing zone.
    #[test]
    fn opening_lines_are_separated_by_rideable_widths() -> Result<(), String> {
        use world_gen::content::BiomeKit::{Pleat, Silk, Volute};
        let cpu = Cpu::default();
        for (kit, z, across, heights, needed) in [
            (Silk, -80.0, -54..190, -40..70, 3),
            (Pleat, -200.0, -158..200, -12..110, 3),
            (Volute, -62.0, -60..200, -120..40, 2),
        ] {
            for seed in 0..4 {
                let map = WorldMap::chosen(
                    seed,
                    Chosen {
                        kit: Some(kit),
                        grow: None,
                    },
                );
                let seen = cpu.seen(&map, DVec3::ZERO)?;
                let mut lines = 0;
                let mut solid = 0;
                let mut air = 0;
                for x in across.clone() {
                    if heights
                        .clone()
                        .step_by(8)
                        .any(|y| seen.met(Vec3::new(x as f32, y as f32, z), 2.0).probe.d < 0.0)
                    {
                        air = 0;
                        solid += 1;
                        if solid == 10 {
                            lines += 1;
                        }
                    } else {
                        air += 1;
                        if air >= 10 || solid < 10 {
                            solid = 0;
                        }
                    }
                }
                assert!(lines >= needed, "{kit:?} seed {seed}: only {lines} lines");
            }
        }
        Ok(())
    }

    /// From just inside the deck rim, a rider can see a broad strip
    /// of the inner orbit across the gap, not just its leading edge.
    #[test]
    fn volute_shows_the_landing_before_takeoff() -> Result<(), String> {
        use world_gen::content::BiomeKit::Volute;
        let cpu = Cpu::default();
        let eye = Vec3::new(9.0, 2.6, -10.0);
        for seed in 0..4 {
            let map = WorldMap::chosen(
                seed,
                Chosen {
                    kit: Some(Volute),
                    grow: None,
                },
            );
            let seen = cpu.seen(&map, DVec3::ZERO)?;
            let solid = |p| seen.met(p, 2.0).probe.d < 0.0;
            let mut width = 0;
            let mut best = 0;
            for x in 106..195 {
                let point = |y: i32| Vec3::new(x as f32, y as f32, -80.0);
                let visible = (-80..40).rev().find(|&y| solid(point(y))).is_some_and(|y| {
                    let above = point(y + 1);
                    (1..100).all(|i| !solid(eye.lerp(above, i as f32 / 100.0)))
                });
                width = if visible { width + 1 } else { 0 };
                best = best.max(width);
            }
            assert!(best >= 30, "seed {seed}: only {best} m of visible landing");
        }
        Ok(())
    }

    /// Flood the two bows on the coarsest mesh lattice, above the
    /// shoulders of the river. Each crown must connect back down to
    /// *both* feet without running out of the launch's chunk view.
    #[test]
    fn silk_bows_are_whole_in_the_launch_view() -> Result<(), String> {
        use glam::IVec3;
        use std::collections::HashSet;
        use world_gen::content::BiomeKit::Silk;
        use world_gen::explore::chunks::{COARSEST, FINEST_CELL, VIEW};
        let cpu = Cpu::default();
        let cell = FINEST_CELL * (1 << COARSEST) as f32;
        for seed in 0..4 {
            let map = WorldMap::chosen(
                seed,
                Chosen {
                    kit: Some(Silk),
                    grow: None,
                },
            );
            let seen = cpu.seen(&map, DVec3::ZERO)?;
            let mut visited = HashSet::new();
            let mut bows = 0;
            // Sweep a vertical plane through the middle of the bend.
            let seeds = (0..(VIEW as f32 / cell) as i32).flat_map(|z| {
                (120..240).step_by(16).map(move |y| {
                    (Vec3::new(120.0, y as f32, 0.0) / cell).as_ivec3() - IVec3::Z * z
                })
            });
            for start in seeds {
                let mut stack = vec![start];
                let mut left = false;
                let mut right = false;
                while let Some(index) = stack.pop() {
                    let p = index.as_vec3() * cell;
                    if p.y < 56.0 || !visited.insert(index) || seen.met(p, cell).probe.d >= 0.0 {
                        continue;
                    }
                    assert!(
                        p.as_dvec3().length() < VIEW,
                        "seed {seed}: bow clipped at {p}"
                    );
                    if p.y < 56.0 + cell {
                        left |= p.x < 0.0;
                        right |= p.x > 200.0;
                    }
                    for axis in [IVec3::X, IVec3::Y, IVec3::Z] {
                        stack.extend([index + axis, index - axis]);
                    }
                }
                bows += i32::from(left && right);
            }
            assert!(bows >= 2, "seed {seed}: only {bows} complete bows");
        }
        Ok(())
    }

    /// A high line is an option from the very first throw. Aim up
    /// without turning, using the actual ballistic trajectory and field.
    #[test]
    fn launch_decks_have_a_forward_grapple() -> Result<(), String> {
        use world_gen::build::{HOOK_FALL, HOOK_LIFE, HOOK_RADIUS, HOOK_SPEED};
        use world_gen::content::BiomeKit::{Pleat, Silk, Volute};
        use world_gen::explore::Flight;
        let mut service = WorldService::new(Arc::new(Cpu::default()));
        for kit in [Silk, Volute, Pleat] {
            for seed in 0..4 {
                let map = WorldMap::chosen(
                    seed,
                    Chosen {
                        kit: Some(kit),
                        grow: None,
                    },
                );
                let from = DVec3::Y * 2.6;
                let mut caught = false;
                for pitch in (25..=65).step_by(2) {
                    let (s, c) = (pitch as f32).to_radians().sin_cos();
                    let flight = Flight {
                        from,
                        velocity: Vec3::new(0.0, s, -c) * HOOK_SPEED,
                        fall: HOOK_FALL,
                        seconds: HOOK_LIFE,
                        radius: HOOK_RADIUS,
                        focus: from,
                    };
                    if service
                        .trace(&map, &flight)?
                        .is_some_and(|hit| hit.point.y > from.y + 60.0 && hit.normal.y < -0.3)
                    {
                        caught = true;
                        break;
                    }
                }
                assert!(caught, "{kit:?} seed {seed}: no overhead launch hold");
            }
        }
        Ok(())
    }

    /// Follow the lower surface upwards from inside it. This also checks
    /// for daylit cracks and for clearance below the transfers.
    fn recovery_height(seen: &Seen, x: f32, z: f32) -> f32 {
        let inside = |y| seen.met(Vec3::new(x, y, z), 2.0).probe.d < 0.0;
        let (mut lo, mut hi) = (-320.0, -130.0);
        assert!(inside(lo) && !inside(hi), "no clear runout at {x}, {z}");
        for _ in 0..15 {
            let mid = (lo + hi) * 0.5;
            if inside(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi
    }

    /// The outer mirrored seam of the orbit used to have 1.76 km of
    /// entirely flat floor at z=0. Cross it in metre steps. Require a
    /// surfable bank within a short run and a continuous transfer even
    /// where the radial derivative reverses at the mirror.
    #[test]
    fn no_dead_stretch_between_orbits() -> Result<(), String> {
        use world_gen::content::BiomeKit::Volute;
        let cpu = Cpu::default();
        for seed in 0..3 {
            let map = WorldMap::chosen(
                seed,
                Chosen {
                    kit: Some(Volute),
                    grow: None,
                },
            );
            let seen = cpu.seen(&map, DVec3::ZERO)?;
            for z in [0.0, 128.0, -192.0] {
                let mut last = recovery_height(&seen, -1874.0, z);
                let mut flat = 0;
                for x in -1873..=-174 {
                    let h = recovery_height(&seen, x as f32, z);
                    let slope = (h - last).abs();
                    assert!(slope < 1.5, "step at {x}, {z}: {last} to {h}");
                    flat = if slope > 1.04 { 0 } else { flat + 1 };
                    assert!(flat < 48, "{flat} m without a bank at {x}, {z}");
                    last = h;
                }
            }
        }
        Ok(())
    }

    /// Even far from the main ride, a throw can catch a transfer well
    /// above the recovery floor. Trace the hook's ballistic arc, including
    /// between ramps and across the mirrored ends of a course cell.
    #[test]
    fn remote_runouts_have_reachable_overhead_holds() -> Result<(), String> {
        use world_gen::build::{HOOK_FALL, HOOK_LIFE, HOOK_RADIUS, HOOK_SPEED};
        use world_gen::content::BiomeKit::{Pleat, Silk, Volute};
        use world_gen::explore::Flight;
        let cpu = Arc::new(Cpu::default());
        let mut service = WorldService::new(cpu.clone());
        for (kit, x) in [(Silk, -448.0), (Pleat, -448.0), (Volute, -1024.0)] {
            let map = WorldMap::chosen(
                17,
                Chosen {
                    kit: Some(kit),
                    grow: None,
                },
            );
            let seen = cpu.seen(&map, DVec3::ZERO)?;
            for z in (-1024..=1024).step_by(32) {
                let y = recovery_height(&seen, x, z as f32);
                let from = Vec3::new(x, y + 1.6, z as f32).as_dvec3();
                let mut caught = false;
                for angle in (-75..=75).step_by(5) {
                    let (s, c) = (angle as f32).to_radians().sin_cos();
                    let flight = Flight {
                        from,
                        velocity: Vec3::new(0.0, c, s) * HOOK_SPEED,
                        fall: HOOK_FALL,
                        seconds: HOOK_LIFE,
                        radius: HOOK_RADIUS,
                        focus: from,
                    };
                    if service
                        .trace(&map, &flight)?
                        .is_some_and(|hit| hit.point.y > from.y + 40.0 && hit.normal.y < -0.3)
                    {
                        caught = true;
                        break;
                    }
                }
                assert!(caught, "{kit:?}: no overhead catch from {from}");
            }
        }
        Ok(())
    }

    /// At different depths along the descent, there is more than one
    /// direction to cast a hook. Count only throws through open air.
    #[test]
    fn mandelbulb_grapple_options_below_the_opening() -> Result<(), String> {
        use world_gen::build::{HOOK_FALL, HOOK_LIFE, HOOK_RADIUS, HOOK_SPEED};
        use world_gen::content::BiomeKit::Bulbs;
        use world_gen::explore::Flight;
        let cpu = Arc::new(Cpu::default());
        let mut service = WorldService::new(cpu.clone());
        for seed in 0..6 {
            let map = WorldMap::chosen(
                seed,
                Chosen {
                    kit: Some(Bulbs),
                    grow: None,
                },
            );
            let spawn = spawn_near(&mut service, &map, DVec3::ZERO, TEST_LENS)?
                .ok_or_else(|| format!("Bulbs seed {seed} has nowhere to stand"))?;
            let probe = |p: DVec3| cpu.probe(&map, p, 2.0).d;
            let mut checked = 0;
            let (sy, cy) = spawn.yaw.sin_cos();
            let ahead = DVec3::new(f64::from(-sy), 0.0, f64::from(-cy));
            for (drop, forward) in [(140.0, 50.0), (260.0, 65.0), (380.0, 80.0)] {
                let from = spawn.at + ahead * forward - DVec3::Y * drop;
                if probe(from) <= 4.0 {
                    continue;
                }
                checked += 1;
                let mut azimuths = 0_u32;
                for k in 0..8_u32 {
                    let az = k as f32 * std::f32::consts::FRAC_PI_4;
                    let (sa, ca) = az.sin_cos();
                    let mut caught = false;
                    for pitch_deg in [-15.0_f32, 15.0] {
                        let (sp, cp) = pitch_deg.to_radians().sin_cos();
                        let flight = Flight {
                            from,
                            velocity: Vec3::new(cp * sa, sp, cp * ca) * HOOK_SPEED,
                            fall: HOOK_FALL,
                            seconds: HOOK_LIFE,
                            radius: HOOK_RADIUS,
                            focus: from,
                        };
                        if service.trace(&map, &flight)?.is_some() {
                            caught = true;
                            break;
                        }
                    }
                    azimuths += u32::from(caught);
                }
                assert!(
                    azimuths >= 3,
                    "Bulbs seed {seed} at {from}: only {azimuths}/8 grapple azimuths bit"
                );
            }
            assert!(checked > 0, "seed {seed}: no open grapple station");
        }
        Ok(())
    }

    /// Mandelbulb's staggered lower archipelago preserves open sky, launch
    /// vista and substantial open air at every elevation slice (no flat
    /// artificial floor), while closing almost all bottomless vertical
    /// chimneys.
    #[test]
    fn mandelbulb_preserves_open_space_and_has_no_flat_floor() -> Result<(), String> {
        use world_gen::content::BiomeKit::Bulbs;
        let cpu = Arc::new(Cpu::default());
        let mut service = WorldService::new(cpu.clone());
        for seed in 0..4 {
            let map = WorldMap::chosen(
                seed,
                Chosen {
                    kit: Some(Bulbs),
                    grow: None,
                },
            );
            let spawn = spawn_near(&mut service, &map, DVec3::ZERO, TEST_LENS)?
                .ok_or_else(|| format!("Bulbs seed {seed} has nowhere to stand"))?;
            let (sy, cy) = spawn.yaw.sin_cos();
            let ahead = DVec3::new(f64::from(-sy), 0.0, f64::from(-cy));
            let eye = spawn.at + DVec3::Y * 1.6;
            for dist in [20.0, 35.0, 50.0, 65.0, 80.0] {
                let d = cpu.probe(&map, eye + ahead * dist, 2.0).d;
                assert!(
                    d > 1.0,
                    "Bulbs seed {seed}: vista choked at {dist} m (d={d:.2})"
                );
            }
            for climb in [80.0, 160.0, 240.0] {
                let d = cpu
                    .probe(&map, spawn.at + ahead * 60.0 + DVec3::Y * climb, 2.0)
                    .d;
                assert!(
                    d > 12.0,
                    "Bulbs seed {seed}: upper sky closed at +{climb} m (d={d:.2})"
                );
            }
            let (clear, over) = overreach_at(&map, -DVec3::Y * 300., 512);
            assert!(
                clear > 0 && over == 0,
                "seed {seed}: {over} overreaches in {clear} checks"
            );
            let mut open_total = 0_u32;
            let mut sample_total = 0_u32;
            let mut caught_cols = 0_u32;
            let mut total_cols = 0_u32;
            let mut slice_open = [0_u32; 14];
            let mut slice_total = [0_u32; 14];
            for ix in -5..=5_i32 {
                for iz in -5..=5_i32 {
                    let x = f64::from(ix) * 55.0;
                    let z = f64::from(iz) * 55.0;
                    let mut hit_solid = false;
                    for (k, (so, st)) in slice_open.iter_mut().zip(&mut slice_total).enumerate() {
                        let y = -60.0 - k as f64 * 40.0;
                        let d = cpu.probe(&map, DVec3::new(x, y, z), 2.0).d;
                        assert_eq!(d, cpu.probe(&map, DVec3::new(x, y, z), 8.0).d);
                        sample_total += 1;
                        *st += 1;
                        if d > 0.0 {
                            open_total += 1;
                            *so += 1;
                        } else {
                            hit_solid = true;
                        }
                    }
                    total_cols += 1;
                    caught_cols += u32::from(hit_solid);
                }
            }
            let open_share = f64::from(open_total) / f64::from(sample_total);
            assert!(
                (0.45..=0.85).contains(&open_share),
                "Bulbs seed {seed}: open air share {open_share:.2} outside [0.45, 0.85]"
            );
            for (k, (&so, &st)) in slice_open.iter().zip(&slice_total).enumerate() {
                let slice_share = f64::from(so) / f64::from(st);
                let y = -60.0 - k as f64 * 40.0;
                assert!(
                    slice_share >= 0.25,
                    "Bulbs seed {seed}: slice y={y} has only {:.1}% open air (floor-like)",
                    slice_share * 100.0
                );
            }
            let col_share = f64::from(caught_cols) / f64::from(total_cols);
            assert!(
                col_share >= 0.90,
                "Bulbs seed {seed}: only {:.1}% of vertical columns meet geometry",
                col_share * 100.0
            );
        }
        Ok(())
    }

    /// How many of `tries` points round region (0, 0, 0)'s middle claim
    /// more room than they have: the field says the point is `d` clear,
    /// and a point 0.9 `d` away along one of six ways is inside by more
    /// than a metre. A true bound never does (a march steps `d` safely).
    fn overreach(map: &WorldMap, tries: u32) -> (u32, u32) {
        overreach_at(map, map.region(glam::IVec3::ZERO).centre(), tries)
    }

    fn overreach_at(map: &WorldMap, centre: DVec3, tries: u32) -> (u32, u32) {
        let cpu = Cpu::default();
        let mut draws = seed::Rng::new(0x9E37_79B9);
        let mut unit = || f64::from(draws.bipolar());
        let ways = [
            DVec3::X,
            -DVec3::X,
            DVec3::Y,
            -DVec3::Y,
            DVec3::Z,
            -DVec3::Z,
        ];
        let (mut clear, mut over) = (0, 0);
        for _ in 0..tries {
            let p = centre + DVec3::new(unit(), unit(), unit()) * 400.0;
            let d = cpu.probe(map, p, 2.0).d;
            if !(4.0..300.0).contains(&d) {
                continue;
            }
            clear += 1;
            let lands = |w: &DVec3| cpu.probe(map, p + *w * f64::from(d) * 0.9, 2.0).d;
            over += u32::from(ways.iter().any(|w| lands(w) < -1.0));
        }
        (clear, over)
    }

    /// Away from the two ends, the generator of the west gallery
    /// preserves the material as well as the section and its windows.
    #[test]
    fn a_station_further_is_a_quarter_turn() -> Result<(), String> {
        let map = WorldMap::chosen(
            1,
            Chosen {
                kit: Some(world_gen::content::BiomeKit::Chasm),
                grow: None,
            },
        );
        let seen = Cpu::default().seen(&map, DVec3::ZERO)?;
        let g = seen.globals();
        let axis = library::SCREW_AXIS;
        let mut draws = seed::Rng::new(106);
        for _ in 0..2048 {
            let s = 340. + 166. * draws.bipolar();
            // Include empty space: even samples off the wall carry paint.
            let y = 120. * draws.bipolar();
            let z = 120. * draws.bipolar();
            let sample = |x, dy, dz| {
                library::screw(&g, Vec3::new(x, axis.x + dy, axis.y + dz), library::AIR)
            };
            let a = sample(-s, y, z);
            let b = sample(-s - library::SCREW_STEP, -z, y);
            assert!(
                (0.0..=1.0).contains(&a.tone),
                "tone {} at ({s}, {y}, {z})",
                a.tone
            );
            assert!((0.0..=1.0).contains(&a.glow));
            assert!((a.d - b.d).abs() < 0.001, "at {s} ({y}, {z})");
            assert!((a.tone - b.tone).abs() < 0.001);
            assert!((a.glow - b.glow).abs() < 0.001);
        }
        Ok(())
    }

    /// The crown of the nave, the open-air helicoids, both sides of
    /// the spiral and the start of the quasiperiodic caverns. Include
    /// the boundaries between the three different distance formulae.
    #[test]
    fn chasm_steps_leave_room_at_the_joins() {
        for grow in [1., 1.5, 3.] {
            let map = WorldMap::chosen(
                19,
                Chosen {
                    kit: Some(world_gen::content::BiomeKit::Chasm),
                    grow: Some(grow),
                },
            );
            // Close approaches can be false positives too. A ray
            // grazing this empty join must stay beyond even the widest
            // hit tolerance of the far pass (one outer mesh cell).
            let margin =
                ChunkKey::holding(DVec3::ZERO, world_gen::explore::chunks::COARSEST).cell();
            let cpu = Cpu::default();
            for x in -24..=24 {
                for y in [-336.1, -336., -335.9] {
                    let p = DVec3::new(f64::from(x) * 67., y, 0.) * f64::from(grow);
                    let d = cpu.probe(&map, p, margin).d;
                    assert!(d >= margin, "false surface at {p}: d={d}");
                }
            }
            for centre in [
                DVec3::new(-420., 0., -96.),
                DVec3::new(-32., -112., -481.),
                DVec3::new(0., -336., 0.),
            ] {
                let (clear, over) = overreach_at(&map, centre * f64::from(grow), 4096);
                assert!(
                    clear > 0 && over == 0,
                    "{over} of {clear} at {centre} × {grow}"
                );
            }
        }
    }

    /// Every world grown as its own growth says (`Interior::grow`) is a
    /// bound no worse than as authored: no more of its points claim room
    /// they do not have. (Juliabulb, grown twice, did: 9 of 833 points
    /// against none, and it stays as authored.)
    #[test]
    fn every_world_stays_a_bound_when_its_layout_grows() {
        use world_gen::content::ALL_BIOME_KITS;
        use world_gen::explore::Chosen;
        let mut grown = 0;
        for kit in ALL_BIOME_KITS {
            let Some(world) = kit.world() else { continue };
            let at = |grow: f32| {
                let map = WorldMap::chosen(
                    5,
                    Chosen {
                        kit: Some(kit),
                        grow: Some(grow),
                    },
                );
                overreach(&map, 1024)
            };
            let grow = world.interior.grow;
            if grow == 1.0 {
                continue;
            }
            let (clear, authored) = at(1.0);
            let (grown_clear, over) = at(grow);
            eprintln!(
                "{kit:?}: as authored {authored} of {clear}, grown {grow} {over} of {grown_clear}"
            );
            assert!(
                over <= authored + 1,
                "{kit:?} grown {grow}: {over} of {grown_clear} points claim too much room, {authored} of {clear} as authored"
            );
            grown += 1;
        }
        assert!(grown > 0, "no world grows");
    }

    /// Known defect: the worlds of 1 to 32 whose spawn is not found again
    /// by `stand_at` from where it stands (found in stack plan F-seeds,
    /// when this test went from worlds 1 and 7 to 1 to 32). Main
    /// (34af9f93c), whose fractal-surf is the same code: the same 2 of 32.
    const SPAWN_LOST: [u64; 2] = [12, 18];

    /// Known defect: the worlds of 1 to 32 whose spawn's chunk has a vertex
    /// half a metre or more off the field (8, 13, 16, 21, 31) or no surface
    /// (12). Found in stack plan F-seeds, when this test went from world 7
    /// to 1 to 32. Main (34af9f93c), whose fractal-surf is the same code:
    /// the same 6 of 32.
    const OFF_THE_FIELD: [u64; 6] = [8, 12, 13, 16, 21, 31];

    /// Whether a mesh vertex `d` m from the field lies on it: within half a
    /// metre, and a number (a vertex the field cannot be measured at is not
    /// on it).
    fn on_the_field(d: f32) -> bool {
        d.is_finite() && d.abs() < 0.5
    }

    /// A vertex is on the field only a finite distance under half a metre
    /// from it: not at the half metre, not beyond, and not where the
    /// distance is no number.
    #[test]
    fn on_the_field_takes_only_a_near_finite_distance() {
        for d in [0.0, 0.49, -0.49] {
            assert!(on_the_field(d), "{d}");
        }
        for d in [0.5, -0.5, 3.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!on_the_field(d), "{d}");
        }
    }

    /// World `seed`'s spawn, by the map's search run on the CPU's field:
    /// whether it is on a surface, in the open, faces somewhere, and
    /// passes its own checks again when returned to; and whether the chunk
    /// under it has a surface, and its mesh lies on the field (every
    /// vertex within a fraction of a cell of it).
    fn a_spawn(seed: u64) -> [Result<(), String>; 2] {
        let cpu = Arc::new(Cpu::default());
        let mut service = WorldService::new(cpu.clone());
        let map = WorldMap::new(seed);
        let spawn = match spawn_near(&mut service, &map, DVec3::ZERO, TEST_LENS) {
            Ok(Some(spawn)) => spawn,
            Ok(None) => return [(); 2].map(|()| Err("nowhere to stand".to_string())),
            Err(e) => return [Err(e.clone()), Err(e)],
        };
        let mut stands = || -> Result<(), String> {
            if !spawn.yaw.is_finite() {
                return Err(format!("it faces {}", spawn.yaw));
            }
            let again = stand_at(&mut service, &map, spawn.at)?;
            if !again.is_some_and(|p| p.distance(spawn.at) < 0.5) {
                return Err(format!("{} stood at {again:?}", spawn.at));
            }
            Ok(())
        };
        let meshed = || -> Result<(), String> {
            let key = ChunkKey::holding(spawn.at - DVec3::Y * 2.0, 0);
            let mesh = cpu
                .chunk(&map, key)?
                .mesh
                .ok_or("no surface in the spawn's chunk")?;
            for p in mesh.positions() {
                let d = cpu.probe(&map, key.corner() + p.as_dvec3(), key.cell()).d;
                if !on_the_field(d) {
                    return Err(format!("{p} is {d} m off the field"));
                }
            }
            Ok(())
        };
        [stands(), meshed()]
    }

    /// In every world of `seeds`, mapped on the test's share of the cores,
    /// the spawn stands on something and the chunk under it is meshed on
    /// the field ([`a_spawn`]), but in those of [`SPAWN_LOST`] and of
    /// [`OFF_THE_FIELD`], exactly: a world that fails and is not listed is
    /// wrong, and so is a listed world that holds now (take that one off
    /// the list, which only shrinks).
    fn spawns_stand_on_a_meshed_field(seeds: std::ops::RangeInclusive<u64>) {
        let seeds: Vec<u64> = seeds.collect();
        let held = work::par_map(&seeds, &work::Budget::process(), |&seed| a_spawn(seed));
        let mut wrong = Vec::new();
        for (held, seed) in held.into_iter().zip(&seeds) {
            let [stands, meshed] = held.expect("a world's check panicked");
            for (what, held, listed) in [
                ("the spawn", stands, &SPAWN_LOST[..]),
                ("the spawn's chunk", meshed, &OFF_THE_FIELD[..]),
            ] {
                match (held, listed.contains(seed)) {
                    (Err(e), false) => wrong.push(format!("seed {seed}, {what}, not listed: {e}")),
                    (Ok(()), true) => wrong.push(format!("seed {seed}, {what}: listed, holds now")),
                    _ => {}
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The worlds of 1 to 12.
    #[test]
    fn a_spawn_stands_on_something_and_its_chunk_is_meshed_on_the_field() {
        spawns_stand_on_a_meshed_field(1..=12);
    }
}
