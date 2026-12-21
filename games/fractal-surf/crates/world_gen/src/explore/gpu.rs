//! The world on the GPU (`docs/gpu-fields.md`): the WGSL library holding
//! every ported world's field and the map they stand in, and the numbers
//! it reads -- a table of the regions round the camera, each with its
//! world's block (`build::volume::gpu`), the columns they stand in, and
//! the map's and the hollows' own numbers.
//!
//! Everything the GPU sees is local to the floating origin, but a region's
//! record is not: its world's block is seen from the region's own anchor
//! (`Region::anchor`), and the shader adds the origin less the anchor to a
//! point before asking the region's field (`region_heads`). So a record
//! changes only when its region does, and the table is written a slice at a
//! time as the camera moves. What `f32` cannot hold far out -- a column's
//! cell, a hollow's cell, the layer a height is in -- is split here, in
//! `f64`, into whole cells and an offset.

use std::sync::Arc;

use glam::{DVec2, DVec3, IVec2, IVec3};
use crate::art::MaterialFamily;

use super::chunks;
use super::map::{
    Column, FADE, FADE_SLOPE, LAYER, MELT, NEAR, REACH, REGION, ROUND, Region, WAVER, WAVER_GAIN,
    WAVER_LACUNARITY, WAVER_OCTAVES, WAVER_SPAN, WAVER_STRETCH, WAVER_TILE, WorldMap,
};
use super::structure::{
    GROWTH_MOST, JITTER, OPENNESS, REACH as HOLLOW_REACH, ROOF, SCALES, growth,
};
use crate::build::volume::gpu::{FLOATS, FRAMES, GpuField, GpuParams, WORDS};
use crate::build::volume::{Interior, interior_of};
use crate::content::{ALL_BIOME_KITS, BiomeKit};

/// A table of the regions round a point the GPU sees the world from: its
/// columns along each side, and its layers. The shader reads its size from
/// the world's uniform (`world_uniform`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Table {
    pub across: i32,
    pub layers: i32,
}

impl Table {
    /// The far march's: a view of 30 km needs every column within 15
    /// cells, and their neighbours; and a view up or down, even across an
    /// abyss, fades into the haze before it passes its layers.
    pub const FAR: Self = Self {
        across: 32,
        layers: 31,
    };

    /// The world service's (`explore::service`): the chunks, the spawn's
    /// search and what it looks round for, all within its view's reach (3 km)
    /// of its origin, and the regions round them.
    pub const NEAR: Self = Self {
        across: 10,
        layers: 9,
    };

    /// Regions the table holds.
    pub fn regions(self) -> usize {
        usize::try_from(self.across * self.across * self.layers).unwrap_or(0)
    }

    /// The table's least region (its least column's cell, x and z, and its
    /// least layer, y), for a table round `centre`.
    pub fn least(self, centre: DVec3) -> IVec3 {
        let column = (DVec2::new(centre.x, centre.z) / REGION).floor().as_ivec2();
        let layer = crate::num::floor_i32_f64((centre.y / LAYER).floor());
        IVec3::new(
            column.x - self.across / 2,
            layer - self.layers / 2,
            column.y - self.across / 2,
        )
    }

    /// Whether the table from `least` holds region `id`.
    pub fn holds(self, least: IVec3, id: IVec3) -> bool {
        let at = id - least;
        at.cmpge(IVec3::ZERO).all()
            && at
                .cmplt(IVec3::new(self.across, self.layers, self.across))
                .all()
    }

    /// Where region `id` is held in the table, wherever the table is: each
    /// of its cells and layers wrapped round the table's sides, so a region
    /// keeps its slot while it stays in the table, and a move rewrites only
    /// the slots of the regions it brings in.
    pub fn slot(self, id: IVec3) -> usize {
        let x = id.x.rem_euclid(self.across);
        let z = id.z.rem_euclid(self.across);
        let y = id.y.rem_euclid(self.layers);
        usize::try_from(x + self.across * (z + self.across * y)).unwrap_or(0)
    }

    /// Every region the table from `least` holds.
    pub fn ids(self, least: IVec3) -> impl Iterator<Item = IVec3> {
        let Self { across, layers } = self;
        (0..layers).flat_map(move |y| {
            (0..across).flat_map(move |z| (0..across).map(move |x| least + IVec3::new(x, y, z)))
        })
    }
}

/// The stops of a region's palette the GPU holds.
const STOPS: usize = 16;

/// Words in one region's record (the WGSL `Region`): its look (4), its
/// palette (4 a stop), its creatures' life (8, `build::Life::words`), its
/// world's block, and its frames (12 each).
pub const REGION_WORDS: usize = 4 + 4 * STOPS + 8 + FLOATS + WORDS + 12 * FRAMES;

/// Words in the world's uniform (the WGSL `World`).
pub const WORLD_WORDS: usize = 4 * (7 + 4 * SCALES.len() + 1);

/// What a slot of a table holds past its edge, or a region's world when
/// none was found for it.
pub const NO_WORLD: u32 = u32::MAX;

/// Every ported field, once each (the canyon kits share theirs), in the
/// order of their ids.
pub fn ported() -> &'static [GpuField] {
    static PORTED: std::sync::OnceLock<Vec<GpuField>> = std::sync::OnceLock::new();
    PORTED.get_or_init(|| {
        let mut out: Vec<GpuField> = Vec::new();
        for gpu in ALL_BIOME_KITS.iter().map(|kit| interior_of(*kit).gpu) {
            if !out.iter().any(|seen| seen.entry == gpu.entry) {
                out.push(gpu);
            }
        }
        out
    })
}

/// The id of an interior's GPU field (its place in [`ported`]), or
/// [`NO_WORLD`].
pub fn world_id(interior: &Interior) -> u32 {
    ported()
        .iter()
        .position(|seen| seen.entry == interior.gpu.entry)
        .map_or(NO_WORLD, crate::num::index32)
}

/// Which worlds' fields a library holds (`library`): all of them, one
/// dedicated kit's field alone, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fields {
    All,
    Only(BiomeKit),
    None,
}

/// The WGSL library: the volume engine's helpers, the map and the islands,
/// the fields of every ported world (`All`), or none for a pass that only
/// finds where the worlds stand (`None`), `world_drawn` saying which, and
/// `world_field`, which picks a region's.
///
/// The game's march holds every world (`game::rendering::far`): a ray
/// crosses from region to region, so a texel has no one world to march it
/// with. Such a shader is slower than one world's where it marches one
/// (its registers are set by the heaviest: 11-34% on a view of one world,
/// in the 2026 performance audit that `docs/performance.md` points to).
/// The service's mesher and probes take them all too (`explore::service`).
/// It declares the world's bindings, group 1: the uniform (binding 0), the
/// region table (binding 1), the columns (binding 2, `columns`) and the
/// regions' heads (binding 3, `region_heads`).
pub fn library(fields: Fields) -> String {
    let finest = chunks::ChunkKey::holding(DVec3::ZERO, 0);
    let mut source = format!(
        "// The chunks (`explore::chunks`), for `chunk_cell`: the finest cell and\n\
         // the coarsest built, a chunk's cells a side, and how near, in its own\n\
         // sides, a chunk splits.\n\
         const FINEST_CELL: f32 = {:?};\nconst COARSEST_CELL: f32 = {:?};\n\
         const CHUNK_CELLS: f32 = {:?};\nconst CHUNK_REFINE: f32 = {:?};\n\
         // The most octaves a terrain takes beyond its authored ones as it\n\
         // grows (`terrain::GROWN`): its frames hold that many more.\n\
         const TERRAIN_GROWN: u32 = {}u;\n",
        finest.cell(),
        chunks::ChunkKey::holding(DVec3::ZERO, chunks::COARSEST).cell(),
        crate::num::count32(chunks::CHUNK_CELLS),
        crate::num::narrow(chunks::REFINE),
        crate::build::volume::terrain::GROWN,
    );
    source += &format!(
        "// The frontiers (`explore::map`): how far they waver, over how long, in\n\
         // how many octaves each how much finer and fainter; how a world fades\n\
         // and is cut toward the edge of its reach, and melts into the next.\n\
         const WAVER: f32 = {WAVER:?};\nconst WAVER_SPAN: f32 = {WAVER_SPAN:?};\n\
         const WAVER_OCTAVES: u32 = {WAVER_OCTAVES}u;\nconst WAVER_LACUNARITY: i32 = {WAVER_LACUNARITY};\n\
         const WAVER_TILE: i32 = {WAVER_TILE};\n\
         const WAVER_GAIN: f32 = {WAVER_GAIN:?};\nconst FADE: f32 = {FADE:?};\n\
         const FADE_SLOPE: f32 = {FADE_SLOPE:?};\nconst ROUND: f32 = {ROUND:?};\nconst MELT: f32 = {MELT:?};\n",
    );
    source += &[
        include_str!("../build/volume/sdf.wgsl"),
        include_str!("../build/volume/ops.wgsl"),
        include_str!("../build/volume/volume.wgsl"),
        include_str!("../build/volume/city.wgsl"),
        include_str!("../build/volume/made.wgsl"),
        include_str!("../build/volume/forest.wgsl"),
        include_str!("../build/volume/terrain.wgsl"),
        include_str!("../build/volume/hosted.wgsl"),
        include_str!("world.wgsl"),
        include_str!("../build/mega/riding.wgsl"),
    ]
    .join("\n");
    if matches!(fields, Fields::All) || matches!(fields, Fields::Only(kit) if kit.is_archipelago())
    {
        source.push_str(include_str!("../build/mega/islands.wgsl"));
    }
    let drawn: Vec<(usize, &GpuField)> = match fields {
        Fields::All => ported().iter().enumerate().collect(),
        Fields::Only(kit) => {
            let target = interior_of(kit).gpu.entry;
            ported()
                .iter()
                .enumerate()
                .filter(|(_, field)| field.entry == target)
                .collect()
        }
        Fields::None => Vec::new(),
    };
    for (_, field) in &drawn {
        source.push('\n');
        source.push_str(&(field.block)());
        source.push_str(field.wgsl);
    }
    let test = match fields {
        Fields::All => "true".to_string(),
        Fields::Only(_) => drawn
            .first()
            .map_or_else(|| "false".to_string(), |(id, _)| format!("w == {id}u")),
        Fields::None => "false".to_string(),
    };
    source.push_str(&format!(
        "\n// Whether this library draws world `w`: written by\n\
         // `explore::gpu::library` ({fields:?}).\n\
         fn world_drawn(w: u32) -> bool {{\n    return {test};\n}}\n\n\
         // Region `r`'s world at `p`, resolved to `cell`: a case for each\n\
         // world this library draws.\n\
         fn world_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {{\n    \
         switch region_world(r) {{\n"
    ));
    for (id, field) in &drawn {
        source.push_str(&format!(
            "        case {id}u: {{ return {}(r, p, cell); }}\n",
            field.entry
        ));
    }
    // A world this library does not draw is solid wherever it stands.
    source.push_str("        default: { return Sample(-INF, 0.5, 0.0); }\n    }\n}\n");
    source
}

/// One region's record, its material's albedo `albedo` (what the march
/// multiplies its paint by, as the meshes' material does): its world's
/// block seen from its anchor.
fn region_words(region: &Region, albedo: f32) -> Words {
    let mut words = Words::default();
    // The palette: its own stops, or resampled if it has more than fit.
    let stops: Vec<(f32, [f32; 3])> = if region.palette.stops.len() <= STOPS {
        region.palette.stops.clone()
    } else {
        crate::num::steps(STOPS)
            .map(|t| (t, region.palette.at(t)))
            .collect()
    };
    let anchor = region.anchor();
    words.floats(&[
        albedo,
        crate::num::count(stops.len()),
        crate::num::narrow(anchor.y),
        region.open,
    ]);
    for k in 0..STOPS {
        let (t, [r, g, b]) = stops.get(k).copied().unwrap_or_default();
        words.floats(&[t, r, g, b]);
    }
    words.floats(&region.life().words());
    let block = (region.interior.gpu.params)(&region.visit, anchor);
    block_words(&mut words, &block);
    words
}

/// A world's block, as the WGSL `Region` holds it.
fn block_words(words: &mut Words, block: &GpuParams) {
    words.floats(&block.floats);
    for w in block.words {
        words.push(w);
    }
    for frame in block.frames {
        words.floats(&[frame.size.x, frame.size.y, frame.size.z, 0.0]);
        for i in [frame.index.x, frame.index.y, frame.index.z, 0] {
            words.push(crate::num::bits32(i));
        }
        words.floats(&[frame.offset.x, frame.offset.y, frame.offset.z, 0.0]);
    }
}

/// The region table's records: each region's record in its slot
/// (`Table::slot`), `albedo` giving a material family's albedo.
pub fn record_of(
    region: &Region,
    albedo: impl Fn(MaterialFamily) -> f32,
) -> Result<[u32; REGION_WORDS], String> {
    region_words(region, albedo(region.family())).array()
}

/// Each slot's head, seen from `origin`: the origin less its region's
/// anchor (xyz), and its region's world (w, as bits; `NO_WORLD` for a slot
/// holding none). The shader adds the first to a point before asking the
/// region's field, so the field sees the point from the anchor its block
/// was packed from.
pub fn region_heads(
    table: Table,
    origin: DVec3,
    regions: impl Iterator<Item = Arc<Region>>,
) -> Vec<u32> {
    let mut heads = vec![0u32; 4 * table.regions()];
    for k in 0..table.regions() {
        if let Some(w) = heads.get_mut(4 * k + 3) {
            *w = NO_WORLD;
        }
    }
    for region in regions {
        let slot = table.slot(region.id);
        let delta = (origin - region.anchor()).as_vec3();
        let words = [
            delta.x.to_bits(),
            delta.y.to_bits(),
            delta.z.to_bits(),
            world_id(&region.interior),
        ];
        if let Some(head) = heads.get_mut(4 * slot..4 * slot + 4) {
            head.copy_from_slice(&words);
        }
    }
    heads
}

/// The columns of the table from `least`, row by row along x, seen from
/// `origin`: each its centre, local (xy), where its layers start, a share of
/// a layer (z), and which way its frontier wavers (w).
pub fn columns(table: Table, map: &WorldMap, origin: DVec3, least: IVec3) -> Vec<u32> {
    let mut words = Words::default();
    for z in 0..table.across {
        for x in 0..table.across {
            let column: Column = map.column(IVec2::new(least.x + x, least.z + z));
            let centre = (column.centre - DVec2::new(origin.x, origin.z)).as_vec2();
            words.floats(&[
                centre.x,
                centre.y,
                crate::num::narrow(column.phase),
                column.sign(),
            ]);
        }
    }
    words.0
}

/// The world's uniform for the map of `map`, seen from `origin`, its tables
/// from `least`.
pub fn world_uniform(
    table: Table,
    map: &WorldMap,
    origin: DVec3,
    least: IVec3,
) -> Result<[u32; WORLD_WORDS], String> {
    world_words(table, map, origin, least).array()
}

fn world_words(table: Table, map: &WorldMap, origin: DVec3, least: IVec3) -> Words {
    let mut words = Words::default();
    let flat = DVec2::new(origin.x, origin.z);
    let home = (flat / REGION).floor();
    let within = (flat - home * REGION).as_vec2();
    let home = home.as_ivec2();
    for i in [home.x, home.y, least.x, least.z] {
        words.push(crate::num::bits32(i));
    }
    let layer = (origin.y / LAYER).floor();
    for i in [
        crate::num::floor_i32_f64(layer),
        least.y,
        table.layers,
        table.across,
    ] {
        words.push(crate::num::bits32(i));
    }
    words.floats(&[
        within.x,
        within.y,
        crate::num::narrow(origin.y - layer * LAYER),
        0.0,
    ]);
    words.floats(&[
        crate::num::narrow(REGION),
        crate::num::narrow(LAYER),
        REACH,
        WAVER_STRETCH,
    ]);
    let waver = (origin / f64::from(WAVER_SPAN))
        .rem_euclid(DVec3::splat(f64::from(WAVER_TILE)))
        .as_vec3();
    words.floats(&[waver.x, waver.y, waver.z, 0.0]);
    let lattice = origin
        .rem_euclid(DVec3::splat(chunks::root_side()))
        .as_vec3();
    words.floats(&[lattice.x, lattice.y, lattice.z, 0.0]);
    words.push(map.waver_seed());
    words.push(crate::num::low32(map.seed));
    // The regions that may stand at a point, read by `regions_at`'s loop.
    words.push(crate::num::index32(NEAR));
    // A course uses a single anchor and bypasses the atlas cuts. Zero
    // keeps the ordinary atlas; otherwise encode the slot plus one.
    let course = course_region(origin);
    words.push(if map.chosen.course() {
        crate::num::index32(table.slot(course)) + 1
    } else {
        0
    });
    let factors = growth(1.0);
    for scale in &SCALES {
        words.floats(&[scale.cell, scale.radius.0, scale.radius.1, scale.stretch]);
    }
    for (scale, factor) in SCALES.iter().zip(factors) {
        words.floats(&[
            scale.share,
            scale.cell * HOLLOW_REACH - GROWTH_MOST,
            JITTER,
            factor,
        ]);
    }
    let cells = SCALES.map(|scale| {
        let cell = f64::from(scale.cell);
        let home = (origin / cell).floor();
        (home.as_ivec3(), (origin - home * cell).as_vec3())
    });
    for (_, within) in &cells {
        words.floats(&[within.x, within.y, within.z, 0.0]);
    }
    for ((home, _), scale) in cells.iter().zip(&SCALES) {
        for w in [
            crate::num::bits32(home.x),
            crate::num::bits32(home.y),
            crate::num::bits32(home.z),
            scale.salt,
        ] {
            words.push(w);
        }
    }
    words.floats(&[
        OPENNESS.0,
        GROWTH_MOST,
        crate::num::narrow(ROOF - origin.y),
        0.0,
    ]);
    words
}

/// The single region cell a dedicated course (`Chosen::course`) reads
/// from around `origin`, shared by `world_words` and `View::new`.
pub(crate) fn course_region(origin: DVec3) -> IVec3 {
    let flat = DVec2::new(origin.x, origin.z);
    let home = (flat / REGION).floor().as_ivec2();
    let layer = crate::num::floor_i32_f64((origin.y / LAYER).floor());
    IVec3::new(home.x, layer, home.y)
}

/// Words written in order, then taken as a fixed array (short ones padded
/// with zeros).
#[derive(Default)]
struct Words(Vec<u32>);

impl Words {
    fn push(&mut self, word: u32) {
        self.0.push(word);
    }

    fn floats(&mut self, values: &[f32]) {
        self.0.extend(values.iter().map(|v| v.to_bits()));
    }

    /// The words as a record of its layout's length: one a word short or
    /// over would shift every slot the shader reads after it, so it is
    /// refused.
    fn array<const N: usize>(self) -> Result<[u32; N], String> {
        let len = self.0.len();
        <[u32; N]>::try_from(self.0)
            .map_err(|_| format!("a record of {len} words, where its layout holds {N}"))
    }
}

/// Words as the bytes a GPU buffer takes.
pub fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every record and the uniform fill their layouts exactly: a word
    /// short or over shifts every slot the WGSL reads after it.
    #[test]
    fn the_records_fill_their_layouts() {
        let map = WorldMap::new(7);
        for id in [
            IVec3::new(3, 1, -2),
            IVec3::new(0, 0, 0),
            IVec3::new(-7, -4, 11),
        ] {
            let region = map.region(id);
            assert_eq!(region_words(&region, 0.25).0.len(), REGION_WORDS);
            assert!(record_of(&region, |_| 0.25).is_ok());
        }
        assert_eq!(REGION_WORDS % 4, 0, "a record is whole vec4s");
        let origin = DVec3::new(5_120.0, 256.0, -9_984.0);
        let words = world_words(Table::FAR, &map, origin, Table::FAR.least(origin));
        assert_eq!(words.0.len(), WORLD_WORDS);
    }

    /// Every region of a table has a slot of its own.
    #[test]
    fn the_table_slots_are_one_each() {
        for table in [Table::FAR, Table::NEAR] {
            let least = table.least(DVec3::new(-3.1e5, 7.7e3, 9.2e4));
            let mut seen = std::collections::HashSet::new();
            for id in table.ids(least) {
                assert!(table.holds(least, id));
                assert!(seen.insert(table.slot(id)), "{id} shares its slot");
            }
            assert_eq!(seen.len(), table.regions());
        }
    }

    /// A specialized library for a single kit emits only that kit's world
    /// field and none of the other worlds' entry points.
    #[test]
    fn specialized_library_emits_only_the_requested_world() {
        for kit in BiomeKit::FRACTALS {
            let src = library(Fields::Only(kit));
            let own = interior_of(kit).gpu.entry;
            assert!(
                src.contains(&format!("fn {own}(")),
                "{kit:?} missing its entry {own}"
            );
            for other in BiomeKit::FRACTALS.into_iter().filter(|&k| k != kit) {
                let foreign = interior_of(other).gpu.entry;
                assert!(
                    !src.contains(&format!("fn {foreign}(")),
                    "{kit:?} specialized library still emitted {foreign}"
                );
            }
        }
    }
}
