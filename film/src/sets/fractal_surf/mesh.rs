//! The world the body collides with: the distance field meshed into
//! triangles round wherever a hull is swept, and the box traced against
//! each triangle exactly (`body::Brush::triangle`), the way Source traces
//! a displacement. Counter-Strike's movement is defined on planes: what it
//! does on a face, at an edge and in a crease comes from the box meeting
//! planes 1/32 u short, so the field is given faces.
//!
//! Chunks of `N`³ cells are meshed the first time a sweep comes near them
//! (surface nets: one vertex in every cell the surface crosses, a quad
//! across every grid edge that crosses it) and kept while the body is
//! near. A chunk is a pure function of the field, so the same place is
//! always the same triangles.

use crate::sets::fractal_surf::body::{Brush, Solid, Trace, trace_brushes};
use glam::{IVec3, Vec3, ivec3};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

/// A cell's side (u): 0.4 m. The field's own finest detail for collision
/// is three times this.
pub const CELL: f32 = 16.0;
/// Cells along a chunk's side.
const N: i32 = 16;
/// Chunks kept; past it, those far from the last sweep are dropped.
const KEEP: usize = 1500;
/// How far (chunks) from the last sweep a chunk is kept when dropping.
const NEAR: i32 = 6;

struct Chunk {
    /// Triangles sorted by the lowest cell they touch.
    tris: Vec<Brush>,
    /// Where each cell's triangles start in `tris` (N³ + 1 entries).
    starts: Vec<u32>,
}

type Chunks = Arc<Mutex<HashMap<IVec3, Arc<Chunk>>>>;

/// What a field must be to be meshed here and on the worker.
pub trait Field: Fn(Vec3) -> f32 + Clone + Send + 'static {}
impl<F: Fn(Vec3) -> f32 + Clone + Send + 'static> Field for F {}

/// A field (`sample`: the signed distance at a point, at least `safety`
/// of the true distance where it is large) as triangles.
pub struct Mesh<F: Field> {
    sample: F,
    safety: f32,
    chunks: Chunks,
    /// To the worker that meshes ahead of the body (started by the first
    /// `warm`).
    ahead: Mutex<Option<Sender<Vec<IVec3>>>>,
}

impl<F: Field> Mesh<F> {
    pub fn new(sample: F, safety: f32) -> Mesh<F> {
        Mesh {
            sample,
            safety,
            chunks: Arc::new(Mutex::new(HashMap::new())),
            ahead: Mutex::new(None),
        }
    }

    /// Asks the worker to mesh round `pos` and along `vel` for the next
    /// second, so a sweep there finds its chunks standing. A sweep never
    /// waits on it: a chunk not yet meshed is meshed on the spot, the same
    /// triangles either way.
    pub fn warm(&self, pos: Vec3, vel: Vec3) {
        let side = N as f32 * CELL;
        let mut keys: Vec<IVec3> = Vec::new();
        let steps = (vel.length() / side).ceil().clamp(1.0, 16.0) as i32;
        for s in 0..=steps {
            let at = pos + vel * (s as f32 / steps as f32);
            let k = (at / side).floor().as_ivec3();
            for x in -1..=1 {
                for y in -1..=1 {
                    for z in -1..=1 {
                        let key = k + ivec3(x, y, z);
                        if !keys.contains(&key) {
                            keys.push(key);
                        }
                    }
                }
            }
        }
        let mut ahead = self.ahead.lock().unwrap_or_else(PoisonError::into_inner);
        let tx = ahead.get_or_insert_with(|| {
            let (tx, rx) = channel();
            let (sample, safety, chunks) = (self.sample.clone(), self.safety, self.chunks.clone());
            std::thread::spawn(move || worker(&rx, &sample, safety, &chunks));
            tx
        });
        let _ = tx.send(keys);
    }
}

/// Meshes the newest list asked for, nearest first, until the mesh is gone.
fn worker<F: Field>(rx: &Receiver<Vec<IVec3>>, sample: &F, safety: f32, chunks: &Chunks) {
    while let Ok(mut keys) = rx.recv() {
        while let Ok(newer) = rx.try_recv() {
            keys = newer;
        }
        for key in keys {
            let has = chunks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .contains_key(&key);
            if has {
                continue;
            }
            let chunk = Arc::new(build(sample, safety, key));
            let mut map = chunks.lock().unwrap_or_else(PoisonError::into_inner);
            map.entry(key).or_insert(chunk);
            if map.len() > KEEP {
                map.retain(|k, _| (*k - key).abs().max_element() <= NEAR);
            }
        }
    }
}

/// One chunk's triangles: a pure function of the field and the place.
fn build<F: Field>(sample: &F, safety: f32, key: IVec3) -> Chunk {
    {
        let side = N as f32 * CELL;
        let origin = key.as_vec3() * side;
        let empty = || Chunk {
            tris: Vec::new(),
            starts: Vec::new(),
        };
        // Far from any surface: nothing here.
        let reach = (side + 2.0 * CELL) * 0.5 * 3.0f32.sqrt();
        let centre = origin + Vec3::splat((side + CELL) * 0.5);
        if sample(centre).abs() * safety > reach {
            return empty();
        }
        // Samples at the grid points 0..=N+1 each way.
        let m = (N + 2) as usize;
        let at = |i: usize, j: usize, k: usize| (i * m + j) * m + k;
        let mut s = vec![0.0f32; m * m * m];
        for i in 0..m {
            for j in 0..m {
                for k in 0..m {
                    let p = origin + Vec3::new(i as f32, j as f32, k as f32) * CELL;
                    if let Some(v) = s.get_mut(at(i, j, k)) {
                        *v = sample(p);
                    }
                }
            }
        }
        let get = |i: usize, j: usize, k: usize| s.get(at(i, j, k)).copied().unwrap_or(1.0);
        // One vertex in every cell (0..=N each way) the surface crosses:
        // the mean of where it crosses the cell's edges.
        let c = (N + 1) as usize;
        let cat = |i: usize, j: usize, k: usize| (i * c + j) * c + k;
        let mut verts: Vec<Option<Vec3>> = vec![None; c * c * c];
        for i in 0..c {
            for j in 0..c {
                for k in 0..c {
                    let mut sum = Vec3::ZERO;
                    let mut n = 0u32;
                    for (a, b) in EDGES {
                        let (pa, pb) = (corner(a), corner(b));
                        let va = get(i + pa.0, j + pa.1, k + pa.2);
                        let vb = get(i + pb.0, j + pb.1, k + pb.2);
                        if (va < 0.0) != (vb < 0.0) {
                            let t = va / (va - vb);
                            let (fa, fb) = (
                                Vec3::new(pa.0 as f32, pa.1 as f32, pa.2 as f32),
                                Vec3::new(pb.0 as f32, pb.1 as f32, pb.2 as f32),
                            );
                            sum += fa + (fb - fa) * t;
                            n += 1;
                        }
                    }
                    if n > 0
                        && let Some(v) = verts.get_mut(cat(i, j, k))
                    {
                        let cell = Vec3::new(i as f32, j as f32, k as f32);
                        *v = Some(origin + (cell + sum / n as f32) * CELL);
                    }
                }
            }
        }
        let vert = |i: usize, j: usize, k: usize| verts.get(cat(i, j, k)).copied().flatten();
        // A quad across every grid edge the surface crosses, owned by the
        // chunk its lowest cell is in.
        let n = N as usize;
        let mut found: Vec<(u32, Brush)> = Vec::new();
        let mut quad = |cell: (usize, usize, usize), q: [Option<Vec3>; 4]| {
            let [Some(a), Some(b), Some(cc), Some(d)] = q else {
                return;
            };
            let id = ((cell.0 * n + cell.1) * n + cell.2) as u32;
            for t in [Brush::triangle(a, b, cc), Brush::triangle(a, cc, d)]
                .into_iter()
                .flatten()
            {
                found.push((id, t));
            }
        };
        for i in 0..=n {
            for j in 0..=n {
                for k in 0..=n {
                    let here = get(i, j, k) < 0.0;
                    // Along x: the cells round it differ in y and z.
                    if i < n && j >= 1 && k >= 1 && here != (get(i + 1, j, k) < 0.0) {
                        quad(
                            (i, j - 1, k - 1),
                            [
                                vert(i, j - 1, k - 1),
                                vert(i, j, k - 1),
                                vert(i, j, k),
                                vert(i, j - 1, k),
                            ],
                        );
                    }
                    if j < n && i >= 1 && k >= 1 && here != (get(i, j + 1, k) < 0.0) {
                        quad(
                            (i - 1, j, k - 1),
                            [
                                vert(i - 1, j, k - 1),
                                vert(i, j, k - 1),
                                vert(i, j, k),
                                vert(i - 1, j, k),
                            ],
                        );
                    }
                    if k < n && i >= 1 && j >= 1 && here != (get(i, j, k + 1) < 0.0) {
                        quad(
                            (i - 1, j - 1, k),
                            [
                                vert(i - 1, j - 1, k),
                                vert(i, j - 1, k),
                                vert(i, j, k),
                                vert(i - 1, j, k),
                            ],
                        );
                    }
                }
            }
        }
        if found.is_empty() {
            return empty();
        }
        found.sort_by_key(|(id, _)| *id);
        let mut starts = vec![0u32; n * n * n + 1];
        for (id, _) in &found {
            if let Some(v) = starts.get_mut(*id as usize + 1) {
                *v += 1;
            }
        }
        let mut run = 0;
        for v in &mut starts {
            run += *v;
            *v = run;
        }
        Chunk {
            tris: found.into_iter().map(|(_, t)| t).collect(),
            starts,
        }
    }
}

/// The cube's corners by number, and its twelve edges.
fn corner(n: usize) -> (usize, usize, usize) {
    (n & 1, (n >> 1) & 1, (n >> 2) & 1)
}
const EDGES: [(usize, usize); 12] = [
    (0, 1),
    (2, 3),
    (4, 5),
    (6, 7),
    (0, 2),
    (1, 3),
    (4, 6),
    (5, 7),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

impl<F: Field> Solid for Mesh<F> {
    fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        let b = a + delta;
        let lo = a.min(b) + mins - Vec3::ONE;
        let hi = a.max(b) + maxs + Vec3::ONE;
        // A triangle is filed under the lowest cell it touches and reaches
        // into the next: look one cell lower.
        let c0 = (lo / CELL).floor().as_ivec3() - IVec3::ONE;
        let c1 = (hi / CELL).floor().as_ivec3();
        let (k0, k1) = (
            c0.div_euclid(IVec3::splat(N)),
            c1.div_euclid(IVec3::splat(N)),
        );
        let mut near: Vec<(IVec3, Arc<Chunk>)> = Vec::new();
        {
            let mut map = self.chunks.lock().unwrap_or_else(PoisonError::into_inner);
            for x in k0.x..=k1.x {
                for y in k0.y..=k1.y {
                    for z in k0.z..=k1.z {
                        let key = ivec3(x, y, z);
                        let ch = map
                            .entry(key)
                            .or_insert_with(|| Arc::new(build(&self.sample, self.safety, key)));
                        if !ch.tris.is_empty() {
                            near.push((key, ch.clone()));
                        }
                    }
                }
            }
            if map.len() > KEEP {
                map.retain(|k, _| (*k - k0).abs().max_element() <= NEAR);
            }
        }
        let n = N as usize;
        let mut cells = Vec::new();
        for (key, ch) in &near {
            let base = *key * N;
            let l = (c0 - base).max(IVec3::ZERO);
            let h = (c1 - base).min(IVec3::splat(N - 1));
            for i in l.x..=h.x {
                for j in l.y..=h.y {
                    let row = (i as usize * n + j as usize) * n;
                    let (s, e) = (row + l.z as usize, row + h.z as usize + 1);
                    let (Some(&s), Some(&e)) = (ch.starts.get(s), ch.starts.get(e)) else {
                        continue;
                    };
                    if let Some(run) = ch.tris.get(s as usize..e as usize)
                        && !run.is_empty()
                    {
                        cells.push(run);
                    }
                }
            }
        }
        trace_brushes(cells.into_iter().flatten(), a, delta, mins, maxs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sets::fractal_surf::body::{Body, Convars, DIST_EPSILON, HULL_MAX, HULL_MIN, Intent};
    use glam::vec3;

    /// A level floor through the mesh is the floor: the hull comes to
    /// rest 1/32 u over it, anywhere, across cell and chunk seams.
    #[test]
    fn a_meshed_floor_holds_the_hull_a_32nd_over_it() {
        let m = Mesh::new(|p: Vec3| p.y - 100.0, 1.0);
        for x in [0.0, 7.3, 255.9, 256.0, -1000.5, 40_000.2] {
            let t = m.trace(
                vec3(x, 150.0, x * 0.7),
                vec3(0.0, -200.0, 0.0),
                HULL_MIN,
                HULL_MAX,
            );
            assert!((t.end.y - 100.0 - DIST_EPSILON).abs() < 2e-2, "{x}: {t:?}");
            assert!(t.normal.y > 0.999, "{t:?}");
        }
    }

    /// A 55° face through the mesh surfs as a brush does: gravity speeds
    /// the slide at g · sin α, and no tick is lost at a triangle's seam.
    #[test]
    fn a_meshed_face_surfs_like_a_brush() {
        let deg = 55.0f32.to_radians();
        let n = vec3(deg.sin(), deg.cos(), 0.0);
        let m = Mesh::new(move |p: Vec3| p.dot(n), 1.0);
        let cv = Convars::surf();
        let mut b = Body::at(vec3(-3000.0, 3000.0 * deg.tan() + 40.0, 13.0));
        for _ in 0..30 {
            b.step(&m, Intent::default(), &cv);
        }
        assert!(b.surf.is_some(), "{b:?}");
        let v0 = b.vel.length();
        for _ in 0..100 {
            let at = b.pos;
            b.step(&m, Intent::default(), &cv);
            assert!(b.ground.is_none());
            assert!(
                (b.pos - at).length() > 0.5 * b.vel.length() * cv.interval(),
                "a lost tick at {at}"
            );
        }
        let gain = b.vel.length() - v0;
        let want = 800.0 * deg.sin();
        assert!((gain - want).abs() / want < 0.03, "{gain} vs {want}");
    }

    /// Running across a meshed floor keeps the run speed and stays on the
    /// ground over every seam.
    #[test]
    fn a_run_across_meshed_ground_never_leaves_it() {
        let m = Mesh::new(|p: Vec3| p.y, 1.0);
        let cv = Convars::surf();
        let mut b = Body::at(vec3(3.0, 1.0, 5.0));
        let go = Intent {
            yaw: 0.6,
            fwd: 1.0,
            ..Intent::default()
        };
        for t in 0..600 {
            b.step(&m, go, &cv);
            assert!(t < 20 || b.ground.is_some(), "tick {t}: {b:?}");
        }
        assert!((b.hspeed() - 250.0).abs() < 0.01, "{}", b.hspeed());
    }
}
