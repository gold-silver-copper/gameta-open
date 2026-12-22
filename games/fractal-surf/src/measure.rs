//! How good a world is for surfing, measured with no window and no GPU
//! (`fractal-surf --measure-worlds`): round where a seed's world starts a
//! player, within a reach (`REACH` m by default), the finest chunks the
//! game builds there (2 m cells, the ones the body collides with) are
//! meshed on the CPU as the game meshes them, and
//!
//! - their drawn area is weighed: all of it, and the part in the surf band
//!   (a face 45.6 to 65 degrees from level: under `body::STANDABLE` it is
//!   not ground, and past `BAND_STEEPEST` a face is more wall than ramp);
//! - stretches to surf are found on faces in the band (along their level
//!   lines, as `place`'s test of real faces finds them) and a scripted
//!   surfer rides them from 600 and 1000 u/s, for up to `RIDE_SECS`, in
//!   both of the game's ways to surf (`MODES`): CS:S as it is, the
//!   default, and with surf everything's assists;
//! - the shape's fine detail is weighed, outside the band and inside it
//!   (`Tally`).
//!
//! The same seed gives the same numbers: the chunks are a function of
//! their key, the field is asked from one view (made first, round the
//! spawn), and every sum is taken in the same order however many threads
//! did the work.

use crate::body::surfer::{level, off, steer};
use crate::body::{Body, Convars, STANDABLE, Solid, Trace};
use crate::collide::Collider;
use crate::hook::M;
use crate::place::{units_from, world_of};
use glam::{DVec3, IVec3, Vec3};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use world_gen::art::ColoredMesh;
use world_cpu::Cpu;
use world_gen::content::{ALL_BIOME_KITS, BiomeKit};
use world_gen::explore::{Chosen, ChunkKey, Lens, WorldMap, WorldService, spawn_near};

/// How far round the spawn the world is measured by default, metres.
pub const REACH: f64 = 300.0;
/// The stretches ridden by default (each from both `SPEEDS`), spread
/// evenly through them from the longest.
pub const RIDES: usize = 64;
/// The longest a ride is followed, seconds: long enough that a ride ends
/// by leaving its face, stopping or standing, and those that reach it are
/// counted (`End::Lasted`).
const RIDE_SECS: f32 = 30.0;
/// The speeds a ride starts at along the level line, u/s.
const SPEEDS: [f32; 2] = [600.0, 1000.0];
/// Off every face this long (s), a ride has left the face: shorter, it
/// is a hop off a crest that lands back on it.
const LEAVE: f32 = 0.25;
/// A ride whose speed along the face's level line falls under this share
/// of the speed it began at is stopped.
const STOPPED: f32 = 0.5;
/// The steepest face in the surf band, degrees from level: past it a face
/// is more wall than ramp.
const BAND_STEEPEST: f32 = 65.0;
/// The faces a stretch is looked for from, degrees from level: a degree
/// inside the band at either end, so the face a seed finds (which may lean
/// a little from its triangle) is still in the band.
const SEED_BAND: (f32, f32) = (47.0, 64.0);
/// The two ways the game surfs, by name: CS:S as it is (the default,
/// `Convars::surf`), and with surf everything's assists.
pub const MODES: [(&str, bool); 2] = [("purist", false), ("everything", true)];
/// The game's opening view (`app::enter_world`): the spawn is chosen for
/// what it sees.
const LENS: Lens = Lens {
    tall: 1.431_17,
    wide: 16.0 / 9.0,
};

/// Whether a face whose unit normal's up part is `ny` is in the surf
/// band: too steep to stand on, and no steeper than `BAND_STEEPEST`.
fn in_band(ny: f32) -> bool {
    (BAND_STEEPEST.to_radians().cos()..STANDABLE).contains(&ny)
}

/// Where the meshes come from: a world's field, or a test's.
pub trait Ground: Sync {
    /// Chunk `key`'s mesh, metres from its corner (`None`: no surface).
    fn mesh(&self, key: ChunkKey) -> Result<Option<ColoredMesh>, String>;
}

/// A seed's world, as the game meshes it on the CPU.
struct World {
    map: WorldMap,
    cpu: Cpu,
}

impl Ground for World {
    fn mesh(&self, key: ChunkKey) -> Result<Option<ColoredMesh>, String> {
        Ok(self.cpu.chunk(&self.map, key)?.mesh)
    }
}

/// The geometry of a mesh, summed: area, and its fine detail, outside the
/// surf band and inside it.
///
/// The fine detail is how far each triangle's normal leans from the mean
/// normal of the surface within `FINE_REACH` of it, averaged by area
/// (degrees). A large form barely leans within that reach; ornament,
/// crevices, small folds and bumps do, at whatever size the form round
/// them is built.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// m², all, and in the band.
    pub area: f64,
    pub band: f64,
    /// Σ lean from the surface round it × area (rad m²), outside and inside
    /// the band.
    pub lean_out: f64,
    pub lean_in: f64,
}

/// How far round a triangle the surface it leans from is taken, metres.
pub const FINE_REACH: f32 = 6.0;

impl Tally {
    fn add(&mut self, o: &Tally) {
        self.area += o.area;
        self.band += o.band;
        self.lean_out += o.lean_out;
        self.lean_in += o.lean_in;
    }

    /// Fine detail (degrees) outside the band and inside it.
    pub fn fine_out(&self) -> f64 {
        (self.lean_out / (self.area - self.band).max(1e-9)).to_degrees()
    }

    pub fn fine_in(&self) -> f64 {
        (self.lean_in / self.band.max(1e-9)).to_degrees()
    }

    /// The share of the area in the band.
    pub fn share(&self) -> f64 {
        self.band / self.area.max(1e-9)
    }

    /// The tally of a mesh's own triangles: those whose middle `own` (a
    /// point of the mesh) says are its. (A chunk's mesh reaches into its
    /// neighbours': each triangle is theirs or its.)
    pub fn of(mesh: &ColoredMesh, own: impl Fn(Vec3) -> bool) -> Tally {
        let mut t = Tally::default();
        // Each triangle's unit normal (zero if it has no area), whether it
        // is in the band, its middle and its area, and the triangles by the
        // cube of `FINE_REACH` their middle is in.
        let mut tris: Vec<(Vec3, bool, Vec3, f32)> = Vec::new();
        let mut cubes: HashMap<IVec3, Vec<usize>> = HashMap::new();
        for (i, [a, b, c]) in mesh.corners().enumerate() {
            let cross = (b - a).cross(c - a);
            let area = 0.5 * cross.length();
            let n = cross.normalize_or_zero();
            let band = in_band(n.y);
            let middle = (a + b + c) / 3.0;
            tris.push((n, band, middle, area));
            cubes
                .entry((middle / FINE_REACH).floor().as_ivec3())
                .or_default()
                .push(i);
            if area > 0.0 && own(middle) {
                t.area += f64::from(area);
                if band {
                    t.band += f64::from(area);
                }
            }
        }
        // Each own triangle's lean from the surface round it.
        for &(n, band, middle, area) in &tris {
            if area <= 0.0 || n == Vec3::ZERO || !own(middle) {
                continue;
            }
            let home = (middle / FINE_REACH).floor().as_ivec3();
            let mut round = Vec3::ZERO;
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let Some(near) = cubes.get(&(home + IVec3::new(dx, dy, dz))) else {
                            continue;
                        };
                        for &(nj, _, m, a) in near.iter().filter_map(|j| tris.get(*j)) {
                            if m.distance(middle) <= FINE_REACH {
                                round += nj * a;
                            }
                        }
                    }
                }
            }
            let round = round.normalize_or_zero();
            if round == Vec3::ZERO {
                continue;
            }
            let lean = f64::from(n.cross(round).length().atan2(n.dot(round))) * f64::from(area);
            if band {
                t.lean_in += lean;
            } else {
                t.lean_out += lean;
            }
        }
        t
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The finest chunks of a ground, built when first met and kept, as one
/// solid in the body's units from `origin` (metres): what the body meets
/// in play wherever it is.
struct Finest<'g, G: Ground> {
    ground: &'g G,
    origin: DVec3,
    built: Mutex<HashMap<IVec3, Option<Arc<Collider>>>>,
    /// The first chunk that could not be built.
    failed: Mutex<Option<String>>,
}

impl<'g, G: Ground> Finest<'g, G> {
    fn new(ground: &'g G, origin: DVec3) -> Self {
        Finest {
            ground,
            origin,
            built: Mutex::new(HashMap::new()),
            failed: Mutex::new(None),
        }
    }

    fn key(at: IVec3) -> ChunkKey {
        ChunkKey { level: 0, at }
    }

    /// Chunk `at`'s mesh, its collider kept.
    fn build(&self, at: IVec3) -> Option<ColoredMesh> {
        let key = Self::key(at);
        let mesh = match self.ground.mesh(key) {
            Ok(m) => m,
            Err(e) => {
                lock(&self.failed).get_or_insert(format!("chunk {at}: {e}"));
                None
            }
        };
        let collider = mesh.as_ref().map(|m| Arc::new(Collider::of(m, key.cell())));
        lock(&self.built).entry(at).or_insert(collider);
        mesh
    }

    fn collider(&self, at: IVec3) -> Option<Arc<Collider>> {
        if let Some(c) = lock(&self.built).get(&at) {
            return c.clone();
        }
        self.build(at);
        lock(&self.built).get(&at).cloned().flatten()
    }

    /// Chunk `at`'s corner, units from the origin.
    fn corner(&self, at: IVec3) -> Vec3 {
        units_from(self.origin, Self::key(at).corner())
    }
}

impl<G: Ground> Solid for Finest<'_, G> {
    fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        let b = a + delta;
        let world = |p: Vec3| world_of(self.origin, p);
        let (lo, hi) = (
            world(a.min(b) + mins - Vec3::ONE),
            world(a.max(b) + maxs + Vec3::ONE),
        );
        // A chunk's mesh reaches a cell before its corner and two past
        // its far face.
        let margin = DVec3::splat(f64::from(Self::key(IVec3::ZERO).cell()) * 2.0);
        let hits = ChunkKey::spanning(lo - margin, hi + margin, 0).filter_map(|key| {
            let c = self.collider(key.at)?;
            Some(c.trace(a - self.corner(key.at), delta, mins, maxs))
        });
        let best = hits.fold(Trace::clear(b), Trace::nearer);
        Trace {
            end: a + delta * best.fraction,
            ..best
        }
    }
}

/// `f` of every item, on `threads` threads (the caller's among them; two
/// at least), in the items' order.
fn par_map<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    f: impl Fn(&T) -> R + Sync,
) -> Result<Vec<R>, String> {
    let helpers = work::Budget::of(threads.saturating_sub(1));
    work::par_map(items, &helpers, f)
        .into_iter()
        .collect::<Result<_, _>>()
        .map_err(|_| "a measuring thread failed".to_owned())
}

/// A stretch of drawn surface that can be surfed: a place on a face
/// (units), the face's normal there, which way along its level line (1 or
/// -1) and how far (m) the face goes on that way.
#[derive(Clone, Copy, Debug)]
struct Stretch {
    at: Vec3,
    n: Vec3,
    dir: f32,
    len: f32,
}

/// The stretches from `seeds` (a place on a triangle in `SEED_BAND`,
/// units, and its normal; one in every 4 m): as `place`'s
/// test finds them, the drawn face is looked for along the normal, then
/// followed along its level line a metre at a time, both ways, for as long
/// as it is there and in the surf band, to 130 m; 30 m of that is a
/// stretch. Unlike the test's, the line followed bends with the face:
/// each metre goes along the level line of the face found at the last
/// (and the face may turn by up to 20 degrees in that metre), so a broad
/// curved face (a tower's side) is a stretch as long as it is, not only
/// as far as its first triangle's straight line stays on it. The longest
/// first.
fn stretches<W: Solid + Sync>(
    w: &W,
    seeds: &[(Vec3, Vec3)],
    threads: usize,
) -> Result<Vec<Stretch>, String> {
    // The drawn face at `p`, looked for along `n`: its normal, and where
    // the ball looking for it stopped.
    let face = |p: Vec3, n: Vec3| {
        let ball = Vec3::splat(2.0);
        let t = w.trace(p + n * 60.0, -n * 120.0, -ball, ball);
        (t.fraction < 1.0 && !t.start_solid).then_some((t.normal, t.end))
    };
    let found = par_map(seeds, threads, |&(p, n)| {
        let mut out = Vec::new();
        let Some((m, at)) = face(p, n).filter(|(m, _)| m.dot(n) >= 0.99) else {
            return out;
        };
        for dir in [1.0, -1.0] {
            let (mut q, mut m) = (at, m);
            let mut len = 0.0;
            for k in 1..=130 {
                let step = level(m) * dir;
                let Some((next, end)) = face(q + step * M, m) else {
                    break;
                };
                if !in_band(next.y) || next.dot(m) < 0.94 || (level(next) * dir).dot(step) <= 0.0 {
                    break;
                }
                (q, m) = (end, next);
                len = k as f32;
            }
            if len >= 30.0 {
                out.push(Stretch { at: p, n, dir, len });
            }
        }
        out
    })?;
    let key = |v: Vec3| v.to_array().map(f32::to_bits);
    let mut out: Vec<Stretch> = found.into_iter().flatten().collect();
    out.sort_by(|a, b| {
        b.len
            .total_cmp(&a.len)
            .then(key(a.at).cmp(&key(b.at)))
            .then(b.dir.total_cmp(&a.dir))
    });
    Ok(out)
}

/// How a ride ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Still on the face after `RIDE_SECS`.
    Lasted,
    /// Off every face for `LEAVE`.
    Left,
    /// Its speed along the face's level line fell under `STOPPED` of the
    /// start's.
    Stopped,
    /// Came to stand on ground.
    Stood,
    /// Never came onto the face (it left, or stood, before its first tick
    /// on one): on a face that curves away faster than the surfer can
    /// turn at that speed, or that is not there. Such a ride is counted,
    /// and left out of the rides' lengths and speeds.
    Never,
}

/// One ride. Its unbroken part runs from the start to the last tick on a
/// face before it ended (`End`): `secs` and `metres` (the distance it
/// went across, along the level line more or less) are that part's.
#[derive(Clone, Copy, Debug)]
pub struct Ride {
    pub secs: f32,
    pub metres: f32,
    /// The share of its speed along the face's level line it keeps a
    /// second: `(v_end / v_start)^(1 / t)` over the unbroken part, `t`
    /// taken as a second at least (a ride broken sooner counts as one
    /// second's loss).
    pub kept: f32,
    pub end: End,
}

/// A scripted surfer rides stretch `s` from `speed` along its level line:
/// set 3 u off the face, its view held along the level line and the
/// strafe key into the face (`body::surfer::steer`).
fn ride<W: Solid + ?Sized>(w: &W, cv: &Convars, s: &Stretch, speed: f32) -> Ride {
    let dt = cv.interval();
    let mut b = Body::at(off(s.at, s.n, 3.0));
    b.vel = level(s.n) * s.dir * speed;
    let mut face = s.n;
    let (mut path, mut away) = (0.0f32, 0u32);
    let leave = (LEAVE / dt).round() as u32;
    // The last tick on a face: its number, the path so far, the speed.
    let mut last: Option<(u32, f32, f32)> = None;
    let mut end = End::Lasted;
    for tick in 1..=(RIDE_SECS / dt).round() as u32 {
        let from = b.pos;
        b.step(w, steer(face, b.vel), cv);
        let d = b.pos - from;
        path += Vec3::new(d.x, 0.0, d.z).length() / M;
        if b.ground.is_some() {
            end = End::Stood;
            break;
        }
        if let Some(m) = b.surf {
            face = m;
            away = 0;
            let along = b.vel.dot(level(m)).abs();
            last = Some((tick, path, along));
            if along < STOPPED * speed {
                end = End::Stopped;
                break;
            }
        } else {
            away += 1;
            if away > leave {
                end = End::Left;
                break;
            }
        }
    }
    let Some((ticks, metres, along)) = last else {
        return Ride {
            secs: 0.0,
            metres: 0.0,
            kept: 0.0,
            end: End::Never,
        };
    };
    let secs = ticks as f32 * dt;
    Ride {
        secs,
        metres,
        kept: (along / speed).powf(1.0 / secs.max(1.0)),
        end,
    }
}

/// What was measured round one spawn.
pub struct Measured {
    pub reach: f64,
    /// Finest chunks within reach, and those with a surface.
    pub chunks: usize,
    pub meshed: usize,
    pub tally: Tally,
    pub stretches: usize,
    /// The rides in each of the `MODES`.
    pub rides: [Vec<Ride>; 2],
}

/// Measures `ground` within `reach` m of `spawn` (metres), riding up to
/// `rides` of its stretches from each of the `SPEEDS` in each of the
/// `MODES`, on `threads`.
pub fn measure<G: Ground>(
    ground: &G,
    spawn: DVec3,
    reach: f64,
    rides: usize,
    threads: usize,
) -> Result<Measured, String> {
    let origin = (spawn / 256.0).round() * 256.0;
    let finest = Finest::new(ground, origin);
    let around = DVec3::splat(reach);
    let keys: Vec<IVec3> = ChunkKey::spanning(spawn - around, spawn + around, 0)
        .filter(|key| key.distance(spawn) <= reach)
        .map(|key| key.at)
        .collect();
    let (lo, hi) = (
        SEED_BAND.1.to_radians().cos(),
        SEED_BAND.0.to_radians().cos(),
    );
    let side = Finest::<G>::key(IVec3::ZERO).side() as f32;
    let per_chunk = par_map(&keys, threads, |&at| {
        let Some(mesh) = finest.build(at) else {
            return (Tally::default(), Vec::new(), false);
        };
        let key = Finest::<G>::key(at);
        let corner = key.corner();
        let own = |p: Vec3| {
            p.cmpge(Vec3::ZERO).all()
                && p.cmplt(Vec3::splat(side)).all()
                && (corner + p.as_dvec3()).distance(spawn) <= reach
        };
        let tally = Tally::of(&mesh, own);
        let units = finest.corner(at);
        let seeds: Vec<(Vec3, Vec3)> = mesh
            .corners()
            .filter_map(|[a, b, c]| {
                let n = (b - a).cross(c - a).normalize_or_zero();
                let p = (a + b + c) / 3.0;
                ((lo..hi).contains(&n.y) && own(p)).then_some((units + p * M, n))
            })
            .collect();
        (tally, seeds, true)
    })?;
    let mut tally = Tally::default();
    let mut seeds = Vec::new();
    let mut meshed = 0;
    for (t, s, m) in per_chunk {
        tally.add(&t);
        seeds.extend(s);
        meshed += usize::from(m);
    }
    // One seed in every 4 m, the same whichever chunk came first.
    let bits = |v: Vec3| v.to_array().map(f32::to_bits);
    seeds.sort_by_key(|(p, _)| bits(*p));
    let mut taken = HashSet::new();
    seeds.retain(|(p, _)| taken.insert((*p / (4.0 * M)).floor().as_ivec3()));
    let found = stretches(&finest, &seeds, threads)?;
    let step = (found.len() / rides.max(1)).max(1);
    let ridden: Vec<(Stretch, f32)> = found
        .iter()
        .step_by(step)
        .take(rides)
        .flat_map(|s| SPEEDS.map(|v| (*s, v)))
        .collect();
    let [purist, everything] = MODES.map(|(_, surf_everything)| {
        let cv = Convars {
            surf_everything,
            ..Convars::surf()
        };
        par_map(&ridden, threads, |(s, v)| ride(&finest, &cv, s, *v))
    });
    let rides = [purist?, everything?];
    if let Some(e) = lock(&finest.failed).take() {
        return Err(e);
    }
    Ok(Measured {
        reach,
        chunks: keys.len(),
        meshed,
        tally,
        stretches: found.len(),
        rides,
    })
}

/// Measures the world of `seed` round where it starts a player, every
/// region holding to `chosen` (one world, one growth: `Chosen`): its
/// measure, and the world it started in and how much that one's layout
/// was grown.
pub fn world(
    seed: u64,
    chosen: Chosen,
    reach: f64,
    rides: usize,
    threads: usize,
) -> Result<(Measured, BiomeKit, f32), String> {
    let map = WorldMap::chosen(seed, chosen);
    let spawn = spawn_near(
        &mut WorldService::new(Arc::new(Cpu::default())),
        &map,
        DVec3::ZERO,
        LENS,
    )?
    .ok_or("there is no place to stand near where this world starts")?;
    // The field asked from one view, round the spawn, whichever chunk a
    // thread asks first.
    let cpu = Cpu::default();
    cpu.seen(&map, spawn.at)?;
    let region = map.region_at(spawn.at - DVec3::Y * 2.0);
    let (kit, grow) = (region.kit, region.visit.grow);
    Ok((
        measure(&World { map, cpu }, spawn.at, reach, rides, threads)?,
        kit,
        grow,
    ))
}

/// The `q` quantile of `v` (sorted here; between two values, the share
/// of the way from one to the next), NaN for none.
fn quantile(mut v: Vec<f64>, q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    let at = v.len().saturating_sub(1) as f64 * q;
    let (i, f) = (at.floor() as usize, at - at.floor());
    match (v.get(i), v.get(i + 1)) {
        (Some(a), Some(b)) => a + (b - a) * f,
        (Some(a), None) => *a,
        _ => f64::NAN,
    }
}

/// A measure's numbers by name, in the order they are printed: the rides'
/// once for each of the `MODES`, their names ending in `_` and the mode's.
pub struct Summary(pub Vec<(String, f64)>);

/// The rides' numbers, by name, of one mode.
const RIDE_NUMBERS: [&str; 12] = [
    "rides",
    "longest_m",
    "longest_s",
    "median_m",
    "median_s",
    "kept_median",
    "kept_p10",
    "lasted",
    "left",
    "stopped",
    "stood",
    "never",
];

impl Summary {
    pub fn of(m: &Measured, secs: f64) -> Summary {
        let t = &m.tally;
        let mut out: Vec<(String, f64)> = [
            ("reach_m", m.reach),
            ("chunks", m.chunks as f64),
            ("meshed", m.meshed as f64),
            ("area_m2", t.area),
            ("band_m2", t.band),
            ("band_share", t.share()),
            ("stretches", m.stretches as f64),
            ("fine_out", t.fine_out()),
            ("fine_in", t.fine_in()),
            ("secs", secs),
        ]
        .map(|(n, v)| (n.to_owned(), v))
        .into();
        for ((mode, _), rides) in MODES.iter().zip(&m.rides) {
            // (Those never on a face are left out.)
            let of = |f: fn(&Ride) -> f32| {
                rides
                    .iter()
                    .filter(|r| r.end != End::Never)
                    .map(|r| f64::from(f(r)))
                    .collect::<Vec<_>>()
            };
            let ends = |e: End| rides.iter().filter(|r| r.end == e).count() as f64;
            let values = [
                rides.len() as f64,
                quantile(of(|r| r.metres), 1.0),
                quantile(of(|r| r.secs), 1.0),
                quantile(of(|r| r.metres), 0.5),
                quantile(of(|r| r.secs), 0.5),
                quantile(of(|r| r.kept), 0.5),
                quantile(of(|r| r.kept), 0.1),
                ends(End::Lasted),
                ends(End::Left),
                ends(End::Stopped),
                ends(End::Stood),
                ends(End::Never),
            ];
            for (n, v) in RIDE_NUMBERS.iter().zip(values) {
                out.push((format!("{n}_{mode}"), v));
            }
        }
        Summary(out)
    }

    fn get(&self, name: &str) -> f64 {
        self.0
            .iter()
            .find(|(n, _)| n == name)
            .map_or(f64::NAN, |(_, v)| *v)
    }

    /// Each number's median over `all`.
    pub fn median(all: &[Summary]) -> Summary {
        let names: Vec<String> = all
            .first()
            .map_or(Vec::new(), |s| s.0.iter().map(|(n, _)| n.clone()).collect());
        Summary(
            names
                .into_iter()
                .map(|n| {
                    let v = quantile(all.iter().map(|s| s.get(&n)).collect(), 0.5);
                    (n, v)
                })
                .collect(),
        )
    }

    /// One plain line.
    pub fn line(&self) -> String {
        let g = |n: &str| self.get(n);
        let mut line = format!(
            "reach {:.0} m ({:.0} chunks, {:.0} meshed): area {:.0} m2, in the band {:.0} m2 ({:.1} %); fine detail (deg) outside {:.2}, inside {:.2}; {:.0} stretches",
            g("reach_m"),
            g("chunks"),
            g("meshed"),
            g("area_m2"),
            g("band_m2"),
            g("band_share") * 100.0,
            g("fine_out"),
            g("fine_in"),
            g("stretches"),
        );
        for (mode, _) in MODES {
            let g = |n: &str| self.get(&format!("{n}_{mode}"));
            line += &format!(
                "; {mode}: {:.0} rides: longest {:.1} m, {:.2} s; median {:.1} m, {:.2} s; speed kept a second median {:.4}, p10 {:.4}; ends: {:.0} reached the {RIDE_SECS} s limit, {:.0} left, {:.0} stopped, {:.0} stood, {:.0} never on a face (left out)",
                g("rides"),
                g("longest_m"),
                g("longest_s"),
                g("median_m"),
                g("median_s"),
                g("kept_median"),
                g("kept_p10"),
                g("lasted"),
                g("left"),
                g("stopped"),
                g("stood"),
                g("never"),
            );
        }
        line + &format!("; {:.1} s", g("secs"))
    }

    /// One JSON object (NaN as null).
    pub fn json(&self, head: &str) -> String {
        let fields: Vec<String> = self
            .0
            .iter()
            .map(|(n, v)| {
                if v.is_finite() {
                    format!("\"{n}\":{v}")
                } else {
                    format!("\"{n}\":null")
                }
            })
            .collect();
        format!("{{{head}{}}}", fields.join(","))
    }
}

/// How `--measure-worlds` is asked.
const USAGE: &str = "--measure-worlds [--reach M] [--rides N] [--threads N] [--json] [--grow X] [--world NAME|all]... SEED...";

/// The world named `name` (its id, as `Geode` or `geode`), or every world
/// for `all`.
fn worlds_named(name: &str) -> Result<Vec<BiomeKit>, String> {
    let worlds = ALL_BIOME_KITS
        .iter()
        .copied()
        .filter(|k| k.world().is_some());
    if name == "all" {
        return Ok(worlds.collect());
    }
    let found: Vec<BiomeKit> = worlds
        .filter(|k| format!("{k:?}").eq_ignore_ascii_case(name))
        .collect();
    if found.is_empty() {
        return Err(format!("--world {name}: no such world"));
    }
    Ok(found)
}

/// `USAGE`: each seed's own world, or each world named in every region
/// (`--world`, repeated), each seed of each; every world's layout grown as
/// its own growth says (`Interior::grow`) or `--grow` times.
pub fn main(args: &[String]) -> Result<(), String> {
    let mut reach = REACH;
    let mut rides = RIDES;
    let mut threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let mut json = false;
    let mut grow: Option<f32> = None;
    let mut worlds = Vec::new();
    let mut seeds = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |what: &str| it.next().ok_or(format!("{a} {what}?"));
        match a.as_str() {
            "--reach" => reach = value("M")?.parse().map_err(|e| format!("--reach: {e}"))?,
            "--rides" => rides = value("N")?.parse().map_err(|e| format!("--rides: {e}"))?,
            "--threads" => threads = value("N")?.parse().map_err(|e| format!("--threads: {e}"))?,
            "--grow" => grow = Some(value("X")?.parse().map_err(|e| format!("--grow: {e}"))?),
            "--world" => worlds.extend(worlds_named(value("NAME")?)?),
            "--json" => json = true,
            s => seeds.push(s.parse::<u64>().map_err(|e| format!("seed {s}: {e}"))?),
        }
    }
    if seeds.is_empty() {
        return Err(USAGE.into());
    }
    // Fixed-radius islands need the authored separation. Validate the
    // entire request before measuring any kit, including --world all.
    if let Some(growth) = grow
        && (!growth.is_finite() || growth < 1.)
        && let Some(kit) = worlds.iter().find(|kit| kit.is_archipelago())
    {
        return Err(format!(
            "--grow {growth}: {kit:?} needs a finite island spacing factor of at least 1"
        ));
    }
    let kits: Vec<Option<BiomeKit>> = if worlds.is_empty() {
        vec![None]
    } else {
        worlds.into_iter().map(Some).collect()
    };
    let mut all = Vec::new();
    let mut objects = Vec::new();
    for kit in kits {
        for &seed in &seeds {
            let began = std::time::Instant::now();
            let chosen = Chosen { kit, grow };
            // A world with nowhere to stand round its start is said and
            // left out: the others are still measured.
            let (m, kit, grown) = match world(seed, chosen, reach, rides, threads) {
                Ok(measured) => measured,
                Err(e) => {
                    eprintln!("seed {seed} {kit:?}: {e}");
                    continue;
                }
            };
            let s = Summary::of(&m, began.elapsed().as_secs_f64());
            let name = format!("{kit:?}");
            let line = format!("seed {seed} {name} grow {grown}: {}", s.line());
            if json {
                eprintln!("{line}");
            } else {
                println!("{line}");
            }
            objects.push(s.json(&format!(
                "\"seed\":{seed},\"world\":\"{name}\",\"grow\":{grown},"
            )));
            all.push(s);
        }
    }
    let median = Summary::median(&all);
    let line = format!("median of {} measures: {}", all.len(), median.line());
    if json {
        eprintln!("{line}");
        println!(
            "{{\"seeds\":[\n{}\n],\n\"median\":{}}}",
            objects.join(",\n"),
            median.json("")
        );
    } else {
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_gen::explore::gpu::NO_WORLD;
    use world_gen::explore::mesher::{Local, Met, mesh};
    use world_gen::explore::service::Probe;

    /// A field (metres, in the world) round one chunk's corner.
    struct Round<'a, F>(&'a F, Vec3);

    impl<F: Fn(Vec3) -> f32> Local for Round<'_, F> {
        fn met(&self, p: Vec3, _cell: f32) -> Met {
            Met {
                probe: Probe {
                    d: (self.0)(p + self.1),
                    tone: 0.5,
                    glow: 0.0,
                },
                region: 0,
                other: NO_WORLD,
                share: 0.0,
            }
        }

        fn colour(&self, _paint: &Met, _ao: f32) -> [f32; 4] {
            [1.0; 4]
        }
    }

    /// A field as ground, meshed as the world is.
    struct Field<F>(F);

    impl<F: Fn(Vec3) -> f32 + Sync> Ground for Field<F> {
        fn mesh(&self, key: ChunkKey) -> Result<Option<ColoredMesh>, String> {
            Ok(mesh(&Round(&self.0, key.corner().as_vec3()), key.cell()).0)
        }
    }

    /// The tally of one chunk (at the world's corner) of a field.
    fn one(f: impl Fn(Vec3) -> f32 + Sync) -> Tally {
        let built = Field(f).mesh(ChunkKey {
            level: 0,
            at: IVec3::ZERO,
        });
        let Ok(Some(m)) = built else {
            return Tally::default();
        };
        Tally::of(&m, |p| {
            p.cmpge(Vec3::ZERO).all() && p.cmplt(Vec3::splat(32.0)).all()
        })
    }

    fn normal(deg: f32) -> Vec3 {
        let a = deg.to_radians();
        Vec3::new(a.sin(), a.cos(), 0.0)
    }

    /// On fields whose answers are known: a 55 degree plane is all in the
    /// band and has no detail; a flat floor has none in the band and no
    /// detail, and its area is the chunk's; a bumpy floor has detail; a
    /// sphere of radius 10 m has its area.
    #[test]
    fn known_shapes_measure_as_they_are() {
        let n = normal(55.0);
        let plane = one(move |p| (p - Vec3::splat(16.0)).dot(n));
        eprintln!("55 degree plane: {plane:?}");
        assert!(plane.share() > 0.99, "{plane:?}");
        assert!(plane.fine_out() < 0.5 && plane.fine_in() < 0.5, "{plane:?}");
        let floor = one(|p| p.y - 9.3);
        eprintln!("floor: {floor:?}");
        assert!(
            floor.band == 0.0 && (floor.area - 1024.0).abs() < 10.0,
            "{floor:?}"
        );
        assert!(floor.fine_out() < 0.01, "{floor:?}");
        let bumpy = one(|p| p.y - 9.3 - (p.x * 0.8).sin() * (p.z * 0.8).sin());
        assert!(
            bumpy.fine_out() > 3.0,
            "bumpy floor: fine detail {}",
            bumpy.fine_out()
        );
        let ball = one(|p| (p - Vec3::splat(16.0)).length() - 10.0);
        let area = 4.0 * std::f64::consts::PI * 100.0;
        eprintln!("ball: area {:.1} of {area:.1}", ball.area);
        assert!((ball.area / area - 1.0).abs() < 0.03, "{ball:?}");
        // The same bumps on a ball half again as large: the fine detail
        // stays with the larger form.
        let bumps = |p: Vec3| 0.4 * (p.x * 1.3).sin() * (p.y * 1.3).sin() * (p.z * 1.3).sin();
        let small = one(move |p| (p - Vec3::splat(16.0)).length() - 9.0 + bumps(p));
        let large = one(move |p| (p - Vec3::splat(16.0)).length() - 13.5 + bumps(p));
        let (fs, fl) = (
            small.fine_out() + small.fine_in(),
            large.fine_out() + large.fine_in(),
        );
        eprintln!("bumpy balls: fine detail {fs:.2} and {fl:.2} deg");
        assert!((fl / fs - 1.0).abs() < 0.25, "fine detail {fs} then {fl}");
    }

    /// A 55 degree plane is a stretch both ways along its level line, and
    /// is ridden both ways, in both modes, to the limit.
    #[test]
    fn a_55_degree_plane_is_a_stretch_and_a_ride_both_ways() {
        let spawn = DVec3::new(10.0, 20.0, 30.0);
        let n = normal(55.0);
        let at = spawn.as_vec3();
        let ground = Field(move |p: Vec3| (p - at).dot(n));
        let finest = Finest::new(&ground, spawn);
        let found = stretches(&finest, &[(Vec3::ZERO, n)], 1);
        assert!(found.is_ok(), "{:?}", found.as_ref().err());
        let found = found.unwrap_or_default();
        let dirs: Vec<f32> = found.iter().map(|s| s.dir).collect();
        assert!(dirs.contains(&1.0) && dirs.contains(&-1.0), "{found:?}");
        for surf_everything in [false, true] {
            let cv = Convars {
                surf_everything,
                ..Convars::surf()
            };
            for s in &found {
                let r = ride(&finest, &cv, s, 600.0);
                assert!(r.end == End::Lasted && r.kept > 0.99, "{s:?} {r:?}");
            }
        }
    }

    /// A 55 degree plane measured whole: all in the band, stretches as
    /// long as they are followed, and every ride in both modes lasts to
    /// the limit keeping its speed. A flat floor has no stretch and no
    /// ride.
    #[test]
    fn a_55_degree_plane_is_ridden_to_the_limit() {
        let spawn = DVec3::new(10.0, 20.0, 30.0);
        let n = normal(55.0);
        let at = spawn.as_vec3();
        let m = measure(&Field(move |p: Vec3| (p - at).dot(n)), spawn, 24.0, 3, 4);
        assert!(m.is_ok(), "{:?}", m.as_ref().err());
        let Ok(m) = m else {
            return;
        };
        let s = Summary::of(&m, 0.0);
        eprintln!("55 degree plane: {}", s.line());
        assert!(m.tally.share() > 0.99 && m.stretches > 10, "{}", s.line());
        for rides in &m.rides {
            assert_eq!(rides.len(), 6);
        }
        for r in m.rides.iter().flatten() {
            assert!(
                r.end == End::Lasted && r.secs > RIDE_SECS - 0.1 && r.kept > 0.99,
                "{r:?}"
            );
        }
        let m = measure(&Field(move |p: Vec3| p.y - 19.3), spawn, 24.0, 3, 4);
        assert!(m.is_ok(), "{:?}", m.as_ref().err());
        let Ok(m) = m else {
            return;
        };
        assert!(
            m.tally.band == 0.0 && m.stretches == 0 && m.rides.iter().all(Vec::is_empty),
            "{:?}",
            m.tally
        );
    }

    #[test]
    fn invalid_island_growth_rejects_the_whole_survey() {
        for kit in ["Gyroid", "Julia", "Apollonian", "Atlas", "Chasm", "all"] {
            for factor in ["0.5", "NaN", "inf"] {
                let args = ["--world", kit, "--grow", factor, "1"].map(String::from);
                let error = main(&args).unwrap_err();
                assert!(
                    error.contains("--grow") && error.contains(factor),
                    "{error}"
                );
            }
        }
    }

    /// Don't let the shared launch and lower waves stand in for the
    /// new families. Start the rides on the upper islands, away from
    /// both the spawn and the arch, on stretches found on the mesh.
    #[test]
    fn the_island_crowns_can_be_surfed() -> Result<(), String> {
        for kit in [BiomeKit::Gyroid, BiomeKit::Julia, BiomeKit::Apollonian] {
            let world = World {
                map: WorldMap::chosen(
                    311,
                    Chosen {
                        kit: Some(kit),
                        grow: None,
                    },
                ),
                cpu: Cpu::default(),
            };
            let mut ridden = false;
            for x in 1..=5 {
                let at = DVec3::new(f64::from(x * 224), 68., 72.);
                let m = measure(&world, at, 68., 8, 2)?;
                if m.rides
                    .iter()
                    .flatten()
                    .any(|r| r.secs > 1.0 && r.metres > 12.0)
                {
                    ridden = true;
                    break;
                }
            }
            assert!(ridden, "no sustained carve on {kit:?}");
        }
        Ok(())
    }
}
