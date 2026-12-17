//! Wartime building overlay for the four `cathedra` film scenes: gutted or
//! burning cathedrals and burnt-out, blazing, or flattened rows of houses,
//! built on `architecture::kinds` and `gothic`.

use architecture::kinds::{self, Built, Kind, Lot, Place, burnt_row_heights, compose};
use glam::Vec3;
use gothic::church::{self, FLOOR, Plan};
use gothic::stone::{Builder, Light, mat};
use seed::Rng;
use std::f32::consts::FRAC_PI_2;

/// From the street to the west front (matching `architecture::kinds::church`).
const SETBACK: f32 = 6.0;

/// What a town has been through: nothing, a night of fire bombs, a siege's
/// shelling, the morning after, or a firestorm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum War {
    #[default]
    Peace,
    /// The great church gutted and burning, the houses burnt out and burning.
    Blitz,
    /// The great church a broken abbey, the houses shelled, a few smouldering.
    Siege,
    /// The war over: the great church whole, the town round it flattened,
    /// a few heaps still smouldering.
    Fallen,
    /// A firestorm: the great church whole with fire inside it, every house ablaze.
    Firestorm,
}

/// What stands on `lot` when a `kind` is built there in a town at `war`.
pub fn build_in(war: War, kind: Kind, lot: &Lot) -> Built {
    let house = matches!(
        kind,
        Kind::House
            | Kind::TownHouse
            | Kind::Cottage
            | Kind::MerchantHouse
            | Kind::Shop
            | Kind::Inn
            | Kind::Tavern
            | Kind::Bakery
            | Kind::Workshop
            | Kind::Smithy
            | Kind::Tannery
    );
    let hall = matches!(
        kind,
        Kind::Guildhall
            | Kind::CouncilHouse
            | Kind::Warehouse
            | Kind::Granary
            | Kind::MarketHall
            | Kind::Hospital
            | Kind::Almshouse
            | Kind::School
            | Kind::TownHall
            | Kind::Palace
            | Kind::TownBlock
            | Kind::Cloister
            | Kind::Bathhouse
            | Kind::Stable
            | Kind::Barn
            | Kind::Dormitory
            | Kind::Farmhouse
    );
    match war {
        War::Peace => kinds::build(kind, lot),
        War::Blitz if matches!(kind, Kind::Cathedral | Kind::Minster) => gutted(kind, lot),
        War::Siege if matches!(kind, Kind::Cathedral | Kind::Minster) => {
            kinds::build(Kind::RuinedAbbey, lot)
        }
        War::Fallen if matches!(kind, Kind::Cathedral | Kind::Minster) => {
            let mut b = kinds::build(kind, lot);
            b.lights.clear();
            b.inside.lights.clear();
            b
        }
        War::Firestorm if matches!(kind, Kind::Cathedral | Kind::Minster) => ablaze(kind, lot),
        War::Fallen | War::Firestorm if matches!(kind, Kind::ParishChurch) => {
            kinds::build(Kind::RuinedAbbey, lot)
        }
        War::Fallen if house || hall => flattened_row(lot, 0.12),
        War::Firestorm if house || hall => ablaze_row(lot),
        War::Blitz if house => burning_row(lot, 0.7),
        War::Siege if house => burning_row(lot, 0.15),
        _ => kinds::build(kind, lot),
    }
}

/// A cathedral gutted by fire: its roofs and vaults fallen in, its glass
/// gone, its walls and towers standing to their full height, and fires
/// burning down the length of its floor.
fn gutted(kind: Kind, lot: &Lot) -> Built {
    let plan = if kind == Kind::Cathedral {
        Plan::cathedral(lot.seed as u32)
    } else {
        Plan::minster(lot.seed as u32)
    };
    let rng = &mut Rng::stream(lot.seed, 0xc0e7, 1);
    let mut b = Builder::default();
    church::build(&mut b, &plan);
    let mut built = Built::from(b);
    built.doors = plan.doors();
    built.rooms = plan.rooms();
    built.lights.clear();
    built.inside.lights.clear();
    let fallen = [
        mat::ROOF,
        mat::TILE,
        mat::RIB,
        mat::GLASS,
        mat::WAX,
        mat::GOLD,
        mat::CLOTH,
        mat::WOOD,
    ];
    let gone = [
        mat::GLOW,
        mat::WAX,
        mat::CLOTH,
        mat::RIB,
        mat::WINDOW,
        mat::GLASS,
        mat::WOOD,
        mat::GOLD,
    ];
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
fn ablaze(kind: Kind, lot: &Lot) -> Built {
    let plan = if kind == Kind::Cathedral {
        Plan::cathedral(lot.seed as u32)
    } else {
        Plan::minster(lot.seed as u32)
    };
    let rng = &mut Rng::stream(lot.seed, 0xc0e7, 1);
    let mut b = Builder::default();
    church::build(&mut b, &plan);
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
    let east = built
        .stone
        .vertices
        .iter()
        .map(|v| v.pos[0])
        .fold(west, f32::max)
        - 4.0;
    let mut x = west + 2.0;
    while x < east {
        for z in [
            -half * 0.45,
            half * 0.4,
            -(half + aisle * 0.5),
            half + aisle * 0.5,
        ] {
            if rng.chance(0.55) {
                let k = rng.range(1.2, 2.6);
                built.lights.push(Light {
                    pos: Vec3::new(
                        x + rng.range(-1.5, 1.5),
                        FLOOR + rng.range(0.6, 2.2),
                        z + rng.range(-1.0, 1.0),
                    ),
                    colour: Vec3::new(1.0, rng.range(0.32, 0.5), 0.08) * k,
                    radius: 26.0,
                });
            }
        }
        x += plan.bay * 0.7;
    }
}

/// A burnt-out row with fires still burning in `share` of its shells.
fn burning_row(lot: &Lot, share: f32) -> Built {
    let mut row = burnt_row_heights(lot, (1.6, 3.4), (5.5, 9.0));
    let rng = &mut Rng::stream(lot.seed, 0xf14e, 1);
    let n = ((lot.size.x / 6.0).round() as usize).max(1);
    for i in 0..n {
        if rng.chance(share) {
            let x = (i as f32 + rng.range(0.3, 0.7)) * lot.size.x / n as f32;
            let k = rng.range(0.8, 1.6);
            row.lights.push(Light {
                pos: Vec3::new(x, rng.range(0.8, 2.5), lot.size.y * rng.range(0.3, 0.7)),
                colour: Vec3::new(1.0, 0.42, 0.1) * k,
                radius: 16.0,
            });
        }
    }
    row
}

/// A row in a firestorm: every house ablaze, flames standing in its
/// shell from the floor to the broken wall tops.
fn ablaze_row(lot: &Lot) -> Built {
    let mut row = burnt_row_heights(lot, (3.0, 5.0), (7.0, 10.0));
    let rng = &mut Rng::stream(lot.seed, 0xf14e, 3);
    let n = ((lot.size.x / 3.5).round() as usize).max(1);
    for i in 0..n {
        let x = (i as f32 + rng.range(0.2, 0.8)) * lot.size.x / n as f32;
        let k = rng.range(1.0, 2.0);
        row.lights.push(Light {
            pos: Vec3::new(x, rng.range(1.0, 6.5), lot.size.y * rng.range(0.25, 0.75)),
            colour: Vec3::new(1.0, rng.range(0.3, 0.48), 0.08) * k,
            radius: 20.0,
        });
    }
    row
}

/// A row flattened: its houses' walls broken off low, here a stump of
/// gable still up, and a few heaps still smouldering (`share` of them).
fn flattened_row(lot: &Lot, share: f32) -> Built {
    let mut row = burnt_row_heights(lot, (0.4, 1.4), (1.8, 5.5));
    let rng = &mut Rng::stream(lot.seed, 0xf14e, 2);
    if rng.chance(share) {
        row.lights.push(Light {
            pos: Vec3::new(
                lot.size.x * rng.range(0.2, 0.8),
                0.6,
                lot.size.y * rng.range(0.3, 0.7),
            ),
            colour: Vec3::new(1.0, 0.4, 0.1) * rng.range(0.3, 0.6),
            radius: 6.0,
        });
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    use architecture::kinds::District;
    use glam::Vec2;

    #[test]
    fn wartime_builders_produce_expected_geometry_and_fires() {
        let church_lot = Lot {
            size: Kind::Cathedral.need().min,
            seed: 1,
            district: District::Rich,
        };
        let house_lot = Lot {
            size: Vec2::new(16.0, 12.0),
            seed: 2,
            district: District::Market,
        };

        let blitz_church = build_in(War::Blitz, Kind::Cathedral, &church_lot);
        assert!(!blitz_church.stone.indices.is_empty());
        assert!(blitz_church.glass.indices.is_empty(), "gutted cathedral has no glass");
        assert!(!blitz_church.lights.is_empty(), "gutted cathedral burns");

        let firestorm_church = build_in(War::Firestorm, Kind::Cathedral, &church_lot);
        assert!(!firestorm_church.stone.indices.is_empty());
        assert!(!firestorm_church.glass.indices.is_empty(), "ablaze cathedral keeps glass");
        assert!(!firestorm_church.lights.is_empty(), "ablaze cathedral has fires inside");

        let fallen_church = build_in(War::Fallen, Kind::Cathedral, &church_lot);
        assert!(!fallen_church.stone.indices.is_empty());
        assert!(fallen_church.lights.is_empty(), "fallen cathedral lights are out");

        let siege_church = build_in(War::Siege, Kind::Cathedral, &church_lot);
        assert!(!siege_church.stone.indices.is_empty());

        for war in [War::Peace, War::Blitz, War::Siege, War::Fallen, War::Firestorm] {
            let house = build_in(war, Kind::House, &house_lot);
            assert!(!house.stone.indices.is_empty(), "{war:?} house has geometry");
        }

        let _ = (
            super::super::coventry(),
            super::super::cassino(),
            super::super::koeln(),
            super::super::dresden(),
        );
    }
}
