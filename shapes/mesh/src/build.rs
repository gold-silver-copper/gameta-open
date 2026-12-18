//! A mesh built from nothing but numbers, without colour: smooth grids and caps, lofted and
//! lathed bodies, tubes along paths, flat-faced blocks, curved panels and holed discs, each
//! closed solid turned the right way out whatever order it was made in. A generator gives the
//! result its own vertex (colour, material) when it is done.

use crate::{Corner, Mesh, flat};
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// A mesh being put together from numbers: corners (positions and their normals) and
/// triangles.
pub type Build = Mesh<Corner>;

/// The normal of a surface `at(row, col)` at one of its points.
fn surface_normal(
    (rows, cols, closed): (usize, usize, bool),
    at: &impl Fn(usize, usize) -> Vec3,
    i: usize,
    j: usize,
) -> Vec3 {
    let along = at((i + 1).min(rows - 1), j) - at(i.saturating_sub(1), j);
    let around = if closed {
        at(i, (j + 1) % cols) - at(i, (j + cols - 1) % cols)
    } else {
        at(i, (j + 1).min(cols - 1)) - at(i, j.saturating_sub(1))
    };
    along.cross(around).normalize_or(Vec3::Y)
}

impl Mesh<Corner> {
    /// Runs `make`, then turns what it made the right way out: `make` only has to be
    /// consistent, and closed.
    pub fn solid(&mut self, make: impl FnOnce(&mut Self)) {
        let (vertex, index) = (self.vertices.len(), self.indices.len());
        make(self);
        let place = |i: usize| self.vertices.get(i).map(|c| c.p).unwrap_or_default();
        let origin = place(vertex);
        let at = |i: u32| place(i as usize) - origin;
        let made = self.indices.get(index..).unwrap_or_default();
        let volume: f32 = made
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&[a, b, c]| at(a).dot(at(b).cross(at(c))))
            .sum();
        if volume < 0.0 {
            if let Some(turned) = self.indices.get_mut(index..) {
                for [_, b, c] in turned.as_chunks_mut::<3>().0 {
                    std::mem::swap(b, c);
                }
            }
            for corner in self.vertices.iter_mut().skip(vertex) {
                corner.n = -corner.n;
            }
        }
    }

    /// A smooth surface through `at(row, col)`, optionally closed around its columns.
    pub fn grid(
        &mut self,
        rows: usize,
        cols: usize,
        closed: bool,
        at: impl Fn(usize, usize) -> Vec3,
    ) {
        if rows == 0 || cols == 0 {
            return;
        }
        let base = self.next();
        let spans = if closed { cols } else { cols.saturating_sub(1) };
        self.vertices.reserve(rows * cols);
        self.indices.reserve(rows.saturating_sub(1) * spans * 6);
        for i in 0..rows {
            for j in 0..cols {
                let n = surface_normal((rows, cols, closed), &at, i, j);
                self.vertices.push(Corner { p: at(i, j), n });
            }
        }
        let vertex = |i: usize, j: usize| base + (i * cols + j % cols) as u32;
        for i in 0..rows.saturating_sub(1) {
            for j in 0..spans {
                let (a, b, c, d) = (
                    vertex(i, j),
                    vertex(i + 1, j),
                    vertex(i + 1, j + 1),
                    vertex(i, j + 1),
                );
                self.indices.extend([a, b, c, a, c, d]);
            }
        }
    }

    /// A flat cap over a closed ring of points. A ring's `start` and end caps wind opposite
    /// ways, which keeps them consistent with the grid between.
    pub fn cap(&mut self, cols: usize, start: bool, ring: impl Fn(usize) -> Vec3) {
        if cols == 0 {
            return;
        }
        let centre = (0..cols).map(&ring).sum::<Vec3>() / cols as f32;
        let newell: Vec3 = (0..cols)
            .map(|j| (ring(j) - centre).cross(ring((j + 1) % cols) - centre))
            .sum();
        let normal = newell.normalize_or(Vec3::Y) * if start { 1.0 } else { -1.0 };
        let base = self.next();
        self.vertices.reserve(cols + 1);
        self.indices.reserve(cols * 3);
        let corner = |p: Vec3| Corner { p, n: normal };
        self.vertices.push(corner(centre));
        self.vertices.extend((0..cols).map(|j| corner(ring(j))));
        for j in 0..cols {
            let (a, b) = (base + 1 + j as u32, base + 1 + ((j + 1) % cols) as u32);
            if start {
                self.indices.extend([base, a, b]);
            } else {
                self.indices.extend([base, b, a]);
            }
        }
    }

    /// A closed body through rings of points, capped at both ends.
    pub fn loft(&mut self, rows: usize, cols: usize, at: impl Fn(usize, usize) -> Vec3) {
        if rows == 0 {
            return;
        }
        self.solid(|b| {
            b.grid(rows, cols, true, &at);
            b.cap(cols, true, |j| at(0, j));
            b.cap(cols, false, |j| at(rows - 1, j));
        });
    }

    /// A flat-faced six-sided block: its bottom four corners in a loop, and the top four over
    /// them.
    pub fn hexa(&mut self, corners: [Vec3; 8]) {
        let [a, b, c, d, e, f, g, h] = corners;
        self.solid(|m| {
            m.quad(flat([a, d, c, b]));
            m.quad(flat([e, f, g, h]));
            m.quad(flat([a, b, f, e]));
            m.quad(flat([b, c, g, f]));
            m.quad(flat([c, d, h, g]));
            m.quad(flat([d, a, e, h]));
        });
    }

    /// A rectangular bar from `a` to `b`, with half-sizes given as vectors.
    pub fn beam(&mut self, a: Vec3, b: Vec3, width: Vec3, height: Vec3) {
        self.hexa([
            a - width - height,
            b - width - height,
            b + width - height,
            a + width - height,
            a - width + height,
            b - width + height,
            b + width + height,
            a + width + height,
        ]);
    }

    /// A box, its half-sizes along the vehicle's axes.
    pub fn block(&mut self, centre: Vec3, half: Vec3) {
        self.beam(
            centre - Vec3::Z * half.z,
            centre + Vec3::Z * half.z,
            Vec3::X * half.x,
            Vec3::Y * half.y,
        );
    }

    /// A round tube along `path`, its radius a function of how far along (0 to 1), with its
    /// ends capped.
    pub fn tube(&mut self, path: &[Vec3], sides: usize, radius: impl Fn(f32) -> f32) {
        let rows = path.len();
        if rows < 2 {
            return;
        }
        let point = |i: usize| path.get(i).copied().unwrap_or_default();
        let tangent = |i: usize| {
            (point((i + 1).min(rows - 1)) - point(i.saturating_sub(1))).normalize_or(Vec3::Y)
        };
        // Carry a side direction along the path without twisting it.
        let mut side = tangent(0).any_orthonormal_vector();
        let mut frames = Vec::with_capacity(rows);
        for i in 0..rows {
            let t = tangent(i);
            side = (side - t * side.dot(t)).normalize_or(side);
            frames.push((side, t.cross(side)));
        }
        let scale = 1.0 / rows.saturating_sub(1).max(1) as f32;
        self.loft(rows, sides, |i, j| {
            let (u, v) = frames.get(i).copied().unwrap_or((Vec3::X, Vec3::Y));
            let (s, c) = (j as f32 / sides as f32 * TAU).sin_cos();
            point(i) + (u * c + v * s) * radius(i as f32 * scale)
        });
    }

    pub fn rod(&mut self, a: Vec3, b: Vec3, radius: f32) {
        self.tube(&[a, b], 8, |_| radius);
    }

    pub fn cone(&mut self, a: Vec3, b: Vec3, from: f32, to: f32) {
        self.tube(&[a, b], 12, |t| from + (to - from) * t);
    }

    /// A tube of constant radius through a smooth curve.
    pub fn hose(&mut self, points: &[Vec3], radius: f32) {
        self.tube(&catmull(points, 4), 8, |_| radius);
    }

    /// A small ball, coarse: weld beads and knobs.
    pub fn ball(&mut self, centre: Vec3, radius: f32) {
        let (rows, cols) = (5, 8);
        self.loft(rows, cols, |i, j| {
            let lat =
                -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / (rows - 1) as f32;
            let lon = j as f32 / cols as f32 * TAU;
            centre + Vec3::new(lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin()) * radius
        });
    }

    /// A body turned about `axis` through `origin`, from a profile of (distance along the axis,
    /// radius). Sharp keeps each step of the profile a separate face.
    pub fn lathe(
        &mut self,
        origin: Vec3,
        axis: Vec3,
        profile: &[(f32, f32)],
        sides: usize,
        sharp: bool,
    ) {
        let u = axis.any_orthonormal_vector();
        let v = axis.cross(u);
        let at = move |(along, radius): (f32, f32), j: usize| {
            let (s, c) = (j as f32 / sides as f32 * TAU).sin_cos();
            origin + axis * along + (u * c + v * s) * radius
        };
        let step = |i: usize| profile.get(i).copied().unwrap_or_default();
        self.solid(|b| {
            if sharp {
                for i in 0..profile.len().saturating_sub(1) {
                    b.grid(2, sides, true, |k, j| at(step(i + k), j));
                }
            } else {
                b.grid(profile.len(), sides, true, |i, j| at(step(i), j));
            }
        });
    }

    /// A curved sheet of `thick` through `at(row, col)`, with its edges closed.
    pub fn panel(
        &mut self,
        rows: usize,
        cols: usize,
        thick: f32,
        at: impl Fn(usize, usize) -> Vec3,
    ) {
        if rows < 2 || cols < 2 {
            return;
        }
        let shape = (rows, cols, false);
        let back = |i: usize, j: usize| at(i, j) - surface_normal(shape, &at, i, j) * thick;
        let (last_row, last_col) = (rows - 1, cols - 1);
        self.solid(|b| {
            b.grid(rows, cols, false, &at);
            b.grid(rows, cols, false, |i, j| back(i, cols - 1 - j));
            // Each edge is a strip between the two sheets: from the back to
            // the front along the first row and column, the other way along
            // the last.
            let side = |front: bool, i: usize, j: usize| if front { at(i, j) } else { back(i, j) };
            for (row, front_first) in [(0, false), (last_row, true)] {
                b.grid(2, cols, false, |k, j| side((k == 0) == front_first, row, j));
            }
            for (col, front_first) in [(0, false), (last_col, true)] {
                b.grid(rows, 2, false, |i, k| side((k == 0) == front_first, i, col));
            }
        });
    }

    /// A flat disc about the X axis, in cells of `sectors` around and one row between each pair
    /// of `radii`; `keep(row, sector)` leaves out cells to make holes, and `edge(angle)` is
    /// added to the outermost radius.
    pub fn disc(
        &mut self,
        centre: Vec3,
        half_thick: f32,
        radii: &[f32],
        sectors: usize,
        keep: impl Fn(usize, usize) -> bool,
        edge: impl Fn(f32) -> f32,
    ) {
        let rows = radii.len().saturating_sub(1);
        for (row, pair) in radii.windows(2).enumerate() {
            let &[inner, outer] = pair else { continue };
            for sector in (0..sectors).filter(|&s| keep(row, s)) {
                let corner = |x: f32, radial: f32, angle: f32| {
                    let radial = if radial == outer && row + 1 == rows {
                        radial + edge(angle)
                    } else {
                        radial
                    };
                    centre + Vec3::new(x, angle.sin() * radial, angle.cos() * radial)
                };
                let (a, b) = (
                    sector as f32 / sectors as f32 * TAU,
                    (sector + 1) as f32 / sectors as f32 * TAU,
                );
                let (near, far) = (-half_thick, half_thick);
                self.hexa([
                    corner(near, inner, a),
                    corner(near, outer, a),
                    corner(near, outer, b),
                    corner(near, inner, b),
                    corner(far, inner, a),
                    corner(far, outer, a),
                    corner(far, outer, b),
                    corner(far, inner, b),
                ]);
            }
        }
    }
}

/// A smooth curve through `points`, `per` samples to each span.
pub fn catmull(points: &[Vec3], per: usize) -> Vec<Vec3> {
    let n = points.len();
    if n == 0 {
        return Vec::new();
    }
    let p = |i: isize| {
        let i = i.clamp(0, n as isize - 1) as usize;
        points.get(i).copied().unwrap_or_default()
    };
    let mut curve = Vec::with_capacity(n.saturating_sub(1) * per + 1);
    for k in 0..n.saturating_sub(1) as isize {
        for s in 0..per {
            let t = s as f32 / per as f32;
            let (a, b, c, d) = (p(k - 1), p(k), p(k + 1), p(k + 2));
            curve.push(
                0.5 * (b * 2.0
                    + (c - a) * t
                    + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t * t
                    + (b * 3.0 - a - c * 3.0 + d) * t * t * t),
            );
        }
    }
    curve.push(p(n as isize - 1));
    curve
}

/// A point on a rounded box's outline: a circle at `power` 2, squarer above.
pub fn oval(angle: f32, power: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    let bend = |x: f32| x.signum() * x.abs().powf(2.0 / power);
    Vec2::new(bend(c), bend(s))
}

/// A body lofted smoothly through stations: each a centre, and half-sizes along `axes` with
/// the outline's power as the third number.
pub fn pod(b: &mut Build, stations: &[(Vec3, Vec3)], axes: (Vec3, Vec3), cols: usize) {
    let centres: Vec<Vec3> = stations.iter().map(|s| s.0).collect();
    let sizes: Vec<Vec3> = stations.iter().map(|s| s.1).collect();
    let centres = catmull(&centres, 4);
    let sizes = catmull(&sizes, 4);
    let rows = centres.len();
    b.loft(rows, cols, |i, j| {
        let centre = centres.get(i).copied().unwrap_or_default();
        let size = sizes.get(i).copied().unwrap_or(Vec3::ONE);
        let o = oval(j as f32 / cols as f32 * TAU, size.z.max(1.0));
        centre + axes.0 * size.x * o.x + axes.1 * size.y * o.y
    });
}
