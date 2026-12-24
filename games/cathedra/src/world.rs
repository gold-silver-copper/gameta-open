//! The place round the walker: the land (`land/`) and what stands on it
//! (`country.rs`), endless, so only what is near is there: the ground,
//! its water and every building whose lot's middle is in a **cell** (the
//! land's 64 m cells), and beyond them a ring of the far land, coarse.
//! Each is raised on a worker thread, whole: its triangles cut into
//! pieces a few bays across for drawing, the same triangles sorted for
//! the walker, its lights. The frame only takes what is finished and
//! drops what has been left behind.
//!
//! A building comes in two parts (`kinds::Built`): its shell, which is
//! there with its cell, and its inside (upper floors, stairs, furniture,
//! the lights indoors), which is a part of its own and is there only
//! near the walker: for the 25 cells round them.
//!
//! Every lot is level (the kinds build on flat lots): its floor is at the
//! highest ground under it, a plinth of stone stands from the land up to
//! that floor all round, and every door above the ground has steps down to
//! it. The land under a lot is left out (the lot's floor is the ground
//! there, and cellars and crypts go down through it). The water is drawn
//! and not solid: the walker wades (it is never deeper than `land::WADE`).
//!
//! The walker steps only while everything they could touch is there
//! and drawn (the nine cells round them with their buildings' insides,
//! and any cell near enough for a lot of it to reach them: one not there
//! yet, or one whose lots do); until then they are held where they stand.
//! What is wanted is asked for nearest first and hundreds of metres
//! ahead, so after the first moments of a walk that never happens on foot.
//!
//! A part is solid from the moment it is taken, but its drawing goes to
//! whoever draws a slice a frame, in the order `World::rank` gives (what
//! the walker needs first, then the nearest), and whoever draws says
//! when it is drawn whole (`World::drawn`): the walker meets only what is seen.

use crate::country::{Country, Stand, Start, crossing, level_of};
use crate::kinds;
use crate::land::{self, Place};
use crate::solid::{Part, Solid};
use glam::{Vec2, Vec3};
use gothic::room::{Door, Room, RoomKind};
use gothic::stone::{Builder, Light, Mesh, Vertex, mat};
use ::world::plane::Rect;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use ::world::terrain::chunks::{Builds, Taken};

/// A cell's side, metres (the land's).
pub const CELL: f32 = land::CELL;
/// Cells whose middle is this near the walker's cell are there.
const NEAR: f32 = 384.0;
/// What is there stays until it is this much further off than it was asked for at
/// (a cell's side: so stepping to and fro over a cell's edge drops nothing).
const KEEP: f32 = 64.0;
/// What stands on the land keeps its own lit colours this far from the
/// eye, and is gone into what is behind it by this far (scene.wgsl's
/// `fog`, which has these numbers from here): all of it short of `NEAR`.
pub(crate) const STAND_CLEAR: f32 = 305.0;
pub(crate) const STAND_GONE: f32 = 370.0;
/// The same of what stands tall over the eye (a tower, a spire).
pub(crate) const TALL_CLEAR: f32 = 330.0;
pub(crate) const TALL_GONE: f32 = 395.0;
/// A cell stays while any of its ground, or of its lots', is this near
/// the middle of the walker's cell: `TALL_GONE` and the furthest the eye
/// is from that middle (a cell's half diagonal, 46 m, and a tree's crown
/// over the cell's edge). So nothing that is dropped is still seen:
/// every part of it had gone into what is behind it first, wherever in
/// their cell the walker stood and however far its lots reach out of it.
const SEEN: f32 = TALL_GONE + 0.78 * CELL;
const _: () = assert!(STAND_GONE < NEAR && STAND_GONE <= TALL_GONE && SEEN <= NEAR + KEEP);
/// The insides of the buildings of cells whose middle is this near the
/// middle of the walker's cell are there: the five by five cells round
/// it, so those of the nine cells round the walker's next cell are asked
/// for a whole cell (nine seconds at a run) before they are needed.
const INSIDES: f32 = 185.0;
/// An inside stays until it is this much further off than it was asked for at.
const KEEP_INSIDE: f32 = 20.0;
/// The furthest any lot reaches from its cell (a cathedral's: its
/// corners are 107 m from its middle).
pub(crate) const REACH: f32 = 112.0;
/// The far land: blocks of this side, squares of this, out to `RING`
/// from the walker's cell, those wholly within `NEAR` left to the cells.
/// (A block is six cells and a cell four squares a side: each of a
/// block's pieces is one cell's ground exactly, with no square across
/// two cells, so none is left out or drawn twice where the cells end.)
const BLOCK: f32 = 384.0;
const BLOCK_STEP: f32 = 16.0;
pub(crate) const RING: f32 = 2304.0;
/// The far land goes into what is painted behind it from this far from
/// the eye, over this far (scene.wgsl's `fog`, which has these numbers
/// from here): all of it gone short of `RING` less the furthest the eye
/// is from the middle of its cell, where the far land is sure to be.
pub(crate) const END_FROM: f32 = RING - 360.0;
pub(crate) const END_OVER: f32 = 280.0;
/// The far hills are looked for from this far off: from short of where
/// the far land begins to go (by more than the eye moves in its cell
/// between two looks), so a mountain the far land ends on goes into its
/// own crest and its own snow, painted, and not into the sky behind it.
const SKY_FROM: f32 = END_FROM - 1.5 * CELL;
/// A drawn piece's side.
const PIECE: f32 = 24.0;
/// Steps down from a door: each this high at most, this deep, this wide.
pub(crate) const RISE: f32 = 0.2;
pub(crate) const TREAD: f32 = 0.34;
pub(crate) const STAIR: f32 = 1.8;

/// A part of the world that comes and goes whole.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    /// A cell of the land, with every building whose lot's middle is in it.
    Cell(i32, i32),
    /// The insides of the buildings of a cell.
    Inside(i32, i32),
    /// A block of the far land (`BLOCK` metres).
    Far(i32, i32),
}

impl Key {
    /// Its name among the solid parts.
    pub fn id(self) -> [i32; 3] {
        match self {
            Key::Cell(i, j) => [0, i, j],
            Key::Inside(i, j) => [2, i, j],
            Key::Far(i, j) => [4, i, j],
        }
    }

    /// Whether it is the inside of buildings (not what is seen from the street).
    pub fn inside(self) -> bool {
        matches!(self, Key::Inside(..))
    }

    /// Whether it is the far land (drawn only, and not lit by the probes).
    pub fn far(self) -> bool {
        matches!(self, Key::Far(..))
    }
}

/// A run of triangles drawn together, and the ball round them. (Its indices
/// count from the part's first vertex: WebGL2 draws with no base vertex.)
pub struct Piece {
    pub indices: std::ops::Range<u32>,
    pub centre: Vec3,
    pub radius: f32,
}

/// Whether whoever draws draws the piece `piece` of the part `key`
/// (drawn whole), the cells of the land drawn whole being `cells`: the
/// far land is not drawn where a cell is (it is coarse, unbuilt and a
/// metre low: it would show through the cell's cuts, cellars and crypts),
/// and each of its pieces is one cell's ground.
pub fn shown(key: Key, piece: &Piece, cells: &HashSet<(i32, i32)>) -> bool {
    !key.far() || !cells.contains(&cell_of(Vec2::new(piece.centre.x, piece.centre.z)))
}

/// What is drawn of a part: its pieces' vertices and indices one after another.
#[derive(Default)]
pub struct Drawn {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// Stone, roofs, ground, iron, flames.
    pub stone: Vec<Piece>,
    pub glass: Vec<Piece>,
    /// The box round all of it.
    pub lo: Vec3,
    pub hi: Vec3,
}

/// A building as the world keeps it: its stand, its floor's level, and,
/// for a church, the heights of its lowest and highest rooms' floors.
#[derive(Clone, Copy, Debug)]
pub struct Stood {
    pub stand: Stand,
    pub level: f32,
    pub floors: Option<(f32, f32)>,
}

/// A part as a worker hands it over.
pub struct Raised {
    pub key: Key,
    pub drawn: Drawn,
    pub solid: Part,
    pub lights: Vec<Light>,
    /// Its buildings' rooms, in the world.
    pub rooms: Vec<Room>,
    /// Its buildings.
    pub stood: Vec<Stood>,
    /// The ground its buildings reach over (the cell's own, or more).
    pub reach: Rect,
    /// How long it took to raise, ms.
    pub ms: f32,
}

/// `meshes` cut into pieces by where each triangle's middle is (the box
/// of `cut` it is in), added to `drawn`.
fn pieces(meshes: &[&Mesh], cut: fn(Vec3) -> [i32; 3], drawn: &mut Drawn) -> Vec<Piece> {
    struct Open {
        mesh: Mesh,
        /// For the mesh being read: each of its vertices already copied here.
        seen: HashMap<u32, u32>,
    }
    let mut open: HashMap<[i32; 3], Open> = HashMap::new();
    for mesh in meshes {
        for o in open.values_mut() {
            o.seen.clear();
        }
        for tri in mesh.indices.as_chunks::<3>().0 {
            let corner = |i: u32| mesh.vertices.get(i as usize).copied();
            let (Some(a), Some(b), Some(c)) = (corner(tri[0]), corner(tri[1]), corner(tri[2]))
            else {
                continue;
            };
            let middle = (Vec3::from(a.pos) + Vec3::from(b.pos) + Vec3::from(c.pos)) / 3.0;
            let cell = cut(middle);
            let o = open.entry(cell).or_insert_with(|| Open {
                mesh: Mesh::default(),
                seen: HashMap::new(),
            });
            for (i, v) in tri.iter().zip([a, b, c]) {
                let at = *o.seen.entry(*i).or_insert_with(|| {
                    o.mesh.vertices.push(v);
                    o.mesh.vertices.len() as u32 - 1
                });
                o.mesh.indices.push(at);
            }
        }
    }
    // The same order every time, whatever the map's.
    let mut cut: Vec<([i32; 3], Mesh)> = open.into_iter().map(|(c, o)| (c, o.mesh)).collect();
    cut.sort_unstable_by_key(|(cell, _)| *cell);
    cut.into_iter()
        .map(|(_, mesh)| {
            let (lo, hi) = mesh.vertices.iter().fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(lo, hi), v| (lo.min(v.pos.into()), hi.max(v.pos.into())),
            );
            drawn.lo = drawn.lo.min(lo);
            drawn.hi = drawn.hi.max(hi);
            let first = drawn.indices.len() as u32;
            let base = drawn.vertices.len() as u32;
            drawn.indices.extend(mesh.indices.iter().map(|i| i + base));
            drawn.vertices.extend(&mesh.vertices);
            Piece {
                indices: first..drawn.indices.len() as u32,
                centre: (lo + hi) * 0.5,
                radius: (hi - lo).length() * 0.5,
            }
        })
        .collect()
}

fn append(into: &mut Mesh, from: &Mesh) {
    let base = into.vertices.len() as u32;
    into.vertices.extend(&from.vertices);
    into.indices.extend(from.indices.iter().map(|i| i + base));
}

/// The ground a cell covers.
pub fn cell_rect(i: i32, j: i32) -> Rect {
    let lo = Vec2::new(i as f32, j as f32) * CELL;
    Rect { lo, hi: lo + CELL }
}

/// The cell the point `(x, z)` is in.
pub fn cell_of(p: Vec2) -> (i32, i32) {
    let c = (p / CELL).floor();
    (c.x as i32, c.y as i32)
}

/// The ground a block of the far land covers.
fn block_rect(i: i32, j: i32) -> Rect {
    let lo = Vec2::new(i as f32, j as f32) * BLOCK;
    Rect { lo, hi: lo + BLOCK }
}

/// How far the furthest corner of `r` is from `p`.
fn farthest(r: &Rect, p: Vec2) -> f32 {
    let d = (p - r.lo).abs().max((p - r.hi).abs());
    d.length()
}

/// What makes a lot stand on the land, in the lot's own frame (its floor
/// at y = 0, the land at `foot` under it at the lowest): the floor
/// itself, open where the building goes down (`pits`); the plinth's
/// walls all round, down into the land; and steps from each door that
/// stands above the land beside it, down to the land.
fn plinth(country: &Country, s: &Stand, level: f32, built: &kinds::Built) -> Builder {
    let land = &country.land;
    let size = s.lot.size;
    let mut b = Builder::default();
    let ground = |p: Vec2| land.height(p.x, p.y) - level;
    let bottom = |lo: f32| lo - 0.3;
    // The floor.
    b.of(if s.paved { mat::PAVING } else { mat::DIRT });
    if !s.paved {
        b.tinted([226, 214, 190]);
    }
    b.sheet(|b| {
        for (lo, hi) in kinds::ground(Vec2::ZERO, size, &built.pits) {
            b.quad(
                Vec3::new(lo.x, 0.0, lo.y),
                Vec3::new(lo.x, 0.0, hi.y),
                Vec3::new(hi.x, 0.0, hi.y),
                Vec3::new(hi.x, 0.0, lo.y),
            );
        }
    });
    // The walls round it: each side in pieces of a few metres, each down
    // to below the lowest land along it.
    b.of(mat::STONE).tinted([255; 3]);
    let corners = [
        Vec2::ZERO,
        Vec2::new(size.x, 0.0),
        size,
        Vec2::new(0.0, size.y),
    ];
    b.sheet(|b| {
        for (k, &a) in corners.iter().enumerate() {
            let c = corners.get((k + 1) % 4).copied().unwrap_or(Vec2::ZERO);
            let n = (a.distance(c) / 4.0).ceil().max(1.0) as usize;
            for m in 0..n {
                let (p, q) = (
                    a.lerp(c, m as f32 / n as f32),
                    a.lerp(c, (m + 1) as f32 / n as f32),
                );
                let low = [p, q, (p + q) * 0.5]
                    .iter()
                    .map(|&e| ground(s.at(e.x, e.y)))
                    .fold(f32::MAX, f32::min);
                if low > -0.05 {
                    continue;
                }
                let y = bottom(low);
                // (Facing out of the lot.)
                b.quad(
                    Vec3::new(p.x, 0.0, p.y),
                    Vec3::new(q.x, 0.0, q.y),
                    Vec3::new(q.x, y, q.y),
                    Vec3::new(p.x, y, p.y),
                );
            }
        }
    });
    // Steps down from each door that stands above the land.
    for (base, low, top) in lot_steps(built, size, |p| ground(s.at(p.x, p.y))) {
        let base = base.map(|p| Vec3::new(p.x, low, p.y));
        b.prism(&base, Vec3::Y * (top - low));
    }
    b
}

/// The lots that reach into cell `(i, j)` or within 4 m of it.
pub(crate) fn lots_near(country: &Country, i: i32, j: i32) -> Vec<Stand> {
    lots_about(country, i, j, 4.0)
}

/// The lots that reach into cell `(i, j)` or within `reach` metres of it
/// (a cell's side at most).
pub(crate) fn lots_about(country: &Country, i: i32, j: i32, reach: f32) -> Vec<Stand> {
    let mut near: Vec<Stand> = Vec::new();
    for dj in -2..=2 {
        for di in -2..=2 {
            near.extend(country.stands_in(i + di, j + dj));
        }
    }
    let r = cell_rect(i, j).grown(reach);
    near.retain(|s| s.bounds().overlaps(&r));
    near
}

/// The steps before the doors of lots near that reach within `reach`
/// metres of cell `(i, j)` (a cell's side at most).
pub(crate) fn steps_about(country: &Country, i: i32, j: i32, reach: f32) -> Vec<[Vec2; 4]> {
    let mut near: Vec<[Vec2; 4]> = Vec::new();
    for dj in -2..=2 {
        for di in -2..=2 {
            near.extend(country.steps_in(i + di, j + dj));
        }
    }
    let r = cell_rect(i, j).grown(reach);
    near.retain(|st| {
        let lo = st.iter().copied().fold(Vec2::MAX, Vec2::min);
        let hi = st.iter().copied().fold(Vec2::MIN, Vec2::max);
        Rect { lo, hi }.overlaps(&r)
    });
    near
}

/// The steps the world builds before the doors of `built`, on a lot of
/// `size` (`ground` as [`door_steps`] has it): from each door whose way
/// leaves the lot clear of what is built ([`kinds::doors_off_lot`]).
pub(crate) fn lot_steps(
    built: &kinds::Built,
    size: Vec2,
    ground: impl Fn(Vec2) -> f32,
) -> Vec<([Vec2; 4], f32, f32)> {
    kinds::doors_off_lot(built, size)
        .iter()
        .flat_map(|d| door_steps(d, size, &ground))
        .collect()
}

/// The most steps a flight is built of (68 m of them): a guard; a flight
/// ends on the land long before.
pub(crate) const FLIGHT_MOST: usize = 200;

/// The steps from a door that stands over the land beside it down to the
/// land, in its lot's frame (`size`; its floor at y = 0, `ground(p)` the
/// land's height at `p` from the floor): each a footprint, its foot and its
/// top. They start where the door's way leaves the lot, with a landing
/// first where the door stands out past the lot's edge (a gate tower, a
/// porch, a house's door 1 m out), and go on a step at a time while the
/// land under the next, where it is highest, stands 0.25 m or more below. The world builds them;
/// a town places its lots by them.
pub(crate) fn door_steps(
    door: &Door,
    size: Vec2,
    ground: impl Fn(Vec2) -> f32,
) -> Vec<([Vec2; 4], f32, f32)> {
    let mut out = Vec::new();
    let bottom = |lo: f32| lo - 0.3;
    let d = Vec2::new(
        door.outside.x - door.inside.x,
        door.outside.z - door.inside.z,
    );
    let Some(d) = d.try_normalize() else {
        return out;
    };
    let side = Vec2::new(-d.y, d.x) * STAIR * 0.5;
    // From where the way out leaves the lot (from inside out).
    let mut e = Vec2::new(door.inside.x, door.inside.z);
    let within = |p: Vec2| p.x > 0.0 && p.y > 0.0 && p.x < size.x && p.y < size.y;
    // (Bounded by the lot's own breadth: past it, the way has left it.)
    let mut guard = (size.length() / 0.1).ceil() as usize + 1;
    while within(e) && guard > 0 {
        e += d * 0.1;
        guard -= 1;
    }
    let mut top = door.outside.y;
    let mut at = e;
    // A door that stands out past its lot's edge has a landing under it,
    // out to a little beyond it.
    let o = Vec2::new(door.outside.x, door.outside.z) + d * 0.3;
    let past = (o - e).dot(d);
    if past > 0.0 {
        let corners = [e - side, e + side, o + side, o - side];
        let low = corners.iter().map(|&p| ground(p)).fold(f32::MAX, f32::min);
        if top - low > 0.05 {
            out.push((corners, bottom(low), top));
        }
        at = e + d * past;
    }
    let mut flight = 0;
    while flight < FLIGHT_MOST {
        // The land under this step, highest and lowest: done when the
        // walker steps from the land up to the last step taken, where the
        // land is highest under it (on a hillside falling across the
        // flight, its low side is always a step down: the flight would
        // run on along the hill).
        let tread = [
            at,
            at + d * TREAD,
            at + side,
            at - side,
            at + d * TREAD + side,
            at + d * TREAD - side,
        ]
        .map(&ground);
        let under = tread.iter().copied().fold(f32::MIN, f32::max);
        let low = tread.iter().copied().fold(f32::MAX, f32::min);
        if top - under < 0.25 {
            break;
        }
        let step = top - RISE;
        let base = [
            at - side,
            at + side,
            at + side + d * TREAD,
            at - side + d * TREAD,
        ];
        out.push((base, bottom(low), step));
        top = step;
        at += d * TREAD;
        flight += 1;
    }
    out
}

/// Where the lot `s` puts its building, and what stands on its ground.
fn stood(country: &Country, s: &Stand) -> (f32, kinds::Built) {
    (level_of(&country.land, s), country.build(s.kind, &s.lot))
}

/// The sacred rooms' floors: the lowest and the highest.
fn floors(rooms: &[Room]) -> Option<(f32, f32)> {
    rooms
        .iter()
        .filter(|r| r.kind.sacred())
        .map(|r| r.lo.y)
        .fold(None, |f: Option<(f32, f32)>, y| {
            Some(f.map_or((y, y), |(lo, hi)| (lo.min(y), hi.max(y))))
        })
}

/// The open land's dressing in cell `(i, j)` (`wilds`), clear of the
/// lots near and of the steps before their doors.
pub(crate) fn dressed(country: &Country, i: i32, j: i32) -> crate::wilds::Dressing {
    let lots = lots_about(country, i, j, crate::wilds::MARGIN);
    let steps = steps_about(country, i, j, crate::wilds::MARGIN);
    crate::wilds::dress(&country.land, i, j, &lots, &steps)
}

/// Raises the part `key` of the country. Pure: the same country and key
/// give the same part, on any thread, whatever was raised before.
pub fn raise(country: &Country, key: Key) -> Raised {
    let started = web_time::Instant::now();
    let land = &country.land;
    let (mut stone, mut trim, mut glass) = (Mesh::default(), Mesh::default(), Mesh::default());
    let (mut lights, mut rooms, mut kept) = (Vec::new(), Vec::new(), Vec::new());
    let mut reach = match key {
        Key::Cell(i, j) | Key::Inside(i, j) => cell_rect(i, j),
        Key::Far(i, j) => block_rect(i, j),
    };
    match key {
        Key::Inside(i, j) => {
            for s in country.stands_in(i, j) {
                let (level, built) = stood(country, &s);
                let inside = built.placed(s.place(level)).inside;
                append(&mut stone, &inside.stone);
                append(&mut trim, &inside.trim);
                append(&mut glass, &inside.glass);
                lights.extend(inside.lights);
                let r = s.bounds();
                reach = Rect {
                    lo: reach.lo.min(r.lo),
                    hi: reach.hi.max(r.hi),
                };
            }
        }
        Key::Cell(i, j) => {
            // The pots of the chimneys of the cell's buildings.
            let mut pots: Vec<Vec3> = Vec::new();
            for s in country.stands_in(i, j) {
                let (level, built) = stood(country, &s);
                let place = s.place(level);
                // (A bridge or a ford stands in the water on the road's
                // level at its ends: no plinth.)
                let base: kinds::Built = if crossing(s.kind) {
                    kinds::Built::default()
                } else {
                    plinth(country, &s, level, &built).into()
                };
                let base = base.placed(place);
                let built = built.placed(place);
                pots.extend(&built.chimneys);
                append(&mut stone, &built.stone);
                append(&mut trim, &built.trim);
                append(&mut glass, &built.glass);
                append(&mut stone, &base.stone);
                lights.extend(built.lights);
                kept.push(Stood {
                    stand: s,
                    level,
                    floors: s.church().then(|| floors(&built.rooms)).flatten(),
                });
                rooms.extend(built.rooms);
                let r = s.bounds();
                reach = Rect {
                    lo: reach.lo.min(r.lo),
                    hi: reach.hi.max(r.hi),
                };
            }
            // The land, but under the lots near (their floors are the
            // ground there; cellars and crypts go down through it).
            let near = lots_near(country, i, j);
            let cell = land.mesh(i, j);
            let mut ground = Mesh::default();
            for tri in cell.ground.indices.as_chunks::<3>().0 {
                let corner = |i: u32| cell.ground.vertices.get(i as usize).copied();
                let (Some(a), Some(b), Some(c)) = (corner(tri[0]), corner(tri[1]), corner(tri[2]))
                else {
                    continue;
                };
                let middle = (Vec3::from(a.pos) + Vec3::from(b.pos) + Vec3::from(c.pos)) / 3.0;
                let mid = Vec2::new(middle.x, middle.z);
                // Under a lot; and on a bridge's lot, the land's own plain
                // deck (what stands over the ground), not the river's bed.
                let gone = |s: &Stand| {
                    if crossing(s.kind) {
                        s.holds(mid, 0.5) && middle.y - land.height(mid.x, mid.y) > 0.15
                    } else {
                        s.holds(mid, -0.7)
                    }
                };
                if near.iter().any(gone) {
                    continue;
                }
                let first = ground.vertices.len() as u32;
                ground.vertices.extend([a, b, c]);
                ground.indices.extend([first, first + 1, first + 2]);
            }
            append(&mut stone, &ground);
            // Water is seen and waded through.
            append(&mut trim, &cell.water);
            // What grows, lies and is worked on the open land between
            // the lots; the smoke over the chimneys of the fires lit.
            let dressing = dressed(country, i, j);
            append(&mut stone, &dressing.stone);
            append(&mut trim, &dressing.trim);
            lights.extend(dressing.lights);
            append(&mut trim, &crate::wilds::plumes(land.seed, pots).stone);
        }
        Key::Far(i, j) => {
            let r = block_rect(i, j);
            // What stands in its tile is worked out now, a kilometre and
            // more ahead of the cells that will want it (a new tile's
            // plan takes a second and more: the walker would wait for it).
            let _ = country.plan(land::tile_of(r.centre()));
            let mut far = land.far(r.lo, (BLOCK / BLOCK_STEP) as usize, BLOCK_STEP);
            // (A little under the land of the cells, where the two meet.)
            for v in &mut far.vertices {
                v.pos[1] -= 1.0;
            }
            trim = far;
        }
    }
    let solid = crate::solid::part(stone.triangles().chain(glass.triangles()));
    let mut drawn = Drawn {
        lo: Vec3::splat(f32::MAX),
        hi: Vec3::splat(f32::MIN),
        ..Drawn::default()
    };
    // (Pieces a few bays across; the far land's, a cell's ground each, so
    // whoever draws leaves out those under a cell that is drawn.)
    let cut: fn(Vec3) -> [i32; 3] = if key.far() {
        |m| {
            let (i, j) = cell_of(Vec2::new(m.x, m.z));
            [i, 0, j]
        }
    } else {
        |m| (m / PIECE).floor().to_array().map(|v| v as i32)
    };
    drawn.stone = pieces(&[&stone, &trim], cut, &mut drawn);
    drawn.glass = pieces(&[&glass], cut, &mut drawn);
    Raised {
        key,
        drawn,
        solid,
        lights,
        rooms,
        stood: kept,
        reach,
        ms: started.elapsed().as_secs_f32() * 1000.0,
    }
}

/// Raises of one part that may fail before it is left out for good.
const TRIES: u32 = 3;

/// The workers: parts raised on the process's pool, nearest first; a part
/// whose raising fails is tried `TRIES` times, then said once and left out
/// (the walker is never held for it).
struct Crew {
    builds: Builds<Key, Raised>,
}

impl Crew {
    fn new(country: &Arc<Country>) -> Crew {
        Crew::with(country, raise)
    }

    /// Workers raising parts of `country` with `raise`.
    fn with(country: &Arc<Country>, raise: fn(&Country, Key) -> Raised) -> Crew {
        // Not every core: the frame and the sound want theirs.
        let n = std::thread::available_parallelism()
            .map_or(2, |n| n.get().saturating_sub(2))
            .clamp(1, 4);
        let country = Arc::clone(country);
        let pool = work::Pool::new(
            "cathedra world",
            n,
            work::Budget::process(),
            move |key: &Key| raise(&country, *key),
        );
        Crew {
            builds: Builds::new(pool, TRIES),
        }
    }

    /// What to raise from now on, nearest first, in place of what was asked before.
    fn ask(&self, wanted: impl Iterator<Item = Key>) {
        self.builds.ask(wanted);
    }

    /// What has been raised since the last time, and the parts given up on.
    fn take(&mut self) -> Taken<Key, Raised> {
        self.builds.take()
    }

    /// Whether the raising of `key` was given up on.
    fn given_up(&self, key: Key) -> bool {
        self.builds.given_up(&key)
    }
}

/// What the world keeps of a part that is there (its triangles are in `solid`).
struct There {
    lights: Vec<Light>,
    rooms: Vec<Room>,
    stood: Vec<Stood>,
    reach: Rect,
    triangles: usize,
    lo: f32,
    top: f32,
}

/// Added to the rank of every part the walker does not need: no part is
/// that far off (the far land ends at `RING`), so all the walker needs
/// goes before all they do not. (Ranks stay good to a tenth of a metre.)
const UNNEEDED: f32 = 1.0e6;

pub struct World {
    pub seed: u32,
    pub country: Arc<Country>,
    /// Where a walker starts, and the way they face: once it is worked out
    /// (on a thread of its own, with workers), until then where it comes from.
    start: Option<(Vec3, f32, f32)>,
    starting: Option<work::Later<(Vec3, f32, f32)>>,
    /// What the walker meets: the parts that are there.
    pub solid: Solid,
    there: HashMap<Key, There>,
    /// The cell what is wanted was last worked out round, and whether
    /// to work it out again there (a part came that changes it).
    centre: Option<(i32, i32)>,
    again: bool,
    /// What is wanted there, nearest first.
    wanted: Vec<Key>,
    crew: Option<Crew>,
    /// For whoever draws: the parts that came since it last looked, and those that went.
    pub fresh: Vec<(Key, Drawn)>,
    pub gone: Vec<Key>,
    /// The parts that are there and not yet drawn whole (`drawn`).
    undrawn: HashSet<Key>,
    /// The longest a part took to raise so far, ms, and how many were raised.
    pub slowest: f32,
    pub raised: usize,
    /// The far hills seen from the walker's cell (`render::SKYLINE`
    /// directions), and the height of the eye they were last looked at from.
    skyline: [[[f32; 4]; 2]; crate::render::SKYLINE],
    skyline_y: f32,
}

/// The far hills are looked at again when the eye has climbed or come
/// down this far (a tower's stair, a castle's wall, a flight): more than
/// a step or a stride's bob, little enough that a ridge's line moves by
/// less than a pixel of the sky between two looks.
const CLIMB: f32 = 4.0;

impl World {
    /// The country of `seed`, with nothing of it there yet; workers raise
    /// what `follow` asks for.
    /// Nothing is worked out on the calling thread (the frame's): where
    /// the walker starts comes later, from a thread of its own ([`World::start`]).
    pub fn new(seed: u32, from: Start) -> World {
        World::with_country(Arc::new(Country::new(seed)), from)
    }

    /// As [`World::new`], for an existing [`Country`] (e.g. with a custom
    /// building builder).
    pub fn with_country(country: Arc<Country>, from: Start) -> World {
        let mut world = World::of(country);
        world.crew = Some(Crew::new(&world.country));
        let country = world.country.clone();
        world.starting = Some(work::Later::new("cathedra start", move || {
            country.start_from(from)
        }));
        world
    }

    /// The same without workers: whoever holds it raises what it `wants`
    /// and hands it to `take`. Where the walker starts is worked out here, at once.
    #[cfg(test)]
    pub fn alone(seed: u32) -> World {
        World::alone_in(&Arc::new(Country::new(seed)))
    }

    /// [`World::alone`] in a country already there: what one world of it
    /// worked out of its land and its plans, the next has (a test's walks).
    #[cfg(test)]
    pub fn alone_in(country: &Arc<Country>) -> World {
        let mut world = World::of(Arc::clone(country));
        world.start = Some(world.country.start_from(Start::Cathedral));
        world
    }

    #[cfg(test)]
    fn empty(seed: u32) -> World {
        World::of(Arc::new(Country::new(seed)))
    }

    fn of(country: Arc<Country>) -> World {
        World {
            seed: country.seed,
            country,
            start: None,
            starting: None,
            solid: Solid::default(),
            there: HashMap::new(),
            centre: None,
            again: false,
            wanted: Vec::new(),
            crew: None,
            fresh: Vec::new(),
            gone: Vec::new(),
            undrawn: HashSet::new(),
            slowest: 0.0,
            raised: 0,
            skyline: [[[land::NO_RIDGE; 4], [0.0; 4]]; crate::render::SKYLINE],
            skyline_y: f32::NEG_INFINITY,
        }
    }

    /// Where a walker starts: before the cathedral of the city nearest
    /// the middle of the world, looking at its west front (or before the
    /// castle or the ruin nearest it, where the world was asked to start
    /// there, or below the mountain looking at its summit): where, the
    /// yaw and the pitch. (In a world with workers, None until it has been
    /// worked out.)
    pub fn start(&self) -> Option<(Vec3, f32, f32)> {
        self.start
    }

    /// [`World::start`], taking it from its thread if it has come.
    pub fn started(&mut self) -> Option<(Vec3, f32, f32)> {
        if let Some(start) = self.starting.as_mut().and_then(|s| s.get().copied()) {
            self.start = Some(start);
            self.starting = None;
        }
        self.start
    }

    /// The seed of the world after this one, for someone asking for another place.
    pub fn next_seed(&self) -> u32 {
        self.seed.wrapping_add(1)
    }

    /// How far the part `key` is from `at`: a cell's middle, a block's nearest edge.
    fn far(key: Key, at: Vec2) -> f32 {
        match key {
            Key::Cell(i, j) | Key::Inside(i, j) => cell_rect(i, j).centre().distance(at),
            Key::Far(i, j) => block_rect(i, j).distance(at),
        }
    }

    /// How far the insides of cell `(i, j)` are from `at`: its middle,
    /// or the lots of it there (a great church's reach out of their cell),
    /// counted a little further (they are asked for when 160 m off).
    fn far_inside(&self, i: i32, j: i32, at: Vec2) -> f32 {
        let lots = self
            .there
            .get(&Key::Cell(i, j))
            .map_or(f32::MAX, |t| t.reach.distance(at) + INSIDES - 160.0);
        World::far(Key::Inside(i, j), at).min(lots)
    }

    /// Whether the part `key` is wanted with the walker's cell's middle at `at`,
    /// and whether, being there, it stays.
    fn wanted_at(&self, key: Key, at: Vec2) -> bool {
        let d = World::far(key, at);
        match key {
            Key::Cell(..) => d <= NEAR,
            Key::Inside(i, j) => self.far_inside(i, j, at) <= INSIDES,
            // (Not where the cells are all the way across it.)
            Key::Far(i, j) => d <= RING && farthest(&block_rect(i, j), at) > NEAR - KEEP,
        }
    }

    fn stays_at(&self, key: Key, at: Vec2) -> bool {
        let d = World::far(key, at);
        match key {
            // (Or while any of it may still be seen: `SEEN`.)
            Key::Cell(..) => {
                d <= NEAR + KEEP
                    || self
                        .there
                        .get(&key)
                        .is_some_and(|t| t.reach.distance(at) <= SEEN)
            }
            Key::Inside(i, j) => self.far_inside(i, j, at) <= INSIDES + KEEP_INSIDE,
            Key::Far(i, j) => {
                d <= RING + BLOCK && farthest(&block_rect(i, j), at) > NEAR - 2.0 * KEEP
            }
        }
    }

    /// Call every frame with where the walker is: takes what the workers
    /// have finished, and when the walker has come into another cell,
    /// asks for what is wanted round it and drops what is left behind.
    pub fn follow(&mut self, at: Vec3) {
        let feet = at.y;
        let at = Vec2::new(at.x, at.z);
        if let Some(crew) = &mut self.crew {
            let taken = crew.take();
            for key in &taken.given_up {
                eprintln!("cathedra: {key:?} failed to raise {TRIES} times; left out");
            }
            for raised in taken.built {
                self.take(raised.1);
            }
            // (Asked again each frame: a raising that failed is tried again.)
            if let Some(crew) = &self.crew {
                crew.ask(
                    self.wanted
                        .iter()
                        .copied()
                        .filter(|k| !self.there.contains_key(k)),
                );
            }
        }
        let cell = cell_of(at);
        let moved = self.centre != Some(cell);
        // The hills beyond the far land, seen from a walker's eye here:
        // looked at again in each cell, and in one cell when the eye has
        // climbed (a ridge's tangent is of its height over the eye's).
        // (Its eye is the walker's own: the land is not asked on the frame.)
        let eye = Vec3::new(at.x, feet + crate::walk::EYE, at.y);
        if moved || (eye.y - self.skyline_y).abs() >= CLIMB {
            let line = self
                .country
                .land
                .skyline(eye, crate::render::SKYLINE, SKY_FROM);
            for (k, t) in self.skyline.iter_mut().zip(line) {
                *k = t;
            }
            self.skyline_y = eye.y;
        }
        if !moved && !self.again {
            return;
        }
        self.centre = Some(cell);
        self.again = false;
        let middle = cell_rect(cell.0, cell.1).centre();
        // What is wanted, nearest first.
        let n = (NEAR / CELL).ceil() as i32;
        let cells =
            (-n..=n).flat_map(|di| (-n..=n).map(move |dj| Key::Cell(cell.0 + di, cell.1 + dj)));
        let m = (REACH / CELL).ceil() as i32 + 2;
        let insides =
            (-m..=m).flat_map(|di| (-m..=m).map(move |dj| Key::Inside(cell.0 + di, cell.1 + dj)));
        let b = (middle / BLOCK).floor();
        let m = (RING / BLOCK).ceil() as i32 + 1;
        let blocks = (-m..=m)
            .flat_map(|di| (-m..=m).map(move |dj| Key::Far(b.x as i32 + di, b.y as i32 + dj)));
        let mut wanted: Vec<(f32, Key)> = cells
            .chain(insides)
            .chain(blocks)
            .filter(|&k| self.wanted_at(k, middle))
            // (What is seen first: an inside waits as if a cell further
            // off, the far land until the cells round the walker are asked.)
            .map(|k| {
                let d = match k {
                    Key::Inside(i, j) => self.far_inside(i, j, at) + CELL,
                    Key::Far(..) => World::far(k, at) + 2.0 * CELL,
                    Key::Cell(..) => World::far(k, at),
                };
                (d, k)
            })
            .collect();
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.wanted.clear();
        self.wanted.extend(wanted.into_iter().map(|(_, k)| k));
        // What has been left behind goes.
        let left: Vec<Key> = self
            .there
            .keys()
            .copied()
            .filter(|&k| !self.stays_at(k, middle))
            .collect();
        for key in left {
            self.there.remove(&key);
            self.solid.remove(&key.id());
            self.undrawn.remove(&key);
            // Whoever draws may not have seen it come yet.
            let before = self.fresh.len();
            self.fresh.retain(|(k, _)| *k != key);
            if self.fresh.len() == before {
                self.gone.push(key);
            }
        }
        if let Some(crew) = &self.crew {
            crew.ask(
                self.wanted
                    .iter()
                    .copied()
                    .filter(|k| !self.there.contains_key(k)),
            );
        }
    }

    /// What is wanted and not there yet, nearest first.
    pub fn wants(&self) -> impl Iterator<Item = Key> + '_ {
        self.wanted
            .iter()
            .copied()
            .filter(|k| !self.there.contains_key(k))
    }

    /// A raised part is there from now on (unless the walker has left it behind meanwhile).
    pub fn take(&mut self, raised: Raised) {
        let Some(cell) = self.centre else { return };
        let middle = cell_rect(cell.0, cell.1).centre();
        let key = raised.key;
        let seen = matches!(key, Key::Cell(..)) && raised.reach.distance(middle) <= SEEN;
        if !(self.stays_at(key, middle) || seen) || self.there.contains_key(&key) {
            return;
        }
        // A cell whose lots reach out of it may want its insides from
        // further off: what is wanted is worked out again.
        if let Key::Cell(i, j) = key
            && !self.wanted.contains(&Key::Inside(i, j))
            && raised.reach.distance(middle) + INSIDES - 160.0 <= INSIDES
        {
            self.again = true;
        }
        self.slowest = self.slowest.max(raised.ms);
        self.raised += 1;
        self.there.insert(
            key,
            There {
                lights: raised.lights,
                rooms: raised.rooms,
                stood: raised.stood,
                reach: raised.reach,
                triangles: raised.drawn.indices.len() / 3,
                lo: raised.drawn.lo.y,
                top: raised.drawn.hi.y,
            },
        );
        self.solid.add(key.id(), raised.solid);
        // (A cell without buildings has an inside with nothing in it: nothing to draw.)
        if !raised.drawn.indices.is_empty() {
            self.undrawn.insert(key);
        }
        self.fresh.push((key, raised.drawn));
    }

    /// The parts the walker at `at` could touch: the nine cells round
    /// them and the insides of their buildings, and every cell near
    /// enough for one of its lots to reach them, with its inside, unless
    /// it is there and none of its lots does.
    pub fn needs(&self, at: Vec3) -> impl Iterator<Item = Key> + '_ {
        let at = Vec2::new(at.x, at.z);
        let (i, j) = cell_of(at);
        let n = (REACH / CELL).ceil() as i32;
        (-n..=n)
            .flat_map(move |di| (-n..=n).map(move |dj| (i + di, j + dj)))
            .filter(move |&(ci, cj)| {
                let round = (ci - i).abs() <= 1 && (cj - j).abs() <= 1;
                round
                    || (cell_rect(ci, cj).distance(at) <= REACH
                        && self
                            .there
                            .get(&Key::Cell(ci, cj))
                            .is_none_or(|t| t.reach.grown(8.0).contains(at)))
            })
            .flat_map(|(i, j)| [Key::Cell(i, j), Key::Inside(i, j)])
    }

    /// Whether everything the walker at `at` could touch (`needs`) is
    /// there and drawn whole: what is solid is what is seen.
    pub fn ready(&self, at: Vec3) -> bool {
        let given_up = |k: Key| self.crew.as_ref().is_some_and(|c| c.given_up(k));
        self.needs(at)
            .all(|k| (self.there.contains_key(&k) && !self.undrawn.contains(&k)) || given_up(k))
    }

    /// The order the parts' drawings go to whoever draws, for the walker's
    /// eye at `eye`: the rank of the part `key` whose ball is `(centre,
    /// radius)`, lowest first. What the walker needs before they step
    /// (`needs`) goes first, the nearest of it first; then the rest, the
    /// nearest first (ranked `UNNEEDED` further off).
    pub fn rank(&self, eye: Vec3) -> impl Fn(Key, Vec3, f32) -> f32 + use<> {
        let needed: Vec<Key> = self.needs(eye).collect();
        move |key, centre, radius| {
            let near = centre.distance(eye) - radius;
            if needed.contains(&key) {
                near
            } else {
                near + UNNEEDED
            }
        }
    }

    /// Whoever draws has the part `key` wholly drawn.
    pub fn drawn(&mut self, key: Key) {
        self.undrawn.remove(&key);
    }

    /// Every part that is there is drawn (nobody draws, or a test).
    pub fn all_drawn(&mut self) {
        self.undrawn.clear();
    }

    /// How many of the parts that are there are insides.
    pub fn insides(&self) -> usize {
        self.there.keys().filter(|k| k.inside()).count()
    }

    /// The lights of everything that is there.
    pub fn lights(&self) -> impl Iterator<Item = &Light> {
        self.there.values().flat_map(|t| &t.lights)
    }

    /// The room `at` is in, if it is in one of those the buildings name.
    pub fn room(&self, at: Vec3) -> Option<RoomKind> {
        self.room_at(at).map(|r| r.kind)
    }

    /// What the room `at` is in is called ("the great hall"), if it is in
    /// one of those the buildings name.
    pub fn room_name(&self, at: Vec3) -> Option<&'static str> {
        self.room_at(at).map(|r| r.name)
    }

    fn room_at(&self, at: Vec3) -> Option<&Room> {
        self.there
            .values()
            .flat_map(|t| &t.rooms)
            .find(|r| r.holds(at))
    }

    /// Every building currently raised in the world.
    pub fn stoods(&self) -> impl Iterator<Item = &Stood> {
        self.there.values().flat_map(|t| &t.stood)
    }

    /// The building whose lot the point `p` is on, if it is there.
    pub fn lot(&self, p: Vec2) -> Option<&Stood> {
        self.there
            .values()
            .flat_map(|t| &t.stood)
            .find(|s| s.stand.holds(p, 0.0))
    }

    /// The church whose lot the point `(x, z)` is on, if it is there: the
    /// heights of its lowest and its highest room's floors.
    pub fn church(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let p = Vec2::new(x, z);
        self.there
            .values()
            .flat_map(|t| &t.stood)
            .find(|s| s.stand.church() && s.stand.holds(p, 0.0))?
            .floors
    }

    /// Where `p` is: what the place there is (a town, a farm ...) and the
    /// kind of building whose lot it is on, if it is on one; else what
    /// the land is there. For a script to know where it stands.
    pub fn standing(&self, p: Vec2) -> (Option<Place>, String) {
        match self.lot(p) {
            Some(s) => (Some(s.stand.of), s.stand.kind.name().replace(' ', "_")),
            None => (None, format!("{:?}", self.country.land.cover(p))),
        }
    }

    /// The far hills seen from the walker's cell, in each of
    /// `render::SKYLINE` directions (`Land::skyline`).
    pub fn skyline(&self) -> [[[f32; 4]; 2]; crate::render::SKYLINE] {
        self.skyline
    }

    /// The top of the highest thing there.
    pub fn top(&self) -> f32 {
        self.there.values().map(|t| t.top).fold(1.0, f32::max)
    }

    /// The bottom of the lowest thing there but the far land.
    pub fn low(&self) -> f32 {
        self.there
            .iter()
            .filter(|(k, _)| !k.far())
            .map(|(_, t)| t.lo)
            .fold(f32::MAX, f32::min)
            .min(self.top() - 1.0)
    }

    /// The triangles drawn of everything that is there.
    pub fn triangles(&self) -> usize {
        self.there.values().map(|t| t.triangles).sum()
    }

    /// How many parts are there, and how many are asked for and not there yet.
    pub fn counts(&self) -> (usize, usize) {
        let given_up = |k: Key| self.crew.as_ref().is_some_and(|c| c.given_up(k));
        (
            self.there.len(),
            self.wants().filter(|&k| !given_up(k)).count(),
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::country::ground_under;
    use crate::land::{Road, WADE, tile_of};
    use crate::walk::{RATE, Walker, Wish};
    use seed::Rng;
    use std::hash::{DefaultHasher, Hash, Hasher};

    /// Steps to a frame drawn: sixty frames a second.
    const FRAME: usize = RATE as usize / 60;

    /// How far from the middle of the walker's cell [`Hands::near`] raises
    /// a cell: past every cell a walker anywhere in theirs could touch
    /// ([`World::needs`]: within [`REACH`] of them).
    const ABOUT: f32 = REACH + 1.5 * CELL;

    /// Stands in for the workers and for whoever draws: raises what the
    /// world wants and hands each part over some steps later, in an order
    /// of its own; and sends the drawings as the renderer does (as
    /// `gpu::Uploads` is fed, with no GPU here): so many bytes a frame, in
    /// the world's order, a part drawn once its last byte is sent and the
    /// world told.
    struct Hands {
        rng: Rng,
        /// The longest a part is kept back, steps.
        late: usize,
        held: Vec<(usize, Raised)>,
        now: usize,
        /// The bytes of drawings sent a frame (the renderer's own, unless `sending` says).
        budget: usize,
        /// How far from the walker's cell a cell is raised, metres (all
        /// that is wanted, unless `near` says), and whether the far land is.
        within: f32,
        far: bool,
        /// The parts on their way: each with the bytes of it still to
        /// send, and its ball.
        queue: Vec<(Key, usize, Vec3, f32)>,
        /// The parts drawn whole.
        whole: HashSet<Key>,
    }

    impl Hands {
        fn new(seed: u64, late: usize) -> Hands {
            Hands {
                rng: Rng::new(seed),
                late,
                held: Vec::new(),
                now: 0,
                budget: crate::render::UPLOAD,
                within: f32::MAX,
                far: true,
                queue: Vec::new(),
                whole: HashSet::new(),
            }
        }

        /// The same, drawing `budget` bytes a frame.
        fn sending(mut self, budget: usize) -> Hands {
            self.budget = budget;
            self
        }

        /// The same, raising only the cells within [`ABOUT`] of the
        /// walker's cell (and every inside asked for) and none of the far
        /// land: all a walker could touch or go into, and not the town a
        /// quarter of a mile off, which a walk that looks at the ground
        /// and the doors under the walker never reads. (Not for a walk
        /// that looks at when the parts come.)
        fn near(mut self) -> Hands {
            self.within = ABOUT;
            self.far = false;
            self
        }

        /// The same, raising every cell and inside asked for and none of
        /// the far land (a third of a world's raising, and a mile of land
        /// worked out): for a walk that looks at when the cells and the
        /// insides come, which the far land's blocks neither hold back
        /// (each part is late by its own draw) nor hold the walker for.
        fn without_the_far_land(mut self) -> Hands {
            self.far = false;
            self
        }

        /// A frame's drawing: what came and went is noted, and the next
        /// bytes are sent, the lowest rank first; a part not yet all sent
        /// holds back what is behind it.
        fn draw(&mut self, world: &mut World, eye: Vec3) {
            for key in world.gone.drain(..) {
                self.queue.retain(|q| q.0 != key);
                self.whole.remove(&key);
            }
            for (key, drawn) in world.fresh.drain(..) {
                self.queue.retain(|q| q.0 != key);
                self.whole.remove(&key);
                if drawn.indices.is_empty() {
                    self.whole.insert(key);
                    continue;
                }
                let bytes =
                    size_of_val(drawn.vertices.as_slice()) + size_of_val(drawn.indices.as_slice());
                let (centre, radius) = (
                    (drawn.lo + drawn.hi) * 0.5,
                    (drawn.hi - drawn.lo).length() * 0.5,
                );
                self.queue.push((key, bytes, centre, radius));
            }
            let rank = world.rank(eye);
            self.queue
                .sort_by(|a, b| rank(a.0, a.2, a.3).total_cmp(&rank(b.0, b.2, b.3)));
            let (mut left, mut sent) = (self.budget, 0);
            for q in &mut self.queue {
                let n = q.1.min(left);
                q.1 -= n;
                left -= n;
                if q.1 > 0 {
                    break;
                }
                sent += 1;
            }
            for (key, ..) in self.queue.drain(..sent) {
                self.whole.insert(key);
                world.drawn(key);
            }
        }

        /// Whether every byte of the part `key` has been sent: it is drawn.
        fn drawn(&self, key: Key) -> bool {
            self.whole.contains(&key)
        }

        fn serve(&mut self, world: &mut World) {
            self.now += 1;
            let middle = world.centre.map(|c| cell_rect(c.0, c.1).centre());
            let near = |k: &Key| match k {
                Key::Cell(..) => middle.is_none_or(|m| World::far(*k, m) <= self.within),
                Key::Inside(..) => true,
                Key::Far(..) => self.far,
            };
            let asked: Vec<Key> = world
                .wants()
                .filter(near)
                .filter(|k| self.held.iter().all(|(_, r)| r.key != *k))
                .collect();
            for key in asked {
                let due = self.now + self.rng.below(self.late + 1);
                self.held.push((due, raise(&world.country, key)));
            }
            let mut n = 0;
            while n < self.held.len() {
                if self.held.get(n).is_some_and(|(due, _)| *due <= self.now) {
                    world.take(self.held.swap_remove(n).1);
                } else {
                    n += 1;
                }
            }
        }
    }

    /// What a walk came to.
    struct Walked {
        /// Where the walker was after every step taken.
        trail: Vec<Vec3>,
        /// Steps not taken because something near was not there yet, after the first.
        held: usize,
        /// The most there was at once: parts (but the far land's), triangles drawn, bytes of solid.
        most: (usize, usize, usize),
        /// The most blocks of the far land at once, and the most insides.
        far: usize,
        insides: usize,
        /// Steps taken while the watched part was there.
        watched: usize,
        /// Steps taken while a part the walker could touch was solid and not drawn whole.
        unseen: usize,
        /// Steps taken in water, wading, and the deepest it was.
        waded: usize,
        deepest: f32,
        /// Whether the watched part was there at the end.
        there: bool,
    }

    /// Runs a walker over the land of `country` along `way`, a world of
    /// its own following them and `hands` raising it. Err when a point is
    /// not reached, the walker is off the ground for more than half a
    /// second, or they stand on water (over it only on a bridge, else
    /// wading on its bed).
    fn walk(country: &Arc<Country>, way: &[Vec2], hands: &mut Hands) -> Result<Walked, String> {
        walk_watching(country, way, hands, None)
    }

    /// The same, counting the steps taken while the part `watch` was there.
    fn walk_watching(
        country: &Arc<Country>,
        way: &[Vec2],
        hands: &mut Hands,
        watch: Option<Key>,
    ) -> Result<Walked, String> {
        let seed = country.seed;
        // (Where a walk of this world starts is not asked: this one starts on its way.)
        let mut world = World::of(Arc::clone(country));
        let first = way.first().copied().unwrap_or_default();
        let land = &country.land;
        let mut w = Walker::new(
            Vec3::new(first.x, land.height(first.x, first.y) + 0.1, first.y),
            0.0,
        );
        let mut out = Walked {
            trail: Vec::new(),
            held: 0,
            most: (0, 0, 0),
            far: 0,
            insides: 0,
            watched: 0,
            unseen: 0,
            waded: 0,
            deepest: 0.0,
            there: false,
        };
        let (mut waits, mut aloft, mut stood) = (0, 0, false);
        for (n, &to) in way.iter().enumerate() {
            let mut steps = 0;
            let from = Vec2::new(w.pos().x, w.pos().z);
            let limit = (from.distance(to) / 2.0 + 10.0) as usize * RATE as usize;
            loop {
                let d = Vec2::new(to.x - w.pos().x, to.y - w.pos().z);
                if d.length() < 0.5 {
                    break;
                }
                if steps > limit || waits > 120 * RATE as usize {
                    let p = Vec2::new(w.pos().x, w.pos().z);
                    let c = cell_of(p);
                    let mut near: Vec<String> = Vec::new();
                    for dj in -2..=2 {
                        for di in -2..=2 {
                            for s in world.country.stands_in(c.0 + di, c.1 + dj) {
                                if s.holds(p, 12.0) {
                                    near.push(format!(
                                        "{} on {:.2} at {:.1} of {:.1} facing {:.2}",
                                        s.kind.name(),
                                        level_of(&world.country.land, &s),
                                        s.corner,
                                        s.lot.size,
                                        s.facing
                                    ));
                                }
                            }
                        }
                    }
                    return Err(format!(
                        "seed {seed}: stopped at {:.1} on the way to point {n} at {to:.1} (beside: {near:?})",
                        w.pos()
                    ));
                }
                world.follow(w.pos());
                hands.serve(&mut world);
                if (steps + waits) % FRAME == 0 {
                    hands.draw(&mut world, w.pos());
                }
                let far = world.there.keys().filter(|k| k.far()).count();
                out.far = out.far.max(far);
                out.most = (
                    out.most.0.max(world.there.len() - far),
                    out.most.1.max(world.triangles()),
                    out.most.2.max(world.solid.bytes()),
                );
                out.insides = out.insides.max(world.insides());
                if !world.ready(w.pos()) {
                    out.held += usize::from(!out.trail.is_empty());
                    waits += 1;
                    continue;
                }
                // Before the first step, on what is built at the start (a road
                // raised over the land, a bridge's deck), not on the bare land
                // under it: started inside it, the walker is stuck there.
                if !stood {
                    stood = true;
                    let (x, y, z) = (w.pos().x, w.pos().y, w.pos().z);
                    if let Some(ground) = crate::solid::ground(&world.solid, x, z, y + 3.0, y - 3.0)
                    {
                        w.on.pos.y = f64::from(ground + 0.05);
                    }
                }
                steps += 1;
                out.watched += usize::from(watch.is_some_and(|k| world.there.contains_key(&k)));
                let unseen = |k: Key| world.there.contains_key(&k) && !hands.drawn(k);
                out.unseen += usize::from(world.needs(w.pos()).any(unseen));
                w.on.yaw = f64::from(d.x.atan2(-d.y));
                w.step(
                    &world.solid,
                    &Wish {
                        go: Vec2::Y,
                        run: true,
                        jump: false,
                    },
                );
                aloft = if w.grounded() { 0 } else { aloft + 1 };
                if aloft > RATE as usize / 2 {
                    return Err(format!(
                        "seed {seed}: no ground under the walker at {:.2}",
                        w.pos()
                    ));
                }
                let p = Vec2::new(w.pos().x, w.pos().z);
                if let Some((_, level)) = land.water(p) {
                    let bed = land.height(p.x, p.y);
                    let on_bed = (w.pos().y - bed).abs() < 0.3;
                    let decked = w.pos().y - bed > 0.3 && w.pos().y > level;
                    if !(on_bed || decked) {
                        return Err(format!(
                            "seed {seed}: at {:.2} the walker is neither on the bed ({bed:.2}) nor on a bridge over the water at {level:.2}",
                            w.pos()
                        ));
                    }
                    if on_bed && w.pos().y < level {
                        out.waded += 1;
                        out.deepest = out.deepest.max(level - w.pos().y);
                    }
                }
                out.trail.push(w.pos());
            }
        }
        out.there = watch.is_some_and(|k| world.there.contains_key(&k));
        Ok(out)
    }

    /// The road between two towns of `country` near the start (the
    /// shortest; with a bridge if `bridged`), as the points to walk from
    /// the edge of one town's pad to the edge of the other's.
    fn road_way(country: &Country, bridged: bool) -> Option<(Arc<Road>, Vec<Vec2>)> {
        let land = &country.land;
        let at = country.start().0;
        let t = tile_of(Vec2::new(at.x, at.z));
        let roads = land.roads_about(t, 1);
        let road = roads
            .iter()
            .filter(|r| !r.lane && (!bridged || r.crossings.iter().any(|c| c.bridge)))
            .min_by_key(|r| r.pts.len())?
            .clone();
        let pads: Vec<_> = [road.pts.first(), road.pts.last()]
            .into_iter()
            .flatten()
            .filter_map(|p| land.town(tile_of(*p)))
            .collect();
        let way: Vec<Vec2> = road
            .pts
            .iter()
            .copied()
            .filter(|p| pads.iter().all(|s| s.outside(*p) > 6.0))
            .collect();
        Some((road, way))
    }

    /// The first `metres` of a way.
    fn first_of(way: &[Vec2], metres: f32) -> Vec<Vec2> {
        let mut gone = 0.0;
        let mut out = Vec::new();
        for (k, &p) in way.iter().enumerate() {
            if let Some(&q) = k.checked_sub(1).and_then(|k| way.get(k)) {
                gone += p.distance(q);
            }
            out.push(p);
            if gone >= metres {
                break;
            }
        }
        out
    }

    /// A walker runs `metres` of road out of the first town of world
    /// `seed`, with the parts arriving up to five seconds late and in any
    /// order: there is ground under every step, nothing is walked on but
    /// ground, and after the start the walker is never held. What is there
    /// at once stays within bounds.
    fn runs_the_road(seed: u32, metres: f32) -> Result<(), String> {
        let country = Arc::new(Country::new(seed));
        let (_, way) = road_way(&country, false).ok_or(format!("seed {seed}: no road"))?;
        let way = first_of(&way, metres);
        let walked = walk(&country, &way, &mut Hands::new(1, 5 * RATE as usize))?;
        assert!(
            walked.trail.len() > (metres * 0.9) as usize * RATE as usize / 8,
            "seed {seed}: {} steps",
            walked.trail.len()
        );
        assert_eq!(walked.held, 0, "seed {seed}: the walker was held");
        // The bounds: parts (cells and insides), triangles drawn (with
        // the far land's), bytes of solid. (Set for houses that are
        // real buildings: their shells out to 384 m and the insides near
        // the walker measured 2.88 M triangles and 154 MB, and the walk
        // on desk held its frame time with that much loaded.)
        let (parts, triangles, bytes) = walked.most;
        println!(
            "seed {seed}: at most {parts} parts ({} insides) and {} blocks of the far land, {triangles} triangles, {bytes} bytes; waded {} steps, {:.2} m deep at most",
            walked.insides, walked.far, walked.waded, walked.deepest
        );
        assert!(
            // (The far land's blocks: measured 159 at most.)
            parts <= 200 && walked.far <= 180 && triangles <= 3_200_000 && bytes <= 168 << 20,
            "seed {seed}: {parts} parts, {} far, {triangles} triangles, {bytes} bytes at once",
            walked.far
        );
        assert!(walked.deepest <= WADE + 0.05, "seed {seed}");
        Ok(())
    }

    /// [`runs_the_road`]: the first 300 m, out of the first town of world 1.
    #[test]
    fn a_walker_runs_the_road_on_ground_that_is_always_there() -> Result<(), String> {
        runs_the_road(1, 300.0)
    }

    /// The whole road from one town of world `seed` to the next, walked
    /// on the drawn land (bridges, fords, villages and farms beside it),
    /// the parts up to a second late: the walker gets there, on ground all
    /// the way. The shortest road near the start that crosses a bridge
    /// (the shortest of all where none does); whether it crossed one.
    fn walks_a_road(seed: u32) -> Result<bool, String> {
        let country = Arc::new(Country::new(seed));
        let (road, way) = road_way(&country, true)
            .or_else(|| road_way(&country, false))
            .ok_or(format!("seed {seed}: no road"))?;
        let walked = walk(&country, &way, &mut Hands::new(2, RATE as usize).near())?;
        let length: f32 = way
            .iter()
            .zip(way.iter().skip(1))
            .map(|(a, b)| a.distance(*b))
            .sum();
        println!(
            "seed {seed}: {length:.0} m of road walked, held {} steps, waded {} steps",
            walked.held, walked.waded
        );
        Ok(road.crossings.iter().any(|c| c.bridge))
    }

    /// [`walks_a_road`] in world 1, over a bridge.
    #[test]
    fn a_road_is_walked_from_town_to_town_on_the_drawn_land() -> Result<(), String> {
        assert!(walks_a_road(1)?, "no road with a bridge was walked");
        Ok(())
    }

    /// The walk is the same whatever order the workers finish in, however
    /// late, and however slowly what they raised is drawn: the walker only
    /// steps when all they could touch is there and seen. With the parts
    /// up to forty seconds late; and with them up to a second late and
    /// whoever draws taking an eighth of the renderer's bytes a frame (a
    /// slow machine), where no step is taken while a part the walker could
    /// touch is solid and not drawn whole: the walker is held instead, and
    /// comes through by the same way.
    #[test]
    fn a_walk_is_the_same_however_late_the_parts_come_and_are_drawn() -> Result<(), String> {
        // (What is raised is what holds the walker, cells and insides
        // near them: `Hands::near`.)
        let country = Arc::new(Country::new(4));
        let (_, way) = road_way(&country, false).ok_or("no road")?;
        let way = first_of(&way, 200.0);
        let at_once = walk(&country, &way, &mut Hands::new(1, 0).near())?;
        assert!(at_once.trail.len() > 500);
        assert_eq!(at_once.unseen, 0);
        let very_late = walk(
            &country,
            &way,
            &mut Hands::new(3, 40 * RATE as usize).near(),
        )?;
        assert!(
            at_once.trail == very_late.trail,
            "lateness changed the walk"
        );
        let slow = crate::render::UPLOAD / 8;
        let late = &mut Hands::new(2, RATE as usize).near().sending(slow);
        let unseen = walk(&country, &way, late)?;
        assert_eq!(
            unseen.unseen, 0,
            "steps were taken among parts not drawn yet"
        );
        assert!(
            at_once.trail == unseen.trail,
            "a second's lateness and slow drawing changed the walk"
        );
        Ok(())
    }

    /// What the walker needs goes to whoever draws before anything else,
    /// however near the rest is: a block of the far land round the eye
    /// waits behind the furthest part they could touch. Among each, the
    /// nearest goes first.
    #[test]
    fn what_the_walker_needs_is_drawn_before_anything_nearer() {
        let mut world = World::alone(1);
        let at = world.start().unwrap_or_default().0;
        world.follow(at);
        let needed: Vec<Key> = world.needs(at).collect();
        assert!(needed.len() >= 18, "{needed:?}");
        let rank = world.rank(at);
        let ball = |metres: f32, radius: f32| (at + Vec3::X * metres, radius);
        let needs = needed.iter().map(|&k| {
            let near = ball(5.0, 1.0);
            let far = ball(REACH + CELL, 1.0);
            (rank(k, near.0, near.1), rank(k, far.0, far.1))
        });
        let (near_need, far_need) = needs.fold((f32::MIN, f32::MIN), |a, b| {
            assert!(b.0 < b.1, "a part needed is not nearer first");
            (a.0.max(b.0), a.1.max(b.1))
        });
        let unneeded = Key::Far(0, 0);
        assert!(!needed.contains(&unneeded));
        let (round, near) = (ball(0.0, RING), ball(5.0, 1.0));
        let (round, near) = (
            rank(unneeded, round.0, round.1),
            rank(unneeded, near.0, near.1),
        );
        assert!(
            near_need < far_need && far_need < round && round < near,
            "{near_need} {far_need} {round} {near}"
        );
    }

    /// The way into the road farm `farm` beside `way`: from `run_up` points
    /// back along the road to where it is nearest the yard's gate, in at the
    /// gate, over the yard and in at the house's door. With the farmhouse's
    /// stand and its door. None when the farm has no house or no way in.
    fn into_farm(
        country: &Country,
        way: &[Vec2],
        farm: &crate::land::Site,
        run_up: usize,
    ) -> Option<(Stand, Door, Vec<Vec2>)> {
        let plan = country.plan(tile_of(farm.at));
        let house = *plan.stands.iter().find(|s| {
            s.kind == kinds::Kind::Farmhouse && s.of == Place::Farm && s.holds(farm.at, 30.0)
        })?;
        let (level, built) = stood(country, &house);
        let built = built.placed(house.place(level));
        let k = way
            .iter()
            .position(|p| p.distance(farm.at) < 40.0)
            .unwrap_or(0);
        // How far a way in stands from the road: the nearest is the
        // yard's gate, the farthest the house's door across the back.
        let off = |d: &&Door| {
            let o = Vec2::new(d.outside.x, d.outside.z);
            way.iter().map(|p| p.distance(o)).fold(f32::MAX, f32::min)
        };
        let by_off = |a: &&Door, b: &&Door| off(a).total_cmp(&off(b));
        let gate = *built.doors.iter().min_by(by_off)?;
        let door = *built.doors.iter().max_by(by_off)?;
        // 4 m out from a way in, straight before it.
        let before = |d: &Door| {
            let o = Vec2::new(d.outside.x, d.outside.z);
            o + (o - Vec2::new(d.inside.x, d.inside.z)).normalize_or_zero() * 4.0
        };
        let k = (k.saturating_sub(4)..k + 5)
            .filter(|&n| n < way.len())
            .min_by(|&a, &b| {
                let far = |n: usize| way.get(n).map_or(f32::MAX, |p| p.distance(before(&gate)));
                far(a).total_cmp(&far(b))
            })
            .unwrap_or(k);
        let mut walk_to: Vec<Vec2> = way
            .iter()
            .take(k + 1)
            .skip(k.saturating_sub(run_up))
            .copied()
            .collect();
        for d in [gate, door] {
            walk_to.extend([
                before(&d),
                Vec2::new(d.outside.x, d.outside.z),
                Vec2::new(d.inside.x, d.inside.z),
            ]);
        }
        Some((house, door, walk_to))
    }

    /// The road farms of a world: those beside its road between two towns
    /// ([`road_way`]) more than 40 points along it, and that road's way.
    fn road_farms(country: &Country) -> (Vec<crate::land::Site>, Vec<Vec2>) {
        let Some((road, way)) = road_way(country, false) else {
            return (Vec::new(), Vec::new());
        };
        let farms = road
            .sites
            .iter()
            .filter(|s| {
                s.place == Place::Farm
                    && way
                        .iter()
                        .position(|p| p.distance(s.at) < 40.0)
                        .is_some_and(|k| k > 40)
            })
            .copied()
            .collect();
        (farms, way)
    }

    /// A building's inside is there well before a walker can reach its
    /// door: running along a road from some hundreds of metres off to a
    /// farm beside it, in at its gate and at its house's door, with every
    /// part up to two seconds late, the walker is never held, the inside
    /// has been there for five seconds and more when they stand in the
    /// door, and what they stand on indoors is the building's floor. The
    /// first farm on the road of world `seed` (the town buildings' doors
    /// are [`runs_into_a_city`]'s); false where that road has no farm.
    fn runs_at_a_farms_door(seed: u32) -> Result<bool, String> {
        let country = Arc::new(Country::new(seed));
        let (farms, way) = road_farms(&country);
        let Some((house, door, walk_to)) = farms
            .first()
            .and_then(|farm| into_farm(&country, &way, farm, 40))
        else {
            return Ok(false);
        };
        let centre = cell_of(house.centre());
        let key = Key::Inside(centre.0, centre.1);
        let hands = &mut Hands::new(u64::from(seed), 2 * RATE as usize).without_the_far_land();
        let walked = walk_watching(&country, &walk_to, hands, Some(key))
            .map_err(|e| format!("{e} (into the farmstead at {:?})", house.corner))?;
        assert_eq!(walked.held, 0, "seed {seed}: held on the way to a door");
        assert!(
            walked.watched >= 5 * RATE as usize,
            "seed {seed}: the inside came {} steps before the walker",
            walked.watched
        );
        let at = walked.trail.last().copied().unwrap_or_default();
        assert!(
            (at.y - door.inside.y).abs() < 0.1,
            "seed {seed}: in the farmstead the walker stands at {at}, its floor is at {}",
            door.inside.y
        );
        Ok(true)
    }

    /// [`runs_at_a_farms_door`] in world 3.
    #[test]
    fn a_walker_running_at_a_door_finds_the_inside_there() -> Result<(), String> {
        assert!(runs_at_a_farms_door(3)?, "no farm on the road");
        Ok(())
    }

    /// The city the walker starts before, or in a world with none in the
    /// three rings of tiles round its middle (where the walker starts in a
    /// town), the city nearest the middle further out, six rings at most.
    pub(crate) fn nearest_city(land: &crate::land::Land) -> Option<crate::land::Site> {
        (0..=6i32).find_map(|r| {
            (-r..=r)
                .flat_map(|j| (-r..=r).map(move |i| (i, j)))
                .filter(|&(i, j)| i.abs().max(j.abs()) == r)
                .filter_map(|t| land.town(t))
                .filter(|s| s.place == Place::City)
                .min_by(|a, b| a.at.length().total_cmp(&b.at.length()))
        })
    }

    /// Each door of the city's buildings near a road into `city` (a road
    /// of its tile), with the road's point nearest it `run_least` metres and more
    /// along the road from 400 m outside the city's pad, and a clear way
    /// from that point to before the door: the road's points up to that
    /// point, the stand and the door, placed.
    fn road_doors(
        country: &Country,
        city: &crate::land::Site,
        run_least: f32,
    ) -> Vec<(Vec<Vec2>, Stand, Door)> {
        let land = &country.land;
        let tile = tile_of(city.at);
        let all: Vec<Stand> = (-8..=8)
            .flat_map(|dj| (-8..=8).map(move |di| (di, dj)))
            .flat_map(|(di, dj)| {
                let c = cell_of(city.at);
                country.stands_in(c.0 + di, c.1 + dj)
            })
            .collect();
        let mut doors = Vec::new();
        for road in land.works(tile).roads().iter().filter(|r| !r.lane) {
            let mut pts = road.pts.clone();
            if pts.first().is_some_and(|p| p.distance(city.at) < 30.0) {
                pts.reverse();
            }
            if pts.last().is_none_or(|p| p.distance(city.at) > 30.0) {
                continue;
            }
            // (From 400 m outside the city's pad, in.)
            let Some(first) = pts
                .iter()
                .position(|p| p.distance(city.at) < city.radius() + 400.0)
            else {
                continue;
            };
            let pts: Vec<Vec2> = pts.into_iter().skip(first).collect();
            for s in all.iter().filter(|s| s.of == Place::City) {
                if s.bounds().grown(30.0).distance(city.at) > city.radius()
                    || pts.iter().all(|p| s.bounds().distance(*p) > 30.0)
                {
                    continue;
                }
                let (level, built) = stood(country, s);
                let built = built.placed(s.place(level));
                if built.inside.stone.indices.is_empty() {
                    continue;
                }
                for door in &built.doors {
                    let o = Vec2::new(door.outside.x, door.outside.z);
                    let out = (o - Vec2::new(door.inside.x, door.inside.z)).normalize_or_zero();
                    let before = o + out * 2.0;
                    let Some(k) = (0..pts.len()).min_by(|&a, &b| {
                        let far = |n: usize| pts.get(n).map_or(f32::MAX, |p| p.distance(before));
                        far(a).total_cmp(&far(b))
                    }) else {
                        continue;
                    };
                    let Some(&on) = pts.get(k) else { continue };
                    let run: f32 = pts
                        .iter()
                        .take(k)
                        .zip(pts.iter().skip(1))
                        .map(|(a, b)| a.distance(*b))
                        .sum();
                    let clear = |a: Vec2, b: Vec2| {
                        let n = (a.distance(b) / 0.5).ceil().max(1.0) as usize;
                        (0..=n).all(|m| {
                            let p = a.lerp(b, m as f32 / n as f32);
                            all.iter().all(|t| !t.holds(p, 0.6))
                        })
                    };
                    if on.distance(before) < 25.0 && run > run_least && clear(on, before) {
                        doors.push((
                            pts.iter().take(k + 1).copied().collect::<Vec<_>>(),
                            *s,
                            *door,
                        ));
                    }
                }
            }
        }
        doors
    }

    /// The same as [`runs_at_a_farms_door`] in the first city of world
    /// `seed`, for buildings of the town of any kind (a church's or a
    /// hall's inside is the largest there is): running in along a road
    /// into the city from some hundreds of metres off, to a door near it
    /// and in, with every part up to two seconds late, at `doors` doors:
    /// never held, the inside there five seconds and more before the
    /// walker, and its floor under them. The kinds walked into.
    fn runs_into_a_city(seed: u32, doors: usize) -> Result<Vec<&'static str>, String> {
        let mut kinds: Vec<&str> = Vec::new();
        let country = Arc::new(Country::new(seed));
        let city = nearest_city(&country.land).ok_or(format!("seed {seed}: no city"))?;
        let mut found = road_doors(&country, &city, 250.0);
        let mut rng = Rng::new(u64::from(seed) ^ 0xd002);
        while kinds.len() < doors && !found.is_empty() {
            let (mut way, s, door) = found.swap_remove(rng.below(found.len()));
            let o = Vec2::new(door.outside.x, door.outside.z);
            let out = (o - Vec2::new(door.inside.x, door.inside.z)).normalize_or_zero();
            way.extend([o + out * 2.0, o, Vec2::new(door.inside.x, door.inside.z)]);
            let centre = cell_of(s.centre());
            let key = Key::Inside(centre.0, centre.1);
            let hands = &mut Hands::new(u64::from(seed), 2 * RATE as usize).without_the_far_land();
            let walked = walk_watching(&country, &way, hands, Some(key))
                .map_err(|e| format!("{e} (into the {} at {:?})", s.kind.name(), s.corner))?;
            assert_eq!(walked.held, 0, "seed {seed}: held on the way to a door");
            assert!(
                walked.watched >= 5 * RATE as usize,
                "seed {seed}: the inside of the {} came {} steps before the walker",
                s.kind.name(),
                walked.watched
            );
            let at = walked.trail.last().copied().unwrap_or_default();
            assert!(
                (at.y - door.inside.y).abs() < 0.1,
                "seed {seed}: in the {} the walker stands at {at}, its floor is at {}",
                s.kind.name(),
                door.inside.y
            );
            assert!(walked.there);
            kinds.push(s.kind.name());
        }
        assert_eq!(
            kinds.len(),
            doors,
            "seed {seed}: {} doors of the city walked into",
            kinds.len()
        );
        println!("seed {seed}: walked into: {kinds:?}");
        Ok(kinds)
    }

    /// [`runs_into_a_city`]: a door of the first city of world 1.
    #[test]
    fn a_walker_running_into_a_city_finds_the_inside_there() -> Result<(), String> {
        runs_into_a_city(1, 1).map(|_| ())
    }

    /// Round the start of world `seed` (its tile and those within `ring`
    /// of it), what is wrong of two things. No tree stands where a walker
    /// goes: its crown starts at walking height (from 1.65 m over its
    /// ground), so neither its trunk nor its crown reaches over a lot (its
    /// pad), over the steps the world builds before a door, or over a
    /// road, a lane or a pad of the land. And every flight of steps
    /// before a door ends on the land: none runs on to [`FLIGHT_MOST`]
    /// steps (along a hillside that falls across it), of every door of
    /// every lot.
    fn trees_and_flights(seed: u32, ring: i32) -> Vec<String> {
        use crate::land::Surface;
        // (A crown reaches 3.25 m at most: a lot is looked at from every
        // cell within this of it.)
        const CROWN: f32 = 8.0;
        let country = Country::new(seed);
        let land = &country.land;
        let start = country.start().0;
        let (ti, tj) = tile_of(Vec2::new(start.x, start.z));
        let mut wrong: Vec<String> = Vec::new();
        // Every lot of the tiles, with its steps on the map, and for each
        // cell the lots a tree in it could reach.
        let mut lots: Vec<(Stand, Vec<[Vec2; 4]>)> = Vec::new();
        let mut by_cell: std::collections::BTreeMap<(i32, i32), Vec<usize>> = Default::default();
        for dj in -ring..=ring {
            for di in -ring..=ring {
                for s in country.plan((ti + di, tj + dj)).stands.iter().copied() {
                    let level = crate::country::level_of(land, &s);
                    let built = kinds::build(s.kind, &s.lot);
                    let ground = |p: Vec2| {
                        let w = s.at(p.x, p.y);
                        land.height(w.x, w.y) - level
                    };
                    let mut steps: Vec<[Vec2; 4]> = Vec::new();
                    for d in kinds::doors_off_lot(&built, s.lot.size) {
                        let flight = door_steps(&d, s.lot.size, ground);
                        if flight.len() >= FLIGHT_MOST {
                            wrong.push(format!(
                                "world {seed}: the {} at {} has a flight of {} steps",
                                s.kind.name(),
                                s.centre(),
                                flight.len()
                            ));
                        }
                        steps.extend(
                            flight
                                .into_iter()
                                .map(|(b, _, _)| b.map(|p| s.at(p.x, p.y))),
                        );
                    }
                    let mut r = s.bounds();
                    for p in steps.iter().flatten() {
                        r = Rect {
                            lo: r.lo.min(*p),
                            hi: r.hi.max(*p),
                        };
                    }
                    let r = r.grown(CROWN);
                    let (lo, hi) = (cell_of(r.lo), cell_of(r.hi));
                    for cj in lo.1..=hi.1 {
                        for ci in lo.0..=hi.0 {
                            by_cell.entry((ci, cj)).or_default().push(lots.len());
                        }
                    }
                    lots.push((s, steps));
                }
            }
        }
        for &(i, j) in by_cell.keys() {
            let near = lots_about(&country, i, j, crate::wilds::MARGIN);
            let steps = steps_about(&country, i, j, crate::wilds::MARGIN);
            for t in crate::wilds::trees::standing(land, i, j, &near, &steps) {
                let (p, r) = (t.at, t.reach());
                if r > CROWN {
                    wrong.push(format!("world {seed}: a tree at {p} reaches {r} m"));
                }
                let about = by_cell.get(&cell_of(p)).map_or(&[][..], Vec::as_slice);
                for (s, steps) in about.iter().filter_map(|&n| lots.get(n)) {
                    if s.holds(p, r) {
                        wrong.push(format!(
                            "world {seed}: a tree at {p} reaches over the {} lot at {}",
                            s.kind.name(),
                            s.centre()
                        ));
                    }
                    let on = steps.iter().any(|st| {
                        ::world::plane::inside(p, st)
                            || (0..4).any(|k| {
                                let (a, b) = (st.get(k).copied(), st.get((k + 1) % 4).copied());
                                matches!((a, b), (Some(a), Some(b)) if ::world::plane::near(p, a, b).0 < r)
                            })
                    });
                    if on {
                        wrong.push(format!(
                            "world {seed}: a tree at {p} reaches over the steps of the {} at {}",
                            s.kind.name(),
                            s.centre()
                        ));
                    }
                }
                // (Its crown looked at more finely than it is planted by.)
                let ring = |n: usize, at: f32| {
                    (0..n).map(move |k| {
                        p + Vec2::from_angle(k as f32 * std::f32::consts::TAU / n as f32) * r * at
                    })
                };
                let way = std::iter::once(p)
                    .chain(ring(8, 1.0 / 3.0))
                    .chain(ring(16, 2.0 / 3.0))
                    .chain(ring(32, 1.0))
                    .find(|q| {
                        matches!(
                            land.sample(*q, None).surface,
                            Surface::Road | Surface::Lane | Surface::Pad(_)
                        )
                    });
                if let Some(q) = way {
                    wrong.push(format!(
                        "world {seed}: a tree at {p} reaches over a way at {q}"
                    ));
                }
            }
        }
        println!(
            "world {seed}: {} lots, {} cells, {} trees where a walker goes or flights that run on",
            lots.len(),
            by_cell.len(),
            wrong.len()
        );
        for w in wrong.iter().take(40) {
            println!("  {w}");
        }
        wrong
    }

    /// [`trees_and_flights`] in the tile where world 4 starts.
    #[test]
    fn no_tree_stands_where_a_walker_goes_and_every_flight_of_steps_ends() {
        let wrong = trees_and_flights(4, 0);
        assert!(wrong.is_empty(), "{} wrong (above)", wrong.len());
    }

    /// A door standing well over the ground before it (a church on a
    /// slope, its floor at its lot's highest ground) is reached up its
    /// steps: in the city of world `seed` where the walk starts (a city
    /// on a slope), from the road some tens of metres before a door of
    /// the city by a road that stands 1 m and more over the ground 2 m
    /// before it, to its floor: the `most` highest such doors; and the
    /// highest stands 2 m and more up, so the steps are tried.
    fn walks_into_high_doors(seed: u32, most: usize) -> Result<(), String> {
        // (The way, the stand, the door, how far up it stands.)
        let mut walks: Vec<(Vec<Vec2>, Stand, Door, f32)> = Vec::new();
        let country = Arc::new(Country::new(seed));
        let land = &country.land;
        let city = crate::country::home(land)
            .filter(|s| s.place == Place::City)
            .ok_or(format!("seed {seed}: no city to start in"))?;
        for (road, s, door) in road_doors(&country, &city, 0.0) {
            let o = Vec2::new(door.outside.x, door.outside.z);
            let inside = Vec2::new(door.inside.x, door.inside.z);
            let before = o + (o - inside).normalize_or_zero() * 2.0;
            let rise = door.outside.y - land.height(before.x, before.y);
            let seen = walks
                .iter()
                .any(|w| Vec2::new(w.2.outside.x, w.2.outside.z).distance(o) < 0.1);
            if rise < 1.0 || seen {
                continue;
            }
            // (The road's last 60 m up to its point nearest the door.)
            let mut way: Vec<Vec2> = Vec::new();
            let mut run = 0.0;
            for (k, p) in road.iter().rev().enumerate() {
                if let Some(q) = way.last() {
                    run += q.distance(*p);
                }
                if k > 0 && run > 60.0 {
                    break;
                }
                way.push(*p);
            }
            way.reverse();
            way.extend([before, o, inside]);
            walks.push((way, s, door, rise));
        }
        walks.sort_by(|a, b| b.3.total_cmp(&a.3));
        walks.truncate(most);
        let highest = walks.first().map_or(0.0, |w| w.3);
        assert!(
            highest >= 2.0,
            "seed {seed}: no door 2 m up (the highest {highest:.2} m)"
        );
        let mut missed = Vec::new();
        for (way, s, door, rise) in &walks {
            let centre = cell_of(s.centre());
            let hands = &mut Hands::new(u64::from(seed), 0).near();
            let o = Vec2::new(door.outside.x, door.outside.z);
            let name = s.kind.name();
            let watch = Some(Key::Inside(centre.0, centre.1));
            match walk_watching(&country, way, hands, watch) {
                Ok(w) => {
                    let at = w.trail.last().copied().unwrap_or_default();
                    if (at.y - door.inside.y).abs() >= 0.1 {
                        missed.push(format!(
                            "seed {seed}: the {name}'s door at {o:.1}, {rise:.2} m up: at {at:.2}, its floor at {:.2}",
                            door.inside.y
                        ));
                    }
                }
                Err(e) => missed.push(format!("the {name}'s door at {o:.1}, {rise:.2} m up: {e}")),
            }
        }
        println!(
            "seed {seed}: {} doors 1 m and more up walked to",
            walks.len()
        );
        assert!(
            missed.is_empty(),
            "doors not reached:\n{}",
            missed.join("\n")
        );
        Ok(())
    }

    /// [`walks_into_high_doors`]: the highest door of world 2's city,
    /// which stands on a slope.
    #[test]
    fn a_door_high_over_its_ground_is_walked_into() -> Result<(), String> {
        walks_into_high_doors(2, 1)
    }

    /// The stands of the tile where `country` starts and the first
    /// `beside` of the four beside it, a few of each kind of place
    /// (`each`), the same every time.
    fn sample(country: &Country, each: usize, beside: usize) -> Vec<Stand> {
        let at = country.start().0;
        let t = tile_of(Vec2::new(at.x, at.z));
        let mut out: Vec<Stand> = Vec::new();
        let mut counts: HashMap<Place, usize> = HashMap::new();
        let tiles = [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)];
        for (di, dj) in tiles.into_iter().take(1 + beside) {
            let plan = country.plan((t.0 + di, t.1 + dj));
            let mut rng = Rng::new(u64::from(country.seed) ^ 0x5a3);
            let mut all: Vec<&Stand> = plan.stands.iter().collect();
            // (Shuffled, so a town's sample is from all over it.)
            for k in (1..all.len()).rev() {
                all.swap(k, rng.below(k + 1));
            }
            for s in all {
                let n = counts.entry(s.of).or_default();
                if *n < each {
                    *n += 1;
                    out.push(*s);
                }
            }
        }
        out
    }

    /// Every door of a sample of buildings of world `seed`, in towns,
    /// villages and the country, is reached on foot: from a few metres out
    /// of it, up its steps if it has any, and in, to stand on its floor.
    /// (A door whose way out is onto another lot is not one to walk to;
    /// none may be left unreached otherwise.) A sample round the start
    /// ([`sample`]); how many doors were reached, by the place they are of.
    fn reaches_the_doors(
        seed: u32,
        each: usize,
        beside: usize,
    ) -> Result<HashMap<Place, usize>, String> {
        let mut by = HashMap::<Place, usize>::new();
        let country = &Country::new(seed);
        // What has been raised for the doors so far, all of it solid.
        let (mut solid, mut parts) = (Solid::default(), HashSet::<Key>::new());
        let stands = sample(country, each, beside);
        for s in &stands {
            let (level, built) = stood(country, s);
            let built = built.placed(s.place(level));
            for door in &built.doors {
                let out = Vec2::new(
                    door.outside.x - door.inside.x,
                    door.outside.z - door.inside.z,
                )
                .normalize_or_zero();
                let o = Vec2::new(door.outside.x, door.outside.z);
                let mut others: Vec<Stand> = Vec::new();
                let c = cell_of(o);
                for dj in -2..=2 {
                    for di in -2..=2 {
                        others.extend(country.stands_in(c.0 + di, c.1 + dj));
                    }
                }
                // From where the way out of the door is clear of every
                // other lot (its own yard is its way in).
                let Some(from) = (4..=24).map(|m| o + out * m as f32 * 0.5).find(|p| {
                    others
                        .iter()
                        .all(|t| t.corner == s.corner || !t.holds(*p, 0.4))
                }) else {
                    continue;
                };
                if others
                    .iter()
                    .any(|t| t.holds(o + out * 0.6, -0.2) && t.corner != s.corner)
                {
                    continue;
                }
                for dj in -1..=1 {
                    for di in -1..=1 {
                        for key in [
                            Key::Cell(c.0 + di, c.1 + dj),
                            Key::Inside(c.0 + di, c.1 + dj),
                        ] {
                            if parts.insert(key) {
                                solid.add(key.id(), raise(country, key).solid);
                            }
                        }
                    }
                }
                let top = level + 2.0;
                let y = crate::solid::ground(&solid, from.x, from.y, top, -1e4).ok_or(format!(
                    "seed {seed}: no ground at {from} before a door of the {} (door out {} in {}, level {level:.2}, land {:.2}, water {:?}, any ground {:?})",
                    s.kind.name(),
                    door.outside,
                    door.inside,
                    country.land.height(from.x, from.y),
                    country.land.water(from),
                    crate::solid::ground(&solid, from.x, from.y, 1e4, -1e4)
                ))?;
                let mut w = Walker::new(Vec3::new(from.x, y + 0.05, from.y), 0.0);
                let way = [door.outside, door.inside];
                let went = crate::walk::tests::follow(&mut w, &solid, &way, false);
                let at = w.pos();
                // On the floor just inside (a bridge's deck rises, and
                // stepping stones are each their own height).
                assert!(
                    went.is_ok() && (crossing(s.kind) || (at.y - door.inside.y).abs() < 0.2),
                    "seed {seed}: the door of the {} of a {} at {:.1} is not reached from {from:.1}: {went:?}, at {at:.2}",
                    s.kind.name(),
                    s.of.name(),
                    door.outside
                );
                *by.entry(s.of).or_default() += 1;
            }
            // (The solid of far cells is let go now and then.)
            if parts.len() > 200 {
                parts.clear();
                solid = Solid::default();
            }
        }
        let mut said: Vec<_> = by.iter().map(|(p, n)| (p.name(), *n)).collect();
        said.sort_unstable();
        println!("seed {seed}: doors reached: {said:?}");
        Ok(by)
    }

    /// Doors of a city, of a village and of a farm are among those `by` counts.
    fn of_town_village_and_farm(by: &HashMap<Place, usize>) {
        for place in [Place::City, Place::Village, Place::Farm] {
            assert!(
                by.get(&place).is_some_and(|n| *n > 0),
                "no door of a {} was walked to",
                place.name()
            );
        }
    }

    /// [`reaches_the_doors`]: eight buildings of each kind of place in the
    /// tile where world 1 starts.
    #[test]
    fn every_door_of_a_sample_of_buildings_is_reached_on_foot() -> Result<(), String> {
        reaches_the_doors(1, 8, 0).map(|by| of_town_village_and_farm(&by))
    }

    /// A city has a wall, and every road out of it goes through it between
    /// two towers: walked on the drawn land from inside the wall to outside
    /// and back. The city nearest the middle ([`nearest_city`]) of world
    /// `seed` (a world with none is a fault); what stopped a walker.
    fn roads_through_the_wall(country: &Country) -> Result<Vec<String>, String> {
        let seed = country.seed;
        let land = &country.land;
        let city = nearest_city(land).ok_or(format!("seed {seed}: no city"))?;
        let tile = tile_of(city.at);
        let plan = country.plan(tile);
        let towers = plan
            .stands
            .iter()
            .filter(|s| s.kind == kinds::Kind::WallTower && s.of == Place::City)
            .count();
        let r = city.radius();
        let (mut walked, mut stopped) = (0, Vec::new());
        for road in land.works(tile).roads().iter().filter(|r| !r.lane) {
            let ends = [road.pts.first(), road.pts.last()];
            if !ends.iter().flatten().any(|p| p.distance(city.at) < 30.0) {
                continue;
            }
            // (Each point with the road's own level there: over the
            // water, its bridge's deck.)
            let mut way: Vec<(Vec2, f32)> = road
                .pts
                .iter()
                .copied()
                .zip(road.level.iter().copied())
                .filter(|(p, _)| (r - 45.0..r + 25.0).contains(&p.distance(city.at)))
                .collect();
            if way.first().is_some_and(|(p, _)| p.distance(city.at) > r) {
                way.reverse();
            }
            let mut cells = HashSet::new();
            for (p, _) in &way {
                let c = cell_of(*p);
                for dj in -1..=1 {
                    for di in -1..=1 {
                        cells.insert((c.0 + di, c.1 + dj));
                    }
                }
            }
            let mut solid = Solid::default();
            for (i, j) in cells {
                solid.add(Key::Cell(i, j).id(), raise(country, Key::Cell(i, j)).solid);
            }
            // (Over what is built: a gatehouse's floor and its steps,
            // a bridge's deck.)
            let path: Vec<Vec3> = way
                .iter()
                .map(|&(p, level)| {
                    let h = land.height(p.x, p.y);
                    Vec3::new(
                        p.x,
                        crate::solid::ground(&solid, p.x, p.y, h.max(level) + 3.0, h - 1.0)
                            .unwrap_or(h),
                        p.y,
                    )
                })
                .collect();
            // Out of the city, and back in (uphill, where the wall stands on its rise).
            for (way, path) in [
                ("out of", path.clone()),
                ("into", path.into_iter().rev().collect()),
            ] {
                let Some(&from) = path.first() else { continue };
                let mut w = Walker::new(from + Vec3::Y * 0.3, 0.0);
                let went = crate::walk::tests::follow(&mut w, &solid, &path, true);
                if went.is_err() {
                    stopped.push(format!(
                        "seed {seed}: {way} the city along a road from {from:.1}: {went:?}"
                    ));
                }
            }
            walked += 1;
        }
        println!("seed {seed}: {towers} towers in the wall, {walked} roads walked out through it");
        assert!(
            towers >= 8 && walked >= 1,
            "seed {seed}: {towers} towers, {walked} roads out"
        );
        Ok(stopped)
    }

    /// What is wrong of the wall of the city nearest the middle of world
    /// `seed`: its roads ([`roads_through_the_wall`]) and its walk
    /// ([`climbs_to_the_wall_walk`]: a way onto it and more).
    fn the_citys_wall(seed: u32) -> (usize, Vec<String>) {
        let country = &Country::new(seed);
        let mut wrong = match roads_through_the_wall(country) {
            Ok(stopped) => stopped,
            Err(e) => vec![e],
        };
        let ways = match climbs_to_the_wall_walk(country) {
            Ok((ways, stopped)) => {
                wrong.extend(stopped);
                ways
            }
            Err(e) => {
                wrong.push(e);
                0
            }
        };
        (ways, wrong)
    }

    /// [`the_citys_wall`] in world 4.
    #[test]
    fn every_road_out_of_a_city_goes_through_its_wall_and_its_walk_is_reached() {
        let (ways, wrong) = the_citys_wall(4);
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert!(ways >= 1, "no way onto the wall's walk");
    }

    /// From a gatehouse's stair door in its passage, up the stair, over
    /// its top and out onto the wall's walk on each side where the wall
    /// comes in: walked on what is built, round every gatehouse of the
    /// city nearest the middle ([`nearest_city`]) of world `seed` (a world
    /// with no city, or a city with no gatehouse, is a fault). How many
    /// ways onto the walk were walked, and what stopped a walker.
    fn climbs_to_the_wall_walk(country: &Country) -> Result<(usize, Vec<String>), String> {
        let seed = country.seed;
        let (mut walked, mut stopped) = (0, Vec::new());
        let city = nearest_city(&country.land).ok_or(format!("seed {seed}: no city"))?;
        let plan = country.plan(tile_of(city.at));
        let walls: Vec<&Stand> = plan
            .stands
            .iter()
            .filter(|s| s.kind == kinds::Kind::Wall)
            .collect();
        let gates: Vec<&Stand> = plan
            .stands
            .iter()
            .filter(|s| s.kind == kinds::Kind::Gatehouse && s.of == Place::City)
            .collect();
        if gates.is_empty() {
            return Err(format!(
                "seed {seed}: the city at {:.0} has no gatehouse",
                city.at
            ));
        }
        for g in gates {
            let (level, built) = stood(country, g);
            let place = g.place(level);
            let roof = built
                .rooms
                .iter()
                .find(|r| r.kind == RoomKind::Roof)
                .ok_or(format!("seed {seed}: a gatehouse with no top"))?;
            let (w, d, top) = (g.lot.size.x, g.lot.size.y, roof.lo.y);
            let mut solid = Solid::default();
            let c = cell_of(g.centre());
            for dj in -1..=1 {
                for di in -1..=1 {
                    for key in [
                        Key::Cell(c.0 + di, c.1 + dj),
                        Key::Inside(c.0 + di, c.1 + dj),
                    ] {
                        solid.add(key.id(), raise(country, key).solid);
                    }
                }
            }
            // (Along its top by the strip before the gate chamber, out
            // through the gap in the battlements on that side.)
            for (inside, out) in [(1.1, -1.8), (w - 1.1, w + 1.8)] {
                let Some(first) = walls.iter().find(|s| s.holds(g.at(out, d * 0.5), -0.3)) else {
                    continue;
                };
                // Onto the stretch coming in there, along it to the
                // corner of the wall's line at its far end, and on along
                // the next to its middle (there within a step of it: half
                // a metre off, the walk may be a stretch's step up or
                // down). (A stretch's lot reaches half its thickness past
                // the corner, under the joint, where at a sharp turn the
                // next one's outer battlements stand.)
                let half = first.lot.size.y * 0.5;
                let inset = half.min(first.lot.size.x * 0.5);
                let ends = [
                    first.at(inset, half),
                    first.at(first.lot.size.x - inset, half),
                ];
                let far = if ends[0].distance(g.centre()) > ends[1].distance(g.centre()) {
                    ends[0]
                } else {
                    ends[1]
                };
                let mut on = vec![g.at(out, d * 0.5), far];
                if let Some(next) = walls
                    .iter()
                    .find(|s| s.corner != first.corner && s.holds(far, 0.3))
                {
                    on.push(next.at(next.lot.size.x * 0.5, next.lot.size.y * 0.5));
                }
                let mut way: Vec<Vec3> = roof.way.iter().map(|p| place.point(*p)).collect();
                way.extend(
                    [Vec3::new(inside, top, 1.2), Vec3::new(inside, top, d * 0.5)]
                        .map(|p| place.point(p)),
                );
                let o = place.point(Vec3::new(out, top, d * 0.5));
                for p in on {
                    let y = crate::solid::ground(&solid, p.x, p.y, o.y + 2.0, o.y - 3.0).ok_or(format!(
                        "seed {seed}: no wall walk at {p:.1} by the gatehouse at {:.1} (its top at {:.2})",
                        g.centre(),
                        o.y
                    ))?;
                    way.push(Vec3::new(p.x, y, p.y));
                }
                let (Some(&from), Some(&to)) = (way.first(), way.last()) else {
                    continue;
                };
                let mut walker = Walker::new(from + Vec3::Y * 0.05, 0.0);
                let went = crate::walk::tests::follow(&mut walker, &solid, &way, false);
                let arrived = went.is_ok()
                    && Vec2::new(walker.pos().x - to.x, walker.pos().z - to.z).length() < 0.6
                    && (walker.pos().y - to.y).abs() < 0.5;
                if !arrived {
                    stopped.push(format!(
                            "seed {seed}: from the stair of the gatehouse at {:.1} along the wall's walk to {to:.2} (its top at {:.2}, {:?} on the way): {went:?}, at {:.2}",
                            g.centre(),
                            o.y,
                            way.iter()
                                .skip(roof.way.len())
                                .map(|p| p.y)
                                .collect::<Vec<_>>(),
                            walker.pos()
                    ));
                    continue;
                }
                walked += 1;
            }
        }
        Ok((walked, stopped))
    }

    /// Nothing floats or is buried where the land falls across a lot:
    /// over a sample of lots on sloping ground, the land is nowhere above
    /// the lot's floor, and wherever it is well below the floor at the
    /// lot's edge, the plinth stands there between the two. A sample round
    /// the start of world `seed` ([`sample`]) and every gatehouse of the
    /// start's tile; how many lots were looked at.
    fn stands_on_sloping_lots(seed: u32, each: usize, beside: usize) -> Result<usize, String> {
        let mut looked = 0;
        let country = &Country::new(seed);
        let land = &country.land;
        // (A cell is raised once, for all its lots looked at.)
        let mut cells: HashMap<(i32, i32), (Vec<Stood>, Solid)> = HashMap::new();
        let mut rng = Rng::new(u64::from(seed));
        // (And every gatehouse of the start's tile: on the road's level,
        // its towers cut into the ground beside the road.)
        let at = country.start().0;
        let mut lots = sample(country, each, beside);
        lots.extend(
            country
                .plan(tile_of(Vec2::new(at.x, at.z)))
                .stands
                .iter()
                .filter(|s| crate::town::gateway(s.kind))
                .copied(),
        );
        for s in lots {
            let (high, low) = ground_under(land, &s);
            let gate = crate::town::gateway(s.kind);
            // (A bridge or a ford stands on no plinth: it spans water on the road's level.)
            if crossing(s.kind) || (!gate && high - low < 0.5) {
                continue;
            }
            let c = cell_of(s.centre());
            let (stood, solid) = cells.entry(c).or_insert_with(|| {
                let raised = raise(country, Key::Cell(c.0, c.1));
                let mut solid = Solid::default();
                solid.add([0; 3], raised.solid);
                (raised.stood, solid)
            });
            let level = stood
                .iter()
                .find(|t| t.stand.corner == s.corner)
                .map(|t| t.level)
                .ok_or(format!(
                    "seed {seed}: the {} is not in its cell",
                    s.kind.name()
                ))?;
            let size = s.lot.size;
            // (A gatehouse's: its passage, with its stair's door, and the
            // ground before its ends, out to 2.5 m, where one walks in.)
            let gate_x = if s.kind == kinds::Kind::Postern {
                2.6..size.x - 2.6
            } else {
                5.6..size.x - 5.6
            };
            for _ in 0..40 {
                let (u, v) = if gate {
                    (
                        rng.range(gate_x.start, gate_x.end),
                        rng.range(-2.5, size.y + 2.5),
                    )
                } else {
                    (rng.range(0.0, size.x), rng.range(0.0, size.y))
                };
                let p = s.at(u, v);
                let h = land.height(p.x, p.y);
                // (A stretch of the wall beside a gate stands down into
                // the ground where its walk comes level with the gate's
                // top, as the gate's towers do beside the road: it is
                // stone all through, its floor neither seen nor stood on.)
                assert!(
                    h <= level + 1e-3 || s.kind == kinds::Kind::Wall,
                    "seed {seed}: the land is {:.2} over the floor of the {} at {p}",
                    h - level,
                    s.kind.name()
                );
            }
            for k in 0..40 {
                let t = k as f32 / 40.0 * 4.0;
                let (u, v) = match t as u32 {
                    0 => (size.x * t.fract(), -0.12),
                    1 => (size.x + 0.12, size.y * t.fract()),
                    2 => (size.x * t.fract(), size.y + 0.12),
                    _ => (-0.12, size.y * t.fract()),
                };
                let q = s.at(u, v);
                let h = land.height(q.x, q.y);
                if level - h < 0.6 {
                    continue;
                }
                let mid = Vec3::new(q.x, (level + h) * 0.5, q.y);
                assert!(
                    solid.push(mid, 0.2).is_some(),
                    "seed {seed}: the {} floats {:.2} over the land at {q} (nothing at {mid})",
                    s.kind.name(),
                    level - h
                );
            }
            looked += 1;
        }
        println!("seed {seed}: {looked} sloping lots looked at");
        Ok(looked)
    }

    /// [`stands_on_sloping_lots`]: eight lots of each kind of place where
    /// world 4 starts.
    #[test]
    fn nothing_floats_or_is_buried_on_sloping_lots() -> Result<(), String> {
        let looked = stands_on_sloping_lots(4, 8, 0)?;
        assert!(looked >= 3, "only {looked} sloping lots");
        Ok(())
    }

    /// The far land (coarse, unbuilt, a metre low) is never drawn where a
    /// cell of the land is drawn, so it shows through no cut in the
    /// ground, cellar or crypt there: with every cell and every block of
    /// the far land wanted round the walker there and drawn, before the
    /// first cathedral of world `seed` and (`cornered`) just inside a
    /// corner of a block of the far land (where the blocks beside it are
    /// wanted though the cells cover much of them), no triangle of the far
    /// land that is drawn lies in a cell that is drawn. (Only where the
    /// cells are is read: each is there with nothing in it.)
    fn far_land_keeps_out_of_the_cells(country: &Arc<Country>, cornered: bool) {
        let seed = country.seed;
        let start = country.start().0;
        let corner = (Vec2::new(start.x, start.z) / BLOCK).round() * BLOCK + 2.0;
        let at = if cornered {
            Vec3::new(corner.x, start.y, corner.y)
        } else {
            start
        };
        let mut world = World::alone_in(country);
        let mut far: Vec<(Key, Drawn)> = Vec::new();
        world.follow(at);
        let wanted: Vec<Key> = world.wants().collect();
        for key in wanted {
            match key {
                Key::Cell(i, j) => world.take(Raised {
                    key,
                    drawn: Drawn::default(),
                    solid: crate::solid::part(std::iter::empty()),
                    lights: Vec::new(),
                    rooms: Vec::new(),
                    stood: Vec::new(),
                    reach: cell_rect(i, j),
                    ms: 0.0,
                }),
                Key::Inside(..) => {}
                Key::Far(..) => {
                    let mut raised = raise(country, key);
                    far.push((key, std::mem::take(&mut raised.drawn)));
                    world.take(raised);
                }
            }
        }
        world.all_drawn();
        let cells: HashSet<(i32, i32)> = world
            .there
            .keys()
            .filter_map(|k| match k {
                Key::Cell(i, j) => Some((*i, *j)),
                _ => None,
            })
            .collect();
        let (mut drawn, mut wrong) = (0, Vec::new());
        for (key, d) in far.iter().filter(|(k, _)| world.there.contains_key(k)) {
            for p in d.stone.iter().filter(|p| shown(*key, p, &cells)) {
                let range = p.indices.start as usize..p.indices.end as usize;
                for tri in d.indices.get(range).unwrap_or(&[]).as_chunks::<3>().0 {
                    let corner = |i: u32| {
                        d.vertices
                            .get(i as usize)
                            .map_or(Vec3::ZERO, |v| Vec3::from(v.pos))
                    };
                    let mid = tri.iter().map(|&i| corner(i)).sum::<Vec3>() / 3.0;
                    drawn += 1;
                    if cells.contains(&cell_of(Vec2::new(mid.x, mid.z))) {
                        wrong.push(mid);
                    }
                }
            }
        }
        println!(
            "seed {seed} at {at:.0}: {} cells, {drawn} far triangles drawn, {} of them in a cell",
            cells.len(),
            wrong.len()
        );
        assert!(
            cells.len() > 100 && drawn > 10_000,
            "seed {seed} at {at}: {} cells, {drawn} far triangles",
            cells.len()
        );
        assert!(
            wrong.is_empty(),
            "seed {seed} at {at:.0}: {} triangles of the far land are drawn in cells of the land that are drawn, the first at {:.1}",
            wrong.len(),
            wrong.first().copied().unwrap_or_default()
        );
    }

    /// [`far_land_keeps_out_of_the_cells`] in world 4, before the
    /// cathedral and at a block's corner.
    #[test]
    fn the_far_land_is_never_drawn_where_the_near_land_is() {
        let country = Arc::new(Country::new(4));
        far_land_keeps_out_of_the_cells(&country, false);
        far_land_keeps_out_of_the_cells(&country, true);
    }

    /// A part's box is round what is in it: far from the middle of the
    /// world it does not reach back there, nor does any of its pieces' balls.
    #[test]
    fn a_part_far_from_the_middle_of_the_world_is_bounded_where_it_stands() {
        let country = Country::new(1);
        for key in [
            Key::Cell(20, -30),
            Key::Inside(20, -30),
            Key::Cell(-25, 18),
            Key::Far(3, -4),
        ] {
            let drawn = raise(&country, key).drawn;
            if drawn.indices.is_empty() {
                continue;
            }
            // (Lots whose middle is in the cell may reach out of it.)
            let r = match key {
                Key::Cell(i, j) | Key::Inside(i, j) => cell_rect(i, j).grown(REACH),
                Key::Far(i, j) => block_rect(i, j).grown(1.0),
            };
            let (lo, hi) = (drawn.lo, drawn.hi);
            assert!(
                r.contains(Vec2::new(lo.x, lo.z)) && r.contains(Vec2::new(hi.x, hi.z)),
                "{key:?} is bounded by {lo} and {hi}"
            );
            assert!(lo.y > -60.0 && hi.y < 400.0, "{key:?}: {lo} {hi}");
            for p in drawn.stone.iter().chain(&drawn.glass) {
                assert!(
                    p.radius < 60.0 && r.contains(Vec2::new(p.centre.x, p.centre.z)),
                    "{key:?}: a piece at {} of radius {}",
                    p.centre,
                    p.radius
                );
            }
        }
    }

    fn print(r: &Raised) -> u64 {
        let mut h = DefaultHasher::new();
        bytemuck::cast_slice::<Vertex, u8>(&r.drawn.vertices).hash(&mut h);
        r.drawn.indices.hash(&mut h);
        r.solid.triangles().len().hash(&mut h);
        r.lights.len().hash(&mut h);
        h.finish()
    }

    /// Parts unload and load again as the same thing: after a walk out
    /// and back the same parts are there, each raised the same; and a
    /// part raised twice, or after others, is the same part.
    #[test]
    fn what_is_left_behind_comes_back_the_same() {
        let mut world = World::alone(4);
        let home_at = world.start().unwrap_or_default().0;
        // (The far land's blocks are left out: how many there are at once
        // is `runs_the_road`'s to bound, and one is raised twice below.)
        let mut hands = Hands::new(9, 0).without_the_far_land();
        let mut there = |world: &mut World, x: f32| {
            let eye = home_at + Vec3::X * x;
            // (Twice: what comes may ask for more, the insides of lots reaching near.)
            for _ in 0..2 {
                let cells: Vec<(Key, Rect)> = world
                    .there
                    .iter()
                    .filter(|(k, _)| matches!(k, Key::Cell(..)))
                    .map(|(k, t)| (*k, t.reach))
                    .collect();
                world.follow(eye);
                // A cell that goes had gone from sight first: none of its
                // ground or its lots' is as near the eye as what stands
                // tall is still seen (scene.wgsl's `fog`).
                for (key, reach) in cells {
                    let far = reach.distance(Vec2::new(eye.x, eye.z));
                    assert!(
                        world.there.contains_key(&key) || far > TALL_GONE,
                        "{key:?} went with ground of its own {far} m from the eye"
                    );
                }
                hands.serve(world);
            }
            let mut prints: Vec<([i32; 3], u64)> = world
                .fresh
                .drain(..)
                .map(|(k, drawn)| {
                    let mut h = DefaultHasher::new();
                    bytemuck::cast_slice::<Vertex, u8>(&drawn.vertices).hash(&mut h);
                    (k.id(), h.finish())
                })
                .collect();
            prints.sort_unstable();
            let mut keys: Vec<[i32; 3]> = world.there.keys().map(|k| k.id()).collect();
            keys.sort_unstable();
            let far = world.there.keys().filter(|k| k.far()).count();
            (keys, prints, far)
        };
        let (home, prints, _) = there(&mut world, 0.0);
        assert!(home.len() > 100 && prints.len() == home.len());
        let (mut most, mut far) = (0, 0);
        // (Out past where a cell of home is kept: `NEAR` and `KEEP`.)
        for step in 1..=20 {
            let (keys, _, f) = there(&mut world, step as f32 * 48.0);
            most = most.max(keys.len() - f);
            far = far.max(f);
        }
        let (away, _, _) = there(&mut world, 960.0);
        let near = |k: &&[i32; 3]| k[0] != 4;
        assert!(
            away.iter().filter(near).all(|k| !home.contains(k)),
            "home was not left behind"
        );
        assert!(
            most < 230 && far <= 180,
            "{most} parts and {far} far at once"
        );
        // Straight home: everything there was dropped and is raised again.
        let (back, again, _) = there(&mut world, 0.0);
        // (Blocks of the far land between home and away may stay: they
        // are not dropped until further off than they are asked for.)
        let land = |keys: &[[i32; 3]]| -> Vec<[i32; 3]> {
            keys.iter().filter(|k| k[0] != 4).copied().collect()
        };
        assert_eq!(land(&home), land(&back));
        assert!(home.iter().all(|k| back.contains(k)));
        let kept: Vec<_> = prints
            .iter()
            .filter(|p| again.iter().any(|a| a.0 == p.0))
            .collect();
        let raised_again: Vec<_> = again
            .iter()
            .filter(|a| prints.iter().any(|p| p.0 == a.0))
            .collect();
        assert_eq!(kept, raised_again);
        let fresh = Country::new(4);
        let c = cell_of(Vec2::new(home_at.x, home_at.z));
        let _ = raise(&fresh, Key::Cell(c.0 + 30, c.1 + 30));
        for key in [
            Key::Cell(c.0, c.1),
            Key::Cell(c.0 + 2, c.1 - 1),
            Key::Inside(c.0 + 2, c.1),
            Key::Far(1, 1),
        ] {
            assert_eq!(
                print(&raise(&world.country, key)),
                print(&raise(&fresh, key))
            );
        }
    }

    /// The far hills are seen from the eye's own height: climbing 40 m in
    /// one cell (a tower's stair) lowers every ridge's tangent, by what
    /// 40 m is at its distance (`SKY_FROM` to 14 km off) and no more; a
    /// step or a stride's bob looks again at nothing; and coming down
    /// again gives back the line seen from below.
    #[test]
    fn the_skyline_follows_the_eye_up_a_tower() {
        let mut world = World::alone(3);
        let at = world.start().unwrap_or_default().0;
        world.follow(at);
        let low = world.skyline();
        assert!(
            low.iter()
                .all(|[t, _]| t.iter().take(3).all(|t| *t > land::NO_RIDGE * 0.1)),
            "a range is missing from the start"
        );
        world.follow(at + Vec3::Y * (CLIMB * 0.5));
        assert_eq!(world.skyline(), low, "a step up looked again");
        let cell = world.centre;
        world.follow(at + Vec3::Y * 40.0);
        assert_eq!(world.centre, cell, "the climb left its cell");
        let high = world.skyline();
        for ([low, _], [high, _]) in low.iter().zip(&high) {
            for (low, high) in low.iter().zip(high).take(3) {
                let fell = low - high;
                assert!(
                    (40.0 / 14_000.0 * 0.99..=40.0 / SKY_FROM * 1.01).contains(&fell),
                    "a ridge at {low} from below is at {high} from 40 m up"
                );
            }
        }
        world.follow(at);
        assert_eq!(world.skyline(), low, "the way down did not look again");
    }

    /// With real workers the country round the start comes whole, and the
    /// cell under the walker comes among the first.
    #[test]
    fn the_workers_raise_the_town_round_the_walker() {
        let mut world = World::new(2, Start::default());
        // (Where the walker starts comes from a thread of its own.)
        let asked = web_time::Instant::now();
        let at = loop {
            if let Some((at, _, _)) = world.started() {
                break at;
            }
            assert!(asked.elapsed().as_secs() < 120, "no start in two minutes");
            std::thread::sleep(std::time::Duration::from_millis(2));
        };
        // (However busy the machine: the workers are only given up on
        // when no part has come for two minutes.)
        let mut last = (web_time::Instant::now(), 0);
        let mut first = None;
        loop {
            world.follow(at);
            if first.is_none() {
                first = world.fresh.first().map(|(k, _)| *k);
            }
            world.fresh.clear();
            world.all_drawn();
            if world.ready(at) && world.counts().1 == 0 {
                break;
            }
            if world.raised > last.1 {
                last = (web_time::Instant::now(), world.raised);
            }
            assert!(
                last.0.elapsed().as_secs() < 120,
                "the town never came: no part for two minutes after {} of them",
                last.1
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let under = cell_of(Vec2::new(at.x, at.z));
        assert!(
            matches!(first, Some(Key::Cell(i, j)) if (i - under.0).abs() <= 1 && (j - under.1).abs() <= 1),
            "{first:?} came first"
        );
        assert!(crate::solid::ground(&world.solid, at.x, at.z, at.y + 1.0, at.y - 1.0).is_some());
        assert!(world.there.len() > 100 && world.triangles() > 100_000);
        assert!(world.lights().count() > 20 && world.top() > at.y + 60.0);
    }

    /// A part whose raising fails (panics) never holds the walker: the
    /// parts round them come, and the walker may step, the failed one left
    /// out. Found in W3: the worker raising it died with it still marked
    /// raising, so it was never asked for again and the walker waited for
    /// it for good.
    #[test]
    fn a_part_that_cannot_be_raised_never_holds_the_walker() {
        let mut world = World::empty(2);
        let (at, _) = world.country.start();
        let under = cell_of(Vec2::new(at.x, at.z));
        // The cell under the walker cannot be raised.
        static BROKEN: std::sync::OnceLock<Key> = std::sync::OnceLock::new();
        BROKEN.get_or_init(|| Key::Cell(under.0, under.1));
        fn broken(country: &Country, key: Key) -> Raised {
            assert!(BROKEN.get() != Some(&key), "{key:?} cannot be raised");
            raise(country, key)
        }
        world.crew = Some(Crew::with(&world.country, broken));
        let mut last = (web_time::Instant::now(), 0);
        loop {
            world.follow(at);
            world.fresh.clear();
            world.all_drawn();
            if world.ready(at) {
                break;
            }
            if world.raised > last.1 {
                last = (web_time::Instant::now(), world.raised);
            }
            assert!(
                last.0.elapsed().as_secs() < 60,
                "the walker at {under:?} waited a minute with no part coming, after {} of them",
                last.1
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}
