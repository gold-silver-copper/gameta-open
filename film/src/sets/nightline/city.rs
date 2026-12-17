//! The city, generated from a seed, as surfaces the car drives on.
//!
//! The ground is one function: wide roads laid over gentle hills, each a
//! line or an arc with lanes either side of a raised median; everything that
//! is not carriageway stands a kerb higher. Roads that overlap make a
//! junction with no further rule: the carriageway is the union of them all.
//!
//! Above the ground stands the expressway (`expressway.rs`): a ring round
//! downtown, radials forking off it to the edge, a route across the city
//! climbing over the ring; [`DECK`] metres up on piers (each deck at its own
//! height along it), so every street it crosses passes under it. Under each
//! deck runs a boulevard whose median the piers stand in. At the end of a
//! radial, and at each end of the route across, the deck itself comes
//! down between walls to the street, through a toll gate, and its lanes
//! run on along the road that carries on to the ring road at the edge.
//!
//! A river crosses the city from west to east. Where no road runs the
//! ground drops into it behind a quay rail; a road that crosses it is a
//! bridge with no further rule, because the water is only where no road is.
//! An elevated railway runs across the city above everything, on piers,
//! with a station; footbridges cross a few wide roads.
//!
//! The city is quarters ([`District`]) round seeded places: each has its
//! own pattern of streets inside the avenues, its own inks and, in
//! `buildings.rs`, its own kinds of building.
//!
//! The decks at each height are one more surface. Whatever
//! asks for the road under it says how high it is, and gets the highest
//! surface at or below that ([`City::surface`]): on a deck the deck, under
//! it the street. The wheels, the solver and the drawn meshes all ask the
//! same functions, so what is driven on is what is seen.

use crate::sets::nightline::buildings::{self, Building, Kind, Mass};
use crate::sets::nightline::expressway::{self, Course, Way};
use crate::sets::nightline::map::{self, Key};
use glam::{DVec2, Vec3};
use seed::Rng;
use seed::num::{lerp, smoothstep};
use xpbd::DVec3;

/// The city reaches this far from its centre each way, m.
pub const EXTENT: f64 = 1024.0;
/// A road that runs on into the next tile is laid this far past the edge
/// (the next tile answers for the ground there; the overlap keeps its end
/// out of sight).
pub const OVER: f64 = 30.0;
pub const LANE: f64 = 3.5;
/// A kerb's height and the width of its face.
pub const KERB: f64 = 0.13;
pub const FACE: f64 = 0.05;
/// Paving between kerb and buildings.
pub const SIDEWALK: f64 = 5.0;
/// An alley: from its middle to its kerb (5.6 m from kerb to kerb), and
/// the paving between its kerb and the buildings.
pub const ALLEY_HALF: f64 = 2.8;
pub const ALLEY_WALK: f64 = 1.0;
/// Between the outer lane and the kerb.
const GUTTER: f64 = 0.4;
const CELL: f64 = 32.0;
/// The cells reach this far each way: past the edge as far as the roads
/// that run on into the next tile (the next tile answers for the ground
/// there; these let a tile answer for its own roads all along them).
const GRID: f64 = EXTENT + 2.0 * CELL;
const CELLS: usize = (2.0 * GRID / CELL) as usize;
/// A lamp's head above the road, how far apart lamps stand along a road and
/// how far in from the kerb their heads hang (the shader lays each lamp's
/// streak on the wet road from the same three numbers).
pub const LAMP_HEIGHT: f64 = 9.5;
pub const LAMP_EVERY: f64 = 36.0;
pub const LAMP_IN: f64 = 2.2;
const LAMP_REACH: f64 = 30.0;

/// How high a freeway's deck is above the land under it (about a fourth
/// floor's height), and how thick.
pub const DECK: f64 = 12.0;
pub const DECK_THICK: f64 = 1.0;
/// A deck's lanes each way, and from its centre line to its edge.
pub const DECK_LANES: u32 = 3;
pub const DECK_HALF: f64 = DECK_LANES as f64 * LANE + 0.6;
/// How far a boulevard's median reaches past the edge of the deck over
/// it, each side (room for the deck's walls and the toll gates' posts).
pub const VERGE: f64 = 5.5;
/// A deck lower than this has come down to the street: flush with it,
/// no lip and no rail.
const FLUSH: f64 = 0.25;
/// A rail's height above the surface it guards.
pub const RAIL: f64 = 0.9;
/// Where the drive begins, the range stands clear above everything the
/// city has standing ahead (by a degree and more, and below the top of the
/// windscreen, `START_TOP` up) over at least `START_OPEN` degrees of the
/// windscreen's 70.
pub const START_OPEN: i32 = 40;
pub const START_TOP: f64 = 26.0 * std::f64::consts::PI / 180.0;
/// A sound wall's height above the deck it stands along, and the covered
/// stretch's walls' (its roof stands on them).
pub const SOUND_WALL: f64 = 3.2;
pub const TUNNEL_WALL: f64 = 6.0;
/// The ring's pieces are the first decks.
const RING_PIECES: usize = 8;
/// The surface ring road's centre line, from the city's centre.
pub const RING: f64 = 960.0;
/// The water lies this far below the quays.
pub const WATER_DROP: f64 = 2.6;
/// Beside a carriageway this much ground stays dry: a bridge's sidewalk.
const BRIDGE: f64 = SIDEWALK + 1.0;
/// The quay rail stands this far back from the water's line, and the
/// ground begins to fall this far past it.
const QUAY: f64 = 0.45;
const SHELF: f64 = 1.5;
/// The elevated railway: its top above the land, how thick, and from its
/// middle to its edge.
pub const EL: f64 = 18.0;
pub const EL_THICK: f64 = 1.2;
pub const EL_HALF: f64 = 3.6;
/// A station's platforms: how wide beyond the viaduct's edge, and how long.
pub const PLATFORM: f64 = 4.0;
pub const TRAIN_PLATFORM: f64 = 130.0;
/// A footbridge's underside above the road it crosses.
pub const FOOTBRIDGE: f64 = 5.8;
/// A pole that carries overhead wires: its top above the sidewalk.
pub const POLE: f64 = 9.0;

#[derive(Clone, Copy, Debug)]
pub enum Line {
    Straight {
        a: DVec2,
        b: DVec2,
    },
    /// From angle `from` (radians, from +x towards +z) through `sweep` > 0.
    Arc {
        centre: DVec2,
        radius: f64,
        from: f64,
        sweep: f64,
    },
}

impl Line {
    pub fn length(&self) -> f64 {
        match *self {
            Line::Straight { a, b } => a.distance(b),
            Line::Arc { radius, sweep, .. } => radius * sweep,
        }
    }

    /// The point `along` the line and `across` to its right.
    pub fn point(&self, along: f64, across: f64) -> DVec2 {
        match *self {
            Line::Straight { a, b } => {
                let t = (b - a).normalize_or(DVec2::X);
                a + t * along + DVec2::new(-t.y, t.x) * across
            }
            Line::Arc {
                centre,
                radius,
                from,
                ..
            } => {
                let ang = from + along / radius;
                centre + DVec2::new(ang.cos(), ang.sin()) * (radius - across)
            }
        }
    }

    /// The way the line runs at `along`.
    pub fn tangent(&self, along: f64) -> DVec2 {
        match *self {
            Line::Straight { a, b } => (b - a).normalize_or(DVec2::X),
            Line::Arc { radius, from, .. } => {
                let ang = from + along / radius;
                DVec2::new(-ang.sin(), ang.cos())
            }
        }
    }

    /// `p` measured by the line: how far along it (before its start is
    /// negative, past its end more than its length) and how far to its right.
    pub fn locate(&self, p: DVec2) -> (f64, f64) {
        match *self {
            Line::Straight { a, b } => {
                let t = (b - a).normalize_or(DVec2::X);
                ((p - a).dot(t), (p - a).dot(DVec2::new(-t.y, t.x)))
            }
            Line::Arc {
                centre,
                radius,
                from,
                sweep,
            } => {
                let d = p - centre;
                // The angle from the arc's middle, so a point just off
                // either end is just off that end.
                let mid = from + sweep * 0.5;
                let off = (d.y.atan2(d.x) - mid + std::f64::consts::PI)
                    .rem_euclid(std::f64::consts::TAU)
                    - std::f64::consts::PI;
                ((off + sweep * 0.5) * radius, radius - d.length())
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Road {
    pub line: Line,
    /// Lanes each way.
    pub lanes: u32,
    /// Half the width of the raised strip down the middle (0: none, a painted line).
    pub median: f64,
    /// Its lamps' colour.
    pub lamp: Vec3,
    /// Its start and its end run on into another road of the same kind (a
    /// freeway's boulevard, piece after piece): the median does not stop there.
    pub joined: [bool; 2],
    /// An alley: one narrow way between buildings ([`ALLEY_HALF`] from its
    /// middle to its kerb, no lines down it), the buildings [`ALLEY_WALK`]
    /// off its kerb; no traffic or pilot is sent down it.
    pub alley: bool,
}

impl Road {
    pub fn new(line: Line, lanes: u32, median: f64, lamp: Vec3) -> Road {
        Road {
            line,
            lanes,
            median,
            lamp,
            joined: [false; 2],
            alley: false,
        }
    }

    /// From the centre line to the kerb.
    pub fn half(&self) -> f64 {
        if self.alley {
            ALLEY_HALF
        } else {
            f64::from(self.lanes) * LANE + self.median + GUTTER
        }
    }

    /// The paving between its kerb and the buildings.
    pub fn walk(&self) -> f64 {
        if self.alley { ALLEY_WALK } else { SIDEWALK }
    }

    pub fn length(&self) -> f64 {
        self.line.length()
    }

    /// Which of the lamp inks it has: 0 sodium, 1 cyan.
    pub fn ink(&self) -> f32 {
        if self.lamp.z > self.lamp.x { 1.0 } else { 0.0 }
    }

    /// `p` in the road's own measure: how far along the centre line, how far
    /// to its right, and how far from the line (past an end, from the end).
    fn measure(&self, p: DVec2) -> (f64, f64, f64) {
        let (along, across) = self.line.locate(p);
        let len = self.length();
        let inside = along.clamp(0.0, len);
        if along == inside {
            (along, across, across.abs())
        } else {
            (inside, across, p.distance(self.line.point(inside, 0.0)))
        }
    }
}

/// A piece of freeway deck: a strip beside a line, some height above the
/// land. (The railway's viaduct, its station and the footbridges are
/// strips of the same kind.)
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub line: Line,
    /// The part of the line it runs along, and the strip to the line's
    /// right it covers (left is negative). A deck of the expressway whose
    /// strip starts at its line is one way, driven the way the line runs
    /// (`one_way`); the rest are two way, parted at the line.
    pub along: [f64; 2],
    pub across: [f64; 2],
    /// How much further its right edge reaches at its start and at its
    /// end than `across` (a lane narrowing away along an arc), as a
    /// straight line from one to the other in between.
    pub flare: [f64; 2],
    /// Its height above the land at points along it (in order), eased
    /// from each to the next; level at the last past it. (The rest repeat
    /// the last.)
    pub levels: [[f64; 2]; LEVELS],
}

/// How many heights a deck's levels can name.
pub const LEVELS: usize = 12;

impl Span {
    /// A deck along `line`, `half` from its middle to its edge, over
    /// `along` of it, at `levels` (at least one).
    pub fn deck(line: Line, half: f64, along: [f64; 2], levels: &[[f64; 2]]) -> Span {
        let last = levels.last().copied().unwrap_or([0.0, DECK]);
        Span {
            line,
            along,
            across: [-half, half],
            flare: [0.0; 2],
            levels: std::array::from_fn(|i| levels.get(i).copied().unwrap_or(last)),
        }
    }

    /// Level at the deck's height all along (the railway's, unused).
    pub fn flat() -> [[f64; 2]; LEVELS] {
        [[0.0, DECK]; LEVELS]
    }

    /// Its edges across the line at `along` (wider than `across` where it flares).
    pub fn edges(&self, along: f64) -> [f64; 2] {
        let [a0, a1] = self.along;
        let t = ((along - a0) / (a1 - a0)).clamp(0.0, 1.0);
        let wide = self.flare[0] + (self.flare[1] - self.flare[0]) * t;
        [self.across[0], self.across[1] + wide]
    }

    /// Driven one way only, the way its line runs: its strip starts at its line.
    pub fn one_way(&self) -> bool {
        self.across[0] >= 0.0
    }

    /// Its middle across the line at `along`.
    pub fn middle_at(&self, along: f64) -> f64 {
        let [c0, c1] = self.edges(along);
        (c0 + c1) * 0.5
    }

    /// Half its width at `along`.
    pub fn half_at(&self, along: f64) -> f64 {
        let [c0, c1] = self.edges(along);
        (c1 - c0) * 0.5
    }

    /// How far outside the strip `p` is (negative: inside, that far from
    /// its edge), and where along and across the line it is.
    pub fn outside(&self, p: DVec2) -> (f64, f64, f64) {
        let (along, across) = self.line.locate(p);
        let [a0, a1] = self.along;
        let [c0, c1] = self.edges(along);
        let out = (a0 - along)
            .max(along - a1)
            .max(c0 - across)
            .max(across - c1);
        (out, along, across)
    }

    /// Its height above the land at `along`.
    pub fn lift(&self, along: f64) -> f64 {
        let mut h = self.levels[0][1];
        for w in self.levels.windows(2) {
            let &[[a0, h0], [a1, h1]] = w else { continue };
            if along >= a0 && a1 > a0 {
                h = h0 + (h1 - h0) * smoothstep(0.0, 1.0, (along - a0) / (a1 - a0));
            }
        }
        h
    }

    pub fn half(&self) -> f64 {
        (self.across[1] - self.across[0]) * 0.5
    }

    pub fn middle(&self) -> f64 {
        (self.across[1] + self.across[0]) * 0.5
    }

    /// The box round it on the map, grown by `by`.
    fn bounds(&self, by: f64) -> (DVec2, DVec2) {
        let mut lo = DVec2::splat(f64::MAX);
        let mut hi = DVec2::splat(f64::MIN);
        let steps = ((self.along[1] - self.along[0]) / 20.0).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let s = self.along[0] + (self.along[1] - self.along[0]) * i as f64 / steps as f64;
            for c in self.edges(s) {
                let p = self.line.point(s, c);
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
        (lo - DVec2::splat(by), hi + DVec2::splat(by))
    }
}

/// What the ground is at a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Metres outside the carriageway (negative: on it, that far from the kerb).
    pub edge: f64,
    /// The road it belongs to (the nearest kerb's), and its measure along and across it.
    pub road: Option<usize>,
    pub along: f64,
    pub across: f64,
    /// Metres outside the nearest other road's carriageway (negative: on
    /// both, a junction, with no markings or median).
    pub other: f64,
}

/// Where a point is on the decks: how far outside them all (negative:
/// on one), which piece, and how far outside the next nearest
/// piece (negative where two overlap: a fork, with no markings).
#[derive(Clone, Copy, Debug)]
pub struct OnDeck {
    pub edge: f64,
    pub span: usize,
    pub other: f64,
    /// The piece's height above the land there.
    pub lift: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    /// The head, and the foot of its post.
    pub head: DVec3,
    pub foot: DVec3,
    pub colour: Vec3,
}

impl Lamp {
    /// Its post as drawn and as solid: from its foot up to where the arm
    /// leaves it, and half its square's side.
    pub fn post(&self) -> (DVec3, DVec3, f64) {
        (self.foot, self.foot + DVec3::Y * (LAMP_HEIGHT + 0.15), 0.08)
    }
}

/// A length of guard rail along the edge of a deck or a quay, from foot
/// to foot, how far below it the structure's side goes (a deck's
/// thickness; its wall down to the street where it comes down), and the line of light
/// along its top. A quay's is `open`: bars on posts that the water is seen
/// through (as solid as the rest).
#[derive(Clone, Copy, Debug)]
pub struct Rail {
    pub a: DVec3,
    pub b: DVec3,
    /// Its top above its feet: a rail's height, or a sound wall's.
    pub top: f64,
    pub drop: f64,
    pub glow: Vec3,
    pub open: bool,
}

/// A toll gate near the foot of a deck come down to the street: a canopy
/// across the deck from `inner` to `outer` (past its edges, over its posts
/// in the median each side), `half` along it each way, its underside
/// `under` high. Nothing stands in a lane: the deck's whole width is the
/// way through.
#[derive(Clone, Copy, Debug)]
pub struct Toll {
    pub inner: DVec2,
    pub outer: DVec2,
    pub way: DVec2,
    pub half: f64,
    pub under: f64,
}

/// How high a toll gate's canopy is above its deck, and how thick.
pub const TOLL_CLEAR: f64 = 4.8;
pub const TOLL_THICK: f64 = 0.45;

/// A line of light in the air: a bridge's cable.
#[derive(Clone, Copy, Debug)]
pub struct Wire {
    pub a: DVec3,
    pub b: DVec3,
    pub glow: Vec3,
}

/// The river: it runs from west to east, swinging about z = `z`, and
/// widens into a basin round x = `basin`.
#[derive(Clone, Copy, Debug)]
pub struct River {
    pub z: f64,
    /// Two swings laid over each other: how far, over what length, from
    /// where (in the world's x: the river runs on from tile to tile).
    swing: [[f64; 3]; 2],
    pub half: f64,
    basin: f64,
    /// The world's x at the tile's middle.
    shift: f64,
}

impl River {
    /// A river about `z`, swinging so, `half` wide (no basin yet).
    pub fn new(z: f64, swing: [[f64; 3]; 2], half: f64) -> River {
        River {
            z,
            swing,
            half,
            basin: 1.0e5,
            shift: 0.0,
        }
    }

    /// The same in the tile whose middle is at the world's x `shift`,
    /// widening into a basin round x = `basin` there.
    pub fn placed(self, shift: f64, basin: f64) -> River {
        River {
            shift,
            basin,
            ..self
        }
    }

    /// Its middle line's z at `x`.
    pub fn middle(&self, x: f64) -> f64 {
        let [a, b] = self.swing;
        let x = x + self.shift;
        self.z + a[0] * (x / a[1] + a[2]).sin() + b[0] * (x / b[1] + b[2]).sin()
    }

    /// From its middle to its bank at `x`.
    pub fn half_at(&self, x: f64) -> f64 {
        self.half * (1.0 + 0.7 * smoothstep(0.0, 1.0, 1.0 - (x - self.basin).abs() / 260.0))
    }

    /// How far outside the water `p` is (negative: in it).
    pub fn outside(&self, p: DVec2) -> f64 {
        (p.y - self.middle(p.x)).abs() - self.half_at(p.x)
    }

    /// The furthest its banks swing from `z`.
    pub fn reach(&self) -> f64 {
        self.swing[0][0] + self.swing[1][0] + self.half * 1.7
    }
}

/// A quarter's character: what its streets and buildings are like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum District {
    Downtown,
    Midtown,
    OldTown,
    Residential,
    Industrial,
    Docks,
    Waterfront,
    Strip,
    Park,
}

impl District {
    /// The streets laid inside the avenues there: the longest a block may
    /// be along x and along z, lanes each way, how far from even the
    /// streets are set (0 a regular grid, 1 anywhere), and the lamps'
    /// colour (none: sodium on streets along z, cyan on those along x).
    fn pattern(self) -> (DVec2, u32, f64, Option<Vec3>) {
        match self {
            District::Downtown => (DVec2::new(128.0, 128.0), 2, 0.05, Some(CYAN)),
            District::Midtown | District::Strip => (DVec2::new(175.0, 140.0), 2, 0.25, None),
            District::OldTown => (DVec2::new(92.0, 92.0), 1, 0.6, Some(SODIUM)),
            District::Residential => (DVec2::new(125.0, 215.0), 1, 0.35, Some(SODIUM)),
            District::Industrial => (DVec2::new(300.0, 190.0), 2, 0.4, None),
            District::Docks => (DVec2::new(320.0, 175.0), 2, 0.3, Some(SODIUM)),
            District::Waterfront => (DVec2::new(190.0, 150.0), 1, 0.3, Some(CYAN)),
            District::Park => (DVec2::new(420.0, 420.0), 1, 0.3, None),
        }
    }
}

/// The place a quarter lies round.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub at: DVec2,
    pub district: District,
    /// Its two inks (0 sodium, 1 cyan, 2 magenta).
    pub inks: [u8; 2],
    /// How far it reaches (a park is small; the rest reach until another is nearer).
    reach: f64,
}

/// The quarter `p` is in: the nearest site that reaches it.
fn site_of(sites: &[Site], p: DVec2) -> Option<&Site> {
    sites
        .iter()
        .filter(|s| s.at.distance(p) < s.reach)
        .min_by(|a, b| a.at.distance(p).total_cmp(&b.at.distance(p)))
}

/// A block: the ground between streets, from centre line to centre line,
/// and how far in from each side (-x, +x, -z, +z) building may begin (past
/// that street's kerb and sidewalk).
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub lo: DVec2,
    pub hi: DVec2,
    pub inset: [f64; 4],
    pub district: District,
}

impl Block {
    /// The ground building may stand on.
    pub fn inner(&self) -> (DVec2, DVec2) {
        let [x0, x1, z0, z1] = self.inset;
        (self.lo + DVec2::new(x0, z0), self.hi - DVec2::new(x1, z1))
    }

    /// Whether the two lie either side of one street.
    pub fn beside(&self, other: &Block) -> bool {
        let over = |a0: f64, a1: f64, b0: f64, b1: f64| a1.min(b1) - a0.max(b0) > 12.0;
        let touch = |a: f64, b: f64| (a - b).abs() < 0.01;
        ((touch(self.hi.x, other.lo.x) || touch(self.lo.x, other.hi.x))
            && over(self.lo.y, self.hi.y, other.lo.y, other.hi.y))
            || ((touch(self.hi.y, other.lo.y) || touch(self.lo.y, other.hi.y))
                && over(self.lo.x, self.hi.x, other.lo.x, other.hi.x))
    }
}

/// The land's shape: one raised quarter the avenues climb onto (where,
/// how wide, how high, how long its slopes).
#[derive(Clone, Copy, Debug)]
struct Hills {
    plateau: DVec2,
    half: f64,
    height: f64,
    skirt: f64,
}

/// A post standing on the ground, square: a pier under a deck or the
/// railway (from the ground to its underside), a bridge's tower, a pole
/// that carries wires, a toll gate's post. Where, half its side, its foot
/// and its top.
#[derive(Clone, Copy, Debug)]
pub struct Pier {
    pub at: DVec2,
    pub half: f64,
    pub bottom: f64,
    pub top: f64,
}

impl Pier {
    /// Its box, as drawn and as solid: its middle and its half-sizes.
    pub fn shape(&self) -> (DVec3, DVec3) {
        let up = (self.top - self.bottom) * 0.5;
        (
            DVec3::new(self.at.x, self.bottom + up, self.at.y),
            DVec3::new(self.half, up, self.half),
        )
    }
}

/// A wedge to jump from: rising along -z over its length, then dropping.
#[derive(Clone, Copy, Debug)]
pub struct Kicker {
    pub centre: DVec2,
    pub half_width: f64,
    pub length: f64,
    pub height: f64,
}

/// A stretch of one deck piece, driven from `from` to `to` along its line
/// (backwards along the line when `from` is the greater).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub deck: usize,
    pub from: f64,
    pub to: f64,
}

pub struct City {
    pub seed: u32,
    pub roads: Vec<Road>,
    /// The freeways' decks, piece by piece.
    pub decks: Vec<Span>,
    pub rails: Vec<Rail>,
    pub piers: Vec<Pier>,
    pub lamps: Vec<Lamp>,
    /// Every building, and the masses they are made of: what is drawn and
    /// what is solid (`buildings.rs`).
    pub buildings: Vec<Building>,
    pub masses: Vec<Mass>,
    /// The blocks between the streets, and what kind of building leads on each.
    pub blocks: Vec<Block>,
    pub leads: Vec<Option<Kind>>,
    /// The quarters' places, and the avenue the strip lies along (a road,
    /// and the stretch of it).
    pub sites: Vec<Site>,
    pub strip: Option<(usize, [f64; 2])>,
    pub river: Option<River>,
    /// The elevated railway, piece by piece (not a road: nothing drives on it).
    pub tracks: Vec<Span>,
    pub wires: Vec<Wire>,
    /// Overhead wires, dark against the sky: lengths from pole to pole.
    pub cables: Vec<(DVec3, DVec3)>,
    /// The bars of the zebra crossings painted at junctions, corner by
    /// corner; and the scramble crossing downtown, crossed corner to corner too.
    pub stripes: Vec<[DVec2; 4]>,
    pub scramble: Option<DVec2>,
    /// A toll gate near the foot of each deck that comes down to the street.
    pub tolls: Vec<Toll>,
    /// The railway's station: the stretch of viaduct its platforms widen,
    /// either side of the tracks, under one canopy.
    pub stations: Vec<Span>,
    /// Footbridges over wide roads: each a deck from stair tower to stair
    /// tower (the towers are among the piers), its strip on the map, at
    /// `FOOTBRIDGE` over the road.
    pub footbridges: Vec<Span>,
    /// The beams across the tops of the portals that carry a deck where it
    /// climbs over another (their columns are among the piers).
    pub portals: Vec<[DVec3; 2]>,
    /// The roads that cross the whole city (the traffic's streets).
    pub through: Vec<usize>,
    pub kicker: Option<Kicker>,
    /// The land beyond the edge the road out leads to (`mountain.rs`).
    pub mountain: Option<crate::sets::nightline::mountain::Mountain>,
    /// Each road of the expressway as the stretches of deck driven in turn
    /// along it (`expressway.rs`): the ring first.
    pub ways: Vec<Way>,
    /// The ring's covered stretch (a deck, and from where to where along it),
    /// and which deck is the route across the city.
    pub covered: Option<(usize, [f64; 2])>,
    pub across: Option<usize>,
    /// Where a drive begins: a place on a street, and the heading (0 is -z,
    /// growing to the right).
    pub start: (DVec2, f64),
    /// The first this many roads are the row's and the column's avenues,
    /// which run on into the next tiles (no kicker is put on them).
    trunk: usize,
    /// The middle of downtown.
    centre: DVec2,
    /// How much of the land's relief there is (none in a test's flat city).
    relief: f64,
    hills: Hills,
    /// The tile's middle in the world (the land's swells are laid in the
    /// world's terms), and, on a mountain tile, its heights.
    pub origin: DVec2,
    pub wild: Option<Wild>,
    road_cells: Vec<Vec<u16>>,
    deck_cells: Vec<Vec<u16>>,
    lamp_cells: Vec<Vec<u32>>,
    mass_cells: Vec<Vec<u32>>,
    rail_cells: Vec<Vec<u32>>,
}

fn cell_of(p: DVec2) -> Option<usize> {
    let c = |v: f64| {
        let i = ((v + GRID) / CELL).floor();
        (0.0..CELLS as f64).contains(&i).then_some(i as usize)
    };
    Some(c(p.y)? * CELLS + c(p.x)?)
}

/// The cells the box from `lo` to `hi` touches.
fn cells_in(lo: DVec2, hi: DVec2) -> impl Iterator<Item = usize> {
    let c = |v: f64| (((v + GRID) / CELL).floor().max(0.0) as usize).min(CELLS - 1);
    let (x0, x1, z0, z1) = (c(lo.x), c(hi.x), c(lo.y), c(hi.y));
    (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| z * CELLS + x))
}

/// The cells a square of half-side `reach` round `p` touches.
fn cells_near(p: DVec2, reach: f64) -> impl Iterator<Item = usize> {
    cells_in(p - DVec2::splat(reach), p + DVec2::splat(reach))
}

/// seed's draws in the `f64` the city is laid out in.
pub trait Between {
    /// Uniform in `lo..hi`.
    fn between(&mut self, lo: f64, hi: f64) -> f64;
}

impl Between for Rng {
    fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lerp(lo, hi, f64::from(self.unit()))
    }
}

/// The land before any road: long low hills (laid in the world's terms,
/// `origin` being the tile's middle, so they run on from tile to tile),
/// and one raised quarter the avenues climb onto.
fn land(hills: &Hills, origin: DVec2, x: f64, z: f64) -> f64 {
    let (wx, wz) = (x + origin.x, z + origin.y);
    let low =
        2.6 * (wx / 190.0 + 0.7).sin() * (wz / 230.0 + 1.9).sin() + 1.8 * ((wx + wz) / 310.0).sin();
    let d = (DVec2::new(x, z) - hills.plateau).abs() - DVec2::splat(hills.half);
    low + hills.height * smoothstep(0.0, 1.0, 1.0 - d.max(DVec2::ZERO).length() / hills.skirt)
}

/// The tiles round a tile, in the order [`Wild::cities`] lists them.
const ROUND: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// A mountain tile's heights: the land is low where it meets a city round
/// it and climbs away from every one of them to the range's heights, which
/// swell and fall in the world's terms (so two mountain tiles meet).
#[derive(Clone, Copy, Debug)]
pub struct Wild {
    /// Which of the tiles round it ([`ROUND`]) are cities.
    pub cities: [bool; 8],
    /// The swells' phases.
    phase: [f64; 3],
}

impl Wild {
    pub fn new(seed: u32, cities: [bool; 8]) -> Wild {
        let mut draw = Rng::stream(seed.into(), 0x6869_6c6c, 0);
        Wild {
            cities,
            phase: [
                draw.between(0.0, std::f64::consts::TAU),
                draw.between(0.0, std::f64::consts::TAU),
                draw.between(0.0, std::f64::consts::TAU),
            ],
        }
    }

    /// How far into the mountains `p` (in the tile's terms) is: from the
    /// nearest city's square.
    pub fn inland(&self, p: DVec2) -> f64 {
        ROUND
            .iter()
            .zip(self.cities)
            .filter(|(_, city)| *city)
            .map(|(&(di, dj), _)| {
                let c = DVec2::new(f64::from(di), f64::from(dj)) * (2.0 * EXTENT);
                ((p - c).abs() - DVec2::splat(EXTENT))
                    .max(DVec2::ZERO)
                    .length()
            })
            .fold(1.0e4, f64::min)
    }

    /// The range's height over the low land at `p`, the tile's middle
    /// being `origin`: its ridges and peaks 760 to 1280 metres up, rising
    /// from the foot of the cities' edges (seen across a city from its far
    /// side, three kilometres off, they stand 15 to 24 degrees up).
    pub fn rise(&self, origin: DVec2, p: DVec2) -> f64 {
        let w = origin + p;
        let [a, b, c] = self.phase;
        let swell = 0.5 + 0.5 * (w.x / 1700.0 + a).sin() * (w.y / 1300.0 + b).sin();
        // (Ridges: sharp-topped folds across the swell, and crags on them,
        // their crests rounded over a few metres: the land is sampled on a
        // grid of a metre near a pass, and those samples meet the next
        // tile's land to millimetres.)
        let fold = |t: f64| 1.0 + 0.05 - (t.sin().powi(2) + 0.05 * 0.05).sqrt();
        let ridge = fold((w.x + 0.6 * w.y) / 410.0 + c);
        let crag = fold((w.x - 0.5 * w.y) / 170.0 + 2.0 * a);
        let peaks = 760.0 + 300.0 * swell + 150.0 * ridge + 70.0 * crag;
        peaks * smoothstep(0.0, 1.0, self.inland(p) / 950.0)
    }
}

pub const SODIUM: Vec3 = Vec3::new(1.0, 0.54, 0.16);
pub const CYAN: Vec3 = Vec3::new(0.21, 0.88, 1.0);
pub const MAGENTA: Vec3 = Vec3::new(1.0, 0.16, 0.55);

/// One of the three inks by its number (0 sodium, 1 cyan, 2 magenta).
pub fn ink(i: u8) -> Vec3 {
    match i {
        0 => SODIUM,
        1 => CYAN,
        _ => MAGENTA,
    }
}

/// The pieces of a loop of freeway round the box from (x0, z0) to (x1, z1)
/// with corners of radius `r`, each running on from the last, turning the
/// way an arc's angle grows. `east` and `west` say whether its straight
/// side there is its own (false: it is the spine, laid once for both loops).
pub fn loop_pieces(
    x0: f64,
    x1: f64,
    z0: f64,
    z1: f64,
    r: f64,
    east: bool,
    west: bool,
) -> Vec<Line> {
    let quarter = std::f64::consts::FRAC_PI_2;
    let arc = |cx: f64, cz: f64, n: f64| Line::Arc {
        centre: DVec2::new(cx, cz),
        radius: r,
        from: n * quarter,
        sweep: quarter,
    };
    let straight = |a: (f64, f64), b: (f64, f64)| Line::Straight {
        a: a.into(),
        b: b.into(),
    };
    let mut pieces = vec![
        arc(x1 - r, z1 - r, 0.0),
        straight((x1 - r, z1), (x0 + r, z1)),
        arc(x0 + r, z1 - r, 1.0),
    ];
    if west {
        pieces.push(straight((x0, z1 - r), (x0, z0 + r)));
    }
    pieces.extend([
        arc(x0 + r, z0 + r, 2.0),
        straight((x0 + r, z0), (x1 - r, z0)),
        arc(x1 - r, z0 + r, 3.0),
    ]);
    if east {
        pieces.push(straight((x1, z0 + r), (x1, z1 - r)));
    }
    pieces
}

/// A street along x (`along_x`) or z, at `at` on the other axis, between
/// `from` and `to` along its own.
#[derive(Clone, Copy, Debug)]
struct Street {
    along_x: bool,
    at: f64,
    from: f64,
    to: f64,
    lanes: u32,
    median: f64,
    lamp: Vec3,
    alley: bool,
}

impl Street {
    fn road(&self) -> Road {
        let (a, b) = if self.along_x {
            ((self.from, self.at), (self.to, self.at))
        } else {
            ((self.at, self.from), (self.at, self.to))
        };
        Road {
            alley: self.alley,
            ..Road::new(
                Line::Straight {
                    a: a.into(),
                    b: b.into(),
                },
                self.lanes,
                self.median,
                self.lamp,
            )
        }
    }
    fn half(&self) -> f64 {
        self.road().half()
    }
}

/// A piece of ground being cut into blocks: from corner to corner, and
/// from each side's line to that street's kerb (-x, +x, -z, +z).
#[derive(Clone, Copy, Debug)]
struct Plot {
    lo: DVec2,
    hi: DVec2,
    edge: [f64; 4],
}

/// How a quarter's streets are laid: see [`District::pattern`].
type Pattern = (DVec2, u32, f64, Option<Vec3>);

/// What the streets inside the avenues must keep clear of.
struct Laid<'a> {
    /// Where the expressway comes down to the street.
    down: &'a [Span],
    /// Where the freeways' straight pieces run.
    courses: &'a [Course],
    boulevard: f64,
    river: &'a River,
    /// The railway's line.
    track: Option<(bool, f64)>,
}

impl Laid<'_> {
    /// Whether a street may be laid there.
    fn takes(&self, s: &Street) -> bool {
        let half = s.half();
        let beside = self.courses.iter().any(|c| {
            c.along_x == s.along_x
                && c.from < s.to
                && s.from < c.to
                && (c.at - s.at).abs() < self.boulevard + half + 12.0
        });
        if beside {
            return false;
        }
        if self
            .track
            .is_some_and(|(along_x, at)| along_x == s.along_x && (at - s.at).abs() < half + 34.0)
        {
            return false;
        }
        if !street_clear(s, half, self.down) {
            return false;
        }
        // Not into the river, nor along its bank closer than a row of buildings.
        let n = ((s.to - s.from) / 10.0).ceil().max(1.0) as usize;
        (0..=n).all(|i| {
            let along = s.from + (s.to - s.from) * i as f64 / n as f64;
            let p = if s.along_x {
                DVec2::new(along, s.at)
            } else {
                DVec2::new(s.at, along)
            };
            self.river.outside(p) > half + SIDEWALK + 8.0
        })
    }

    /// Cuts `plot` into blocks no longer than the pattern's each way; the
    /// streets are added to `streets` and the blocks to `blocks`.
    fn cut(
        &self,
        plot: Plot,
        pattern: Pattern,
        draw: &mut Rng,
        streets: &mut Vec<Street>,
        blocks: &mut Vec<Plot>,
    ) {
        let (most, lanes, loose, lamp) = pattern;
        let size = plot.hi - plot.lo;
        let over = size / most;
        if over.max_element() <= 1.0 {
            blocks.push(plot);
            return;
        }
        // Across the longer measure first; the other way if nothing fits.
        let first = over.x >= over.y;
        for across_x in [first, !first] {
            let (lo, len, most) = if across_x {
                (plot.lo.x, size.x, most.x)
            } else {
                (plot.lo.y, size.y, most.y)
            };
            if len <= most {
                continue;
            }
            let n = (len / most).ceil().max(2.0);
            let even = lo + len * (n * 0.5).floor() / n;
            let off = loose * (len / n) * draw.between(-0.5, 0.5);
            let (from, to) = if across_x {
                (plot.lo.y, plot.hi.y)
            } else {
                (plot.lo.x, plot.hi.x)
            };
            for nudge in [off, 0.0, 14.0, -14.0, 28.0, -28.0, 44.0, -44.0] {
                let at = even + nudge;
                if at - lo < 58.0 || lo + len - at < 58.0 {
                    continue;
                }
                let street = Street {
                    along_x: !across_x,
                    at,
                    from,
                    to,
                    lanes,
                    median: 0.0,
                    lamp: lamp.unwrap_or(if across_x { SODIUM } else { CYAN }),
                    alley: false,
                };
                if !self.takes(&street) {
                    continue;
                }
                let half = street.half();
                streets.push(street);
                let (mut a, mut b) = (plot, plot);
                if across_x {
                    a.hi.x = at;
                    b.lo.x = at;
                    a.edge[1] = half;
                    b.edge[0] = half;
                } else {
                    a.hi.y = at;
                    b.lo.y = at;
                    a.edge[3] = half;
                    b.edge[2] = half;
                }
                self.cut(a, pattern, draw, streets, blocks);
                self.cut(b, pattern, draw, streets, blocks);
                return;
            }
        }
        blocks.push(plot);
    }
}

impl City {

    /// The tile at `key` of the world of `world` (`map.rs`): a city, or
    /// mountains.
    pub fn tile(world: u32, key: Key) -> City {
        if map::kind(world, key) == map::Kind::Mountain {
            return City::wild(world, key);
        }
        let seed = map::tile_seed(world, key);
        let (row, column) = (map::row(world, key.j), map::column(world, key.i));
        // Which of its edges (+x, -x, +z, -z) a city lies beyond: its
        // through roads run on across those.
        let open = key
            .neighbours()
            .map(|k| map::kind(world, k) == map::Kind::City);
        let origin = key.origin();
        let mut draw = Rng::stream(seed.into(), 0x51ed_270b, 0);
        let centre = DVec2::new(draw.between(-260.0, 260.0), draw.between(-260.0, 260.0));
        // --- the land: the row's river, if it has one, and the expressway
        // (`expressway.rs`) round downtown and out to the edge, its lines
        // the row's and the column's ---
        let mut more = Rng::stream(seed.into(), 0x0c17_e5ed, 0);
        let basin = more.between(-700.0, 700.0);
        let own = row.river.map(|r| r.placed(origin.x, basin));
        // (With no river, one far off that nothing reaches.)
        let river = own.unwrap_or_else(|| River::new(1.0e5, [[0.0, 1.0, 0.0]; 2], 40.0));
        let laid = expressway::lay(
            &mut Rng::stream(seed.into(), 0x7a11_e5ed, 0),
            &expressway::Plan {
                hx: column.hx,
                hz: row.hz,
                across: column.across,
                radial: row.radial,
                open,
            },
        );
        // Where the expressway comes down to the street: no street crosses there.
        let down = laid.down.clone();
        let mut streets: Vec<Street> = Vec::new();
        let cross = Street {
            along_x: false,
            at: 0.0,
            from: -RING,
            to: RING,
            lanes: 2,
            median: 0.0,
            lamp: SODIUM,
            alley: false,
        };
        let hills = {
            // (In a corner of the tile between the radials, on the other
            // side from the river: its slopes keep off the expressway's
            // decks, and off the tile's edges, where the next tile's land
            // meets this one's.)
            let side = if river.z > 0.0 { -1.0 } else { 1.0 };
            let east = if more.unit() < 0.5 { -1.0 } else { 1.0 };
            let height = more.between(5.0, 8.0);
            Hills {
                plateau: DVec2::new(
                    east * more.between(690.0, 700.0),
                    side * more.between(690.0, 700.0),
                ),
                half: more.between(60.0, 90.0),
                height,
                // Its slopes are never steeper than one in sixteen.
                skirt: height * 1.5 * 16.0,
            }
        };

        // --- the quarters: downtown, the waterfront on its bank of the
        // river and the docks on the other further along, and places kept
        // apart from one another for the rest ---
        let sites = {
            let on_bank = |x: f64, side: f64, back: f64| {
                DVec2::new(x, river.middle(x) + side * (river.half_at(x) + back))
            };
            let wx = (centre.x + more.between(-150.0, 150.0)).clamp(-700.0, 700.0);
            let side = if centre.y > river.middle(wx) {
                1.0
            } else {
                -1.0
            };
            let dx = if (river.basin - wx).abs() > 380.0 {
                river.basin
            } else if wx > 0.0 {
                wx - 520.0
            } else {
                wx + 520.0
            };
            let site = |at: DVec2, district: District, inks: [u8; 2]| Site {
                at,
                district,
                inks,
                reach: if district == District::Park {
                    175.0
                } else {
                    1.0e9
                },
            };
            let mut sites = vec![
                site(centre, District::Downtown, [1, 2]),
                site(on_bank(wx, side, 70.0), District::Waterfront, [1, 0]),
                site(on_bank(dx, -side, 90.0), District::Docks, [0, 1]),
            ];
            let mut free: Vec<DVec2> = Vec::new();
            for _ in 0..600 {
                if free.len() >= 9 {
                    break;
                }
                let p = DVec2::new(more.between(-880.0, 880.0), more.between(-880.0, 880.0));
                let apart = sites
                    .iter()
                    .map(|s| s.at)
                    .chain(free.iter().copied())
                    .all(|q| q.distance(p) > 300.0);
                if apart && river.outside(p) > 90.0 {
                    free.push(p);
                }
            }
            // The nearest to downtown is the old town, then midtown and a
            // park; of the rest the nearest the docks is industry.
            free.sort_by(|a, b| a.distance(centre).total_cmp(&b.distance(centre)));
            let docks = on_bank(dx, -side, 90.0);
            let mut rest: Vec<DVec2> = free.iter().skip(3).copied().collect();
            rest.sort_by(|a, b| a.distance(docks).total_cmp(&b.distance(docks)));
            let pair = |n: usize| -> [u8; 2] {
                [[0, 1], [0, 2], [1, 0], [1, 0], [1, 2], [0, 1]]
                    .get(n % 6)
                    .copied()
                    .unwrap_or([0, 1])
            };
            for (k, &p) in free.iter().take(3).enumerate() {
                let (district, inks) = match k {
                    0 => (District::OldTown, [0, 2]),
                    1 => (District::Midtown, [1, 0]),
                    _ => (District::Park, [1, 0]),
                };
                sites.push(site(p, district, inks));
            }
            for (k, &p) in rest.iter().enumerate() {
                let district = match k {
                    0 | 4 => District::Industrial,
                    2 => District::Midtown,
                    _ => District::Residential,
                };
                sites.push(site(p, district, pair(more.below(6))));
            }
            sites
        };

        // --- the avenues: streets across the whole city, kept off the
        // places the expressway comes down, from running along a freeway and
        // out of the river's way ---
        let courses = &laid.courses;
        let boulevard_half = DECK_HALF + VERGE + 2.0 * LANE + GUTTER;
        // Whether a street runs beside a freeway's course, nearer than `room`.
        let beside = |s: &Street, room: f64| {
            courses.iter().any(|c| {
                c.along_x == s.along_x
                    && c.from < s.to
                    && s.from < c.to
                    && (c.at - s.at).abs() < boulevard_half + s.half() + room
            })
        };
        // The row's and the column's avenues first, ring road to ring road;
        // and across every edge a city lies beyond, on from the ring road
        // into the next city's (a piece that starts in the ring road and
        // runs on into the next tile's own).
        let [east, west, south, north] = open;
        let mut runs_on: Vec<Road> = Vec::new();
        for (along_x, avenues) in [(false, &column.avenues), (true, &row.avenues)] {
            let ends = if along_x {
                [(west, -1.0), (east, 1.0)]
            } else {
                [(north, -1.0), (south, 1.0)]
            };
            for a in avenues {
                let street = Street {
                    along_x,
                    at: a.at,
                    from: -RING,
                    to: RING,
                    lanes: a.lanes,
                    median: if a.lanes > 2 { 1.0 } else { 0.0 },
                    lamp: if along_x { CYAN } else { SODIUM },
                    alley: false,
                };
                for (open, way) in ends {
                    if open {
                        let on = Street {
                            from: way * RING,
                            to: way * (EXTENT + OVER),
                            ..street
                        };
                        runs_on.push(Road {
                            joined: [true; 2],
                            ..on.road()
                        });
                    }
                }
                streets.push(street);
            }
        }
        // An embankment street along each side of the river, as near it as
        // the freeways and the streets already laid allow.
        for side in [-1.0, 1.0] {
            let street = (0..7).find_map(|nudge| {
                let street = Street {
                    along_x: true,
                    at: river.z + side * (river.reach() + 18.0 + f64::from(nudge) * 12.0),
                    lamp: CYAN,
                    ..cross
                };
                let half = street.half();
                (!beside(&street, 12.0)
                    && street.at.abs() < RING - 150.0
                    && street_clear(&street, half, &down)
                    && !streets.iter().any(|s| crowds(s, &street, 75.0)))
                .then_some(street)
            });
            streets.extend(street);
        }
        for along_x in [false, true] {
            let middle = if along_x { centre.y } else { centre.x };
            let mut at = -RING + draw.between(150.0, 240.0);
            while at < RING - 150.0 {
                let core = smoothstep(0.0, 1.0, 1.0 - (at - middle).abs() / 620.0);
                let lanes = [2, 3, 3, 4]
                    .into_iter()
                    .nth((draw.unit() * 4.0) as usize)
                    .unwrap_or(3);
                let mut placed = false;
                for nudge in 0..14 {
                    let street = Street {
                        along_x,
                        at: at + f64::from(nudge) * 10.0,
                        from: -RING,
                        to: RING,
                        lanes,
                        median: if lanes > 2 { 1.0 } else { 0.0 },
                        lamp: if along_x { CYAN } else { SODIUM },
                        alley: false,
                    };
                    let half = street.half();
                    let wet = along_x && (street.at - river.z).abs() < river.reach() + half + 24.0;
                    if !beside(&street, 12.0)
                        && !wet
                        && street.at < RING - 150.0
                        && street_clear(&street, half, &down)
                        && !streets.iter().any(|s| crowds(s, &street, 150.0))
                    {
                        at = street.at;
                        streets.push(street);
                        placed = true;
                        break;
                    }
                }
                at += if placed {
                    draw.between(230.0, 300.0) + (1.0 - core) * draw.between(0.0, 110.0)
                } else {
                    150.0
                };
            }
        }

        // --- the elevated railway: one line across the city, midway
        // between two avenues or freeways that run its way, off the river ---
        let track: Option<(bool, f64)> = {
            let first = more.unit() < 0.5;
            [first, !first].into_iter().find_map(|along_x| {
                let mut lines: Vec<f64> = streets
                    .iter()
                    .filter(|s| s.along_x == along_x)
                    .map(|s| s.at)
                    .collect();
                lines.extend(
                    courses
                        .iter()
                        .filter(|c| c.along_x == along_x)
                        .map(|c| c.at),
                );
                lines.extend([-RING, RING]);
                lines.sort_by(f64::total_cmp);
                let gaps: Vec<f64> = lines
                    .windows(2)
                    .filter_map(|w| {
                        let &[a, b] = w else { return None };
                        let mid = (a + b) * 0.5;
                        let dry = !along_x || (mid - river.z).abs() > river.reach() + 60.0;
                        // (Not across the route across where it climbs over the ring.)
                        let [.., z0, z1] = laid.ring;
                        let clear = !along_x
                            || [z0, z1]
                                .iter()
                                .all(|z| (mid - z).abs() > expressway::STACKED + 20.0);
                        // (Nor through the ring's covered stretch.)
                        let roofed = laid.covered.and_then(|(i, [a, b])| {
                            let deck = laid.decks.get(i)?;
                            let n = ((b - a) / 4.0).ceil().max(1.0) as usize;
                            Some((0..=n).any(|k| {
                                let s = a + (b - a) * k as f64 / n as f64;
                                [-1.0, 1.0].iter().any(|side| {
                                    let q = deck.line.point(s, side * (deck.half() + 1.0));
                                    let at = if along_x { q.y } else { q.x };
                                    (at - mid).abs() < EL_HALF + 2.0
                                }) || {
                                    let q = deck.line.point(s, 0.0);
                                    let at = if along_x { q.y } else { q.x };
                                    (at - mid).abs() < EL_HALF + deck.half() + 2.0
                                }
                            }))
                        });
                        let dry = dry && clear && roofed != Some(true);
                        (b - a > 130.0 && mid.abs() < 760.0 && dry).then_some(mid)
                    })
                    .collect();
                let at = gaps.get(more.below(gaps.len())).copied()?;
                Some((along_x, at))
            })
        };

        // --- the streets inside the avenues: each piece of ground between
        // four of them is cut into blocks the way its quarter is ---
        let ring_half = Road::new(cross.road().line, 3, 1.0, SODIUM).half();
        let bounds = |along_x: bool| -> Vec<(f64, f64)> {
            let mut v: Vec<(f64, f64)> = streets
                .iter()
                .filter(|s| s.along_x == along_x)
                .map(|s| (s.at, s.half()))
                .collect();
            v.extend([(-RING, ring_half), (RING, ring_half)]);
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v
        };
        let (xs, zs) = (bounds(false), bounds(true));
        let district_at =
            |p: DVec2| site_of(&sites, p).map_or(District::Residential, |s| s.district);
        let mut locals: Vec<Street> = Vec::new();
        let mut alleys: Vec<Street> = Vec::new();
        let mut plots: Vec<Plot> = Vec::new();
        let under = laid.boulevards.clone();
        {
            let laid = Laid {
                down: &down,
                courses,
                boulevard: boulevard_half,
                river: &river,
                track,
            };
            for zw in zs.windows(2) {
                for xw in xs.windows(2) {
                    let (&[(x0, e0), (x1, e1)], &[(z0, e2), (z1, e3)]) = (xw, zw) else {
                        continue;
                    };
                    let plot = Plot {
                        lo: DVec2::new(x0, z0),
                        hi: DVec2::new(x1, z1),
                        edge: [e0, e1, e2, e3],
                    };
                    let district = district_at((plot.lo + plot.hi) * 0.5);
                    let (mut most, lanes, loose, lamp) = district.pattern();
                    // Long blocks lie either way.
                    if more.unit() < 0.5 {
                        most = DVec2::new(most.y, most.x);
                    }
                    laid.cut(
                        plot,
                        (most, lanes, loose, lamp),
                        &mut more,
                        &mut locals,
                        &mut plots,
                    );
                }
            }
            // Alleys: in the busy quarters every block long enough is cut
            // across its middle by an alley, clear of the boulevards (and so
            // of the expressway's piers), where it comes down and the water.
            let mut cut: Vec<Plot> = Vec::new();
            // (The biggest blocks are left whole: the landmarks want them.)
            let area = |p: &Plot| (p.hi - p.lo).x * (p.hi - p.lo).y;
            let mut areas: Vec<f64> = plots.iter().map(area).collect();
            areas.sort_by(|a, b| b.total_cmp(a));
            let whole = areas.get(5).copied().unwrap_or(f64::MAX);
            // (And the old town's middle, where its square and bell tower stand.)
            let old = sites
                .iter()
                .find(|s| s.district == District::OldTown)
                .map(|s| s.at);
            for plot in plots.drain(..) {
                let size = plot.hi - plot.lo;
                let quarter = district_at((plot.lo + plot.hi) * 0.5);
                let busy = matches!(
                    quarter,
                    District::Downtown | District::Midtown | District::OldTown
                );
                // (Downtown's halves stay big enough for its tower.)
                let (least_len, least_wide) = if quarter == District::Downtown {
                    (92.0, 48.0)
                } else {
                    (80.0, 40.0)
                };
                let across_x = size.x >= size.y;
                let (len, wide) = if across_x {
                    (size.x, size.y)
                } else {
                    (size.y, size.x)
                };
                let alley = Street {
                    along_x: !across_x,
                    at: if across_x { plot.lo.x } else { plot.lo.y } + len * 0.5,
                    from: if across_x { plot.lo.y } else { plot.lo.x },
                    to: if across_x { plot.hi.y } else { plot.hi.x },
                    lanes: 1,
                    median: 0.0,
                    lamp: SODIUM,
                    alley: true,
                };
                let line = alley.road().line;
                let n = (wide / 4.0).ceil().max(1.0) as usize;
                let middle = old.is_some_and(|o| o.distance((plot.lo + plot.hi) * 0.5) < 180.0);
                let clear = busy
                    && !middle
                    && area(&plot) < whole
                    && len >= least_len
                    && wide >= least_wide
                    && laid.takes(&alley)
                    && (0..=n).all(|i| {
                        let p = line.point(wide * i as f64 / n as f64, 0.0);
                        under
                            .iter()
                            .all(|b| b.measure(p).2 > b.half() + ALLEY_HALF + 4.0)
                    });
                if !clear {
                    cut.push(plot);
                    continue;
                }
                alleys.push(alley);
                // (A block's edge says how far its street's kerb is from its
                // line; the block's buildings then stand a sidewalk and a
                // little more back. Off an alley they stand its own paving back.)
                let edge = ALLEY_HALF + ALLEY_WALK + 0.1 - (SIDEWALK + 0.6);
                let (mut a, mut b) = (plot, plot);
                if across_x {
                    a.hi.x = alley.at;
                    b.lo.x = alley.at;
                    a.edge[1] = edge;
                    b.edge[0] = edge;
                } else {
                    a.hi.y = alley.at;
                    b.lo.y = alley.at;
                    a.edge[3] = edge;
                    b.edge[2] = edge;
                }
                cut.extend([a, b]);
            }
            plots = cut;
        }
        // The strip: a stretch of one wide avenue away from downtown.
        let strip: Option<(usize, [f64; 2])> = {
            let far: Vec<usize> = streets
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    let from = if s.along_x { centre.y } else { centre.x };
                    s.lanes > 2 && (s.at - from).abs() > 300.0
                })
                .map(|(i, _)| i)
                .collect();
            far.get(more.below(far.len())).map(|&i| {
                let mid = more.between(-420.0, 420.0);
                (i, [mid + RING - 400.0, mid + RING + 400.0])
            })
        };
        let mut blocks: Vec<Block> = plots
            .iter()
            .map(|p| {
                let mid = (p.lo + p.hi) * 0.5;
                let on_strip = strip.is_some_and(|(i, [a, b])| {
                    streets.get(i).is_some_and(|s| {
                        let (lo, hi, along) = if s.along_x {
                            (p.lo.y, p.hi.y, mid.x)
                        } else {
                            (p.lo.x, p.hi.x, mid.y)
                        };
                        ((lo - s.at).abs() < 0.01 || (hi - s.at).abs() < 0.01)
                            && (a..b).contains(&(along + RING))
                    })
                });
                Block {
                    lo: p.lo,
                    hi: p.hi,
                    inset: p.edge.map(|e| e + SIDEWALK + 0.6),
                    district: if on_strip {
                        District::Strip
                    } else {
                        district_at(mid)
                    },
                }
            })
            .collect();
        // Outside the ring road: a row of ground all the way round, in pieces.
        let pieces_round = 8;
        for k in 0..pieces_round {
            let step = 2.0 * RING / f64::from(pieces_round);
            let (a, b) = (-RING + step * f64::from(k), -RING + step * f64::from(k + 1));
            let (near, far) = (RING, EXTENT - 5.0);
            let back = ring_half + SIDEWALK + 0.6;
            for (lo, hi, inset) in [
                (
                    DVec2::new(near, a),
                    DVec2::new(far, b),
                    [back, 0.0, 1.0, 1.0],
                ),
                (
                    DVec2::new(-far, a),
                    DVec2::new(-near, b),
                    [0.0, back, 1.0, 1.0],
                ),
                (
                    DVec2::new(a, near),
                    DVec2::new(b, far),
                    [1.0, 1.0, back, 0.0],
                ),
                (
                    DVec2::new(a, -far),
                    DVec2::new(b, -near),
                    [1.0, 1.0, 0.0, back],
                ),
            ] {
                blocks.push(Block {
                    lo,
                    hi,
                    inset,
                    district: district_at((lo + hi) * 0.5),
                });
            }
        }

        let decks = laid.decks.clone();
        // --- one avenue on the slant, from a wide avenue to another that
        // crosses it, clear of where the expressway comes down and never
        // long under a deck ---
        let diagonal: Option<Road> = (0..16).find_map(|_| {
            let wide = |along_x: bool| -> Vec<f64> {
                streets
                    .iter()
                    .filter(|s| s.along_x == along_x && s.half() > 11.0)
                    .map(|s| s.at)
                    .collect()
            };
            let (xs, zs) = (wide(false), wide(true));
            let xa = xs.get(more.below(xs.len())).copied()?;
            let zb = zs.get(more.below(zs.len())).copied()?;
            let sign = |u: f32| if u < 0.5 { -1.0 } else { 1.0 };
            let (sx, sz) = (sign(more.unit()), sign(more.unit()));
            let len = more.between(260.0, 520.0);
            let a = DVec2::new(xa, zb + sz * len);
            let b = DVec2::new(xa + sx * len * more.between(0.75, 1.3), zb);
            if a.abs().max(b.abs()).max_element() > RING - 80.0 {
                return None;
            }
            let road = Road::new(Line::Straight { a, b }, 2, 1.0, SODIUM);
            let half = road.half();
            let n = (road.length() / 6.0).ceil().max(1.0) as usize;
            let (mut under, mut longest) = (0, 0);
            for i in 0..=n {
                let p = road.line.point(road.length() * i as f64 / n as f64, 0.0);
                if down.iter().any(|r| r.outside(p).0 < half + 20.0) {
                    return None;
                }
                if decks.iter().any(|d| d.outside(p).0 < half) {
                    under += 1;
                    longest = longest.max(under);
                } else {
                    under = 0;
                }
            }
            (longest <= 12).then_some(road)
        });

        let through: Vec<usize> = (0..streets.len()).collect();
        let mut roads: Vec<Road> = streets.iter().map(Street::road).collect();
        for (a, b) in [
            ((-RING, -RING), (RING, -RING)),
            ((RING, -RING), (RING, RING)),
            ((RING, RING), (-RING, RING)),
            ((-RING, RING), (-RING, -RING)),
        ] {
            roads.push(Road::new(
                Line::Straight {
                    a: a.into(),
                    b: b.into(),
                },
                3,
                1.0,
                SODIUM,
            ));
        }
        // The boulevard under every piece of deck.
        roads.extend(laid.boulevards.iter().copied());
        roads.extend(locals.iter().map(Street::road));
        roads.extend(alleys.iter().map(Street::road));
        roads.extend(diagonal);
        roads.extend(runs_on);
        // The street out to each mountain tile entered from here (north or
        // south), from the ring road to the edge, where the road up its pass
        // begins.
        for dj in [1, -1] {
            let mountains = key.step(0, dj);
            if map::entrance(world, mountains) != Some(key) {
                continue;
            }
            let x = map::pass_at(world, mountains);
            let side = f64::from(dj);
            roads.push(Road {
                // It starts in the ring road and runs on into the pass.
                joined: [true; 2],
                ..Road::new(
                    Line::Straight {
                        a: DVec2::new(x, side * RING),
                        b: DVec2::new(x, side * (EXTENT + OVER)),
                    },
                    1,
                    0.0,
                    SODIUM,
                )
            });
        }

        let mut city = City::with(roads, None, 1.0);
        city.seed = seed;
        city.centre = centre;
        city.hills = hills;
        city.river = own;
        city.origin = origin;
        city.trunk = column.avenues.len() + row.avenues.len();
        city.sites = sites;
        city.strip = strip;
        city.blocks = blocks;
        city.through = through;
        city.tracks = track
            .into_iter()
            .map(|(along_x, at)| {
                let reach = EXTENT - 8.0;
                let (a, b) = if along_x {
                    ((-reach, at), (reach, at))
                } else {
                    ((at, -reach), (at, reach))
                };
                Span {
                    line: Line::Straight {
                        a: a.into(),
                        b: b.into(),
                    },
                    along: [0.0, 2.0 * reach],
                    across: [-EL_HALF, EL_HALF],
                    flare: [0.0; 2],
                    levels: Span::flat(),
                }
            })
            .collect();
        city.decks = decks;
        city.ways = laid.ways;
        city.covered = laid.covered;
        city.across = Some(laid.across);
        city.index_spans();
        city.kick(&mut draw);
        city.rail();
        city.tolls();
        city.quay();
        city.carry();
        city.station();
        city.footbridges();
        city.light();
        city.poles();
        city.crossings();
        city.build();
        city.trim();
        city.index();
        if key == Key::START {
            city.start = city.begin(world);
        }
        city
    }

    /// These roads on the land scaled by `relief` (0: flat), with no lamps,
    /// buildings or freeways: a proving ground.
    pub fn with(roads: Vec<Road>, kicker: Option<Kicker>, relief: f64) -> City {
        let mut road_cells = vec![Vec::new(); CELLS * CELLS];
        for (i, r) in roads.iter().enumerate() {
            // Every cell the road, its sidewalk and a margin can reach.
            let reach = r.half() + SIDEWALK + CELL * 0.75;
            let steps = (r.length() / (CELL * 0.4)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let p = r.line.point(r.length() * s as f64 / steps as f64, 0.0);
                for c in cells_near(p, reach) {
                    if let Some(list) = road_cells.get_mut(c)
                        && !list.contains(&(i as u16))
                    {
                        list.push(i as u16);
                    }
                }
            }
        }
        let cells = || vec![Vec::new(); CELLS * CELLS];
        City {
            masses: Vec::new(),
            blocks: Vec::new(),
            leads: Vec::new(),
            sites: Vec::new(),
            strip: None,
            river: None,
            tracks: Vec::new(),
            wires: Vec::new(),
            cables: Vec::new(),
            stripes: Vec::new(),
            scramble: None,
            tolls: Vec::new(),
            stations: Vec::new(),
            footbridges: Vec::new(),
            portals: Vec::new(),
            through: Vec::new(),
            hills: Hills {
                plateau: DVec2::new(360.0, -360.0),
                half: 130.0,
                height: 7.0,
                skirt: 120.0,
            },
            seed: 0,
            roads,
            decks: Vec::new(),
            rails: Vec::new(),
            piers: Vec::new(),
            lamps: Vec::new(),
            buildings: Vec::new(),
            kicker,
            mountain: None,
            ways: Vec::new(),
            covered: None,
            across: None,
            start: (DVec2::ZERO, 0.0),
            centre: DVec2::ZERO,
            relief,
            trunk: 0,
            origin: DVec2::ZERO,
            wild: None,
            road_cells,
            deck_cells: cells(),
            lamp_cells: vec![Vec::new(); CELLS * CELLS],
            mass_cells: vec![Vec::new(); CELLS * CELLS],
            rail_cells: vec![Vec::new(); CELLS * CELLS],
        }
    }

    fn index_spans(&mut self) {
        for (i, s) in self.decks.iter().enumerate() {
            let (lo, hi) = s.bounds(8.0);
            for c in cells_in(lo, hi) {
                if let Some(list) = self.deck_cells.get_mut(c) {
                    list.push(i as u16);
                }
            }
        }
    }

    /// A kicker on the first plain stretch of street found.
    fn kick(&mut self, draw: &mut Rng) {
        for _ in 0..3000 {
            let centre = DVec2::new(draw.between(-700.0, 700.0), draw.between(-700.0, 700.0));
            let s = self.spot(centre);
            let Some(r) = s
                .road
                .filter(|&i| i >= self.trunk)
                .and_then(|i| self.roads.get(i))
            else {
                continue;
            };
            // On a road that runs along z, in a lane, far from any crossing or structure.
            let t = r.line.tangent(s.along);
            let plain = t.y.abs() > 0.99
                && self.river.is_none_or(|r| r.outside(centre) > 40.0)
                && s.other > 45.0
                && s.edge < -6.0
                && s.across.abs() > r.median + 6.0
                && self.clear_of_structures(centre) > 30.0;
            if plain {
                self.kicker = Some(Kicker {
                    centre,
                    half_width: 5.0,
                    length: 9.0,
                    height: 0.85,
                });
                return;
            }
        }
    }

    /// Rails along every open edge of deck, and piers under the decks.
    fn rail(&mut self) {
        let step = 6.0;
        let mut rails = Vec::new();
        for (index, span) in self.decks.iter().enumerate() {
            let [a0, a1] = span.along;
            // An edge is open at a place when nowhere just beyond it (up to
            // the width a rail and its lip stand on, and a little more) is a
            // surface at the same height: a rail never stands on another
            // deck's lanes where two run together (a fork).
            // (Nor where it has come down to the street: there it is flush.)
            let open = |along: f64, across: f64, out: DVec2| -> bool {
                let lift = span.lift(along);
                if lift < FLUSH {
                    return false;
                }
                [0.1, 0.35, 0.6].iter().all(|k| {
                    let p = span.line.point(along, across) + out * *k;
                    !self.on_level(p, Some(lift)).is_some_and(|d| d.edge <= FACE)
                })
            };
            let foot = |along: f64, across: f64| {
                let p = span.line.point(along, across);
                DVec3::new(p.x, self.land(p.x, p.y) + span.lift(along) + KERB, p.y)
            };
            // (Where it comes down below its height its sides are walls
            // down to the ground and a little into it.)
            let drop = |along: f64| {
                let lift = span.lift(along);
                if lift < DECK - 0.01 {
                    lift + KERB + 0.5
                } else {
                    DECK_THICK + KERB
                }
            };
            for side in [-1.0, 1.0] {
                let edge = |along: f64| {
                    let [c0, c1] = span.edges(along);
                    if side < 0.0 { c0 } else { c1 }
                };
                // A metre at a time: each run of open metres gets its rail,
                // a piece to each six metres of it.
                let metres = ((a1 - a0) / 1.0).ceil().max(1.0) as usize;
                let metre = |j: usize| a0 + (a1 - a0) * j as f64 / metres as f64;
                let is_open: Vec<bool> = (0..metres)
                    .map(|j| {
                        let mid = (metre(j) + metre(j + 1)) * 0.5;
                        let t = span.line.tangent(mid);
                        open(mid, edge(mid), DVec2::new(-t.y, t.x) * side)
                    })
                    .collect();
                let mut runs: Vec<(f64, f64)> = Vec::new();
                let mut j = 0;
                while j < metres {
                    if is_open.get(j) != Some(&true) {
                        j += 1;
                        continue;
                    }
                    let first = j;
                    while is_open.get(j) == Some(&true) {
                        j += 1;
                    }
                    // (Where it meets a stretch that is not open, it stops
                    // a metre and a half short of the change.)
                    // (So too at the piece's own ends where the edge does
                    // not run on open into the next piece.)
                    let beyond = |along: f64| {
                        let t = span.line.tangent(along);
                        open(along, edge(along), DVec2::new(-t.y, t.x) * side)
                    };
                    let from = metre(first)
                        + if first > 0 || !beyond(a0 - 0.75) {
                            1.5
                        } else {
                            0.0
                        };
                    let to = metre(j)
                        - if j < metres || !beyond(a1 + 0.75) {
                            1.5
                        } else {
                            0.0
                        };
                    if to - from > 0.2 {
                        runs.push((from, to));
                    }
                }
                let pieces: Vec<(f64, f64)> = runs
                    .iter()
                    .flat_map(|&(from, to)| {
                        let k = ((to - from) / step).ceil().max(1.0) as usize;
                        (0..k).map(move |i| {
                            (
                                from + (to - from) * i as f64 / k as f64,
                                from + (to - from) * (i + 1) as f64 / k as f64,
                            )
                        })
                    })
                    .collect();
                for (s0, s1) in pieces {
                    let mid = (s0 + s1) * 0.5;
                    {
                        let shift = side * 0.12;
                        // The ring's edges, and a deck's where it passes
                        // homes and old streets, are sound walls; the
                        // covered stretch's are its walls.
                        let quiet = index < RING_PIECES
                            || matches!(
                                self.district(span.line.point(mid, edge(mid))),
                                District::Residential | District::OldTown | District::Midtown
                            );
                        let covered = self.is_covered(index, mid);
                        rails.push(Rail {
                            top: if covered {
                                TUNNEL_WALL
                            } else if quiet {
                                SOUND_WALL
                            } else {
                                RAIL
                            },
                            a: foot(s0, edge(s0) + shift),
                            b: foot(s1, edge(s1) + shift),
                            drop: drop(s0).max(drop(s1)),
                            glow: CYAN * 1.6,
                            open: false,
                        });
                    }
                }
            }
            {
                // Across its ends, where they stand open above the street
                // (a deck that stops up in the air).
                for (along, way) in [(a0, -1.0), (a1, 1.0)] {
                    let t = span.line.tangent(along) * way;
                    if open(along, span.middle(), t) {
                        rails.push(Rail {
                            top: RAIL,
                            a: foot(along + way * 0.12, span.edges(along)[0]),
                            b: foot(along + way * 0.12, span.edges(along)[1]),
                            drop: drop(along),
                            glow: CYAN * 1.6,
                            open: false,
                        });
                    }
                }
            }
        }
        self.rails = rails;
        // Piers down the middle of each deck, where no carriageway runs
        // under it and no deck lower than it.
        let mut piers = Vec::new();
        let mut portals = Vec::new();
        for (index, span) in self.decks.iter().enumerate() {
            let [a0, a1] = span.along;
            let n = ((a1 - a0) / 42.0).floor().max(1.0) as usize;
            for i in 0..n {
                let along = a0 + (i as f64 + 0.5) * (a1 - a0) / n as f64;
                let middle = span.middle_at(along);
                let at = span.line.point(along, middle);
                let lift = span.lift(along);
                let under = self
                    .decks_by(at)
                    .any(|c| c.2 != index && c.0 < 2.0 && c.3 < lift - 1.0);
                // (None where it comes down: there its walls stand to the ground.)
                if under || lift < DECK - 0.01 {
                    continue;
                }
                if lift > DECK + 0.5 {
                    // Up where it climbs over another deck: a portal, a
                    // column beside each edge and a beam under the deck.
                    let feet = [-1.0, 1.0].map(|side| {
                        span.line
                            .point(along, middle + side * (span.half_at(along) + 1.6))
                    });
                    let clear = feet.iter().all(|f| {
                        self.kerb_at(*f) > 1.5
                            && self.decks_by(*f).all(|c| c.2 == index || c.0 > 2.0)
                    });
                    if clear {
                        let top = |f: DVec2| self.land(f.x, f.y) + lift - DECK_THICK;
                        for f in feet {
                            piers.push(Pier {
                                half: 0.7,
                                at: f,
                                bottom: self.height(f.x, f.y) - 2.0,
                                top: top(f),
                            });
                        }
                        let [a, b] = feet;
                        portals.push([DVec3::new(a.x, top(a), a.y), DVec3::new(b.x, top(b), b.y)]);
                    }
                } else if self.kerb_at(at) > 1.5 {
                    let ground = self.height(at.x, at.y);
                    piers.push(Pier {
                        half: 0.8,
                        at,
                        bottom: ground - 2.0,
                        top: self.land(at.x, at.y) + lift - DECK_THICK,
                    });
                }
            }
        }
        self.piers = piers;
        self.portals = portals;
    }

    /// The station: on the railway where it is nearest the middle of
    /// downtown and no deck comes within forty metres, platforms either
    /// side of the tracks for the length of a train.
    fn station(&mut self) {
        let Some(track) = self.tracks.first().copied() else {
            return;
        };
        let half = TRAIN_PLATFORM * 0.5;
        let (centre, _) = track.line.locate(self.centre);
        let [a0, a1] = track.along;
        let best = (0..60)
            .map(|k| f64::from(k) * 8.0)
            .flat_map(|d| [centre + d, centre - d])
            .filter(|s| (a0 + half + 20.0..a1 - half - 20.0).contains(s))
            .find(|&s| {
                let n = 12;
                (0..=n).all(|i| {
                    let along = s - half + 2.0 * half * f64::from(i) / f64::from(n);
                    [-1.0, 1.0].iter().all(|side| {
                        let p = track.line.point(along, side * (EL_HALF + PLATFORM));
                        self.decks.iter().all(|d| d.outside(p).0 > 40.0) && self.water(p) > 5.0
                    })
                })
            });
        if let Some(s) = best {
            self.stations.push(Span {
                along: [s - half, s + half],
                across: [-EL_HALF - PLATFORM, EL_HALF + PLATFORM],
                ..track
            });
        }
    }

    /// Footbridges over a few of the widest roads: where a road of three
    /// lanes or more each way runs on clear of junctions, decks and water, a
    /// deck across it at [`FOOTBRIDGE`] from a stair tower on each sidewalk.
    fn footbridges(&mut self) {
        let mut bridges = Vec::new();
        let mut piers = Vec::new();
        for r in self
            .through
            .iter()
            .filter_map(|&i| self.roads.get(i))
            .filter(|r| r.lanes >= 3)
        {
            if bridges.len() >= 6 {
                break;
            }
            let len = r.length();
            let mut s = 120.0;
            while s < len - 120.0 && bridges.len() < 6 {
                let towers = [-1.0, 1.0].map(|side| r.line.point(s, side * (r.half() + 2.7)));
                let mid = r.line.point(s, 0.0);
                let clear = self.spot(mid).other > 20.0
                    && self.decks.iter().all(|d| d.outside(mid).0 > 40.0)
                    && self.water(mid) > 30.0
                    && self.tracks.iter().all(|t| t.outside(mid).0 > 30.0)
                    && towers.iter().all(|t| {
                        let k = self.kerb_at(*t);
                        (2.6..4.0).contains(&k)
                            && self.piers.iter().all(|p| p.at.distance(*t) > 4.0)
                    });
                if clear {
                    let [a, b] = towers;
                    let top = |p: DVec2| self.height(p.x, p.y) + FOOTBRIDGE;
                    for t in towers {
                        piers.push(Pier {
                            half: 1.2,
                            at: t,
                            bottom: self.height(t.x, t.y) - 2.0,
                            top: top(t),
                        });
                    }
                    bridges.push(Span {
                        line: Line::Straight { a, b },
                        along: [0.0, a.distance(b)],
                        across: [-1.5, 1.5],
                        flare: [0.0; 2],
                        levels: [[0.0, FOOTBRIDGE]; LEVELS],
                    });
                    s += 600.0;
                } else {
                    s += 30.0;
                }
            }
        }
        self.footbridges = bridges;
        self.piers.extend(piers);
    }

    /// Whether nothing stands over `p` (a deck, the covered stretch's
    /// roof, a footbridge) with its underside between
    /// heights `from` and `to`: room for something that tall.
    pub fn clear_above(&self, p: DVec2, from: f64, to: f64) -> bool {
        let land = self.land(p.x, p.y);
        let within = |under: f64| land + under <= from + 0.5 || land + under >= to + 0.2;
        let decks = self
            .decks_by(p)
            .filter(|c| c.0 < 0.5)
            .all(|(_, _, i, lift)| {
                let along = self.decks.get(i).map_or(0.0, |d| d.line.locate(p).0);
                within(lift - DECK_THICK)
                    && (!self.is_covered(i, along) || within(lift + TUNNEL_WALL))
            });
        let bridges = self
            .footbridges
            .iter()
            .filter(|b| b.outside(p).0 < 0.5)
            .all(|_| within(self.height(p.x, p.y) - land + FOOTBRIDGE));
        decks && bridges
    }

    /// Whether `along` deck `index` is in the covered stretch.
    pub fn is_covered(&self, index: usize, along: f64) -> bool {
        self.covered
            .is_some_and(|(deck, [a, b])| deck == index && (a..=b).contains(&along))
    }

    /// A toll gate over each end of the expressway where its deck comes
    /// down to the street: near the foot, a canopy across the deck held
    /// from two posts each side in the boulevard's median.
    fn tolls(&mut self) {
        let mut tolls = Vec::new();
        let mut piers = Vec::new();
        for deck in &self.decks {
            let [a0, a1] = deck.along;
            for (end, way) in [(a0, 1.0), (a1, -1.0)] {
                if deck.lift(end) > FLUSH {
                    continue;
                }
                // Where it is a metre and a half up, coming from its foot.
                let Some(along) = (0..400)
                    .map(|i| end + way * f64::from(i) * 0.5)
                    .find(|&s| deck.lift(s) >= 1.5)
                else {
                    continue;
                };
                let [c0, c1] = deck.edges(along);
                let (from, to) = (c0 - 1.8, c1 + 1.8);
                // Level, as high over the highest of the road under it as it should be.
                let mut road = f64::MIN;
                for i in 0..=8 {
                    for s in [-2.0, 0.0, 2.0] {
                        let p = deck
                            .line
                            .point(along + s, from + (to - from) * f64::from(i) / 8.0);
                        road = road.max(self.land(p.x, p.y) + deck.lift(along + s) + KERB);
                    }
                }
                let under = road + TOLL_CLEAR;
                for posts in [c0 - 1.5, c1 + 1.5] {
                    for s in [-1.6, 1.6] {
                        let at = deck.line.point(along + s, posts);
                        let ground = self.height(at.x, at.y);
                        piers.push(Pier {
                            at,
                            half: 0.25,
                            bottom: ground - 2.0,
                            top: under + TOLL_THICK,
                        });
                    }
                }
                tolls.push(Toll {
                    inner: deck.line.point(along, from),
                    outer: deck.line.point(along, to),
                    way: deck.line.tangent(along),
                    half: 2.0,
                    under,
                });
            }
        }
        self.tolls = tolls;
        self.piers.extend(piers);
    }

    /// Poles down one side of every narrow street, wires along them from
    /// pole to pole, and from every other pole a wire across the street to
    /// the buildings on its far side: dark lines against the sky's glow.
    /// Narrow: one lane each way, or two in the old town, midtown and the
    /// strip. (The poles stand between the lamp posts, a metre and a half
    /// back from the kerb.)
    fn poles(&mut self) {
        let mut piers = Vec::new();
        let mut cables = Vec::new();
        // A wire hung from `a` to `b`, sagging in its middle.
        let mut hang = |a: DVec3, b: DVec3| {
            let sag = 0.012 * a.distance(b);
            let at = |k: f64| a.lerp(b, k) - DVec3::Y * (sag * 4.0 * k * (1.0 - k));
            for k in 0..4 {
                cables.push((at(f64::from(k) / 4.0), at(f64::from(k + 1) / 4.0)));
            }
        };
        for (i, r) in self.roads.iter().enumerate() {
            if !matches!(r.line, Line::Straight { .. })
                || r.alley
                || r.joined[0]
                || r.median > 0.0
                || self.through.contains(&i)
            {
                continue;
            }
            let mid = self.district(r.line.point(r.length() * 0.5, 0.0));
            let narrow = r.lanes == 1
                || (r.lanes == 2
                    && matches!(mid, District::OldTown | District::Midtown | District::Strip));
            if !narrow || matches!(mid, District::Park | District::Industrial | District::Docks) {
                continue;
            }
            let side = if seed::cell(self.seed.into(), 0x2c1b_3c6d, i as i64, 0).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let n = (r.length() / LAMP_EVERY).floor() as usize;
            let mut last: Option<DVec3> = None;
            for k in 1..n {
                let along = k as f64 * LAMP_EVERY;
                let at = r.line.point(along, side * (r.half() + 1.6));
                let room = self.spot(at).edge > 1.55
                    && self.clear_of_structures(at) > 3.0
                    && self.water(at) > 3.0
                    && self.tracks.iter().all(|t| t.outside(at).0 > 3.0);
                if !room {
                    last = None;
                    continue;
                }
                let ground = self.height(at.x, at.y);
                piers.push(Pier {
                    at,
                    half: 0.14,
                    bottom: ground - 2.0,
                    top: ground + POLE,
                });
                let up = |h: f64| DVec3::new(at.x, ground + h, at.y);
                if let Some(before) = last {
                    for h in [0.6, 1.2, 1.8] {
                        hang(before - DVec3::Y * h, up(POLE - h));
                    }
                }
                last = Some(up(POLE));
                if k % 2 == 1 {
                    let far = r
                        .line
                        .point(along + 5.0, -side * (r.half() + SIDEWALK + 0.5));
                    if self.spot(far).edge > SIDEWALK - 0.5 && self.clear_of_structures(far) > 3.0 {
                        let y = self.height(far.x, far.y) + 5.8;
                        hang(up(POLE - 2.4), DVec3::new(far.x, y, far.y));
                    }
                }
            }
        }
        self.piers.extend(piers);
        self.cables = cables;
    }

    /// Zebra crossings on every arm of every junction of two streets (bars
    /// along the road, a row of them across it, just clear of the crossing
    /// street), and at the junction nearest the middle of downtown where
    /// two streets of two lanes or more cross (or nearest it, if downtown
    /// has none), a scramble: crossings on the
    /// diagonals too. A bar is painted only where all of it is carriageway.
    fn crossings(&mut self) {
        let straight = |r: &Road| match r.line {
            Line::Straight { a, b } => Some((a, (b - a).normalize_or(DVec2::X))),
            Line::Arc { .. } => None,
        };
        let mut stripes = Vec::new();
        let mut best: Option<(f64, DVec2, DVec2, f64, f64)> = None;
        let carriageway = |city: &City, q: &[DVec2; 4]| q.iter().all(|p| city.kerb_at(*p) < -0.05);
        for r in self.roads.iter().filter(|r| !r.joined[0]) {
            let Some((a, t)) = straight(r) else { continue };
            let n = DVec2::new(-t.y, t.x);
            for o in self.roads.iter().filter(|o| !o.joined[0]) {
                let Some((_, to)) = straight(o) else { continue };
                let no = DVec2::new(-to.y, to.x);
                let way = t.dot(no);
                if way.abs() < 0.95 {
                    continue;
                }
                // Where its middle line crosses the other's.
                let s = -o.line.locate(a).1 / way;
                let p = a + t * s;
                let (on, _) = o.line.locate(p);
                let reach = |len: f64, half: f64, at: f64| (-half..len + half).contains(&at);
                if !reach(r.length(), r.half(), s) || !reach(o.length(), o.half(), on) {
                    continue;
                }
                // A row of bars across `r` from `d0` to `d1` along it.
                for (d0, d1) in [(1.5, 4.5), (-4.5, -1.5)] {
                    let sign: f64 = if d0 > 0.0 { 1.0 } else { -1.0 };
                    let from = s + sign * o.half();
                    let bars = ((2.0 * r.half() - 1.2) / 0.9).floor() as usize;
                    for k in 0..bars {
                        let c = -r.half() + 0.6 + 0.45 + 0.9 * k as f64 - 0.225;
                        if c.abs() < r.median + 0.3 {
                            continue;
                        }
                        let q = [
                            a + t * (from + d0) + n * c,
                            a + t * (from + d0) + n * (c + 0.45),
                            a + t * (from + d1) + n * (c + 0.45),
                            a + t * (from + d1) + n * c,
                        ];
                        let own = q.iter().all(|p| {
                            let (along, across) = r.line.locate(*p);
                            (0.0..=r.length()).contains(&along) && across.abs() < r.half()
                        });
                        if own && carriageway(self, &q) {
                            stripes.push(q);
                        }
                    }
                }
                // (Downtown's if it has one.)
                let far = p.distance(self.centre)
                    + if self.district(p) == District::Downtown {
                        0.0
                    } else {
                        1.0e4
                    };
                if r.lanes >= 2 && o.lanes >= 2 && best.is_none_or(|b| far < b.0) {
                    best = Some((far, p, t, o.half(), r.half()));
                }
            }
        }
        // The scramble's diagonals: a band of bars across each, from corner
        // to corner of the junction.
        if let Some((_, p, t, along, across)) = best {
            let n = DVec2::new(-t.y, t.x);
            for (u, v) in [(1.0, 1.0), (1.0, -1.0)] {
                let (c0, c1) = (
                    p - t * along * u - n * across * v,
                    p + t * along * u + n * across * v,
                );
                let way = (c1 - c0).normalize_or(DVec2::X);
                let side = DVec2::new(-way.y, way.x) * 2.0;
                let len = c0.distance(c1);
                let bars = ((len - 3.0) / 0.9).floor() as usize;
                for k in 0..bars {
                    let d = 1.5 + 0.9 * k as f64;
                    let q = [
                        c0 + way * d - side,
                        c0 + way * (d + 0.45) - side,
                        c0 + way * (d + 0.45) + side,
                        c0 + way * d + side,
                    ];
                    if carriageway(self, &q) {
                        stripes.push(q);
                    }
                }
            }
            self.scramble = Some(p);
        }
        self.stripes = stripes;
    }

    /// Lamps down both kerbs of every road and both edges of every deck,
    /// their heads out over the lanes.
    fn light(&mut self) {
        let mut lamps = Vec::new();
        for r in &self.roads {
            let n = (r.length() / LAMP_EVERY).floor() as usize;
            for i in 0..n {
                let along = (i as f64 + 0.5) * LAMP_EVERY;
                for side in [-1.0, 1.0] {
                    let foot = r.line.point(along, side * (r.half() + 0.7));
                    let head = r.line.point(along, side * (r.half() - LAMP_IN));
                    // Not in a crossing road, and not up through a deck.
                    let y = self.height(foot.x, foot.y);
                    if self.spot(foot).edge < 0.5
                        || self.clear_of_structures(head) < 3.0
                        || !self.clear_above(foot, y, y + LAMP_HEIGHT + 0.15)
                        || !self.clear_above(head, y, y + LAMP_HEIGHT + 0.15)
                    {
                        continue;
                    }
                    let y = self.height(foot.x, foot.y);
                    lamps.push(Lamp {
                        head: DVec3::new(head.x, y + LAMP_HEIGHT, head.y),
                        foot: DVec3::new(foot.x, y, foot.y),
                        colour: r.lamp,
                    });
                }
            }
        }
        for (index, span) in self.decks.iter().enumerate() {
            let [a0, a1] = span.along;
            let n = ((a1 - a0) / LAMP_EVERY).floor() as usize;
            for i in 0..n {
                let along = a0 + (i as f64 + 0.5) * LAMP_EVERY;
                let lift = span.lift(along);
                // (None in the covered stretch: its lights are in its roof;
                // nor low where it comes down: the boulevard's light it there.)
                if self.is_covered(index, along) || lift < DECK * 0.5 {
                    continue;
                }
                for (side, edge) in [-1.0, 1.0].into_iter().zip(span.edges(along)) {
                    let foot = span.line.point(along, edge + side * 0.3);
                    let head = span.line.point(along, edge - side * LAMP_IN);
                    // Only on an open edge: not where another deck joins.
                    let joined = self
                        .on_level(foot, Some(lift))
                        .is_some_and(|d| d.edge < -0.5);
                    // Nor up through the railway.
                    let under = self.tracks.iter().any(|t| t.outside(foot).0 < 5.0);
                    // Nor up into a deck that passes over this one.
                    let y = self.land(foot.x, foot.y) + lift + KERB;
                    let over = !self.clear_above(foot, y, y + LAMP_HEIGHT + 0.15)
                        || !self.clear_above(head, y, y + LAMP_HEIGHT + 0.15);
                    if joined || under || over {
                        continue;
                    }
                    let y = self.land(foot.x, foot.y) + lift + KERB;
                    lamps.push(Lamp {
                        head: DVec3::new(head.x, y + LAMP_HEIGHT, head.y),
                        foot: DVec3::new(foot.x, y, foot.y),
                        colour: CYAN,
                    });
                }
            }
        }
        self.lamps = lamps;
    }

    /// A rail along every edge of the water: both banks, and both sides of
    /// every bridge. The edge is found on a grid of squares; a rail crosses
    /// each square the edge does.
    fn quay(&mut self) {
        let Some(river) = self.river else {
            return;
        };
        let cell = 4.0;
        let n = (2.0 * EXTENT / cell) as usize;
        let reach = river.reach() + 16.0;
        let row = |z: f64| (((z + EXTENT) / cell).floor().max(0.0) as usize).min(n - 1);
        let (j0, j1) = (row(river.z - reach), row(river.z + reach) + 1);
        let at =
            |i: usize, j: usize| DVec2::new(-EXTENT + i as f64 * cell, -EXTENT + j as f64 * cell);
        let wide = n + 1;
        let field: Vec<f64> = (j0..=j1)
            .flat_map(|j| (0..wide).map(move |i| (i, j)))
            .map(|(i, j)| {
                let p = at(i, j);
                if river.outside(p) > 14.0 {
                    14.0
                } else {
                    self.water(p) - QUAY
                }
            })
            .collect();
        let value = |i: usize, j: usize| field.get((j - j0) * wide + i).copied().unwrap_or(14.0);
        let mut rails = Vec::new();
        for j in j0..j1 {
            for i in 0..n {
                let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                let cuts: Vec<DVec2> = corners
                    .iter()
                    .zip(corners.iter().cycle().skip(1))
                    .filter_map(|(&(ia, ja), &(ib, jb))| {
                        let (a, b) = (value(ia, ja), value(ib, jb));
                        ((a < 0.0) != (b < 0.0)).then(|| at(ia, ja).lerp(at(ib, jb), a / (a - b)))
                    })
                    .collect();
                for &[a, b] in cuts.as_chunks::<2>().0 {
                    let foot = |p: DVec2| DVec3::new(p.x, self.height(p.x, p.y), p.y);
                    let [first, _] = self.inks((a + b) * 0.5);
                    rails.push(Rail {
                        top: RAIL,
                        a: foot(a),
                        b: foot(b),
                        drop: 0.4,
                        glow: ink(first) * 0.9,
                        open: true,
                    });
                }
            }
        }
        self.rails.extend(rails);
    }

    /// A rail all round a test's pan (a city no longer has an edge: the
    /// next tile runs on from it).
    #[cfg(test)]
    fn wall(&mut self) {
        let edge = EXTENT - 1.5;
        let n = (2.0 * edge / 6.0).ceil() as usize;
        let step = 2.0 * edge / n as f64;
        let foot = |p: DVec2| DVec3::new(p.x, self.height(p.x, p.y), p.y);
        let corners = [
            DVec2::new(-edge, -edge),
            DVec2::new(edge, -edge),
            DVec2::new(edge, edge),
            DVec2::new(-edge, edge),
        ];
        let mut rails = Vec::new();
        for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
            let way = (*b - *a) / (2.0 * edge);
            for i in 0..n {
                rails.push(Rail {
                    top: RAIL,
                    a: foot(*a + way * (i as f64 * step)),
                    b: foot(*a + way * ((i + 1) as f64 * step)),
                    drop: 0.4,
                    glow: CYAN * 1.6,
                    open: false,
                });
            }
        }
        self.rails.extend(rails);
    }

    /// What was laid along the roads that run on past the tile's edge is
    /// let go beyond it: the next tile has its own there.
    fn trim(&mut self) {
        let inside = |x: f64, z: f64| x.abs().max(z.abs()) <= EXTENT;
        self.lamps.retain(|l| inside(l.foot.x, l.foot.z));
        self.stripes.retain(|q| q.iter().all(|p| inside(p.x, p.y)));
        self.piers.retain(|p| inside(p.at.x, p.at.y));
        self.cables
            .retain(|(a, b)| inside(a.x, a.z) && inside(b.x, b.z));
    }

    /// A mountain tile's land alone: no pass, no lamps.
    fn land_of(world: u32, key: Key) -> City {
        let mut city = City::with(Vec::new(), None, 1.0);
        city.seed = map::tile_seed(world, key);
        city.origin = key.origin();
        city.hills = Hills {
            plateau: DVec2::ZERO,
            half: 0.0,
            height: 0.0,
            skirt: 1.0,
        };
        let cities = ROUND.map(|(di, dj)| map::kind(world, key.step(di, dj)) == map::Kind::City);
        city.wild = Some(Wild::new(world, cities));
        city
    }

    /// A mountain tile: no streets; the land climbing away from the cities
    /// round it to the range's heights, and the road up its pass from the
    /// city it is entered from, if any (`mountain/`).
    fn wild(world: u32, key: Key) -> City {
        let mut city = City::land_of(world, key);
        city.mountain = map::entrance(world, key).and_then(|from| {
            let z = if from.j > key.j { EXTENT } else { -EXTENT };
            crate::sets::nightline::mountain::Mountain::entered(&city, z, map::pass_at(world, key))
        });
        // The pass's lamps are the tile's: they light it and are solid as a city's.
        let lamps = city
            .mountain
            .as_ref()
            .map(|m| m.lamps(&city))
            .unwrap_or_default();
        city.lamps = lamps;
        city.index();
        city
    }

    /// A flat city with nothing in it but its wall.
    #[cfg(test)]
    pub fn walled_pan() -> City {
        let mut city = City::with(Vec::new(), None, 0.0);
        city.wall();
        city.index();
        city
    }

    /// What carries the railway and the great bridge: piers under the
    /// railway wherever no road or freeway is in the way; and on the widest
    /// avenue that crosses the river, a tower at each bank each side, with
    /// cables of light slung between them.
    fn carry(&mut self) {
        let mut piers = Vec::new();
        for t in &self.tracks {
            let len = t.line.length();
            let n = (len / 26.0).floor().max(1.0) as usize;
            for i in 0..n {
                let at = t.line.point((i as f64 + 0.5) * len / n as f64, 0.0);
                if self.kerb_at(at) > 1.5 && self.clear_of_structures(at) > 3.0 {
                    piers.push(Pier {
                        half: 0.8,
                        at,
                        bottom: self.height(at.x, at.y) - 2.0,
                        top: self.land(at.x, at.y) + EL - EL_THICK,
                    });
                }
            }
        }
        let bridge = self.river.and_then(|river| {
            let road = self
                .through
                .iter()
                .filter_map(|&i| self.roads.get(i))
                .filter(|r| r.line.tangent(0.0).y.abs() > 0.9)
                .max_by(|a, b| a.half().total_cmp(&b.half()))?;
            Some((river, *road))
        });
        let mut wires = Vec::new();
        if let Some((river, road)) = bridge {
            let x = road.line.point(0.0, 0.0).x;
            let (middle, _) = road.line.locate(DVec2::new(x, river.middle(x)));
            let reach = river.half_at(x) + 10.0;
            let tall = 26.0 + reach * 0.3;
            let glow = CYAN * 0.8;
            for side in [-1.0, 1.0] {
                let across = side * (road.half() + 2.8);
                let up = |s: f64, lift: f64| {
                    let p = road.line.point(s, across);
                    DVec3::new(p.x, self.land(p.x, p.y) + lift, p.y)
                };
                for s in [middle - reach, middle + reach] {
                    let p = road.line.point(s, across);
                    // (Where another road runs along the bank there is no tower.)
                    if self.spot(p).edge < 1.6 {
                        continue;
                    }
                    piers.push(Pier {
                        half: 0.8,
                        at: p,
                        bottom: self.height(p.x, p.y) - 2.0,
                        top: self.land(p.x, p.y) + tall,
                    });
                }
                // The cable hangs between the towers; a hanger from it
                // every few metres; a stay from each tower back to the road.
                let hang = |k: usize, n: usize| {
                    let t = k as f64 / n as f64;
                    let sag = (2.0 * t - 1.0) * (2.0 * t - 1.0);
                    up(middle - reach + 2.0 * reach * t, 4.0 + (tall - 4.0) * sag)
                };
                let n = ((2.0 * reach) / 7.0).ceil().max(2.0) as usize;
                for k in 0..n {
                    let (a, b) = (hang(k, n), hang(k + 1, n));
                    wires.push(Wire { a, b, glow });
                    if k > 0 {
                        wires.push(Wire {
                            a,
                            b: up(middle - reach + 2.0 * reach * k as f64 / n as f64, 1.0),
                            glow: glow * 0.5,
                        });
                    }
                }
                for way in [-1.0, 1.0] {
                    wires.push(Wire {
                        a: up(middle + way * reach, tall),
                        b: up(middle + way * (reach + tall * 1.3), 1.0),
                        glow,
                    });
                }
            }
        }
        // The route across the city crosses the river as a bridge hung from
        // two towers beside each edge, one on each bank, its cables slung
        // between them and stayed back to the deck past them.
        let deck = self.across.and_then(|i| self.decks.get(i)).copied();
        if let (Some(river), Some(span)) = (self.river, deck) {
            let x = span.line.point(0.0, 0.0).x;
            let (middle, _) = span.line.locate(DVec2::new(x, river.middle(x)));
            let reach = river.half_at(x) + 14.0;
            let lift = span.lift(middle);
            let tall = lift + 30.0;
            let glow = MAGENTA * 0.7;
            for side in [-1.0, 1.0] {
                let across = side * (span.half() + 2.8);
                let up = |s: f64, h: f64| {
                    let p = span.line.point(s, across);
                    DVec3::new(p.x, self.land(p.x, p.y) + h, p.y)
                };
                for s in [middle - reach, middle + reach] {
                    let p = span.line.point(s, across);
                    // (Not in a carriageway, nor on or under the ring's deck.)
                    let ground = self.height(p.x, p.y);
                    if (self.spot(p).edge < 1.6 && self.kerb_at(p) < 1.5)
                        || !self.clear_above(p, ground, self.land(p.x, p.y) + tall)
                        || self.clear_of_structures(p) < 1.2 + 1.0
                    {
                        continue;
                    }
                    piers.push(Pier {
                        half: 1.2,
                        at: p,
                        bottom: self.height(p.x, p.y) - 2.0,
                        top: self.land(p.x, p.y) + tall,
                    });
                }
                let hang = |k: usize, n: usize| {
                    let t = k as f64 / n as f64;
                    let sag = (2.0 * t - 1.0) * (2.0 * t - 1.0);
                    up(
                        middle - reach + 2.0 * reach * t,
                        lift + 3.0 + (tall - lift - 3.0) * sag,
                    )
                };
                let n = ((2.0 * reach) / 7.0).ceil().max(2.0) as usize;
                for k in 0..n {
                    let (a, b) = (hang(k, n), hang(k + 1, n));
                    wires.push(Wire { a, b, glow });
                    if k > 0 {
                        wires.push(Wire {
                            a,
                            b: up(
                                middle - reach + 2.0 * reach * k as f64 / n as f64,
                                lift + 1.0,
                            ),
                            glow: glow * 0.5,
                        });
                    }
                }
                for way in [-1.0, 1.0] {
                    for k in 1..=4 {
                        let back = middle + way * (reach + f64::from(k) * 14.0);
                        wires.push(Wire {
                            a: up(middle + way * reach, tall - f64::from(k) * 2.0),
                            b: up(back, span.lift(back) + 1.0),
                            glow: glow * 0.6,
                        });
                    }
                }
            }
        }
        self.piers.extend(piers);
        self.wires = wires;
    }

    /// The lists by which lamps, rails and masses are found near a point.
    fn index(&mut self) {
        for (i, l) in self.lamps.iter().enumerate() {
            for c in cells_near(DVec2::new(l.head.x, l.head.z), LAMP_REACH) {
                if let Some(list) = self.lamp_cells.get_mut(c) {
                    list.push(i as u32);
                }
            }
        }
        for (i, r) in self.rails.iter().enumerate() {
            let (lo, hi) = (r.a.min(r.b), r.a.max(r.b));
            for c in cells_in(
                DVec2::new(lo.x, lo.z) - DVec2::splat(1.0),
                DVec2::new(hi.x, hi.z) + DVec2::splat(1.0),
            ) {
                if let Some(list) = self.rail_cells.get_mut(c) {
                    list.push(i as u32);
                }
            }
        }
        for (i, m) in self.masses.iter().enumerate() {
            if !m.solid() {
                continue;
            }
            let reach = m.reach();
            for c in cells_in(m.centre - reach, m.centre + reach) {
                if let Some(list) = self.mass_cells.get_mut(c) {
                    list.push(i as u32);
                }
            }
        }
    }

    /// How much of downtown a place is: 1 in its middle, 0 far out.
    pub fn core(&self, p: DVec2) -> f64 {
        smoothstep(0.0, 1.0, 1.0 - p.distance(self.centre) / 760.0)
    }

    /// The quarter a place is in.
    pub fn district(&self, p: DVec2) -> District {
        if self.on_strip(p) {
            return District::Strip;
        }
        site_of(&self.sites, p).map_or(District::Residential, |s| s.district)
    }

    /// Whether `p` is beside the strip's avenue.
    fn on_strip(&self, p: DVec2) -> bool {
        self.strip.is_some_and(|(i, [a, b])| {
            self.roads.get(i).is_some_and(|r| {
                let (along, across) = r.line.locate(p);
                (a..b).contains(&along) && across.abs() < 110.0
            })
        })
    }

    /// The two inks of the quarter a place is in (0 sodium, 1 cyan, 2
    /// magenta): each quarter leaves one of the three out, and magenta, the
    /// rarest, is never the first of its two.
    pub fn inks(&self, p: DVec2) -> [u8; 2] {
        if self.on_strip(p) {
            return [1, 2];
        }
        site_of(&self.sites, p).map_or([0, 1], |s| s.inks)
    }

    /// Whether building may stand at `p`: clear of every road and its
    /// sidewalk, of decks, of the railway and of the water.
    fn free(&self, p: DVec2) -> bool {
        let s = self.spot(p);
        self.off_walks(p) > 0.05
            && self.clear_of_structures(p) > 4.05
            && self.dry(p, s.edge) > 3.0
            && self.tracks.iter().all(|t| t.outside(p).0 > 3.0)
            && self.stations.iter().all(|t| t.outside(p).0 > 3.0)
            && self.footbridges.iter().all(|b| b.outside(p).0 > 3.0)
    }

    /// How far `p` is past every road's paving (negative: on a road or its
    /// paving): a sidewalk beside most, a narrow strip beside an alley.
    fn off_walks(&self, p: DVec2) -> f64 {
        let Some(list) = cell_of(p).and_then(|c| self.road_cells.get(c)) else {
            return 1.0e3;
        };
        list.iter()
            .filter_map(|&i| self.roads.get(usize::from(i)))
            .map(|r| r.measure(p).2 - r.half() - r.walk())
            .fold(1.0e3, f64::min)
    }

    /// Whether the whole box round `centre` is ground building may stand
    /// on: asked every few metres round its rim and across it.
    pub fn clear(&self, centre: DVec2, half: DVec2) -> bool {
        if (centre.abs() + half).max_element() > EXTENT - 3.0 {
            return false;
        }
        let count = |h: f64| (h / 1.4).ceil().max(1.0) as i32;
        let (nx, nz) = (count(half.x), count(half.y));
        for iz in -nz..=nz {
            for ix in -nx..=nx {
                let rim = ix.abs() == nx || iz.abs() == nz;
                if !rim && (ix % 4 != 0 || iz % 4 != 0) {
                    continue;
                }
                let p = centre
                    + half
                        * DVec2::new(f64::from(ix) / f64::from(nx), f64::from(iz) / f64::from(nz));
                if !self.free(p) {
                    return false;
                }
            }
        }
        true
    }

    /// The lowest and the highest the ground is under the box round `centre`.
    pub fn ground(&self, centre: DVec2, half: DVec2) -> (f64, f64) {
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for sz in [-1.0, 0.0, 1.0] {
            for sx in [-1.0, 0.0, 1.0] {
                let p = centre + half * DVec2::new(sx, sz);
                let h = self.height(p.x, p.y);
                low = low.min(h);
                high = high.max(h);
            }
        }
        (low, high)
    }

    /// The buildings of every block (`buildings.rs`), and the lamps that
    /// stand among them.
    fn build(&mut self) {
        let raised = buildings::raise(self);
        self.buildings = raised.buildings;
        self.masses = raised.masses;
        self.leads = raised.leads;
        self.lamps.extend(raised.lamps);
    }

    /// What the ground is at `p` (x, z).
    pub fn spot(&self, p: DVec2) -> Spot {
        let mut best = Spot {
            edge: 1.0e3,
            road: None,
            along: 0.0,
            across: 0.0,
            other: 1.0e3,
        };
        let Some(list) = cell_of(p).and_then(|c| self.road_cells.get(c)) else {
            return best;
        };
        for &i in list {
            let Some(r) = self.roads.get(usize::from(i)) else {
                continue;
            };
            let (along, across, from) = r.measure(p);
            let edge = from - r.half();
            if edge < best.edge {
                best = Spot {
                    edge,
                    road: Some(usize::from(i)),
                    along,
                    across,
                    other: best.edge,
                };
            } else {
                best.other = best.other.min(edge);
            }
        }
        best
    }

    /// How far `s` is onto raised ground (the sidewalk, or a median strip),
    /// measured from the foot of its kerb; negative on the carriageway.
    fn kerb(&self, s: &Spot) -> f64 {
        if s.edge >= 0.0 {
            return s.edge;
        }
        match s.road.and_then(|i| self.roads.get(i)) {
            // The strip stops short of a road's end and of any road crossing it.
            Some(r) if r.median > 0.0 => {
                let [start, end] = r.joined;
                let ends = (if start { f64::MAX } else { s.along }).min(if end {
                    f64::MAX
                } else {
                    r.length() - s.along
                }) - r.half();
                (r.median - s.across.abs())
                    .min(ends)
                    .min(s.other)
                    .max(s.edge)
            }
            _ => s.edge,
        }
    }

    /// How far `p` is onto raised ground, from the foot of its kerb
    /// (negative: carriageway). Under a deck come down lower than its own
    /// thickness (its slab is in the ground there) the ground is level with
    /// the carriageway it comes down into.
    pub fn kerb_at(&self, p: DVec2) -> f64 {
        if let Some(m) = &self.mountain {
            return m.kerb(p);
        }
        self.kerb_from(p, &self.spot(p))
    }

    fn kerb_from(&self, p: DVec2, s: &Spot) -> f64 {
        let k = self.kerb(s);
        if k > -0.5 && self.decks_by(p).any(|c| c.0 <= FACE && c.3 < DECK_THICK) {
            return -0.5;
        }
        k
    }

    /// How far `p` is from the water (negative: in it), given how far it
    /// is outside the nearest carriageway: there is no water under a road
    /// or beside one.
    fn dry(&self, p: DVec2, edge: f64) -> f64 {
        match &self.river {
            Some(r) => r.outside(p).max(BRIDGE - edge),
            None => 1.0e3,
        }
    }

    /// How far `p` is from the water (negative: in it).
    pub fn water(&self, p: DVec2) -> f64 {
        self.dry(p, self.spot(p).edge)
    }

    /// What stands above the land at `p`: the kerb, the median, the kicker.
    fn raised(&self, p: DVec2, s: &Spot) -> f64 {
        let mut h = KERB * smoothstep(0.0, 1.0, self.kerb_from(p, s) / FACE);
        if let Some(k) = &self.kicker
            && let d = p - k.centre
            && d.x.abs() < k.half_width
            && d.y.abs() < k.length * 0.5 + 1.0
        {
            // Up over its length towards -z, down again over the last metre.
            let t = k.length * 0.5 - d.y;
            let ramp = if t <= k.length {
                t / k.length
            } else {
                1.0 - (t - k.length)
            };
            let side = ((k.half_width - d.x.abs()) / 0.5).min(1.0);
            h = h.max(k.height * ramp.clamp(0.0, 1.0) * side);
        }
        h
    }

    /// The land under the roads and kerbs: level along the river.
    pub fn land(&self, x: f64, z: f64) -> f64 {
        let flat = self.river.map_or(1.0, |r| {
            smoothstep(0.0, 1.0, r.outside(DVec2::new(x, z)) / 240.0)
        });
        let rise = self
            .wild
            .map_or(0.0, |w| w.rise(self.origin, DVec2::new(x, z)));
        self.relief * flat * land(&self.hills, self.origin, x, z) + rise
    }

    /// The ground's height (under any deck): the water's where
    /// there is water, a step out from the quay.
    pub fn height(&self, x: f64, z: f64) -> f64 {
        let p = DVec2::new(x, z);
        if let Some(m) = &self.mountain {
            return m.ground(self, p);
        }
        let s = self.spot(p);
        let sunk = match &self.river {
            Some(r) if r.outside(p) < -SHELF => {
                WATER_DROP * smoothstep(0.0, 1.0, (-self.dry(p, s.edge) - SHELF) / 0.5)
            }
            _ => 0.0,
        };
        self.land(x, z) + self.raised(p, &s) - sunk
    }

    /// Each piece of deck `p` is beside (within its ends): how far outside
    /// its strip, where across its line, which piece, and its height above
    /// the land there.
    fn decks_by(&self, p: DVec2) -> impl Iterator<Item = (f64, f64, usize, f64)> + '_ {
        cell_of(p)
            .and_then(|c| self.deck_cells.get(c))
            .into_iter()
            .flatten()
            .filter_map(move |&i| {
                let span = self.decks.get(usize::from(i))?;
                let (along, across) = span.line.locate(p);
                let [a0, a1] = span.along;
                let [c0, c1] = span.edges(along);
                let side = (c0 - across).max(across - c1);
                (a0 - 0.5..=a1 + 0.5)
                    .contains(&along)
                    .then(|| (side, across, usize::from(i), span.lift(along)))
            })
    }

    /// Where `p` is on the decks at about `lift` above the land (one deck
    /// passes over another where the route across meets the ring; pieces
    /// at one level run on into one another). A deck's edges are its
    /// sides: a piece's end is not one.
    pub fn on_level(&self, p: DVec2, lift: Option<f64>) -> Option<OnDeck> {
        let at = |h: f64| lift.is_none_or(|l| (h - l).abs() < 1.0);
        let (edge, across, span, own) = self
            .decks_by(p)
            .filter(|c| at(c.3))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        // Another piece is a different road there (a fork) when `p` is
        // somewhere else across it; the same place across is the same road
        // running on.
        let other = self
            .decks_by(p)
            .filter(|c| (c.3 - own).abs() < 1.0 && c.2 != span && (c.1 - across).abs() > 0.3)
            .map(|c| c.0)
            .fold(1.0e3, f64::min);
        Some(OnDeck {
            edge,
            span,
            other,
            lift: own,
        })
    }

    /// The decks' heights at `p`, one for each level a deck is at there
    /// (with a lip along its open edges).
    fn deck_heights(&self, p: DVec2) -> impl Iterator<Item = f64> + '_ {
        self.decks_by(p)
            .filter(|c| c.0 <= FACE)
            .filter_map(move |c| {
                let d = self.on_level(p, Some(c.3))?;
                // (None where it has come down to the street.)
                let lip = if d.lift < FLUSH {
                    0.0
                } else {
                    KERB * smoothstep(0.0, 1.0, d.edge / FACE)
                };
                Some(self.land(p.x, p.y) + d.lift + lip)
            })
    }

    /// How far `p` is from the nearest deck on the map (0 or less under one).
    pub fn clear_of_structures(&self, p: DVec2) -> f64 {
        let mut clear = 1.0e3_f64;
        for c in cells_near(p, 8.0) {
            for &i in self.deck_cells.get(c).into_iter().flatten() {
                if let Some(s) = self.decks.get(usize::from(i)) {
                    clear = clear.min(s.outside(p).0);
                }
            }
        }
        clear
    }

    /// Every surface at (x, z): the ground, and the decks there (or on the
    /// mountain, its road, over the ground or in a tunnel under it).
    pub fn layers(&self, x: f64, z: f64) -> (f64, impl Iterator<Item = f64> + '_) {
        let p = DVec2::new(x, z);
        let (ground, road) = match &self.mountain {
            Some(m) => m.layers(self, p),
            None => (self.height(x, z), None),
        };
        let decks = (self.mountain.is_none() && !self.decks.is_empty())
            .then(|| self.deck_heights(p))
            .into_iter()
            .flatten();
        (ground, road.into_iter().chain(decks))
    }

    /// The highest surface at (x, z) that is no higher than `ceiling`: the
    /// road under something that high. (Below everything: the lowest.)
    pub fn surface(&self, x: f64, z: f64, ceiling: f64) -> f64 {
        let (ground, others) = self.layers(x, z);
        under(ground, others, ceiling)
    }

    /// Where the drive begins on the start's tile, and the heading: on a
    /// straight street that runs towards the mountains
    /// (`map::mountain_row`) on to the ring road at that edge, in its lane
    /// that way. Of the places along such streets every 20 m (inside the
    /// ring road, out of junctions, from under nothing), the one furthest
    /// from the mountains (the most city ahead to drive across) from which
    /// the range stands clear over `START_OPEN` degrees of the windscreen,
    /// or else the one it stands clear over most of. (A canyon of towers,
    /// or a deck beside the street, leaves only a sliver.)
    fn begin(&self, world: u32) -> (DVec2, f64) {
        let row = map::mountain_row(world);
        let ahead = f64::from(row);
        let hills: Vec<(DVec2, City)> = (-1..=1)
            .map(|i| {
                let key = Key::new(i, row);
                (key.origin(), City::land_of(world, key))
            })
            .collect();
        let mut places: Vec<(DVec2, f64)> = Vec::new();
        for r in self.roads.iter().filter(|r| !r.alley) {
            let Line::Straight { a, b } = r.line else {
                continue;
            };
            let t = (b - a).normalize_or(DVec2::X);
            let (end, way) = if t.y * ahead > 0.0 { (b, t) } else { (a, -t) };
            if t.x.abs() > 0.01 || end.y * ahead < RING - 1.0 || a.x.abs() > RING - 30.0 {
                continue;
            }
            let len = r.line.length();
            let lane = r.median + LANE * 0.5;
            let heading = way.x.atan2(-way.y);
            let n = (len / 20.0) as i32;
            for k in 0..=n {
                let along = f64::from(k) * 20.0;
                let p = if way == t {
                    r.line.point(along, lane)
                } else {
                    r.line.point(len - along, -lane)
                };
                let overhead = self
                    .decks
                    .iter()
                    .chain(&self.footbridges)
                    .chain(&self.tracks)
                    .chain(&self.stations)
                    .map(|s| s.outside(p).0)
                    .fold(1.0e3, f64::min);
                if p.y.abs() < RING - 60.0 && overhead > 2.0 && self.spot(p).other > 2.0 {
                    places.push((p, heading));
                }
            }
        }
        places.sort_by(|a, b| (a.0.y * ahead).total_cmp(&(b.0.y * ahead)));
        // The mountains' highest point along a level line of sight, as an
        // angle above `eye`, and how far off.
        let ridge = |eye: DVec3, way: DVec2| {
            let (mut best, mut at) = (-std::f64::consts::FRAC_PI_2, 0.0);
            let mut r = 16.0;
            while r < 8000.0 {
                let q = self.origin + DVec2::new(eye.x, eye.z) + way * r;
                let key = Key::of(q);
                if let Some((o, land)) = hills.iter().find(|(o, _)| Key::of(*o) == key) {
                    let l = q - *o;
                    let up = (land.land(l.x, l.y) - eye.y).atan2(r);
                    if up > best {
                        (best, at) = (up, r);
                    }
                }
                r += 16.0;
            }
            (best, at)
        };
        // Over how many degrees of the windscreen (every second degree, 35
        // either side of straight on) the range stands clear; it stops
        // counting once `START_OPEN` is out of reach.
        let open = |(p, heading): (DVec2, f64)| {
            let eye = DVec3::new(p.x, self.height(p.x, p.y) + 1.2, p.y);
            let (mut clear, mut shut) = (0, 0);
            for k in (-35..=35).step_by(2) {
                if 72 - shut < START_OPEN {
                    break;
                }
                let b = heading + f64::from(k).to_radians();
                let way = DVec2::new(b.sin(), -b.cos());
                let (top, at) = ridge(eye, way);
                if top <= START_TOP && self.skyline(eye, way, at) + 1.0_f64.to_radians() <= top {
                    clear += 2;
                } else {
                    shut += 2;
                }
            }
            clear
        };
        let mut best: Option<((DVec2, f64), i32)> = None;
        for p in places {
            let w = open(p);
            if best.is_none_or(|b| w > b.1) {
                best = Some((p, w));
            }
            if w >= START_OPEN {
                break;
            }
        }
        best.map_or((DVec2::ZERO, 0.0), |b| b.0)
    }

    /// How high in the sky what stands in this tile rises, seen from
    /// `eye` (in the tile's terms) along the level line of sight `way` (a
    /// unit vector), as far as `reach` off: the highest angle above level,
    /// in radians, of anything the line of sight passes over or through —
    /// a building, a post, a lamp, the ground and the decks, the rails and
    /// sound walls along them, a footbridge, the railway's viaduct and its
    /// station, a toll gate's canopy, a portal's beam (-90 degrees when
    /// nothing does). Overhead wires and a bridge's cables, lines in the
    /// air, are not counted.
    pub fn skyline(&self, eye: DVec3, way: DVec2, reach: f64) -> f64 {
        let from = DVec2::new(eye.x, eye.z);
        let mut best = -std::f64::consts::FRAC_PI_2;
        let mut see = |h: f64, r: f64| {
            if r >= 0.0 && r < reach {
                best = best.max((h - eye.y).atan2(r.max(0.5)));
            }
        };
        // Where the line of sight first meets a box round `c`, `half` to
        // either side of it along `u` (a unit vector) and of its right angle.
        let enter = |c: DVec2, u: DVec2, half: DVec2| -> Option<f64> {
            let v = u.perp();
            let d = c - from;
            let (mut near, mut far) = (0.0_f64, f64::MAX);
            for (c, w, h) in [
                (d.dot(u), way.dot(u), half.x),
                (d.dot(v), way.dot(v), half.y),
            ] {
                if w.abs() < 1.0e-9 {
                    if c.abs() > h {
                        return None;
                    }
                } else {
                    let (a, b) = ((c - h) / w, (c + h) / w);
                    near = near.max(a.min(b));
                    far = far.min(a.max(b));
                }
            }
            (near <= far).then_some(near)
        };
        // Where the line of sight crosses the line from `a` to `b`, and how
        // far from `a` to `b` (0 to 1).
        let cross = |a: DVec2, b: DVec2| -> Option<(f64, f64)> {
            let (a, ab) = (a - from, b - a);
            let den = way.perp_dot(ab);
            if den.abs() < 1.0e-9 {
                return None;
            }
            let (r, f) = (a.perp_dot(ab) / den, a.perp_dot(way) / den);
            (r > 0.0 && (0.0..=1.0).contains(&f)).then_some((r, f))
        };
        let flat = |p: DVec3| DVec2::new(p.x, p.z);
        for m in &self.masses {
            if let Some(r) = enter(m.centre, DVec2::X, m.reach()) {
                see(m.top, r);
            }
        }
        for p in &self.piers {
            if let Some(r) = enter(p.at, DVec2::X, DVec2::splat(p.half)) {
                see(p.top, r);
            }
        }
        for l in &self.lamps {
            if let Some(r) = enter(flat(l.foot), DVec2::X, DVec2::splat(0.15)) {
                see(l.head.y, r);
            }
            if let Some(r) = enter(flat(l.head), DVec2::X, DVec2::splat(0.4)) {
                see(l.head.y + 0.2, r);
            }
        }
        for rail in &self.rails {
            if let Some((r, f)) = cross(flat(rail.a), flat(rail.b)) {
                see(rail.a.y + (rail.b.y - rail.a.y) * f + rail.top, r);
            }
        }
        for [a, b] in &self.portals {
            if let Some((r, _)) = cross(flat(*a), flat(*b)) {
                see(a.y.max(b.y), r);
            }
        }
        for t in &self.tolls {
            let u = t.way.normalize_or(DVec2::X);
            let half = DVec2::new(t.half, (t.outer - t.inner).length() * 0.5);
            if let Some(r) = enter((t.inner + t.outer) * 0.5, u, half) {
                see(t.under + TOLL_THICK, r);
            }
        }
        // The ground, the decks, the footbridges, the viaduct and the
        // station, where the line of sight passes over them in the tile.
        let mut r = 1.0;
        while r < reach {
            let p = from + way * r;
            if p.x.abs().max(p.y.abs()) <= EXTENT {
                see(self.surface(p.x, p.y, 1.0e4), r);
                let land = self.land(p.x, p.y);
                for b in &self.footbridges {
                    if b.outside(p).0 <= 0.0 {
                        see(self.height(p.x, p.y) + FOOTBRIDGE + 1.35, r);
                    }
                }
                for t in &self.tracks {
                    if t.outside(p).0 <= 0.0 {
                        see(land + EL + 0.16, r);
                    }
                }
                for st in &self.stations {
                    if st.outside(p).0 <= 0.0 {
                        see(land + EL + 5.2, r);
                    }
                }
            }
            r += if r < 200.0 {
                1.0
            } else if r < 600.0 {
                4.0
            } else {
                8.0
            };
        }
        best
    }

    /// The light the lamps throw on a surface at `p` facing `normal`.
    pub fn lamp_light(&self, p: DVec3, normal: DVec3) -> Vec3 {
        let mut sum = Vec3::ZERO;
        let Some(list) = cell_of(DVec2::new(p.x, p.z)).and_then(|c| self.lamp_cells.get(c)) else {
            return sum;
        };
        for &i in list {
            let Some(l) = self.lamps.get(i as usize) else {
                continue;
            };
            let d = l.head - p;
            let dist = d.length();
            let flat = DVec2::new(d.x, d.z).length();
            // Its own road's lamps only: not one a deck above, nor one below.
            if flat >= LAMP_REACH || !(3.0..LAMP_HEIGHT + 4.0).contains(&d.y) {
                continue;
            }
            // A point light under a shade, faded to nothing at its reach.
            let facing = (d.dot(normal) / dist).max(0.0);
            let fade = 1.0 - (flat / LAMP_REACH) * (flat / LAMP_REACH);
            let k = facing * fade * fade * (LAMP_HEIGHT * LAMP_HEIGHT) / (dist * dist);
            sum += l.colour * k as f32;
        }
        sum
    }

}

/// Whether a street `half` wide from centre to kerb passes clear of every one of `down`.
fn street_clear(street: &Street, half: f64, down: &[Span]) -> bool {
    down.iter().all(|r| {
        let (lo, hi) = r.bounds(half + 18.0);
        let (across, along) = if street.along_x {
            ((lo.y, hi.y), (lo.x, hi.x))
        } else {
            ((lo.x, hi.x), (lo.y, hi.y))
        };
        street.at < across.0 || street.at > across.1 || street.to < along.0 || street.from > along.1
    })
}

/// Whether two streets run the same way, side by side, within `within` of each other.
fn crowds(a: &Street, b: &Street, within: f64) -> bool {
    a.along_x == b.along_x && (a.at - b.at).abs() < within && a.from < b.to && b.from < a.to
}

/// Of the surfaces at a point (`ground` and `others`), the one under
/// something `ceiling` high: the highest no higher than it, or under them
/// all the lowest.
pub fn under(ground: f64, others: impl IntoIterator<Item = f64>, ceiling: f64) -> f64 {
    let (mut best, mut lowest) = ((ground <= ceiling).then_some(ground), ground);
    for h in others {
        lowest = lowest.min(h);
        if h <= ceiling {
            best = Some(best.map_or(h, |b| b.max(h)));
        }
    }
    best.unwrap_or(lowest)
}

