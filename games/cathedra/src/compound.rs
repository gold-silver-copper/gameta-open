//! A castle laid out in wards, on the ground the land gives one on a
//! broad height (`land::warded`): every building a [`Stand`] of its own.
//!
//! Its frame is its site's lot's (`u` along its front, `v` back from it;
//! its front is where its lane comes in). The **barbican** stands before
//! the middle of the front, the lane through it. The **curtain** (the
//! town wall's stretches) runs from the barbican's sides to a hollow tower
//! at each corner and round the back; the barbican, the towers and the
//! walls stand on one level (the highest ground under any of them), so the
//! wall's walk, the barbican's roof and the towers' upper floors are one
//! walk. Inside, the **outer bailey** behind the gate: a well and a stable
//! on the left, a smithy against the front curtain and the garrison's
//! house on the right. Behind it the **inner ward**: the great hall on the left
//! and the chapel on the right, each facing the court, and the keep (in
//! its own ring of walls, a dungeon under it) at the back.
//!
//! Each building stands on its own level (the highest ground under it),
//! and the world builds steps from every door that stands over the court,
//! as for any lot. Pure: the same site gives the same castle.

use crate::country::{OVER, Stand, ground_under, looked};
use crate::kinds::{District, Kind, Lot, castle, works};
use crate::land::{CURTAIN, Land, Place, Site, WARDS, warded};
use glam::Vec2;
use seed::Rng;

/// The side of the square the castle is laid out on, in the middle of its
/// site's ground: the middle of its front is where the land aims its lane.
pub const SIDE: f32 = 2.0 * CURTAIN;
/// The barbican's lot.
const GATE: Vec2 = Vec2::new(18.0, 16.0);

/// Which way a part's front looks: out of the castle's front, into the
/// castle, or to its left or right seen from the lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Looks {
    Out,
    In,
    Left,
    Right,
}

/// A building of the castle, in the castle's frame.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub kind: Kind,
    /// The low corner of the ground it covers.
    lo: Vec2,
    /// Its lot (along its own front, deep).
    size: Vec2,
    looks: Looks,
    /// Whether it is of the ring that stands on one level: the barbican,
    /// the curtain, the corner towers.
    pub ring: bool,
}

impl Part {
    /// The ground it covers: its low and high corners.
    pub fn ground(&self) -> (Vec2, Vec2) {
        let extent = match self.looks {
            Looks::Out | Looks::In => self.size,
            Looks::Left | Looks::Right => Vec2::new(self.size.y, self.size.x),
        };
        (self.lo, self.lo + extent)
    }

    /// Its lot's own corner (its `x = 0, z = 0`), and the way its front
    /// looks, in the castle's frame.
    fn set(&self) -> (Vec2, Vec2) {
        let (lo, hi) = self.ground();
        match self.looks {
            Looks::Out => (lo, Vec2::NEG_Y),
            Looks::In => (hi, Vec2::Y),
            Looks::Right => (Vec2::new(hi.x, lo.y), Vec2::X),
            Looks::Left => (Vec2::new(lo.x, hi.y), Vec2::NEG_X),
        }
    }
}

/// The castle's buildings, in its frame. The same every time: what tells
/// one castle from another is what each building is built as.
pub fn parts() -> Vec<Part> {
    let part = |kind, lo: (f32, f32), size: Vec2, looks, ring| Part {
        kind,
        lo: Vec2::from(lo),
        size,
        looks,
        ring,
    };
    let wt = works::WALL_THICK;
    let tower = castle::TOWER;
    // A corner tower's side, and how far its lot reaches along its door's side.
    let (th, tl) = (tower.y, tower.x);
    // The curtain's front face: the barbican stands out before it.
    let cv = GATE.y - castle::BARBICAN_WALK - wt * 0.5;
    let (g0, g1) = ((SIDE - GATE.x) * 0.5, (SIDE + GATE.x) * 0.5);
    let wall =
        |lo: (f32, f32), len: f32, looks| part(Kind::Wall, lo, Vec2::new(len, wt), looks, true);
    let side = SIDE - th - (cv + th);
    let ring = [
        part(Kind::Barbican, (g0, 0.0), GATE, Looks::Out, true),
        // The corner towers, each with its outer corner at the castle's:
        // back left, back right, front right, front left.
        part(Kind::CornerTower, (0.0, SIDE - th), tower, Looks::Out, true),
        part(
            Kind::CornerTower,
            (SIDE - th, SIDE - tl),
            tower,
            Looks::Left,
            true,
        ),
        part(Kind::CornerTower, (SIDE - tl, cv), tower, Looks::In, true),
        part(Kind::CornerTower, (0.0, cv), tower, Looks::Right, true),
        // The curtain: either side of the barbican, the back, the sides.
        wall((th, cv), g0 - th, Looks::Out),
        wall((g1, cv), SIDE - th - g1, Looks::Out),
        wall((th, SIDE - wt), SIDE - 2.0 * th, Looks::Out),
        wall((0.0, cv + th), side, Looks::Right),
        wall((SIDE - wt, cv + th), side, Looks::Right),
    ];
    // The outer bailey (the first four), and the inner ward.
    let within = [
        (Kind::Smithy, (48.0, 16.5), (9.0, 10.0), Looks::In),
        (Kind::Stable, (3.4, 28.5), (10.0, 10.0), Looks::Right),
        (Kind::Almshouse, (58.6, 23.0), (12.0, 10.0), Looks::Left),
        (Kind::Well, (19.0, 19.0), (5.0, 5.0), Looks::Out),
        (Kind::GreatHall, (3.4, 40.2), (22.0, 14.0), Looks::Right),
        (Kind::Keep, (27.0, 39.0), (30.0, 30.0), Looks::Out),
        (Kind::CastleChapel, (58.8, 42.0), (10.0, 16.0), Looks::Out),
    ];
    let within =
        within.map(|(kind, lo, size, looks)| part(kind, lo, Vec2::from(size), looks, false));
    ring.into_iter().chain(within).collect()
}

/// The castle's frame on the land: a point `(u, v)` of it is at
/// `origin + x * u + z * v`.
pub fn frame(site: &Site) -> (Vec2, Vec2, Vec2) {
    let (corner, x, z) = site.frame();
    let margin = WARDS - CURTAIN;
    (corner + (x + z) * margin, x, z)
}

/// The castle of wards that stands on `site`, a castle's with ground
/// enough for one: its buildings, each on its lot. None on any other site,
/// or where one of its lots would stand in water: the site is built as a
/// lone lot then (a keep in its bailey).
pub fn castle(land: &Land, site: &Site, rng: &mut Rng) -> Option<Vec<Stand>> {
    if !warded(site) {
        return None;
    }
    let (origin, x, z) = frame(site);
    let at = |p: Vec2| origin + x * p.x + z * p.y;
    let parts = parts();
    let mut stands: Vec<Stand> = parts
        .iter()
        .map(|p| {
            let (corner, facing) = p.set();
            Stand {
                kind: p.kind,
                lot: Lot {
                    size: p.size,
                    seed: rng.next_u64(),
                    district: District::Poor,
                },
                corner: at(corner),
                facing: x * facing.x + z * facing.y,
                of: Place::Castle,
                paved: false,
                deck: None,
            }
        })
        .collect();
    if !stands.iter().all(|s| looked(land, s).0) {
        return None;
    }
    // The ring's one level: over the highest ground under any of it, so no
    // ground stands over the barbican's passage or a tower's door.
    let ring = |n: usize| parts.get(n).is_some_and(|p| p.ring);
    let level = stands
        .iter()
        .enumerate()
        .filter(|(n, _)| ring(*n))
        .map(|(_, s)| ground_under(land, s).0)
        .fold(f32::MIN, f32::max)
        + OVER;
    for (n, s) in stands.iter_mut().enumerate() {
        if ring(n) {
            s.deck = Some(level);
        }
    }
    Some(stands)
}

/// Where one stands before the gate of the castle `stands` (the stands of
/// one castle's site): 9 m out from the middle of its barbican's front,
/// or of the front of the keep's bailey where it is no castle of wards;
/// and the way to look, straight in at the gate.
pub fn before_gate(stands: &[Stand]) -> Option<(Vec2, Vec2)> {
    let gate = stands
        .iter()
        .find(|s| s.kind == Kind::Barbican)
        .or_else(|| stands.first())?;
    Some((gate.at(gate.lot.size.x * 0.5, -9.0), -gate.facing))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::country::{Country, Start, level_of};
    use crate::kinds::tests::{Reach, closely, solid_of};
    use crate::kinds::{self, Built};
    use crate::land::Surface;
    use crate::solid::Solid;
    use crate::walk::{Walker, tests::follow};
    use crate::world::{Key, REACH, cell_of, cell_rect, raise};
    use glam::Vec3;
    use std::collections::HashSet;

    /// The layout's own law: every lot is one its kind is built on, all of
    /// them lie on the castle's square, and no two lots that are not the
    /// curtain's share ground (a wall meets a tower and the barbican at
    /// their faces: it shares none with them either, but for the strip a
    /// tower's door opens over).
    #[test]
    fn the_wards_lots_lie_apart_on_the_castles_ground() {
        let parts = parts();
        for p in &parts {
            let need = p.kind.need();
            assert!(
                p.size.cmpge(need.min - 1e-3).all() && p.size.cmple(need.max + 1e-3).all(),
                "a {} on a lot of {}",
                p.kind.name(),
                p.size
            );
            let (lo, hi) = p.ground();
            assert!(
                lo.cmpge(Vec2::ZERO).all() && hi.cmple(Vec2::splat(SIDE + 1e-3)).all(),
                "the {} lies off the castle's ground: {lo}..{hi}",
                p.kind.name()
            );
        }
        let shares = |a: &Part, b: &Part, gap: f32| {
            let ((a0, a1), (b0, b1)) = (a.ground(), b.ground());
            a0.cmplt(b1 + gap).all() && b0.cmplt(a1 + gap).all()
        };
        for (n, a) in parts.iter().enumerate() {
            for b in parts.iter().skip(n + 1) {
                if a.kind == Kind::Wall || b.kind == Kind::Wall {
                    // (The curtain keeps off everything that is not of the ring.)
                    assert!(
                        a.ring == b.ring || !shares(a, b, 0.5),
                        "the curtain stands on the {}",
                        if a.kind == Kind::Wall { b.kind } else { a.kind }.name()
                    );
                    continue;
                }
                assert!(
                    !shares(a, b, 0.0),
                    "the {} and the {} share ground",
                    a.kind.name(),
                    b.kind.name()
                );
            }
        }
        for kind in [
            Kind::Barbican,
            Kind::GreatHall,
            Kind::CastleChapel,
            Kind::Keep,
            Kind::Stable,
            Kind::Smithy,
            Kind::Almshouse,
            Kind::Well,
        ] {
            assert!(
                parts.iter().filter(|p| p.kind == kind).count() == 1,
                "{}",
                kind.name()
            );
        }
        assert_eq!(
            parts.iter().filter(|p| p.kind == Kind::CornerTower).count(),
            4
        );
    }

    /// The castle a walk from the castle starts before, in the world of
    /// `seed`: its site and its stands.
    fn nearest(country: &Country) -> Option<(Site, Vec<Stand>)> {
        let site = country.castle()?;
        let plan = country.plan(crate::land::tile_of(site.at));
        let stands: Vec<Stand> = plan
            .stands
            .iter()
            .filter(|s| s.of == Place::Castle && s.centre().distance(site.at) < WARDS * 1.5)
            .copied()
            .collect();
        Some((site, stands))
    }

    /// Over the worlds 1 to 6: a walk from the castle starts before the
    /// castle nearest the middle of the world, the same place every time
    /// it is asked, on the ground outside its gate and looking in at it.
    /// A castle on a broad height stands in wards (most of the six do; a
    /// crag's castle is a keep in its bailey): a barbican, four corner
    /// towers, a great hall, a chapel and a keep among its stands; no two
    /// of its lots share ground but the curtain's where they join; every
    /// stand reaches no further from its cell than the world lets one;
    /// the ring stands on one level, with no ground over it; and no door's
    /// steps stand on another's lot.
    #[test]
    fn a_castle_on_a_broad_height_stands_in_wards() {
        let mut warded_castles = 0;
        for seed in 1..=6u32 {
            let country = Country::new(seed);
            let land = &country.land;
            let Some((site, stands)) = nearest(&country) else {
                panic!("world {seed}: no castle near its middle");
            };
            let start = country.start_at_castle();
            assert_eq!(
                start,
                Country::new(seed).start_at_castle(),
                "world {seed}: a walk from the castle starts elsewhere the second time"
            );
            assert_eq!(
                start.map(|(at, yaw)| (at, yaw, crate::country::LOOK_UP)),
                Some(country.start_from(Start::Castle))
            );
            // (The nearest of all: the middle is a corner of four tiles,
            // and no castle in any of them or the ring round them is nearer.)
            for t in (-2..=1).flat_map(|j| (-2..=1).map(move |i| (i, j))) {
                for other in land.sites(t) {
                    assert!(
                        other.place != Place::Castle
                            || other.kind().is_none()
                            || other.at.length() >= site.at.length(),
                        "world {seed}: starts at the castle at {}, not the nearer at {}",
                        site.at,
                        other.at
                    );
                }
            }
            let (at, yaw) = start.unwrap_or_default();
            let on = Vec2::new(at.x, at.z);
            assert!(
                (at.y - land.height(on.x, on.y)).abs() < 0.2
                    && stands.iter().all(|s| !s.holds(on, 1.0)),
                "world {seed}: a walk from the castle starts at {at}, off the ground or on a lot"
            );
            let (before, looking) = before_gate(&stands).unwrap_or_default();
            assert!(before.distance(on) < 0.01 && (looking.x.atan2(-looking.y) - yaw).abs() < 1e-4);
            // (Straight on from the start is the gate.)
            assert!(
                stands.iter().any(|s| s.holds(on + looking * 10.0, 0.0)),
                "world {seed}: the start does not look at its castle"
            );
            if !warded(&site) {
                assert_eq!(stands.len(), 1, "world {seed}: a keep's site holds one lot");
                continue;
            }
            warded_castles += 1;
            // Its lane comes in at the middle of its gate.
            let gate = stands.iter().find(|s| s.kind == Kind::Barbican);
            let before = gate.map(|g| g.at(g.lot.size.x * 0.5, -0.5));
            assert!(
                before.is_some_and(|p| matches!(
                    land.sample(p, None).surface,
                    Surface::Lane | Surface::Road
                )),
                "world {seed}: no lane before the middle of the gate at {before:?}"
            );
            let count = |kind| stands.iter().filter(|s| s.kind == kind).count();
            assert_eq!(stands.len(), parts().len(), "world {seed}");
            for (kind, n) in [
                (Kind::Barbican, 1),
                (Kind::CornerTower, 4),
                (Kind::GreatHall, 1),
                (Kind::CastleChapel, 1),
                (Kind::Keep, 1),
            ] {
                assert_eq!(count(kind), n, "world {seed}: {}", kind.name());
            }
            let ring = |s: &Stand| s.deck.is_some();
            for (n, a) in stands.iter().enumerate() {
                let c = cell_rect(cell_of(a.centre()).0, cell_of(a.centre()).1);
                for p in a.corners() {
                    let far = (c.lo - p).max(p - c.hi).max(Vec2::ZERO).length();
                    assert!(
                        far < REACH,
                        "world {seed}: the {} reaches {far:.0} m from its cell",
                        a.kind.name()
                    );
                }
                assert!(
                    a.corners().iter().all(|p| site.outside(*p) < 0.01),
                    "world {seed}: the {} stands off the castle's ground",
                    a.kind.name()
                );
                for b in stands.iter().skip(n + 1) {
                    assert!(
                        (ring(a) && ring(b)) || !a.meets(b, 0.0),
                        "world {seed}: the {} and the {} share ground",
                        a.kind.name(),
                        b.kind.name()
                    );
                }
            }
            // One level round the ring, and no ground over it.
            let levels: Vec<f32> = stands
                .iter()
                .filter(|s| ring(s))
                .map(|s| level_of(land, s))
                .collect();
            let level = levels.first().copied().unwrap_or_default();
            assert!(
                levels.iter().all(|l| *l == level),
                "world {seed}: {levels:?}"
            );
            for s in stands.iter().filter(|s| ring(s)) {
                let top = ground_under(land, s).0;
                assert!(
                    top <= level,
                    "world {seed}: ground at {top:.2} over the {}'s floor at {level:.2}",
                    s.kind.name()
                );
            }
            // No door's steps on another's lot (a step may lie on the strip
            // of a tower's lot its own door opens over).
            let plan = country.plan(crate::land::tile_of(site.at));
            for (s, steps) in plan.stands.iter().zip(&plan.steps) {
                if s.of != Place::Castle || s.centre().distance(site.at) > WARDS * 1.5 {
                    continue;
                }
                for p in steps.iter().flatten() {
                    for o in &stands {
                        assert!(
                            o.corner == s.corner || !o.holds(*p, -0.05),
                            "world {seed}: a step of the {} at {p:.1} stands on the {}",
                            s.kind.name(),
                            o.kind.name()
                        );
                    }
                }
            }
        }
        assert!(
            warded_castles >= 3,
            "only {warded_castles} of six worlds' nearest castles stand in wards"
        );
    }

    /// A site with ground for wards whose wards are not built (one of
    /// their lots would stand in water) is still a castle's: one lot about
    /// the same middle, of a castle or a keep, of a size that kind is
    /// built on, within the site's own ground.
    #[test]
    fn a_castle_whose_wards_are_refused_stands_on_a_lot_it_fits() -> Result<(), String> {
        let (country, site, _) = a_castle_of_wards().ok_or("no castle of wards")?;
        let mut rng = Rng::new(site.seed);
        let stands = crate::country::lone_castle(&country.land, &site, &mut rng);
        let [alone] = stands.as_slice() else {
            return Err(format!("{} lots", stands.len()));
        };
        let (need, size) = (alone.kind.need(), alone.lot.size);
        if !matches!(alone.kind, Kind::Castle | Kind::Keep) {
            return Err(format!("a {}", alone.kind.name()));
        }
        if !(size.cmpge(need.min - 1e-3).all() && size.cmple(need.max + 1e-3).all()) {
            return Err(format!("a {} on a lot of {size}", alone.kind.name()));
        }
        if alone.centre().distance(site.at) > 0.01
            || alone.corners().iter().any(|p| site.outside(*p) > 0.01)
            || alone.facing.distance(site.front) > 1e-4
        {
            return Err(format!("its lot at {} lies off its site", alone.centre()));
        }
        // (And it is built.)
        let built = kinds::build(alone.kind, &alone.lot);
        if built.doors.is_empty() {
            return Err("nothing with a door stands on it".into());
        }
        Ok(())
    }

    /// A castle of wards built on the land, as the world raises it: all of
    /// it solid, its buildings placed.
    struct Raised {
        solid: Solid,
        stands: Vec<Stand>,
        level: Vec<f32>,
        built: Vec<Built>,
        /// The castle's frame.
        frame: (Vec2, Vec2, Vec2),
    }

    impl Raised {
        fn new(country: &Country, site: &Site, stands: Vec<Stand>) -> Raised {
            let mut solid = Solid::default();
            let mut cells = HashSet::new();
            let r = WARDS * 1.5 + 24.0;
            for dx in [-r, -r * 0.5, 0.0, r * 0.5, r] {
                for dz in [-r, -r * 0.5, 0.0, r * 0.5, r] {
                    cells.insert(cell_of(site.at + Vec2::new(dx, dz)));
                }
            }
            for (i, j) in cells {
                for key in [Key::Cell(i, j), Key::Inside(i, j)] {
                    solid.add(key.id(), raise(country, key).solid);
                }
            }
            let level: Vec<f32> = stands.iter().map(|s| level_of(&country.land, s)).collect();
            let built = stands
                .iter()
                .zip(&level)
                .map(|(s, l)| kinds::build(s.kind, &s.lot).whole().placed(s.place(*l)))
                .collect();
            Raised {
                solid,
                stands,
                level,
                built,
                frame: frame(site),
            }
        }

        /// The one stand of `kind` (the `n`th in the layout's order), as it is built.
        fn of(&self, kind: Kind, n: usize) -> Result<(&Stand, f32, &Built), String> {
            self.stands
                .iter()
                .zip(&self.level)
                .zip(&self.built)
                .filter(|((s, _), _)| s.kind == kind)
                .nth(n)
                .map(|((s, l), b)| (s, *l, b))
                .ok_or(format!("no {}", kind.name()))
        }

        /// A point of the castle's frame on the ground there.
        fn court(&self, u: f32, v: f32) -> Vec3 {
            let (o, x, z) = self.frame;
            let p = o + x * u + z * v;
            let y = crate::solid::ground(&self.solid, p.x, p.y, 1e4, -1e4).unwrap_or_default();
            Vec3::new(p.x, y, p.y)
        }

        /// The room called `name` of `built`.
        fn room<'a>(built: &'a Built, name: &str) -> Result<&'a gothic::room::Room, String> {
            built
                .rooms
                .iter()
                .find(|r| r.name == name)
                .ok_or(format!("no room called {name}"))
        }
    }

    /// The first world of 1 to 6 whose nearest castle stands in wards.
    fn a_castle_of_wards() -> Option<(Country, Site, Vec<Stand>)> {
        (1..=6u32).find_map(|seed| {
            let country = Country::new(seed);
            let (site, stands) = nearest(&country)?;
            warded(&site).then_some((country, site, stands))
        })
    }

    /// A castle of wards on the land is walked whole by one walker, on
    /// what the world raises there (the land, every lot's floor and steps,
    /// every building and its inside): from where a walk from the castle
    /// starts, in at the barbican's gate, up its stair to its roof, out
    /// along the curtain's walk into a corner tower and down the stair
    /// inside it to the bailey; into the great hall, down into its
    /// undercroft's vault and back out; into the chapel, down into its
    /// crypt's vault and back out; in at the keep's gate, down to its
    /// dungeon's vault, and up to its roof.
    #[test]
    fn a_castle_of_wards_is_walked_from_its_gate_to_its_keeps_roof() -> Result<(), String> {
        let (country, site, stands) = a_castle_of_wards().ok_or("no castle of wards")?;
        let seed = country.seed;
        let (start, yaw) = country.start_at_castle().ok_or("no start")?;
        let c = Raised::new(&country, &site, stands);
        let solid = &c.solid;
        let mut walker = Walker::new(start + Vec3::Y * 0.1, yaw);
        let go = |walker: &mut Walker, what: &str, way: &[Vec3]| {
            follow(walker, solid, way, false).map_err(|e| format!("world {seed}, {what}: {e}"))
        };
        let on = |walker: &Walker, what: &str, y: f32| {
            let p = walker.pos();
            if walker.grounded() && (p.y - y).abs() < 0.35 {
                Ok(())
            } else {
                Err(format!(
                    "world {seed}, {what}: at {p}, not standing at {y:.2}"
                ))
            }
        };

        // Down from a building's door into the vault under it called
        // `name`, and back up to the door: by a way looked for on the
        // building's own lot, as a walker finds it from its street, and
        // walked on the land from just inside the door.
        let under = |walker: &mut Walker, kind: Kind, name: &str| -> Result<(), String> {
            let (stand, level, built) = c.of(kind, 0)?;
            let alone = kinds::build(kind, &stand.lot).whole();
            let reach = Reach::new(&solid_of(&alone, &stand.lot), &stand.lot, false);
            let room = Raised::room(&alone, name)?;
            let way = reach
                .way_into(room.lo, room.hi)
                .ok_or(format!("no way into {name}"))?;
            let door = alone.doors.first().ok_or("no door")?.inside;
            let from = way
                .iter()
                .position(|p| p.z >= door.z)
                .ok_or(format!("the way into {name} stops at the door"))?;
            let place = stand.place(level);
            let down: Vec<Vec3> = way.iter().skip(from).map(|p| place.point(*p)).collect();
            closely(walker, solid, &down)
                .map_err(|e| format!("world {seed}, down into {name}: {e}"))?;
            let room = Raised::room(built, name)?;
            let p = walker.pos();
            let inside = p.x > room.lo.x && p.x < room.hi.x && p.z > room.lo.z && p.z < room.hi.z;
            if !(walker.grounded() && inside && p.y < level - 2.0) {
                return Err(format!("world {seed}: the stair to {name} leads to {p}"));
            }
            // (And to just inside the door again, where the way on begins.)
            let out: Vec<Vec3> = down
                .iter()
                .rev()
                .copied()
                .chain([place.point(door)])
                .collect();
            closely(walker, solid, &out)
                .map_err(|e| format!("world {seed}, out of {name}: {e}"))?;
            let p = walker.pos();
            if !(walker.grounded() && (p.y - level).abs() < 0.5) {
                return Err(format!("world {seed}: the way out of {name} leads to {p}"));
            }
            Ok(())
        };

        // In at the gate: the middle flight of the passage's front.
        let (_, gate_level, gate) = c.of(Kind::Barbican, 0)?;
        let front = gate.doors.get(4).ok_or("the barbican's front door")?;
        let back = gate.doors.get(5).ok_or("the barbican's back door")?;
        go(
            &mut walker,
            "in at the gate",
            &[front.outside, front.inside],
        )?;
        on(&walker, "in the passage", gate_level)?;
        // Up the barbican's stair to its roof.
        let roof = Raised::room(gate, "the gate's top")?;
        go(&mut walker, "up the barbican", &roof.way)?;
        let walk = gate_level + works::WALK;
        on(&walker, "on the barbican's roof", walk)?;
        // Out onto the curtain's walk on the left, along it, in at the
        // corner tower's door and to the middle of its upper floor.
        let (o, x, z) = c.frame;
        let up = |u: f32, v: f32| {
            let p = o + x * u + z * v;
            Vec3::new(p.x, walk, p.y)
        };
        let line = GATE.y - castle::BARBICAN_WALK;
        let (_, _, tower) = c.of(Kind::CornerTower, 3)?;
        let chamber = Raised::room(tower, "a corner tower's chamber")?;
        let middle = chamber.way.last().copied().ok_or("the tower's way")?;
        go(
            &mut walker,
            "along the curtain's walk",
            &[
                up((SIDE - GATE.x) * 0.5 + 1.5, line),
                up((SIDE - GATE.x) * 0.5 - 2.0, line),
                up(castle::TOWER.y + 2.0, line),
                up(castle::TOWER.y - 1.6, line),
                middle,
            ],
        )?;
        on(&walker, "in the corner tower's chamber", walk)?;
        // Down the stair inside it and out at its door to the bailey.
        let down: Vec<Vec3> = chamber.way.iter().rev().copied().collect();
        go(&mut walker, "down the corner tower", &down)?;
        // Across the outer bailey and back to the gate's inner end: the
        // passage is walked straight through.
        go(
            &mut walker,
            "across the outer bailey",
            &[
                c.court(10.0, 26.0),
                c.court(26.0, 27.0),
                c.court(36.0, 24.0),
                back.outside,
                back.inside,
            ],
        )?;
        on(&walker, "in the passage from the bailey", gate_level)?;
        go(
            &mut walker,
            "through the passage",
            &[front.inside, back.inside, back.outside],
        )?;

        // Into the great hall.
        let (_, hall_level, hall) = c.of(Kind::GreatHall, 0)?;
        let door = hall.doors.first().ok_or("the hall's door")?;
        go(
            &mut walker,
            "to the great hall",
            &[
                c.court(36.0, 24.0),
                c.court(24.5, 33.0),
                c.court(24.5, 51.2),
                door.outside,
                door.inside,
            ],
        )?;
        on(&walker, "in the great hall", hall_level + 0.12)?;
        let room = Raised::room(hall, "the great hall")?;
        let p = walker.pos();
        if !(p.cmpge(room.lo - 0.4).all() && p.cmple(room.hi + 0.4).all()) {
            return Err(format!("world {seed}: the hall's door leads to {p}"));
        }
        under(&mut walker, Kind::GreatHall, "the undercroft's vault")?;
        // Into the chapel.
        let (_, chapel_level, chapel) = c.of(Kind::CastleChapel, 0)?;
        let west = chapel.doors.first().ok_or("the chapel's door")?;
        go(
            &mut walker,
            "to the chapel",
            &[
                door.outside,
                c.court(24.5, 51.2),
                c.court(24.5, 33.0),
                c.court(52.0, 33.0),
                c.court(56.5, 37.0),
                c.court(63.8, 37.5),
                west.outside,
                west.inside,
            ],
        )?;
        on(&walker, "in the chapel", chapel_level + 0.12)?;
        if !Raised::room(chapel, "the castle chapel")?.kind.sacred() {
            return Err("the chapel is no sacred room".into());
        }
        under(&mut walker, Kind::CastleChapel, "the crypt's vault")?;

        // The keep: its ways are looked for on its own lot, as a walker
        // finds them from before its gate, and walked on the land.
        let (keep, keep_level, built) = c.of(Kind::Keep, 0)?;
        let alone = kinds::build(Kind::Keep, &keep.lot).whole();
        let reach = Reach::new(&solid_of(&alone, &keep.lot), &keep.lot, false);
        let place = keep.place(keep_level);
        // (Each from inside the gate: the world's steps lead up to that.)
        let gate = built.doors.first().ok_or("the keep's gate")?;
        let way_to = |name: &str| -> Result<Vec<Vec3>, String> {
            let r = Raised::room(&alone, name)?;
            let way = reach
                .way_into(r.lo, r.hi)
                .ok_or(format!("no way into {name}"))?;
            Ok(way
                .into_iter()
                .skip_while(|p| p.z < 3.6)
                .map(|p| place.point(p))
                .collect())
        };
        let vault = way_to(kinds::KEEP_VAULT)?;
        go(
            &mut walker,
            "to the keep's gate",
            &[
                west.outside,
                c.court(63.8, 37.5),
                c.court(56.5, 37.0),
                c.court(52.0, 33.0),
                c.court(42.0, 31.0),
                gate.outside,
                gate.inside,
            ],
        )?;
        on(&walker, "in the keep's bailey", keep_level)?;
        closely(&mut walker, solid, &vault)
            .map_err(|e| format!("world {seed}, to the vault: {e}"))?;
        let room = Raised::room(built, kinds::KEEP_VAULT)?;
        let p = walker.pos();
        let inside = p.x > room.lo.x && p.x < room.hi.x && p.z > room.lo.z && p.z < room.hi.z;
        if !(walker.grounded() && inside && p.y < keep_level - 2.0) {
            return Err(format!("world {seed}: the dungeon's stair leads to {p}"));
        }
        let out: Vec<Vec3> = vault.iter().rev().copied().collect();
        closely(&mut walker, solid, &out)
            .map_err(|e| format!("world {seed}, out of the vault: {e}"))?;
        let climb = way_to("the keep's roof")?;
        closely(&mut walker, solid, &climb)
            .map_err(|e| format!("world {seed}, up the keep: {e}"))?;
        let p = walker.pos();
        if !(walker.grounded() && p.y > keep_level + 8.0) {
            return Err(format!("world {seed}: the keep's stairs lead to {p}"));
        }
        Ok(())
    }
}
