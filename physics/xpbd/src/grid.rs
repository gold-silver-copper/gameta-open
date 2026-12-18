//! The bodies nothing moves, kept apart from the sweep: each at-rest fixed body's box, binned by
//! the cells of a grid on the ground plane it covers. The broad phase sweeps only what moves, and
//! asks the grid what lies under each moving box, so two still things are never compared. A
//! fixed body is binned again when its pose or collider changes, or taken out when it is removed
//! or set moving (a kinematic body is swept with the moving ones).

use std::collections::HashMap;
use std::sync::Arc;

use glam::{DQuat, DVec3};

use crate::body::Body;
use crate::shape::{Hull, Shape};
use crate::slots::Slots;

/// A cell's side (m): about a building's, a few cars' lengths.
const CELL: f64 = 8.0;
/// A box over more cells than this is kept on one list everything is asked against (a ground
/// slab, a long wall), not in each cell.
const MOST_CELLS: i64 = 256;

/// Cell coordinates on the ground plane, (x, z).
type Cell = (i64, i64);

/// A shape as binned: a ball's or a capsule's sizes, or the hull itself (held, so its address
/// names it while it is binned).
#[derive(Debug, Clone)]
enum Form {
    Ball(f64),
    Capsule(f64, f64),
    Hull(Arc<Hull>),
}

impl Form {
    fn of(shape: &Shape) -> Form {
        match shape {
            Shape::Sphere { radius } => Form::Ball(*radius),
            Shape::Capsule {
                half_height,
                radius,
            } => Form::Capsule(*half_height, *radius),
            Shape::Hull(h) => Form::Hull(h.clone()),
        }
    }

    fn is(&self, shape: &Shape) -> bool {
        match (self, shape) {
            (Form::Ball(r), Shape::Sphere { radius }) => r == radius,
            (
                Form::Capsule(h, r),
                Shape::Capsule {
                    half_height,
                    radius,
                },
            ) => h == half_height && r == radius,
            (Form::Hull(a), Shape::Hull(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

#[derive(Debug, Clone)]
struct Entry {
    generation: u32,
    /// What it was binned for: its pose, its collider's placing, and its shape.
    pose: (DVec3, DQuat, DVec3, DQuat),
    form: Form,
    min: DVec3,
    max: DVec3,
    /// The cells it is in, `None` when it is on the long list.
    cells: Option<(Cell, Cell)>,
}

#[derive(Debug, Default)]
pub(crate) struct Grid {
    /// By body slot.
    entries: Vec<Option<Entry>>,
    cells: HashMap<Cell, Vec<u32>>,
    long: Vec<u32>,
    /// The query each slot was last looked at in, so a body in several cells is seen once.
    seen: Vec<u32>,
    query: u32,
}

/// The cells from `min` to `max`, or `None` past `MOST_CELLS`.
fn span(min: DVec3, max: DVec3) -> Option<(Cell, Cell)> {
    let cell = |v: f64| (v / CELL).floor() as i64;
    let lo = (cell(min.x), cell(min.z));
    let hi = (cell(max.x), cell(max.z));
    let side = |a: i64, b: i64| b.saturating_sub(a).saturating_add(1);
    let count = side(lo.0, hi.0).saturating_mul(side(lo.1, hi.1));
    (count <= MOST_CELLS).then_some((lo, hi))
}

fn each_cell((lo, hi): (Cell, Cell)) -> impl Iterator<Item = Cell> {
    (lo.0..=hi.0).flat_map(move |x| (lo.1..=hi.1).map(move |z| (x, z)))
}

/// Whether a body belongs in the grid: fixed, at rest, with a collider.
pub(crate) fn still(b: &Body) -> bool {
    !b.is_dynamic()
        && b.collider.is_some()
        && b.velocity == DVec3::ZERO
        && b.angular_velocity == DVec3::ZERO
}

impl Grid {
    /// Brings the grid up to date with `bodies`.
    pub(crate) fn update(&mut self, bodies: &Slots<Body>) {
        let slots = bodies.len_slots();
        self.entries.resize(slots, None);
        self.seen.resize(slots, 0);
        for i in 0..slots as u32 {
            let want = bodies.at(i).filter(|b| still(b)).and_then(|b| {
                let c = b.collider.as_ref()?;
                Some((b, c))
            });
            let pose = want.map(|(b, c)| (b.position, b.rotation, c.offset, c.rotation));
            let generation = bodies.generation(i);
            let same = match (self.entries.get(i as usize).and_then(Option::as_ref), want) {
                (Some(e), Some((_, c))) => {
                    e.generation == generation && Some(e.pose) == pose && e.form.is(&c.shape)
                }
                (None, None) => true,
                _ => false,
            };
            if same {
                continue;
            }
            if let Some(old) = self.entries.get_mut(i as usize).and_then(Option::take) {
                self.take_out(i, old);
            }
            let Some((b, c)) = want else { continue };
            let Some((_, pos, rot)) = b.collider_pose() else {
                continue;
            };
            let (min, max) = c.shape.bounds(pos, rot);
            let cells = span(min, max);
            match cells {
                Some(range) => {
                    for cell in each_cell(range) {
                        self.cells.entry(cell).or_default().push(i);
                    }
                }
                None => self.long.push(i),
            }
            if let (Some(slot), Some(pose)) = (self.entries.get_mut(i as usize), pose) {
                *slot = Some(Entry {
                    generation,
                    pose,
                    form: Form::of(&c.shape),
                    min,
                    max,
                    cells,
                });
            }
        }
    }

    fn take_out(&mut self, i: u32, old: Entry) {
        match old.cells {
            Some(range) => {
                for cell in each_cell(range) {
                    if let Some(list) = self.cells.get_mut(&cell) {
                        list.retain(|&j| j != i);
                        if list.is_empty() {
                            self.cells.remove(&cell);
                        }
                    }
                }
            }
            None => self.long.retain(|&j| j != i),
        }
    }

    /// Calls `found` with each still body whose box overlaps the box from `min` to `max`, each
    /// once; returns how many boxes it compared.
    pub(crate) fn near(&mut self, min: DVec3, max: DVec3, mut found: impl FnMut(u32)) -> usize {
        self.query = self.query.wrapping_add(1);
        if self.query == 0 {
            self.seen.fill(0);
            self.query = 1;
        }
        let query = self.query;
        let mut compared = 0;
        let mut look = |i: u32, entries: &[Option<Entry>], seen: &mut [u32]| {
            let Some(mark) = seen.get_mut(i as usize) else {
                return;
            };
            if *mark == query {
                return;
            }
            *mark = query;
            let Some(Some(e)) = entries.get(i as usize) else {
                return;
            };
            compared += 1;
            if e.min.cmple(max).all() && min.cmple(e.max).all() {
                found(i);
            }
        };
        match span(min, max) {
            Some(range) => {
                for cell in each_cell(range) {
                    for &i in self.cells.get(&cell).into_iter().flatten() {
                        look(i, &self.entries, &mut self.seen);
                    }
                }
            }
            // A box over more cells than are worth visiting: everything is asked.
            None => {
                for i in 0..self.entries.len() as u32 {
                    look(i, &self.entries, &mut self.seen);
                }
            }
        }
        for &i in &self.long {
            look(i, &self.entries, &mut self.seen);
        }
        compared
    }
}
