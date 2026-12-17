//! A struck tower, cold and on fire: a small steel-framed office tower
//! (10 storeys, 32 m square, 0.5 m voxels: perimeter columns every metre,
//! a core, composite floors, a façade of spandrel and glass, gypsum
//! shafts, contents) struck by a 60 t airliner with its wing tanks full,
//! and a pool fire on one storey. What a game of a struck tower needs of
//! the engine: the strike alone lets go no block of storeys; a crash
//! lights its fuel; a spill lights under its fireball; a pool fire keeps
//! its storey hot; a fallen tower's rubble comes to rest.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use glam::{IVec2, IVec3, Quat, Vec3};
use voxphys::{BodyId, Kind, Owner, Surface, Surfaces};
use voxphys_matter::{
    Burns, Flows, Gives, Material, MaterialId, Materials, Object, Pose, Thermal, Voxel, Weakens,
};

type Physics = voxphys_systems::Physics<Owner>;

const STEP: f32 = 1.0 / 120.0;
const S: f32 = 0.5;
/// Voxels a metre, a storey (4 m) in voxels.
const N: i32 = 2;
const STOREY: i32 = 8;
const STOREYS: i32 = 10;
/// The tower's half width (voxels): 16 m.
const HALF: i32 = 32;

struct Rows {
    earth: MaterialId,
    perimeter: MaterialId,
    core: MaterialId,
    joint: MaterialId,
    floor: MaterialId,
    spandrel: MaterialId,
    glass: MaterialId,
    gypsum: MaterialId,
    contents: MaterialId,
    kerosene: MaterialId,
    skin: MaterialId,
}

/// The table: steel S275 with its fall with heat (EN 1993-1-2), a
/// composite floor (100 mm of concrete on deck and joists, smeared over
/// its voxel), glass, gypsum board, office contents (420 MJ/m², EN
/// 1991-1-2 Table E.4) as wood, Jet A, the airliner's aluminium.
fn table() -> (Materials, Rows) {
    let mut t = Materials::default();
    let mut add = |m: Material| t.add(m).unwrap();
    let earth = add(Material {
        crush_mpa: 0.0,
        ..Material::solid("earth", 1800.0)
    });
    let steel = add(Material {
        crush_mpa: 275.0,
        modulus_mpa: 210_000.0,
        poisson: 0.3,
        knock_j: 40.0,
        shear_mpa: 159.0,
        thermal: Some(Thermal::STEEL),
        weakens: Weakens::STEEL,
        ..Material::solid("steel", 7850.0)
    });
    let floor = add(Material {
        crush_mpa: 14.0,
        knock_j: 54.0,
        shear_mpa: 6.0,
        modulus_mpa: 30_000.0,
        poisson: 0.2,
        fill: 0.1 / S,
        thermal: Some(Thermal::CONCRETE),
        weakens: Weakens::STEEL,
        ..Material::solid("composite floor", 2300.0)
    });
    let glass = add(Material {
        brittle: true,
        crush_mpa: 50.0,
        knock_j: 12.0,
        bend_mpa: 45.0,
        modulus_mpa: 70_000.0,
        poisson: 0.22,
        thermal: Some(Thermal::GLASS),
        gives: Some(Gives {
            at_c: 300.0,
            latent_j_kg: 0.0,
            into: None,
        }),
        ..Material::solid("glass", 2500.0)
    });
    let gypsum = add(Material {
        brittle: true,
        crush_mpa: 3.0,
        knock_j: 9.0,
        bend_mpa: 4.0,
        thermal: Some(Thermal::GYPSUM),
        ..Material::solid("gypsum board", 1440.0)
    });
    let wood = add(Material {
        crush_mpa: 5.0,
        bend_mpa: 40.0,
        thermal: Some(Thermal::WOOD),
        burns: Some(Burns::WOOD),
        soaks: 0.3,
        ..Material::solid("wood", 450.0)
    });
    let kerosene = add(Material::liquid("jet fuel", 800.0, Flows::KEROSENE));
    let molten = add(Material::liquid(
        "molten aluminium",
        2375.0,
        Flows::MOLTEN_ALUMINIUM,
    ));
    let aluminium = add(Material {
        crush_mpa: 300.0,
        modulus_mpa: 72_000.0,
        poisson: 0.33,
        knock_j: 30.0,
        shear_mpa: 173.0,
        thermal: Some(Thermal::ALUMINIUM),
        gives: Some(Gives {
            at_c: 660.0,
            latent_j_kg: 397e3,
            into: Some(molten),
        }),
        ..Material::solid("aluminium", 2780.0)
    });
    // A perimeter column 0.0046 m² of steel, a core column 0.025 m² (a
    // tall tower's upper storeys' columns).
    let perimeter = t.share(steel, 0.0046 / (S * S)).unwrap();
    let core = t.share(steel, 0.025 / (S * S)).unwrap();
    let spandrel = t.share(steel, 0.01 / S).unwrap();
    let glass = t.share(glass, 0.006 / S).unwrap();
    let gypsum = t.share(gypsum, 0.032 / S).unwrap();
    let contents = t
        .share(wood, (420.0 / (17.5 * 450.0 * S)).min(1.0))
        .unwrap();
    let (skin_voxels, tanks) = airliner_voxels();
    let structure = AIRLINER_KG - 800.0 * tanks.len() as f32 * S.powi(3);
    let skin = t
        .share(
            aluminium,
            structure / (skin_voxels.len() as f32 * S.powi(3) * 2780.0),
        )
        .unwrap();
    let rows = Rows {
        earth,
        perimeter,
        core,
        joint: spandrel,
        floor,
        spandrel,
        glass,
        gypsum,
        contents,
        kerosene,
        skin,
    };
    (t, rows)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Spot {
    Outside,
    Column,
    Facade,
    Core,
    Wall,
    Shaft,
    Contents,
    Floor,
}

/// What the plan holds at `(x, y)` (voxels from the middle).
fn spot(x: i32, y: i32) -> Spot {
    let h = HALF;
    if x < -h || y < -h || x >= h || y >= h {
        return Spot::Outside;
    }
    if x == -h || y == -h || x == h - 1 || y == h - 1 {
        let along = if x == -h || x == h - 1 { y + h } else { x + h };
        return if along.rem_euclid(N) == 0 {
            Spot::Column
        } else {
            Spot::Facade
        };
    }
    // A 12 m core: columns 0.5 m square every 3 m round its edge, four
    // shafts 4 × 4 m in its corners walled in gypsum.
    let c = 6 * N;
    if x >= -c && y >= -c && x < c && y < c {
        let on = |v: i32| (v + c).rem_euclid(6) == 0 || v == c - 1;
        let edge = x == -c || y == -c || x == c - 1 || y == c - 1;
        if edge && on(x) && on(y) {
            return Spot::Core;
        }
        for (x0, y0) in [
            (-c + 1, -c + 1),
            (-c + 1, c - 9),
            (c - 9, -c + 1),
            (c - 9, c - 9),
        ] {
            if x >= x0 && y >= y0 && x < x0 + 8 && y < y0 + 8 {
                let wall = x == x0 || y == y0 || x == x0 + 7 || y == y0 + 7;
                return if wall { Spot::Wall } else { Spot::Shaft };
            }
        }
        return Spot::Floor;
    }
    let four = 4 * N;
    if (x.div_euclid(four) + y.div_euclid(four)).rem_euclid(2) == 0 {
        Spot::Contents
    } else {
        Spot::Floor
    }
}

/// The earth, 2 m deep and 30 m past the faces, and the tower on it.
fn still(rows: &Rows) -> Object {
    let g = HALF + 60;
    Object::from_columns(S, (IVec2::splat(-g), IVec2::splat(g)), |x, y, out| {
        out.push((-4, 0, Voxel::new(rows.earth, 0)));
        let at = spot(x, y);
        if at == Spot::Outside {
            return;
        }
        let v = |m: MaterialId| Voxel::new(m, 0);
        for k in 0..=STOREYS {
            let z = k * STOREY;
            let slab = match at {
                Spot::Column => Some(rows.joint),
                Spot::Core => Some(rows.core),
                Spot::Shaft => None,
                _ => Some(rows.floor),
            };
            if let Some(m) = slab {
                out.push((z, z + 1, v(m)));
            }
            if k == STOREYS {
                break;
            }
            let (lo, hi) = (z + 1, z + STOREY);
            match at {
                Spot::Column => out.push((lo, hi, v(rows.perimeter))),
                Spot::Core => out.push((lo, hi, v(rows.core))),
                Spot::Wall => out.push((lo, hi, v(rows.gypsum))),
                Spot::Facade => {
                    out.push((lo, lo + N, v(rows.spandrel)));
                    out.push((lo + N, hi, v(rows.glass)));
                }
                Spot::Contents => out.push((lo, lo + 1, v(rows.contents))),
                Spot::Floor | Spot::Shaft | Spot::Outside => {}
            }
        }
    })
}

/// The airliner: 60 t with 24 m³ of Jet A in its wings' tanks.
const AIRLINER_KG: f32 = 60_000.0;
const FUEL_M3: f32 = 24.0;
const LENGTH_M: f32 = 36.0;

/// Its voxels in its own frame (nose toward +x, wings along y, the tail
/// at x = 0): a box fuselage 36 m long, 4 m round, one voxel of skin; two
/// wings 14.5 m long, 5 m in chord, 1.5 m deep, their tanks the middle
/// layer inside their skin; a fin. Its skin, then its tanks.
fn airliner_voxels() -> (Vec<IVec3>, Vec<IVec3>) {
    let (mut skin, mut tanks) = (Vec::new(), Vec::new());
    let (len, half) = ((LENGTH_M * N as f32) as i32, 2 * N);
    for x in 0..len {
        for y in -half..half {
            for z in -half..half {
                if y == -half || y == half - 1 || z == -half || z == half - 1 {
                    skin.push(IVec3::new(x, y, z));
                }
            }
        }
    }
    for x in 0..8 {
        for z in half..half + 10 - x {
            skin.push(IVec3::new(x, 0, z));
        }
    }
    let (wing_at, chord, span) = (30, 10, 29);
    let per_wing = (FUEL_M3 / S.powi(3) / 2.0).round() as usize;
    for side in [-1, 1] {
        let mut filled = 0;
        for k in 0..span {
            let y = if side < 0 { -half - 1 - k } else { half + k };
            for x in wing_at..wing_at + chord {
                for z in -2..1 {
                    let p = IVec3::new(x, y, z);
                    let edge = z != -1 || x == wing_at || x == wing_at + chord - 1 || k == span - 1;
                    if !edge && filled < per_wing {
                        filled += 1;
                        tanks.push(p);
                    } else {
                        skin.push(p);
                    }
                }
            }
        }
    }
    (skin, tanks)
}

fn airliner(rows: &Rows) -> Object {
    let mut o = Object::new(S);
    let (skin, tanks) = airliner_voxels();
    for p in skin {
        o.set(p, Some(Voxel::new(rows.skin, 0)));
    }
    for p in tanks {
        o.set(p, Some(Voxel::new(rows.kerosene, 0)));
    }
    o.take_edits();
    o
}

/// The tower stood, in air at `ambient_c`.
fn world(ambient_c: f32) -> (Physics, Rows) {
    let (materials, rows) = table();
    let surface = Surface {
        friction: 0.6,
        restitution: 0.1,
        rolling: 0.0,
    };
    let surfaces = Surfaces {
        rows: vec![surface; materials.len()],
        ..Surfaces::default()
    };
    let mut p = Physics::new(materials, surfaces, (Owner::Still, still(&rows)));
    p.set_air(voxphys_systems::Air {
        ambient_c,
        ..p.air()
    });
    let stand = p.stand();
    assert!(
        stand.over.is_empty(),
        "the tower stands as built: {:?}",
        stand.worst
    );
    (p, rows)
}

/// The airliner 10 m out from the face at −y, level with storey
/// `storey`'s middle, `dx` (m) along the face, flying at it at `speed`.
fn launch(p: &mut Physics, rows: &Rows, (storey, dx): (i32, f32), speed: f32) -> BodyId {
    let face = -(HALF as f32) * S;
    let at = Vec3::new(dx, face - 10.0 - LENGTH_M, storey as f32 * 4.0 + 1.75);
    let turn = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let id = p.add(airliner(rows), Pose::new(at, turn), Kind::Dynamic);
    p.set_velocity(id, Vec3::new(0.0, speed, 0.0), Vec3::ZERO);
    id
}

/// A step and the destruction protocol after it.
fn step(p: &mut Physics) {
    p.step(STEP);
    p.knock_yields(|_| true, Owner::Body);
    p.give_way(|_| true, Owner::Body);
}

/// The bodies over `kg`, (t, z of their middle).
fn big(p: &Physics, kg: f32) -> Vec<(f32, f32)> {
    p.bodies()
        .filter_map(|(id, _)| p.body(id).map(|b| (b.mass().kg, b.middle().z)))
        .filter(|(m, _)| *m > kg)
        .map(|(m, z)| (m / 1e3, z))
        .collect()
}

/// The strike alone, cold: a 60 t airliner at 140 m/s into storey 6 lets
/// go no floor slab and no block of storeys (no body over 100 t) in its
/// first half second. (Real steel-framed towers struck by airliners stood
/// for about an hour, NIST NCSTAR 1: what the strike cuts, the frame
/// round the hole carries.)
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_strike_alone_lets_go_no_block_of_storeys() {
    let mut let_go = Vec::new();
    for dx in [-1.0, -0.93, -0.86] {
        let (mut p, rows) = world(20.0);
        launch(&mut p, &rows, (6, dx), 140.0);
        for i in 1..=60 {
            step(&mut p);
            if i % 12 == 0 {
                let t = i as f32 * STEP;
                println!(
                    "dx {dx}, {t:.2} s: bodies {}, over 100 t {:?}",
                    p.bodies().count(),
                    big(&p, 100e3)
                );
            }
        }
        let big = big(&p, 100e3);
        if !big.is_empty() {
            let_go.push((dx, big));
        }
    }
    assert!(
        let_go.is_empty(),
        "let go by the strike alone (dx, [(t, z)]): {let_go:?}"
    );
}

/// A crash lights its fuel: the airliner's strike at 140 m/s into storey
/// 6, in air at 40 °C, burns some of its spray within 1.5 s, lit by the
/// sparks of its own wreck (metal knocked out hot by the work of its
/// crushing), in at least one of three nearby starts.
#[test]
#[ignore = "open: a spark is a voxel knocked out 200 K over, and the work of crushing spread over a 0.5 m voxel's matter heats it 50 K at most (441 kJ into a column voxel's 18 kg); the work's heat stays in a layer about sqrt(alpha dt) deep in a step, not in the voxel"]
fn a_strike_lights_its_spray() {
    let mut lit = 0;
    for dx in [-1.0, -0.93, -0.86] {
        let (mut p, rows) = world(40.0);
        launch(&mut p, &rows, (6, dx), 140.0);
        for _ in 0..180 {
            step(&mut p);
        }
        let l = p.liquid_ledger(rows.kerosene);
        let burned = l.burned + l.vapour;
        println!(
            "dx {dx}: burned {burned:.3} m3, {} drops, {} flames",
            p.drops().len(),
            p.flames().len()
        );
        lit += usize::from(burned > 0.0);
    }
    assert!(lit > 0, "nothing burned in 1.5 s in any start");
}

/// A pool fire keeps its storey hot: 8 m³ of Jet A poured over storey 6
/// of the tower (its steel bare), lit at 1 s, holds a hot layer over
/// 500 °C 30 s later while it burns (a layer at ~200 °C loses a few MW to
/// its walls and vents, not the 100 MW of fire burning in it).
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_pool_fire_keeps_its_storey_hot() {
    let (mut p, rows) = world(40.0);
    let z = 6.0 * 4.0 + 0.6;
    let spots: Vec<Vec3> = (0..3)
        .flat_map(|i| {
            (0..3).map(move |j| Vec3::new(-9.0 + 9.0 * i as f32, -13.0 + 3.5 * j as f32, z))
        })
        .collect();
    for s in &spots {
        p.pour(Owner::Still, *s, rows.kerosene, 8.0 / 9.0);
    }
    for i in 1..=(30 * 120) {
        step(&mut p);
        if i == 120 {
            for s in &spots {
                p.ignite_at(*s);
            }
        }
        if i % 600 == 0 {
            let power: f32 = p.flames().iter().map(|f| f.power_w).sum();
            let layer = p
                .smoke()
                .iter()
                .map(|c| c.temperature_c)
                .fold(40.0, f32::max);
            println!(
                "{} s: fire {:.0} MW, hottest layer {layer:.0} C",
                i / 120,
                power / 1e6
            );
        }
    }
    let power: f32 = p.flames().iter().map(|f| f.power_w).sum();
    let layer = p
        .smoke()
        .iter()
        .map(|c| c.temperature_c)
        .fold(40.0, f32::max);
    assert!(
        layer > 500.0,
        "the hottest layer {layer:.0} C with {:.0} MW of fire burning",
        power / 1e6
    );
}

/// A fallen tower's rubble comes to rest: storey 2 knocked out whole, the
/// eight storeys over it fall 4 m onto storey 1 and crush; 10 s later
/// most of the pieces still on the earth (not flung off its edge) sleep.
/// (A heap at rest costs nothing a step; one that never sleeps is solved
/// as one island every step.)
#[test]
#[ignore = "open: no piece ever sleeps; 8-14 pieces pressed by the fallen block (2.4 kt) and a slab (205 t) into the rigid earth (their middles under its top) crush on (5-18 yields a step) and move at 1-7 m/s, so the heap's one island is never still"]
fn a_fallen_tower_s_rubble_comes_to_rest() {
    let (mut p, _rows) = world(20.0);
    let still = p.object(Owner::Still).unwrap();
    let mut gone = Vec::new();
    for z in STOREY + 1..2 * STOREY {
        for y in -HALF..HALF {
            for x in -HALF..HALF {
                let q = IVec3::new(x, y, z);
                if still.get(q).is_some() {
                    gone.push(q);
                }
            }
        }
    }
    p.knock(Owner::Still, &gone, Owner::Body);
    for i in 1..=10 * 120 {
        step(&mut p);
        if i % 120 == 0 {
            // (A piece whose middle is under the earth's top, z 0.)
            let under = p
                .bodies()
                .filter_map(|(id, _)| p.body(id))
                .filter(|b| b.middle().z < 0.0 && b.middle().z > -2.0);
            println!(
                "{} s: bodies {}, awake {}, middles in the earth {}",
                i / 120,
                p.bodies().count(),
                p.work().awake,
                under.count()
            );
        }
    }
    let on: Vec<bool> = p
        .bodies()
        .filter_map(|(id, _)| p.body(id))
        .filter(|b| b.middle().z > -5.0)
        .map(|b| b.asleep())
        .collect();
    let asleep = on.iter().filter(|a| **a).count();
    assert!(
        asleep * 10 >= on.len() * 9,
        "{asleep} of {} pieces on the earth asleep",
        on.len()
    );
}

/// A hot core gives: the core columns of storey 6 held at 1,100 °C
/// (S275 keeps 6 % of its cold strength there, EN 1993-1-2 Table 3.1)
/// buckle under the storeys over them, and within 3 s those storeys'
/// core and floors come down (a body over 500 t): the floors cannot hang
/// them from the perimeter, and the gypsum walls of the shafts, which
/// carry nothing but their weight, hold nothing up.
#[test]
#[ignore = "open: the core columns buckle (u 1.9-2.3), the floors round the core bend through, and the core with its four floors hangs from the perimeter as a catenary: each strip's anchors take its pull; a punching core is no strip"]
fn a_hot_core_lets_the_storeys_over_it_down() {
    let (mut p, rows) = world(20.0);
    let still = p.object(Owner::Still).unwrap();
    let mut hot = Vec::new();
    for z in 6 * STOREY + 1..7 * STOREY {
        for y in -HALF..HALF {
            for x in -HALF..HALF {
                let q = IVec3::new(x, y, z);
                if still.get(q).is_some_and(|v| v.material == rows.core) {
                    hot.push(q);
                }
            }
        }
    }
    for q in hot {
        p.set_temperature(Owner::Still, q, Some(1100.0));
    }
    let mut gave = 0;
    for i in 1..=3 * 120 {
        step(&mut p);
        gave += p.gave().len();
        if i % 60 == 0 {
            println!(
                "{:.1} s: gave {gave}, over 100 t (t, z) {:?}",
                i as f32 * STEP,
                big(&p, 100e3)
            );
        }
    }
    let big = big(&p, 500e3);
    assert!(
        !big.is_empty(),
        "nothing over 500 t let go in 3 s (gave {gave})"
    );
}
