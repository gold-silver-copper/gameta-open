use glam::Vec2;
use std::ops::{Add, Mul};
use work::{Budget, Panicked, par_map};

/// A field baked on a square lattice: `columns` by `rows` points `cell`
/// metres apart, the first at `lo`, row by row along x.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid<T> {
    lo: Vec2,
    cell: f32,
    columns: usize,
    rows: usize,
    data: Vec<T>,
}

/// A lattice of no points: it answers nothing.
impl<T> Default for Grid<T> {
    fn default() -> Grid<T> {
        Grid {
            lo: Vec2::ZERO,
            cell: 1.0,
            columns: 0,
            rows: 0,
            data: Vec::new(),
        }
    }
}

impl<T> Grid<T> {
    /// `f` at every point of the lattice, rows worked out on the process's
    /// share of the cores ([`Budget::process`]). Refused when `f` panicked
    /// on a row: a grid with a row missing would answer wrongly everywhere
    /// past it.
    pub fn bake(
        lo: Vec2,
        cell: f32,
        columns: usize,
        rows: usize,
        f: impl Fn(Vec2) -> T + Sync,
    ) -> Result<Grid<T>, Panicked>
    where
        T: Send,
    {
        let data = rows_of(columns, rows, |i, j| {
            f(lo + Vec2::new(i as f32, j as f32) * cell)
        })?;
        Ok(Grid {
            lo,
            cell,
            columns,
            rows,
            data,
        })
    }

    /// Another field on the same lattice, `f` of each point's column and row
    /// (which may read this field's points round it), baked as
    /// [`Grid::bake`] bakes.
    pub fn derive<U: Send>(
        &self,
        f: impl Fn(usize, usize) -> U + Sync,
    ) -> Result<Grid<U>, Panicked> {
        Ok(Grid {
            lo: self.lo,
            cell: self.cell,
            columns: self.columns,
            rows: self.rows,
            data: rows_of(self.columns, self.rows, f)?,
        })
    }

    /// The lattice's first point.
    pub fn lo(&self) -> Vec2 {
        self.lo
    }

    /// Metres between points.
    pub fn cell(&self) -> f32 {
        self.cell
    }

    /// Points along x and along z.
    pub fn size(&self) -> (usize, usize) {
        (self.columns, self.rows)
    }

    /// Where point `(i, j)` is.
    pub fn point(&self, i: usize, j: usize) -> Vec2 {
        self.lo + Vec2::new(i as f32, j as f32) * self.cell
    }

    /// The value at point `(i, j)`, if the lattice has it.
    pub fn get(&self, i: usize, j: usize) -> Option<&T> {
        if i < self.columns && j < self.rows {
            self.data.get(j * self.columns + i)
        } else {
            None
        }
    }

    /// Every value, row by row along x.
    pub fn values(&self) -> &[T] {
        &self.data
    }

    /// Every value, row by row along x, the lattice let go.
    pub fn into_values(self) -> Vec<T> {
        self.data
    }
}

/// `f` of every point of a lattice `columns` by `rows`, row by row along x,
/// the rows worked out on the process's share of the cores; refused when `f`
/// panicked on a row.
fn rows_of<T: Send>(
    columns: usize,
    rows: usize,
    f: impl Fn(usize, usize) -> T + Sync,
) -> Result<Vec<T>, Panicked> {
    let each: Vec<usize> = (0..rows).collect();
    let mut data = Vec::with_capacity(columns * rows);
    for row in par_map(&each, &Budget::process(), |&j| {
        (0..columns).map(|i| f(i, j)).collect::<Vec<T>>()
    }) {
        data.extend(row?);
    }
    Ok(data)
}

impl<T> Grid<T> {
    /// The cell `p` is in, by its low corner's column and row, and how far
    /// across it `p` lies (0 to 1 each way). The lattice covers the box from
    /// its first point to its last, edges included (on the last row or
    /// column, the cell before it), so a neighbouring grid's edge is
    /// answered by both. None off it (and at a point that is not a number).
    pub fn cell_of(&self, p: Vec2) -> Option<((usize, usize), Vec2)> {
        if self.data.is_empty() {
            return None;
        }
        let far = self.point(self.columns - 1, self.rows - 1);
        if !(p.cmpge(self.lo).all() && p.cmple(far).all()) {
            return None;
        }
        let last = Vec2::new(self.columns as f32 - 1.0, self.rows as f32 - 1.0);
        // (Within the box, rounding in the division may not step off it.)
        let g = ((p - self.lo) / self.cell).clamp(Vec2::ZERO, last);
        let corner = g.floor().min((last - 1.0).max(Vec2::ZERO));
        Some(((corner.x as usize, corner.y as usize), g - corner))
    }
}

impl<T: Copy + Add<Output = T> + Mul<f32, Output = T>> Grid<T> {
    /// The field at `p`, between the four points round it (bilinear); on
    /// the lattice's last row or column, along it. None off the lattice (as
    /// [`Grid::cell_of`] has it).
    pub fn at(&self, p: Vec2) -> Option<T> {
        let ((i, j), f) = self.cell_of(p)?;
        let at = |di: usize, dj: usize| -> Option<T> {
            // A lattice one point wide has no far corner: the near one stands in.
            let (i, j) = ((i + di).min(self.columns - 1), (j + dj).min(self.rows - 1));
            self.get(i, j).copied()
        };
        let (a, b, c, d) = (at(0, 0)?, at(1, 0)?, at(0, 1)?, at(1, 1)?);
        let top = a * (1.0 - f.x) + b * f.x;
        let bottom = c * (1.0 - f.x) + d * f.x;
        Some(top * (1.0 - f.y) + bottom * f.y)
    }
}
