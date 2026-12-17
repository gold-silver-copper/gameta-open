//! What simulated things look like: meshes bound to a rigid body, meshes skinned to the nodes of a
//! soft body so they dent and bend exactly as its beams do, and rods drawn along beams.
//!
//! Drawing reads only body poses (`Poses`) and a time, so the same parts draw the live
//! simulation, its interpolation between steps and the crash replay. What breaks is remembered
//! with the time it broke (`Part::wear`), so a replay shows rods and skin whole before then.
//!
//! A skinned vertex is embedded in a tetrahedron of nearby nodes as they stood when the skin was
//! made: its position is a fixed affine combination of those four nodes, so it follows them
//! exactly through any motion. A rigid move of the nodes moves it rigidly; a crumple moves it
//! with the nearest nodes. Where the nodes near a vertex lie in one plane, the fourth corner is
//! the plane's normal, carried with the three nodes. Nodes are points: a node's own turning
//! (a rigid body used as a node) does not turn the skin.
//!
//! A skin tears, for good, where a beam snaps (the triangles between the vertices nearest each
//! of its two nodes) and wherever its triangles stretch past `TEAR` times their rest edges.

use crate::sets::borrego::people::Blend;
use crate::sets::borrego::render::{Bent, BentVertex, Vertex};
use glam::{DMat3, DQuat, DVec3, Mat3, Quat, Vec3};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use vehicles::body::Frame;
use vehicles::chain::Chain;
use vehicles::look::{self as draw, Strut, Weight};
use xpbd::{BeamId, BodyId, BrokenBeam, Sim};

/// A skin triangle stretched past this share of its rest edge lengths is torn.
const TEAR: f64 = 1.6;
/// How many of the nearest nodes a skinned vertex picks its tetrahedron from.
const CANDIDATES: usize = 8;

/// Where a body is and how it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub pos: DVec3,
    pub rot: DQuat,
}

impl Pose {
    /// The pose `t` (0..1) of the way from `self` to `next`.
    pub fn blend(&self, next: &Pose, t: f64) -> Pose {
        Pose {
            pos: self.pos.lerp(next.pos, t),
            rot: self.rot.slerp(next.rot, t),
        }
    }

    /// A point given in this pose's frame, in the world.
    pub fn apply(&self, local: DVec3) -> DVec3 {
        self.pos + self.rot * local
    }

    /// The same pose, as the vehicles crate's rigid move.
    pub fn frame(&self) -> Frame {
        Frame {
            at: self.pos,
            turn: self.rot,
        }
    }

    /// `other` seen from this pose's frame.
    pub fn relative(&self, other: &Pose) -> Pose {
        let inv = self.rot.inverse();
        Pose {
            pos: inv * (other.pos - self.pos),
            rot: inv * other.rot,
        }
    }
}

/// Every body's pose at one moment, in id order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Poses(Vec<(BodyId, Pose)>);

impl Poses {
    pub fn capture(sim: &Sim) -> Poses {
        // `Sim::bodies` runs in slot order, which is id order.
        let mut all: Vec<(BodyId, Pose)> = sim
            .bodies()
            .map(|(id, b)| {
                (
                    id,
                    Pose {
                        pos: b.position,
                        rot: b.rotation,
                    },
                )
            })
            .collect();
        all.sort_by_key(|(id, _)| *id);
        Poses(all)
    }

    pub fn get(&self, id: BodyId) -> Option<Pose> {
        let i = self.0.binary_search_by_key(&id, |(k, _)| *k).ok()?;
        self.0.get(i).map(|(_, p)| *p)
    }

    /// `t` of the way from `self` to `next`. A body in only one of them (made or removed in
    /// between) is there for the nearer half.
    pub fn blend(&self, next: &Poses, t: f64) -> Poses {
        let mut out: Vec<(BodyId, Pose)> = next
            .0
            .iter()
            .filter_map(|(id, p)| match self.get(*id) {
                Some(was) => Some((*id, was.blend(p, t))),
                None => (t >= 0.5).then_some((*id, *p)),
            })
            .collect();
        if t < 0.5 {
            out.extend(self.0.iter().filter(|(id, _)| next.get(*id).is_none()));
            out.sort_by_key(|(id, _)| *id);
        }
        Poses(out)
    }
}

/// A triangle mesh in its own frame, with sRGB colours.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub colours: Vec<[u8; 4]>,
    pub tris: Vec<[u32; 3]>,
}

impl Mesh {
    pub(crate) fn vertex(&mut self, p: Vec3, n: Vec3, colour: [u8; 4]) -> u32 {
        self.positions.push(p);
        self.normals.push(n);
        self.colours.push(colour);
        self.positions.len() as u32 - 1
    }

    /// A box with half extents `half`, centred on the origin.
    pub fn cuboid(half: Vec3, colour: [u8; 4]) -> Mesh {
        let mut m = Mesh::default();
        crate::sets::borrego::mesh::cuboid(&mut m, Vec3::ZERO, half, Mat3::IDENTITY, colour);
        m
    }

    /// A tube of radius `r` along X from `x0` to `x1`, open at the ends, in `rings` sections:
    /// enough sections for it to bend smoothly when skinned.
    pub fn tube(x0: f32, x1: f32, r: f32, sides: usize, rings: u32, colour: [u8; 4]) -> Mesh {
        let mut m = Mesh::default();
        let rings = rings.max(1);
        let around: Vec<_> = ::mesh::ring(Vec3::ZERO, Vec3::X, r, sides).collect();
        let sides = around.len() as u32;
        for k in 0..=rings {
            let x = Vec3::X * (x0 + (x1 - x0) * k as f32 / rings as f32);
            for c in &around {
                m.vertex(x + c.p, c.n, colour);
            }
        }
        for k in 0..rings {
            for i in 0..sides {
                let j = (i + 1) % sides;
                let at = |k: u32, i: u32| k * sides + i;
                m.tris.push([at(k, i), at(k, j), at(k + 1, j)]);
                m.tris.push([at(k, i), at(k + 1, j), at(k + 1, i)]);
            }
        }
        m
    }

    /// A closed cylinder about the X axis, `half` either side of the origin: a wheel. The tread
    /// alternates `tread` and `dark` in knobs, so its turning shows.
    pub fn wheel(r: f32, half: f32, sides: usize, tread: [u8; 4], dark: [u8; 4]) -> Mesh {
        let mut m = Mesh::default();
        let side = ::mesh::cylinder(-Vec3::X * half, Vec3::X * 2.0 * half, (r, r), sides);
        for (i, q) in side.into_iter().enumerate() {
            let colour = if i % 2 == 0 { tread } else { dark };
            crate::sets::borrego::mesh::face(&mut m, q.map(|c| c.p), colour);
        }
        for s in [-1.0, 1.0] {
            for t in ::mesh::disc(Vec3::X * half * s, Vec3::X * s, r * 0.999, sides) {
                crate::sets::borrego::mesh::add(&mut m, t, dark);
            }
        }
        m
    }

    /// A capsule along Y: a cylinder `half` either side of the origin capped by half spheres of
    /// radius `r`.
    pub fn capsule(half: f32, r: f32, colour: [u8; 4]) -> Mesh {
        let mut m = Mesh::default();
        let (sides, bands) = (12u32, 4u32);
        // Rows from the bottom pole to the top pole; each row a ring of `sides`.
        let mut rows: Vec<(f32, f32, f32)> = Vec::new(); // (y centre, ring radius, normal y)
        for k in 0..=bands {
            let a = -std::f32::consts::FRAC_PI_2 * (1.0 - k as f32 / bands as f32);
            rows.push((-half, a.cos(), a.sin()));
        }
        for k in 0..=bands {
            let a = std::f32::consts::FRAC_PI_2 * k as f32 / bands as f32;
            rows.push((half, a.cos(), a.sin()));
        }
        for &(y, ring, ny) in &rows {
            for i in 0..sides {
                let a = i as f32 / sides as f32 * std::f32::consts::TAU;
                let n = Vec3::new(a.cos() * ring, ny, a.sin() * ring);
                m.vertex(Vec3::Y * y + n * r, n, colour);
            }
        }
        for k in 0..rows.len() as u32 - 1 {
            for i in 0..sides {
                let j = (i + 1) % sides;
                let at = |k: u32, i: u32| k * sides + i;
                m.tris.push([at(k, i), at(k + 1, j), at(k, j)]);
                m.tris.push([at(k, i), at(k + 1, i), at(k + 1, j)]);
            }
        }
        m
    }
}

/// A mesh carried rigidly by a body, in the body's frame. The renderer keeps it on the GPU,
/// known by `id`, and moves it there each frame, so it is never rebuilt on the CPU.
#[derive(Debug)]
pub struct Carried {
    pub id: u64,
    pub mesh: Mesh,
}

impl Carried {
    pub fn new(mesh: Mesh) -> Arc<Carried> {
        Arc::new(Carried {
            id: next_id(),
            mesh,
        })
    }
}

/// A number no other mesh the GPU keeps has.
pub fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A carried mesh as drawn this frame: turned by `turn`, then moved to `at`.
#[derive(Clone, Debug)]
pub struct Placed {
    pub mesh: Arc<Carried>,
    pub turn: Quat,
    pub at: Vec3,
}

/// Something drawn: its look and what moves it.
#[derive(Clone, Debug)]
pub enum Part {
    /// A mesh carried rigidly by one body.
    Rigid { body: BodyId, mesh: Arc<Carried> },
    /// A mesh skinned to soft-body nodes.
    Skinned(Skin),
    /// A rod of `radius` along each beam until it broke.
    Rods {
        rods: Vec<Rod>,
        radius: f32,
        colour: [u8; 4],
    },
    /// A figure blended over the bones of a ragdoll.
    Blended(Blend),
    /// A part between two bodies' mount points, whole until they pulled it apart.
    Strut {
        strut: Strut,
        weights: Vec<Weight>,
        broke: f64,
    },
    /// The bike's chain, rebuilt each frame until it came off.
    Chain { chain: Chain, off: f64 },
}

/// A beam as drawn: its bodies and anchors as made, and when it broke.
#[derive(Clone, Debug)]
pub struct Rod {
    beam: BeamId,
    bodies: (BodyId, BodyId),
    anchors: (DVec3, DVec3),
    broke: f64,
}

impl Part {
    /// `mesh` carried by `body`, its frame standing at `placed` in the world as the body stands
    /// now.
    pub fn rigid(sim: &Sim, body: BodyId, mesh: Mesh, placed: Pose) -> Option<Part> {
        let b = sim.body(body)?;
        let frame = Pose {
            pos: b.position,
            rot: b.rotation,
        }
        .relative(&placed);
        let mut mesh = mesh;
        for p in &mut mesh.positions {
            *p = frame.apply(p.as_dvec3()).as_vec3();
        }
        for n in &mut mesh.normals {
            *n = (frame.rot * n.as_dvec3()).as_vec3();
        }
        Some(Part::Rigid {
            body,
            mesh: Carried::new(mesh),
        })
    }

    /// The chain, on its sprockets as yet.
    pub fn chain(chain: Chain) -> Part {
        Part::Chain {
            chain,
            off: f64::INFINITY,
        }
    }

    /// A part between two bodies, whole as yet.
    pub fn strut(strut: Strut) -> Part {
        let weights = strut.weights();
        Part::Strut {
            strut,
            weights,
            broke: f64::INFINITY,
        }
    }

    /// Rods along `beams` as they stand now.
    pub fn rods(sim: &Sim, beams: &[BeamId], radius: f32, colour: [u8; 4]) -> Part {
        let rods = beams
            .iter()
            .filter_map(|id| {
                let b = sim.beam(*id)?;
                Some(Rod {
                    beam: *id,
                    bodies: b.bodies(),
                    anchors: b.anchors(),
                    broke: f64::INFINITY,
                })
            })
            .collect();
        Part::Rods {
            rods,
            radius,
            colour,
        }
    }

    /// Says beam `old` of its rods is gone, replaced by `new` (the same member, tied to something
    /// else now) or by nothing, as of time `now`.
    pub fn rehung(&mut self, sim: &Sim, old: BeamId, new: Option<BeamId>, now: f64) {
        let Part::Rods { rods, .. } = self else {
            return;
        };
        for r in rods.iter_mut().filter(|r| r.beam == old) {
            match new.and_then(|id| Some((id, sim.beam(id)?))) {
                Some((id, b)) => {
                    r.beam = id;
                    r.bodies = b.bodies();
                    r.anchors = b.anchors();
                }
                None => r.broke = r.broke.min(now),
            }
        }
    }

    /// Whether any body it is drawn with is still in `sim`.
    pub fn drawn(&self, sim: &Sim) -> bool {
        let there = |id: &BodyId| sim.body(*id).is_some();
        match self {
            Part::Rigid { body, .. } => there(body),
            Part::Skinned(skin) => skin.nodes.iter().any(there),
            Part::Rods { rods, .. } => rods
                .iter()
                .any(|r| there(&r.bodies.0) || there(&r.bodies.1)),
            Part::Blended(b) => b.drawn(sim),
            Part::Strut { strut, .. } => strut.ends.iter().any(|e| there(&e.body)),
            Part::Chain { chain, .. } => there(&chain.hub),
        }
    }

    /// About how many triangles it lays out on the CPU, to share the drawing out evenly between threads.
    pub fn size(&self) -> usize {
        match self {
            // Drawn on the GPU.
            Part::Rigid { .. } => 0,
            Part::Skinned(skin) => skin.tris.len(),
            Part::Rods { rods, .. } => rods.len() * 12,
            Part::Blended(b) => b.mesh.indices.len() / 3,
            Part::Strut { strut, .. } => strut.mesh.indices.len() / 3,
            // Rebuilt each frame: about a bike chain's links.
            Part::Chain { .. } => 1000,
        }
    }

    /// Takes in what broke in the step that ended at time `now`, the bodies then at `poses`.
    pub fn wear(&mut self, poses: &Poses, broken: &[BrokenBeam], now: f64) {
        match self {
            Part::Rigid { .. } | Part::Blended(_) => {}
            Part::Chain { chain, off } => {
                if let (Some(engine), Some(hub)) = (poses.get(chain.engine), poses.get(chain.hub))
                    && chain.thrown(&engine.frame(), &hub.frame())
                {
                    *off = off.min(now);
                }
            }
            Part::Strut { strut, broke, .. } => {
                let [a, b] = strut.ends;
                if let (Some(pa), Some(pb)) = (poses.get(a.body), poses.get(b.body))
                    && strut.torn(&pa.frame(), &pb.frame())
                {
                    *broke = broke.min(now);
                }
            }
            Part::Skinned(skin) => skin.wear(poses, broken, now),
            Part::Rods { rods, .. } => {
                for r in rods.iter_mut() {
                    if broken.iter().any(|b| b.id == r.beam) {
                        r.broke = r.broke.min(now);
                    }
                }
            }
        }
    }

    /// Where a carried mesh is drawn with `poses`: its body's pose (in f32: the turn and the
    /// shift are taken from f64). None for every other part, which `draw` lays out.
    pub fn placed(&self, poses: &Poses) -> Option<Placed> {
        let Part::Rigid { body, mesh } = self else {
            return None;
        };
        let pose = poses.get(*body)?;
        Some(Placed {
            mesh: Arc::clone(mesh),
            turn: pose.rot.as_quat(),
            at: pose.pos.as_vec3(),
        })
    }

    /// A skin or figure as bent on the GPU with `poses` at time `time`: None for every other
    /// part, and for one with a node or bone gone, which `draw` lays out.
    pub fn bent(&self, poses: &Poses, time: f64) -> Option<Bent> {
        match self {
            Part::Skinned(skin) => skin.bent(poses, time),
            Part::Blended(b) => b.bent(poses),
            _ => None,
        }
    }

    /// Appends this part's triangles, as drawn with `poses` at time `time`, to `out`. A carried
    /// mesh is not among them (see `placed`), nor a skin or figure the GPU bends (`bent`).
    pub fn draw(&self, poses: &Poses, time: f64, out: &mut Vec<Vertex>) {
        match self {
            // Placed on the GPU instead (`placed`).
            Part::Rigid { .. } => {}
            Part::Blended(b) => b.draw(poses, out),
            Part::Strut {
                strut,
                weights,
                broke,
            } => {
                let [a, b] = strut.ends;
                let (Some(pa), Some(pb)) = (poses.get(a.body), poses.get(b.body)) else {
                    return;
                };
                let whole = time < *broke;
                let moves = strut.moves(&pa.frame(), &pb.frame(), whole);
                let moved = draw::blend(&strut.mesh, weights, &moves);
                let vertices: Vec<Vertex> = moved
                    .iter()
                    .zip(&strut.mesh.vertices)
                    .map(|((p, n), v)| Vertex::new(*p, *n, v.colour))
                    .collect();
                let tris = strut.mesh.indices.as_chunks::<3>().0;
                if whole {
                    lay_out(&vertices, tris, out);
                } else {
                    // Come apart: what spanned the two ends (a spring, a shaft) is gone, each
                    // end's piece stays on its body.
                    let share = |i: u32| strut.shares.get(i as usize).copied().unwrap_or(0.0);
                    let kept: Vec<[u32; 3]> = tris
                        .iter()
                        .filter(|t| {
                            let shares = t.map(share);
                            shares == [0.0; 3] || shares == [1.0; 3]
                        })
                        .copied()
                        .collect();
                    lay_out(&vertices, &kept, out);
                }
            }
            Part::Chain { chain, off } => {
                let (Some(engine), Some(hub), Some(arm)) = (
                    poses.get(chain.engine),
                    poses.get(chain.hub),
                    poses.get(chain.arm),
                ) else {
                    return;
                };
                if time < *off {
                    let mesh = chain.mesh(&engine.frame(), &hub.frame(), &arm.frame());
                    let vertices: Vec<Vertex> = mesh
                        .vertices
                        .iter()
                        .map(|v| Vertex::new(v.p, v.n, v.colour))
                        .collect();
                    lay_out(&vertices, mesh.indices.as_chunks::<3>().0, out);
                }
            }
            Part::Skinned(skin) => skin.draw(poses, time, out),
            Part::Rods {
                rods,
                radius,
                colour,
            } => {
                for r in rods.iter().filter(|r| time < r.broke) {
                    let (a, b) = r.bodies;
                    let (la, lb) = r.anchors;
                    let (Some(pa), Some(pb)) = (poses.get(a), poses.get(b)) else {
                        continue;
                    };
                    rod(pa.apply(la), pb.apply(lb), *radius, *colour, out);
                }
            }
        }
    }
}

/// Appends `tris` of `vertices`: each vertex is made once, then copied to every corner.
pub fn lay_out(vertices: &[Vertex], tris: &[[u32; 3]], out: &mut Vec<Vertex>) {
    out.reserve(tris.len() * 3);
    for &[i, j, k] in tris {
        if let (Some(a), Some(b), Some(c)) = (
            vertices.get(i as usize),
            vertices.get(j as usize),
            vertices.get(k as usize),
        ) {
            out.extend([*a, *b, *c]);
        }
    }
}

/// A round rod from `a` to `b`, drawn as six smooth sides.
fn rod(a: DVec3, b: DVec3, r: f32, colour: [u8; 4], out: &mut Vec<Vertex>) {
    let (a, b) = (a.as_vec3(), b.as_vec3());
    if a != b {
        for q in ::mesh::cylinder(a, b - a, (r, r), 6) {
            let corners = ::mesh::tris(q).into_iter().flatten();
            out.extend(corners.map(|c| Vertex::new(c.p, c.n, colour)));
        }
    }
}

/// Where a skinned vertex sits among its nodes: the corner node, two or three more, and its
/// coordinates along the edges to them. With only three (`fourth` is None) the third edge is
/// the triangle's normal, scaled to the triangle's size.
#[derive(Clone, Copy, Debug)]
struct Embed {
    corner: u16,
    edges: [u16; 2],
    fourth: Option<u16>,
    coords: DVec3,
}

/// A tetrahedron (or triangle and normal) of nodes that carries skinned vertices, and the
/// inverse of its frame at rest, which turns its frame now into how it has deformed.
#[derive(Clone, Copy, Debug)]
struct Tet {
    corner: u16,
    edges: [u16; 2],
    fourth: Option<u16>,
    rest_inverse: DMat3,
}

/// A mesh skinned to soft-body nodes.
#[derive(Clone, Debug)]
pub struct Skin {
    nodes: Vec<BodyId>,
    /// The node tetrahedra carrying vertices (many vertices share one, so each frame works each
    /// out once), and each vertex's tetrahedron and coordinates in it.
    tets: Vec<Tet>,
    embeds: Vec<(u32, DVec3)>,
    /// Each vertex's normal at rest, turned and sheared with its tetrahedron as drawn.
    normals: Vec<DVec3>,
    colours: Vec<[u8; 4]>,
    tris: Vec<[u32; 3]>,
    /// Each triangle's rest edge lengths, for tearing.
    rest: Vec<[f64; 3]>,
    /// Each vertex's nearest node at rest, which says where a snapped beam splits the skin.
    nearest: Vec<u16>,
    /// When each triangle tore; infinite while whole.
    torn: Vec<f64>,
    /// What the GPU knows it by, how many times it has torn, and its vertices at rest for the
    /// GPU, made when first wanted after each tear.
    id: u64,
    revision: u64,
    rest_vertices: std::sync::OnceLock<Arc<[BentVertex]>>,
    /// When it last tore: the GPU compares times as seconds since then, in f32, which keeps a
    /// tear's moment sharp however long the game has run.
    tore_at: f64,
}

/// The three edges of a frame at `p0`: towards `p1`, `p2`, and `p3` or the normal.
fn frame(p0: DVec3, p1: DVec3, p2: DVec3, p3: Option<DVec3>) -> DMat3 {
    let (e1, e2) = (p1 - p0, p2 - p0);
    let e3 = match p3 {
        Some(p3) => p3 - p0,
        None => {
            let c = e1.cross(e2);
            c.normalize_or_zero() * c.length().sqrt()
        }
    };
    DMat3::from_cols(e1, e2, e3)
}

impl Skin {
    /// Skins `mesh`, its frame standing at `placed` in the world, to `nodes` as they stand now.
    /// None if fewer than three of the nodes exist or every triple of them is in a line.
    pub fn new(sim: &Sim, nodes: Vec<BodyId>, mesh: &Mesh, placed: Pose) -> Option<Skin> {
        let rest: Vec<DVec3> = nodes
            .iter()
            .map(|id| sim.body(*id).map(|b| b.position))
            .collect::<Option<_>>()?;
        if rest.len() < 3 || rest.len() > usize::from(u16::MAX) {
            return None;
        }
        let at = |i: u16| rest.get(usize::from(i)).copied().unwrap_or_default();
        let world: Vec<DVec3> = mesh
            .positions
            .iter()
            .map(|p| placed.apply(p.as_dvec3()))
            .collect();
        let mut tets: Vec<Tet> = Vec::new();
        let mut embeds = Vec::with_capacity(world.len());
        let mut nearest = Vec::with_capacity(world.len());
        for &v in &world {
            let mut near: Vec<u16> = (0..rest.len() as u16).collect();
            near.sort_by(|&a, &b| {
                at(a)
                    .distance_squared(v)
                    .total_cmp(&at(b).distance_squared(v))
            });
            near.truncate(CANDIDATES);
            nearest.push(near.first().copied()?);
            let e = best_embed(&near, &at, v)?;
            let same = |t: &Tet| t.corner == e.corner && t.edges == e.edges && t.fourth == e.fourth;
            let k = match tets.iter().rposition(same) {
                Some(k) => k,
                None => {
                    let [e1, e2] = e.edges;
                    let rest_frame = frame(at(e.corner), at(e1), at(e2), e.fourth.map(at));
                    tets.push(Tet {
                        corner: e.corner,
                        edges: e.edges,
                        fourth: e.fourth,
                        rest_inverse: rest_frame.inverse(),
                    });
                    tets.len() - 1
                }
            };
            embeds.push((k as u32, e.coords));
        }
        let normals = mesh
            .normals
            .iter()
            .map(|n| placed.rot * n.as_dvec3())
            .collect();
        let rest_edges = mesh
            .tris
            .iter()
            .map(|t| {
                let p = |k: usize| {
                    t.get(k)
                        .and_then(|&i| world.get(i as usize))
                        .copied()
                        .unwrap_or_default()
                };
                [
                    p(0).distance(p(1)),
                    p(1).distance(p(2)),
                    p(2).distance(p(0)),
                ]
            })
            .collect();
        Some(Skin {
            nodes,
            tets,
            embeds,
            normals,
            colours: mesh.colours.clone(),
            tris: mesh.tris.clone(),
            rest: rest_edges,
            nearest,
            torn: vec![f64::INFINITY; mesh.tris.len()],
            id: next_id(),
            revision: 0,
            rest_vertices: std::sync::OnceLock::new(),
            tore_at: 0.0,
        })
    }

    /// Bent on the GPU with the nodes at `poses` at time `time`: each tetrahedron's frame and
    /// its normals' cofactors, after the time. None if a node is gone.
    fn bent(&self, poses: &Poses, time: f64) -> Option<Bent> {
        let frames: Vec<(DVec3, DMat3, DMat3)> =
            self.frames(poses).into_iter().collect::<Option<_>>()?;
        let mut moves = Vec::with_capacity(1 + frames.len() * 6);
        moves.push([(time - self.tore_at) as f32, 0.0, 0.0, 0.0]);
        for (p0, f, normals) in frames {
            let (f, n) = (f.transpose(), normals.transpose());
            for (row, at) in [(f.x_axis, p0.x), (f.y_axis, p0.y), (f.z_axis, p0.z)] {
                moves.push(row.as_vec3().extend(at as f32).to_array());
            }
            for row in [n.x_axis, n.y_axis, n.z_axis] {
                moves.push(row.as_vec3().extend(0.0).to_array());
            }
        }
        let rest = self.rest_vertices.get_or_init(|| {
            let corner = |t: usize, i: u32| {
                let i = i as usize;
                let (tet, coords) = self.embeds.get(i).copied().unwrap_or_default();
                BentVertex::new(
                    coords.as_vec3(),
                    self.normals.get(i).copied().unwrap_or_default().as_vec3(),
                    self.colours.get(i).copied().unwrap_or_default(),
                    [tet | BentVertex::SKIN_BIT, 0],
                    (self.torn.get(t).copied().unwrap_or(f64::INFINITY) - self.tore_at) as f32,
                )
            };
            self.tris
                .iter()
                .enumerate()
                .flat_map(|(t, tri)| tri.map(|i| corner(t, i)))
                .collect()
        });
        Some(Bent {
            id: self.id,
            revision: self.revision,
            rest: Arc::clone(rest),
            moves,
        })
    }

    /// Tears, as of `now`, the triangles across each snapped beam and those stretched past
    /// `TEAR` with the nodes at `poses`.
    fn wear(&mut self, poses: &Poses, broken: &[BrokenBeam], now: f64) {
        let index = |id: BodyId| self.nodes.iter().position(|n| *n == id);
        let split: Vec<(usize, usize)> = broken
            .iter()
            .filter_map(|b| Some((index(b.a)?, index(b.b)?)))
            .collect();
        let pos = self.positions(poses);
        let get = |i: u32| pos.get(i as usize).copied().flatten();
        let near = |i: u32| self.nearest.get(i as usize).map(|n| usize::from(*n));
        let mut tore = false;
        for ((t, rest), torn) in self.tris.iter().zip(&self.rest).zip(&mut self.torn) {
            if *torn < f64::INFINITY {
                continue;
            }
            let sides: [Option<usize>; 3] = (*t).map(near);
            let across = split
                .iter()
                .any(|&(a, b)| sides.contains(&Some(a)) && sides.contains(&Some(b)));
            let [i, j, k] = *t;
            let stretched = match (get(i), get(j), get(k)) {
                (Some(a), Some(b), Some(c)) => [a.distance(b), b.distance(c), c.distance(a)]
                    .iter()
                    .zip(rest)
                    .any(|(now, was)| *now > TEAR * *was),
                _ => false,
            };
            if across || stretched {
                *torn = now;
                tore = true;
            }
        }
        if tore {
            self.tore_at = now;
            self.revision += 1;
            self.rest_vertices = std::sync::OnceLock::new();
        }
    }

    /// Each tetrahedron as the nodes stand at `poses`: its corner, its frame, and what its
    /// deformation since rest does to normals (the cofactors of the deformation: its inverse
    /// transposed, scaled). None where a node is gone.
    fn frames(&self, poses: &Poses) -> Vec<Option<(DVec3, DMat3, DMat3)>> {
        let node: Vec<Option<DVec3>> = self
            .nodes
            .iter()
            .map(|id| poses.get(*id).map(|p| p.pos))
            .collect();
        let at = |i: u16| node.get(usize::from(i)).copied().flatten();
        self.tets
            .iter()
            .map(|t| {
                let p0 = at(t.corner)?;
                let [a, b] = t.edges;
                let p3 = match t.fourth {
                    Some(d) => Some(at(d)?),
                    None => None,
                };
                let f = frame(p0, at(a)?, at(b)?, p3);
                let d = f * t.rest_inverse;
                let (x, y, z) = (d.x_axis, d.y_axis, d.z_axis);
                let normals =
                    DMat3::from_cols(y.cross(z), z.cross(x), x.cross(y)) * d.determinant().signum();
                Some((p0, f, normals))
            })
            .collect()
    }

    /// Where each vertex is with the nodes at `poses`; None for a vertex whose nodes are gone.
    fn positions(&self, poses: &Poses) -> Vec<Option<DVec3>> {
        let frames = self.frames(poses);
        self.embeds
            .iter()
            .map(|(k, coords)| {
                let (p0, f, _) = frames.get(*k as usize).copied().flatten()?;
                Some(p0 + f * *coords)
            })
            .collect()
    }

    fn draw(&self, poses: &Poses, time: f64, out: &mut Vec<Vertex>) {
        let frames = self.frames(poses);
        let moved: Vec<Option<Vertex>> = self
            .embeds
            .iter()
            .zip(&self.normals)
            .zip(&self.colours)
            .map(|(((k, coords), n), c)| {
                let (p0, f, normals) = frames.get(*k as usize).copied().flatten()?;
                let n = (normals * *n).normalize_or(*n);
                Some(Vertex::new((p0 + f * *coords).as_vec3(), n.as_vec3(), *c))
            })
            .collect();
        let get = |i: u32| moved.get(i as usize).copied().flatten();
        out.reserve(self.tris.len() * 3);
        for (t, torn) in self.tris.iter().zip(&self.torn) {
            if *torn <= time {
                continue;
            }
            let [i, j, k] = *t;
            if let (Some(a), Some(b), Some(c)) = (get(i), get(j), get(k)) {
                out.extend([a, b, c]);
            }
        }
    }
}

/// The best-shaped tetrahedron (or, where all are flat, triangle) among the `near` nodes to
/// carry `v`: the largest for its distance from `v`, so a vertex rides on nodes close to it that
/// span all three directions, and preferably one holding `v` inside it, since a vertex far
/// outside its nodes moves several times as much as they do.
fn best_embed(near: &[u16], at: &dyn Fn(u16) -> DVec3, v: DVec3) -> Option<Embed> {
    /// How much an embedding holding its vertex inside is preferred.
    const INSIDE: f64 = 4.0;
    let dist = |i: u16| at(i).distance(v);
    let mut best: Option<(f64, Embed)> = None;
    let mut consider = |score: f64, corner: u16, edges: [u16; 2], fourth: Option<u16>| {
        if best.as_ref().is_some_and(|(s, _)| *s >= score * INSIDE) {
            return;
        }
        let m = frame(at(corner), at(edges[0]), at(edges[1]), fourth.map(at));
        let det = m.determinant();
        if det.abs() < 1e-12 {
            return;
        }
        let coords = m.inverse() * (v - at(corner));
        // The weights of the corners: the edge coordinates and what is left for the corner
        // node (over the triangle only, without the normal, when there is no fourth node).
        let spanned = match fourth {
            Some(_) => coords,
            None => coords.with_z(0.0),
        };
        let inside = spanned.min_element() > -0.05 && spanned.element_sum() < 1.05;
        let score = if inside { score * INSIDE } else { score };
        if best.as_ref().is_some_and(|(s, _)| *s >= score) {
            return;
        }
        if coords.is_finite() {
            best = Some((
                score,
                Embed {
                    corner,
                    edges,
                    fourth,
                    coords,
                },
            ));
        }
    };
    let n = near.len();
    for a in 0..n {
        for b in a + 1..n {
            for c in b + 1..n {
                let (Some(&ia), Some(&ib), Some(&ic)) = (near.get(a), near.get(b), near.get(c))
                else {
                    continue;
                };
                let reach = dist(ia) + dist(ib) + dist(ic) + 1e-6;
                let area = (at(ib) - at(ia)).cross(at(ic) - at(ia)).length();
                // A triangle scores below any decent tetrahedron, so it carries the vertex only
                // where the nodes near it are flat.
                consider(0.01 * area / (reach * reach), ia, [ib, ic], None);
                for d in c + 1..n {
                    let Some(&id) = near.get(d) else { continue };
                    let reach = reach + dist(id);
                    let volume = frame(at(ia), at(ib), at(ic), Some(at(id)))
                        .determinant()
                        .abs();
                    consider(volume / (reach * reach * reach), ia, [ib, ic], Some(id));
                }
            }
        }
    }
    best.map(|(_, e)| e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use xpbd::{Body, Settings};

    fn nodes(sim: &mut Sim, points: &[DVec3]) -> Vec<BodyId> {
        points
            .iter()
            .filter_map(|p| Body::particle(*p, 1.0).ok())
            .filter_map(|b| sim.add_body(b).ok())
            .collect()
    }

    fn cube_corners(size: f64) -> Vec<DVec3> {
        (0..8)
            .map(|i| {
                DVec3::new(
                    (i & 1) as f64 * size,
                    ((i >> 1) & 1) as f64 * size,
                    ((i >> 2) & 1) as f64 * size,
                )
            })
            .collect()
    }

    fn drawn(skin: &Skin, poses: &Poses) -> Vec<Vec3> {
        drawn_at(skin, poses, 0.0)
    }

    fn drawn_at(skin: &Skin, poses: &Poses, time: f64) -> Vec<Vec3> {
        let mut out = Vec::new();
        skin.draw(poses, time, &mut out);
        out.iter().map(|v| Vec3::from(v.pos())).collect()
    }

    /// Moves every node of `sim` by `f` in a copy of its poses.
    fn moved(sim: &Sim, f: impl Fn(DVec3) -> DVec3) -> Poses {
        let mut p = Poses::capture(sim);
        for (_, pose) in &mut p.0 {
            pose.pos = f(pose.pos);
        }
        p
    }

    #[test]
    fn a_chain_that_came_off_stays_off_and_the_replay_draws_it_on_before_then() {
        let mut sim = Sim::new(Settings::default());
        let ids = nodes(&mut sim, &[DVec3::ZERO, DVec3::new(0.0, 0.0, 0.7)]);
        let (engine, hub) = (ids[0], ids[1]);
        let (front, gap) = (DVec3::ZERO, 0.7);
        let radii = (0.033, 0.126);
        let mut part = Part::chain(Chain {
            engine,
            front,
            hub,
            arm: engine,
            x: -0.085,
            radii,
            pitch: 0.015875,
            links: Chain::links_for(gap, radii, 0.015875),
            gap,
        });
        let drawn = |part: &Part, poses: &Poses, time: f64| {
            let mut out = Vec::new();
            part.draw(poses, time, &mut out);
            out.len()
        };
        let on = Poses::capture(&sim);
        assert!(drawn(&part, &on, 0.5) > 0);
        // The wheel goes half a metre sideways: off.
        let flung = moved(&sim, |p| {
            if p.z > 0.1 {
                p + DVec3::new(0.5, 0.0, 0.0)
            } else {
                p
            }
        });
        part.wear(&flung, &[], 1.0);
        // Back where it was, the chain does not come back, but the replay shows it before.
        assert_eq!(drawn(&part, &on, 2.0), 0);
        assert!(drawn(&part, &on, 0.5) > 0);
    }

    #[test]
    fn a_skin_follows_its_nodes_exactly_through_a_rigid_move() {
        let mut sim = Sim::new(Settings::default());
        let ids = nodes(&mut sim, &cube_corners(1.0));
        let mesh = Mesh::tube(0.0, 1.0, 0.4, 10, 4, [200; 4]);
        let placed = Pose {
            pos: DVec3::new(0.0, 0.5, 0.5),
            rot: DQuat::IDENTITY,
        };
        let skin = Skin::new(&sim, ids, &mesh, placed);
        assert!(skin.is_some());
        let Some(skin) = skin else { return };
        let rest = drawn(&skin, &Poses::capture(&sim));
        assert!(!rest.is_empty());
        let turn = DQuat::from_rotation_y(0.7) * DQuat::from_rotation_x(-0.3);
        let shift = DVec3::new(20_000.0, 5.0, -3.0);
        let moved = drawn(&skin, &moved(&sim, |p| turn * p + shift));
        assert_eq!(rest.len(), moved.len());
        for (a, b) in rest.iter().zip(&moved) {
            let want = (turn * a.as_dvec3() + shift).as_vec3();
            assert!(want.distance(*b) < 0.01, "{want} vs {b}");
        }
    }

    #[test]
    fn a_skin_dents_where_its_nodes_are_pushed_in_and_nowhere_else() {
        // Two cubes end to end: crush the far end's nodes inwards.
        let mut pts = cube_corners(1.0);
        pts.extend(cube_corners(1.0).iter().map(|p| *p + DVec3::X * 1.0));
        let mut sim = Sim::new(Settings::default());
        let ids = nodes(&mut sim, &pts);
        let mesh = Mesh::tube(0.05, 1.95, 0.45, 12, 12, [200; 4]);
        let placed = Pose {
            pos: DVec3::new(0.0, 0.5, 0.5),
            rot: DQuat::IDENTITY,
        };
        let Some(skin) = Skin::new(&sim, ids, &mesh, placed) else {
            panic!("no skin");
        };
        let centre = DVec3::new(0.0, 0.5, 0.5);
        let crushed = moved(&sim, |p| {
            if p.x > 1.5 {
                // The far face's nodes squeezed halfway to the axis.
                let r = p - DVec3::new(p.x, centre.y, centre.z);
                p - r * 0.5
            } else {
                p
            }
        });
        let rest = drawn(&skin, &Poses::capture(&sim));
        let dented = drawn(&skin, &crushed);
        for (a, b) in rest.iter().zip(&dented) {
            if a.x < 0.9 {
                assert!(a.distance(*b) < 1e-4, "the near end moved: {a} -> {b}");
            }
            if a.x > 1.9 {
                let r = |p: &Vec3| Vec3::new(0.0, p.y - 0.5, p.z - 0.5).length();
                assert!(r(b) < 0.8 * r(a), "the far end did not dent: {a} -> {b}");
            }
        }
    }

    #[test]
    fn a_skin_tears_where_its_nodes_part() {
        // Three cubes end to end; the last one and a half pulled 3 m away.
        let mut pts = Vec::new();
        for k in 0..3 {
            pts.extend(cube_corners(1.0).iter().map(|p| *p + DVec3::X * k as f64));
        }
        let mut sim = Sim::new(Settings::default());
        let ids = nodes(&mut sim, &pts);
        let mesh = Mesh::tube(0.05, 2.95, 0.45, 12, 18, [200; 4]);
        let placed = Pose {
            pos: DVec3::new(0.0, 0.5, 0.5),
            rot: DQuat::IDENTITY,
        };
        let Some(mut skin) = Skin::new(&sim, ids, &mesh, placed) else {
            panic!("no skin");
        };
        let rest = Poses::capture(&sim);
        let whole = drawn(&skin, &rest).len();
        let pull = |p: DVec3| p + DVec3::X * if p.x > 1.5 { 3.0 } else { 0.0 };
        let pulled = moved(&sim, pull);
        skin.wear(&pulled, &[], 1.0);
        let parted = drawn_at(&skin, &pulled, 1.0);
        assert!(parted.len() < whole, "nothing tore");
        // Pushed back together, it stays torn; drawn as it was before it tore, it is whole.
        assert_eq!(drawn_at(&skin, &rest, 2.0).len(), parted.len(), "it healed");
        assert_eq!(drawn_at(&skin, &rest, 0.5).len(), whole);
        let far = parted.iter().filter(|p| p.x > 5.0).count();
        let near = parted.iter().filter(|p| p.x < 1.0).count();
        assert!(
            far > 0 && near > 0,
            "a piece is gone: {near} near, {far} far"
        );
        // No triangle stretches across the gap.
        for t in parted.chunks(3) {
            let xs = t.iter().map(|p| p.x);
            let span = xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min);
            assert!(span < 1.0, "a triangle spans {span} m");
        }
    }

    #[test]
    fn a_snapped_beam_splits_the_skin_between_its_nodes_even_unmoved() {
        let mut pts = cube_corners(1.0);
        pts.extend(cube_corners(1.0).iter().map(|p| *p + DVec3::X * 1.0));
        let mut sim = Sim::new(Settings::default());
        let ids = nodes(&mut sim, &pts);
        // The beam along the bottom edge from the first cube's corner to the second's.
        // (The two cubes share corners at x = 1; the first cube's own node there is ids[1].)
        let (a, b) = (ids[0], ids[1]);
        let spec = xpbd::BeamSpec {
            stiffness: 1e4,
            damping: 0.0,
            yield_force: f64::INFINITY,
            break_strain: f64::INFINITY,
        };
        let id = sim.add_beam(a, b, pts[0], pts[1], spec).unwrap();
        let mesh = Mesh::tube(0.05, 1.95, 0.75, 16, 12, [200; 4]);
        let placed = Pose {
            pos: DVec3::new(0.0, 0.5, 0.5),
            rot: DQuat::IDENTITY,
        };
        let mut skin = Skin::new(&sim, ids, &mesh, placed).unwrap();
        let rest = Poses::capture(&sim);
        let whole = drawn(&skin, &rest).len();
        skin.wear(
            &rest,
            &[BrokenBeam {
                id,
                a,
                b,
                absorbed: 0.0,
            }],
            1.0,
        );
        let split = drawn_at(&skin, &rest, 1.0).len();
        assert!(split < whole, "the snapped beam left the skin whole");
        // Only near that edge: most of the skin stays.
        assert!(split > whole * 3 / 4, "{split} of {whole} left");
    }
}
