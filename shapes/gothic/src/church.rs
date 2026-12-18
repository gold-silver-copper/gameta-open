//! The churches, built the way one stands. A [`Plan`] holds every choice
//! and every measure (one seed gives one plan); [`build`] raises it piece
//! by piece: piers carry the arcades, the arcades carry the clerestory
//! (or, in a hall church, the aisles rise as high as the nave), ribs
//! carry the vaults, buttress piers and flyers lean on the high walls.
//!
//! One seed's church differs from the next in what is seen first: what
//! stands at the west (two towers, one tower on the middle line, one
//! finished tower beside a stump, no towers but a tall screen), what the
//! towers end in, whether a tower stands over the crossing, basilica or
//! hall, with a transept or without, how the east ends, round arches or
//! pointed, the stone and the roofs.
//!
//! The church lies along x: its west front is at x = 0 and faces -x, its
//! east end is at the far end. z = 0 is its middle line; +z is south.

use crate::room::{Door, Room, RoomKind};
use crate::stone::{Builder, Frame, arch, circle, lancet, mat, ring, vault_height};
use glam::{Vec2, Vec3};
use seed::Rng;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_8, PI, TAU};

/// The church floor above the square.
pub const FLOOR: f32 = 1.05;
/// Steps from the square to a door.
const STEPS: usize = 6;
const TREAD: f32 = 0.42;
/// A stair turret: its room's radius, its wall's outer radius, its sides.
const STAIR_IN: f32 = 1.65;
const STAIR_OUT: f32 = 2.0;
const STAIR_SIDES: usize = 10;
/// Steps a turn of the stair.
const STAIR_TURN: usize = 18;
/// How far outside its tower's wall a turret's middle stands.
const STAIR_OFF: f32 = 1.55;
pub const FLAME: Vec3 = Vec3::new(1.0, 0.6, 0.26);
/// No colour of a face's own.
const WHITE: [u8; 3] = [255; 3];

fn up(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

/// What follows is made of `kind`, in the kind's own colour.
fn plain(b: &mut Builder, kind: u8) {
    b.of(kind).tinted(WHITE);
}

/// How large a church is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    /// A city's cathedral, in Cologne's league: vaults of 40 to 48 m, 140
    /// to 160 m long, 70 to 90 m across its transept, spires of 140 to 160 m.
    Cathedral,
    /// A minster or an abbey church: a great church of the same designs,
    /// clearly smaller: vaults of 28 to 36 m, 90 to 120 m long, towers of
    /// 70 to 110 m.
    Minster,
    /// A parish church: about half of a cathedral each way.
    Parish,
}

/// What stands at the west end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum West {
    /// Two towers, the front between them.
    Twin,
    /// Two towers begun, one finished: a spire beside a stump.
    Lopsided,
    /// One tower on the middle line, the door through its foot.
    Single,
    /// No towers to speak of: a tall screen between two low stumps.
    Screen,
    /// A second choir: an apse thrust out between two towers, the door
    /// through its foot.
    Choir,
}

/// What a tower ends in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cap {
    /// An eight-sided spire of stone among four pinnacles.
    Stone,
    /// An open stage of piers, then a spire with ribbed edges.
    Openwork,
    /// A slender needle of slate or copper behind a parapet, four turrets round it.
    Needle,
    /// Four gables and a four-sided helm.
    Helm,
    /// An open lantern under a bulbous cap.
    Lantern,
    /// A saddle roof between two gables.
    Saddle,
    /// Unfinished: a parapet and a low roof.
    Stump,
}

/// How the east end closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum East {
    /// An apse with the aisles carried round it.
    Ambulatory,
    /// An apse alone; the aisles end square beside it.
    Apse,
    /// A straight wall with a great window.
    Flat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Period {
    /// Round arches, small windows, no flyers.
    Romanesque,
    High,
    /// Wide windows, two tiers of flyers, lanterns and openwork.
    Late,
}

/// What the church is built of (a region's churches share it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stone {
    /// Pale limestone.
    Lime,
    /// Red sandstone.
    Red,
    /// Brick, its dressings and vault webs pale.
    Brick,
    /// Dark basalt with pale dressings.
    Basalt,
}

impl Stone {
    /// The stone a seed's church is of: its two lowest bits (the town
    /// sets them alike for the churches of one region).
    pub fn of(seed: u32) -> Stone {
        match seed & 3 {
            0 => Stone::Lime,
            1 => Stone::Red,
            2 => Stone::Brick,
            _ => Stone::Basalt,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Roofing {
    Lead,
    Slate,
    Copper,
    Tile,
}

/// How a great church's body is massed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mass {
    /// Narrow, short and very high, under the tallest spires.
    Soaring,
    Middle,
    /// Wide, long and low.
    Broad,
}

/// The ground plan of a great church's body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// A basilica with a transept.
    Cross,
    /// A basilica without one.
    Long,
    /// A hall: the aisles as high as the nave.
    Hall,
}

/// A design of great church: what the eye takes in first, the rest
/// being drawn afresh for each church.
#[derive(Clone, Copy, Debug)]
struct Design {
    west: West,
    shape: Shape,
    mass: Mass,
    /// An old church: round arches, its towers ending low.
    old: bool,
}

const fn design(west: West, shape: Shape, mass: Mass, old: bool) -> Design {
    Design {
        west,
        shape,
        mass,
        old,
    }
}

/// How many designs there are, dealt out by a seed above its two lowest bits.
pub const DESIGNS: u32 = 12;

/// The designs of great church, no two of which can be taken for each
/// other however their measures fall (`kinds::great` measures that).
/// Each differs from the next, round the ring, in what stands at its
/// west end and in its plan: a new town's is the next in the ring.
const DECK: [Design; DESIGNS as usize] = [
    design(West::Twin, Shape::Cross, Mass::Soaring, false),
    design(West::Single, Shape::Long, Mass::Soaring, true),
    design(West::Screen, Shape::Cross, Mass::Middle, false),
    design(West::Lopsided, Shape::Long, Mass::Soaring, false),
    design(West::Choir, Shape::Cross, Mass::Broad, false),
    design(West::Single, Shape::Hall, Mass::Broad, false),
    design(West::Twin, Shape::Long, Mass::Middle, true),
    design(West::Screen, Shape::Hall, Mass::Broad, false),
    design(West::Lopsided, Shape::Cross, Mass::Middle, false),
    design(West::Screen, Shape::Long, Mass::Soaring, false),
    design(West::Twin, Shape::Cross, Mass::Broad, false),
    design(West::Choir, Shape::Cross, Mass::Soaring, false),
];

/// The number of the design a great church of `seed` is dealt (below [`DESIGNS`]).
pub fn design_of(seed: u32) -> u32 {
    (seed >> 2) % DESIGNS
}

/// `seed` with the design it deals set to number `design` (below [`DESIGNS`]).
pub fn dealing(seed: u32, design: u32) -> u32 {
    let deal = seed >> 2;
    ((deal - deal % DESIGNS + design) << 2) | (seed & 3)
}

/// One west tower.
#[derive(Clone, Copy, Debug)]
pub struct Tower {
    /// The side its stair turret stands on: -1 north, 1 south.
    pub s: f32,
    /// From the middle line to its nearer wall's outside, toward `s`
    /// (negative: the tower stands across the middle line).
    pub z0: f32,
    /// Its side.
    pub side: f32,
    /// The belfry's floor, and the top of its walls.
    pub belfry: f32,
    pub top: f32,
    /// How long a spire it was given, and what it ends in.
    pub len: f32,
    pub cap: Cap,
    /// Steps in its stair.
    pub steps: usize,
}

impl Tower {
    fn new(s: f32, z0: f32, side: f32, belfry: f32, stage: f32, len: f32, cap: Cap) -> Tower {
        // A whole number of turns less the landing, so the stair ends at its door.
        let turns = ((belfry - FLOOR) / 0.184 - 15.0) / STAIR_TURN as f32;
        Tower {
            s,
            z0,
            side,
            belfry,
            top: belfry + stage,
            len,
            cap,
            steps: turns.round().max(1.0) as usize * STAIR_TURN + 15,
        }
    }

    /// Its highest point.
    pub fn tip(&self) -> f32 {
        self.top + 0.5 + self.cap.rise(self.side, self.len)
    }

    fn rise(&self) -> f32 {
        (self.belfry - FLOOR) / self.steps as f32
    }

    /// The middle of its stair turret.
    pub fn stair(&self) -> Vec2 {
        Vec2::new(self.side * 0.5, self.s * (self.z0 + self.side + STAIR_OFF))
    }

    /// Its own middle line.
    fn mid(&self) -> f32 {
        self.s * (self.z0 + self.side * 0.5)
    }
}

impl Cap {
    /// How high a cap stands over the slab on a tower `t` square, given a spire `len` long.
    fn rise(self, t: f32, len: f32) -> f32 {
        match self {
            Cap::Stone | Cap::Needle => len,
            Cap::Openwork => len * 1.12,
            Cap::Helm => t * 0.3375 + len * 0.6,
            Cap::Lantern => t * 1.6 + 2.0,
            Cap::Saddle => t * 0.9,
            Cap::Stump => t * 0.35,
        }
    }

    /// The spire to ask for so that the cap stands `rise` high (what a
    /// cap of a fixed shape is given does not matter).
    fn len_for(self, t: f32, rise: f32) -> f32 {
        match self {
            Cap::Stone | Cap::Needle => rise,
            Cap::Openwork => rise / 1.12,
            Cap::Helm => (rise - t * 0.3375) / 0.6,
            Cap::Lantern | Cap::Saddle | Cap::Stump => 0.0,
        }
        .max(t * 0.5)
    }

    /// Whether it is a spire: as long as it is asked to be.
    pub fn spire(self) -> bool {
        matches!(self, Cap::Stone | Cap::Needle | Cap::Openwork | Cap::Helm)
    }
}

/// A tower over the crossing.
#[derive(Clone, Copy, Debug)]
pub struct Lantern {
    /// The top of its walls.
    pub top: f32,
    pub len: f32,
    pub cap: Cap,
}

/// Every choice and every measure of one church.
#[derive(Clone, Debug)]
pub struct Plan {
    pub seed: u32,
    /// How its nave is lit at night.
    pub nave_light: NaveLight,
    pub class: Class,
    pub period: Period,
    pub stone: Stone,
    pub roof: Roofing,
    pub west: West,
    pub east: East,
    /// A hall church: the aisles as high as the nave, no clerestory, no flyers.
    pub hall: bool,
    /// A hall's three vessels each under a roof of its own.
    pub three_roofs: bool,
    pub transept: bool,
    /// Aisles on either side of the nave (the choir always has one).
    pub aisles: usize,
    pub crossing: Option<Lantern>,
    /// A slender spire on the ridge.
    pub fleche: bool,
    /// A rose in the west front (else a great window).
    pub rose: bool,
    /// A row of small arches across the front under it.
    pub gallery: bool,
    /// How far a screen goes on up past the roof.
    pub screen: f32,
    /// A sharp gable over the west door, between two pinnacles.
    pub wimperg: bool,
    /// Tiers of flyers.
    pub flyers: usize,
    /// How much taller than half its width an arch is (1: round).
    pub point: f32,
    /// A bay along the nave.
    pub bay: f32,
    /// From the middle line to the arcades' middle.
    pub half: f32,
    /// An aisle's width, arcade's middle to the next arcade's or the outer wall's inside.
    pub aisle: f32,
    pub nave_bays: usize,
    pub choir_bays: usize,
    /// Sides of the apse.
    pub apse: usize,
    /// How far the transept's arms stand out past the aisles.
    pub arm: f32,
    /// How thick the arcade walls, the outer walls and the towers' walls are.
    pub aw: f32,
    pub ow: f32,
    pub tw: f32,
    /// A pier's radius, and how far a buttress stands out.
    pub pier: f32,
    pub butt: f32,
    /// How deep the west towers stand: where the nave begins.
    pub wb: f32,
    /// Heights above the square: the arcade's springing and apex, the
    /// aisle vault's apex and the aisle wall's top, where the aisle roof
    /// meets the high wall, the clerestory's sill, the high vault's
    /// springing and apex, the high walls' top, the nave roof's ridge,
    /// and the highest ridge (a hall's one roof is higher).
    pub arcade_spring: f32,
    pub arcade_apex: f32,
    pub aisle_apex: f32,
    pub aisle_top: f32,
    pub lean_top: f32,
    pub sill: f32,
    pub spring: f32,
    pub apex: f32,
    pub eaves: f32,
    pub ridge_n: f32,
    pub ridge: f32,
    /// The west towers: north first when there are two.
    pub towers: Vec<Tower>,
}

fn pick<T: Copy>(rng: &mut Rng, items: &[(f32, T)], or: T) -> T {
    let weights: Vec<f32> = items.iter().map(|i| i.0).collect();
    rng.weighted(&weights)
        .and_then(|i| items.get(i))
        .map_or(or, |i| i.1)
}

impl Plan {
    /// A city's cathedral, of its region's stone.
    pub fn cathedral(seed: u32) -> Plan {
        Plan::draw(seed, Class::Cathedral, Stone::of(seed))
    }

    /// A minster or an abbey church, of its region's stone.
    pub fn minster(seed: u32) -> Plan {
        Plan::draw(seed, Class::Minster, Stone::of(seed))
    }

    /// A parish church, of its region's stone.
    pub fn parish(seed: u32) -> Plan {
        Plan::draw(seed, Class::Parish, Stone::of(seed))
    }

    /// The church of `seed` and `class`, built of `stone`: first what it
    /// is (its design follows from its stone), then how large.
    pub fn draw(seed: u32, class: Class, stone: Stone) -> Plan {
        let great = class != Class::Parish;
        let minster = class == Class::Minster;
        let dealt = great
            .then(|| DECK.get(design_of(seed) as usize))
            .flatten()
            .copied();
        let mut rng = Rng::stream(u64::from(seed), 0xca7e, if great { 11 } else { 12 });
        let mass = dealt.map_or(Mass::Middle, |d| d.mass);
        let period = match dealt {
            Some(d) if d.old => Period::Romanesque,
            Some(_) => pick(
                &mut rng,
                &[(1.0, Period::High), (1.0, Period::Late)],
                Period::High,
            ),
            None => pick(
                &mut rng,
                &[
                    (2.2, Period::Romanesque),
                    (4.2, Period::High),
                    (3.6, Period::Late),
                ],
                Period::High,
            ),
        };
        let roman = period == Period::Romanesque;
        let hall = match dealt {
            Some(d) => d.shape == Shape::Hall,
            None => !roman && rng.chance(if stone == Stone::Brick { 0.45 } else { 0.22 }),
        };
        let west = dealt.map_or_else(
            || {
                pick(
                    &mut rng,
                    &[
                        (1.6, West::Twin),
                        (0.8, West::Lopsided),
                        (4.6, West::Single),
                        (1.6, West::Screen),
                    ],
                    West::Single,
                )
            },
            |d| d.west,
        );
        let transept = match dealt {
            Some(d) => d.shape == Shape::Cross,
            None => !hall && rng.chance(0.4),
        };
        // (Over a great church's single tower nothing competes.)
        let lantern = transept
            && match west {
                West::Screen | West::Choir => true,
                West::Single if great => false,
                _ => rng.chance(if roman { 0.6 } else { 0.24 }),
            };
        let east = if hall {
            pick(
                &mut rng,
                &[(1.0, East::Apse), (1.0, East::Flat)],
                East::Flat,
            )
        } else if roman {
            pick(
                &mut rng,
                &[(2.0, East::Apse), (1.0, East::Flat)],
                East::Apse,
            )
        } else {
            pick(
                &mut rng,
                &[
                    (5.0, East::Ambulatory),
                    (2.0, East::Apse),
                    (3.0, East::Flat),
                ],
                East::Ambulatory,
            )
        };
        // (A double choir is closed by an apse at both ends.)
        let east = if west == West::Choir && east == East::Flat {
            East::Apse
        } else {
            east
        };
        let aisles =
            if great && transept && west != West::Choir && (mass == Mass::Broad || rng.chance(0.2))
            {
                2
            } else {
                1
            };
        let spires: &[Cap] = match (stone, period) {
            (Stone::Brick, _) => &[
                Cap::Needle,
                Cap::Needle,
                Cap::Saddle,
                Cap::Helm,
                Cap::Lantern,
            ],
            (_, Period::Romanesque) => &[Cap::Helm, Cap::Helm, Cap::Saddle, Cap::Stone],
            (_, Period::High) => &[Cap::Stone, Cap::Stone, Cap::Needle, Cap::Openwork],
            (_, Period::Late) => &[
                Cap::Openwork,
                Cap::Openwork,
                Cap::Lantern,
                Cap::Needle,
                Cap::Stone,
            ],
        };
        let cap = rng.pick(spires).copied().unwrap_or(Cap::Stone);
        let over = rng.pick(spires).copied().unwrap_or(Cap::Stone);
        // (Between two low towers the crossing's is a spire.)
        let over = match west {
            West::Choir if !over.spire() => Cap::Needle,
            // (Over a low screen a broad tower, not a needle.)
            West::Screen if great && over.spire() => Cap::Lantern,
            _ => over,
        };
        // Which of two towers was finished.
        let done = if rng.chance(0.5) { -1.0 } else { 1.0 };
        let roof = match stone {
            Stone::Brick => pick(
                &mut rng,
                &[
                    (3.0, Roofing::Tile),
                    (2.0, Roofing::Copper),
                    (1.0, Roofing::Slate),
                ],
                Roofing::Tile,
            ),
            _ => pick(
                &mut rng,
                &[
                    (3.0, Roofing::Lead),
                    (3.0, Roofing::Slate),
                    (2.0, Roofing::Copper),
                    (1.5, Roofing::Tile),
                ],
                Roofing::Lead,
            ),
        };
        // (A single tower's front is its great window: no rose.)
        let rose = !roman && rng.chance(0.6) && west != West::Single;
        let gallery = rng.chance(if period == Period::Late { 0.75 } else { 0.4 });
        let wimperg = !roman && rng.chance(if period == Period::Late { 0.8 } else { 0.45 });
        let flyers = match period {
            _ if hall => 0,
            Period::Romanesque => 0,
            Period::High => 1,
            Period::Late => 1 + rng.below(2),
        };
        let three_roofs = hall && rng.chance(0.4);
        let fleche = !lantern && !roman && (west == West::Screen || rng.chance(0.55));

        // The measures. A great church's walls, piers and buttresses grow
        // with its height; a minster is narrower in the bay than a cathedral.
        let narrower = if minster { 0.86 } else { 1.0 };
        let (bay, half, aisle, high, nave_bays, choir_bays, walls) = if great {
            let (bay, half, aisle) = match mass {
                Mass::Soaring => (
                    rng.range(7.2, 8.2),
                    rng.range(6.6, 7.4),
                    rng.range(5.8, 6.6),
                ),
                Mass::Middle => (
                    rng.range(7.6, 8.8),
                    rng.range(7.4, 8.4),
                    rng.range(6.8, 7.8),
                ),
                Mass::Broad => (
                    rng.range(8.6, 9.8),
                    rng.range(9.0, 10.4),
                    rng.range(8.0, 9.4),
                ),
            };
            let high = match (minster, mass) {
                (false, Mass::Soaring) => rng.range(46.0, 48.0),
                (false, Mass::Middle) => rng.range(43.5, 46.0),
                (false, Mass::Broad) => rng.range(40.5, 42.0),
                (true, Mass::Soaring) => rng.range(33.5, 35.8),
                (true, Mass::Middle) => rng.range(30.5, 33.0),
                (true, Mass::Broad) => rng.range(28.2, 30.0),
            };
            let k = high / 36.0;
            (
                bay * narrower,
                half * narrower,
                aisle * narrower,
                high,
                7 + rng.below(4),
                3 + rng.below(3),
                [1.7 * k, 1.5 * k, 2.6 * k, 1.15 * k, 4.2 * k],
            )
        } else {
            (
                rng.range(5.0, 5.6),
                rng.range(4.3, 5.0),
                rng.range(4.2, 4.8),
                if hall {
                    rng.range(14.0, 17.0)
                } else {
                    rng.range(17.0, 21.0)
                },
                3 + rng.below(2),
                2,
                [1.5, 1.3, 1.8, 0.95, 2.9],
            )
        };
        let [aw, ow, tw, pier, butt] = walls;
        let point = if roman { 1.0 } else { 1.6 };
        let spring = FLOOR + if hall { 0.62 } else { 0.66 } * high;
        let apex = FLOOR + high;
        let eaves = apex + 1.6;
        let (arcade_spring, arcade_apex, aisle_apex, aisle_top, lean_top) = if hall {
            (spring, apex, apex, eaves, eaves)
        } else {
            let arcade_spring = FLOOR + 0.27 * high;
            let arcade_apex = arcade_spring + point * (bay * 0.5 - pier);
            let aisle_top = arcade_apex + 1.6;
            let lean = aisle * if aisles == 2 { 0.52 } else { 0.36 };
            (
                arcade_spring,
                arcade_apex,
                arcade_apex + 0.6,
                aisle_top,
                aisle_top + lean,
            )
        };
        let out = half + aisles as f32 * aisle + ow;
        // (Before a crossing tower it stays low; alone it is the thing to see.)
        let screen = match (transept, hall) {
            (true, _) => 2.5,
            (false, true) => rng.range(9.0, 14.0),
            (false, false) => rng.range(2.5, 5.0),
        };
        let ridge_n = eaves + (half + aw * 0.5 + 0.35) * 1.35;
        let ridge = if hall && !three_roofs {
            eaves + (out + 0.35) * 0.95
        } else {
            ridge_n
        };
        let mut p = Plan {
            seed,
            nave_light: NaveLight::RULE,
            class,
            period,
            stone,
            roof,
            west,
            east,
            hall,
            three_roofs,
            transept,
            aisles,
            crossing: None,
            fleche,
            rose,
            gallery,
            screen,
            wimperg,
            flyers,
            point,
            bay,
            half,
            aisle,
            nave_bays,
            choir_bays,
            apse: if roman && half >= 8.0 { 7 } else { 5 },
            arm: 0.0,
            aw,
            ow,
            tw,
            pier,
            butt,
            wb: 0.0,
            arcade_spring,
            arcade_apex,
            aisle_apex,
            aisle_top,
            lean_top,
            sill: lean_top + 0.8,
            spring,
            apex,
            eaves,
            ridge_n,
            ridge,
            towers: Vec::new(),
        };
        p.arm = if great {
            // A cathedral 70 to 90 m across its transept, a minster 46 to 64 m.
            let across = if minster {
                rng.range(21.5, if aisles == 2 { 29.0 } else { 27.0 })
            } else {
                rng.range(31.5, if aisles == 2 { 38.5 } else { 37.5 })
            };
            (across - p.side(true)).max(6.5)
        } else {
            rng.range(3.5, 5.0)
        };

        // The towers. The tallest thing's point is drawn first, the
        // towers' stages then fill the height under it.
        let tall = |cap: Cap, rng: &mut Rng| match (class, cap.spire()) {
            (Class::Cathedral, true) => match mass {
                Mass::Soaring => rng.range(155.0, 160.0),
                Mass::Middle => rng.range(145.0, 150.0),
                Mass::Broad => rng.range(140.0, 143.0),
            },
            (Class::Cathedral, false) => match mass {
                Mass::Soaring => rng.range(116.0, 126.0),
                Mass::Middle => rng.range(108.0, 118.0),
                Mass::Broad => rng.range(100.0, 110.0),
            },
            (Class::Minster, true) => match mass {
                Mass::Soaring => rng.range(100.0, 110.0),
                Mass::Middle => rng.range(90.0, 98.0),
                Mass::Broad => rng.range(80.0, 88.0),
            },
            (Class::Minster, false) => match mass {
                Mass::Soaring => rng.range(82.0, 90.0),
                Mass::Middle => rng.range(77.0, 85.0),
                Mass::Broad => rng.range(72.0, 80.0),
            },
            (Class::Parish, true) => rng.range(52.0, 78.0),
            (Class::Parish, false) => rng.range(40.0, 54.0),
        };
        // How far up a spire's tower goes: a long spire on a short tower or the reverse.
        let shoulder = match (great, mass) {
            (false, _) => 0.47,
            (_, Mass::Soaring) => rng.range(0.58, 0.66),
            (_, Mass::Middle) => rng.range(0.45, 0.52),
            (_, Mass::Broad) => rng.range(0.33, 0.4),
        };
        // A tower of side `t` whose point is at `tip`.
        let tower = |s: f32, z0: f32, t: f32, tip: f32, cap: Cap| {
            let stage = (t * 1.35).clamp(9.0, 24.0);
            let fixed = cap.rise(t, 0.0);
            let belfry = if cap.spire() {
                (tip * shoulder).max(ridge + 1.0)
            } else {
                (tip - 0.5 - fixed - stage).max(ridge + 1.0)
            };
            let len = cap.len_for(t, tip - 0.5 - belfry - stage);
            Tower::new(s, z0, t, belfry, stage, len, cap)
        };
        // A tower left unfinished at about `at`.
        let stump = |s: f32, z0: f32, t: f32, at: f32| {
            let belfry = at.max(aisle_top + 9.6);
            Tower::new(s, z0, t, belfry, 7.0, 0.0, Cap::Stump)
        };
        let before_aisles = aisles as f32 * aisle + ow + 0.7 + tw * 0.5;
        // How broad a great church's towers are at the least.
        let broad = narrower
            * match mass {
                Mass::Soaring => rng.range(12.0, 14.0),
                Mass::Middle => rng.range(13.5, 16.0),
                Mass::Broad => rng.range(16.0, 20.0),
            };
        let zin = half - tw * 0.5;
        match west {
            West::Single => {
                let t = (2.0 * half + aw).max(if great { broad + 3.0 } else { 0.0 });
                let tip = tall(cap, &mut rng);
                p.towers = vec![tower(1.0, -t * 0.5, t, tip, cap)];
                p.wb = t;
            }
            West::Twin | West::Lopsided | West::Screen | West::Choir => {
                let broad = if west == West::Choir {
                    broad.min(14.5)
                } else {
                    broad
                };
                let t = before_aisles.max(if great { broad } else { 0.0 });
                let tip = tall(cap, &mut rng);
                p.towers = [-1.0, 1.0]
                    .into_iter()
                    .map(|s| match west {
                        West::Twin => tower(s, zin, t, tip, cap),
                        // (Low, under the crossing's tower.)
                        West::Choir => tower(s, zin, t, tip * 0.55, cap),
                        West::Lopsided if s == done => tower(s, zin, t, tip, cap),
                        West::Lopsided => stump(s, zin, t, ridge * rng.range(0.55, 0.8)),
                        // (A great church's screen runs on across its stumps.)
                        _ if great && !transept => stump(s, zin, t, ridge_n + screen - 7.0),
                        _ => stump(s, zin, t, eaves - 7.5),
                    })
                    .collect();
                p.wb = t;
            }
        }
        if lantern {
            // Lower than a west spire; the tallest thing where there is none.
            let t = 2.0 * half + aw;
            let tip = if matches!(west, West::Screen | West::Choir) {
                tall(over, &mut rng)
                    // (A great church's tallest spire is of its class
                    // wherever it stands.)
                    * if great { 1.0 } else { 0.9 }
            } else {
                ridge
                    + rng.range(0.7, 1.1)
                        * match class {
                            Class::Cathedral => 38.0,
                            Class::Minster => 28.0,
                            Class::Parish => 20.0,
                        }
            };
            let stage = (tip - ridge) * if over.spire() { 0.32 } else { 0.5 };
            let top = ridge + stage.clamp(7.0, 30.0);
            p.crossing = Some(Lantern {
                top,
                len: over.len_for(t, tip - 0.5 - top),
                cap: over,
            });
        }
        if great {
            // From the west front to the east end: a cathedral 140 to 160
            // m, a minster 90 to 120 m.
            let (long, least) = match (minster, mass) {
                (false, Mass::Soaring) => (rng.range(141.0, 143.5), 140.0),
                (false, Mass::Middle) => (rng.range(154.0, 159.0), 140.0),
                (false, Mass::Broad) => (rng.range(162.0, 168.0), 140.0),
                (true, Mass::Soaring) => (rng.range(91.0, 95.0), 90.0),
                (true, Mass::Middle) => (rng.range(100.0, 107.0), 90.0),
                (true, Mass::Broad) => (rng.range(110.0, 118.0), 90.0),
            };
            while p.length() > long && p.nave_bays > 4 {
                p.nave_bays -= 1;
            }
            while p.length() > long && p.choir_bays > 2 {
                p.choir_bays -= 1;
            }
            while p.length() + p.bay <= long || p.length() < least {
                p.nave_bays += 1;
            }
        }
        p
    }

    /// From the west front to the furthest stone of the east end.
    pub fn length(&self) -> f32 {
        self.porch()
            + self.east()
            + match self.east {
                East::Ambulatory => self.side(false) + self.butt,
                East::Apse => self.half + self.aw * 0.5 + self.butt,
                East::Flat => self.ow + self.butt,
            }
    }

    /// How far a west choir stands out before the towers' feet: its
    /// door's outer face (0: the door is in the front itself).
    pub fn porch(&self) -> f32 {
        if self.west == West::Choir {
            self.choir_r() * (PI / 6.0).cos() + self.aw * 0.5
        } else {
            0.0
        }
    }

    /// A west choir's radius: to the middle of its walls.
    fn choir_r(&self) -> f32 {
        self.half - self.tw * 0.5
    }

    /// The top of a west choir's walls.
    fn choir_top(&self) -> f32 {
        (self.spring - 5.0 - self.choir_r() * 0.8).max(FLOOR + 9.0)
    }

    /// A flèche's height over its foot.
    fn fleche_rise(&self) -> f32 {
        let great = match (self.class, self.west) {
            (Class::Parish, _) => return 27.0,
            (_, West::Screen) if self.hall => 2.2,
            (_, West::Screen) => 3.0,
            _ => 2.0,
        };
        27.0 * great
            * match self.class {
                Class::Minster => 0.7,
                _ => 1.0,
            }
    }

    /// What the eye takes in first, in four words: what ends the tallest
    /// tower, the plan, what stands at the west, the stone.
    pub fn classes(&self) -> (Cap, (bool, bool, bool), West, Stone) {
        let tallest = self
            .towers
            .iter()
            .map(|t| (t.top + t.cap.rise(t.side, t.len), t.cap))
            .chain(
                self.crossing
                    .map(|l| (l.top + l.cap.rise(self.half * 2.0, l.len), l.cap)),
            )
            .max_by(|a, c| a.0.total_cmp(&c.0))
            .map_or(Cap::Stump, |t| t.1);
        let plan = (self.hall, self.transept, self.west == West::Choir);
        (tallest, plan, self.west, self.stone)
    }

    /// Whether two churches differ in at least two of those four.
    pub fn differs(&self, o: &Plan) -> bool {
        let (a, c) = (self.classes(), o.classes());
        [a.0 != c.0, a.1 != c.1, a.2 != c.2, a.3 != c.3]
            .iter()
            .filter(|d| **d)
            .count()
            >= 2
    }

    /// How far the church reaches to either side of its middle line.
    pub fn reach(&self) -> f32 {
        let steps = (STEPS - 1) as f32 * TREAD + 1.4 + 0.2;
        let towers = self
            .towers
            .iter()
            .map(|t| t.z0 + t.side + (STAIR_OFF + STAIR_OUT + 0.2).max(self.butt * 0.8))
            .fold(0.0, f32::max);
        let arms = if self.transept {
            self.arm_end() + self.ow * 0.5 + steps
        } else {
            0.0
        };
        (self.side(true) + self.butt).max(towers).max(arms)
    }

    /// Aisles on either side: of the nave, or of the choir.
    fn aisles_of(&self, nave: bool) -> usize {
        if nave { self.aisles } else { 1 }
    }

    /// The outer walls' middle, from the middle line.
    fn mid(&self, nave: bool) -> f32 {
        self.half + self.aisles_of(nave) as f32 * self.aisle + self.ow * 0.5
    }

    /// Where the nave's bay `i` begins (bay 0 starts behind the towers).
    pub fn nave_x(&self, i: usize) -> f32 {
        self.wb + i as f32 * self.bay
    }

    /// The crossing: where it begins and ends (the same place where
    /// there is no transept).
    pub fn crossing(&self) -> (f32, f32) {
        let x = self.nave_x(self.nave_bays);
        (x, x + if self.transept { self.half * 2.0 } else { 0.0 })
    }

    pub fn choir_x(&self, i: usize) -> f32 {
        self.crossing().1 + i as f32 * self.bay
    }

    /// The middle of the apse; a flat east wall's inside.
    pub fn east(&self) -> f32 {
        self.choir_x(self.choir_bays)
    }

    /// The outer walls' outside, from the middle line.
    pub fn side(&self, nave: bool) -> f32 {
        self.mid(nave) + self.ow * 0.5
    }

    /// The transept's end walls' middle, from the middle line.
    pub fn arm_end(&self) -> f32 {
        self.side(true) + self.arm
    }

    /// The corner of the apse's ring number `i`, `r` from its middle.
    fn apse_at(&self, i: usize, r: f32) -> Vec2 {
        let a = -FRAC_PI_2 + i as f32 / self.apse as f32 * PI;
        Vec2::new(self.east() + r * a.cos(), r * a.sin())
    }

    /// The tower whose stair is on side `s`.
    pub fn tower(&self, s: f32) -> Option<&Tower> {
        self.towers.iter().find(|t| t.s == s)
    }

    /// The side of the tallest tower's stair.
    pub fn tallest(&self) -> f32 {
        self.towers
            .iter()
            .max_by(|a, c| a.belfry.total_cmp(&c.belfry))
            .map_or(1.0, |t| t.s)
    }

    /// The highest point of the whole church.
    pub fn tip(&self) -> f32 {
        let over = self.crossing.map_or(0.0, |l| {
            l.top + 0.5 + l.cap.rise(self.half * 2.0 + self.aw, l.len)
        });
        let over = if self.fleche {
            over.max(self.ridge - 1.5 + self.fleche_rise())
        } else {
            over
        };
        self.towers
            .iter()
            .map(Tower::tip)
            .fold(over.max(self.ridge + 1.2), f32::max)
    }

    /// The step of a tower's stair that passes the door of the chamber
    /// over the tower's foot (the stair passes its own door once a turn;
    /// this is the first time it does so above the foot's vault).
    fn chamber_step(&self, t: &Tower) -> usize {
        let above = (self.aisle_top + 0.2 - FLOOR) / t.rise();
        let turns = ((above - 17.0) / STAIR_TURN as f32).ceil().max(0.0) as usize;
        16 + STAIR_TURN * turns
    }

    /// The chamber's floor.
    pub fn chamber(&self, t: &Tower) -> f32 {
        FLOOR + (self.chamber_step(t) + 1) as f32 * t.rise()
    }

    /// Where a walk crosses from the nave to the aisles: the crossing's
    /// middle, or the middle of the nave's last bay.
    fn turn(&self) -> f32 {
        let (c0, c1) = self.crossing();
        if self.transept {
            (c0 + c1) * 0.5
        } else {
            c0 - self.bay * 0.5
        }
    }

    /// A walk through the church: from before its steps through the west
    /// door, down the nave, east along the south aisle (round the
    /// ambulatory where there is one, else to the aisle's end and back),
    /// and west along the north aisle.
    pub fn walk(&self) -> Vec<Vec3> {
        let round = self.half + self.aisle * 0.5;
        let (turn, east) = (self.turn(), self.east());
        let at = |x: f32, z: f32| Vec3::new(x, FLOOR, z);
        let door = -self.porch();
        let mut way = vec![
            Vec3::new(door - 12.0, 0.0, 0.0),
            at(door - 1.0, 0.0),
            at(self.wb + 2.0, 0.0),
            at(turn, 0.0),
            at(turn, round),
        ];
        if self.east == East::Ambulatory {
            way.push(at(east, round));
            for i in (0..=self.apse * 2).rev() {
                let a = -FRAC_PI_2 + i as f32 / (self.apse * 2) as f32 * PI;
                way.push(at(east + round * a.cos(), round * a.sin()));
            }
        } else {
            way.push(at(east - 2.5, round));
            way.push(at(turn, round));
        }
        way.push(at(turn, -round));
        way.push(at(self.wb + 3.0, -round));
        way
    }

    /// The climb of the tower on side `s`: from the nave through the
    /// tower's foot, up the stair, out onto the floor asked for.
    pub fn climb(&self, s: f32, to: Climb) -> Vec<Vec3> {
        let Some(t) = self.tower(s) else {
            return Vec::new();
        };
        let c = t.stair();
        let mut way = vec![
            Vec3::new(t.side * 0.5, FLOOR, 0.0),
            Vec3::new(t.side * 0.5, FLOOR, t.mid()),
            Vec3::new(c.x, FLOOR, c.y - s * 0.9),
        ];
        let door = -s * FRAC_PI_2;
        let step = TAU / STAIR_TURN as f32;
        let (steps, floor) = match to {
            Climb::Belfry => (t.steps, t.belfry),
            Climb::Chamber => (self.chamber_step(t) + 1, self.chamber(t)),
        };
        for k in 0..steps {
            let a = door + (PI / 6.0 + (k as f32 + 0.5) * step) * s;
            way.push(Vec3::new(
                c.x + a.cos() * 1.0,
                FLOOR + (k + 1) as f32 * t.rise(),
                c.y + a.sin() * 1.0,
            ));
        }
        way.push(Vec3::new(c.x, floor, c.y - s * 0.9));
        way.push(Vec3::new(t.side * 0.5, floor, t.mid()));
        way
    }

    /// Every door from outside: the great west door, the door in each
    /// tower's foot, the door in each end of the transept.
    pub fn doors(&self) -> Vec<Door> {
        let mut doors = vec![Door {
            outside: Vec3::new(-self.porch() - 5.0, 0.0, 0.0),
            inside: Vec3::new(self.tw + 1.5, FLOOR, 0.0),
        }];
        if self.west != West::Single {
            for t in &self.towers {
                doors.push(Door {
                    outside: Vec3::new(-5.0, 0.0, t.mid()),
                    inside: Vec3::new(t.side * 0.5, FLOOR, t.mid()),
                });
            }
        }
        if self.transept {
            let (c0, c1) = self.crossing();
            let xm = (c0 + c1) * 0.5;
            for s in [-1.0, 1.0] {
                doors.push(Door {
                    outside: Vec3::new(xm, 0.0, s * (self.arm_end() + 5.0)),
                    inside: Vec3::new(xm, FLOOR, s * (self.arm_end() - 3.0)),
                });
            }
        }
        doors
    }

    /// The rooms of the church, each with a way to it from before the west door.
    pub fn rooms(&self) -> Vec<Room> {
        let (c0, _) = self.crossing();
        let walk = self.walk();
        let part = |n: usize| walk.iter().take(n).copied().collect::<Vec<Vec3>>();
        let side = self.half + self.aisle;
        let mut rooms = vec![Room {
            kind: RoomKind::Nave,
            name: "the nave",
            lo: Vec3::new(self.wb, FLOOR, -self.half),
            hi: Vec3::new(c0, self.apex, self.half),
            way: part(3),
        }];
        if self.east == East::Ambulatory {
            rooms.push(Room {
                kind: RoomKind::Ambulatory,
                name: "the ambulatory",
                lo: Vec3::new(self.east(), FLOOR, -side),
                hi: Vec3::new(self.east() + side, self.aisle_top, side),
                way: part(7 + self.apse),
            });
        } else {
            rooms.push(Room {
                kind: RoomKind::Aisle,
                name: "the south aisle",
                lo: Vec3::new(self.wb, FLOOR, self.half),
                hi: Vec3::new(self.east(), self.aisle_top, side),
                way: part(6),
            });
        }
        rooms.push(Room {
            kind: RoomKind::Aisle,
            name: "the north aisle",
            lo: Vec3::new(self.wb, FLOOR, -side),
            hi: Vec3::new(c0, self.aisle_top, -self.half),
            way: walk.clone(),
        });
        // The towers: the chamber over each foot, and each belfry.
        let entry = part(2);
        for t in &self.towers {
            let (z0, z1) = (t.s * t.z0, t.s * (t.z0 + t.side));
            for (kind, name, to, floor, top) in [
                (
                    RoomKind::TowerChamber,
                    "a tower's chamber",
                    Climb::Chamber,
                    self.chamber(t),
                    t.belfry,
                ),
                (RoomKind::Belfry, "a belfry", Climb::Belfry, t.belfry, t.top),
            ] {
                rooms.push(Room {
                    kind,
                    name,
                    lo: Vec3::new(0.0, floor, z0.min(z1)),
                    hi: Vec3::new(t.side, top, z0.max(z1)),
                    way: entry.iter().copied().chain(self.climb(t.s, to)).collect(),
                });
            }
        }
        rooms
    }

    /// What follows is the church's walling.
    fn walls(&self, b: &mut Builder) {
        match self.stone {
            Stone::Lime => b.of(mat::STONE).tinted(WHITE),
            Stone::Red => b.of(mat::STONE).tinted([172, 96, 74]),
            Stone::Brick => b.of(mat::BRICK).tinted(WHITE),
            Stone::Basalt => b.of(mat::STONE).tinted([82, 80, 98]),
        };
    }

    /// What follows is dressed stone: tracery, pinnacles, string courses
    /// (pale on brick and on basalt).
    fn dress(&self, b: &mut Builder) {
        match self.stone {
            Stone::Red => b.of(mat::STONE).tinted([190, 112, 86]),
            _ => b.of(mat::STONE).tinted(WHITE),
        };
    }

    /// What follows is a vault's web (plastered where the walls are dark).
    fn webs(&self, b: &mut Builder) {
        match self.stone {
            Stone::Brick | Stone::Basalt => plain(b, mat::PLASTER),
            _ => self.walls(b),
        }
    }

    /// What follows is roofing.
    fn roofing(&self, b: &mut Builder) {
        match self.roof {
            Roofing::Lead => b.of(mat::ROOF).tinted(WHITE),
            Roofing::Slate => b.of(mat::ROOF).tinted([74, 70, 96]),
            Roofing::Copper => b.of(mat::ROOF).tinted([98, 158, 118]),
            Roofing::Tile => b.of(mat::TILE).tinted(WHITE),
        };
    }

    /// A window under a vault in a wall `len` long (see
    /// [`Window::under_vault`]): round-headed and narrower in a
    /// Romanesque church, wider in a late one.
    fn window(&self, len: f32, hw: f32, sill: f32, spring: f32, rise: f32, drop: f32) -> Window {
        match self.period {
            Period::Romanesque => Window::round_under(len, hw * 0.6, sill, spring, rise, drop),
            Period::High => Window::under_vault(len, hw, sill, spring, rise, drop),
            Period::Late => Window::under_vault(len, hw * 1.15, sill, spring, rise, drop),
        }
    }

    /// An arch from the floor as wide as `hw` allows whose apex stays under `top`.
    fn opening(&self, x: f32, hw: f32, top: f32, n: usize) -> Vec<Vec2> {
        let hw = hw.min((top - FLOOR - 2.0) / self.point).max(0.5);
        lancet(
            x,
            hw,
            FLOOR - 0.1,
            top - hw * self.point,
            hw * self.point,
            n,
        )
    }

    /// What the church is, in words: its sort (what tells it from
    /// another at a glance).
    pub fn sort(&self) -> String {
        format!(
            "{:?} {:?} {} {:?} {}{}{:?}{} {:?}",
            self.period,
            self.stone,
            match (self.hall, self.transept) {
                (true, _) => "hall",
                (false, true) => "cross",
                (false, false) => "basilica",
            },
            self.west,
            self.towers
                .iter()
                .map(|t| format!("{:?} ", t.cap))
                .collect::<String>(),
            self.crossing
                .map_or(String::new(), |l| format!("over the crossing {:?} ", l.cap)),
            self.east,
            if self.aisles == 2 { " five aisles" } else { "" },
            self.roof,
        )
    }
}

/// Where a climb of a tower ends: the chamber over its foot, or the belfry.
#[derive(Clone, Copy, Debug)]
pub enum Climb {
    Chamber,
    Belfry,
}

/// A wall along the line `a`-`c` on the plan, `thick`, from `y0` to `y1`,
/// with a hole given as metres along it and height above the square.
fn wall(
    b: &mut Builder,
    p: &Plan,
    a: Vec2,
    c: Vec2,
    thick: f32,
    y: (f32, f32),
    hole: &[Vec2],
) -> Frame {
    p.walls(b);
    let f = Frame::wall(up(a, 0.0), up(c, 0.0));
    b.panel(
        &f,
        Vec2::new(0.0, y.0),
        Vec2::new(a.distance(c), y.1),
        hole,
        -thick * 0.5,
        thick * 0.5,
    );
    f
}

/// The same with several holes side by side (in order along the wall).
fn wall_of(
    b: &mut Builder,
    p: &Plan,
    a: Vec2,
    c: Vec2,
    thick: f32,
    y: (f32, f32),
    holes: &[Vec<Vec2>],
) -> Frame {
    if holes.len() < 2 {
        let hole = holes.first().map_or(&[][..], |h| h.as_slice());
        return wall(b, p, a, c, thick, y, hole);
    }
    p.walls(b);
    let f = Frame::wall(up(a, 0.0), up(c, 0.0));
    let span = |h: &[Vec2]| {
        h.iter().fold((f32::MAX, f32::MIN), |(lo, hi), q| {
            (lo.min(q.x), hi.max(q.x))
        })
    };
    let mut from = 0.0;
    for (i, h) in holes.iter().enumerate() {
        let to = holes
            .get(i + 1)
            .map_or(a.distance(c), |next| (span(h).1 + span(next).0) * 0.5);
        b.panel(
            &f,
            Vec2::new(from, y.0),
            Vec2::new(to, y.1),
            h,
            -thick * 0.5,
            thick * 0.5,
        );
        from = to;
    }
    f
}

/// A window's place in its wall.
struct Window {
    hole: Vec<Vec2>,
    x: f32,
    sill: f32,
    hw: f32,
    /// Where its sides end and its head begins, and the head's top.
    spring: f32,
    apex: f32,
}

impl Window {
    /// Upright sides under a pointed arch.
    fn lancet(x: f32, hw: f32, sill: f32, spring: f32, rise: f32) -> Window {
        Window {
            hole: lancet(x, hw, sill, spring, rise, 9),
            x,
            sill,
            hw,
            spring,
            apex: spring + rise.max(hw),
        }
    }

    /// The window in the middle of a wall `len` long under a vault that
    /// springs at `spring` and climbs `rise`: its head keeps `drop` under
    /// the web, whatever its width.
    fn under_vault(len: f32, hw: f32, sill: f32, spring: f32, rise: f32, drop: f32) -> Window {
        let n = 9;
        let hw = hw.min(len * 0.5 - 0.5);
        let head = |x: f32| spring + rise * vault_height(2.0 * x / len) - drop;
        let right = (0..=n).map(|i| hw * (1.0 - i as f32 / n as f32));
        let left = (0..n).rev().map(|i| hw * (1.0 - i as f32 / n as f32));
        let sill = sill.min(head(hw) - 0.6);
        let mut hole = vec![Vec2::new(len * 0.5 + hw, sill)];
        hole.extend(right.map(|x| Vec2::new(len * 0.5 + x, head(x))));
        hole.extend(left.map(|x| Vec2::new(len * 0.5 - x, head(x))));
        hole.push(Vec2::new(len * 0.5 - hw, sill));
        Window {
            hole,
            x: len * 0.5,
            sill,
            hw,
            spring: head(hw),
            apex: head(0.0),
        }
    }

    /// A round-headed window in the same place: all of it stays under the web.
    fn round_under(len: f32, hw: f32, sill: f32, spring: f32, rise: f32, drop: f32) -> Window {
        let edge = |hw: f32| spring + rise * vault_height(2.0 * hw / len) - drop;
        let hw = hw.min((edge(hw) - sill - 0.8).max(0.45));
        let from = (edge(hw) - hw).max(sill + 0.3);
        Window::lancet(len * 0.5, hw, sill, from, hw)
    }
}

/// Counts a church's windows, so each gets its own glass.
pub struct Glazier(u8);

impl Glazier {
    /// The first window of `p`.
    pub fn of(p: &Plan) -> Glazier {
        Glazier(p.seed as u8)
    }

    fn next(&mut self) -> u8 {
        self.0 = self.0.wrapping_mul(73).wrapping_add(41);
        self.0
    }
}

fn circle_bar(b: &mut Builder, f: &Frame, centre: Vec2, r: f32, n: usize, w: f32, d: f32) {
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU;
        pts.push(f.at(centre + Vec2::new(a.cos(), a.sin()) * r, 0.0));
    }
    b.bar(&pts, f.z, w, d, true);
}

fn glaze_pane(
    b: &mut Builder,
    f: &Frame,
    hole: &[Vec2],
    inside: Vec3,
    at: Vec2,
    attrs: [u8; 4],
) -> Vec<Vec3> {
    let mut pane: Vec<Vec3> = hole.iter().map(|&q| f.at(q, 0.0)).collect();
    let flip = f.z.dot(f.o - inside) < 0.0;
    if flip {
        pane.reverse();
    }
    b.of_all(attrs).tinted(WHITE);
    b.mapped(f.moved(at.x, at.y, 0.0), |b| b.face(&pane));
    if flip {
        pane.reverse();
    }
    pane
}

/// Glass and bars of stone in a window. `inside` is any point indoors.
fn glaze(b: &mut Builder, p: &Plan, f: &Frame, w: &Window, inside: Vec3, seed: u8) {
    let pane = glaze_pane(
        b,
        f,
        &w.hole,
        inside,
        Vec2::new(w.x, w.sill),
        [mat::GLASS, seed, 0, (w.hw * 20.0).min(255.0) as u8],
    );
    p.dress(b);
    b.fine(|b| {
        b.bar(&pane, f.z, 0.5, 0.24, true);
        if w.hw < 1.0 || p.period == Period::Romanesque {
            return;
        }
        // Two lights under one head, and an eye between their points.
        let half = w.hw * 0.5;
        let spring = w.spring - 0.15 * w.hw;
        let rise = half * 1.5;
        let curve = arch(half, rise, 6);
        let mut head = Vec::with_capacity(curve.len());
        for side in [-1.0, 1.0] {
            head.clear();
            head.extend(
                curve
                    .iter()
                    .map(|q| f.at(Vec2::new(w.x + side * half + q.x, spring + q.y), 0.0)),
            );
            b.bar(&head, f.z, 0.34, 0.18, false);
        }
        b.bar(
            &[
                f.at(Vec2::new(w.x, w.sill), 0.0),
                f.at(Vec2::new(w.x, spring + 0.1), 0.0),
            ],
            f.z,
            0.34,
            0.2,
            false,
        );
        let r = 0.36 * w.hw;
        let y = (spring + rise * 0.72 + r).min(w.apex - r - 0.3);
        circle_bar(b, f, Vec2::new(w.x, y), r, 14, 0.34, 0.16);
    });
}

/// A pier: plinth, splayed foot, shaft, bell and slab, standing on `foot`
/// and carrying at `top`.
fn pier(b: &mut Builder, p: &Plan, at: Vec2, foot: f32, top: f32, r: f32) {
    p.walls(b);
    let c = up(at, foot);
    let turn = FRAC_PI_8;
    b.column(c, r * 1.4, 0.45, 8, turn);
    b.taper(
        &ring(c + Vec3::Y * 0.45, r * 1.4, 8, turn),
        &ring(c + Vec3::Y * 0.8, r, 8, turn),
    );
    b.column(c + Vec3::Y * 0.8, r, top - foot - 1.55, 8, turn);
    let k = up(at, top - 0.75);
    b.taper(
        &ring(k, r, 8, turn),
        &ring(k + Vec3::Y * 0.5, r * 1.32, 8, turn),
    );
    b.column(k + Vec3::Y * 0.5, r * 1.38, 0.25, 8, turn);
}

/// The corners of the bay from `x.0` to `x.1` and from `z.0` to `z.1`,
/// given round it as [`vault`] takes them.
fn bay(x: (f32, f32), z: (f32, f32)) -> [Vec2; 4] {
    [
        Vec2::new(x.0, z.0),
        Vec2::new(x.1, z.0),
        Vec2::new(x.1, z.1),
        Vec2::new(x.0, z.1),
    ]
}

/// A rib vault over four corners (given round the bay): four webs, the
/// diagonal ribs, and an arch across each of the sides named in `arches`.
fn vault(
    b: &mut Builder,
    p: &Plan,
    corners: [Vec2; 4],
    spring: f32,
    rise: f32,
    arches: [bool; 4],
    big: f32,
) {
    let key = corners.iter().sum::<Vec2>() * 0.25;
    for (i, &a) in corners.iter().enumerate() {
        let c = corners.get((i + 1) % 4).copied().unwrap_or(a);
        p.webs(b);
        b.web(key, a, c, spring, rise, 6);
        p.walls(b);
        b.fine(|b| {
            b.rib(a, key, spring, rise, 0.3 * big, 0.36 * big);
            if arches.get(i).copied().unwrap_or(false) {
                let mid = (a + c) * 0.5;
                b.rib(a, mid, spring, rise, 0.5 * big, 0.55 * big);
                b.rib(c, mid, spring, rise, 0.5 * big, 0.55 * big);
            }
        });
    }
}

/// How a buttress ends.
#[derive(Clone, Copy)]
enum Butt {
    /// A weathered top at this height, back to the wall.
    Plain(f32),
    /// Its pier rises past the aisle roof and arches lean from it onto
    /// the high wall, `back` behind the buttress's own wall; `mid`: a
    /// pier between (over the arcade that parts two aisles), this far back.
    Flyer { back: f32, mid: Option<f32> },
}

/// A buttress on a wall at `at` (the wall's middle line, the wall `face`
/// thick from there), standing out along `out`.
fn buttress(b: &mut Builder, p: &Plan, at: Vec2, out: Vec2, face: f32, kind: Butt) {
    p.walls(b);
    let z = up(out, 0.0);
    let f = Frame {
        o: up(at, 0.0),
        x: Vec3::Y.cross(z),
        y: Vec3::Y,
        z,
    };
    let (hw, deep) = (p.butt * 0.28, face + p.butt);
    let slab = |d0: f32, d1: f32, y: f32, hw: f32| {
        [
            f.at(Vec2::new(-hw, y), d0),
            f.at(Vec2::new(hw, y), d0),
            f.at(Vec2::new(hw, y), d1),
            f.at(Vec2::new(-hw, y), d1),
        ]
    };
    let (back, mid) = match kind {
        Butt::Plain(top) => {
            let low = top - 2.4;
            b.block_in(&f, Vec3::new(-hw, -0.5, 0.0), Vec3::new(hw, low, deep));
            b.taper(&slab(0.0, deep, low, hw), &slab(0.0, face + 0.2, top, hw));
            if p.period == Period::Late {
                p.dress(b);
                b.cone(
                    &slab(deep - 1.3, deep - 0.1, low, hw * 0.8),
                    f.at(Vec2::new(0.0, low + 4.2), deep - 0.7),
                );
            }
            return;
        }
        Butt::Flyer { back, mid } => (back, mid),
    };
    let low = p.aisle_top - 1.0;
    b.block_in(&f, Vec3::new(-hw, -0.5, 0.0), Vec3::new(hw, low, deep));
    let top = p.spring + 0.4;
    let pw = hw * 0.88;
    b.block_in(
        &f,
        Vec3::new(-pw, low, face + 0.9),
        Vec3::new(pw, top, deep - 0.2),
    );
    p.dress(b);
    b.cone(
        &slab(face + 0.9, deep - 0.2, top, pw),
        f.at(Vec2::new(0.0, top + 5.0), (face + 0.7 + deep) * 0.5),
    );
    p.walls(b);
    // The flyers: straight on top, an arc beneath, from the high wall down to the pier.
    let (at_wall, at_pier) = (-back, face + 0.9);
    for tier in 0..p.flyers.max(1) {
        let drop = tier as f32 * 3.6;
        let line = |t: f32| {
            let d = at_wall + (at_pier - at_wall) * t;
            let y = p.spring + 2.4 - drop - 2.1 * t;
            let deep = if tier == 0 {
                0.7 + 3.0 * (1.0 - (1.0 - t * t).max(0.0).sqrt())
            } else {
                0.5 + 1.9 * (1.0 - (1.0 - t * t).max(0.0).sqrt())
            };
            (d, y, y - deep)
        };
        let n = 8;
        for i in 0..n {
            let (d0, y0, l0) = line(i as f32 / n as f32);
            let (d1, y1, l1) = line((i + 1) as f32 / n as f32);
            b.prism(
                &[
                    f.at(Vec2::new(-0.35, l0), d0),
                    f.at(Vec2::new(-0.35, l1), d1),
                    f.at(Vec2::new(-0.35, y1), d1),
                    f.at(Vec2::new(-0.35, y0), d0),
                ],
                f.x * 0.7,
            );
        }
    }
    if let Some(m) = mid {
        b.block_in(
            &f,
            Vec3::new(-0.6, p.aisle_top - 0.5, -m - 0.8),
            Vec3::new(0.6, p.spring, -m + 0.8),
        );
        p.dress(b);
        b.cone(
            &slab(-m - 0.8, -m + 0.8, p.spring, 0.6),
            f.at(Vec2::new(0.0, p.spring + 4.0), -m),
        );
        p.walls(b);
    }
    // The strip of wall the flyer lands on, and its pinnacle.
    b.block_in(
        &f,
        Vec3::new(-0.5, p.lean_top - 0.5, at_wall - 0.2),
        Vec3::new(0.5, p.eaves + 0.3, at_wall + 0.7),
    );
    p.dress(b);
    b.cone(
        &slab(at_wall - 0.2, at_wall + 0.7, p.eaves + 0.3, 0.5),
        f.at(Vec2::new(0.0, p.eaves + 3.6), at_wall + 0.25),
    );
}

/// The buttress an aisle's outer wall has at a bay line.
fn aisle_butt(p: &Plan, nave: bool) -> Butt {
    if p.hall {
        Butt::Plain(p.eaves - 0.4)
    } else if p.flyers == 0 {
        Butt::Plain(p.aisle_top + 1.4)
    } else {
        let n = p.aisles_of(nave);
        Butt::Flyer {
            back: n as f32 * p.aisle + p.ow * 0.5 - p.aw * 0.5,
            mid: (n == 2).then_some(p.aisle + p.ow * 0.5),
        }
    }
}

/// A slab of aisle roof between the high wall and the outer wall, over
/// the plan line `a`-`c` (on the high wall's outside) and `a2`-`c2` (past
/// the outer wall).
fn lean_to(b: &mut Builder, p: &Plan, inner: (Vec2, Vec2), outer: (Vec2, Vec2)) {
    p.roofing(b);
    b.prism(
        &[
            up(inner.0, p.lean_top),
            up(inner.1, p.lean_top),
            up(outer.1, p.aisle_top + 0.1),
            up(outer.0, p.aisle_top + 0.1),
        ],
        Vec3::Y * -0.3,
    );
}

/// Stairs from the square up to a door: `f` stands at the door's foot on
/// the wall's outside, facing out.
fn steps(b: &mut Builder, p: &Plan, f: &Frame, half_width: f32) {
    p.dress(b);
    let rise = FLOOR / STEPS as f32;
    for k in 1..=STEPS {
        b.block_in(
            f,
            Vec3::new(
                -half_width,
                (k - 1) as f32 * rise - if k == 1 { 0.4 } else { 0.0 },
                0.0,
            ),
            Vec3::new(
                half_width,
                k as f32 * rise,
                (STEPS - k) as f32 * TREAD + 1.4,
            ),
        );
    }
}

/// A flame, and the light it gives as far as `radius` (none at 0: a
/// flame among others that share one light).
fn flame(b: &mut Builder, at: Vec3, size: f32, radius: f32) {
    plain(b, mat::GLOW);
    b.fine(|b| {
        b.cone(&ring(at, size * 0.5, 4, 0.0), at + Vec3::Y * size * 2.2);
    });
    if radius > 0.0 {
        b.light(at + Vec3::Y * size, FLAME, radius);
    }
}

/// A lantern on an iron arm `arm` long, out from the point `wall` of a wall that faces `out`.
fn lantern(b: &mut Builder, wall: Vec3, out: Vec3, arm: f32, radius: f32) {
    let end = wall + out * arm;
    plain(b, mat::IRON);
    b.fine(|b| {
        b.bar(&[wall - out * 0.05, end], Vec3::Y, 0.06, 0.06, false);
        b.bar(&[end, end - Vec3::Y * 0.2], out, 0.04, 0.04, false);
        b.of(mat::GLOW);
        b.column(end - Vec3::Y * 0.56, 0.13, 0.36, 4, 0.0);
    });
    b.light(end - Vec3::Y * 0.4 + out * 0.15, FLAME * 1.3, radius);
}

/// How a nave is lit at night: a corona every `every` bays, hung `high`
/// over its floor, of `candles` candles, and candle stands in the bays
/// between, each burning as `stand` flames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NaveLight {
    pub every: usize,
    pub high: f32,
    pub candles: usize,
    pub stand: f32,
}

impl NaveLight {
    /// Coronas as low as real ones, clear of heads, in every other bay, of
    /// six candles (the most that leave the nave's night dark: see
    /// cathedra's night test); a stand as one flame.
    pub const RULE: NaveLight = NaveLight {
        every: 2,
        high: 3.8,
        candles: 6,
        stand: 1.0,
    };
}

/// The light each of a corona's candles gives, of a flame's (a ring of
/// twelve once burnt as 1.6 flames).
const PER_CANDLE: f32 = 1.6 / 12.0;

/// How high a sconce's top stands over the floor it lights: about eye
/// height, against its wall where no one walks.
pub const SCONCE: f32 = 1.75;

/// How far beside an opening's edge a sconce's plate stands: a sconce is
/// never in an opening's span.
pub const BESIDE: f32 = 0.3;

/// Where along a wall a sconce stands beside the opening `hole` (in the
/// wall's frame: along it, up it): past its right edge by the plate's
/// half and `BESIDE`.
pub fn beside(hole: &[Vec2]) -> f32 {
    hole.iter().map(|p| p.x).fold(f32::MIN, f32::max) + PLATE + BESIDE
}

/// A sconce's plate's half width.
const PLATE: f32 = 0.1;

/// Where along a wall of length `len` with openings `holes`, whose ends
/// lie `end` deep in the walls across it, a sconce's plate hangs clear of
/// every opening by `BESIDE`: at the wall's middle, or beside one of its
/// openings, or nowhere.
fn clear_of(holes: &[Vec<Vec2>], len: f32, end: f32) -> Option<f32> {
    let spans: Vec<(f32, f32)> = holes
        .iter()
        .map(|h| {
            h.iter().fold((f32::MAX, f32::MIN), |(lo, hi), q| {
                (lo.min(q.x), hi.max(q.x))
            })
        })
        .collect();
    let gap = PLATE + BESIDE;
    std::iter::once(len * 0.5)
        .chain(spans.iter().flat_map(|&(lo, hi)| [hi + gap, lo - gap]))
        .find(|&u| {
            u - PLATE >= end
                && u + PLATE <= len - end
                && spans
                    .iter()
                    .all(|&(lo, hi)| u + gap <= lo + 1e-3 || u - gap >= hi - 1e-3)
        })
}

/// A sconce in a tower's stage (`tower_stage`'s walls, `side` long and
/// `w` thick, with `holes`), on the first wall with room for one clear of
/// its openings, east first, facing the stage's middle `mid`.
fn stage_sconce(
    b: &mut Builder,
    frames: &[Frame; 4],
    holes: [&[Vec<Vec2>]; 4],
    (side, w): (f32, f32),
    mid: Vec2,
    floor: f32,
) {
    // (West and east run the tower's side, into the walls across them;
    // inner and outer between those walls' inner faces.)
    for (i, len, end) in [
        (1, side, w),
        (2, side - 2.0 * w, 0.0),
        (3, side - 2.0 * w, 0.0),
        (0, side, w),
    ] {
        let (Some(f), Some(h)) = (frames.get(i), holes.get(i)) else {
            continue;
        };
        let Some(u) = clear_of(h, len, end) else {
            continue;
        };
        let face = [-0.5f32, 0.5]
            .map(|k| f.at(Vec2::new(u, 0.0), k * w))
            .into_iter()
            .min_by(|a, c| {
                Vec2::new(a.x, a.z)
                    .distance_squared(mid)
                    .total_cmp(&Vec2::new(c.x, c.z).distance_squared(mid))
            });
        let Some(wall) = face else {
            continue;
        };
        let out = (up(mid, 0.0) - wall).with_y(0.0).normalize_or(Vec3::X);
        let out = if f.z.dot(out) > 0.0 { f.z } else { -f.z };
        sconce(b, wall, out, floor, 12.0);
        return;
    }
}

/// A sconce on the wall whose face is at `wall` and looks `out` (level):
/// an iron plate on the wall, and on it, close against the wall, a lantern
/// of glass from `SCONCE` - 0.3 to `SCONCE` over `floor`, its light in the
/// middle of its glass (what glows casts no shadow). The plate is solid,
/// as a wall's fittings are: one stops at it; the glass is a small thing
/// on it.
pub fn sconce(b: &mut Builder, wall: Vec3, out: Vec3, floor: f32, radius: f32) {
    // (A fitting indoors: it is the inside's, and comes in with it.)
    let was = b.inner_now();
    b.inner(true);
    let at = Vec3::new(wall.x, floor, wall.z);
    let side = Vec3::Y.cross(out).normalize_or(Vec3::X);
    b.of(mat::IRON).tinted([70, 70, 76]);
    let y = at + Vec3::Y * (SCONCE - 0.45);
    b.prism(
        &[
            y - side * 0.1 - out * 0.02,
            y + side * 0.1 - out * 0.02,
            y + side * 0.1 + out * 0.04,
            y - side * 0.1 + out * 0.04,
        ],
        Vec3::Y * 0.45,
    );
    b.of(mat::GLOW).tinted(WHITE);
    let glass = at + out * 0.14;
    b.fine(|b| b.column(glass + Vec3::Y * (SCONCE - 0.32), 0.08, 0.28, 4, 0.0));
    b.light(glass + Vec3::Y * (SCONCE - 0.18), FLAME * 1.3, radius);
    b.inner(was);
}

/// An iron stand with a candle, on the floor at `at`.
fn candle_stand(b: &mut Builder, at: Vec3, radius: f32, flames: f32) {
    // A candelabrum: three candles in pans on short arms round an open
    // middle (one candle on the stem would shadow the floor round the
    // stand with its own body). Their light, together, is `flames`
    // flames'.
    const ARMS: usize = 3;
    const REACH: f32 = 0.22;
    let was = b.inner_now();
    b.inner(true);
    plain(b, mat::IRON);
    b.column(at, 0.22, 0.06, 6, 0.0);
    b.column(at, 0.035, 1.2, 4, 0.0);
    let top = at + Vec3::Y * 1.2;
    for k in 0..ARMS {
        let a = TAU * k as f32 / ARMS as f32;
        let pan = top + Vec3::new(a.cos(), 0.0, a.sin()) * REACH;
        plain(b, mat::IRON);
        b.fine(|b| {
            b.bar(&[top, pan], Vec3::Y, 0.03, 0.03, false);
            b.column(pan, 0.06, 0.03, 6, 0.0);
        });
        plain(b, mat::WAX);
        b.fine(|b| b.column(pan + Vec3::Y * 0.03, 0.03, 0.26, 5, 0.0));
        // Each candle its own light, a third of a flame's: one light in
        // the middle would throw the candles' shadows across the floor
        // round the stand, as spokes.
        plain(b, mat::GLOW);
        let tip = pan + Vec3::Y * 0.29;
        b.fine(|b| b.cone(&ring(tip, 0.035, 4, 0.0), tip + Vec3::Y * 0.15));
        b.light(tip + Vec3::Y * 0.07, FLAME * flames / ARMS as f32, radius);
    }
    b.inner(was);
}

/// A ring of candles hung from the vault over `at` (the ring's middle).
fn corona(b: &mut Builder, at: Vec3, from: f32, candles: usize) {
    let was = b.inner_now();
    b.inner(true);
    plain(b, mat::IRON);
    b.fine(|b| {
        let hoop = ring(at, 1.5, candles, 0.0);
        b.bar(&hoop, Vec3::Y, 0.12, 0.08, true);
        b.bar(
            &[at + Vec3::Y * 1.6, Vec3::new(at.x, from, at.z)],
            Vec3::X,
            0.05,
            0.05,
            false,
        );
        for &p in &hoop {
            b.bar(&[p, at + Vec3::Y * 1.6], Vec3::Y, 0.03, 0.03, false);
        }
        b.of(mat::GLOW);
        for &p in &hoop {
            b.cone(&ring(p + Vec3::Y * 0.06, 0.05, 4, 0.0), p + Vec3::Y * 0.3);
        }
    });
    // Its light is its candles': a candle's share each.
    b.light(
        at + Vec3::Y * 0.3,
        FLAME * candles as f32 * PER_CANDLE,
        17.0,
    );
    b.inner(was);
}

/// One bay of the long body on side `s`: the arcade and the wall over it,
/// the aisles' vaults (and the arcade between two), the outer wall with
/// its window, the aisle roof.
fn body_bay(b: &mut Builder, p: &Plan, x0: f32, x1: f32, s: f32, nave: bool, glass: &mut Glazier) {
    let len = x1 - x0;
    let n = p.aisles_of(nave);
    let inside = Vec3::new((x0 + x1) * 0.5, FLOOR + 2.0, 0.0);
    let (a, c) = (Vec2::new(x0, s * p.half), Vec2::new(x1, s * p.half));
    let arc = len * 0.5 - p.pier;
    let low_rise = p.aisle_apex - p.arcade_spring;
    if p.hall {
        // One tall arch from pier to pier, under the vaults on either side.
        let open = Window::under_vault(len, arc, FLOOR - 0.1, p.spring, p.apex - p.spring, 0.5);
        wall(b, p, a, c, p.aw, (FLOOR - 0.3, p.eaves), &open.hole);
    } else {
        // The arcade, and the high wall on it with its clerestory window.
        let split = p.arcade_apex + 0.8;
        let arcade = lancet(
            len * 0.5,
            arc,
            FLOOR - 0.1,
            p.arcade_spring,
            p.arcade_apex - p.arcade_spring,
            9,
        );
        wall(b, p, a, c, p.aw, (FLOOR - 0.3, split), &arcade);
        let high = p.window(len, len * 0.33, p.sill, p.spring, p.apex - p.spring, 0.8);
        let f = wall(b, p, a, c, p.aw, (split, p.eaves), &high.hole);
        glaze(b, p, &f, &high, inside, glass.next());
        // The blind arcade between them: four small arches a bay.
        p.dress(b);
        b.fine(|b| {
            let face = f.moved(0.0, 0.0, -s * (p.aw * 0.5 + 0.09));
            let (y0, y1) = (split + 0.3, p.sill - 0.4);
            let w = (len - 1.2) / 4.0;
            for k in 0..4 {
                let x = 0.6 + k as f32 * w;
                b.panel(
                    &face,
                    Vec2::new(x, y0),
                    Vec2::new(x + w, y1),
                    &lancet(
                        x + w * 0.5,
                        w * 0.5 - 0.16,
                        y0 + 0.25,
                        y1 - w * 0.75 - 0.2,
                        w * 0.62,
                        5,
                    ),
                    -0.09,
                    0.09,
                );
            }
        });
        // The arcade between two aisles.
        for k in 1..n {
            let z = s * (p.half + k as f32 * p.aisle);
            wall(
                b,
                p,
                Vec2::new(x0, z),
                Vec2::new(x1, z),
                p.aw * 0.8,
                (FLOOR - 0.3, p.aisle_top),
                &arcade,
            );
        }
    }
    // The outer wall and its window.
    let mid = p.mid(nave);
    let low = p.window(
        len,
        len * 0.27,
        FLOOR + if p.hall { 4.0 } else { 3.0 },
        p.arcade_spring,
        low_rise,
        0.8,
    );
    let f = wall(
        b,
        p,
        Vec2::new(x0, s * mid),
        Vec2::new(x1, s * mid),
        p.ow,
        (-0.5, p.aisle_top),
        &low.hole,
    );
    glaze(b, p, &f, &low, inside, glass.next());
    for k in 0..n {
        let z0 = s * (p.half + k as f32 * p.aisle);
        let z1 = if k + 1 == n {
            s * mid
        } else {
            s * (p.half + (k + 1) as f32 * p.aisle)
        };
        vault(
            b,
            p,
            bay((x0, x1), (z0, z1)),
            p.arcade_spring,
            low_rise,
            [false, true, false, true],
            1.0,
        );
    }
    if !p.hall {
        let (hi, lo) = (s * (p.half + p.aw * 0.5), s * (p.side(nave) + 0.35));
        lean_to(
            b,
            p,
            (Vec2::new(x0, hi), Vec2::new(x1, hi)),
            (Vec2::new(x0, lo), Vec2::new(x1, lo)),
        );
    }
}

/// A shaft up the high wall from a pier's slab to the vault's springing.
fn respond(b: &mut Builder, p: &Plan, at: Vec2, toward: Vec2) {
    if p.hall {
        return;
    }
    p.walls(b);
    b.fine(|b| {
        let c = at + toward * (p.aw * 0.5 + 0.05);
        b.column(
            up(c, p.arcade_spring),
            0.26,
            p.spring - p.arcade_spring,
            6,
            0.0,
        );
        b.taper(
            &ring(up(c, p.spring - 0.4), 0.26, 6, 0.0),
            &ring(up(c, p.spring), 0.5, 6, 0.0),
        );
    });
}

/// The long body from `x0` on in `bays` bays, both sides, with the high
/// vault. Piers stand at every bay line but the first.
fn body(
    b: &mut Builder,
    p: &Plan,
    x0: f32,
    bays: usize,
    nave: bool,
    glass: &mut Glazier,
    last_pier: bool,
) {
    let n = p.aisles_of(nave);
    for i in 0..bays {
        let (xa, xb) = (x0 + i as f32 * p.bay, x0 + (i + 1) as f32 * p.bay);
        for s in [-1.0, 1.0] {
            body_bay(b, p, xa, xb, s, nave, glass);
            if i + 1 < bays || last_pier {
                let at = Vec2::new(xb, s * p.half);
                pier(b, p, at, FLOOR, p.arcade_spring, p.pier);
                respond(b, p, at, Vec2::new(0.0, -s));
                for k in 1..n {
                    let at = Vec2::new(xb, s * (p.half + k as f32 * p.aisle));
                    pier(b, p, at, FLOOR, p.arcade_spring, p.pier * 0.8);
                }
            }
            if i + 1 < bays {
                buttress(
                    b,
                    p,
                    Vec2::new(xb, s * p.mid(nave)),
                    Vec2::new(0.0, s),
                    p.ow * 0.5,
                    aisle_butt(p, nave),
                );
            }
        }
        vault(
            b,
            p,
            bay((xa, xb), (-p.half, p.half)),
            p.spring,
            p.apex - p.spring,
            [false, true, false, true],
            1.0,
        );
        // Light: a ring of candles in every other bay, a stand by every other pier.
        let floor = Vec3::new((xa + xb) * 0.5, FLOOR, 0.0);
        let lit = p.nave_light;
        if i % lit.every.max(1) == 0 {
            corona(b, floor + Vec3::Y * lit.high, p.apex, lit.candles);
        } else {
            for s in [-1.0, 1.0] {
                candle_stand(
                    b,
                    Vec3::new(xa + 1.5, FLOOR, s * (p.half - 1.6)),
                    9.0,
                    lit.stand,
                );
            }
        }
    }
}

/// The end of an aisle (or of two) on side `s`: a wall across at `x`
/// with a window to each aisle, and the half gable under the aisle roof.
fn aisle_end(
    b: &mut Builder,
    p: &Plan,
    x: f32,
    s: f32,
    (nave, from, windows): (bool, f32, bool),
    glass: &mut Glazier,
    inside: Vec3,
) {
    let n = p.aisles_of(nave);
    let side = p.side(nave);
    for k in 0..n {
        let zi = (p.half + k as f32 * p.aisle).max(from);
        let zo = if k + 1 == n {
            side
        } else {
            p.half + (k + 1) as f32 * p.aisle
        };
        let len = zo - zi;
        if len < 0.6 {
            continue;
        }
        let (a, c) = (Vec2::new(x, s * zi), Vec2::new(x, s * zo));
        if windows && len > 3.2 {
            let w = p.window(
                len,
                len * 0.25,
                FLOOR + 3.0,
                p.arcade_spring,
                p.aisle_apex - p.arcade_spring,
                1.0,
            );
            let f = wall(b, p, a, c, p.ow, (-0.5, p.aisle_top), &w.hole);
            glaze(b, p, &f, &w, inside, glass.next());
        } else {
            wall(b, p, a, c, p.ow, (-0.5, p.aisle_top), &[]);
        }
    }
    if !p.hall && side - from > 0.6 {
        let zi = p.half.max(from);
        p.walls(b);
        b.prism(
            &[
                Vec3::new(x - p.ow * 0.5, p.aisle_top, s * zi),
                Vec3::new(x - p.ow * 0.5, p.aisle_top, s * side),
                Vec3::new(
                    x - p.ow * 0.5,
                    p.aisle_top + (p.lean_top - p.aisle_top) * (side - zi) / (side - p.half),
                    s * zi,
                ),
            ],
            Vec3::X * p.ow,
        );
    }
}

/// A tower's four walls between two heights, each with the holes given
/// for it (west, east, inner, outer; metres along the wall from its
/// western or inner end, and height). Gives the four walls' frames.
fn tower_stage(
    b: &mut Builder,
    p: &Plan,
    t: &Tower,
    y: (f32, f32),
    holes: [&[Vec<Vec2>]; 4],
) -> [Frame; 4] {
    let (s, w) = (t.s, p.tw);
    let (z0, z1) = (s * t.z0, s * (t.z0 + t.side));
    let [west, east, inner, outer] = holes;
    let (west_x, east_x) = (w * 0.5, t.side - w * 0.5);
    let (in_z, out_z) = (z0 + s * w * 0.5, z1 - s * w * 0.5);
    [
        (Vec2::new(west_x, z0), Vec2::new(west_x, z1), west),
        (Vec2::new(east_x, z0), Vec2::new(east_x, z1), east),
        (Vec2::new(w, in_z), Vec2::new(t.side - w, in_z), inner),
        (Vec2::new(w, out_z), Vec2::new(t.side - w, out_z), outer),
    ]
    .map(|(a, c, holes)| wall_of(b, p, a, c, w, y, holes))
}

/// What a tower ends in: a slab on its walls at `y0`, and the cap on it.
fn cap(b: &mut Builder, p: &Plan, mid: Vec2, t: f32, y0: f32, len: f32, kind: Cap) {
    p.walls(b);
    let h = t * 0.5;
    let e = h + 0.3;
    b.block(
        up(mid - Vec2::splat(e), y0),
        up(mid + Vec2::splat(e), y0 + 0.5),
    );
    let top = y0 + 0.5;
    let c = up(mid, top);
    let tip = up(mid, top + kind.rise(t, len));
    let corners = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]
        .map(|(x, z)| mid + Vec2::new(x, z) * (h - t * 0.06));
    let pinnacle = |b: &mut Builder, at: Vec2, r: f32, shaft: f32, point: f32| {
        b.column(up(at, top), r, shaft, 4, FRAC_PI_4);
        b.cone(
            &ring(up(at, top + shaft), r * 1.2, 4, FRAC_PI_4),
            up(at, top + shaft + point),
        );
    };
    let parapet = |b: &mut Builder| {
        for (lo, hi) in [
            (Vec2::new(-e, -e), Vec2::new(e, -e + 0.4)),
            (Vec2::new(-e, e - 0.4), Vec2::new(e, e)),
            (Vec2::new(-e, -e + 0.4), Vec2::new(-e + 0.4, e - 0.4)),
            (Vec2::new(e - 0.4, -e + 0.4), Vec2::new(e, e - 0.4)),
        ] {
            b.block(up(mid + lo, top), up(mid + hi, top + 1.3));
        }
    };
    // A gable of stone on the face toward `out`, `g` high.
    let gable = |b: &mut Builder, out: Vec2, g: f32| {
        let along = out.perp();
        let foot = mid + out * (e - 0.35);
        b.prism(
            &[
                up(foot - along * e, top),
                up(foot + along * e, top),
                up(foot, top + g + 0.3),
            ],
            up(out, 0.0) * 0.45,
        );
    };
    let eight = h / FRAC_PI_8.cos();
    match kind {
        Cap::Stone => {
            b.cone(&ring(c, eight - 0.25, 8, FRAC_PI_8), tip);
            p.dress(b);
            for at in corners {
                pinnacle(b, at, t * 0.085, t * 0.25, t * 0.75);
            }
        }
        Cap::Openwork => {
            let stage = (tip.y - top) * 0.26;
            let r = eight - 0.8;
            p.dress(b);
            for q in ring(c, r, 8, FRAC_PI_8) {
                b.column(q, 0.6, stage, 4, FRAC_PI_4);
            }
            b.column(c, r * 0.3, stage, 8, FRAC_PI_8);
            for at in corners {
                pinnacle(b, at, t * 0.085, stage * 0.8, stage * 0.9);
            }
            p.walls(b);
            let foot = c + Vec3::Y * stage;
            b.column(foot, r + 0.6, 0.5, 8, FRAC_PI_8);
            let base = ring(foot + Vec3::Y * 0.5, r + 0.3, 8, FRAC_PI_8);
            b.cone(&base, tip);
            p.dress(b);
            b.fine(|b| {
                for q in base {
                    let side = (q - foot).with_y(0.0).normalize_or(Vec3::X);
                    b.bar(&[q, tip], side, 0.4, 0.4, false);
                }
            });
        }
        Cap::Needle => {
            parapet(b);
            b.column(c, t * 0.36, t * 0.3, 8, FRAC_PI_8);
            for at in corners {
                b.column(up(at, top), t * 0.08, t * 0.45, 6, 0.0);
            }
            p.roofing(b);
            b.cone(
                &ring(c + Vec3::Y * t * 0.3, t * 0.36 + 0.3, 8, FRAC_PI_8),
                tip,
            );
            for at in corners {
                b.cone(
                    &ring(up(at, top + t * 0.45), t * 0.1, 6, 0.0),
                    up(at, top + t * 0.85),
                );
            }
        }
        Cap::Helm => {
            let g = t * 0.75;
            for out in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                gable(b, out, g);
            }
            p.roofing(b);
            b.prism(
                &[
                    up(mid + Vec2::new(-e, -e), top),
                    up(mid + Vec2::new(e, -e), top),
                    up(mid + Vec2::new(0.0, -e), top + g),
                ],
                Vec3::Z * 2.0 * e,
            );
            b.prism(
                &[
                    up(mid + Vec2::new(-e, -e), top),
                    up(mid + Vec2::new(-e, e), top),
                    up(mid + Vec2::new(-e, 0.0), top + g),
                ],
                Vec3::X * 2.0 * e,
            );
            b.cone(&ring(c + Vec3::Y * g * 0.45, e, 4, 0.0), tip);
        }
        Cap::Lantern => {
            parapet(b);
            let (r, stage) = (t * 0.34, t * 0.6);
            p.dress(b);
            for q in ring(c, r, 8, FRAC_PI_8) {
                b.column(q, 0.5, stage, 4, FRAC_PI_4);
            }
            b.column(c, r * 0.35, stage, 8, FRAC_PI_8);
            b.column(c + Vec3::Y * stage, r + 0.6, 0.4, 8, FRAC_PI_8);
            p.roofing(b);
            let c1 = c + Vec3::Y * (stage + 0.4);
            let (c2, c3) = (c1 + Vec3::Y * t * 0.22, c1 + Vec3::Y * t * 0.55);
            let r1 = ring(c1, r + 0.3, 8, FRAC_PI_8);
            let r2 = ring(c2, (r + 0.3) * 1.22, 8, FRAC_PI_8);
            let r3 = ring(c3, r * 0.35, 8, FRAC_PI_8);
            b.taper(&r1, &r2);
            b.taper(&r2, &r3);
            b.cone(&r3, tip);
        }
        Cap::Saddle => {
            let g = t * 0.9 - 0.3;
            gable(b, Vec2::X, g);
            gable(b, -Vec2::X, g);
            p.roofing(b);
            b.prism(
                &[
                    up(mid + Vec2::new(-e, -e), top),
                    up(mid + Vec2::new(-e, e), top),
                    up(mid + Vec2::new(-e, 0.0), top + g),
                ],
                Vec3::X * 2.0 * e,
            );
        }
        Cap::Stump => {
            parapet(b);
            p.roofing(b);
            b.cone(&ring(c, h * 1.3, 4, FRAC_PI_4), tip);
        }
    }
}

/// One west tower with its stair turret.
fn tower(b: &mut Builder, p: &Plan, tw: &Tower, glass: &mut Glazier, alone: bool) {
    let (s, t, w) = (tw.s, tw.side, p.tw);
    let (z0, z1) = (s * tw.z0, s * (tw.z0 + t));
    let mid = Vec2::new(t * 0.5, tw.mid());
    let single = p.west == West::Single;
    let ground = p.aisle_top;
    let room = t - 2.0 * w;
    let centre = up(mid, FLOOR + 2.0);
    // The foot: a door from the square, arches to the aisles and the
    // nave, a door to the stair, all under the room's vault.
    let under = (ground - 2.0).min(FLOOR + 5.5 + room * 0.75);
    let low = (ground - 2.0).min(FLOOR + 9.0);
    let to_stair = vec![lancet(room * 0.5, 0.6, FLOOR - 0.1, FLOOR + 1.9, 0.7, 5)];
    let (door, east, inner) = if single {
        let hw = (room * 0.5 - 0.6).min(3.2).min(t * 0.5 - 3.6).max(1.0);
        (
            p.opening(t * 0.5, hw, low, 9),
            // Into the nave, unless it stands alone.
            if alone {
                Vec::new()
            } else {
                vec![p.opening(t * 0.5, p.half - 1.4, under, 10)]
            },
            Vec::new(),
        )
    } else {
        let arches = (0..p.aisles)
            .map(|k| {
                let at = p.half + (k as f32 + 0.5) * p.aisle - tw.z0;
                let hw = (p.aisle * 0.5 - 0.7)
                    .min(at - w - 0.2)
                    .min(t - w - 0.2 - at);
                p.opening(at, hw, low.min(FLOOR + 5.5 + hw * 1.5), 8)
            })
            .collect();
        (
            lancet(t * 0.5, 1.5, FLOOR - 0.1, low - 4.7, 2.6, 8),
            arches,
            vec![p.opening(room * 0.5, room * 0.5 - 0.3, under, 8)],
        )
    };
    tower_stage(
        b,
        p,
        tw,
        (-0.5, ground),
        [std::slice::from_ref(&door), &east, &inner, &to_stair],
    );
    // Steps to the west door, and its moulding.
    let at_door = Frame {
        o: Vec3::new(0.0, 0.0, mid.y),
        x: Vec3::Z,
        y: Vec3::Y,
        z: -Vec3::X,
    };
    let door_hw = door.iter().map(|q| q.x).fold(0.0, f32::max) - t * 0.5;
    steps(b, p, &at_door, door_hw + 1.7);
    lantern(
        b,
        Vec3::new(0.0, FLOOR + 4.6, mid.y - s * (door_hw + 0.8)),
        -Vec3::X,
        0.6,
        12.0,
    );
    // The room's floor and its vault. (The floor reaches under the east
    // wall to its middle line, where the nave's or the aisle's begins: out
    // to its outer face, its end would lie in that face's plane.)
    plain(b, mat::FLOOR);
    if single {
        b.block(
            Vec3::new(0.02, -0.5, z0 + s * 0.3),
            Vec3::new(t - w * 0.5, FLOOR, z1 - s * 0.3),
        );
    } else if tw.z0 + t > p.side(true) {
        b.block(
            Vec3::new(0.02, -0.5, s * (p.side(true) - p.ow + 0.3)),
            Vec3::new(t - w * 0.5, FLOOR, z1 - s * 0.3),
        );
    }
    let (i0, i1) = (z0 + s * w * 0.5, z1 - s * w * 0.5);
    vault(
        b,
        p,
        bay((w * 0.5, t - w * 0.5), (i0, i1)),
        ground - 5.5,
        4.0,
        [false; 4],
        1.0,
    );
    candle_stand(
        b,
        Vec3::new(w + 0.6, FLOOR, i0 + s * (w * 0.5 + 0.6)),
        8.0,
        1.0,
    );
    // The shaft. Over the foot's vault it holds a chamber, reached from
    // the stair: a window over the square, another down into the nave.
    let chamber = p.chamber(tw);
    let from_stair = vec![lancet(
        room * 0.5,
        0.6,
        chamber + 0.02,
        chamber + 1.9,
        0.7,
        5,
    )];
    let into_nave = vec![lancet(
        room * 0.5,
        1.1,
        chamber + 1.1,
        chamber + 2.4,
        1.5,
        6,
    )];
    let over_nave = vec![lancet(t * 0.5, 1.1, chamber + 1.1, chamber + 2.4, 1.5, 6)];
    // (A single tower's west window is the front's great window.)
    let clear = tw.belfry - chamber;
    let great = Window::lancet(
        t * 0.5,
        (room * 0.3).min(clear * 0.2),
        chamber + 1.6,
        chamber + clear * 0.5,
        ((room * 0.3).min(clear * 0.2) * p.point).min(clear * 0.3),
    );
    let over_square = if single {
        vec![great.hole.clone()]
    } else {
        vec![lancet(t * 0.5, 0.9, chamber + 1.1, chamber + 2.6, 1.4, 6)]
    };
    let none: Vec<Vec<Vec2>> = Vec::new();
    let chamber_holes: [&[Vec<Vec2>]; 4] = match (single, p.hall) {
        (_, true) => [&over_square, &none, &none, &from_stair],
        (true, _) => [&over_square, &over_nave, &none, &from_stair],
        _ => [&over_square, &none, &into_nave, &from_stair],
    };
    let frames = tower_stage(b, p, tw, (ground, tw.belfry), chamber_holes);
    if single {
        glaze(b, p, &frames[0], &great, centre, glass.next());
    }
    p.walls(b);
    b.block(
        Vec3::new(w, chamber - 0.4, z0 + s * w),
        Vec3::new(t - w, chamber, z1 - s * w),
    );
    stage_sconce(b, &frames, chamber_holes, (t, w), mid, chamber);
    // The belfry: open on every side, the stair's side to the floor.
    let stage = tw.top - tw.belfry;
    let (from, rise) = (tw.belfry + stage * 0.54, stage * 0.33);
    let open = |len: f32, sill: f32, twice: bool| -> Vec<Vec<Vec2>> {
        if twice && room > 8.5 {
            let hw = (room * 0.25 - 0.7).min(rise);
            [-1.0, 1.0]
                .into_iter()
                .map(|k| {
                    lancet(
                        len * 0.5 + k * room * 0.25,
                        hw,
                        tw.belfry + sill,
                        from,
                        rise,
                        8,
                    )
                })
                .collect()
        } else {
            let hw = (room * 0.5 - 0.4).min(2.7).min(rise);
            vec![lancet(len * 0.5, hw, tw.belfry + sill, from, rise, 8)]
        }
    };
    let belfry_holes = [
        open(t, 1.1, true),
        open(t, 1.1, true),
        open(room, 1.1, true),
        open(room, 0.02, false),
    ];
    let belfry_holes = belfry_holes.each_ref().map(Vec::as_slice);
    let belfry = tower_stage(b, p, tw, (tw.belfry, tw.top), belfry_holes);
    p.walls(b);
    b.block(
        Vec3::new(w, tw.belfry - 0.5, i0 + s * w * 0.5),
        Vec3::new(t - w, tw.belfry, i1 - s * w * 0.5),
    );
    stage_sconce(b, &belfry, belfry_holes, (t, w), mid, tw.belfry);
    // String courses, then what it ends in.
    p.dress(b);
    b.fine(|b| {
        for y in [ground, tw.belfry, tw.top - 0.5] {
            b.block(
                Vec3::new(-0.18, y - 0.25, z0 - s * 0.18),
                Vec3::new(t + 0.18, y + 0.2, z1 + s * 0.18),
            );
        }
    });
    cap(b, p, mid, t, tw.top, tw.len, tw.cap);
    // Buttresses at the tower's free corners, up to the belfry. (A west
    // choir is built against the inner corner of its front.)
    let mut corners = vec![
        (w * 0.5, z1 - s * 0.9, -1.0, 0.0),
        (0.9, z1 - s * w * 0.5, 0.0, s),
    ];
    if p.west != West::Choir {
        corners.push((w * 0.5, z0 + s * 0.9, -1.0, 0.0));
    }
    if single {
        corners.push((0.9, z0 + s * w * 0.5, 0.0, -s));
    }
    let bw = p.butt * 0.28;
    for (bx, bz, ox, oz) in corners {
        let z = Vec3::new(ox, 0.0, oz);
        let f = Frame {
            o: Vec3::new(bx, 0.0, bz),
            x: Vec3::Y.cross(z),
            y: Vec3::Y,
            z,
        };
        let mut depth = p.butt * 0.8;
        let mut y = -0.5;
        p.walls(b);
        for stage in [
            ground * 0.6,
            ground,
            (ground + tw.belfry) * 0.5,
            tw.belfry - 1.0,
        ] {
            b.block_in(
                &f,
                Vec3::new(-bw, y, 0.0),
                Vec3::new(bw, stage, w * 0.5 + depth),
            );
            depth *= 0.8;
            y = stage;
        }
    }
    stair(b, p, tw);
}

/// A tower's stair turret: a round wall, a post, and wedge steps winding
/// from the church floor to the belfry floor.
fn stair(b: &mut Builder, p: &Plan, tw: &Tower) {
    p.walls(b);
    let s = tw.s;
    let c = tw.stair();
    let door = -s * FRAC_PI_2;
    let top = tw.belfry + 3.2;
    let chamber = p.chamber(tw);
    let at = |a: f32, r: f32, y: f32| Vec3::new(c.x + a.cos() * r, y, c.y + a.sin() * r);
    // The wall, side by side; the side at the tower is left open at each door.
    let side = TAU / STAIR_SIDES as f32;
    for k in 0..STAIR_SIDES {
        let (a0, a1) = (
            door + (k as f32 - 0.5) * side,
            door + (k as f32 + 0.5) * side,
        );
        let spans: &[(f32, f32)] = if k == 0 {
            &[
                (-0.5, FLOOR),
                (FLOOR + 2.7, chamber),
                (chamber + 2.7, tw.belfry),
                (tw.belfry + 2.8, top),
            ]
        } else {
            &[(-0.5, top)]
        };
        for &(y0, y1) in spans {
            // (Under the door, the wall's stub is its threshold: floor, as
            // the floor it meets.)
            if y1 <= FLOOR {
                plain(b, mat::FLOOR);
            }
            b.prism(
                &[
                    at(a0, STAIR_IN, y0),
                    at(a1, STAIR_IN, y0),
                    at(a1, STAIR_OUT, y0),
                    at(a0, STAIR_OUT, y0),
                ],
                Vec3::Y * (y1 - y0),
            );
            p.walls(b);
        }
    }
    // The floor (the tower's floor going on into it), the post, the cap
    // and its roof.
    plain(b, mat::FLOOR);
    b.column(
        up(c, -0.5),
        STAIR_IN,
        FLOOR + 0.5,
        STAIR_SIDES,
        door - side * 0.5,
    );
    p.walls(b);
    b.column(up(c, FLOOR), 0.25, top - FLOOR, 8, 0.0);
    b.column(
        up(c, top),
        STAIR_OUT + 0.15,
        0.3,
        STAIR_SIDES,
        door - side * 0.5,
    );
    p.roofing(b);
    b.cone(
        &ring(
            up(c, top + 0.3),
            STAIR_OUT + 0.15,
            STAIR_SIDES,
            door - side * 0.5,
        ),
        up(c, top + 5.5),
    );
    // The steps and the landing are the church's inside.
    b.inner(true);
    // The steps, each a wedge lapping the one below. A lantern on the
    // wall every few turns: six or so in a stair.
    let turn = TAU / STAIR_TURN as f32 * s;
    let rise = tw.rise();
    let first = door + PI / 6.0 * s;
    let every = STAIR_TURN * (tw.steps / STAIR_TURN).div_ceil(6).max(1);
    for k in 0..tw.steps {
        let (a0, a1) = (first + k as f32 * turn, first + (k as f32 + 1.04) * turn);
        let y = FLOOR + (k + 1) as f32 * rise;
        let under = (y - 0.42).max(FLOOR - 0.2);
        p.walls(b);
        b.prism(
            &[
                at(a0, 0.2, under),
                at(a1, 0.2, under),
                at(a1, STAIR_IN + 0.12, under),
                at(a0, STAIR_IN + 0.12, under),
            ],
            Vec3::Y * (y - under),
        );
        if k % every == STAIR_TURN / 2 {
            // On the wall's face (not its corners' circle), at the middle
            // of the side nearest the step.
            let face = door + ((a0 - door) / side).round() * side;
            let wall = at(face, STAIR_IN * (side * 0.5).cos(), y);
            sconce(b, wall, (up(c, y) - wall).normalize_or(Vec3::X), y, 7.0);
        }
    }
    // The landing at the top door: its inner edge straight across by the
    // post (an arc there would turn into the landing, and its face would
    // not be convex), its outer edge out to the wall.
    let (a0, a1) = (door - PI / 6.0, door + PI / 6.0);
    let mid = (a0 + a1) * 0.5;
    p.walls(b);
    b.prism(
        &[
            at(a0, 0.2, tw.belfry - 0.42),
            at(a1, 0.2, tw.belfry - 0.42),
            at(a1, STAIR_IN + 0.12, tw.belfry - 0.42),
            at(mid, STAIR_IN + 0.3, tw.belfry - 0.42),
            at(a0, STAIR_IN + 0.12, tw.belfry - 0.42),
        ],
        Vec3::Y * 0.42,
    );
    b.inner(false);
}

/// The wall between two towers: the great door, a gallery, the rose or
/// the great window, the gable (a screen's stands tall over the roof).
fn west_front(b: &mut Builder, p: &Plan, glass: &mut Glazier) {
    let w = p.tw;
    let zt = p.half - w * 0.5;
    let (a, c) = (Vec2::new(w * 0.5, -zt), Vec2::new(w * 0.5, zt));
    let choir = p.west == West::Choir;
    // (Over a west choir the front starts above its roof.)
    let split = if choir {
        p.choir_top() + p.choir_r() * 0.8
    } else {
        FLOOR + (0.36 * (p.apex - FLOOR)).min(14.0)
    };
    let hw = if choir {
        zt - 0.8
    } else {
        (zt - 1.6).min(p.half * 0.45)
    };
    // The door's arch springs where its point stays under the wall's
    // line, but never lower than a head over the floor and then some (a
    // small church's low front would put it at hip height, and what
    // stands over the door's head, a gable, across the way in): a door
    // too wide for that is made narrower.
    let spring = (split - 1.8 - hw * p.point).max(FLOOR + 2.6);
    let hw = hw.min(((split - 0.6 - spring) / p.point).max(0.8));
    let portal = lancet(zt, hw, FLOOR - 0.1, spring, hw * p.point, 10);
    let f = wall(b, p, a, c, w, (-0.5, split), &portal);
    // Its moulding stands into the doorway at walking height: solid.
    p.dress(b);
    let path: Vec<Vec3> = portal.iter().map(|&q| f.at(q, w * 0.5 + 0.1)).collect();
    b.bar(&path, f.z, 0.8, 0.5, false);
    let band = if p.gallery && !choir { 3.2 } else { 0.0 };
    let inside = Vec3::new(p.wb, FLOOR + 2.0, 0.0);
    let rise = p.apex - p.spring;
    let f = if p.rose {
        // The rose, as large as fits under the vault's end.
        let under = |x: f32| p.spring + rise * vault_height(x.abs() / p.half);
        let place = |r: f32| {
            (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0 * FRAC_PI_2;
                    under(r * t.sin()) - r * t.cos()
                })
                .fold(f32::MAX, f32::min)
                - 0.7
        };
        let mut r = (zt - 1.2).min((p.eaves - split - band) * 0.5 - 1.5);
        while r > 1.2 && place(r) - r < split + band + 0.5 {
            r -= 0.25;
        }
        let centre = Vec2::new(zt, place(r));
        let hole = circle(centre, r, 32);
        let f = wall(b, p, a, c, w, (split, p.eaves), &hole);
        let pane = glaze_pane(
            b,
            &f,
            &hole,
            inside,
            centre,
            [mat::GLASS, glass.next(), 1, (r * 20.0).min(255.0) as u8],
        );
        p.dress(b);
        b.fine(|b| {
            b.bar(&pane, f.z, 0.6, 0.3, true);
            circle_bar(b, &f, centre, r * 0.16, 12, 0.4, 0.2);
            circle_bar(b, &f, centre, r * 0.56, 24, 0.4, 0.18);
            for k in 0..12 {
                let a = k as f32 / 12.0 * TAU;
                let dir = Vec2::new(a.cos(), a.sin());
                b.bar(
                    &[
                        f.at(centre + dir * r * 0.16, 0.0),
                        f.at(centre + dir * r * 0.56, 0.0),
                    ],
                    f.z,
                    0.36,
                    0.16,
                    false,
                );
                let a = (k as f32 + 0.5) / 12.0 * TAU;
                let eye = centre + Vec2::new(a.cos(), a.sin()) * r * 0.78;
                circle_bar(b, &f, eye, r * 0.19, 10, 0.36, 0.14);
            }
        });
        f
    } else {
        let great = p.window(2.0 * zt, zt - 1.5, split + band + 1.2, p.spring, rise, 1.0);
        let f = wall(b, p, a, c, w, (split, p.eaves), &great.hole);
        glaze(b, p, &f, &great, inside, glass.next());
        f
    };
    if band > 0.0 {
        // A row of small arches across the front, between the door and the window.
        p.dress(b);
        b.fine(|b| {
            let face = f.moved(0.0, 0.0, w * 0.5 + 0.12);
            let n = ((2.0 * zt - 0.6) / 1.5).floor().max(2.0);
            let wide = (2.0 * zt - 0.6) / n;
            for k in 0..n as usize {
                let x = 0.3 + k as f32 * wide;
                b.panel(
                    &face,
                    Vec2::new(x, split + 0.3),
                    Vec2::new(x + wide, split + band),
                    &lancet(
                        x + wide * 0.5,
                        wide * 0.5 - 0.18,
                        split + 0.6,
                        split + band - 0.4 - wide * 0.6 * p.point,
                        wide * 0.5 * p.point,
                        5,
                    ),
                    -0.12,
                    0.12,
                );
            }
        });
    }
    // The gable over it. A screen: the wall goes on up past the roof,
    // and ends in a steeper gable between two turrets.
    p.walls(b);
    let foot = if p.west == West::Screen {
        let top = p.ridge_n + p.screen;
        b.block(Vec3::new(0.0, p.eaves, -zt), Vec3::new(w, top, zt));
        p.dress(b);
        for s in [-1.0, 1.0] {
            let at = Vec2::new(w * 0.5, s * (zt - 0.9));
            b.column(up(at, top), 0.9, 3.0, 8, FRAC_PI_8);
            b.cone(
                &ring(up(at, top + 3.0), 1.1, 8, FRAC_PI_8),
                up(at, top + 9.0),
            );
        }
        p.walls(b);
        top
    } else {
        p.eaves
    };
    let peak = if p.west == West::Screen {
        foot + zt * 1.5
    } else {
        p.ridge_n + 1.2
    };
    if p.stone == Stone::Brick {
        // Stepped.
        let n = 5;
        for k in 0..n {
            let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
            let half = zt * (1.0 - t0);
            b.block(
                Vec3::new(0.0, foot + (peak - foot) * t0, -half),
                Vec3::new(w, foot + (peak - foot) * t1 + 0.6, half),
            );
        }
    } else {
        b.prism(
            &[
                Vec3::new(0.0, foot, -zt),
                Vec3::new(0.0, foot, zt),
                Vec3::new(0.0, peak, 0.0),
            ],
            Vec3::X * w,
        );
    }
    if choir {
        west_choir(b, p, glass);
        return;
    }
    if p.wimperg {
        p.dress(b);
        let (foot, wide) = (spring, hw + 1.0);
        let peak = split + band * 0.6 + 0.4;
        b.prism(
            &[
                Vec3::new(-0.5, foot, -wide),
                Vec3::new(-0.5, foot, wide),
                Vec3::new(-0.5, peak, 0.0),
            ],
            Vec3::X * 0.5,
        );
        for s in [-1.0, 1.0] {
            let at = Vec2::new(-0.4, s * (wide + 0.3));
            b.column(up(at, FLOOR + 1.0), 0.35, foot - FLOOR, 4, FRAC_PI_4);
            b.cone(&ring(up(at, foot + 1.0), 0.5, 4, FRAC_PI_4), up(at, peak));
        }
    }
    let at_door = Frame {
        o: Vec3::ZERO,
        x: Vec3::Y.cross(-Vec3::X),
        y: Vec3::Y,
        z: -Vec3::X,
    };
    steps(b, p, &at_door, zt);
    for s in [-1.0, 1.0] {
        lantern(
            b,
            Vec3::new(0.0, FLOOR + 5.2, s * (hw + 0.9)),
            -Vec3::X,
            0.7,
            14.0,
        );
    }
}

/// A second choir at the west end: three sides of a polygon thrust out
/// between the towers, tall windows in the two slanting sides, the
/// door through the middle one.
fn west_choir(b: &mut Builder, p: &Plan, glass: &mut Glazier) {
    let (r, top) = (p.choir_r(), p.choir_top());
    let key = Vec2::ZERO;
    let at = |i: usize, r: f32| {
        let a = -FRAC_PI_2 + i as f32 / 3.0 * PI;
        Vec2::new(-r * a.cos(), r * a.sin())
    };
    let inside = Vec3::new(-r * 0.3, FLOOR + 2.0, 0.0);
    let (spring, rise) = (top - 4.5, 3.5);
    for i in 0..3 {
        let (a, c) = (at(i, r), at(i + 1, r));
        let len = a.distance(c);
        if i == 1 {
            let hw = (len * 0.5 - 1.0).min(2.2);
            let door = lancet(len * 0.5, hw, FLOOR - 0.1, FLOOR + 4.2, hw * p.point, 9);
            let f = wall(b, p, a, c, p.aw, (-0.5, top), &door);
            // Its moulding stands into the doorway at walking height: solid.
            p.dress(b);
            let path: Vec<Vec3> = door
                .iter()
                .map(|&q| f.at(q, f.z.dot(-Vec3::X).signum() * (p.aw * 0.5 + 0.1)))
                .collect();
            b.bar(&path, f.z, 0.6, 0.4, false);
        } else {
            let w = p.window(len, len * 0.28, FLOOR + 4.0, spring - 2.0, rise, 0.6);
            let f = wall(b, p, a, c, p.aw, (-0.5, top), &w.hole);
            glaze(b, p, &f, &w, inside, glass.next());
        }
        p.webs(b);
        b.web(key, a, c, spring, rise, 6);
    }
    for i in 1..3 {
        let q = at(i, r);
        buttress(
            b,
            p,
            q,
            (q - key).normalize_or(-Vec2::X),
            p.aw * 0.5,
            Butt::Plain(top - 1.0),
        );
    }
    plain(b, mat::FLOOR);
    let foot: Vec<Vec3> = (0..=3).map(|i| up(at(i, r + 0.3), -0.5)).collect();
    b.prism(&foot, Vec3::Y * (FLOOR + 0.5));
    p.roofing(b);
    let eave: Vec<Vec3> = (0..=3)
        .map(|i| up(at(i, r + p.aw * 0.5 + 0.35), top))
        .collect();
    b.cone(&eave, Vec3::new(0.0, top + r * 0.8, 0.0));
    let at_door = Frame {
        o: Vec3::new(-p.porch(), 0.0, 0.0),
        x: Vec3::Y.cross(-Vec3::X),
        y: Vec3::Y,
        z: -Vec3::X,
    };
    steps(b, p, &at_door, r * 0.5 + 0.4);
    for s in [-1.0, 1.0] {
        lantern(
            b,
            Vec3::new(-p.porch(), FLOOR + 5.0, s * (r * 0.5 - 0.4)),
            -Vec3::X,
            0.6,
            14.0,
        );
    }
}

/// The crossing and the transept's two arms.
fn transept(b: &mut Builder, p: &Plan, glass: &mut Glazier) {
    let (x0, x1) = p.crossing();
    let (xm, rise) = ((x0 + x1) * 0.5, p.apex - p.spring);
    let end = p.arm_end();
    let inside = Vec3::new(xm, FLOOR + 2.0, 0.0);
    let corners = |z0: f32, z1: f32| bay((x0, x1), (z0, z1));
    vault(
        b,
        p,
        corners(-p.half, p.half),
        p.spring,
        rise,
        [true; 4],
        1.5,
    );
    corona(
        b,
        Vec3::new(xm, FLOOR + p.nave_light.high, 0.0),
        p.apex,
        p.nave_light.candles,
    );
    let low_rise = p.arcade_apex - p.arcade_spring;
    for s in [-1.0, 1.0] {
        for x in [x0, x1] {
            pier(
                b,
                p,
                Vec2::new(x, s * p.half),
                FLOOR,
                p.spring,
                p.pier * 1.55,
            );
        }
        // The great arch from the crossing into the arm.
        let hw = p.half - p.pier * 1.55 + 0.2;
        wall(
            b,
            p,
            Vec2::new(x0, s * p.half),
            Vec2::new(x1, s * p.half),
            p.aw,
            (FLOOR - 0.3, p.eaves),
            &lancet(p.half, hw, FLOOR - 0.1, p.spring, rise - 0.6, 12),
        );
        // The arm's side walls: an arch to each aisle, then wall with tall windows.
        let far = end - p.ow * 0.5;
        for (x, nave, out) in [(x0, true, -1.0), (x1, false, 1.0)] {
            let n = p.aisles_of(nave);
            let aisle_end = p.mid(nave);
            for k in 0..n {
                let z0 = p.half + k as f32 * p.aisle;
                let z1 = if k + 1 == n { aisle_end } else { z0 + p.aisle };
                let hw = (p.aisle * 0.5 - 0.75).min(low_rise);
                wall(
                    b,
                    p,
                    Vec2::new(x, s * z0),
                    Vec2::new(x, s * z1),
                    p.ow,
                    (FLOOR - 0.3, p.eaves),
                    &lancet(
                        p.aisle * 0.5 + if k == 0 { p.aw * 0.25 } else { 0.0 },
                        hw,
                        FLOOR - 0.1,
                        p.arcade_spring,
                        low_rise,
                        9,
                    ),
                );
            }
            let parts = ((far - aisle_end) / p.bay).round().max(1.0) as usize;
            let len = (far - aisle_end) / parts as f32;
            for k in 0..parts {
                let z0 = aisle_end + k as f32 * len;
                let hw = (len * 0.26).min(1.9);
                let w = Window::lancet(
                    len * 0.5,
                    hw,
                    FLOOR + 4.0,
                    p.spring - 5.0,
                    (hw * p.point).max(if p.point > 1.0 { 4.0 } else { 0.0 }),
                );
                let f = wall(
                    b,
                    p,
                    Vec2::new(x, s * z0),
                    Vec2::new(x, s * (z0 + len)),
                    p.ow,
                    (-0.5, p.eaves),
                    &w.hole,
                );
                glaze(b, p, &f, &w, inside, glass.next());
                if k > 0 {
                    buttress(
                        b,
                        p,
                        Vec2::new(x, s * z0),
                        Vec2::new(out, 0.0),
                        p.ow * 0.5,
                        Butt::Plain(p.spring),
                    );
                }
            }
        }
        // The end wall: a door, a great window over it, a gable.
        let (a, c) = (
            Vec2::new(x0 - p.ow * 0.5, s * end),
            Vec2::new(x1 + p.ow * 0.5, s * end),
        );
        let len = a.distance(c);
        let split = FLOOR + 7.5;
        wall(
            b,
            p,
            a,
            c,
            p.ow,
            (-0.5, split),
            &lancet(len * 0.5, 1.4, FLOOR - 0.1, FLOOR + 2.8, 1.4 * p.point, 8),
        );
        let w = p.window(len, p.half - 2.4, split + 1.5, p.spring, rise, 1.0);
        let f = wall(b, p, a, c, p.ow, (split, p.eaves), &w.hole);
        glaze(b, p, &f, &w, inside, glass.next());
        p.walls(b);
        b.prism(
            &[
                Vec3::new(a.x, p.eaves, s * (end - p.ow * 0.5)),
                Vec3::new(c.x, p.eaves, s * (end - p.ow * 0.5)),
                Vec3::new(xm, p.ridge_n + 1.2, s * (end - p.ow * 0.5)),
            ],
            Vec3::Z * s * p.ow,
        );
        let z = Vec3::Z * s;
        let at_door = Frame {
            o: Vec3::new(xm, 0.0, s * (end + p.ow * 0.5)),
            x: Vec3::Y.cross(z),
            y: Vec3::Y,
            z,
        };
        steps(b, p, &at_door, 3.0);
        lantern(
            b,
            Vec3::new(xm + 2.2, FLOOR + 3.9, s * (end + p.ow * 0.5)),
            z,
            0.6,
            11.0,
        );
        for x in [a.x + p.butt * 0.28, c.x - p.butt * 0.28] {
            buttress(
                b,
                p,
                Vec2::new(x, s * end),
                Vec2::new(0.0, s),
                p.ow * 0.5,
                Butt::Plain(p.spring),
            );
        }
        // The arm's floor and its bays of vault.
        plain(b, mat::FLOOR);
        b.block(
            Vec3::new(x0 - 0.3, -0.5, s * (p.half + p.aisle + 0.3)),
            Vec3::new(x1 + 0.3, FLOOR, s * (end + 0.3)),
        );
        let bays = ((end - p.half) / p.bay).round().max(2.0) as usize;
        let each = (end - p.half) / bays as f32;
        for k in 0..bays {
            let z0 = p.half + k as f32 * each;
            vault(
                b,
                p,
                corners(s * z0, s * (z0 + each)),
                p.spring,
                rise,
                [false, false, k + 1 < bays, false],
                1.0,
            );
        }
        candle_stand(
            b,
            Vec3::new(xm - 2.5, FLOOR, s * (end - 1.6)),
            10.0,
            p.nave_light.stand,
        );
        candle_stand(
            b,
            Vec3::new(xm + 2.5, FLOOR, s * (end - 1.6)),
            10.0,
            p.nave_light.stand,
        );
    }
    // A tower over the crossing: four walls on the four great arches,
    // open to every side over the roofs.
    if let Some(l) = p.crossing {
        let t = 2.0 * p.half + p.aw;
        let h = p.aw * 0.5;
        let stage = l.top - p.ridge;
        let (from, up_to) = (p.ridge + stage * 0.5, stage * 0.3);
        let open = |len: f32| -> Vec<Vec<Vec2>> {
            let hw = (len * 0.25 - 0.9).min(up_to);
            [-1.0, 1.0]
                .into_iter()
                .map(|k| {
                    lancet(
                        len * 0.5 + k * len * 0.24,
                        hw,
                        p.ridge + 1.6,
                        from,
                        up_to,
                        8,
                    )
                })
                .collect()
        };
        for s in [-1.0, 1.0] {
            wall_of(
                b,
                p,
                Vec2::new(x0 - h, s * p.half),
                Vec2::new(x1 + h, s * p.half),
                p.aw,
                (p.eaves - 0.3, l.top),
                &open(t),
            );
        }
        for x in [x0, x1] {
            wall_of(
                b,
                p,
                Vec2::new(x, -p.half + h),
                Vec2::new(x, p.half - h),
                p.aw,
                (p.apex + 0.4, l.top),
                &open(t - 2.0 * p.aw),
            );
        }
        cap(b, p, Vec2::new(xm, 0.0), t, l.top, l.len, l.cap);
    }
}

/// The altar on its step, and its candles.
fn altar(b: &mut Builder, p: &Plan, at: Vec3) {
    plain(b, mat::FLOOR);
    b.block(
        at + Vec3::new(-2.2, 0.0, -3.0),
        at + Vec3::new(2.2, 0.18, 3.0),
    );
    b.block(
        at + Vec3::new(-1.8, 0.18, -2.6),
        at + Vec3::new(1.8, 0.36, 2.6),
    );
    p.dress(b);
    b.block(
        at + Vec3::new(-0.6, 0.36, -1.7),
        at + Vec3::new(0.6, 1.4, 1.7),
    );
    for k in 0..6 {
        let z = (k as f32 - 2.5) * 0.6;
        plain(b, mat::IRON);
        b.fine(|b| b.column(at + Vec3::new(0.0, 1.4, z), 0.04, 0.5, 4, 0.0));
        flame(
            b,
            at + Vec3::new(0.0, 1.92, z),
            0.06,
            if k % 3 == 1 { 15.0 } else { 0.0 },
        );
    }
}

/// The apse: with the aisle carried round it as an ambulatory, or alone,
/// its walls then standing from the ground with tall windows.
fn apse(b: &mut Builder, p: &Plan, glass: &mut Glazier) {
    let key = Vec2::new(p.east(), 0.0);
    let inside = up(key, FLOOR + 2.0);
    let rise = p.apex - p.spring;
    let round = p.east == East::Ambulatory;
    let outer = p.mid(false);
    let split = p.arcade_apex + 0.8;
    for i in 0..p.apse {
        let (a, c) = (p.apse_at(i, p.half), p.apse_at(i + 1, p.half));
        let len = a.distance(c);
        if round {
            wall(
                b,
                p,
                a,
                c,
                p.aw,
                (FLOOR - 0.3, split),
                &lancet(
                    len * 0.5,
                    len * 0.5 - p.pier,
                    FLOOR - 0.1,
                    p.arcade_spring,
                    p.arcade_apex - p.arcade_spring,
                    9,
                ),
            );
            let high = p.window(len, len * 0.3, p.sill, p.spring, rise, 0.8);
            let f = wall(b, p, a, c, p.aw, (split, p.eaves), &high.hole);
            glaze(b, p, &f, &high, inside, glass.next());
        } else {
            // The first and last sides stand against the aisles' east end
            // walls (which stand out sideways from the apse's first
            // corners): with aisles they are blind, their light would look
            // into those walls.
            let blind = p.aisles > 0 && (i == 0 || i + 1 == p.apse);
            if blind {
                wall(b, p, a, c, p.aw, (-0.5, p.eaves), &[]);
            } else {
                let tall = p.window(len, len * 0.3, FLOOR + 4.5, p.spring, rise, 0.8);
                let f = wall(b, p, a, c, p.aw, (-0.5, p.eaves), &tall.hole);
                glaze(b, p, &f, &tall, inside, glass.next());
            }
        }
        // The high vault's web and rib.
        p.webs(b);
        b.web(key, a, c, p.spring, rise, 6);
        p.walls(b);
        b.fine(|b| b.rib(a, key, p.spring, rise, 0.3, 0.36));
        if !round {
            continue;
        }
        // The ambulatory's bay.
        let (qa, qc) = (p.apse_at(i, outer), p.apse_at(i + 1, outer));
        let low = p.window(
            qa.distance(qc),
            qa.distance(qc) * 0.24,
            FLOOR + 3.0,
            p.arcade_spring,
            p.aisle_apex - p.arcade_spring,
            0.8,
        );
        let f = wall(b, p, qa, qc, p.ow, (-0.5, p.aisle_top), &low.hole);
        glaze(b, p, &f, &low, inside, glass.next());
        vault(
            b,
            p,
            [a, c, qc, qa],
            p.arcade_spring,
            p.aisle_apex - p.arcade_spring,
            [false, true, false, true],
            1.0,
        );
        let (hi, lo) = (p.half + p.aw * 0.5, p.side(false) + 0.35);
        lean_to(
            b,
            p,
            (p.apse_at(i, hi), p.apse_at(i + 1, hi)),
            (p.apse_at(i, lo), p.apse_at(i + 1, lo)),
        );
    }
    p.walls(b);
    b.fine(|b| b.rib(p.apse_at(p.apse, p.half), key, p.spring, rise, 0.5, 0.55));
    for i in 0..=p.apse {
        let at = p.apse_at(i, p.half);
        let out = (at - key).normalize_or(Vec2::X);
        if round {
            if i > 0 && i < p.apse {
                pier(b, p, at, FLOOR, p.arcade_spring, p.pier);
            }
            // A shaft the height of the wall where two sides of the ring meet.
            p.walls(b);
            b.column(
                up(at, p.arcade_spring),
                0.9,
                p.eaves - p.arcade_spring,
                8,
                FRAC_PI_8,
            );
            buttress(
                b,
                p,
                p.apse_at(i, outer),
                out,
                p.ow * 0.5,
                match aisle_butt(p, false) {
                    Butt::Flyer { back, .. } => Butt::Flyer { back, mid: None },
                    plain => plain,
                },
            );
        } else if i > 0 && i < p.apse && out.y.abs() < 0.75 {
            // (Not where one would stand before an aisle's east window.)
            buttress(b, p, at, out, p.aw * 0.5, Butt::Plain(p.spring + 1.0));
        }
    }
    // The floor.
    plain(b, mat::FLOOR);
    let reach = if round {
        p.half + p.aisle + 0.3
    } else {
        p.half + 0.3
    };
    let foot: Vec<Vec3> = (0..=p.apse)
        .map(|i| up(p.apse_at(i, reach), -0.5))
        .collect();
    b.prism(&foot, Vec3::Y * (FLOOR + 0.5));
    if !round {
        for s in [-1.0, 1.0] {
            aisle_end(
                b,
                p,
                p.east() + p.ow * 0.5,
                s,
                (false, p.half, true),
                glass,
                inside,
            );
            buttress(
                b,
                p,
                Vec2::new(p.east() + p.ow * 0.5, s * p.mid(false)),
                Vec2::new(0.0, s),
                p.ow * 0.5,
                Butt::Plain(p.aisle_top.min(p.spring) + 1.0),
            );
        }
        plain(b, mat::FLOOR);
        // (Under the east wall to its middle line: out to its outer face,
        // its end would lie in that face's plane.)
        b.block(
            Vec3::new(p.east() - 0.1, -0.5, -(p.half + p.aisle + 0.3)),
            Vec3::new(p.east() + p.ow * 0.5, FLOOR, p.half + p.aisle + 0.3),
        );
    }
    altar(b, p, Vec3::new(p.east() + p.half * 0.25, FLOOR, 0.0));
}

/// A flat east end: a straight wall with a great window between two buttresses.
fn east_wall(b: &mut Builder, p: &Plan, glass: &mut Glazier) {
    let x = p.east() + p.ow * 0.5;
    let inside = Vec3::new(p.east() - 3.0, FLOOR + 2.0, 0.0);
    let reach = p.half + p.aw * 0.5;
    let (a, c) = (Vec2::new(x, -reach), Vec2::new(x, reach));
    let split = FLOOR + 5.5;
    wall(b, p, a, c, p.ow, (-0.5, split), &[]);
    let great = p.window(
        2.0 * reach,
        p.half - 2.2,
        split + 1.0,
        p.spring,
        p.apex - p.spring,
        1.2,
    );
    let f = wall(b, p, a, c, p.ow, (split, p.eaves), &great.hole);
    glaze(b, p, &f, &great, inside, glass.next());
    if !p.hall {
        let hw = reach + 0.35;
        gable(b, p, x - p.ow * 0.5, (-hw, hw), p.eaves, p.ridge_n);
    }
    for s in [-1.0, 1.0] {
        aisle_end(b, p, x, s, (false, reach, true), glass, inside);
        buttress(
            b,
            p,
            Vec2::new(x, s * p.half),
            Vec2::X,
            p.ow * 0.5,
            Butt::Plain(p.spring + 1.0),
        );
        buttress(
            b,
            p,
            Vec2::new(x, s * p.mid(false)),
            Vec2::new(0.0, s),
            p.ow * 0.5,
            Butt::Plain(p.aisle_top.min(p.spring) + 1.0),
        );
    }
    plain(b, mat::FLOOR);
    // (Under the east wall to its middle line: out to its outer face, its
    // end would lie in that face's plane.)
    b.block(
        Vec3::new(p.east() - 0.1, -0.5, -(p.half + p.aisle + 0.3)),
        Vec3::new(p.east() + p.ow * 0.5, FLOOR, p.half + p.aisle + 0.3),
    );
    altar(b, p, Vec3::new(p.east() - 3.4, FLOOR, 0.0));
}

/// A roof with its ridge along x from `x0` to `x1`, over `z0`..`z1`.
fn ridge_roof(b: &mut Builder, p: &Plan, x: (f32, f32), z: (f32, f32), eaves: f32, ridge: f32) {
    p.roofing(b);
    b.prism(
        &[
            Vec3::new(x.0, eaves, z.0),
            Vec3::new(x.0, eaves, z.1),
            Vec3::new(x.0, ridge, (z.0 + z.1) * 0.5),
        ],
        Vec3::X * (x.1 - x.0),
    );
}

/// A gable of stone across at `x`, `thick` toward the east, over `z0`..`z1`.
fn gable(b: &mut Builder, p: &Plan, x: f32, z: (f32, f32), eaves: f32, ridge: f32) {
    p.walls(b);
    b.prism(
        &[
            Vec3::new(x, eaves, z.0),
            Vec3::new(x, eaves, z.1),
            Vec3::new(x, ridge + 1.2, (z.0 + z.1) * 0.5),
        ],
        Vec3::X * p.ow,
    );
}

/// The roofs: the long one over nave and choir (a hall's over all three
/// vessels, or one over each), the transept's across it, the apse's
/// half cone, a slender spire on the ridge.
fn roofs(b: &mut Builder, p: &Plan) {
    let hw = p.half + p.aw * 0.5 + 0.35;
    let flat = p.east == East::Flat;
    let east = p.east() + if flat { p.ow } else { 0.0 };
    let west = if p.west == West::Single {
        p.wb - 0.1
    } else {
        p.tw
    };
    if p.hall {
        // Between the towers the nave's own roof, up to the hall's west
        // gable; behind them the hall's.
        if p.west != West::Single {
            ridge_roof(b, p, (west, p.wb - p.ow), (-hw, hw), p.eaves, p.ridge_n);
        }
        let wide = p.side(true) + 0.35;
        let spans: &[(f32, f32)] = if p.three_roofs {
            &[(-wide, -hw), (-hw, hw), (hw, wide)]
        } else {
            &[(-wide, wide)]
        };
        for &z in spans {
            let ridge = if p.three_roofs {
                p.eaves + (z.1 - z.0) * 0.5 * 1.35
            } else {
                p.ridge
            };
            // Between the gables, which stand over its ends: the roof
            // meets each gable's inner face, never lies in its outer one.
            ridge_roof(b, p, (p.wb, east - p.ow), z, p.eaves, ridge);
            gable(b, p, p.wb - p.ow, z, p.eaves, ridge);
            gable(b, p, east - p.ow, z, p.eaves, ridge);
        }
    } else {
        // To the east wall's gable (its inner face) or the apse.
        ridge_roof(b, p, (west, p.east()), (-hw, hw), p.eaves, p.ridge_n);
    }
    let (x0, x1) = p.crossing();
    if p.transept {
        let end = p.arm_end() - p.ow * 0.5;
        p.roofing(b);
        b.prism(
            &[
                Vec3::new(x0 - 0.35, p.eaves, -end),
                Vec3::new(x1 + 0.35, p.eaves, -end),
                Vec3::new((x0 + x1) * 0.5, p.ridge_n, -end),
            ],
            Vec3::Z * end * 2.0,
        );
    }
    if !flat {
        p.roofing(b);
        let foot: Vec<Vec3> = (0..=p.apse)
            .map(|i| up(p.apse_at(i, hw), p.eaves))
            .collect();
        b.cone(&foot, Vec3::new(p.east(), p.ridge_n, 0.0));
    }
    if p.fleche {
        // Where the roofs cross, or over the choir's first bay.
        let x = if p.transept {
            (x0 + x1) * 0.5
        } else {
            x1 + p.bay * 0.5
        };
        let tall = p.fleche_rise() / 27.0;
        p.roofing(b);
        b.fine(|b| {
            let c = Vec3::new(x, p.ridge - 1.5, 0.0);
            b.column(c, 1.3 * tall, 5.0 * tall, 8, FRAC_PI_8);
            b.cone(
                &ring(c + Vec3::Y * 5.0 * tall, 1.5 * tall, 8, FRAC_PI_8),
                c + Vec3::Y * 27.0 * tall,
            );
        });
    }
}

/// The west towers of `p`, as they stand in its church, their windows
/// glazed from `glass` on: [`build`] raises them first, and a tower raised
/// on its own is the same tower.
pub fn towers(b: &mut Builder, p: &Plan, glass: &mut Glazier) {
    for t in &p.towers {
        tower(b, p, t, glass, false);
    }
}

/// The one west tower of `p` (a plan with [`West::Single`]) standing alone,
/// a bell tower: as in its church but walled where the nave would be, its
/// stair entered from its foot.
pub fn tower_alone(b: &mut Builder, p: &Plan) {
    let mut glass = Glazier::of(p);
    for t in p.towers.iter().filter(|_| p.west == West::Single) {
        tower(b, p, t, &mut glass, true);
    }
}

/// The whole church of `p`, its west front's foot at `b`'s origin.
pub fn build(b: &mut Builder, p: &Plan) {
    let mut glass = Glazier::of(p);
    let single = p.west == West::Single;
    // The floor of nave, aisles and choir.
    plain(b, mat::FLOOR);
    let (c0, _) = p.crossing();
    let wide = |nave: bool| p.side(nave) - p.ow + 0.3;
    b.block(
        Vec3::new(
            if single { p.wb - p.tw * 0.5 } else { 0.02 },
            -0.5,
            -wide(true),
        ),
        Vec3::new(c0, FLOOR, wide(true)),
    );
    b.block(
        Vec3::new(c0, -0.5, -wide(false)),
        Vec3::new(p.east(), FLOOR, wide(false)),
    );
    towers(b, p, &mut glass);
    if single {
        // The aisles end beside the tower (no window behind the stair turret).
        let inside = Vec3::new(p.wb + 2.0, FLOOR + 2.0, 0.0);
        let from = p.towers.first().map_or(p.half, |t| t.side * 0.5 - 0.1);
        for s in [-1.0, 1.0] {
            aisle_end(
                b,
                p,
                p.wb - p.ow * 0.5,
                s,
                (true, from.max(p.half), s < 0.0),
                &mut glass,
                inside,
            );
        }
    } else {
        west_front(b, p, &mut glass);
        // The bay between the towers.
        vault(
            b,
            p,
            bay((p.tw * 0.5, p.wb), (-p.half, p.half)),
            p.spring,
            p.apex - p.spring,
            [false, true, false, false],
            1.0,
        );
    }
    for s in [-1.0, 1.0] {
        respond(b, p, Vec2::new(p.wb, s * p.half), Vec2::new(0.0, -s));
    }
    if p.transept {
        body(b, p, p.nave_x(0), p.nave_bays, true, &mut glass, false);
        transept(b, p, &mut glass);
        body(b, p, p.crossing().1, p.choir_bays, false, &mut glass, true);
    } else {
        let bays = p.nave_bays + p.choir_bays;
        body(b, p, p.nave_x(0), bays, true, &mut glass, true);
    }
    match p.east {
        East::Flat => east_wall(b, p, &mut glass),
        East::Ambulatory | East::Apse => apse(b, p, &mut glass),
    }
    roofs(b, p);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wherever a sconce is hung clear of a wall's openings, its plate is
    /// on the wall and `BESIDE` from every opening; on a wall with room
    /// beside its openings it is hung.
    #[test]
    fn a_sconce_hung_clear_of_openings_is() {
        for len in [3.0f32, 4.5, 6.0, 9.0, 12.0] {
            for hw in [0.4f32, 0.8, 1.2, 2.0] {
                for twin in [false, true] {
                    let holes: Vec<Vec<Vec2>> = if twin {
                        [0.25, 0.75]
                            .map(|k| lancet(len * k, hw, 1.0, 2.5, hw, 4))
                            .to_vec()
                    } else {
                        vec![lancet(len * 0.5, hw, 1.0, 2.5, hw, 4)]
                    };
                    let room = len - 2.0 * 0.6 - if twin { 4.0 * hw } else { 2.0 * hw };
                    match clear_of(&holes, len, 0.6) {
                        Some(u) => {
                            assert!(
                                u - PLATE >= 0.6 && u + PLATE <= len - 0.6,
                                "{len} {hw}: {u} off the wall"
                            );
                            for h in &holes {
                                let lo = h.iter().map(|q| q.x).fold(f32::MAX, f32::min);
                                let hi = h.iter().map(|q| q.x).fold(f32::MIN, f32::max);
                                assert!(
                                    u + PLATE + BESIDE <= lo + 1e-3
                                        || u - PLATE - BESIDE >= hi - 1e-3,
                                    "{len} {hw} {twin}: {u} by an opening"
                                );
                            }
                        }
                        None => assert!(
                            room < 2.0 * (PLATE + BESIDE) * if twin { 3.0 } else { 2.0 } + 0.01,
                            "{len} {hw} {twin}: room for a sconce, none hung"
                        ),
                    }
                }
            }
        }
    }
}
