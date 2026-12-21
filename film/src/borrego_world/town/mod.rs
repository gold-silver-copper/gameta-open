//! A small desert town, like Borrego Springs: a circle where the main street
//! meets the cross street, a grid of paved and dirt streets, lots with houses,
//! shops, a gas station, a motel, a church, a school, trailer parks and a
//! water tower, palms along the main street, and the street furniture a car
//! can knock down: fences, power poles with their wires, signs, mailboxes,
//! barrels, barriers and low block walls.
//!
//! The town is planned once from the baked world (`plan.rs`, on a site
//! `site.rs` finds) and is then part of the ground: inside it, and along the
//! dirt roads that lead out of it, [`World::height`] is the land graded smooth
//! (the baked surface without its finer relief), with sidewalks raised a curb
//! above the street; [`World::ground`] says asphalt, concrete or gravel; wild
//! plants make way and planted ones stand. So the physics and the drawing see
//! the same streets.
//!
//! Buildings and props are described here, not drawn or simulated: each
//! building is a few oriented solids ([`Block`]) that are both its collider
//! and the masses its drawing is built on.

mod plan;
mod site;

use crate::borrego_world::World;
use crate::borrego_world::ground::Shares;
use crate::borrego_world::plants::Plant;
use glam::{Vec2, Vec3};
use seed::num::smoothstep;

pub use plan::{Building, Fence, Prop, Sign, Use};

/// How high a sidewalk stands above the street, metres.
pub const CURB: f32 = 0.12;
/// How wide the rolled curb is that climbs it, metres. Wider than the finest
/// mesh the renderer draws near the eye (0.5 m), so a wheel meets what is drawn.
const CURB_RAMP: f32 = 1.0;
/// Over how far outside the town's rectangle the land returns to its own
/// relief, metres.
const TOWN_FADE: f32 = 60.0;
/// How far beside a road's edge the land is graded, and over how far it
/// returns to its own relief beyond that, metres.
const SHOULDER: f32 = 1.5;
const ROAD_FADE: f32 = 8.0;
/// The most street pieces a point can have filed near it; none comes close.
const MOST_NEAR: usize = 32;
/// Edge of the cells features are filed under, metres.
const BUCKET: f32 = 32.0;

/// A street or road: a straight stretch of carriageway from `a` to `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Street {
    pub a: Vec2,
    pub b: Vec2,
    /// Half the carriageway's width, metres.
    pub half: f32,
    /// Asphalt, or graded dirt and gravel.
    pub paved: bool,
    /// Width of the raised sidewalk each side, metres; zero for none.
    pub walk: f32,
}

impl Street {
    /// Distance from `p` to the street's centre line.
    pub fn distance(&self, p: Vec2) -> f32 {
        let ab = self.b - self.a;
        let t = ((p - self.a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        p.distance(self.a + ab * t)
    }

    /// How far from the centre line the street's influence reaches.
    fn reach(&self) -> f32 {
        self.half + self.walk + SHOULDER + ROAD_FADE
    }
}

/// What covers a paved or planted area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Covering {
    Asphalt,
    Concrete,
    Gravel,
    Lawn,
}

/// A rectangle of ground with its own cover: a parking lot, a gas station's
/// apron, a lawn, a trailer park's gravel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    pub centre: Vec2,
    /// Unit vector along the pad's first half extent.
    pub right: Vec2,
    pub half: Vec2,
    pub cover: Covering,
}

impl Pad {
    /// Signed distance from `p` to the pad's edge, negative inside.
    pub fn signed_distance(&self, p: Vec2) -> f32 {
        let d = p - self.centre;
        let local = Vec2::new(d.dot(self.right), d.dot(self.right.perp()));
        let q = local.abs() - self.half;
        q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
    }

    fn reach(&self) -> f32 {
        self.half.length() + 1.0
    }
}

/// A drum's sides, and its conical roof's height and radius at the top.
const DRUM_SIDES: u32 = 16;
pub const DRUM_ROOF: (f32, f32) = (1.6, 0.3);

/// The shape of a solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A box.
    Box,
    /// A gable roof: a prism whose ridge runs along the block's x at the top,
    /// falling to the full width at the bottom.
    Gable,
    /// A round tank standing upright, `half.x` its radius, under a conical
    /// roof `DRUM_ROOF` high: a water tower's. Collided with as drawn.
    Drum,
}

/// What a solid is made of, which says how it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    /// Painted stucco, in one of the town's colours (an index the renderer
    /// maps to a palette).
    Stucco(u8),
    /// Mud brick, plastered the colour of the ground.
    Adobe,
    /// Weathered timber: porch posts, sheds, sign posts.
    Wood,
    /// Painted sheet metal: trailers, canopies, the water tower.
    Metal(u8),
    /// Bare concrete: slabs, islands, block walls.
    Concrete,
    /// A roof's covering: tar and gravel, or tiles on a gable.
    Roof(u8),
    /// A sign board, with a colour index.
    Board(u8),
}

/// One solid of a building: an oriented box (or prism) standing on the
/// ground, `centre` its middle, `half` its half extents along `right`, up and
/// `right.perp()`. Its collider is exactly this; its drawing starts from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub centre: Vec3,
    pub half: Vec3,
    /// Unit vector of the block's own x on the ground.
    pub right: Vec2,
    pub shape: Shape,
    pub finish: Finish,
}

impl Block {
    /// The points of the block's outline: what a convex collider is built around.
    pub fn corners(&self) -> Vec<Vec3> {
        let r = Vec3::new(self.right.x, 0.0, self.right.y) * self.half.x;
        let f = Vec3::new(-self.right.y, 0.0, self.right.x) * self.half.z;
        let u = Vec3::Y * self.half.y;
        let c = self.centre;
        match self.shape {
            Shape::Drum => (0..DRUM_SIDES)
                .flat_map(|k| {
                    let a = k as f32 / DRUM_SIDES as f32 * std::f32::consts::TAU;
                    let out = Vec3::new(a.cos(), 0.0, a.sin());
                    let (rise, top) = DRUM_ROOF;
                    [
                        c - u + out * self.half.x,
                        c + u + out * self.half.x,
                        c + u + Vec3::Y * rise + out * top,
                    ]
                })
                .collect(),
            Shape::Box => [-1.0f32, 1.0]
                .into_iter()
                .flat_map(|a| {
                    [-1.0f32, 1.0].into_iter().flat_map(move |b| {
                        [-1.0f32, 1.0]
                            .into_iter()
                            .map(move |k| c + r * a + u * b + f * k)
                    })
                })
                .collect(),
            Shape::Gable => vec![
                c - r - u - f,
                c - r - u + f,
                c + r - u - f,
                c + r - u + f,
                c - r + u,
                c + r + u,
            ],
        }
    }

    /// Whether the point `p` on the ground lies under the block, grown by
    /// `margin` metres each way.
    pub fn covers(&self, p: Vec2, margin: f32) -> bool {
        let d = p - Vec2::new(self.centre.x, self.centre.z);
        let local = Vec2::new(d.dot(self.right), d.dot(self.right.perp()));
        local.x.abs() <= self.half.x + margin && local.y.abs() <= self.half.z + margin
    }
}

/// Indices of features filed under the cells of a grid, so a query looks only
/// at those near it.
#[derive(Clone, Debug, Default)]
struct Buckets {
    origin: Vec2,
    columns: usize,
    rows: usize,
    /// Where each cell's items start in `items`, plus one end.
    starts: Vec<u32>,
    items: Vec<u32>,
}

impl Buckets {
    /// Files each `(centre, reach)` under every cell its square of `reach`
    /// touches, within the grid over `low..high`.
    fn new(low: Vec2, high: Vec2, features: &[(Vec2, f32)]) -> Self {
        let columns = (((high.x - low.x) / BUCKET).ceil().max(1.0) as usize).min(4096);
        let rows = (((high.y - low.y) / BUCKET).ceil().max(1.0) as usize).min(4096);
        let mut lists = vec![Vec::new(); columns * rows];
        for (i, &(centre, reach)) in features.iter().enumerate() {
            let a = ((centre - reach - low) / BUCKET).floor();
            let b = ((centre + reach - low) / BUCKET).floor();
            let (x0, z0) = (a.x.max(0.0) as usize, a.y.max(0.0) as usize);
            let (x1, z1) = (
                (b.x.max(0.0) as usize).min(columns - 1),
                (b.y.max(0.0) as usize).min(rows - 1),
            );
            for z in z0..=z1 {
                for x in x0..=x1 {
                    if let Some(list) = lists.get_mut(z * columns + x) {
                        list.push(i as u32);
                    }
                }
            }
        }
        let mut starts = Vec::with_capacity(lists.len() + 1);
        let mut items = Vec::new();
        for list in lists {
            starts.push(items.len() as u32);
            items.extend(list);
        }
        starts.push(items.len() as u32);
        Self {
            origin: low,
            columns,
            rows,
            starts,
            items,
        }
    }

    /// The items filed under the cell holding `p`: none outside the grid.
    fn at(&self, p: Vec2) -> &[u32] {
        let g = ((p - self.origin) / BUCKET).floor();
        if !(g.x >= 0.0 && g.y >= 0.0) {
            return &[];
        }
        let (x, z) = (g.x as usize, g.y as usize);
        if x >= self.columns || z >= self.rows {
            return &[];
        }
        let cell = z * self.columns + x;
        let (Some(&s), Some(&e)) = (self.starts.get(cell), self.starts.get(cell + 1)) else {
            return &[];
        };
        self.items.get(s as usize..e as usize).unwrap_or(&[])
    }
}

/// What the town makes of the ground at a point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Grade {
    /// How much of the land's own relief is graded away, 0 to 1.
    pub level: f32,
    /// How far the ground stands above the graded land: a sidewalk's curb.
    pub raise: f32,
}

/// What covers the ground at a point in town, each 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Paving {
    pub asphalt: f32,
    pub concrete: f32,
    pub gravel: f32,
    pub lawn: f32,
    /// How much of the wild ground (sand, gravel beds, rock) was scraped
    /// away: the town's and the roads' graded share.
    pub scraped: f32,
}

impl Paving {
    /// The wild ground's `shares` with the town laid over them: what was
    /// scraped away is plain earth, then the town's own covers on top.
    pub(crate) fn lay(&self, wild: Shares) -> Shares {
        let keep = 1.0 - self.scraped;
        Shares {
            rock: wild.rock * keep,
            scree: wild.scree * keep,
            sand: wild.sand * keep,
            heath: wild.heath * keep,
            pavement: wild.pavement * keep,
            wash: wild.wash * keep,
            playa: wild.playa * keep,
            drift: wild.drift * keep,
            grass: (wild.grass * keep).max(self.lawn),
            gravel: self.gravel,
            asphalt: self.asphalt,
            concrete: self.concrete,
            ..wild
        }
    }
}

/// The town. See the module's notes.
#[derive(Clone, Debug)]
pub struct Town {
    centre: Vec2,
    /// Unit vector along the main street.
    along: Vec2,
    /// Half the town's extent along the main street and across it.
    half: Vec2,
    streets: Vec<Street>,
    pads: Vec<Pad>,
    buildings: Vec<Building>,
    props: Vec<Prop>,
    /// Pairs of poles, as indices into `props`, a power line's wires span.
    spans: Vec<(usize, usize)>,
    trees: Vec<Plant>,
    /// The timed run through the town: gates in order, (x, z).
    run: Vec<Vec2>,
    /// Streets and pads by cell.
    street_cells: Buckets,
    pad_cells: Buckets,
    /// Buildings' solids by cell, as `(building, block)` packed `building << 4 | block`.
    block_cells: Buckets,
    /// Everything the town touches lies inside this box.
    low: Vec2,
    high: Vec2,
}

impl Town {
    /// The middle of the town's circle.
    pub fn centre(&self) -> Vec2 {
        self.centre
    }

    /// Unit vector along the main street.
    pub fn along(&self) -> Vec2 {
        self.along
    }

    /// Half the town's extent along its main street and across it, metres.
    pub fn half(&self) -> Vec2 {
        self.half
    }

    pub fn streets(&self) -> &[Street] {
        &self.streets
    }

    pub fn pads(&self) -> &[Pad] {
        &self.pads
    }

    pub fn buildings(&self) -> &[Building] {
        &self.buildings
    }

    pub fn props(&self) -> &[Prop] {
        &self.props
    }

    /// The wires of the power lines: each a pair of indices into
    /// [`Town::props`], both `Prop::Pole`s, in order along the line.
    pub fn spans(&self) -> &[(usize, usize)] {
        &self.spans
    }

    /// The gates of the timed run through the town, in order, (x, z).
    pub fn run(&self) -> &[Vec2] {
        &self.run
    }

    /// The point in the town's own frame: along the main street and across it.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.centre;
        Vec2::new(d.dot(self.along), d.dot(self.along.perp()))
    }

    /// The world point at `local` in the town's frame.
    pub fn world(&self, local: Vec2) -> Vec2 {
        self.centre + self.along * local.x + self.along.perp() * local.y
    }

    fn inside_box(&self, p: Vec2) -> bool {
        p.x >= self.low.x && p.y >= self.low.y && p.x <= self.high.x && p.y <= self.high.y
    }

    /// How much the town grades the land at `p`, from 1 inside its rectangle
    /// to 0 beyond the fade around it.
    fn town_level(&self, p: Vec2) -> f32 {
        let q = self.local(p).abs() - self.half;
        1.0 - smoothstep(0.0, TOWN_FADE, q.max(Vec2::ZERO).length())
    }

    /// The streets filed near `p`, with their distances.
    fn streets_near(&self, p: Vec2) -> impl Iterator<Item = (&Street, f32)> {
        self.street_cells
            .at(p)
            .iter()
            .filter_map(move |&i| self.streets.get(i as usize))
            .map(move |s| (s, s.distance(p)))
    }

    /// How the ground is graded at `p`, or `None` where the town and its
    /// roads leave the land alone.
    pub(crate) fn grade(&self, p: Vec2) -> Option<Grade> {
        if !self.inside_box(p) {
            return None;
        }
        let mut level = self.town_level(p);
        // A sidewalk stands a curb high, climbed by a rolled curb from the
        // street and from the yard, and cut away, smoothly, where another
        // street's carriageway crosses it or a pad lies level with the street.
        let mut walk: f32 = 0.0;
        let mut near = [(0.0f32, 0.0f32, Vec2::ZERO); MOST_NEAR];
        let mut n = 0;
        for (s, d) in self.streets_near(p) {
            let edge = s.half + s.walk + SHOULDER;
            level = level.max(1.0 - smoothstep(edge, edge + ROAD_FADE, d));
            let road = 1.0 - smoothstep(s.half, s.half + CURB_RAMP, d);
            let up = if s.walk > 0.0 {
                smoothstep(s.half, s.half + CURB_RAMP, d)
                    * (1.0 - smoothstep(s.half + s.walk, s.half + s.walk + CURB_RAMP, d))
            } else {
                0.0
            };
            if let Some(slot) = near.get_mut(n) {
                *slot = (up, road, (s.b - s.a).normalize_or_zero());
                n += 1;
            }
        }
        if level <= 0.0 {
            return None;
        }
        // Each sidewalk counts where no other carriageway lies; the next piece along the same
        // street is not another.
        for (i, &(up, _, along)) in near.iter().take(n).enumerate() {
            if up > 0.0 {
                let others: f32 = near
                    .iter()
                    .take(n)
                    .enumerate()
                    .filter(|(j, (_, _, other))| *j != i && along.perp_dot(*other).abs() > 0.01)
                    .map(|(_, &(_, road, _))| 1.0 - road)
                    .product();
                walk = walk.max(up * others);
            }
        }
        if walk > 0.0 {
            for &i in self.pad_cells.at(p) {
                if let Some(pad) = self.pads.get(i as usize) {
                    walk *= smoothstep(-CURB_RAMP, 0.0, pad.signed_distance(p));
                }
            }
        }
        Some(Grade {
            level,
            raise: CURB * walk,
        })
    }

    /// What covers the ground at `p`, or `None` where the town and its roads
    /// leave it wild.
    pub(crate) fn paving(&self, p: Vec2) -> Option<Paving> {
        if !self.inside_box(p) {
            return None;
        }
        let mut out = Paving {
            scraped: self.town_level(p),
            ..Paving::default()
        };
        // Edges blend over half a metre, about what the ground's colour is
        // sampled at near the eye.
        let edge = |d: f32, at: f32| 1.0 - smoothstep(at - 0.25, at + 0.25, d);
        for (s, d) in self.streets_near(p) {
            let road = edge(d, s.half);
            if s.paved {
                out.asphalt = out.asphalt.max(road);
            } else {
                out.gravel = out.gravel.max(road);
            }
            if s.walk > 0.0 {
                out.concrete = out.concrete.max(edge(d, s.half + s.walk) * (1.0 - road));
            }
            let reach = s.half + s.walk + SHOULDER;
            out.scraped = out
                .scraped
                .max(1.0 - smoothstep(reach, reach + ROAD_FADE, d));
        }
        for &i in self.pad_cells.at(p) {
            let Some(pad) = self.pads.get(i as usize) else {
                continue;
            };
            let share = 1.0 - smoothstep(-0.25, 0.25, pad.signed_distance(p));
            let slot = match pad.cover {
                Covering::Asphalt => &mut out.asphalt,
                Covering::Concrete => &mut out.concrete,
                Covering::Gravel => &mut out.gravel,
                Covering::Lawn => &mut out.lawn,
            };
            *slot = slot.max(share);
        }
        (out.scraped > 0.0).then_some(out)
    }

    /// Whether a wild plant may not stand at `p`: on a street or its
    /// shoulders, on a pad or beside a building.
    pub(crate) fn clears(&self, p: Vec2) -> bool {
        if !self.inside_box(p) {
            return false;
        }
        let on_street = self
            .streets_near(p)
            .any(|(s, d)| d < s.half + s.walk + SHOULDER + 2.0);
        let on_pad = self.pad_cells.at(p).iter().any(|&i| {
            self.pads
                .get(i as usize)
                .is_some_and(|pad| pad.signed_distance(p) < 2.0)
        });
        let by_building = self
            .block_cells
            .at(p)
            .iter()
            .any(|&k| self.block(k).is_some_and(|b| b.covers(p, 4.0)));
        on_street || on_pad || by_building
    }

    /// Whether a building's solid stands at `p` anywhere between the heights
    /// `low` and `high`.
    pub fn solid_at(&self, p: Vec2, low: f32, high: f32) -> bool {
        self.block_cells.at(p).iter().any(|&k| {
            self.block(k).is_some_and(|b| {
                b.covers(p, 0.3) && b.centre.y - b.half.y < high && b.centre.y + b.half.y > low
            })
        })
    }

    fn block(&self, packed: u32) -> Option<&Block> {
        self.buildings
            .get((packed >> 4) as usize)?
            .blocks
            .get((packed & 15) as usize)
    }

    /// The planted trees within `reach` of `p`.
    pub(crate) fn trees_near(&self, p: Vec2, reach: f32) -> impl Iterator<Item = Plant> + '_ {
        let near = p.x + reach >= self.low.x
            && p.y + reach >= self.low.y
            && p.x - reach <= self.high.x
            && p.y - reach <= self.high.y;
        self.trees
            .iter()
            .filter(move |t| near && Vec2::new(t.at.x, t.at.z).distance(p) <= reach)
            .copied()
    }

    /// Files the town's features by cell, once they are all placed.
    fn index(&mut self) {
        let mut low = self.centre - self.half.length() - TOWN_FADE;
        let mut high = self.centre + self.half.length() + TOWN_FADE;
        for s in &self.streets {
            low = low.min(s.a.min(s.b) - s.reach());
            high = high.max(s.a.max(s.b) + s.reach());
        }
        self.low = low;
        self.high = high;
        let streets: Vec<(Vec2, f32)> = self
            .streets
            .iter()
            .map(|s| ((s.a + s.b) * 0.5, s.a.distance(s.b) * 0.5 + s.reach()))
            .collect();
        let pads: Vec<(Vec2, f32)> = self.pads.iter().map(|p| (p.centre, p.reach())).collect();
        self.street_cells = Buckets::new(low, high, &streets);
        self.pad_cells = Buckets::new(low, high, &pads);
        // Blocks are filed one per entry, packed with their building, so the
        // filing must list them in the same packed order.
        let mut packed = Vec::new();
        let mut blocks = Vec::new();
        for (i, b) in self.buildings.iter().enumerate() {
            for (k, block) in b.blocks.iter().enumerate().take(16) {
                packed.push(((i as u32) << 4) | k as u32);
                let c = Vec2::new(block.centre.x, block.centre.z);
                blocks.push((c, Vec2::new(block.half.x, block.half.z).length() + 4.0));
            }
        }
        let filed = Buckets::new(low, high, &blocks);
        self.block_cells = Buckets {
            items: filed
                .items
                .iter()
                .map(|&i| packed.get(i as usize).copied().unwrap_or(0))
                .collect(),
            ..filed
        };
    }
}

impl World {
    /// Plans a town on the best site within a few kilometres of `near` (a
    /// spot the town should be reached from, such as where the player
    /// starts) and makes it part of the ground. Without a site flat and dry
    /// enough, the world stays as it was.
    pub fn with_town(mut self, near: Vec2) -> Self {
        self.town = None;
        self.town = site::find(&self, near).map(|s| plan::lay_out(&self, s));
        self
    }

    /// The town, if one was founded.
    pub fn town(&self) -> Option<&Town> {
        self.town.as_ref()
    }
}

#[cfg(test)]
mod tests;
