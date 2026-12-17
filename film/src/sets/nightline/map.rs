//! The world: an endless grid of square tiles, each a city of its own
//! (ring, radials, river, quarters) or a stretch of mountains, made on
//! demand as the car nears it.
//!
//! A tile is [`SIDE`] metres a side. Its key (i, j) says where: its middle
//! stands at (i, j) * SIDE in the world, and everything in it is kept in its
//! own terms, round its middle (a [`City`] reaching [`EXTENT`] each way). A
//! tile is a pure function of (seed, key): the same whenever and in
//! whatever order it is asked for.
//!
//! What crosses the edge between two tiles is a pure function of the seed
//! and of the row or column the edge lies in, so both tiles lay it in the
//! same place and it runs on across with no gap or step ([`Row`],
//! [`Column`]): a row's avenues along x and the road on from its east and
//! west radials, and its river, if it has one; a column's avenues along z
//! and the road on from its route across. The land's long swells are laid
//! in the world's terms, so the ground meets too. A mountain tile is
//! entered from one city beside it ([`entrance`]): that city's street out
//! meets the road up the pass at their edge.
//!
//! [`Map`] holds the tiles near the car: those within [`LOAD`] of it are
//! asked for (each made on a thread of its own), those beyond [`KEEP`] are let go.
//! Whatever asks about the world at a point (the wheels, the solver, the
//! traffic, the drawing) asks the map, which asks the tile under the
//! point, in that tile's terms.

use crate::sets::nightline::city::{Between, City, EXTENT, River};
use glam::DVec2;
use seed::{Noise, Rng};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// A tile's side, m.
pub const SIDE: f64 = 2.0 * EXTENT;
/// A tile is made when the car comes within this of its square, and let
/// go when the car is further than [`KEEP`] from it.
pub const LOAD: f64 = 1200.0;

/// Where a tile is in the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub i: i32,
    pub j: i32,
}

impl Key {
    pub const START: Key = Key { i: 0, j: 0 };

    pub fn new(i: i32, j: i32) -> Key {
        Key { i, j }
    }

    /// The tile a world point (x, z) is in.
    pub fn of(p: DVec2) -> Key {
        let k = |v: f64| ((v + EXTENT) / SIDE).floor() as i32;
        Key {
            i: k(p.x),
            j: k(p.y),
        }
    }

    /// Its middle in the world: what is added to a point in its terms.
    pub fn origin(self) -> DVec2 {
        DVec2::new(f64::from(self.i), f64::from(self.j)) * SIDE
    }

    /// The tile `di` along x and `dj` along z from it.
    pub fn step(self, di: i32, dj: i32) -> Key {
        Key {
            i: self.i.saturating_add(di),
            j: self.j.saturating_add(dj),
        }
    }

    /// The four that share an edge with it: +x, -x, +z, -z.
    pub fn neighbours(self) -> [Key; 4] {
        [
            self.step(1, 0),
            self.step(-1, 0),
            self.step(0, 1),
            self.step(0, -1),
        ]
    }

    /// How far a world point is from its square (0 inside it).
    pub fn distance(self, p: DVec2) -> f64 {
        let d = (p - self.origin()).abs() - DVec2::splat(EXTENT);
        d.max(DVec2::ZERO).length()
    }
}

/// What a tile is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A city: its ring, radials, river, quarters (`city.rs`).
    City,
    /// Mountains: the land rises away from the cities round it, and a pass
    /// climbs it from the one it is entered from (`mountain/`).
    Mountain,
}

/// A street that runs the length of a row (along x) or a column (along z)
/// of tiles: where across it, and its lanes each way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Avenue {
    pub at: f64,
    pub lanes: u32,
}

/// What a row of tiles shares (in its tiles' terms: z from the middle of
/// the row): the ring's half height in each, the line of its east and west
/// radials (their road on runs across the edges between its cities), its
/// river, if it has one (it runs on from tile to tile), and its avenues
/// along x that cross every edge.
#[derive(Clone, Debug)]
pub struct Row {
    pub hz: f64,
    pub radial: f64,
    pub river: Option<River>,
    pub avenues: Vec<Avenue>,
}

/// What a column of tiles shares (x from the middle of the column): the
/// ring's half width, the line of the route across (its road on runs across
/// the edges), and its avenues along z.
#[derive(Clone, Debug)]
pub struct Column {
    pub hx: f64,
    pub across: f64,
    pub avenues: Vec<Avenue>,
}

/// The ring's corners and the arcs its radials leave it by, as
/// `expressway.rs` lays them: a radial's line lies this far in from the
/// ring's side it does not leave.
const RADIAL_IN: f64 = 170.0 + 160.0;

/// The row next to the start's that holds its mountains: north or south of it.
pub fn mountain_row(seed: u32) -> i32 {
    if seed::unit(seed::mix(seed.into(), 0x6d6f_756e)) < 0.5 {
        -1
    } else {
        1
    }
}

/// Whether row `j` has a river (the start's always does; the mountains'
/// next to it never does).
pub fn river_row(seed: u32, j: i32) -> bool {
    j == 0
        || (j != mountain_row(seed) && seed::unit(seed::cell(seed.into(), 0x7269_7665, j, 0)) < 0.4)
}

/// One of the tile's lines: a free place for an avenue along a row or a
/// column, drawn from the windows the expressway leaves clear (its own
/// boulevards, the ring's sides, where its decks come down), as far as the
/// avenues reach (they keep out of where the radials come down near the
/// edge).
fn place(draw: &mut Rng, windows: &[(f64, f64)]) -> f64 {
    let total: f64 = windows.iter().map(|(a, b)| b - a).sum();
    let mut at = draw.between(0.0, total);
    for &(a, b) in windows {
        if at <= b - a {
            return a + at;
        }
        at -= b - a;
    }
    windows.first().map_or(0.0, |w| w.0)
}

/// Lanes for an avenue: two to four each way.
fn lanes(draw: &mut Rng) -> u32 {
    [2, 3, 3, 4].get(draw.below(4)).copied().unwrap_or(3)
}

/// The row `j` of `seed`.
pub fn row(seed: u32, j: i32) -> Row {
    let mut draw = Rng::stream(seed.into(), 0x0a0e_7011, j as u64);
    // (Tall enough that the east side holds the covered stretch, north of
    // where the way in from the east radial joins it, as `expressway.rs`
    // lays it.)
    let hz = draw.between(448.0, 452.0);
    // (The east and west radials leave the ring this far down their sides:
    // as far south as the west one's way in, joining its side a fork's
    // radius short of the south corner, lets.)
    let radial = hz - RADIAL_IN - draw.between(1.0, 7.0);
    let river = river_row(seed, j).then(|| {
        // Between the east-west radial and the ring's side, on one side
        // or the other: never along under a deck.
        let north = draw.unit() < 0.5;
        let half = draw.between(34.0, 46.0);
        let swing = [
            [
                draw.between(20.0, 38.0),
                draw.between(260.0, 380.0),
                draw.between(0.0, std::f64::consts::TAU),
            ],
            [
                draw.between(6.0, 14.0),
                draw.between(90.0, 140.0),
                draw.between(0.0, std::f64::consts::TAU),
            ],
        ];
        let river = River::new(0.0, swing, half);
        let room = river.reach() + 34.0;
        let z = if north {
            -hz + room
        } else {
            (radial + DECK_ROOM + room).min(hz - room)
        };
        River::new(z, swing, half)
    });
    // Avenues along x: clear of the radial's boulevard and the ring's
    // sides, out of the river, short of where the north and south radials
    // come down.
    let mut free = vec![
        (-560.0, -hz - 55.0),
        (-hz + 55.0, radial - 55.0),
        (radial + 55.0, hz - 55.0),
    ];
    if let Some(r) = &river {
        let wet = (r.z - r.reach() - 40.0, r.z + r.reach() + 40.0);
        free = free
            .into_iter()
            .flat_map(|(a, b)| [(a, b.min(wet.0)), (a.max(wet.1), b)])
            .filter(|(a, b)| b - a > 10.0)
            .collect();
    }
    let avenues = vec![Avenue {
        at: place(&mut draw, &free),
        lanes: lanes(&mut draw),
    }];
    Row {
        hz,
        radial,
        river,
        avenues,
    }
}

/// From a deck's middle line to past its boulevard, and room besides.
const DECK_ROOM: f64 = 40.0;

/// The column `i` of `seed`.
pub fn column(seed: u32, i: i32) -> Column {
    let mut draw = Rng::stream(seed.into(), 0x0c01_0a11, i as u64);
    let hx = draw.between(376.0, 382.0);
    let across = draw.between(-10.0, 10.0);
    // Clear of the route across, the north and south radials (about the
    // ring's half width less its corner in from either side), the ring's sides.
    let radials = hx - 170.0;
    let free = [
        (-560.0, -hx - 55.0),
        (-hx + 55.0, -radials - 70.0),
        (-radials + 70.0, across - 65.0),
        (across + 65.0, radials - 70.0),
        (radials + 70.0, hx - 55.0),
        (hx + 55.0, 560.0),
    ];
    let first = place(&mut draw, &free);
    // A second, the other side of the middle, when there is room.
    let other: Vec<(f64, f64)> = free
        .iter()
        .copied()
        .filter(|(a, b)| (a + b) * first < 0.0 && b - a > 30.0)
        .collect();
    let mut avenues = vec![Avenue {
        at: first,
        lanes: lanes(&mut draw),
    }];
    if !other.is_empty() && draw.unit() < 0.6 {
        avenues.push(Avenue {
            at: place(&mut draw, &other),
            lanes: lanes(&mut draw),
        });
    }
    Column {
        hx,
        across,
        avenues,
    }
}

/// What the tile at `key` is, for `seed`: cheap, for any tile however far
/// (the horizon asks it of tiles never made). Rows with a river are all
/// city; elsewhere the mountains lie in ranges, and the three tiles next
/// to the start on the mountains' row (the one beside it and the two
/// beside that) are always a range (the tile the other side of the start
/// never is: from the start, roads lead on every way).
pub fn kind(seed: u32, key: Key) -> Kind {
    if river_row(seed, key.j) || key == Key::new(0, -mountain_row(seed)) {
        return Kind::City;
    }
    // (The start's own range: three tiles wide, across the way the drive
    // begins facing.)
    if key.j == mountain_row(seed) && key.i.abs() <= 1 {
        return Kind::Mountain;
    }
    // (Smooth over the grid of tiles, changing over a few of them; 0..1.)
    let n = 0.5
        + 0.5
            * Noise::value(seed.into(), 0x7261_6e67)
                .at(f64::from(key.i) / 2.6, f64::from(key.j) / 1.7);
    if n > 0.64 { Kind::Mountain } else { Kind::City }
}

/// The city a mountain tile is entered from (north or south of it), if
/// any: its street out meets the road up the pass at their shared edge.
pub fn entrance(seed: u32, key: Key) -> Option<Key> {
    if kind(seed, key) != Kind::Mountain {
        return None;
    }
    if key == Key::new(0, mountain_row(seed)) {
        return Some(Key::START);
    }
    let sides: Vec<Key> = [key.step(0, -1), key.step(0, 1)]
        .into_iter()
        .filter(|k| kind(seed, *k) == Kind::City)
        .collect();
    Rng::new(seed::cell(seed.into(), 0x656e_7472, key.i, key.j))
        .pick(&sides)
        .copied()
}

/// Where along the edge between a mountain tile and the city it is
/// entered from the road crosses it: x in either's terms.
pub fn pass_at(seed: u32, mountain: Key) -> f64 {
    let mut draw = Rng::new(seed::cell(seed.into(), 0x7061_7373, mountain.i, mountain.j));
    let side = if draw.unit() < 0.5 { -1.0 } else { 1.0 };
    side * draw.between(440.0, 540.0)
}

/// A tile's own number (the start's is the world's seed).
pub fn tile_seed(seed: u32, key: Key) -> u32 {
    if key == Key::START {
        seed
    } else {
        seed::cell(seed.into(), 0x51ed, key.i, key.j) as u32
    }
}

/// One tile, made.
pub struct Tile {
    pub key: Key,
    pub kind: Kind,
    /// Its content, in its own terms (its middle at 0, 0).
    pub city: Arc<City>,
}

impl Tile {
    /// The tile at `key` of `seed`.
    pub fn generate(seed: u32, key: Key) -> Tile {
        Tile {
            key,
            kind: kind(seed, key),
            city: Arc::new(City::tile(seed, key)),
        }
    }

    /// Its middle in the world.
    pub fn origin(&self) -> DVec2 {
        self.key.origin()
    }
}

/// The tiles being made: each on a thread of its own (so the one the car
/// is coming to is never queued behind others), sent back as finished.
struct Worker {
    send: Sender<Tile>,
    made: Receiver<Tile>,
}

impl Worker {
    fn new() -> Worker {
        let (send, made) = channel::<Tile>();
        Worker { send, made }
    }

    /// Begins making the tile at `key` of `seed`; false if no thread could be had.
    fn ask(&self, seed: u32, key: Key) -> bool {
        let send = self.send.clone();
        std::thread::Builder::new()
            .name("nightline tile".into())
            .spawn(move || {
                let _ = send.send(Tile::generate(seed, key));
            })
            .is_ok()
    }
}

/// The tiles near the car, and the world's answers made from them.
pub struct Map {
    pub seed: u32,
    tiles: BTreeMap<Key, Arc<Tile>>,
    /// Keys asked of the worker and not yet back.
    asked: BTreeSet<Key>,
    worker: Option<Mutex<Worker>>,
    /// A map of one tile made by hand (a test's proving ground): nothing
    /// more is ever made.
    fixed: bool,
    /// Counts up each time a tile comes or goes (the drawing watches it).
    version: u64,
}

impl From<Arc<City>> for Map {
    fn from(city: Arc<City>) -> Map {
        Map::single(city)
    }
}

impl Map {
    /// The world of `seed` with the tiles round its start already made.
    pub fn new(seed: u32) -> Map {
        let start = {
            let city = City::tile(seed, Key::START);
            city.start.0
        };
        Map::around(seed, start)
    }

    /// The world of `seed` with the tiles round `at` already made.
    pub fn around(seed: u32, at: DVec2) -> Map {
        let mut map = Map {
            seed,
            tiles: BTreeMap::new(),
            asked: BTreeSet::new(),
            worker: None,
            fixed: false,
            version: 0,
        };
        map.load_now(at);
        map
    }

    /// One city made by hand at the origin, and nothing beyond it.
    pub fn single(city: Arc<City>) -> Map {
        let mut tiles = BTreeMap::new();
        let seed = city.seed;
        tiles.insert(
            Key::START,
            Arc::new(Tile {
                key: Key::START,
                kind: Kind::City,
                city,
            }),
        );
        Map {
            seed,
            tiles,
            asked: BTreeSet::new(),
            worker: None,
            fixed: true,
            version: 1,
        }
    }

    /// The world of `seed` with these tiles made, and no others ever (for
    /// a test to look at a few tiles side by side).
    pub fn only(seed: u32, keys: &[Key]) -> Map {
        let made: Vec<Tile> = std::thread::scope(|s| {
            let handles: Vec<_> = keys
                .iter()
                .map(|&k| s.spawn(move || Tile::generate(seed, k)))
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        Map {
            seed,
            tiles: made.into_iter().map(|t| (t.key, Arc::new(t))).collect(),
            asked: BTreeSet::new(),
            worker: None,
            fixed: true,
            version: 1,
        }
    }

    /// The keys of the tiles within `reach` of `at`.
    fn wanted(at: DVec2, reach: f64) -> Vec<Key> {
        let here = Key::of(at);
        let n = (reach / SIDE).ceil() as i32 + 1;
        (-n..=n)
            .flat_map(|dj| (-n..=n).map(move |di| here.step(di, dj)))
            .filter(|k| k.distance(at) <= reach)
            .collect()
    }

    /// Makes every tile within [`LOAD`] of `at` here and now (on a few threads).
    pub fn load_now(&mut self, at: DVec2) {
        let missing: Vec<Key> = Map::wanted(at, LOAD)
            .into_iter()
            .filter(|k| !self.tiles.contains_key(k))
            .collect();
        self.make(&missing);
    }

    /// Makes these tiles here and now (on a thread each), waiting for them.
    fn make(&mut self, keys: &[Key]) {
        if self.fixed || keys.is_empty() {
            return;
        }
        let seed = self.seed;
        let made: Vec<Tile> = std::thread::scope(|s| {
            let handles: Vec<_> = keys
                .iter()
                .map(|&k| s.spawn(move || Tile::generate(seed, k)))
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        for t in made {
            self.tiles.insert(t.key, Arc::new(t));
            self.version += 1;
        }
    }

    /// Where a drive begins: a place in the world, and the heading (0 is
    /// -z, growing to the right).
    pub fn start(&self) -> (DVec2, f64) {
        self.tile(Key::START).map_or((DVec2::ZERO, 0.0), |t| {
            (t.origin() + t.city.start.0, t.city.start.1)
        })
    }

    /// Counts up each time a tile comes or goes.
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn tile(&self, key: Key) -> Option<&Arc<Tile>> {
        self.tiles.get(&key)
    }

    /// Every tile made.
    pub fn tiles(&self) -> impl Iterator<Item = &Arc<Tile>> {
        self.tiles.values()
    }

    /// The tiles made that reach within `reach` of `p`.
    pub fn tiles_near(&self, p: DVec2, reach: f64) -> impl Iterator<Item = &Arc<Tile>> {
        self.tiles
            .values()
            .filter(move |t| t.key.distance(p) < reach)
    }

    /// Whether the tile under `p` is made (the car never goes where it is not).
    #[cfg(test)]
    pub fn ready(&self, p: DVec2) -> bool {
        self.tiles.contains_key(&Key::of(p))
    }

    /// The tile under `p` and `p` in its terms.
    pub fn under(&self, p: DVec2) -> Option<(&Tile, DVec2)> {
        let key = Key::of(p);
        let t = self.tiles.get(&key)?;
        Some((t, p - key.origin()))
    }

    /// The land under the roads (`City::land`).
    pub fn land(&self, x: f64, z: f64) -> f64 {
        self.under(DVec2::new(x, z))
            .map_or(0.0, |(t, l)| t.city.land(l.x, l.y))
    }

    /// The ground's height under any deck (`City::height`).
    pub fn height(&self, x: f64, z: f64) -> f64 {
        self.under(DVec2::new(x, z))
            .map_or(0.0, |(t, l)| t.city.height(l.x, l.y))
    }

    /// The highest surface no higher than `ceiling` (`City::surface`).
    pub fn surface(&self, x: f64, z: f64, ceiling: f64) -> f64 {
        self.under(DVec2::new(x, z))
            .map_or(0.0, |(t, l)| t.city.surface(l.x, l.y, ceiling))
    }

    /// Every surface at (x, z), the ground first (`City::layers`); off the
    /// map, level ground at 0 (as `surface`).
    pub fn layers(&self, x: f64, z: f64) -> (f64, Vec<f64>) {
        self.under(DVec2::new(x, z))
            .map_or((0.0, Vec::new()), |(t, l)| {
                let (ground, others) = t.city.layers(l.x, l.y);
                (ground, others.collect())
            })
    }

    /// How far onto raised ground (`City::kerb_at`).
    pub fn kerb_at(&self, p: DVec2) -> f64 {
        self.under(p).map_or(1.0, |(t, l)| t.city.kerb_at(l))
    }

    /// How far from the water (`City::water`).
    pub fn water(&self, p: DVec2) -> f64 {
        self.under(p).map_or(1.0e3, |(t, l)| t.city.water(l))
    }

    /// The quarter's inks at `p` (`City::inks`).
    pub fn inks(&self, p: DVec2) -> [u8; 2] {
        self.under(p).map_or([0, 1], |(t, l)| t.city.inks(l))
    }

}

