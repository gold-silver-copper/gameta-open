//! What must hold for the roofs and chimneys of the town's own buildings
//! (the kinds `secular` raises, and the hermitage it raises), over fifty seeds a kind, lots from the
//! smallest to the largest, in every district. Everything is read from
//! what was built (the triangles, their materials, the closed pieces), not
//! from what the builder meant.
//!
//! The roof:
//! - every piece is closed and right side out;
//! - rain falls on tiles or lead, a chimney or a bell's little roof, never
//!   on a wall's bare top, a ceiling or a floor; from under the top
//!   storey's ceiling no sky is seen in any direction;
//! - tiles lie on slopes: no upright face is tiled (but a roof's own
//!   edge), and no ceiling;
//! - no two faces that look different lie in one plane, facing one way,
//!   over each other where they are seen (they would flicker);
//! - a roof rises no more than 6.6 m over its walls (a wide building has
//!   several ridges or a lower pitch, not one great gable);
//! - nothing leaves the lot, but 1.5 m over the street.
//!
//! The chimneys (a chimney: the slender brick or stone that stands more
//! than half a metre over the walls' top):
//! - a chimney has a fire under it (a hearth, an oven, a forge within
//!   half a metre of its footprint), and a fire has a chimney over it;
//! - a room that is for a fire (a hall, a kitchen, a bakehouse, a smithy)
//!   has its fire: no chimney is got by leaving the fire out;
//! - it is solid all the way down to its fire's hood (2.25 m over that
//!   room's floor): through the roof, the loft and every floor between;
//! - it tops the roof it comes out of by 0.6 m at least, and the ridge by
//!   0.3 m when it stands within 1.5 m of it; and is no more than a metre
//!   higher than that (than the ridge and 0.3 m, within 2 m of it);
//! - it stands in one slope of the roof, or square on a ridge, never half
//!   across a ridge or a hip;
//! - it is upright, keeps 0.3 m from a bell's posts, 0.45 m from a way in
//!   and out of every window.
//!
//! Neighbours: lots side by side and back to back as the town lays them;
//! nothing of one building is over another's lot, and nothing of two lies
//! in one plane over each other.

use super::*;
use gothic::stone::mat;
use seed::Rng;
use std::collections::{BTreeMap, HashMap};

const SEEDS: u64 = 50;
/// A floor's thickness: the walls' top is this much over the top rooms' boxes.
const SLAB: f32 = 0.22;
/// The rooms whose first thing is a fire.
const FIRE_ROOMS: [&str; 4] = ["the hall", "the kitchen", "the bakehouse", "the smithy"];

/// The same lots the other tests of the kinds build on: `n` of them
/// (`SEEDS` asks for another number, when a kind is being worked on).
fn lots(kind: Kind, n: u64) -> Vec<Lot> {
    let need = kind.need();
    let n = std::env::var("SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(n);
    (0..n)
        .map(|i| {
            let mut rng = Rng::stream(i, 0x107, 1);
            let t = match i {
                0 => Vec2::ZERO,
                1 => Vec2::ONE,
                _ => Vec2::new(rng.unit(), rng.unit()),
            };
            Lot {
                size: need.min + (need.max - need.min) * t,
                seed: i + 1,
                district: District::ALL
                    .get(i as usize % District::ALL.len())
                    .copied()
                    .unwrap_or_default(),
            }
        })
        .collect()
}

fn kinds() -> Vec<Kind> {
    let only = std::env::var("KINDS").unwrap_or_default();
    Kind::ALL
        .iter()
        .chain(Kind::COUNTRY)
        .copied()
        .filter(|&k| secular::is(k) || k == Kind::Hermitage)
        .filter(|k| only.is_empty() || only.split(',').any(|n| n == k.name()))
        .collect()
}

/// What was found wrong: for each rule broken, each kind's seeds.
#[derive(Default)]
struct Found(BTreeMap<&'static str, Seeds>);

/// Each kind's seeds that broke a rule, and what was seen.
type Seeds = BTreeMap<&'static str, Vec<(u64, String)>>;

impl Found {
    fn add(&mut self, rule: &'static str, kind: Kind, seed: u64, what: String) {
        let seeds = self
            .0
            .entry(rule)
            .or_default()
            .entry(kind.name())
            .or_default();
        if seeds.last().is_none_or(|(s, _)| *s != seed) {
            seeds.push((seed, what));
        }
    }

    /// Each rule broken: how many buildings of each kind, and a few of them.
    fn end(self) -> Result<(), String> {
        if self.0.is_empty() {
            return Ok(());
        }
        let mut all = 0;
        for (rule, kinds) in &self.0 {
            let n: usize = kinds.values().map(Vec::len).sum();
            all += n;
            eprintln!("{rule}: {n} buildings");
            for (kind, seeds) in kinds {
                let list: Vec<String> = seeds.iter().map(|(s, _)| s.to_string()).collect();
                eprintln!("    {kind}: {} (seeds {})", seeds.len(), list.join(" "));
                for (seed, what) in seeds.iter().take(2) {
                    eprintln!("        seed {seed}: {what}");
                }
            }
        }
        Err(format!(
            "{} rules broken, {all} times in all (listed above)",
            self.0.len()
        ))
    }
}

/// One triangle of a building.
#[derive(Clone, Copy)]
struct Tri {
    p: [Vec3; 3],
    /// Its unit normal, and twice its area.
    n: Vec3,
    area2: f32,
    mat: u8,
    tint: [u8; 4],
    /// Which closed piece it is of (stone only).
    piece: Option<usize>,
    /// Of the shell (seen from outside), not the inside.
    shell: bool,
    /// Solid (stone or glass), not drawn only.
    solid: bool,
    /// Which building of a row.
    of: usize,
}

struct Piece {
    lo: Vec3,
    hi: Vec3,
    mat: u8,
    shell: bool,
    tris: std::ops::Range<usize>,
}

/// A building taken apart.
struct Parts {
    tris: Vec<Tri>,
    pieces: Vec<Piece>,
    /// The boxes of its fires (what glows indoors and is more than a candle's flame).
    fires: Vec<(Vec3, Vec3)>,
    rooms: Vec<Room>,
    doors: Vec<Door>,
    /// The walls' top, and the box of the top storey's walls on the ground.
    plate: f32,
    lo: Vec2,
    hi: Vec2,
    /// The roof's own faces that look up: `tris` they are.
    roof: Vec<usize>,
}

fn roofing(m: u8) -> bool {
    m == mat::TILE || m == mat::ROOF
}

fn push(tris: &mut Vec<Tri>, mesh: &Mesh, shell: bool, solid: bool, of: usize) {
    for t in mesh.indices.as_chunks::<3>().0 {
        let v = t.map(|i| mesh.vertices.get(i as usize));
        let [Some(a), Some(b), Some(c)] = v else {
            continue;
        };
        let p = [Vec3::from(a.pos), Vec3::from(b.pos), Vec3::from(c.pos)];
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        tris.push(Tri {
            p,
            n: n.normalize_or_zero(),
            area2: n.length(),
            mat: a.mat[0],
            tint: a.tint,
            piece: None,
            shell,
            solid,
            of,
        });
    }
}

impl Parts {
    fn of(kind: Kind, lot: &Lot) -> Parts {
        Parts::from(build(kind, lot), 0)
    }

    fn from(b: Built, of: usize) -> Parts {
        let mut tris = Vec::new();
        let mut pieces = Vec::new();
        for (stone, starts, shell) in [
            (&b.stone, &b.pieces, true),
            (&b.inside.stone, &b.inside.pieces, false),
        ] {
            let first = tris.len();
            push(&mut tris, stone, shell, true, of);
            let ends = starts
                .iter()
                .skip(1)
                .copied()
                .chain([stone.indices.len() as u32]);
            for (&from, to) in starts.iter().zip(ends) {
                let range = first + from as usize / 3..first + to as usize / 3;
                let n = pieces.len();
                let (mut lo, mut hi, mut m) = (Vec3::MAX, Vec3::MIN, 0);
                for t in tris.get_mut(range.clone()).into_iter().flatten() {
                    t.piece = Some(n);
                    m = t.mat;
                    for p in t.p {
                        (lo, hi) = (lo.min(p), hi.max(p));
                    }
                }
                if !range.is_empty() {
                    pieces.push(Piece {
                        lo,
                        hi,
                        mat: m,
                        shell,
                        tris: range,
                    });
                }
            }
        }
        push(&mut tris, &b.trim, true, false, of);
        push(&mut tris, &b.glass, true, true, of);
        push(&mut tris, &b.inside.trim, false, false, of);
        push(&mut tris, &b.inside.glass, false, true, of);
        // Fires: boxes of glow indoors (24 corners a box), bigger than a candle's flame.
        let mut fires = Vec::new();
        let mut run: Vec<Vec3> = Vec::new();
        let glow = b
            .inside
            .trim
            .vertices
            .iter()
            .map(|v| (v.mat[0] == mat::GLOW).then_some(Vec3::from(v.pos)))
            .chain([None]);
        for v in glow {
            if let Some(p) = v {
                run.push(p);
                if run.len() < 24 {
                    continue;
                }
            }
            if !run.is_empty() {
                let (lo, hi) = run.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &p| {
                    (lo.min(p), hi.max(p))
                });
                if (hi.x - lo.x).max(hi.z - lo.z) >= 0.2 {
                    fires.push((lo, hi));
                }
                run.clear();
            }
        }
        let plate = b.rooms.iter().map(|r| r.hi.y).fold(f32::MIN, f32::max) + SLAB;
        // The top storey's walls: what is not roofing and has corners at the walls' top.
        let (lo, hi) = tris
            .iter()
            .filter(|t| t.shell && t.piece.is_some() && !roofing(t.mat))
            .flat_map(|t| t.p)
            .filter(|p| p.y <= plate + 0.01 && p.y >= plate - 0.25)
            .fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| {
                (lo.min(Vec2::new(p.x, p.z)), hi.max(Vec2::new(p.x, p.z)))
            });
        let roof = tris
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                let wide = t
                    .piece
                    .and_then(|n| pieces.get(n))
                    .is_some_and(|p| (p.hi.x - p.lo.x).max(p.hi.z - p.lo.z) > 1.5);
                t.shell && roofing(t.mat) && t.n.y > 0.15 && wide
            })
            .map(|(i, _)| i)
            .collect();
        Parts {
            tris,
            pieces,
            fires,
            rooms: b.rooms,
            doors: b.doors,
            plate,
            lo,
            hi,
            roof,
        }
    }

    /// The roof's surface over `(x, z)`: how high, and which way it faces.
    fn surface(&self, x: f32, z: f32) -> Option<(f32, Vec3)> {
        let o = Vec3::new(x, self.plate + 60.0, z);
        self.roof
            .iter()
            .filter_map(|&i| self.tris.get(i))
            .filter_map(|t| Some((meet(t, o, -Vec3::Y)?, t.n)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(d, n)| (o.y - d, n))
    }

    /// Whether `p` is inside a closed piece.
    fn solid_at(&self, p: Vec3) -> bool {
        let dir = Vec3::new(0.5701, 0.6113, 0.5489).normalize();
        self.pieces.iter().any(|piece| {
            p.cmpge(piece.lo).all()
                && p.cmple(piece.hi).all()
                && self
                    .tris
                    .get(piece.tris.clone())
                    .into_iter()
                    .flatten()
                    .filter(|t| meet(t, p, dir).is_some())
                    .count()
                    % 2
                    == 1
        })
    }

    /// The chimneys: the slender brick or stone pieces that stand over the
    /// walls' top, those that touch taken together. Each one's box.
    fn chimneys(&self) -> Vec<(Vec3, Vec3)> {
        let mut found: Vec<(Vec3, Vec3)> = Vec::new();
        for p in &self.pieces {
            let slender = (p.hi.x - p.lo.x).max(p.hi.z - p.lo.z) <= 1.4;
            if !(p.shell && slender && p.hi.y > self.plate + 0.5)
                || !(p.mat == mat::BRICK || p.mat == mat::STONE)
            {
                continue;
            }
            let (mut lo, mut hi) = (p.lo, p.hi);
            // Whatever it touches joins it (and whatever those touched).
            found.retain(|&(a, c)| {
                let apart = a.x > hi.x + 0.05
                    || c.x < lo.x - 0.05
                    || a.z > hi.z + 0.05
                    || c.z < lo.z - 0.05;
                if !apart {
                    (lo, hi) = (lo.min(a), hi.max(c));
                }
                apart
            });
            found.push((lo, hi));
        }
        found
    }

    /// A bell's posts over the roof: their box.
    fn bellcote(&self) -> Option<(Vec3, Vec3)> {
        self.pieces
            .iter()
            .filter(|p| p.shell && p.mat == mat::WOOD && p.lo.y > self.plate + 0.3)
            .map(|p| (p.lo, p.hi))
            .reduce(|(a, c), (lo, hi)| (a.min(lo), c.max(hi)))
    }
}

/// How far along `d` from `o` the ray meets `t` (either face).
fn meet(t: &Tri, o: Vec3, d: Vec3) -> Option<f32> {
    let (e1, e2) = (t.p[1] - t.p[0], t.p[2] - t.p[0]);
    let h = d.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-9 {
        return None;
    }
    let s = o - t.p[0];
    let u = s.dot(h) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    let at = e2.dot(q) / det;
    (u >= -1e-6 && v >= -1e-6 && u + v <= 1.0 + 1e-6 && at > 1e-5).then_some(at)
}

/// The first of `tris` a ray from `o` along `d` meets.
fn first<'a>(tris: impl Iterator<Item = &'a Tri>, o: Vec3, d: Vec3) -> Option<(f32, &'a Tri)> {
    tris.filter_map(|t| Some((meet(t, o, d)?, t)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The pieces that are open or inside out: how many.
fn open(parts: &Parts) -> usize {
    let key = |p: Vec3| (p * 2000.0).round().to_array().map(|v| v as i32);
    parts
        .pieces
        .iter()
        .filter(|piece| {
            let mut edges: HashMap<([i32; 3], [i32; 3]), i32> = HashMap::new();
            let mut volume = 0.0;
            for t in parts.tris.get(piece.tris.clone()).into_iter().flatten() {
                volume += t.p[0].dot(t.p[1].cross(t.p[2])) / 6.0;
                for (a, c) in [(t.p[0], t.p[1]), (t.p[1], t.p[2]), (t.p[2], t.p[0])] {
                    *edges.entry((key(a), key(c))).or_default() += 1;
                    *edges.entry((key(c), key(a))).or_default() -= 1;
                }
            }
            edges.values().any(|&v| v != 0) || volume <= 0.0
        })
        .count()
}

/// The part of the convex polygon `poly` (in a plane, as `(u, v)`) on the inner side of the line from `a` to `b`.
fn clip(poly: &[Vec2], a: Vec2, b: Vec2) -> Vec<Vec2> {
    roofing::kept(poly, |p| (b - a).perp_dot(p - a))
}

/// How much of two triangles in one plane lies over each other, in m².
fn overlap(a: &Tri, b: &Tri) -> (f32, Vec3) {
    let x = (a.p[1] - a.p[0]).normalize_or_zero();
    let y = a.n.cross(x);
    let flat = |p: Vec3| Vec2::new((p - a.p[0]).dot(x), (p - a.p[0]).dot(y));
    let mut poly: Vec<Vec2> = b.p.iter().map(|&p| flat(p)).collect();
    let t = a.p.map(flat);
    // Both the same way round.
    let turn = |q: &[Vec2]| -> f32 {
        (0..q.len())
            .filter_map(|i| Some(q.get(i)?.perp_dot(*q.get((i + 1) % q.len())?)))
            .sum()
    };
    // The clip keeps what is on the left of each edge.
    let t = if turn(&t) < 0.0 {
        [t[2], t[1], t[0]]
    } else {
        t
    };
    for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
        poly = clip(&poly, p, q);
    }
    let mid = poly.iter().sum::<Vec2>() / poly.len().max(1) as f32;
    (turn(&poly).abs() * 0.5, a.p[0] + x * mid.x + y * mid.y)
}

/// Faces in one plane, facing one way, over each other (they flicker): how
/// much area in all, and where the most of it is. Only faces that look
/// different (another material or colour) and are not `buried` (a place
/// just before them is inside a piece). `between`: only faces of two
/// buildings count.
fn fighting<'a>(
    tris: impl Iterator<Item = &'a Tri>,
    between: bool,
    buried: impl Fn(Vec3) -> bool,
) -> (f32, Option<(Vec3, u8, u8)>) {
    let mut planes: HashMap<[i32; 4], Vec<&Tri>> = HashMap::new();
    for t in tris.filter(|t| t.area2 > 1e-4) {
        let n = (t.n * 300.0).round();
        let d = (t.n.dot(t.p[0]) * 100.0).round();
        planes
            .entry([n.x as i32, n.y as i32, n.z as i32, d as i32])
            .or_default()
            .push(t);
    }
    let (mut all, mut worst, mut at) = (0.0, 0.0, None);
    for of in planes.values() {
        for (i, a) in of.iter().enumerate() {
            for b in of.iter().skip(i + 1) {
                let same = if between {
                    a.of == b.of
                } else {
                    a.piece == b.piece && a.piece.is_some()
                };
                let flush = a.n.dot(b.n) > 0.9999 && a.n.dot(b.p[0] - a.p[0]).abs() < 2e-3;
                let (alo, ahi) = (
                    a.p[0].min(a.p[1]).min(a.p[2]),
                    a.p[0].max(a.p[1]).max(a.p[2]),
                );
                let (blo, bhi) = (
                    b.p[0].min(b.p[1]).min(b.p[2]),
                    b.p[0].max(b.p[1]).max(b.p[2]),
                );
                let alike = a.mat == b.mat && a.tint == b.tint;
                if same || alike || !flush || alo.cmpgt(bhi).any() || blo.cmpgt(ahi).any() {
                    continue;
                }
                let (over, mid) = overlap(a, b);
                if over > 2e-3 && !buried(mid + a.n * 0.01) {
                    all += over;
                    if over > worst {
                        worst = over;
                        at = Some(((a.p[0] + a.p[1] + a.p[2]) / 3.0, a.mat, b.mat));
                    }
                }
            }
        }
    }
    (all, at)
}

/// The rules of the roof, for one building.
fn roof_rules(kind: Kind, lot: &Lot, found: &mut Found) {
    let parts = Parts::of(kind, lot);
    let seed = lot.seed;
    let (plate, lo, hi) = (parts.plate, parts.lo, parts.hi);
    let n = open(&parts);
    if n > 0 {
        found.add(
            "a piece is open or inside out",
            kind,
            seed,
            format!("{n} pieces"),
        );
    }
    // Rain: straight down on every 0.2 m of the building.
    let over: Vec<&Tri> = parts
        .tris
        .iter()
        .filter(|t| t.shell && t.piece.is_some() && t.p.iter().any(|p| p.y >= plate - 0.05))
        .collect();
    let slender = |t: &Tri| {
        t.piece
            .and_then(|n| parts.pieces.get(n))
            .is_some_and(|p| (p.hi.x - p.lo.x).max(p.hi.z - p.lo.z) <= 2.0)
    };
    let (mut bare, mut holes, mut rain) = (0, 0, 0);
    let mut where_bare = None;
    let mut top = plate;
    let (nx, nz) = (
        ((hi.x - lo.x - 0.04) / 0.2).ceil().max(1.0) as usize,
        ((hi.y - lo.y - 0.04) / 0.2).ceil().max(1.0) as usize,
    );
    for i in 0..=nx {
        for j in 0..=nz {
            let x = lo.x + 0.02 + (hi.x - lo.x - 0.04) * i as f32 / nx as f32;
            let z = lo.y + 0.02 + (hi.y - lo.y - 0.04) * j as f32 / nz as f32;
            let o = Vec3::new(x, plate + 60.0, z);
            rain += 1;
            match first(over.iter().copied(), o, -Vec3::Y) {
                None => holes += 1,
                Some((d, _)) if o.y - d < plate - 0.02 => holes += 1,
                Some((d, t)) => {
                    if !roofing(t.mat) && !slender(t) {
                        bare += 1;
                        where_bare.get_or_insert((Vec3::new(x, o.y - d, z), t.mat));
                    }
                }
            }
            if let Some((y, _)) = parts.surface(x, z) {
                top = top.max(y);
            }
        }
    }
    if holes > 0 {
        found.add(
            "rain falls in through the roof",
            kind,
            seed,
            format!("at {holes} of {rain} places"),
        );
    }
    if bare > 0 {
        found.add(
            "rain falls on a wall's bare top, not on roofing",
            kind,
            seed,
            format!("at {bare} of {rain} places, the first {where_bare:.2?}"),
        );
    }
    // No sky from under the ceiling of the top storey.
    let above: Vec<&Tri> = parts
        .tris
        .iter()
        .filter(|t| t.shell && t.solid && t.p.iter().any(|p| p.y >= plate - 0.4))
        .collect();
    let mut sky = 0;
    for room in parts.rooms.iter().filter(|r| r.hi.y > plate - SLAB - 0.01) {
        let (a, c) = (room.lo + 0.3, room.hi - 0.3);
        let (nx, nz) = (
            ((c.x - a.x) / 1.0).ceil().max(1.0) as usize,
            ((c.z - a.z) / 1.0).ceil().max(1.0) as usize,
        );
        for i in 0..=nx {
            for j in 0..=nz {
                let o = Vec3::new(
                    a.x + (c.x - a.x) * i as f32 / nx as f32,
                    room.hi.y - 0.1,
                    a.z + (c.z - a.z) * j as f32 / nz as f32,
                );
                for k in 0..36 {
                    let turn = (k % 12) as f32 / 12.0 * std::f32::consts::TAU + 0.1;
                    let up = [20.0f32, 45.0, 72.0]
                        .get(k / 12)
                        .copied()
                        .unwrap_or(45.0)
                        .to_radians();
                    let d = Vec3::new(turn.cos() * up.cos(), up.sin(), turn.sin() * up.cos());
                    if first(above.iter().copied(), o, d).is_none() {
                        sky += 1;
                    }
                }
            }
        }
    }
    if sky > 0 {
        found.add(
            "the sky is seen from under the top storey's ceiling",
            kind,
            seed,
            format!("along {sky} lines"),
        );
    }
    // Tiles lie on slopes.
    let upright: f32 = parts
        .tris
        .iter()
        .filter(|t| t.shell && roofing(t.mat) && t.n.y.abs() < 0.2 && !slender(t))
        .filter(|t| {
            let (a, c) =
                t.p.iter()
                    .fold((Vec3::MAX, Vec3::MIN), |(a, c), &p| (a.min(p), c.max(p)));
            // More than a roof's own edge: higher than 0.3 m along its length.
            t.area2 / Vec2::new(c.x - a.x, c.z - a.z).length().max(0.01) > 0.3
        })
        .map(|t| t.area2 * 0.5)
        .sum();
    if upright > 0.5 {
        found.add(
            "an upright face is tiled (a gable end of roofing, not of wall)",
            kind,
            seed,
            format!("{upright:.1} m² of it"),
        );
    }
    // What one sees looking straight up from a top room is not the tiles
    // (off the middle: exactly over a valley the two meet in a line).
    let (mut tiled, mut looks) = (0, 0);
    for room in parts.rooms.iter().filter(|r| r.hi.y > plate - SLAB - 0.01) {
        let (a, c) = (room.lo + 0.337, room.hi - 0.3);
        let (nx, nz) = (
            ((c.x - a.x) / 0.5).ceil().max(1.0) as usize,
            ((c.z - a.z) / 0.5).ceil().max(1.0) as usize,
        );
        for i in 0..=nx {
            for j in 0..=nz {
                let o = Vec3::new(
                    a.x + (c.x - a.x) * i as f32 / nx as f32,
                    room.hi.y - 0.05,
                    a.z + (c.z - a.z) * j as f32 / nz as f32,
                );
                looks += 1;
                if first(parts.tris.iter(), o, Vec3::Y).is_some_and(|(_, t)| roofing(t.mat)) {
                    tiled += 1;
                }
            }
        }
    }
    if tiled > 0 {
        found.add(
            "a room's ceiling is the underside of the tiles",
            kind,
            seed,
            format!("from {tiled} of {looks} places"),
        );
    }
    // Nothing of the roof flickers.
    let (area, at) = fighting(
        parts
            .tris
            .iter()
            .filter(|t| t.p.iter().any(|p| p.y >= plate - 0.6)),
        false,
        |p| parts.solid_at(p),
    );
    if area > 0.02 {
        found.add(
            "two faces lie in one plane over each other at the roof",
            kind,
            seed,
            format!("{area:.2} m², most at {at:.2?} (where, and the two materials)"),
        );
    }
    let rise = top - plate;
    if rise > 6.6 {
        found.add(
            "the roof rises more than 6.6 m over its walls",
            kind,
            seed,
            format!(
                "it rises {rise:.1} m over walls {:.1} by {:.1} m",
                hi.x - lo.x,
                hi.y - lo.y
            ),
        );
    }
    let (a, c) = parts
        .tris
        .iter()
        .flat_map(|t| t.p)
        .fold((Vec3::MAX, Vec3::MIN), |(a, c), p| (a.min(p), c.max(p)));
    if a.x < -0.01 || c.x > lot.size.x + 0.01 || a.z < -1.51 || c.z > lot.size.y + 0.01 {
        found.add(
            "the building leaves its lot",
            kind,
            seed,
            format!("built from {a:.2} to {c:.2} on a lot of {}", lot.size),
        );
    }
}

/// A place on the ground.
fn flat(p: Vec2) -> Vec3 {
    Vec3::new(p.x, 0.0, p.y)
}

/// How far the boxes `a` and `b` are apart on the ground (0: they overlap).
fn apart(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> f32 {
    let gap = |a0: f32, a1: f32, b0: f32, b1: f32| (b0 - a1).max(a0 - b1).max(0.0);
    Vec2::new(
        gap(a.0.x, a.1.x, b.0.x, b.1.x),
        gap(a.0.z, a.1.z, b.0.z, b.1.z),
    )
    .length()
}

/// The rules of the chimneys, for one building.
fn chimney_rules(kind: Kind, lot: &Lot, found: &mut Found) {
    let parts = Parts::of(kind, lot);
    let seed = lot.seed;
    let plate = parts.plate;
    let chimneys = parts.chimneys();
    // The roof every quarter metre: its top is the ridge.
    let mut heights: Vec<(Vec2, f32)> = Vec::new();
    let (nx, nz) = (
        ((parts.hi.x - parts.lo.x) / 0.25).ceil() as usize,
        ((parts.hi.y - parts.lo.y) / 0.25).ceil() as usize,
    );
    for i in 0..=nx {
        for j in 0..=nz {
            let p = parts.lo
                + (parts.hi - parts.lo) * Vec2::new(i as f32, j as f32)
                    / Vec2::new(nx.max(1) as f32, nz.max(1) as f32);
            if let Some((y, _)) = parts.surface(p.x, p.y) {
                heights.push((p, y));
            }
        }
    }
    let ridge = heights.iter().map(|h| h.1).fold(plate, f32::max);
    // A room that is for a fire has one: no chimney is got by leaving it out.
    for room in &parts.rooms {
        let fired = parts.fires.iter().any(|f| {
            let mid = (f.0 + f.1) * 0.5;
            mid.cmpge(room.lo - 0.3).all() && mid.cmple(room.hi + 0.3).all()
        });
        let wide = room.hi.z - room.lo.z >= 2.2;
        if wide && !fired && FIRE_ROOMS.contains(&room.name) {
            found.add(
                "a room that is for a fire has none",
                kind,
                seed,
                format!("{} from {:.2} to {:.2}", room.name, room.lo, room.hi),
            );
        }
    }
    for fire in &parts.fires {
        let mid = (fire.0 + fire.1) * 0.5;
        if !chimneys
            .iter()
            .any(|&c| apart(c, (mid, mid)) <= 0.5 && c.1.y > mid.y)
        {
            found.add(
                "a fire has no chimney over it",
                kind,
                seed,
                format!("the fire at {mid:.2}"),
            );
        }
    }
    for &(lo, hi) in &chimneys {
        let mid = (lo + hi) * 0.5;
        let said = format!("the chimney from {lo:.2} to {hi:.2}");
        // Its fire, and that fire's room's floor.
        let fire = parts
            .fires
            .iter()
            .map(|f| (f.0 + f.1) * 0.5)
            .find(|&f| apart((lo, hi), (f, f)) <= 0.5 && f.y < hi.y);
        let out = parts.surface(mid.x, mid.z).map_or(plate, |s| s.0);
        match fire {
            None => {
                found.add("a chimney has no fire under it", kind, seed, said.clone());
                if !parts.solid_at(Vec3::new(mid.x, lo.y - 0.15, mid.z)) && lo.y > 0.5 {
                    found.add(
                        "a chimney's foot hangs in the air",
                        kind,
                        seed,
                        format!("{said}: nothing under it at {:.2}", lo.y - 0.15),
                    );
                }
            }
            Some(f) => {
                let floor = parts
                    .rooms
                    .iter()
                    .filter(|r| f.cmpge(r.lo - 0.3).all() && f.cmple(r.hi + 0.3).all())
                    .map(|r| r.lo.y)
                    .fold(f32::MAX, f32::min);
                let floor = if floor == f32::MAX { f.y - 1.0 } else { floor };
                let mut y = out - 0.1;
                let mut gaps = Vec::new();
                while y > floor + 2.25 {
                    if !parts.solid_at(Vec3::new(mid.x, y, mid.z)) {
                        gaps.push(y);
                    }
                    y -= 0.1;
                }
                if let (Some(a), Some(c)) = (gaps.first(), gaps.last()) {
                    found.add(
                        "a chimney is not solid down to its fire",
                        kind,
                        seed,
                        format!("{said}: air under it from {c:.2} to {a:.2}"),
                    );
                }
            }
        }
        // How high it must be: over the roof it stands in, and over the ridge when near it.
        let own = heights
            .iter()
            .filter(|(p, _)| apart((lo, hi), (flat(*p), flat(*p))) < 0.13)
            .map(|h| h.1)
            .fold(out, f32::max);
        let near_ridge = heights
            .iter()
            .any(|(p, y)| *y > ridge - 0.03 && apart((lo, hi), (flat(*p), flat(*p))) <= 1.5);
        let about_ridge = heights
            .iter()
            .any(|(p, y)| *y > ridge - 0.03 && apart((lo, hi), (flat(*p), flat(*p))) <= 2.0);
        let need = (own + 0.6).max(if about_ridge { ridge + 0.3 } else { f32::MIN });
        if hi.y < own + 0.6 - 0.01 {
            found.add(
                "a chimney ends less than 0.6 m over the roof it comes out of",
                kind,
                seed,
                format!("{said}: the roof there is at {own:.2}"),
            );
        }
        if near_ridge && hi.y < ridge + 0.3 - 0.01 {
            found.add(
                "a chimney by the ridge ends less than 0.3 m over it",
                kind,
                seed,
                format!("{said}: the ridge is at {ridge:.2}"),
            );
        }
        if hi.y > need + 1.0 {
            found.add(
                "a chimney stands like a mast: more than a metre higher than it need be",
                kind,
                seed,
                format!(
                    "{said}: {:.1} m over the roof it comes out of (at {own:.2}; the ridge at {ridge:.2})",
                    hi.y - own
                ),
            );
        }
        // In one slope, or square on a ridge.
        let corners: Vec<(f32, Vec3)> = [
            (lo.x - 0.08, lo.z - 0.08),
            (hi.x + 0.08, lo.z - 0.08),
            (hi.x + 0.08, hi.z + 0.08),
            (lo.x - 0.08, hi.z + 0.08),
        ]
        .into_iter()
        .filter_map(|(x, z)| {
            parts.surface(
                x.clamp(parts.lo.x + 0.01, parts.hi.x - 0.01),
                z.clamp(parts.lo.y + 0.01, parts.hi.y - 0.01),
            )
        })
        .collect();
        let slopes = corners
            .iter()
            .filter(|c| corners.iter().all(|d| d.1.dot(c.1) > 0.999))
            .count();
        let level = corners
            .iter()
            .all(|c| corners.iter().all(|d| (d.0 - c.0).abs() < 0.04));
        if slopes != corners.len() && !level {
            found.add(
                "a chimney stands half across a ridge or a hip",
                kind,
                seed,
                format!(
                    "{said}: the roof at its corners is at {:.2?}",
                    corners.iter().map(|c| c.0).collect::<Vec<f32>>()
                ),
            );
        }
        if lo.x < parts.lo.x - 0.01
            || hi.x > parts.hi.x + 0.01
            || lo.z < parts.lo.y - 0.01
            || hi.z > parts.hi.y + 0.01
        {
            found.add(
                "a chimney hangs out over the walls",
                kind,
                seed,
                said.clone(),
            );
        }
        // Upright.
        let leaning = parts
            .pieces
            .iter()
            .filter(|p| {
                p.shell
                    && (p.mat == mat::BRICK || p.mat == mat::STONE)
                    && p.lo.cmpge(lo - 0.001).all()
                    && p.hi.cmple(hi + 0.001).all()
            })
            .flat_map(|p| parts.tris.get(p.tris.clone()).into_iter().flatten())
            .filter(|t| t.area2 > 1e-4 && t.n.y.abs() > 0.02 && t.n.y.abs() < 0.98)
            .count();
        if leaning > 0 {
            found.add("a chimney is not upright", kind, seed, said.clone());
        }
        if let Some(bell) = parts.bellcote()
            && apart((lo, hi), bell) < 0.3
        {
            found.add(
                "a chimney stands in or against the bell's posts",
                kind,
                seed,
                format!("{said}: the posts from {:.2} to {:.2}", bell.0, bell.1),
            );
        }
        for d in &parts.doors {
            let through = (0..=10).any(|i| {
                let p = d.outside.lerp(d.inside, i as f32 / 10.0);
                apart((lo, hi), (p, p)) < 0.45
            });
            if through && lo.y < d.inside.y + 2.0 {
                found.add("a chimney stands in a way in", kind, seed, said.clone());
            }
        }
    }
    // No window with a stack before or behind it.
    let stacks: Vec<&Piece> = parts
        .pieces
        .iter()
        .filter(|p| {
            chimneys.iter().any(|c| {
                apart(*c, (p.lo, p.hi)) < 0.01 && (p.hi.x - p.lo.x).max(p.hi.z - p.lo.z) <= 1.4
            }) && (p.mat == mat::BRICK || p.mat == mat::STONE)
                && p.hi.y - p.lo.y > 1.5
        })
        .collect();
    let blind = parts
        .tris
        .iter()
        .filter(|t| t.mat == mat::GLASS)
        .filter(|t| {
            let c = (t.p[0] + t.p[1] + t.p[2]) / 3.0;
            [-0.5, 0.5].iter().any(|&k| {
                let p = c + t.n * k;
                stacks
                    .iter()
                    .any(|s| p.cmpge(s.lo - 0.1).all() && p.cmple(s.hi + 0.1).all())
            })
        })
        .count();
    if blind > 0 {
        found.add(
            "a chimney stands in a window",
            kind,
            seed,
            format!("{blind} panes' triangles"),
        );
    }
}

/// On twelve lots of every kind.
#[test]
fn roofs_are_closed_and_dressed() -> Result<(), String> {
    roofs_keep_the_rules(12)
}

fn roofs_keep_the_rules(n: u64) -> Result<(), String> {
    let mut found = Found::default();
    for kind in kinds() {
        for lot in lots(kind, n) {
            roof_rules(kind, &lot, &mut found);
        }
    }
    found.end()
}

#[test]
fn chimneys_rise_from_fires_through_the_roof() -> Result<(), String> {
    let mut found = Found::default();
    let (mut count, mut fired) = (0, 0);
    for kind in kinds() {
        for lot in lots(kind, SEEDS) {
            let parts = Parts::of(kind, &lot);
            count += parts.chimneys().len();
            fired += usize::from(!parts.fires.is_empty());
            chimney_rules(kind, &lot, &mut found);
        }
        eprintln!("FIRES {}: {fired} of {SEEDS} buildings", kind.name());
        fired = 0;
    }
    eprintln!("{count} chimneys looked at");
    if count == 0 {
        return Err("no chimney was found on any building".into());
    }
    found.end()
}

/// A chimney's smoke comes out of its pot: every building says where
/// its chimneys' pots are (`Built::chimneys`), one for each chimney that
/// stands on it and none elsewhere; each is the top of its chimney (which
/// stands over the roof it comes out of: `chimney_rules`), in its
/// middle, over the walls' top.
#[test]
fn a_chimneys_smoke_comes_out_of_its_pot() -> Result<(), String> {
    let mut found = Found::default();
    let mut count = 0;
    for kind in kinds() {
        for lot in lots(kind, SEEDS) {
            let built = build(kind, &lot);
            let pots = built.chimneys.clone();
            let parts = Parts::from(built, 0);
            let chimneys = parts.chimneys();
            count += pots.len();
            let on = |pot: Vec3, lo: Vec3, hi: Vec3| {
                pot.x > lo.x && pot.x < hi.x && pot.z > lo.z && pot.z < hi.z
            };
            for &(lo, hi) in &chimneys {
                let said = format!("the chimney from {lo:.2} to {hi:.2}");
                let own: Vec<Vec3> = pots.iter().copied().filter(|p| on(*p, lo, hi)).collect();
                match own.as_slice() {
                    [pot] => {
                        let middle = (lo + hi) * 0.5;
                        if (pot.y - hi.y).abs() > 0.02
                            || (pot.x - middle.x).abs() > 0.1
                            || (pot.z - middle.z).abs() > 0.1
                        {
                            found.add(
                                "a chimney's pot is not the middle of its top",
                                kind,
                                lot.seed,
                                format!("{said}: {pot:.2}"),
                            );
                        }
                    }
                    _ => found.add(
                        "a chimney has not one pot",
                        kind,
                        lot.seed,
                        format!("{said}: {}", own.len()),
                    ),
                }
            }
            for &pot in &pots {
                let said = format!("the pot at {pot:.2}");
                if !chimneys.iter().any(|&(lo, hi)| on(pot, lo, hi)) {
                    found.add("a pot is on no chimney", kind, lot.seed, said.clone());
                }
                if pot.y < parts.plate + 0.5 {
                    found.add("a pot is under the roof", kind, lot.seed, said);
                }
            }
        }
    }
    eprintln!("{count} pots looked at");
    if count == 0 && std::env::var("KINDS").unwrap_or_default().is_empty() {
        return Err("no building has a chimney's pot".into());
    }
    found.end()
}

/// A chimney's pot stays on its stack when its building is stood in the
/// country: built on a lot turned off every axis, moved, and set on a
/// deck (`Stand::deck`: its floor's level, whatever the ground), each pot
/// (`Built::chimneys`) is where the lot's own frame puts it (`Stand::at`,
/// the deck under it), and the highest stone under it there is the top
/// of the same stack it was the top of before, the deck higher. What is
/// stripped to a ruin (`compose::strip`, `compose::grounded`) has no pots.
#[test]
fn a_chimneys_pot_is_on_its_stack_where_its_building_stands() {
    use crate::country::{Stand, level_of};
    let land = crate::land::Land::new(1);
    let deck = 23.5;
    // (How high the stone about a pot stands: its stack's top, which is
    // over every roof near it.)
    let under = |b: &Built, pot: Vec3| {
        b.stone
            .vertices
            .iter()
            .map(|v| Vec3::from(v.pos))
            .filter(|p| (p.x - pot.x).hypot(p.z - pot.z) < 0.75)
            .map(|p| p.y)
            .fold(f32::MIN, f32::max)
    };
    let mut pots = 0;
    for kind in [Kind::House, Kind::Cottage, Kind::Inn, Kind::Bakery] {
        for lot in lots(kind, 6) {
            let built = build(kind, &lot);
            let stand = Stand {
                kind,
                lot,
                corner: Vec2::new(137.5, -64.25),
                facing: Vec2::new(0.6, -0.8),
                of: crate::land::Place::Town,
                paved: true,
                deck: Some(deck),
            };
            let level = level_of(&land, &stand);
            assert_eq!(level, deck);
            let placed = built.clone().placed(stand.place(level));
            assert_eq!(placed.chimneys.len(), built.chimneys.len());
            for (&was, &pot) in built.chimneys.iter().zip(&placed.chimneys) {
                pots += 1;
                let at = stand.at(was.x, was.z);
                let there = Vec3::new(at.x, was.y + deck, at.y);
                assert!(pot.distance(there) < 1e-3, "{kind:?}: {pot} for {there}");
                let (top, top_was) = (under(&placed, pot), under(&built, was));
                assert!(
                    (top - pot.y).abs() < 0.02 && (top_was - was.y).abs() < 0.02,
                    "{kind:?}: the pot at {pot} over stone at {top} (built: {was} over {top_was})"
                );
            }
            let stripped = compose::strip(built.clone(), |_| true, |_| true, |_| true);
            assert!(stripped.chimneys.is_empty(), "{kind:?}: strip kept a pot");
            let grounded_only = compose::grounded(built);
            assert!(
                grounded_only.chimneys.is_empty(),
                "{kind:?}: grounded kept a pot"
            );
        }
    }
    assert!(pots >= 12, "{pots} pots looked at");
}

/// A castle's great hall has its hearth's chimney on its back wall, and
/// its pot is the top of the hall there.
#[test]
fn a_great_halls_chimney_has_its_pot() {
    for lot in lots(Kind::GreatHall, 6) {
        let built = build(Kind::GreatHall, &lot);
        let [pot] = built.chimneys.as_slice() else {
            panic!("{} pots on a great hall", built.chimneys.len());
        };
        let under = built
            .stone
            .vertices
            .iter()
            .map(|v| Vec3::from(v.pos))
            .filter(|p| (p.x - pot.x).abs() < 0.75 && (p.z - pot.z).abs() < 0.5)
            .map(|p| p.y)
            .fold(f32::MIN, f32::max);
        assert!((under - pot.y).abs() < 0.02, "{pot} over {under}");
        let top = built
            .stone
            .vertices
            .iter()
            .map(|v| v.pos[1])
            .fold(f32::MIN, f32::max);
        assert!(
            pot.y > top - 0.02,
            "the pot at {} under the roof at {top}",
            pot.y
        );
    }
}

/// Rows of lots as the town lays them (`Town::row`): side by side along a
/// street, each as deep as its kind lets it be, and a second row behind
/// them, back to back.
#[test]
fn neighbours_keep_to_their_own_lots() -> Result<(), String> {
    let all = kinds();
    let mut wrong = Vec::new();
    for seed in 0..SEEDS {
        let mut rng = Rng::stream(seed, 0x200f5, 2);
        let depth = rng.range(10.5, 16.0);
        let mut tris: Vec<Tri> = Vec::new();
        let mut lots: Vec<(Kind, Vec2, Vec2, f32)> = Vec::new();
        // The front row faces -z from z = 0; the row behind faces +z from z = 2 * depth.
        for (row, facing) in [(0.0, -Vec2::Y), (2.0 * depth, Vec2::Y)] {
            let mut at = 0.0;
            for _ in 0..4 {
                let fits: Vec<Kind> = all
                    .iter()
                    .copied()
                    .filter(|k| k.need().min.y <= depth)
                    .collect();
                let Some(&kind) = rng.pick(&fits) else {
                    continue;
                };
                let need = kind.need();
                let size = Vec2::new(rng.range(need.min.x, need.max.x), depth.min(need.max.y));
                let lot = Lot {
                    size,
                    seed: rng.next_u64(),
                    district: District::ALL
                        .get(seed as usize % District::ALL.len())
                        .copied()
                        .unwrap_or_default(),
                };
                // A lot's corner is at its left as one looks out of its front.
                let corner = if facing.y < 0.0 {
                    Vec2::new(at, row)
                } else {
                    Vec2::new(at + size.x, row)
                };
                let built = build(kind, &lot).placed(Place::of_lot(corner, facing));
                let (lo, hi) = if facing.y < 0.0 {
                    (Vec2::new(at, row), Vec2::new(at + size.x, row + size.y))
                } else {
                    (Vec2::new(at, row - size.y), Vec2::new(at + size.x, row))
                };
                let of = lots.len();
                lots.push((kind, lo, hi, facing.y));
                let parts = Parts::from(built, of);
                tris.extend(parts.tris);
                at += size.x;
            }
        }
        for (of, &(kind, lo, hi, facing)) in lots.iter().enumerate() {
            // 1.5 m over the street at its front, nothing over any other edge.
            let (lo, hi) = if facing < 0.0 {
                (lo - Vec2::new(0.0, 1.5), hi)
            } else {
                (lo, hi + Vec2::new(0.0, 1.5))
            };
            let out = tris
                .iter()
                .filter(|t| t.of == of)
                .flat_map(|t| t.p)
                .filter(|p| {
                    p.x < lo.x - 0.01 || p.x > hi.x + 0.01 || p.z < lo.y - 0.01 || p.z > hi.y + 0.01
                })
                .count();
            if out > 0 {
                wrong.push(format!(
                    "row {seed}: {out} corners of the {} on lot {of} ({lo:.2} to {hi:.2}) are outside it",
                    kind.name()
                ));
            }
        }
        // Between buildings only: each one's own faces are the roof rules' matter.
        let (area, _) = fighting(tris.iter().filter(|t| t.shell), true, |_| false);
        if area > 0.0 {
            wrong.push(format!(
                "row {seed}: {area:.2} m² of two neighbours' faces lie in one plane over each other"
            ));
        }
    }
    if wrong.is_empty() {
        return Ok(());
    }
    for w in wrong.iter().take(20) {
        eprintln!("{w}");
    }
    Err(format!(
        "{} things wrong between neighbours (listed above)",
        wrong.len()
    ))
}

/// Where the city a walk starts in, in the world of the seed `TOWN` (1
/// otherwise), has its buildings within 300 m of the start, and
/// which of the rules above each breaks: a list to take pictures by
/// (`cargo test -- --ignored where_the_town --nocapture`), not a test.
/// Each line: the kind, its lot's seed and size, the middle of its front
/// and the way it looks, how high it stands, how far the street before it
/// is clear, and the rules.
#[test]
#[ignore = "a list to take pictures by"]
fn where_the_town_has_them() {
    let (_, at, plan) = crate::country::town_for_pictures();
    let near: Vec<&crate::country::Stand> = plan
        .stands
        .iter()
        .filter(|s| s.centre().distance(at) < 300.0)
        .collect();
    {
        for s in near.iter().copied() {
            if !secular::is(s.kind) && !Kind::GOTHIC.contains(&s.kind) {
                continue;
            }
            let lot = s.lot;
            let mut found = Found::default();
            let parts = Parts::of(s.kind, &lot);
            let high = parts.tris.iter().map(|t| t.p[0].y).fold(0.0, f32::max);
            if secular::is(s.kind) {
                roof_rules(s.kind, &lot, &mut found);
                chimney_rules(s.kind, &lot, &mut found);
            } else {
                let (area, at) = fighting(
                    parts
                        .tris
                        .iter()
                        .filter(|t| t.shell && t.p.iter().any(|p| p.y >= 3.0)),
                    false,
                    |p| parts.solid_at(p),
                );
                if area > 0.02 {
                    found.add(
                        "faces in one plane over each other above 3 m",
                        s.kind,
                        lot.seed,
                        format!("{area:.2} m², most at {at:.2?}"),
                    );
                }
            }
            let (mid, out) = (s.at(lot.size.x * 0.5, 0.0), s.facing);
            let clear = (1..=20)
                .take_while(|&d| {
                    let p = mid + out * d as f32;
                    near.iter().all(|o| !o.holds(p, 0.0))
                })
                .count();
            let rules: Vec<String> = found
                .0
                .iter()
                .map(|(rule, kinds)| {
                    let what = kinds
                        .values()
                        .flatten()
                        .next()
                        .map_or(String::new(), |w| w.1.clone());
                    format!("{rule} [{what}]")
                })
                .collect();
            eprintln!(
                "SITE {:?} seed {} size {:.1}x{:.1} front {:.1},{:.1} out {:.0},{:.0} yaw {:.0} high {high:.1} clear {clear} | {}",
                s.kind,
                lot.seed,
                lot.size.x,
                lot.size.y,
                mid.x,
                mid.y,
                out.x,
                out.y,
                (-out.y).atan2(-out.x).to_degrees(),
                rules.join("; ")
            );
        }
    }
}
