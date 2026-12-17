//! An abbey church fallen into ruin: the game's own church, its roofs
//! and vaults fallen in, its glass gone, its walls broken off.

use super::church::{MINSTER, PARISH};
use super::compose;
use super::{Built, Kind, Lot, Need, Place, RoomKind};
use crate::sets::cathedra::church::{FLOOR, Plan};
use crate::sets::cathedra::geom::{Builder, mat};
use glam::Vec3;
use seed::Rng;
use std::f32::consts::FRAC_PI_2;

/// From the street to the west front (as a standing church's).
const SETBACK: f32 = 6.0;

pub fn need(_: Kind) -> Need {
    Need {
        min: PARISH,
        max: MINSTER,
        around: true,
    }
}

/// What stands on `lot`, and what tells it apart from others of its kind.
pub fn build(_: Kind, lot: &Lot) -> (Built, String) {
    abbey(lot)
}

/// The church of a minster on a lot that holds one, else of a parish:
/// its roofs, vaults, glass and fittings gone, its walls standing to a
/// broken line that rises and falls along it, and maybe one west tower
/// still standing high.
fn abbey(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xab4e, 1);
    let great = lot.size.cmpge(MINSTER).all();
    let plan = if great {
        Plan::minster(lot.seed as u32)
    } else {
        Plan::parish(lot.seed as u32)
    };
    let mut b = Builder::default();
    crate::sets::cathedra::church::build(&mut b, &plan);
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

/// A cathedral gutted by fire: its roofs and vaults fallen in, its glass
/// gone, its walls and towers standing to their full height, and fires
/// burning down the length of its floor.
pub fn gutted(kind: Kind, lot: &Lot) -> Built {
    let plan = if kind == Kind::Cathedral {
        Plan::cathedral(lot.seed as u32)
    } else {
        Plan::minster(lot.seed as u32)
    };
    let rng = &mut Rng::stream(lot.seed, 0xc0e7, 1);
    let mut b = Builder::default();
    crate::sets::cathedra::church::build(&mut b, &plan);
    let mut built = Built::from(b);
    built.doors = plan.doors();
    built.rooms = plan.rooms();
    built.lights.clear();
    built.inside.lights.clear();
    let fallen = [mat::ROOF, mat::TILE, mat::RIB, mat::GLASS, mat::WAX, mat::GOLD, mat::CLOTH, mat::WOOD];
    let gone = [mat::GLOW, mat::WAX, mat::CLOTH, mat::RIB, mat::WINDOW, mat::GLASS, mat::WOOD, mat::GOLD];
    let west = plan.wb;
    let (half, aisle, aw) = (plan.half, plan.aisle, plan.aw);
    let spring = plan.arcade_spring;
    // A vault: high, and over the floor between the walls (not on a wall's line).
    let vault = move |lo: Vec3, hi: Vec3| {
        let z = ((lo.z + hi.z) * 0.5).abs();
        let x = (lo.x + hi.x) * 0.5;
        x > west + 0.5
            && lo.y > spring - 0.3
            && (z < half - aw * 0.6 || (z > half + aw * 0.6 && z < half + aisle - 0.3))
    };
    let mut built = compose::strip(
        built,
        |p| !fallen.iter().any(|&m| p.has(m)) && !vault(p.lo, p.hi),
        |t| !gone.iter().any(|&m| t.has(m)) && !vault(t.lo, t.hi) && t.lo.y > FLOOR + 2.0,
        |_| false,
    );
    fires(&mut built, &plan, rng);
    built.placed(Place::new(
        FRAC_PI_2,
        Vec3::new(lot.size.x * 0.5, 0.0, SETBACK + plan.porch()),
    ))
}

/// A cathedral whole, roof on and glass in, with fire loose inside it:
/// its candles out, fires burning down the length of its floor, lighting
/// its windows from within.
pub fn ablaze(kind: Kind, lot: &Lot) -> Built {
    let plan = if kind == Kind::Cathedral {
        Plan::cathedral(lot.seed as u32)
    } else {
        Plan::minster(lot.seed as u32)
    };
    let rng = &mut Rng::stream(lot.seed, 0xc0e7, 1);
    let mut b = Builder::default();
    crate::sets::cathedra::church::build(&mut b, &plan);
    let mut built = Built::from(b);
    built.doors = plan.doors();
    built.rooms = plan.rooms();
    built.lights.clear();
    built.inside.lights.clear();
    fires(&mut built, &plan, rng);
    built.placed(Place::new(
        FRAC_PI_2,
        Vec3::new(lot.size.x * 0.5, 0.0, SETBACK + plan.porch()),
    ))
}

/// The fires down the nave and the aisles, from the west towers to the east end.
fn fires(built: &mut Built, plan: &Plan, rng: &mut Rng) {
    let west = plan.wb;
    let (half, aisle) = (plan.half, plan.aisle);
    let east = built.stone.vertices.iter().map(|v| v.pos[0]).fold(west, f32::max) - 4.0;
    let mut x = west + 2.0;
    while x < east {
        for z in [-half * 0.45, half * 0.4, -(half + aisle * 0.5), half + aisle * 0.5] {
            if rng.chance(0.55) {
                let k = rng.range(1.2, 2.6);
                built.lights.push(crate::sets::cathedra::geom::Light {
                    pos: Vec3::new(x + rng.range(-1.5, 1.5), FLOOR + rng.range(0.6, 2.2), z + rng.range(-1.0, 1.0)),
                    colour: Vec3::new(1.0, rng.range(0.32, 0.5), 0.08) * k,
                    radius: 26.0,
                });
            }
        }
        x += plan.bay * 0.7;
    }
}
