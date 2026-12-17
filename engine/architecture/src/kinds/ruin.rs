//! What has fallen into ruin. An abbey church: the game's own church, its
//! roofs and vaults fallen in, its glass gone, its walls broken off. A
//! castle: a keep in its bailey, its curtain broken down, its keep open
//! to the sky.

use super::church::MINSTER;
use super::compose;
use super::{Built, Lot, Place, RoomKind};
use glam::{Vec2, Vec3};
use gothic::church::{FLOOR, Plan};
use gothic::stone::{Builder, mat};
use seed::Rng;
use std::f32::consts::FRAC_PI_2;

/// From the street to the west front (as a standing church's).
const SETBACK: f32 = 6.0;

/// A keep in its bailey fallen into ruin: its roofs, floors, glass and
/// fittings gone, its curtain broken down to a line that rises and falls
/// along it, its keep open to the sky and standing a storey or more
/// higher on one side than another, and maybe one corner of the castle
/// still standing to its battlements. The bailey, the keep's ground floor
/// and its dungeon are still walked.
pub(super) fn castle(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xca57, 1);
    let seed = seed::mix(lot.seed, 0x7a11);
    // The corner that still stands, if one does.
    let size = lot.size;
    let standing = rng.chance(0.6).then(|| {
        Vec2::new(
            if rng.chance(0.5) { 0.0 } else { size.x },
            if rng.chance(0.5) { 0.0 } else { size.y },
        )
    });
    // How much still stands at a place on the lot, 0 to 1.
    let wave = move |p: Vec2| {
        let at = compose::wave(seed, p.x * 0.8 + p.y * 0.6, 9.0);
        match standing {
            Some(c) if c.distance(p) < 9.0 => 1.0,
            _ => at,
        }
    };
    let (built, said) = super::keep::broken(lot, &wave);
    // (A keep's hall is 3 m and more over the bailey: the line below
    // leaves its ground storey's walls and the first above them, and of
    // the rest what the wave gives; a curtain's battlements stand only
    // where the wave is at its highest.)
    let line = move |p: &compose::Part| {
        let mid = (p.lo + p.hi) * 0.5;
        4.0 + 10.0 * wave(Vec2::new(mid.x, mid.z))
    };
    let fallen = [
        mat::SLATE,
        mat::ROOF,
        mat::TILE,
        mat::RIB,
        mat::GLASS,
        mat::WAX,
        mat::GOLD,
        mat::GLOW,
        mat::WOOD,
        mat::CLOTH,
        mat::DOOR,
    ];
    let built = compose::strip(
        built,
        |p| !fallen.iter().any(|&m| p.has(m)) && p.lo.y <= line(p),
        // What is only drawn and low (water, a grille's foot) went with the fittings.
        |t| !fallen.iter().any(|&m| t.has(m)) && t.lo.y > 2.2 && t.hi.y <= line(t),
        |_| false,
    );
    let mut built = compose::grounded(built);
    // What is still walked: the bailey, the keep's ground floor, its dungeon.
    built
        .rooms
        .retain(|r| r.lo.y < 2.0 && r.kind != RoomKind::Roof);
    let said = format!(
        "{said}{}",
        if standing.is_some() {
            ", a corner standing"
        } else {
            ""
        }
    );
    (built, said)
}

/// The church of a minster on a lot that holds one, else of a parish:
/// its roofs, vaults, glass and fittings gone, its walls standing to a
/// broken line that rises and falls along it, and maybe one west tower
/// still standing high.
pub(super) fn abbey(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xab4e, 1);
    let great = lot.size.cmpge(MINSTER).all();
    let plan = if great {
        Plan::minster(lot.seed as u32)
    } else {
        Plan::parish(lot.seed as u32)
    };
    let mut b = Builder::default();
    gothic::church::build(&mut b, &plan);
    let mut built = Built::from(b);
    built.doors = plan.doors();
    built.rooms = plan.rooms();
    // How high the walls still stand, along the church from its west front.
    let seed = seed::mix(lot.seed, 0x7a11);
    let low = FLOOR + rng.range(2.0, 5.0);
    let high = (plan.eaves * rng.range(0.55, 0.95)).max(low + 2.0);
    let tower = plan
        .towers
        .first()
        .filter(|_| rng.chance(0.5))
        .map(|t| t.top * rng.range(0.6, 0.9));
    let west = plan.wb;
    let line = move |x: f32| {
        let at = low + (high - low) * compose::wave(seed, x, 9.0);
        match tower {
            Some(t) if x < west => at.max(t),
            _ => at,
        }
    };
    let fallen = [
        mat::ROOF,
        mat::TILE,
        mat::RIB,
        mat::GLASS,
        mat::WAX,
        mat::GOLD,
    ];
    let gone = [
        mat::GLOW,
        mat::WAX,
        mat::CLOTH,
        mat::RIB,
        mat::WINDOW,
        mat::GLASS,
    ];
    let built = compose::strip(
        built,
        |p| !fallen.iter().any(|&m| p.has(m)) && p.lo.y <= line((p.lo.x + p.hi.x) * 0.5),
        // What is only drawn and low (a screen's tracery, a rail) went with the fittings.
        |t| {
            !gone.iter().any(|&m| t.has(m))
                && t.lo.y > FLOOR + 2.0
                && t.hi.y <= line((t.lo.x + t.hi.x) * 0.5)
        },
        |_| false,
    );
    let mut built = compose::grounded(built);
    // What is still walked: the floors of nave, aisles and choir, and a crypt's.
    built.rooms.retain(|r| {
        r.lo.y < 2.0
            && !matches!(
                r.kind,
                RoomKind::TowerChamber | RoomKind::Belfry | RoomKind::TowerStair | RoomKind::Roof
            )
    });
    let built = built.placed(Place::new(
        FRAC_PI_2,
        Vec3::new(lot.size.x * 0.5, 0.0, SETBACK + plan.porch()),
    ));
    let said = format!(
        "{} {:?} {:?}{}, standing to {:.0} m{}",
        if great { "minster" } else { "parish" },
        plan.west,
        plan.east,
        if plan.transept { " transept" } else { "" },
        (high / 3.0).round() * 3.0,
        if tower.is_some() {
            ", a tower standing"
        } else {
            ""
        }
    );
    (built, said)
}
