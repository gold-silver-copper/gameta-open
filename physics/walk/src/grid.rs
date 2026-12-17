//! Triangles a walker meets, sorted into a grid of cells so a question about a place meets only the
//! few near it: the same triangles that are drawn. A [`Grid`] is one part of a world, made whole (on
//! a worker, if it is big) and kept as it is; a [`Solid`] is the parts there now, each added and
//! taken away whole under its own key.

use glam::Vec3;

/// A triangle of a grid, its unit normal (by its corners' winding), and what the game keeps with
/// it.
pub struct Tri<T> {
    pub v: [Vec3; 3],
    pub normal: Vec3,
    pub data: T,
}

/// One part of a world: its triangles, and for each cell of `cell` metres a side over them, the
/// triangles that reach into it.
pub struct Grid<T = ()> {
    tris: Vec<Tri<T>>,
    cell: f32,
    lo: Vec3,
    dims: [usize; 3],
    /// For each cell, where its triangles begin in `items` (one more entry than cells).
    start: Vec<u32>,
    items: Vec<u32>,
}

/// The parts of a world there now, each under the key it was added with.
pub struct Solid<K, T = ()> {
    parts: Vec<(K, Grid<T>)>,
}

impl<K, T> Default for Solid<K, T> {
    fn default() -> Self {
        Solid { parts: Vec::new() }
    }
}

/// The point of triangle `t` nearest to `p`.
pub fn nearest(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1.0 / (va + vb + vc);
    a + ab * (vb * denom) + ac * (vc * denom)
}

impl<T> Grid<T> {
    /// The grid of `triangles`, each with what the game keeps with it, in cells of `cell` metres
    /// (above 0). A triangle with no area is left out.
    pub fn new(triangles: impl IntoIterator<Item = ([Vec3; 3], T)>, cell: f32) -> Grid<T> {
        let tris: Vec<Tri<T>> = triangles
            .into_iter()
            .filter_map(|(v, data)| {
                let normal = (v[1] - v[0]).cross(v[2] - v[0]).try_normalize()?;
                Some(Tri { v, normal, data })
            })
            .collect();
        let cell = if cell > 0.0 { cell } else { 1.0 };
        let empty = Grid {
            tris: Vec::new(),
            cell,
            lo: Vec3::ZERO,
            dims: [0; 3],
            start: Vec::new(),
            items: Vec::new(),
        };
        if tris.is_empty() {
            return empty;
        }
        let (lo, hi) = tris.iter().flat_map(|t| t.v).fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        );
        let pad = Vec3::splat(cell * 0.25);
        let lo = lo - pad;
        let dims = ((hi + pad - lo) / cell)
            .ceil()
            .to_array()
            .map(|v| v.max(1.0) as usize);
        let mut grid = Grid {
            tris,
            lo,
            dims,
            ..empty
        };
        // Which cells each triangle is in: those its box covers and its plane passes through.
        let mut pairs: Vec<(u32, u32)> = Vec::new();
        for (i, t) in grid.tris.iter().enumerate() {
            let (tl, th) = (
                t.v[0].min(t.v[1]).min(t.v[2]),
                t.v[0].max(t.v[1]).max(t.v[2]),
            );
            let reach = cell * 0.5 * t.normal.abs().element_sum() + 0.01;
            grid.cells(tl, th, |c, centre| {
                if t.normal.dot(centre - t.v[0]).abs() <= reach {
                    pairs.push((c as u32, i as u32));
                }
            });
        }
        pairs.sort_unstable();
        let cells = dims[0] * dims[1] * dims[2];
        let mut start = vec![0u32; cells + 1];
        for &(c, _) in &pairs {
            if let Some(n) = start.get_mut(c as usize + 1) {
                *n += 1;
            }
        }
        let mut sum = 0;
        for n in &mut start {
            sum += *n;
            *n = sum;
        }
        grid.start = start;
        grid.items = pairs.into_iter().map(|(_, i)| i).collect();
        grid
    }

    pub fn triangles(&self) -> &[Tri<T>] {
        &self.tris
    }

    /// The bytes it holds.
    pub fn bytes(&self) -> usize {
        self.tris.len() * size_of::<Tri<T>>() + (self.start.len() + self.items.len()) * 4
    }

    /// Calls `f` with every cell the box `lo..hi` touches, and the cell's middle.
    fn cells(&self, lo: Vec3, hi: Vec3, mut f: impl FnMut(usize, Vec3)) {
        let [nx, ny, nz] = self.dims;
        // (A grid with nothing in it has no cells.)
        if nx == 0 || ny == 0 || nz == 0 {
            return;
        }
        let cell = self.cell;
        let index = |v: f32, n: usize| ((v / cell).floor().max(0.0) as usize).min(n - 1);
        let (a, b) = (lo - self.lo, hi - self.lo);
        if b.min_element() < 0.0
            || a.x > nx as f32 * cell
            || a.y > ny as f32 * cell
            || a.z > nz as f32 * cell
        {
            return;
        }
        for z in index(a.z, nz)..=index(b.z, nz) {
            for y in index(a.y, ny)..=index(b.y, ny) {
                for x in index(a.x, nx)..=index(b.x, nx) {
                    let centre = self.lo
                        + (Vec3::new(x as f32, y as f32, z as f32) + Vec3::splat(0.5)) * cell;
                    f((z * ny + y) * nx + x, centre);
                }
            }
        }
    }

    /// Calls `f` with every triangle that may touch the box `lo..hi` (some more than once).
    pub fn near<'a>(&'a self, lo: Vec3, hi: Vec3, mut f: impl FnMut(&'a Tri<T>)) {
        self.cells(lo, hi, |c, _| {
            let (Some(&from), Some(&to)) = (self.start.get(c), self.start.get(c + 1)) else {
                return;
            };
            for &i in self.items.get(from as usize..to as usize).unwrap_or(&[]) {
                if let Some(t) = self.tris.get(i as usize) {
                    f(t);
                }
            }
        });
    }

    /// Calls `f` with every triangle that may touch the box `lo..hi`, each once.
    pub fn near_once<'a>(&'a self, lo: Vec3, hi: Vec3, mut f: impl FnMut(&'a Tri<T>)) {
        let mut found: Vec<u32> = Vec::new();
        self.cells(lo, hi, |c, _| {
            if let (Some(&from), Some(&to)) = (self.start.get(c), self.start.get(c + 1)) {
                found.extend(self.items.get(from as usize..to as usize).unwrap_or(&[]));
            }
        });
        found.sort_unstable();
        found.dedup();
        for i in found {
            if let Some(t) = self.tris.get(i as usize) {
                f(t);
            }
        }
    }

    /// Calls `f` with every height at which the upright line through `(x, z)` meets a face that
    /// `wanted` accepts (by its normal), between `low` and `top`, and the face's normal.
    pub fn upright(
        &self,
        (x, z): (f32, f32),
        (low, top): (f32, f32),
        wanted: impl Fn(Vec3) -> bool,
        mut f: impl FnMut(f32, Vec3),
    ) {
        self.near(Vec3::new(x, low, z), Vec3::new(x, top, z), |t| {
            if t.normal.y.abs() < 1e-4 || !wanted(t.normal) {
                return;
            }
            // Inside the triangle seen from above, edges included.
            let [a, b, c] = t.v;
            let side = |p: Vec3, q: Vec3| (q.x - p.x) * (z - p.z) - (q.z - p.z) * (x - p.x);
            let (s0, s1, s2) = (side(a, b), side(b, c), side(c, a));
            let eps = 1e-5;
            let inside =
                (s0 >= -eps && s1 >= -eps && s2 >= -eps) || (s0 <= eps && s1 <= eps && s2 <= eps);
            if !inside {
                return;
            }
            let y = a.y - ((x - a.x) * t.normal.x + (z - a.z) * t.normal.z) / t.normal.y;
            if y >= low && y <= top {
                f(y, t.normal);
            }
        });
    }

    /// The face a ball at `at` is deepest in, if deeper than `deepest` already is: how deep, and
    /// the way out of it.
    fn deepest(&self, at: Vec3, r: f32, deepest: &mut Option<(f32, Vec3)>) {
        self.near(at - Vec3::splat(r), at + Vec3::splat(r), |t| {
            let q = nearest(at, t.v);
            let d = at.distance(q);
            if d < r && deepest.is_none_or(|(depth, _)| r - d > depth) {
                let away = if d > 1e-5 { (at - q) / d } else { t.normal };
                *deepest = Some((r - d, away));
            }
        });
    }
}

impl<K: PartialEq, T> Solid<K, T> {
    /// `part` is there from now on, under `key` (in place of what was there under it).
    pub fn add(&mut self, key: K, part: Grid<T>) {
        self.remove(&key);
        self.parts.push((key, part));
    }

    pub fn remove(&mut self, key: &K) {
        self.parts.retain(|(have, _)| have != key);
    }

    pub fn parts(&self) -> impl Iterator<Item = &Grid<T>> {
        self.parts.iter().map(|(_, p)| p)
    }

    pub fn triangles(&self) -> usize {
        self.parts().map(|p| p.triangles().len()).sum()
    }

    pub fn bytes(&self) -> usize {
        self.parts().map(Grid::bytes).sum()
    }

    /// The highest face looking up under the point `(x, z)` between the heights `low` and `top`,
    /// and its normal.
    pub fn surface(&self, x: f32, z: f32, low: f32, top: f32) -> Option<(f32, Vec3)> {
        self.surface_where(x, z, low, top, |n| n.y > 0.0)
    }

    /// The same of the faces `wanted` accepts (by their normal).
    pub fn surface_where(
        &self,
        x: f32,
        z: f32,
        low: f32,
        top: f32,
        wanted: impl Fn(Vec3) -> bool,
    ) -> Option<(f32, Vec3)> {
        let mut best: Option<(f32, Vec3)> = None;
        for part in self.parts() {
            part.upright((x, z), (low, top), &wanted, |y, n| {
                if best.is_none_or(|(b, _)| y > b) {
                    best = Some((y, n));
                }
            });
        }
        best
    }

    /// How far it is from `at` straight up to the first thing over it. None under the open sky.
    pub fn headroom(&self, at: Vec3) -> Option<f32> {
        let mut lowest: Option<f32> = None;
        for part in self.parts() {
            let top = part.lo.y + part.dims[1] as f32 * part.cell;
            part.upright(
                (at.x, at.z),
                (at.y, top),
                |_| true,
                |y, _| lowest = Some(lowest.map_or(y, |l| l.min(y))),
            );
        }
        lowest.map(|y| y - at.y)
    }

    /// Moves a ball out of what it is in: the way to move it, and the way the last face met pushes
    /// (its outside). None when it touches nothing.
    pub fn push(&self, centre: Vec3, r: f32) -> Option<(Vec3, Vec3)> {
        let mut at = centre;
        let mut met = None;
        for _ in 0..6 {
            let mut deepest: Option<(f32, Vec3)> = None;
            for part in self.parts() {
                part.deepest(at, r, &mut deepest);
            }
            let Some((depth, away)) = deepest else { break };
            at += away * (depth + 1e-4);
            met = Some(away);
        }
        met.map(|away| (at - centre, away))
    }
}
