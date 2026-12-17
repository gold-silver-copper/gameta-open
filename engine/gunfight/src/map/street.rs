//! One bounded residential street (docs/world-design.md's first playable
//! piece): six homes, a corner business and a creek, laid on the same
//! `Plot` tools and themes the short game's sites use.
//!
//! Coordinates are the map's own: metres, the field's middle at (0, 0), x
//! east, y north, floors at z = 0. The street runs west to east along
//! y = 0 (6 m of road, a pavement either side); homes 0, 1, 2 stand north
//! of it from the west and 3, 4, 5 south of it, each on a 20 m by 20 m lot
//! with its front to the road. A cut between the northern homes runs to the
//! creek; a service lane and public court displace a whole lot in the south.
//! The shop (place 6) stands at the fixed north-east junction. The creek runs along the
//! north edge behind the gardens; the road ends are barricaded and an
//! earth bank closes the field, 92 m by 60 m.
//!
//! Each parcel rolls from its own address (seed, place, try), so a retry
//! of one lot never moves its neighbours, and what `household` says of a
//! place is drawn from the same traits the lot is built by.
//!
//! `district` joins up to four such streets, all resident at once, into
//! one field centred on (0, 0): two or three in a row west to east, their
//! streets one continuous road, or four as two rows, the southern row's
//! cross streets bridging its creek to meet the northern row's. District
//! `d` stands at `origin(count, d)`; only the outer ends are barricaded
//! and only the whole field is banked.

use glam::{Vec2, Vec3};

use super::{
    dice::{Rng, Roll},
    layout::{self, Bounds, Laid, Prop, Site},
    plot::{self, Fill, Gaps, Plot, Side, on},
    sites,
    theme::{Generator, Theme, material},
};
use crate::content::{
    Content, Fixtures,
    plan::{Build, DoorStyle, Wall, WindowStyle},
};

/// How many homes the street has, and the place after them: the shop.
pub const HOMES: usize = 6;
const SHOP: usize = HOMES;

/// The field's half size (m).
const HALF: Vec2 = Vec2::new(46.0, 30.0);
/// From the street's middle line: the road's edge, the lots' front and back.
const ROAD_M: f32 = 3.0;
const FRONT_M: f32 = 4.5;
const BACK_M: f32 = 24.5;
/// A lot's frontage, and where the first lot starts.
const LOT_M: f32 = 20.0;
const FIRST_X: f32 = -38.0;
/// The cross street at the shop and the bridge, west edge to east edge.
const CROSS_X: (f32, f32) = (22.0, 28.0);
/// The shop's lot east of it, and how deep it runs from the street.
const SHOP_X: (f32, f32) = (28.0, 44.0);
const SHOP_BACK_M: f32 = 20.0;
/// The creek's near bank, the water's edges (y, m).
const CREEK_Y: (f32, f32, f32) = (25.4, 26.2, 28.8);
/// How often a parcel, and the whole street, is tried.
const PARCEL_TRIES: u64 = 10;
const STREET_TRIES: u64 = 4;
/// The most districts joined into one field.
const DISTRICTS: u32 = 4;
/// One destination per street, drawn without replacement from the map seed.
/// Shuffle the whole deck even for a single street: changing the extent
/// must not change the identity of an existing district.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    Grocer,
    Clinic,
    Depot,
    Exchange,
}

impl Corner {
    const ALL: [Self; 4] = [Self::Grocer, Self::Clinic, Self::Depot, Self::Exchange];

    pub(super) fn from_address(address: &str) -> Option<Self> {
        let (label, street) = address.split_once(", ")?;
        if street.is_empty() {
            return None;
        }
        Self::ALL.into_iter().find(|c| c.address().0 == label)
    }

    pub(super) fn draw(seed: u32, district: usize) -> Self {
        let mut deck = Self::ALL;
        Rng::new(mix(seed, 0, 14)).shuffle(&mut deck);
        deck.get(district).copied().unwrap_or(Self::Grocer)
    }

    fn theme(self) -> &'static str {
        match self {
            Self::Grocer => "market",
            Self::Clinic | Self::Exchange => "office",
            Self::Depot => "warehouse",
        }
    }

    fn address(self) -> (&'static str, &'static str) {
        match self {
            Self::Grocer => (
                "Grocer",
                "Food and water. Shelves out front, stock room behind.",
            ),
            Self::Clinic => (
                "Clinic",
                "First aid. Two consulting rooms behind reception.",
            ),
            Self::Depot => (
                "Depot",
                "Packs and batteries. Loading hall with a side office.",
            ),
            Self::Exchange => (
                "Exchange",
                "Phones and batteries. Cubicles in front, meeting room behind.",
            ),
        }
    }
}

/// Two independent breaks in the rows. Move entire parcels, never their
/// contents: the empty fourth southern parcel and a strip of the western
/// verge become public right of way. Numbering still runs west to east.
#[derive(Clone, Copy)]
struct Lanes {
    cut_after: usize,
    court_slot: usize,
}

impl Lanes {
    fn new(seed: u32) -> Self {
        Self {
            cut_after: 1 + (mix(seed, 0, 15) % 2) as usize,
            court_slot: (mix(seed, 0, 16) % 4) as usize,
        }
    }

    fn west(self, house: usize) -> f32 {
        let column = house % 3;
        let shift = if house < self.cut_after {
            -4.0
        } else if house >= 3 && column >= self.court_slot {
            LOT_M
        } else {
            0.0
        };
        FIRST_X + column as f32 * LOT_M + shift
    }

    fn cut(self) -> (f32, f32) {
        let east = self.west(self.cut_after);
        (east - 4.0, east)
    }

    fn lane(self) -> (f32, f32) {
        let west = FIRST_X + self.court_slot as f32 * LOT_M;
        (west, west + 6.0)
    }

    fn court(self) -> Bounds {
        let lane = self.lane();
        band((lane.1, lane.0 + LOT_M), FRONT_M, BACK_M, -1.0)
    }

    fn directions(self, corner: Corner) -> String {
        let where_at = match self.court_slot {
            0 => "west of No. 2",
            1 => "between Nos. 2 and 4",
            2 => "between Nos. 4 and 6",
            _ => "east of No. 6",
        };
        let scene = match corner {
            Corner::Grocer => "Ration arcade: six stalls, crates still waiting.",
            Corner::Clinic => "Overflow ward: beds both sides of the walk-through hall.",
            Corner::Depot => "Dispatch yard: two ways round the stranded freight.",
            Corner::Exchange => "Missing persons desk: files left in the rain.",
        };
        format!("South lane {where_at}. {scene}")
    }
}

/// A street's character: what its road and its pavements are made of.
/// The first is district zero's.
type Road = (&'static str, &'static str);
const ROADS: [Road; 3] = [
    ("asphalt", "concrete"),
    ("gravel", "concrete"),
    ("asphalt", "gravel"),
];

/// Which sides of a street's field join another district's: no barrier
/// stands across a road that runs on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Open {
    west: bool,
    east: bool,
    north: bool,
    south: bool,
}

/// One street as laid about its own middle, not yet banked: the map, the
/// supply places in its sites' order and everything a body cannot cross.
struct Block {
    laid: Laid,
    supplies: Vec<Vec2>,
    solid: Vec<Bounds>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clad {
    Brick,
    Timber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Fence,
    Hedge,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Yard {
    Garden,
    Wild,
    Workshop,
    Bare,
}

/// How the people of a place left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Left {
    Packed,
    Boarded,
    Forced,
    Tidy,
}

/// What a place is, by its seed and number alone: what it is built as and
/// what `household` tells of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Traits {
    garage: bool,
    clad: Clad,
    edge: Edge,
    yard: Yard,
    left: Left,
}

/// A decision's own draw: the seed, the place and which decision it is.
fn mix(seed: u32, index: usize, salt: u64) -> u64 {
    let mut z = u64::from(seed)
        ^ ((index as u64).wrapping_add(1) << 32)
        ^ salt.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// One of `list` by `h`; `or` if it is empty.
fn nth<T: Copy>(list: &[T], h: u64, or: T) -> T {
    let n = list.len().max(1) as u64;
    list.get((h % n) as usize).copied().unwrap_or(or)
}

fn traits(seed: u32, index: usize) -> Traits {
    let h = |salt: u64| mix(seed, index, salt);
    // Two of the six are cottages without a garage, wherever the seed
    // turns the row: no street is all one plan.
    let turn = (mix(seed, 0, 7) % 3) as usize;
    let left = if index == SHOP {
        nth(&[Left::Boarded, Left::Forced, Left::Tidy], h(5), Left::Tidy)
    } else {
        let all = [Left::Packed, Left::Boarded, Left::Forced, Left::Tidy];
        nth(&all, h(5), Left::Tidy)
    };
    Traits {
        garage: index < HOMES && !(index + turn).is_multiple_of(3),
        clad: nth(&[Clad::Brick, Clad::Brick, Clad::Timber], h(1), Clad::Brick),
        edge: nth(&[Edge::Fence, Edge::Hedge, Edge::Open], h(2), Edge::Fence),
        yard: nth(
            &[Yard::Garden, Yard::Wild, Yard::Workshop, Yard::Bare],
            h(3),
            Yard::Garden,
        ),
        left,
    }
}

const STREETS: [&str; 6] = [
    "Tanner Row",
    "Millrace Lane",
    "Weir Street",
    "Alder Close",
    "Fuller's Walk",
    "Sluice Road",
];
const NAMES: [&str; 12] = [
    "Okafor", "Brandt", "Hale", "Marsh", "Pryce", "Novak", "Dunne", "Calloway", "Whitlock", "Sato",
    "Greer", "Abbott",
];
const GARDENERS: [&str; 3] = [
    "A retired schoolteacher",
    "A widowed bus driver",
    "Two sisters in their seventies",
];
const ABSENT: [&str; 3] = [
    "A long-haul driver, seldom home,",
    "An old man who no longer went out",
    "A family that was always about to sell",
];
const MAKERS: [&str; 3] = ["A joiner", "A motor mechanic", "A market trader"];
const NEWCOMERS: [&str; 3] = [
    "A young couple",
    "A night-shift nurse",
    "A lodger from the mill",
];

fn family(seed: u32, index: usize) -> &'static str {
    let start = mix(seed, 0, 12) % NAMES.len() as u64;
    nth(&NAMES, start + index as u64 * 5, "Hale")
}

pub(crate) struct Background {
    pub family: &'static str,
    pub role: &'static str,
    pub shirt: &'static str,
    pub leaving: bool,
}

/// Resolve the same parcel address and draws as the house, without parsing
/// localized UI sentences or deriving a person's identity from current position.
pub(crate) fn background(seed: u32, lot: usize) -> Option<Background> {
    let district = lot / 7;
    if district >= DISTRICTS as usize {
        return None;
    }
    let local = *district_seeds(seed, district + 1).get(district)?;
    let i = lot % 7;
    let t = traits(local, i);
    let choice = mix(local, i, 4) % 3;
    let (role, shirt) = if i == SHOP {
        ("shopkeeper", "polo_white")
    } else {
        match (t.yard, choice) {
            (Yard::Garden, 0) => ("schoolteacher", "dress_shirt"),
            (Yard::Garden, 1) => ("bus driver", "polo_navy"),
            (Yard::Garden, _) => ("gardener", "flannel_red"),
            (Yard::Wild, 0) => ("long-haul driver", "denim_jacket"),
            (Yard::Wild, _) => ("longtime local", "denim_jacket"),
            (Yard::Workshop, 0) => ("joiner", "flannel_green"),
            (Yard::Workshop, 1) => ("motor mechanic", "tshirt_black"),
            (Yard::Workshop, _) => ("market trader", "flannel_red"),
            (Yard::Bare, 0) => ("new arrival", "grey_hoodie"),
            (Yard::Bare, 1) => ("night-shift nurse", "polo_white"),
            (Yard::Bare, _) => ("lodger from the mill", "thermal_top"),
        }
    };
    Some(Background {
        family: family(local, i),
        role,
        shirt,
        leaving: t.left == Left::Packed && i != SHOP,
    })
}

/// Who lived at place `index` of seed `seed`'s street (homes 0 to 5, the
/// shop 6), in a line of ASCII: the address, what the building is, whose
/// it was and what they left, all of it standing on the map `lay` makes.
pub fn household(seed: u32, index: usize) -> String {
    address(seed, index, Corner::draw(seed, 0))
}

fn address(seed: u32, index: usize, corner: Corner) -> String {
    let street = street_name(seed);
    if index > SHOP {
        return format!("{street}: past the last house, only the creek and the bank.");
    }
    let t = traits(seed, index);
    // Seven of twelve names, five apart: no two places share one.
    let name = family(seed, index);
    let clad = match t.clad {
        Clad::Brick => "brick",
        Clad::Timber => "timber-clad",
    };
    if index == SHOP {
        let left = match t.left {
            Left::Boarded => "They boarded the windows and never reopened.",
            Left::Forced => "It has been broken into since: doors smashed, panes out.",
            Left::Packed | Left::Tidy => "It was locked up as on any evening, sills clear.",
        };
        let (business, description) = corner.address();
        return format!(
            "{business}, {street}: {name} family. {description} Back door to the creek. {left} {}",
            Lanes::new(seed).directions(corner)
        );
    }
    // Odd numbers north of the road, even south, both from the west.
    let number = if index < 3 {
        index * 2 + 1
    } else {
        (index - 3) * 2 + 2
    };
    let plan = if t.garage {
        "bungalow with a side garage"
    } else {
        "two-bedroom cottage"
    };
    let edge = match t.edge {
        Edge::Fence => "behind a board fence",
        Edge::Hedge => "behind a hedge",
        Edge::Open => "on an open lot",
    };
    let who = mix(seed, index, 4);
    let life = match t.yard {
        Yard::Garden => format!(
            "{} kept the few trees in the yard.",
            nth(&GARDENERS, who, "Someone")
        ),
        Yard::Wild => format!(
            "{} let the yard go to trees long before anyone left.",
            nth(&ABSENT, who, "Someone")
        ),
        Yard::Workshop => format!(
            "{} worked from the back yard; pallet, crate and barrel are still out there.",
            nth(&MAKERS, who, "Someone")
        ),
        Yard::Bare => format!(
            "{} had only just moved in; the front is bare gravel, never planted.",
            nth(&NEWCOMERS, who, "Someone")
        ),
    };
    let left = match (t.left, t.garage) {
        (Left::Packed, true) => "They left mid-loading: the car stands half out of the drive.",
        (Left::Packed, false) => "They left mid-loading: car at the kerb, a crate by the gate.",
        (Left::Boarded, _) => "They boarded every window before they went.",
        (Left::Forced, _) => "Someone has been through since: doors broken in, panes out.",
        (Left::Tidy, _) => "They left it shut and tidy, sills clear, as if for a weekend.",
    };
    format!("{number} {street}, the {name} house: {clad} {plan} {edge}. {life} {left}")
}

/// The name of seed `seed`'s street.
fn street_name(seed: u32) -> &'static str {
    nth(&STREETS, mix(seed, 0, 11), "the street")
}

/// What the parcels are laid with.
struct Env<'a> {
    fixtures: &'a Fixtures,
    home: &'a Theme,
    corner: Corner,
    business: &'a Theme,
    fence: Build,
    hedge: Option<Build>,
}

/// A parcel as laid: its site, what stands on it, where supplies may lie,
/// its drive, and a car left at its kerb.
struct Parcel {
    site: Site,
    solid: Vec<Bounds>,
    out: Laid,
    supplies: Vec<Vec2>,
    drive: Option<Bounds>,
    kerb: Option<Vec2>,
}

/// The street of `seed`: the map as laid (its sites the six homes in
/// `household`'s order, then the shop) and the places on the buildings'
/// floors (z = 0) a body can walk to from the start, where supplies may be
/// put. No one is placed and no objective set.
#[cfg(test)]
pub(super) fn lay(content: &Content, seed: u32) -> Result<(Laid, Vec<Vec3>), String> {
    let env = env(content, Corner::draw(seed, 0))?;
    let road = nth(&ROADS, 0, ("asphalt", "concrete"));
    let mut block = (0..STREET_TRIES)
        .find_map(|round| assemble(&env, seed, round, Open::default(), road))
        .ok_or_else(|| format!("street {seed}: no layout with every building reached"))?;
    layout::berm(&mut block.laid, env.fixtures, HALF);
    let supplies = block.supplies.into_iter().map(|p| p.extend(0.0));
    Ok((block.laid, supplies.collect()))
}

/// What every street of `content` is laid with.
fn env(content: &Content, corner: Corner) -> Result<Env<'_>, String> {
    let plan = &content.plan.map;
    let theme = |name: &str| {
        plan.themes
            .get(name)
            .ok_or_else(|| format!("street: no {name} theme"))
    };
    let home = theme("home")?;
    let Generator::Home(numbers) = &home.layout else {
        return Err("street: the home theme is not laid as homes".into());
    };
    let hedge = plan.themes.values().find_map(|t| match &t.layout {
        Generator::Open(open) => Some(open.hedge.clone()),
        _ => None,
    });
    Ok(Env {
        fixtures: &content.fixtures,
        home,
        corner,
        business: theme(corner.theme())?,
        fence: numbers.fence.clone(),
        hedge,
    })
}

/// How many districts stand in a row and how many rows there are.
fn grid(count: usize) -> (usize, usize) {
    if count == 4 {
        (2, 2)
    } else {
        (count.max(1), 1)
    }
}

/// Where district `d` of `count` has its middle in the joined field: the
/// rows run west to east, the first row the northernmost.
pub(super) fn origin(count: usize, d: usize) -> Vec2 {
    let (cols, rows) = grid(count);
    let (col, row) = (d % cols, d / cols);
    Vec2::new(
        (2 * col + 1) as f32 - cols as f32,
        rows as f32 - (2 * row + 1) as f32,
    ) * HALF
}

/// The seed of each of `count` districts: the first the town's own, each
/// later one drawn from the town's seed and its number so that its street
/// is named unlike those before it. It does not change with `count`.
fn district_seeds(seed: u32, count: usize) -> Vec<u32> {
    let mut seeds = vec![seed];
    for d in 1..count {
        let drawn = |k: u64| mix(seed, d, 21 + k) as u32;
        let next = (0..8)
            .map(drawn)
            .find(|s| seeds.iter().all(|o| street_name(*o) != street_name(*s)))
            .unwrap_or_else(|| drawn(0));
        seeds.push(next);
    }
    seeds
}

/// Several streets joined, and everything a body cannot cross on them.
struct Town {
    laid: Laid,
    supplies: Vec<Vec3>,
    names: Vec<String>,
    solid: Vec<Bounds>,
}

/// `count` (1 to 4) districts of `seed` as one field centred on (0, 0),
/// district zero the street `lay` makes: the map (its sites district by
/// district, each the six homes then the shop; the start district zero's),
/// the supply places in the same order, three to a site, and `household`'s
/// line for each site. Roads run on across the joins; barriers and the
/// bank stand only on the outer edge.
pub(super) fn district(
    content: &Content,
    seed: u32,
    count: u32,
) -> Result<(Laid, Vec<Vec3>, Vec<String>), String> {
    let town = join(content, seed, count)?;
    Ok((town.laid, town.supplies, town.names))
}

fn join(content: &Content, seed: u32, count: u32) -> Result<Town, String> {
    if !(1..=DISTRICTS).contains(&count) {
        return Err(format!(
            "street {seed}: {count} districts, not 1 to {DISTRICTS}"
        ));
    }
    let count = count as usize;
    let (cols, rows) = grid(count);
    let half = Vec2::new(cols as f32, rows as f32) * HALF;
    let mut town = Town {
        laid: Laid {
            half,
            ..Laid::default()
        },
        supplies: Vec::new(),
        names: Vec::new(),
        solid: Vec::new(),
    };
    let turn = mix(seed, 0, 13) % 3;
    for (d, own) in district_seeds(seed, count).into_iter().enumerate() {
        let corner = Corner::draw(seed, d);
        let env = env(content, corner)?;
        let (col, row) = (d % cols, d / cols);
        let open = Open {
            west: col > 0,
            east: col + 1 < cols,
            north: row > 0,
            south: row + 1 < rows,
        };
        let pick = if d == 0 { 0 } else { turn + d as u64 };
        let road = nth(&ROADS, pick, ("asphalt", "concrete"));
        let block = (0..STREET_TRIES)
            .find_map(|round| assemble(&env, own, round, open, road))
            .ok_or_else(|| format!("street {seed}: district {d} has no layout reached"))?;
        let by = origin(count, d);
        if d == 0 {
            town.laid.start = block.laid.start + by;
        }
        append(&mut town, block, by);
        town.names
            .extend((0..=SHOP).map(|i| address(own, i, corner)));
    }
    // One walk over the whole field: every gate, door and supply place of
    // every district from the start, so across every join.
    let mut ways: Vec<Vec2> = town.supplies.iter().map(|p| p.truncate()).collect();
    let entries = town.laid.sites.iter().flat_map(|s| s.entries.iter());
    ways.extend(entries.copied());
    if !plot::all_reached(&town.solid, half, town.laid.start, &ways) {
        return Err(format!("street {seed}: the districts do not join"));
    }
    layout::berm(&mut town.laid, &content.fixtures, half);
    Ok(town)
}

/// `block` put into `town`, every coordinate of it moved by `by`.
fn append(town: &mut Town, block: Block, by: Vec2) {
    let moved = |b: Bounds| Bounds {
        min: b.min + by,
        max: b.max + by,
    };
    let Block {
        laid,
        supplies,
        solid,
    } = block;
    town.laid
        .pieces
        .extend(laid.pieces.into_iter().map(|mut p| {
            p.bounds = moved(p.bounds);
            p
        }));
    town.laid.props.extend(laid.props.into_iter().map(|mut p| {
        p.at += by;
        p
    }));
    let zones = laid.zones.into_iter();
    town.laid.zones.extend(zones.map(|(b, g)| (moved(b), g)));
    town.laid
        .doorways
        .extend(laid.doorways.into_iter().map(|mut d| {
            d.at += by;
            d
        }));
    town.laid.sites.extend(laid.sites.into_iter().map(|mut s| {
        s.bounds = moved(s.bounds);
        s.entry += by;
        s.entries.iter_mut().for_each(|e| *e += by);
        for spot in &mut s.spots {
            spot.at += by;
            spot.looks += by;
        }
        for (a, b) in &mut s.beats {
            *a += by;
            *b += by;
        }
        s
    }));
    let supplies = supplies.into_iter();
    town.supplies.extend(supplies.map(|p| (p + by).extend(0.0)));
    town.solid.extend(solid.into_iter().map(moved));
}

/// A box from `near` to `far` of the street's middle line, on its north
/// (`sy` 1) or south (-1), over `x`.
fn band(x: (f32, f32), near: f32, far: f32, sy: f32) -> Bounds {
    let (a, b) = (sy * near, sy * far);
    Bounds {
        min: Vec2::new(x.0, a.min(b)),
        max: Vec2::new(x.1, a.max(b)),
    }
}

/// The theme a place is built of: the base's, its walls, doors and
/// windows as the place's traits say.
fn themed(base: &Theme, t: Traits) -> Theme {
    let mut theme = base.clone();
    let clad = match t.clad {
        Clad::Brick => "brick",
        Clad::Timber => "wood",
    };
    if let Some(wall) = base.outer.iter().find(|w| material(&w.build) == clad) {
        theme.outer = vec![wall.clone()];
    }
    let (door, window) = match t.left {
        Left::Forced => (DoorStyle::Broken, WindowStyle::Broken),
        Left::Boarded => (DoorStyle::Hinged, WindowStyle::Boarded),
        Left::Packed | Left::Tidy => (DoorStyle::Hinged, WindowStyle::Sill),
    };
    theme.doors = vec![(door, 1.0)];
    theme.windows = vec![(window, 1.0)];
    theme
}

/// A free place on the floor of `room` to put something down.
fn supply(plot: &mut Plot, room: Bounds) -> Option<Vec2> {
    plot.free_point(room.grown(-0.25), 0.3, Vec2::splat(0.5), 0.1)
}

/// Parcel `index`, tried until a body reaches all of it.
fn parcel(env: &Env, seed: u32, index: usize, round: u64) -> Option<Parcel> {
    let t = traits(seed, index);
    let (base, name) = if index == SHOP {
        (env.business, env.corner.theme())
    } else {
        (env.home, "home")
    };
    let theme = themed(base, t);
    (0..PARCEL_TRIES).find_map(|attempt| {
        let mut dice = Rng::new(mix(seed, index, 100 + round * PARCEL_TRIES + attempt));
        let lot = if index == SHOP {
            band(SHOP_X, FRONT_M, SHOP_BACK_M, 1.0)
        } else {
            let west = Lanes::new(seed).west(index);
            let sy = if index < 3 { 1.0 } else { -1.0 };
            band((west, west + LOT_M), FRONT_M, BACK_M, sy)
        };
        let mut plot = Plot::new(&theme, env.fixtures, lot, &mut dice);
        let (supplies, drive, kerb) = if index == SHOP {
            (shop(&mut plot, env.corner)?, None, None)
        } else {
            house(&mut plot, env, t, index < 3)?
        };
        if !plot.reaches(&supplies) {
            return None;
        }
        let site = plot.reached(name)?;
        Some(Parcel {
            site,
            solid: plot.solid,
            out: plot.out,
            supplies,
            drive,
            kerb,
        })
    })
}

/// What a home's lot gives back: supply places, the drive, a kerb car.
type Lot = (Vec<Vec2>, Option<Bounds>, Option<Vec2>);

/// A home on `plot`'s lot, north of the street or south, its front, gate
/// and garage to the road.
fn house(plot: &mut Plot, env: &Env, t: Traits, north: bool) -> Option<Lot> {
    let sy = if north { 1.0 } else { -1.0 };
    let (front, back) = if north {
        (Side::South, Side::North)
    } else {
        (Side::North, Side::South)
    };
    let b = plot.bounds.grown(-0.2);
    let span = (b.min.x, b.max.x);
    // The house: a bungalow wide enough for its garage and set back a
    // drive's length, or a cottage nearer the road.
    let (width, setback) = if t.garage {
        (plot.dice.between(13.0, 15.5), plot.dice.between(5.3, 6.0))
    } else {
        (plot.dice.between(9.6, 11.6), plot.dice.between(3.6, 5.0))
    };
    let depth = plot.dice.between(9.0, 10.5);
    let west = plot
        .dice
        .between(b.min.x + 2.0, (b.max.x - 2.0 - width).max(b.min.x + 2.0));
    let near = FRONT_M + setback;
    let outer = band((west, west + width), near, near + depth, sy);
    let yard_front = band(span, FRONT_M + 0.4, near - 0.3, sy);
    let yard_back = band(span, near + depth + 0.3, BACK_M - 0.4, sy);
    if t.yard == Yard::Bare {
        plot.out.zones.push((yard_front, "gravel".to_owned()));
    }
    let home = sites::dwelling(plot, outer, !north)?;
    // The gate before the house's own rooms, the drive before the garage.
    let main = match home.garage {
        Some(g) if g.min.x - outer.min.x < 0.1 => (g.max.x, outer.max.x),
        Some(g) => (outer.min.x, g.min.x),
        None => (outer.min.x, outer.max.x),
    };
    let gate = (main.0 + main.1) * 0.5;
    let path = band((gate - 0.5, gate + 0.5), FRONT_M, near, sy);
    plot.out.zones.push((path, "concrete".to_owned()));
    plot.keep.push(path.grown(0.3));
    let drive = home
        .garage
        .map(|g| band((g.min.x + 0.2, g.max.x - 0.2), FRONT_M, near, sy));
    let mut kerb = None;
    if let Some(drive) = drive {
        if t.left == Left::Packed {
            // Half out of the drive, across the pavement.
            let at = Vec2::new(drive.centre().x, sy * (FRONT_M + 1.4));
            let _ = plot.prop("car", at, 1);
        }
        plot.keep.push(drive);
    } else if t.left == Left::Packed {
        let at = Vec2::new(gate + 1.7, sy * (FRONT_M + 1.3));
        let _ = plot.place_if_clear("crate", at, 0, 0.1);
        let x = (gate + 4.6).min(b.max.x - 2.4);
        kerb = Some(Vec2::new(x, sy * (ROAD_M - 1.0)));
    }
    // Round the lot: the gate and the drive in front, a gate at the back.
    let rear = b.centre().x + plot.dice.between(-5.0, 5.0);
    let fence = match t.edge {
        Edge::Fence => Some(Wall::of(env.fence.clone(), 0.05)),
        Edge::Hedge => Some(match &env.hedge {
            Some(hedge) => Wall::of(hedge.clone(), 0.6),
            None => Wall::of(env.fence.clone(), 0.05),
        }),
        Edge::Open => None,
    };
    if let Some(fence) = fence {
        let mut gaps = Gaps::default();
        on(&mut gaps, front).push((gate, 1.6, Fill::Open));
        if let Some(drive) = drive {
            on(&mut gaps, front).push((drive.centre().x, 3.0, Fill::Open));
        }
        on(&mut gaps, back).push((rear, 1.4, Fill::Open));
        plot.shell(b, &fence, gaps);
    }
    plot.entry = front.at(gate, front.line(b)) + front.out() * 1.5;
    plot.add_entry(plot.entry);
    plot.add_entry(back.at(rear, back.line(b)) + back.out() * 1.5);
    // The yard, by who kept it.
    let trees = match t.yard {
        Yard::Garden => plot.dice.count((2, 3)),
        Yard::Wild => plot.dice.count((5, 7)),
        Yard::Workshop | Yard::Bare => plot.dice.count((0, 1)),
    };
    for i in 0..trees {
        let area = if i.is_multiple_of(2) {
            yard_back
        } else {
            yard_front
        };
        let turn = plot.dice.count((0, 3));
        plot.prop_in("tree", area, 0.6, turn);
    }
    if t.yard == Yard::Workshop {
        let _ = plot.cluster_storage(yard_back);
    }
    // Supplies: the kitchen, a bedroom, and the garage or the living room.
    let last = if t.garage { "garage" } else { "living" };
    let mut supplies = Vec::new();
    for role in ["kitchen", "bedroom", last] {
        let room = home.rooms.iter().find(|(_, r)| *r == role)?.0;
        supplies.push(supply(plot, room)?);
    }
    Some((supplies, drive, kerb))
}

/// Two street-facing businesses can share a shell without sharing a route:
/// the depot has a straight run beside its office; the clinic goes through
/// both consulting rooms. Points are in front-to-back supply order.
fn shop(plot: &mut Plot, corner: Corner) -> Option<Vec<Vec2>> {
    let lot = plot.bounds;
    let width = plot.dice.between(11.0, 12.5);
    let depth = plot.dice.between(9.0, 10.0);
    let min = Vec2::new(lot.min.x + 1.0, lot.min.y + 1.5);
    let outer = Bounds {
        min,
        max: min + Vec2::new(width, depth),
    };
    let wall = plot.outer_wall()?;
    let inner = plot.inner_wall()?;
    let side = if corner == Corner::Depot {
        Side::East
    } else {
        Side::North
    };
    let split = side.line(outer) - plot.dice.between(3.6, 4.0);
    let (lo, hi) = side.span(outer);
    let floor = Bounds {
        min: outer.min,
        max: side.at(hi, split),
    };
    let stock = Bounds {
        min: side.at(lo, split),
        max: outer.max,
    };
    let rooms = if corner == Corner::Clinic {
        // Exactly two rooms across the 11–12.5 m frontage.
        sites::divide(plot, stock, (4.3, 6.5), 0.0, &inner)
    } else {
        vec![stock]
    };
    let first = *rooms.first()?;
    let last = *rooms.last()?;
    let back = if corner == Corner::Depot { floor } else { last };
    let (between_m, between) = plot.door();
    let through = plot.gap_on(first, side, between_m, &[])?;
    plot.wall(
        &inner,
        side.at(lo, split),
        side.at(hi, split),
        vec![(through, between_m, between)],
    );
    let mut gaps = Gaps::default();
    let (door_m, door) = plot.door();
    let way = plot.gap_on(floor, Side::South, door_m, &[])?;
    on(&mut gaps, Side::South).push((way, door_m, door));
    let pane = plot.theme.window_m;
    let style = plot.dice.by_weight(plot.theme.windows.iter().copied());
    if let Some(style) = style {
        for _ in 0..2 {
            if let Some(m) = plot.gap_on(floor, Side::South, pane, on(&mut gaps, Side::South)) {
                on(&mut gaps, Side::South).push((m, pane, Fill::Window(style)));
            }
        }
        // The cross street's side has a window too: it is a corner shop.
        if let Some(m) = plot.gap_on(floor, Side::West, pane, &[]) {
            on(&mut gaps, Side::West).push((m, pane, Fill::Window(style)));
        }
    }
    let (rear_m, rear_door) = plot.door();
    let rear = plot.gap_on(back, Side::North, rear_m, &[])?;
    on(&mut gaps, Side::North).push((rear, rear_m, rear_door));
    plot.shell(outer, &wall, gaps);
    plot.entry = Vec2::new(way, outer.min.y - 1.5);
    plot.add_entry(plot.entry);
    plot.add_entry(Vec2::new(rear, outer.max.y + 1.5));
    match corner {
        Corner::Grocer => {
            plot.room(floor, "shop");
            plot.floor(stock);
            let _ = plot.cluster_storage(stock.grown(-0.3));
            let _ = plot.prop_in("crate", stock.grown(-0.3), 0.3, 0);
            plot.room_spots(stock);
        }
        Corner::Clinic => {
            plot.room(floor, "lobby");
            for room in rooms {
                plot.room(room, "office");
            }
        }
        Corner::Depot => {
            plot.floor(floor);
            for _ in 0..3 {
                let _ = plot.cluster_storage(floor.grown(-0.4));
            }
            plot.room_spots(floor);
            plot.room(stock, "office");
        }
        Corner::Exchange => {
            plot.floor(floor);
            let Generator::Office(office) = &plot.theme.layout else {
                return None;
            };
            let panel = office.panel.clone();
            // Two facing desks either side of a low divider, clear of doors.
            let centre = floor.centre();
            plot.piece(&panel, centre, Vec2::new(3.2, 0.05));
            plot.piece(&panel, centre - Vec2::X * 1.6, Vec2::new(0.05, 2.4));
            for (sign, turn) in [(-1.0, 2), (1.0, 0)] {
                plot.prop("desk", centre + Vec2::Y * (sign * 0.45), turn)?;
            }
            plot.room_spots(floor);
            plot.room(stock, "meeting");
        }
    }
    // The yard down its east side: the bins and an empty pallet.
    let yard = Bounds {
        min: Vec2::new(outer.max.x + 0.4, outer.min.y),
        max: Vec2::new(lot.max.x - 0.2, outer.max.y),
    };
    let _ = plot.prop_in("barrel", yard, 0.3, 0);
    let _ = plot.prop_in("pallet", yard, 0.3, 1);
    let middle = if corner == Corner::Clinic {
        first
    } else {
        floor
    };
    let mut points = Vec::new();
    for room in [floor, middle, last] {
        let at = supply(plot, room)?;
        plot.keep.push(Bounds::around(at, Vec2::splat(0.6)));
        points.push(at);
    }
    // A walk around the exterior could mask a blocked interior passage.
    // Seal each exit in turn and require all three points from the other.
    for (x, y) in [(way, outer.min.y), (rear, outer.max.y)] {
        plot.solid
            .push(Bounds::around(Vec2::new(x, y), Vec2::new(2.0, 0.2)));
        let reached = plot.reaches(&points);
        plot.solid.pop();
        if !reached {
            return None;
        }
    }
    Some(points)
}

/// Public space rather than an eighth inventory address. The business's
/// overflow once spilled out here. Leave crossings through the buildings
/// themselves, not just around them on the service lane. Return witnesses
/// for the same flood that checks the rest of the district.
fn public_court(plot: &mut Plot, corner: Corner) -> Vec<Vec2> {
    let centre = plot.bounds.centre();
    let at = |x, y| centre + Vec2::new(x, y);
    let mut walk = vec![at(0., 9.), at(0., -9.)];
    let screen = Build::Panel("wood".into(), 1.8);
    let surface = match corner {
        Corner::Grocer => "gravel",
        Corner::Clinic => "concrete",
        Corner::Depot => "asphalt",
        Corner::Exchange => "concrete",
    };
    plot.out.zones.push((plot.bounds, surface.to_owned()));
    match corner {
        Corner::Grocer => {
            // Six bays opening on a common alley. The gaps between the
            // counters let you step into the stalls from either end.
            for side in [-1., 1.] {
                plot.piece(&screen, at(side * 5.4, 0.), Vec2::new(0.12, 14.));
                for y in [-7., -2.4, 2.4, 7.] {
                    plot.piece(&screen, at(side * 4., y), Vec2::new(2.8, 0.12));
                }
                for y in [-4.7, 0., 4.7] {
                    plot.place_if_clear("shop_counter", at(side * 2.4, y), 1, 0.1);
                    plot.place_if_clear("crate", at(side * 4.5, y + 1.), 0, 0.1);
                    walk.push(at(side * 3.8, y - 0.6));
                }
            }
            walk.push(centre);
        }
        Corner::Clinic => {
            let hall = Bounds::around(centre, Vec2::new(11., 16.));
            let mut gates = Gaps::default();
            for side in [Side::North, Side::South] {
                on(&mut gates, side).push((centre.x, 2.6, Fill::Open));
            }
            for side in [Side::West, Side::East] {
                on(&mut gates, side).push((centre.y, 2.6, Fill::Open));
            }
            plot.shell(hall, &Wall::of(Build::Wall("brick".into()), 0.16), gates);
            for x in [-3.6, 3.6] {
                for y in [-5.8, -2.8, 2.8, 5.8] {
                    plot.place_if_clear("bed", at(x, y), 0, 0.1);
                }
                walk.push(at(x, 0.));
            }
            walk.push(centre);
        }
        Corner::Depot => {
            // Twin loading aisles, with an island of uncollected freight.
            for x in [-1.2, 1.2] {
                for y in [-4., -2., 0., 2., 4.] {
                    plot.place_if_clear("pallet", at(x, y), 0, 0.1);
                }
            }
            for x in [-3.8, 3.8] {
                walk.push(at(x, 0.));
                for y in [-4., 0., 4.] {
                    plot.pillar(at(x * 1.5, y), "concrete");
                }
            }
            for y in [-5.5, 5.5] {
                plot.piece(&screen, at(0., y), Vec2::new(5., 0.15));
            }
        }
        Corner::Exchange => {
            // Two long notice boards face opposite ways. Follow the line
            // of desks around the open end of each, or cut in from a side.
            for side in [-1., 1.] {
                plot.piece(&screen, at(side * 1.9, side * 3.5), Vec2::new(9.2, 0.15));
                for x in [-1.3, 1.5, 4.3] {
                    plot.place_if_clear("desk", at(x * side, 4.5 * side), 0, 0.1);
                    plot.place_if_clear(
                        "chair",
                        at(x * side, 5.4 * side),
                        if side > 0. { 2 } else { 0 },
                        0.1,
                    );
                    plot.place_if_clear("filing", at((x + 1.1) * side, 4.5 * side), 0, 0.08);
                }
                walk.push(at(-4.5 * side, 3.5 * side));
            }
            walk.push(centre);
        }
    }
    walk
}

/// What stands on the street itself: where it may not, and what does.
struct Kerb<'a> {
    fixtures: &'a Fixtures,
    solid: Vec<Bounds>,
    keep: Vec<Bounds>,
}

impl Kerb<'_> {
    /// A prop at `at` if nothing is within `clear` (m) of it; whether it
    /// stands.
    fn stand(&mut self, laid: &mut Laid, kind: &str, (at, turn): (Vec2, u8), clear: f32) -> bool {
        let Some(def) = self.fixtures.props.get(kind) else {
            return false;
        };
        let raw = def
            .solid_m
            .map_or_else(|| Vec2::from(def.shape.size_m()), Vec2::from);
        let b = Bounds::around(at, plot::turned(raw, turn));
        let field = Bounds {
            min: -HALF,
            max: HALF,
        };
        let clear = b.grown(clear);
        if !(field.contains(b.min) && field.contains(b.max))
            || self.solid.iter().any(|s| s.overlaps(clear))
            || self.keep.iter().any(|k| k.overlaps(clear))
        {
            return false;
        }
        self.solid.push(b);
        laid.props.push(Prop {
            kind: kind.to_owned(),
            at,
            turn,
        });
        true
    }
}

/// The whole street, once, unbanked, its road ends shut but where `open`:
/// none if a parcel cannot be laid or a body at the start cannot walk to
/// every gate, door and supply place. Nothing drawn depends on `open`.
fn assemble(env: &Env, seed: u32, round: u64, open: Open, road: Road) -> Option<Block> {
    let start = Vec2::new(-HALF.x + 5.0, 0.0);
    let mut laid = Laid {
        half: HALF,
        start,
        ..Laid::default()
    };
    let wide = (-HALF.x, HALF.x);
    let zone = |laid: &mut Laid, b: Bounds, ground: &str| laid.zones.push((b, ground.to_owned()));
    // The geography, the last laid over the first: the creek and its bank,
    // the corner lot, the pavements, the roads.
    zone(&mut laid, band(wide, CREEK_Y.0, CREEK_Y.1, 1.0), "gravel");
    zone(&mut laid, band(wide, CREEK_Y.1, CREEK_Y.2, 1.0), "water");
    let lanes = Lanes::new(seed);
    let cut = lanes.cut();
    let lane = lanes.lane();
    let turn = band((lane.0, CROSS_X.1), BACK_M, HALF.y - 1., -1.);
    for sy in [1.0, -1.0] {
        zone(&mut laid, band(wide, ROAD_M, FRONT_M, sy), road.1);
    }
    zone(&mut laid, band(wide, -ROAD_M, ROAD_M, 1.0), road.0);
    zone(&mut laid, band(cut, FRONT_M, CREEK_Y.0, 1.), "gravel");
    zone(&mut laid, band(CROSS_X, ROAD_M, CREEK_Y.0, 1.), road.0);
    // A dogleg behind the houses rejoins the fixed bridge approach. No
    // road runs under a house, whichever gap the lane took through the row.
    zone(&mut laid, band(lane, ROAD_M, BACK_M, -1.), road.0);
    zone(&mut laid, turn, road.0);
    zone(&mut laid, band(CROSS_X, BACK_M, HALF.y, -1.), road.0);
    // Where the cross street runs on north, a deck carries it over the
    // creek to the field's edge.
    let bridge = band(CROSS_X, CREEK_Y.0, HALF.y, 1.0);
    if open.north {
        zone(&mut laid, bridge, "concrete");
    }
    let mut kerb = Kerb {
        fixtures: env.fixtures,
        solid: Vec::new(),
        keep: vec![Bounds::around(start, Vec2::splat(4.0))],
    };
    let mut supplies = Vec::new();
    let mut cars = Vec::new();
    for index in 0..=SHOP {
        let p = parcel(env, seed, index, round)?;
        let theme = if index == SHOP {
            env.business
        } else {
            env.home
        };
        laid.zones.push((p.site.bounds, theme.ground.clone()));
        laid.zones.extend(p.out.zones);
        laid.zones
            .extend(p.drive.map(|d| (d, "concrete".to_owned())));
        laid.pieces.extend(p.out.pieces);
        laid.props.extend(p.out.props);
        laid.doorways.extend(p.out.doorways);
        kerb.solid.extend(p.solid);
        for &e in &p.site.entries {
            kerb.keep.push(Bounds::around(e, Vec2::splat(2.4)));
        }
        supplies.extend(p.supplies);
        cars.extend(p.kerb);
        laid.sites.push(p.site);
    }
    // The road's ends closed: barriers across both ends of the street and
    // the cross street's south end; its north end runs out at the creek.
    // A road that runs on into another district is kept clear instead.
    for y in [-2.1, 0.0, 2.1] {
        for (x, shut) in [(-HALF.x + 1.6, !open.west), (HALF.x - 1.6, !open.east)] {
            if shut {
                kerb.stand(&mut laid, "barrier", (Vec2::new(x, y), 1), 0.0);
            }
        }
    }
    for x in [CROSS_X.0 + 1.0, CROSS_X.0 + 3.0, CROSS_X.0 + 5.0] {
        if !open.south {
            kerb.stand(&mut laid, "barrier", (Vec2::new(x, -HALF.y + 1.6), 0), 0.0);
        }
    }
    let ends = [
        (
            open.west,
            band((-HALF.x, -HALF.x + 3.2), -ROAD_M, ROAD_M, 1.0),
        ),
        (
            open.east,
            band((HALF.x - 3.2, HALF.x), -ROAD_M, ROAD_M, 1.0),
        ),
        (open.south, band(CROSS_X, HALF.y - 3.2, HALF.y, -1.0)),
        (open.north, bridge),
    ];
    kerb.keep
        .extend(ends.into_iter().filter_map(|(o, b)| o.then_some(b)));
    for at in cars {
        kerb.stand(&mut laid, "car", (at, 0), 0.3);
    }
    let mut dice = Rng::new(mix(seed, SHOP + 1, round));
    let mut court = Plot::new(env.business, env.fixtures, lanes.court(), &mut dice);
    let mut ways = public_court(&mut court, env.corner);
    laid.pieces.extend(court.out.pieces);
    laid.props.extend(court.out.props);
    laid.zones.extend(court.out.zones);
    kerb.solid.extend(court.solid);
    kerb.keep.push(turn);
    // An avenue to the creek. The painted crossings outside the shop
    // still lead north; this quieter way cuts through the houses instead.
    let foot = (cut.0 + cut.1) * 0.5;
    for (y, side) in [(7., 1.), (12., -1.), (17., 1.), (22., -1.)] {
        kerb.stand(&mut laid, "tree", (Vec2::new(foot + side, y), 0), 0.2);
        ways.push(Vec2::new(foot, y));
    }
    // A broken queue at the turn for the public court. The service lane
    // weaves between the cars; a few more were abandoned on the main road.
    let centre = (lane.0 + lane.1) * 0.5;
    let side = if dice.chance(0.5) { 1. } else { -1. };
    for (y, dx, kind) in [(-9., side, "car"), (-19., -side, "wreck")] {
        kerb.stand(&mut laid, kind, (Vec2::new(centre + 1.5 * dx, y), 1), 0.3);
        ways.push(Vec2::new(centre - dx, y));
    }
    // Park in the middle of each traffic lane, leaving a continuous
    // walking strip along the centre and the arrival stretch unobstructed.
    kerb.keep.push(band(wide, -0.25, 0.25, 1.));
    kerb.keep
        .push(band((start.x, start.x + 13.), -1.5, 1.5, 1.));
    let approach = if centre < 0. { 1. } else { -1. };
    for i in 0..=dice.count((0, 2)) {
        let x = centre + approach * (6. + f32::from(i) * 7.);
        let y = ROAD_M * 0.5 * if i % 2 == 0 { side } else { -side };
        kerb.stand(&mut laid, "car", (Vec2::new(x, y), 0), 0.3);
    }
    // Trees along the creek and the unpaved lengths of the south edge.
    let mut x = -HALF.x + 3.0;
    while x < HALF.x - 2.0 {
        for y in [CREEK_Y.2 + 0.6, CREEK_Y.0 + 0.3, -BACK_M - 3.2] {
            let at = Vec2::new(x + dice.between(-2.0, 2.0), y + dice.between(-0.3, 0.3));
            if dice.chance(0.7) {
                let turn = dice.count((0, 3));
                kerb.stand(&mut laid, "tree", (at, turn), 0.3);
            }
        }
        x += 8.5;
    }
    ways.push(Vec2::ZERO);
    ways.extend(supplies.iter().copied());
    ways.extend(laid.sites.iter().flat_map(|s| s.entries.iter().copied()));
    if !plot::all_reached(&kerb.solid, HALF, start, &ways) {
        return None;
    }
    Some(Block {
        laid,
        supplies,
        solid: kerb.solid,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> Content {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        Content::load(&data).unwrap()
    }

    #[test]
    fn lanes_displace_lots_without_reordering_house_numbers() {
        let mut layouts = std::collections::BTreeSet::new();
        for seed in 0..256 {
            let lanes = Lanes::new(seed);
            let (cut, lane) = (lanes.cut(), lanes.lane());
            layouts.insert((lanes.cut_after, lanes.court_slot));
            for row in [0, 3] {
                let houses = [row, row + 1, row + 2].map(|house| lanes.west(house));
                assert!(houses.windows(2).all(|w| w[0] + LOT_M <= w[1]));
                let public = if row == 0 {
                    cut
                } else {
                    (lane.0, lanes.court().max.x)
                };
                for west in houses {
                    assert!(west >= -HALF.x && west + LOT_M <= HALF.x);
                    assert!(west + LOT_M <= public.0 || west >= public.1);
                }
            }
            assert_eq!(lane.1, lanes.court().min.x);
        }
        // Either northern gap can combine with any of the four southern ones.
        assert_eq!(layouts.len(), 2 * 4);
    }

    #[test]
    fn public_routes_work_without_leaving_the_court() {
        let content = content();
        for corner in Corner::ALL {
            let env = env(&content, corner).unwrap();
            let half = Lanes::new(0).court().size() * 0.5;
            let lot = Bounds {
                min: -half,
                max: half,
            };
            let mut dice = Rng::new(0);
            let mut plot = Plot::new(env.business, env.fixtures, lot, &mut dice);
            let walk = public_court(&mut plot, corner);
            let front = Vec2::Y * (half.y - 1.);
            assert!(walk.contains(&-front));
            assert!(
                plot::all_reached(&plot.solid, half, front, &walk),
                "{corner:?}"
            );
            assert!(
                plot.solid
                    .iter()
                    .all(|b| lot.contains(b.min) && lot.contains(b.max))
            );
            // A straight central passage in the arcade and hall, a forced
            // detour around the notice boards and the freight island.
            let aisle = Bounds::around(Vec2::ZERO, Vec2::new(1.2, 2. * half.y));
            let blocked = plot.solid.iter().any(|b| b.overlaps(aisle));
            assert_eq!(blocked, matches!(corner, Corner::Depot | Corner::Exchange));
            // A real place that lives up to its listing, not empty paving.
            let fixture = match corner {
                Corner::Clinic => "bed",
                Corner::Exchange => "filing",
                Corner::Depot => "pallet",
                Corner::Grocer => "shop_counter",
            };
            assert!(plot.out.props.iter().any(|p| p.kind == fixture));
        }
    }

    #[test]
    fn only_known_corner_addresses_identify_a_business() {
        for corner in Corner::ALL {
            assert_eq!(
                Corner::from_address(&address(1, SHOP, corner)),
                Some(corner)
            );
            assert_eq!(Corner::from_address(&address(1, 0, corner)), None);
            assert_eq!(Corner::from_address(corner.address().0), None);
        }
        for other in [
            "Old Clinic, High St",
            "Clinic Annex, High St",
            "Market, High St",
            "Clinic, ",
        ] {
            assert_eq!(Corner::from_address(other), None);
        }
    }

    #[test]
    fn every_seed_lays_a_bounded_street_of_six_homes_and_a_shop() {
        let content = content();
        let field = Bounds {
            min: -HALF,
            max: HALF,
        };
        let edge = field.grown(content.fixtures.berm.thick_m + 0.01);
        for seed in [1, 2, 3, 77, 4096] {
            let (laid, supplies) = lay(&content, seed).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(laid.half, HALF);
            assert!(field.grown(-2.0).contains(laid.start), "seed {seed}: start");
            let themes: Vec<&str> = laid.sites.iter().map(|s| s.theme.as_str()).collect();
            assert_eq!(
                themes,
                [
                    "home",
                    "home",
                    "home",
                    "home",
                    "home",
                    "home",
                    Corner::draw(seed, 0).theme()
                ]
            );
            for (i, site) in laid.sites.iter().enumerate() {
                let b = site.bounds;
                assert!(field.contains(b.min) && field.contains(b.max));
                assert!(site.entries.len() >= 2, "seed {seed} site {i}: one way in");
                assert!(site.entries.iter().all(|e| field.contains(*e)));
                // Access from the street: the way in is on its pavement.
                assert!(site.entry.y.abs() <= FRONT_M + 0.01, "seed {seed} site {i}");
                let others = laid.sites.iter().skip(i + 1);
                assert!(others.clone().all(|o| !o.bounds.overlaps(b)));
                let inside = supplies.iter().filter(|p| b.contains(p.truncate())).count();
                assert!(inside >= 3, "seed {seed} site {i}: {inside} supply places");
            }
            assert_eq!(supplies.len(), 3 * (HOMES + 1));
            assert!(supplies.iter().all(|p| p.z == 0.0 && p.is_finite()));
            assert!(laid.doorways.len() >= 6 * HOMES + 3);
            for piece in &laid.pieces {
                let b = piece.bounds;
                assert!(edge.contains(b.min) && edge.contains(b.max));
            }
            assert!(laid.props.iter().all(|p| field.contains(p.at)));
            for ground in ["water", "asphalt"] {
                assert!(laid.zones.iter().any(|(_, g)| g == ground), "no {ground}");
            }
        }
    }

    #[test]
    fn the_same_seed_lays_the_same_street_and_another_seed_another() {
        let content = content();
        let (a, sa) = lay(&content, 9).unwrap();
        let (b, sb) = lay(&content, 9).unwrap();
        assert_eq!(a.pieces, b.pieces);
        assert_eq!(a.props, b.props);
        assert_eq!(sa, sb);
        let (c, _) = lay(&content, 10).unwrap();
        assert_ne!(a.pieces, c.pieces);
    }

    #[test]
    fn households_differ_and_say_what_is_built() {
        let content = content();
        for seed in [1, 5, 31] {
            let (laid, _) = lay(&content, seed).unwrap();
            let told: Vec<String> = (0..=SHOP).map(|i| household(seed, i)).collect();
            for (i, line) in told.iter().enumerate() {
                assert!(line.is_ascii() && !line.contains('\n'), "{line}");
                assert!(line.len() > 60 && line.len() < 320, "{line}");
                assert_eq!(*line, household(seed, i));
                assert!(told.iter().skip(i + 1).all(|o| o != line));
            }
            // The plans differ along a street, and each is told as built.
            // A garage is known on the map by its drive: a wide strip of
            // concrete from the pavement to the house.
            let garages: Vec<bool> = laid
                .sites
                .iter()
                .take(HOMES)
                .map(|site| {
                    laid.zones.iter().any(|(z, ground)| {
                        let front = z.min.y.abs().min(z.max.y.abs());
                        ground == "concrete"
                            && site.bounds.contains(z.centre())
                            && (front - FRONT_M).abs() < 0.01
                            && z.size().x > 2.0
                    })
                })
                .collect();
            assert!(garages.contains(&true) && garages.contains(&false));
            for (i, garage) in garages.iter().enumerate() {
                assert_eq!(told.get(i).unwrap().contains("garage"), *garage);
            }
            // A car left behind stands on the map.
            let packed = (0..HOMES).any(|i| traits(seed, i).left == Left::Packed);
            let on_lots = laid.sites.iter().take(HOMES);
            let cars = laid.props.iter().filter(|p| p.kind == "car");
            let near_home = cars
                .filter(|p| on_lots.clone().any(|l| l.bounds.grown(3.0).contains(p.at)))
                .count();
            assert!(!packed || near_home >= 1, "seed {seed}: no car left");
        }
        assert_ne!(household(1, 0), household(2, 0));
    }

    /// The box of district `d` of `count`.
    fn field(count: usize, d: usize) -> Bounds {
        Bounds::around(origin(count, d), HALF * 2.0)
    }

    #[test]
    fn one_district_is_the_street_and_a_bad_count_is_refused() {
        let content = content();
        let (street, supplies) = lay(&content, 12).unwrap();
        let (laid, places, names) = district(&content, 12, 1).unwrap();
        assert_eq!((laid.half, laid.start), (street.half, street.start));
        assert_eq!(laid.pieces, street.pieces);
        assert_eq!(laid.props, street.props);
        assert_eq!(places, supplies);
        let told: Vec<String> = (0..=SHOP).map(|i| household(12, i)).collect();
        assert_eq!(names, told);
        assert!(district(&content, 12, 0).is_err());
        assert!(district(&content, 12, 5).is_err());
    }

    #[test]
    fn districts_keep_their_order_about_a_centred_field() {
        let content = content();
        for (seed, count) in [(3, 2), (8, 3), (5, 4)] {
            let (laid, supplies, names) = district(&content, seed, count as u32).unwrap();
            let (cols, rows) = grid(count);
            assert_eq!(laid.half, Vec2::new(cols as f32, rows as f32) * HALF);
            let whole = Bounds {
                min: -laid.half,
                max: laid.half,
            };
            // The arrival is district zero's own, moved with it.
            let arrival = origin(count, 0) + Vec2::new(-HALF.x + 5.0, 0.0);
            assert_eq!(laid.start, arrival);
            assert!(whole.grown(-2.0).contains(laid.start));
            assert_eq!(laid.sites.len(), count * (SHOP + 1));
            assert_eq!(names.len(), laid.sites.len());
            assert_eq!(supplies.len(), 3 * laid.sites.len());
            for (i, site) in laid.sites.iter().enumerate() {
                let home = field(count, i / (SHOP + 1));
                let expected = if i % (SHOP + 1) == SHOP {
                    Corner::draw(seed, i / (SHOP + 1)).theme()
                } else {
                    "home"
                };
                assert_eq!(site.theme, expected, "seed {seed} site {i}");
                assert!(home.contains(site.bounds.min) && home.contains(site.bounds.max));
                assert!(site.entries.iter().all(|e| home.contains(*e)));
                let own = supplies.iter().skip(3 * i).take(3);
                assert!(
                    own.clone()
                        .all(|p| site.bounds.contains(p.truncate()) && p.z == 0.0)
                );
                assert_eq!(own.count(), 3);
            }
            // Both sides of the middle are built on, and nothing leaves.
            assert!(laid.sites.iter().any(|s| s.bounds.max.x < 0.0));
            assert!(laid.sites.iter().any(|s| s.bounds.min.x > 0.0));
            assert!(laid.props.iter().all(|p| whole.contains(p.at)));
            assert!(laid.doorways.iter().all(|d| whole.contains(d.at)));
            // One bank, round the whole field and nowhere inside it.
            // A mound that is not that bank lies wholly in one district.
            let banks = laid.pieces.iter().filter(|p| p.form == layout::Form::Mound);
            let (inside, outside): (Vec<_>, Vec<_>) =
                banks.partition(|p| whole.grown(-0.01).overlaps(p.bounds));
            assert_eq!(outside.len(), 4);
            assert!(inside.iter().all(|p| (0..count).any(|d| {
                let own = field(count, d).grown(-0.5);
                own.contains(p.bounds.min) && own.contains(p.bounds.max)
            })));
            // Every street has its own name.
            let streets: Vec<&str> = district_seeds(seed, count)
                .into_iter()
                .map(street_name)
                .collect();
            for (i, name) in streets.iter().enumerate() {
                assert!(streets.iter().skip(i + 1).all(|o| o != name), "{streets:?}");
            }
        }
    }

    #[test]
    fn roads_meet_at_the_seams_and_are_shut_only_at_the_edge() {
        let content = content();
        let (laid, ..) = district(&content, 6, 4).unwrap();
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        // East to west: a road's strip ends at x = 0 on one side and one of
        // the same width starts there on the other, in both rows.
        for row_y in [HALF.y, -HALF.y] {
            let (lo, hi) = (row_y - ROAD_M, row_y + ROAD_M);
            let strip = |z: &Bounds| near(z.min.y, lo) && near(z.max.y, hi);
            assert!(
                laid.zones
                    .iter()
                    .any(|(z, _)| strip(z) && near(z.max.x, 0.0))
            );
            assert!(
                laid.zones
                    .iter()
                    .any(|(z, _)| strip(z) && near(z.min.x, 0.0))
            );
        }
        // North to south: the cross streets end at y = 0 from above and
        // the bridge decks reach it from below, on the same span of x.
        for col_x in [-HALF.x, HALF.x] {
            let span =
                |z: &Bounds| near(z.min.x, col_x + CROSS_X.0) && near(z.max.x, col_x + CROSS_X.1);
            assert!(
                laid.zones
                    .iter()
                    .any(|(z, _)| span(z) && near(z.min.y, 0.0))
            );
            let deck = |(z, g): &(Bounds, String)| {
                span(z) && near(z.max.y, 0.0) && z.min.y < -HALF.y + CREEK_Y.1 && g == "concrete"
            };
            assert!(laid.zones.iter().any(deck));
        }
        // Barriers: none on a road within 4 m of a join, some at every
        // outer road end.
        let barriers: Vec<Vec2> = laid
            .props
            .iter()
            .filter(|p| p.kind == "barrier")
            .map(|p| p.at)
            .collect();
        let at_join = |b: &Vec2| {
            let on_street = b.x.abs() < 4.0 && (b.y.abs() - HALF.y).abs() <= ROAD_M;
            let x = b.x.abs() - HALF.x;
            let on_cross = b.y.abs() < 4.0 && x >= CROSS_X.0 && x <= CROSS_X.1;
            on_street || on_cross
        };
        assert!(!barriers.iter().any(at_join), "{barriers:?}");
        assert!(barriers.iter().any(|b| b.x < -laid.half.x + 4.0));
        assert!(barriers.iter().any(|b| b.x > laid.half.x - 4.0));
        assert!(barriers.iter().any(|b| b.y < -laid.half.y + 4.0));
    }

    #[test]
    fn a_district_is_the_same_whatever_is_laid_beside_it() {
        let content = content();
        let seed = 21;
        let (alone, ..) = lay(&content, seed).unwrap();
        let (two, _, names_two) = district(&content, seed, 2).unwrap();
        let (four, _, names_four) = district(&content, seed, 4).unwrap();
        assert_eq!(district_seeds(seed, 2), district_seeds(seed, 4)[..2]);
        assert_eq!(names_two, names_four[..names_two.len()]);
        let boxes = |laid: &Laid, count: usize, d: usize| -> Vec<Bounds> {
            let by = origin(count, d);
            let sites = laid.sites.iter().skip(d * (SHOP + 1)).take(SHOP + 1);
            sites
                .map(|s| Bounds {
                    min: s.bounds.min - by,
                    max: s.bounds.max - by,
                })
                .collect()
        };
        let same = |a: &[Bounds], b: &[Bounds]| {
            a.len() == SHOP + 1
                && a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(a, b)| a.min.abs_diff_eq(b.min, 1e-3) && a.max.abs_diff_eq(b.max, 1e-3))
        };
        assert!(same(&boxes(&alone, 1, 0), &boxes(&two, 2, 0)));
        assert!(same(&boxes(&two, 2, 0), &boxes(&four, 4, 0)));
        assert!(same(&boxes(&two, 2, 1), &boxes(&four, 4, 1)));
        // And a run is a run: the same town twice.
        let (again, ..) = district(&content, seed, 4).unwrap();
        assert_eq!(four.pieces, again.pieces);
        assert_eq!(four.props, again.props);
    }

    #[test]
    fn four_distinct_destinations_have_their_stock_and_two_walkable_exits() {
        let content = content();
        for seed in [2, 13] {
            let town = join(&content, seed, 4).unwrap();
            let mut seen = std::collections::BTreeSet::new();
            let (streets, remainder) = town.supplies.as_chunks::<21>();
            assert!(remainder.is_empty());
            assert_eq!(streets.len(), 4);
            for (d, rooms) in streets.iter().enumerate() {
                let lot = d * 7 + SHOP;
                let name = town.names[lot].split_once(',').unwrap().0;
                assert!(seen.insert(name));
                let stock = match name {
                    "Grocer" => [crate::needs::WATER, crate::needs::CANNED],
                    "Clinic" => ["med.bandage", "med.medkit_large"],
                    "Depot" => ["salvage.battery", "pack.large"],
                    "Exchange" => ["salvage.battery", "salvage.phone.full"],
                    _ => panic!("unknown destination {name}"),
                };
                let drops: Vec<_> = super::super::finds(seed, d, rooms).collect();
                for (item, at) in stock.into_iter().zip([rooms[18], rooms[20]]) {
                    assert!(
                        drops.contains(&(item, at)),
                        "seed {seed}: {name} missing {item}"
                    );
                }
                let site = &town.laid.sites[lot];
                let mut doors: Vec<_> = town
                    .laid
                    .doorways
                    .iter()
                    .filter(|door| site.bounds.contains(door.at))
                    .collect();
                doors.sort_by(|a, b| a.at.y.total_cmp(&b.at.y));
                let front = doors.first().unwrap().at;
                let rear = doors.last().unwrap().at;
                assert!(rear.y - front.y > 8.0);
                let points: Vec<_> = rooms[18..].iter().map(|p| p.truncate()).collect();
                // Test each exit against the assembled geometry. With both
                // sealed none of the stock should be reachable from outside.
                let reachable = |shut: &[Vec2], goals: &[Vec2]| {
                    let mut solid = town.solid.clone();
                    solid.extend(
                        shut.iter()
                            .map(|at| Bounds::around(*at, Vec2::new(2.0, 0.2))),
                    );
                    plot::all_reached(&solid, town.laid.half, town.laid.start, goals)
                };
                for exit in [front, rear] {
                    assert!(
                        reachable(&[exit], &points),
                        "seed {seed}: {name} blocked by {exit:?}"
                    );
                }
                for p in points {
                    assert!(!reachable(&[front, rear], &[p]), "{name} leaked to {p:?}");
                }
            }
            assert_eq!(seen.len(), 4);
        }
    }

    #[test]
    fn every_district_is_walked_to_only_by_way_of_the_joins() {
        let content = content();
        for (seed, count) in [(4, 2), (15, 4)] {
            let town = join(&content, seed, count as u32).unwrap();
            let half = town.laid.half;
            // From the last district's shop back to every other way in and
            // to the middle of every district's two roads.
            let from = town.laid.sites.last().unwrap().entry;
            let mut ways: Vec<Vec2> = town.laid.sites.iter().map(|s| s.entry).collect();
            for d in 0..count {
                let cross = (CROSS_X.0 + CROSS_X.1) * 0.5;
                ways.push(origin(count, d));
                ways.push(origin(count, d) + Vec2::new(cross, 12.0));
                // The queue must leave a metre clear all the way along
                // the centreline, not just at the sampled intersection.
                let strip = Bounds::around(origin(count, d), Vec2::new(2. * (HALF.x - 5.), 1.));
                assert!(
                    !town.solid.iter().any(|b| b.overlaps(strip)),
                    "seed {seed} district {d}"
                );
            }
            ways.push(town.laid.start);
            assert!(plot::all_reached(&town.solid, half, from, &ways));
            // Wall the joins up and the far districts are cut off: the way
            // between them is the shared ground, not a jump.
            let mut shut = town.solid.clone();
            shut.push(Bounds::around(Vec2::ZERO, Vec2::new(0.6, 2.0 * half.y)));
            if count == 4 {
                shut.push(Bounds::around(Vec2::ZERO, Vec2::new(2.0 * half.x, 0.6)));
            }
            assert!(!plot::all_reached(&shut, half, from, &ways));
            let last = field(count, count - 1).grown(-1.0);
            let local: Vec<Vec2> = ways.iter().copied().filter(|w| last.contains(*w)).collect();
            assert!(local.len() >= SHOP + 2);
            assert!(plot::all_reached(&shut, half, from, &local));
        }
    }
}
