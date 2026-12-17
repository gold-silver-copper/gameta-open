//! Making a box of bricks' fields in one pass (`super::Shape`): the
//! occupancy of the box and the margin its fields read, its average, a
//! body's surface put back true to size, and the thin parts' distances.

use super::*;
use voxphys_matter::FACES;

impl Field {
    /// A brick's field with no matter averaged into it, no thin part in
    /// reach, and nothing else kept.
    fn empty() -> Self {
        Field {
            blur: [0; KEPT],
            thin: [FAR; KEPT],
            shift: Vec::new(),
            raw: Vec::new(),
            exact: Vec::new(),
            has_thin: false,
            faces: Vec::new(),
            fine: [f32::NEG_INFINITY; 64],
            most_shift: [MOST_SHIFT; 64],
        }
    }
}

/// A box of values: the padded neighbourhood of a box of bricks.
struct Grid<T> {
    dims: IVec3,
    v: Vec<T>,
}

impl<T: Copy + Default + PartialEq> Grid<T> {
    fn new(dims: IVec3) -> Self {
        Self {
            dims,
            v: vec![T::default(); dims.max(IVec3::ZERO).element_product() as usize],
        }
    }

    fn index(&self, p: IVec3) -> Option<usize> {
        (p.cmpge(IVec3::ZERO).all() && p.cmplt(self.dims).all())
            .then(|| (p.x + self.dims.x * (p.y + self.dims.y * p.z)) as usize)
    }

    fn get(&self, p: IVec3) -> T {
        self.index(p)
            .and_then(|i| self.v.get(i))
            .copied()
            .unwrap_or_default()
    }

    fn map<U>(&self, f: impl Fn(T) -> U) -> Grid<U> {
        Grid {
            dims: self.dims,
            v: self.v.iter().map(|x| f(*x)).collect(),
        }
    }

    /// A brick's kept voxels' values from its first, `at`, each by `f`
    /// (`past` past the grid), into `out`, row by row.
    fn kept<U: Copy>(&self, at: IVec3, out: &mut [U], (f, past): (impl Fn(T) -> U, U)) {
        let side = SIDE as usize;
        for (r, row) in out.chunks_mut(side).enumerate() {
            let start = at + IVec3::new(0, r as i32 % SIDE, r as i32 / SIDE);
            let whole = self
                .index(start)
                .zip(self.index(start + IVec3::X * (SIDE - 1)));
            match whole.and_then(|(i, _)| self.v.get(i..i + side)) {
                Some(from) => {
                    for (o, v) in row.iter_mut().zip(from) {
                        *o = f(*v);
                    }
                }
                None => {
                    for (x, o) in row.iter_mut().enumerate() {
                        let i = self.index(start + IVec3::X * x as i32);
                        *o = i.and_then(|i| self.v.get(i)).map_or(past, |v| f(*v));
                    }
                }
            }
        }
    }

    /// The box `dims` from `lo` of it (its default past it).
    fn cut(&self, (lo, dims): (IVec3, IVec3)) -> Self {
        let mut out = Self::new(dims);
        // (Row by row, the part of each row within it copied whole.)
        let (x0, x1) = (lo.x.max(0), (lo.x + dims.x).min(self.dims.x));
        let width = (x1 - x0).max(0) as usize;
        for (z, y) in boxed(IVec3::ZERO, IVec3::new(1, dims.y, dims.z)).map(|r| (r.z, r.y)) {
            let from = self.index(IVec3::new(x0, lo.y + y, lo.z + z));
            let to = out.index(IVec3::new(x0 - lo.x, y, z));
            if let (Some(from), Some(to)) = (from, to)
                && let (Some(src), Some(dst)) = (
                    self.v.get(from..from + width),
                    out.v.get_mut(to..to + width),
                )
            {
                dst.copy_from_slice(src);
            }
        }
        out
    }

    /// Each value folded by `fold` with those within `r` of it, along each
    /// axis in turn, over the box from `lo` to (not) `hi` (past the grid,
    /// `T::default()`). Uses plane-parallel contiguous row operations across
    /// all three axes without per-column scratch allocations.
    fn folded(&self, (lo, hi): (IVec3, IVec3), r: i32, fold: impl Fn(T, T) -> T + Sync) -> Self
    where
        T: Send + Sync,
    {
        let (lo, hi) = (lo.max(IVec3::ZERO), hi.min(self.dims));
        let dims = self.dims;
        let len = self.v.len();
        let plane = (dims.x * dims.y).max(1) as usize;
        let mut src = self.v.clone();
        let mut dst = self.v.clone();
        for axis in 0..3 {
            let span = |a: usize| {
                let (l, h) = if a <= axis {
                    (lo[a], hi[a])
                } else {
                    (lo[a] - r, hi[a] + r)
                };
                (l.max(0), h.min(dims[a]))
            };
            let ((x0, x1), (y0, y1), (z0, z1)) = (span(0), span(1), span(2));
            let width = (x1 - x0).max(0) as usize;
            if width == 0 || y0 >= y1 || z0 >= z1 {
                continue;
            }
            let read: &[T] = &src;
            let parallel = (z1 - z0) >= 16 && len >= 16_384;
            let run_plane = |(z, out_plane): (usize, &mut [T])| {
                let z = z as i32;
                if z < z0 || z >= z1 {
                    return;
                }
                for y in y0..y1 {
                    let row_off = (x0 + dims.x * y) as usize;
                    let Some(out_row) = out_plane.get_mut(row_off..row_off + width) else {
                        continue;
                    };
                    match axis {
                        0 => {
                            let src_base = (dims.x * (y + dims.y * z)) as usize;
                            for (i, o) in out_row.iter_mut().enumerate() {
                                let x = x0 + i as i32;
                                let mut acc = if x - r >= 0 && x - r < dims.x {
                                    read.get(src_base + (x - r) as usize)
                                        .copied()
                                        .unwrap_or_default()
                                } else {
                                    T::default()
                                };
                                for k in (-r + 1)..=r {
                                    let xx = x + k;
                                    let v = if xx >= 0 && xx < dims.x {
                                        read.get(src_base + xx as usize)
                                            .copied()
                                            .unwrap_or_default()
                                    } else {
                                        T::default()
                                    };
                                    acc = fold(acc, v);
                                }
                                *o = acc;
                            }
                        }
                        1 => {
                            let mut first = true;
                            for k in -r..=r {
                                let yy = y + k;
                                if yy >= 0 && yy < dims.y {
                                    let at = (x0 + dims.x * (yy + dims.y * z)) as usize;
                                    if let Some(s) = read.get(at..at + width) {
                                        if first {
                                            out_row.copy_from_slice(s);
                                        } else {
                                            for (o, &v) in out_row.iter_mut().zip(s) {
                                                *o = fold(*o, v);
                                            }
                                        }
                                        first = false;
                                    }
                                } else if first {
                                    out_row.fill(T::default());
                                    first = false;
                                } else {
                                    for o in out_row.iter_mut() {
                                        *o = fold(*o, T::default());
                                    }
                                }
                            }
                        }
                        _ => {
                            let mut first = true;
                            for k in -r..=r {
                                let zz = z + k;
                                if zz >= 0 && zz < dims.z {
                                    let at = (x0 + dims.x * (y + dims.y * zz)) as usize;
                                    if let Some(s) = read.get(at..at + width) {
                                        if first {
                                            out_row.copy_from_slice(s);
                                        } else {
                                            for (o, &v) in out_row.iter_mut().zip(s) {
                                                *o = fold(*o, v);
                                            }
                                        }
                                        first = false;
                                    }
                                } else if first {
                                    out_row.fill(T::default());
                                    first = false;
                                } else {
                                    for o in out_row.iter_mut() {
                                        *o = fold(*o, T::default());
                                    }
                                }
                            }
                        }
                    }
                }
            };
            if parallel {
                dst.par_chunks_mut(plane).enumerate().for_each(run_plane);
            } else {
                dst.chunks_mut(plane).enumerate().for_each(run_plane);
            }
            std::mem::swap(&mut src, &mut dst);
        }
        Self { dims, v: src }
    }
}

impl Grid<f32> {
    /// Each value the sum of its neighbours weighted by `weights` (centred)
    /// along each axis in turn, over the box from `lo` to (not) `hi` (the
    /// rest nought): as `separable` makes its lines, the axes passed
    /// already from `lo` to `hi`, those still to pass as wide again as the
    /// weights reach.
    fn convolved(&self, (lo, hi): (IVec3, IVec3), weights: &[f32]) -> Self {
        // Each value's sum taken tap by tap, in the order of its taps (past
        // the grid, noughts), a row of them at a time: whole rows weighted
        // and added, a plane of rows at once. (Noughts add nothing: the sums
        // are those taken leaving them out.)
        let r = (weights.len() / 2) as i32;
        let (lo, hi) = (lo.max(IVec3::ZERO), hi.min(self.dims));
        let dims = self.dims;
        let plane = (dims.x * dims.y).max(1) as usize;
        let mut buf_a = vec![0.0f32; self.v.len()];
        let mut buf_b = Vec::new();
        for axis in 0..3 {
            let span = |a: usize| {
                let (l, h) = if a <= axis {
                    (lo[a], hi[a])
                } else {
                    (lo[a] - r, hi[a] + r)
                };
                (l.max(0), h.min(dims[a]))
            };
            let ((x0, x1), (y0, y1), (z0, z1)) = (span(0), span(1), span(2));
            if x0 >= x1 || y0 >= y1 || z0 >= z1 {
                return Self {
                    dims,
                    v: vec![0.0f32; self.v.len()],
                };
            }
            if axis == 1 {
                buf_b.resize(self.v.len(), 0.0);
            } else if axis == 2 {
                buf_a.fill(0.0);
            }
            let (read, out): (&[f32], &mut [f32]) = match axis {
                0 => (&self.v, &mut buf_a),
                1 => (&buf_a, &mut buf_b),
                _ => (&buf_b, &mut buf_a),
            };
            let width = (x1 - x0) as usize;
            let (rx0, rx1) = ((x0 - r).max(0) as usize, (x1 + r).min(dims.x) as usize);
            let (ry, rz) = ((y0 - r)..(y1 + r), (z0 - r)..(z1 + r));
            let row_len = dims.x.max(1) as usize;
            let parallel = (z1 - z0) >= 16 && self.v.len() >= 16_384;
            let check_row = |(i, row): (usize, &[f32])| {
                let (y, z) = (i as i32 % dims.y, i as i32 / dims.y);
                let r = row
                    .get(rx0..rx1)
                    .filter(|_| ry.contains(&y) && rz.contains(&z));
                r.is_some_and(|r| r.iter().any(|v| *v != 0.0))
            };
            let held: Vec<bool> = if parallel {
                read.par_chunks(row_len)
                    .enumerate()
                    .map(check_row)
                    .collect()
            } else {
                read.chunks(row_len).enumerate().map(check_row).collect()
            };
            let holds = |y: i32, z: i32| {
                let inside = (0..dims.y).contains(&y) && (0..dims.z).contains(&z);
                inside
                    && held
                        .get((y + dims.y * z) as usize)
                        .copied()
                        .unwrap_or(false)
            };
            let row = |y: i32, z: i32| -> Option<&[f32]> {
                let at = (x0 + dims.x * (y + dims.y * z)) as usize;
                holds(y, z).then(|| read.get(at..at + width)).flatten()
            };
            let run_plane = |(z, out): (usize, &mut [f32])| {
                let z = z as i32;
                if z < z0 || z >= z1 {
                    return;
                }
                let mut sum = vec![0.0f32; width];
                for y in y0..y1 {
                    let any = match axis {
                        0 => holds(y, z),
                        1 => (-r..=r).any(|k| holds(y + k, z)),
                        _ => (-r..=r).any(|k| holds(y, z + k)),
                    };
                    if !any {
                        continue;
                    }
                    sum.fill(0.0);
                    for (k, w) in weights.iter().enumerate() {
                        let k = k as i32 - r;
                        match axis {
                            0 => {
                                let at = (dims.x * (y + dims.y * z)) as usize;
                                let first = (-(x0 + k)).max(0);
                                let last = (dims.x - x0 - k).clamp(0, width as i32);
                                if first < last {
                                    let from = at + (x0 + k + first) as usize;
                                    let (first, last) = (first as usize, last as usize);
                                    let src = read.get(from..from + (last - first));
                                    add(sum.get_mut(first..last).unwrap_or(&mut []), src, *w);
                                }
                            }
                            1 => add(&mut sum, row(y + k, z), *w),
                            _ => add(&mut sum, row(y, z + k), *w),
                        }
                    }
                    let at = (x0 + dims.x * y) as usize;
                    if let Some(o) = out.get_mut(at..at + width) {
                        o.copy_from_slice(&sum);
                    }
                }
            };
            if parallel {
                out.par_chunks_mut(plane).enumerate().for_each(run_plane);
            } else {
                out.chunks_mut(plane).enumerate().for_each(run_plane);
            }
        }
        Self { dims, v: buf_a }
    }
}

/// `row` weighted by `w` added to `sum` (none: past the grid, noughts).
fn add(sum: &mut [f32], row: Option<&[f32]>, w: f32) {
    let Some(row) = row else { return };
    for (s, v) in sum.iter_mut().zip(row) {
        *s += v * w;
    }
}

/// A cropped pass must read its halo, including across empty rows and
/// planes. Check against three uncropped passes, cropping only at the end.
#[test]
fn sparse_convolution_preserves_the_full_grid_inside_the_box() {
    for dims in [IVec3::new(3, 2, 1), IVec3::new(39, 27, 19)] {
        let mut grid = Grid::<f32>::new(dims);
        for (p, v) in boxed(IVec3::ZERO, dims).zip(&mut grid.v) {
            if (p.y + 3 * p.z) % 7 == 0 {
                *v = ((p.x + p.y) % 5 - 2) as f32;
            }
        }
        let taps = [0.125, 0.375, 0.5];
        let mut whole = grid.map(|v| v);
        for axis in [IVec3::X, IVec3::Y, IVec3::Z] {
            let mut next = Grid::<f32>::new(dims);
            for (at, out) in boxed(IVec3::ZERO, dims).zip(&mut next.v) {
                for (delta, w) in (-1..=1).zip(taps) {
                    *out += whole.get(at + axis * delta) * w;
                }
            }
            whole = next;
        }
        for (lo, hi) in [
            (IVec3::NEG_ONE, dims),
            (IVec3::new(1, 1, 0), dims - IVec3::X),
            (IVec3::Z, dims - IVec3::Z),
        ] {
            let crop = grid.convolved((lo, hi), &taps);
            for at in boxed(IVec3::ZERO, dims) {
                let inside = at.cmpge(lo).all() && at.cmplt(hi).all();
                let expected = if inside { whole.get(at) } else { 0. };
                assert_eq!(crop.get(at), expected, "{at} in {lo}..{hi}");
            }
        }
    }
}

/// How far past the matter in it the grids are made (voxels): past it
/// each is its default throughout, as a box's pass makes it. The average
/// and a thin part's distance reach `pad` at most, a body's curvature its
/// average's reach and its own (`pad`), and its least one past that.
fn margin(pad: i32) -> i32 {
    pad + 2
}

/// The box `dims` from `origin` (voxels) cropped to its bricks that hold
/// matter and the `margin` round them (`pad` the fields' margin): a small
/// body's is little more. Not below a bottomless object's `floor`: its
/// matter goes on down.
fn crop(
    object: &Object,
    (origin, dims): (IVec3, IVec3),
    (pad, floor): (i32, Option<i32>),
    exact: Option<(IVec3, IVec3)>,
) -> (IVec3, IVec3) {
    let b = IVec3::splat(BRICK);
    let mut held: Option<(IVec3, IVec3)> = None;
    for key in boxed(
        origin.div_euclid(b),
        (origin + dims - IVec3::ONE).div_euclid(b) + IVec3::ONE,
    ) {
        if object.has_brick(key) {
            let (lo, hi) = held.unwrap_or((key, key));
            held = Some((lo.min(key), hi.max(key)));
        }
    }
    let Some((lo, hi)) = held else {
        return (origin, dims);
    };
    // (To its voxels' own box, where that is less: a chip of a few voxels
    // passed over its brick and the margin round it.)
    let (mut lo, mut hi) = (lo * BRICK, (hi + IVec3::ONE) * BRICK);
    if let Some((vlo, vhi)) = exact {
        (lo, hi) = (lo.max(vlo), hi.min(vhi));
    }
    let m = IVec3::splat(margin(pad));
    let (mut a, z) = ((lo - m).max(origin), (hi + m).min(origin + dims));
    if floor.is_some() {
        a.z = origin.z;
    }
    (a, (z - a).max(IVec3::ZERO))
}

/// The occupancy of the box `dims` from `origin` (voxels); under `floor`,
/// each column's voxel there (a bottomless object's matter going on down).
fn occupancy(object: &Object, (origin, dims): (IVec3, IVec3), floor: Option<i32>) -> Grid<u8> {
    let mut occ = Grid::new(dims);
    let b = IVec3::splat(BRICK);
    for key in boxed(
        origin.div_euclid(b),
        (origin + dims - IVec3::ONE).div_euclid(b) + IVec3::ONE,
    ) {
        let Some(cells) = object.brick_cells(key) else {
            continue;
        };
        let base = key * BRICK - origin;
        // Row by row (x fastest, as its cells come): a row wholly in the
        // box by its first cell's place, else cell by cell.
        let mut cells = cells;
        for r in 0..BRICK * BRICK {
            let row = base + IVec3::new(0, r % BRICK, r / BRICK);
            let whole = occ
                .index(row)
                .filter(|_| occ.index(row + IVec3::X * (BRICK - 1)).is_some());
            for x in 0..BRICK {
                let Some(voxel) = cells.next() else { break };
                if voxel.is_none() {
                    continue;
                }
                let j = match whole {
                    Some(j) => Some(j + x as usize),
                    None => occ.index(row + IVec3::X * x),
                };
                if let Some(cell) = j.and_then(|j| occ.v.get_mut(j)) {
                    *cell = 1;
                }
            }
        }
    }
    let Some(floor) = floor.filter(|f| *f > origin.z) else {
        return occ;
    };
    for y in 0..dims.y {
        for x in 0..dims.x {
            let p = IVec3::new(origin.x + x, origin.y + y, floor);
            if object.get(p).is_none() {
                continue;
            }
            for z in 0..(floor - origin.z).min(dims.z) {
                if let Some(cell) = occ
                    .index(IVec3::new(x, y, z))
                    .and_then(|j| occ.v.get_mut(j))
                {
                    *cell = 1;
                }
            }
        }
    }
    occ
}

/// The fields of bricks `keys` (each once), made in passes over the
/// fewest voxels: those near one another in one pass over the box they
/// fill and the margin their fields read (`clusters`); each none if no
/// matter is within its reach, or nothing but matter. Thin parts are the
/// voxels the averaging loses: no voxel within one of them is inside by
/// it. In the bricks' order, z, then y, then x.
pub(super) fn build(
    object: &Object,
    keys: &[IVec3],
    kernel: &Kernel,
) -> Vec<(IVec3, Option<Field>)> {
    let r = bricks_met(kernel);
    let near = |key: IVec3| super::matter_near(object, key, r);
    // Each brick with no matter within reach has none; one laid in layers
    // round it (the ground's, mostly), its own (`layered`); the rest from
    // the boxes of them.
    let (mut out, mut rest) = (Vec::new(), Vec::new());
    for key in keys {
        if !near(*key) {
            out.push((*key, None));
            continue;
        }
        match layered(object, *key, kernel) {
            Some(made) => out.push((*key, made)),
            None => rest.push(*key),
        }
    }
    let boxes = clusters(&rest, pad(kernel));
    let made: Vec<_> = boxes
        .into_par_iter()
        .map(|(lo, hi, own)| {
            let own: Set<IVec3> = own.into_iter().collect();
            let wanted: Vec<(IVec3, bool)> = boxed(lo, hi + IVec3::ONE)
                .map(|k| (k, own.contains(&k)))
                .collect();
            let made = grids(object, (lo, hi), kernel, wanted);
            made.into_iter()
                .filter(|(k, _)| own.contains(k))
                .collect::<Vec<_>>()
        })
        .collect();
    out.extend(made.into_iter().flatten());
    out.sort_by_key(|(k, _)| (k.z, k.y, k.x));
    out
}

/// Bricks `keys` gathered into boxes (the least and the most brick, and
/// those of `keys` each is made for), so that the voxels passed over,
/// each box's and the `pad` round it, are few: two boxes are made one
/// while that passes over fewer. A brick alone at a 3.5-voxel average
/// passes over some 200 bricks' worth of voxels; made with all asked in
/// its 8³ block, it passed over every brick of their box, asked or not.
/// Filling half their box, one box; past `CLUSTERED` bricks, halved
/// across the box's longest side and each half gathered so, unless that
/// passes over more than their one box. (Past it always one box, two
/// shots' worth of a wall's bricks 30 bricks apart passed over the 3,900
/// bricks between them, 200 ms; a grenade's over 25,000, 1.3 s.)
pub(super) fn clusters(keys: &[IVec3], pad: i32) -> Vec<(IVec3, IVec3, Vec<IVec3>)> {
    let Some(first) = keys.first() else {
        return Vec::new();
    };
    let whole = keys
        .iter()
        .fold((*first, *first), |(a, b), k| (a.min(*k), b.max(*k)));
    let volume = |(lo, hi): (IVec3, IVec3)| {
        ((hi - lo + IVec3::ONE) * BRICK + IVec3::splat(2 * pad + 1))
            .as_i64vec3()
            .element_product()
    };
    let bricks = |(lo, hi): (IVec3, IVec3)| (hi - lo + IVec3::ONE).as_i64vec3().element_product();
    if 2 * keys.len() as i64 >= bricks(whole) {
        return vec![(whole.0, whole.1, keys.to_vec())];
    }
    if keys.len() > CLUSTERED {
        let size = whole.1 - whole.0;
        let axis = if size.x >= size.y.max(size.z) {
            IVec3::X
        } else if size.y >= size.z {
            IVec3::Y
        } else {
            IVec3::Z
        };
        let mut keys = keys.to_vec();
        keys.sort_by_key(|k| (k.dot(axis), k.z, k.y, k.x));
        let (low, high) = keys.split_at(keys.len() / 2);
        let halves: Vec<_> = [low, high]
            .into_iter()
            .flat_map(|half| clusters(half, pad))
            .collect();
        let split: i64 = halves.iter().map(|(lo, hi, _)| volume((*lo, *hi))).sum();
        return if split < volume(whole) {
            halves
        } else {
            vec![(whole.0, whole.1, keys)]
        };
    }
    let mut boxes: Vec<(IVec3, IVec3, Vec<IVec3>)> =
        keys.iter().map(|k| (*k, *k, vec![*k])).collect();
    loop {
        // The two whose one box saves the most.
        let mut best: Option<(i64, usize, usize)> = None;
        for (i, a) in boxes.iter().enumerate() {
            for (j, b) in boxes.iter().enumerate().skip(i + 1) {
                let both = (a.0.min(b.0), a.1.max(b.1));
                let saved = volume((a.0, a.1)) + volume((b.0, b.1)) - volume(both);
                if saved > 0 && best.is_none_or(|(s, ..)| saved > s) {
                    best = Some((saved, i, j));
                }
            }
        }
        let Some((_, i, j)) = best else { break };
        // (`j` past `i`: `i` stays where it is.)
        let b = boxes.remove(j);
        if let Some(a) = boxes.get_mut(i) {
            (a.0, a.1) = (a.0.min(b.0), a.1.max(b.1));
            a.2.extend(b.2);
        }
    }
    boxes
}

/// The most bricks gathered into boxes one by one (`clusters`).
const CLUSTERED: usize = 32;

/// The fields of the bricks from `lo` to `hi` (inclusive; z, then y, then
/// x) `wanted` says, made in one pass over the box they fill and the
/// margin their fields read (`build`); those not wanted none.
pub(super) fn grids(
    object: &Object,
    (lo, hi): (IVec3, IVec3),
    kernel: &Kernel,
    wanted: Vec<(IVec3, bool)>,
) -> Vec<(IVec3, Option<Field>)> {
    let pad = pad(kernel);
    // The kept voxels of every brick (each brick's and one more up each
    // axis), and the margin round them.
    let kept = (hi - lo + IVec3::ONE) * BRICK + IVec3::ONE;
    let whole = (lo * BRICK - IVec3::splat(pad), kept + IVec3::splat(2 * pad));
    let floor = kernel.floor(object);
    // (A moving body's own box is cheap to find: its bricks are few.)
    let exact = (!kernel.held).then(|| object.bounds()).flatten();
    let (origin, dims) = crop(object, whole, (pad, floor), exact);
    let occ = occupancy(object, (origin, dims), floor);
    // (A body's surface is put back true to size from the curvature of its
    // average round its kept voxels.)
    let need = IVec3::splat(if kernel.true_size {
        pad - kernel.reach()
    } else {
        0
    });
    // (The bricks' kept voxels' place in the grids.)
    let p = lo * BRICK - origin;
    let blur = occ
        .map(f32::from)
        .convolved((p - need, p + kept + need), &kernel.weights);
    // The surface's shift and the thin parts' distances read the grids only
    // so far round the kept voxels: each made over the grids cut to that,
    // not over the margin the average reads.
    let around = |m: IVec3| (p - m, kept + 2 * m);
    let shift = kernel
        .true_size
        .then(|| shifts(&blur.cut(around(need)), kernel, (need, kept)));
    let thin = IVec3::splat(THIN_CUT);
    let thin_at = thin_distances(
        &occ.cut(around(thin)),
        &blur.cut(around(thin)),
        kernel,
        (thin, kept),
    );
    let ex = IVec3::splat(EXACT_REACH.max(NOSE_REACH + EDGE_FACE) + 1);
    let exact = kernel
        .held
        .then(|| exact_distances(&occ.cut(around(ex)), (ex, kept)));
    // (Each brick's made at once.)
    let made = |(key, wanted): (IVec3, bool)| {
        // Its kept voxels' place in the grids.
        let at = (key - lo) * BRICK + p;
        if !wanted {
            return (key, None);
        }
        let mut field = Field::empty();
        let round = |v: f32| (v.clamp(0.0, 1.0) * FULL).round() as u16;
        blur.kept(at, &mut field.blur, (round, 0));
        if let Some(shift) = &shift {
            field.shift = vec![0.0; KEPT];
            shift.kept(at - p + need, &mut field.shift, (|v| v, 0.0));
            field.raw = vec![0; KEPT];
            occ.kept(at, &mut field.raw, (|v| v, 0));
        }
        if let Some(exact) = &exact {
            field.exact = vec![[0, 0, 0]; KEPT];
            exact.kept(at - p + ex, &mut field.exact, (|v| v, [EXACT_FAR, 0, 0]));
        }
        thin_at.kept(at - p + thin, &mut field.thin, (|v| v, FAR));
        field.has_thin = field.thin.iter().any(|t| *t != FAR);
        let bare = |c: IVec3, n: IVec3| occ.get(at + c + n) == 0;
        (key, finish(object, key, kernel, field, bare))
    };
    let out: Vec<(IVec3, Option<Field>)> = wanted.into_par_iter().map(made).collect();
    out
}

/// How far round the kept voxels the thin parts' distances read the grids
/// (voxels): a thin voxel's distance reaches `THIN_REACH`; whether a voxel
/// there is thin asks, of a body, whether the average is inside a voxel
/// round it, and of the still matter, its run of matter, which past
/// `STILL_THIN` need not be counted to its end.
const THIN_CUT: i32 = 2 * THIN_REACH + 2;
const _: () = assert!(THIN_CUT > THIN_REACH + STILL_THIN as i32);

/// A brick's field finished: none if it has no surface within reach (no
/// thin part, and its average nought or one throughout: nothing near, or
/// nothing but matter); else its bounds, and its voxels' faces that are
/// `bare` (its cell, the face's outward axis).
fn finish(
    object: &Object,
    key: IVec3,
    kernel: &Kernel,
    mut field: Field,
    bare: impl Fn(IVec3, IVec3) -> bool,
) -> Option<Field> {
    let first = field.blur.first().copied().unwrap_or(0);
    if !field.has_thin
        && (first == 0 || first == u16::MAX)
        && field.blur.iter().all(|b| *b == first)
    {
        return None;
    }
    (field.fine, field.most_shift) = Fine::bounds(&field, kernel);
    if let Some(cells) = object.brick_cells(key) {
        for (i, voxel) in cells.enumerate() {
            if voxel.is_none() {
                continue;
            }
            let i = i as i32;
            let c = IVec3::new(i % BRICK, (i / BRICK) % BRICK, i / (BRICK * BRICK));
            for n in FACES {
                if bare(c, n) {
                    field.faces.push((c, n));
                }
            }
        }
    }
    Some(field)
}

/// Brick `key`'s field if the still matter round it as far as its field
/// reads is laid in layers: each level of bricks there matter throughout
/// or none (the ground, inside its edges); none otherwise, or for a moving
/// body's (its surface put back true to size by its curvature). Its average
/// is then the same across each level, its value at a height the one the
/// box's three passes make (`Grid::convolved`, summed in the same order:
/// across, along, up), no part of it thin (a level is a brick deep), flat
/// (put back by nothing: the box's pass reads a curvature of up to 0.03
/// of a voxel where the average levels off, so a layered brick's surface
/// and a box-built neighbour's may differ by that much), and a held
/// field's distance to its voxels' own faces is the height to the nearest
/// level of the other kind. The same field the box's pass makes, without
/// the box.
pub(super) fn layered(object: &Object, key: IVec3, kernel: &Kernel) -> Option<Option<Field>> {
    if kernel.true_size && !kernel.held {
        return None;
    }
    let r = bricks_read(kernel);
    // (A bottomless object's levels under its lowest are its lowest.)
    let lowest = kernel
        .floor(object)
        .map_or(i32::MIN, |f| f.div_euclid(BRICK));
    let mut levels = Vec::with_capacity((2 * r + 1) as usize);
    for dz in -r..=r {
        let z = (key.z + dz).max(lowest);
        let filled = object.brick_filled(IVec3::new(key.x, key.y, z));
        for dy in -r..=r {
            for dx in -r..=r {
                let k = IVec3::new(key.x + dx, key.y + dy, z);
                let same = if filled {
                    object.brick_filled(k)
                } else {
                    !object.has_brick(k)
                };
                if !same {
                    return None;
                }
            }
        }
        levels.push(filled);
    }
    let w = &kernel.weights;
    let reach = kernel.reach();
    // Across a level of matter, then along it: each a pass over ones.
    let across = w.iter().fold(0.0f32, |acc, w| acc + 1.0 * w);
    let along = w.iter().fold(0.0f32, |acc, w| acc + across * w);
    let base = key.z * BRICK;
    let level = |z: i32| {
        let l = (z - base).div_euclid(BRICK) + r;
        usize::try_from(l)
            .ok()
            .and_then(|l| levels.get(l))
            .copied()
            .unwrap_or(false)
    };
    let up: Vec<u16> = (0..SIDE)
        .map(|kz| {
            let z = base + kz;
            let v = (0..w.len()).fold(0.0f32, |acc, k| {
                let below = z - reach + k as i32;
                let value = if level(below) { along } else { 0.0 };
                acc + value * w.get(k).copied().unwrap_or(0.0)
            });
            (v.clamp(0.0, 1.0) * FULL).round() as u16
        })
        .collect();
    let mut field = Field::empty();
    for (i, b) in field.blur.iter_mut().enumerate() {
        *b = up.get(i / (SIDE * SIDE) as usize).copied().unwrap_or(0);
    }
    let at = |i: usize| base + i as i32 / (SIDE * SIDE);
    if kernel.true_size {
        field.shift = vec![0.0; KEPT];
        field.raw = (0..KEPT).map(|i| u8::from(level(at(i)))).collect();
    }
    if kernel.held {
        // Each voxel's middle to the nearest voxel of the other kind, up or
        // down, within `EXACT_REACH`.
        let exact = |z: i32| {
            let inside = level(z);
            let d = (1..=EXACT_REACH)
                .find(|k| level(z + k) != inside || level(z - k) != inside)
                .map_or(EXACT_FAR, |k| ((k as f32 - 0.5) * SIXTEENTHS) as i8);
            [if inside { -d } else { d }, 0, 0]
        };
        field.exact = (0..KEPT).map(|i| exact(at(i))).collect();
    }
    // (Within a level, every neighbour across is matter as it is.)
    let bare = |c: IVec3, n: IVec3| !level(base + c.z + n.z);
    Some(finish(object, key, kernel, field, bare))
}

/// Each kept voxel's distance to the nearest thin voxel within reach (in
/// sixteenths; `FAR` beyond), and each thin kept voxel's depth (less than
/// nought), for the kept voxels from `p` of size `kept` in `occ`'s grid
/// (`blur` its average).
fn thin_distances(
    occ: &Grid<u8>,
    blur: &Grid<f32>,
    kernel: &Kernel,
    (p, kept): (IVec3, IVec3),
) -> Grid<i8> {
    let k3 = IVec3::splat(THIN_REACH);
    // A body's (true to size) thin voxels: lost by the averaging, none near
    // inside by it (its curved surface's single voxels are not thin). The
    // still matter's and a static body's: no thicker than `STILL_THIN`
    // along some axis, matter neither side (a sheet stays a sheet where it
    // meets the ground; a step's nose, matter behind and under it, is
    // smoothed). (What else a static body's averaging loses, its faces
    // hold: `Shape::held`.)
    let by_cover = kernel.true_size && !kernel.held;
    let covered = by_cover.then(|| {
        let inside = blur.map(|b| u8::from(b >= 0.5));
        inside.folded((p - k3, p + kept + k3), 1, u8::max)
    });
    let thinnest = (!by_cover).then(|| {
        let near = (p - k3, p + kept + k3);
        let (x, (y, z)) = rayon::join(
            || runs(occ, 0, near),
            || rayon::join(|| runs(occ, 1, near), || runs(occ, 2, near)),
        );
        let v =
            x.v.iter()
                .zip(&y.v)
                .zip(&z.v)
                .map(|((x, y), z)| *x.min(y).min(z))
                .collect();
        Grid { dims: occ.dims, v }
    });
    let thin = |t: IVec3| {
        occ.get(t) == 1
            && match (&covered, &thinnest) {
                (Some(c), _) => c.get(t) == 0,
                (_, Some(r)) => r.get(t) <= STILL_THIN,
                _ => false,
            }
    };
    // Each kept voxel's distance to the nearest thin voxel within reach
    // (and then each thin kept voxel's depth): its square the least over a
    // cube `THIN_REACH` round, taken along one axis at a time, the cube
    // holding the ball (a square within its reach's is the ball's least).
    let (keep_lo, keep_hi) = (p, p + kept);
    let dims = occ.dims;
    let clip = |(lo, hi): (IVec3, IVec3)| (lo.max(IVec3::ZERO), hi.min(dims));
    let near = clip((keep_lo - k3, keep_hi + k3));
    let keep = clip((keep_lo, keep_hi));
    let plane = (dims.x * dims.y).max(1) as usize;
    let any_thin = std::sync::atomic::AtomicBool::new(false);
    let mut squared = vec![u8::MAX; occ.v.len()];
    each_cell(dims, near, &mut squared, |c, _| {
        if thin(c) {
            any_thin.store(true, std::sync::atomic::Ordering::Relaxed);
            0
        } else {
            u8::MAX
        }
    });
    if !any_thin.load(std::sync::atomic::Ordering::Relaxed) {
        return Grid {
            dims,
            v: vec![FAR; occ.v.len()],
        };
    }
    // Along x, then y, then z, a row at a time: the cells the next axes
    // still read (all of `near` across them), from those of the last.
    for axis in 0..3 {
        let read = squared.clone();
        let span = |a: usize| {
            if a <= axis {
                (keep.0[a], keep.1[a])
            } else {
                (near.0[a], near.1[a])
            }
        };
        let ((x0, x1), (y0, y1), (z0, z1)) = (span(0), span(1), span(2));
        let (lo, hi) = (near.0[axis], near.1[axis]);
        let width = (x1 - x0).max(0) as usize;
        // Row `y` of plane `z`, its cells `x0 + d + first` to (not) `x0 + d
        // + last`.
        let row = |y: i32, z: i32, d: i32, (first, last): (usize, usize)| {
            let at = (x0 + d + dims.x * (y + dims.y * z)) as usize;
            read.get(at + first..at + last)
        };
        squared
            .par_chunks_mut(plane)
            .enumerate()
            .for_each(|(z, out)| {
                let z = z as i32;
                if z < z0 || z >= z1 {
                    return;
                }
                for y in y0..y1 {
                    let at = (x0 + dims.x * y) as usize;
                    let Some(o) = out.get_mut(at..at + width) else {
                        continue;
                    };
                    o.fill(u8::MAX);
                    for d in -THIN_REACH..=THIN_REACH {
                        let step = (d * d) as u8;
                        let mut least = |from: Option<&[u8]>, (first, last): (usize, usize)| {
                            let (Some(from), Some(o)) = (from, o.get_mut(first..last)) else {
                                return;
                            };
                            for (o, s) in o.iter_mut().zip(from) {
                                *o = (*o).min(s.saturating_add(step));
                            }
                        };
                        let all = (0, width);
                        match axis {
                            // (Along the row, those within `near`.)
                            0 => {
                                let first = (lo - x0 - d).clamp(0, width as i32) as usize;
                                let last = (hi - x0 - d).clamp(0, width as i32) as usize;
                                if first < last {
                                    least(row(y, z, d, (first, last)), (first, last));
                                }
                            }
                            1 if (lo..hi).contains(&(y + d)) => least(row(y + d, z, 0, all), all),
                            2 if (lo..hi).contains(&(z + d)) => least(row(y, z + d, 0, all), all),
                            _ => {}
                        }
                    }
                }
            });
    }
    let reach = THIN_REACH * THIN_REACH;
    let sixteenths: Vec<i8> = (0..=reach)
        .map(|s| ((s as f32).sqrt() * SIXTEENTHS).round() as i8)
        .collect();
    let mut thin_at = Grid::<i8>::new(dims);
    thin_at.v.fill(FAR);
    each_cell(dims, keep, &mut thin_at.v, |c, i| {
        if thin(c) {
            return -depth(occ, c);
        }
        let s = squared.get(i).copied().unwrap_or(u8::MAX);
        sixteenths.get(usize::from(s)).copied().unwrap_or(FAR)
    });
    thin_at
}

/// How many voxels a face runs on from an edge, at least, for the edge to
/// be one of the shape's (held where its voxels are); short of it on
/// either face, the edge is a staircase's nose (a riser a voxel or two
/// high) or a voxel ball's step, which the averaging rounds into the
/// slope or the ball it samples (`noses`).
const EDGE_FACE: i32 = 3;
/// How far from a nose (voxels, along the axes summed) the averaging may
/// lie inside the voxels, less and less: a tread up to 8 voxels long is
/// sliced from its nose to its middle.
const NOSE_REACH: i32 = 4;

/// The voxels of `occ` from `lo` to (not) `hi` on a nose of `target`
/// (`1` for solid matter, `0` for empty inner corners): marked `u8::MAX`
/// where a cell equals `target`, has two orthogonal faces bare (not
/// `target`), and at least one such pair has a face shorter than
/// `EDGE_FACE`. Returns the grid and whether any nose was found.
fn noses_marked(occ: &Grid<u8>, target: u8, (lo, hi): (IVec3, IVec3)) -> (Vec<u8>, bool) {
    let dims = occ.dims;
    let (lo, hi) = (lo.max(IVec3::ZERO), hi.min(dims));
    let plane = (dims.x * dims.y).max(1) as usize;
    let (sx, sy, sz) = (1isize, dims.x as isize, plane as isize);
    let strides = [sx, -sx, sy, -sy, sz, -sz];
    let v = &occ.v;
    let is_target_slow = |c: IVec3| {
        occ.index(c)
            .and_then(|i| v.get(i))
            .is_some_and(|&x| x == target)
    };
    let any = std::sync::atomic::AtomicBool::new(false);
    let mut out = vec![0u8; v.len()];
    let run_plane = |(z, cells): (usize, &mut [u8])| {
        let zi = z as i32;
        if zi < lo.z || zi >= hi.z {
            return;
        }
        let z_safe = zi >= EDGE_FACE && zi + EDGE_FACE < dims.z;
        let z_base = z * plane;
        for y in lo.y..hi.y {
            let y_safe = z_safe && y >= EDGE_FACE && y + EDGE_FACE < dims.y;
            let y_off = (dims.x * y) as usize;
            for x in lo.x..hi.x {
                let at = x as usize + y_off;
                let idx = z_base + at;
                if v.get(idx).copied().unwrap_or(2) != target {
                    continue;
                }
                let fast = y_safe && x >= EDGE_FACE && x + EDGE_FACE < dims.x;
                let is_nose = if fast {
                    let i0 = idx as isize;
                    let mut open = [false; 6];
                    let mut count = 0u32;
                    for (fi, &st) in strides.iter().enumerate() {
                        if v.get((i0 + st) as usize).copied().unwrap_or(2) != target {
                            if let Some(o) = open.get_mut(fi) {
                                *o = true;
                            }
                            count += 1;
                        }
                    }
                    if count < 2 {
                        false
                    } else {
                        let mut found = false;
                        // Orthogonal pairs: axis_a != axis_b where axis = fi / 2.
                        'outer: for (a, &sa) in strides.iter().enumerate() {
                            if !open.get(a).copied().unwrap_or(false) {
                                continue;
                            }
                            for (b, &sb) in strides.iter().enumerate().skip(a + 1) {
                                if !open.get(b).copied().unwrap_or(false) || (a / 2) == (b / 2) {
                                    continue;
                                }
                                // Check face(c, a, -b) and face(c, b, -a) for k = 1..EDGE_FACE
                                // (k = 0 is guaranteed by c==target and open[a], open[b]).
                                let mut ok = true;
                                for k in 1..EDGE_FACE as isize {
                                    let p1 = i0 - sb * k;
                                    let p2 = i0 - sa * k;
                                    if v.get(p1 as usize).copied().unwrap_or(2) != target
                                        || v.get((p1 + sa) as usize).copied().unwrap_or(2) == target
                                        || v.get(p2 as usize).copied().unwrap_or(2) != target
                                        || v.get((p2 + sb) as usize).copied().unwrap_or(2) == target
                                    {
                                        ok = false;
                                        break;
                                    }
                                }
                                if !ok {
                                    found = true;
                                    break 'outer;
                                }
                            }
                        }
                        found
                    }
                } else {
                    let c = IVec3::new(x, y, zi);
                    let open = FACES.map(|n| !is_target_slow(c + n));
                    if open.iter().filter(|o| **o).count() < 2 {
                        false
                    } else {
                        let bare = |p: IVec3, n: IVec3| is_target_slow(p) && !is_target_slow(p + n);
                        let face = |p: IVec3, n: IVec3, along: IVec3| {
                            (1..EDGE_FACE).all(|k| bare(p + along * k, n))
                        };
                        FACES.iter().zip(open).filter(|(_, o)| *o).any(|(a, _)| {
                            FACES
                                .iter()
                                .zip(open)
                                .filter(|(b, o)| *o && a.dot(**b) == 0)
                                .any(|(b, _)| !(face(c, *a, -*b) && face(c, *b, -*a)))
                        })
                    }
                };
                if is_nose {
                    if let Some(cell) = cells.get_mut(at) {
                        *cell = u8::MAX;
                    }
                    any.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
    };
    if (hi.z - lo.z) >= 16 && out.len() >= 16_384 {
        out.par_chunks_mut(plane).enumerate().for_each(run_plane);
    } else {
        out.chunks_mut(plane).enumerate().for_each(run_plane);
    }
    (out, any.load(std::sync::atomic::Ordering::Relaxed))
}

/// In-place 3-axis L1 distance propagation with decay `step` per voxel
/// (exact when `step * (reach + 1) >= u8::MAX`, here `51 * 5 == 255`).
fn propagate_l1(dims: IVec3, (lo, hi): (IVec3, IVec3), r: i32, step: u8, v: &mut [u8]) {
    let (lo, hi) = (lo.max(IVec3::ZERO), hi.min(dims));
    let plane = (dims.x * dims.y).max(1) as usize;
    let span = |a: usize, done: usize| {
        let (l, h) = if a <= done {
            (lo[a], hi[a])
        } else {
            (lo[a] - r, hi[a] + r)
        };
        (l.max(0), h.min(dims[a]))
    };
    let parallel = (hi.z - lo.z) >= 16 && v.len() >= 16_384;
    // Axis 0 (X): sweep over full active x range [x0_in, x1_in) so marks at
    // (lo.x - r..hi.x + r) propagate into [lo.x, hi.x).
    let (x0_in, x1_in) = ((lo.x - r).max(0) as usize, (hi.x + r).min(dims.x) as usize);
    let (y0, y1) = span(1, 0);
    let (z0, z1) = span(2, 0);
    if x0_in < x1_in && y0 < y1 && z0 < z1 {
        let run_x = |(z, p_slice): (usize, &mut [u8])| {
            let zi = z as i32;
            if zi < z0 || zi >= z1 {
                return;
            }
            for y in y0..y1 {
                let base = (dims.x * y) as usize;
                let Some(row) = p_slice.get_mut(base + x0_in..base + x1_in) else {
                    continue;
                };
                if row.iter().all(|&b| b == 0) {
                    continue;
                }
                for i in 1..row.len() {
                    let prev = row.get(i - 1).copied().unwrap_or(0).saturating_sub(step);
                    if let Some(cur) = row.get_mut(i)
                        && prev > *cur
                    {
                        *cur = prev;
                    }
                }
                for i in (0..row.len().saturating_sub(1)).rev() {
                    let next = row.get(i + 1).copied().unwrap_or(0).saturating_sub(step);
                    if let Some(cur) = row.get_mut(i)
                        && next > *cur
                    {
                        *cur = next;
                    }
                }
            }
        };
        if parallel {
            v.par_chunks_mut(plane).enumerate().for_each(run_x);
        } else {
            v.chunks_mut(plane).enumerate().for_each(run_x);
        }
    }
    // Axis 1 (Y): forward/backward row sweep in each plane.
    let (x0, x1) = (lo.x as usize, hi.x as usize);
    let (y0_in, y1_in) = ((lo.y - r).max(0), (hi.y + r).min(dims.y));
    let (z0, z1) = span(2, 1);
    if x0 < x1 && y0_in < y1_in && z0 < z1 {
        let width = x1 - x0;
        let stride = dims.x as usize;
        let run_y = |(z, p_slice): (usize, &mut [u8])| {
            let zi = z as i32;
            if zi < z0 || zi >= z1 {
                return;
            }
            for y in (y0_in + 1)..y1_in {
                let prev_off = (y - 1) as usize * stride + x0;
                let cur_off = y as usize * stride + x0;
                let (head, tail) = p_slice.split_at_mut(cur_off);
                if let (Some(prev), Some(cur)) =
                    (head.get(prev_off..prev_off + width), tail.get_mut(0..width))
                {
                    for (c, &p) in cur.iter_mut().zip(prev) {
                        *c = (*c).max(p.saturating_sub(step));
                    }
                }
            }
            for y in (y0_in..(y1_in - 1)).rev() {
                let cur_off = y as usize * stride + x0;
                let next_off = (y + 1) as usize * stride + x0;
                let (head, tail) = p_slice.split_at_mut(next_off);
                if let (Some(cur), Some(next)) =
                    (head.get_mut(cur_off..cur_off + width), tail.get(0..width))
                {
                    for (c, &n) in cur.iter_mut().zip(next) {
                        *c = (*c).max(n.saturating_sub(step));
                    }
                }
            }
        };
        if parallel {
            v.par_chunks_mut(plane).enumerate().for_each(run_y);
        } else {
            v.chunks_mut(plane).enumerate().for_each(run_y);
        }
    }
    // Axis 2 (Z): forward/backward plane sweep over [lo.y, hi.y) x [lo.x, hi.x).
    let (y0, y1) = (lo.y, hi.y);
    let (z0_in, z1_in) = ((lo.z - r).max(0), (hi.z + r).min(dims.z));
    if x0 < x1 && y0 < y1 && z0_in < z1_in {
        let width = x1 - x0;
        let stride = dims.x as usize;
        for z in (z0_in + 1)..z1_in {
            let (head, tail) = v.split_at_mut(z as usize * plane);
            let prev_plane_off = (z - 1) as usize * plane;
            for y in y0..y1 {
                let row_off = y as usize * stride + x0;
                if let (Some(prev), Some(cur)) = (
                    head.get(prev_plane_off + row_off..prev_plane_off + row_off + width),
                    tail.get_mut(row_off..row_off + width),
                ) {
                    for (c, &p) in cur.iter_mut().zip(prev) {
                        *c = (*c).max(p.saturating_sub(step));
                    }
                }
            }
        }
        for z in (z0_in..(z1_in - 1)).rev() {
            let (head, tail) = v.split_at_mut((z + 1) as usize * plane);
            let cur_plane_off = z as usize * plane;
            for y in y0..y1 {
                let row_off = y as usize * stride + x0;
                if let (Some(cur), Some(next)) = (
                    head.get_mut(cur_plane_off + row_off..cur_plane_off + row_off + width),
                    tail.get(row_off..row_off + width),
                ) {
                    for (c, &n) in cur.iter_mut().zip(next) {
                        *c = (*c).max(n.saturating_sub(step));
                    }
                }
            }
        }
    }
}

/// Plane-parallel, row-vectorized 3-axis squared-gap nearness for `EXACT_REACH` (r = 3).
fn exact_nearness(occ: &Grid<u8>, kind: u8, (lo, hi): (IVec3, IVec3)) -> Vec<u8> {
    const GAPS: [u8; 4] = [0, 1, 9, 25];
    let r = EXACT_REACH;
    let dims = occ.dims;
    let (lo, hi) = (lo.max(IVec3::ZERO), hi.min(dims));
    let len = occ.v.len();
    let plane = (dims.x * dims.y).max(1) as usize;
    let mut src: Vec<u8> = occ
        .v
        .iter()
        .map(|&v| if v == kind { u8::MAX } else { 0 })
        .collect();
    let mut dst = vec![0u8; len];
    for axis in 0..3 {
        let span = |a: usize| {
            let (l, h) = if a <= axis {
                (lo[a], hi[a])
            } else {
                (lo[a] - r, hi[a] + r)
            };
            (l.max(0), h.min(dims[a]))
        };
        let ((x0, x1), (y0, y1), (z0, z1)) = (span(0), span(1), span(2));
        let width = (x1 - x0).max(0) as usize;
        if width == 0 || y0 >= y1 || z0 >= z1 {
            continue;
        }
        let read: &[u8] = &src;
        let parallel = (z1 - z0) >= 16 && len >= 16_384;
        let run_plane = |(z, out_plane): (usize, &mut [u8])| {
            let zi = z as i32;
            if zi < z0 || zi >= z1 {
                return;
            }
            for y in y0..y1 {
                let row_off = (x0 + dims.x * y) as usize;
                let Some(out_row) = out_plane.get_mut(row_off..row_off + width) else {
                    continue;
                };
                out_row.fill(0);
                match axis {
                    0 => {
                        let src_row_base = (dims.x * (y + dims.y * zi)) as usize;
                        let rx0 = (x0 - r).max(0) as usize;
                        let rx1 = (x1 + r).min(dims.x) as usize;
                        if read
                            .get(src_row_base + rx0..src_row_base + rx1)
                            .is_none_or(|s| s.iter().all(|&b| b == 0))
                        {
                            continue;
                        }
                        for k in -r..=r {
                            let gap = GAPS.get(k.unsigned_abs() as usize).copied().unwrap_or(0);
                            let first = (-(x0 + k)).max(0) as usize;
                            let last = (dims.x - x0 - k).clamp(0, width as i32) as usize;
                            if first < last {
                                let from = src_row_base + (x0 + k + first as i32) as usize;
                                if let (Some(s), Some(o)) = (
                                    read.get(from..from + (last - first)),
                                    out_row.get_mut(first..last),
                                ) {
                                    for (o, &v) in o.iter_mut().zip(s) {
                                        *o = (*o).max(v.saturating_sub(gap));
                                    }
                                }
                            }
                        }
                    }
                    1 => {
                        for k in -r..=r {
                            let yy = y + k;
                            if yy < 0 || yy >= dims.y {
                                continue;
                            }
                            let gap = GAPS.get(k.unsigned_abs() as usize).copied().unwrap_or(0);
                            let at = (x0 + dims.x * (yy + dims.y * zi)) as usize;
                            if let Some(s) = read.get(at..at + width) {
                                for (o, &v) in out_row.iter_mut().zip(s) {
                                    *o = (*o).max(v.saturating_sub(gap));
                                }
                            }
                        }
                    }
                    _ => {
                        for k in -r..=r {
                            let zz = zi + k;
                            if zz < 0 || zz >= dims.z {
                                continue;
                            }
                            let gap = GAPS.get(k.unsigned_abs() as usize).copied().unwrap_or(0);
                            let at = (x0 + dims.x * (y + dims.y * zz)) as usize;
                            if let Some(s) = read.get(at..at + width) {
                                for (o, &v) in out_row.iter_mut().zip(s) {
                                    *o = (*o).max(v.saturating_sub(gap));
                                }
                            }
                        }
                    }
                }
            }
        };
        if parallel {
            dst.par_chunks_mut(plane).enumerate().for_each(run_plane);
        } else {
            dst.chunks_mut(plane).enumerate().for_each(run_plane);
        }
        std::mem::swap(&mut src, &mut dst);
    }
    src
}

/// Each kept voxel's signed distance to the voxels' own faces, for the
/// kept voxels from `p` of size `kept` in `occ`'s grid, and its slack
/// out and in: `HELD` at a nose (of the matter, and of what is empty: a
/// staircase's inner corner), less and less to none `NOSE_REACH` and a
/// voxel from it (`Field::exact`). The distance from its middle
/// to the nearest voxel of the other kind's cube, within `EXACT_REACH` of
/// it along each axis. Its square the least over that cube, of the
/// squares of the gaps along each axis summed, taken along one axis at a
/// time (each gap a voxel less than the steps between the middles,
/// halved: kept doubled, as whole numbers).
fn exact_distances(occ: &Grid<u8>, (p, kept): (IVec3, IVec3)) -> Grid<[i8; 3]> {
    let region = (p, p + kept);
    let n = IVec3::splat(NOSE_REACH);
    let step = (u8::MAX as i32 / (NOSE_REACH + 1)) as u8;
    let near_noses = |target: u8| {
        let (mut marks, any) = noses_marked(occ, target, (p - n, p + kept + n));
        if any {
            propagate_l1(occ.dims, region, NOSE_REACH, step, &mut marks);
        }
        marks
    };
    let ((to_matter, to_empty), (nose, inner)) = rayon::join(
        || {
            rayon::join(
                || exact_nearness(occ, 1, region),
                || exact_nearness(occ, 0, region),
            )
        },
        || rayon::join(|| near_noses(1), || near_noses(0)),
    );
    let mut out = Grid::<[i8; 3]>::new(occ.dims);
    each_cell(occ.dims, region, &mut out.v, |_, i| {
        let inside = occ.v.get(i).copied().unwrap_or(0) == 1;
        let near = if inside { &to_empty } else { &to_matter };
        let v = near.get(i).copied().unwrap_or(0);
        let d = if v == 0 {
            EXACT_FAR
        } else {
            let d = f32::from(u8::MAX - v).sqrt() * 0.5 * SIXTEENTHS;
            (d.round() as i8).min(EXACT_FAR)
        };
        let held = |near: &[u8]| {
            let nv = near.get(i).copied().unwrap_or(0);
            if nv == 0 {
                0
            } else {
                (HELD * SIXTEENTHS * f32::from(nv) / f32::from(u8::MAX)).round() as i8
            }
        };
        [if inside { -d } else { d }, held(&nose), held(&inner)]
    });
    out
}

/// How far the averaged surface lies inside the true one at each voxel of
/// the box from `at` of size `kept` (voxels): σ² times its mean curvature,
/// the curvature taken from the field's normals' divergence and averaged
/// by the kernel, weighted by the field's slope (only near the surface
/// does it say anything).
fn shifts(phi: &Grid<f32>, kernel: &Kernel, (at, kept): (IVec3, IVec3)) -> Grid<f32> {
    let dims = phi.dims;
    let reach = IVec3::splat((kernel.curving.len() as i32 - 1) / 2);
    let least = IVec3::splat(LEAST_REACH);
    // The region whose curvature the kept voxels' average reads.
    let (lo, hi) = (at - reach - least, at + kept + reach + least);
    // (Each cell's neighbours by their strides along the axes.)
    let (sx, sy, sz) = (1, dims.x as usize, (dims.x * dims.y) as usize);
    let phi_at = |i: usize| phi.v.get(i).copied().unwrap_or(0.0);
    let gradient = |i: usize| {
        let d = |s: usize| phi_at(i + s) - phi_at(i.wrapping_sub(s));
        Vec3::new(d(sx), d(sy), d(sz)) * 0.5
    };
    let sloped = (lo - IVec3::ONE, hi + IVec3::ONE);
    let mut grad_len = vec![(Vec3::ZERO, 0.0f32); phi.v.len()];
    each_in(dims, sloped, &mut grad_len, |i| {
        let g = gradient(i);
        let len = g.length();
        let n = if len > 0.0 { -g / len } else { Vec3::ZERO };
        (n, len)
    });
    let mut slope = Grid::<f32>::new(dims);
    let mut weighted = Grid::<f32>::new(dims);
    each_in(dims, sloped, &mut slope.v, |i| {
        grad_len.get(i).map_or(0.0, |g| g.1)
    });
    each_in(dims, (lo, hi), &mut weighted.v, |i| {
        let nn = |j: usize| grad_len.get(j).map_or(Vec3::ZERO, |g| g.0);
        let div = (nn(i + sx).x - nn(i.wrapping_sub(sx)).x)
            + (nn(i + sy).y - nn(i.wrapping_sub(sy)).y)
            + (nn(i + sz).z - nn(i.wrapping_sub(sz)).z);
        let w = grad_len.get(i).map_or(0.0, |g| g.1);
        // The mean curvature, half the divergence (of differences two
        // voxels apart).
        0.25 * div * w
    });
    let k = &kernel.curving;
    let near = (at - least, at + kept + least);
    let (curved, weight) = rayon::join(|| weighted.convolved(near, k), || slope.convolved(near, k));
    // The least curvature near each voxel (where the field has slope): a
    // sphere's is its curvature throughout, a box's face's near its edge
    // the face's, nought, so the edge does not lift it.
    let sigma2 = kernel.spread * kernel.spread;
    let shift = Grid {
        dims,
        v: curved
            .v
            .par_iter()
            .zip(&weight.v)
            .map(|(c, w)| {
                if *w > SURFACE_SLOPE {
                    sigma2 * c / w
                } else {
                    f32::INFINITY
                }
            })
            .collect(),
    };
    let least = shift.folded((at, at + kept), LEAST_REACH, f32::min);
    least.map(|s| {
        if s.is_finite() {
            s.clamp(-MOST_SHIFT, MOST_SHIFT)
        } else {
            0.0
        }
    })
}

/// Each cell `i` of the box from `lo` to (not) `hi` (within the grid) of a
/// grid `dims` in `out` given `f(i)`, the rest left as it was: a plane of
/// them at a time, the planes at once.
fn each_in<T: Send>(
    dims: IVec3,
    region: (IVec3, IVec3),
    out: &mut [T],
    f: impl Fn(usize) -> T + Sync,
) {
    each_cell(dims, region, out, |_, i| f(i));
}

/// As `each_in`, `f` given each cell's place in the grid too.
fn each_cell<T: Send>(
    dims: IVec3,
    (lo, hi): (IVec3, IVec3),
    out: &mut [T],
    f: impl Fn(IVec3, usize) -> T + Sync,
) {
    let (lo, hi) = (lo.max(IVec3::ZERO), hi.min(dims));
    let plane = (dims.x * dims.y).max(1) as usize;
    let run = |(z, cells): (usize, &mut [T])| {
        if (z as i32) < lo.z || (z as i32) >= hi.z {
            return;
        }
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let at = (x + dims.x * y) as usize;
                if let Some(c) = cells.get_mut(at) {
                    *c = f(IVec3::new(x, y, z as i32), at + z * plane);
                }
            }
        }
    };
    if (hi.z - lo.z) >= 16 && out.len() >= 16_384 {
        out.par_chunks_mut(plane).enumerate().for_each(run);
    } else {
        out.chunks_mut(plane).enumerate().for_each(run);
    }
}

/// The field's slope (per voxel) above which it is near a surface.
const SURFACE_SLOPE: f32 = 0.05;

/// The thickest the still matter's thin parts are (voxels): its averaging
/// loses a sheet up to about 4.7 voxels thick.
const STILL_THIN: u8 = 4;

/// Each voxel's run of matter along `axis`: how many in a row it is one of
/// (none: nought), on the lines through the box from `lo` to (not) `hi`.
fn runs(occ: &Grid<u8>, axis: usize, (lo, hi): (IVec3, IVec3)) -> Grid<u8> {
    let mut out = Grid::new(occ.dims);
    let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
    let n = occ.dims[axis].max(0) as usize;
    let stride = match axis {
        0 => 1,
        1 => occ.dims.x as usize,
        _ => (occ.dims.x * occ.dims.y) as usize,
    };
    for u in lo[b]..hi[b] {
        for v in lo[c]..hi[c] {
            let mut p = IVec3::ZERO;
            (p[b], p[c]) = (u, v);
            // (The line's cells by its stride from its first.)
            let Some(first) = occ.index(p) else { continue };
            let at = |t: usize| first + t * stride;
            let mut a = 0;
            while a < n {
                let start = a;
                while a < n && occ.v.get(at(a)) == Some(&1) {
                    a += 1;
                }
                let length = u8::try_from(a - start).unwrap_or(u8::MAX);
                for t in start..a {
                    if let Some(o) = out.v.get_mut(at(t)) {
                        *o = length;
                    }
                }
                a += 1;
            }
        }
    }
    out
}

/// How deep in matter voxel `c` is, in sixteenths: its distance to the
/// nearest voxel without matter, less one (a voxel with a face bare, none).
fn depth(occ: &Grid<u8>, c: IVec3) -> i8 {
    let r = THIN_REACH;
    // (A face bare is the nearest any can be: most thin voxels' answer,
    // without the search.)
    if FACES.iter().any(|n| occ.get(c + *n) == 0) {
        return 0;
    }
    let mut best = (r + 1) as f32;
    for d in boxed(IVec3::splat(-r), IVec3::splat(r + 1)) {
        if occ.get(c + d) == 0 {
            best = best.min(d.as_vec3().length());
        }
    }
    ((best - 1.0) * SIXTEENTHS).round() as i8
}
