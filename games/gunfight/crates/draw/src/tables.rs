//! What the GPU tones the voxels by (`tones.wesl`'s `material_tone`,
//! `ground.wesl`'s `ground_tone`): the look's tables, laid out when the
//! materials or the ground change (the palette; every material's tones as
//! the palette comes nearest them, whether light goes through it and how
//! its face reflects, by the `MaterialId` a voxel names; every ground's
//! recipe; the ground's matter's materials, `ground_map`), and the still
//! voxels' owners' words.

use glam::{IVec3, Vec2, Vec3};
use rayon::prelude::*;

use crate::constants::{
    MATERIAL_WORDS, OWNER_WORDS, PALETTE_LEN, T_GROUND, T_GROUNDS, T_MATERIALS, T_PAL_LIN, T_SEEN,
    T_UNSEEN,
};
use gunfight_sim::content::materials::MaterialLook;
use seed::num::srgb_to_linear;

use crate::look::{Detail, GroundRecipe, Look, Tone};

/// A material's words: its tones' palette codes, a byte each, four to a
/// word (the first `TONE_WORDS`), how many, whether clear, its look as the
/// ground's top (its ground recipe + 1, 0 none), its gloss.
const TONE_WORDS: usize = 12;
const M_COUNT: usize = 12;
const M_CLEAR: usize = 13;
const M_GROUND: usize = 14;
const M_GLOSS: usize = 15;

/// The grounds' recipes in the tables' order, by their materials' names.
pub const GROUNDS: [&str; 6] = ["turf", "earth", "gravel", "mud", "concrete", "asphalt"];

fn f(x: f32) -> u32 {
    x.to_bits()
}

fn tone(t: Tone) -> u32 {
    u32::from(t.code())
}

/// Sets `words[i]` (nothing past its end).
fn set(words: &mut [u32], i: usize, value: u32) {
    if let Some(w) = words.get_mut(i) {
        *w = value;
    }
}

/// How a face reflects, in a word: its roughness in the low half, how much
/// it reflects in the high (each of 65 535).
fn gloss_word(look: &MaterialLook) -> u32 {
    let half = |x: f32| (x.clamp(0.0, 1.0) * 65535.0).round() as u32;
    half(look.rough) | half(look.reflect) << 16
}

/// A ground's recipe in its 16 words (`ground.wesl`).
fn ground_words(g: &GroundRecipe) -> [u32; 16] {
    let mut w = [0u32; 16];
    set(&mut w, 0, g.ramp as u32);
    set(&mut w, 1, g.steps.len().min(3) as u32);
    for (w, s) in w.iter_mut().skip(2).zip(g.steps.iter().take(3)) {
        *w = u32::from(*s);
    }
    if let Some((t, share, size)) = g.patch {
        for (i, v) in [1, tone(t), f(share), f(size)].into_iter().enumerate() {
            set(&mut w, 5 + i, v);
        }
    }
    let (kind, share, figure, t, list): (u32, f32, f32, u32, Vec<u32>) = match &g.detail {
        Detail::Tufts { share, tone: t } => (1, *share, 0.0, tone(*t), Vec::new()),
        Detail::Stones { share, steps } => (
            2,
            *share,
            0.0,
            0,
            steps.iter().map(|s| u32::from(*s)).collect(),
        ),
        Detail::Slabs { slab_m, joint } => (3, 0.0, *slab_m, tone(*joint), Vec::new()),
        Detail::Litter { share, tones } => {
            (5, *share, 0.0, 0, tones.iter().map(|t| tone(*t)).collect())
        }
        Detail::None => (0, 0.0, 0.0, 0, Vec::new()),
    };
    set(&mut w, 9, kind);
    set(&mut w, 10, f(share));
    set(&mut w, 11, f(figure));
    set(
        &mut w,
        12,
        if list.is_empty() {
            t
        } else {
            list.len().min(3) as u32
        },
    );
    for (w, x) in w.iter_mut().skip(13).zip(&list) {
        *w = *x;
    }
    w
}

/// A material's words (its solid's `name`, its look). A material with no
/// look in the content has no tones: drawn in the palette's first, matte.
fn material_words(
    name: &str,
    m: Option<&MaterialLook>,
    look: &Look,
) -> [u32; MATERIAL_WORDS as usize] {
    let mut w = [0u32; MATERIAL_WORDS as usize];
    let ground = GROUNDS
        .iter()
        .position(|g| *g == name)
        .map_or(0, |i| i as u32 + 1);
    set(&mut w, M_GROUND, ground);
    let Some(m) = m else { return w };
    for (i, c) in m.tones.iter().take(TONE_WORDS * 4).enumerate() {
        if let Some(word) = w.get_mut(i / 4) {
            let code = look.nearest(c.map(|x| f32::from(x) / 255.0)).code();
            *word |= u32::from(code) << ((i % 4) * 8);
        }
    }
    set(&mut w, M_COUNT, m.tones.len().min(TONE_WORDS * 4) as u32);
    set(&mut w, M_CLEAR, u32::from(m.clear));
    set(&mut w, M_GLOSS, gloss_word(m));
    w
}

/// Shading inputs used to precompute the `T_UNSEEN` and `T_SEEN` LUTs in `look_tables`.
#[derive(Debug, Clone, Copy)]
pub struct ShadeLut {
    pub sun3: Vec3,
    pub sun: f32,
    pub sky: f32,
    pub sun_c: [f32; 3],
    pub sky_c: [f32; 3],
    pub white: f32,
    pub knee: f32,
    pub shoulder: f32,
}

fn linear_to_srgb_f(c: f32) -> f32 {
    let k = c.max(0.0);
    if k <= 0.003_130_8 {
        k * 12.92
    } else {
        1.055 * k.powf(1.0 / 2.4) - 0.055
    }
}

fn pack_srgb(rgb: Vec3) -> u32 {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
    b(rgb.x) | (b(rgb.y) << 8) | (b(rgb.z) << 16)
}

fn seen_light_f(e: f32, shoulder: f32) -> f32 {
    if e <= 1.0 {
        e.max(0.0)
    } else {
        1.0 + shoulder * (1.0 - (-(e - 1.0) / shoulder).exp())
    }
}

fn tone_map_v(c: Vec3, knee: f32) -> Vec3 {
    let f = |x: f32| {
        if x > knee {
            knee + (1.0 - knee) * (1.0 - (-(x - knee) / (1.0 - knee)).exp())
        } else {
            x.max(0.0)
        }
    };
    Vec3::new(f(c.x), f(c.y), f(c.z))
}

fn oklab_v(c: Vec3) -> Vec3 {
    let l = (0.412_221_47 * c.x + 0.536_332_54 * c.y + 0.051_445_99 * c.z)
        .max(0.0)
        .powf(1.0 / 3.0);
    let m = (0.211_903_5 * c.x + 0.680_699_5 * c.y + 0.107_396_96 * c.z)
        .max(0.0)
        .powf(1.0 / 3.0);
    let s = (0.088_302_46 * c.x + 0.281_718_85 * c.y + 0.629_978_7 * c.z)
        .max(0.0)
        .powf(1.0 / 3.0);
    Vec3::new(
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_05 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_04 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    )
}

fn from_oklab_v(c: Vec3) -> Vec3 {
    let l0 = c.x + 0.396_337_78 * c.y + 0.215_803_76 * c.z;
    let m0 = c.x - 0.105_561_35 * c.y - 0.063_854_17 * c.z;
    let s0 = c.x - 0.089_484_18 * c.y - 1.291_485_5 * c.z;
    let (l, m, s) = (l0 * l0 * l0, m0 * m0 * m0, s0 * s0 * s0);
    Vec3::new(
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_93 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_09 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    )
}

/// The look's tables: the palette, its linearised RGBs, pre-shaded unseen
/// and seen matte LUTs, every material's words (by its `MaterialId`, its
/// look the content's), every ground's recipe, then `ground` (`ground_map`).
pub fn look_tables(
    look: &Look,
    (materials, content): (&voxphys_matter::Materials, &gunfight_sim::Content),
    ground: &[u32],
    shade: ShadeLut,
) -> Vec<u32> {
    let flat = look.palette.as_flattened();
    let mut out: Vec<u32> = flat
        .iter()
        .map(|p| u32::from(p[0]) | u32::from(p[1]) << 8 | u32::from(p[2]) << 16)
        .collect();
    out.resize(T_PAL_LIN as usize, 0);
    let pal_lin: Vec<Vec3> = flat
        .iter()
        .map(|p| {
            Vec3::new(
                srgb_to_linear(f32::from(p[0]) / 255.0),
                srgb_to_linear(f32::from(p[1]) / 255.0),
                srgb_to_linear(f32::from(p[2]) / 255.0),
            )
        })
        .collect();
    for c in &pal_lin {
        out.push(c.x.to_bits());
        out.push(c.y.to_bits());
        out.push(c.z.to_bits());
    }
    out.resize(T_UNSEEN as usize, 0);
    let normals = [
        Vec3::Z,
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::NEG_Z,
    ];
    let sun_c = Vec3::from_array(shade.sun_c);
    let sky_c = Vec3::from_array(shade.sky_c);
    let lum = |v: Vec3| v.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let fog = &look.fog;
    // T_UNSEEN: (face * 2 + edge) * PALETTE_LEN + code
    for (fi, &n) in normals.iter().enumerate() {
        let sky_share = if fi == 0 { 1.0 } else { 0.5 };
        let sun = shade.sun * n.dot(shade.sun3).max(0.0);
        let lrgb = shade.sky * sky_share * sky_c + sun * sun_c;
        let l = lum(lrgb);
        let tint = lrgb / l.max(1e-9);
        let gain = seen_light_f(l / shade.white, shade.shoulder);
        for edge in [false, true] {
            for &own in &pal_lin {
                let tm = tone_map_v(own * tint * gain, shade.knee);
                let lab = oklab_v(tm);
                let nl = fog.dark
                    + (fog.light - fog.dark) * lab.x.clamp(0.0, 1.0)
                    + if edge { fog.edge } else { 0.0 };
                let mut ab = Vec2::new(lab.y, lab.z);
                let ch = ab.length();
                if ch > fog.chroma {
                    ab *= fog.chroma / ch;
                }
                ab.y -= fog.cool;
                let lin = from_oklab_v(Vec3::new(nl, ab.x, ab.y));
                let srgb = Vec3::new(
                    linear_to_srgb_f(lin.x),
                    linear_to_srgb_f(lin.y),
                    linear_to_srgb_f(lin.z),
                );
                out.push(pack_srgb(srgb));
            }
            out.resize(
                out.len() + (PALETTE_LEN as usize).saturating_sub(pal_lin.len()),
                0,
            );
        }
    }
    out.resize(T_SEEN as usize, 0);
    // T_SEEN: (face * 2 + in_sun) * PALETTE_LEN + code
    for (fi, &n) in normals.iter().enumerate() {
        let sky_share = if fi == 0 { 1.0 } else { 0.5 };
        for in_sun in [false, true] {
            let sun = if in_sun {
                shade.sun * n.dot(shade.sun3).max(0.0)
            } else {
                0.0
            };
            let lrgb = shade.sky * sky_share * sky_c + sun * sun_c;
            let l = lum(lrgb);
            let tint = lrgb / l.max(1e-9);
            let gain = seen_light_f(l / shade.white, shade.shoulder);
            for &own in &pal_lin {
                let tm = tone_map_v(own * tint * gain, shade.knee);
                let srgb = Vec3::new(
                    linear_to_srgb_f(tm.x),
                    linear_to_srgb_f(tm.y),
                    linear_to_srgb_f(tm.z),
                );
                out.push(pack_srgb(srgb));
            }
            out.resize(
                out.len() + (PALETTE_LEN as usize).saturating_sub(pal_lin.len()),
                0,
            );
        }
    }
    out.resize(T_MATERIALS as usize, 0);
    for (id, m) in materials.iter() {
        let at = T_MATERIALS as usize + usize::from(id.0) * MATERIAL_WORDS as usize;
        let solid = materials
            .get(materials.solid_of(id))
            .map_or(m.name.as_str(), |s| &s.name);
        let words = material_words(solid, content.material_look(materials, id), look);
        if out.len() < at + words.len() {
            out.resize(at + words.len(), 0);
        }
        if let Some(slot) = out.get_mut(at..at + words.len()) {
            slot.copy_from_slice(&words);
        }
    }
    out.resize(T_GROUNDS as usize, 0);
    for g in GROUNDS {
        out.extend(look.grounds.get(g).map_or([0; 16], ground_words));
    }
    out.resize(T_GROUND as usize, 0);
    out.extend_from_slice(ground);
    out
}

/// The ground's columns a metre the shader reads (`ground.wesl`): half-
/// metre cells of 8 × 8 columns.
const GROUND_PER_M: f32 = 16.0;
const CELL: i32 = 8;

/// The ground's matter's materials, as `ground.wesl` reads them: the half-
/// metre cells over the still object's box, each its top voxels' material
/// where they are one (most), else the high bit and which record of 16
/// words after the cells holds its 8 × 8 columns' materials (a column every
/// sixteenth of a metre), a byte each; first the cells' first (x, y), how
/// many across and along, and the material past them (the first cell's).
/// The ground's top is the still matter's voxel just under nought.
pub fn ground_map(still: &voxphys_matter::Object) -> Vec<u32> {
    let s = still.voxel_m();
    let cell_m = CELL as f32 / GROUND_PER_M;
    let (lo, hi) = still
        .brick_bounds()
        .map_or((Vec2::ZERO, Vec2::ZERO), |(lo, hi)| {
            (lo.truncate().as_vec2() * s, hi.truncate().as_vec2() * s)
        });
    let (c0, c1) = (
        (lo / cell_m).floor().as_ivec2(),
        (hi / cell_m).ceil().as_ivec2(),
    );
    let (w, h) = ((c1.x - c0.x).max(0), (c1.y - c0.y).max(0));
    let fast_ratio = (s * 32.0 - 1.0).abs() < 1e-6;
    let rows: Vec<Vec<(Option<u32>, [u32; 16])>> = (0..h)
        .into_par_iter()
        .map(|ry| {
            let cy = c0.y + ry;
            let mut row = Vec::with_capacity(w as usize);
            for rx in 0..w {
                let cx = c0.x + rx;
                if fast_ratio {
                    // 1:1 brick-direct fast path at 32 vox/m: each 0.5 m cell
                    // maps to exactly four ground bricks `(2*cx+ox, 2*cy+oy, -1)`.
                    let b00 = still.brick_reader(IVec3::new(cx * 2, cy * 2, -1));
                    let b10 = still.brick_reader(IVec3::new(cx * 2 + 1, cy * 2, -1));
                    let b01 = still.brick_reader(IVec3::new(cx * 2, cy * 2 + 1, -1));
                    let b11 = still.brick_reader(IVec3::new(cx * 2 + 1, cy * 2 + 1, -1));
                    let uni = |r: Option<voxphys_matter::BrickRead<'_>>| -> Option<u32> {
                        match r {
                            None => Some(0),
                            Some(r) => r.uniform().map(|v| u32::from(v.material.0)),
                        }
                    };
                    if let (Some(u00), Some(u10), Some(u01), Some(u11)) =
                        (uni(b00), uni(b10), uni(b01), uni(b11))
                        && u00 == u10
                        && u00 == u01
                        && u00 == u11
                    {
                        row.push((Some(u00), [0; 16]));
                        continue;
                    }
                    let bricks = [b00, b10, b01, b11];
                    let mut cols = [0u32; 64];
                    for iy in 0..8usize {
                        let oy = iy >> 2;
                        let ly = (iy & 3) * 2 + 1;
                        for ix in 0..8usize {
                            let ox = ix >> 2;
                            let lx = (ix & 3) * 2 + 1;
                            let br = bricks.get(oy * 2 + ox).copied().flatten();
                            let m = br
                                .and_then(|r| r.get(lx + ly * 8 + 7 * 64))
                                .map_or(0, |v| u32::from(v.material.0));
                            if let Some(slot) = cols.get_mut(iy * 8 + ix) {
                                *slot = m;
                            }
                        }
                    }
                    let first = cols[0];
                    if cols.iter().all(|m| *m == first) {
                        row.push((Some(first), [0; 16]));
                    } else {
                        let mut rec = [0u32; 16];
                        for (dst, four) in rec.iter_mut().zip(cols.as_chunks::<4>().0) {
                            *dst = (four[0] & 255)
                                | ((four[1] & 255) << 8)
                                | ((four[2] & 255) << 16)
                                | ((four[3] & 255) << 24);
                        }
                        row.push((None, rec));
                    }
                } else {
                    let mut cols = [0u32; 64];
                    for iy in 0..CELL {
                        for ix in 0..CELL {
                            let at = Vec3::new(
                                ((cx * CELL + ix) as f32 + 0.5) / GROUND_PER_M,
                                ((cy * CELL + iy) as f32 + 0.5) / GROUND_PER_M,
                                -0.5 * s,
                            );
                            let m = still
                                .get(still.voxel_at(at))
                                .map_or(0, |v| u32::from(v.material.0));
                            if let Some(slot) = cols.get_mut((iy * CELL + ix) as usize) {
                                *slot = m;
                            }
                        }
                    }
                    let first = cols[0];
                    if cols.iter().all(|m| *m == first) {
                        row.push((Some(first), [0; 16]));
                    } else {
                        let mut rec = [0u32; 16];
                        for (dst, four) in rec.iter_mut().zip(cols.as_chunks::<4>().0) {
                            *dst = (four[0] & 255)
                                | ((four[1] & 255) << 8)
                                | ((four[2] & 255) << 16)
                                | ((four[3] & 255) << 24);
                        }
                        row.push((None, rec));
                    }
                }
            }
            row
        })
        .collect();
    let mut cells = Vec::with_capacity((w * h).max(0) as usize);
    let mut records: Vec<u32> = Vec::new();
    for row in rows {
        for (uniform, rec) in row {
            if let Some(m) = uniform {
                cells.push(m);
            } else {
                cells.push(0x8000_0000 | (records.len() / 16) as u32);
                records.extend_from_slice(&rec);
            }
        }
    }
    let field = cells
        .first()
        .copied()
        .filter(|c| c & 0x8000_0000 == 0)
        .unwrap_or(0);
    let mut out = vec![c0.x as u32, c0.y as u32, w as u32, h as u32, field];
    out.extend(cells);
    out.extend(records);
    out
}

/// The still voxels' owners (the shader's `ow`): one, the still matter,
/// standing (it does not move), in the world's frame, unturned; its grid
/// (what the marks are kept by) from voxel column `lo` (x, y), `across`
/// columns a row, of `voxel_m`.
pub fn owner_words(lo: glam::IVec2, across: u32, voxel_m: f32) -> Vec<u32> {
    let mut out = vec![0u32; OWNER_WORDS as usize];
    set(&mut out, 3, f(1.0));
    set(&mut out, 5, f(-lo.x as f32 * voxel_m));
    set(&mut out, 6, f(-lo.y as f32 * voxel_m));
    set(&mut out, 7, across);
    set(&mut out, 8, f(voxel_m));
    out
}

/// Material `id`'s tone `tone` as the palette comes nearest it (past its
/// last, its first: `tones.wesl`'s `material_tone`); none for a material
/// with no look.
pub fn material_code(
    look: &Look,
    (materials, content): (&voxphys_matter::Materials, &gunfight_sim::Content),
    id: voxphys_matter::MaterialId,
    tone: u8,
) -> Option<u8> {
    let tones = &content.material_look(materials, id)?.tones;
    let c = tones.get(usize::from(tone)).or_else(|| tones.first())?;
    Some(look.nearest(c.map(|x| f32::from(x) / 255.0)).code())
}

/// The sRGB colour (0..1) an item's voxel (its material and tone, `code`) of
/// `item`'s matter takes: its material's first tone blended toward the
/// colour of the part it is of as much as the material is dyed
/// (`gunfight_sim::items::model::colour`); none where its data gives no colour.
pub fn item_rgb(
    world: &gunfight_sim::World,
    code: u16,
    item: gunfight_sim::ItemId,
) -> Option<[f32; 3]> {
    let (m, t) = (voxphys_matter::MaterialId((code >> 8) as u8), code as u8);
    let material = world.content.material_look(world.physics.materials(), m)?;
    let base = Vec3::from(material.tones.first()?.map(|x| f32::from(x) / 255.0));
    let paint = gunfight_sim::items::model::colour(&world.content, &world.items, item, t)?;
    Some(base.lerp(paint, material.dyed.clamp(0.0, 1.0)).to_array())
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxphys_matter::{MaterialId, Object, Voxel};

    #[test]
    fn ground_map_fast_path_matches_naive_on_mixed_and_negative_coords() {
        let s = 1.0 / 32.0;
        let mut obj = Object::new(s);
        // Uniform negative region + mixed boundary region + empty corner.
        for y in -32..32 {
            for x in -32..32 {
                let mat = if x < -8 {
                    MaterialId(1)
                } else if (x + y) % 5 == 0 {
                    MaterialId(3)
                } else {
                    MaterialId(2)
                };
                obj.set(IVec3::new(x, y, -1), Some(Voxel::new(mat, 0)));
            }
        }
        let fast = ground_map(&obj);
        // Naive single-voxel reference.
        let cell_m = CELL as f32 / GROUND_PER_M;
        let (lo, hi) = obj
            .brick_bounds()
            .map_or((Vec2::ZERO, Vec2::ZERO), |(lo, hi)| {
                (lo.truncate().as_vec2() * s, hi.truncate().as_vec2() * s)
            });
        let (c0, c1) = ((lo / cell_m).floor().as_ivec2(), (hi / cell_m).ceil().as_ivec2());
        let (w, h) = ((c1.x - c0.x).max(0), (c1.y - c0.y).max(0));
        let mut cells = Vec::new();
        let mut records = Vec::new();
        for cy in c0.y..c0.y + h {
            for cx in c0.x..c0.x + w {
                let cols: Vec<u32> = (0..CELL * CELL)
                    .map(|i| {
                        let x = cx * CELL + i % CELL;
                        let y = cy * CELL + i / CELL;
                        let at = Vec3::new(
                            (x as f32 + 0.5) / GROUND_PER_M,
                            (y as f32 + 0.5) / GROUND_PER_M,
                            -0.5 * s,
                        );
                        obj.get(obj.voxel_at(at))
                            .map_or(0, |v| u32::from(v.material.0))
                    })
                    .collect();
                let first = cols[0];
                if cols.iter().all(|m| *m == first) {
                    cells.push(first);
                } else {
                    cells.push(0x8000_0000 | (records.len() / 16) as u32);
                    for four in cols.chunks(4) {
                        records.push(
                            four.iter()
                                .enumerate()
                                .fold(0, |w, (k, m)| w | (m & 255) << (8 * k)),
                        );
                    }
                }
            }
        }
        let field = cells.first().copied().filter(|c| c & 0x8000_0000 == 0).unwrap_or(0);
        let mut naive = vec![c0.x as u32, c0.y as u32, w as u32, h as u32, field];
        naive.extend(cells);
        naive.extend(records);
        assert_eq!(fast, naive, "brick-direct ground_map must match naive output bit-for-bit");
    }
}
