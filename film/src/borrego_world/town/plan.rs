//! The town's layout: streets, lots, buildings, street furniture, trees and
//! the timed run, all rolled from the world's seed on the site found.
//!
//! In the town's own frame `u` runs along the main street and `v` across it,
//! metres from the circle's centre. The main street (v = 0) and the cross
//! street (u = 0) meet at the circle, and four diagonals leave it; a grid of
//! side streets every 150 m along and 110 m across fills the rest. The
//! streets near the centre are paved, the rest graded dirt. Each block is two
//! rows of lots, each row facing its own street.

use super::site::{HALF, Site};
use super::{Block, Buckets, Covering, Finish, Pad, Shape, Street, Town};
use crate::borrego_world::World;
use crate::borrego_world::plants::{Form, planted};
use crate::borrego_world::surface::FINEST;
use glam::{Vec2, Vec3};
use seed::Rng;

/// The grid's side streets: across the main street at these `u`, along it at
/// these `v`.
const CROSS_AT: [f32; 9] = [
    -600.0, -450.0, -300.0, -150.0, 0.0, 150.0, 300.0, 450.0, 600.0,
];
const ALONG_AT: [f32; 9] = [
    -440.0, -330.0, -220.0, -110.0, 0.0, 110.0, 220.0, 330.0, 440.0,
];
/// The circle: the ring road's centre line, and its half width.
const RING: f32 = 40.0;
const RING_HALF: f32 = 6.0;
/// The main street is a shopping street with sidewalks this far either way of
/// the circle.
const SHOPS_TO: f32 = 420.0;
/// The diagonals are paved this far from the centre.
const DIAGONAL_PAVED: f32 = 250.0;
/// Streets are filed in pieces no longer than this, metres, so each lies in
/// few cells.
const PIECE: f32 = 60.0;
/// Power poles stand this far apart along a line, metres.
const POLE_SPACING: f32 = 45.0;
/// Fence posts stand this far apart, metres, and a fence is laid in runs of at most this many
/// bays.
const POST_SPACING: f32 = 2.5;
const RUN_BAYS: usize = 6;
/// How far the dirt roads run out of town along the main street, metres.
const ROAD_OUT: f32 = 2_500.0;

/// What a building is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    House,
    Shop,
    Motel,
    Station,
    Church,
    School,
    Trailer,
    Tower,
    Shed,
}

/// A building: what it is, where it stands and which way its front faces,
/// and its solids. The first block is the main mass.
#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    pub kind: Use,
    /// The middle of its front wall, on the ground.
    pub front: Vec2,
    /// Unit vector the front faces, towards its street.
    pub facing: Vec2,
    /// Height of its floor slab's top.
    pub floor: f32,
    /// The name on its sign, if it has one.
    pub name: Option<&'static str>,
    /// A number from 0 to 1 it keeps, for drawing it its own way.
    pub variety: f32,
    pub blocks: Vec<Block>,
}

/// The kinds of fence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fence {
    /// Galvanised chain-link on steel posts with a top rail.
    Chain,
    /// Timber posts and three rails.
    Wood,
    /// Barbed wire on steel T-posts.
    Wire,
}

/// The kinds of road sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Stop,
    /// A street name blade.
    Street,
    /// A speed limit.
    Speed,
}

/// A piece of street furniture, each a soft body in the physics once a
/// vehicle comes near. Points are on the ground.
#[derive(Clone, Debug, PartialEq)]
pub enum Prop {
    /// Posts' feet in order; panels or wires between each pair. A run `tied` to the one
    /// before has no post of its own at its first point: that is the last post of the run
    /// before, and its first bay's rails are tied to where that post stands.
    Fence {
        kind: Fence,
        posts: Vec<Vec3>,
        tied: bool,
    },
    /// A low wall of concrete blocks: joints' feet in order, and its height.
    Wall {
        joints: Vec<Vec3>,
        height: f32,
    },
    /// A wooden power pole, its cross arm along `arm`.
    Pole {
        at: Vec3,
        height: f32,
        arm: Vec2,
    },
    Sign {
        at: Vec3,
        facing: Vec2,
        kind: Sign,
    },
    Mailbox {
        at: Vec3,
        facing: Vec2,
    },
    /// A steel drum.
    Barrel {
        at: Vec3,
    },
    /// A water-filled plastic road barrier, its length along `facing.perp()`.
    Barrier {
        at: Vec3,
        facing: Vec2,
    },
}

/// A lot: a rectangle in the town's frame, `u` from `u0` to `u1` and `v` from
/// the front `front` back to `back`, facing its street at `front`.
#[derive(Clone, Copy, Debug)]
struct Lot {
    u0: f32,
    u1: f32,
    front: f32,
    back: f32,
}

impl Lot {
    fn width(&self) -> f32 {
        self.u1 - self.u0
    }

    fn depth(&self) -> f32 {
        (self.back - self.front).abs()
    }

    /// +1 when the lot lies on the +v side of its front, -1 otherwise.
    fn side(&self) -> f32 {
        (self.back - self.front).signum()
    }

    /// The point `x` across the lot from its middle and `z` back from its front.
    fn at(&self, x: f32, z: f32) -> Vec2 {
        Vec2::new((self.u0 + self.u1) * 0.5 + x, self.front + self.side() * z)
    }

    fn centre(&self) -> Vec2 {
        self.at(0.0, self.depth() * 0.5)
    }
}

/// What a lot holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zone {
    Shops,
    Homes,
}

/// A building's frame: the middle of its front on the ground, the way along
/// its front, the way back from it, and its floor.
#[derive(Clone, Copy)]
struct Frame {
    origin: Vec2,
    right: Vec2,
    back: Vec2,
    floor: f32,
}

impl Frame {
    /// A block `w` wide, `d` deep and `h` high, its middle `x` along the front
    /// and `z` behind it, its bottom `y` above the floor.
    #[allow(clippy::too_many_arguments)]
    fn block(
        &self,
        x: f32,
        z: f32,
        y: f32,
        w: f32,
        d: f32,
        h: f32,
        shape: Shape,
        finish: Finish,
    ) -> Block {
        let c = self.origin + self.right * x + self.back * z;
        Block {
            centre: Vec3::new(c.x, self.floor + y + h * 0.5, c.y),
            half: Vec3::new(w * 0.5, h * 0.5, d * 0.5),
            right: self.right,
            shape,
            finish,
        }
    }

    /// A wall block reaching down below the floor into the ground, so it
    /// stands on a slope without a gap.
    fn walls(&self, x: f32, z: f32, w: f32, d: f32, h: f32, finish: Finish) -> Block {
        self.block(x, z, -SUNK, w, d, h + SUNK, Shape::Box, finish)
    }

    fn post(&self, x: f32, z: f32, h: f32, thick: f32, finish: Finish) -> Block {
        self.block(x, z, -SUNK, thick, thick, h + SUNK, Shape::Box, finish)
    }
}

/// How far walls and posts reach into the ground below the floor, metres.
const SUNK: f32 = 1.5;

/// Shop names on the main street.
const SHOPS: [&str; 10] = [
    "CAFE",
    "MARKET",
    "HARDWARE",
    "DINER",
    "BANK",
    "BOOKS",
    "POST OFFICE",
    "LIQUOR",
    "TACOS",
    "REALTY",
];

/// The colours of the town's stucco, metal and boards, as indices: the
/// renderer holds the palettes.
const STUCCO: u8 = 8;
const METAL: u8 = 6;
const BOARD: u8 = 6;

struct Planner<'a> {
    world: &'a World,
    town: Town,
    /// Rolls from the seed, one after another.
    dice: Rng,
}

/// Lays the town out on `site`.
pub(super) fn lay_out(world: &World, site: Site) -> Town {
    let mut p = Planner {
        world,
        town: Town {
            centre: site.centre,
            along: site.along,
            half: HALF,
            streets: Vec::new(),
            pads: Vec::new(),
            buildings: Vec::new(),
            props: Vec::new(),
            spans: Vec::new(),
            trees: Vec::new(),
            run: Vec::new(),
            street_cells: Buckets::default(),
            pad_cells: Buckets::default(),
            block_cells: Buckets::default(),
            low: Vec2::ZERO,
            high: Vec2::ZERO,
        },
        dice: Rng::stream(u64::from(world.seed()), 0x7041, 0),
    };
    p.streets(site.near);
    p.circle();
    // Streets and pads first: the ground under everything else depends on them.
    p.town.index();
    p.lots();
    p.school();
    p.trailer_parks();
    p.town.index();
    p.power_lines();
    p.signs();
    p.road_works();
    p.windbreak();
    p.run();
    p.town
}

impl Planner<'_> {
    /// World point at town coordinates.
    fn w(&self, u: f32, v: f32) -> Vec2 {
        self.town.world(Vec2::new(u, v))
    }

    /// World direction of a direction in town coordinates.
    fn dir(&self, du: f32, dv: f32) -> Vec2 {
        (self.town.along * du + self.town.along.perp() * dv).normalize_or(self.town.along)
    }

    /// Ground height at a world point, with the town's streets as laid so far.
    fn height(&self, p: Vec2) -> f32 {
        self.world.surface_with(Some(&self.town), p.x, p.y, FINEST)
    }

    fn ground(&self, p: Vec2) -> Vec3 {
        Vec3::new(p.x, self.height(p), p.y)
    }

    /// A street from `a` to `b` in town coordinates, filed in short pieces.
    fn street(&mut self, a: Vec2, b: Vec2, half: f32, paved: bool, walk: f32) {
        let (a, b) = (self.town.world(a), self.town.world(b));
        self.road(a, b, half, paved, walk);
    }

    /// A street from `a` to `b` in world coordinates, filed in short pieces.
    fn road(&mut self, a: Vec2, b: Vec2, half: f32, paved: bool, walk: f32) {
        let pieces = (a.distance(b) / PIECE).ceil().max(1.0) as usize;
        for k in 0..pieces {
            let t0 = k as f32 / pieces as f32;
            let t1 = (k + 1) as f32 / pieces as f32;
            // A dirt road ends at the shore: it does not run on under a lake.
            let land = self.world.base(a.lerp(b, t1));
            if !paved && (land.water > -1.0 || land.height < 0.5) {
                break;
            }
            self.town.streets.push(Street {
                a: a.lerp(b, t0),
                b: a.lerp(b, t1),
                half,
                paved,
                walk,
            });
        }
    }

    fn streets(&mut self, near: Vec2) {
        let (hu, hv) = (HALF.x, HALF.y);
        let start = RING + RING_HALF;
        // The main street: shops with sidewalks near the circle, then houses,
        // then out of town as a dirt road each way.
        for s in [-1.0f32, 1.0] {
            self.street(
                Vec2::new(s * start, 0.0),
                Vec2::new(s * SHOPS_TO, 0.0),
                7.5,
                true,
                3.0,
            );
            self.street(
                Vec2::new(s * SHOPS_TO, 0.0),
                Vec2::new(s * hu, 0.0),
                6.5,
                true,
                0.0,
            );
            self.street(
                Vec2::new(s * hu, 0.0),
                Vec2::new(s * (hu + ROAD_OUT), 0.0),
                4.0,
                false,
                0.0,
            );
        }
        // The cross street.
        for s in [-1.0f32, 1.0] {
            self.street(
                Vec2::new(0.0, s * start),
                Vec2::new(0.0, s * 220.0),
                6.0,
                true,
                2.5,
            );
            self.street(
                Vec2::new(0.0, s * 220.0),
                Vec2::new(0.0, s * hv),
                5.5,
                true,
                0.0,
            );
        }
        // The diagonals, paved near the circle.
        for (su, sv) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let d = Vec2::new(su, sv).normalize();
            let edge = (hu / d.x.abs()).min(hv / d.y.abs());
            self.street(d * start, d * DIAGONAL_PAVED, 5.0, true, 0.0);
            self.street(d * DIAGONAL_PAVED, d * edge, 4.0, false, 0.0);
        }
        // The grid: the first ring of side streets paved near the centre.
        let first = CROSS_AT.get(5).copied().unwrap_or(150.0);
        let near_v = ALONG_AT.get(5).copied().unwrap_or(110.0);
        let (u_end, v_end) = (
            CROSS_AT.last().copied().unwrap_or(600.0),
            ALONG_AT.last().copied().unwrap_or(440.0),
        );
        for v in ALONG_AT.into_iter().filter(|v| *v != 0.0) {
            if (v.abs() - near_v).abs() < 1.0 {
                let paved_to = 450.0;
                self.street(
                    Vec2::new(-paved_to, v),
                    Vec2::new(paved_to, v),
                    5.0,
                    true,
                    0.0,
                );
                for s in [-1.0f32, 1.0] {
                    self.street(
                        Vec2::new(s * paved_to, v),
                        Vec2::new(s * u_end, v),
                        4.0,
                        false,
                        0.0,
                    );
                }
            } else {
                self.street(Vec2::new(-u_end, v), Vec2::new(u_end, v), 4.0, false, 0.0);
            }
        }
        for u in CROSS_AT.into_iter().filter(|u| *u != 0.0) {
            if (u.abs() - first).abs() < 1.0 {
                let paved_to = 220.0;
                self.street(
                    Vec2::new(u, -paved_to),
                    Vec2::new(u, paved_to),
                    5.0,
                    true,
                    0.0,
                );
                for s in [-1.0f32, 1.0] {
                    self.street(
                        Vec2::new(u, s * paved_to),
                        Vec2::new(u, s * v_end),
                        4.0,
                        false,
                        0.0,
                    );
                }
            } else {
                self.street(Vec2::new(u, -v_end), Vec2::new(u, v_end), 4.0, false, 0.0);
            }
        }
        // A dirt road out to the spot the town is reached from, leaving from
        // whichever end of the main or cross street lies nearest it.
        let local = self.town.local(near);
        let ends = [
            Vec2::new(hu, 0.0),
            Vec2::new(-hu, 0.0),
            Vec2::new(0.0, hv),
            Vec2::new(0.0, -hv),
        ];
        let from = ends
            .into_iter()
            .min_by(|a, b| a.distance(local).total_cmp(&b.distance(local)))
            .unwrap_or(Vec2::new(hu, 0.0));
        let out = from + from.normalize_or(Vec2::X) * 120.0;
        let to = local - (local - out).normalize_or(Vec2::X) * 25.0;
        self.street(from, out, 3.5, false, 0.0);
        if out.distance(to) > 1.0 {
            self.street(out, to, 3.5, false, 0.0);
        }
    }

    /// The ring road round the circle, and its lawn with palms.
    fn circle(&mut self) {
        let sides = 28;
        for k in 0..sides {
            let a0 = k as f32 / sides as f32 * std::f32::consts::TAU;
            let a1 = (k + 1) as f32 / sides as f32 * std::f32::consts::TAU;
            let p0 = Vec2::from_angle(a0) * RING;
            let p1 = Vec2::from_angle(a1) * RING;
            self.street(p0, p1, RING_HALF, true, 0.0);
        }
        let inner = (RING - RING_HALF - 1.5) / std::f32::consts::SQRT_2;
        for turn in [0.0f32, 0.25 * std::f32::consts::PI] {
            self.town.pads.push(Pad {
                centre: self.town.centre,
                right: self.dir(turn.cos(), turn.sin()),
                half: Vec2::splat(inner),
                cover: Covering::Lawn,
            });
        }
    }

    /// A planted tree, unless it would stand on a street or in a building.
    fn tree(&mut self, at: Vec2, form: Form, height: f32) {
        let variety = self.dice.unit();
        let on_street = self.town.streets_near(at).any(|(s, d)| d < s.half + 0.5);
        let in_building = self
            .town
            .buildings
            .iter()
            .any(|b| b.blocks.iter().any(|k| k.covers(at, 1.0)));
        if on_street || in_building {
            return;
        }
        let ground = self.ground(at);
        self.town.trees.push(planted(form, ground, height, variety));
    }

    /// Whether a rectangle in town coordinates comes within `margin` of any
    /// street's edge or of the circle.
    fn clear_of_streets(&self, lot: &Lot, margin: f32) -> bool {
        let corners = [
            Vec2::new(lot.u0, lot.front),
            Vec2::new(lot.u1, lot.front),
            Vec2::new(lot.u0, lot.back),
            Vec2::new(lot.u1, lot.back),
            lot.centre(),
            lot.at(0.0, 0.0),
            lot.at(0.0, lot.depth()),
        ];
        corners.iter().all(|c| {
            let p = self.town.world(*c);
            c.length() > RING + RING_HALF + 8.0
                && self
                    .town
                    .streets_near(p)
                    .all(|(s, d)| d > s.half + s.walk + margin)
        })
    }

    /// How built up the town is at a point in its frame: thick at the centre,
    /// thinning out to empty lots at its edge.
    fn density(local: Vec2) -> f32 {
        let r = (local / HALF).length();
        1.0 - 0.85 * seed::num::smoothstep(0.3, 1.05, r)
    }

    fn lots(&mut self) {
        for pair in CROSS_AT.windows(2) {
            let &[u0, u1] = pair else { continue };
            for pair in ALONG_AT.windows(2) {
                let &[v0, v1] = pair else { continue };
                let mid = Vec2::new((u0 + u1) * 0.5, (v0 + v1) * 0.5);
                if self.special_block(mid) {
                    continue;
                }
                let split = (v0 + v1) * 0.5;
                for (front, back) in [(v0, split), (v1, split)] {
                    self.row(u0, u1, front, back);
                }
            }
        }
    }

    /// Blocks given over whole to the school or a trailer park.
    fn special_block(&self, mid: Vec2) -> bool {
        Self::school_block(mid) || Self::trailer_block(mid)
    }

    fn school_block(mid: Vec2) -> bool {
        mid.distance(Vec2::new(375.0, -165.0)) < 1.0
    }

    fn trailer_block(mid: Vec2) -> bool {
        mid.distance(Vec2::new(-525.0, -275.0)) < 1.0
            || mid.distance(Vec2::new(-525.0, -385.0)) < 1.0
    }

    /// One row of lots along a block, facing the street at `front`.
    fn row(&mut self, u0: f32, u1: f32, front: f32, back: f32) {
        let side = (back - front).signum();
        let on_main = front == 0.0;
        let zone = if on_main && u0.abs().max(u1.abs()) <= SHOPS_TO + 40.0 {
            Zone::Shops
        } else {
            Zone::Homes
        };
        // The street at the front: its edge, and a setback behind it.
        let street_edge = if on_main { 12.0 } else { 6.5 };
        let front_line = front + side * street_edge;
        let back_line = back - side * 1.0;
        let (mut u, end) = (u0 + 8.0, u1 - 8.0);
        let mut first = true;
        while u < end - 12.0 {
            let width = match (zone, first) {
                (Zone::Shops, true) if (u0 - 150.0).abs() < 1.0 && side > 0.0 => 46.0,
                (Zone::Shops, true) if (u0 + 300.0).abs() < 1.0 && side < 0.0 => 64.0,
                (Zone::Homes, true) if (u0 + 300.0).abs() < 1.0 && (front - 110.0).abs() < 1.0 => {
                    44.0
                }
                (Zone::Homes, true) if (u0 - 450.0).abs() < 1.0 && (front - 220.0).abs() < 1.0 => {
                    30.0
                }
                (Zone::Shops, _) => self.dice.range(18.0, 30.0),
                (Zone::Homes, _) => self.dice.range(24.0, 34.0),
            };
            let width = width.min(end - u);
            let lot = Lot {
                u0: u,
                u1: u + width,
                front: front_line,
                back: back_line,
            };
            if self.clear_of_streets(&lot, 1.0) {
                let special = if first {
                    self.special_lot(u0, front, side)
                } else {
                    None
                };
                match special {
                    Some(kind) => self.special(kind, &lot),
                    None => self.fill(zone, &lot),
                }
            }
            first = false;
            u += width;
        }
    }

    /// The lots at the start of certain rows hold the town's one of a kind.
    fn special_lot(&self, u0: f32, front: f32, side: f32) -> Option<Use> {
        let at =
            |u: f32, f: f32, s: f32| (u0 - u).abs() < 1.0 && (front - f).abs() < 1.0 && side == s;
        if at(150.0, 0.0, 1.0) {
            Some(Use::Station)
        } else if at(-300.0, 0.0, -1.0) {
            Some(Use::Motel)
        } else if at(-300.0, 110.0, 1.0) {
            Some(Use::Church)
        } else if at(450.0, 220.0, 1.0) {
            Some(Use::Tower)
        } else {
            None
        }
    }

    /// The frame of a building on `lot`, its front `setback` behind the
    /// lot's front and `x` across from its middle, with its floor set just
    /// above the highest ground under a footprint `w` by `d`.
    fn frame(&self, lot: &Lot, x: f32, setback: f32, w: f32, d: f32) -> Frame {
        let origin = self.town.world(lot.at(x, setback));
        let back = self.dir(0.0, lot.side());
        let right = back.perp();
        let mut floor = f32::MIN;
        for (a, b) in [(-0.5, 0.0), (0.5, 0.0), (-0.5, 1.0), (0.5, 1.0), (0.0, 0.5)] {
            floor = floor.max(self.height(origin + right * (a * w) + back * (b * d)));
        }
        Frame {
            origin,
            right,
            back,
            floor: floor + 0.15,
        }
    }

    /// `f` with its floor set just above the highest ground under a rectangle `w` by `d`,
    /// `x` along its front and `z` behind it in the middle.
    fn floored(&self, f: &Frame, x: f32, z: f32, w: f32, d: f32) -> Frame {
        let c = f.origin + f.right * x + f.back * z;
        let mut floor = f32::MIN;
        for (a, b) in [
            (-0.5, -0.5),
            (0.5, -0.5),
            (-0.5, 0.5),
            (0.5, 0.5),
            (0.0, 0.0),
        ] {
            floor = floor.max(self.height(c + f.right * (a * w) + f.back * (b * d)));
        }
        Frame {
            floor: floor + 0.15,
            ..*f
        }
    }

    /// The lowest and highest ground under a block.
    fn ground_under(&self, b: &Block) -> (f32, f32) {
        let c = Vec2::new(b.centre.x, b.centre.z);
        let (r, f) = (b.right * b.half.x, b.right.perp() * b.half.z);
        [
            (-1.0, -1.0),
            (1.0, -1.0),
            (-1.0, 1.0),
            (1.0, 1.0),
            (0.0, 0.0),
        ]
        .into_iter()
        .map(|(a, k)| self.height(c + r * a + f * k))
        .fold((f32::MAX, f32::MIN), |(lo, hi), h| (lo.min(h), hi.max(h)))
    }

    fn building(
        &mut self,
        kind: Use,
        frame: &Frame,
        name: Option<&'static str>,
        mut blocks: Vec<Block>,
    ) {
        blocks.truncate(16);
        // Whatever stands in the ground reaches below the lowest of it, however the land falls.
        for b in &mut blocks {
            let (lowest, highest) = self.ground_under(b);
            let (bottom, top) = (b.centre.y - b.half.y, b.centre.y + b.half.y);
            if bottom < highest {
                let bottom = bottom.min(lowest - 0.3);
                b.centre.y = (bottom + top) * 0.5;
                b.half.y = (top - bottom) * 0.5;
            }
        }
        let variety = self.dice.unit();
        self.town.buildings.push(Building {
            kind,
            front: frame.origin,
            facing: -frame.back,
            floor: frame.floor,
            name,
            variety,
            blocks,
        });
    }

    fn fill(&mut self, zone: Zone, lot: &Lot) {
        let local = lot.centre();
        if !self.dice.chance(Self::density(local)) {
            // An empty lot, perhaps fenced with wire.
            if self.dice.chance(0.3) {
                self.front_fence(lot, Some(Fence::Wire), None);
            }
            return;
        }
        match zone {
            Zone::Shops => {
                if self.dice.chance(0.18) {
                    self.parking(lot);
                } else {
                    self.shop(lot);
                }
            }
            Zone::Homes => self.house(lot),
        }
    }

    fn special(&mut self, kind: Use, lot: &Lot) {
        match kind {
            Use::Station => self.station(lot),
            Use::Motel => self.motel(lot),
            Use::Church => self.church(lot),
            Use::Tower => self.tower(lot),
            _ => self.fill(Zone::Homes, lot),
        }
    }

    fn pad(&mut self, lot: &Lot, x: f32, z: f32, w: f32, d: f32, cover: Covering) {
        let centre = self.town.world(lot.at(x, z + d * 0.5));
        self.town.pads.push(Pad {
            centre,
            right: self.town.along,
            half: Vec2::new(w * 0.5, d * 0.5),
            cover,
        });
    }

    fn parking(&mut self, lot: &Lot) {
        let (w, d) = (lot.width() - 2.0, lot.depth().min(40.0));
        self.pad(lot, 0.0, 0.0, w, d, Covering::Asphalt);
        if self.dice.chance(0.5) {
            let at = self.ground(self.town.world(lot.at(lot.width() * 0.5 - 2.0, d - 1.5)));
            self.town.props.push(Prop::Barrel { at });
        }
    }

    fn shop(&mut self, lot: &Lot) {
        let w = (lot.width() - self.dice.range(0.5, 4.0)).max(10.0);
        let d = self.dice.range(14.0, 22.0).min(lot.depth() - 4.0);
        let h = self.dice.range(4.0, 5.6);
        let f = self.frame(lot, 0.0, 0.3, w, d);
        let colour = Finish::Stucco((self.dice.unit() * STUCCO as f32) as u8);
        let mut blocks = vec![f.walls(0.0, d * 0.5, w, d, h, colour)];
        // A portal along the front: a roof on posts standing on the sidewalk.
        if self.dice.chance(0.7) {
            let deep = 2.4;
            let posts = ((w / 4.0).floor() as i32).clamp(2, 6);
            let roof_at = 3.0;
            blocks.push(f.block(
                0.0,
                -deep * 0.5,
                roof_at,
                w,
                deep,
                0.18,
                Shape::Box,
                Finish::Wood,
            ));
            for k in 0..posts {
                let x = -w * 0.5 + 0.3 + (w - 0.6) * k as f32 / (posts - 1).max(1) as f32;
                blocks.push(f.post(x, -deep + 0.2, roof_at, 0.18, Finish::Wood));
            }
        }
        let name = self.dice.pick(&SHOPS).copied();
        let board = Finish::Board((self.dice.unit() * BOARD as f32) as u8);
        blocks.push(f.block(0.0, -0.08, h - 1.2, w * 0.7, 0.14, 1.0, Shape::Box, board));
        self.building(Use::Shop, &f, name, blocks);
        if self.dice.chance(0.3) {
            let at = self.ground(self.town.world(lot.at(w * 0.5 + 0.8, d * 0.8)));
            self.town.props.push(Prop::Barrel { at });
        }
    }

    fn house(&mut self, lot: &Lot) {
        let w = self.dice.range(9.0, 15.0).min(lot.width() - 8.0);
        let d = self.dice.range(8.0, 12.0);
        let h = self.dice.range(2.7, 3.2);
        let setback = self.dice.range(6.0, 10.0);
        let x = self.dice.range(-2.0, 2.0) - 1.5;
        let f = self.frame(lot, x, setback, w, d);
        let adobe = self.dice.chance(0.25);
        let walls = if adobe {
            Finish::Adobe
        } else {
            Finish::Stucco((self.dice.unit() * STUCCO as f32) as u8)
        };
        let gable = self.dice.chance(0.4);
        let mut blocks = vec![f.walls(0.0, d * 0.5, w, d, if gable { h } else { h + 0.4 }, walls)];
        if gable {
            let roof = Finish::Roof(1 + (self.dice.unit() * 2.0) as u8);
            blocks.push(f.block(
                0.0,
                d * 0.5,
                h,
                w + 0.8,
                d + 0.8,
                self.dice.range(1.1, 1.6),
                Shape::Gable,
                roof,
            ));
        }
        if self.dice.chance(0.6) {
            let (pw, deep) = (w * self.dice.range(0.4, 0.8), 2.2);
            let px = self.dice.range(-(w - pw) * 0.5, (w - pw) * 0.5);
            blocks.push(f.block(
                px,
                -deep * 0.5,
                h - 0.4,
                pw,
                deep,
                0.12,
                Shape::Box,
                Finish::Wood,
            ));
            for s in [-1.0f32, 1.0] {
                blocks.push(f.post(
                    px + s * (pw * 0.5 - 0.15),
                    -deep + 0.15,
                    h - 0.4,
                    0.14,
                    Finish::Wood,
                ));
            }
        }
        // A carport beside the house, over the driveway.
        let drive_x = w * 0.5 + 3.0;
        let carport = self.dice.chance(0.35) && drive_x + 2.0 < lot.width() * 0.5 - x;
        if carport {
            let metal = Finish::Metal((self.dice.unit() * METAL as f32) as u8);
            blocks.push(f.block(drive_x, 3.0, 2.3, 3.4, 6.0, 0.1, Shape::Box, metal));
            for (a, b) in [(-1.0f32, 0.0f32), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)] {
                blocks.push(f.post(drive_x + a * 1.55, 0.2 + b * 5.6, 2.3, 0.1, metal));
            }
        }
        if self.dice.chance(0.35) {
            let shed = if self.dice.chance(0.5) {
                Finish::Wood
            } else {
                Finish::Metal((self.dice.unit() * METAL as f32) as u8)
            };
            let yard = self.floored(&f, -w * 0.25, d + 3.5, 2.6, 2.2);
            blocks.push(yard.walls(-w * 0.25, d + 3.5, 2.6, 2.2, 2.2, shed));
        }
        self.building(Use::House, &f, None, blocks);
        // The driveway, from the street to beside the house.
        // Across the lot, where the carport is: a frame's x runs against the lot's on its +v side.
        let lot_x = x - lot.side() * drive_x;
        self.pad(
            lot,
            lot_x,
            -2.0,
            3.2,
            setback + 2.0 + if carport { 6.0 } else { 0.0 },
            Covering::Gravel,
        );
        let fence = match self.dice.unit() {
            r if r < 0.3 => Some(Fence::Chain),
            r if r < 0.55 => Some(Fence::Wood),
            r if r < 0.65 => Some(Fence::Wire),
            _ => None,
        };
        let wall = fence.is_none() && self.dice.chance(0.35);
        if wall {
            self.front_wall(lot, lot_x);
        } else {
            self.front_fence(lot, fence, Some(lot_x));
        }
        // A mailbox at the street by the driveway.
        let at = self.ground(self.town.world(lot.at(lot_x - 2.4, -0.6)));
        self.town.props.push(Prop::Mailbox {
            at,
            facing: self.dir(0.0, -lot.side()),
        });
        // Trees in the yard, clear of the house.
        for _ in 0..(self.dice.unit() * 2.6) as usize {
            let form = self
                .dice
                .pick(&[
                    Form::Evergreen,
                    Form::PaloVerde,
                    Form::PaloVerde,
                    Form::Palm,
                ])
                .copied()
                .unwrap_or(Form::PaloVerde);
            let height = match form {
                Form::Palm => self.dice.range(7.0, 13.0),
                Form::Evergreen => self.dice.range(5.0, 9.0),
                _ => self.dice.range(3.0, 6.0),
            };
            let tx = self
                .dice
                .range(-lot.width() * 0.5 + 2.0, lot.width() * 0.5 - 2.0);
            let tz = self.dice.range(1.5, setback - 1.5);
            if (tx - lot_x).abs() > 3.0 {
                let at = self.town.world(lot.at(tx, tz));
                self.tree(at, form, height);
            }
        }
    }

    /// A fence along a lot's front, leaving a gap for a driveway at `gap_x`
    /// (across the lot from its middle).
    fn front_fence(&mut self, lot: &Lot, kind: Option<Fence>, gap_x: Option<f32>) {
        let Some(kind) = kind else { return };
        let (a, b) = (-lot.width() * 0.5 + 0.5, lot.width() * 0.5 - 0.5);
        match gap_x {
            Some(g) => {
                self.fence(kind, lot.at(a, 0.2), lot.at(g - 2.0, 0.2));
                self.fence(kind, lot.at(g + 2.0, 0.2), lot.at(b, 0.2));
            }
            None => self.fence(kind, lot.at(a, 0.2), lot.at(b, 0.2)),
        }
    }

    /// A fence run between two points in town coordinates.
    fn fence(&mut self, kind: Fence, a: Vec2, b: Vec2) {
        let length = a.distance(b);
        if length < 2.0 {
            return;
        }
        let n = (length / POST_SPACING).ceil().max(1.0) as usize;
        let posts: Vec<Vec3> = (0..=n)
            .map(|k| self.ground(self.town.world(a.lerp(b, k as f32 / n as f32))))
            .collect();
        // Long fences are laid as runs of a few bays, each tied to the last post of the run
        // before, so only the stretch a vehicle comes near need be live.
        let mut start = 0;
        while start + 1 < posts.len() {
            let end = (start + RUN_BAYS).min(posts.len() - 1);
            self.town.props.push(Prop::Fence {
                kind,
                posts: posts
                    .get(start..=end)
                    .map(<[Vec3]>::to_vec)
                    .unwrap_or_default(),
                tied: start > 0,
            });
            start = end;
        }
    }

    fn front_wall(&mut self, lot: &Lot, gap_x: f32) {
        let (a, b) = (-lot.width() * 0.5 + 0.5, lot.width() * 0.5 - 0.5);
        let height = self.dice.range(0.7, 1.1);
        for (from, to) in [(a, gap_x - 2.0), (gap_x + 2.0, b)] {
            let length = to - from;
            if length < 1.5 {
                continue;
            }
            let n = (length / 1.2).ceil().max(1.0) as usize;
            let joints = (0..=n)
                .map(|k| {
                    let x = from + length * k as f32 / n as f32;
                    self.ground(self.town.world(lot.at(x, 0.3)))
                })
                .collect();
            self.town.props.push(Prop::Wall { joints, height });
        }
    }

    fn station(&mut self, lot: &Lot) {
        let w = lot.width() - 2.0;
        let d = lot.depth().min(44.0);
        self.pad(lot, 0.0, -0.5, w, d, Covering::Concrete);
        let front = self.frame(lot, 0.0, 0.0, w, 0.0);
        let f = self.floored(&front, 0.0, d - 6.0, 13.0, 9.0);
        let metal = Finish::Metal(0);
        let (cw, cd, ch, cz) = (18.0, 10.0, 4.6, 9.0);
        let canopy = self.floored(&front, 0.0, cz, cw, cd);
        let mut blocks = vec![
            f.walls(0.0, d - 6.0, 13.0, 9.0, 4.0, Finish::Stucco(0)),
            canopy.block(0.0, cz, ch, cw, cd, 0.6, Shape::Box, metal),
        ];
        for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            blocks.push(canopy.post(
                a * (cw * 0.5 - 2.0),
                cz + b * (cd * 0.5 - 1.5),
                ch,
                0.45,
                metal,
            ));
        }
        for s in [-1.0f32, 1.0] {
            let x = s * 3.5;
            let island = self.floored(&front, x, cz, 1.2, 5.0);
            blocks.push(island.walls(x, cz, 1.2, 5.0, 0.18, Finish::Concrete));
            for k in [-1.0f32, 1.0] {
                blocks.push(island.block(
                    x,
                    cz + k * 1.4,
                    0.18,
                    0.6,
                    0.9,
                    1.6,
                    Shape::Box,
                    Finish::Metal(1),
                ));
            }
        }
        blocks.push(f.block(
            0.0,
            d - 10.6,
            2.9,
            9.0,
            0.14,
            0.9,
            Shape::Box,
            Finish::Board(0),
        ));
        // The price sign on its pole by the street.
        let px = w * 0.5 - 2.0;
        let sign = self.floored(&front, px, 1.0, 0.3, 0.3);
        blocks.push(sign.post(px, 1.0, 6.0, 0.3, Finish::Metal(0)));
        blocks.push(sign.block(px, 1.0, 6.0, 2.6, 0.3, 1.8, Shape::Box, Finish::Board(1)));
        self.building(Use::Station, &f, Some("GAS"), blocks);
        for k in 0..4 {
            let at = self.ground(
                self.town
                    .world(lot.at(-w * 0.5 + 1.2 + k as f32 * 0.7, d - 2.0)),
            );
            self.town.props.push(Prop::Barrel { at });
        }
    }

    fn motel(&mut self, lot: &Lot) {
        let w = lot.width() - 4.0;
        let d = lot.depth();
        self.pad(lot, 0.0, 0.0, w, d - 12.0, Covering::Asphalt);
        let front = self.frame(lot, 0.0, 0.0, w, 0.0);
        let wing = (w - 4.0).min(52.0);
        let f = self.floored(&front, 0.0, d - 6.0, wing, 9.0);
        let colour = Finish::Stucco(2);
        let mut blocks = vec![
            f.walls(0.0, d - 6.0, wing, 9.0, 3.3, colour),
            f.block(
                0.0,
                d - 12.2,
                2.7,
                wing,
                2.4,
                0.15,
                Shape::Box,
                Finish::Wood,
            ),
        ];
        let posts = 8;
        for k in 0..posts {
            let x = -wing * 0.5 + 0.3 + (wing - 0.6) * k as f32 / (posts - 1) as f32;
            blocks.push(f.post(x, d - 13.2, 2.7, 0.16, Finish::Wood));
        }
        let office = self.floored(&front, -w * 0.5 + 6.0, 6.0, 10.0, 8.0);
        blocks.push(office.walls(-w * 0.5 + 6.0, 6.0, 10.0, 8.0, 3.6, colour));
        let px = w * 0.5 - 3.0;
        let sign = self.floored(&front, px, 1.5, 0.3, 0.3);
        blocks.push(sign.post(px, 1.5, 7.0, 0.3, Finish::Wood));
        blocks.push(sign.block(px, 1.5, 7.0, 4.2, 0.3, 1.6, Shape::Box, Finish::Board(2)));
        self.building(Use::Motel, &f, Some("MOTEL"), blocks);
    }

    fn church(&mut self, lot: &Lot) {
        let (w, d) = (11.0, 24.0);
        let f = self.frame(lot, 0.0, 8.0, w, d);
        let walls = Finish::Stucco(1);
        let blocks = vec![
            f.walls(0.0, d * 0.5, w, d, 5.5, walls),
            // The ridge runs front to back: the block turned a right angle.
            Block {
                right: f.back,
                ..f.block(
                    0.0,
                    d * 0.5,
                    5.5,
                    d + 0.6,
                    w + 0.8,
                    2.6,
                    Shape::Gable,
                    Finish::Roof(1),
                )
            },
            f.walls(w * 0.5 - 2.0, 2.0, 4.0, 4.0, 10.0, walls),
        ];
        self.building(Use::Church, &f, None, blocks);
        self.pad(lot, 0.0, 0.0, 6.0, 8.0, Covering::Concrete);
        for k in 0..3 {
            let at = self
                .town
                .world(lot.at(-w * 0.5 - 4.0, 4.0 + k as f32 * 8.0));
            self.tree(at, Form::Evergreen, 8.0);
        }
    }

    fn tower(&mut self, lot: &Lot) {
        let f = self.frame(lot, 0.0, 14.0, 8.0, 8.0);
        let metal = Finish::Metal(2);
        let (legs, top) = (3.2, 18.0);
        let mut blocks = vec![f.block(0.0, 4.0, top, 9.0, 9.0, 6.0, Shape::Drum, metal)];
        for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            blocks.push(f.post(a * legs, 4.0 + b * legs, top, 0.35, metal));
        }
        self.building(Use::Tower, &f, None, blocks);
        let fence_at = |x: f32, z: f32| lot.at(x, z);
        let (a, b, c, e) = (
            fence_at(-7.0, 7.0),
            fence_at(7.0, 7.0),
            fence_at(7.0, 21.0),
            fence_at(-7.0, 21.0),
        );
        self.fence(Fence::Chain, a, b);
        self.fence(Fence::Chain, b, c);
        self.fence(Fence::Chain, c, e);
        self.fence(Fence::Chain, e, a);
    }

    /// The school fills a block: classroom wings round a yard, a lawn, a
    /// parking lot and a chain-link fence.
    fn school(&mut self) {
        let (u0, u1, v0, v1) = (308.0, 442.0, -213.0, -117.0);
        let lot = Lot {
            u0,
            u1,
            front: v1,
            back: v0,
        };
        let w = u1 - u0;
        self.pad(&lot, 30.0, 40.0, 60.0, 45.0, Covering::Lawn);
        self.pad(&lot, -45.0, 2.0, 36.0, 22.0, Covering::Asphalt);
        for (x, z, ww) in [
            (-40.0f32, 34.0f32, 40.0f32),
            (-40.0, 62.0, 40.0),
            (25.0, 12.0, 46.0),
        ] {
            let f = self.frame(&lot, x, z, ww, 9.0);
            let colour = Finish::Stucco(3);
            let mut blocks = vec![
                f.walls(0.0, 4.5, ww, 9.0, 3.6, colour),
                f.block(0.0, -1.2, 2.8, ww, 2.4, 0.14, Shape::Box, Finish::Metal(3)),
            ];
            for k in 0..6 {
                let px = -ww * 0.5 + 0.4 + (ww - 0.8) * k as f32 / 5.0;
                blocks.push(f.post(px, -2.2, 2.8, 0.14, Finish::Metal(3)));
            }
            let name = (z < 20.0).then_some("SCHOOL");
            if name.is_some() {
                blocks.push(f.block(
                    0.0,
                    -0.08,
                    2.9,
                    10.0,
                    0.14,
                    0.8,
                    Shape::Box,
                    Finish::Board(3),
                ));
            }
            self.building(Use::School, &f, name, blocks);
        }
        // The fence round the block, with gates on the street side.
        let (a, b, c, d) = (
            Vec2::new(u0, v1 - 0.3),
            Vec2::new(u1, v1 - 0.3),
            Vec2::new(u1, v0 + 0.3),
            Vec2::new(u0, v0 + 0.3),
        );
        let gate = |t: f32| a.lerp(b, t);
        self.fence(Fence::Chain, a, gate(0.08));
        self.fence(Fence::Chain, gate(0.20), gate(0.62));
        self.fence(Fence::Chain, gate(0.70), b);
        self.fence(Fence::Chain, b, c);
        self.fence(Fence::Chain, c, d);
        self.fence(Fence::Chain, d, a);
        for k in 0..5 {
            let at = self
                .town
                .world(Vec2::new(u0 + 10.0 + k as f32 * (w - 20.0) / 4.0, v0 + 6.0));
            let h = self.dice.range(7.0, 10.0);
            self.tree(at, Form::Evergreen, h);
        }
    }

    /// Trailer parks: rows of mobile homes on gravel, fenced with wire.
    fn trailer_parks(&mut self) {
        for (u0, u1, v0, v1) in [
            (-592.0f32, -458.0f32, -324.0f32, -226.0f32),
            (-592.0, -458.0, -434.0, -336.0),
        ] {
            if !self.dice.chance(0.85) {
                continue;
            }
            let lot = Lot {
                u0,
                u1,
                front: v1,
                back: v0,
            };
            self.pad(&lot, 0.0, 0.0, u1 - u0, v1 - v0, Covering::Gravel);
            let mut x = -(u1 - u0) * 0.5 + 5.0;
            while x < (u1 - u0) * 0.5 - 5.0 {
                for z in [6.0f32, 52.0] {
                    if !self.dice.chance(0.8) {
                        continue;
                    }
                    let f = self.frame(&lot, x, z, 4.4, 16.0);
                    let metal = Finish::Metal((self.dice.unit() * METAL as f32) as u8);
                    let long = self.dice.range(13.0, 18.0);
                    let blocks = vec![
                        Block {
                            right: f.back,
                            ..f.block(
                                0.0,
                                long * 0.5,
                                -SUNK,
                                long,
                                4.2,
                                2.7 + SUNK,
                                Shape::Box,
                                metal,
                            )
                        },
                        f.block(
                            2.6,
                            4.0,
                            -SUNK,
                            1.0,
                            1.4,
                            SUNK + 0.3,
                            Shape::Box,
                            Finish::Wood,
                        ),
                    ];
                    self.building(Use::Trailer, &f, None, blocks);
                    if self.dice.chance(0.3) {
                        let at = self.ground(self.town.world(lot.at(x + 3.4, z + long - 1.0)));
                        self.town.props.push(Prop::Barrel { at });
                    }
                }
                x += self.dice.range(11.0, 14.0);
            }
            self.fence(
                Fence::Wire,
                Vec2::new(u0, v1 - 0.3),
                Vec2::new(u0 + 50.0, v1 - 0.3),
            );
            self.fence(
                Fence::Wire,
                Vec2::new(u0 + 62.0, v1 - 0.3),
                Vec2::new(u1, v1 - 0.3),
            );
        }
    }

    /// Power lines along the main streets, a pole every `POLE_SPACING`, clear
    /// of crossing streets; each line's poles in order, its wires between.
    fn power_lines(&mut self) {
        let mut lines: Vec<(Vec2, Vec2, f32)> = Vec::new();
        let (hu, hv) = (HALF.x - 20.0, HALF.y - 20.0);
        // (from, to, offset to the side), in town coordinates.
        // The main street's line runs down the back lots: its sidewalks and shop fronts leave
        // no room for poles.
        lines.push((Vec2::new(-hu, -55.0), Vec2::new(hu, -55.0), 0.0));
        lines.push((Vec2::new(0.0, -hv), Vec2::new(0.0, hv), 10.5));
        for v in [-330.0f32, -110.0, 110.0, 330.0] {
            lines.push((Vec2::new(-hu, v), Vec2::new(hu, v), 7.5));
        }
        for u in [-450.0f32, 300.0] {
            lines.push((Vec2::new(u, -hv), Vec2::new(u, hv), 7.0));
        }
        for (a, b, offset) in lines {
            let along = (b - a).normalize_or(Vec2::X);
            let side = along.perp() * offset;
            let n = (a.distance(b) / POLE_SPACING).floor() as usize;
            let mut last: Option<usize> = None;
            for k in 0..=n {
                let local = a + along * (k as f32 * POLE_SPACING) + side;
                let p = self.town.world(local);
                let blocked = local.length() < RING + RING_HALF + 6.0
                    || self
                        .town
                        .streets_near(p)
                        .any(|(s, d)| d < s.half + s.walk + 1.0)
                    || self
                        .town
                        .block_cells
                        .at(p)
                        .iter()
                        .any(|&q| self.town.block(q).is_some_and(|b| b.covers(p, 1.5)));
                if blocked {
                    // No pole here, so the wires end at the last one: no span skips a gap.
                    last = None;
                    continue;
                }
                let height = self.dice.range(9.0, 10.5);
                self.town.props.push(Prop::Pole {
                    at: self.ground(p),
                    height,
                    arm: self.dir(along.x, along.y).perp(),
                });
                let here = self.town.props.len() - 1;
                if let Some(prev) = last {
                    self.town.spans.push((prev, here));
                }
                last = Some(here);
            }
        }
    }

    /// Stop signs where side streets meet the paved ones, a name blade at
    /// each paved corner, and speed limits where the main street enters.
    fn signs(&mut self) {
        for u in CROSS_AT {
            for v in ALONG_AT {
                let at = Vec2::new(u, v);
                if at.length() < RING + 20.0 {
                    continue;
                }
                let p = self.town.world(at);
                let paved: Vec<&Street> = self
                    .town
                    .streets_near(p)
                    .filter(|(s, d)| *d < s.half && s.paved)
                    .map(|(s, _)| s)
                    .collect();
                if paved.is_empty() {
                    continue;
                }
                // The way the paved street runs here, in town coordinates.
                let main_along = paved
                    .first()
                    .map(|s| self.town.local(s.b) - self.town.local(s.a))
                    .unwrap_or(Vec2::X)
                    .normalize_or(Vec2::X);
                let side = main_along.perp();
                let edge = paved.first().map_or(6.0, |s| s.half + s.walk) + 1.5;
                // Side streets come in from both sides across the paved one.
                for s in [-1.0f32, 1.0] {
                    let corner = at + side * s * edge + main_along * s * 6.5;
                    let facing = self.dir(side.x * s, side.y * s);
                    let ground = self.ground(self.town.world(corner));
                    self.town.props.push(Prop::Sign {
                        at: ground,
                        facing,
                        kind: Sign::Stop,
                    });
                }
                let corner = at - side * edge - main_along * 6.5;
                let ground = self.ground(self.town.world(corner));
                self.town.props.push(Prop::Sign {
                    at: ground,
                    facing: self.dir(main_along.x, main_along.y),
                    kind: Sign::Street,
                });
            }
        }
        for s in [-1.0f32, 1.0] {
            let at = Vec2::new(s * (HALF.x - 30.0), -s * 10.0);
            let ground = self.ground(self.town.world(at));
            self.town.props.push(Prop::Sign {
                at: ground,
                facing: self.dir(s, 0.0),
                kind: Sign::Speed,
            });
        }
    }

    /// A dirt street closed for works: barriers across it and barrels by them.
    fn road_works(&mut self) {
        let (u, v) = (-520.0f32, 220.0f32);
        for k in -2..=2 {
            let at = self.ground(self.town.world(Vec2::new(u, v + k as f32 * 2.0)));
            self.town.props.push(Prop::Barrier {
                at,
                facing: self.dir(1.0, 0.0),
            });
        }
        for k in 0..3 {
            let at = self.ground(
                self.town
                    .world(Vec2::new(u - 3.0 - k as f32 * 1.1, v + 5.5)),
            );
            self.town.props.push(Prop::Barrel { at });
        }
        let at = self.ground(self.town.world(Vec2::new(u - 4.0, v - 5.5)));
        self.town.props.push(Prop::Barrel { at });
    }

    /// A windbreak of tamarisk along the town's north edge, palms down the
    /// main street and round the circle.
    fn windbreak(&mut self) {
        let mut u = -500.0;
        while u < 500.0 {
            let at = self.w(u, HALF.y - 2.0);
            let h = self.dice.range(8.0, 12.0);
            self.tree(at, Form::Evergreen, h);
            u += self.dice.range(6.0, 8.0);
        }
        for s in [-1.0f32, 1.0] {
            let mut u = RING + 20.0;
            while u < SHOPS_TO - 10.0 {
                for side in [-1.0f32, 1.0] {
                    let at = self.w(s * u, side * (7.5 + 3.0 - 0.9));
                    let h = self.dice.range(10.0, 16.0);
                    self.tree(at, Form::Palm, h);
                }
                u += 16.0;
            }
        }
        for k in 0..8 {
            let a = k as f32 / 8.0 * std::f32::consts::TAU;
            let at = self.w(a.cos() * 22.0, a.sin() * 22.0);
            let h = self.dice.range(12.0, 17.0);
            self.tree(at, Form::Palm, h);
        }
    }

    /// The timed run: in from the west along the main street, round the
    /// circle, south down the cross street, east along a dirt street, north
    /// past the school, west along the paved side street and out north.
    fn run(&mut self) {
        let gates = [
            (-620.0, 0.0),
            (-300.0, 0.0),
            (0.0, -RING),
            (0.0, -180.0),
            (225.0, -220.0),
            (300.0, -150.0),
            (300.0, 60.0),
            (150.0, 110.0),
            (-150.0, 110.0),
            (-150.0, 300.0),
            (-450.0, 330.0),
        ];
        self.town.run = gates.into_iter().map(|(u, v)| self.w(u, v)).collect();
    }
}
