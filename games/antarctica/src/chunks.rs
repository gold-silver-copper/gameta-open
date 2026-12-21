//! The land around the walker as meshes: a quadtree over the whole map,
//! split finer near the walker, each node a square of the same number of
//! vertices built on worker threads. A node's vertices also carry how much
//! of the sun reaches them, traced through the real terrain towards the sun.

use crate::terrain::{Ground, Sampler, Store, locked};
use bytemuck::{Pod, Zeroable};
use seed::num::lerp;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use ::world::terrain::chunks::Builds;

/// The quadtree's root: a square from (`ROOT_CORNER`, `ROOT_CORNER`), `ROOT` metres a side.
pub const ROOT_CORNER: f64 = -3_276_800.0;
pub const ROOT: f64 = 6_553_600.0;
/// The finest nodes: 100 m squares, a vertex every 3.1 m.
pub const MAX_DEPTH: u8 = 16;
/// Nodes coarser than this are never drawn (always split).
pub const MIN_DEPTH: u8 = 4;
/// Quads along a node's side.
pub const QUADS: usize = 32;
const SIDE: usize = QUADS + 1;
/// A node splits while the eye is nearer than this many of its sides. (It
/// was 1.6 while every node showed its own land to its far edge; now a
/// node's far vertices show its parent's ([`morph`]), and at 2 the 32 m
/// data is drawn as far out as it was on the whole: to 25 km.)
const SPLIT: f64 = 2.0;
/// Nodes further than this are not drawn.
pub const REACH: f64 = 700_000.0;
/// The Earth's radius for the bend of the horizon (a seventh larger for refraction).
pub const EARTH: f64 = 6_371_000.0 * 7.0 / 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Node {
    pub depth: u8,
    pub ix: u32,
    pub iy: u32,
}

impl Node {
    pub const ROOT: Node = Node {
        depth: 0,
        ix: 0,
        iy: 0,
    };

    pub fn size(self) -> f64 {
        ROOT / f64::from(1u32 << self.depth)
    }

    pub fn corner(self) -> (f64, f64) {
        let s = self.size();
        (
            ROOT_CORNER + f64::from(self.ix) * s,
            ROOT_CORNER + f64::from(self.iy) * s,
        )
    }

    pub fn spacing(self) -> f32 {
        (self.size() / QUADS as f64) as f32
    }

    pub fn children(self) -> [Node; 4] {
        let (d, x, y) = (self.depth + 1, self.ix * 2, self.iy * 2);
        [
            Node {
                depth: d,
                ix: x,
                iy: y,
            },
            Node {
                depth: d,
                ix: x + 1,
                iy: y,
            },
            Node {
                depth: d,
                ix: x,
                iy: y + 1,
            },
            Node {
                depth: d,
                ix: x + 1,
                iy: y + 1,
            },
        ]
    }

    /// Map distance from `x`, `y` to the node's square (0 inside).
    pub fn distance(self, x: f64, y: f64) -> f64 {
        let (x0, y0) = self.corner();
        let s = self.size();
        let dx = (x0 - x).max(x - (x0 + s)).max(0.0);
        let dy = (y0 - y).max(y - (y0 + s)).max(0.0);
        dx.hypot(dy)
    }
}

/// Where the eye is, for choosing nodes.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub x: f64,
    pub y: f64,
    /// Metres above the ground under it.
    pub above: f64,
    /// How far the air lets it see, metres (land beyond is not drawn).
    pub reach: f64,
}

/// Whether the eye wants `n` split.
pub fn split(n: Node, eye: Eye) -> bool {
    if n.depth < MIN_DEPTH {
        return true;
    }
    if n.depth >= MAX_DEPTH {
        return false;
    }
    let d = n.distance(eye.x, eye.y).hypot(eye.above);
    d < SPLIT * n.size()
}

/// Every node the eye wants, coarse to fine: the leaves and every node above them.
pub fn wanted(eye: Eye) -> Vec<Node> {
    let mut out = Vec::new();
    let mut stack = vec![Node::ROOT];
    while let Some(n) = stack.pop() {
        if n.distance(eye.x, eye.y) > eye.reach.min(REACH) {
            continue;
        }
        if n.depth >= MIN_DEPTH {
            out.push(n);
        }
        if split(n, eye) {
            stack.extend(n.children());
        }
    }
    out
}

/// What to draw: the wanted leaves, each one where it is ready, else the
/// nearest ready node above it standing in for all its children (so the land
/// never has holes, and a finer node shows only when its whole family can).
pub fn cover(eye: Eye, ready: &dyn Fn(Node) -> bool) -> Vec<Node> {
    fn go(n: Node, eye: Eye, ready: &dyn Fn(Node) -> bool, out: &mut Vec<Node>) -> bool {
        if n.distance(eye.x, eye.y) > eye.reach.min(REACH) {
            return true;
        }
        if split(n, eye) {
            let mark = out.len();
            let mut all = true;
            for c in n.children() {
                all &= go(c, eye, ready, out);
            }
            if all {
                return true;
            }
            out.truncate(mark);
        }
        if n.depth >= MIN_DEPTH && ready(n) {
            out.push(n);
            return true;
        }
        false
    }
    let mut out = Vec::new();
    go(Node::ROOT, eye, ready, &mut out);
    out
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Vertex {
    /// Map metres east of the node's corner, metres above sea level, map
    /// metres south of the corner (the drawing's x, y, z).
    pub pos: [f32; 3],
    /// The ground's normal (x, y, z as `pos`) and the rock share, -127..127 and 0..127.
    pub normal: [i8; 4],
    /// Sunlight reaching it (0..255), 255 on open sea, how fast the ice
    /// stretches there (`antarctica::tiles::flow`'s steps; the crevasses) on
    /// nodes fine enough to show them, else 0; 255 on blue ice.
    pub extra: [u8; 4],
    /// The way the ice stretches, as the doubled angle's cosine and sine
    /// (-127..127; a stretch along a line has no sign, so its direction is a
    /// half turn and wraps; doubled it blends between vertices without a
    /// seam), then unused.
    pub axis: [i8; 4],
    /// What was shown here when this mesh took the place of another
    /// ([`carry`]): the height, the normal and rock, and the light and the
    /// rest of `extra`. The node fades from these to its own over a second
    /// (32 m data arriving, the sun moving); a new node's are its own.
    pub before: f32,
    pub before_normal: [i8; 4],
    pub before_extra: [u8; 4],
    /// What the node's parent draws here (its own vertex, or the point of
    /// its triangle over this one): the height, and the normal and rock.
    /// Far from the eye the vertex shows these instead of its own
    /// ([`morph`]), so the land does not jump when the parent takes the
    /// node's place. And the height of them that was shown before, as
    /// `before`.
    pub coarse: f32,
    pub coarse_normal: [i8; 4],
    pub before_coarse: f32,
}

/// The height vertex `v` shows `t` of the way through its fade, near the
/// eye (its own land).
pub fn shown(v: &Vertex, t: f32) -> f32 {
    v.before + (v.pos[1] - v.before) * t.clamp(0.0, 1.0)
}

/// The height of its parent's land vertex `v` shows `t` of the way through
/// its fade (far from the eye: [`morph`]).
pub fn shown_coarse(v: &Vertex, t: f32) -> f32 {
    v.before_coarse + (v.coarse - v.before_coarse) * t.clamp(0.0, 1.0)
}

/// Gives `new` (a node's new mesh) what `old` (the one it replaces, `t` of
/// the way through its own fade) shows now, to fade from; marks it
/// [`Mesh::fades`] if that is not already what it is.
pub fn carry(old: &[Vertex], t: f32, new: &mut Mesh) {
    if old.len() != new.vertices.len() {
        return;
    }
    let t = t.clamp(0.0, 1.0);
    for (o, n) in old.iter().zip(new.vertices.iter_mut()) {
        n.before = shown(o, t);
        n.before_coarse = shown_coarse(o, t);
        new.fades |=
            (n.before - n.pos[1]).abs() > 0.01 || (n.before_coarse - n.coarse).abs() > 0.01;
        for k in 0..4 {
            if let (Some(d), Some(a), Some(b)) = (
                n.before_normal.get_mut(k),
                o.before_normal.get(k),
                o.normal.get(k),
            ) {
                *d = lerp(f32::from(*a), f32::from(*b), t).round() as i8;
            }
            if let (Some(d), Some(a), Some(b)) = (
                n.before_extra.get_mut(k),
                o.before_extra.get(k),
                o.extra.get(k),
            ) {
                *d = lerp(f32::from(*a), f32::from(*b), t).round() as u8;
            }
        }
        new.low = new.low.min(n.before).min(n.before_coarse);
        new.high = new.high.max(n.before).max(n.before_coarse);
    }
}

/// A stretch's direction (radians, any) as a vertex carries it: [`Vertex::axis`].
pub fn axis(angle: f32) -> [i8; 4] {
    let (s, c) = (2.0 * angle).sin_cos();
    [gpu::pack::snorm8(c), gpu::pack::snorm8(s), 0, 0]
}

/// Vertices per node: the grid and a skirt around it.
pub const VERTICES: usize = SIDE * SIDE + 4 * SIDE;

/// The triangles shared by every node: the grid, then the skirt hanging from its edges.
pub fn indices() -> Vec<u32> {
    let mut out = Vec::with_capacity(QUADS * QUADS * 6 + 4 * QUADS * 6);
    let at = |i: usize, j: usize| (j * SIDE + i) as u32;
    for j in 0..QUADS {
        for i in 0..QUADS {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
            // Rows go north, which is -z: wound so the top faces up.
            out.extend_from_slice(&[a, d, b, a, c, d]);
        }
    }
    // The skirt: edge k's vertex m sits under the grid vertex `edge(k, m)`.
    let skirt = |k: usize, m: usize| (SIDE * SIDE + k * SIDE + m) as u32;
    for k in 0..4 {
        for m in 0..QUADS {
            let (g0, g1) = (edge(k, m), edge(k, m + 1));
            let (s0, s1) = (skirt(k, m), skirt(k, m + 1));
            // Both windings: the skirt is seen from whichever side a gap shows it.
            out.extend_from_slice(&[g0, s0, g1, g1, s0, s1, g0, g1, s0, g1, s1, s0]);
        }
    }
    out
}

/// The grid vertex at position `m` along edge `k` (south, north, west, east).
fn edge(k: usize, m: usize) -> u32 {
    let (i, j) = match k {
        0 => (m, 0),
        1 => (m, QUADS),
        2 => (0, m),
        _ => (QUADS, m),
    };
    (j * SIDE + i) as u32
}

/// The sun as a node's builder needs it: its direction on the map (unit
/// vector east, north) and its height in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sun {
    pub map: [f64; 2],
    pub elevation: f64,
}

/// A node's mesh, built.
pub struct Mesh {
    pub node: Node,
    /// The light it was traced for, and the land's data it was built from
    /// (the [`Store::arrived_since`]).
    pub light: u64,
    pub data: u64,
    /// It fades from what the mesh it replaces showed ([`carry`]): all such
    /// start their fades together, once every node new data changed is
    /// built (so neighbours meet at every moment of it).
    pub fades: bool,
    pub vertices: Vec<Vertex>,
    pub low: f32,
    pub high: f32,
}

impl gpu::Slotted for Mesh {
    type Key = Node;
    type Vertex = Vertex;
    fn key(&self) -> Node {
        self.node
    }
    fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
}

/// Ground metres per map metre at `x`, `y` (the projection's scale is its
/// inverse: (1 + sin 71) / (1 + sin |lat|) on the sphere, near enough).
pub fn scale_at(x: f64, y: f64) -> f64 {
    let (lat, _) = antarctica::tiles::proj::to_geo(x, y);
    let s = |l: f64| l.abs().to_radians().sin();
    (1.0 + s(lat)) / (1.0 + s(71.0))
}

/// How much of the sun reaches the point `x`, `y` at height `h`: a ray
/// marched towards it over the land from `start` metres off (the mesh's
/// spacing), softened by the sun's own width. The march reads data no
/// finer than the mesh's own: a far, coarse node is lit by the land it is
/// drawn from (finer land beside its vertices shaded them falsely), and
/// never reads a 32 m tile (far from the eye those are let go at once, and
/// each vertex read one again).
pub fn sunlight(s: &mut Sampler, x: f64, y: f64, h: f32, sun: Sun, start: f64) -> f32 {
    if sun.elevation < -0.8 {
        return 0.0;
    }
    let rise = sun.elevation.to_radians().tan();
    // Half the sun's width over distance: the penumbra.
    let soft = 0.0047;
    let mut lit = 1.0f64;
    let mut t = start.max(1.0);
    let h0 = f64::from(h) + 0.3;
    while t < 60_000.0 {
        let (px, py) = (x + sun.map[0] * t, y + sun.map[1] * t);
        let level = crate::terrain::level_for((t * 0.25).max(start) as f32);
        let land = f64::from(s.rough(px, py, level)) - t * t / (2.0 * EARTH);
        let ray = h0 + t * rise;
        lit = lit.min(0.5 + (ray - land) / (t * soft * 2.0));
        if lit <= 0.0 {
            return 0.0;
        }
        // Above every peak there is nothing left to cross.
        if ray > 5000.0 {
            break;
        }
        t *= 1.22;
    }
    lit.clamp(0.0, 1.0) as f32
}

/// How far from the eye, in its own sides, a node's vertices begin to give
/// way to the land its parent would draw there, and where they have wholly
/// become it ([`morph`]). The eye wants a node drawn only while its parent
/// is nearer than [`SPLIT`] of the parent's sides, twice that of its own:
/// every vertex further than that shows the parent's land already when
/// the parent takes the node's place, so nothing jumps, whichever data
/// each reads. And a node's vertices lie within twice [`SPLIT`] and the
/// parent's diagonal (2 sqrt 2) of its sides, half that of its parent's:
/// where a node meets a finer one it is still wholly its own land, which
/// the finer one's edge has become, so the two meet. (The eye's height
/// above the ground counts in the distance; these hold for a walker's and
/// a jumper's, to some 20 m up; higher, the skirts cover the hairline.)
pub const MORPH: (f32, f32) = (
    SPLIT as f32 + std::f32::consts::SQRT_2 + 0.01,
    2.0 * SPLIT as f32 - 0.01,
);

/// How far a vertex `away` from the eye (map metres along the ground and
/// the eye's height above it, together) of a node `size` a side has gone
/// over to what the node's parent would draw there, 0 to 1 (land.wgsl
/// does the same sum from the two distances; this one is for the tests of
/// [`MORPH`]).
#[cfg(test)]
pub fn morph(away: f32, size: f32) -> f32 {
    seed::num::smoothstep(MORPH.0, MORPH.1, away / size)
}

/// The most samples along a side of a vertex's square looked through for
/// its highest ([`top`]).
const TOP_SAMPLES: usize = 8;

/// How far the highest of the data in the square a vertex stands for (`d`
/// a side, the mesh's spacing) rises over the data at the vertex itself,
/// metres: nothing until the mesh is twice as coarse as the data's `cell`
/// (nearer, a vertex is the data's own point, and a summit keeps its
/// point).
fn top(s: &mut Sampler, x: f64, y: f64, d: f32, cell: f32) -> f32 {
    let n = ((d / cell) as usize).min(TOP_SAMPLES);
    if n < 2 {
        return 0.0;
    }
    let level = crate::terrain::level_for(d);
    let here = s.rough(x, y, level);
    let (d, step) = (f64::from(d), f64::from(d) / n as f64);
    let mut high = here;
    for j in 0..n {
        for i in 0..n {
            let px = x - d / 2.0 + (i as f64 + 0.5) * step;
            let py = y - d / 2.0 + (j as f64 + 0.5) * step;
            high = high.max(s.rough(px, py, level));
        }
    }
    high - here
}

/// The ground at `x`, `y` as a mesh `d` metres between vertices draws it:
/// on rock, where the mesh is coarser than the data, as high as the
/// highest of the data in the vertex's square, so a peak or a ridge
/// between the vertices keeps its top on the skyline (snow and ice, which
/// roll gently, stay as they are at the point).
fn drawn(s: &mut Sampler, x: f64, y: f64, d: f32) -> Ground {
    let mut g = s.ground(x, y, d);
    if !g.sea && g.rock > 0.0 {
        g.h += top(s, x, y, d, g.cell) * (2.0 * g.rock).min(1.0);
    }
    g
}

/// The land over a square grid of `side` vertices `d` metres apart from
/// the corner `x0`, `y0`, as a mesh that fine draws it: each vertex's
/// ground, and its normal with the rock share ([`Vertex::normal`]); `k`
/// ground metres to the map's.
fn surface(
    s: &mut Sampler,
    (x0, y0): (f64, f64),
    d: f32,
    side: usize,
    k: f32,
) -> Vec<(Ground, [i8; 4])> {
    let step = f64::from(d);
    // The grid and one more sample around it, for normals at the edges.
    let wide = side + 2;
    let mut ground = Vec::with_capacity(wide * wide);
    for j in 0..wide {
        for i in 0..wide {
            let x = x0 + (i as f64 - 1.0) * step;
            let y = y0 + (j as f64 - 1.0) * step;
            ground.push(drawn(s, x, y, d));
        }
    }
    let g = |i: usize, j: usize| ground.get(j * wide + i).copied().unwrap_or_default();
    let mut out = Vec::with_capacity(side * side);
    for j in 0..side {
        for i in 0..side {
            let here = g(i + 1, j + 1);
            let dx = (g(i + 2, j + 1).h - g(i, j + 1).h) / (2.0 * d * k);
            let dy = (g(i + 1, j + 2).h - g(i + 1, j).h) / (2.0 * d * k);
            // Up is y; north is -z.
            let nrm = glam::Vec3::new(-dx, 1.0, dy).normalize_or(glam::Vec3::Y);
            out.push((
                here,
                [
                    gpu::pack::snorm8(nrm.x),
                    gpu::pack::snorm8(nrm.y),
                    gpu::pack::snorm8(nrm.z),
                    gpu::pack::snorm8(here.rock),
                ],
            ));
        }
    }
    out
}

/// Builds node `n`'s mesh, its sunlight traced for `sun`.
pub fn build(store: &Store, job: &Job) -> Mesh {
    let (n, sun, light) = (job.node, job.sun, job.light);
    let mut s = Sampler::new(store);
    let (x0, y0) = n.corner();
    let d = n.spacing();
    let step = f64::from(d);
    let k = scale_at(x0 + n.size() / 2.0, y0 + n.size() / 2.0) as f32;
    let own = surface(&mut s, (x0, y0), d, SIDE, k);
    // The land the node's parent draws over the same square, at every
    // other vertex (the coarsest nodes have no parent drawn: their own).
    let half = QUADS / 2 + 1;
    let parent = (n.depth > MIN_DEPTH).then(|| surface(&mut s, (x0, y0), 2.0 * d, half, k));
    // What the parent's triangles show at vertex `i`, `j`: its own vertex
    // there, or half way between the two the vertex lies between (along
    // a quad's edge, or along the diagonal its triangles share).
    let over = |i: usize, j: usize| -> Option<(f32, [i8; 4])> {
        let p = parent.as_ref()?;
        let at = |i: usize, j: usize| p.get(j * half + i).map(|(g, n)| (g.h, *n));
        let (a, b) = (at(i / 2, j / 2)?, at(i.div_ceil(2), j.div_ceil(2))?);
        let mut normal = [0i8; 4];
        for (m, (p, q)) in normal.iter_mut().zip(a.1.iter().zip(b.1)) {
            *m = ((i16::from(*p) + i16::from(q)) / 2) as i8;
        }
        Some(((a.0 + b.0) / 2.0, normal))
    };
    let mut vertices = Vec::with_capacity(VERTICES);
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for j in 0..SIDE {
        for i in 0..SIDE {
            let (here, normal) = own.get(j * SIDE + i).copied().unwrap_or_default();
            let (x, y) = (x0 + i as f64 * step, y0 + j as f64 * step);
            let sun_in = if here.sea {
                1.0
            } else {
                // From the data's surface (the march reads the data, without
                // the detail): a vertex in a hollow of the detail is not in
                // the shadow of the data around it.
                let data = s.rough(x, y, crate::terrain::level_for(d));
                sunlight(&mut s, x, y, here.h.max(data), sun, step)
            };
            // The ice's flow, where crevasses can be seen (nodes under 600 m a quad).
            let flow = if d < 600.0 && !here.sea {
                let f = s.flow(x, y);
                (antarctica::tiles::flow::quantise(f.stretch), axis(f.angle))
            } else {
                (0, [0; 4])
            };
            let (coarse, coarse_normal) = over(i, j).unwrap_or((here.h, normal));
            low = low.min(here.h).min(coarse);
            high = high.max(here.h).max(coarse);
            let extra = [
                (sun_in * 255.0) as u8,
                (here.wet * 255.0) as u8,
                flow.0,
                if !here.sea && s.blue(x, y) { 255 } else { 0 },
            ];
            vertices.push(Vertex {
                pos: [
                    (i as f64 * step) as f32,
                    here.h,
                    -((j as f64 * step) as f32),
                ],
                normal,
                extra,
                axis: flow.1,
                before: here.h,
                before_normal: normal,
                before_extra: extra,
                coarse,
                coarse_normal,
                before_coarse: coarse,
            });
        }
    }
    // The skirt: each edge vertex again, hung a little below.
    let drop = (d * 2.0).max(2.0);
    for k in 0..4 {
        for m in 0..SIDE {
            let v = vertices
                .get(edge(k, m) as usize)
                .copied()
                .unwrap_or_default();
            vertices.push(Vertex {
                pos: [v.pos[0], v.pos[1] - drop, v.pos[2]],
                before: v.before - drop,
                coarse: v.coarse - drop,
                before_coarse: v.before_coarse - drop,
                ..v
            });
        }
    }
    Mesh {
        node: n,
        light,
        data: job.data,
        fades: false,
        vertices,
        low: low - drop,
        high,
    }
}

/// A node to build: for which sun (and its number), and from which of the
/// land's data (how many 32 m tiles had arrived: [`Store::arrived_since`]).
#[derive(Clone, Debug)]
pub struct Job {
    pub node: Node,
    pub sun: Sun,
    pub light: u64,
    pub data: u64,
}

/// Builds of one node that may fail before its parent stands in for good.
const TRIES: u32 = 3;

impl Job {
    /// Node `n` for `sun` (numbered `light`), from the land as it is.
    #[cfg(test)]
    pub fn new(node: Node, sun: Sun, light: u64) -> Job {
        Job {
            node,
            sun,
            light,
            data: 0,
        }
    }
}

/// The land's meshes, built on the process's pool, the most urgent first,
/// each node once at a time; a node whose build fails is tried `TRIES` times
/// and then said, its parent standing in for it for good.
pub struct Builders {
    builds: Builds<Node, Mesh>,
    /// The sun (and its number) and the data of the latest asking: what
    /// every build from now on is for.
    now: Arc<Mutex<(Sun, u64, u64)>>,
}

impl Builders {
    pub fn start(store: Arc<Store>, workers: usize) -> Builders {
        let now: Arc<Mutex<(Sun, u64, u64)>> = Arc::default();
        let asked = Arc::clone(&now);
        let build = move |node: &Node| {
            let (sun, light, data) = *locked(&asked);
            build(
                &store,
                &Job {
                    node: *node,
                    sun,
                    light,
                    data,
                },
            )
        };
        Builders {
            builds: Builds::new(
                work::Pool::new("land", workers.max(1), work::Budget::process(), build),
                TRIES,
            ),
            now,
        }
    }

    /// The nodes to build next, most urgent first, for `sun` (numbered
    /// `light`) from the land's `data`, replacing what was asked before and
    /// not yet begun. Nodes being built, or given up on, are left out.
    pub fn ask(&self, nodes: impl IntoIterator<Item = Node>, sun: Sun, light: u64, data: u64) {
        *locked(&self.now) = (sun, light, data);
        self.builds.ask(nodes);
    }

    /// Meshes finished since last asked.
    pub fn finished(&mut self) -> Vec<Mesh> {
        let taken = self.builds.take();
        for node in taken.given_up {
            eprintln!(
                "antarctica: land {node:?} failed to build {TRIES} times; coarser land stands in"
            );
        }
        taken.built.into_iter().map(|(_, m)| m).collect()
    }

    /// Whether `node` was given up on (its parent stands in for it).
    pub fn given_up(&self, node: Node) -> bool {
        self.builds.given_up(&node)
    }

    /// Whether nothing is queued or being built.
    pub fn idle(&self) -> bool {
        self.builds.idle()
    }
}

/// What the game knows of each node it has a mesh for.
#[derive(Clone, Copy, Debug)]
pub struct Have {
    pub light: u64,
    /// The land's data it was built from: how many 32 m tiles had arrived
    /// ([`Store::arrived_since`]).
    pub data: u64,
}

/// Whether any of the 32 m tiles `arrived` (in order,
/// [`Store::arrived_since`]) after the first `since` changes node `n`'s
/// land: one it reads at 32 m, near enough to be read or to end the seam
/// blend there.
fn changes(n: Node, since: u64, arrived: &[(i32, i32)]) -> bool {
    if crate::terrain::level_for(n.spacing()) != antarctica::tiles::Level::Fine {
        return false;
    }
    let level = antarctica::tiles::Level::Fine;
    let (x0, y0) = n.corner();
    let (size, span, seam) = (n.size(), level.span(), crate::terrain::SEAM);
    let from = usize::try_from(since).unwrap_or(usize::MAX);
    arrived.iter().skip(from).copied().any(|(tx, ty)| {
        let (cx, cy) = level.corner(tx, ty);
        x0 < cx + span + seam
            && cx - seam < x0 + size
            && y0 < cy + span + seam
            && cy - seam < y0 + size
    })
}

/// The nodes to build or rebuild for `eye`, most urgent first: missing
/// ones by nearness, then those whose land a 32 m tile arrived for (that
/// it fades in), then those lit for an older sun; and whether any of the
/// second kind is left (the fades wait for them all).
pub fn to_build(
    eye: Eye,
    have: &HashMap<Node, Have>,
    light: u64,
    arrived: &[(i32, i32)],
    most: usize,
) -> (Vec<Node>, bool) {
    let mut missing: Vec<(f64, Node)> = Vec::new();
    let mut sharper: Vec<(f64, Node)> = Vec::new();
    let mut stale: Vec<(f64, Node)> = Vec::new();
    let now = arrived.len() as u64;
    for n in wanted(eye) {
        let near = n.distance(eye.x, eye.y) / n.size() - f64::from(n.depth) * 0.01;
        match have.get(&n) {
            None => missing.push((near, n)),
            Some(h) if h.data < now && changes(n, h.data, arrived) => {
                sharper.push((near, n));
            }
            Some(h) if h.light != light => stale.push((near, n)),
            Some(_) => {}
        }
    }
    // Coarse first among the missing, so there is always land to stand in.
    missing.sort_by(|a, b| a.1.depth.cmp(&b.1.depth).then(a.0.total_cmp(&b.0)));
    sharper.sort_by(|a, b| a.0.total_cmp(&b.0));
    stale.sort_by(|a, b| a.0.total_cmp(&b.0));
    let sharpening = !sharper.is_empty();
    let todo = missing
        .into_iter()
        .chain(sharper)
        .chain(stale)
        .map(|(_, n)| n)
        .take(most)
        .collect();
    (todo, sharpening)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eye() -> Eye {
        Eye {
            x: 395_400.0,
            y: -1_293_300.0,
            above: 1.7,
            reach: REACH,
        }
    }

    #[test]
    fn the_cover_has_no_gaps_or_overlaps_and_is_fine_under_the_eye() {
        let all = cover(eye(), &|_| true);
        // The finest node under the eye.
        assert!(
            all.iter()
                .any(|n| n.depth == MAX_DEPTH && n.distance(eye().x, eye().y) == 0.0)
        );
        // No node lies inside another.
        for a in &all {
            for b in &all {
                if a != b && a.depth < b.depth {
                    let shift = b.depth - a.depth;
                    assert!(
                        !(b.ix >> shift == a.ix && b.iy >> shift == a.iy),
                        "{a:?} holds {b:?}"
                    );
                }
            }
        }
        // Not too many to draw: under 800 draws of 1221 vertices (about 1 M vertices).
        assert!(all.len() < 800, "{}", all.len());
    }

    #[test]
    fn a_family_not_yet_ready_is_stood_in_for_by_its_parent() {
        let e = eye();
        let full = cover(e, &|_| true);
        let leaf = full
            .iter()
            .copied()
            .find(|n| n.depth == MAX_DEPTH)
            .unwrap_or(Node::ROOT);
        let parent = Node {
            depth: leaf.depth - 1,
            ix: leaf.ix / 2,
            iy: leaf.iy / 2,
        };
        let some = cover(e, &|n| n != leaf);
        assert!(some.contains(&parent) && !some.contains(&leaf));
        // Nothing ready: nothing drawn, rather than a wrong picture.
        assert!(cover(e, &|_| false).is_empty());
    }

    #[test]
    fn in_a_whiteout_only_the_land_that_can_be_seen_is_drawn() {
        let clear = cover(eye(), &|_| true);
        let storm = Eye {
            reach: 600.0,
            ..eye()
        };
        let near = cover(storm, &|_| true);
        assert!(
            near.len() * 3 < clear.len(),
            "{} of {}",
            near.len(),
            clear.len()
        );
        assert!(near.iter().all(|n| n.distance(storm.x, storm.y) <= 600.0));
        // Under the eye it is as fine as ever.
        assert!(near.iter().any(|n| n.depth == MAX_DEPTH));
    }

    /// The direction back from an axis (radians, 0..pi), as the shader reads it.
    fn angle_of_axis(a: [f32; 2]) -> f32 {
        (0.5 * a[1].atan2(a[0])).rem_euclid(std::f32::consts::PI)
    }

    #[test]
    fn directions_either_side_of_the_wrap_blend_to_their_middle() {
        // 1 degree and 179 degrees are 2 degrees apart; halfway between their
        // axes is 0 degrees, not 90 (the blended angle's fan at the wrap).
        let (a, b) = (axis(1f32.to_radians()), axis(179f32.to_radians()));
        let mid = [
            f32::from(a[0]) + f32::from(b[0]),
            f32::from(a[1]) + f32::from(b[1]),
        ];
        let angle = angle_of_axis(mid).to_degrees();
        assert!(angle < 0.5 || angle > 179.5, "{angle}");
        // And a direction comes back from its axis.
        let back = angle_of_axis([f32::from(axis(0.7)[0]), f32::from(axis(0.7)[1])]);
        assert!((back - 0.7).abs() < 0.01, "{back}");
    }

    #[test]
    fn blue_ice_is_marked_where_its_map_has_it() -> Result<(), String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let store = Store::open(&dir)?;
        // The node 1.6 km across (50 m a quad) holding a point.
        let node = |lat: f64, lon: f64| {
            let (x, y) = antarctica::tiles::proj::to_map(lat, lon);
            let depth = 12u8;
            let size = ROOT / f64::from(1u32 << depth);
            Node {
                depth,
                ix: ((x - ROOT_CORNER) / size) as u32,
                iy: ((y - ROOT_CORNER) / size) as u32,
            }
        };
        let sun = Sun {
            map: [0.0, 1.0],
            elevation: 20.0,
        };
        let blue = |n: Node| {
            build(&store, &Job::new(n, sun, 0))
                .vertices
                .iter()
                .filter(|v| v.extra[3] == 255)
                .count()
        };
        // The Byrd Glacier's blue ice (the gazetteer's point), and none on Dome Argus.
        assert!(blue(node(-80.3333333, 159.0)) > 100);
        assert_eq!(blue(node(-80.35, 77.4)), 0);
        Ok(())
    }

    /// The node of `depth` holding the map point `x`, `y`.
    fn node_at(x: f64, y: f64, depth: u8) -> Node {
        let size = ROOT / f64::from(1u32 << depth);
        Node {
            depth,
            ix: ((x - ROOT_CORNER) / size) as u32,
            iy: ((y - ROOT_CORNER) / size) as u32,
        }
    }

    fn real() -> Result<Store, String> {
        Store::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))
    }

    const SUN: Sun = Sun {
        map: [0.0, 1.0],
        elevation: 20.0,
    };

    /// The Heritage Range's pyramid (names.rs's view), 1,309 m in the 32 m data.
    fn pyramid() -> (f64, f64) {
        antarctica::tiles::proj::to_map(-79.9773, -81.9623)
    }

    #[test]
    fn far_from_the_eye_a_node_shows_the_land_its_parent_draws() -> Result<(), String> {
        // The pyramid's node drawn from 10 to 20 km (32 m data) and the
        // one that takes its place further off (500 m data): the summit
        // jumped where one gave way to the other.
        let store = real()?;
        let (x, y) = pyramid();
        let (child, parent) = (node_at(x, y, 10), node_at(x, y, 9));
        assert_ne!(
            crate::terrain::level_for(child.spacing()),
            crate::terrain::level_for(parent.spacing())
        );
        let (c, p) = (
            build(&store, &Job::new(child, SUN, 0)),
            build(&store, &Job::new(parent, SUN, 0)),
        );
        // Where the child's corner is on the parent's grid.
        let (oi, oj) = (
            (child.ix - parent.ix * 2) as usize * QUADS / 2,
            (child.iy - parent.iy * 2) as usize * QUADS / 2,
        );
        let at = |i: usize, j: usize| p.vertices.get(j * SIDE + i).map_or(f32::NAN, |v| v.pos[1]);
        let (mut worst, mut differs) = (0.0f32, 0.0f32);
        for j in 0..SIDE {
            for i in 0..SIDE {
                // The parent's triangle over this vertex (`indices`: a quad's
                // two meet along the diagonal from its south-west corner).
                let (qi, qj) = (
                    (oi + i / 2).min(oi + QUADS / 2 - 1),
                    (oj + j / 2).min(oj + QUADS / 2 - 1),
                );
                let (fu, fv) = (
                    (oi * 2 + i - qi * 2) as f32 / 2.0,
                    (oj * 2 + j - qj * 2) as f32 / 2.0,
                );
                let (a, b, c2, d) = (
                    at(qi, qj),
                    at(qi + 1, qj),
                    at(qi, qj + 1),
                    at(qi + 1, qj + 1),
                );
                let drawn = if fu >= fv {
                    a + (b - a) * fu + (d - b) * fv
                } else {
                    a + (c2 - a) * fv + (d - c2) * fu
                };
                let v = c.vertices.get(j * SIDE + i).copied().unwrap_or_default();
                worst = worst.max((v.coarse - drawn).abs());
                differs = differs.max((v.pos[1] - drawn).abs());
            }
        }
        assert!(worst < 0.01, "{worst} m from the parent's land");
        // And the two do differ here: this is the jump that is gone.
        assert!(differs > 50.0, "{differs}");
        Ok(())
    }

    #[test]
    fn nodes_give_way_to_their_parents_before_they_are_replaced_and_meet_finer_ones() {
        // Eyes all over (a walker's, a jumper's), from a small generator.
        let mut draw = seed::Rng::new(0);
        let mut next = || f64::from(draw.unit());
        for round in 0..40 {
            let e = Eye {
                x: (next() - 0.5) * 4_000_000.0,
                y: (next() - 0.5) * 4_000_000.0,
                above: match round % 3 {
                    0 => 1.7,
                    1 => 3.0,
                    _ => 20.0,
                },
                reach: REACH,
            };
            for n in cover(e, &|_| true) {
                let (x0, y0) = n.corner();
                let size = n.size();
                let away = |x: f64, y: f64| (x - e.x).hypot(y - e.y).hypot(e.above) as f32;
                // The nearest any of its vertices can be, and its corners
                // (the furthest is one of them).
                let nearest = n.distance(e.x, e.y).hypot(e.above) as f32;
                let furthest = [(0.0, 0.0), (size, 0.0), (0.0, size), (size, size)]
                    .iter()
                    .map(|(dx, dy)| away(x0 + dx, y0 + dy))
                    .fold(0.0f32, f32::max);
                // A node drawn in place of its children: had they been
                // drawn, every vertex here was wholly the node's land.
                if n.depth < MAX_DEPTH {
                    assert_eq!(morph(nearest, size as f32 / 2.0), 1.0, "{n:?} {e:?}");
                }
                // And as far as it reaches, a node of its parent's size
                // has not begun to give way: the coarser node beside it
                // is still wholly its own land there, which this node's
                // edge has become.
                assert_eq!(morph(furthest, 2.0 * size as f32), 0.0, "{n:?} {e:?}");
            }
        }
    }

    #[test]
    fn a_coarse_node_reads_no_32_m_data() -> Result<(), String> {
        // The pyramid's country as drawn from 50 to 100 km (a vertex every
        // 800 m, from the 500 m data): its shadows' first steps read the
        // 32 m tile, which so far from the eye is let go every frame, and
        // every vertex read it from the disk again (seconds a node).
        let store = real()?;
        let (x, y) = pyramid();
        let n = node_at(x, y, 8);
        assert_eq!(
            crate::terrain::level_for(n.spacing()),
            antarctica::tiles::Level::Coarse
        );
        build(&store, &Job::new(n, SUN, 0));
        assert_eq!(store.held(antarctica::tiles::Level::Fine), 0);
        Ok(())
    }

    #[test]
    fn a_peak_keeps_its_top_on_a_mesh_coarser_than_the_data() -> Result<(), String> {
        // The pyramid as drawn from 10 to 20 km, a vertex every 195 m: its
        // top (1,309 m) falls between vertices, and was cut 39 m down.
        let store = real()?;
        let (x, y) = pyramid();
        let mut s = Sampler::new(&store);
        let mut top = 0.0f32;
        for j in -20..=20 {
            for i in -20..=20 {
                let (px, py) = (x + f64::from(i) * 32.0, y + f64::from(j) * 32.0);
                top = top.max(s.rough(px, py, antarctica::tiles::Level::Fine));
            }
        }
        let n = node_at(x, y, 10);
        let mesh = build(&store, &Job::new(n, SUN, 0));
        // The highest vertex within 300 m of the summit.
        let (x0, y0) = n.corner();
        let near = mesh
            .vertices
            .iter()
            .take(SIDE * SIDE)
            .filter(|v| (x0 + f64::from(v.pos[0]) - x).hypot(y0 - f64::from(v.pos[2]) - y) < 300.0)
            .map(|v| v.pos[1])
            .fold(f32::MIN, f32::max);
        assert!(top > 1290.0, "{top}");
        assert!(near > top - 12.0, "drawn {near} m, the data's top {top} m");
        // Snow and ice are left as the point has them: a mesh over the
        // plateau is not lifted.
        let (px, py) = antarctica::tiles::proj::to_map(-80.35, 77.4);
        let g = drawn(&mut s, px, py, 1600.0);
        assert_eq!(g.h, s.ground(px, py, 1600.0).h);
        Ok(())
    }

    #[test]
    fn the_skirt_hangs_from_the_edges() {
        let idx = indices();
        assert!(idx.iter().all(|&i| (i as usize) < VERTICES));
        assert_eq!(idx.len() % 3, 0);
    }

    #[test]
    fn the_scale_is_true_at_71_and_a_map_metre_is_longer_at_the_pole() {
        let (x, y) = antarctica::tiles::proj::to_map(-71.0, 0.0);
        assert!((scale_at(x, y) - 1.0).abs() < 1e-3);
        assert!(scale_at(1.0, 1.0) > 1.02 && scale_at(1.0, 1.0) < 1.03);
    }

    #[test]
    fn a_rebuilt_node_fades_from_what_it_showed_heights_and_shading() -> Result<(), String> {
        use antarctica::tiles::{Level, Tile, quantise};
        // A 32 m tile 500 m above the 500 m data under it, as a kept tile
        // whose edge is rewritten when a neighbour comes: its nodes are
        // built again from the same 32 m land.
        let (tx, ty) = (21, 33);
        let (x0, y0) = Level::Fine.corner(tx, ty);
        let (cx, cy) = Level::Coarse.tile_at(x0 + 50_000.0, y0 + 50_000.0);
        let mut coarse = Tile::sea(Level::Coarse, cx, cy);
        coarse.heights.fill(quantise(1000.0));
        let mut fine = Tile::sea(Level::Fine, tx, ty);
        for (k, q) in fine.heights.iter_mut().enumerate() {
            // A slope, so the normals are not all up.
            *q = quantise(1500.0 + (k % Level::Fine.samples()) as f32 * 0.5);
        }
        let store = Store::holding(vec![coarse, fine]);
        let depth = 12u8;
        let size = ROOT / f64::from(1u32 << depth);
        let n = Node {
            depth,
            ix: ((x0 + 50_000.0 - ROOT_CORNER) / size) as u32,
            iy: ((y0 + 50_000.0 - ROOT_CORNER) / size) as u32,
        };
        assert_eq!(crate::terrain::level_for(n.spacing()), Level::Fine);
        let sun = Sun {
            map: [0.0, 1.0],
            elevation: 20.0,
        };
        let old = build(&store, &Job::new(n, sun, 0));
        let mut again = build(&store, &Job::new(n, sun, 0));
        // Wholly in: it fades from the 32 m land it showed, which is its own.
        carry(&old.vertices, 1.0, &mut again);
        for (o, v) in old.vertices.iter().zip(&again.vertices) {
            assert!(
                (v.before - o.pos[1]).abs() < 1e-3,
                "{} from {}",
                v.before,
                o.pos[1]
            );
            assert_eq!((v.before_normal, v.before_extra), (o.normal, o.extra));
        }
        // Half way through fading in from 500 m (as it was when it came):
        // from half way, heights and shading alike.
        let mut fading = build(&store, &Job::new(n, sun, 0));
        for v in &mut fading.vertices {
            v.before = v.pos[1] - 500.0;
            v.before_normal = [0, 127, 0, 0];
            v.before_extra = [0, 0, 0, 0];
        }
        let mut next = build(&store, &Job::new(n, sun, 0));
        carry(&fading.vertices, 0.5, &mut next);
        for (o, v) in fading.vertices.iter().zip(&next.vertices) {
            assert!((v.before - (o.pos[1] - 250.0)).abs() < 1e-2);
            let half = |b: i8| (f32::from(b) / 2.0).round() as i8;
            assert!((v.before_normal[0] - half(o.normal[0])).abs() <= 1);
            assert!((i16::from(v.before_extra[0]) - i16::from(o.extra[0]) / 2).abs() <= 1);
        }
        assert!(
            next.low
                <= next
                    .vertices
                    .iter()
                    .map(|v| v.before)
                    .fold(f32::MAX, f32::min)
        );
        Ok(())
    }

    #[test]
    fn neighbours_fading_in_new_data_together_meet_at_every_moment() {
        use antarctica::tiles::{Level, Tile, quantise};
        // Steep 32 m land arriving 400 m and more over the 500 m data: two
        // nodes side by side, built on the land before and after.
        let (tx, ty) = (21, 33);
        let (x0, y0) = Level::Fine.corner(tx, ty);
        let (cx, cy) = Level::Coarse.tile_at(x0 + 50_000.0, y0 + 50_000.0);
        let mut coarse = Tile::sea(Level::Coarse, cx, cy);
        coarse.heights.fill(quantise(1000.0));
        let mut fine = Tile::sea(Level::Fine, tx, ty);
        let n = Level::Fine.samples();
        for (k, q) in fine.heights.iter_mut().enumerate() {
            *q = quantise(1400.0 + (k % n) as f32 * 0.7 + (k / n) as f32 * 0.3);
        }
        let before = Store::holding(vec![coarse.clone()]);
        let after = Store::holding(vec![coarse, fine]);
        let depth = 12u8;
        let size = ROOT / f64::from(1u32 << depth);
        let west = Node {
            depth,
            ix: ((x0 + 50_000.0 - ROOT_CORNER) / size) as u32,
            iy: ((y0 + 50_000.0 - ROOT_CORNER) / size) as u32,
        };
        let east = Node {
            ix: west.ix + 1,
            ..west
        };
        let sun = Sun {
            map: [0.0, 1.0],
            elevation: 20.0,
        };
        let mesh = |store: &Store, node| build(store, &Job::new(node, sun, 0));
        let (mut w, mut e) = (mesh(&after, west), mesh(&after, east));
        carry(&mesh(&before, west).vertices, 1.0, &mut w);
        carry(&mesh(&before, east).vertices, 1.0, &mut e);
        assert!(w.fades && e.fades);
        // The west node's east edge and the east node's west edge.
        let gap = |tw: f32, te: f32| {
            (0..SIDE)
                .map(|j| {
                    let a = w
                        .vertices
                        .get(j * SIDE + QUADS)
                        .map_or(0.0, |v| shown(v, tw));
                    let b = e.vertices.get(j * SIDE).map_or(0.0, |v| shown(v, te));
                    (a - b).abs()
                })
                .fold(0.0f32, f32::max)
        };
        for k in 0..=10 {
            let t = k as f32 / 10.0;
            assert!(gap(t, t) < 0.01, "{} m apart at {t}", gap(t, t));
        }
        // Fading each in its own time is what opened the cracks.
        assert!(gap(1.0, 0.0) > 100.0, "{}", gap(1.0, 0.0));
    }
}
