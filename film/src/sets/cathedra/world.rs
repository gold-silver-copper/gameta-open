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

use crate::sets::cathedra::country::{Country, Stand, crossing, level_of};
use crate::sets::cathedra::geom::{Builder, Light, Mesh, Vertex, mat};
use crate::sets::cathedra::kinds::{self, Room, RoomKind};
use crate::sets::cathedra::land::{self, Place};
use crate::sets::cathedra::solid::{Part, Solid};
use crate::sets::cathedra::town::Rect;
use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// A cell's side, metres (the land's).
pub const CELL: f32 = land::CELL;
/// Cells whose middle is this near the walker's cell are there. (The
/// haze ends the picture of what is low by 370 m.)
const NEAR: f32 = 384.0;
/// What is there stays until it is this much further off than it was asked for at
/// (a cell's side: so stepping to and fro over a cell's edge drops nothing).
const KEEP: f32 = 64.0;
/// The insides of the buildings of cells whose middle is this near the
/// middle of the walker's cell are there: the five by five cells round
/// it, so those of the nine cells round the walker's next cell are asked
/// for a whole cell (nine seconds at a run) before they are needed.
const INSIDES: f32 = 185.0;
/// An inside stays until it is this much further off than it was asked for at.
const KEEP_INSIDE: f32 = 20.0;
/// The furthest any lot reaches from its cell (a cathedral's: its
/// corners are 107 m from its middle).
const REACH: f32 = 112.0;
/// The far land: blocks of this side, squares of this, out to `RING`
/// from the walker's cell, those wholly within `NEAR` left to the cells.
const BLOCK: f32 = 256.0;
const BLOCK_STEP: f32 = 16.0;
const RING: f32 = 1536.0;
/// A drawn piece's side.
const PIECE: f32 = 24.0;
/// How high an eye stands over the feet.
pub const EYE: f32 = 1.64;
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

/// A run of triangles drawn together, and the ball round them.
pub struct Piece {
    pub indices: std::ops::Range<u32>,
    pub base: i32,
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
    /// (Read by the tests: the music's, the probes'.)
    #[cfg_attr(not(test), allow(dead_code))]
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
    cut.sort_by_key(|(cell, _)| *cell);
    cut.into_iter()
        .map(|(_, mesh)| {
            let (lo, hi) = mesh.vertices.iter().fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(lo, hi), v| (lo.min(v.pos.into()), hi.max(v.pos.into())),
            );
            drawn.lo = drawn.lo.min(lo);
            drawn.hi = drawn.hi.max(hi);
            let first = drawn.indices.len() as u32;
            let base = drawn.vertices.len() as i32;
            drawn.indices.extend(&mesh.indices);
            drawn.vertices.extend(&mesh.vertices);
            Piece {
                indices: first..drawn.indices.len() as u32,
                base,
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
    for door in &built.doors {
        let steps = door_steps(door, size, |p| ground(s.at(p.x, p.y)));
        for (base, low, top) in steps {
            let base = base.map(|p| Vec3::new(p.x, low, p.y));
            b.prism(&base, Vec3::Y * (top - low));
        }
    }
    b
}

/// The steps from a door that stands over the land beside it down to the
/// land, in its lot's frame (`size`; its floor at y = 0, `ground(p)` the
/// land's height at `p` from the floor): each a footprint, its foot and its
/// top. They start where the door's way leaves the lot, with a landing
/// first where the door stands out past the lot's edge (a gate tower, a
/// porch, a house's door 1 m out), and go on a step at a time while the
/// land under the next stands 0.25 m or more below. The world builds them;
/// a town places its lots by them.
pub(crate) fn door_steps(
    door: &kinds::Door,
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
    let mut guard = 0;
    while within(e) && guard < 400 {
        e += d * 0.1;
        guard += 1;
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
    while flight < 200 {
        // The land under this step, highest and lowest: done when the
        // walker steps from the land up to the last step taken.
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
        if top - low < 0.25 {
            break;
        }
        let step = (top - RISE).max(under);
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
    (level_of(&country.land, s), kinds::build_in(country.war, s.kind, &s.lot))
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

/// Raises the part `key` of the country. Pure: the same country and key
/// give the same part, on any thread, whatever was raised before.
pub fn raise(country: &Country, key: Key) -> Raised {
    let started = std::time::Instant::now();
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
            let mut near: Vec<Stand> = Vec::new();
            for dj in -2..=2 {
                for di in -2..=2 {
                    near.extend(country.stands_in(i + di, j + dj));
                }
            }
            let r = cell_rect(i, j).grown(4.0);
            near.retain(|s| s.bounds().overlaps(&r));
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
            let (trunks, crowns) = crate::sets::cathedra::country::trees(land, i, j, &near);
            append(&mut stone, &trunks);
            append(&mut trim, &crowns);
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
    let solid = crate::sets::cathedra::solid::part(stone.triangles().chain(glass.triangles()));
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

/// What the workers share: the parts asked for and not yet begun (the
/// nearest last), those being raised, and whether to stop.
#[derive(Default)]
struct Jobs {
    queue: Vec<Key>,
    raising: HashSet<Key>,
    quit: bool,
}

/// The worker threads.
struct Crew {
    jobs: Arc<(Mutex<Jobs>, Condvar)>,
    done: Receiver<Raised>,
}

fn locked(jobs: &Mutex<Jobs>) -> MutexGuard<'_, Jobs> {
    jobs.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Crew {
    fn new(country: &Arc<Country>) -> Crew {
        let jobs = Arc::new((Mutex::new(Jobs::default()), Condvar::new()));
        let (tx, done) = channel();
        // Not every core: the frame and the sound want theirs.
        let n = std::thread::available_parallelism()
            .map_or(2, |n| n.get().saturating_sub(2))
            .clamp(1, 4);
        for k in 0..n {
            let (jobs, tx, country) = (jobs.clone(), tx.clone(), country.clone());
            let work = move || {
                loop {
                    let key = {
                        let mut j = locked(&jobs.0);
                        loop {
                            if j.quit {
                                return;
                            }
                            if let Some(key) = j.queue.pop() {
                                j.raising.insert(key);
                                break key;
                            }
                            j = jobs.1.wait(j).unwrap_or_else(PoisonError::into_inner);
                        }
                    };
                    if tx.send(raise(&country, key)).is_err() {
                        return;
                    }
                }
            };
            if let Err(e) = std::thread::Builder::new()
                .name(format!("cathedra world {k}"))
                .spawn(work)
            {
                eprintln!("cathedra: no worker thread: {e}");
            }
        }
        Crew { jobs, done }
    }

    /// What to raise from now on, nearest first, in place of what was asked before.
    fn ask(&self, wanted: impl DoubleEndedIterator<Item = Key>) {
        let mut j = locked(&self.jobs.0);
        let Jobs { queue, raising, .. } = &mut *j;
        queue.clear();
        queue.extend(wanted.rev().filter(|k| !raising.contains(k)));
        drop(j);
        self.jobs.1.notify_all();
    }

    fn next(&self) -> Option<Raised> {
        let raised = self.done.try_recv().ok()?;
        locked(&self.jobs.0).raising.remove(&raised.key);
        Some(raised)
    }

    /// How many parts are asked for and not yet handed over.
    fn waiting(&self) -> usize {
        let j = locked(&self.jobs.0);
        j.queue.len() + j.raising.len()
    }
}

impl Drop for Crew {
    fn drop(&mut self) {
        locked(&self.jobs.0).quit = true;
        self.jobs.1.notify_all();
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
    start: Option<(Vec3, f32)>,
    starting: Option<Receiver<(Vec3, f32)>>,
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
    /// The far hills seen from the walker's cell (`render::SKYLINE` directions).
    skyline: [f32; crate::sets::cathedra::render::SKYLINE],
}

impl World {
    /// The country of `seed`, with nothing of it there yet; workers raise
    /// what `follow` asks for.
    /// Nothing is worked out on the calling thread (the frame's): where
    /// the walker starts comes later, from a thread of its own ([`World::start`]).
    pub fn new(seed: u32) -> World {
        World::at_war(seed, crate::sets::cathedra::kinds::War::Peace)
    }

    /// The same, the town having been through `war`.
    pub fn at_war(seed: u32, war: crate::sets::cathedra::kinds::War) -> World {
        let mut world = World::empty(seed, war);
        world.crew = Some(Crew::new(&world.country));
        let (tx, rx) = channel();
        let country = world.country.clone();
        let started = std::thread::Builder::new()
            .name("cathedra start".into())
            .spawn(move || {
                // (Nobody may be waiting any more: a NEW TOWN since.)
                let _ = tx.send(country.start());
            });
        if let Err(e) = started {
            eprintln!("cathedra: no thread to find the start on: {e}");
        }
        world.starting = Some(rx);
        world
    }

    /// The same without workers: whoever holds it raises what it `wants`
    /// and hands it to `take`. Where the walker starts is worked out here, at once.
    #[cfg(test)]
    pub fn alone(seed: u32) -> World {
        let mut world = World::empty(seed, crate::sets::cathedra::kinds::War::Peace);
        world.start = Some(world.country.start());
        world
    }

    fn empty(seed: u32, war: crate::sets::cathedra::kinds::War) -> World {
        World {
            seed,
            country: Arc::new(Country::at_war(seed, war)),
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
            skyline: [-1.0; crate::sets::cathedra::render::SKYLINE],
        }
    }

    /// Where a walker starts: before the cathedral of the city nearest
    /// the middle of the world, looking at its west front. (In a world
    /// with workers, None until it has been worked out.)
    pub fn start(&self) -> Option<(Vec3, f32)> {
        self.start
    }

    /// [`World::start`], taking it from its thread if it has come.
    pub fn started(&mut self) -> Option<(Vec3, f32)> {
        if let Some(rx) = &self.starting
            && let Ok(start) = rx.try_recv()
        {
            self.start = Some(start);
            self.starting = None;
        }
        self.start
    }

    /// The seed of the world after this one, for someone asking for another place.
    pub fn next_seed(&self) -> u32 {
        self.seed.wrapping_add(1)
    }

    /// The country of `seed` with everything wanted round `at` there.
    #[cfg(test)]
    pub fn settled(seed: u32, at: Vec3) -> World {
        let mut world = World::alone(seed);
        // (Again while what came asks for more: the insides of lots reaching near.)
        for _ in 0..4 {
            world.follow(at);
            let wanted: Vec<Key> = world.wants().collect();
            for key in wanted {
                world.take(raise(&world.country, key));
            }
        }
        world.fresh.clear();
        world.all_drawn();
        world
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
            Key::Cell(..) => d <= NEAR + KEEP,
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
        while let Some(raised) = self.crew.as_ref().and_then(Crew::next) {
            self.take(raised);
        }
        let cell = cell_of(at);
        if self.centre == Some(cell) && !self.again {
            return;
        }
        let moved = self.centre != Some(cell);
        self.centre = Some(cell);
        self.again = false;
        let middle = cell_rect(cell.0, cell.1).centre();
        if moved {
            // The hills beyond the far land, seen from a walker's eye here.
            // (Its eye is the walker's own: the land is not asked on the frame.)
            let eye = Vec3::new(at.x, feet + EYE, at.y);
            let line = self.country.land.skyline(eye, crate::sets::cathedra::render::SKYLINE, RING);
            for (k, t) in self.skyline.iter_mut().zip(line) {
                *k = t;
            }
        }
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
        if !self.stays_at(key, middle) || self.there.contains_key(&key) {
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
        self.needs(at)
            .all(|k| self.there.contains_key(&k) && !self.undrawn.contains(&k))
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
        self.there
            .values()
            .flat_map(|t| &t.rooms)
            .find(|r| r.holds(at))
            .map(|r| r.kind)
    }

    /// Every building that is there.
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

    /// The far hills seen from the walker's cell: the tangent of the
    /// horizon's height in each of `render::SKYLINE` directions.
    pub fn skyline(&self) -> [f32; crate::sets::cathedra::render::SKYLINE] {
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
        let waiting = match &self.crew {
            Some(crew) => crew.waiting(),
            None => self.wants().count(),
        };
        (self.there.len(), waiting)
    }
}
