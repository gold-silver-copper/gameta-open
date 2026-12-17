//! What must hold for every kind of building, over seeds and lot sizes.

use super::*;
use crate::solid::Solid;
use crate::walk::{Walker, Wish, tests::follow};
use seed::Rng;
use std::collections::{HashMap, HashSet};

/// The most lights one building may bring.
const LIGHTS: usize = 96;

/// Lots to build `kind` on: its smallest, its largest, and sizes between,
/// in every district, `n` in all.
fn lots(kind: Kind, n: u64) -> Vec<Lot> {
    let need = kind.need();
    // (`SEEDS` asks for more, when a kind is being worked on: never for
    // fewer than a test needs, a great church's twelve designs.)
    let n = std::env::var("SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .map_or(n, |more: u64| more.max(n));
    (0..n)
        .map(|i| {
            let mut rng = Rng::stream(i, 0x107, 1);
            let t = match i {
                0 => Vec2::ZERO,
                1 => Vec2::ONE,
                _ => Vec2::new(rng.unit(), rng.unit()),
            };
            // A great church's seed deals its design and stone: lot `i`
            // builds design `i % 12` in stone `i % 4`, so any twelve lots
            // build every design.
            let d = i % u64::from(gothic::church::DESIGNS);
            let seed = if matches!(kind, Kind::Cathedral | Kind::Minster) {
                48 * (i / 12 + 1) + 4 * d + d % 4
            } else {
                i + 1
            };
            Lot {
                size: need.min + (need.max - need.min) * t,
                seed,
                district: District::ALL
                    .get(i as usize % District::ALL.len())
                    .copied()
                    .unwrap_or_default(),
            }
        })
        .collect()
}

/// The kinds a run looks at: all, or those named in `KINDS` (by their
/// names, comma separated, a hyphen or a space between words as `--show`
/// takes them) when one is being worked on.
fn kinds() -> Vec<Kind> {
    let only = std::env::var("KINDS").unwrap_or_default();
    let named = |k: &Kind| {
        only.split(',')
            .any(|n| n == k.name() || n == k.name().replace(' ', "-"))
    };
    Kind::ALL
        .iter()
        .chain(Kind::COUNTRY)
        .copied()
        .filter(|k| only.is_empty() || named(k))
        .collect()
}

/// How many lots a test of every kind builds of each kind: of an ordinary
/// one (its smallest, its largest, then sizes between), and of a great
/// church (lot `i` builds design `i % 12` in stone `i % 4`).
#[derive(Clone, Copy)]
struct Count {
    each: u64,
    great: u64,
    /// Whether a ruined abbey is built on its largest lot too, a
    /// minster's: 15 s of processor to build that one ruin.
    minster_in_ruins: bool,
}

impl Count {
    const fn gate(each: u64, great: u64) -> Count {
        Count {
            each,
            great,
            minster_in_ruins: false,
        }
    }

    fn lots(self, kind: Kind) -> Vec<Lot> {
        // (A ruin's lots are as large as a great church's, and it is no
        // design of twelve.)
        let ruin = kind == Kind::RuinedAbbey;
        let n = if great(kind) && !ruin {
            self.great
        } else {
            self.each
        };
        let mut lots = lots(kind, n);
        // (Lot 1 is the largest.)
        if ruin && !self.minster_in_ruins && lots.len() > 1 {
            lots.remove(1);
        }
        lots
    }
}

/// Everything found wrong, told at the end (a few of each kind's, and how many).
#[derive(Default)]
struct Report(Vec<(Kind, String)>);

impl Report {
    fn add(&mut self, kind: Kind, what: String) {
        self.0.push((kind, what));
    }

    fn end(self) -> Result<(), String> {
        if self.0.is_empty() {
            return Ok(());
        }
        let said = self.say();
        eprintln!("{said}");
        Err(format!("{} things wrong (listed above)", self.0.len()))
    }

    fn say(&self) -> String {
        let mut out = format!("{} things wrong:", self.0.len());
        for &kind in Kind::ALL.iter().chain(Kind::COUNTRY) {
            let of: Vec<&String> = self
                .0
                .iter()
                .filter(|(k, _)| *k == kind)
                .map(|(_, w)| w)
                .collect();
            if of.is_empty() {
                continue;
            }
            out += &format!("\n{}: {}", kind.name(), of.len());
            for w in of.iter().take(8) {
                out += &format!("\n    {w}");
            }
        }
        out
    }
}

/// Great buildings take long to walk: fewer of them.
/// How many lots of a great church the slow tests (nothing floats, what is
/// drawn at walking height is solid) build.
const SLOW_GREAT: u64 = gothic::church::DESIGNS as u64;

fn great(kind: Kind) -> bool {
    kind.need().min.y > 60.0
}

fn key(p: Vec3) -> [i32; 3] {
    (p * 2000.0).round().to_array().map(|v| v as i32)
}

/// What a walker meets: the building, and the ground round it (left out
/// where the building goes below it).
pub(crate) fn solid_of(b: &Built, lot: &Lot) -> Solid {
    let at = |x: f32, z: f32| Vec3::new(x, 0.0, z);
    let ground = ground(Vec2::splat(-30.0), lot.size + 30.0, &b.pits)
        .into_iter()
        .flat_map(|(lo, hi)| {
            [
                [at(lo.x, lo.y), at(lo.x, hi.y), at(hi.x, hi.y)],
                [at(lo.x, lo.y), at(hi.x, hi.y), at(hi.x, lo.y)],
            ]
        });
    crate::solid::of(b.stone.triangles().chain(b.glass.triangles()).chain(ground))
}

/// Everywhere a walker can get to from the street, found by trying: a
/// grid of places to stand, each with the place it was reached from.
pub(crate) struct Reach {
    from: HashMap<[i32; 3], ([i32; 3], Vec3)>,
    /// In the order found: nearest the street first.
    found: Vec<[i32; 3]>,
}

const GRID: f32 = 0.4;

impl Reach {
    /// A walker's body fits at `p` (its feet).
    fn fits(solid: &Solid, p: Vec3) -> bool {
        [0.84, 1.16, 1.48]
            .into_iter()
            .all(|h| solid.push(p + Vec3::Y * h, 0.34).is_none())
    }

    fn key(p: Vec3) -> [i32; 3] {
        [
            (p.x / GRID).round() as i32,
            (p.y / 0.3).round() as i32,
            (p.z / GRID).round() as i32,
        ]
    }

    /// From the street before the lot's front (and, for a kind that
    /// stands free, from all round it).
    pub(crate) fn new(solid: &Solid, lot: &Lot, around: bool) -> Reach {
        let mut reach = Reach {
            from: HashMap::new(),
            found: Vec::new(),
        };
        let mut queue = std::collections::VecDeque::new();
        let (nx, nz) = (
            (lot.size.x / GRID) as i32 + 4,
            (lot.size.y / GRID) as i32 + 4,
        );
        let mut starts: Vec<Vec3> = (-4..nx)
            .map(|i| Vec3::new(i as f32 * GRID, 0.0, -5.0 * GRID))
            .collect();
        if around {
            starts.extend((-4..nx).map(|i| Vec3::new(i as f32 * GRID, 0.0, nz as f32 * GRID)));
            for x in [-5, nx] {
                starts.extend((-4..nz).map(|i| Vec3::new(x as f32 * GRID, 0.0, i as f32 * GRID)));
            }
        }
        for p in starts {
            let k = Reach::key(p);
            reach.from.insert(k, (k, p));
            queue.push_back(p);
        }
        while let Some(p) = queue.pop_front() {
            if reach.found.len() > 600_000 {
                break;
            }
            for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let (x, z) = (p.x + dx * GRID, p.z + dz * GRID);
                if x < -2.5 || z < -2.5 || x > lot.size.x + 2.5 || z > lot.size.y + 2.5 {
                    continue;
                }
                let Some(y) = crate::solid::ground(solid, x, z, p.y + 0.45, p.y - 0.6) else {
                    continue;
                };
                let q = Vec3::new(x, y, z);
                let k = Reach::key(q);
                if reach.from.contains_key(&k)
                    || !Reach::fits(solid, q)
                    || !Reach::fits(solid, (p + q) * 0.5 + Vec3::Y * (q.y - p.y).abs() * 0.5)
                {
                    continue;
                }
                reach.from.insert(k, (Reach::key(p), q));
                reach.found.push(k);
                queue.push_back(q);
            }
        }
        reach
    }

    /// The place found that is nearest to `p`.
    fn nearest(&self, p: Vec3) -> Vec3 {
        self.from
            .values()
            .map(|(_, q)| *q)
            .min_by(|a, c| a.distance(p).total_cmp(&c.distance(p)))
            .unwrap_or_default()
    }

    /// The way from the street to the first place found inside the box.
    pub(crate) fn way_into(&self, lo: Vec3, hi: Vec3) -> Option<Vec<Vec3>> {
        let (lo, hi) = (
            lo + Vec3::new(0.3, -0.3, 0.3),
            hi - Vec3::new(0.3, 0.0, 0.3),
        );
        // A place on the room's own floor if there is one (not the top of
        // the stair that leads to it), else near it, else anywhere in its box.
        let within = |above: std::ops::Range<f32>| {
            self.found.iter().find(|k| {
                self.from.get(*k).is_some_and(|(_, p)| {
                    p.cmpge(lo).all() && p.cmple(hi).all() && above.contains(&(p.y - lo.y))
                })
            })
        };
        let end = within(0.2..0.4)
            .or_else(|| within(0.0..0.65))
            .or_else(|| within(0.0..f32::MAX))?;
        let mut way = Vec::new();
        let mut k = *end;
        while let Some(&(before, p)) = self.from.get(&k) {
            way.push(p);
            if before == k {
                break;
            }
            k = before;
        }
        way.reverse();
        Some(way)
    }
}

/// Every piece of stone is closed (each edge is shared by two faces that
/// run along it opposite ways) and right side out (its volume is positive):
/// of the whole building, whose shell's pieces are the shell's own as it
/// stands far from the walker.
#[test]
fn every_piece_is_closed_and_right_side_out() -> Result<(), String> {
    pieces_closed(Count::gate(3, 2))
}

fn pieces_closed(n: Count) -> Result<(), String> {
    let mut report = Report::default();
    for kind in kinds() {
        for lot in n.lots(kind) {
            let b = build(kind, &lot).whole();
            let name = format!("{} of seed {}", kind.name(), lot.seed);
            let tris: Vec<[Vec3; 3]> = b.stone.triangles().collect();
            let in_sheet = |i: u32| b.sheets.iter().any(|s| s.contains(&i));
            let first = b.pieces.first().copied().unwrap_or(0);
            if !(0..first).step_by(3).all(in_sheet) {
                report.add(
                    kind,
                    format!("{name}: stone before the first piece is no sheet"),
                );
            }
            let ends = b
                .pieces
                .iter()
                .skip(1)
                .copied()
                .chain([b.stone.indices.len() as u32]);
            for (n, (&from, to)) in b.pieces.iter().zip(ends).enumerate() {
                if in_sheet(from) || to == from {
                    continue;
                }
                // (shapes/mesh's check: no hole, no edge run twice one way,
                // not wound inward.)
                let piece: Vec<mesh::Tri> = tris
                    .iter()
                    .enumerate()
                    .take(to as usize / 3)
                    .skip(from as usize / 3)
                    .filter(|(i, _)| !in_sheet(*i as u32 * 3))
                    .map(|(_, t)| mesh::flat(*t))
                    .collect();
                if let Some(f) = mesh::check::closed(&piece).first() {
                    report.add(kind, format!("{name}: piece {n}: {f}"));
                }
            }
            // A sheet's faces are wound the way their normals say.
            let mut wrong = 0;
            for (n, t) in b.stone.indices.as_chunks::<3>().0.iter().enumerate() {
                if !in_sheet(n as u32 * 3) {
                    continue;
                }
                let v = t.map(|i| b.stone.vertices.get(i as usize).copied());
                let [Some(a), Some(c), Some(d)] = v else {
                    continue;
                };
                let (pa, pc, pd) = (Vec3::from(a.pos), Vec3::from(c.pos), Vec3::from(d.pos));
                let wound = (pc - pa).cross(pd - pa);
                let said = Vec3::new(
                    f32::from(a.normal[0]),
                    f32::from(a.normal[1]),
                    f32::from(a.normal[2]),
                );
                if wound.length() > 2e-3 && wound.normalize().dot(said.normalize_or_zero()) < -0.5 {
                    wrong += 1;
                }
            }
            if wrong > 0 {
                report.add(
                    kind,
                    format!("{name}: {wrong} faces wound against their normals"),
                );
            }
        }
    }
    report.end()
}

/// Nothing floats: every drawn triangle is joined, through triangles it
/// touches, to one that touches the ground.
#[test]
fn nothing_floats() -> Result<(), String> {
    floats(false, Count::gate(2, 0))
}

/// The same of a great church (the search through one's triangles is long:
/// a test of its own).
#[test]
fn nothing_floats_in_a_great_church() -> Result<(), String> {
    floats(false, Count::gate(0, 1))
}

/// Nor in a shell alone; and a walker stands on its ground floor.
#[test]
fn nothing_floats_in_a_shell() -> Result<(), String> {
    floats(true, Count::gate(2, 0))
}

/// The same of a great church's shell.
#[test]
fn nothing_floats_in_a_great_churchs_shell() -> Result<(), String> {
    floats(true, Count::gate(0, 1))
}

fn floats(shell: bool, n: Count) -> Result<(), String> {
    let mut report = Report::default();
    for kind in kinds() {
        for lot in n.lots(kind) {
            float(kind, &lot, shell, &mut report);
        }
    }
    report.end()
}

fn float(kind: Kind, lot: &Lot, shell: bool, report: &mut Report) {
    let b = build(kind, lot);
    let b = if shell { b } else { b.whole() };
    if shell {
        // Through each door there is a floor to stand on, inside or no inside.
        let solid = solid_of(&b, lot);
        for d in &b.doors {
            if crate::solid::ground(
                &solid,
                d.inside.x,
                d.inside.z,
                d.inside.y + 0.5,
                d.inside.y - 0.5,
            )
            .is_none()
            {
                report.add(
                    kind,
                    format!("seed {}: no floor in the shell at {}", lot.seed, d.inside),
                );
            }
        }
    }
    let tris: Vec<[Vec3; 3]> = b
        .stone
        .triangles()
        .chain(b.trim.triangles())
        .chain(b.glass.triangles())
        .collect();
    // Triangles are joined when they have points in the same 0.4 m cell or
    // in cells next to each other (a point every 0.3 m over each triangle).
    // So the cells a triangle's points fall in are joined to each other and
    // to their occupied neighbours, and a triangle floats when its cells are
    // joined to no cell of a triangle that touches the ground. Each cell is
    // visited once, however many triangles share it.
    let cell = |p: Vec3| (p / 0.4).floor().to_array().map(|v| v as i32);
    let mut index: HashMap<[i32; 3], usize> = HashMap::new();
    let mut parent: Vec<usize> = Vec::new();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while let Some(&up) = parent.get(i) {
            if up == i {
                break;
            }
            let above = parent.get(up).copied().unwrap_or(up);
            if let Some(slot) = parent.get_mut(i) {
                *slot = above;
            }
            i = up;
        }
        i
    }
    let join = |parent: &mut Vec<usize>, a: usize, b: usize| {
        let (ra, rb) = (root(parent, a), root(parent, b));
        if let Some(slot) = parent.get_mut(ra) {
            *slot = rb;
        }
    };
    // Each triangle's first cell, by which it is found again.
    let mut first: Vec<usize> = Vec::with_capacity(tris.len());
    for t in &tris {
        let n = ((t[1] - t[0]).length().max((t[2] - t[0]).length()) / 0.3)
            .ceil()
            .max(1.0) as usize;
        let mut mine: Option<usize> = None;
        for i in 0..=n {
            for j in 0..=n - i {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                let c = cell(t[0] + (t[1] - t[0]) * u + (t[2] - t[0]) * v);
                let k = *index.entry(c).or_insert_with(|| {
                    parent.push(parent.len());
                    parent.len() - 1
                });
                match mine {
                    None => mine = Some(k),
                    Some(m) => join(&mut parent, m, k),
                }
            }
        }
        first.push(mine.unwrap_or(0));
    }
    let occupied: Vec<([i32; 3], usize)> = index.iter().map(|(c, k)| (*c, *k)).collect();
    for (c, k) in occupied {
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(&n) = index.get(&[c[0] + dx, c[1] + dy, c[2] + dz]) {
                        join(&mut parent, k, n);
                    }
                }
            }
        }
    }
    let grounded: HashSet<usize> = tris
        .iter()
        .zip(&first)
        .filter(|(t, _)| t.iter().any(|p| p.y < 0.1))
        .map(|(_, k)| root(&mut parent, *k))
        .collect();
    let adrift_at: Vec<usize> = (0..tris.len())
        .filter(|i| {
            let k = first.get(*i).copied().unwrap_or(0);
            !grounded.contains(&root(&mut parent, k))
        })
        .collect();
    let adrift: Vec<&[Vec3; 3]> = adrift_at.iter().filter_map(|i| tris.get(*i)).collect();
    if std::env::var("TRACE").is_ok_and(|t| !t.is_empty()) {
        // Each thing adrift: how many triangles, of what, its box.
        let kinds: Vec<(u8, u8)> = [(0, &b.stone), (1, &b.trim), (2, &b.glass)]
            .into_iter()
            .flat_map(|(n, m)| {
                m.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(move |t| (n, m.vertices.get(t[0] as usize).map_or(0, |v| v.mat[0])))
            })
            .collect();
        let mut things: HashMap<usize, (usize, (u8, u8), Vec3, Vec3)> = HashMap::new();
        for &i in &adrift_at {
            let r = root(&mut parent, first.get(i).copied().unwrap_or(0));
            let k = kinds.get(i).copied().unwrap_or_default();
            let thing = things.entry(r).or_insert((0, k, Vec3::MAX, Vec3::MIN));
            thing.0 += 1;
            for p in tris.get(i).into_iter().flatten() {
                (thing.2, thing.3) = (thing.2.min(*p), thing.3.max(*p));
            }
        }
        let mut things: Vec<(usize, (u8, u8), Vec3, Vec3)> = things.into_values().collect();
        things.sort_by(|a, c| {
            a.2.to_array()
                .partial_cmp(&c.2.to_array())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for (n, k, lo, hi) in things.iter().take(60) {
            eprintln!(
                "  {} seed {}: adrift {n} triangles (mesh {}, mat {}) {lo:.1}..{hi:.1}",
                kind.name(),
                lot.seed,
                k.0,
                k.1
            );
        }
    }
    if !adrift.is_empty() {
        // Where: the 4 m cells that hold most of them.
        let mut cells: HashMap<[i32; 3], usize> = HashMap::new();
        for t in &adrift {
            *cells
                .entry((t[0] / 4.0).floor().to_array().map(|v| v as i32 * 4))
                .or_default() += 1;
        }
        let mut cells: Vec<([i32; 3], usize)> = cells.into_iter().collect();
        cells.sort_by_key(|c| (std::cmp::Reverse(c.1), c.0));
        cells.truncate(6);
        report.add(
            kind,
            format!(
                "seed {}: {} triangles float, most in the 4 m cells at {cells:?}",
                lot.seed,
                adrift.len()
            ),
        );
    }
}

/// Points all over a triangle, `step` apart at most.
fn points(t: [Vec3; 3], step: f32) -> impl Iterator<Item = Vec3> {
    let n = ((t[1] - t[0]).length().max((t[2] - t[0]).length()) / step)
        .ceil()
        .max(1.0) as usize;
    (0..=n).flat_map(move |i| {
        (0..=n - i).map(move |j| {
            let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
            t[0] + (t[1] - t[0]) * u + (t[2] - t[0]) * v
        })
    })
}

/// You collide with what is drawn. Of what is only drawn (window panes,
/// water, flames, fine ironwork, a timber frame's posts on their wall)
/// nothing stands where a walker walks through it: no point of it is in
/// the way of a body standing on a floor the walker can walk to, from the
/// knee (0.3 m over that floor) to the head (1.8 m).
///
/// What may be drawn and not solid, by rule:
/// - anything higher than a head over the floor under it, or lower than a knee;
/// - a thing within 5 cm of something solid (a pane on its wall, a band
///   on its chest): the walker is stopped by that;
/// - a thing inside or under something low enough to step onto (a chest,
///   a bed): the walker stands on that;
/// - small things (no edge of the triangle 0.35 m long): a candle, a jar on a shelf;
/// - water and flame, which have no body: one wades through a basin's
///   water (its rim and floor are solid), and a fire is light;
/// - cloth, which gives way: one pushes past a hanging, and a palace's
///   hidden room is behind one;
/// - where no body fits, or no walker gets to (a ledge, an altar's top).
#[test]
fn what_is_drawn_at_walking_height_is_solid() -> Result<(), String> {
    drawn_is_solid(Count::gate(2, 0))
}

/// The same in a great church (where a walker gets to takes long to find:
/// a test of its own).
#[test]
fn what_is_drawn_at_walking_height_in_a_great_church_is_solid() -> Result<(), String> {
    drawn_is_solid(Count::gate(0, 1))
}

fn drawn_is_solid(n: Count) -> Result<(), String> {
    const KNEE: f32 = 0.3;
    const HEAD: f32 = 1.8;
    const PROUD: f32 = 0.05;
    const SMALL: f32 = 0.35;
    const YIELDS: [u8; 3] = [
        gothic::stone::mat::WATER,
        gothic::stone::mat::GLOW,
        gothic::stone::mat::CLOTH,
    ];
    let mut report = Report::default();
    for kind in kinds() {
        for lot in n.lots(kind) {
            let b = build(kind, &lot).whole();
            let solid = solid_of(&b, &lot);
            // Each point a body could be at: its material, where, the floor under it.
            let mut met: Vec<(u8, Vec3, f32)> = Vec::new();
            for tri in b.trim.indices.as_chunks::<3>().0 {
                let [Some(v0), Some(v1), Some(v2)] = tri.map(|i| b.trim.vertices.get(i as usize))
                else {
                    continue;
                };
                let t = [v0, v1, v2].map(|v| Vec3::from(v.pos));
                let long = (t[1] - t[0])
                    .length()
                    .max((t[2] - t[1]).length())
                    .max((t[0] - t[2]).length());
                if long < SMALL || YIELDS.contains(&v0.mat[0]) {
                    continue;
                }
                for p in points(t, 0.25) {
                    if solid.push(p, PROUD).is_some() {
                        continue;
                    }
                    let Some(floor) =
                        crate::solid::ground(&solid, p.x, p.z, p.y + 0.01, p.y - HEAD)
                    else {
                        continue;
                    };
                    if p.y - floor >= KNEE
                        && Reach::fits(&solid, Vec3::new(p.x, floor, p.z))
                        && crate::solid::ground(&solid, p.x, p.z, floor + 0.5, p.y).is_none()
                    {
                        met.push((v0.mat[0], p, floor));
                    }
                }
            }
            if met.is_empty() {
                continue;
            }
            // Where a walker gets to (looked for only now: it takes long).
            let reach = Reach::new(&solid, &lot, kind.stands_free());
            met.retain(|&(_, p, floor)| {
                let k = Reach::key(Vec3::new(p.x, floor, p.z));
                (-1..=1).any(|dx| {
                    (-1..=1).any(|dy| {
                        (-1..=1)
                            .any(|dz| reach.from.contains_key(&[k[0] + dx, k[1] + dy, k[2] + dz]))
                    })
                })
            });
            // By material: how many points a walker passes through, the
            // first with the floor under it, and the box they are in.
            let mut through: std::collections::BTreeMap<u8, (usize, Vec3, f32, Vec3, Vec3)> =
                Default::default();
            for (m, p, floor) in met {
                let e = through.entry(m).or_insert((0, p, floor, p, p));
                (e.0, e.3, e.4) = (e.0 + 1, e.3.min(p), e.4.max(p));
            }
            for (m, (n, first, floor, lo, hi)) in through {
                report.add(
                    kind,
                    format!(
                        "seed {}: a walker passes through what is drawn of material {m} at {n} points in {lo:.2}..{hi:.2}, the first {first:.2} over the floor at {floor:.2}",
                        lot.seed
                    ),
                );
            }
        }
    }
    report.end()
}

/// Walks `w` to each point of `way` in turn, to within a hand's breadth.
pub(crate) fn closely(w: &mut Walker, solid: &Solid, way: &[Vec3]) -> Result<(), String> {
    for (i, &to) in way.iter().enumerate() {
        let mut steps = 0;
        loop {
            let d = (to - w.pos()).with_y(0.0);
            // Not left below a point it had to climb to; a step's edge may hold
            // it a little above one it comes down to.
            if d.length() < 0.2 && (-0.5..0.25).contains(&(to.y - w.pos().y)) {
                break;
            }
            if steps > 900 {
                return Err(format!(
                    "stopped at {:.2} on the way to point {i} at {to:.2}",
                    w.pos()
                ));
            }
            w.on.yaw = f64::from(d.x.atan2(-d.z));
            let wish = Wish {
                go: Vec2::Y * (d.length() * 2.5).clamp(0.25, 1.0),
                run: false,
                jump: false,
            };
            w.step(solid, &wish);
            steps += 1;
        }
    }
    Ok(())
}

/// A gateway's arch is pointed: over where it springs from its jambs it
/// rises well over its half width (a round arch rises just its half width:
/// measured 2 cm in from the jambs, 0.96 of it). On twelve lots of each
/// kind of gateway (a castle's barbican among them).
#[test]
fn a_gateways_arch_is_pointed() -> Result<(), String> {
    let mut report = Report::default();
    for kind in [Kind::Gatehouse, Kind::Postern, Kind::Barbican] {
        for lot in lots(kind, 12) {
            let solid = solid_of(&build(kind, &lot), &lot);
            let mid = lot.size.x * 0.5;
            // (In the open, not in the stone: the height from 1 m up to the arch.)
            let open = |x: f32| {
                let at = Vec3::new(x, 1.0, 0.5);
                solid
                    .push(at, 0.05)
                    .is_none()
                    .then(|| solid.headroom(at))
                    .flatten()
            };
            // Out from the middle to the jambs, in steps of 2 cm.
            let mut hw = 0.0;
            while open(mid + hw + 0.02).is_some() && open(mid - hw - 0.02).is_some() {
                hw += 0.02;
            }
            let apex = open(mid).unwrap_or(0.0);
            let spring = open(mid + hw - 0.02)
                .unwrap_or(0.0)
                .min(open(mid - hw + 0.02).unwrap_or(0.0));
            let rise = apex - spring;
            if hw < 1.0 || rise < 1.2 * hw {
                report.add(
                    kind,
                    format!(
                        "its arch {:.2} m wide rises {rise:.2} m over its spring",
                        hw * 2.0
                    ),
                );
            }
        }
    }
    report.end()
}

/// A kind the town places by its front alone ([`front_door`]) has one
/// door, in its front, its way starting [`DOOR_OUT`] before it.
#[test]
fn a_row_buildings_one_door_is_in_its_front() -> Result<(), String> {
    let mut report = Report::default();
    for kind in kinds().into_iter().filter(|k| front_door(*k)) {
        for lot in lots(kind, 4) {
            let doors = build(kind, &lot).doors;
            let front = |d: &Door| {
                (d.outside.z + DOOR_OUT).abs() < 1e-3
                    && (0.0..=lot.size.x).contains(&d.outside.x)
                    && d.inside.z > 0.0
            };
            if doors.len() != 1 || !doors.iter().all(front) {
                report.add(
                    kind,
                    format!("its doors on a lot {:?}: {doors:?}", lot.size),
                );
            }
        }
    }
    report.end()
}

/// Kinds that are no building to go into.
fn open_work(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Wall
            | Kind::WallTower
            | Kind::Postern
            | Kind::Cross
            | Kind::Garden
            | Kind::Well
            | Kind::Fountain
            | Kind::Bridge
            | Kind::SteppingStones
            | Kind::Shrine
            | Kind::Gallows
    )
}

/// The real walker gets through every door, and from the street into
/// every room (up every stair, to every belfry, down to every crypt),
/// and stands in the room at the end. Where the builder gives no way,
/// one is looked for. On two lots of every kind (its smallest and its
/// largest: each kind's lots are costly to walk), a parish church among
/// them, but cathedrals and minsters, which
/// [`great_churches_of_every_sort_are_walked`] walks the same way.
#[test]
fn every_door_and_room_is_walked() -> Result<(), String> {
    doors_and_rooms_walked(Count::gate(2, 0))
}

/// `n.great` lots of a cathedral and of a minster, `n.each` of every
/// other kind (a parish church's lot is large, and it is one of these).
fn doors_and_rooms_walked(n: Count) -> Result<(), String> {
    let mut report = Report::default();
    for kind in kinds() {
        let lots = if matches!(kind, Kind::Cathedral | Kind::Minster) {
            lots(kind, n.great)
        } else {
            Count { great: n.each, ..n }.lots(kind)
        };
        if kind == Kind::ParishChurch {
            assert_eq!(lots.len() as u64, n.each, "parish churches to walk");
        }
        for lot in lots {
            walk(kind, &lot, &mut report);
        }
    }
    report.end()
}

/// A parish church's west tower standing alone (a bell tower, a
/// monastery's tower) is climbed to its chamber and its belfry whatever
/// its width: every single-tower plan of a sweep through the widths
/// parish towers come in, not only those the towns' seeds draw. Every
/// eighth plan of the sweep's 1600 (some in every half metre of width).
#[test]
fn a_tower_standing_alone_is_climbed_at_every_width() -> Result<(), String> {
    towers_climbed(8)
}

/// Every `step`th of 1600 plans; all of them (`step` 1) are a fine sweep:
/// many towers in every tenth of a metre.
fn towers_climbed(step: usize) -> Result<(), String> {
    use gothic::church::{Plan, West};
    let mut report = Report::default();
    let mut widths = Vec::new();
    for k in (0..1600u32).step_by(step) {
        let plan = Plan::parish(k.wrapping_mul(0x9e37_79b9));
        let Some(side) = plan.towers.first().map(|t| t.side) else {
            continue;
        };
        if plan.west != West::Single {
            continue;
        }
        widths.push(side);
        let (b, size) = super::court::tower_alone(&plan);
        let lot = Lot {
            size,
            seed: u64::from(k),
            district: District::default(),
        };
        let b = b.whole();
        let solid = solid_of(&b, &lot);
        let name = format!("a tower {side:.3} m wide (plan {k})");
        let mut reach = None;
        for r in b
            .rooms
            .iter()
            .filter(|r| matches!(r.kind, RoomKind::TowerChamber | RoomKind::Belfry))
        {
            reached(
                Kind::BellTower,
                &name,
                &lot,
                &solid,
                r,
                &mut reach,
                &mut report,
            );
        }
    }
    // (The sweep is wide, and all of it fine: five towers and more in
    // every tenth of a metre from the narrowest to the widest; of every
    // `step`th plan, one and more in every half metre.)
    let (lo, hi) = widths
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &w| (lo.min(w), hi.max(w)));
    let (band, least) = if step == 1 { (1, 5) } else { (5, 1) };
    let thin = ((lo * 10.0) as i32..(hi * 10.0) as i32)
        .step_by(band)
        .map(|d| d as f32 / 10.0)
        .filter(|d| {
            let wide = band as f32 / 10.0;
            widths.iter().filter(|&&w| w >= *d && w < d + wide).count() < least
        })
        .collect::<Vec<_>>();
    if !thin.is_empty() {
        report.add(
            Kind::BellTower,
            format!(
                "the sweep has fewer than {least} towers in the {} m from {thin:?}",
                band as f32 / 10.0
            ),
        );
    }
    eprintln!("{} towers from {lo:.2} to {hi:.2} m wide", widths.len());
    report.end()
}

/// A tower standing alone (a bell tower, a monastery's) ends in a real
/// spire: what it is built to rises a third again over its belfry's
/// walls at least.
#[test]
fn a_tower_standing_alone_has_a_real_spire() -> Result<(), String> {
    let mut report = Report::default();
    for kind in [Kind::BellTower, Kind::Monastery] {
        for lot in lots(kind, 24) {
            let b = build(kind, &lot);
            let top = [&b.stone, &b.trim]
                .iter()
                .flat_map(|m| m.vertices.iter())
                .fold(f32::MIN, |y, v| y.max(v.pos[1]));
            for r in b.rooms.iter().filter(|r| r.kind == RoomKind::Belfry) {
                if top < r.hi.y * 4.0 / 3.0 {
                    report.add(
                        kind,
                        format!(
                            "{} of seed {}: built to {top:.1} m, its belfry's walls to {:.1} m",
                            kind.name(),
                            lot.seed,
                            r.hi.y
                        ),
                    );
                }
            }
        }
    }
    report.end()
}

/// A castle's wall walk goes on through its corner towers: from the front
/// wall's walk, in at a tower's door, across its floor and out onto the
/// side wall's walk.
#[test]
fn a_castles_walk_goes_through_its_towers() -> Result<(), String> {
    let mut report = Report::default();
    let t = super::keep::T;
    for lot in lots(Kind::Castle, 6) {
        let b = build(Kind::Castle, &lot).whole();
        let solid = solid_of(&b, &lot);
        // (Down onto the front wall's walk, clear of its towers.)
        let mut walker = Walker::new(Vec3::new(9.0, 14.0, t * 0.6), 0.0);
        for _ in 0..240 {
            walker.step(&solid, &Wish::default());
        }
        let y = walker.pos().y;
        let way = [
            Vec3::new(3.0, y, t * 0.6),
            Vec3::new(t * 0.6, y, 3.0),
            Vec3::new(t * 0.6, y, 9.0),
        ];
        if let Err(e) = follow(&mut walker, &solid, &way, false) {
            report.add(
                Kind::Castle,
                format!("castle of seed {}, walk at {y:.1}: {e}", lot.seed),
            );
        }
    }
    report.end()
}

/// A castle is walked whole by one walker: from outside its gatehouse
/// across the bailey into a hollow corner tower, up the stair inside it to
/// its turret chamber, out at the tower's door onto the curtain's walk,
/// along it and through the next tower's doors onto the back wall's walk;
/// back the same way and down; then down into the keep's dungeon, and up
/// every storey of the keep to its roof.
#[test]
fn a_castle_is_walked_from_its_gate_up_a_tower_round_its_walls_down_to_its_dungeon_and_up_its_keep()
-> Result<(), String> {
    let t = super::keep::T;
    let mut report = Report::default();
    for lot in lots(Kind::Castle, 3) {
        let name = format!("castle of seed {}", lot.seed);
        let b = build(Kind::Castle, &lot).whole();
        let solid = solid_of(&b, &lot);
        let room = |name: &str| {
            b.rooms
                .iter()
                .find(|r| r.name == name)
                .ok_or(format!("a castle without {name}"))
        };
        let within = |r: &Room, p: Vec3| {
            p.cmpge(r.lo - Vec3::splat(0.4)).all() && p.cmple(r.hi + Vec3::splat(0.4)).all()
        };
        let (turret, vault, roof) = (
            room(super::keep::TOWER_ROOMS.1)?,
            room(super::keep::VAULT)?,
            room("the keep's roof")?,
        );
        let walk = || -> Result<(), String> {
            // In at the gate, into the tower, up its stair.
            let up = &turret.way;
            let mut walker = Walker::new(up.first().copied().unwrap_or_default(), 0.0);
            follow(&mut walker, &solid, up, false).map_err(|e| format!("up the tower: {e}"))?;
            let y = walker.pos().y;
            if !(walker.grounded() && within(turret, walker.pos()) && y > 5.5) {
                return Err(format!("the tower's stair ends at {}", walker.pos()));
            }
            // Out at its side door, along the left wall's walk, in at the
            // back tower's door, across its floor, out onto the back wall's.
            let d = lot.size.y;
            let round = [
                Vec3::new(t * 0.6, y, 3.0),
                Vec3::new(t * 0.6, y, 9.5),
                Vec3::new(t * 0.6, y, d - 9.5),
                Vec3::new(t * 0.6, y, d - 3.0),
                Vec3::new(3.0, y, d - t * 0.6),
                Vec3::new(9.5, y, d - t * 0.6),
            ];
            follow(&mut walker, &solid, &round, false)
                .map_err(|e| format!("round the walk: {e}"))?;
            if !(walker.grounded() && (walker.pos().y - y).abs() < 0.3) {
                return Err(format!("the walk leads to {}", walker.pos()));
            }
            // Back, and down the tower to the gate.
            let back: Vec<Vec3> = round
                .iter()
                .rev()
                .skip(1)
                .chain(up.iter().rev())
                .copied()
                .collect();
            follow(&mut walker, &solid, &back, false).map_err(|e| format!("back down: {e}"))?;
            // Down to the dungeon, through the door at its stair's foot
            // into its vaulted chamber (well inside it: not the lobby
            // before the door, nor the doorway), and back to the street,
            // then up the keep to its roof: by ways looked for from the
            // street, as a walker finds them.
            let reach = Reach::new(&solid, &lot, true);
            let down = reach
                .way_into(vault.lo, vault.hi)
                .ok_or("no way into the dungeon's vault")?;
            closely(&mut walker, &solid, &down).map_err(|e| format!("to the dungeon: {e}"))?;
            let p = walker.pos();
            let inside =
                p.x > vault.lo.x && p.x < vault.hi.x && p.z > vault.lo.z && p.z < vault.hi.z;
            if !(walker.grounded() && inside && (p.y - vault.lo.y).abs() < 0.3 && p.y < -2.0) {
                return Err(format!("the dungeon's stair and door lead to {p}"));
            }
            let out: Vec<Vec3> = down.iter().rev().copied().collect();
            closely(&mut walker, &solid, &out).map_err(|e| format!("out of the dungeon: {e}"))?;
            let climb = reach
                .way_into(roof.lo, roof.hi)
                .ok_or("no way to the keep's roof")?;
            closely(&mut walker, &solid, &climb).map_err(|e| format!("up the keep: {e}"))?;
            if !(walker.grounded() && within(roof, walker.pos()) && walker.pos().y > y + 3.0) {
                return Err(format!("the keep's stairs end at {}", walker.pos()));
            }
            Ok(())
        };
        if let Err(e) = walk() {
            report.add(Kind::Castle, format!("{name}: {e}"));
        }
    }
    report.end()
}

/// How much of a keep's roof is there: of the floor of `roof` (the room
/// on it), the share under stone that faces up at its level.
fn roofed(b: &Built, roof: &Room) -> f32 {
    let mut covered = 0.0;
    for t in b.stone.indices.as_chunks::<3>().0 {
        let [Some(a), Some(c), Some(d)] = t.map(|i| b.stone.vertices.get(i as usize)) else {
            continue;
        };
        let [a, c, d] = [a, c, d].map(|v| Vec3::from(v.pos));
        let mid = (a + c + d) / 3.0;
        let n = (c - a).cross(d - a);
        let flat = n.y > 0.0 && n.x.abs() + n.z.abs() < 1e-3 * n.y;
        let on = (mid.y - roof.lo.y).abs() < 0.05
            && mid.x > roof.lo.x
            && mid.x < roof.hi.x
            && mid.z > roof.lo.z
            && mid.z < roof.hi.z;
        if flat && on {
            covered += n.y * 0.5;
        }
    }
    let size = roof.hi - roof.lo;
    covered / (size.x * size.z)
}

/// A ruined castle's keep is open to the sky: where its keep's roof was
/// (the roof of the keep its ruin is made of, at its height over its
/// inner faces) no slab of stone is left, on any of eight lots, however
/// high its walls still stand (measured against the same keep standing,
/// whose roof covers its top but for its stair's hatch); and a ruin has no
/// roof to walk on.
#[test]
fn a_ruined_castles_keep_has_no_roof() -> Result<(), String> {
    let mut report = Report::default();
    let named = |b: &Built| b.rooms.iter().find(|r| r.kind == RoomKind::Roof).cloned();
    for lot in lots(Kind::RuinedCastle, 8) {
        let standing = build(Kind::Keep, &lot).whole();
        // (The ruin's own keep before it fell, as high as any of it stands.)
        let (fell, _) = super::keep::broken(&lot, &|_| 1.0);
        let ruin = build(Kind::RuinedCastle, &lot).whole();
        let (Some(was), Some(roof)) = (named(&standing), named(&fell)) else {
            return Err(format!(
                "seed {}: a keep with no roof to its name",
                lot.seed
            ));
        };
        let whole = roofed(&standing, &was);
        if whole < 0.8 {
            return Err(format!(
                "seed {}: a standing keep's roof covers {whole:.2} of its top",
                lot.seed
            ));
        }
        for (what, b) in [("as it fell", fell.whole()), ("in ruins", ruin)] {
            let left = roofed(&b, &roof);
            if left > 0.05 {
                report.add(
                    Kind::RuinedCastle,
                    format!(
                        "seed {}, {what}: {left:.2} of the keep's roof at {:.1} m is there",
                        lot.seed, roof.lo.y
                    ),
                );
            }
            if named(&b).is_some() && what == "in ruins" {
                report.add(
                    Kind::RuinedCastle,
                    format!("seed {}: a roof to walk on", lot.seed),
                );
            }
        }
    }
    report.end()
}

/// The fort kit's four materials (cobbles, slate, a door's planks, timber
/// framing) are each drawn by a texture of their own name whose every
/// texel is one of the palette's 64 colours; no two kinds of face share a
/// number; and a castle is built of them: slate on its roofs, cobbles in
/// its bailey, planks on its doors (a keep on its crag has slate and
/// planks, and earth underfoot).
#[test]
fn the_fort_kits_materials_are_drawn_from_the_palette() {
    use crate::render::pixel::{CLEAR, KINDS, LAYERS, PALETTE, SIZE, textures};
    use gothic::stone::mat;
    let all = textures();
    for (kind, name) in [
        (mat::COBBLES, "COBBLES"),
        (mat::SLATE, "SLATE"),
        (mat::DOOR, "DOOR"),
        (mat::TIMBER, "TIMBER"),
    ] {
        let layers: Vec<&str> = KINDS
            .iter()
            .filter(|(k, _)| *k == kind)
            .map(|(_, n)| *n)
            .collect();
        assert_eq!(layers, [name], "what draws kind {kind}");
        let texture = LAYERS
            .iter()
            .position(|l| *l == name)
            .and_then(|at| all.get(at));
        let Some(texture) = texture else {
            panic!("{name} is no texture");
        };
        assert_eq!(texture.texels.len(), SIZE * SIZE, "{name}");
        assert!(
            texture
                .texels
                .iter()
                .all(|&c| c != CLEAR && (c as usize) < PALETTE.len()),
            "{name} has a texel that is no palette colour"
        );
        // (A texture, not a flat colour.)
        let colours: HashSet<u8> = texture.texels.iter().copied().collect();
        assert!(
            colours.len() >= 3,
            "{name} is drawn in {} colours",
            colours.len()
        );
    }
    let numbers: HashSet<u8> = KINDS.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        numbers.len(),
        KINDS.len(),
        "two kinds of face share a number"
    );
    for (kind, of) in [
        (Kind::Castle, vec![mat::SLATE, mat::COBBLES, mat::DOOR]),
        (Kind::Keep, vec![mat::SLATE, mat::DOOR, mat::DIRT]),
    ] {
        for lot in lots(kind, 2) {
            let b = build(kind, &lot).whole();
            // (A crag's keep has turrets, and so slate, only now and then.)
            for m in &of {
                let built = b.stone.vertices.iter().any(|v| v.mat[0] == *m);
                assert!(
                    built || (kind == Kind::Keep && *m == mat::SLATE),
                    "{} of seed {} has nothing of kind {m}",
                    kind.name(),
                    lot.seed
                );
            }
            let cobbled = b.stone.vertices.iter().any(|v| v.mat[0] == mat::COBBLES);
            assert_eq!(cobbled, kind == Kind::Castle, "{}'s cobbles", kind.name());
        }
    }
}

/// A flame in a room indoors is drawn with the inside (`Built::inside`),
/// which comes in round the walker at 185 m, not with the shell at 384 m:
/// a flame no one can see from out there takes no turn at its shadows.
#[test]
fn a_flame_indoors_is_drawn_with_the_inside() -> Result<(), String> {
    flames_indoors(Count::gate(2, 2))
}

fn flames_indoors(n: Count) -> Result<(), String> {
    let mut report = Report::default();
    for kind in kinds() {
        for lot in n.lots(kind) {
            let b = build(kind, &lot);
            for l in &b.lights {
                if b.rooms.iter().any(|r| r.kind.indoors() && r.holds(l.pos)) {
                    report.add(
                        kind,
                        format!(
                            "{} of seed {}: a flame at {} in a room drawn with the shell",
                            kind.name(),
                            lot.seed,
                            l.pos
                        ),
                    );
                }
            }
        }
    }
    report.end()
}

/// Lots as the towns hand them out (their sizes, districts and seeds are
/// not the tests' own): of the city a walk starts in and of the town
/// nearest it, for the worlds `seeds`, every `every`th lot, the wall's
/// towers and gatehouses among them, and of each city's great kinds one
/// each. (Before the towns grew it was nine wards of the grid plan round
/// the start; a grown city and the town beside it are what the world
/// holds there now.)
fn town_lots(seeds: std::ops::RangeInclusive<u32>, every: usize) -> Vec<(u32, Kind, Lot, Vec2)> {
    let mut out = Vec::new();
    for seed in seeds {
        let country = crate::country::Country::new(seed);
        let (start, _) = country.start();
        let at = Vec2::new(start.x, start.z);
        let home = crate::land::tile_of(at);
        // (The town nearest the city, in the tiles round it.)
        let near = (-1..=1)
            .flat_map(|j| (-1..=1).map(move |i| (home.0 + i, home.1 + j)))
            .filter(|&t| t != home)
            .filter_map(|t| country.land.town(t))
            .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
        let mut greats = HashSet::new();
        let mut nth = 0;
        for t in [Some(home), near.map(|n| crate::land::tile_of(n.at))]
            .into_iter()
            .flatten()
        {
            let plan = country.plan(t);
            for town in &plan.towns {
                for s in &town.stands {
                    nth += 1;
                    if if great(s.kind) {
                        greats.insert(s.kind)
                    } else {
                        nth % every == 0
                    } {
                        out.push((seed, s.kind, s.lot, s.centre()));
                    }
                }
            }
        }
    }
    out
}

/// How far past a door's inside point, and before a stair's foot or head,
/// the way straight on stays clear.
const CLEAR: f32 = 0.8;

/// One site of the town: its doors walked straight through, its stairs
/// straight up and down, its upper floors and cellars reached on foot.
/// Returns how many doors, stairs and such rooms it has.
fn through_site(town: u32, site: &(u32, Kind, Lot, Vec2), report: &mut Report) -> [usize; 3] {
    let (kind, lot) = (site.1, site.2);
    let b = build(kind, &lot).whole();
    let solid = solid_of(&b, &lot);
    let name = format!(
        "town {town}, {} at {:.1} (lot {:.2}, {:?}, seed {})",
        kind.name(),
        site.3,
        lot.size,
        lot.district,
        lot.seed
    );
    for (i, d) in b.doors.iter().enumerate() {
        let mut walker = Walker::new(d.outside, 0.0);
        if let Err(e) = closely(&mut walker, &solid, &[d.inside]) {
            report.add(kind, format!("{name}, door {i}: {e}"));
            continue;
        }
        if !(walker.grounded() && (walker.pos().y - d.inside.y).abs() < 0.3) {
            report.add(
                kind,
                format!("{name}, door {i}: inside at {}", walker.pos()),
            );
            continue;
        }
        let on = (d.inside - d.outside).with_y(0.0).normalize_or_zero();
        if let Err(e) = closely(&mut walker, &solid, &[d.inside + on * CLEAR]) {
            report.add(
                kind,
                format!("{name}, door {i}: something stands in the way inside: {e}"),
            );
        }
    }
    for (i, f) in b.stairs.iter().enumerate() {
        let on = (f.inside - f.outside).with_y(0.0).normalize_or_zero();
        // From before its foot to its head, and from behind its head to its foot.
        for (what, from, to) in [
            ("up", f.outside - on * CLEAR, f.inside),
            ("down", f.inside + on * CLEAR, f.outside),
        ] {
            let mut walker = Walker::new(from, 0.0);
            let walked = closely(&mut walker, &solid, &[to]);
            if let Err(e) = walked {
                report.add(kind, format!("{name}, stair {i} {what}: {e}"));
            } else if (walker.pos().y - to.y).abs() > 0.5 {
                report.add(
                    kind,
                    format!("{name}, stair {i} {what}: ended at {}", walker.pos()),
                );
            }
        }
    }
    let mut reach = None;
    let off_the_street: Vec<&Room> = b
        .rooms
        .iter()
        .filter(|r| r.lo.y > 1.0 || r.lo.y < -0.5)
        .collect();
    for r in &off_the_street {
        reached(kind, &name, &lot, &solid, r, &mut reach, report);
    }
    [b.doors.len(), b.stairs.len(), off_the_street.len()]
}

/// On the lots the town really hands out: the real walker goes through
/// every door in a straight line from just outside to just inside and
/// stands on the floor there, and nothing (a table, a bench, a chest)
/// stands within [`CLEAR`] of the door inside. It climbs every stair
/// straight from [`CLEAR`] before its foot and comes straight down from
/// [`CLEAR`] behind its head; and it reaches every upper floor and cellar
/// on foot from the street. Every eighth lot of the city world 1 starts in
/// and of the town nearest it.
#[test]
fn every_door_of_the_towns_lots_is_walked_straight_through() -> Result<(), String> {
    towns_lots_walked(1..=1, 8, 20)
}

/// [`town_lots`] walked through; `least` doors, stairs and upper floors
/// or cellars at the least.
fn towns_lots_walked(
    seeds: std::ops::RangeInclusive<u32>,
    every: usize,
    least: usize,
) -> Result<(), String> {
    let lots = town_lots(seeds, every);
    let walked = work::par_map(&lots, &work::Budget::process(), |site| {
        let mut report = Report::default();
        let n = through_site(site.0, site, &mut report);
        (report.0, n)
    });
    let (mut found, mut seen) = (Vec::new(), [0; 3]);
    for (made, site) in walked.into_iter().zip(&lots) {
        match made {
            Ok((wrong, n)) => {
                found.extend(wrong);
                seen = [seen[0] + n[0], seen[1] + n[1], seen[2] + n[2]];
            }
            Err(_) => found.push((site.1, format!("town {}: the walk panicked", site.0))),
        }
    }
    eprintln!(
        "{} lots of the town: {} doors, {} stairs, {} upper floors and cellars",
        lots.len(),
        seen[0],
        seen[1],
        seen[2]
    );
    assert!(
        seen.iter().all(|n| *n > least),
        "looked at too few: {seen:?}"
    );
    Report(found).end()
}

/// Great churches of every design, cathedrals and minsters, are walked
/// the same way: through every door, into every room, up every tower to
/// its belfry. Each design in one stone.
#[test]
fn great_churches_of_every_sort_are_walked() -> Result<(), String> {
    great_churches_walked(1)
}

/// Every design in `stones` stones.
fn great_churches_walked(stones: u64) -> Result<(), String> {
    let mut report = Report::default();
    for kind in [Kind::Cathedral, Kind::Minster] {
        let need = kind.need();
        for design in 0..u64::from(gothic::church::DESIGNS) {
            // (As seeds 0 to 47 deal them: a design's four seeds are its four stones.)
            for stone in (0..4).map(|k| (design + k) % 4).take(stones as usize) {
                let lot = Lot {
                    size: need.max,
                    seed: design * 4 + stone,
                    district: District::Clerical,
                };
                walk(kind, &lot, &mut report);
            }
        }
    }
    report.end()
}

/// A great church has its upper lights, whatever its design: a clerestory
/// window in the high wall over every arch of its arcades, both sides, in
/// nave and choir (a hall church, whose aisles are as high as its nave,
/// has none), and glass on its middle line over its west portal: a rose
/// where the design has one. Read from the glass as built.
#[test]
fn great_churches_have_a_clerestory_and_a_light_over_the_portal() {
    let (mut halls, mut roses) = (0, 0);
    let lots = [Kind::Cathedral, Kind::Minster]
        .into_iter()
        .flat_map(|k| lots(k, 50).into_iter().map(move |l| (k, l)));
    for (kind, lot) in lots {
        let Some(p) = church::plan(kind, lot.seed) else {
            continue;
        };
        let mut b = gothic::stone::Builder::default();
        gothic::church::build(&mut b, &p);
        let built = Built::from(b).whole();
        // In the church's own frame: x along it from the west, z across.
        let panes: Vec<[Vec3; 3]> = built.glass.triangles().collect();
        let mid = |t: &[Vec3; 3]| (t[0] + t[1] + t[2]) / 3.0;
        let name = format!("{} of seed {}: {}", kind.name(), lot.seed, p.sort());
        halls += usize::from(p.hall);
        if !p.hall {
            let nave = (0..p.nave_bays).map(|i| (p.nave_x(i), p.nave_x(i + 1)));
            let choir = (0..p.choir_bays).map(|i| (p.choir_x(i), p.choir_x(i + 1)));
            for (x0, x1) in nave.chain(choir) {
                for s in [-1.0, 1.0] {
                    let lit = panes.iter().map(mid).any(|c| {
                        c.x > x0
                            && c.x < x1
                            && (c.z - s * p.half).abs() < p.aw
                            && c.y > p.arcade_apex
                    });
                    assert!(
                        lit,
                        "{name}: no clerestory over the bay {x0:.1}..{x1:.1}, side {s}"
                    );
                }
            }
        }
        // The west portal's light: glass on the middle line, west of the
        // first bay of the nave, above a door's height.
        let over: Vec<&[Vec3; 3]> = panes
            .iter()
            .filter(|t| {
                let c = mid(t);
                c.z.abs() < 1.5 && c.x < p.wb + 0.5 && c.y > gothic::church::FLOOR + 4.0
            })
            .collect();
        assert!(!over.is_empty(), "{name}: no light over the west portal");
        if p.rose {
            roses += 1;
            // A rose is round: as wide as it is high.
            let (lo, hi) = over
                .iter()
                .flat_map(|t| t.iter())
                .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| {
                    (lo.min(*v), hi.max(*v))
                });
            let (wide, high) = (hi.z - lo.z, hi.y - lo.y);
            assert!(
                (wide / high - 1.0).abs() < 0.2,
                "{name}: the rose is {wide:.1} m wide and {high:.1} m high"
            );
        }
    }
    // Most are no hall churches (the clerestory was looked for), and
    // some have a rose.
    eprintln!("{halls} hall churches and {roses} roses in 100");
    assert!(halls < 50, "{halls} hall churches in 100");
    assert!(roses > 0, "no rose in 100 great churches");
}

fn walk(kind: Kind, lot: &Lot, report: &mut Report) {
    let b = build(kind, lot).whole();
    let solid = solid_of(&b, lot);
    let name = format!("{} of seed {}", kind.name(), lot.seed);
    if std::env::var("TRACE").is_ok_and(|t| !t.is_empty()) {
        let rooms: Vec<&str> = b.rooms.iter().map(|r| r.name).collect();
        eprintln!("  {name}: {} doors, rooms {rooms:?}", b.doors.len());
        for d in &b.doors {
            eprintln!("    door from {:.1} to {:.1}", d.outside, d.inside);
        }
    }
    if !open_work(kind) && b.rooms.is_empty() {
        report.add(kind, format!("{name}: a building without rooms"));
    }
    for (i, d) in b.doors.iter().enumerate() {
        let mut walker = Walker::new(d.outside, 0.0);
        if let Err(e) = follow(&mut walker, &solid, &[d.inside], false) {
            report.add(kind, format!("{name}, door {i}: {e}"));
        } else if !(walker.grounded() && (walker.pos().y - d.inside.y).abs() < 0.3) {
            report.add(
                kind,
                format!("{name}, door {i}: inside at {}", walker.pos()),
            );
        }
    }
    let mut reach = None;
    for r in &b.rooms {
        reached(kind, &name, lot, &solid, r, &mut reach, report);
    }
}

/// The walker reaches the room `r`: by the way its builder knows, or one
/// looked for from the street, and comes to rest in it.
fn reached(
    kind: Kind,
    name: &str,
    lot: &Lot,
    solid: &Solid,
    r: &Room,
    reach: &mut Option<Reach>,
    report: &mut Report,
) {
    let way = if r.way.is_empty() {
        let reach = reach.get_or_insert_with(|| Reach::new(solid, lot, kind.stands_free()));
        match reach.way_into(r.lo, r.hi) {
            Some(way) => way,
            None => {
                report.add(
                    kind,
                    format!(
                        "{name}: no way into {} ({}..{}); got as near as {:.1}",
                        r.name,
                        r.lo,
                        r.hi,
                        reach.nearest((r.lo + r.hi) * 0.5)
                    ),
                );
                return;
            }
        }
    } else {
        r.way.clone()
    };
    let Some(&start) = way.first() else {
        return;
    };
    let mut walker = Walker::new(start, 0.0);
    // A way that was looked for is walked point by point, closely
    // (a walker beside a stair is not on it).
    let walked = if r.way.is_empty() {
        closely(&mut walker, solid, &way)
    } else {
        follow(&mut walker, solid, &way, false)
    };
    if let Err(e) = walked {
        report.add(kind, format!("{name}, to {}: {e}", r.name));
        return;
    }
    // Standing still, the walker comes to rest there.
    for _ in 0..60 {
        walker.step(solid, &Wish::default());
    }
    let p = walker.pos();
    let (lo, hi) = (r.lo - Vec3::splat(0.4), r.hi + Vec3::splat(0.4));
    if !(walker.grounded() && p.cmpge(lo).all() && p.cmple(hi).all()) {
        report.add(
            kind,
            format!(
                "{name}: the way to {} ends at {p}, outside {}..{}",
                r.name, r.lo, r.hi
            ),
        );
    }
}

/// A building stays inside its lot (the front may overhang by 1.5 m),
/// brings a bounded number of lights, and is the same every time.
#[test]
fn every_building_stays_in_its_lot_and_is_the_same_each_time() -> Result<(), String> {
    stays_in_its_lot(Count::gate(2, 2))
}

fn stays_in_its_lot(n: Count) -> Result<(), String> {
    let mut most = 0;
    let mut report = Report::default();
    for kind in kinds() {
        for lot in n.lots(kind) {
            let b = build(kind, &lot).whole();
            let name = format!("{} of seed {}", kind.name(), lot.seed);
            let (lo, hi) = b
                .stone
                .vertices
                .iter()
                .chain(&b.trim.vertices)
                .chain(&b.glass.vertices)
                .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| {
                    (lo.min(v.pos.into()), hi.max(v.pos.into()))
                });
            if lo.x < -0.01 || hi.x > lot.size.x + 0.01 || lo.z < -1.51 || hi.z > lot.size.y + 0.01
            {
                report.add(
                    kind,
                    format!(
                        "{name}: built from {lo} to {hi}, outside the lot {}",
                        lot.size
                    ),
                );
            }
            if b.stone.indices.is_empty() {
                report.add(kind, format!("{name}: nothing built"));
            }
            most = most.max(b.lights.len());
            if lot.seed == 3 {
                let parts = build(kind, &lot);
                let count = |s: &Mesh, t: &Mesh, g: &Mesh| {
                    (s.indices.len() + t.indices.len() + g.indices.len()) / 3
                };
                let i = &parts.inside;
                eprintln!(
                    "| {} | {} | {} | {} | {} |",
                    kind.name(),
                    count(&parts.stone, &parts.trim, &parts.glass),
                    count(&i.stone, &i.trim, &i.glass),
                    parts.lights.len(),
                    i.lights.len()
                );
            }
            if b.lights.len() > LIGHTS {
                report.add(kind, format!("{name}: {} lights", b.lights.len()));
            }
            let again = build(kind, &lot).whole();
            let same = |a: &Mesh, c: &Mesh| {
                a.indices == c.indices
                    && a.vertices.len() == c.vertices.len()
                    && a.vertices
                        .iter()
                        .zip(&c.vertices)
                        .all(|(x, y)| x.pos == y.pos)
            };
            if !(same(&b.stone, &again.stone)
                && same(&b.trim, &again.trim)
                && same(&b.glass, &again.glass)
                && b.lights.len() == again.lights.len())
            {
                report.add(kind, format!("{name}: built differently the second time"));
            }
        }
    }
    eprintln!("most lights on one building: {most}");
    report.end()
}

/// Light gets in: from the middle of every window's glass the way out is
/// clear for 3 m (no roof, buttress or flyer stands in a window).
#[test]
fn no_window_is_built_over() -> Result<(), String> {
    windows_clear(Count::gate(3, 2))
}

fn windows_clear(n: Count) -> Result<(), String> {
    let mut report = Report::default();
    /// A pane of glass: its kind, the way it faces, which plane it is in.
    type Pane = ([u8; 4], [i8; 4], i32);
    for kind in kinds() {
        for lot in n.lots(kind) {
            let b = build(kind, &lot).whole();
            // What is built: a tree before a window is solid, but builds nothing over it.
            let faces = b.stone.indices.as_chunks::<3>().0;
            let solid = crate::solid::of(
                b.stone
                    .triangles()
                    .zip(faces)
                    .filter(|(_, f)| {
                        b.stone
                            .vertices
                            .get(f[0] as usize)
                            .is_none_or(|v| v.mat[0] != gothic::stone::mat::LEAF)
                    })
                    .map(|(t, _)| t),
            );
            // A pane: glass of one kind, facing one way in one plane, joined
            // corner to corner (two windows of one pattern in one wall are two panes).
            let corner = |i: u32| -> Option<(Pane, [i32; 3], Vec3, Vec3)> {
                let v = b.glass.vertices.get(i as usize)?;
                let n = mesh::Vertex::corner(v).n;
                let plane = (n.dot(Vec3::from(v.pos)) * 4.0).round() as i32;
                Some(((v.mat, v.normal, plane), key(v.pos.into()), v.pos.into(), n))
            };
            let faces = b.glass.indices.as_chunks::<3>().0;
            let mut group: Vec<usize> = (0..faces.len()).collect();
            fn find(group: &mut [usize], mut i: usize) -> usize {
                while let Some(&up) = group.get(i) {
                    if up == i {
                        break;
                    }
                    i = up;
                }
                i
            }
            let mut first: HashMap<(Pane, [i32; 3]), usize> = HashMap::new();
            for (f, t) in faces.iter().enumerate() {
                for (pane, at, _, _) in t.iter().filter_map(|&i| corner(i)) {
                    let other = *first.entry((pane, at)).or_insert(f);
                    let (x, y) = (find(&mut group, f), find(&mut group, other));
                    if let Some(g) = group.get_mut(x) {
                        *g = y;
                    }
                }
            }
            let mut panes: HashMap<usize, (Vec3, Vec3, f32)> = HashMap::new();
            for (f, t) in faces.iter().enumerate() {
                let g = find(&mut group, f);
                for (_, _, p, n) in t.iter().filter_map(|&i| corner(i)) {
                    let e = panes.entry(g).or_insert((Vec3::ZERO, n, 0.0));
                    e.0 += p;
                    e.2 += 1.0;
                }
            }
            let mut over: Vec<Vec3> = Vec::new();
            for (sum, n, count) in panes.values() {
                let middle = *sum / *count;
                if (4..12).any(|k| solid.push(middle + *n * (k as f32 * 0.25), 0.2).is_some()) {
                    over.push(middle);
                }
            }
            if std::env::var("TRACE").is_ok_and(|t| !t.is_empty()) {
                for (sum, n, count) in panes.values() {
                    let middle = *sum / *count;
                    if let Some(k) = (4..12)
                        .find(|&k| solid.push(middle + *n * (k as f32 * 0.25), 0.2).is_some())
                    {
                        {
                            let at = middle + *n * (k as f32 * 0.25);
                            let by = b.stone.indices.as_chunks::<3>().0.iter().find_map(|t| {
                                let v = t.map(|i| {
                                    b.stone
                                        .vertices
                                        .get(i as usize)
                                        .map_or((0, Vec3::ZERO), |v| (v.mat[0], Vec3::from(v.pos)))
                                });
                                let p = v.map(|v| v.1);
                                let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
                                (at.cmpge(lo - 0.25).all() && at.cmple(hi + 0.25).all())
                                    .then_some((v[0].0, lo, hi))
                            });
                            eprintln!(
                                "  {} seed {}: window at {middle:.1} facing {n:.2} is met {} m out by {by:.1?}",
                                kind.name(),
                                lot.seed,
                                k as f32 * 0.25
                            );
                        }
                    }
                }
            }
            if !over.is_empty() {
                over.sort_by(|a, c| {
                    a.to_array()
                        .partial_cmp(&c.to_array())
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                report.add(
                    kind,
                    format!(
                        "seed {}: {} of {} windows are built over, the first at {:?}",
                        lot.seed,
                        over.len(),
                        panes.len(),
                        over.first()
                    ),
                );
            }
        }
    }
    report.end()
}

/// A placed building is the same building: a quarter turn and a move
/// keep every piece closed and take the doors along.
#[test]
fn placing_turns_and_moves_everything() -> Result<(), String> {
    let lot = lots(Kind::Cloister, 1).first().copied();
    let Some(lot) = lot else {
        return Err("no lot".into());
    };
    let b = build(Kind::Cloister, &lot);
    let to = Place::of_lot(Vec2::new(100.0, 50.0), Vec2::X);
    let placed = b.clone().placed(to);
    // The lot's front looks east: its corner stays, its far front end is to the north... or south.
    let (Some(d), Some(e)) = (b.doors.first(), placed.doors.first()) else {
        return Err("a cloister has doors".into());
    };
    assert!((e.outside - to.point(d.outside)).length() < 1e-3);
    // Outside the front door is further east than inside it.
    assert!(e.outside.x > e.inside.x + 1.0, "{e:?}");
    let v = b.stone.vertices.iter().zip(&placed.stone.vertices);
    for (a, c) in v {
        let (p, q) = (Vec3::from(a.pos), Vec3::from(c.pos));
        assert!((to.point(p) - q).length() < 1e-3);
        assert!((p.y - q.y).abs() < 1e-6);
    }
    Ok(())
}

/// How much one kind varies: what tells two of its buildings apart at a
/// glance. The town's own buildings: fabric, front, roof, storeys, cellar,
/// jetty, window shape, bays. A kind of the country: what its builder says.
fn fingerprint(kind: Kind, lot: &Lot) -> String {
    match country(kind, lot) {
        Some((_, said)) => said,
        None => secular::spec(kind, lot).fingerprint(lot),
    }
}

/// The least of each feature the great churches show in 50 seeds: every
/// west end, plan, period, stone, east end and roof there is, ten of the
/// twelve designs (two pairs differ only in mass), and a little under
/// what they give today of the rest.
/// (A cathedral's vault is 40 to 48 m: its class holds two height classes
/// of 5 m, not the three of the 32 to 45 m every great church had before
/// the town's cathedral was set in Cologne's league.)
const LEAST: [usize; 10] = [5, 4, 10, 3, 4, 3, 4, 3, 18, 45];
const LEAST_CATHEDRAL: [usize; 10] = [5, 4, 10, 3, 4, 3, 4, 2, 18, 45];

/// The variety table (run with --nocapture to read it): over 50 seeds,
/// how many variants each kind gives that is told to vary (a great
/// church's features, the town's own buildings, the country's kinds).
/// Every one that has a choice to make gives more than one.
#[test]
fn variety_over_fifty_seeds() {
    variety(false);
}

/// With the ruined abbeys or (the gate) without: a ruin is seconds to build.
fn variety(ruins: bool) {
    use std::collections::BTreeSet;
    // The great churches, feature by feature, cathedrals and minsters
    // apart: one generator deals all of them, a design of twelve and the
    // rest drawn afresh.
    for kind in [Kind::Cathedral, Kind::Minster] {
        let mut features: [(&str, BTreeSet<String>); 10] = [
            ("west ends", BTreeSet::new()),
            ("plans (hall, transept, west choir)", BTreeSet::new()),
            ("designs (west end and plan)", BTreeSet::new()),
            ("periods", BTreeSet::new()),
            ("stones", BTreeSet::new()),
            ("east ends", BTreeSet::new()),
            ("roofs", BTreeSet::new()),
            ("height classes (5 m)", BTreeSet::new()),
            (
                "tower arrangements (west end, what ends the tallest, crossing)",
                BTreeSet::new(),
            ),
            ("all of these together", BTreeSet::new()),
        ];
        for lot in lots(kind, 50) {
            let Some(p) = church::plan(kind, lot.seed) else {
                continue;
            };
            let (cap, plan, west, stone) = p.classes();
            let said = [
                format!("{west:?}"),
                format!("{plan:?}"),
                format!("{west:?} {plan:?}"),
                format!("{:?}", p.period),
                format!("{stone:?}"),
                format!("{:?}", p.east),
                format!("{:?}", p.roof),
                format!("{}", (p.apex / 5.0) as i32),
                format!("{west:?} {cap:?} {:?}", p.crossing.map(|l| l.cap)),
            ];
            let all = said.join(" ");
            for ((_, set), v) in features.iter_mut().zip(said.into_iter().chain([all])) {
                set.insert(v);
            }
        }
        eprintln!("{}s over 50 seeds (church.rs):", kind.name());
        // A little under what the generator gives today, feature by feature.
        let least = if kind == Kind::Cathedral {
            LEAST_CATHEDRAL
        } else {
            LEAST
        };
        for ((name, set), least) in features.iter().zip(least) {
            eprintln!("  {name}: {}", set.len());
            assert!(
                set.len() >= least,
                "{}: {name}: only {} in 50 seeds",
                kind.name(),
                set.len()
            );
        }
    }
    eprintln!("variants per kind over 50 seeds:");
    // (The kinds that are told to vary: the town's own buildings and the
    // country's.)
    let told = |k: &Kind| {
        secular::is(*k) || (Kind::COUNTRY.contains(k) && (ruins || *k != Kind::RuinedAbbey))
    };
    for kind in kinds().into_iter().filter(told) {
        let set: BTreeSet<String> = lots(kind, 50)
            .iter()
            .map(|l| fingerprint(kind, l))
            .collect();
        eprintln!("  {}: {}", kind.name(), set.len());
        assert!(
            !secular::is(kind) || set.len() >= 4,
            "{}: only {} variants in 50 seeds",
            kind.name(),
            set.len()
        );
        // A kind of the country varies too, and says how.
        assert!(
            !Kind::COUNTRY.contains(&kind) || set.len() >= 3,
            "{}: only {} variants in 50 seeds: {set:?}",
            kind.name(),
            set.len()
        );
    }
}

/// The eye is used to a room's dark only in a room: standing under a
/// tree's crown in a garden, a graveyard or a square (leaves overhead,
/// so something hangs over the eye) it stays as in the street.
#[test]
fn under_a_tree_the_eye_is_as_in_the_street() {
    let street = crate::game::exposure(false, 0.0);
    let mut under = 0;
    for kind in [Kind::Garden, Kind::Cemetery, Kind::Piazza] {
        for lot in lots(kind, 6) {
            let b = build(kind, &lot).whole();
            let solid = solid_of(&b, &lot);
            let faces = b.stone.indices.as_chunks::<3>().0;
            for (t, f) in b.stone.triangles().zip(faces) {
                let leaf = b
                    .stone
                    .vertices
                    .get(f[0] as usize)
                    .is_some_and(|v| v.mat[0] == gothic::stone::mat::LEAF);
                let mid = (t[0] + t[1] + t[2]) / 3.0;
                let Some(floor) = crate::solid::ground(&solid, mid.x, mid.z, 0.5, -0.5) else {
                    continue;
                };
                let eye = Vec3::new(mid.x, floor + crate::walk::EYE, mid.z);
                if !leaf || mid.y < eye.y + 0.3 || solid.headroom(eye).is_none() {
                    continue;
                }
                under += 1;
                let indoors = b.rooms.iter().any(|r| r.holds(eye));
                assert_eq!(
                    crate::game::exposure(indoors, 0.0),
                    street,
                    "{} of seed {}: the eye at {eye} under a tree is as indoors",
                    kind.name(),
                    lot.seed
                );
            }
        }
    }
    assert!(under > 100, "only {under} places under trees looked at");
}

/// The shape tests build every design of great church: the twelve lots
/// of the quick tests, and the lots of the slow ones, each deal all
/// [`gothic::church::DESIGNS`], in every stone.
#[test]
fn the_shape_tests_build_every_design() {
    for n in [12, SLOW_GREAT] {
        let lots = lots(Kind::Cathedral, n);
        let designs: HashSet<u32> = lots
            .iter()
            .map(|l| gothic::church::design_of(l.seed as u32))
            .collect();
        let stones: HashSet<u32> = lots.iter().map(|l| l.seed as u32 & 3).collect();
        assert_eq!(
            designs.len() as u32,
            gothic::church::DESIGNS,
            "{n} lots build only the designs {designs:?}"
        );
        assert_eq!(stones.len(), 4, "{n} lots build only the stones {stones:?}");
    }
}

/// Run alone by [`showing_a_great_church_kind_builds_it`], in a process of
/// its own (`--show` is set once for the whole program): the kind named
/// in `CATHEDRA_SHOW` is shown on the great churches' lots.
#[test]
#[ignore = "run in a process of its own by showing_a_great_church_kind_builds_it"]
fn shown_on_a_great_church_lot() -> Result<(), String> {
    let name = std::env::var("CATHEDRA_SHOW").map_err(|e| e.to_string())?;
    show(&name)?;
    for kind in [Kind::Cathedral, Kind::Minster] {
        let lot = lots(kind, 1).first().copied().ok_or("no lot")?;
        let built = build(kind, &lot);
        assert!(
            !built.stone.indices.is_empty() && !built.doors.is_empty(),
            "--show {name}: nothing stands on the {}'s lot",
            kind.name()
        );
    }
    Ok(())
}

/// `--show cathedral` and `--show minster` show those kinds on the great
/// churches' lots (they once built themselves over and over, until the
/// stack ran out), as any other kind is shown: each run in a process of
/// its own, which must end well.
#[test]
fn showing_a_great_church_kind_builds_it() -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    for name in ["cathedral", "minster", "parish-church"] {
        let out = std::process::Command::new(&me)
            .args([
                "kinds::tests::shown_on_a_great_church_lot",
                "--exact",
                "--ignored",
                "--test-threads",
                "1",
            ])
            .env("CATHEDRA_SHOW", name)
            .output()
            .map_err(|e| e.to_string())?;
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && said.contains("1 passed"),
            "--show {name}: {}\n{said}\n{}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(())
}
/// How a triangle is drawn: its kind of stuff, its tint, and whether it is
/// of the inside.
type Look = (u8, [u8; 4], bool);

/// The triangles of what a kind builds that are drawn (stone, trim and
/// glass, its shell and its inside: floors, stairs, furniture, linings), as
/// shapes/mesh's checks take them, and how each is drawn (its kind of stuff
/// and tint, and whether it is of the inside). Faces looking down under the
/// ground are left out: nothing sees them.
fn drawn(b: &Built) -> (Vec<mesh::Tri>, Vec<Look>) {
    let (mut tris, mut looks) = (Vec::new(), Vec::new());
    for (m, inside) in [
        (&b.stone, false),
        (&b.trim, false),
        (&b.glass, false),
        (&b.inside.stone, true),
        (&b.inside.trim, true),
        (&b.inside.glass, true),
    ] {
        for t in m.indices.as_chunks::<3>().0 {
            let [Some(a), Some(c), Some(d)] = t.map(|i| m.vertices.get(i as usize)) else {
                continue;
            };
            let v = [a, c, d];
            let top = v.iter().map(|x| x.pos[1]).fold(f32::MIN, f32::max);
            if top <= 0.0 && a.normal[1] < 0 {
                continue;
            }
            tris.push(v.map(|x| mesh::Corner {
                p: Vec3::from(x.pos),
                n: Vec3::new(
                    f32::from(x.normal[0]),
                    f32::from(x.normal[1]),
                    f32::from(x.normal[2]),
                ),
            }));
            looks.push((a.mat[0], a.tint, inside));
        }
    }
    (tris, looks)
}

/// No two faces fight for depth (shapes/mesh's `check::surface`, shell and
/// inside together): over a few lots of every kind, no two faces drawn
/// unalike lie in one plane facing one way, and no face has no area or is
/// wound against its normals.
#[test]
fn no_two_faces_fight_for_depth() -> Result<(), String> {
    faces_apart(Count::gate(2, 1))
}

fn faces_apart(n: Count) -> Result<(), String> {
    let mut report = Report::default();
    for kind in kinds() {
        let (mut all, mut inside, mut other) = ((0.0, None), (0.0, None), Vec::new());
        let lots = n.lots(kind);
        for lot in &lots {
            let (tris, looks) = drawn(&build(kind, lot));
            let look = |x: usize| looks.get(x).map(|l| (l.0, l.1));
            let within = |x: usize| looks.get(x).is_some_and(|l| l.2);
            for f in mesh::check::surface_with(&tris, |x, y| look(x) == look(y)) {
                match f {
                    mesh::check::Fault::Overlap {
                        area, tris: (x, y), ..
                    } => {
                        let at = format!("seed {}: {f}", lot.seed);
                        if within(x) || within(y) {
                            inside.0 += area;
                            inside.1.get_or_insert(at.clone());
                        }
                        all.0 += area;
                        all.1.get_or_insert(at);
                    }
                    f => other.push(format!("seed {}: {f}", lot.seed)),
                }
            }
        }
        if let Some(f) = inside.1 {
            report.add(
                kind,
                format!("{:.2} m² of the inside fighting, the first {f}", inside.0),
            );
        }
        if let Some(f) = all.1 {
            report.add(
                kind,
                format!("{:.2} m² of faces fighting, the first {f}", all.0),
            );
        }
        if !other.is_empty() {
            report.add(
                kind,
                format!("{} faults: {}", other.len(), other.join("; ")),
            );
        }
    }
    report.end()
}

/// Every step the world builds before a building leads to one of its
/// doors: from the step's inner edge a person walks straight to where one
/// stands outside some door, clear of what is built, across the lot. No
/// flight runs out of the lot from a door that opens onto the lot's own
/// floor (a court, a garth, a yard), and every flight starts at the lot's
/// edge. Looked at on lots standing 9 m over their land, so every door
/// that has steps has a long flight.
#[test]
fn every_flight_of_steps_leads_to_a_door() -> Result<(), String> {
    flights_lead_to_doors(Count::gate(2, 2))
}

fn flights_lead_to_doors(n: Count) -> Result<(), String> {
    use crate::walk::BODY;
    let mut wrong: Vec<String> = Vec::new();
    let head = (BODY.height - BODY.radius) as f32;
    let r = BODY.radius as f32;
    for kind in kinds() {
        for lot in n.lots(kind) {
            let built = build(kind, &lot);
            let size = lot.size;
            let mut solid = Solid::default();
            solid.add([0; 3], crate::solid::part(built.stone.triangles()));
            let within = |p: Vec2| p.x > 0.0 && p.y > 0.0 && p.x < size.x && p.y < size.y;
            let clear = |a: Vec2, b: Vec2, y: f32| {
                let n = (a.distance(b) / 0.5).ceil().max(1.0) as usize;
                (0..=n)
                    .map(|k| a.lerp(b, k as f32 / n as f32))
                    .filter(|p| within(*p))
                    .all(|p| solid.push(Vec3::new(p.x, y + head, p.y), r).is_none())
            };
            for (base, _, _) in crate::world::lot_steps(&built, size, |_| -9.0) {
                let edge = base.iter().fold(f32::MAX, |m, p| {
                    m.min(p.x.min(p.y).min(size.x - p.x).min(size.y - p.y))
                });
                let (Some(&a), Some(&b)) = (base.first(), base.get(1)) else {
                    continue;
                };
                let from = (a + b) * 0.5;
                let led = built
                    .doors
                    .iter()
                    .any(|d| clear(from, Vec2::new(d.outside.x, d.outside.z), d.outside.y));
                if edge > crate::world::STAIR || !led {
                    wrong.push(format!(
                        "{} {}: a step at {from} on its lot of {size} leads to no door",
                        kind.name(),
                        lot.seed,
                    ));
                    break;
                }
            }
        }
    }
    for w in &wrong {
        println!("  {w}");
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} lots have steps that lead to no door",
            wrong.len()
        ))
    }
}
