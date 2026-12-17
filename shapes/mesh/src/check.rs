//! What is wrong with a mesh, for tests. Each check takes the mesh as
//! triangles of [`crate::Corner`]s (positions with the normals the vertices carry)
//! and returns every fault it finds, with where it is; none panics. What
//! each promises is in the crate's README, under Guarantees.
//!
//! - [`surface`] ([`surface_with`]): any mesh. Triangles that are not finite or have no area,
//!   triangles wound against their corners' normals (a renderer that culls
//!   back faces drops them from the front), and coplanar triangles facing
//!   the same way that overlap where they can be seen: they fight for depth
//!   (z-fighting). A face meant to sit on another goes [`crate::lift`]ed
//!   off it. The part of an overlap inside a solid is not counted: nothing
//!   sees it.
//! - [`backs`]: any mesh, seen from far off on one side: the faces that show
//!   their backs there (a renderer that culls back faces leaves a hole): a
//!   gable turned into its house, a roof wound downward.
//! - [`closed`]: a solid. Every edge is shared by exactly two triangles
//!   that run it opposite ways (no holes, none wound against its
//!   neighbours), and each piece is wound outward.
//!
//! Nothing here is sampled or guessed. Corners within [`WELD`] of one
//! another are one corner, at a whole number of steps much finer than that,
//! and whether a point is inside a solid is counted in whole numbers, so
//! it has no rounding. Overlaps and what covers a face are polygons, cut
//! and measured.

use crate::Tri;
use bins::{Bins, Span, level_of};
use glam::{DVec2, DVec3, I64Vec3, Vec3};
use std::collections::{HashMap, HashSet};
use std::ops::ControlFlow;

mod bins;
use std::fmt;

/// How far apart two faces may be and still fight for depth: well under
/// [`crate::LIFT`] (more far from the origin, as the lift is).
pub const PLANE: f32 = 0.001;

/// The least overlap reported, and the least of a back seen, square
/// metres (a square centimetre).
pub const OVERLAP: f32 = 1e-4;

/// Corners this close on every axis (a tenth of a millimetre) are one.
pub const WELD: f32 = 1e-4;

/// The farthest a corner may be from the origin on any axis, metres: past
/// it `f32` positions are coarser than the checks measure.
pub const FAR: f32 = 1e5;

/// The step welded corners are kept in, metres: a sixteenth of [`WELD`].
const UNIT: f64 = 6.25e-6;

/// [`WELD`] in [`UNIT`]s, as metres.
const WELDED: f64 = 16.0 * UNIT;

/// The side of a cell of space (4 m), in [`UNIT`]s.
const CELL_UNITS: i64 = 640_000;

/// The side of a cell of a view, in [`UNIT`]s (a metre).
const LOOK: i64 = 160_000;

/// The most cells along each axis a face is kept in, in space and in a
/// plane: more is more memory, fewer is more faces met that are not near
/// (it changes only how fast the checks are, never what they find).
const SPACE_SPAN: i64 = 2;
const FLAT_SPAN: i64 = 4;

/// Steps of a face's normal to a unit: planes facing within about a
/// degree of one another share a step or are in the next.
const FACING: f64 = 64.0;

/// The least dot product of the normals of two faces that fight: facing
/// the same way within a quarter of a degree.
const SAME_WAY: f64 = 0.99999;

/// How many triangles before and after one are tried first as what covers
/// its back: a shape's faces are given together.
const BESIDE: usize = 24;

/// Less area than this (square metres) is the rounding of a cut.
const SLIVER: f64 = 1e-12;

/// The ways a test looks at what a generator makes, for [`backs`]: from
/// the four sides and from above.
pub const AROUND: [Vec3; 5] = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::NEG_Y];

/// A fault a check found. Triangles are numbered as given.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// A corner's position or normal is not a finite number, or the corner
    /// is over [`FAR`] from the origin.
    NotFinite { tri: usize, at: [Vec3; 3] },
    /// No area: its corners in a line, or two of them one corner.
    Degenerate { tri: usize, at: [Vec3; 3] },
    /// Wound against the normals its corners carry.
    AgainstNormals { tri: usize, at: [Vec3; 3] },
    /// Two coplanar triangles facing the same way overlap, and `area`
    /// square metres of it, round `at`, can be seen.
    Overlap {
        tris: (usize, usize),
        at: Vec3,
        area: f32,
    },
    /// An edge only one triangle has: a hole.
    Open { edge: (Vec3, Vec3) },
    /// An edge two triangles run the same way: one is wound against the
    /// other.
    Twice { edge: (Vec3, Vec3) },
    /// A closed piece (the one with a corner at `at`) wound inward, or
    /// holding nothing: its volume is not positive.
    InsideOut { at: Vec3, volume: f32 },
    /// Seen from far off, `area` square metres of the view round `at` is
    /// this triangle's back.
    BackSeen { tri: usize, at: Vec3, area: f32 },
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::NotFinite { tri, at } => write!(f, "triangle {tri} not finite: {at:?}"),
            Fault::Degenerate { tri, at } => write!(f, "triangle {tri} has no area: {at:?}"),
            Fault::AgainstNormals { tri, at } => {
                write!(f, "triangle {tri} wound against its normals: {at:?}")
            }
            Fault::Overlap { tris, at, area } => write!(
                f,
                "triangles {} and {} overlap by {area:.4} m² at {at}",
                tris.0, tris.1
            ),
            Fault::Open { edge } => write!(f, "open edge {} to {}", edge.0, edge.1),
            Fault::Twice { edge } => {
                write!(f, "edge {} to {} run twice the same way", edge.0, edge.1)
            }
            Fault::InsideOut { at, volume } => {
                write!(f, "the piece at {at} is wound inward (volume {volume})")
            }
            Fault::BackSeen { tri, at, area } => {
                write!(f, "triangle {tri} shows {area:.4} m² of its back at {at}")
            }
        }
    }
}

/// What some faults amount to: how many of each kind, and the area of the
/// overlaps and of the backs seen: what [`known`] compares.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub not_finite: usize,
    pub degenerate: usize,
    pub against_normals: usize,
    pub open: usize,
    pub twice: usize,
    pub inside_out: usize,
    /// Square metres of overlap that can be seen.
    pub overlap: f32,
    /// Square metres of backs seen.
    pub backs: f32,
}

impl Tally {
    /// No fault at all.
    pub const NONE: Tally = Tally {
        not_finite: 0,
        degenerate: 0,
        against_normals: 0,
        open: 0,
        twice: 0,
        inside_out: 0,
        overlap: 0.0,
        backs: 0.0,
    };

    pub fn of(faults: &[Fault]) -> Tally {
        let mut t = Tally::default();
        for f in faults {
            match f {
                Fault::NotFinite { .. } => t.not_finite += 1,
                Fault::Degenerate { .. } => t.degenerate += 1,
                Fault::AgainstNormals { .. } => t.against_normals += 1,
                Fault::Open { .. } => t.open += 1,
                Fault::Twice { .. } => t.twice += 1,
                Fault::InsideOut { .. } => t.inside_out += 1,
                Fault::Overlap { area, .. } => t.overlap += area,
                Fault::BackSeen { area, .. } => t.backs += area,
            }
        }
        t
    }

    /// Both tallies together.
    pub fn and(self, o: Tally) -> Tally {
        Tally {
            not_finite: self.not_finite + o.not_finite,
            degenerate: self.degenerate + o.degenerate,
            against_normals: self.against_normals + o.against_normals,
            open: self.open + o.open,
            twice: self.twice + o.twice,
            inside_out: self.inside_out + o.inside_out,
            overlap: self.overlap + o.overlap,
            backs: self.backs + o.backs,
        }
    }
}

impl Tally {
    /// The same tally with its areas to the nearest square centimetre (the
    /// least the checks report): what a list of known faults gives.
    pub fn rounded(&self) -> Tally {
        let cm = |a: f32| (a * 1e4).round() / 1e4;
        Tally {
            overlap: cm(self.overlap),
            backs: cm(self.backs),
            ..*self
        }
    }

    /// The tally as Rust, for a list of known faults.
    pub fn literal(&self) -> String {
        let t = self.rounded();
        let counts = [
            ("not_finite", t.not_finite),
            ("degenerate", t.degenerate),
            ("against_normals", t.against_normals),
            ("open", t.open),
            ("twice", t.twice),
            ("inside_out", t.inside_out),
        ];
        let mut fields: Vec<String> = counts
            .iter()
            .filter(|(_, n)| *n > 0)
            .map(|(k, n)| format!("{k}: {n}"))
            .collect();
        for (k, a) in [("overlap", t.overlap), ("backs", t.backs)] {
            if a > 0.0 {
                fields.push(format!("{k}: {a}"));
            }
        }
        fields.push("..Tally::NONE".into());
        format!("Tally {{ {} }}", fields.join(", "))
    }
}

/// Holds what a generator makes, part by part (`made`: each part's name
/// and the tally of its faults), to the faults known and not yet mended
/// (`known`): a part listed has exactly its listed faults (areas to a
/// square centimetre), any other has none. A listed part found
/// mended, or not made at all, is an error too: the list only shrinks.
/// The error says what to change, as Rust.
pub fn known(made: &[(String, Tally)], known: &[(&str, Tally)]) -> Result<(), String> {
    let mut wrong = Vec::new();
    for (part, tally) in made {
        let listed = known
            .iter()
            .find(|(k, _)| k == part)
            .map(|(_, t)| t.rounded());
        let found = tally.rounded();
        if listed.unwrap_or(Tally::NONE) != found {
            let was = listed.map_or("not listed".into(), |t| t.literal());
            wrong.push(format!("(\"{part}\", {}), // was {was}", found.literal()));
        }
    }
    for (part, _) in known {
        if !made.iter().any(|(m, _)| m == part) {
            wrong.push(format!("{part}: listed but not made"));
        }
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("known faults differ:\n{}", wrong.join("\n")))
    }
}

/// The faults of any mesh: not finite, no area, wound against its
/// normals, and coplanar faces facing the same way that overlap where they
/// can be seen.
pub fn surface(tris: &[Tri]) -> Vec<Fault> {
    surface_with(tris, |_, _| false)
}

/// [`surface`], leaving out overlaps of triangles that look the same
/// (`same(a, b)`, by their numbers): drawn alike, neither shows through
/// the other however they fight.
pub fn surface_with(tris: &[Tri], same: impl Fn(usize, usize) -> bool) -> Vec<Fault> {
    let mut found = Vec::new();
    let mut faces: Vec<Option<Face>> = Vec::with_capacity(tris.len());
    for (k, (face, t)) in welded(tris).into_iter().zip(tris).enumerate() {
        let face = match face {
            Ok(face) => face,
            Err(fault) => {
                found.push(fault);
                faces.push(None);
                continue;
            }
        };
        let carried: Vec3 = t.iter().map(|c| c.n).sum();
        if carried.as_dvec3().dot(face.n) < 0.0 {
            let at = t.map(|c| c.p);
            found.push(Fault::AgainstNormals { tri: k, at });
        }
        faces.push(Some(face));
    }
    // Triangles by the way they face, then by the room they take.
    let rooms: Vec<Option<(Span<3>, u32)>> = faces
        .iter()
        .map(|f| f.map(|f| (f.room(), level_of(CELL_UNITS, SPACE_SPAN, f.room()))))
        .collect();
    let mut facing: HashMap<[i64; 3], Vec<(Span<3>, usize)>> = HashMap::new();
    for (k, (face, room)) in faces.iter().zip(&rooms).enumerate() {
        if let (Some(face), Some((room, _))) = (face, room) {
            facing.entry(face.facing()).or_default().push((*room, k));
        }
    }
    let bins: HashMap<[i64; 3], Bins<3, usize>> = facing
        .into_iter()
        .map(|(way, kept)| (way, Bins::new(CELL_UNITS, SPACE_SPAN, kept)))
        .collect();
    // Each pair met once: by the smaller of the two (the first given, of
    // two alike), looking at its own level and the coarser ones, in the
    // groups facing nearly its way.
    let solids = Solids::new(&faces);
    // The last triangle each was met by.
    let mut met = vec![usize::MAX; faces.len()];
    let mut near: Vec<usize> = Vec::new();
    let mut overlaps = Vec::new();
    for (k, (a, mine)) in faces.iter().zip(&rooms).enumerate() {
        let (Some(a), Some((room, level))) = (a, mine) else {
            continue;
        };
        near.clear();
        for way in a.ways() {
            if let Some(bins) = bins.get(&way) {
                let _ = bins.meeting(*room, *level, |kept| {
                    near.extend(kept);
                    ControlFlow::Continue(())
                });
            }
        }
        for &m in &near {
            let (Some(Some(b)), Some(Some((theirs, at)))) = (faces.get(m), rooms.get(m)) else {
                continue;
            };
            let met_by_them = *at < *level || (at == level && m <= k);
            if met_by_them || !meet(*room, *theirs) {
                continue;
            }
            match met.get_mut(m) {
                Some(last) if *last != k => *last = k,
                _ => continue,
            }
            let (first, second, i, j) = if k < m { (a, b, k, m) } else { (b, a, m, k) };
            if same(i, j) {
                continue;
            }
            let Some((flat, both)) = overlap(first, second) else {
                continue;
            };
            if let Some((at, area)) = solids.shown(&flat, both) {
                overlaps.push(Fault::Overlap {
                    tris: (i, j),
                    at,
                    area,
                });
            }
        }
    }
    overlaps.sort_by_key(|f| match f {
        Fault::Overlap { tris, .. } => *tris,
        _ => (0, 0),
    });
    found.extend(overlaps);
    found
}

/// Whether two boxes meet.
fn meet<const D: usize>((la, ha): Span<D>, (lb, hb): Span<D>) -> bool {
    la.iter()
        .zip(&ha)
        .zip(lb.iter().zip(&hb))
        .all(|((la, ha), (lb, hb))| la <= hb && lb <= ha)
}

/// A triangle with area: its corners welded, in [`UNIT`]s, and the way it
/// faces as wound.
#[derive(Clone, Copy, Debug)]
struct Face {
    at: [I64Vec3; 3],
    n: DVec3,
}

impl Face {
    /// The way it faces in steps of about a degree: planes facing nearly
    /// the same way are in the same step or the next.
    fn facing(&self) -> [i64; 3] {
        (self.n * FACING).round().as_i64vec3().to_array()
    }

    /// The steps of [`Face::facing`] a face that fights it may be in: two
    /// unit normals [`SAME_WAY`] apart differ by at most this on any axis.
    fn ways(&self) -> impl Iterator<Item = [i64; 3]> + use<> {
        let alike = (2.0 * (1.0 - SAME_WAY)).sqrt();
        let reach = |grow: f64| (self.n + DVec3::splat(grow)) * FACING;
        let (lo, hi) = (reach(-alike).round(), reach(alike).round());
        let (lo, hi) = (lo.as_i64vec3(), hi.as_i64vec3());
        (lo.x..=hi.x).flat_map(move |x| {
            (lo.y..=hi.y).flat_map(move |y| (lo.z..=hi.z).map(move |z| [x, y, z]))
        })
    }

    /// The box round it, grown by the [`tolerance`] there: two faces that
    /// fight have boxes that meet.
    fn room(&self) -> Span<3> {
        let grow = self.at.iter().map(|p| tolerance(*p)).fold(0.0, f64::max);
        let grow = I64Vec3::splat((grow / UNIT).ceil() as i64);
        let lo = self.at.iter().fold(I64Vec3::MAX, |m, p| m.min(*p)) - grow;
        let hi = self.at.iter().fold(I64Vec3::MIN, |m, p| m.max(*p)) + grow;
        (lo.to_array(), hi.to_array())
    }

    /// How far `p` is in front of its plane (behind: negative), metres.
    fn off(&self, p: I64Vec3) -> f64 {
        self.n.dot(metres(p - self.at[0]))
    }
}

/// A span of [`UNIT`]s in metres.
fn metres(d: I64Vec3) -> DVec3 {
    d.as_dvec3() * UNIT
}

/// A place in metres to the nearest [`UNIT`].
fn units(p: DVec3) -> I64Vec3 {
    (p / UNIT).round().as_i64vec3()
}

/// A corner welded: the corner first met within [`WELD`] of `p` on every
/// axis (`p` itself when there is none), in [`UNIT`]s. `known` holds the
/// corners met, at most one to a cell of [`WELD`]'s size.
fn weld(known: &mut HashMap<[i64; 3], DVec3>, p: Vec3) -> I64Vec3 {
    let p = p.as_dvec3();
    let cell = (p / WELDED).floor().as_i64vec3();
    // Its own cell first: most corners have been met exactly.
    let met = std::iter::once(13).chain(0..27i64).find_map(|d| {
        let step = |e: u32| (d / 3i64.pow(e)) % 3 - 1;
        let near = cell + I64Vec3::new(step(0), step(1), step(2));
        let r = known.get(&near.to_array())?;
        ((*r - p).abs().max_element() <= WELDED).then_some(*r)
    });
    units(met.unwrap_or_else(|| {
        known.insert(cell.to_array(), p);
        p
    }))
}

/// Whether every corner of a triangle is a finite place within [`FAR`].
fn placed(t: &Tri) -> bool {
    t.iter()
        .all(|c| c.p.is_finite() && c.p.abs().max_element() <= FAR)
}

/// Each triangle as a [`Face`], or why it is none.
fn welded(tris: &[Tri]) -> Vec<Result<Face, Fault>> {
    let mut known = HashMap::new();
    tris.iter()
        .enumerate()
        .map(|(k, t)| {
            let at = t.map(|c| c.p);
            if !(placed(t) && t.iter().all(|c| c.n.is_finite())) {
                return Err(Fault::NotFinite { tri: k, at });
            }
            let [a, b, c] = at.map(|p| weld(&mut known, p));
            let n = metres(b - a).cross(metres(c - a));
            if crate::degenerate(at) || n == DVec3::ZERO {
                return Err(Fault::Degenerate { tri: k, at });
            }
            Ok(Face {
                at: [a, b, c],
                n: n.normalize(),
            })
        })
        .collect()
}

/// How far from a plane counts as on it, at `p`, metres.
fn tolerance(p: I64Vec3) -> f64 {
    let far = metres(p).abs().max_element();
    f64::from(PLANE).max(far * 8.0 * f64::from(f32::EPSILON))
}

/// A plane as two directions from a corner in it: polygons in it are
/// measured from that corner, which keeps them exact far from the origin.
struct Flat {
    o: I64Vec3,
    n: DVec3,
    u: DVec3,
    v: DVec3,
}

impl Flat {
    fn at(&self, p: I64Vec3) -> DVec2 {
        let d = metres(p - self.o);
        DVec2::new(d.dot(self.u), d.dot(self.v))
    }

    /// The place `lift` metres in front of the point `q` of the plane.
    fn back(&self, q: DVec2, lift: f64) -> DVec3 {
        metres(self.o) + self.u * q.x + self.v * q.y + self.n * lift
    }
}

/// Two directions square to the unit `n` and to each other,
/// counter-clockwise seen from where `n` points.
fn across(n: DVec3) -> (DVec3, DVec3) {
    let u = crate::across(n.as_vec3()).0.as_dvec3();
    let u = (u - n * n.dot(u)).normalize_or_zero();
    (u, n.cross(u))
}

/// Where two triangles overlap, as a polygon in the first's plane, when
/// they lie in one plane (within [`PLANE`]), face the same way and overlap
/// by over [`OVERLAP`].
fn overlap(a: &Face, b: &Face) -> Option<(Flat, Vec<DVec2>)> {
    if a.n.dot(b.n) < SAME_WAY {
        return None;
    }
    let apart = |f: &Face, p: &I64Vec3| f.off(*p).abs() > tolerance(*p);
    if b.at.iter().any(|p| apart(a, p)) || a.at.iter().any(|p| apart(b, p)) {
        return None;
    }
    // Both counter-clockwise in the plane.
    let (u, v) = across(a.n);
    let flat = Flat {
        o: a.at[0],
        n: a.n,
        u,
        v,
    };
    let (fa, fb) = (a.at.map(|p| flat.at(p)), b.at.map(|p| flat.at(p)));
    let ((la, ha), (lb, hb)) = (bounds(&fa), bounds(&fb));
    if la.cmpgt(hb).any() || lb.cmpgt(ha).any() {
        return None;
    }
    let both = edges(&fb).fold(fa.to_vec(), |p, (e0, e1)| {
        clip(&p, |q| (e1 - e0).perp_dot(q - e0))
    });
    (area(&both).0 > f64::from(OVERLAP)).then_some((flat, both))
}

/// The closed parts of a mesh: what a point can be inside of.
///
/// A set of triangles bounds a solid when each edge is run as often one
/// way as the other. Triangles that cannot be part of such a set are left
/// out: one with an edge nothing runs the other way (a sheet's rim, the rim
/// of a hole, and so on inward), then any with an edge still run more one
/// way than the other. One edge is let be: a level edge its triangle rises
/// from, a foot. A solid may stand open on its feet (a box on the ground
/// with no bottom, a turret on a roof); the level polygon its feet go
/// round closes it.
struct Solids {
    tris: Vec<[I64Vec3; 3]>,
    /// The triangles by the ground (x and z) they are over.
    columns: Bins<2, usize>,
    /// The feet, each run backwards (as the polygon closing the solid
    /// runs it), by the z they span.
    feet: Bins<1, Edge>,
    /// The heights the feet are at, in order.
    levels: Vec<i64>,
}

/// An edge as a triangle runs it.
type Edge = (I64Vec3, I64Vec3);

/// A triangle's edges in order, each with the corner across from it.
fn sides([a, b, c]: [I64Vec3; 3]) -> [(Edge, I64Vec3); 3] {
    [((a, b), c), ((b, c), a), ((c, a), b)]
}

/// Whether a triangle stands on this edge of its own: the edge level, and
/// the triangle rising from it.
fn stands(((p, q), across): (Edge, I64Vec3)) -> bool {
    p.y == q.y && across.y > p.y
}

impl Solids {
    fn new(faces: &[Option<Face>]) -> Solids {
        let mut users: HashMap<Edge, Vec<usize>> = HashMap::new();
        for (k, f) in faces.iter().enumerate() {
            for (edge, _) in f.iter().flat_map(|f| sides(f.at)) {
                users.entry(edge).or_default().push(k);
            }
        }
        // The corners of each triangle still kept.
        let mut kept: Vec<Option<[I64Vec3; 3]>> = faces.iter().map(|f| f.map(|f| f.at)).collect();
        let corners = |kept: &[Option<[I64Vec3; 3]>], k: usize| kept.get(k).copied().flatten();
        // The kept triangles that run an edge, and how many stand on it.
        let runs = |kept: &[Option<[I64Vec3; 3]>], edge: Edge| {
            let all = users.get(&edge).into_iter().flatten();
            let (mut count, mut feet) = (0usize, 0usize);
            for at in all.filter_map(|k| corners(kept, *k)) {
                count += 1;
                feet += usize::from(sides(at).iter().any(|s| s.0 == edge && stands(*s)));
            }
            (count, feet)
        };
        let back = |(p, q): Edge| (q, p);
        loop {
            // Out go the triangles with an edge nothing runs back, and
            // with them gone their neighbours' edges, and so on.
            let mut todo: Vec<usize> = (0..faces.len()).collect();
            while let Some(k) = todo.pop() {
                let Some(at) = corners(&kept, k) else {
                    continue;
                };
                if sides(at)
                    .iter()
                    .any(|s| !stands(*s) && runs(&kept, back(s.0)).0 == 0)
                {
                    if let Some(slot) = kept.get_mut(k) {
                        *slot = None;
                    }
                    for (edge, _) in sides(at) {
                        todo.extend(users.get(&back(edge)).into_iter().flatten());
                    }
                }
            }
            // Then any that run an edge more often than it is run back,
            // beyond what stands on it.
            let uneven: Vec<usize> = (0..faces.len())
                .filter(|k| {
                    corners(&kept, *k).into_iter().flat_map(sides).any(|s| {
                        let ((on, feet), (other, _)) = (runs(&kept, s.0), runs(&kept, back(s.0)));
                        !stands(s) && on > other + feet
                    })
                })
                .collect();
            if uneven.is_empty() {
                break;
            }
            for k in uneven {
                if let Some(slot) = kept.get_mut(k) {
                    *slot = None;
                }
            }
        }
        let tris: Vec<[I64Vec3; 3]> = kept.iter().copied().flatten().collect();
        let columns = tris.iter().enumerate().map(|(k, at)| {
            let lo = at.iter().fold(I64Vec3::MAX, |m, p| m.min(*p));
            let hi = at.iter().fold(I64Vec3::MIN, |m, p| m.max(*p));
            (([lo.x, lo.z], [hi.x, hi.z]), k)
        });
        let columns = Bins::new(CELL_UNITS, FLAT_SPAN, columns);
        let mut levels = Vec::new();
        let mut feet = Vec::new();
        for &(p, q) in users.keys() {
            let ((on, _), (other, _)) = (runs(&kept, (p, q)), runs(&kept, (q, p)));
            for _ in other..on {
                levels.push(p.y);
                feet.push((([p.z.min(q.z)], [p.z.max(q.z)]), (q, p)));
            }
        }
        let mut solids = Solids {
            tris,
            columns,
            feet: Bins::new(CELL_UNITS, FLAT_SPAN, feet),
            levels,
        };
        solids.levels.sort_unstable();
        solids.levels.dedup();
        solids
    }

    /// How many solids `q` is inside (less those wound inward round it):
    /// the faces straight up from it, those passed from behind less those
    /// passed from the front. It is counted in whole numbers, as from a
    /// point a hair off `q` to one side, so that it is in no edge's line.
    fn winding(&self, q: I64Vec3) -> i64 {
        // A point is in one cell of each level: each face and foot met once.
        let mut count = 0;
        let _ = self.columns.meeting(([q.x, q.z], [q.x, q.z]), 0, |kept| {
            let tris = kept.iter().filter_map(|k| self.tris.get(*k));
            count += tris.map(|t| over(*t, q)).sum::<i64>();
            ControlFlow::Continue(())
        });
        let _ = self.feet.meeting(([q.z], [q.z]), 0, |kept| {
            let feet = kept.iter().filter(|(a, _)| a.y > q.y);
            count -= feet.map(|(a, b)| round(*a, *b, q)).sum::<i64>();
            ControlFlow::Continue(())
        });
        count
    }

    /// What can be seen of an overlap (a polygon in `flat`'s plane): its
    /// middle and area, when over [`OVERLAP`]. The polygon is cut along
    /// every line where a solid's face, or the level it stands open at,
    /// crosses the plane just in front of it, and the pieces whose front is
    /// inside a solid are left out.
    fn shown(&self, flat: &Flat, both: Vec<DVec2>) -> Option<(Vec3, f32)> {
        // In front by more than counts as in the plane.
        let lift = 2.0 * tolerance(flat.o);
        let front = |q: DVec2| units(flat.back(q, lift));
        let lo = both.iter().fold(I64Vec3::MAX, |m, q| m.min(front(*q)));
        let hi = both.iter().fold(I64Vec3::MIN, |m, q| m.max(front(*q)));
        let everywhere = (DVec2::MIN, DVec2::MAX);
        let mut pieces = vec![both];
        for level in self.levels.iter().filter(|y| lo.y <= **y && **y <= hi.y) {
            let above = |q: DVec2| flat.back(q, lift).y - *level as f64 * UNIT;
            pieces = split(pieces, above, everywhere);
        }
        // The solids' faces over the ground it is over.
        let mut over: Vec<usize> = Vec::new();
        let _ = self
            .columns
            .meeting(([lo.x, lo.z], [hi.x, hi.z]), 0, |kept| {
                over.extend(kept);
                ControlFlow::Continue(())
            });
        let mut tried = HashSet::new();
        for k in over {
            let Some(t) = self.tris.get(k).filter(|_| tried.insert(k)) else {
                continue;
            };
            // Where its edges pass through the plane in front.
            let ends: Vec<DVec2> = sides(*t)
                .iter()
                .filter_map(|((p, q), _)| {
                    let (dp, dq) = (
                        flat.n.dot(metres(*p - flat.o)) - lift,
                        flat.n.dot(metres(*q - flat.o)) - lift,
                    );
                    ((dp > 0.0) != (dq > 0.0))
                        .then(|| flat.at(*p).lerp(flat.at(*q), dp / (dp - dq)))
                })
                .collect();
            let &[e0, e1] = ends.as_slice() else { continue };
            if e0.distance_squared(e1) < SLIVER {
                continue;
            }
            let along = |q: DVec2| (e1 - e0).perp_dot(q - e0);
            pieces = split(pieces, along, (e0.min(e1), e0.max(e1)));
        }
        let (area, middle) = pieces
            .iter()
            .map(|p| area(p))
            .filter(|(_, middle)| self.winding(front(*middle)) <= 0)
            .fold((0.0, DVec2::ZERO), |(s, m), (a, c)| (s + a, m + c * a));
        (area > f64::from(OVERLAP)).then(|| (flat.back(middle / area, 0.0).as_vec3(), area as f32))
    }
}

/// Each of some convex polygons that reaches into the box `near`, cut in
/// two along the line where `side` is zero.
fn split(
    pieces: Vec<Vec<DVec2>>,
    side: impl Fn(DVec2) -> f64,
    near: (DVec2, DVec2),
) -> Vec<Vec<DVec2>> {
    let mut out = Vec::with_capacity(pieces.len() + 1);
    for piece in pieces {
        let (lo, hi) = bounds(&piece);
        let halves = [clip(&piece, &side), clip(&piece, |q| -side(q))];
        if lo.cmpgt(near.1).any()
            || near.0.cmpgt(hi).any()
            || halves.iter().any(|h| area(h).0 <= SLIVER)
        {
            out.push(piece);
        } else {
            out.extend(halves);
        }
    }
    out
}

/// A whole number as wide as the sums below need.
fn wide(v: i64) -> i128 {
    i128::from(v)
}

/// Which way `p`, `r`, `s` turn seen from above (over x and z): twice the
/// triangle's area there, negative when it faces up.
fn turn(p: I64Vec3, r: I64Vec3, s: I64Vec3) -> i128 {
    wide(r.x - p.x) * wide(s.z - p.z) - wide(r.z - p.z) * wide(s.x - p.x)
}

/// The side of the line from `p` to `r` (seen from above) that `q` is on:
/// 1 or -1, as [`turn`]'s sign. A `q` on the line counts as a hair along x
/// from it, or along z where the line runs along x: so never on it, and
/// on opposite sides for the two triangles that share an edge.
fn side(p: I64Vec3, r: I64Vec3, q: I64Vec3) -> i128 {
    match turn(p, r, q).signum() {
        0 if r.z != p.z => -wide(r.z - p.z).signum(),
        0 => wide(r.x - p.x).signum(),
        s => s,
    }
}

/// Whether a triangle is straight up from `q`: 1 when `q` is behind it
/// (it faces up), -1 when in front (it faces down), 0 when it is not over
/// `q`, stands upright or is below.
fn over([a, b, c]: [I64Vec3; 3], q: I64Vec3) -> i64 {
    let way = turn(a, b, c).signum();
    if way == 0
        || [(a, b), (b, c), (c, a)]
            .iter()
            .any(|(p, r)| side(*p, *r, q) != way)
    {
        return 0;
    }
    // Above q when q is on the side of its plane that its underside is.
    let [nx, ny, nz] = cross(b - a, c - a);
    let height = nx * wide(a.x - q.x) + ny * wide(a.y - q.y) + nz * wide(a.z - q.z);
    if height.signum() == -way {
        -way as i64
    } else {
        0
    }
}

/// How often the level edge from `a` to `b` goes round `q` seen from above
/// (over x and z): its share of the count, 1 or -1 where it crosses the
/// line from `q` along x, the same hair off as [`side`].
fn round(a: I64Vec3, b: I64Vec3, q: I64Vec3) -> i64 {
    let (up, down) = (a.z <= q.z && q.z < b.z, b.z <= q.z && q.z < a.z);
    match side(a, b, q) {
        1 if up => 1,
        -1 if down => -1,
        _ => 0,
    }
}

/// The cross product of two spans, whole.
fn cross(u: I64Vec3, v: I64Vec3) -> [i128; 3] {
    [
        wide(u.y) * wide(v.z) - wide(u.z) * wide(v.y),
        wide(u.z) * wide(v.x) - wide(u.x) * wide(v.z),
        wide(u.x) * wide(v.y) - wide(u.y) * wide(v.x),
    ]
}

/// The faces that show their backs to a viewer far off looking along
/// `toward`: each triangle facing away from the viewer, less what is
/// covered by faces nearer the viewer, when over [`OVERLAP`] of the view
/// is left. A face turned to the viewer covers a back in its own plane too
/// (within [`PLANE`]: the other side of a sheet drawn from both sides);
/// another back does not, so backs in one place all show. Triangles [`surface`] faults for being not finite or
/// having no area are left out, and those edge on to the view show neither
/// side.
pub fn backs(tris: &[Tri], toward: Vec3) -> Vec<Fault> {
    let d = toward.as_dvec3().normalize_or_zero();
    let (u, v) = across(d);
    // Each triangle in the view: counter-clockwise, with its depth.
    let views: Vec<Option<View>> = welded(tris)
        .into_iter()
        .map(|face| {
            let face = face.ok()?;
            let at = face.at.map(metres);
            let [a, b, c] = at.map(|p| DVec2::new(p.dot(u), p.dot(v)));
            let twice = (b - a).perp_dot(c - a);
            let longest = (b - a).length().max((c - b).length()).max((a - c).length());
            if twice.abs() < f64::from(crate::THIN) * longest {
                return None;
            }
            // Its depth at a point of the view: its slope from corner a.
            let (e1, e2) = (b - a, c - a);
            let [za, zb, zc] = at.map(|p| p.dot(d));
            let slope =
                ((zb - za) * DVec2::new(e2.y, -e2.x) + (zc - za) * DVec2::new(-e1.y, e1.x)) / twice;
            let back = twice > 0.0;
            let p = if back { [a, b, c] } else { [a, c, b] };
            let (lo, hi) = bounds(&p);
            Some(View {
                p,
                depth: (a, za, slope),
                back,
                lo,
                hi,
                near: za.min(zb).min(zc),
                far: za.max(zb).max(zc),
                slack: tolerance(face.at[0]),
            })
        })
        .collect();
    // The triangles by the room they take in the view, each cell's the
    // farthest first.
    let mut order: Vec<(f64, usize)> = views
        .iter()
        .enumerate()
        .filter_map(|(k, t)| Some((t.as_ref()?.near, k)))
        .collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    let bins = Bins::new(
        LOOK,
        FLAT_SPAN,
        order
            .iter()
            .filter_map(|&(near, k)| Some((views.get(k)?.as_ref()?.room(), (near, k)))),
    );
    let mut found = Vec::new();
    // The last triangle each was tried against.
    let mut tried = vec![usize::MAX; views.len()];
    for (k, t) in views.iter().enumerate() {
        let Some(t) = t.as_ref().filter(|t| t.back) else {
            continue;
        };
        let mut left = vec![t.p.to_vec()];
        // Takes from what is left of it what `m` covers; whether nothing is.
        let mut cover = |m: usize, left: &mut Vec<Vec<DVec2>>| {
            match tried.get_mut(m) {
                Some(last) if *last != k && m != k => *last = k,
                _ => return left.is_empty(),
            }
            let Some(Some(o)) = views.get(m) else {
                return left.is_empty();
            };
            if o.lo.cmpgt(t.hi).any() || t.lo.cmpgt(o.hi).any() || o.near > t.far + t.slack {
                return left.is_empty();
            }
            // A face turned to the viewer covers what is behind it or in its
            // own plane (a sheet's other side); another back covers only
            // what is clear behind it: two backs in one place both show.
            let reach = if o.back { -t.slack } else { t.slack };
            let cover = clip(&o.p, |q| t.depth(q) + reach - o.depth(q));
            if area(&cover).0 > SLIVER {
                *left = left.iter().flat_map(|p| subtract(p, &cover)).collect();
            }
            left.is_empty()
        };
        // First the triangles given next to it, the rest of its own shape:
        // most backs are covered by the face next to them. Then what is in
        // front of it where it is in the view.
        let beside = k.saturating_sub(BESIDE)..=k + BESIDE;
        if !beside.into_iter().any(|m| cover(m, &mut left)) {
            let _ = bins.meeting(t.room(), 0, |cell| {
                let from = cell.partition_point(|(near, _)| *near > t.far + t.slack);
                match cell.iter().skip(from).any(|(_, m)| cover(*m, &mut left)) {
                    true => ControlFlow::Break(()),
                    false => ControlFlow::Continue(()),
                }
            });
        }
        let (seen, middle) = left
            .iter()
            .map(|p| area(p))
            .fold((0.0, DVec2::ZERO), |(s, m), (a, c)| (s + a, m + c * a));
        if seen > f64::from(OVERLAP) {
            let q = middle / seen;
            found.push(Fault::BackSeen {
                tri: k,
                at: (u * q.x + v * q.y + d * t.depth(q)).as_vec3(),
                area: seen as f32,
            });
        }
    }
    found
}

/// A triangle as a far viewer sees it.
struct View {
    /// Its corners in the view, counter-clockwise.
    p: [DVec2; 3],
    /// A corner in the view, its depth, and how depth grows from it.
    depth: (DVec2, f64, DVec2),
    /// Whether the viewer sees its back.
    back: bool,
    lo: DVec2,
    hi: DVec2,
    near: f64,
    far: f64,
    /// How far behind another it still counts as in its plane.
    slack: f64,
}

impl View {
    /// The box round it in the view, in [`UNIT`]s.
    fn room(&self) -> Span<2> {
        let at = |q: DVec2| (q / UNIT).floor().as_i64vec2().to_array();
        (at(self.lo), (self.hi / UNIT).ceil().as_i64vec2().to_array())
    }

    /// How far from the viewer its plane is at `q` of the view.
    fn depth(&self, q: DVec2) -> f64 {
        let (a, za, slope) = self.depth;
        za + slope.dot(q - a)
    }
}

/// The faults of a solid: holes, triangles wound against their
/// neighbours, and pieces (triangles joined by their edges) wound inward.
/// Corners within [`WELD`] are one. A piece's volume is summed in whole
/// numbers, so its sign is exact; a hollow inside a solid is a piece wound
/// inward, and is reported: check it apart.
pub fn closed(tris: &[Tri]) -> Vec<Fault> {
    let place = |p: I64Vec3| metres(p).as_vec3();
    let mut found: Vec<Fault> = Vec::new();
    let mut known = HashMap::new();
    // Each edge as run: how many triangles run it.
    let mut edges: HashMap<Edge, usize> = HashMap::new();
    // The pieces: each triangle's piece is the root it leads to.
    let mut root: Vec<usize> = (0..tris.len()).collect();
    let mut first: HashMap<Edge, usize> = HashMap::new();
    let mut corners: Vec<Option<[I64Vec3; 3]>> = Vec::with_capacity(tris.len());
    for (k, t) in tris.iter().enumerate() {
        if !placed(t) {
            let at = t.map(|c| c.p);
            found.push(Fault::NotFinite { tri: k, at });
            corners.push(None);
            continue;
        }
        let at = t.map(|c| weld(&mut known, c.p));
        corners.push(Some(at));
        // An edge welded to a point is none.
        for ((p, q), _) in sides(at).into_iter().filter(|((p, q), _)| p != q) {
            *edges.entry((p, q)).or_default() += 1;
            let either = if p.to_array() < q.to_array() {
                (p, q)
            } else {
                (q, p)
            };
            let j = *first.entry(either).or_insert(k);
            let (a, b) = (find(&mut root, j), find(&mut root, k));
            if let Some(slot) = root.get_mut(a) {
                *slot = b;
            }
        }
    }
    let mut holes: Vec<Fault> = edges
        .iter()
        .filter_map(|(&(p, q), &count)| {
            let edge = (place(p), place(q));
            if count > 1 {
                Some(Fault::Twice { edge })
            } else {
                (!edges.contains_key(&(q, p))).then_some(Fault::Open { edge })
            }
        })
        .collect();
    // The same faults in the same order every run.
    holes.sort_by_key(|f| f.to_string());
    if holes.is_empty() {
        // Each piece's volume, six times over, from a corner of its own.
        let mut pieces: HashMap<usize, (I64Vec3, i128)> = HashMap::new();
        for (k, at) in corners.iter().enumerate() {
            let Some([a, b, c]) = *at else { continue };
            let (o, six) = pieces.entry(find(&mut root, k)).or_insert((a, 0));
            let ([x, y, z], a) = (cross(b - *o, c - *o), a - *o);
            *six = six.saturating_add(x * wide(a.x) + y * wide(a.y) + z * wide(a.z));
        }
        let mut inward: Vec<(I64Vec3, i128)> =
            pieces.into_values().filter(|(_, six)| *six <= 0).collect();
        inward.sort_by_key(|(o, _)| o.to_array());
        holes.extend(inward.into_iter().map(|(o, six)| Fault::InsideOut {
            at: place(o),
            volume: (six as f64 * UNIT.powi(3) / 6.0) as f32,
        }));
    }
    found.extend(holes);
    found
}

/// The root of `k`'s piece, shortening the way to it.
fn find(root: &mut [usize], mut k: usize) -> usize {
    while let Some(&r) = root.get(k) {
        if r == k {
            break;
        }
        let up = root.get(r).copied().unwrap_or(r);
        if let Some(slot) = root.get_mut(k) {
            *slot = up;
        }
        k = r;
    }
    k
}

/// The box round some points of a plane.
fn bounds(p: &[DVec2]) -> (DVec2, DVec2) {
    let lo = p.iter().fold(DVec2::MAX, |m, q| m.min(*q));
    let hi = p.iter().fold(DVec2::MIN, |m, q| m.max(*q));
    (lo, hi)
}

/// A polygon's edges, in order.
fn edges(p: &[DVec2]) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
    p.iter().copied().zip(p.iter().cycle().skip(1).copied())
}

/// What of a convex polygon lies where `side` is not negative, `side`
/// growing evenly across the plane: one side of a line.
fn clip(poly: &[DVec2], side: impl Fn(DVec2) -> f64) -> Vec<DVec2> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (p, q) in edges(poly) {
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            out.push(p);
        }
        if (sp >= 0.0) != (sq >= 0.0) {
            out.push(p + (q - p) * (sp / (sp - sq)));
        }
    }
    out
}

/// A convex polygon less a counter-clockwise convex one: the convex pieces
/// outside each of its edges in turn (the polygon whole when they do not
/// meet).
fn subtract(poly: &[DVec2], hole: &[DVec2]) -> Vec<Vec<DVec2>> {
    let mut pieces = Vec::new();
    let mut rest = poly.to_vec();
    for (e0, e1) in edges(hole) {
        let inside = |q: DVec2| (e1 - e0).perp_dot(q - e0);
        let out = clip(&rest, |q| -inside(q));
        if area(&out).0 > SLIVER {
            pieces.push(out);
        }
        rest = clip(&rest, inside);
    }
    if area(&rest).0 > SLIVER {
        pieces
    } else {
        vec![poly.to_vec()]
    }
}

/// A polygon's area and its middle.
fn area(poly: &[DVec2]) -> (f64, DVec2) {
    let o = poly.first().copied().unwrap_or_default();
    let (twice, sum) = edges(poly).fold((0.0, DVec2::ZERO), |(s, m), (p, q)| {
        let c = (p - o).perp_dot(q - o);
        (s + c, m + (p + q - 2.0 * o) * c)
    });
    if twice.abs() < SLIVER {
        return (0.0, o);
    }
    (twice * 0.5, o + sum / (3.0 * twice))
}
