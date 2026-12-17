//! What the kinds of the countryside build with: buildings of the town's
//! own builder set on part of a lot and turned to face a yard, two builds
//! made one, a solid drawn along a profile, and what is left of a building
//! when its roof and the tops of its walls are gone.

use super::{Built, District, Kind, Lot, Place, secular};
use glam::{Vec2, Vec3};
use gothic::stone::{Builder, Mesh};
use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, PI};

/// Adds `other` (already in this frame) to `into`: shell to shell, inside
/// to inside, its doors, rooms and pits.
pub fn join(into: &mut Built, other: Built) {
    fn mesh(to: &mut Mesh, from: Mesh) {
        let base = to.vertices.len() as u32;
        to.vertices.extend(from.vertices);
        to.indices.extend(from.indices.iter().map(|i| i + base));
    }
    let first = into.stone.indices.len() as u32;
    into.pieces.extend(other.pieces.iter().map(|p| p + first));
    into.sheets
        .extend(other.sheets.iter().map(|s| s.start + first..s.end + first));
    mesh(&mut into.stone, other.stone);
    mesh(&mut into.trim, other.trim);
    mesh(&mut into.glass, other.glass);
    into.lights.extend(other.lights);
    let (to, from) = (&mut into.inside, other.inside);
    let first = to.stone.indices.len() as u32;
    to.pieces.extend(from.pieces.iter().map(|p| p + first));
    to.sheets
        .extend(from.sheets.iter().map(|s| s.start + first..s.end + first));
    mesh(&mut to.stone, from.stone);
    mesh(&mut to.trim, from.trim);
    mesh(&mut to.glass, from.glass);
    to.lights.extend(from.lights);
    into.doors.extend(other.doors);
    into.rooms.extend(other.rooms);
    into.pits.extend(other.pits);
    into.chimneys.extend(other.chimneys);
    #[cfg(test)]
    into.stairs.extend(other.stairs);
}

/// What a builder built, added to `into` (shell and inside as the builder had them).
pub fn join_builder(into: &mut Built, b: Builder) {
    join(into, Built::from(b));
}

/// Which way a building's front looks, in the lot it is set on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Looks {
    /// Towards -z (the lot's own street).
    Front,
    /// Towards +z.
    Back,
    /// Towards -x.
    Left,
    /// Towards +x.
    Right,
}

impl Looks {
    /// The ground it covers in the lot, for a building of `size` (along its front, deep).
    pub fn extent(self, size: Vec2) -> Vec2 {
        match self {
            Looks::Front | Looks::Back => size,
            Looks::Left | Looks::Right => Vec2::new(size.y, size.x),
        }
    }
}

/// `b`, built on a lot of `size` in its own frame, set so that it covers
/// the rectangle from `lo` (of [`Looks::extent`]) with its front on the
/// side `looks` names. What overhangs its front overhangs that side.
pub fn set(b: Built, looks: Looks, lo: Vec2, size: Vec2) -> Built {
    let (turn, at) = match looks {
        Looks::Front => (0.0, lo),
        Looks::Back => (PI, lo + size),
        Looks::Right => (FRAC_PI_2, Vec2::new(lo.x + size.y, lo.y)),
        Looks::Left => (-FRAC_PI_2, Vec2::new(lo.x, lo.y + size.x)),
    };
    b.placed(Place::new(turn, Vec3::new(at.x, 0.0, at.y)))
}

/// A building of the town's own builder (`secular`) of `kind` on a lot of
/// `size` (clamped to what the kind needs), of `seed` and `district`.
pub fn secular(kind: Kind, size: Vec2, seed: u64, district: District) -> (Built, Vec2) {
    let need = kind.need();
    let lot = Lot {
        size: size.clamp(need.min, need.max),
        seed,
        district,
    };
    (secular::raise(&lot, &secular::spec(kind, &lot)), lot.size)
}

/// A closed solid over the samples `xs` (rising), between the heights
/// `lo(x)` and `hi(x)` (`hi > lo`), from `z0` to `z1` across: a bridge's
/// body over its arches, a mound, a ramp.
pub fn profile(
    b: &mut Builder,
    xs: &[f32],
    lo: impl Fn(f32) -> f32,
    hi: impl Fn(f32) -> f32,
    z0: f32,
    z1: f32,
) {
    let (Some(&first), Some(&last)) = (xs.first(), xs.last()) else {
        return;
    };
    if xs.len() < 2 {
        return;
    }
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    b.closed(|b| {
        for w in xs.windows(2) {
            let (a, c) = (
                w.first().copied().unwrap_or(first),
                w.get(1).copied().unwrap_or(last),
            );
            let (la, lc, ha, hc) = (lo(a), lo(c), hi(a), hi(c));
            b.quad(p(a, ha, z0), p(c, hc, z0), p(c, lc, z0), p(a, la, z0));
            b.quad(p(a, la, z1), p(c, lc, z1), p(c, hc, z1), p(a, ha, z1));
            b.quad(p(a, ha, z0), p(a, ha, z1), p(c, hc, z1), p(c, hc, z0));
            b.quad(p(a, la, z0), p(c, lc, z0), p(c, lc, z1), p(a, la, z1));
        }
        b.quad(
            p(first, lo(first), z0),
            p(first, lo(first), z1),
            p(first, hi(first), z1),
            p(first, hi(first), z0),
        );
        b.quad(
            p(last, lo(last), z0),
            p(last, hi(last), z0),
            p(last, hi(last), z1),
            p(last, lo(last), z1),
        );
    });
}

/// `n + 1` samples from `a` to `b`.
pub fn steps(a: f32, b: f32, n: usize) -> Vec<f32> {
    let n = n.max(1);
    (0..=n).map(|i| a + (b - a) * i as f32 / n as f32).collect()
}

/// What a piece or a triangle is: the materials in it (a bit each) and its box.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub mats: u32,
    pub lo: Vec3,
    pub hi: Vec3,
}

impl Part {
    pub fn has(&self, m: u8) -> bool {
        self.mats & (1 << u32::from(m)) != 0
    }
}

fn part(mesh: &Mesh, tris: &[[u32; 3]]) -> Part {
    let mut p = Part {
        mats: 0,
        lo: Vec3::MAX,
        hi: Vec3::MIN,
    };
    for &i in tris.iter().flatten() {
        if let Some(v) = mesh.vertices.get(i as usize) {
            p.mats |= 1u32.checked_shl(u32::from(v.mat[0])).unwrap_or(0);
            p.lo = p.lo.min(v.pos.into());
            p.hi = p.hi.max(v.pos.into());
        }
    }
    p
}

/// A mesh of the triangles kept, its vertices only those they use.
fn rebuilt(mesh: &Mesh, tris: impl Iterator<Item = [u32; 3]>) -> Mesh {
    let mut out = Mesh::default();
    let mut seen: HashMap<u32, u32> = HashMap::new();
    for t in tris {
        for i in t {
            let at = *seen.entry(i).or_insert_with(|| {
                out.vertices.push(
                    mesh.vertices
                        .get(i as usize)
                        .copied()
                        .unwrap_or_else(bytemuck::Zeroable::zeroed),
                );
                out.vertices.len() as u32 - 1
            });
            out.indices.push(at);
        }
    }
    out
}

/// The stone's closed pieces, each a run of triangles (what is in an open
/// sheet is left out: see [`strip`]).
fn pieces(b: &Built) -> Vec<Vec<[u32; 3]>> {
    let tris = b.stone.indices.as_chunks::<3>().0;
    let in_sheet = |i: usize| b.sheets.iter().any(|s| s.contains(&(i as u32 * 3)));
    let ends = b
        .pieces
        .iter()
        .skip(1)
        .copied()
        .chain([b.stone.indices.len() as u32]);
    b.pieces
        .iter()
        .zip(ends)
        .map(|(&from, to)| {
            (from as usize / 3..to as usize / 3)
                .filter(|&i| !in_sheet(i))
                .filter_map(|i| tris.get(i).copied())
                .collect::<Vec<_>>()
        })
        .filter(|p| !p.is_empty())
        .collect()
}

/// The whole of `b` (its inside made shell) with every open sheet gone,
/// and of the rest only the closed pieces `piece` keeps and the drawn-only
/// triangles and panes `tri` keeps. No lights are left that `light` does
/// not keep, and none of its chimneys' pots ([`Built::chimneys`]): what is
/// stripped is a ruin or a burnt row, whose fires are out, so no smoke
/// rises over it.
pub fn strip(
    b: Built,
    piece: impl Fn(&Part) -> bool,
    tri: impl Fn(&Part) -> bool,
    light: impl Fn(Vec3) -> bool,
) -> Built {
    let b = b.whole();
    let kept: Vec<Vec<[u32; 3]>> = pieces(&b)
        .into_iter()
        .filter(|p| piece(&part(&b.stone, p)))
        .collect();
    let mut out = Built {
        doors: b.doors.clone(),
        rooms: b.rooms.clone(),
        pits: b.pits.clone(),
        lights: b.lights.iter().copied().filter(|l| light(l.pos)).collect(),
        ..Built::default()
    };
    #[cfg(test)]
    {
        out.stairs = b.stairs.clone();
    }
    let mut at = 0;
    for p in &kept {
        out.pieces.push(at);
        at += p.len() as u32 * 3;
    }
    out.stone = rebuilt(&b.stone, kept.into_iter().flatten());
    let drawn = |m: &Mesh| {
        let keep: Vec<[u32; 3]> = m
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .copied()
            .filter(|t| tri(&part(m, &[*t])))
            .collect();
        rebuilt(m, keep.into_iter())
    };
    out.trim = drawn(&b.trim);
    out.glass = drawn(&b.glass);
    out
}

/// `b` (whole, with no open sheets: see [`strip`]) without what floats:
/// of its closed pieces and drawn-only triangles only those joined,
/// through what they touch, to something on the ground. As [`strip`], it
/// leaves no chimney's pot ([`Built::chimneys`]): its stacks may be among
/// what fell, and a ruin's fires are out.
pub fn grounded(b: Built) -> Built {
    let b = b.whole();
    let pieces = pieces(&b);
    let at = |m: &Mesh, i: u32| {
        m.vertices
            .get(i as usize)
            .map_or(Vec3::ZERO, |v| Vec3::from(v.pos))
    };
    // Every unit (a stone piece, a drawn triangle, a pane) and its triangles' corners.
    let mut units: Vec<Vec<[Vec3; 3]>> = pieces
        .iter()
        .map(|p| p.iter().map(|t| t.map(|i| at(&b.stone, i))).collect())
        .collect();
    let first_drawn = units.len();
    for m in [&b.trim, &b.glass] {
        for t in m.indices.as_chunks::<3>().0 {
            units.push(vec![t.map(|i| at(m, i))]);
        }
    }
    // Joined: points in neighbouring 0.4 m cells.
    let cell = |p: Vec3| (p / 0.4).floor().to_array().map(|v| v as i32);
    let samples = |t: &[Vec3; 3]| {
        let n = ((t[1] - t[0]).length().max((t[2] - t[0]).length()) / 0.3)
            .ceil()
            .max(1.0) as usize;
        let t = *t;
        (0..=n).flat_map(move |i| {
            (0..=n - i).map(move |j| {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                t[0] + (t[1] - t[0]) * u + (t[2] - t[0]) * v
            })
        })
    };
    let mut cells: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    for (u, tris) in units.iter().enumerate() {
        for t in tris {
            for p in samples(t) {
                let list = cells.entry(cell(p)).or_default();
                if list.last() != Some(&u) {
                    list.push(u);
                }
            }
        }
    }
    let mut reached: HashSet<usize> = HashSet::new();
    let mut queue: Vec<usize> = Vec::new();
    for (u, tris) in units.iter().enumerate() {
        if tris.iter().flatten().any(|p| p.y < 0.1) {
            reached.insert(u);
            queue.push(u);
        }
    }
    while let Some(u) = queue.pop() {
        for t in units.get(u).into_iter().flatten() {
            for p in samples(t) {
                let c = cell(p);
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            for &v in cells
                                .get(&[c[0] + dx, c[1] + dy, c[2] + dz])
                                .into_iter()
                                .flatten()
                            {
                                if reached.insert(v) {
                                    queue.push(v);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut out = Built {
        doors: b.doors.clone(),
        rooms: b.rooms.clone(),
        pits: b.pits.clone(),
        lights: b.lights.clone(),
        ..Built::default()
    };
    #[cfg(test)]
    {
        out.stairs = b.stairs.clone();
    }
    let kept: Vec<&Vec<[u32; 3]>> = pieces
        .iter()
        .enumerate()
        .filter(|(u, _)| reached.contains(u))
        .map(|(_, p)| p)
        .collect();
    let mut at_index = 0;
    for p in &kept {
        out.pieces.push(at_index);
        at_index += p.len() as u32 * 3;
    }
    out.stone = rebuilt(&b.stone, kept.into_iter().flatten().copied());
    let mut u = first_drawn;
    for (from, to) in [(&b.trim, &mut out.trim), (&b.glass, &mut out.glass)] {
        let keep: Vec<[u32; 3]> = from
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .copied()
            .filter(|_| {
                u += 1;
                reached.contains(&(u - 1))
            })
            .collect();
        *to = rebuilt(from, keep.into_iter());
    }
    out
}

/// A smooth number in 0..1 that changes over about `scale` metres along
/// `x` (a wall's broken top, how far a ruin still stands).
pub fn wave(seed: u64, x: f32, scale: f32) -> f32 {
    0.5 + 0.5 * seed::Noise::value(seed, 0).at(x / scale.max(1e-3), 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A profile is one closed piece, right side out, whatever its heights.
    #[test]
    fn a_profile_is_closed() {
        let mut b = Builder::default();
        let xs = steps(0.0, 10.0, 12);
        profile(
            &mut b,
            &xs,
            |x| (x * 0.7).sin() - 2.0,
            |x| 1.0 + x * 0.1,
            0.0,
            3.0,
        );
        let tris: Vec<[Vec3; 3]> = b.stone.triangles().collect();
        let key = |p: Vec3| (p * 1000.0).round().to_array().map(|v| v as i64);
        let mut edges: HashMap<([i64; 3], [i64; 3]), i32> = HashMap::new();
        let mut volume = 0.0;
        for t in &tris {
            volume += t[0].dot(t[1].cross(t[2])) / 6.0;
            for (a, c) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((key(a), key(c))).or_default() += 1;
                *edges.entry((key(c), key(a))).or_default() -= 1;
            }
        }
        assert!(edges.values().all(|&v| v == 0), "open");
        assert!(volume > 0.0, "inside out: {volume}");
    }
}
