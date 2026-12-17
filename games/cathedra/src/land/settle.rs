//! Where things stand: a town in a tile, villages and farms along the
//! roads, and the places that keep away from them (monasteries, castles,
//! mills, hermitages ...), each with its lane. `GENERATION.md` section 5
//! gives each rule with its reason and what the tests measure.

use super::hydro;
use super::roads::{self, Road, SPAN};
use super::{Land, TILE, Tile, tile_min, tile_of};
use crate::kinds::Kind;
use glam::Vec2;
use ::world::plane::Turned;
use seed::{Rng, mix};
use std::sync::Arc;

/// A town's middle is at least this far inside its tile, so two towns
/// are never nearer than twice this.
pub const INSET: f32 = 736.0;

/// What a site is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    City,
    Town,
    Village,
    Hamlet,
    Farm,
    Orchard,
    Vineyard,
    Monastery,
    Castle,
    Watermill,
    Windmill,
    Bridge,
    Ford,
    Shrine,
    Gallows,
    Hermitage,
    Quarry,
    /// A beacon tower on a headland by the sea.
    Lighthouse,
    /// What is left of an aqueduct, in low ground near a river.
    Aqueduct,
    /// A ring of standing stones on an open height.
    StoneCircle,
    /// A catacomb under its graveyard, out in the country.
    Catacomb,
    /// A place that failed: `Site::was` says what it was.
    Ruin,
}

impl Place {
    #[cfg(test)]
    pub const ALL: &[Place] = &[
        Place::City,
        Place::Town,
        Place::Village,
        Place::Hamlet,
        Place::Farm,
        Place::Orchard,
        Place::Vineyard,
        Place::Monastery,
        Place::Castle,
        Place::Watermill,
        Place::Windmill,
        Place::Bridge,
        Place::Ford,
        Place::Shrine,
        Place::Gallows,
        Place::Hermitage,
        Place::Quarry,
        Place::Lighthouse,
        Place::Aqueduct,
        Place::StoneCircle,
        Place::Catacomb,
        Place::Ruin,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Place::City => "city",
            Place::Town => "town",
            Place::Village => "village",
            Place::Hamlet => "hamlet",
            Place::Farm => "farm",
            Place::Orchard => "orchard",
            Place::Vineyard => "vineyard",
            Place::Monastery => "monastery",
            Place::Castle => "castle",
            Place::Watermill => "watermill",
            Place::Windmill => "windmill",
            Place::Bridge => "bridge",
            Place::Ford => "ford",
            Place::Shrine => "shrine",
            Place::Gallows => "gallows",
            Place::Hermitage => "hermitage",
            Place::Quarry => "quarry",
            Place::Lighthouse => "lighthouse",
            Place::Aqueduct => "aqueduct",
            Place::StoneCircle => "stone circle",
            Place::Catacomb => "catacomb",
            Place::Ruin => "ruin",
        }
    }

    /// People live together here.
    pub fn settled(self) -> bool {
        matches!(
            self,
            Place::City | Place::Town | Place::Village | Place::Hamlet
        )
    }

    /// A landmark of the country: placed after all else, on ground
    /// nothing else took.
    pub fn landmark(self) -> bool {
        matches!(
            self,
            Place::Lighthouse | Place::Aqueduct | Place::StoneCircle | Place::Catacomb
        )
    }
}

/// A building a site wants: a kind that exists, or one still to be made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Want {
    Has(Kind),
    New(&'static str),
}

/// A place where something stands. Its footprint is a circle (a
/// settlement, whose streets and lots a later slice lays out) or one lot.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub place: Place,
    /// The footprint's middle.
    pub at: Vec2,
    /// The level the ground is held to at the footprint's middle.
    pub level: f32,
    /// How that level rises across the footprint, metres a metre: a
    /// settlement lies along its hillside (at 0.07 at most); a lot is level.
    pub tilt: Vec2,
    /// A lot: half its width along the front and half its depth. A circle: its radius, twice.
    pub half: Vec2,
    /// From the middle towards the road it fronts (a unit).
    pub front: Vec2,
    pub round: bool,
    /// How far the ground inside may differ from `level` (inf: the ground is left as it lies).
    pub slack: f32,
    /// The steepest the ground returns to the land outside.
    pub skirt: f32,
    /// What a ruin was.
    pub was: Option<Place>,
    pub seed: u64,
}

impl Site {
    pub fn radius(&self) -> f32 {
        if self.round {
            self.half.x
        } else {
            self.half.length()
        }
    }

    /// The lot's frame in the world: a point `(u, v)` of the lot (`u`
    /// along the front, `v` back from it, as `kinds::Lot` has them) is at
    /// `origin + x * u + z * v`.
    pub fn frame(&self) -> (Vec2, Vec2, Vec2) {
        let z = -self.front;
        let x = Vec2::new(z.y, -z.x);
        (self.at - x * self.half.x - z * self.half.y, x, z)
    }

    /// A lot's footprint on the ground (a circle's, the square round it).
    pub fn shape(&self) -> Turned {
        let (_, x, _) = self.frame();
        Turned {
            centre: self.at,
            along: x,
            half: self.half,
        }
    }

    /// Metres from `p` to the footprint (0 inside).
    pub fn outside(&self, p: Vec2) -> f32 {
        if self.round {
            (p.distance(self.at) - self.half.x).max(0.0)
        } else {
            self.shape().edge(p).max(0.0)
        }
    }

    /// The level the ground is held to at `p`.
    pub fn level_at(&self, p: Vec2) -> f32 {
        self.level + self.tilt.dot(p - self.at)
    }

    /// The ground is held to its level here.
    pub fn padded(&self) -> bool {
        self.slack.is_finite()
    }

    /// The kind a site that is one lot builds (a ruin by what it was;
    /// a wayside shrine's lot is a cross's): None for a settlement, a
    /// field, or a ruin that leaves nothing standing.
    pub fn kind(&self) -> Option<Kind> {
        Some(match self.place {
            Place::Farm => Kind::Farmhouse,
            Place::Monastery => Kind::Monastery,
            Place::Castle if (self.half * 2.0).min_element() >= Kind::Castle.need().min.x => {
                Kind::Castle
            }
            Place::Castle => Kind::Keep,
            Place::Watermill => Kind::Watermill,
            Place::Windmill => Kind::Windmill,
            Place::Shrine => Kind::Cross,
            Place::Gallows => Kind::Gallows,
            Place::Hermitage => Kind::Hermitage,
            Place::Quarry => Kind::Quarry,
            Place::Bridge => Kind::Bridge,
            Place::Ford => Kind::SteppingStones,
            Place::Lighthouse => Kind::Lighthouse,
            Place::Aqueduct => Kind::Aqueduct,
            Place::StoneCircle => Kind::StoneCircle,
            Place::Catacomb => Kind::Catacomb,
            Place::Ruin if self.was == Some(Place::Monastery) => Kind::RuinedAbbey,
            Place::Ruin if self.was == Some(Place::Castle) => Kind::RuinedCastle,
            Place::Ruin if self.was == Some(Place::Hamlet) => Kind::BurntRow,
            _ => return None,
        })
    }

    /// The same with as much ground as its kind wants about the same
    /// middle (a windmill's sails want more than its site): the lot the
    /// country builds on. A crossing's lot is its road's business.
    fn grown(mut self) -> Site {
        if !self.round
            && !matches!(self.place, Place::Bridge | Place::Ford)
            && let Some(k) = self.kind()
        {
            self.half = self.half.max(k.need().min * 0.5);
        }
        self
    }

    /// What it wants built, and how many of each.
    pub fn wants(&self) -> &'static [(Want, u8)] {
        use Kind as K;
        use Want::{Has, New};
        match self.place {
            // A friary is a monastery inside the walls.
            Place::City => &[
                (Has(K::Cathedral), 1),
                (Has(K::Minster), 1),
                (Has(K::ParishChurch), 3),
                (Has(K::Monastery), 2),
                (Has(K::TownHall), 1),
                (Has(K::CouncilHouse), 1),
                (Has(K::Guildhall), 3),
                (Has(K::MarketHall), 1),
                (Has(K::Hospital), 1),
                (Has(K::School), 1),
                (Has(K::Castle), 1),
                (Has(K::Gatehouse), 4),
                (Has(K::Wall), 1),
                (Has(K::WallTower), 12),
                (Has(K::Inn), 4),
                (Has(K::Bathhouse), 1),
                (Has(K::Fountain), 1),
                (Has(K::Cemetery), 1),
                (Has(K::CharnelHouse), 1),
                (New("quay"), 1),
            ],
            Place::Town => &[
                (Has(K::ParishChurch), 2),
                (Has(K::Monastery), 1),
                (Has(K::CouncilHouse), 1),
                (Has(K::MarketHall), 1),
                (Has(K::Guildhall), 1),
                (Has(K::Hospital), 1),
                (Has(K::Gatehouse), 3),
                (Has(K::Wall), 1),
                (Has(K::WallTower), 6),
                (Has(K::Inn), 2),
                (Has(K::Well), 2),
                (Has(K::Cemetery), 1),
                (Has(K::Cross), 1),
            ],
            Place::Village => &[
                (Has(K::ParishChurch), 1),
                (Has(K::Tavern), 1),
                (Has(K::Smithy), 1),
                (Has(K::Well), 1),
                (Has(K::Cottage), 12),
                (Has(K::Barn), 3),
                (Has(K::Cemetery), 1),
            ],
            Place::Hamlet => &[
                (Has(K::Chapel), 1),
                (Has(K::Cottage), 5),
                (Has(K::Barn), 1),
                (Has(K::Well), 1),
            ],
            Place::Farm => &[
                (New("farmhouse"), 1),
                (Has(K::Barn), 1),
                (Has(K::Stable), 1),
                (Has(K::Well), 1),
            ],
            Place::Orchard => &[(New("orchard"), 1)],
            Place::Vineyard => &[(New("vineyard terrace"), 1)],
            Place::Monastery => &[
                (Has(K::Monastery), 1),
                (Has(K::Dormitory), 1),
                (Has(K::Granary), 1),
                (Has(K::Cemetery), 1),
            ],
            Place::Castle => &[(Has(K::Castle), 1)],
            Place::Watermill => &[(Has(K::Mill), 1)],
            Place::Windmill => &[(New("windmill"), 1)],
            Place::Bridge => &[(New("bridge"), 1)],
            Place::Ford => &[(New("stepping stones"), 1)],
            Place::Shrine => &[(Has(K::Cross), 1), (New("wayside shrine"), 1)],
            Place::Gallows => &[(New("gallows"), 1)],
            Place::Hermitage => &[(New("hermitage"), 1), (Has(K::Chapel), 1)],
            Place::Quarry => &[(New("quarry"), 1)],
            Place::Lighthouse => &[(Has(K::Lighthouse), 1)],
            Place::Aqueduct => &[(Has(K::Aqueduct), 1)],
            Place::StoneCircle => &[(Has(K::StoneCircle), 1)],
            Place::Catacomb => &[(Has(K::Catacomb), 1)],
            Place::Ruin => &[(New("ruin"), 1)],
        }
    }
}

fn site(land: &Land, place: Place, at: Vec2, level: f32, half: Vec2, front: Vec2) -> Site {
    // A settlement lies along the slope of the ground it covers.
    let tilt = if place.settled() {
        let r = half.x * 0.7;
        let rise = |d: Vec2| land.ground0(at + d * r).0 - land.ground0(at - d * r).0;
        (Vec2::new(rise(Vec2::X), rise(Vec2::Y)) / (2.0 * r)).clamp_length_max(0.07)
    } else {
        Vec2::ZERO
    };
    Site {
        place,
        at,
        level,
        tilt,
        half,
        front: front.try_normalize().unwrap_or(Vec2::NEG_Y),
        round: place.settled(),
        slack: match place {
            Place::City => 6.0,
            Place::Town => 4.0,
            Place::Village => 3.0,
            Place::Hamlet => 2.0,
            Place::Orchard | Place::Vineyard | Place::Quarry | Place::Bridge | Place::Ford => {
                f32::INFINITY
            }
            _ => 0.3,
        },
        skirt: 0.5,
        was: None,
        seed: seed::cell(land.seed, 0x517E, at.x.round() as i32, at.y.round() as i32),
    }
    .grown()
}

/// How near two footprints may come.
const GAP: f32 = 2.0;

/// Half the side of the ground a castle of wards stands on (an outer
/// bailey before an inner one: `compound.rs`).
pub const WARDS: f32 = 38.0;

/// From the middle of that ground to the outer face of the castle's
/// curtain, and of its gate: half the side of the square it is laid out on.
pub const CURTAIN: f32 = 36.0;

/// Where a way out from `centre` first leaves the circle of `r` round it:
/// the point at `r` from `centre` on the stretch of `pts` that crosses it
/// (the way's first point, where that is outside already). None where the
/// way ends inside.
pub(super) fn leaves(pts: &[Vec2], centre: Vec2, r: f32) -> Option<Vec2> {
    let n = pts.iter().position(|p| p.distance(centre) >= r)?;
    let b = *pts.get(n)?;
    let Some(&a) = n.checked_sub(1).and_then(|m| pts.get(m)) else {
        return Some(b);
    };
    // |a + t (b - a) - centre| = r, with a inside and b not.
    let (f, d) = (a - centre, b - a);
    let (dd, fd) = (d.length_squared(), f.dot(d));
    if dd <= 0.0 {
        return Some(b);
    }
    let root = (fd * fd - dd * (f.length_squared() - r * r))
        .max(0.0)
        .sqrt();
    Some(a + d * ((root - fd) / dd).clamp(0.0, 1.0))
}

/// Whether a site is a castle with ground enough for its wards.
pub fn warded(s: &Site) -> bool {
    s.place == Place::Castle && !s.round && s.half.min_element() >= WARDS
}

/// Holds `lane` to the level of the castle `s` it leaves, across the
/// castle's ground and 8 m beyond its gate, and from there lets it return
/// to its own levels at 0.1 (a lane's grade is steeper): the wards are one
/// level court, not a pad with its lane cut through it. False, and the
/// lane as it was, where that would lift or sink a crossing or the lane's
/// end on its road.
fn level_across(lane: &mut Road, s: &Site) -> bool {
    let flat = s.half.x + 8.0;
    let mut along = 0.0;
    let mut level = lane.level.clone();
    let last = level.len().saturating_sub(1);
    for (i, l) in level.iter_mut().enumerate() {
        if let (Some(a), Some(b)) = (
            i.checked_sub(1).and_then(|j| lane.pts.get(j)),
            lane.pts.get(i),
        ) {
            along += a.distance(*b);
        }
        let give = (along - flat).max(0.0) * 0.1;
        let to = l.clamp(s.level - give, s.level + give);
        if (to - *l).abs() < 1e-3 {
            continue;
        }
        let crossed = lane
            .crossings
            .iter()
            .any(|c| i + 1 >= c.from && i <= c.to + 1);
        if crossed || i == last {
            return false;
        }
        *l = to;
    }
    lane.level = level;
    true
}

/// A lot that stands on its own ground, kept dry and off the roads (not
/// a settlement's pad, a crossing on its road, or a field).
fn grounded(s: &Site) -> bool {
    !s.round
        && !matches!(
            s.place,
            Place::Bridge | Place::Ford | Place::Orchard | Place::Vineyard
        )
}

/// Whether a lot and 3 m round it are dry ground, off any crag (but its
/// own, when it was put on one).
fn dry(land: &Land, s: &Site, on_crag: bool) -> bool {
    let wet = |q: Vec2| {
        let (h, level, _) = land.ground0(q);
        level > h || (!on_crag && land.crag(q).is_some())
    };
    let (o, x, z) = s.frame();
    let size = s.half * 2.0 + 6.0;
    let n = (size / 3.0).ceil().max(Vec2::ONE);
    (0..=n.y as i32).all(|b| {
        (0..=n.x as i32).all(|a| {
            !wet(o - (x + z) * 3.0 + x * (size.x * a as f32 / n.x) + z * (size.y * b as f32 / n.y))
        })
    })
}

/// Whether two footprints overlap or come within [`GAP`] (a crossing
/// may lie in a settlement's pad: its road runs through).
fn meet(a: &Site, b: &Site) -> bool {
    if a.at.distance(b.at) > a.radius() + b.radius() + GAP {
        return false;
    }
    let crossing = |s: &Site| matches!(s.place, Place::Bridge | Place::Ford);
    match (a.round, b.round) {
        (true, true) => true,
        (true, false) => !crossing(b) && b.outside(a.at) < a.radius() + GAP,
        (false, true) => !crossing(a) && a.outside(b.at) < b.radius() + GAP,
        (false, false) => a.shape().meets(&b.shape(), GAP),
    }
}

/// Whether `b` is nearer `a` than a rule of section 5 lets it be: a
/// hermitage 800 m from any settlement, monastery or castle; a monastery
/// 400 m from any settlement or other monastery; a village or hamlet
/// 450 m from a town's edge.
fn too_near(a: &Site, b: &Site) -> bool {
    let was = |s: &Site| s.was.unwrap_or(s.place);
    let d = || b.outside(a.at);
    match was(a) {
        Place::Hermitage => {
            (was(b).settled() || matches!(was(b), Place::Monastery | Place::Castle)) && d() < 800.0
        }
        Place::Monastery => (was(b).settled() || was(b) == Place::Monastery) && d() < 400.0,
        Place::Village | Place::Hamlet => {
            matches!(b.place, Place::Town | Place::City) && d() < 450.0
        }
        _ => false,
    }
}

/// Whether two sites cannot both stand.
fn clash(a: &Site, b: &Site) -> bool {
    meet(a, b) || too_near(a, b) || too_near(b, a)
}

/// Whether a road or lane runs over the lot `s` (within its half and half a metre).
fn runs_over(road: &Road, s: &Site) -> bool {
    if !grounded(s) {
        return false;
    }
    let near = s.radius() + road.half + SPAN;
    road.pts
        .iter()
        .zip(road.pts.iter().skip(1))
        .filter(|(a, b)| a.distance(s.at) < near || b.distance(s.at) < near)
        .any(|(a, b)| {
            let n = (a.distance(*b).ceil() as usize).max(1);
            (0..=n).any(|m| s.outside(a.lerp(*b, m as f32 / n as f32)) < road.half + 0.5)
        })
}

/// One placing: a site with what came with it (its lane, the lane's
/// bridges and fords, a shrine where it leaves the road), and the
/// earlier placing whose lane its own lane joins, if it joins one.
#[derive(Clone)]
pub struct Group {
    pub sites: Vec<Site>,
    pub lane: Option<Arc<Road>>,
    pub joined: Option<usize>,
}

impl Group {
    /// Whether this and `o` cannot both stand: a site of one clashes
    /// with one of the other, or a lane runs over the other's lot.
    fn clashes(&self, o: &Group) -> bool {
        let over = |a: &Group, b: &Group| {
            a.lane
                .as_ref()
                .is_some_and(|l| b.sites.iter().any(|s| runs_over(l, s)))
        };
        self.sites
            .iter()
            .any(|a| o.sites.iter().any(|b| clash(a, b)))
            || over(self, o)
            || over(o, self)
    }

    /// Whether it is a landmark's placing.
    fn landmark(&self) -> bool {
        self.sites.iter().any(|s| s.place.landmark())
    }

    /// The box round it, for a first look: its sites and its lane.
    fn reach(&self) -> (Vec2, Vec2) {
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(f32::MIN);
        for s in &self.sites {
            lo = lo.min(s.at - s.radius());
            hi = hi.max(s.at + s.radius());
        }
        for p in self.lane.iter().flat_map(|l| l.pts.iter()) {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        (lo, hi)
    }

    /// Whether it could clash with `o` at all (a rule reaches 800 m at most).
    fn near(&self, o: &Group) -> bool {
        let ((a0, a1), (b0, b1)) = (self.reach(), o.reach());
        let far = 800.0 + GAP;
        a0.cmple(b1 + far).all() && b0.cmple(a1 + far).all()
    }

    fn one(s: Site) -> Group {
        Group {
            sites: vec![s],
            lane: None,
            joined: None,
        }
    }
}

/// The slope of the unbuilt ground at `p` (the way it rises, metres a
/// metre), or None when `p` or the ground 24 m round it is wet or a crag.
fn slope(land: &Land, p: Vec2) -> Option<Vec2> {
    let dry = |q: Vec2| {
        let (h, level, _) = land.ground0(q);
        (level <= h && h > 0.6 && land.crag(q).is_none()).then_some(h)
    };
    dry(p)?;
    let d = 24.0;
    Some(
        Vec2::new(
            dry(p + Vec2::X * d)? - dry(p - Vec2::X * d)?,
            dry(p + Vec2::Y * d)? - dry(p - Vec2::Y * d)?,
        ) / (2.0 * d),
    )
}

/// How far the unbuilt ground at `p` stands over the mean of eight
/// points on a ring of radius `r` round it.
pub fn prominence(land: &Land, p: Vec2, r: f32) -> f32 {
    let ring: f32 = (0..8)
        .map(|k| {
            land.ground0(p + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * r)
                .0
        })
        .sum();
    land.ground0(p).0 - ring / 8.0
}

/// Whether the sea is within 300 m of `p`.
pub fn by_sea(land: &Land, p: Vec2) -> bool {
    (0..16).any(|k| {
        let far = if k % 2 == 0 { 150.0 } else { 300.0 };
        let q = p + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_8) * far;
        let (h, level, wet) = land.ground0(q);
        level > h && wet.level < level
    })
}

/// How much sea is round `p`: of 24 points on three rings round it (at
/// 80, 160 and 240 m), how many are in the sea. A headland has the most.
pub fn sea_round(land: &Land, p: Vec2) -> usize {
    [80.0, 160.0, 240.0]
        .into_iter()
        .flat_map(|far| {
            (0..8).map(move |k| p + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * far)
        })
        .filter(|&q| {
            let (h, level, wet) = land.ground0(q);
            level > h && wet.level < level
        })
        .count()
}

/// The town of a tile: where a road would cross a river (best where
/// two rivers meet), else on a shore, else on a rise, else on any dry
/// gentle ground; none in a tile that is mostly water, and none in some
/// tiles with nothing to bring a town there.
pub fn town(land: &Land, tile: Tile) -> Option<Site> {
    let waters = land.waters(tile);
    let (lo, hi) = (
        tile_min(tile) + Vec2::splat(INSET),
        tile_min(tile) + Vec2::splat(TILE - INSET),
    );
    let h0 = seed::cell(land.seed, 0x7031, tile.0, tile.1);
    let roll = |n: u32| seed::unit(h0.rotate_left(n * 9));
    let inside = |p: Vec2| p.cmpge(lo).all() && p.cmple(hi).all();
    // Gentle dry ground, a street's length back from any water.
    let gentle = |p: Vec2| {
        slope(land, p).is_some_and(|s| s.length() <= 0.14) && land.ground0(p).2.edge >= 70.0
    };
    let mut best: Option<(f32, Vec2)> = None;
    // A town wants its whole ground fairly level, not only its market:
    // a place loses by how far the land 180 m round it rises or falls.
    let mut offer = |score: f32, p: Vec2| {
        let h = land.ground0(p).0;
        let uneven = (0..8)
            .map(|k| {
                let q = p + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * 180.0;
                (land.ground0(q).0 - h).abs()
            })
            .fold(0.0, f32::max);
        let score = score - 1.5 * (uneven - 8.0).max(0.0);
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, p));
        }
    };

    // At a river, a little back from its bank; by a lake likewise.
    for (spot, n) in waters.spots.iter().zip(0u32..) {
        if !spot.lake && spot.flow < 10.0 {
            continue;
        }
        let back = if spot.lake {
            240.0
        } else {
            0.8 + 0.45 * spot.flow + 95.0
        };
        let turn = seed::unit(h0.rotate_left(n)) * 8.0;
        for k in 0..8 {
            let p =
                spot.at + Vec2::from_angle((turn + k as f32) * std::f32::consts::FRAC_PI_4) * back;
            if inside(p) && gentle(p) && land.ground0(p).0 <= spot.level + 9.0 {
                let meeting = if spot.joins >= 2 { 20.0 } else { 0.0 };
                let score = if spot.lake {
                    70.0
                } else {
                    40.0 + 2.0 * spot.flow + meeting
                };
                offer(score + 5.0 * seed::unit(h0.rotate_left(n + 31)), p);
                break;
            }
        }
    }

    // On a shore, on a rise, or anywhere dry.
    let (mut dry, mut all) = (0, 0);
    for j in 0..10 {
        for i in 0..10 {
            let p = lo + (Vec2::new(i as f32, j as f32) + 0.5) * ((TILE - 2.0 * INSET) / 10.0);
            all += 1;
            if !gentle(p) {
                continue;
            }
            dry += 1;
            let jitter = 5.0 * seed::unit(seed::cell(land.seed, 0x7032, p.x as i32, p.y as i32));
            let h = land.ground0(p).0;
            if by_sea(land, p) && h < 12.0 {
                offer(72.0 + 2.0 * jitter, p);
            }
            let rise = prominence(land, p, 220.0);
            if rise >= 4.0 {
                offer(18.0 + rise.min(15.0) + jitter, p);
            }
            offer(8.0 + jitter, p);
        }
    }
    let (score, at) = best?;
    if dry * 10 < all * 3 || (score < 30.0 && roll(1) > 0.75) {
        return None;
    }
    let city = score >= 38.0 && roll(2) < 0.16;
    let (place, r) = if city {
        (Place::City, 300.0)
    } else {
        (Place::Town, 180.0)
    };
    Some(site(
        land,
        place,
        at,
        land.ground0(at).0,
        Vec2::splat(r),
        Vec2::NEG_Y,
    ))
}

/// A bridge or a ford for each place a road meets water.
fn crossing_sites(land: &Land, road: &Road) -> Vec<Site> {
    road.crossings
        .iter()
        .filter_map(|c| {
            let (a, b) = (*road.pts.get(c.from)?, *road.pts.get(c.to)?);
            let level = *road.level.get((c.from + c.to) / 2)?;
            let place = if c.bridge { Place::Bridge } else { Place::Ford };
            let half = Vec2::new(a.distance(b) * 0.5 + 1.0, road.half);
            let across = (b - a).try_normalize().unwrap_or(Vec2::X);
            Some(site(
                land,
                place,
                (a + b) * 0.5,
                level,
                half,
                Vec2::new(across.y, -across.x),
            ))
        })
        .collect()
}

/// What stands along the road between towns `a` and `b`: a village or
/// hamlet about every 0.7-1.1 km, farms (most near the villages) with
/// orchards behind some, a shrine at its summit, its bridges and fords.
pub fn along(land: &Land, road: &Road, a: &Site, b: &Site) -> Vec<Site> {
    let mut out = crossing_sites(land, road);
    let mut runs = vec![0.0f32];
    let mut total = 0.0;
    for d in road.spans() {
        total += d;
        runs.push(total);
    }
    let last = road.pts.len().saturating_sub(1);
    // The road `s` metres along: its point, level and direction, unless water is within 48 m.
    let at = |s: f32| -> Option<(Vec2, f32, Vec2)> {
        let i = runs
            .partition_point(|&r| r < s)
            .clamp(1, last.saturating_sub(1).max(1));
        if road
            .crossings
            .iter()
            .any(|c| i + 6 >= c.from && i <= c.to + 6)
        {
            return None;
        }
        let dir = (*road.pts.get(i + 1)? - *road.pts.get(i - 1)?).try_normalize()?;
        Some((*road.pts.get(i)?, *road.level.get(i)?, dir))
    };
    let key = road.key();
    let mut rng = Rng::new(seed::cell(land.seed, 0xA109, key[0] as i32, key[1] as i32));

    let mut villages: Vec<(f32, f32)> = Vec::new();
    let mut s = a.radius() + 450.0 + rng.range(0.0, 300.0);
    let last_village = total - b.radius() - 450.0;
    while s < last_village {
        let village = rng.chance(0.55);
        let found = [0.0, 64.0, 128.0].into_iter().find_map(|more| {
            if s + more >= last_village {
                return None;
            }
            let (p, level, dir) = at(s + more)?;
            let flat = slope(land, p)?.length() <= 0.2;
            flat.then_some((s + more, p, level, dir))
        });
        if let Some((s, p, level, dir)) = found {
            let (place, r) = if village {
                (Place::Village, 75.0)
            } else {
                (Place::Hamlet, 40.0)
            };
            out.push(site(land, place, p, level, Vec2::splat(r), dir));
            villages.push((s, r));
        }
        s += rng.range(700.0, 1100.0);
    }

    let mut s = a.radius() + 120.0;
    while s < total - b.radius() - 100.0 {
        let near = villages
            .iter()
            .map(|&(v, r)| (s - v).abs() - r)
            .fold(f32::INFINITY, f32::min);
        let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
        let (wanted, orchard) = (
            rng.chance(if near < 420.0 { 0.85 } else { 0.3 }),
            rng.chance(0.35),
        );
        if near > 50.0
            && wanted
            && let Some((p, level, dir)) = at(s)
        {
            let n = Vec2::new(-dir.y, dir.x) * side;
            let half = Vec2::new(16.0, 12.0);
            let c = p + n * (road.half + 4.0 + half.y);
            if slope(land, c).is_some_and(|g| g.length() <= 0.2)
                && (land.ground0(c).0 - level).abs() < 2.5
            {
                out.push(site(land, Place::Farm, c, level, half, -n));
                let behind = c + n * (half.y + 4.0 + 20.0);
                if orchard && slope(land, behind).is_some() {
                    out.push(site(
                        land,
                        Place::Orchard,
                        behind,
                        land.ground0(behind).0,
                        Vec2::new(22.0, 20.0),
                        -n,
                    ));
                }
            }
        }
        s += rng.range(140.0, 320.0);
    }

    // A cross where the road tops its highest ground, if that is a climb from both ends.
    let ends = road
        .level
        .first()
        .copied()
        .unwrap_or(0.0)
        .max(road.level.last().copied().unwrap_or(0.0));
    let summit = road
        .level
        .iter()
        .zip(&runs)
        .max_by(|x, y| x.0.total_cmp(y.0))
        .filter(|&(&l, _)| l >= ends + 6.0);
    if let Some((_, &s)) = summit
        && villages.iter().all(|&(v, r)| (s - v).abs() > r + 20.0)
        && let Some((p, level, dir)) = at(s)
    {
        let n = Vec2::new(-dir.y, dir.x);
        out.push(site(
            land,
            Place::Shrine,
            p + n * (road.half + 2.0 + 3.4),
            level,
            Vec2::splat(3.4),
            -n,
        ));
    }
    out
}

/// A tile's sites away from its town roads, and the lanes that reach them.
pub struct Local {
    pub sites: Vec<Site>,
    pub lanes: Vec<Arc<Road>>,
}

/// A place in a tile looked at for what might stand there.
#[derive(Clone, Copy)]
struct Spot {
    p: Vec2,
    slope: Vec2,
    /// Over a ring at 150 m, and at 300 m.
    rise: f32,
    rise_far: f32,
    /// To the nearest river or lake's edge.
    water: f32,
    /// To the nearest town road, town centre, and settlement's edge.
    road: f32,
    town: f32,
    settled: f32,
    roll: f32,
}

/// How many of the best spots a kind of site tries, each in turn, until one stands.
const TRIES: usize = 6;

/// A tile's sites away from its town roads and their lanes, placed in
/// the tile alone: clear of the towns round, the town roads near and the
/// sites on them, and of each other. The first pass: [`local`] keeps
/// what stays clear of the tiles round too.
pub fn placed(land: &Land, tile: Tile) -> Vec<Group> {
    let waters = land.waters(tile);
    let main = land.roads_about(tile, 1);
    let own = land.town(tile);
    let towns: Vec<Site> = (-1..=1)
        .flat_map(|dj| (-1..=1).map(move |di| (tile.0 + di, tile.1 + dj)))
        .filter_map(|t| land.town(t))
        .collect();
    let mut settled: Vec<Site> = towns.clone();
    // (The tile's own hamlets off the road are counted by `lonely` below.)
    settled.extend(
        main.iter()
            .flat_map(|r| r.sites.iter())
            .filter(|s| s.place.settled()),
    );
    // Everything that already has its ground: nothing new stands on it.
    let mut taken: Vec<(Vec2, f32)> = towns.iter().map(|s| (s.at, s.radius())).collect();
    taken.extend(
        main.iter()
            .flat_map(|r| r.sites.iter())
            .map(|s| (s.at, s.radius())),
    );

    let road_far = |p: Vec2| {
        main.iter()
            .flat_map(|r| r.pts.iter().step_by(2))
            .map(|q| q.distance_squared(p))
            .fold(f32::INFINITY, f32::min)
            .sqrt()
    };
    let min = tile_min(tile);
    let mut spots: Vec<Spot> = Vec::new();
    for j in 0..30 {
        for i in 0..30 {
            let p = min
                + Vec2::splat(100.0)
                + (Vec2::new(i as f32, j as f32) + 0.5) * ((TILE - 200.0) / 30.0);
            let Some(slope) = slope(land, p) else {
                continue;
            };
            spots.push(Spot {
                p,
                slope,
                rise: prominence(land, p, 150.0),
                rise_far: prominence(land, p, 300.0),
                water: land.ground0(p).2.edge,
                road: road_far(p),
                town: towns
                    .iter()
                    .map(|t| t.at.distance(p))
                    .fold(f32::INFINITY, f32::min),
                settled: settled
                    .iter()
                    .map(|t| t.outside(p))
                    .fold(f32::INFINITY, f32::min),
                roll: seed::unit(seed::cell(land.seed, 0x5B07, p.x as i32, p.y as i32)),
            });
        }
    }

    let h0 = seed::cell(land.seed, 0x10CA, tile.0, tile.1);
    let roll = |n: u32| seed::unit(h0.rotate_left(n * 7));
    // What stands already: the towns round, and the sites on the town roads near.
    let fixed: Vec<Group> = towns
        .iter()
        .chain(main.iter().flat_map(|r| r.sites.iter()))
        .map(|s| Group::one(*s))
        .collect();
    let mut groups: Vec<Group> = Vec::new();
    // The best few spots by `score` clear of everything standing, best first.
    let pick = |taken: &[(Vec2, f32)], r: f32, score: &dyn Fn(&Spot) -> Option<f32>| -> Vec<Spot> {
        let mut found: Vec<(f32, Spot)> = spots
            .iter()
            .filter(|s| taken.iter().all(|&(q, qr)| q.distance(s.p) > r + qr + 40.0))
            .filter_map(|s| Some((score(s)?, *s)))
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        found.into_iter().take(TRIES).map(|(_, s)| s).collect()
    };
    // Whether `g` can stand among what stands: no site of it clashes
    // with one standing, no lane runs over another's lot, no road over its lots.
    let clear = |groups: &[Group], g: &Group| {
        !g.sites.iter().any(|s| main.iter().any(|r| runs_over(r, s)))
            && !fixed
                .iter()
                .chain(groups)
                .any(|o| o.near(g) && o.clashes(g))
    };
    // Stands `s` there if a lane can reach it, its lot is dry ground off
    // any crag (but the crag a castle is put on) and it is clear of what
    // stands: the lane, a shrine where it leaves the road, its bridges and
    // fords. One site in twelve of the lonely kinds has failed and is a ruin.
    let stand = |groups: &mut Vec<Group>,
                 taken: &mut Vec<(Vec2, f32)>,
                 mut s: Site,
                 ramp: Option<&hydro::Crag>|
     -> bool {
        let from = ramp.map_or(s.at, |c| c.foot + c.towards * 8.0);
        // (Round the lots standing: the lane's lattice is 32 m.)
        let lots: Vec<Site> = fixed
            .iter()
            .chain(groups.iter())
            .flat_map(|g| g.sites.iter())
            .filter(|o| grounded(o))
            .copied()
            .collect();
        let avoid = |p: Vec2| lots.iter().any(|o| o.outside(p) < 24.0);
        let lanes: Vec<&Road> = main
            .iter()
            .map(|r| &**r)
            .chain(groups.iter().filter_map(|g| g.lane.as_deref()))
            .collect();
        let Some(mut lane) = roads::lane(land, from, lanes.iter().copied(), &avoid) else {
            return false;
        };
        if let Some(c) = ramp {
            // Up the crag's ramp to its top: a stair.
            let far = s.at.distance(from);
            let n = (far / SPAN).ceil().max(1.0) as usize;
            let mut pts = Vec::new();
            let mut level = Vec::new();
            for k in 0..n {
                let p = s.at.lerp(from, k as f32 / n as f32);
                let wet = waters.scan(p);
                let h = hydro::natural(land.seed, p, &wet);
                pts.push(p);
                level.push(if c.contains(p) {
                    c.lift(p, h)
                } else {
                    hydro::finish(hydro::banks(h, &wet), &wet).0
                });
            }
            lane.stairs = n;
            pts.append(&mut lane.pts);
            level.append(&mut lane.level);
            for x in &mut lane.crossings {
                x.from += n;
                x.to += n;
            }
            lane.pts = pts;
            lane.level = level;
        }
        s.level = lane.level.first().copied().unwrap_or(s.level);
        if let (Some(&a), Some(&b)) = (lane.pts.first(), lane.pts.get(1)) {
            s.front = (b - a).try_normalize().unwrap_or(s.front);
        }
        let lonely = matches!(
            s.place,
            Place::Monastery
                | Place::Castle
                | Place::Hamlet
                | Place::Hermitage
                | Place::Watermill
                | Place::Windmill
        );
        // The way to a house of prayer or a lord's, or to a hamlet, is
        // marked where it leaves the road; a mill's or a quarry's is not.
        let marked = matches!(
            s.place,
            Place::Monastery | Place::Castle | Place::Hamlet | Place::Hermitage
        );
        if lonely && seed::unit(s.seed.rotate_left(17)) < 1.0 / 12.0 {
            s.was = Some(s.place);
            s.place = Place::Ruin;
            // (What is left of a castle is its keep's, whatever ground it had.)
            if s.was == Some(Place::Castle) {
                s.half = s.half.min(Kind::RuinedCastle.need().max * 0.5);
            }
            s = s.grown();
        }
        if warded(&s) {
            // A castle of wards looks down its lane from its gate: its
            // front is where the lane crosses its curtain's line (there
            // the middle of its gate stands, whatever the lane does
            // beyond), and the lane runs level from there to its middle.
            let gate = leaves(&lane.pts, s.at, CURTAIN).or(lane.pts.last().copied());
            if let Some(dir) = gate.and_then(|p| (p - s.at).try_normalize()) {
                s.front = dir;
            }
            if ramp.is_some() || !level_across(&mut lane, &s) {
                return false;
            }
        }
        // Its lot (and a few metres round) dry, and off any crag but its own.
        if grounded(&s) && !dry(land, &s, ramp.is_some()) {
            return false;
        }
        let mut g = Group {
            sites: crossing_sites(land, &lane),
            lane: None,
            joined: None,
        };
        // A shrine where such a lane leaves the road, outside any
        // settlement (the place's own pad too: a way that leaves the road
        // in it is not marked).
        let n = lane.pts.len();
        if let (Some(&join), Some(&back), Some(&level)) = (
            lane.pts.last(),
            lane.pts.get(n.saturating_sub(3)),
            lane.level.last(),
        ) && marked
            && let Some(dir) = (join - back).try_normalize()
            && settled
                .iter()
                .chain(s.round.then_some(&s))
                .all(|t| t.outside(join) > 20.0)
            && groups
                .iter()
                .flat_map(|g| g.sites.iter())
                .all(|t| t.place != Place::Shrine || t.at.distance(join) > 20.0)
        {
            // Beside the lane on its left, or on its right where the left
            // has no room: on dry ground off any crag, and clear of what
            // came with it (the place it marks, the lane's crossings), as
            // of all else. A way whose mark cannot stand where it leaves
            // the road (it leaves over a bridge, or beside water) does not
            // leave it there: the place stands elsewhere.
            let left = Vec2::new(-dir.y, dir.x);
            let shrine = [left, -left]
                .into_iter()
                .map(|side| {
                    let at = join - dir * 13.0 + side * 6.9;
                    site(land, Place::Shrine, at, level, Vec2::splat(3.4), -side)
                })
                .find(|t| dry(land, t, false) && !g.sites.iter().chain([&s]).any(|o| meet(o, t)));
            let Some(shrine) = shrine else {
                return false;
            };
            g.sites.push(shrine);
        }
        // Which lane it joins, if it ends on one and not on a town road.
        if let Some(&end) = lane.pts.last() {
            let on = |r: &Road| r.pts.iter().any(|q| q.distance(end) < 0.5);
            if !main.iter().any(|r| on(r)) {
                g.joined = groups
                    .iter()
                    .position(|o| o.lane.as_deref().is_some_and(on));
            }
        }
        g.sites.push(s);
        g.lane = Some(Arc::new(lane));
        if !clear(groups, &g) {
            return false;
        }
        taken.push((s.at, s.radius()));
        groups.push(g);
        true
    };
    // Stands a place alone on the first of the spots `found` it can stand
    // on, `half` its lot's, its front to the north.
    let lone =
        |groups: &mut Vec<Group>, taken: &mut Vec<(Vec2, f32)>, found: Vec<Spot>, place, half| {
            for s in found {
                let l = site(land, place, s.p, land.ground0(s.p).0, half, Vec2::NEG_Y);
                if stand(groups, taken, l, None) {
                    break;
                }
            }
        };

    // A castle: of wards on a bold broad height where the tile has one
    // (but one tile's crag in three keeps its keep whatever heights there
    // are); else on a crag if the tile has one, else on its boldest height.
    if roll(1) < 0.55 {
        let crag = waters
            .crags
            .iter()
            .filter(|c| {
                tile_of(c.at) == tile && taken.iter().all(|&(q, r)| q.distance(c.at) > r + 120.0)
            })
            .max_by(|a, b| a.rise.total_cmp(&b.rise));
        let broad = if crag.is_none() || roll(8) >= 0.34 {
            pick(&taken, WARDS * std::f32::consts::SQRT_2, &|s| {
                (s.rise >= 9.0 && s.slope.length() <= 0.2 && s.settled > 170.0)
                    .then_some(s.rise + 4.0 * s.roll)
            })
        } else {
            Vec::new()
        };
        let stood = broad.into_iter().any(|s| {
            let mut c = site(
                land,
                Place::Castle,
                s.p,
                land.ground0(s.p).0,
                Vec2::splat(WARDS),
                Vec2::NEG_Y,
            );
            c.slack = 0.5;
            stand(&mut groups, &mut taken, c, None)
        });
        // (A castle of wards is laid out by `compound.rs`.)
        if let Some(c) = crag.filter(|_| !stood) {
            let top = c.top();
            let wet = waters.scan(top);
            let level = c.lift(top, hydro::natural(land.seed, top, &wet));
            let mut s = site(
                land,
                Place::Castle,
                top,
                level,
                Vec2::splat(c.room() * 0.7),
                c.towards,
            );
            (s.slack, s.skirt) = (1.0, 2.0);
            stand(&mut groups, &mut taken, s, Some(c));
        } else if !stood {
            for s in pick(&taken, 34.0, &|s| {
                (s.rise >= 9.0 && s.slope.length() <= 0.25 && s.settled > 150.0)
                    .then_some(s.rise + 4.0 * s.roll)
            }) {
                let mut c = site(
                    land,
                    Place::Castle,
                    s.p,
                    land.ground0(s.p).0,
                    Vec2::splat(24.0),
                    Vec2::NEG_Y,
                );
                c.slack = 1.5;
                if stand(&mut groups, &mut taken, c, None) {
                    break;
                }
            }
        }
    }

    // A monastery: a valley by water, away from towns and roads (its whole
    // lot, whichever way it turns to face its lane, on dry ground).
    let half = Kind::Monastery.need().min * 0.5 + Vec2::splat(2.0);
    if roll(2) < 0.6 {
        for s in pick(&taken, 45.0, &|s| {
            (s.town >= 1600.0
                && s.road >= 300.0
                && s.settled >= 400.0
                && s.water <= 150.0
                && s.water >= half.length() + 8.0
                && s.slope.length() <= 0.12)
                .then_some(-s.rise_far + 3.0 * s.roll)
        }) {
            let mut m = site(
                land,
                Place::Monastery,
                s.p,
                land.ground0(s.p).0,
                half,
                Vec2::NEG_Y,
            );
            m.slack = 0.6;
            if stand(&mut groups, &mut taken, m, None) {
                break;
            }
        }
    }

    // Hamlets by streams, off the road.
    for n in 0..2 {
        if roll(3 + n) >= 0.55 {
            continue;
        }
        let found = pick(&taken, 40.0, &|s| {
            (s.settled >= 600.0
                && s.road >= 200.0
                && s.water <= 120.0
                && s.water >= 12.0
                && s.slope.length() <= 0.14)
                .then_some(s.roll)
        });
        lone(
            &mut groups,
            &mut taken,
            found,
            Place::Hamlet,
            Vec2::splat(40.0),
        );
    }
    let lonely = |groups: &[Group], p: Vec2| {
        groups
            .iter()
            .flat_map(|g| g.sites.iter())
            .filter(|s| matches!(s.place, Place::Hamlet | Place::Monastery | Place::Castle))
            .map(|s| s.outside(p))
            .fold(f32::INFINITY, f32::min)
    };

    // A hermitage: far from everyone.
    let found = pick(&taken, 8.0, &|s| {
        (s.settled >= 800.0
            && s.road >= 350.0
            && lonely(&groups, s.p) >= 800.0
            && s.slope.length() <= 0.3)
            .then_some(s.slope.length() * 10.0 + s.roll)
    });
    if roll(5) < 0.4 {
        lone(
            &mut groups,
            &mut taken,
            found,
            Place::Hermitage,
            Vec2::new(4.5, 5.5),
        );
    }

    if let Some(t) = own {
        // A quarry in a hillside near the town.
        for s in pick(&taken, 25.0, &|s| {
            let far = s.p.distance(t.at);
            (s.slope.length() >= 0.18 && (350.0..=1500.0).contains(&far))
                .then_some(s.slope.length())
        }) {
            let q = site(
                land,
                Place::Quarry,
                s.p,
                land.ground0(s.p).0,
                Vec2::new(20.0, 15.0),
                -s.slope,
            );
            if stand(&mut groups, &mut taken, q, None) {
                break;
            }
        }
        // The gallows: on a rise by a road, outside the town.
        let found = pick(&taken, 5.0, &|s| {
            let far = s.p.distance(t.at) - t.radius();
            ((150.0..=450.0).contains(&far)
                && s.rise >= 1.5
                && s.road <= 120.0
                && s.slope.length() <= 0.2)
                .then_some(s.rise)
        });
        lone(
            &mut groups,
            &mut taken,
            found,
            Place::Gallows,
            Vec2::splat(3.0),
        );
    }

    // A windmill on a rise by some of the tile's settlements; a
    // watermill on a falling stream near them.
    let mut homes: Vec<Site> = settled
        .iter()
        .filter(|s| tile_of(s.at) == tile)
        .copied()
        .collect();
    homes.extend(
        groups
            .iter()
            .flat_map(|g| g.sites.iter())
            .filter(|s| matches!(s.place, Place::Hamlet | Place::Monastery)),
    );
    for home in &homes {
        let luck = seed::unit(home.seed.rotate_left(29));
        if luck < 0.6 {
            let found = pick(&taken, 7.0, &|s| {
                let far = home.outside(s.p);
                ((120.0..=600.0).contains(&far)
                    && s.rise >= 3.5
                    && s.road >= 30.0
                    && s.slope.length() <= 0.2)
                    .then_some(s.rise - far * 0.004)
            });
            lone(
                &mut groups,
                &mut taken,
                found,
                Place::Windmill,
                Vec2::splat(5.0),
            );
        }
        let stream = waters
            .reaches
            .iter()
            .filter(|r| !r.lake && (5.0..=14.0).contains(&r.flow) && r.fall() >= 0.008)
            .map(|r| (home.outside((r.a + r.b) * 0.5), r))
            .filter(|(far, r)| (30.0..=500.0).contains(far) && tile_of((r.a + r.b) * 0.5) == tile)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if home.place != Place::City
            && luck > 0.25
            && let Some((_, r)) = stream
            && let Some(along) = (r.b - r.a).try_normalize()
        {
            let mid = (r.a + r.b) * 0.5;
            let mut n = Vec2::new(-along.y, along.x);
            if n.dot(home.at - mid) < 0.0 {
                n = -n;
            }
            let half = Kind::Mill.need().min * 0.5 + Vec2::splat(1.0);
            let at = mid + n * ((r.ha + r.hb) * 0.5 + 3.0 + half.y);
            let clear = taken
                .iter()
                .all(|&(q, qr)| q.distance(at) > qr + half.length() + 10.0);
            if clear && slope(land, at).is_some_and(|g| g.length() <= 0.25) {
                let m = site(land, Place::Watermill, at, land.ground0(at).0, half, -n);
                stand(&mut groups, &mut taken, m, None);
            }
        }
    }

    // Vineyards: sunny slopes by a road or lane, near where people live.
    for _ in 0..2 {
        let by_lane = |p: Vec2| {
            groups
                .iter()
                .filter_map(|g| g.lane.as_deref())
                .flat_map(|r| r.pts.iter().step_by(2))
                .map(|q| q.distance(p))
                .fold(f32::INFINITY, f32::min)
        };
        let found = pick(&taken, 32.0, &|s| {
            let grade = s.slope.length();
            // The ground falls towards -slope: south is +z.
            let south = -s.slope.y / grade.max(1e-3);
            ((0.06..=0.3).contains(&grade)
                && south >= 0.6
                && (60.0..=600.0).contains(&s.settled.min(lonely(&groups, s.p)))
                && s.road.min(by_lane(s.p)) <= 110.0)
                .then_some(south - (grade - 0.15).abs() + 0.2 * s.roll)
        });
        for s in found {
            let v = Group::one(site(
                land,
                Place::Vineyard,
                s.p,
                land.ground0(s.p).0,
                Vec2::new(26.0, 18.0),
                s.slope,
            ));
            if clear(&groups, &v) {
                taken.extend(v.sites.iter().map(|v| (v.at, v.radius())));
                groups.push(v);
                break;
            }
        }
    }

    // The landmarks, after all else of the tile (they take no ground
    // from what stood before them), each at the end of a lane of its own.
    // A lighthouse: on the coast (which lies low and level: the hills
    // are pressed flat towards it), where the most sea is round it, away
    // from where people live.
    if roll(9) < 0.85 {
        let half = Kind::Lighthouse.need().min * 0.5 + Vec2::splat(1.0);
        let found = pick(&taken, half.length(), &|s| {
            (s.settled >= 150.0 && s.road >= 40.0 && s.rise >= 0.0 && s.slope.length() <= 0.25)
                .then(|| sea_round(land, s.p))
                .filter(|&sea| sea >= 4)
                .map(|sea| sea as f32 + s.rise.min(6.0) + s.roll)
        });
        lone(&mut groups, &mut taken, found, Place::Lighthouse, half);
    }
    // A stone circle: on an open height, far from the towns and the roads.
    if roll(10) < 0.5 {
        let half = Kind::StoneCircle.need().min * 0.5 + Vec2::splat(2.0);
        let found = pick(&taken, half.length(), &|s| {
            (s.rise >= 6.0
                && s.rise_far >= 6.0
                && s.settled >= 300.0
                && s.road >= 100.0
                && s.slope.length() <= 0.12)
                .then_some(s.rise + 3.0 * s.roll)
        });
        lone(&mut groups, &mut taken, found, Place::StoneCircle, half);
    }
    // An aqueduct's ruin: across low level ground near a river or a lake.
    if roll(11) < 0.45 {
        let need = Kind::Aqueduct.need();
        let half = Vec2::new(
            need.min.x + (need.max.x - need.min.x) * roll(12),
            (need.min.y + need.max.y) * 0.5,
        ) * 0.5;
        let found = pick(&taken, half.length(), &|s| {
            (s.settled >= 200.0
                && s.road >= 60.0
                && s.water <= 140.0
                && s.water >= half.length() + 8.0
                && s.rise_far <= 2.0
                && s.slope.length() <= 0.08)
                .then_some(-s.rise_far + 2.0 * s.roll)
        });
        lone(&mut groups, &mut taken, found, Place::Aqueduct, half);
    }
    // A catacomb: rare, out in the country, off the road but not far from one.
    if roll(13) < 0.3 {
        let half = Vec2::splat(11.0);
        let found = pick(&taken, half.length(), &|s| {
            (s.settled >= 250.0 && (80.0..=500.0).contains(&s.road) && s.slope.length() <= 0.15)
                .then_some(s.roll)
        });
        lone(&mut groups, &mut taken, found, Place::Catacomb, half);
    }
    groups
}

/// A tile's place in the order in which the tiles' own placings keep
/// their ground.
pub(super) type Rank = (u64, Tile);

/// The order in which the tiles' own placings keep their ground: the
/// first in it keeps it.
fn tile_rank(land: &Land, t: Tile) -> Rank {
    (seed::cell(land.seed, 0x4A4B, t.0, t.1), t)
}

/// The same for the roads' sites, by their road.
fn road_rank(land: &Land, r: &Road) -> (u64, [u32; 4]) {
    let k = r.key();
    (k.iter().fold(land.seed, |h, &x| mix(h, u64::from(x))), k)
}

/// Which of `pre`, the placings of the tile ranked `rank`, are kept. All
/// the placings of the tiles `round` (each tile's with its rank, this
/// tile's among them) stand in one order: those that are no landmark's
/// (by their tile, then as placed), then the landmarks' the same way. One
/// of `pre` is kept unless it is `barred` (by a road, a town or a road's
/// site), or its lane ends on a placing not kept, or it clashes with a
/// placing before it in that order, kept or not.
pub(super) fn keeps(
    pre: &[Group],
    rank: Rank,
    round: &[(Rank, Arc<Vec<Group>>)],
    barred: impl Fn(&Group) -> bool,
) -> Vec<bool> {
    let placings: Vec<(_, &Group)> = round
        .iter()
        .flat_map(|(q, p)| {
            p.iter()
                .enumerate()
                .map(move |(j, o)| ((o.landmark(), *q, j), o))
        })
        .collect();
    let mut kept: Vec<bool> = Vec::with_capacity(pre.len());
    for (k, g) in pre.iter().enumerate() {
        let at = (g.landmark(), rank, k);
        let mut before = placings.iter().filter(|(o, _)| *o < at).map(|(_, o)| *o);
        let keep = g
            .joined
            .is_none_or(|j| kept.get(j).copied().unwrap_or(false))
            && !barred(g)
            && !before.any(|o| o.near(g) && o.clashes(g));
        kept.push(keep);
    }
    kept
}

/// A tile's sites (but its town) and the lanes that reach them, the same
/// whichever tile asks. Everything that might stand in the tiles round is
/// put in one fixed order: the towns, then the sites along the roads (by
/// their road, then along it), then the tiles' own placings ([`placed`])
/// that are no landmark's (by their tile, then in their own order), then
/// the landmarks' the same way: a landmark, or its lane, takes no ground
/// from anything else, in its own tile or across a tile's edge. A site or
/// placing of this tile is kept unless it clashes with one before it in
/// that order, kept or not (so no two kept ever clash, whichever tile
/// keeps them), or a road runs over its lot, or its lane ends on a
/// placing not kept.
pub fn local(land: &Land, tile: Tile) -> Local {
    let ring = (-1..=1).flat_map(move |dj| (-1..=1).map(move |di| (tile.0 + di, tile.1 + dj)));
    let towns: Vec<Group> = ring
        .clone()
        .filter_map(|t| land.town(t))
        .map(Group::one)
        .collect();
    let mut roads: Vec<Arc<Road>> = ring.clone().flat_map(|q| land.roads_about(q, 1)).collect();
    roads.sort_by_key(|r| r.key());
    roads.dedup_by_key(|r| r.key());
    let mut road_sites: Vec<((u64, [u32; 4]), usize, Group)> = roads
        .iter()
        .flat_map(|r| {
            let rank = road_rank(land, r);
            r.sites
                .iter()
                .enumerate()
                .map(move |(n, s)| (rank, n, Group::one(*s)))
        })
        .collect();
    road_sites.sort_by_key(|a| (a.0, a.1));
    let on_road = |g: &Group| {
        g.sites
            .iter()
            .any(|s| roads.iter().any(|r| runs_over(r, s)))
    };
    let mut out = Local {
        sites: Vec::new(),
        lanes: Vec::new(),
    };
    for (k, (_, _, g)) in road_sites.iter().enumerate() {
        // (A road's farm or shrine on water, where the road bends to a stream: none.)
        let wet = g.sites.iter().any(|s| grounded(s) && !dry(land, s, false));
        if !g.sites.iter().all(|s| tile_of(s.at) == tile) || on_road(g) || wet {
            continue;
        }
        let before = road_sites.iter().take(k).map(|(_, _, o)| o);
        if !towns
            .iter()
            .chain(before)
            .any(|o| o.near(g) && o.clashes(g))
        {
            out.sites.extend(&g.sites);
        }
    }
    let round: Vec<_> = ring.map(|q| (tile_rank(land, q), land.placed(q))).collect();
    let pre = land.placed(tile);
    let barred = |g: &Group| {
        on_road(g)
            || towns
                .iter()
                .chain(road_sites.iter().map(|(_, _, o)| o))
                .any(|o| o.near(g) && o.clashes(g))
    };
    let kept = keeps(&pre, tile_rank(land, tile), &round, barred);
    for (g, _) in pre.iter().zip(kept).filter(|(_, keep)| *keep) {
        out.sites.extend(&g.sites);
        out.lanes.extend(g.lane.clone());
    }
    // A vineyard is worked from a road or a lane: not one whose lane went.
    let worked = |p: Vec2| {
        roads
            .iter()
            .chain(&out.lanes)
            .flat_map(|r| r.pts.iter())
            .any(|q| q.distance(p) <= 110.0)
    };
    let sites = std::mem::take(&mut out.sites);
    out.sites = sites
        .into_iter()
        .filter(|s| s.place != Place::Vineyard || worked(s.at))
        .collect();
    out
}
