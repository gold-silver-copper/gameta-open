//! An object's smoothed inside-ness and its surface samples, made lazily
//! brick by brick and kept while its voxels are the same
//! (`docs/engine.md` §3).
//!
//! - **The field.** Each voxel's occupancy averaged over its neighbours by
//!   a Gaussian kernel, read between voxel middles by trilinear
//!   interpolation: ½ on the surface, its slope the inward normal, and its
//!   value read back as the distance it means across a flat face
//!   (`Kernel`). Averaging
//!   rounds a staircase into the slope it samples, a voxel ball into a
//!   ball, and a sharp edge a little.
//! - **Thin parts.** Averaging would lose a part thinner than two or three
//!   voxels (a sheet, a board, a wire): its average never reaches ½. Such
//!   parts are the voxels with none within one of them inside by the
//!   average, and the field keeps each voxel's distance to the nearest of
//!   them as well. A point's separation is the nearer of the two.
//! - **Samples.** Each voxel with a face bare is a sample (a thin part's,
//!   one each side), moved onto the smoothed surface: what one object puts
//!   against another's field.
//! - **The ground has no bottom.** The still matter is the ground, laid
//!   only so deep; the earth goes on under it. Its lowest layer of voxels
//!   is read as going on down (`Shape::bottomless`): a slab half a metre
//!   deep at 1/16 m, averaged 3.5 voxels round, would read its top 6 mm
//!   low, no deeper than 15 cm at its middle, and past that the way out
//!   its underside: what sank 25 cm in was pushed on down through it.

use glam::{IVec3, Vec3};
use rayon::prelude::*;
use voxphys_matter::{BRICK, MaterialId, Object};

mod access;
mod build;
mod samples;

pub(crate) use access::{Access, Lack};
use build::build;

/// A hash map keyed by bricks: looked up, never walked for an order.
pub(crate) type Map<K, V> = std::collections::HashMap<K, V, foldhash::fast::FixedState>;
pub(crate) type Set<K> = std::collections::HashSet<K, foldhash::fast::FixedState>;

/// How far the averaging spreads (voxels: the standard deviation of its
/// Gaussian kernel, cut at three), and whether the averaged surface is put
/// back to the voxels' size (`Kernel::true_size`).
///
/// - **A body's, 2, true to size:** a 30 cm voxel ball (4.8 voxels round)
///   comes out round to 0.07 voxels, its size kept; narrower, it stays
///   lumpy enough to hop as it rolls at 4 m/s (G1, measured).
/// - **The still matter's and a static body's, 3.5, true to size:** laid
///   on the world's grid, the still matter's every slope is a staircase,
///   and a ramp built on it has treads 3 to 8 voxels long (`docs/engine.md`
///   §3); this makes them the slopes they sample, the 8-voxel tread's bumps
///   under a hundredth of a voxel (a ball rolling down at 4.5 m/s does not
///   leave them). Put back to size and held to its voxels (`Shape::held`):
///   averaged so wide and left rounded, a wall a few voxels high was a ramp
///   a ball rolled over, a face near an edge read a voxel low, and a slab's
///   rim pushed off what rested on it. Held both ways, a concave corner
///   does not fill in either but at a staircase's inner corner (a post in
///   a pocket a voxel off its wall was lifted out of it); the seam where two objects laid flush meet is read off
///   their bare faces (`contact::uncover`). Its thin parts stay
///   (`STILL_THIN`).
pub(crate) const BODY: (f32, bool) = (2.0, true);
pub(crate) const STILL: (f32, bool) = (3.5, true);
/// How far a thin part's distance is kept (voxels).
const THIN_REACH: i32 = 3;
/// How far the voxels' own faces' distance is kept (voxels: `Field::exact`).
const EXACT_REACH: i32 = 3;
/// The farthest it is kept (sixteenths): a voxel as far, or farther.
const EXACT_FAR: i8 = ((EXACT_REACH as f32 + 0.5) * SIXTEENTHS) as i8;
/// How far inside the voxels' own faces (voxels) the surface of a held
/// field may lie at a staircase's nose (`build::noses`): as far as it
/// stands out of the slope it samples; and outside them at its inner
/// corner, as far. Elsewhere, less and less, and away from any not at
/// all: averaged 3.5 voxels round, a block's edge
/// rounds in by a voxel or more, and a slab five voxels thick reads its
/// faces most of a voxel in (at metre voxels, a car went metres into a
/// building: `voxphys#12`).
const HELD: f32 = 0.5;
/// How far out (voxels) the voxels' own faces bound what a held field
/// reads at most: from a voxel out to two, less and less.
const HELD_FADE: f32 = 2.0;
/// How many steps from nought to one a field value is read back at.
const DISTANCES: usize = 1024;
/// A thin part's signed distance is kept in sixteenths of a voxel; `FAR`
/// beyond its reach.
const SIXTEENTHS: f32 = 16.0;
const FAR: i8 = i8::MAX;
/// A field value is kept as a share of `FULL`.
const FULL: f32 = u16::MAX as f32;
/// A brick's field is kept for its voxels and one more up each axis, so
/// the eight voxels around any point are in one brick's.
const SIDE: i32 = BRICK + 1;
const KEPT: usize = (SIDE * SIDE * SIDE) as usize;

/// One brick's field: each kept voxel's averaged occupancy (a share of
/// `FULL`) and its distance to the nearest thin part; and its voxels' faces
/// with nothing beyond (the cell, the face's outward axis). Of where the
/// voxels are alone, not what they are of.
#[derive(Clone)]
struct Field {
    blur: [u16; KEPT],
    thin: [i8; KEPT],
    /// How far the averaged surface lies inside the true one (voxels), if
    /// it is kept true to size (`Kernel::true_size`), and then each kept
    /// voxel's matter (1) or not (0): the surface moved back out never
    /// passes the voxels' own faces.
    shift: Vec<f32>,
    raw: Vec<u8>,
    /// If it is held to its voxels (`Shape::held`), each kept voxel's
    /// signed distance to their own faces (sixteenths of a voxel, out of
    /// the matter more than nought, `EXACT_REACH` and a half at most), and
    /// how much farther out it may read: `HELD` at a staircase's nose,
    /// none away from one (`build::noses`); and how much nearer: as much
    /// at its inner corner (a nose of what is empty).
    exact: Vec<[i8; 3]>,
    /// Whether any thin part is within reach.
    has_thin: bool,
    faces: Vec<(IVec3, IVec3)>,
    /// For each of its cubes two voxels a side (`Fine`), the least
    /// separation a point whose voxel below is there may read (voxels): no
    /// nearer than the most matter round it by the average reads, put back
    /// out by the most it is there, nor than its nearest thin part (`read`
    /// reads none farther); and that most (`shift`'s).
    fine: [f32; 64],
    most_shift: [f32; 64],
}

/// A brick's field's least separations (`Field::fine`) for each eighth of
/// it (`Eighths`), and the least of those: kept apart from the field, few
/// to a cache line, for asking of many bricks whether they are near at all.
#[derive(Clone, Copy)]
struct Near {
    least: f32,
    eighths: [f32; 8],
}

impl Near {
    fn new(field: &Field, kernel: &Kernel) -> Self {
        let eighths = Eighths::bounds(field, kernel).0;
        Self {
            least: eighths.iter().copied().fold(f32::INFINITY, f32::min),
            eighths,
        }
    }
}

/// What a probe reads: the separation (voxels), the outward normal, and
/// whether it is a thin part's. A thin part's distance has no inside and
/// outside, only near and far (a sheet is bare both sides): pressed past
/// its middle, the side it reads is the far one, and at the middle of a
/// part two voxels deep, neither (its normal nought).
pub(crate) type Reading = (f32, Vec3, bool);

/// A brick cut into cubes of `SIDE` voxels a side.
struct Cells<const SIDE: i32>;

impl<const S: i32> Cells<S> {
    /// How many along each axis.
    const ACROSS: i32 = BRICK / S;

    /// The cube its voxel `local` is in.
    fn of(local: IVec3) -> usize {
        let c = local / S;
        (c.x + Self::ACROSS * (c.y + Self::ACROSS * c.z)) as usize
    }

    /// Each cube's least separation and most shift (`Field::eighths`, `fine`).
    fn bounds<const N: usize>(field: &Field, kernel: &Kernel) -> ([f32; N], [f32; N]) {
        let (mut nearest, mut most_shift) = ([f32::INFINITY; N], [0.0f32; N]);
        for (i, (least, shift)) in nearest.iter_mut().zip(&mut most_shift).enumerate() {
            let i = i as i32;
            let n = Self::ACROSS;
            let lo = IVec3::new(i % n, (i / n) % n, i / (n * n)) * S;
            let (mut most, mut nearest_thin, mut nearest_exact) = (0u16, FAR, i16::MAX);
            // (Its voxels, and one more up each axis: the corners round any
            // point whose voxel below is there: a row of them at a time.)
            let width = (S + 1) as usize;
            for (z, y) in (lo.z..=lo.z + S).flat_map(|z| (lo.y..=lo.y + S).map(move |y| (z, y))) {
                let at = kept(IVec3::new(lo.x, y, z));
                let row = at..at + width;
                for b in field.blur.get(row.clone()).unwrap_or(&[]) {
                    most = most.max(*b);
                }
                for t in field.thin.get(row.clone()).unwrap_or(&[]) {
                    nearest_thin = nearest_thin.min(*t);
                }
                for s in field.shift.get(row.clone()).unwrap_or(&[]) {
                    *shift = shift.max(*s);
                }
                for [e, slack, _] in field.exact.get(row).unwrap_or(&[]) {
                    if *e < EXACT_FAR {
                        nearest_exact = nearest_exact.min(i16::from(*e) + i16::from(*slack));
                    }
                }
            }
            let thin = if nearest_thin == FAR {
                f32::INFINITY
            } else {
                f32::from(nearest_thin).min((THIN_REACH + 1) as f32 * SIXTEENTHS)
            };
            let thin = thin / SIXTEENTHS - 0.5;
            let held = if nearest_exact == i16::MAX {
                f32::INFINITY
            } else {
                f32::from(nearest_exact) / SIXTEENTHS
            };
            *least = (kernel.distance(f32::from(most) / FULL) - *shift)
                .min(thin)
                .min(held);
        }
        (nearest, most_shift)
    }
}

/// Half a brick's side.
const HALF: i32 = BRICK / 2;

/// A brick's eighths, and its cubes two voxels a side.
type Eighths = Cells<HALF>;
type Fine = Cells<2>;

/// A hair's leeway (voxels) for the rounding of what a probe reads between
/// its corners, against what bounds it (`Field::eighths`, `fine`,
/// `most_shift`): far out, where the average is all but nought, a rounding
/// of it moves the distance it reads by up to a thousandth of a voxel.
const LEEWAY: f32 = 0.01;

/// The averaging: its kernel along one axis (it is the same along each,
/// and separable), and its profile across a flat face (matter below it):
/// the field at each voxel middle from the kernel's reach inside to its
/// reach outside, and how far out each is. A value read back through the
/// profile is the distance it means.
#[derive(Debug, Clone)]
struct Kernel {
    weights: Vec<f32>,
    profile: Vec<(f32, f32)>,
    /// `profile` read back at evenly spaced values from nought to one.
    distances: Vec<f32>,
    spread: f32,
    /// Whether the averaged surface is moved back out by how far the
    /// averaging moved it in: σ² times its mean curvature, to first order
    /// (a ball's by σ²/r), the curvature itself averaged so a lump is not
    /// sharpened back.
    true_size: bool,
    /// The kernel the curvature is averaged by.
    curving: Vec<f32>,
    /// Whether the object's lowest layer of voxels (its bricks' box's) is
    /// read as going on down (`Shape::bottomless`).
    bottomless: bool,
    /// That layer where it is not its own lowest: a part of the object
    /// copied to be read off the step (`Shape::forget_later`) reads its
    /// whole's.
    floor: Option<i32>,
    /// Whether its surface is held to its voxels' own faces
    /// (`Shape::held`).
    held: bool,
}

/// A Gaussian kernel of `spread` (voxels) along one axis, cut at three
/// spreads, summing to one.
fn gaussian(spread: f32) -> Vec<f32> {
    let r = (3.0 * spread).ceil() as i32;
    let raw: Vec<f32> = (-r..=r)
        .map(|k| (-(k * k) as f32 / (2.0 * spread * spread)).exp())
        .collect();
    let total: f32 = raw.iter().sum();
    raw.iter().map(|w| w / total).collect()
}

/// How far the curvature is averaged (voxels): enough to average out a
/// voxel ball's lumps, little enough that a box's edges do not move its
/// faces.
const CURVE_SPREAD: f32 = 1.5;

impl Kernel {
    fn new(spread: f32, true_size: bool) -> Self {
        let weights = gaussian(spread);
        let r = (weights.len() as i32 - 1) / 2;
        let profile = (-r - 1..=r)
            .map(|j| {
                // At the middle `j + ½` out, the matter's voxels' shares: those
                // the kernel reaches past `j + 1` voxels in.
                let skip = (j + 1 + r).max(0) as usize;
                (j as f32 + 0.5, weights.iter().skip(skip).sum::<f32>())
            })
            .collect();
        let curving = if true_size {
            gaussian(CURVE_SPREAD)
        } else {
            Vec::new()
        };
        let mut kernel = Self {
            weights,
            profile,
            distances: Vec::new(),
            spread,
            true_size,
            curving,
            bottomless: false,
            floor: None,
            held: false,
        };
        kernel.distances = (0..=DISTANCES)
            .map(|i| kernel.read_back(i as f32 / DISTANCES as f32))
            .collect();
        kernel
    }

    /// How far the kernel reaches (voxels).
    fn reach(&self) -> i32 {
        (self.weights.len() as i32 - 1) / 2
    }

    /// How deep a separation is read at most (voxels): deeper, the field
    /// says little.
    fn deepest(&self) -> f32 {
        self.reach() as f32 - 0.5
    }

    /// The layer (voxels, z) `object`'s matter goes on down from, if it is
    /// read as bottomless: its bricks' box's lowest.
    fn floor(&self, object: &Object) -> Option<i32> {
        let own = || object.brick_bounds().map(|(lo, _)| lo.z);
        self.bottomless.then(|| self.floor.or_else(own)).flatten()
    }

    /// How far out of a flat face (voxels) the field reads `value`.
    fn distance(&self, value: f32) -> f32 {
        let x = value.clamp(0.0, 1.0) * DISTANCES as f32;
        let i = (x as usize).min(DISTANCES - 1);
        let (a, b) = (
            self.distances.get(i).copied().unwrap_or(0.0),
            self.distances.get(i + 1).copied().unwrap_or(0.0),
        );
        a + (b - a) * (x - i as f32)
    }

    /// `distance`, from the profile itself.
    fn read_back(&self, value: f32) -> f32 {
        let mut last: Option<(f32, f32)> = None;
        for &(d, v) in &self.profile {
            if v <= value {
                return match last {
                    Some((d0, v0)) if v0 > v => d0 + (d - d0) * (v0 - value) / (v0 - v),
                    _ => d,
                };
            }
            last = Some((d, v));
        }
        last.map_or(0.0, |(d, _)| d)
    }
}

/// A point of an object's surface: where it is in the object's frame (m),
/// the surface's outward normal there, and its voxel and that voxel's
/// material and tone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sample {
    pub at: Vec3,
    pub out: Vec3,
    pub voxel: IVec3,
    pub material: MaterialId,
    pub tone: u8,
    /// How far it is from its brick's middle (m).
    pub off: f32,
}

/// An object's field and samples, by brick, while its stamp is `stamp`;
/// its occupancy averaged `spread` voxels round (`BODY`,
/// `STILL`).
pub(crate) struct Shape {
    kernel: Kernel,
    stamp: Option<u64>,
    /// Each field's `Near`, by its place.
    nears: Vec<Near>,
    /// Each brick's field's place in `fields` (none: nothing within reach).
    index: Map<IVec3, Option<u32>>,
    /// (Each boxed, so that more of them never moves those kept: a field is
    /// some 3.5 kB, and the still matter keeps thousands; unboxed, each
    /// time the list grew they were all copied within the step, 2 ms at
    /// 4000, twice as long each time.)
    #[allow(clippy::vec_box, reason = "growing the list must not move the fields")]
    fields: Vec<Box<Field>>,
    /// The places in `fields` no brick holds now.
    free: Vec<u32>,
    samples: Map<IVec3, Samples>,
    /// What it made since last asked (`take_made`).
    made: Made,
    /// The fields an edit that only took voxels away left stale, being
    /// made anew off the step (`follow_later`).
    pending: Vec<Remaking>,
    /// The fields being made off the step before they are asked
    /// (`make_ahead`): the bricks, and the work making them.
    ahead: Vec<(
        Vec<IVec3>,
        std::sync::Mutex<std::sync::mpsc::Receiver<Built>>,
    )>,
}

/// Fields being made anew off the step: the voxels whose change left them
/// stale, and the work making them (from a copy of the object as it was).
struct Remaking {
    changed: Vec<IVec3>,
    /// (In a lock only to be shared read-only with the step's threads.)
    made: std::sync::Mutex<std::sync::mpsc::Receiver<Built>>,
    /// How many steps are to begin before it is kept (at the one that
    /// brings it to nought: `Shape::step_begins`).
    left: u32,
}

/// How many bricks' fields made anew off the step are given a step
/// (`Shape::forget_later`): a wall's bricks some 0.3 ms each on one core,
/// so that what a grenade's blast leaves stale is kept a step or two later
/// than a chip's, not waited for (all at once, a hundred were waited for
/// 35 ms).
const REMADE_A_STEP: usize = 32;

/// Bricks' fields made (`build`), each none if it has none.
type Built = Vec<(IVec3, Option<Field>)>;

/// The threads fields are made on off the step (`Shape::forget_later`,
/// `Shape::make_ahead`): their own, so that a step waiting for them
/// (`Shape::settle`) never holds a thread they would need; half as many as
/// the cores, so that a step run while they work has cores of its own
/// (with fields made on every core, a step run beside them took up to
/// 20 ms to solve what takes 0.3), at the lowest priority (`background`).
static REMAKERS: std::sync::LazyLock<Option<rayon::ThreadPool>> = std::sync::LazyLock::new(|| {
    let cores = std::thread::available_parallelism().map_or(2, usize::from);
    background((cores / 2).max(1), "voxphys-remake")
});

/// The thread fields are made ahead on (`Shape::make_ahead`): one, its
/// own, so that what is only ahead never holds up what a step waits for;
/// at the lowest priority (`background`).
static AHEAD: std::sync::LazyLock<Option<rayon::ThreadPool>> =
    std::sync::LazyLock::new(|| background(1, "voxphys-ahead"));

/// A pool of `threads` named `name` that runs only where nothing else
/// would: at the lowest priority (`nice` 19, on Linux; elsewhere as any
/// thread). At the same priority as the step's own threads, its threads
/// took the cores those were put off: a frag grenade's 84 ms of matter
/// work on six cores took 25 ms beside them, 15 ms once they gave way.
fn background(threads: usize, name: &'static str) -> Option<rayon::ThreadPool> {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads);
    let pool = pool
        .thread_name(move |i| format!("{name}-{i}"))
        .start_handler(|_| lowest());
    pool.build().ok()
}

/// The calling thread put at the lowest priority. (Failing that, as it
/// was.)
fn lowest() {
    #[cfg(target_os = "linux")]
    {
        let _ = rustix::process::setpriority_process(Some(rustix::thread::gettid()), 19);
    }
}

/// How many bricks' fields (or none) and bricks' samples were made.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Made {
    pub fields: usize,
    pub samples: usize,
}

impl std::ops::Add for Made {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self {
            fields: self.fields + other.fields,
            samples: self.samples + other.samples,
        }
    }
}

/// A brick's samples, and the box their points lie in (the object's frame,
/// m; with none, turned inside out).
#[derive(Clone)]
pub(crate) struct Samples {
    pub list: Box<[Sample]>,
    pub all: (Vec3, Vec3),
}

impl Samples {
    fn new(list: Box<[Sample]>) -> Self {
        let all = list
            .iter()
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), s| {
                (lo.min(s.at), hi.max(s.at))
            });
        Self { list, all }
    }
}

/// The fields of a box of bricks, each looked up once for the many probes
/// that fall in it.
#[derive(Default)]
pub(crate) struct Table {
    lo: IVec3,
    dims: IVec3,
    slots: Vec<u32>,
}

impl Table {
    /// Brick `key`'s slot, if it is within the table.
    fn slot(&mut self, key: IVec3) -> Option<&mut u32> {
        let t = key - self.lo;
        let at = (t.cmpge(IVec3::ZERO).all() && t.cmplt(self.dims).all())
            .then(|| (t.x + self.dims.x * (t.y + self.dims.y * t.z)) as usize);
        at.and_then(|i| self.slots.get_mut(i))
    }
}

/// A table's slot not looked up yet, and one with no field.
const UNKNOWN: u32 = u32::MAX;
const NONE: u32 = u32::MAX - 1;

/// The most bricks a table holds.
const TABLED: i32 = 4096;

/// A kept voxel's place in a field's arrays.
fn kept(c: IVec3) -> usize {
    (c.x + SIDE * (c.y + SIDE * c.z)) as usize
}

/// The eight corners around a point as steps in a field's kept voxels, in
/// the order `trilinear` takes them.
const CORNER_STEPS: [usize; 8] = [
    0,
    1,
    SIDE as usize,
    SIDE as usize + 1,
    (SIDE * SIDE) as usize,
    (SIDE * SIDE) as usize + 1,
    (SIDE * SIDE + SIDE) as usize,
    (SIDE * SIDE + SIDE) as usize + 1,
];

/// The value between eight corners at `f` (each in [0, 1]), and its slope.
fn trilinear(c: [f32; 8], f: Vec3) -> (f32, Vec3) {
    let [c000, c100, c010, c110, c001, c101, c011, c111] = c;
    let (x0, x1) = (1.0 - f.x, f.x);
    let (y0, y1) = (1.0 - f.y, f.y);
    let (z0, z1) = (1.0 - f.z, f.z);
    let v = z0 * (y0 * (x0 * c000 + x1 * c100) + y1 * (x0 * c010 + x1 * c110))
        + z1 * (y0 * (x0 * c001 + x1 * c101) + y1 * (x0 * c011 + x1 * c111));
    let dx = z0 * (y0 * (c100 - c000) + y1 * (c110 - c010))
        + z1 * (y0 * (c101 - c001) + y1 * (c111 - c011));
    let dy = z0 * (x0 * (c010 - c000) + x1 * (c110 - c100))
        + z1 * (x0 * (c011 - c001) + x1 * (c111 - c101));
    let dz = y0 * (x0 * (c001 - c000) + x1 * (c101 - c100))
        + y1 * (x0 * (c011 - c010) + x1 * (c111 - c110));
    (v, Vec3::new(dx, dy, dz))
}

/// Where point `p` (voxels) falls: its brick, the voxel below it there,
/// and how far past that voxel's middle it is.
fn locate(p: Vec3) -> (IVec3, IVec3, Vec3) {
    let c = p - Vec3::splat(0.5);
    let base = c.floor();
    let f = c - base;
    let base = base.as_ivec3();
    // (A brick's side a power of two: its key a shift, not a division.)
    (base >> BRICK_SHIFT, base & IVec3::splat(BRICK - 1), f)
}

/// `BRICK` as a power of two.
const BRICK_SHIFT: i32 = BRICK.trailing_zeros() as i32;
const _: () = assert!(1 << BRICK_SHIFT == BRICK);

/// The separation and normal `field` gives at `f` past its voxel `local`,
/// its values read back by `profile`, as deep as `deepest` (`Shape::probe`),
/// and whether they are a thin part's (`Reading`).
fn read(field: &Field, kernel: &Kernel, local: IVec3, f: Vec3, beyond: f32) -> Option<Reading> {
    let base = kept(local);
    let blur = corners(&field.blur, base).map(f32::from);
    let mut thin = [0.0f32; 8];
    let mut near = false;
    if field.has_thin {
        let raw = corners(&field.thin, base);
        near = raw.iter().any(|v| *v != FAR);
        thin = raw.map(|v| f32::from(v).min((THIN_REACH + 1) as f32 * SIXTEENTHS));
    }
    // Farther than `beyond` by both (the average's surface put back out by
    // no more than it is round there, `Field::most_shift`): none, without
    // the slopes.
    let shift = field
        .most_shift
        .get(Fine::of(local))
        .copied()
        .unwrap_or(MOST_SHIFT);
    let least = kernel.distance(value(blur, f) / FULL) - shift - LEEWAY;
    let held = || held_at(field, base, f).map_or(f32::INFINITY, |h| h.e + h.out);
    if least >= beyond
        && (!near || value(thin, f) / SIXTEENTHS - 0.5 >= beyond)
        && (field.exact.is_empty() || held() - LEEWAY >= beyond)
    {
        return None;
    }
    let mut best: Option<Reading> = None;
    if blur.iter().any(|b| *b > 0.0) {
        let (b, gb) = trilinear(blur, f);
        let (b, gb) = (b / FULL, gb / FULL);
        let slope = gb.length();
        if b > 0.0 && slope > 1e-4 {
            let (mut sep, mut out) = (kernel.distance(b), -gb / slope);
            if !field.shift.is_empty() {
                let shift = value(corners(&field.shift, base), f);
                sep -= shift;
                if shift > 0.0 {
                    let (r, gr) = trilinear(corners(&field.raw, base).map(f32::from), f);
                    let rs = gr.length();
                    // Held at the voxels' own faces, their normal: the
                    // average's, curving across a small box's whole face,
                    // would tilt what rests on a flat face off its middle.
                    if rs > 0.25 && (0.5 - r) / rs > sep {
                        (sep, out) = ((0.5 - r) / rs, -gr / rs);
                    }
                }
            }
            // No farther inside the voxels' own faces than they hold
            // (`Field::exact`): past it, read from them, their way out.
            // Within a thin part's reach it is read where its voxels are
            // already; and farther out than `HELD_FADE`, whatever the
            // average says (it is not met yet), the two blended between.
            if let Some(h) = held_at(field, base, f).filter(|_| !near) {
                let (most, ge) = (h.e + h.out, h.ge);
                let w = (HELD_FADE - most).clamp(0.0, 1.0);
                // Nor nearer than they are, but by a staircase's inner
                // corner (`build::exact_distances`): a pocket's corners do
                // not fill in.
                let least = h.e - h.fill;
                let bound = if most < sep {
                    Some(most)
                } else {
                    (least > sep).then_some(least)
                };
                if let Some(bound) = bound.filter(|_| w > 0.0) {
                    sep += w * (bound - sep);
                    let s = ge.length();
                    if s > 1e-3 {
                        out = (out * (1.0 - w) + ge / s * w).normalize_or(out);
                    }
                }
            }
            best = Some((sep.max(-kernel.deepest()), out, false));
        }
    }
    {
        if near {
            let (t, gt) = trilinear(thin, f);
            let slope = gt.length();
            let sep = t / SIXTEENTHS - 0.5;
            if sep < (THIN_REACH - 1) as f32 && best.is_none_or(|(s, ..)| sep < s) {
                if slope > 1e-3 {
                    best = Some((sep, gt / slope, true));
                } else if sep < 0.0 {
                    // Between the middles of a part two voxels deep, its
                    // distance is level: no side nearer.
                    best = Some((sep, Vec3::ZERO, true));
                }
            }
        }
    }
    best
}

/// The farthest out `field` lets a point read whose voxel below is at
/// `base`, `f` past it, and the slope of its distance to the voxels' own
/// faces there (`Field::exact`); none if it is not held, or the point is
/// as far out as that distance is kept (it bounds nothing there).
fn held_at(field: &Field, base: usize, f: Vec3) -> Option<Held> {
    if field.exact.is_empty() {
        return None;
    }
    let exact = corners(&field.exact, base);
    if exact.iter().any(|[e, ..]| *e >= EXACT_FAR) {
        return None;
    }
    let (e, ge) = trilinear(exact.map(|[e, ..]| f32::from(e)), f);
    let slack = value(exact.map(|[_, s, _]| f32::from(s)), f);
    // (Deeper inside than the distance is kept, it bounds nothing nearer.)
    let fill = if exact.iter().any(|[e, ..]| *e <= -EXACT_FAR) {
        f32::INFINITY
    } else {
        value(exact.map(|[.., fill]| f32::from(fill)), f)
    };
    Some(Held {
        e: e / SIXTEENTHS,
        ge: ge / SIXTEENTHS,
        out: slack / SIXTEENTHS,
        fill: fill / SIXTEENTHS,
    })
}

/// What a held field reads at a point (`held_at`): its distance to the
/// voxels' own faces and that distance's slope, how much farther out it
/// may read (a staircase's nose) and how much nearer (its inner corner)
/// (voxels).
struct Held {
    e: f32,
    ge: Vec3,
    out: f32,
    fill: f32,
}

/// The eight kept values round a point whose voxel below is at `base` in
/// `kept`, in the order `trilinear` takes them (the default past the end).
fn corners<T: Copy + Default>(kept: &[T], base: usize) -> [T; 8] {
    let Some(near) = kept.get(base..base + LAST_CORNER + 1) else {
        return CORNER_STEPS.map(|o| kept.get(base + o).copied().unwrap_or_default());
    };
    CORNER_STEPS.map(|o| near.get(o).copied().unwrap_or_default())
}

/// The farthest corner's step (`CORNER_STEPS`).
const LAST_CORNER: usize = (SIDE * SIDE + SIDE) as usize + 1;

/// The value between eight corners at `f` (`trilinear` without its slope).
fn value(c: [f32; 8], f: Vec3) -> f32 {
    let [c000, c100, c010, c110, c001, c101, c011, c111] = c;
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let (y0, y1) = (lerp(c000, c100, f.x), lerp(c010, c110, f.x));
    let (y2, y3) = (lerp(c001, c101, f.x), lerp(c011, c111, f.x));
    lerp(lerp(y0, y1, f.y), lerp(y2, y3, f.y), f.z)
}

/// How many bricks along each axis the bricks asked for are made together
/// in at most: one pass over a box of bricks shares the margin each brick's
/// field reads round it.
const REMADE: i32 = 8;

impl Shape {
    /// A key identifying this shape's kernel settings (for deduplicating
    /// identical built shapes in `Physics::make_wholes`).
    pub(crate) fn kernel_key(&self) -> (u32, bool, bool, bool, Option<i32>) {
        (
            self.kernel.spread.to_bits(),
            self.kernel.true_size,
            self.kernel.bottomless,
            self.kernel.held,
            self.kernel.floor,
        )
    }

    /// Clones this shape (with fresh empty background queues); when `stamp`
    /// is `Some(s)`, records that stamp (used when cloning an already-built
    /// shape onto an identical object).
    pub(crate) fn clone_for(&self, object: &Object) -> Self {
        Self {
            kernel: self.kernel.clone(),
            stamp: self.stamp.map(|_| object.stamp()),
            nears: self.nears.clone(),
            index: self.index.clone(),
            fields: self.fields.clone(),
            free: self.free.clone(),
            samples: self.samples.clone(),
            made: Made::default(),
            pending: Vec::new(),
            ahead: Vec::new(),
        }
    }

    /// What is made of an object averaged `spread` round (`BODY`,
    /// `STILL`).
    pub fn new((spread, true_size): (f32, bool)) -> Self {
        let (index, samples) = (Map::default(), Map::default());
        let kernel = Kernel::new(spread, true_size);
        let (fields, nears, free) = (Vec::new(), Vec::new(), Vec::new());
        Self {
            kernel,
            stamp: None,
            index,
            fields,
            nears,
            free,
            samples,
            made: Made::default(),
            pending: Vec::new(),
            ahead: Vec::new(),
        }
    }

    /// The same, its lowest layer of voxels read as going on down: the
    /// ground's (the still matter's), whose underside is only where it was
    /// laid to.
    pub fn bottomless(mut self) -> Self {
        self.kernel.bottomless = true;
        self
    }

    /// The same, its surface held to its voxels' own faces: no more than
    /// `HELD` inside them at a staircase's nose, and away from one not at
    /// all (`Field::exact`). The still matter's and a static body's:
    /// averaged 3.5 voxels round for their staircases, they are rounded by
    /// a voxel or more at each edge, and each edge is one where matter
    /// meets them.
    pub fn held(mut self) -> Self {
        self.kernel.held = true;
        self
    }

    /// How deep a separation is read at most (voxels): deeper, the field
    /// says little.
    pub fn deepest(&self) -> f32 {
        self.kernel.deepest()
    }

    /// Whether brick `key` has been looked at (a field, or known to need
    /// none).
    pub fn has_field(&self, key: IVec3) -> bool {
        self.index.contains_key(&key)
    }

    /// Forgets what was made of an object whose voxels have changed since.
    pub fn sync(&mut self, object: &Object) {
        if self.stamp != Some(object.stamp()) {
            self.index.clear();
            self.fields.clear();
            self.nears.clear();
            self.free.clear();
            self.samples.clear();
            // (What was being made anew is of matter no longer there.)
            self.pending.clear();
            self.ahead.clear();
            self.stamp = Some(object.stamp());
        }
    }

    /// Forgets what was made near voxels `changed`, of which `reshaped`
    /// are those whose matter came or went (the rest only made another
    /// voxel); the rest is kept as `object`'s still. A field reads where
    /// there is matter, not what it is: a voxel made another (a torn
    /// tissue, a scorched one) forgets only the samples on it, which carry
    /// its material and tone. (Each tear of a lying body remade its 40 to
    /// 200 bricks' fields in the step: 4 to 11 ms.)
    pub fn forget(&mut self, object: &Object, changed: &[IVec3], reshaped: &[IVec3]) {
        let reshaped = self.with_columns(object, reshaped);
        if !reshaped.is_empty() {
            // (What is being made anew or ahead is of the matter before
            // this change.)
            self.keep_ahead(true);
            self.settle();
        }
        // Brick k's field reads the voxels from `k·BRICK − pad` to
        // `k·BRICK + BRICK + pad` (its kept ones and the margin round them).
        for key in near(&reshaped, stale(&self.kernel)) {
            if let Some(slot) = self.index.remove(&key) {
                self.free.extend(slot);
            }
        }
        self.forget_samples(changed, &reshaped);
        self.stamp = Some(object.stamp());
    }

    /// `reshaped` (voxels whose matter came or went), and where a
    /// bottomless object's lowest layer is among them, its column under
    /// each of those too: as far down as any brick's field reads it.
    fn with_columns(&self, object: &Object, reshaped: &[IVec3]) -> Vec<IVec3> {
        let mut out = reshaped.to_vec();
        if let Some(floor) = self.kernel.floor(object) {
            let under = (bricks_met(&self.kernel) + 1) * BRICK;
            out.extend(reshaped.iter().filter(|v| v.z == floor).flat_map(|v| {
                (1..=under)
                    .step_by(BRICK as usize)
                    .map(move |d| *v - IVec3::Z * d)
            }));
        }
        out
    }

    /// Forgets the samples near voxels `changed`: a brick's lie on voxels
    /// up to two past it, and are moved onto the surface by the fields
    /// round them, so where matter came or went (`reshaped`) as far as
    /// those read.
    fn forget_samples(&mut self, changed: &[IVec3], reshaped: &[IVec3]) {
        let pad = stale(&self.kernel);
        for key in near(reshaped, pad + 2).into_iter().chain(near(changed, 2)) {
            self.samples.remove(&key);
        }
    }

    /// Follows `object`'s voxels changed in place since it was last made
    /// from them (`Physics::object_mut`), as its log has them
    /// (`Object::since`): what was made near them forgotten (`forget`), the
    /// rest kept. Where its log does not reach back so far, nothing: all of
    /// it is forgotten when next asked (`sync`). A wall shot through was
    /// made again whole, every brick a contact read of it, each hit.
    pub fn follow(&mut self, object: &Object) {
        let Some((changed, reshaped)) = self.changes(object) else {
            return;
        };
        self.forget(object, &changed, &reshaped);
    }

    /// As `follow`, by `forget_later`, as a step begins (`Physics::step`).
    pub fn follow_later(&mut self, object: &Object) {
        let Some((changed, reshaped)) = self.changes(object) else {
            return;
        };
        // (Followed as a step begins, it is kept as the next begins.)
        self.remake_later(object, (&changed, &reshaped), 1);
    }

    /// `object`'s voxels changed since it was last made from them, and
    /// those of them whose matter came or went; none if its log does not
    /// reach back so far, or nothing changed.
    fn changes(&self, object: &Object) -> Option<(Vec<IVec3>, Vec<IVec3>)> {
        let stamp = self.stamp.filter(|s| *s != object.stamp())?;
        let changes = object.since(stamp)?;
        let (mut changed, mut reshaped) = (Vec::new(), Vec::new());
        for (p, was) in changes {
            let now = object.get(p);
            if now != was {
                changed.push(p);
            }
            if now.is_some() != was.is_some() {
                reshaped.push(p);
            }
        }
        Some((changed, reshaped))
    }

    /// As `forget`, but where the voxels whose matter changed (`reshaped`)
    /// were all taken away (a wound, a crushed voxel, a chip shot off a
    /// wall; the rest of `changed` made another), the fields they leave
    /// stale are kept until the next step and made anew off it meanwhile,
    /// from a copy of the part of the object they read as it is now
    /// (`settle` keeps them; a step later for each `REMADE_A_STEP` of
    /// them). Kept a step, a stale field reads matter where it was taken
    /// away (a hole felt a step late, as if still there), never none where
    /// there is matter: what meets is still kept apart. Made again at once,
    /// as they were asked, a rifle round through a lying body remade 40 to
    /// 140 bricks in the step (3 to 10 ms).
    pub fn forget_later(&mut self, object: &Object, changed: &[IVec3], reshaped: &[IVec3]) {
        self.remake_later(object, (changed, reshaped), 2);
    }

    /// `forget_later`, what it makes kept as the `steps`th step from now
    /// begins (and as many more as it has bricks to make for).
    fn remake_later(
        &mut self,
        object: &Object,
        (changed, reshaped): (&[IVec3], &[IVec3]),
        steps: u32,
    ) {
        let taken = reshaped.iter().all(|v| object.get(*v).is_none());
        let Some(pool) = REMAKERS.as_ref().filter(|_| taken && !reshaped.is_empty()) else {
            return self.forget(object, changed, reshaped);
        };
        let reshaped = self.with_columns(object, reshaped);
        // (What is being made ahead is of the matter before this change:
        // what is made of it is kept, to be made anew with the rest.)
        self.keep_ahead(true);
        // Those made that it leaves stale made anew; and with them, of a
        // small body, those of its ring (past that it has none) the
        // samples remade after them will ask that are not made yet (the
        // inside a wound opens), so that none is made in the step it is
        // kept. (Of a larger object, the still matter, only those made:
        // what no contact read of it is not read soon.) Meanwhile the
        // samples there are kept too: the stale surface whole, but for
        // those on voxels made another.
        let pad = stale(&self.kernel);
        let stale_near: Set<IVec3> = near(&reshaped, pad).into_iter().collect();
        let ring = self.small(object);
        let keys: Vec<IVec3> = match ring {
            Some(ring) => near(&reshaped, pad + 2 + BRICK)
                .into_iter()
                .filter(|k| {
                    within(*k, ring) && (stale_near.contains(k) || !self.index.contains_key(k))
                })
                .collect(),
            None => stale_near
                .into_iter()
                .filter(|k| self.index.contains_key(k))
                .collect(),
        };
        let made_other: Vec<IVec3> = changed
            .iter()
            .copied()
            .filter(|v| object.get(*v).is_some())
            .collect();
        self.forget_samples(&made_other, &[]);
        self.stamp = Some(object.stamp());
        // (Kept in the order of the edits: none before one made earlier.)
        let more = u32::try_from(keys.len() / REMADE_A_STEP).unwrap_or(u32::MAX);
        let earliest = self.pending.last().map_or(0, |r| r.left);
        let left = steps.saturating_add(more).max(earliest);
        if let Some(made) = self.build_off(pool, object, keys) {
            self.pending.push(Remaking {
                changed: reshaped,
                made,
                left,
            });
        }
    }

    /// The fields of `keys` made on `pool`, off the step, from copies of
    /// the parts of `object` they read, a copy for each box they gather
    /// into (`build::clusters`; and the floor of the whole): not one of
    /// all between them (a grenade's bricks across a room, 1.7 million
    /// voxels); none if there are none.
    fn build_off(
        &self,
        pool: &rayon::ThreadPool,
        object: &Object,
        keys: Vec<IVec3>,
    ) -> Option<std::sync::Mutex<std::sync::mpsc::Receiver<Built>>> {
        let r = IVec3::splat(bricks_read(&self.kernel).max(bricks_met(&self.kernel)) + 1);
        let parts: Vec<(Object, Vec<IVec3>)> = build::clusters(&keys, pad(&self.kernel))
            .into_iter()
            .map(|(lo, hi, own)| (object.crop((lo - r, hi + r + IVec3::ONE)), own))
            .collect();
        if parts.is_empty() {
            return None;
        }
        let kernel = Kernel {
            floor: self.kernel.floor(object),
            ..self.kernel.clone()
        };
        let (send, made) = std::sync::mpsc::sync_channel(1);
        pool.spawn(move || {
            let mut built: Built = parts
                .par_iter()
                .flat_map_iter(|(copy, keys)| build(copy, keys, &kernel))
                .collect();
            built.sort_unstable_by_key(|(k, _)| (k.z, k.y, k.x));
            let _ = send.send(built);
        });
        Some(std::sync::Mutex::new(made))
    }

    /// The fields of the first `most` of `keys` not made yet, nor being
    /// made, that may have any (matter within their reach) made off the
    /// step, from a copy of
    /// the part of `object` they read, and kept as a step begins once they
    /// are made: those a moving body is about to read (`Physics::step`).
    /// A field is what the voxels it reads make it, so one made ahead is
    /// the one made when asked; one asked before it is made is made then,
    /// as ever. (A chip or a dropped magazine sliding over the floor, or a
    /// limb flung against a wall, made 1 to 30 bricks of it at each step,
    /// each some 0.3 ms: 2 to 10 ms.)
    pub fn make_ahead(&mut self, object: &Object, keys: &[IVec3], most: usize) {
        // (Not past what its thread keeps up with: a step's worth begun
        // while one is still being made.)
        let Some(pool) = AHEAD.as_ref().filter(|_| self.ahead.len() < 2) else {
            return;
        };
        let r = bricks_met(&self.kernel);
        let asked: Set<IVec3> = self
            .ahead
            .iter()
            .flat_map(|(k, _)| k.iter().copied())
            .collect();
        // Those with no matter within reach kept as having none at once, as
        // they are made: not looked over again at each step (each looked
        // over with the 125 bricks round it).
        let mut made: Vec<IVec3> = Vec::new();
        for key in keys {
            if made.len() == most {
                break;
            }
            if self.index.contains_key(key) || asked.contains(key) {
                continue;
            }
            if matter_near(object, *key, r) {
                made.push(*key);
            } else {
                self.index.insert(*key, None);
            }
        }
        let keys = made;
        if let Some(made) = self.build_off(pool, object, keys.clone()) {
            self.ahead.push((keys, made));
        }
    }

    /// The least and the most brick (inclusive) that may have a field of
    /// `object`: its bricks' box, widened by the bricks that hold all the
    /// matter a field may have anything of. None if it has no matter.
    pub(crate) fn reached(&self, object: &Object) -> Option<(IVec3, IVec3)> {
        let (r, b) = (IVec3::splat(bricks_met(&self.kernel)), IVec3::splat(BRICK));
        let (lo, hi) = object.brick_bounds()?;
        Some((lo.div_euclid(b) - r, hi.div_euclid(b) - IVec3::ONE + r))
    }

    /// The fields made ahead (`make_ahead`) that are made kept, each where
    /// none is yet; with `drop_rest`, those not made yet given up (the
    /// object changed since their copy was taken).
    fn keep_ahead(&mut self, drop_rest: bool) {
        for (keys, made) in std::mem::take(&mut self.ahead) {
            let Ok(made) = made.into_inner() else {
                continue;
            };
            match made.try_recv() {
                Ok(built) => {
                    for (key, field) in built {
                        if !self.index.contains_key(&key) {
                            self.keep(key, field);
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) if !drop_rest => {
                    self.ahead.push((keys, std::sync::Mutex::new(made)));
                }
                Err(_) => {}
            }
        }
    }

    /// A step begins: the fields made ahead that are made kept
    /// (`make_ahead`); and the fields being made anew whose step it is
    /// (`forget_later`) kept (`settle`): each so at the step its edit set,
    /// however long it took, waited for if need be: the stale fields read
    /// meanwhile, and the work has the time between the steps (the game's
    /// own stages, its drawing).
    pub fn step_begins(&mut self) {
        self.keep_ahead(false);
        for r in &mut self.pending {
            r.left = r.left.saturating_sub(1);
        }
        let due = self.pending.iter().take_while(|r| r.left == 0).count();
        let later = self.pending.split_off(due);
        self.settle();
        self.pending = later;
    }

    /// Every field being made anew (`forget_later`) kept, in the order of
    /// the edits, each waited for if it is not made yet. If one could not
    /// be made, those it was for are forgotten (made again as they are
    /// asked).
    pub fn settle(&mut self) {
        let pad = stale(&self.kernel);
        for Remaking { changed, made, .. } in std::mem::take(&mut self.pending) {
            let made = made.into_inner().ok().and_then(|m| m.recv().ok());
            let keys = match &made {
                Some(made) => made.iter().map(|(k, _)| *k).collect(),
                None => near(&changed, pad),
            };
            for key in keys {
                if let Some(slot) = self.index.remove(&key) {
                    self.free.extend(slot);
                }
            }
            for (key, field) in made.into_iter().flatten() {
                self.keep(key, field);
            }
            for key in near(&changed, pad + 2) {
                self.samples.remove(&key);
            }
        }
    }

    /// The fields of `keys` not made yet made, and those alone: those
    /// within each `REMADE`³ block of bricks in passes over the boxes they
    /// gather into (`build::clusters`).
    pub fn make(&mut self, object: &Object, keys: &[IVec3]) {
        // A small body's all at once, the first time any is asked for: its
        // bricks and the ring round them (past that it has none,
        // `bricks_met`), in one pass, not a pass for each few asked for
        // (the margin each reads round its box is most of the work). Once
        // it holds fields, those an edit forgot are made as any are: a
        // wound or a dent remakes what is near it, not the whole body.
        let holds_none = self.fields.len() == self.free.len();
        if let Some(ring) = self.small(object).filter(|_| holds_none)
            && keys
                .iter()
                .any(|k| within(*k, ring) && !self.index.contains_key(k))
        {
            let all: Vec<IVec3> = boxed(ring.0, ring.1 + IVec3::ONE).collect();
            let made = formed(object.form(), &self.kernel, || {
                build(object, &all, &self.kernel)
            });
            for (key, made) in made.iter() {
                if !self.index.contains_key(key) {
                    self.keep(*key, made.clone());
                }
            }
        }
        let mut blocks: std::collections::BTreeMap<[i32; 3], Vec<IVec3>> = Default::default();
        for key in keys.iter().filter(|k| !self.index.contains_key(k)) {
            let block = key.div_euclid(IVec3::splat(REMADE)).to_array();
            let b = blocks.entry(block).or_default();
            if !b.contains(key) {
                b.push(*key);
            }
        }
        // (The blocks made at once, kept in their order.)
        let blocks: Vec<Vec<IVec3>> = blocks.into_values().collect();
        let kernel = &self.kernel;
        let built: Vec<_> = blocks
            .into_par_iter()
            .map(|b| build(object, &b, kernel))
            .collect();
        for (key, made) in built.into_iter().flatten() {
            if !self.index.contains_key(&key) {
                self.keep(key, made);
            }
        }
    }

    /// Every field `object` may have made now, and its bricks' samples:
    /// what a body met all over and often (a vehicle: its seats, its
    /// underside, what it is driven into) is made once, when it is made,
    /// not some thousands of bricks in the step it is first met.
    pub fn make_all(&mut self, object: &Object) {
        let Some((lo, hi)) = object.brick_bounds() else {
            return;
        };
        let (b, r) = (IVec3::splat(BRICK), IVec3::splat(bricks_met(&self.kernel)));
        let (lo, hi) = (lo.div_euclid(b), hi.div_euclid(b));
        let ring: Vec<IVec3> = boxed(lo - r, hi + r).collect();
        self.make(object, &ring);
        let own: Vec<IVec3> = boxed(lo, hi).filter(|k| object.has_brick(*k)).collect();
        self.make_samples(object, &own);
    }

    /// The bricks of `object` that may have a field, from the least to the
    /// most, if it is a small moving body's: no more than `SMALL` of them (a
    /// person's segment, a rifle at its finer voxels; not a vehicle, nor a
    /// static body, made as it is met).
    fn small(&self, object: &Object) -> Option<(IVec3, IVec3)> {
        let r = IVec3::splat(bricks_met(&self.kernel));
        let (lo, hi) = object.brick_bounds()?;
        let b = IVec3::splat(BRICK);
        let ring = (lo.div_euclid(b) - r, hi.div_euclid(b) - IVec3::ONE + r);
        let n = (ring.1 - ring.0 + IVec3::ONE)
            .as_i64vec3()
            .element_product();
        (self.kernel.true_size && !self.kernel.held && n <= SMALL).then_some(ring)
    }

    /// What it made since this was last asked.
    pub fn take_made(&mut self) -> Made {
        std::mem::take(&mut self.made)
    }

    /// Brick `key`'s field (or none) kept; gives its place.
    fn keep(&mut self, key: IVec3, made: Option<Field>) -> Option<u32> {
        self.made.fields += 1;
        let slot = made.map(|f| {
            let near = Near::new(&f, &self.kernel);
            match self.free.pop() {
                Some(i) => {
                    if let Some(at) = self.fields.get_mut(i as usize) {
                        **at = f;
                    }
                    if let Some(at) = self.nears.get_mut(i as usize) {
                        *at = near;
                    }
                    i
                }
                None => {
                    self.fields.push(Box::new(f));
                    self.nears.push(near);
                    self.fields.len() as u32 - 1
                }
            }
        });
        self.index.insert(key, slot);
        slot
    }

    /// Brick `key`'s field's place, made if it isn't yet.
    fn slot_of(&mut self, object: &Object, key: IVec3) -> Option<u32> {
        if let Some(slot) = self.index.get(&key) {
            return *slot;
        }
        let made = build(object, &[key], &self.kernel)
            .into_iter()
            .next()
            .and_then(|(_, f)| f);
        self.keep(key, made)
    }

    /// How far point `p` (the object's frame, in voxels) is outside the
    /// object's smoothed surface (voxels; inside, less than nought, read to
    /// `deepest` at most), and the surface's outward normal there; none
    /// where the field says nothing (far out, or deep inside).
    pub fn probe(&mut self, object: &Object, p: Vec3) -> Option<(f32, Vec3)> {
        let (key, local, f) = locate(p);
        let slot = self.slot_of(object, key)?;
        let (sep, out, _) = read(
            self.fields.get(slot as usize)?,
            &self.kernel,
            local,
            f,
            f32::INFINITY,
        )?;
        (out != Vec3::ZERO).then_some((sep, out))
    }

    /// Sets `table` to the bricks from `lo` to `hi` (inclusive), none
    /// looked up yet; if there are too many, to none (each probe looks its
    /// own up).
    pub fn table(&self, (lo, hi): (IVec3, IVec3), table: &mut Table) {
        table.lo = lo;
        table.dims = (hi - lo + IVec3::ONE).max(IVec3::ZERO);
        if table.dims.as_i64vec3().element_product() > i64::from(TABLED) {
            table.dims = IVec3::ZERO;
        }
        table.slots.clear();
        table
            .slots
            .resize(table.dims.element_product() as usize, UNKNOWN);
    }

    /// Whether a probe within the bricks from `lo` to `hi` (inclusive) may
    /// read anything: false if none of them has a field, nor has matter near
    /// enough to make one (each such brick kept as having none, and none
    /// made).
    pub fn may_meet(&mut self, object: &Object, range: (IVec3, IVec3)) -> bool {
        let mut none = Vec::new();
        let meets = self.meets(object, range, &mut none);
        for key in none {
            self.index.insert(key, None);
        }
        meets
    }

    /// As `probe` (and whether it reads a thin part: `Reading`), its
    /// brick's field found through `table`, and none where it is `beyond`
    /// (voxels) or farther out; but if `make` is false and its brick's
    /// field is not made yet, none at all.
    pub fn probe_through(
        &mut self,
        object: &Object,
        table: &mut Table,
        (p, beyond): (Vec3, f32),
        make: bool,
    ) -> Option<Option<Reading>> {
        let (key, local, f) = locate(p);
        let slot = self.slot_through(object, table, key, make)?;
        self.read_slot(slot, (local, f), beyond)
    }

    /// What field `slot` (`NONE`: none) reads at `f` past its voxel `local`
    /// (`probe_through`).
    fn read_slot(
        &self,
        slot: u32,
        (local, f): (IVec3, Vec3),
        beyond: f32,
    ) -> Option<Option<Reading>> {
        if slot == NONE {
            return Some(None);
        }
        let field = self.fields.get(slot as usize)?;
        // (Where it reads nothing that near throughout, read nothing.)
        if field
            .fine
            .get(Fine::of(local))
            .is_some_and(|n| *n > beyond + LEEWAY)
        {
            return Some(None);
        }
        Some(read(field, &self.kernel, local, f, beyond))
    }

    /// Brick `key`'s field's place, found through `table` (`NONE`: it has
    /// none); none if it is not made yet, unless `make`.
    fn slot_through(
        &mut self,
        object: &Object,
        table: &mut Table,
        key: IVec3,
        make: bool,
    ) -> Option<u32> {
        if let Some(slot) = self.slot_made(table, key) {
            return Some(slot);
        }
        if !make {
            return None;
        }
        let slot = self.slot_of(object, key).unwrap_or(NONE);
        if let Some(at) = table.slot(key) {
            *at = slot;
        }
        Some(slot)
    }

    /// Brick `key`'s field's place, found through `table` (`NONE`: it has
    /// none); none if it is not made yet.
    fn slot_made(&self, table: &mut Table, key: IVec3) -> Option<u32> {
        let look = || self.index.get(&key).map(|slot| slot.unwrap_or(NONE));
        match table.slot(key) {
            Some(slot) => {
                if *slot == UNKNOWN {
                    *slot = look()?;
                }
                Some(*slot)
            }
            None => look(),
        }
    }

    /// Whether every probe of a point in the box from `lo` to `hi` (the
    /// object's frame, in voxels) reads nothing nearer than `beyond`
    /// (voxels), by the fields made already (`Near`), found
    /// through `table`; false if a field there is not made yet.
    pub fn none_nearer(&self, table: &mut Table, (lo, hi): (Vec3, Vec3), beyond: f32) -> bool {
        if !(lo.is_finite() && hi.is_finite()) {
            return false;
        }
        // The voxels below the points there (and a hair round, for the
        // rounding of the points themselves).
        let below = |p: Vec3| (p - Vec3::splat(0.5)).floor().as_ivec3();
        let (lo, hi) = (
            below(lo - Vec3::splat(LEEWAY)),
            below(hi + Vec3::splat(LEEWAY)),
        );
        let far = |least: f32| least > beyond + LEEWAY;
        for key in boxed(lo >> BRICK_SHIFT, (hi >> BRICK_SHIFT) + IVec3::ONE) {
            let Some(slot) = self.slot_made(table, key) else {
                return false;
            };
            if slot == NONE {
                continue;
            }
            let Some(near) = self.nears.get(slot as usize) else {
                return false;
            };
            if far(near.least) {
                continue;
            }
            // Its eighths there.
            let eighth = |p: IVec3| (p - key * BRICK).clamp(IVec3::ZERO, IVec3::splat(BRICK - 1));
            for e in boxed(eighth(lo) / HALF, eighth(hi) / HALF + IVec3::ONE) {
                if !near
                    .eighths
                    .get(Eighths::of(e * HALF))
                    .is_some_and(|n| far(*n))
                {
                    return false;
                }
            }
        }
        true
    }

    /// The brick whose field a probe of point `p` (the object's frame, in
    /// voxels) reads.
    pub fn brick_of(p: Vec3) -> IVec3 {
        locate(p).0
    }

    /// Whether brick `key`'s samples are made.
    pub fn has_samples(&self, key: IVec3) -> bool {
        self.samples.contains_key(&key)
    }

    /// Brick `key`'s samples, if they are made.
    pub fn made(&self, key: IVec3) -> Option<&Samples> {
        self.samples.get(&key)
    }
}

/// The most bricks a small body's fields are made over at once.
const SMALL: i64 = 1024;

/// A small body's fields made once (its ring of bricks' fields), by its
/// form and the averaging they were made by: identical bodies (each person's
/// thigh, each rifleman's rifle: one form dressed or loaded differently)
/// share them. The same fields as made again (what is made when must not
/// change what is met), so what is kept and for how long is free.
type Formed = std::sync::Arc<Vec<(IVec3, Option<Field>)>>;
/// Each form's (its form, its averaging's spread, whether true to size,
/// and whether held to its voxels).
type Forms = Map<(u64, u32, bool, bool), Formed>;
static FORMS: std::sync::LazyLock<std::sync::Mutex<Forms>> =
    std::sync::LazyLock::new(Default::default);
/// Form numbers in a checkpoint may have belonged to different geometry
/// in this process. Only called between worlds, before any fields are built.
pub(crate) fn forget_forms() {
    if let Ok(mut forms) = FORMS.lock() {
        forms.clear();
    }
}

/// The most bricks kept so (some 6 KB each): past it, all let go.
const FORMED: usize = 8192;

/// The fields `make` makes of the small body of form `form`, made by
/// `kernel`: kept, or made and kept.
fn formed(
    form: u64,
    kernel: &Kernel,
    make: impl FnOnce() -> Vec<(IVec3, Option<Field>)>,
) -> Formed {
    let key = (form, kernel.spread.to_bits(), kernel.true_size, kernel.held);
    if let Some(made) = FORMS.lock().ok().and_then(|forms| forms.get(&key).cloned()) {
        return made;
    }
    let made = std::sync::Arc::new(make());
    if let Ok(mut forms) = FORMS.lock() {
        if forms.values().map(|f| f.len()).sum::<usize>() + made.len() > FORMED {
            forms.clear();
        }
        forms.insert(key, made.clone());
    }
    made
}

/// Whether brick `key` is within the box from `lo` to `hi` (inclusive).
fn within(key: IVec3, (lo, hi): (IVec3, IVec3)) -> bool {
    key.cmpge(lo).all() && key.cmple(hi).all()
}

/// The bricks within `r` of one, itself among them.
fn around(r: i32) -> impl Iterator<Item = IVec3> {
    boxed(IVec3::splat(-r), IVec3::splat(r + 1))
}

/// Whether any of `object`'s bricks is within `r` bricks of brick `key`:
/// each of its few bricks asked, or each brick round `key`, the fewer.
pub(crate) fn matter_near(object: &Object, key: IVec3, r: i32) -> bool {
    let round = (2 * r + 1).pow(3) as usize;
    if object.bricks_len() < round {
        object
            .brick_keys()
            .any(|k| (k - key).abs().max_element() <= r)
    } else {
        around(r).any(|e| object.has_brick(key + e))
    }
}

/// The margin round a brick its field reads (voxels), averaged `reach`
/// round: the average's reach about each voxel to within `THIN_REACH` and
/// one of the brick's kept ones (thin parts' distances are kept that far).
fn pad(kernel: &Kernel) -> i32 {
    let reach = kernel.reach();
    let curving = (kernel.curving.len() as i32 - 1) / 2;
    let curvature = if kernel.true_size {
        curving + 2 + LEAST_REACH
    } else {
        0
    };
    (THIN_REACH + 1).max(curvature) + reach
}

/// How far from a changed voxel (voxels) a brick's field is forgotten
/// (`Shape::forget`): where the change moves what it reads by more than a
/// hair. A field reads its average `pad` round, but a Gaussian's weight
/// past 2.5 of its spreads is some 1 % of it, and a body's curvature,
/// averaged again, says little past 2 of that averaging's spreads and the
/// least taken round it; kept past that, a field reads within a hundredth
/// of a voxel of one made anew (`an_edited_field_reads_as_one_made_anew`).
/// A changed voxel forgets some 3³ bricks, not 5³.
fn stale(kernel: &Kernel) -> i32 {
    let average = (2.5 * kernel.spread).ceil() as i32;
    let curvature = (2.0 * CURVE_SPREAD).ceil() as i32 + LEAST_REACH;
    (average + if kernel.true_size { curvature } else { 0 }).min(pad(kernel))
}

/// How many bricks round one a field averaged by `kernel` reads.
fn bricks_read(kernel: &Kernel) -> i32 {
    (pad(kernel) + BRICK).div_euclid(BRICK)
}

/// How many bricks round one hold all the matter that may give its field
/// anything: the average reaches `reach` voxels, a thin part's distance
/// `THIN_REACH`, from its kept voxels (the margin the box's pass reads past
/// that only shapes values there are none of).
fn bricks_met(kernel: &Kernel) -> i32 {
    (kernel.reach().max(THIN_REACH) + BRICK).div_euclid(BRICK)
}

/// The bricks whose kept voxels are within `reach` of any of `changed`,
/// each once, in order. (The changed voxels' box within each brick
/// expanded once: a crush changes thousands of voxels in a few bricks.)
fn near(changed: &[IVec3], reach: i32) -> Vec<IVec3> {
    let b = IVec3::splat(BRICK);
    let mut boxes: Map<IVec3, (IVec3, IVec3)> = Map::default();
    for v in changed {
        let held = boxes.entry(v.div_euclid(b)).or_insert((*v, *v));
        *held = (held.0.min(*v), held.1.max(*v));
    }
    let mut keys: Vec<[i32; 3]> = boxes
        .into_values()
        .flat_map(|(lo, hi)| {
            // From the least k with k·BRICK + BRICK ≥ lo − reach to the most
            // with k·BRICK ≤ hi + reach.
            let first = (lo - b - IVec3::splat(reach) + IVec3::splat(BRICK - 1)).div_euclid(b);
            boxed(first, (hi + IVec3::splat(reach)).div_euclid(b) + IVec3::ONE)
        })
        .map(|k| k.to_array())
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys.into_iter().map(IVec3::from_array).collect()
}

/// How far round a voxel the least curvature is taken (voxels).
const LEAST_REACH: i32 = 1;

/// The farthest the averaged surface is moved back to the true one
/// (voxels): past it, first order says nothing.
const MOST_SHIFT: f32 = 1.5;

/// Every cell of the box from `lo` to (not) `hi`, z, then y, then x.
pub(crate) fn boxed(lo: IVec3, hi: IVec3) -> impl Iterator<Item = IVec3> {
    (lo.z..hi.z).flat_map(move |z| {
        (lo.y..hi.y).flat_map(move |y| (lo.x..hi.x).map(move |x| IVec3::new(x, y, z)))
    })
}

#[cfg(test)]
mod tests;
