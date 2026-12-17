//! Buildings, derived by rules from the ground they stand on.
//!
//! Each block between streets is led by one kind of building, never the
//! kind that leads a block beside it. The block's ground is cut into lots
//! the way that kind wants them (a ring of narrow lots round a yard, a grid
//! of large ones, or the whole block), each lot kept clear of roads,
//! sidewalks, freeways, the railway and the water, and each lot raises one
//! building: mostly the block's kind, sometimes another its quarter allows.
//!
//! A building is a handful of [`Mass`]es: boxes and drums, some narrowing
//! upward, stacked and set beside each other by its kind's rule (a podium,
//! a shaft, setbacks, a crown, wings round a court, sheds, tanks, stacks,
//! canopies, signs, masts). The same masses are what is drawn (the shader
//! lays windows on them by their skin), what the car hits, and what the
//! tests ask about. Every mass stays inside its building's lot.

use crate::sets::nightline::city::{Between, Block, City, District, LAMP_HEIGHT, Lamp, ink};
use glam::DVec2;
use seed::Rng;
use xpbd::DVec3;

/// What a building is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    GlassTower,
    SetbackTower,
    RoundTower,
    SlimTower,
    Slab,
    PodiumTower,
    Hotel,
    OldBlock,
    RowHouse,
    Tenement,
    Warehouse,
    Factory,
    Tanks,
    Containers,
    CarPark,
    Mall,
    Shop,
    Motel,
    Fuel,
    Billboards,
    Plaza,
    Park,
    Square,
    CarLot,
    Stadium,
    PowerPlant,
    Station,
    Spire,
    Campanile,
    Konbini,
    Pachinko,
    Shrine,
}

/// Kinds that look alike from the street.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Family {
    Tower,
    Slab,
    Old,
    Works,
    Yard,
    Retail,
    Open,
}

impl Kind {
    pub fn family(self) -> Family {
        use Kind::*;
        match self {
            GlassTower | SetbackTower | RoundTower | SlimTower | Spire => Family::Tower,
            Slab | PodiumTower | Hotel | Tenement => Family::Slab,
            OldBlock | RowHouse | Campanile => Family::Old,
            Warehouse | Factory | PowerPlant | Station => Family::Works,
            Tanks | Containers => Family::Yard,
            Mall | Shop | Motel | Fuel | CarPark | Billboards | Konbini | Pachinko => {
                Family::Retail
            }
            Plaza | Park | Square | CarLot | Stadium | Shrine => Family::Open,
        }
    }

    /// One of a kind in a city, tall or wide or bright enough to steer by.
    pub fn landmark(self) -> bool {
        use Kind::*;
        matches!(self, Stadium | PowerPlant | Station | Spire | Campanile)
    }

    /// Takes a whole block's ground, which must all be clear.
    fn whole(self) -> bool {
        use Kind::*;
        matches!(self, Mall | Plaza | Square | Stadium | PowerPlant | Station)
    }

    /// Its lots lie in a ring round the block's rim: how deep from the
    /// street, and how wide along it at least and at most.
    fn rim(self) -> Option<(f64, f64, f64)> {
        use Kind::*;
        match self {
            RowHouse => Some((13.0, 6.5, 10.0)),
            OldBlock => Some((17.0, 14.0, 26.0)),
            Tenement => Some((18.0, 16.0, 24.0)),
            Shop => Some((24.0, 16.0, 30.0)),
            Motel => Some((22.0, 34.0, 50.0)),
            _ => None,
        }
    }

    /// Otherwise its lots are a grid: no longer than this a side, this far apart.
    fn grid(self) -> (f64, f64) {
        use Kind::*;
        match self {
            GlassTower => (46.0, 6.0),
            SetbackTower => (40.0, 5.0),
            RoundTower => (38.0, 7.0),
            SlimTower => (24.0, 6.0),
            Slab => (62.0, 8.0),
            PodiumTower => (58.0, 5.0),
            Hotel => (50.0, 6.0),
            Warehouse => (80.0, 6.0),
            Factory => (95.0, 6.0),
            Tanks => (70.0, 5.0),
            Containers => (90.0, 6.0),
            CarPark => (60.0, 5.0),
            Fuel => (36.0, 4.0),
            Billboards => (44.0, 10.0),
            Konbini => (30.0, 4.0),
            Pachinko => (40.0, 4.0),
            Shrine => (44.0, 6.0),
            Park => (90.0, 0.0),
            CarLot => (70.0, 4.0),
            _ => (50.0, 5.0),
        }
    }
}

/// The kinds that may lead a block of a quarter, each with how often.
fn palette(d: District) -> &'static [(Kind, f64)] {
    use Kind::*;
    match d {
        District::Downtown => &[
            (GlassTower, 4.0),
            (SetbackTower, 3.0),
            (RoundTower, 2.0),
            (PodiumTower, 3.0),
            (Hotel, 2.0),
            (Slab, 1.5),
            (CarPark, 1.0),
            (Plaza, 1.5),
            (Mall, 1.0),
            (Pachinko, 0.6),
            (Konbini, 0.6),
        ],
        District::Midtown => &[
            (Slab, 3.0),
            (PodiumTower, 3.0),
            (Tenement, 3.0),
            (Hotel, 2.0),
            (CarPark, 1.5),
            (OldBlock, 2.0),
            (SetbackTower, 2.0),
            (SlimTower, 2.0),
            (Mall, 1.0),
            (Pachinko, 1.0),
            (Konbini, 1.0),
        ],
        District::OldTown => &[
            (OldBlock, 5.0),
            (RowHouse, 4.0),
            (Tenement, 3.0),
            (Hotel, 1.5),
            (Square, 0.6),
            (Park, 0.5),
            (Warehouse, 0.8),
            (Shrine, 0.9),
            (Konbini, 0.6),
        ],
        District::Residential => &[
            (RowHouse, 4.0),
            (Tenement, 3.0),
            (SlimTower, 2.0),
            (Slab, 2.0),
            (OldBlock, 2.0),
            (Park, 1.0),
            (Shop, 1.0),
            (CarLot, 0.4),
            (Shrine, 0.6),
            (Konbini, 1.0),
        ],
        District::Industrial => &[
            (Factory, 3.0),
            (Warehouse, 4.0),
            (Tanks, 2.0),
            (Containers, 1.0),
            (CarLot, 1.0),
            (Billboards, 0.6),
        ],
        District::Docks => &[
            (Warehouse, 3.0),
            (Containers, 3.0),
            (Tanks, 2.0),
            (Factory, 2.0),
            (CarLot, 0.8),
        ],
        District::Waterfront => &[
            (Hotel, 3.0),
            (SlimTower, 3.0),
            (Slab, 2.0),
            (RoundTower, 2.0),
            (PodiumTower, 2.0),
            (Park, 2.0),
            (Mall, 1.0),
        ],
        District::Strip => &[
            (Shop, 4.0),
            (Pachinko, 3.0),
            (Konbini, 2.0),
            (Tenement, 2.0),
            (Motel, 1.5),
            (Mall, 1.0),
            (Fuel, 1.0),
            (Billboards, 1.0),
            (CarPark, 1.0),
        ],
        District::Park => &[(Park, 1.0)],
    }
}

/// How a mass's walls are drawn (scene.wgsl knows them by number).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Skin {
    /// Offices: a grid of windows, few lit.
    Grid = 0,
    /// Bands of glass the length of the wall, lit in runs.
    Ribbon = 1,
    /// Small windows in thick walls, many lit.
    Punched = 2,
    /// All glass between thin mullions.
    Curtain = 3,
    /// No windows: panels.
    Blank = 4,
    /// Ribbed sheet, a few high windows and dock doors.
    Shed = 5,
    /// A car park's open floors, lit all along.
    Decks = 6,
    /// A sign: it all glows.
    Sign = 7,
    /// A hoarding: big shapes of light.
    Billboard = 8,
    /// Plain and dark: concrete, steel.
    Solid = 9,
    /// A tree.
    Foliage = 10,
    /// A stadium's ribbed bowl.
    Bowl = 11,
    /// A floodlight: white.
    Flood = 12,
    /// A blade: a sign standing out from a wall, read down the street:
    /// glyphs in a column, in panels stacked up it.
    Blade = 13,
    /// A vending machine: its front all light, rows of lit goods.
    Vending = 14,
    /// A convenience store's band: stripes of its quarter's two inks.
    Fascia = 15,
    /// Lacquered wood under a lamp: it glows its quarter's first ink.
    Lit = 16,
}

/// A line of light at street level, broken into shop lengths.
pub const SHOP: u8 = 1;
/// A line of light along its top.
pub const CROWN: u8 = 2;
/// A tall lit ground floor.
pub const LOBBY: u8 = 4;
/// Fins of light up its height.
pub const FINS: u8 = 8;
/// Warning lights at its top.
pub const BEACON: u8 = 16;
/// Its windows are its quarter's first ink, and more of them are lit.
pub const WARM: u8 = 32;
/// Its underside glows (a canopy's lights).
pub const UNDERLIT: u8 = 64;
/// Every window lit.
pub const LIT: u8 = 128;

/// One solid piece of a building: a box, or a drum (`round`), standing on
/// the map round `centre`, `half` wide each way, from `bottom` to `top`;
/// `taper` times as wide at its top as at its foot.
#[derive(Clone, Copy, Debug)]
pub struct Mass {
    pub centre: DVec2,
    pub half: DVec2,
    pub bottom: f64,
    pub top: f64,
    pub round: bool,
    pub taper: f64,
    pub skin: Skin,
    pub flags: u8,
    pub seed: u32,
    /// The two inks of its quarter (0 sodium, 1 cyan, 2 magenta).
    pub inks: [u8; 2],
    /// The street's height at its building: floors are counted from there.
    pub street: f64,
}

impl Mass {
    /// How many walls it has.
    pub fn sides(&self) -> usize {
        if !self.round {
            return 4;
        }
        let r = self.half.max_element() * self.taper.max(1.0);
        if r < 1.0 {
            6
        } else if r < 3.0 {
            8
        } else if r < 7.0 {
            12
        } else if r < 30.0 {
            20
        } else {
            36
        }
    }

    /// Its outline `t` of the way up (0 its foot, 1 its top), corner after
    /// corner so that each wall's outside is to the left of the way round.
    pub fn outline(&self, t: f64) -> Vec<DVec2> {
        let half = self.half * (1.0 + (self.taper - 1.0) * t);
        if self.round {
            let n = self.sides();
            (0..n)
                .map(|i| {
                    let a = -std::f64::consts::TAU * i as f64 / n as f64;
                    self.centre + half * DVec2::new(a.cos(), a.sin())
                })
                .collect()
        } else {
            [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)]
                .into_iter()
                .map(|(x, z)| self.centre + half * DVec2::new(x, z))
                .collect()
        }
    }

    /// Whether the car can reach it: it comes within six metres of the street.
    pub fn solid(&self) -> bool {
        self.bottom < self.street + 6.0
    }

    /// From its middle to the furthest it reaches each way on the map.
    pub fn reach(&self) -> DVec2 {
        self.half * self.taper.max(1.0)
    }

}

/// One building: its lot on the map (everything of it stands inside), what
/// it is, which of its kind's forms, and its masses (the first, and how many).
#[derive(Clone, Copy, Debug)]
pub struct Building {
    pub centre: DVec2,
    pub half: DVec2,
    pub kind: Kind,
    pub variant: u8,
    pub first: u32,
    pub count: u32,
}

/// Everything raised on a city's blocks.
pub struct Raised {
    pub buildings: Vec<Building>,
    pub masses: Vec<Mass>,
    pub lamps: Vec<Lamp>,
    /// The kind that leads each block (none where nothing can stand).
    pub leads: Vec<Option<Kind>>,
}

/// A piece of ground on the map: its middle, and half its size.
#[derive(Clone, Copy, Debug)]
struct Rect {
    c: DVec2,
    h: DVec2,
}

impl Rect {
    fn of(lo: DVec2, hi: DVec2) -> Rect {
        Rect {
            c: (lo + hi) * 0.5,
            h: (hi - lo) * 0.5,
        }
    }
}

/// (a, b) along x and z, or along z and x.
fn along(x: bool, a: f64, b: f64) -> DVec2 {
    if x {
        DVec2::new(a, b)
    } else {
        DVec2::new(b, a)
    }
}

/// Cuts `r` into lots no longer than `most` a side, `gap` apart.
fn grid(r: Rect, most: f64, gap: f64, draw: &mut Rng, out: &mut Vec<Rect>) {
    let size = r.h * 2.0;
    if size.max_element() <= most {
        out.push(r);
        return;
    }
    let x = size.x >= size.y;
    let (len, wide) = if x { (size.x, r.h.y) } else { (size.y, r.h.x) };
    let n = (len / most).ceil().max(2.0);
    let cut = len * ((n * 0.5).floor() / n + draw.between(-0.14, 0.14) / n);
    for (a, b) in [(0.0, cut - gap * 0.5), (cut + gap * 0.5, len)] {
        let mid = (a + b) * 0.5 - len * 0.5;
        grid(
            Rect {
                c: r.c + along(x, mid, 0.0),
                h: along(x, (b - a) * 0.5, wide),
            },
            most,
            gap,
            draw,
            out,
        );
    }
}

/// Lots in a ring round the rim of `r`, each `deep` from the street and
/// between `least` and `most` wide along it, with the way each faces.
fn rim(r: Rect, (deep, least, most): (f64, f64, f64), draw: &mut Rng) -> Vec<(Rect, DVec2)> {
    let mut out = Vec::new();
    // A row along x or z from `from` to `to`, its middle `at` on the other axis.
    let mut row = |x: bool, from: f64, to: f64, at: f64, deep: f64, front: DVec2| {
        let mut a = from;
        while to - a > 3.0 {
            let mut wide = draw.between(least, most);
            if to - a - wide < least {
                wide = to - a;
            }
            out.push((
                Rect {
                    c: along(x, a + wide * 0.5, at),
                    h: along(x, wide * 0.5, deep * 0.5),
                },
                front,
            ));
            a += wide;
        }
    };
    let (lo, hi) = (r.c - r.h, r.c + r.h);
    if r.h.y * 2.0 < deep * 2.0 + 5.0 {
        // Too shallow for a yard: one row, facing the nearer street.
        row(true, lo.x, hi.x, r.c.y, r.h.y * 2.0, DVec2::NEG_Y);
    } else if r.h.x * 2.0 < deep * 2.0 + 5.0 {
        row(false, lo.y, hi.y, r.c.x, r.h.x * 2.0, DVec2::NEG_X);
    } else {
        row(true, lo.x, hi.x, lo.y + deep * 0.5, deep, DVec2::NEG_Y);
        row(true, lo.x, hi.x, hi.y - deep * 0.5, deep, DVec2::Y);
        row(
            false,
            lo.y + deep,
            hi.y - deep,
            lo.x + deep * 0.5,
            deep,
            DVec2::NEG_X,
        );
        row(
            false,
            lo.y + deep,
            hi.y - deep,
            hi.x - deep * 0.5,
            deep,
            DVec2::X,
        );
    }
    out
}

/// The parts of `r` building may stand on: all of it if it is clear,
/// otherwise its halves, and theirs, down to seven metres.
fn fit(city: &City, r: Rect, out: &mut Vec<Rect>) {
    if r.h.min_element() < 3.4 {
        return;
    }
    if city.clear(r.c, r.h) {
        out.push(r);
    } else if r.h.max_element() > 7.0 {
        let x = r.h.x >= r.h.y;
        let quarter = along(x, if x { r.h.x } else { r.h.y } * 0.5, 0.0);
        let half = r.h - quarter;
        fit(
            city,
            Rect {
                c: r.c - quarter,
                h: half,
            },
            out,
        );
        fit(
            city,
            Rect {
                c: r.c + quarter,
                h: half,
            },
            out,
        );
    }
}

/// The lot a building is raised on.
struct Lot {
    r: Rect,
    /// The ground's lowest and highest under it.
    low: f64,
    high: f64,
    seed: u32,
    inks: [u8; 2],
    /// Towards its street.
    front: DVec2,
    /// How much of downtown it is, 0..1.
    core: f64,
}

/// A building going up: its lot, and where its masses and lamps go.
struct Raise<'a> {
    city: &'a City,
    lot: Lot,
    masses: &'a mut Vec<Mass>,
    lamps: &'a mut Vec<Lamp>,
    /// Its draws, from its lot's seed.
    draw: Rng,
}

impl Raise<'_> {
    fn rnd(&mut self) -> f64 {
        f64::from(self.draw.unit())
    }
    fn between(&mut self, lo: f64, hi: f64) -> f64 {
        self.draw.between(lo, hi)
    }
    fn pick(&mut self, n: u8) -> u8 {
        self.draw.below(usize::from(n)) as u8
    }
    fn chance(&mut self, p: f64) -> bool {
        self.rnd() < p
    }
    fn half(&self) -> DVec2 {
        self.lot.r.h
    }
    /// Whether the lot is longer along x.
    fn long_x(&self) -> bool {
        self.lot.r.h.x >= self.lot.r.h.y
    }
    /// Half the lot's long and short measures.
    fn long_short(&self) -> (f64, f64) {
        let h = self.lot.r.h;
        (h.max_element(), h.min_element())
    }
    /// Half the lot's measure from front to back, and along the street.
    fn deep_wide(&self) -> (f64, f64) {
        let h = self.lot.r.h;
        if self.lot.front.x.abs() > 0.5 {
            (h.x, h.y)
        } else {
            (h.y, h.x)
        }
    }
    /// A place in the lot: `f` metres towards the street from its middle,
    /// `s` along the street.
    fn place(&self, f: f64, s: f64) -> DVec2 {
        let front = self.lot.front;
        front * f + DVec2::new(-front.y, front.x) * s
    }
    /// Half-sizes: `f` from front to back, `s` along the street.
    fn sized(&self, f: f64, s: f64) -> DVec2 {
        along(self.lot.front.x.abs() > 0.5, f, s)
    }

    /// A mass: its middle `at` metres from the lot's, `half` its size,
    /// from `y.0` to `y.1` above the street (from 0: from under the
    /// ground). It is kept inside the lot.
    #[allow(clippy::too_many_arguments)]
    fn mass(
        &mut self,
        at: DVec2,
        half: DVec2,
        y: (f64, f64),
        skin: Skin,
        flags: u8,
        round: bool,
        taper: f64,
    ) {
        let lot = &self.lot;
        let room = lot.r.h - DVec2::splat(0.02);
        let at = at.clamp(-room, room);
        let half = half.min((room - at.abs()) / taper.max(1.0));
        if half.min_element() < 0.08 || y.1 <= y.0 {
            return;
        }
        self.masses.push(Mass {
            centre: lot.r.c + at,
            half,
            bottom: if y.0 <= 0.0 {
                lot.low - 3.0
            } else {
                lot.high + y.0
            },
            top: lot.high + y.1,
            round,
            taper,
            skin,
            flags,
            seed: lot.seed,
            inks: lot.inks,
            street: lot.high,
        });
    }
    fn block(&mut self, at: DVec2, half: DVec2, y: (f64, f64), skin: Skin, flags: u8) {
        self.mass(at, half, y, skin, flags, false, 1.0);
    }
    fn drum(&mut self, at: DVec2, radius: f64, y: (f64, f64), skin: Skin, flags: u8) {
        self.mass(at, DVec2::splat(radius), y, skin, flags, true, 1.0);
    }
    /// A mass that narrows to `taper` of its foot at its top.
    #[allow(clippy::too_many_arguments)]
    fn spike(
        &mut self,
        at: DVec2,
        half: DVec2,
        y: (f64, f64),
        skin: Skin,
        flags: u8,
        round: bool,
        taper: f64,
    ) {
        self.mass(at, half, y, skin, flags, round, taper);
    }
    /// The last mass gets a seed of its own (its own colour, its own windows).
    fn own_seed(&mut self) {
        let seed = seed::mix(self.lot.seed.into(), self.masses.len() as u64) as u32;
        if let Some(m) = self.masses.last_mut() {
            m.seed = seed;
        }
    }
    /// A mast with warning lights, from `y` up `tall`.
    fn mast(&mut self, at: DVec2, y: f64, tall: f64) {
        self.block(at, DVec2::splat(0.35), (y, y + tall), Skin::Solid, BEACON);
    }
    /// A lamp post standing in the lot.
    fn lamp(&mut self, at: DVec2) {
        let room = self.lot.r.h - DVec2::splat(1.0);
        if room.min_element() < 0.0 {
            return;
        }
        let p = self.lot.r.c + at.clamp(-room, room);
        let y = self.city.height(p.x, p.y);
        self.lamps.push(Lamp {
            head: DVec3::new(p.x + 0.9, y + LAMP_HEIGHT, p.y),
            foot: DVec3::new(p.x, y, p.y),
            colour: ink(self.lot.inks[0]),
        });
    }
    /// A sign on a post at the lot's front corner: its board from `y` up `tall`.
    fn pylon(&mut self, y: f64, tall: f64, skin: Skin) {
        let (deep, wide) = self.deep_wide();
        let at = self.place(deep - 1.2, wide - 2.6);
        self.block(at, DVec2::splat(0.3), (0.0, y), Skin::Solid, 0);
        let board = self.sized(0.3, 2.4);
        self.block(at, board, (y, y + tall), skin, 0);
    }
    /// A tree: a cone.
    fn tree(&mut self, at: DVec2) {
        let (r, tall) = (self.between(1.5, 2.6), self.between(7.0, 13.0));
        self.spike(
            at,
            DVec2::splat(r),
            (0.0, tall),
            Skin::Foliage,
            0,
            true,
            0.1,
        );
        self.own_seed();
    }

    /// How tall a tower stands here: `low` at least, up to `more` higher
    /// in the middle of downtown.
    fn tall(&mut self, low: f64, more: f64) -> f64 {
        let core = self.lot.core;
        low + 0.35 * low * self.rnd() + core * core * more * self.rnd()
    }
}

fn glass_tower(r: &mut Raise) -> u8 {
    let v = r.pick(4);
    let inset = r.between(1.0, 3.5);
    let half = (r.half() - DVec2::splat(inset)).min(DVec2::splat(26.0));
    let tall = r.tall(45.0, 150.0);
    let fins = if r.chance(0.4) { FINS } else { 0 };
    let flags = LOBBY | fins;
    match v {
        0 => {
            r.block(DVec2::ZERO, half, (0.0, tall), Skin::Curtain, flags);
            r.block(
                DVec2::ZERO,
                half - DVec2::splat(3.0),
                (tall, tall + 3.0),
                Skin::Blank,
                0,
            );
            let mast = r.between(12.0, 30.0);
            r.mast(DVec2::ZERO, tall + 3.0, mast);
        }
        1 => {
            r.block(DVec2::ZERO, half, (0.0, tall), Skin::Curtain, flags);
            r.block(
                DVec2::ZERO,
                half - DVec2::splat(1.5),
                (tall, tall + 6.0),
                Skin::Curtain,
                LIT,
            );
        }
        2 => {
            r.block(DVec2::ZERO, half, (0.0, tall), Skin::Curtain, flags | CROWN);
            let cap = half.min_element() * 1.6;
            r.spike(
                DVec2::ZERO,
                half,
                (tall, tall + cap),
                Skin::Curtain,
                LIT,
                false,
                0.12,
            );
        }
        _ => {
            // Two shafts of unequal height, side by side.
            let x = half.x >= half.y;
            let (long, short) = (half.max_element(), half.min_element());
            for (side, part) in [(-1.0, 1.0), (1.0, 0.7)] {
                r.block(
                    along(x, side * (long * 0.5 + 0.4), 0.0),
                    along(x, long * 0.5 - 0.4, short),
                    (0.0, tall * part),
                    Skin::Curtain,
                    flags | CROWN,
                );
            }
        }
    }
    v
}

fn setback_tower(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let mut half = (r.half() - DVec2::splat(1.0)).min(DVec2::splat(24.0));
    let tall = r.tall(48.0, 170.0);
    let skin = if r.chance(0.5) {
        Skin::Punched
    } else {
        Skin::Grid
    };
    let steps = 3 + usize::from(r.pick(2));
    let mut y = 0.0;
    for (i, part) in [0.46, 0.26, 0.17, 0.11].into_iter().take(steps).enumerate() {
        let top = if i + 1 == steps {
            tall
        } else {
            y + tall * part
        };
        let flags = if i == 0 { LOBBY | SHOP } else { 0 } | if i + 1 == steps { CROWN } else { 0 };
        r.block(DVec2::ZERO, half, (y, top), skin, flags);
        y = top;
        half *= 0.78;
    }
    half /= 0.78;
    match v {
        0 => r.spike(
            DVec2::ZERO,
            half,
            (y, y + half.min_element() * 2.2),
            Skin::Solid,
            0,
            false,
            0.06,
        ),
        1 => {
            r.block(DVec2::ZERO, half * 0.6, (y, y + 7.0), Skin::Curtain, LIT);
            r.mast(DVec2::ZERO, y + 7.0, 18.0);
        }
        _ => {
            let x = half.x >= half.y;
            r.block(
                DVec2::ZERO,
                along(x, half.max_element() * 0.9, 0.3),
                (y + 0.8, y + 4.6),
                Skin::Sign,
                0,
            );
        }
    }
    v
}

fn round_tower(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let radius = (r.half().min_element() - 1.0).min(20.0);
    let tall = r.tall(42.0, 140.0);
    match v {
        0 => {
            r.drum(
                DVec2::ZERO,
                radius,
                (0.0, tall),
                Skin::Ribbon,
                LOBBY | CROWN,
            );
            let mast = r.between(10.0, 24.0);
            r.mast(DVec2::ZERO, tall, mast);
        }
        1 => {
            // A saucer near the top, wider than the shaft.
            let shaft = radius * 0.72;
            r.drum(DVec2::ZERO, shaft, (0.0, tall), Skin::Ribbon, LOBBY);
            r.drum(
                DVec2::ZERO,
                radius,
                (tall - 11.0, tall - 6.0),
                Skin::Ribbon,
                LIT | UNDERLIT,
            );
            r.mast(DVec2::ZERO, tall, 14.0);
        }
        _ => {
            r.drum(
                DVec2::ZERO,
                radius,
                (0.0, tall),
                Skin::Curtain,
                LOBBY | FINS,
            );
            r.spike(
                DVec2::ZERO,
                DVec2::splat(radius),
                (tall, tall + radius * 1.5),
                Skin::Curtain,
                LIT,
                true,
                0.06,
            );
        }
    }
    v
}

fn slim_tower(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let side = r.between(8.0, 11.0);
    let half = (r.half() - DVec2::splat(1.0)).min(DVec2::splat(side));
    let tall = r.tall(36.0, 60.0);
    match v {
        0 => {
            r.block(DVec2::ZERO, half, (0.0, tall), Skin::Punched, WARM | LOBBY);
            r.block(
                half * 0.3,
                half * 0.4,
                (tall, tall + 3.2),
                Skin::Blank,
                CROWN,
            );
        }
        1 => {
            r.block(
                DVec2::ZERO,
                half,
                (0.0, tall * 0.8),
                Skin::Punched,
                WARM | LOBBY,
            );
            r.block(
                half * 0.2,
                half * 0.8,
                (tall * 0.8, tall * 0.92),
                Skin::Punched,
                WARM,
            );
            r.block(
                half * 0.4,
                half * 0.6,
                (tall * 0.92, tall),
                Skin::Punched,
                WARM | CROWN,
            );
        }
        _ => r.block(
            DVec2::ZERO,
            half,
            (0.0, tall),
            Skin::Ribbon,
            WARM | LOBBY | CROWN,
        ),
    }
    v
}

fn slab(r: &mut Raise) -> u8 {
    let v = r.pick(4);
    let x = r.long_x();
    let (long, short) = r.long_short();
    let (long, short) = (long - 1.0, short - 1.0);
    let thick = r.between(6.0, 8.5).min(short);
    let tall = r.tall(28.0, 45.0) + 20.0 * r.rnd();
    match v {
        1 if short > thick * 2.0 + 3.5 => {
            for (side, part) in [(-1.0, 1.0), (1.0, 0.8)] {
                r.block(
                    along(x, 0.0, side * (short - thick)),
                    along(x, long, thick),
                    (0.0, tall * part),
                    Skin::Ribbon,
                    LOBBY,
                );
            }
        }
        2 if short > thick * 2.0 + 3.5 => {
            // An L: a bar along the back, a wing down one end.
            r.block(
                along(x, 0.0, short - thick),
                along(x, long, thick),
                (0.0, tall),
                Skin::Ribbon,
                LOBBY,
            );
            r.block(
                along(x, long - thick, -thick),
                along(x, thick, short - thick),
                (0.0, tall * 0.6),
                Skin::Ribbon,
                CROWN,
            );
        }
        3 => {
            // Raised over a lit ground floor.
            r.block(
                DVec2::ZERO,
                along(x, long - 3.0, thick - 2.0),
                (0.0, 5.0),
                Skin::Curtain,
                LIT,
            );
            r.block(
                DVec2::ZERO,
                along(x, long, thick),
                (5.0, tall),
                Skin::Ribbon,
                UNDERLIT | CROWN,
            );
        }
        _ => {
            r.block(
                DVec2::ZERO,
                along(x, long, thick),
                (0.0, tall),
                Skin::Ribbon,
                LOBBY,
            );
            r.block(
                along(x, long * 0.5, 0.0),
                along(x, 3.0, thick * 0.6),
                (tall, tall + 3.0),
                Skin::Blank,
                0,
            );
        }
    }
    v
}

fn podium_tower(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let base = r.half() - DVec2::splat(0.8);
    let low = r.between(10.0, 20.0);
    r.block(DVec2::ZERO, base, (0.0, low), Skin::Grid, SHOP | LOBBY);
    let part = r.between(0.45, 0.6);
    let shaft = (base * part)
        .max(DVec2::splat(7.0))
        .min(base - DVec2::splat(1.0));
    let corner = (base - shaft - DVec2::splat(1.5)).max(DVec2::ZERO);
    let tall = low + r.tall(40.0, 130.0);
    match v {
        1 if corner.max_element() > shaft.max_element() + 2.0 => {
            let x = corner.x >= corner.y;
            let off = along(x, corner.max_element(), 0.0);
            let small = along(
                x,
                shaft.max_element().min(corner.max_element() - 1.5),
                shaft.min_element(),
            );
            r.block(-off, small, (low, tall), Skin::Curtain, CROWN);
            r.block(
                off,
                small,
                (low, low + (tall - low) * 0.7),
                Skin::Curtain,
                CROWN,
            );
        }
        2 => {
            r.drum(
                corner,
                shaft.min_element(),
                (low, tall),
                Skin::Ribbon,
                CROWN,
            );
            r.mast(corner, tall, 12.0);
        }
        _ => {
            r.block(corner, shaft, (low, tall), Skin::Curtain, FINS);
            r.block(corner, shaft * 0.5, (tall, tall + 3.0), Skin::Blank, CROWN);
        }
    }
    r.block(
        -corner,
        (base - shaft).min(DVec2::splat(4.0)),
        (low, low + 2.6),
        Skin::Blank,
        0,
    );
    v
}

fn hotel(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let (deep, wide) = r.deep_wide();
    let tall = r.tall(30.0, 60.0);
    let flags = WARM | LOBBY | CROWN;
    // The house stands back from the street behind its canopy.
    let back = 2.6_f64.min(deep * 0.3);
    match v {
        1 => {
            let side = (deep - back).min(wide - 1.0).min(13.0);
            r.block(
                r.place(-back, 0.0),
                DVec2::splat(side),
                (0.0, tall * 1.3),
                Skin::Punched,
                flags,
            );
        }
        2 if deep > 14.0 && wide > 14.0 => {
            // A bar along the back and a wing down each side.
            let thick = 6.5;
            let bar = r.sized(thick, wide - 1.0);
            r.block(
                r.place(-(deep - thick - 0.5), 0.0),
                bar,
                (0.0, tall),
                Skin::Punched,
                flags,
            );
            let wing = r.sized(deep - thick - back * 0.5 - 0.5, thick * 0.8);
            for side in [-1.0, 1.0] {
                r.block(
                    r.place(thick - back * 0.5, side * (wide - 1.0 - thick * 0.8)),
                    wing,
                    (0.0, tall * 0.75),
                    Skin::Punched,
                    WARM | CROWN,
                );
            }
        }
        _ => {
            let thick = (deep - back).min(8.5);
            let bar = r.sized(thick, wide - 1.0);
            r.block(r.place(-back, 0.0), bar, (0.0, tall), Skin::Punched, flags);
        }
    }
    // The canopy over the door, the blade sign up one corner, the name on the roof.
    let canopy = r.sized(back.min(deep), 4.5_f64.min(wide));
    r.block(
        r.place(deep - back, 0.0),
        canopy,
        (4.0, 4.5),
        Skin::Blank,
        UNDERLIT,
    );
    let blade = r.sized(0.9, 0.25);
    r.block(
        r.place(deep - 1.2, wide - 1.6),
        blade,
        (8.0, 8.0 + tall * 0.4),
        Skin::Sign,
        0,
    );
    v
}

fn old_block(r: &mut Raise) -> u8 {
    let v = r.pick(4);
    let body = r.half() - DVec2::splat(0.35);
    let tall = r.between(14.0, 24.0);
    let flags = SHOP | WARM;
    match v {
        1 if body.min_element() > 11.0 => {
            // Four wings round a court.
            let thick = 6.5;
            for side in [-1.0, 1.0] {
                r.block(
                    DVec2::new(0.0, side * (body.y - thick)),
                    DVec2::new(body.x, thick),
                    (0.0, tall),
                    Skin::Punched,
                    flags,
                );
                r.block(
                    DVec2::new(side * (body.x - thick), 0.0),
                    DVec2::new(thick, body.y - 2.0 * thick),
                    (0.0, tall),
                    Skin::Punched,
                    flags,
                );
            }
        }
        2 => {
            r.block(DVec2::ZERO, body, (0.0, tall), Skin::Punched, flags);
            // A turret on the street corner under a cone.
            let (deep, wide) = r.deep_wide();
            let at = r.place(deep - 2.7, wide - 2.7);
            r.drum(at, 2.6, (0.0, tall + 4.0), Skin::Punched, WARM);
            r.spike(
                at,
                DVec2::splat(2.6),
                (tall + 4.0, tall + 9.0),
                Skin::Solid,
                0,
                true,
                0.08,
            );
        }
        3 => {
            r.block(DVec2::ZERO, body, (0.0, tall), Skin::Punched, flags);
            r.spike(
                DVec2::ZERO,
                body,
                (tall, tall + 3.6),
                Skin::Blank,
                0,
                false,
                0.84,
            );
        }
        _ => r.block(DVec2::ZERO, body, (0.0, tall), Skin::Punched, flags),
    }
    // The cornice: a thin course a little wider than the walls.
    if v != 3 {
        r.block(DVec2::ZERO, r.half(), (tall, tall + 0.45), Skin::Solid, 0);
    }
    v
}

fn row_house(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let body = r.half();
    let tall = r.between(8.0, 16.0);
    let flags = WARM | if r.chance(0.3) { SHOP } else { 0 };
    let (deep, _) = r.deep_wide();
    match v {
        1 => {
            r.block(DVec2::ZERO, body, (0.0, tall), Skin::Punched, flags);
            r.spike(
                DVec2::ZERO,
                body,
                (tall, tall + 3.0),
                Skin::Blank,
                0,
                false,
                0.35,
            );
        }
        2 => {
            // The top floor stands back from the street; a chimney behind.
            r.block(DVec2::ZERO, body, (0.0, tall - 3.0), Skin::Punched, flags);
            let top = r.sized(deep - 1.2, 1.0e3);
            r.block(
                r.place(-1.2, 0.0),
                top,
                (tall - 3.0, tall),
                Skin::Punched,
                WARM,
            );
            r.block(
                r.place(-deep * 0.5, 1.0),
                DVec2::splat(0.4),
                (tall, tall + 1.8),
                Skin::Solid,
                0,
            );
        }
        _ => {
            r.block(DVec2::ZERO, body, (0.0, tall), Skin::Punched, flags);
            r.block(DVec2::ZERO, body, (tall, tall + 0.5), Skin::Solid, 0);
        }
    }
    r.own_seed();
    v
}

fn tenement(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let body = r.half() - DVec2::splat(0.5);
    let tall = r.between(22.0, 40.0);
    let flags = WARM | SHOP;
    match v {
        2 if body.min_element() > 9.0 => {
            // A bar along the back, two wings to the street: a light well between.
            let (deep, wide) = r.deep_wide();
            let (deep, wide) = (deep - 0.5, wide - 0.5);
            let bar = r.sized(deep * 0.4, wide);
            r.block(
                r.place(-deep * 0.6, 0.0),
                bar,
                (0.0, tall),
                Skin::Punched,
                flags,
            );
            let wing = r.sized(deep * 0.6, wide * 0.36);
            for side in [-1.0, 1.0] {
                r.block(
                    r.place(deep * 0.4, side * wide * 0.64),
                    wing,
                    (0.0, tall),
                    Skin::Punched,
                    flags,
                );
            }
        }
        1 => {
            r.block(DVec2::ZERO, body, (0.0, tall), Skin::Punched, flags);
            for side in [-1.0, 1.0] {
                r.block(
                    body * DVec2::new(side * 0.5, 0.3),
                    DVec2::new(1.8, 2.4),
                    (tall, tall + 2.8),
                    Skin::Blank,
                    0,
                );
            }
        }
        _ => {
            r.block(DVec2::ZERO, body, (0.0, tall), Skin::Punched, flags);
            // A water tank on a stand.
            let at = body * 0.4;
            r.block(at, DVec2::splat(1.1), (tall, tall + 2.4), Skin::Solid, 0);
            r.drum(at, 1.9, (tall + 2.4, tall + 5.4), Skin::Solid, 0);
            r.spike(
                at,
                DVec2::splat(1.9),
                (tall + 5.4, tall + 6.6),
                Skin::Solid,
                0,
                true,
                0.1,
            );
        }
    }
    v
}

fn warehouse(r: &mut Raise) -> u8 {
    let v = r.pick(4);
    let (deep, wide) = r.deep_wide();
    let tall = r.between(8.0, 14.0);
    match v {
        1 => {
            // A long lit monitor down the roof.
            let body = r.half() - DVec2::splat(1.0);
            r.block(DVec2::ZERO, body, (0.0, tall), Skin::Shed, 0);
            let x = r.long_x();
            let (long, short) = r.long_short();
            r.block(
                DVec2::ZERO,
                along(x, long - 5.0, short * 0.22),
                (tall, tall + 2.2),
                Skin::Ribbon,
                LIT,
            );
        }
        2 => {
            // Two sheds of unequal height.
            let x = r.long_x();
            let (long, short) = r.long_short();
            for (side, h) in [(-1.0, tall), (1.0, tall * 0.7)] {
                r.block(
                    along(x, 0.0, side * short * 0.5),
                    along(x, long - 1.0, short * 0.5 - 0.5),
                    (0.0, h),
                    Skin::Shed,
                    0,
                );
                r.own_seed();
            }
        }
        3 => {
            // Offices on the street corner, the shed behind them.
            let (front, side) = (5.0_f64.min(deep * 0.4), 9.0_f64.min(wide * 0.5));
            let shed = r.sized(deep - 1.0 - front, wide - 1.0);
            r.block(r.place(-front, 0.0), shed, (0.0, tall), Skin::Shed, 0);
            let office = r.sized(front, side);
            r.block(
                r.place(deep - 1.0 - front, wide - 1.0 - side),
                office,
                (0.0, 10.5),
                Skin::Grid,
                SHOP,
            );
        }
        _ => {
            // A canopy over the loading doors.
            let shed = r.sized(deep - 2.5, wide - 1.0);
            r.block(r.place(-1.5, 0.0), shed, (0.0, tall), Skin::Shed, 0);
            let canopy = r.sized(1.5, wide * 0.6);
            r.block(
                r.place(deep - 2.5, 0.0),
                canopy,
                (4.6, 5.0),
                Skin::Blank,
                UNDERLIT,
            );
        }
    }
    v
}

fn factory(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let (deep, wide) = r.deep_wide();
    let tall = r.between(10.0, 16.0);
    // The works at the back; the yard, with its stacks and silos, on the street.
    let yard = (deep * 0.35).min(14.0);
    if v == 2 {
        // A saw-tooth of parallel sheds.
        let n = ((wide * 2.0) / 14.0).floor().clamp(2.0, 6.0);
        let each = (wide - 1.0) / n;
        for i in 0..n as usize {
            let s = -(wide - 1.0) + each * (2.0 * i as f64 + 1.0);
            let shed = r.sized(deep - yard, each - 0.15);
            let h = tall * if i % 2 == 0 { 1.0 } else { 0.72 };
            r.block(r.place(-yard, s), shed, (0.0, h), Skin::Shed, 0);
        }
    } else {
        let shed = r.sized(deep - yard, wide - 1.0);
        r.block(r.place(-yard, 0.0), shed, (0.0, tall), Skin::Shed, 0);
    }
    // One works in three has a stack; a few of those, two.
    let stacks = usize::from(r.chance(0.34)) * (1 + usize::from(r.chance(0.3)));
    for i in 0..stacks {
        let foot = r.between(1.5, 2.3);
        let h = r.between(34.0, 62.0);
        let at = r.place(deep - yard * 0.5, -wide * 0.6 + i as f64 * 7.0);
        r.spike(
            at,
            DVec2::splat(foot),
            (0.0, h),
            Skin::Solid,
            BEACON,
            true,
            0.55,
        );
    }
    if v >= 1 {
        let silos = 2 + usize::from(r.pick(3));
        let radius = (yard * 0.42).min(4.2);
        let h = r.between(13.0, 22.0);
        for i in 0..silos {
            let at = r.place(
                deep - yard * 0.5,
                wide * 0.1 + i as f64 * (2.0 * radius + 0.6),
            );
            r.drum(at, radius, (0.0, h), Skin::Solid, CROWN);
        }
    }
    v
}

fn tanks(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let half = r.half() - DVec2::splat(1.5);
    let radius = if v == 1 {
        r.between(4.0, 5.5)
    } else {
        r.between(8.0, 12.0)
    }
    .min(half.min_element());
    let pitch = 2.0 * radius + 3.5;
    let count = |h: f64| ((2.0 * h + 3.5) / pitch).floor().max(1.0) as usize;
    let (nx, nz) = (count(half.x), count(half.y));
    for iz in 0..nz {
        for ix in 0..nx {
            if !r.chance(0.85) {
                continue;
            }
            let at = DVec2::new(
                (ix as f64 - (nx as f64 - 1.0) * 0.5) * pitch,
                (iz as f64 - (nz as f64 - 1.0) * 0.5) * pitch,
            );
            let h = radius * r.between(0.8, 1.3);
            r.drum(at, radius, (0.0, h), Skin::Solid, CROWN);
            r.own_seed();
        }
    }
    if v == 2 {
        // A pipe rack on posts along one side.
        let x = r.long_x();
        let (long, short) = r.long_short();
        r.block(
            along(x, 0.0, short - 1.0),
            along(x, long - 2.0, 0.5),
            (4.6, 5.3),
            Skin::Solid,
            0,
        );
        let posts = ((long * 2.0 - 4.0) / 12.0).floor().max(1.0) as usize;
        for i in 0..=posts {
            let s = -(long - 2.5) + (2.0 * long - 5.0) * i as f64 / posts as f64;
            r.block(
                along(x, s, short - 1.0),
                DVec2::splat(0.25),
                (0.0, 4.6),
                Skin::Solid,
                0,
            );
        }
    }
    v
}

fn containers(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let x = r.long_x();
    let (long, short) = r.long_short();
    // Stacks in rows along the lot, lanes between.
    let (len, width) = (6.1, 2.6);
    let rows = ((2.0 * short - 4.0) / (2.0 * width + 5.0)).floor().max(1.0) as usize;
    let per = ((2.0 * long - 4.0) / (2.0 * len + 1.2)).floor().max(1.0) as usize;
    for row in 0..rows {
        let s = (row as f64 - (rows as f64 - 1.0) * 0.5) * (2.0 * width + 5.0);
        for k in 0..per {
            if !r.chance(0.75) {
                continue;
            }
            let a = (k as f64 - (per as f64 - 1.0) * 0.5) * (2.0 * len + 1.2);
            let high = 2.6 * f64::from(1 + r.pick(4));
            r.block(
                along(x, a, s),
                along(x, len, width),
                (0.0, high),
                Skin::Blank,
                0,
            );
            r.own_seed();
        }
    }
    if v == 1 && long > 22.0 && short > 14.0 {
        // A gantry crane astride the stacks: four legs, two beams, a boom.
        let (reach, span) = (10.0, short - 2.0);
        let tall = r.between(24.0, 32.0);
        for a in [-reach, reach] {
            for s in [-span, span] {
                r.block(
                    along(x, a, s),
                    DVec2::splat(0.7),
                    (0.0, tall),
                    Skin::Solid,
                    0,
                );
            }
            r.block(
                along(x, a, 0.0),
                along(x, 0.9, span + 0.7),
                (tall, tall + 2.4),
                Skin::Solid,
                BEACON,
            );
        }
        r.block(
            DVec2::ZERO,
            along(x, reach, 1.6),
            (tall + 2.4, tall + 4.2),
            Skin::Solid,
            0,
        );
        r.block(
            along(x, 0.0, span * 0.4),
            DVec2::splat(1.6),
            (tall - 3.2, tall),
            Skin::Curtain,
            LIT,
        );
    }
    if v == 2 && long > 18.0 && short > 12.0 {
        // A quay crane, its boom raised for the night: four legs, a girder
        // across their tops running out past both ends, the frame its stays
        // hang from, and the boom standing up from its front end.
        let (gauge, span, legs) = (7.0, short - 1.5, r.between(16.0, 20.0));
        let wide = span - 5.0;
        for a in [-gauge, gauge] {
            for s in [-wide, wide] {
                r.block(
                    along(x, a, s),
                    DVec2::splat(0.8),
                    (0.0, legs),
                    Skin::Solid,
                    0,
                );
            }
            r.block(
                along(x, a, 0.0),
                along(x, 0.9, wide + 0.8),
                (legs, legs + 2.0),
                Skin::Solid,
                0,
            );
        }
        r.block(
            DVec2::ZERO,
            along(x, 1.6, span),
            (legs + 2.0, legs + 4.5),
            Skin::Solid,
            BEACON,
        );
        r.block(
            along(x, 0.0, -(span - 4.0)),
            along(x, 3.0, 3.5),
            (legs + 4.5, legs + 9.0),
            Skin::Blank,
            CROWN,
        );
        r.block(
            along(x, 0.0, wide),
            along(x, 1.2, 0.8),
            (legs + 4.5, legs + 22.0),
            Skin::Solid,
            BEACON,
        );
        r.spike(
            along(x, 0.0, span - 1.2),
            along(x, 1.4, 1.0),
            (legs + 2.0, legs + 40.0),
            Skin::Solid,
            BEACON,
            false,
            0.6,
        );
        r.block(
            along(x, 0.0, span * 0.3),
            DVec2::splat(1.4),
            (legs - 1.5, legs + 2.0),
            Skin::Curtain,
            LIT,
        );
    }
    v
}

fn car_park(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let x = r.long_x();
    let (long, short) = r.long_short();
    let (long, short) = (long - 1.0, short - 1.0);
    let tall = 3.0 * f64::from(4 + r.pick(5));
    let v = if r.chance(0.3) && short > 4.0 { 3 } else { v };
    match v {
        3 => {
            // A parking tower: cars lifted into a slim shaft; lit up one
            // edge, its sign a blade up the other, the way in lit below.
            let (deep, wide) = r.deep_wide();
            let (d, w) = ((deep - 0.5).min(8.0), (wide - 1.0).min(4.5));
            let high = r.between(26.0, 42.0);
            r.block(
                r.place(deep - 0.5 - d, 0.0),
                r.sized(d, w),
                (0.0, high),
                Skin::Blank,
                FINS | CROWN,
            );
            r.block(
                r.place(deep - 0.6, 0.0),
                r.sized(0.4, (w - 0.5).min(3.0)),
                (0.0, 3.4),
                Skin::Curtain,
                LIT,
            );
            r.block(
                r.place(deep - 0.4, -(w - 0.3)),
                r.sized(0.4, 0.2),
                (4.0, high - 2.0),
                Skin::Blade,
                0,
            );
            r.own_seed();
        }
        1 if long > 22.0 => {
            // A round ramp at one end.
            let radius = short.min(7.0);
            r.block(
                along(x, -radius, 0.0),
                along(x, long - radius, short),
                (0.0, tall),
                Skin::Decks,
                0,
            );
            r.drum(
                along(x, long - radius, 0.0),
                radius,
                (0.0, tall + 1.2),
                Skin::Decks,
                CROWN,
            );
        }
        2 => {
            r.block(
                DVec2::ZERO,
                along(x, long, short),
                (0.0, tall),
                Skin::Decks,
                0,
            );
            // A stair tower with the sign on it.
            let at = along(x, long - 2.2, short - 2.2);
            r.block(
                at,
                DVec2::splat(2.2),
                (tall, tall + 4.5),
                Skin::Blank,
                CROWN,
            );
            r.block(
                at,
                along(x, 0.3, 2.0),
                (tall + 4.5, tall + 8.0),
                Skin::Sign,
                0,
            );
        }
        _ => r.block(
            DVec2::ZERO,
            along(x, long, short),
            (0.0, tall),
            Skin::Decks,
            CROWN,
        ),
    }
    v
}

fn mall(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let (deep, wide) = r.deep_wide();
    let tall = r.between(11.0, 16.0);
    let hall = r.sized(deep - 4.0, wide - 2.0);
    r.block(r.place(-2.0, 0.0), hall, (0.0, tall), Skin::Blank, CROWN);
    // The entrance: a tall lit box of glass in the middle of the front.
    let door = r.sized(2.4, (wide * 0.25).min(12.0));
    r.block(
        r.place(deep - 3.6, 0.0),
        door,
        (0.0, tall + 3.0),
        Skin::Curtain,
        LIT,
    );
    // Signs along the front wall.
    for side in [-1.0, 1.0] {
        let sign = r.sized(0.35, (wide * 0.16).min(9.0));
        r.block(
            r.place(deep - 5.7, side * wide * 0.55),
            sign,
            (5.0, 9.0),
            Skin::Sign,
            0,
        );
        r.own_seed();
    }
    match v {
        0 => {
            let radius = (deep.min(wide) * 0.3).min(16.0);
            r.spike(
                r.place(-2.0, 0.0),
                DVec2::splat(radius),
                (tall, tall + radius * 0.6),
                Skin::Curtain,
                LIT,
                true,
                0.4,
            );
        }
        1 => {
            for side in [-1.0, 1.0] {
                let anchor = r.sized((deep - 4.0) * 0.8, wide * 0.18);
                r.block(
                    r.place(-2.0, side * (wide - 2.0 - wide * 0.18)),
                    anchor,
                    (tall, tall + 6.0),
                    Skin::Blank,
                    0,
                );
            }
        }
        _ => {
            for side in [-1.0, 1.0] {
                let board = r.sized(0.3, (wide * 0.2).min(8.0));
                r.block(
                    r.place(deep * 0.3, side * wide * 0.45),
                    board,
                    (tall + 2.0, tall + 7.5),
                    Skin::Billboard,
                    0,
                );
                r.own_seed();
            }
        }
    }
    v
}

fn shop(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let (deep, wide) = r.deep_wide();
    let tall = r.between(4.5, 7.0);
    // Parking in front where the lot is deep enough.
    let back = if deep > 9.0 { 5.0 } else { 0.5 };
    match v {
        1 if deep > 7.0 && wide > 7.0 => {
            // A diner: a lit drum under a wider roof.
            let radius = (deep - 1.0).min(wide - 1.0).min(6.5) - 0.8;
            r.drum(DVec2::ZERO, radius, (0.0, 4.2), Skin::Ribbon, LIT);
            r.drum(DVec2::ZERO, radius + 0.8, (4.2, 4.9), Skin::Sign, UNDERLIT);
        }
        2 => {
            // A big box behind a hoarding of a front.
            let body = r.sized(deep - back - 0.8, wide - 1.0);
            r.block(r.place(-back, 0.0), body, (0.0, tall), Skin::Blank, 0);
            let front = r.sized(0.4, wide - 1.0);
            r.block(
                r.place(deep - 2.0 * back - 0.4, 0.0),
                front,
                (0.0, tall + 4.0),
                Skin::Billboard,
                0,
            );
        }
        _ => {
            let body = r.sized(deep - back - 0.5, wide - 1.0);
            r.block(r.place(-back, 0.0), body, (0.0, tall), Skin::Blank, SHOP);
            let fascia = r.sized(0.3, wide - 1.0);
            r.block(
                r.place(deep - 2.0 * back - 0.2, 0.0),
                fascia,
                (tall - 1.6, tall + 0.4),
                Skin::Sign,
                0,
            );
        }
    }
    if back > 1.0 {
        let y = r.between(7.0, 10.0);
        r.pylon(y, 4.5, Skin::Billboard);
    }
    r.own_seed();
    v
}

fn motel(r: &mut Raise) -> u8 {
    let v = r.pick(2);
    let (deep, wide) = r.deep_wide();
    let thick = 5.5_f64.min(deep * 0.45);
    let bar = r.sized(thick, wide - 1.0);
    r.block(
        r.place(-(deep - thick - 0.5), 0.0),
        bar,
        (0.0, 6.4),
        Skin::Punched,
        WARM | LIT,
    );
    if v == 1 && deep > 12.0 {
        let wing = r.sized(deep - thick - 3.0, thick * 0.8);
        r.block(
            r.place(thick - 2.5, -(wide - 1.0 - thick * 0.8)),
            wing,
            (0.0, 6.4),
            Skin::Punched,
            WARM | LIT,
        );
    }
    // The office by the street, and the sign.
    let office = r.sized(2.5, 3.5);
    r.block(
        r.place(deep - 4.0, wide * 0.5),
        office,
        (0.0, 3.6),
        Skin::Curtain,
        LIT,
    );
    r.pylon(11.0, 5.0, Skin::Sign);
    v
}

fn fuel(r: &mut Raise) -> u8 {
    let v = r.pick(2);
    let (deep, wide) = r.deep_wide();
    // A canopy on four posts, lit underneath; the kiosk behind it.
    let roof = r.sized((deep * 0.45).min(5.5), (wide - 2.5).min(10.0));
    let at = r.place(deep * 0.3, 0.0);
    r.block(at, roof, (5.2, 5.9), Skin::Blank, UNDERLIT | CROWN);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let post = at + (roof - DVec2::splat(0.8)) * DVec2::new(sx, sz);
        r.block(post, DVec2::splat(0.22), (0.0, 5.2), Skin::Solid, 0);
    }
    let kiosk = r.sized(2.6, (wide * 0.5).min(5.0));
    r.block(
        r.place(-(deep - 3.2), 0.0),
        kiosk,
        (0.0, 3.6),
        Skin::Curtain,
        LIT,
    );
    if v == 1 {
        r.pylon(8.0, 5.0, Skin::Sign);
    }
    v
}

fn billboards(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let (_, wide) = r.deep_wide();
    // On posts: at roof height, or high enough to be read from a freeway.
    let y = if v == 1 { 15.0 } else { 6.5 };
    let board = (wide * 0.7).clamp(3.0, 8.0);
    let panel = r.sized(0.3, board);
    for s in [-board * 0.6, board * 0.6] {
        r.block(r.place(0.0, s), DVec2::splat(0.3), (0.0, y), Skin::Solid, 0);
    }
    r.block(r.place(0.3, 0.0), panel, (y, y + 5.5), Skin::Billboard, 0);
    if v == 2 {
        // Another, back to back.
        r.block(r.place(-0.9, 0.0), panel, (y, y + 5.5), Skin::Billboard, 0);
        r.own_seed();
    }
    v
}

fn plaza(r: &mut Raise) -> u8 {
    let v = r.pick(2);
    let (deep, wide) = r.deep_wide();
    let side = (deep.min(wide) * 0.36).clamp(8.0, 20.0);
    let tall = r.tall(80.0, 170.0);
    let at = r.place(-(deep - side - 2.0), 0.0);
    r.block(
        at,
        DVec2::splat(side),
        (0.0, tall),
        Skin::Curtain,
        LOBBY | FINS | CROWN,
    );
    r.block(
        at,
        DVec2::splat(side * 0.5),
        (tall, tall + 4.0),
        Skin::Blank,
        0,
    );
    r.mast(at, tall + 4.0, 22.0);
    // Open ground before it: lamps, a row of trees each side, a piece of sculpture.
    for (f, s) in [(1.0, -1.0), (1.0, 1.0), (0.2, -1.0), (0.2, 1.0)] {
        r.lamp(r.place((deep - 4.0) * f, (wide - 4.0) * s));
    }
    let trees = ((deep * 2.0 - 8.0) / 9.0).floor().max(0.0) as usize;
    for i in 0..trees {
        for s in [-1.0, 1.0] {
            let at = r.place(deep - 6.0 - i as f64 * 9.0, s * (wide - 9.0));
            if at.distance(r.place(-(deep - side - 2.0), 0.0)) > side * 1.5 + 3.0 {
                r.tree(at);
            }
        }
    }
    if v == 1 {
        r.spike(
            r.place(deep * 0.55, 0.0),
            DVec2::splat(1.4),
            (0.0, 7.0),
            Skin::Sign,
            0,
            true,
            0.2,
        );
    } else {
        r.drum(
            r.place(deep * 0.55, 0.0),
            4.0,
            (0.0, 0.7),
            Skin::Solid,
            CROWN,
        );
    }
    v
}

fn park(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let half = r.half() - DVec2::splat(3.0);
    // Trees on a loose grid, a path's lamps through the middle each way.
    let pitch = 12.0;
    let count = |h: f64| ((2.0 * h) / pitch).floor().max(0.0) as usize;
    let centre_clear = if v == 0 { 0.0 } else { 9.0 };
    for iz in 0..=count(half.y) {
        for ix in 0..=count(half.x) {
            let at = DVec2::new(
                -half.x + ix as f64 * pitch + r.between(-3.5, 3.5),
                -half.y + iz as f64 * pitch + r.between(-3.5, 3.5),
            );
            let path = at.x.abs() < 3.5 || at.y.abs() < 3.5;
            if r.chance(0.7) && !path && at.length() > centre_clear {
                r.tree(at.clamp(-half, half));
            }
        }
    }
    let lamps = |h: f64| ((2.0 * h) / 30.0).floor().max(0.0) as usize;
    for i in 0..=lamps(half.x) {
        r.lamp(DVec2::new(-half.x + 15.0 + i as f64 * 30.0, 2.0));
    }
    for i in 0..=lamps(half.y) {
        r.lamp(DVec2::new(2.0, -half.y + 15.0 + i as f64 * 30.0));
    }
    match v {
        1 if half.min_element() > 8.0 => {
            // A bandstand.
            r.drum(DVec2::ZERO, 4.5, (0.0, 3.4), Skin::Ribbon, LIT);
            r.spike(
                DVec2::ZERO,
                DVec2::splat(5.2),
                (3.4, 6.0),
                Skin::Solid,
                0,
                true,
                0.08,
            );
        }
        2 if half.min_element() > 8.0 => {
            r.spike(
                DVec2::ZERO,
                DVec2::splat(1.1),
                (0.0, 15.0),
                Skin::Solid,
                CROWN,
                false,
                0.2,
            );
        }
        _ => {}
    }
    v
}

fn square(r: &mut Raise) -> u8 {
    let v = r.pick(2);
    let half = r.half() - DVec2::splat(4.0);
    // Lamps round its rim.
    let count = |h: f64| ((2.0 * h) / 20.0).ceil().max(1.0) as usize;
    let (nx, nz) = (count(half.x), count(half.y));
    for i in 0..=nx {
        for s in [-1.0, 1.0] {
            r.lamp(DVec2::new(
                -half.x + 2.0 * half.x * i as f64 / nx as f64,
                s * half.y,
            ));
        }
    }
    for i in 1..nz {
        for s in [-1.0, 1.0] {
            r.lamp(DVec2::new(
                s * half.x,
                -half.y + 2.0 * half.y * i as f64 / nz as f64,
            ));
        }
    }
    if v == 0 {
        // A fountain: a low basin, a lit jet.
        r.drum(DVec2::ZERO, 5.0, (0.0, 0.8), Skin::Solid, CROWN);
        r.drum(DVec2::ZERO, 0.6, (0.0, 3.2), Skin::Sign, 0);
    } else {
        // An obelisk on a plinth.
        r.block(DVec2::ZERO, DVec2::splat(2.6), (0.0, 1.6), Skin::Solid, 0);
        r.spike(
            DVec2::ZERO,
            DVec2::splat(1.2),
            (1.6, 17.0),
            Skin::Solid,
            CROWN,
            false,
            0.2,
        );
    }
    v
}

fn car_lot(r: &mut Raise) -> u8 {
    let v = r.pick(2);
    let half = r.half() - DVec2::splat(2.0);
    let x = r.long_x();
    let (long, short) = (half.max_element(), half.min_element());
    // Rows of parked cars, lamps among them, a lit booth at the gate.
    let rows = ((2.0 * short) / 11.0).floor().max(1.0) as usize;
    let bays = ((2.0 * long) / 3.0).floor().max(1.0) as usize;
    for row in 0..rows {
        let s = (row as f64 - (rows as f64 - 1.0) * 0.5) * 11.0;
        for bay in 0..bays {
            let a = (bay as f64 - (bays as f64 - 1.0) * 0.5) * 3.0;
            if bay % 8 == 4 {
                r.lamp(along(x, a, s + 3.2));
            } else if r.chance(0.3) {
                r.block(
                    along(x, a, s),
                    along(x, 0.9, 2.2),
                    (0.0, 1.4),
                    Skin::Blank,
                    0,
                );
                r.own_seed();
            }
        }
    }
    let (deep, wide) = r.deep_wide();
    r.block(
        r.place(deep - 2.0, -(wide - 2.0)),
        DVec2::splat(1.4),
        (0.0, 2.8),
        Skin::Curtain,
        LIT,
    );
    if v == 1 {
        r.pylon(7.0, 3.5, Skin::Sign);
    }
    v
}

fn stadium(r: &mut Raise) -> u8 {
    let v = r.pick(2);
    let room = r.half() - DVec2::splat(9.0);
    let tall = r.between(24.0, 32.0);
    // The bowl leans outward; a ring of light round its rim.
    r.spike(
        DVec2::ZERO,
        room / 1.1,
        (0.0, tall),
        Skin::Bowl,
        CROWN,
        true,
        1.1,
    );
    // Four floodlight masts at the corners.
    let mast = r.between(46.0, 54.0);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let at = (r.half() - DVec2::splat(2.5)) * DVec2::new(sx, sz);
        r.block(at, DVec2::splat(0.6), (0.0, mast), Skin::Solid, 0);
        r.block(at, DVec2::new(2.4, 0.4), (mast, mast + 3.6), Skin::Flood, 0);
    }
    if v == 1 {
        // The name over the gate.
        let (deep, wide) = r.deep_wide();
        let sign = r.sized(0.4, wide * 0.3);
        r.block(r.place(deep - 3.0, 0.0), sign, (7.0, 11.0), Skin::Sign, 0);
        for s in [-1.0, 1.0] {
            r.block(
                r.place(deep - 3.0, s * wide * 0.28),
                DVec2::splat(0.4),
                (0.0, 7.0),
                Skin::Solid,
                0,
            );
        }
    }
    v
}

fn power_plant(r: &mut Raise) -> u8 {
    let v = r.pick(2);
    let x = r.long_x();
    let (long, short) = r.long_short();
    let (long, short) = (long - 2.0, short - 2.0);
    // The turbine hall, the boiler house beside it, the stacks in a row.
    r.block(
        along(x, -long * 0.5, 0.0),
        along(x, long * 0.45, short * 0.6),
        (0.0, 26.0),
        Skin::Blank,
        CROWN,
    );
    r.block(
        along(x, -long * 0.5, 0.0),
        along(x, long * 0.2, short * 0.4),
        (26.0, 48.0),
        Skin::Blank,
        BEACON,
    );
    let stacks = 2 + usize::from(r.pick(2));
    let tall = r.between(95.0, 135.0);
    for i in 0..stacks {
        let at = along(x, long * 0.12 + i as f64 * 11.0, -short * 0.55);
        r.spike(
            at,
            DVec2::splat(3.6),
            (0.0, tall),
            Skin::Solid,
            BEACON,
            true,
            0.6,
        );
    }
    if v == 1 && short > 26.0 {
        // A cooling tower.
        let radius = (short * 0.42).min(22.0);
        let at = along(x, long - radius - 1.0, short - radius - 1.0);
        r.spike(
            at,
            DVec2::splat(radius),
            (0.0, radius * 2.4),
            Skin::Solid,
            CROWN,
            true,
            0.66,
        );
    } else {
        for i in 0..3 {
            let at = along(x, long * 0.3 + f64::from(i) * 15.0, short * 0.5);
            r.drum(at, 6.0, (0.0, 9.0), Skin::Solid, CROWN);
        }
    }
    v
}

fn station(r: &mut Raise) -> u8 {
    let v = r.pick(2);
    let x = r.long_x();
    let (long, short) = r.long_short();
    let (long, short) = (long - 1.5, short - 1.5);
    let head = 12.0_f64.min(long * 0.3);
    // The train shed with its lit monitor; the head house; the clock tower.
    r.block(
        along(x, head, 0.0),
        along(x, long - head, short * 0.8),
        (0.0, 15.0),
        Skin::Shed,
        0,
    );
    r.block(
        along(x, head, 0.0),
        along(x, long - head - 4.0, short * 0.2),
        (15.0, 18.0),
        Skin::Ribbon,
        LIT,
    );
    r.block(
        along(x, -(long - head), 0.0),
        along(x, head, short),
        (0.0, 20.0),
        Skin::Punched,
        WARM | LOBBY | SHOP | CROWN,
    );
    let tall = r.between(38.0, 48.0);
    let at = along(x, -(long - 3.6), if v == 0 { short - 3.6 } else { 0.0 });
    r.block(at, DVec2::splat(3.5), (0.0, tall), Skin::Punched, WARM);
    r.block(at, DVec2::splat(3.2), (tall, tall + 4.5), Skin::Flood, 0);
    r.spike(
        at,
        DVec2::splat(3.5),
        (tall + 4.5, tall + 11.0),
        Skin::Solid,
        0,
        false,
        0.08,
    );
    v
}

fn spire(r: &mut Raise) -> u8 {
    let v = r.pick(2);
    let mut half = (r.half() - DVec2::splat(2.0)).min(DVec2::splat(24.0));
    let tall = r.between(215.0, 285.0);
    let mut y = 0.0;
    for (i, part) in [0.5, 0.25, 0.15, 0.1].into_iter().enumerate() {
        let top = y + tall * part;
        let skin = if v == 0 { Skin::Curtain } else { Skin::Grid };
        r.block(
            DVec2::ZERO,
            half,
            (y, top),
            skin,
            FINS | CROWN | if i == 0 { LOBBY } else { 0 },
        );
        y = top;
        half *= 0.76;
    }
    r.block(DVec2::ZERO, half, (y, y + 9.0), Skin::Curtain, LIT);
    r.mast(DVec2::ZERO, y + 9.0, 46.0);
    v
}

fn campanile(r: &mut Raise) -> u8 {
    let v = r.pick(2);
    let side = 3.4_f64.min(r.half().min_element() - 0.5);
    let tall = r.between(38.0, 52.0);
    r.block(
        DVec2::ZERO,
        DVec2::splat(side),
        (0.0, tall),
        Skin::Punched,
        WARM,
    );
    // The belfry, lit, under a spire or a flat cap.
    r.block(
        DVec2::ZERO,
        DVec2::splat(side - 0.3),
        (tall, tall + 6.0),
        Skin::Curtain,
        LIT,
    );
    if v == 0 {
        r.spike(
            DVec2::ZERO,
            DVec2::splat(side),
            (tall + 6.0, tall + 15.0),
            Skin::Solid,
            0,
            false,
            0.05,
        );
    } else {
        r.block(
            DVec2::ZERO,
            DVec2::splat(side + 0.3),
            (tall + 6.0, tall + 6.8),
            Skin::Solid,
            CROWN,
        );
    }
    v
}

fn konbini(r: &mut Raise) -> u8 {
    let v = r.pick(2);
    let (deep, wide) = r.deep_wide();
    // Parking in front where the lot is deep enough.
    let back = if deep > 12.0 { 5.5 } else { 0.0 };
    let body_deep = ((2.0 * deep - back) * 0.5 - 0.3).min(9.0);
    let body_wide = (wide - 0.4).min(11.0);
    let front = deep - back;
    r.block(
        r.place(front - body_deep, 0.0),
        r.sized(body_deep, body_wide),
        (0.0, 4.4),
        Skin::Blank,
        0,
    );
    // All glass along the front, every light on behind it; the band of the
    // chain's stripes over it.
    r.block(
        r.place(front - 0.2, 0.0),
        r.sized(0.2, body_wide - 0.3),
        (0.0, 3.0),
        Skin::Curtain,
        LIT,
    );
    r.block(
        r.place(front - 0.15, 0.0),
        r.sized(0.25, body_wide),
        (3.0, 4.1),
        Skin::Fascia,
        0,
    );
    if back > 1.0 {
        // Machines by the door, and the chain's sign on a post.
        for k in 0..2 {
            r.block(
                r.place(front + 0.4, body_wide - 0.6 - f64::from(k)),
                r.sized(0.37, 0.48),
                (0.0, 1.85),
                Skin::Vending,
                0,
            );
            r.own_seed();
        }
        if v == 1 {
            r.pylon(5.5, 2.4, Skin::Fascia);
        }
    }
    v
}

fn pachinko(r: &mut Raise) -> u8 {
    let v = r.pick(3);
    let (deep, wide) = r.deep_wide();
    let tall = r.between(10.0, 16.0);
    r.block(
        r.place(-0.2, 0.0),
        r.sized(deep - 0.6, wide - 0.4),
        (0.0, tall),
        Skin::Blank,
        CROWN,
    );
    // The front is one wall of light: its doors lit all along, its name in
    // big glyphs over them.
    let face = r.sized(0.3, wide - 0.6);
    r.block(
        r.place(deep - 0.4, 0.0),
        face,
        (0.0, 4.2),
        Skin::Curtain,
        LIT,
    );
    r.block(
        r.place(deep - 0.4, 0.0),
        face,
        (4.2, tall - 0.4),
        Skin::Sign,
        0,
    );
    r.own_seed();
    match v {
        0 => {
            // A tower of a sign on the roof's front corner.
            let high = r.between(8.0, 14.0);
            r.block(
                r.place(deep - 2.0, wide - 2.0),
                r.sized(0.4, 1.6),
                (tall, tall + high),
                Skin::Blade,
                0,
            );
            r.own_seed();
        }
        1 => {
            r.block(
                r.place(deep * 0.2, 0.0),
                r.sized(0.3, (wide * 0.6).min(9.0)),
                (tall + 1.0, tall + 6.5),
                Skin::Billboard,
                0,
            );
        }
        _ => {
            // A drum of light on the corner.
            let radius = (deep.min(wide) * 0.3).min(3.5);
            r.drum(
                r.place(deep - radius - 0.4, wide - radius - 0.4),
                radius,
                (tall, tall + 4.0),
                Skin::Sign,
                UNDERLIT,
            );
        }
    }
    v
}

fn shrine(r: &mut Raise) -> u8 {
    let (deep, wide) = r.deep_wide();
    let v = if r.half().min_element() > 13.0 {
        r.pick(3)
    } else {
        0
    };
    // The gate at the front: two posts, a tie beam between them and a
    // lintel across their tops, wider than they are.
    let gate = (wide * 0.45).clamp(1.4, 3.0);
    let tall = gate * 1.6 + 1.6;
    let f = deep - 1.4;
    for side in [-1.0, 1.0] {
        r.drum(r.place(f, side * gate), 0.24, (0.0, tall), Skin::Lit, 0);
    }
    r.block(
        r.place(f, 0.0),
        r.sized(0.15, gate + 0.35),
        (tall - 0.9, tall - 0.65),
        Skin::Lit,
        0,
    );
    r.block(
        r.place(f, 0.0),
        r.sized(0.28, gate + 0.95),
        (tall, tall + 0.45),
        Skin::Lit,
        0,
    );
    // Lanterns either side of the way in.
    let way = (deep - 4.0).max(0.0);
    let lanterns = (way / 4.0).floor().min(4.0) as usize;
    for k in 0..lanterns {
        for side in [-1.0, 1.0] {
            let at = r.place(f - 2.5 - 4.0 * k as f64, side * (gate - 0.3));
            r.block(at, DVec2::splat(0.22), (0.0, 1.1), Skin::Solid, 0);
            r.block(at, DVec2::splat(0.3), (1.1, 1.6), Skin::Lit, LIT);
        }
    }
    let back = -deep * 0.35;
    match v {
        2 => {
            // A pagoda: five storeys, each under its own wide eaves, lit
            // from under, a finial on top.
            let mut half = (r.half().min_element() * 0.32).min(5.0);
            let mut y = 0.0;
            for _ in 0..5 {
                let storey = 3.2;
                r.block(
                    r.place(back, 0.0),
                    DVec2::splat(half),
                    (y, y + storey),
                    Skin::Punched,
                    WARM,
                );
                r.block(
                    r.place(back, 0.0),
                    DVec2::splat(half + 1.3),
                    (y + storey, y + storey + 0.4),
                    Skin::Solid,
                    UNDERLIT,
                );
                y += storey + 0.4;
                half *= 0.86;
            }
            r.mast(r.place(back, 0.0), y, 7.0);
        }
        1 => {
            // A hall under a deep roof.
            let hall = (r.half().min_element() * 0.5).min(8.0);
            r.block(
                r.place(back, 0.0),
                DVec2::splat(hall),
                (0.0, 4.6),
                Skin::Punched,
                WARM | LOBBY,
            );
            r.spike(
                r.place(back, 0.0),
                DVec2::splat(hall + 1.6),
                (4.6, 4.6 + hall * 0.6),
                Skin::Solid,
                UNDERLIT,
                false,
                0.3,
            );
        }
        _ => {
            // A small shrine on a plinth.
            let at = r.place(back.max(f - 4.0), 0.0);
            r.block(at, DVec2::splat(1.3), (0.0, 0.8), Skin::Solid, 0);
            r.block(at, DVec2::splat(0.9), (0.8, 2.4), Skin::Lit, LIT);
            r.spike(
                at,
                DVec2::splat(1.4),
                (2.4, 3.3),
                Skin::Solid,
                0,
                false,
                0.2,
            );
        }
    }
    // Old trees behind.
    let h = r.half();
    let gate_at = r.place(f, 0.0);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let at = DVec2::new(sx * (h.x - 3.0), sz * (h.y - 3.0));
        if h.min_element() > 7.0 && (at - gate_at).length() > 6.0 && r.chance(0.7) {
            r.tree(at);
        }
    }
    v
}

/// Whether `m`'s top covers `p` on the map.
fn covers(m: &Mass, p: DVec2) -> bool {
    let half = m.half * m.taper.min(1.0);
    if m.round {
        (p - m.centre).length() < half.x
    } else {
        ((p - m.centre).abs() - half).max_element() < 0.0
    }
}

/// The street side of a building in a busy quarter, raised after the
/// building on the strip `cut` deep that was kept for it at the front of
/// its lot: blades standing out from its front wall (read down the
/// street), a sign on its roof, vending machines against its wall.
/// `first` is its first mass; `busy` how much of all that there is.
fn frontage(r: &mut Raise, first: usize, cut: f64, busy: f64, blades: bool) {
    let (deep, wide) = r.deep_wide();
    let wall = deep - cut;
    let centre = r.lot.r.c;
    // The highest roof of this building over a place in its lot, above the street.
    let roof = |r: &Raise, f: f64, s: f64| -> Option<f64> {
        let p = centre + r.place(f, s);
        r.masses
            .iter()
            .skip(first)
            .filter(|m| covers(m, p))
            .map(|m| m.top - r.lot.high)
            .reduce(f64::max)
    };
    if blades {
        let room = 2.0 * wide - 3.0;
        let slots = (room / 7.5).floor().clamp(1.0, 4.0) as usize;
        for k in 0..slots {
            if !r.chance(busy) {
                continue;
            }
            let s = -wide + 1.5 + room * (k as f64 + 0.5) / slots as f64 + r.between(-1.0, 1.0);
            let Some(top) = roof(r, wall - 0.5, s) else {
                continue;
            };
            let y0 = r.between(2.9, 3.6);
            let y1 = if top < 9.0 {
                top + r.between(1.0, 3.0)
            } else {
                (top - 0.6).min(y0 + r.between(5.0, 17.0))
            };
            if y1 - y0 < 2.0 {
                continue;
            }
            let (f0, f1) = (wall - 0.6, deep - 0.05);
            r.block(
                r.place((f0 + f1) * 0.5, s),
                r.sized((f1 - f0) * 0.5, 0.16),
                (y0, y1),
                Skin::Blade,
                0,
            );
            r.own_seed();
        }
        // A sign on the roof, on legs, facing the street.
        let f = wall - 1.4;
        let half = (wide * 0.35).min(7.0);
        if r.chance(busy * 0.5) {
            let tops = [-half, 0.0, half].map(|s| roof(r, f, s));
            if let [Some(a), Some(b), Some(c)] = tops
                && (a - b).abs() < 0.1
                && (b - c).abs() < 0.1
                && b < 60.0
            {
                for s in [-half + 0.4, half - 0.4] {
                    r.block(
                        r.place(f, s),
                        DVec2::splat(0.12),
                        (b, b + 1.0),
                        Skin::Solid,
                        0,
                    );
                }
                let high = r.between(2.4, 4.4);
                r.block(
                    r.place(f, 0.0),
                    r.sized(0.2, half),
                    (b + 1.0, b + 1.0 + high),
                    Skin::Sign,
                    0,
                );
                r.own_seed();
            }
        }
    }
    // A row of vending machines against the wall.
    if cut >= 0.9 && r.chance(0.5 * busy + 0.15) {
        let n = 1 + r.pick(3);
        let span = f64::from(n);
        if 2.0 * wide - 3.0 > span {
            let s0 = r.between(-wide + 1.5, wide - 1.5 - span);
            for k in 0..n {
                r.block(
                    r.place(wall + 0.4, s0 + 0.5 + f64::from(k)),
                    r.sized(0.37, 0.48),
                    (0.0, 1.85),
                    Skin::Vending,
                    0,
                );
                r.own_seed();
            }
        }
    }
}

/// A great screen of light up the front of a building that looks onto the
/// scramble crossing, where its front wall comes to the lot's edge.
fn screen(r: &mut Raise, first: usize) {
    let (deep, wide) = r.deep_wide();
    let p = r.lot.r.c + r.place(deep - 0.8, 0.0);
    let Some(top) = r
        .masses
        .iter()
        .skip(first)
        .filter(|m| covers(m, p))
        .map(|m| m.top - r.lot.high)
        .reduce(f64::max)
    else {
        return;
    };
    let half = (wide - 1.0).min(9.0);
    let high = (top - 1.5).min(7.0 + half * 1.2);
    if top < 14.0 || half < 3.0 {
        return;
    }
    r.block(
        r.place(deep - 0.3, 0.0),
        r.sized(0.25, half),
        (7.0, high),
        Skin::Billboard,
        0,
    );
    r.own_seed();
}

fn derive(kind: Kind, r: &mut Raise) -> u8 {
    use Kind::*;
    match kind {
        GlassTower => glass_tower(r),
        SetbackTower => setback_tower(r),
        RoundTower => round_tower(r),
        SlimTower => slim_tower(r),
        Slab => slab(r),
        PodiumTower => podium_tower(r),
        Hotel => hotel(r),
        OldBlock => old_block(r),
        RowHouse => row_house(r),
        Tenement => tenement(r),
        Warehouse => warehouse(r),
        Factory => factory(r),
        Tanks => tanks(r),
        Containers => containers(r),
        CarPark => car_park(r),
        Mall => mall(r),
        Shop => shop(r),
        Motel => motel(r),
        Fuel => fuel(r),
        Billboards => billboards(r),
        Plaza => plaza(r),
        Park => park(r),
        Square => square(r),
        CarLot => car_lot(r),
        Stadium => stadium(r),
        PowerPlant => power_plant(r),
        Station => station(r),
        Spire => spire(r),
        Campanile => campanile(r),
        Konbini => konbini(r),
        Pachinko => pachinko(r),
        Shrine => shrine(r),
    }
}

/// One of `options` by its weight.
fn weighted(options: &[(Kind, f64)], draw: &mut Rng) -> Option<Kind> {
    let total: f64 = options.iter().map(|o| o.1).sum();
    let mut at = draw.between(0.0, total);
    for &(kind, weight) in options {
        at -= weight;
        if at <= 0.0 {
            return Some(kind);
        }
    }
    options.last().map(|o| o.0)
}

/// Raises every block of `city`.
pub fn raise(city: &City) -> Raised {
    let blocks = &city.blocks;
    let mut out = Raised {
        buildings: Vec::new(),
        masses: Vec::new(),
        lamps: Vec::new(),
        leads: vec![None; blocks.len()],
    };
    // Each block's ground, and whether all of it is clear.
    let ground: Vec<Option<Rect>> = blocks
        .iter()
        .map(|b| {
            let (lo, hi) = b.inner();
            ((hi - lo).min_element() >= 8.0).then(|| Rect::of(lo, hi))
        })
        .collect();
    let whole: Vec<bool> = ground
        .iter()
        .map(|g| g.is_some_and(|r| city.clear(r.c, r.h)))
        .collect();
    // The landmarks first, each on the block that suits it best.
    let centre = city.sites.first().map_or(DVec2::ZERO, |s| s.at);
    let old = city
        .sites
        .iter()
        .find(|s| s.district == District::OldTown)
        .map_or(centre, |s| s.at);
    let land =
        |leads: &mut Vec<Option<Kind>>, kind: Kind, score: &dyn Fn(&Block, Rect) -> Option<f64>| {
            let best = blocks
                .iter()
                .zip(&ground)
                .enumerate()
                .filter(|(i, _)| whole.get(*i) == Some(&true) && leads.get(*i) == Some(&None))
                .filter_map(|(i, (b, g))| Some((i, score(b, (*g)?)?)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some(slot) = best.and_then(|(i, _)| leads.get_mut(i)) {
                *slot = Some(kind);
            }
        };
    use District::*;
    land(&mut out.leads, Kind::Spire, &|b, r| {
        (b.district == Downtown && r.h.min_element() >= 17.0).then(|| -r.c.distance(centre))
    });
    land(&mut out.leads, Kind::Square, &|b, r| {
        (b.district == OldTown && r.h.min_element() >= 14.0 && r.h.max_element() < 70.0)
            .then(|| -r.c.distance(old))
    });
    land(&mut out.leads, Kind::Stadium, &|b, r| {
        (!matches!(b.district, Downtown | OldTown | Park) && r.h.min_element() >= 44.0)
            .then(|| r.h.min_element() - (r.h.max_element() - 85.0).max(0.0))
    });
    land(&mut out.leads, Kind::PowerPlant, &|b, r| {
        (matches!(b.district, Industrial | Docks)
            && r.h.min_element() >= 28.0
            && r.h.max_element() >= 42.0)
            .then_some(r.h.x * r.h.y)
    });
    land(&mut out.leads, Kind::Station, &|b, r| {
        (matches!(
            b.district,
            Midtown | Residential | OldTown | Downtown | Waterfront
        ) && r.h.max_element() >= 44.0
            && r.h.min_element() >= 20.0)
            .then(|| -r.c.distance(centre))
    });
    let beside: Vec<Vec<usize>> = blocks
        .iter()
        .enumerate()
        .map(|(i, a)| {
            blocks
                .iter()
                .enumerate()
                .filter(|(j, b)| *j != i && a.beside(b))
                .map(|(j, _)| j)
                .collect()
        })
        .collect();
    let mut campanile = out.leads.contains(&Some(Kind::Square));
    for (i, block) in blocks.iter().enumerate() {
        let Some(rect) = ground.get(i).copied().flatten() else {
            continue;
        };
        let clear = whole.get(i) == Some(&true);
        let mut draw = Rng::stream(city.seed.into(), 0xb10c, i as u64);
        let options = palette(block.district);
        let lead = match out.leads.get(i).copied().flatten() {
            Some(kind) => kind,
            None => {
                let near: Vec<Kind> = beside
                    .get(i)
                    .into_iter()
                    .flatten()
                    .filter_map(|&j| out.leads.get(j).copied().flatten())
                    .collect();
                let fits = |k: Kind| {
                    !k.whole()
                        || (clear
                            && match k {
                                Kind::Mall => r_fits(rect, 20.0, 110.0),
                                Kind::Plaza => r_fits(rect, 20.0, 70.0),
                                Kind::Square => r_fits(rect, 12.0, 60.0),
                                _ => false,
                            })
                };
                let allowed = |tier: u8| -> Vec<(Kind, f64)> {
                    options
                        .iter()
                        .copied()
                        .filter(|(k, _)| fits(*k))
                        .filter(|(k, _)| tier > 1 || !near.contains(k))
                        .filter(|(k, _)| tier > 0 || !near.iter().any(|n| n.family() == k.family()))
                        .collect()
                };
                let Some(kind) = (0..3).find_map(|tier| weighted(&allowed(tier), &mut draw)) else {
                    continue;
                };
                kind
            }
        };
        if let Some(slot) = out.leads.get_mut(i) {
            *slot = Some(lead);
        }
        // The block's lots, each with the way it faces and what stands on it.
        let mut lots: Vec<(Rect, DVec2, Kind)> = Vec::new();
        let facing = |r: Rect| -> DVec2 {
            // Towards the nearest side of the block.
            let d = [
                (r.c.x - (rect.c.x - rect.h.x), DVec2::NEG_X),
                ((rect.c.x + rect.h.x) - r.c.x, DVec2::X),
                (r.c.y - (rect.c.y - rect.h.y), DVec2::NEG_Y),
                ((rect.c.y + rect.h.y) - r.c.y, DVec2::Y),
            ];
            // An outer block has one street: sides with no inset face nothing.
            let [x0, x1, z0, z1] = block.inset;
            d.into_iter()
                .zip([x0, x1, z0, z1])
                .filter(|(_, inset)| *inset > 2.0)
                .map(|(d, _)| d)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map_or(DVec2::NEG_Y, |d| d.1)
        };
        let fillers: Vec<(Kind, f64)> = options
            .iter()
            .copied()
            .filter(|(k, _)| !k.whole() && *k != lead && *k != Kind::Park)
            .collect();
        if lead.whole() {
            // No larger than its kind is built; the rest of the block lies open.
            let most = match lead {
                Kind::Stadium => 72.0,
                Kind::PowerPlant => 95.0,
                Kind::Station => 80.0,
                Kind::Square => 60.0,
                Kind::Plaza => 70.0,
                _ => 110.0,
            };
            let lot = Rect {
                c: rect.c,
                h: rect.h.min(DVec2::splat(most)),
            };
            lots.push((lot, facing(lot), lead));
            if lead == Kind::Square && campanile && lot.h.min_element() >= 20.0 {
                campanile = false;
                // The bell tower at a corner of the old town's square.
                let side = 4.0;
                let at = lot.c + (lot.h - DVec2::splat(side + 6.0)) * DVec2::new(-1.0, 1.0);
                lots.push((
                    Rect {
                        c: at,
                        h: DVec2::splat(side),
                    },
                    DVec2::NEG_Y,
                    Kind::Campanile,
                ));
            }
        } else if let Some(ring) = lead.rim() {
            // Ring inside ring, an alley between, until the yard is used up.
            let mut ground = rect;
            while ground.h.min_element() >= 4.0 {
                for (lot, front) in rim(ground, ring, &mut draw) {
                    let mut parts = Vec::new();
                    fit(city, lot, &mut parts);
                    for part in parts {
                        let kind = if draw.unit() < 0.7 {
                            lead
                        } else {
                            // Only what suits a narrow lot.
                            let narrow: Vec<(Kind, f64)> = fillers
                                .iter()
                                .copied()
                                .filter(|(k, _)| {
                                    k.rim().is_some() || matches!(k, Kind::SlimTower | Kind::Hotel)
                                })
                                .collect();
                            weighted(&narrow, &mut draw).unwrap_or(lead)
                        };
                        lots.push((part, front, kind));
                    }
                }
                ground.h -= DVec2::splat(ring.0 + 7.0);
            }
        } else {
            let (most, gap) = lead.grid();
            let mut cut = Vec::new();
            grid(rect, most, gap, &mut draw, &mut cut);
            // A landmark stands once, on the largest lot; its neighbours are of other kinds.
            let mut parts = Vec::new();
            for lot in cut {
                fit(city, lot, &mut parts);
            }
            let largest = parts
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.h.min_element().total_cmp(&b.1.h.min_element()))
                .map(|(k, _)| k);
            for (k, part) in parts.into_iter().enumerate() {
                let own = if lead.landmark() {
                    Some(k) == largest
                } else {
                    draw.unit() < 0.64
                };
                let kind = if own || fillers.is_empty() {
                    lead
                } else {
                    weighted(&fillers, &mut draw).unwrap_or(lead)
                };
                if kind.landmark() && Some(k) != largest {
                    continue;
                }
                lots.push((part, facing(part), kind));
            }
        }
        for (k, (lot, front, kind)) in lots.into_iter().enumerate() {
            let (low, high) = city.ground(lot.c, lot.h);
            let seed = seed::cell(city.seed.into(), 0x107, i as i64, k as i64) as u32;
            let first = out.masses.len() as u32;
            // In a busy quarter a strip along the front of the lot is kept
            // for the street's side of the building: signs, machines.
            let busy = match block.district {
                Strip => 0.9,
                Midtown => 0.7,
                OldTown => 0.65,
                Downtown => 0.45,
                Residential => 0.3,
                Waterfront => 0.25,
                _ => 0.0,
            };
            let blades = matches!(
                kind,
                Kind::OldBlock
                    | Kind::Tenement
                    | Kind::RowHouse
                    | Kind::Slab
                    | Kind::PodiumTower
                    | Kind::Hotel
                    | Kind::Shop
                    | Kind::Pachinko
                    | Kind::Motel
            );
            let fronted = (blades || matches!(kind, Kind::Konbini | Kind::CarPark))
                && f64::from(seed::unit(seed::mix(seed.into(), 0x0f40_7a6e))) < busy;
            let deep = if front.x.abs() > 0.5 {
                lot.h.x
            } else {
                lot.h.y
            };
            let cut = if fronted && deep > 5.0 {
                1.6_f64.min(deep * 0.2)
            } else {
                0.0
            };
            let built = Rect {
                c: lot.c - front * (cut * 0.5),
                h: lot.h - front.abs() * (cut * 0.5),
            };
            let mut raise = Raise {
                city,
                lot: Lot {
                    r: built,
                    low,
                    high,
                    seed,
                    inks: if block.district == Strip {
                        [1, 2]
                    } else {
                        city.inks(lot.c)
                    },
                    front,
                    core: city.core(lot.c),
                },
                masses: &mut out.masses,
                lamps: &mut out.lamps,
                draw: Rng::new(seed.into()),
            };
            let variant = derive(kind, &mut raise);
            if cut > 0.0 {
                raise.lot.r = lot;
                frontage(&mut raise, first as usize, cut, busy, blades);
            }
            if city.scramble.is_some_and(|c| c.distance(lot.c) < 80.0) {
                screen(&mut raise, first as usize);
            }
            out.buildings.push(Building {
                centre: lot.c,
                half: lot.h,
                kind,
                variant,
                first,
                count: out.masses.len() as u32 - first,
            });
        }
    }
    out
}

/// Whether `r`'s half-sizes lie between `least` and `most`.
fn r_fits(r: Rect, least: f64, most: f64) -> bool {
    r.h.min_element() >= least && r.h.max_element() <= most
}

