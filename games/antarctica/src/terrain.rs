//! The land: the baked tiles on disk, loaded when first asked for and kept,
//! and the ground's height anywhere, as the data has it plus detail finer
//! than the data that never changes its shape.

use antarctica::tiles::blue::Blue;
use antarctica::tiles::flow::{At, Flow};
use antarctica::tiles::{Level, Tile};
use seed::Noise;
use seed::num::smoothstep;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};
use ::world::terrain::Memo;

type Key = (Level, i32, i32);

/// `m`, locked: a lock a thread died holding is taken as it was left (what
/// it guards here is whole after every statement).
pub fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
type Slot = Arc<OnceLock<Option<Arc<Tile>>>>;

/// A layer of files beside the heights (the flow, the blue ice): the tiles
/// it has, and those read so far, each read the first time it is wanted.
struct Layer<T> {
    have: HashSet<Key>,
    slots: Mutex<HashMap<Key, Read<T>>>,
}

/// A layer's tile once it has been read: itself, or none.
type Read<T> = Arc<OnceLock<Option<Arc<T>>>>;

impl<T> Layer<T> {
    fn new(have: HashSet<Key>) -> Layer<T> {
        Layer {
            have,
            slots: Mutex::new(HashMap::new()),
        }
    }

    /// The layer's tile `key`, read from `path` by `decode` the first time;
    /// `None` where it has none (or it would not read, which is said).
    fn get(
        &self,
        key: Key,
        path: impl FnOnce() -> PathBuf,
        decode: impl FnOnce(&[u8]) -> Result<T, String>,
    ) -> Option<Arc<T>> {
        if !self.have.contains(&key) {
            return None;
        }
        let slot = locked(&self.slots).entry(key).or_default().clone();
        slot.get_or_init(|| {
            let path = path();
            match std::fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|b| decode(&b))
            {
                Ok(t) => Some(Arc::new(t)),
                Err(e) => {
                    eprintln!("antarctica: {}: {e}", path.display());
                    None
                }
            }
        })
        .clone()
    }

    fn forget(&self, level: Level, keep: &mut impl FnMut(i32, i32) -> bool) {
        locked(&self.slots).retain(|k, _| k.0 != level || keep(k.1, k.2));
    }
}

pub struct Store {
    dir: PathBuf,
    have: HashSet<Key>,
    /// The 32 m tiles outside the repository, the ones fetched and baked as
    /// the walker goes ([`crate::stream`]): their folder ([`cache_dir`]) and
    /// the tiles it has that `dir` lacks, more as they arrive.
    full: Option<(PathBuf, RwLock<HashSet<Key>>)>,
    /// Each 32 m tile that arrived while the game runs, in order (how many
    /// have is the land's generation).
    arrived: Mutex<Vec<(i32, i32)>>,
    /// The kept tiles' epoch: held while tiles are published into
    /// [`Store::full_dir`] or it is cleared, and counted up by each clear,
    /// so a tile baked before a clear is never published after it.
    epoch: Mutex<u64>,
    slots: Mutex<HashMap<Key, Slot>>,
    /// The ice's flow, and where it is blue ice.
    flows: Layer<Flow>,
    blues: Layer<Blue>,
}

/// Where the 32 m tiles too many for the repository are kept, those fetched
/// as the walker goes among them ([`crate::stream`]; `crates/bake/bake32.sh`
/// bakes them too): `ANTARCTICA_DATA_FULL`, else `gameta-data/antarctica` in
/// `XDG_CACHE_HOME` (or `~/.cache`, [`window::cache_dir`]), the folder
/// holding `32m/`. `None` with no home to put it in.
pub fn cache_dir() -> Option<PathBuf> {
    std::env::var_os("ANTARCTICA_DATA_FULL")
        .map(PathBuf::from)
        .or_else(|| window::cache_dir("gameta-data/antarctica"))
}

/// Where the game's data is: `ANTARCTICA_DATA`, else a `games/antarctica/data`
/// (or `data`) beside the program or above where it was started, else the
/// source tree it was built from. Refused, naming every place looked, when
/// none holds the continent's tile.
pub fn find_data() -> Result<PathBuf, String> {
    let mut looked = Vec::new();
    let mut tries: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("ANTARCTICA_DATA") {
        tries.push(PathBuf::from(d));
    }
    let mut starts = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        starts.push(exe);
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    for s in &starts {
        for a in s.ancestors() {
            tries.push(a.join("games/antarctica/data"));
            tries.push(a.join("data"));
        }
    }
    tries.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("data"));
    for t in tries {
        if t.join(Level::Continent.file(0, 0)).is_file() {
            return Ok(t);
        }
        looked.push(t.display().to_string());
    }
    looked.dedup();
    Err(format!(
        "antarctica: the land's data was not found (a folder holding 4km/00_00.tile). Set ANTARCTICA_DATA to the repository's games/antarctica/data. Looked in: {}",
        looked.join(", ")
    ))
}

impl Store {
    /// The data folder it reads.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The tiles in `dir` (every level's folder listed once; tiles are read when first needed).
    pub fn open(dir: &Path) -> Result<Store, String> {
        // The tiles in each level's folder, by the names of their files.
        let list = |folder: PathBuf, ending: &str, level: Level| {
            let mut out = HashSet::new();
            for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let name = e.file_name();
                let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(ending)) else {
                    continue;
                };
                if let Some((a, b)) = stem.split_once('_')
                    && let (Ok(tx), Ok(ty)) = (a.parse(), b.parse())
                {
                    out.insert((level, tx, ty));
                }
            }
            out
        };
        let mut have = HashSet::new();
        let (mut flows, mut blues) = (HashSet::new(), HashSet::new());
        for level in Level::ALL {
            have.extend(list(dir.join(level.dir()), ".tile", level));
            flows.extend(list(dir.join("flow").join(level.dir()), ".flow", level));
            blues.extend(list(dir.join("blue").join(level.dir()), ".blue", level));
        }
        if !have.contains(&(Level::Continent, 0, 0)) {
            return Err(format!(
                "{}: no continent tile (4km/00_00.tile)",
                dir.display()
            ));
        }
        Ok(Store {
            flows: Layer::new(flows),
            blues: Layer::new(blues),
            dir: dir.to_path_buf(),
            have,
            full: None,
            arrived: Mutex::new(Vec::new()),
            epoch: Mutex::new(0),
            slots: Mutex::new(HashMap::new()),
        })
    }

    /// Reads 32 m tiles from `full` too (the whole continent's, outside the
    /// repository) where `dir` has none.
    pub fn with_full(mut self, full: &Path) -> Store {
        let level = Level::Fine;
        let mut more = HashSet::new();
        for e in std::fs::read_dir(full.join(level.dir()))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = e.file_name();
            if let Some((a, b)) = name
                .to_str()
                .and_then(|n| n.strip_suffix(".tile"))
                .and_then(|n| n.split_once('_'))
                && let (Ok(tx), Ok(ty)) = (a.parse(), b.parse())
                && !self.have.contains(&(level, tx, ty))
            {
                more.insert((level, tx, ty));
            }
        }
        self.full = Some((full.to_path_buf(), RwLock::new(more)));
        self
    }

    /// The folder 32 m tiles outside the repository are read from and
    /// written to ([`Store::with_full`]).
    pub fn full_dir(&self) -> Option<&Path> {
        self.full.as_ref().map(|(d, _)| d.as_path())
    }

    /// Whether the 32 m tile `tx`, `ty` is one of the repository's (not
    /// one of [`Store::full_dir`]'s, which may be written again).
    pub fn committed(&self, tx: i32, ty: i32) -> bool {
        self.have.contains(&(Level::Fine, tx, ty))
    }

    /// The 32 m tile `tx`, `ty` is in [`Store::full_dir`] now (newly, or
    /// written again): it is read afresh when next wanted, and counted in
    /// [`Store::arrived_since`].
    pub fn arrive(&self, tx: i32, ty: i32) {
        let key = (Level::Fine, tx, ty);
        if let Some((_, more)) = &self.full {
            more.write()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(key);
        }
        locked(&self.slots).remove(&key);
        locked(&self.arrived).push((tx, ty));
    }

    /// The kept tiles' epoch now (see [`Store::publish`]).
    pub fn epoch(&self) -> u64 {
        *locked(&self.epoch)
    }

    /// Runs `put` (which writes tiles into [`Store::full_dir`] and says
    /// which) and takes them in, unless the kept tiles were cleared since
    /// `epoch`: then nothing is run, and `false`.
    pub fn publish(
        &self,
        epoch: u64,
        put: impl FnOnce() -> Result<Vec<(i32, i32)>, String>,
    ) -> Result<bool, String> {
        let now = locked(&self.epoch);
        if *now != epoch {
            return Ok(false);
        }
        for (tx, ty) in put()? {
            self.arrive(tx, ty);
        }
        drop(now);
        Ok(true)
    }

    /// Clears the kept tiles: `delete` removes their files, and the store
    /// lets go of them (the 500 m data is read there again; each counts as
    /// an arrival, the land there changed). A tile being made meanwhile is
    /// not published ([`Store::publish`]).
    pub fn forget_full(&self, delete: impl FnOnce()) {
        let mut epoch = locked(&self.epoch);
        *epoch += 1;
        delete();
        let Some((_, more)) = &self.full else {
            return;
        };
        let gone: Vec<Key> = more
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .drain()
            .collect();
        let mut slots = locked(&self.slots);
        for k in &gone {
            slots.remove(k);
        }
        locked(&self.arrived).extend(gone.iter().map(|k| (k.1, k.2)));
    }

    /// The 32 m tiles that arrived after the first `since`, and how many
    /// have (the land's generation now).
    pub fn arrived_since(&self, since: u64) -> (Vec<(i32, i32)>, u64) {
        let a = locked(&self.arrived);
        let from = usize::try_from(since).unwrap_or(usize::MAX).min(a.len());
        (a.get(from..).unwrap_or_default().to_vec(), a.len() as u64)
    }

    /// A store holding `tiles` and nothing else (made-up land for tests).
    #[cfg(test)]
    pub fn holding(tiles: Vec<Tile>) -> Store {
        let key = |t: &Tile| (t.level, t.tx, t.ty);
        Store {
            dir: PathBuf::new(),
            have: tiles.iter().map(key).collect(),
            slots: Mutex::new(
                tiles
                    .into_iter()
                    .map(|t| (key(&t), Arc::new(OnceLock::from(Some(Arc::new(t))))))
                    .collect(),
            ),
            flows: Layer::new(HashSet::new()),
            blues: Layer::new(HashSet::new()),
            full: None,
            arrived: Mutex::new(Vec::new()),
            epoch: Mutex::new(0),
        }
    }

    /// Whether the data has this tile.
    pub fn has(&self, level: Level, tx: i32, ty: i32) -> bool {
        let key = (level, tx, ty);
        self.have.contains(&key)
            || self.full.as_ref().is_some_and(|(_, more)| {
                more.read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .contains(&key)
            })
    }

    /// The ice's flow over a tile, read the first time; `None` where no ice moves.
    pub fn flow(&self, level: Level, tx: i32, ty: i32) -> Option<Arc<Flow>> {
        let path = || self.dir.join(Flow::file(level, tx, ty));
        self.flows.get((level, tx, ty), path, Flow::decode)
    }

    /// Where a tile is blue ice, read the first time; `None` where none is.
    pub fn blue(&self, level: Level, tx: i32, ty: i32) -> Option<Arc<Blue>> {
        let path = || self.dir.join(Blue::file(level, tx, ty));
        self.blues.get((level, tx, ty), path, Blue::decode)
    }

    /// The tile, read from disk the first time (other threads asking for it
    /// meanwhile wait for that one read). `None` if the data has none there
    /// or it cannot be read (said once on stderr).
    pub fn tile(&self, level: Level, tx: i32, ty: i32) -> Option<Arc<Tile>> {
        let key = (level, tx, ty);
        if !self.has(level, tx, ty) {
            return None;
        }
        let slot = locked(&self.slots).entry(key).or_default().clone();
        slot.get_or_init(|| {
            let root = match &self.full {
                Some((full, _)) if !self.have.contains(&key) => full,
                _ => &self.dir,
            };
            let path = root.join(level.file(tx, ty));
            match std::fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|b| Tile::decode(&b))
            {
                Ok(t) => Some(Arc::new(t)),
                Err(e) => {
                    eprintln!("antarctica: {}: {e}", path.display());
                    // A kept tile that will not read is let go of and
                    // deleted: fetched again, not taken for had.
                    if let Some((_, more)) = &self.full
                        && more
                            .write()
                            .unwrap_or_else(PoisonError::into_inner)
                            .remove(&key)
                    {
                        let _ = std::fs::remove_file(&path);
                    }
                    None
                }
            }
        })
        .clone()
    }

    /// Lets go of the 32 m tiles (30 MB each in memory) whose middle is
    /// further than [`FINE_KEPT`] from `x`, `y` (where the eye is), so
    /// however far one walks, a dozen or so are held at most.
    pub fn forget_far(&self, x: f64, y: f64) {
        let (level, span) = (Level::Fine, Level::Fine.span());
        self.forget(level, |tx, ty| {
            let (x0, y0) = level.corner(tx, ty);
            (x0 + span / 2.0 - x).hypot(y0 + span / 2.0 - y) < FINE_KEPT
        });
    }

    /// How many tiles of `level` are held in memory.
    #[cfg(test)]
    pub fn held(&self, level: Level) -> usize {
        locked(&self.slots)
            .iter()
            .filter(|(k, s)| k.0 == level && s.get().is_some_and(Option::is_some))
            .count()
    }

    /// Lets go of the tiles read at `level` that `keep` says are no longer
    /// wanted (the fine tiles far behind), so their memory goes once no mesh
    /// being built still holds them.
    pub fn forget(&self, level: Level, mut keep: impl FnMut(i32, i32) -> bool) {
        locked(&self.slots).retain(|k, _| k.0 != level || keep(k.1, k.2));
        self.flows.forget(level, &mut keep);
        self.blues.forget(level, &mut keep);
    }
}

/// The ground at a point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    /// Metres above sea level.
    pub h: f32,
    /// Share of bare rock, 0 to 1.
    pub rock: f32,
    pub sea: bool,
    /// How much of a mesh's vertex here is drawn as water, 0 to 1: the sea
    /// 1, land 0; across the foot of an ice front's face, straight with the
    /// distance from the water's edge, so a mesh blending it between its
    /// vertices draws the edge where it is, not stepping from one to the next.
    pub wet: f32,
    /// The cell of the data level the height came from, metres.
    pub cell: f32,
}

/// The ground as something standing on it reads it (the data through a
/// [`Sampler`], or a made-up slope in a test).
pub trait Land {
    /// The ground at `x`, `y` as a mesh `spacing` metres between vertices shows it.
    fn ground(&mut self, x: f64, y: f64, spacing: f32) -> Ground;
    /// Moving and parked vehicles use identical hulls. `ground` is the
    /// underside of the moving hull, not the altitude of its pilot.
    fn overlaps(
        &self,
        _cab: crate::cockpit::Cab,
        _x: f64,
        _y: f64,
        _yaw: f64,
        _ground: f64,
    ) -> bool {
        false
    }
    /// Highest fixed structure within a physical radius (metres above sea level).
    fn obstacle(&self, _x: f64, _y: f64, _radius: f32) -> Option<f32> {
        None
    }
    /// Vertical obstructions separate from the floor slope (walls, furniture).
    fn blocked(&self, _x: f64, _y: f64) -> bool {
        false
    }
}

impl Land for Sampler<'_> {
    fn ground(&mut self, x: f64, y: f64, spacing: f32) -> Ground {
        Sampler::ground(self, x, y, spacing)
    }
}

/// Reads heights through one store, keeping the last tile of each level at
/// hand (neighbouring points are nearly always in the same tile).
pub struct Sampler<'a> {
    store: &'a Store,
    last: [Option<Arc<Tile>>; 3],
    /// Tiles read for samples across tile edges, a few at hand.
    near: Vec<Arc<Tile>>,
    /// What the 500 m data's samples asked about say of an ice front by
    /// them ([`Sampler::front`]), kept for many.
    edges: Memo<(i64, i64), Edge>,
    /// The cell last asked about and its corners' edges.
    corners: Option<((i64, i64), Corners)>,
}

/// What one sample of the 500 m data says of an ice front by it: the height
/// of the top of the ramp it is on (the shelf's own edge) and how much it is
/// a front, 0 to 1 (none on ground that rises on, or with no sea below).
#[derive(Clone, Copy, Debug, Default)]
struct Edge {
    top: f32,
    front: f32,
}

/// A cell's four samples' [`Edge`]s, south-west, south-east, north-west,
/// north-east; `None` for the sea.
type Corners = [Option<Edge>; 4];

fn slot(level: Level) -> usize {
    match level {
        Level::Continent => 0,
        Level::Coarse => 1,
        Level::Fine => 2,
    }
}

/// Catmull-Rom through `p[1]` (t = 0) and `p[2]` (t = 1), with `p[0]` and `p[3]` beside them.
fn cubic(p: [f32; 4], t: f32) -> f32 {
    let [a, b, c, d] = p;
    let (t2, t3) = (t * t, t * t * t);
    0.5 * ((2.0 * b)
        + (c - a) * t
        + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
        + (3.0 * b - a - 3.0 * c + d) * t3)
}

/// How fast [`cubic`] rises at `t`, per unit of `t`.
fn cubic_rise(p: [f32; 4], t: f32) -> f32 {
    let [a, b, c, d] = p;
    0.5 * ((c - a)
        + 2.0 * (2.0 * a - 5.0 * b + 4.0 * c - d) * t
        + 3.0 * (3.0 * b - a - 3.0 * c + d) * t * t)
}

/// How far from the eye the middle of a 32 m tile may be and it stay in
/// memory, metres (the land is drawn from the 32 m data within some 100 m;
/// the rest are kept so turning back does not read them again).
pub const FINE_KEPT: f64 = 150_000.0;

/// Metres over which fine data blends into coarse where the fine tiles end.
pub const SEAM: f64 = 1500.0;

/// Ice fronts are stood up as cliffs up to this high, metres, fading out
/// from [`FRONT_FADE`]: an ice shelf's front stands some 15 to 60 m above
/// the sea, a grounded ice cliff seldom over a hundred.
const FRONT_TOP: f32 = 150.0;
const FRONT_FADE: f32 = 100.0;

/// How far, in cells of the 500 m data, the ramp a front is smeared into
/// runs from the sea up to the shelf (the Ross Ice Shelf's: some 1.75 km).
const FRONT_REACH: i32 = 5;

/// Half the width of an ice front's face, metres; at least the spacing of
/// the mesh drawing it (widening toward the sea), so its line runs on
/// between the mesh's vertices instead of stepping from one to the next.
const FACE: f32 = 3.0;

/// How many samples' [`Edge`]s a sampler keeps (the oldest forgotten first).
const EDGES_KEPT: usize = 4096;

/// The data level a mesh `spacing` metres between vertices reads.
pub fn level_for(spacing: f32) -> Level {
    if spacing < 250.0 {
        Level::Fine
    } else if spacing < 2000.0 {
        Level::Coarse
    } else {
        Level::Continent
    }
}

impl<'a> Sampler<'a> {
    pub fn new(store: &'a Store) -> Sampler<'a> {
        Sampler {
            store,
            last: [None, None, None],
            near: Vec::with_capacity(8),
            edges: Memo::new(EDGES_KEPT),
            corners: None,
        }
    }

    fn at(&mut self, level: Level, x: f64, y: f64) -> Option<Arc<Tile>> {
        let s = slot(level);
        if let Some(t) = self.last.get(s).and_then(Option::as_ref)
            && t.locate(x, y).is_some()
        {
            return Some(t.clone());
        }
        let (tx, ty) = level.tile_at(x, y);
        let t = self.store.tile(level, tx, ty)?;
        if let Some(l) = self.last.get_mut(s) {
            *l = Some(t.clone());
        }
        Some(t)
    }

    /// The data at `x`, `y` from `level` or, where it has no tile, the next
    /// coarser level. Near the edge of a fine tile with no fine neighbour the
    /// fine data blends into the coarse over [`SEAM`] metres, so there is no
    /// step where the 32 m data ends.
    pub fn data(&mut self, x: f64, y: f64, level: Level) -> Ground {
        self.read(x, y, level, 0.0)
    }

    /// [`Sampler::data`] as a mesh `spacing` metres between vertices
    /// shows it (an ice front's face no narrower than the spacing).
    fn read(&mut self, x: f64, y: f64, level: Level, spacing: f32) -> Ground {
        if level == Level::Fine
            && let Some(fine) = self.one(Level::Fine, x, y)
        {
            let t = smoothstep(0.0, SEAM, self.to_coarse(x, y)) as f32;
            if t >= 1.0 {
                return fine;
            }
            let coarse = self.read(x, y, Level::Coarse, spacing);
            return Ground {
                h: coarse.h + (fine.h - coarse.h) * t,
                rock: coarse.rock + (fine.rock - coarse.rock) * t,
                sea: if t >= 0.5 { fine.sea } else { coarse.sea },
                wet: coarse.wet + (fine.wet - coarse.wet) * t,
                cell: coarse.cell + (fine.cell - coarse.cell) * t,
            };
        }
        let order: &[Level] = match level {
            Level::Fine | Level::Coarse => &[Level::Coarse, Level::Continent],
            Level::Continent => &[Level::Continent],
        };
        for &l in order {
            if let Some(g) = self.one(l, x, y) {
                return if l == Level::Coarse {
                    self.front(x, y, g, spacing)
                } else {
                    g
                };
            }
        }
        Ground {
            h: 0.0,
            rock: 0.0,
            sea: true,
            wet: 1.0,
            cell: Level::Continent.cell() as f32,
        }
    }

    /// How the ice moves at `x`, `y` (the 500 m level's flow; crevasse
    /// fields are kilometres across); still where it has none.
    pub fn flow(&mut self, x: f64, y: f64) -> At {
        let (tx, ty) = Level::Coarse.tile_at(x, y);
        self.store
            .flow(Level::Coarse, tx, ty)
            .and_then(|f| f.at(x, y))
            .unwrap_or_default()
    }

    /// Whether `x`, `y` is blue ice (the 500 m level's map; its areas are
    /// kilometres across).
    pub fn blue(&mut self, x: f64, y: f64) -> bool {
        let (tx, ty) = Level::Coarse.tile_at(x, y);
        self.store
            .blue(Level::Coarse, tx, ty)
            .and_then(|b| b.at(x, y))
            .unwrap_or(false)
    }

    /// The data's height at `x`, `y` blended straight between samples (no
    /// curve, no seam blend): for marching rays far across the land, where
    /// only heights count, not slopes.
    pub fn rough(&mut self, x: f64, y: f64, level: Level) -> f32 {
        let order: &[Level] = match level {
            Level::Fine => &[Level::Fine, Level::Coarse, Level::Continent],
            Level::Coarse => &[Level::Coarse, Level::Continent],
            Level::Continent => &[Level::Continent],
        };
        for &l in order {
            if let Some(h) = self.at(l, x, y).and_then(|t| t.height(x, y)) {
                return h;
            }
        }
        0.0
    }

    /// The data of `level` alone at `x`, `y`, if it has a tile there.
    fn one(&mut self, level: Level, x: f64, y: f64) -> Option<Ground> {
        let t = self.at(level, x, y)?;
        let (h, rock, sea) = (t.height(x, y)?, t.rock(x, y)?, t.sea_at(x, y)?);
        let h = self.smooth(level, x, y).unwrap_or(h);
        Some(Ground {
            h,
            rock,
            sea,
            wet: if sea { 1.0 } else { 0.0 },
            cell: level.cell() as f32,
        })
    }

    /// An ice front stood up as the cliff it is. The 500 m data smears an
    /// ice front (the Ross Ice Shelf's barrier, 30 to 60 m of ice straight
    /// down to the sea) into a ramp a kilometre or two long; where ice, not
    /// rock, is on such a ramp (one that rises from the sea within
    /// [`FRONT_REACH`] cells and levels out there: the shelf's own edge),
    /// the cliff stands where the ramp crosses half the height of its top
    /// (so where the data puts the front), its top [`FACE`] metres behind
    /// that, its foot as far before (or twice the mesh's `spacing` before
    /// its top): the ground rises to the top behind it and is sea before it. Ground that rises on (a grounded slope, a hill behind
    /// a low coast) is left as the data has it, and so is ground already up
    /// near the top. Each sample's say is blended to the point between
    /// them, so the cliff fades out, with no step, where a front stops
    /// being one (rising into high ground, say).
    fn front(&mut self, x: f64, y: f64, g: Ground, spacing: f32) -> Ground {
        if g.sea || g.rock > 0.2 || g.h > FRONT_TOP {
            return g;
        }
        let c = Level::Coarse.cell();
        let (u, v) = (
            (x - antarctica::tiles::ORIGIN) / c,
            (y - antarctica::tiles::ORIGIN) / c,
        );
        let (gi, gj) = (u.floor() as i64, v.floor() as i64);
        let (fu, fv) = ((u - u.floor()) as f32, (v - v.floor()) as f32);
        // The samples around not under the sea, each by how near it is.
        let corners = match self.corners {
            Some((at, c)) if at == (gi, gj) => c,
            _ => {
                let c = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| {
                    self.global(Level::Coarse, gi + i, gj + j)
                        .map(|_| self.edge(gi + i, gj + j))
                });
                self.corners = Some(((gi, gj), c));
                c
            }
        };
        if corners.iter().flatten().all(|e| e.front <= 0.0) {
            return g;
        }
        let (mut near, mut top, mut front) = (0.0f32, 0.0f32, 0.0f32);
        let weights = [
            (1.0 - fu) * (1.0 - fv),
            fu * (1.0 - fv),
            (1.0 - fu) * fv,
            fu * fv,
        ];
        for (e, w) in corners.iter().zip(weights) {
            if let Some(e) = e {
                near += w;
                front += w * e.front;
                top += w * e.front * e.top;
            }
        }
        if front <= 0.0 {
            return g;
        }
        let top = top / front;
        let lift = front / near * (1.0 - smoothstep(0.85, 0.98, f64::from(g.h / top)) as f32);
        if lift <= 0.0 {
            return g;
        }
        // Metres behind the front: from the ground's height on the ramp
        // (smooth through the samples, so the front's line bends nowhere)
        // and how steeply it rises there.
        let (h, rise) = self.ramp(u, v);
        let behind = (h - 0.5 * top) / rise.max(1e-4);
        // The face, straight from its top [`FACE`] metres behind there (the
        // same for every mesh, so the edge seen from the shelf stays put
        // where one mesh meets a coarser) down to its foot, as far before it
        // as the mesh needs; the water's edge at the foot.
        let width = 2.0 * FACE.max(spacing);
        let over = (behind - (FACE - width)) / width;
        let up = over.clamp(0.0, 1.0);
        let h = g.h + (up * top - g.h) * lift;
        let wet = (0.5 - over).clamp(0.0, 1.0);
        let wet = g.wet + (wet - g.wet) * lift;
        Ground {
            h,
            sea: h < 0.5 && wet >= 0.5,
            wet,
            ..g
        }
    }

    /// The [`Edge`] at sample `gi`, `gj` of the 500 m data, kept.
    fn edge(&mut self, gi: i64, gj: i64) -> Edge {
        if let Some(e) = self.edges.get(&(gi, gj)) {
            return *e;
        }
        let e = self.edge_of(gi, gj);
        self.edges.insert((gi, gj), e);
        e
    }

    fn edge_of(&mut self, gi: i64, gj: i64) -> Edge {
        let none = Edge::default();
        let Some(here) = self.global(Level::Coarse, gi, gj) else {
            return none;
        };
        if here > FRONT_TOP {
            return none;
        }
        let h = |s: &mut Self, di: i64, dj: i64| s.height_or_sea(gi + di, gj + dj);
        let flat = |h: f32| (0.05 * h).max(1.0);
        // Level ground is no ramp (most of an ice shelf: a quick look first).
        let (e, w, n, s) = (h(self, 1, 0), h(self, -1, 0), h(self, 0, 1), h(self, 0, -1));
        if (e - w).abs().max((n - s).abs()) < flat(here) {
            return none;
        }
        // Which way the ground rises, and how fast, per cell.
        let ru = (h(self, 1, -1) + 2.0 * h(self, 1, 0) + h(self, 1, 1)
            - h(self, -1, -1)
            - 2.0 * h(self, -1, 0)
            - h(self, -1, 1))
            / 8.0;
        let rv = (h(self, -1, 1) + 2.0 * h(self, 0, 1) + h(self, 1, 1)
            - h(self, -1, -1)
            - 2.0 * h(self, 0, -1)
            - h(self, 1, -1))
            / 8.0;
        let rise = ru.hypot(rv);
        let edge = |top: f32| Edge {
            top,
            front: (smoothstep(3.0, 6.0, f64::from(top))
                * (1.0 - smoothstep(f64::from(FRONT_FADE), f64::from(FRONT_TOP), f64::from(top))))
                as f32,
        };
        // Level ground is no ramp.
        if rise < flat(here) {
            return none;
        }
        let (du, dv) = (f64::from(ru / rise), f64::from(rv / rise));
        let (u, v) = (gi as f64, gj as f64);
        // Down to the sea within reach, falling all the way, else no front
        // (ground that levels out first is a coast below it, not its foot).
        let (mut last, mut foot) = (here, false);
        for t in 1..=FRONT_REACH {
            let t = f64::from(t);
            let next = self.between(u - du * t, v - dv * t);
            if next < 0.5 {
                foot = true;
                break;
            }
            if last - next < flat(last) {
                return none;
            }
            last = next;
        }
        if !foot {
            return none;
        }
        // Up to where the ramp levels out within reach, else it rises on.
        let mut last = here;
        for t in 1..=FRONT_REACH {
            let t = f64::from(t);
            let next = self.between(u + du * t, v + dv * t);
            if next - last < flat(last) {
                return edge(last.max(next));
            }
            last = next;
        }
        none
    }

    /// The 500 m data's sample `gi`, `gj`, the sea at 0.
    fn height_or_sea(&mut self, gi: i64, gj: i64) -> f32 {
        self.global(Level::Coarse, gi, gj).unwrap_or(0.0)
    }

    /// The 500 m data's height blended straight between its samples, at
    /// `u`, `v` samples from the grid's origin, the sea at 0.
    fn between(&mut self, u: f64, v: f64) -> f32 {
        let (gi, gj) = (u.floor() as i64, v.floor() as i64);
        let (fu, fv) = ((u - u.floor()) as f32, (v - v.floor()) as f32);
        let a = self.height_or_sea(gi, gj);
        let b = self.height_or_sea(gi + 1, gj);
        let c = self.height_or_sea(gi, gj + 1);
        let d = self.height_or_sea(gi + 1, gj + 1);
        (a + (b - a) * fu) * (1.0 - fv) + (c + (d - c) * fu) * fv
    }

    /// The 500 m data's height at `u`, `v` samples from the grid's origin
    /// as a smooth curve through the 4 by 4 samples around (the sea at 0),
    /// and how steeply it rises there, per metre.
    fn ramp(&mut self, u: f64, v: f64) -> (f32, f32) {
        let (gi, gj) = (u.floor() as i64, v.floor() as i64);
        let (fu, fv) = ((u - u.floor()) as f32, (v - v.floor()) as f32);
        let (mut rows, mut rises) = ([0.0f32; 4], [0.0f32; 4]);
        for ((r, q), dj) in rows.iter_mut().zip(rises.iter_mut()).zip(-1..=2) {
            let mut h = [0.0f32; 4];
            for (s, di) in h.iter_mut().zip(-1..=2) {
                *s = self.height_or_sea(gi + di, gj + dj);
            }
            *r = cubic(h, fu);
            *q = cubic_rise(h, fu);
        }
        let (ru, rv) = (cubic(rises, fv), cubic_rise(rows, fv));
        (cubic(rows, fv), ru.hypot(rv) / Level::Coarse.cell() as f32)
    }

    /// The height at `x`, `y` as a smooth (Catmull-Rom) curve through the
    /// 4 by 4 samples around it, read across tile edges (so no line of the
    /// grid, and no tile's edge, creases the ground). Where any of them is
    /// sea, `None`: the straight blend is used there, so the sea is exactly
    /// 0 and a coast never dips below it.
    fn smooth(&mut self, level: Level, x: f64, y: f64) -> Option<f32> {
        let c = level.cell();
        let (u, v) = (
            (x - antarctica::tiles::ORIGIN) / c,
            (y - antarctica::tiles::ORIGIN) / c,
        );
        let (gi, gj) = (u.floor() as i64, v.floor() as i64);
        let (fu, fv) = ((u - u.floor()) as f32, (v - v.floor()) as f32);
        // Nearly always all sixteen are in the tile at hand: read them there.
        let here = self.at(level, x, y)?;
        let n = i64::from(level.cells());
        let (ti, tj) = (gi - i64::from(here.tx) * n, gj - i64::from(here.ty) * n);
        let inside = ti >= 1 && tj >= 1 && ti + 2 <= n && tj + 2 <= n;
        let mut rows = [0.0f32; 4];
        for (r, dj) in rows.iter_mut().zip(-1..=2) {
            let mut h = [0.0f32; 4];
            for (s, di) in h.iter_mut().zip(-1..=2) {
                *s = if inside {
                    let q = here.raw((ti + di) as usize, (tj + dj) as usize)?;
                    antarctica::tiles::height_of(q)?
                } else {
                    self.global(level, gi + di, gj + dj)?
                };
            }
            *r = cubic(h, fu);
        }
        Some(cubic(rows, fv))
    }

    /// Sample `gi`, `gj` of `level`'s grid (counted from the origin), in
    /// whichever tile holds it; `None` for the sea or no tile.
    fn global(&mut self, level: Level, gi: i64, gj: i64) -> Option<f32> {
        let n = i64::from(level.cells());
        let (tx, ty) = (gi.div_euclid(n) as i32, gj.div_euclid(n) as i32);
        let (i, j) = (gi.rem_euclid(n) as usize, gj.rem_euclid(n) as usize);
        if let Some(t) = self.last.get(slot(level)).and_then(Option::as_ref)
            && (t.tx, t.ty) == (tx, ty)
        {
            return antarctica::tiles::height_of(t.raw(i, j)?);
        }
        let t = match self
            .near
            .iter()
            .find(|t| t.level == level && t.tx == tx && t.ty == ty)
        {
            Some(t) => t.clone(),
            None => {
                let t = self.store.tile(level, tx, ty)?;
                if self.near.len() >= 8 {
                    self.near.remove(0);
                }
                self.near.push(t.clone());
                t
            }
        };
        antarctica::tiles::height_of(t.raw(i, j)?)
    }

    /// How far `x`, `y` is from the nearest square of map with no fine tile.
    fn to_coarse(&self, x: f64, y: f64) -> f64 {
        let l = Level::Fine;
        let (tx, ty) = l.tile_at(x, y);
        let span = l.span();
        let mut near = f64::MAX;
        for dy in -1..=1 {
            for dx in -1..=1 {
                if (dx, dy) == (0, 0) || self.store.has(l, tx + dx, ty + dy) {
                    continue;
                }
                let (x0, y0) = l.corner(tx + dx, ty + dy);
                let ex = (x0 - x).max(x - (x0 + span)).max(0.0);
                let ey = (y0 - y).max(y - (y0 + span)).max(0.0);
                near = near.min(ex.hypot(ey));
            }
        }
        near
    }

    /// The ground as a mesh `spacing` metres between vertices shows it: the
    /// data of the level that suits the spacing, with detail added between
    /// the data's cell and twice the spacing.
    pub fn ground(&mut self, x: f64, y: f64, spacing: f32) -> Ground {
        let mut g = self.read(x, y, level_for(spacing), spacing);
        if !g.sea {
            g.h += detail(x, y, spacing, g.cell, g.rock);
        }
        g
    }
}

/// Relief strictly finer than the survey. Roughness describes short waves;
/// roll off the amplitude above 16 m rather than scaling invented hills
/// with the grid spacing. At maximum rock roughness the peak amplitudes
/// sum to less than 5 m even if every octave crests at the same point.
pub fn detail(x: f64, y: f64, spacing: f32, cell: f32, rock: f32) -> f32 {
    let mut sum = 0.0;
    let floor = (2.0 * spacing).max(1.0);
    let rough = 0.01 + 0.115 * rock;
    for octave in 0..12u64 {
        let wave = 1024.0 / (1u32 << octave) as f32;
        if wave < floor {
            break;
        }
        // Fade continuously across the margin of a fine tile.
        let weight = (cell / wave).log2().clamp(0.0, 1.0);
        if weight <= 0.0 {
            continue;
        }
        // Each octave turned its own way, so no lattice lines up with the
        // map's axes (they showed as stripes running to the horizon). A
        // shift alone would keep every lattice's lines along the axes.
        let (sa, ca) = (octave as f64 * 1.13 + 0.4).sin_cos();
        let w = f64::from(wave);
        let (u, v) = ((x * ca - y * sa) / w, (x * sa + y * ca) / w);
        let ratio = wave / 16.;
        let amplitude = wave * rough / (1. + ratio * ratio);
        sum += Noise::value(0, 17 + octave).at(u, v) * amplitude * weight;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_is_small_beside_the_cell_and_absent_where_the_mesh_is_coarse() {
        // A mesh as coarse as the data adds nothing.
        assert_eq!(detail(1234.5, -987.0, 500.0, 500.0, 1.0), 0.0);
        // Its largest relief stays within a fraction of the cell.
        let mut most = 0.0f32;
        let mut mean = 0.0f64;
        let n = 4000;
        for k in 0..n {
            let (x, y) = (f64::from(k) * 37.3, f64::from(k % 61) * 91.7);
            let d = detail(x, y, 3.0, 32.0, 0.0);
            most = most.max(d.abs());
            mean += f64::from(d);
        }
        assert!(most < 32.0 * 0.05, "{most}");
        assert!((mean / f64::from(n)).abs() < 0.1, "{mean}");
    }

    #[test]
    fn subgrid_relief_cannot_invent_hills_on_the_coarse_ice_or_rock() {
        for cell in [32., 500., 4000.] {
            for rock in [0., 0.5, 1.] {
                let mut energy = 0.;
                for i in 0..1024 {
                    let x = f64::from(i % 32) * 313.7 - 1_160_000.;
                    let y = f64::from(i / 32) * 391.3;
                    let h = detail(x, y, 1., cell, rock);
                    energy += h * h;
                    assert!(h.abs() < 6., "{cell} m, rock {rock}, at {x},{y}: {h} m");
                    // Below the survey resolution, not a second terrain at it.
                    assert_eq!(detail(x, y, cell * 0.5, cell, rock), 0.);
                }
                assert!((energy / 1024.).sqrt() < 2.);
            }
        }
    }

    /// The committed data.
    fn store() -> Result<Store, String> {
        Store::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))
    }

    #[test]
    fn the_slope_does_not_bend_where_one_32_m_tile_meets_the_next() -> Result<(), String> {
        // Fine tiles 35_19 and 36_19 meet at x = 400 km, over the Dry
        // Valleys' steep ground. The slope just west of the line and just
        // east of it should differ no more than across any other line of samples.
        let store = store()?;
        let mut s = Sampler::new(&store);
        let slope_jump = |s: &mut Sampler, x: f64, y: f64| {
            let h = |s: &mut Sampler, x: f64| f64::from(s.data(x, y, Level::Fine).h);
            let west = (h(s, x) - h(s, x - 2.0)) / 2.0;
            let east = (h(s, x + 2.0) - h(s, x)) / 2.0;
            (east - west).abs()
        };
        let (mut edge, mut inside) = (0.0f64, 0.0f64);
        for k in 0..200 {
            let y = -1_299_000.0 + f64::from(k) * 500.0;
            edge = edge.max(slope_jump(&mut s, 400_000.0, y));
            // A line of samples inside the tile (32 m apart from the tile's corner).
            inside = inside.max(slope_jump(&mut s, 400_000.0 - 32.0 * 40.0, y));
        }
        assert!(
            edge <= inside * 1.5 + 0.01,
            "the slope bends by {edge:.3} at the tile line, {inside:.3} inside"
        );
        Ok(())
    }

    #[test]
    fn the_pine_island_glacier_front_is_in_the_32_m_data() -> Result<(), String> {
        // The floating tongue meets open water some 20-50 km south (on the
        // map) of the trunk: the 32 m data must reach it, sea and all.
        let store = store()?;
        let mut s = Sampler::new(&store);
        let mut sea = 0;
        for j in 0..80 {
            for i in 0..80 {
                let (x, y) = (
                    -1_640_000.0 + f64::from(i) * 1000.0,
                    -350_000.0 + f64::from(j) * 1000.0,
                );
                let g = s.data(x, y, Level::Fine);
                if g.cell < 40.0 && g.sea {
                    sea += 1;
                }
            }
        }
        assert!(sea > 50, "{sea} km2 of open sea in 32 m data at the front");
        Ok(())
    }

    #[test]
    fn the_byrd_glaciers_trough_is_in_the_32_m_data() -> Result<(), String> {
        // Up the trough between the Britannia Range and the Churchill Mountains.
        let store = store()?;
        let mut s = Sampler::new(&store);
        for x in [400_000.0, 430_000.0, 460_000.0] {
            let g = s.data(x, -925_000.0, Level::Fine);
            assert!(g.cell < 40.0, "the trough at x {x} is {} m data", g.cell);
        }
        Ok(())
    }

    #[test]
    fn the_ice_stretches_where_glaciers_run_and_rests_on_the_domes() -> Result<(), String> {
        let store = store()?;
        let mut s = Sampler::new(&store);
        let at = |s: &mut Sampler, lat: f64, lon: f64| {
            let (x, y) = antarctica::tiles::proj::to_map(lat, lon);
            s.flow(x, y)
        };
        // The Byrd Glacier's shear margin: torn, crevassed (ITS_LIVE: 0.19 a year).
        assert!(at(&mut s, -80.4, 160.0).stretch > 0.05);
        // Dome Argus and the South Pole: still.
        assert!(at(&mut s, -80.35, 77.4).stretch < 0.001);
        assert!(at(&mut s, -89.99, 0.0).stretch < 0.001);
        // The Ross Ice Shelf at Cape Crozier, and far south where ITS_LIVE has no velocity: afloat.
        assert!(at(&mut s, -77.5, 170.0).floating);
        assert!(at(&mut s, -84.0, -170.0).floating);
        // Taylor Valley's dry floor: never afloat.
        assert!(!at(&mut s, -77.62, 162.9).floating);
        Ok(())
    }

    #[test]
    fn the_flow_runs_on_without_a_step_across_its_500_m_samples() -> Result<(), String> {
        // Pine Island Glacier's margin by its preset, where far crevasses
        // once broke into dashes: every 25 m along 3 km, slantwise to the
        // samples' grid, the stretch and its way move by small steps, not
        // jumps at the 500 m samples' edges (a mesh's vertices read it
        // wherever they fall, so a node split no longer moves it either).
        let store = store()?;
        let mut s = Sampler::new(&store);
        let (x0, y0) = antarctica::tiles::proj::to_map(-75.1664, -100.0001);
        let along: Vec<At> = (0..120)
            .map(|k| {
                let t = f64::from(k) * 25.0;
                s.flow(x0 - 1500.0 + t * 0.8, y0 - 900.0 + t * 0.6)
            })
            .collect();
        let rates: Vec<f32> = along.iter().map(|a| a.stretch).collect();
        let range = rates.iter().copied().fold(f32::MIN, f32::max)
            - rates.iter().copied().fold(f32::MAX, f32::min);
        assert!(range > 0.01, "a margin that hardly stretches: {range}");
        for (k, w) in along.windows(2).enumerate() {
            let [a, b] = w else { continue };
            assert!(
                (a.stretch - b.stretch).abs() <= range / 8.0,
                "{k}: the stretch jumps {} -> {} over 25 m",
                a.stretch,
                b.stretch
            );
            // The way, where it is torn enough to show (by its doubled angle).
            if a.stretch.min(b.stretch) > 0.006 {
                let turn = (2.0 * (a.angle - b.angle)).sin().abs();
                assert!(
                    turn < 0.4,
                    "{k}: the way turns {} -> {} over 25 m",
                    a.angle,
                    b.angle
                );
            }
        }
        Ok(())
    }

    #[test]
    fn the_ross_ice_shelf_ends_in_a_cliff_where_the_data_puts_its_front() -> Result<(), String> {
        // North across the barrier at 170 W, every 25 m: the 500 m data's
        // ramp (47 m down to the sea over some 1.75 km) crosses half the
        // shelf's height 6.6 km north of 78.46 S.
        let store = store()?;
        let mut s = Sampler::new(&store);
        let (x0, y0) = antarctica::tiles::proj::to_map(-78.46, -170.0);
        let (xn, yn) = antarctica::tiles::proj::north(x0, y0);
        let along: Vec<(f64, Ground)> = (0..400)
            .map(|k| {
                let d = 5000.0 + f64::from(k) * 25.0;
                (d, s.data(x0 + xn * d, y0 + yn * d, Level::Coarse))
            })
            .collect();
        let top = along.first().map_or(0.0, |(_, g)| g.h);
        assert!(top > 40.0, "the shelf stands {top} m");
        // Where the ground stops being the shelf and where it is the sea.
        let shelf = along
            .iter()
            .rev()
            .find(|(_, g)| g.h > 0.8 * top)
            .map(|p| p.0);
        let water = along.iter().find(|(_, g)| g.sea || g.h < 1.0).map(|p| p.0);
        let (Some(shelf), Some(water)) = (shelf, water) else {
            return Err("no front on the line".into());
        };
        assert!(
            water - shelf <= 100.0,
            "the front falls over {} m",
            water - shelf
        );
        assert!(
            (shelf - 6600.0).abs() < 400.0,
            "the front stands {shelf} m north"
        );
        // Behind it the shelf keeps its height; before it is open sea.
        assert!(
            along
                .iter()
                .filter(|(d, _)| *d < shelf)
                .all(|(_, g)| g.h > 0.8 * top)
        );
        assert!(
            along
                .iter()
                .filter(|(d, _)| *d > water + 300.0)
                .all(|(_, g)| g.sea)
        );
        Ok(())
    }

    #[test]
    fn the_ground_has_no_step_where_the_32_m_data_ends() -> Result<(), String> {
        // Fine tile 34_19 (REMA 18_33) has no fine tile to its west: its west
        // edge, x = 200 km, is where 32 m data meets 500 m data. Cross it on
        // land, a metre at a time, as the walker's feet read the ground.
        let store = store()?;
        let mut s = Sampler::new(&store);
        let x = 200_000.0;
        let mut checked = 0;
        for k in 0..100 {
            let y = -1_299_000.0 + f64::from(k) * 1000.0;
            if s.data(x - 600.0, y, Level::Coarse).sea || s.data(x + 600.0, y, Level::Coarse).sea {
                continue;
            }
            let mut last = s.ground(x - 300.0, y, 3.125).h;
            let mut most = 0.0f32;
            for m in -299..300 {
                let h = s.ground(x + f64::from(m), y, 3.125).h;
                most = most.max((h - last).abs());
                last = h;
            }
            // Steep rock can rise a metre in a metre; a seam is a wall of many.
            assert!(
                most < 1.2,
                "a step of {most} m crossing x = 200 km at y = {y}"
            );
            checked += 1;
        }
        assert!(checked > 5, "only {checked} crossings on land");
        Ok(())
    }

    #[test]
    fn noise_is_continuous_far_from_the_origin() {
        let (x, y) = (2_999_999.5, -2_999_999.25);
        let n = Noise::value(0, 1);
        let a = n.at(x, y);
        let b = n.at(x + 1e-4, y);
        assert!((a - b).abs() < 1e-2 && a.abs() <= 1.0);
    }

    /// Past the whole numbers' range (a coordinate of 1e19 noise cells and
    /// on) the relief is still a small number, not a panic: the noise's
    /// cell index saturates at the largest whole number and the cell after
    /// it wraps.
    #[test]
    fn detail_takes_the_largest_coordinates() {
        for (x, y) in [
            (f64::MAX, -f64::MAX),
            (1e25, 0.5),
            (0.5, -1e25),
            (-1e25, 1e25),
        ] {
            let d = detail(x, y, 3.0, 32.0, 1.0);
            assert!(d.abs() < 32.0, "{d} at {x}, {y}");
        }
    }

    /// Made-up 500 m data: one tile at the grid's corner, `h` giving the
    /// height of sample `i` east, `j` north (`None` for the sea), no rock.
    fn made_up(h: impl Fn(f64, f64) -> Option<f32>) -> Store {
        let l = Level::Coarse;
        let n = l.samples();
        let mut t = Tile::sea(l, 0, 0);
        for (k, q) in t.heights.iter_mut().enumerate() {
            if let Some(h) = h((k % n) as f64, (k / n) as f64) {
                *q = antarctica::tiles::quantise(h);
            }
        }
        Store::holding(vec![Tile::sea(Level::Continent, 0, 0), t])
    }

    /// Map metres of the made-up data's sample `i`, `j` (fractions between).
    fn sample_at(i: f64, j: f64) -> (f64, f64) {
        let c = Level::Coarse.cell();
        (
            antarctica::tiles::ORIGIN + i * c,
            antarctica::tiles::ORIGIN + j * c,
        )
    }

    /// The ground east along row `j` of the made-up data from sample `from`
    /// to `to`, every `step` metres: (metres from `from`, ground).
    fn east(s: &mut Sampler, j: f64, from: f64, to: f64, step: f64) -> Vec<(f64, Ground)> {
        let c = Level::Coarse.cell();
        let n = ((to - from) * c / step) as usize;
        (0..=n)
            .map(|k| {
                let m = k as f64 * step;
                let (x, y) = sample_at(from + m / c, j);
                (m, s.data(x, y, Level::Coarse))
            })
            .collect()
    }

    /// From the sea up a profile, the metres from the last open sea to the
    /// first ground at `share` of `top`.
    fn face(along: &[(f64, Ground)], top: f32, share: f32) -> Option<f64> {
        let water = along.iter().rev().find(|(_, g)| g.sea)?.0;
        let up = along
            .iter()
            .find(|(m, g)| *m > water && g.h >= share * top)?
            .0;
        Some(up - water)
    }

    #[test]
    fn a_low_coast_below_a_rise_stays_land() -> Result<(), String> {
        // Sea west of sample 100; a flat 40 m coast for 2 km; east of it the
        // ground rises to 100 m (grounded ice, no ice shelf's front). It
        // stays land, at the data's height.
        let store = made_up(|i, _| {
            (i >= 100.0).then(|| (40.0 + (i - 104.0).max(0.0) * 60.0).min(100.0) as f32)
        });
        let mut s = Sampler::new(&store);
        for (m, g) in east(&mut s, 200.0, 100.0, 106.0, 5.0) {
            let (x, y) = sample_at(100.0 + m / 500.0, 200.0);
            let raw = s.one(Level::Coarse, x, y).ok_or("no tile")?;
            assert!(
                !g.sea && (g.h - raw.h).abs() < 0.1,
                "{m} m east of the coast: {} m{} where the data has {} m",
                g.h,
                if g.sea { ", sea" } else { "" },
                raw.h
            );
        }
        Ok(())
    }

    #[test]
    fn every_ice_front_is_a_cliff_of_its_own_height() -> Result<(), String> {
        // Ice shelves' fronts as the 500 m data smears them: (the shelf's
        // height, the ramp's length in cells, the ground beyond the shelf).
        // A low front over a long ramp, a high one, the Ross Ice Shelf's,
        // and a shelf with higher ground 3 km behind its front.
        for (top, ramp, behind) in [
            (15.0, 5.0, 0.0),
            (60.0, 5.0, 0.0),
            (47.0, 3.5, 0.0),
            (47.0, 4.0, 73.0),
        ] {
            let store = made_up(|i, _| {
                (i >= 100.0).then(|| {
                    top * smoothstep(99.0, 99.0 + ramp, i) as f32
                        + behind * smoothstep(110.0, 113.0, i) as f32
                })
            });
            let mut s = Sampler::new(&store);
            let along = east(&mut s, 200.0, 99.0, 110.0, 1.0);
            let what = format!("a {top} m shelf over a {ramp}-cell ramp, {behind} m more behind");
            let face = face(&along, top, 0.9).ok_or(format!("{what}: no front"))?;
            assert!(face <= 12.0, "{what}: the front falls over {face} m");
            // Behind the front, the shelf at its own height.
            let water = along.iter().rev().find(|(_, g)| g.sea).map_or(0.0, |p| p.0);
            for (m, g) in along.iter().filter(|(m, _)| *m > water + 20.0) {
                assert!(
                    (g.h - top).abs() < 0.1 * top,
                    "{what}: {m} m east of the sea the shelf stands {} m",
                    g.h
                );
            }
        }
        Ok(())
    }

    #[test]
    fn a_front_running_into_high_ground_fades_out_without_a_step() -> Result<(), String> {
        // A shelf's front whose height rises northward from 40 m to 200 m
        // (into ground too high for an ice shelf): along the ramp, north, no
        // step anywhere.
        let store = made_up(|i, j| {
            (i >= 100.0).then(|| {
                (40.0 + 160.0 * smoothstep(150.0, 250.0, j) as f32)
                    * smoothstep(99.0, 103.5, i) as f32
            })
        });
        let mut s = Sampler::new(&store);
        for k in 0..12 {
            let i = 100.0 + f64::from(k) * 0.25;
            let mut last: Option<f32> = None;
            for m in 0..10_000 {
                let (x, y) = sample_at(i, 140.0 + f64::from(m) * 0.01);
                let h = s.data(x, y, Level::Coarse).h;
                if let Some(l) = last {
                    assert!(
                        (h - l).abs() < 2.0,
                        "a step from {l} m to {h} m going north at sample {i}, row {}",
                        140.0 + f64::from(m) * 0.01
                    );
                }
                last = Some(h);
            }
        }
        Ok(())
    }

    #[test]
    fn a_front_slanting_across_the_data_is_drawn_straight() -> Result<(), String> {
        // A 50 m shelf whose front runs straight at 30 degrees to the data's
        // rows, drawn by a mesh 100 m between vertices: on lines east every
        // 20 m north, where the mesh's face crosses half the shelf's height
        // lies on a straight line, not stepping from vertex to vertex.
        let (sa, ca) = 30f64.to_radians().sin_cos();
        let across = move |i: f64, j: f64| (i - 100.0) * ca + (j - 200.0) * sa;
        let store = made_up(move |i, j| {
            let d = across(i, j);
            (d >= 0.0).then(|| 50.0 * smoothstep(-0.5, 3.5, d) as f32)
        });
        let mut s = Sampler::new(&store);
        let spacing = 100.0;
        // The mesh's height and wetness at `x`, `y`: blended between its vertices.
        let mut drawn = |x: f64, y: f64| {
            let (u, v) = (x / spacing, y / spacing);
            let (fu, fv) = ((u - u.floor()) as f32, (v - v.floor()) as f32);
            let mut h = |i: f64, j: f64| {
                let (vx, vy) = ((u.floor() + i) * spacing, (v.floor() + j) * spacing);
                let g = s.read(vx, vy, Level::Coarse, spacing as f32);
                [g.h, g.wet]
            };
            let (a, b, c, d) = (h(0.0, 0.0), h(1.0, 0.0), h(0.0, 1.0), h(1.0, 1.0));
            [0, 1].map(|k| {
                let at = |q: [f32; 2]| q.get(k).copied().unwrap_or(0.0);
                (at(a) + (at(b) - at(a)) * fu) * (1.0 - fv) + (at(c) + (at(d) - at(c)) * fu) * fv
            })
        };
        // Where the face is half up, and where the water starts.
        let (mut faces, mut waters) = (Vec::new(), Vec::new());
        for m in 0..100 {
            let j = 198.0 + f64::from(m) * 0.04;
            let i0 = 100.0 - (j - 200.0) * sa / ca;
            for (k, ends) in [(0, &mut faces), (1, &mut waters)] {
                let (mut a, mut b) = (i0 - 1.0, i0 + 4.0);
                for _ in 0..30 {
                    let mid = 0.5 * (a + b);
                    let (x, y) = sample_at(mid, j);
                    let [h, wet] = drawn(x, y);
                    if (k == 0 && h < 25.0) || (k == 1 && wet >= 0.5) {
                        a = mid;
                    } else {
                        b = mid;
                    }
                }
                // Metres across the front from its line through sample 100, 200.
                ends.push(across(b, j) * 500.0);
            }
        }
        for (what, ends) in [("face", faces), ("water's edge", waters)] {
            let worst = ends
                .windows(3)
                .map(|w| match w {
                    [a, b, c] => (a - 2.0 * b + c).abs(),
                    _ => 0.0,
                })
                .fold(0.0f64, f64::max);
            assert!(worst < 5.0, "the drawn {what} bends by {worst} m in 20 m");
        }
        Ok(())
    }

    #[test]
    fn a_fronts_top_stays_put_whatever_mesh_draws_it() -> Result<(), String> {
        // Where a mesh meets one twice as coarse, the edge seen from the
        // shelf (the face's top) must not step: at every spacing a mesh
        // draws with, up to 100 m, the top stands within a few metres of
        // the same place (centred on the ramp's middle, it moved 83 m).
        let store = made_up(|i, _| (i >= 100.0).then(|| 50.0 * smoothstep(99.0, 103.0, i) as f32));
        let mut s = Sampler::new(&store);
        let tops: Vec<f64> = [0.0f32, 3.125, 6.25, 12.5, 25.0, 50.0, 100.0]
            .iter()
            .map(|&spacing| {
                let (mut a, mut b) = (99.0, 104.0);
                for _ in 0..40 {
                    let mid = 0.5 * (a + b);
                    let (x, y) = sample_at(mid, 200.0);
                    if s.read(x, y, Level::Coarse, spacing).h >= 49.0 {
                        b = mid;
                    } else {
                        a = mid;
                    }
                }
                b * 500.0
            })
            .collect();
        let spread = tops.iter().fold(f64::MIN, |a, &b| a.max(b))
            - tops.iter().fold(f64::MAX, |a, &b| a.min(b));
        assert!(
            spread < 5.0,
            "the front's top moves {spread} m with the mesh"
        );
        Ok(())
    }

    #[test]
    fn the_heritage_ranges_pyramid_stands_on_four_sides_at_32_m() -> Result<(), String> {
        // The "pyramid" (79.98 S, 81.96 W), in REMA's 32 m data: its summit
        // within 150 m of the point, and from 50 to 200 m out the ground
        // falls on every side, north, east, south and west, between 0.4
        // and 1.5 m a metre (at 500 m it was a gentle bump).
        let store = store()?;
        let mut s = Sampler::new(&store);
        let (x0, y0) = antarctica::tiles::proj::to_map(-79.9776, -81.9589);
        let mut top = (f32::MIN, x0, y0);
        for j in -15..=15 {
            for i in -15..=15 {
                let (x, y) = (x0 + f64::from(i) * 10.0, y0 + f64::from(j) * 10.0);
                let h = s.data(x, y, Level::Fine).h;
                if h > top.0 {
                    top = (h, x, y);
                }
            }
        }
        let (h, x, y) = top;
        assert!(h > 1250.0, "the summit stands {h} m");
        let (xn, yn) = antarctica::tiles::proj::north(x, y);
        for (side, (dx, dy)) in [
            ("north", (xn, yn)),
            ("east", (yn, -xn)),
            ("south", (-xn, -yn)),
            ("west", (-yn, xn)),
        ] {
            let at = |s: &mut Sampler, d: f64| s.data(x + dx * d, y + dy * d, Level::Fine).h;
            let fall = f64::from(at(&mut s, 50.0) - at(&mut s, 200.0)) / 150.0;
            assert!(
                (0.4..=1.5).contains(&fall),
                "the {side} face falls {fall:.2} m a metre"
            );
        }
        Ok(())
    }

    /// A folder for a test's files, made afresh.
    fn scratch(name: &str) -> Result<PathBuf, String> {
        let d = std::env::temp_dir().join(format!("antarctica-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("32m")).map_err(|e| e.to_string())?;
        Ok(d)
    }

    /// A 32 m tile all at `h` metres, written into `dir`'s 32m folder.
    fn flat_fine(dir: &Path, tx: i32, ty: i32, h: f32) -> Result<(), String> {
        let mut t = Tile::sea(Level::Fine, tx, ty);
        t.heights.fill(antarctica::tiles::quantise(h));
        std::fs::write(dir.join(Level::Fine.file(tx, ty)), t.encode()).map_err(|e| e.to_string())
    }

    #[test]
    fn the_full_sets_32_m_tiles_are_read_where_the_repository_has_none() -> Result<(), String> {
        // A full set holding the 32 m tile at the Pole (all 2,800 m here):
        // there the ground is read from it; elsewhere, and with no full
        // set, from the 500 m data as before.
        let dir = scratch("full")?;
        let (tx, ty) = Level::Fine.tile_at(1.0, 1.0);
        flat_fine(&dir, tx, ty, 2800.0)?;
        // The tile's middle (its edges blend into the 500 m data, having no
        // 32 m tile beyond).
        let (mx, my) = Level::Fine.corner(tx, ty);
        let (mx, my) = (mx + 50_000.0, my + 50_000.0);
        let with = store()?.with_full(&dir);
        let without = store()?;
        let (mut a, mut b) = (Sampler::new(&with), Sampler::new(&without));
        let inside = a.data(mx, my, Level::Fine);
        assert!(
            inside.cell == 32.0 && (inside.h - 2800.0).abs() < 0.1,
            "{inside:?}"
        );
        assert_eq!(b.data(mx, my, Level::Fine).cell, 500.0);
        // 200 km off, no 32 m tile in either.
        assert_eq!(a.data(200_000.0, 0.0, Level::Fine).cell, 500.0);
        // The repository's own 32 m places are still its own.
        let (x, y) = antarctica::tiles::proj::to_map(-77.6, 162.5);
        assert_eq!(a.data(x, y, Level::Fine), b.data(x, y, Level::Fine));
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn walking_across_the_full_set_holds_a_bounded_number_of_tiles() -> Result<(), String> {
        // Twelve 32 m tiles in a row, 1,200 km: walked along, reading the
        // ground and letting go as the game does, never more than four held.
        let dir = scratch("walk")?;
        for k in 0..12 {
            flat_fine(&dir, 26 + k, 32, 2500.0)?;
        }
        let store = store()?.with_full(&dir);
        let mut most = 0;
        // From 20 km into the first to 20 km short of the last's far edge
        // (the row's ends blend into the 500 m data).
        let mut x = Level::Fine.corner(26, 32).0 + 20_000.0;
        while x < Level::Fine.corner(38, 32).0 - 20_000.0 {
            let mut s = Sampler::new(&store);
            let y = Level::Fine.corner(26, 32).1 + 50_000.0;
            assert_eq!(s.data(x, y, Level::Fine).cell, 32.0);
            store.forget_far(x, y);
            most = most.max(store.held(Level::Fine));
            x += 10_000.0;
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(most <= 4, "{most} 32 m tiles held at once");
        Ok(())
    }

    #[test]
    fn a_kept_tile_that_will_not_read_is_deleted_and_wanted_again() -> Result<(), String> {
        // A tile cut short (as a crash mid-write, or another game's
        // half-written file, would leave it).
        let dir = scratch("bad")?;
        std::fs::write(dir.join(Level::Fine.file(30, 30)), b"ANTT and then nothing")
            .map_err(|e| e.to_string())?;
        let store = store()?.with_full(&dir);
        assert!(store.has(Level::Fine, 30, 30));
        assert!(store.tile(Level::Fine, 30, 30).is_none());
        assert!(
            !store.has(Level::Fine, 30, 30),
            "a broken tile is still had"
        );
        assert!(!dir.join(Level::Fine.file(30, 30)).exists());
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn a_tile_made_before_the_kept_ones_were_cleared_is_not_published_after() -> Result<(), String>
    {
        let dir = scratch("epoch")?;
        let store = store()?.with_full(&dir);
        let epoch = store.epoch();
        // Cleared while the tile was being baked.
        store.forget_full(|| {});
        let mut ran = false;
        assert!(!store.publish(epoch, || {
            ran = true;
            Ok(vec![(30, 30)])
        })?);
        assert!(!ran && !store.has(Level::Fine, 30, 30));
        // Made after the clear: published.
        flat_fine(&dir, 30, 30, 100.0)?;
        assert!(store.publish(store.epoch(), || Ok(vec![(30, 30)]))?);
        assert!(store.has(Level::Fine, 30, 30));
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
