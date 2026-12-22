//! Where the plants stand. At most one stands in each 12 m cell, placed from
//! hashes of the cell and the baked cover there, so the same plant is found
//! from any query, by the renderer and the physics alike. Between them, on a
//! 3 m grid, the desert's low scrub: bursage and brittlebush, bunch grass,
//! young creosote and barrel cactus, as thick as the cover there allows.

use crate::borrego_world::climate::LAST_FORM;
use crate::borrego_world::surface::{cell_index, containing_cell, filtered};
use crate::borrego_world::{WORLD_SIZE, World};
use glam::{Quat, Vec2, Vec3};
use seed::num::smoothstep;
use seed::{Noise, Rng};
use std::f32::consts::TAU;

/// One plant at most stands in each cell this wide, metres.
const PLANT_CELL: f32 = 12.0;
/// How far a trunk reaches below the ground at its centre, so it stands in
/// the ground on a slope instead of on one point of it.
const ROOTED: f32 = 0.5;

/// What a plant is: five forest trees, four desert plants from `Palm` to
/// `Cholla`, and the shrubs that stand between trees, `Shrub` in the forest
/// and `Creosote` in the desert.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    /// Rounded evergreen.
    Evergreen,
    /// Tall beech dome.
    Beech,
    /// Flat-topped pine.
    Pine,
    /// Spruce and fir spire.
    Spruce,
    /// Cypress column.
    Cypress,
    /// Fan palm, at springs: a bare column under a head of fronds.
    Palm,
    /// Smoke tree, in the beds of washes: a haze of grey-blue twigs.
    SmokeTree,
    /// Palo verde, on the banks of washes: green bark under a sparse,
    /// yellow-green crown.
    PaloVerde,
    /// Ocotillo, on rocky slopes: a fan of thorny whips from one root.
    Ocotillo,
    /// Cholla, on fans and flats: a knot of spiny joints.
    Cholla,
    /// Shrub and krummholz.
    Shrub,
    /// Creosote bush, the desert's shrub.
    Creosote,
    /// Bursage and brittlebush: low, grey-green, rounded.
    Bursage,
    /// A tuft of bunch grass.
    Grass,
    /// Barrel cactus, on stony fans and slopes: one ribbed column.
    Barrel,
}

/// Shortest and tallest, crown radius over height, how far up the trunk is
/// solid over height (0.3 at the least) and trunk radius over height.
struct Shape {
    height: (f32, f32),
    spread: f32,
    base: f32,
    girth: f32,
}

impl Form {
    /// The forms in the order the bake numbers its tree forms.
    const TREES: [Self; LAST_FORM as usize + 1] = [
        Self::Evergreen,
        Self::Beech,
        Self::Pine,
        Self::Spruce,
        Self::Cypress,
        Self::Palm,
        Self::SmokeTree,
        Self::Ocotillo,
        Self::Cholla,
    ];

    fn shape(self) -> Shape {
        let (height, spread, base, girth) = match self {
            Self::Evergreen => ((7.0, 15.0), 0.40, 0.32, 0.022),
            Self::Beech => ((18.0, 32.0), 0.27, 0.38, 0.022),
            Self::Pine => ((14.0, 28.0), 0.19, 0.55, 0.022),
            Self::Spruce => ((16.0, 32.0), 0.17, 0.08, 0.022),
            Self::Cypress => ((10.0, 22.0), 0.09, 0.04, 0.022),
            Self::Palm => ((9.0, 17.0), 0.20, 0.72, 0.028),
            Self::SmokeTree => ((2.5, 6.0), 0.55, 0.12, 0.03),
            Self::PaloVerde => ((3.0, 7.5), 0.5, 0.25, 0.03),
            Self::Ocotillo => ((2.5, 6.0), 0.22, 0.0, 0.02),
            Self::Cholla => ((0.8, 2.0), 0.36, 0.55, 0.1),
            Self::Creosote => ((0.8, 2.4), 0.55, 0.0, 0.02),
            Self::Shrub => ((1.0, 3.5), 0.6, 0.0, 0.022),
            Self::Bursage => ((0.3, 0.9), 0.65, 0.0, 0.02),
            Self::Grass => ((0.25, 0.6), 0.6, 0.0, 0.02),
            Self::Barrel => ((0.4, 1.2), 0.3, 0.6, 0.25),
        };
        Shape {
            height,
            spread,
            base,
            girth,
        }
    }

    /// Desert plants stand far apart and full grown wherever they grow.
    fn is_desert(self) -> bool {
        matches!(
            self,
            Self::Palm
                | Self::SmokeTree
                | Self::PaloVerde
                | Self::Ocotillo
                | Self::Cholla
                | Self::Creosote
                | Self::Bursage
                | Self::Grass
                | Self::Barrel
        )
    }

    /// Plants that keep their full size where trees are few: the desert's,
    /// and shrubs, which are never trees.
    fn full_grown(self) -> bool {
        self.is_desert() || self == Self::Shrub
    }

    /// Bushes: a body of twigs that gives way, not a trunk or a cactus's body.
    pub fn is_bush(self) -> bool {
        matches!(
            self,
            Self::Shrub | Self::Creosote | Self::Bursage | Self::Grass
        )
    }

    /// A plant's crown radius over its height.
    pub fn crown_share(self) -> f32 {
        self.shape().spread
    }

    /// A trunk's radius over the plant's height.
    pub fn girth(self) -> f32 {
        self.shape().girth
    }

    /// How far up the trunk is solid, over the plant's height: where a drawn trunk may fork.
    pub fn trunk_share(self) -> f32 {
        self.shape().base.max(0.3)
    }

    /// The solid trunk of a plant of this form, `tall`, standing at `at`:
    /// none for a bush.
    fn collider(self, at: Vec3, tall: f32) -> Option<Collider> {
        let shape = self.shape();
        (!self.is_bush()).then(|| Collider {
            a: at - Vec3::Y * ROOTED,
            b: at + Vec3::Y * tall * self.trunk_share(),
            radius: tall * shape.girth,
        })
    }
}

/// What a plant's wood occupies, for collision: the segment from `a` to `b`,
/// `radius` thick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Collider {
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
}

/// One plant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    /// Where its stem meets the ground.
    pub at: Vec3,
    pub form: Form,
    /// From the ground to its top, metres.
    pub height: f32,
    /// The widest its crown reaches from the stem, metres.
    pub crown: f32,
    /// A number from 0 to 1 the plant keeps, for drawing it its own way.
    pub variety: f32,
    /// Its solid trunk; a bush has none and gives way.
    pub collider: Option<Collider>,
}

/// What names a plant, the same from any query: whether it is one of the low scrub, and where
/// it stands, in centimetres.
pub type PlantKey = (bool, i32, i32);

/// One stem of a plant (a branch of a bush, a clump of grass, an ocotillo's cane, a cholla's
/// joint, a tree's limb above its trunk) as a straight line from `root` to `tip`, its wood (or
/// a cactus joint's flesh) `radius` thick round the line. The twigs and leaves it carries give
/// way and are not felt: a bush pressed flat is a mat that squashes, not a log. The stems are what bends and
/// breaks when a plant is trampled, and what the renderer draws a trampled plant from, so the
/// physics and the drawing agree. For a plant standing one metre tall, unturned, its stem
/// meeting the ground at the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stem {
    pub root: Vec3,
    pub tip: Vec3,
    pub radius: f32,
    /// The stem it grows from, joined at this stem's root; none for one rooted in the ground
    /// or on the plant's trunk.
    pub parent: Option<usize>,
    /// How the stem's own frame is turned: its Y along the line from root to tip. The physics
    /// builds the stem in this frame and the renderer draws the stem's mesh in it.
    pub turn: Quat,
}

/// What each form's stems are laid out with: the same in every world and
/// every run, since the physics and the renderer share them.
const STEMS: u64 = 0x57e3;
/// What each cell's draws are hashed with, beside the world's seed.
const TREES: u64 = 77;
const SCRUBS: u64 = 131;
/// What the woods' stands and gaps, and the stands' ages, are made with.
const STANDS: u64 = 91;
const AGES: u64 = 92;

/// A unit vector `tilt` radians from straight up, turned `turn` round it.
pub fn leaning(tilt: f32, turn: f32) -> Vec3 {
    Vec3::new(tilt.sin() * turn.cos(), tilt.cos(), tilt.sin() * turn.sin())
}

impl Form {
    /// The stems of a plant of this form one metre tall: none for a plant that is one solid
    /// (a barrel cactus, a palm, a forest tree), whose collider is all there is of it.
    pub fn stems(self) -> Vec<Stem> {
        self.lines()
            .into_iter()
            .map(|s| Stem {
                turn: Quat::from_rotation_arc(Vec3::Y, (s.tip - s.root).normalize_or(Vec3::Y)),
                ..s
            })
            .collect()
    }

    /// The stems' lines, before their frames.
    fn lines(self) -> Vec<Stem> {
        let mut rng = Rng::stream(0, STEMS, self as u64);
        let ground = |tip: Vec3, radius: f32| Stem {
            root: Vec3::ZERO,
            tip,
            radius,
            parent: None,
            turn: Quat::IDENTITY,
        };
        match self {
            // Thin grey stems rising in a loose vase from one root.
            Self::Creosote => (0..7)
                .map(|k| {
                    let turn = k as f32 / 7.0 * TAU + rng.range(0.0, 0.5);
                    let tip = leaning(rng.range(0.2, 0.7), turn) * rng.range(0.75, 1.0);
                    ground(tip, 0.006)
                })
                .collect(),
            // A low dome in four quarters, each a tight mass of twigs on a short stem.
            Self::Bursage => (0..4)
                .map(|k| {
                    let turn = (k as f32 + rng.range(0.0, 0.3)) / 4.0 * TAU;
                    ground(leaning(rng.range(0.55, 0.75), turn) * 0.62, 0.007)
                })
                .collect(),
            // Three clumps of blades arching out from one crown.
            Self::Grass => (0..3)
                .map(|k| {
                    let turn = (k as f32 + rng.range(0.0, 0.4)) / 3.0 * TAU;
                    ground(leaning(rng.range(0.25, 0.45), turn) * 0.9, 0.005)
                })
                .collect(),
            // Round masses of leaves on short stems.
            Self::Shrub => (0..5)
                .map(|k| {
                    let tip = leaning(0.9, k as f32 * 1.25) * 0.3 + Vec3::Y * 0.45;
                    ground(tip, 0.008)
                })
                .collect(),
            // Long thorny canes fanning out from one root.
            Self::Ocotillo => (0..8)
                .map(|k| {
                    let turn = k as f32 / 8.0 * TAU + rng.range(0.0, 0.4);
                    let tip = leaning(rng.range(0.06, 0.36), turn) * rng.range(0.8, 1.0);
                    ground(tip, 0.004)
                })
                .collect(),
            // Arms of two spiny joints each off the trunk, and one standing on top of it.
            Self::Cholla => {
                let mut stems = vec![Stem {
                    root: Vec3::Y * 0.42,
                    tip: Vec3::Y * 0.75,
                    radius: 0.08,
                    parent: None,
                    turn: Quat::IDENTITY,
                }];
                for k in 0..5 {
                    let turn = k as f32 / 5.0 * TAU + rng.range(0.0, 0.8);
                    let mut at = Vec3::Y * rng.range(0.3, 0.5);
                    for link in 0..2 {
                        let dir = leaning(rng.range(0.4, 1.0) - 0.2 * link as f32, turn);
                        let next = at + dir * rng.range(0.15, 0.2);
                        let parent = (link > 0).then(|| stems.len() - 1);
                        stems.push(Stem {
                            root: at,
                            tip: next,
                            radius: 0.065,
                            parent,
                            turn: Quat::IDENTITY,
                        });
                        at = next;
                    }
                }
                stems
            }
            // A short trunk splitting into thin limbs under a haze of twigs.
            Self::SmokeTree => {
                let fork = Vec3::Y * 0.15;
                (0..5)
                    .map(|k| {
                        let turn = k as f32 / 5.0 * TAU + rng.range(0.0, 0.6);
                        let tip = fork + leaning(rng.range(0.4, 1.0), turn) * rng.range(0.5, 0.7);
                        Stem {
                            root: fork,
                            tip,
                            radius: 0.01,
                            parent: None,
                            turn: Quat::IDENTITY,
                        }
                    })
                    .collect()
            }
            // Green limbs forking where the solid trunk ends, spreading wide.
            Self::PaloVerde => {
                let fork = Vec3::Y * self.trunk_share();
                (0..4)
                    .map(|k| {
                        let turn = k as f32 / 4.0 * TAU + rng.range(0.0, 0.8);
                        let tip = fork + leaning(rng.range(0.6, 0.95), turn) * rng.range(0.55, 0.7);
                        Stem {
                            root: fork,
                            tip,
                            radius: 0.012,
                            parent: None,
                            turn: Quat::IDENTITY,
                        }
                    })
                    .collect()
            }
            Self::Evergreen
            | Self::Beech
            | Self::Pine
            | Self::Spruce
            | Self::Cypress
            | Self::Palm
            | Self::Barrel => Vec::new(),
        }
    }
}

impl Plant {
    pub fn key(&self, scrub: bool) -> PlantKey {
        (
            scrub,
            (self.at.x * 100.0).round() as i32,
            (self.at.z * 100.0).round() as i32,
        )
    }

    /// How the plant is turned about the upright, by its own number.
    pub fn turn(&self) -> Quat {
        Quat::from_rotation_y((self.variety * 97.0).fract() * TAU)
    }

    /// Its stems as they stand, in the world.
    pub fn stems(&self) -> Vec<Stem> {
        let turn = self.turn();
        let place = |p: Vec3| self.at + turn * (p * self.height);
        self.form
            .stems()
            .into_iter()
            .map(|s| Stem {
                root: place(s.root),
                tip: place(s.tip),
                radius: s.radius * self.height,
                parent: s.parent,
                turn: turn * s.turn,
            })
            .collect()
    }
}

impl World {
    /// Every plant standing within `reach` metres (across the ground) of `p`.
    pub fn plants_near(&self, p: Vec2, reach: f32) -> impl Iterator<Item = Plant> + '_ {
        let low = ((p - reach) / PLANT_CELL).floor();
        let high = ((p + reach) / PLANT_CELL).floor();
        let half = WORLD_SIZE * 0.5 / PLANT_CELL;
        let (low, high) = if p.is_finite() && reach.is_finite() {
            (low.max(Vec2::splat(-half)), high.min(Vec2::splat(half)))
        } else {
            // Nothing is near a place that is not a number.
            (Vec2::ONE, Vec2::ZERO)
        };
        let (x0, z0, x1, z1) = (low.x as i32, low.y as i32, high.x as i32, high.y as i32);
        (z0..=z1)
            .flat_map(move |z| (x0..=x1).map(move |x| (x, z)))
            .filter_map(|(x, z)| self.plant(x, z))
            .filter(move |plant| Vec2::new(plant.at.x, plant.at.z).distance(p) <= reach)
            .chain(self.town.iter().flat_map(move |t| t.trees_near(p, reach)))
    }

    /// The plant in one cell, if one stands there.
    fn plant(&self, x: i32, z: i32) -> Option<Plant> {
        // The cell's own draws, each its own, in this order.
        let mut dice = Rng::new(seed::cell(u64::from(self.seed), TREES, x, z));
        let jitter = Vec2::new(dice.unit(), dice.unit());
        let base = (Vec2::new(x as f32, z as f32) + jitter) * PLANT_CELL;
        let cover = filtered(&self.cover.plants, base);
        // Stands and gaps: a wood is never evenly spaced, and light gets in.
        let density = (cover.x + cover.y * 0.35)
            * (0.8 + 0.7 * Noise::value(0, STANDS).at(base.x / 36.0, base.y / 36.0));
        let pick = dice.unit();
        let river = self.river(base);
        if pick > density || (river.half > 0.0 && river.distance < river.half + 2.0) {
            return None;
        }
        if self.town.as_ref().is_some_and(|t| t.clears(base)) {
            return None;
        }
        let ground = self.height(base.x, base.y);
        if self.water(base.x, base.y).is_some_and(|w| w > ground) {
            return None;
        }
        let (r0, r1) = (dice.unit(), dice.unit());
        // The two tree forms of this cell, and the first one's share.
        let [cx, cz] = containing_cell(base);
        let at = cell_index(cx, cz) * 4;
        let pair = self.cover.site.get(at).copied().unwrap_or(0);
        let share = self.cover.site.get(at + 1).copied().unwrap_or(0) as f32 / 255.0;
        let id = if r1 > share { pair & 15 } else { pair >> 4 };
        let tree = match Form::TREES.get(usize::from(id)).copied()? {
            // Smoke trees keep to the beds of washes, where floods scour the
            // ground; palo verde to their banks and the fans beside them.
            Form::SmokeTree if self.desert(base).wash < 0.5 => Form::PaloVerde,
            tree => tree,
        };
        // Where trees are too few for this one, a shrub stands instead.
        let form = if pick <= cover.x {
            tree
        } else {
            let desert_site = Form::TREES
                .get(usize::from(pair >> 4))
                .is_some_and(|f| f.is_desert());
            if desert_site {
                Form::Creosote
            } else {
                Form::Shrub
            }
        };
        let shape = form.shape();
        // Each stand has its age, and in it many middling trees and a few
        // giants. Trees shrink where they are few: near the tree line and on
        // thin soil.
        let stand = 0.82 + 0.3 * Noise::value(0, AGES).at(base.x / 70.0, base.y / 70.0);
        let (short, tallest) = shape.height;
        let desert = if form.full_grown() { 0.6 } else { 0.0 };
        let tall = (short + (tallest - short) * r0 * r0)
            * stand
            * (0.55 + 0.45 * smoothstep(0.0, 0.5, cover.x + desert));
        Some(planted(form, Vec3::new(base.x, ground, base.y), tall, r1))
    }
}

/// A plant of `form`, `tall` metres high, standing at `at`, with its crown
/// and collider from its form's shape.
pub(crate) fn planted(form: Form, at: Vec3, tall: f32, variety: f32) -> Plant {
    Plant {
        at,
        form,
        height: tall,
        crown: tall * form.shape().spread,
        variety,
        collider: form.collider(at, tall),
    }
}

/// One scrub plant at most stands in each cell this wide, metres.
const SCRUB_CELL: f32 = 3.0;
/// The scrub forms, in the order `Scrub::odds` weighs them.
const SCRUB: [Form; 4] = [Form::Creosote, Form::Bursage, Form::Grass, Form::Barrel];

/// The shortest and tallest a scrub plant of `form` grows. Scrub creosote is
/// young: the old ones are the 12 m grid's.
fn scrub_heights(form: Form) -> (f32, f32) {
    let (short, tallest) = form.shape().height;
    if form == Form::Creosote {
        (short, short + 0.6)
    } else {
        (short, tallest)
    }
}

/// How likely a scrub cell holds a plant, and how likely each scrub form is.
struct Scrub {
    density: f32,
    odds: [f32; 4],
}

impl World {
    /// The desert's low scrub at `p`. Creosote holds the fans and flats,
    /// bursage and brittlebush the stony ground and slopes, grass the sand and
    /// the margins of washes, and barrel cactus a few rocky spots. Nothing
    /// grows on a dry lake or under water, little on the bed of a wash or on
    /// pavement, whose stones shed what rain falls.
    fn scrub(&self, p: Vec2) -> Scrub {
        let cover = filtered(&self.cover.plants, p);
        let desert = self.desert(p);
        let climate = filtered(&self.cover.site, p);
        let arid = crate::borrego_world::surface::parched(climate.z);
        let sand = smoothstep(0.2, 2.0, desert.sand);
        let open = (1.0 - desert.playa)
            * (1.0 - 0.8 * desert.pavement)
            * (1.0 - 0.75 * desert.wash)
            * (1.0 - 0.6 * sand);
        // Nothing grows under standing water.
        let dry = if self.water(p.x, p.y).is_some() {
            0.0
        } else {
            1.0
        };
        // Nor on a town's streets and pads or beside its buildings.
        let free = if self.town.as_ref().is_some_and(|t| t.clears(p)) {
            0.0
        } else {
            1.0
        };
        let density = free * dry * arid * open * (cover.y * 2.4 + cover.z).min(0.8);
        let soil = cover.w;
        Scrub {
            density,
            odds: [
                0.55 * (1.0 - 0.5 * sand),
                0.3 + 0.4 * (1.0 - smoothstep(0.2, 0.6, soil)),
                0.15 + 0.6 * sand + 0.5 * desert.wash + cover.z,
                0.04 * (1.0 - smoothstep(0.2, 0.6, soil)),
            ],
        }
    }

    /// The share of the ground the scrub's crowns cover at a point, on
    /// average: what the scrub looks like from too far to see each plant.
    pub fn canopy(&self, x: f32, z: f32) -> f32 {
        let s = self.scrub(Vec2::new(x, z));
        let total: f32 = s.odds.iter().sum();
        let area: f32 = SCRUB
            .iter()
            .zip(s.odds)
            .map(|(form, odds)| {
                // Heights run from short by the square of an even share, so
                // the mean crown area is this.
                let (short, tallest) = scrub_heights(*form);
                let rise = tallest - short;
                let spread = form.shape().spread;
                let square = short * short + 2.0 * short * rise / 3.0 + rise * rise / 5.0;
                odds * std::f32::consts::PI * spread * spread * square
            })
            .sum();
        (s.density * area / total.max(1e-6) / (SCRUB_CELL * SCRUB_CELL)).clamp(0.0, 1.0)
    }

    /// Every scrub plant within `reach` metres (across the ground) of `p`.
    pub fn scrub_near(&self, p: Vec2, reach: f32) -> impl Iterator<Item = Plant> + '_ {
        let (low, high) = if p.is_finite() && reach.is_finite() {
            let half = WORLD_SIZE * 0.5 / SCRUB_CELL;
            (
                ((p - reach) / SCRUB_CELL).floor().max(Vec2::splat(-half)),
                ((p + reach) / SCRUB_CELL).floor().min(Vec2::splat(half)),
            )
        } else {
            (Vec2::ONE, Vec2::ZERO)
        };
        let (x0, z0, x1, z1) = (low.x as i32, low.y as i32, high.x as i32, high.y as i32);
        (z0..=z1)
            .flat_map(move |z| (x0..=x1).map(move |x| (x, z)))
            .filter_map(|(x, z)| self.scrub_plant(x, z))
            .filter(move |plant| Vec2::new(plant.at.x, plant.at.z).distance(p) <= reach)
    }

    /// The scrub plant in one cell, if one grows there.
    fn scrub_plant(&self, x: i32, z: i32) -> Option<Plant> {
        // The cell's own draws, each its own, in this order.
        let mut dice = Rng::new(seed::cell(u64::from(self.seed), SCRUBS, x, z));
        let base =
            (Vec2::new(x as f32, z as f32) + Vec2::new(dice.unit(), dice.unit())) * SCRUB_CELL;
        let s = self.scrub(base);
        if dice.unit() > s.density {
            return None;
        }
        let ground = self.height(base.x, base.y);
        let form = dice
            .weighted(&s.odds)
            .and_then(|i| SCRUB.get(i).copied())
            .unwrap_or(Form::Grass);
        let r = dice.unit();
        let (short, tallest) = scrub_heights(form);
        let tall = short + (tallest - short) * r * r;
        let crown = tall * form.shape().spread;
        let at = Vec3::new(base.x, ground, base.y);
        Some(Plant {
            at,
            form,
            height: tall,
            crown,
            variety: dice.unit(),
            collider: form.collider(at, tall),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::borrego_world::surface::tests::rough_world;
    use glam::Vec2;

    /// The same plants are found from any query that reaches them, each once,
    /// and every one stands in the ground with its wood above it.
    #[test]
    fn a_plant_is_found_the_same_from_anywhere() {
        let world = rough_world();
        let centre = Vec2::new(-14_000.0, 9_000.0);
        let all: Vec<_> = world.plants_near(centre, 150.0).collect();
        assert!(all.len() > 50, "only {} plants", all.len());
        for plant in &all {
            let at = Vec2::new(plant.at.x, plant.at.z);
            let found: Vec<_> = world
                .plants_near(at + Vec2::new(5.0, -3.0), 20.0)
                .filter(|p| p == plant)
                .collect();
            assert_eq!(found.len(), 1, "{plant:?}");
            let ground = world.height(at.x, at.y);
            assert!(plant.height > 0.2 && plant.crown > 0.0);
            let Some(super::Collider { a, b, radius }) = plant.collider else {
                continue;
            };
            assert!(a.y < ground && radius > 0.0);
            let top = b.y;
            assert!(top > ground && top <= plant.at.y + plant.height + 1e-3);
        }
    }

    /// Every form's stems are whole lines within a plant one metre tall, and grow from the
    /// ground, the trunk or a stem laid out before them.
    #[test]
    fn stems_grow_within_their_plant() {
        use super::Form::*;
        for form in [
            Creosote, Bursage, Grass, Shrub, Ocotillo, Cholla, SmokeTree, PaloVerde, Barrel, Palm,
        ] {
            let stems = form.stems();
            assert_eq!(stems.is_empty(), matches!(form, Barrel | Palm), "{form:?}");
            for (i, s) in stems.iter().enumerate() {
                assert!(s.parent.is_none_or(|p| p < i), "{form:?} stem {i}");
                assert!(
                    (s.tip - s.root).length() > 0.05 && s.radius > 0.0,
                    "{form:?}"
                );
                for p in [s.root, s.tip] {
                    assert!(p.y >= 0.0 && p.y <= 1.05 && Vec2::new(p.x, p.z).length() < 1.0);
                }
            }
        }
    }

    /// The scrub's canopy share, which draws the desert too far away to see
    /// each plant, matches the crowns of the scrub plants placed there, and
    /// the same scrub is found from any query.
    #[test]
    fn the_canopy_matches_the_scrub_it_stands_for() {
        let world = rough_world();
        let mut checked = 0;
        for centre in [
            Vec2::new(-14_000.0, 9_000.0),
            Vec2::new(5_000.0, -3_000.0),
            Vec2::new(12_000.0, 4_000.0),
        ] {
            let reach = 150.0;
            let plants: Vec<_> = world.scrub_near(centre, reach).collect();
            for plant in plants.iter().take(20) {
                let at = Vec2::new(plant.at.x, plant.at.z);
                let again = world.scrub_near(at, 4.0).filter(|p| p == plant).count();
                assert_eq!(again, 1, "{plant:?}");
            }
            let crowns: f32 = plants
                .iter()
                .map(|p| std::f32::consts::PI * p.crown * p.crown)
                .sum::<f32>()
                / (std::f32::consts::PI * reach * reach);
            let mut mean = 0.0;
            let n = 40;
            for i in 0..n {
                for j in 0..n {
                    let off = (Vec2::new(i as f32, j as f32) / (n - 1) as f32 - 0.5) * 2.0 * reach;
                    if off.length() <= reach {
                        mean += world.canopy(centre.x + off.x, centre.y + off.y);
                    }
                }
            }
            let mean = mean / (std::f32::consts::PI * 0.25 * (n * n) as f32);
            if plants.len() > 100 {
                checked += 1;
                assert!(
                    (0.5..2.0).contains(&(crowns / mean)),
                    "crowns {crowns} against canopy {mean} at {centre}"
                );
            }
        }
        assert!(checked > 0, "no scrub anywhere checked");
    }

    /// How far two lists of numbers depend on each other: Pearson's chi-square
    /// of their ranks in an 8 by 8 table. Unrelated lists give about 49 (the
    /// table's degrees of freedom, give or take 10); one a function of the
    /// other, hundreds or more.
    fn dependence(a: &[f32], b: &[f32]) -> f32 {
        let ranks = |v: &[f32]| {
            let mut order: Vec<usize> = (0..v.len()).collect();
            order.sort_by(|&i, &j| v[i].total_cmp(&v[j]));
            let mut rank = vec![0; v.len()];
            for (r, &i) in order.iter().enumerate() {
                rank[i] = r * 8 / v.len();
            }
            rank
        };
        let (ra, rb) = (ranks(a), ranks(b));
        let mut table = [[0.0f32; 8]; 8];
        for (&i, &j) in ra.iter().zip(&rb) {
            table[i][j] += 1.0;
        }
        let expected = a.len() as f32 / 64.0;
        table
            .iter()
            .flatten()
            .map(|&n| (n - expected) * (n - expected) / expected)
            .sum()
    }

    /// Each plant's and rock's draws are its own: where in its cell it
    /// stands, how tall it grows and its variety (a rock's turn) are
    /// unrelated. Found in stack plan F2: they came from one hash times
    /// small numbers, so each was a function of the x offset in the cell.
    #[test]
    fn a_plants_draws_are_unrelated_to_each_other() {
        let world = rough_world();
        let centres = [
            Vec2::new(-14_000.0, 9_000.0),
            Vec2::new(5_000.0, -3_000.0),
            Vec2::new(12_000.0, 4_000.0),
            Vec2::new(-6_000.0, -11_000.0),
            Vec2::new(0.0, 14_000.0),
        ];
        let offset = |x: f32, cell: f32| (x / cell).rem_euclid(1.0);
        let check = |what: &str, cell: f32, plants: Vec<super::Plant>| {
            assert!(plants.len() > 1_500, "only {} {what}", plants.len());
            let x: Vec<f32> = plants.iter().map(|p| offset(p.at.x, cell)).collect();
            let variety: Vec<f32> = plants.iter().map(|p| p.variety).collect();
            // A height's share of the heights of its own form, so the forms'
            // sizes do not count.
            let height: Vec<f32> = plants
                .iter()
                .map(|p| {
                    let same = plants.iter().filter(|q| q.form == p.form);
                    let (n, below) = same.fold((0, 0), |(n, b), q| {
                        (n + 1, b + usize::from(q.height < p.height))
                    });
                    below as f32 / n as f32
                })
                .collect();
            for (pair, a, b) in [
                ("height and x offset", &height, &x),
                ("variety and x offset", &variety, &x),
                ("height and variety", &height, &variety),
            ] {
                let d = dependence(a, b);
                assert!(
                    d < 120.0,
                    "{what}: {pair} depend on each other: chi-square {d}"
                );
            }
        };
        let trees = centres.iter().flat_map(|&c| world.plants_near(c, 900.0));
        check("trees", 12.0, trees.collect());
        let scrub = centres.iter().flat_map(|&c| world.scrub_near(c, 400.0));
        check("scrub", 3.0, scrub.collect());
        let rocks: Vec<_> = centres
            .iter()
            .flat_map(|&c| world.rocks_near(c, 300.0, crate::borrego_world::Bed::Stones))
            .collect();
        assert!(rocks.len() > 1_500, "only {} rocks", rocks.len());
        let x: Vec<f32> = rocks.iter().map(|r| offset(r.at.x, 2.0)).collect();
        let turn: Vec<f32> = rocks.iter().map(|r| r.turn).collect();
        let d = dependence(&turn, &x);
        assert!(
            d < 120.0,
            "rocks: turn and x offset depend on each other: chi-square {d}"
        );
    }

    /// Another world seed scatters other plants and rocks. Found in stack
    /// plan F2: the scatter hashed each cell with a constant, so every seed
    /// grew the same plants in the same places.
    #[test]
    fn another_seed_scatters_other_plants() {
        let first = rough_world();
        let mut second = rough_world();
        second.seed = first.seed + 1;
        let centre = Vec2::new(5_000.0, -3_000.0);
        let places = |world: &crate::borrego_world::World| {
            let trees = world.plants_near(centre, 600.0);
            let scrub = world.scrub_near(centre, 100.0);
            let rocks = world.rocks_near(centre, 100.0, crate::borrego_world::Bed::Stones);
            let at: Vec<_> = trees
                .chain(scrub)
                .map(|p| p.at)
                .chain(rocks.map(|r| r.at))
                .collect();
            at
        };
        let (a, b) = (places(&first), places(&second));
        assert!(
            a.len() > 100 && b.len() > 100,
            "{} and {} placed",
            a.len(),
            b.len()
        );
        let shared = a.iter().filter(|p| b.contains(p)).count();
        assert!(
            shared * 20 < a.len(),
            "{shared} of {} plants and rocks stand in the same places for two seeds",
            a.len()
        );
    }
}
