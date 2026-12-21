//! The laid map built as the still matter: one object of voxels
//! `VOXEL_M` a side in the world's frame, the ground a graded slab over a base at z = 0
//! (each place's ground material), every piece and prop standing on it,
//! each voxel in the tone its material's look lays there (`lay`). A piece
//! thinner than a voxel's few is a sheet: as many voxels deep as it takes,
//! each filled by its share (`Materials::sheet`).

use std::collections::HashMap;

use glam::{IVec2, IVec3, Vec2, Vec3};
use rayon::prelude::*;
use voxphys_matter::{MaterialId, Materials, Object, Voxel};

use super::{
    VOXEL_M,
    lay::{self, At, Lay},
    layout::{Bounds, Form, Laid, Piece},
};
use crate::content::{
    Content,
    plan::{Axis, Prim},
};

/// How deep the ground's slab is (m): one brick of voxels.
pub const GROUND_M: f32 = 0.25;
/// How far past the berm the ground reaches (m).
const MARGIN_M: f32 = 2.0;
/// The side of the index's cells (m).
const CELL_M: f32 = 1.0;
/// A piece this many voxels thin or less is laid as a sheet.
const SHEET_VOXELS: f32 = 4.0;

/// A column's runs: from, to (not), and their voxel.
type Runs = Vec<(i32, i32, Voxel)>;

/// A piece as voxels: its columns' box (from, to not), its height's, what
/// it is of, the look's lay, and its form.
struct Placed {
    lo: IVec2,
    hi: IVec2,
    z: (i32, i32),
    voxel_material: MaterialId,
    lay: Lay,
    /// Its footprint's middle (m), its long side, and its half size.
    middle: Vec2,
    along: Vec2,
    half: Vec2,
    form: Form,
    height: f32,
}

fn cell_of(p: IVec2) -> IVec2 {
    (p.as_vec2() * VOXEL_M / CELL_M).floor().as_ivec2()
}

/// Flat 2D cell grid indexing boxes over `[origin, origin + size)`.
struct CellGrid {
    origin: IVec2,
    size: IVec2,
    cells: Vec<Vec<usize>>,
}

impl CellGrid {
    fn new((lo, hi): (IVec2, IVec2), boxes: impl Iterator<Item = (IVec2, IVec2)>) -> Self {
        let origin = cell_of(lo);
        let max_c = cell_of(hi);
        let size = (max_c - origin + IVec2::ONE).max(IVec2::ONE);
        let mut cells = vec![Vec::new(); (size.x as usize).saturating_mul(size.y as usize)];
        for (i, (blo, bhi)) in boxes.enumerate() {
            let a = cell_of(blo).max(origin);
            let b = cell_of(bhi).min(origin + size - IVec2::ONE);
            for cy in a.y..=b.y {
                for cx in a.x..=b.x {
                    let idx = ((cy - origin.y) * size.x + (cx - origin.x)) as usize;
                    if let Some(slot) = cells.get_mut(idx) {
                        slot.push(i);
                    }
                }
            }
        }
        Self {
            origin,
            size,
            cells,
        }
    }

    fn get(&self, c: IVec2) -> &[usize] {
        let d = c - self.origin;
        if d.x < 0 || d.y < 0 || d.x >= self.size.x || d.y >= self.size.y {
            return &[];
        }
        self.cells
            .get((d.y * self.size.x + d.x) as usize)
            .map_or(&[], Vec::as_slice)
    }
}

/// Voxel `v` at height `k` put on a column's runs: the last run a voxel
/// taller if it is the same and ends there, else a run of its own.
fn run_up(runs: &mut Runs, k: i32, v: Voxel) {
    match runs.last_mut() {
        Some((_, hi, last)) if *hi == k && *last == v => *hi = k + 1,
        _ => runs.push((k, k + 1, v)),
    }
}

/// How material `id`'s tones are laid (plain, if the game has no row for it).
fn lay_of(content: &Content, materials: &Materials, id: MaterialId) -> Lay {
    let game = content.material(materials, id);
    game.map(|m| m.lay.clone()).unwrap_or_default()
}

fn voxels(m: f32) -> i32 {
    (m / VOXEL_M).round() as i32
}

/// Where a piece's voxels go: its thin side a sheet's voxels about its
/// middle line where it is thin, its others its size's.
fn place(piece: &Piece, materials: &mut Materials, content: &Content) -> Option<Placed> {
    let id = materials.id(&piece.material)?;
    let b = piece.bounds;
    let size = b.size();
    let thin_x = size.x <= size.y;
    let thin = size.min_element();
    let (voxel_material, deep) = if thin / VOXEL_M <= SHEET_VOXELS && piece.form == Form::Solid {
        let sheet = materials.sheet(id, thin, VOXEL_M)?;
        (sheet.id, sheet.voxels as i32)
    } else {
        (id, voxels(thin).max(1))
    };
    let middle = b.centre();
    let mut lo = (b.min / VOXEL_M).round().as_ivec2();
    let mut hi = (b.max / VOXEL_M).round().as_ivec2();
    let centre = (middle / VOXEL_M).floor().as_ivec2();
    let start = |c: i32| c - (deep - 1) / 2;
    if thin_x {
        (lo.x, hi.x) = (start(centre.x), start(centre.x) + deep);
    } else {
        (lo.y, hi.y) = (start(centre.y), start(centre.y) + deep);
    }
    let lay = lay_of(content, materials, id);
    Some(Placed {
        lo,
        hi: hi.max(lo + 1),
        z: (voxels(piece.z.0), voxels(piece.z.1)),
        voxel_material,
        lay,
        middle,
        along: if thin_x { Vec2::Y } else { Vec2::X },
        half: size * 0.5,
        form: piece.form,
        height: piece.z.1 - piece.z.0,
    })
}

impl Placed {
    /// Its runs in column `(x, y)`.
    fn column(&self, (x, y): (i32, i32), out: &mut Vec<(i32, i32, Voxel)>) {
        let c = (Vec2::new(x as f32, y as f32) + 0.5) * VOXEL_M;
        let local = c - self.middle;
        let top = match self.form {
            Form::Solid => self.z.1,
            Form::Mound => {
                let across = if self.half.x < self.half.y {
                    local.x / self.half.x
                } else {
                    local.y / self.half.y
                };
                self.z.0 + voxels(self.height * (1.0 - across * across).max(0.0).sqrt())
            }
        };
        // Whole voxels in from its nearest side (its lay's paper, its
        // bricks' faces).
        let near = IVec2::new(
            (x - self.lo.x).min(self.hi.x - 1 - x),
            (y - self.lo.y).min(self.hi.y - 1 - y),
        );
        let thin_x = self.along == Vec2::Y;
        let depth = if thin_x { near.x } else { near.y };
        for k in self.z.0..top {
            let p = Vec3::new(local.x, local.y, (k as f32 + 0.5) * VOXEL_M);
            let at = At {
                p,
                v: IVec3::new(x, y, k),
                along: self.along,
                depth,
                voxel_m: VOXEL_M,
            };
            let v = Voxel::new(self.voxel_material, lay::tone(&self.lay, &at));
            run_up(out, k, v);
        }
    }
}

/// A primitive's matter: its row (a shell's sheet), its tone if it names
/// one, and whether it carves.
struct Stuffed<'a> {
    prim: &'a Prim,
    material: Option<MaterialId>,
    tone: Option<u8>,
    shell: bool,
    lay: Lay,
}

fn stuff<'a>(
    prim: &'a Prim,
    main: MaterialId,
    materials: &mut Materials,
    content: &Content,
) -> Option<Stuffed<'a>> {
    let (tone, of) = match prim {
        Prim::Box { tone, of, .. } | Prim::Cylinder { tone, of, .. } => (tone, of),
        Prim::Carve(_) => {
            return Some(Stuffed {
                prim,
                material: None,
                tone: None,
                shell: false,
                lay: Lay::Plain,
            });
        }
    };
    let id = match &of.material {
        Some(name) => materials.id(name)?,
        None => main,
    };
    let (row, shell) = match of.wall_m {
        Some(w) => (materials.sheet(id, w, VOXEL_M)?.id, true),
        None => (id, false),
    };
    let game = content.material(materials, id);
    let tone = tone.as_deref().and_then(|t| {
        let tones = &game?.look.tones;
        let want = lay::hex(t)?;
        tones
            .iter()
            .position(|c| *c == want)
            .and_then(|i| u8::try_from(i).ok())
    });
    let lay = game.map(|g| g.lay.clone()).unwrap_or_default();
    Some(Stuffed {
        prim,
        material: Some(row),
        tone,
        shell,
        lay,
    })
}

/// How far inside `prim` the point `p` is (m; below 0, outside).
fn inside(prim: &Prim, p: Vec3) -> f32 {
    match prim {
        Prim::Box { at, half, .. } => {
            let d = Vec3::from(*half) - (p - Vec3::from(*at)).abs();
            d.min_element()
        }
        Prim::Cylinder {
            at,
            axis,
            radius,
            half,
            ..
        } => {
            let d = p - Vec3::from(*at);
            let (along, across) = match axis {
                Axis::X => (d.x, Vec2::new(d.y, d.z)),
                Axis::Y => (d.y, Vec2::new(d.x, d.z)),
                Axis::Z => (d.z, d.truncate()),
            };
            (radius - across.length()).min(half - along.abs())
        }
        Prim::Carve(inner) => inside(inner, p),
    }
}

/// Whether the column through `p` (only its x and y read) meets `prim`,
/// within `reach`: the cheap test that keeps the loops over props short.
fn over(prim: &Prim, p: Vec3, reach: f32) -> bool {
    let (a, half) = match prim {
        Prim::Box { at, half, .. } => (Vec3::from(*at), Vec3::from(*half)),
        Prim::Cylinder {
            at,
            axis,
            radius,
            half,
            ..
        } => {
            let d = match axis {
                Axis::X => Vec3::new(*half, *radius, *radius),
                Axis::Y => Vec3::new(*radius, *half, *radius),
                Axis::Z => Vec3::new(*radius, *radius, *half),
            };
            (Vec3::from(*at), d)
        }
        Prim::Carve(inner) => return over(inner, p, reach),
    };
    (p.x - a.x).abs() <= half.x + reach && (p.y - a.y).abs() <= half.y + reach
}

/// A prop's voxels, column by column, from its model's primitives in
/// order (a carve takes out what came before), using pre-resolved `prims`.
fn prop_columns(
    at: Vec2,
    turn: u8,
    def: &crate::content::plan::PropDef,
    prims: &[Stuffed<'_>],
) -> Vec<((i32, i32), Runs)> {
    let foot = super::plot::turned(Vec2::from(def.shape.size_m()), turn);
    let size = foot * 0.5 + VOXEL_M * 2.0;
    let (lo, hi) = (
        ((at - size) / VOXEL_M).floor().as_ivec2(),
        ((at + size) / VOXEL_M).ceil().as_ivec2(),
    );
    let top = voxels(def.height_m + 0.1);
    let reach = VOXEL_M;
    let mut out = Vec::new();
    let mut here: Vec<&Stuffed<'_>> = Vec::with_capacity(prims.len());
    for y in lo.y..hi.y {
        for x in lo.x..hi.x {
            let column = unturned(
                (Vec3::new(x as f32, y as f32, 0.0) + 0.5) * VOXEL_M - at.extend(0.0),
                turn,
            );
            here.clear();
            here.extend(prims.iter().filter(|s| over(s.prim, column, reach)));
            if here.is_empty() {
                continue;
            }
            let mut runs = Vec::new();
            for k in 0..top {
                let world =
                    (Vec3::new(x as f32, y as f32, k as f32) + 0.5) * VOXEL_M - at.extend(0.0);
                let p = unturned(world, turn);
                let mut voxel = None;
                for s in &here {
                    let depth = inside(s.prim, p);
                    if depth < 0.0 || (s.shell && depth > VOXEL_M) {
                        continue;
                    }
                    voxel = s.material.map(|m| {
                        let at = At {
                            p,
                            v: IVec3::new(x, y, k),
                            along: Vec2::X,
                            depth: 0,
                            voxel_m: VOXEL_M,
                        };
                        Voxel::new(m, s.tone.unwrap_or_else(|| lay::tone(&s.lay, &at)))
                    });
                }
                if let Some(v) = voxel {
                    run_up(&mut runs, k, v);
                }
            }
            if !runs.is_empty() {
                out.push(((x, y), runs));
            }
        }
    }
    out
}

/// A point on a prop, in the model's own frame, a quarter-turned prop's
/// point `p` being (each turn anticlockwise) put back.
fn unturned(p: Vec3, turn: u8) -> Vec3 {
    match turn {
        1 => Vec3::new(p.y, -p.x, p.z),
        2 => Vec3::new(-p.x, -p.y, p.z),
        3 => Vec3::new(-p.y, p.x, p.z),
        _ => p,
    }
}

/// What a ground is made of and how its tones lay, for a column.
#[derive(Clone)]
struct Ground {
    id: MaterialId,
    lay: Lay,
}

impl Ground {
    fn is_uniform(&self) -> bool {
        matches!(
            self.lay,
            Lay::Plain | Lay::Mottle { .. } | Lay::Fleck { .. }
        )
    }

    fn voxel(&self, x: i32, y: i32) -> Voxel {
        // Only laid patterns (a parquet's boards, a tile's joints) are
        // laid in a ground: a mottle would give every brick of the field
        // voxels of its own (and it reads as noise from above).
        if self.is_uniform() {
            return Voxel::new(self.id, 0);
        }
        let (px, py) = (x as f32 * VOXEL_M, y as f32 * VOXEL_M);
        let at = At {
            p: Vec3::new(px, py, VOXEL_M * 0.5),
            v: IVec3::new(x, y, 0),
            along: Vec2::X,
            depth: 1,
            voxel_m: VOXEL_M,
        };
        Voxel::new(self.id, lay::tone(&self.lay, &at))
    }
}

/// One metre samples. Roads, lots and foundations flatten every cell they
/// touch. Interpolate shared corners (as on Cathedra's land mesh), then
/// bake into the same matter that walking, sight and projectiles query.
/// Keep even the highest grass below the navigation step (0.30 m).
const RISE: i32 = 9;

#[derive(Clone, Copy, Default)]
struct Grade([f32; 4]);

impl Grade {
    fn height(self, local: Vec2) -> i32 {
        let [a, b, c, d] = self.0;
        let (u, v) = (local.x, local.y);
        let h = if u >= v {
            a + (b - a) * u + (d - b) * v
        } else {
            a + (d - c) * u + (c - a) * v
        };
        h.round().clamp(0., RISE as f32) as i32
    }
}

/// Read the connected layers of soil, not the highest thing over the
/// walker. A shot that digs into a bank changes the floor immediately.
pub(crate) fn footing(still: &Object, at: Vec2, floor: f32) -> f32 {
    if !(0.0..=RISE as f32 * VOXEL_M).contains(&floor) {
        return floor;
    }
    let xy = (at / VOXEL_M).floor().as_ivec2();
    let Some(base) = still.get(xy.extend(-1)) else {
        return floor;
    };
    let layers = (0..RISE)
        .take_while(|&z| {
            still
                .get(xy.extend(z))
                .is_some_and(|v| v.material == base.material)
        })
        .count();
    layers as f32 * VOXEL_M
}

/// The still matter of `laid`, its sheets' rows added to `materials`.
pub fn still(laid: &Laid, materials: &mut Materials, content: &Content) -> Result<Object, String> {
    let plan = &content.plan.map;
    let reach = laid.half + content.fixtures.berm.thick_m + MARGIN_M;
    let (lo, hi) = (
        (-reach / VOXEL_M).floor().as_ivec2(),
        (reach / VOXEL_M).ceil().as_ivec2(),
    );
    let ground_of = |name: &str, materials: &mut Materials| -> Result<Ground, String> {
        let id = materials
            .id(name)
            .ok_or_else(|| format!("{name}: no such material"))?;
        let lay = lay_of(content, materials, id);
        Ok(Ground { id, lay })
    };
    let field = ground_of(&plan.ground, materials)?;
    let mut zones: Vec<(Bounds, Ground)> = Vec::with_capacity(laid.zones.len());
    for (b, name) in laid.zones.iter().rev() {
        zones.push((*b, ground_of(name, materials)?));
    }
    // Which zones may hold a column, a cell at a time (the first in the
    // list that holds it wins: the last laid).
    let voxel = |p: Vec2| (p / VOXEL_M).floor().as_ivec2();
    let zone_cells = CellGrid::new(
        (lo, hi),
        zones.iter().map(|(b, _)| (voxel(b.min), voxel(b.max))),
    );
    let placed: Vec<Placed> = laid
        .pieces
        .iter()
        .map(|p| {
            place(p, materials, content)
                .ok_or_else(|| format!("{}: no such material, or too many", p.material))
        })
        .collect::<Result<_, _>>()?;
    let index = CellGrid::new((lo, hi), placed.iter().map(|p| (p.lo, p.hi)));
    // Pre-resolve each prop kind's primitive materials once (mutating
    // `materials` for sheets), then rasterize all placed props in parallel.
    let mut prepared_props: Vec<(Vec2, u8, &crate::content::plan::PropDef, Vec<Stuffed<'_>>)> =
        Vec::with_capacity(laid.props.len());
    for p in &laid.props {
        let def = content
            .fixtures
            .props
            .get(&p.kind)
            .ok_or_else(|| format!("prop {}: its materials", p.kind))?;
        let main = materials
            .id(&def.material)
            .ok_or_else(|| format!("prop {}: its materials", p.kind))?;
        let prims: Vec<Stuffed<'_>> = def
            .model
            .iter()
            .filter_map(|pr| stuff(pr, main, materials, content))
            .collect();
        prepared_props.push((p.at, p.turn % 4, def, prims));
    }
    let prop_lists: Vec<Vec<((i32, i32), Runs)>> = prepared_props
        .par_iter()
        .map(|(at, turn, def, prims)| prop_columns(*at, *turn, def, prims))
        .collect();
    let total_prop_cols: usize = prop_lists.iter().map(Vec::len).sum();
    let mut props: HashMap<(i32, i32), Runs, foldhash::fast::FixedState> =
        HashMap::with_capacity_and_hasher(total_prop_cols, foldhash::fast::FixedState::default());
    for list in prop_lists {
        for (col, runs) in list {
            props.entry(col).or_default().extend(runs);
        }
    }
    // Flat 1m cell mask of where any prop has columns, avoiding millions of
    // HashMap lookups on empty ground.
    let prop_origin = cell_of(lo);
    let prop_size = (cell_of(hi) - prop_origin + IVec2::ONE).max(IVec2::ONE);
    let mut has_prop = vec![false; (prop_size.x as usize).saturating_mul(prop_size.y as usize)];
    for &(px, py) in props.keys() {
        let d = cell_of(IVec2::new(px, py)) - prop_origin;
        if d.x >= 0
            && d.y >= 0
            && d.x < prop_size.x
            && d.y < prop_size.y
            && let Some(slot) = has_prop.get_mut((d.y * prop_size.x + d.x) as usize)
        {
            *slot = true;
        }
    }
    let cell_has_prop = |c: IVec2| -> bool {
        let d = c - prop_origin;
        d.x >= 0
            && d.y >= 0
            && d.x < prop_size.x
            && d.y < prop_size.y
            && has_prop
                .get((d.y * prop_size.x + d.x) as usize)
                .copied()
                .unwrap_or(false)
    };
    let salt = u64::from(laid.start.x.to_bits()) << 32 | u64::from(laid.start.y.to_bits());
    let node = |q: IVec2| {
        let at = q.as_vec2() * CELL_M;
        if at.distance_squared(laid.start) < 2.25
            || [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE]
                .into_iter()
                .any(|off| {
                    let c = q - off;
                    !zone_cells.get(c).is_empty() || !index.get(c).is_empty() || cell_has_prop(c)
                })
        {
            return 0.0;
        }
        let roll = lay::noise(at / 5.0, salt);
        let detail = lay::noise(at / 2.0, salt ^ 73);
        (1.6 * roll + 0.4 * detail - 0.5).clamp(0., 1.) * RISE as f32
    };
    let grades: Vec<Grade> = (0..has_prop.len())
        .map(|i| {
            let width = prop_size.x as usize;
            let q = prop_origin + IVec2::new((i % width) as i32, (i / width) as i32);
            Grade([
                node(q),
                node(q + IVec2::X),
                node(q + IVec2::Y),
                node(q + IVec2::ONE),
            ])
        })
        .collect();
    let grade = |c: IVec2| {
        let d = c - prop_origin;
        grades
            .get((d.y * prop_size.x + d.x) as usize)
            .copied()
            .unwrap_or_default()
    };
    let depth = voxels(GROUND_M);
    let brick = voxphys_matter::BRICK;
    let brick_aligned_ground = depth == brick;
    // Fast path for pure flat uniform ground bricks (no pieces, no props,
    // wholly inside one uniform-lay ground zone or plain field): emitted
    // directly as `Brick::Full`.
    let uniform = |b: IVec2| -> Option<(i32, i32, Voxel)> {
        if !brick_aligned_ground {
            return None;
        }
        let p0 = b * brick;
        let c = cell_of(p0);
        // A brick (8 voxels = 0.25m) lies wholly within one 1m cell (32 voxels)
        // because 8 divides 32!
        if cell_has_prop(c) || !index.get(c).is_empty() || grade(c).0 != [0.; 4] {
            return None;
        }
        let zlist = zone_cells.get(c);
        if zlist.is_empty() {
            return field.is_uniform().then(|| (-1, 0, field.voxel(p0.x, p0.y)));
        }
        // Check if the brick's 4 corner centres all resolve to the same uniform
        // zone without being partially overlapped by an earlier (higher-priority) zone.
        let bmin = (p0.as_vec2() + 0.5) * VOXEL_M;
        let bmax = ((p0 + IVec2::splat(brick - 1)).as_vec2() + 0.5) * VOXEL_M;
        let mut chosen: Option<&Ground> = None;
        for &zi in zlist {
            let Some((zb, zg)) = zones.get(zi) else {
                continue;
            };
            let fully_inside =
                bmin.x >= zb.min.x && bmin.y >= zb.min.y && bmax.x < zb.max.x && bmax.y < zb.max.y;
            if fully_inside {
                chosen = Some(zg);
                break;
            }
            // Partially overlaps this higher-priority zone: fall back to per-column.
            let disjoint =
                bmax.x < zb.min.x || bmin.x > zb.max.x || bmax.y < zb.min.y || bmin.y > zb.max.y;
            if !disjoint {
                return None;
            }
        }
        let g = chosen.unwrap_or(&field);
        g.is_uniform().then(|| (-1, 0, g.voxel(p0.x, p0.y)))
    };
    let object = Object::from_brick_columns(VOXEL_M, (lo, hi), uniform, |x, y, out| {
        let c = (Vec2::new(x as f32, y as f32) + 0.5) * VOXEL_M;
        let p = IVec2::new(x, y);
        let cell = cell_of(p);
        let ground = zone_cells
            .get(cell)
            .iter()
            .filter_map(|&i| zones.get(i))
            .find(|(b, _)| b.contains(c))
            .map_or(&field, |z| &z.1);
        let top = grade(cell).height(c / CELL_M - cell.as_vec2());
        out.push((-depth, top, ground.voxel(x, y)));
        for &i in index.get(cell) {
            if let Some(piece) = placed
                .get(i)
                .filter(|q| p.cmpge(q.lo).all() && p.cmplt(q.hi).all())
            {
                piece.column((x, y), out);
            }
        }
        if cell_has_prop(cell)
            && let Some(runs) = props.get(&(x, y))
        {
            out.extend_from_slice(runs);
        }
    });
    Ok(object)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graded_ground_has_level_pads_and_a_walkable_physical_surface() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data");
        let content = Content::load(&data).unwrap();
        let pad = Bounds::around(Vec2::ZERO, Vec2::splat(4.0));
        let map = Laid {
            half: Vec2::splat(8.0),
            zones: vec![(pad, "concrete".to_owned())],
            ..Laid::default()
        };
        let soil = still(&map, &mut content.materials.clone(), &content).unwrap();
        let mut high = 0.0_f32;
        for x in -64..64 {
            for y in -64..64 {
                let at = Vec2::new(x as f32, y as f32) * 0.125;
                let h = footing(&soil, at, 0.0);
                let v = (at / VOXEL_M).as_ivec2().extend(voxels(h));
                assert!(soil.get(v).is_none() && soil.get(v - IVec3::Z).is_some());
                assert!(h <= 0.3 && (!pad.contains(at) || h == 0.0));
                high = high.max(h);
            }
        }
        assert!(high > 0.1);
    }
}
