//! Liquids' facts (contract §12 T13, T14): films keep their volume and come
//! level, tanks keep their fuel sealed and drain through a hole at the
//! Torricelli rate, and a hollow box floats at its draft.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use glam::{IVec2, IVec3, Quat, Vec3};
use voxphys::{Kind, Owner, Surface, Surfaces};
use voxphys_matter::{Flows, Material, MaterialId, Materials, Object, Pose, Voxel};

type Physics = voxphys_systems::Physics<Owner>;

const DT: f32 = 1.0 / 120.0;
const CONCRETE: MaterialId = MaterialId(0);
const ALUMINIUM: MaterialId = MaterialId(1);
const WATER: MaterialId = MaterialId(2);
const STEEL: MaterialId = MaterialId(3);

fn table() -> Materials {
    let mut m = Materials::default();
    m.add(Material {
        crush_mpa: 30.0,
        knock_j: 40.0,
        ..Material::solid("concrete", 2400.0)
    });
    m.add(Material {
        crush_mpa: 300.0,
        knock_j: 40.0,
        ..Material::solid("aluminium", 2780.0)
    });
    m.add(Material::liquid("water", 1000.0, Flows::WATER));
    m.add(Material {
        crush_mpa: 250.0,
        knock_j: 40.0,
        ..Material::solid("steel", 7850.0)
    });
    m
}

/// A basin of voxels `s` on a slab (its floor's top at nought): `n`
/// voxels square inside, walls `wall` voxels high round it.
fn basin(s: f32, n: i32, wall: i32, m: Materials) -> Physics {
    let ground = Object::from_columns(s, (IVec2::splat(-4), IVec2::splat(n + 4)), |x, y, out| {
        let inside = (0..n).contains(&x) && (0..n).contains(&y);
        let top = if inside { 0 } else { wall };
        out.push((-4, top, Voxel::new(CONCRETE, 0)));
    });
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let surfaces = Surfaces {
        rows: vec![surface; 8],
        ..Surfaces::default()
    };
    Physics::new(m, surfaces, (Owner::Still, ground))
}

fn run(p: &mut Physics, steps: usize) {
    for _ in 0..steps {
        p.step(DT);
        p.knock_yields(|_| true, Owner::Body);
    }
}

/// The surfaces of every film cell (m).
/// Pours `m3` of water spread evenly over the 4 × 4 cells (of 0.25 m) at
/// `(x, y)` (m, their lowest corner).
fn dump(p: &mut Physics, (x, y): (f32, f32), m3: f64) {
    for j in 0..4 {
        for i in 0..4 {
            let at = Vec3::new(
                x + 0.125 + 0.25 * i as f32,
                y + 0.125 + 0.25 * j as f32,
                0.5,
            );
            p.pour(Owner::Still, at, WATER, m3 / 16.0);
        }
    }
}

fn surfaces_of(p: &Physics) -> Vec<f32> {
    p.films(Owner::Still).iter().map(|f| f.top.z).collect()
}

/// T13 (first clause), mass conservation: water poured into a corner of a
/// closed basin is all there after 3 simulated minutes of flowing and
/// lying still, to 1e-9 of it.
#[test]
fn a_closed_basin_keeps_its_volume() {
    let mut p = basin(0.25, 16, 4, table());
    dump(&mut p, (0.0, 0.0), 0.5);
    let mut worst = 0.0f64;
    for minute in 0..3 {
        run(&mut p, 7200);
        let l = p.liquid_ledger(WATER);
        let off = (l.held - 0.5).abs() / 0.5;
        worst = worst.max(off).max(l.imbalance().abs() / 0.5);
        let w = p.matter_work().liquids;
        eprintln!(
            "minute {}: held {:.15} m³, {} cells, off {off:.2e}, last step {} items {:?}",
            minute + 1,
            l.held,
            p.films(Owner::Still).len(),
            w.items,
            w.time
        );
    }
    assert!(worst < 1e-9, "volume off by {worst:e} of it");
}

/// T13 (second clause), hydrostatics: half a cubic metre of water dumped
/// in a corner of a 4 × 4 m basin is level (`max η − min η < 1 mm`) after
/// 300 s, from each of its 4 corners and 2 offsets within it. (The
/// contract's 60 s is revised, A6: a seiche 31 mm deep in a 4 m basin,
/// period about 15 s, decays through the floor's boundary layer at about
/// `√(νω/2)/h` ≈ 0.015 /s, so after 60 s about 40 % of its height is left
/// (`e^(−0.9)`), far from 1 mm. With Manning's friction and the laminar
/// `3νu/h²` the spread is 4.0–5.2 mm at 60 s, 0.74–0.93 mm at 300 s.)
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn water_dumped_in_a_corner_comes_level() {
    const VOL: f64 = 0.5;
    let mut level = 0;
    for i in 0..8 {
        let mut p = basin(0.25, 16, 4, table());
        let off = 0.25 * (i / 4) as f32;
        let (cx, cy) = (
            if i % 2 == 0 { off } else { 3.0 - off },
            if (i / 2) % 2 == 0 { off } else { 3.0 - off },
        );
        dump(&mut p, (cx, cy), VOL);
        for k in 0..5 {
            run(&mut p, 7200);
            let tops = surfaces_of(&p);
            let (lo, hi) = tops
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(*t), b.max(*t)));
            eprintln!(
                "  {} s: spread {:.3} mm, awake items {}",
                60 * (k + 1),
                (hi - lo) * 1e3,
                p.matter_work().liquids.items
            );
        }
        let tops = surfaces_of(&p);
        let (lo, hi) = tops
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(*t), b.max(*t)));
        eprintln!(
            "corner ({cx:.2}, {cy:.2}): {} cells, surface {lo:.5}..{hi:.5} m, spread {:.3} mm",
            tops.len(),
            (hi - lo) * 1e3
        );
        level += usize::from(tops.len() == 256 && hi - lo < 1e-3);
    }
    assert_eq!(level, 8, "{level} of 8 level");
}

/// A tank: an aluminium skin one voxel thick round water, `x` × `y` × `z`
/// voxels outside, `hole` (if any) knocked out of the skin.
fn tank(s: f32, (x, y, z): (i32, i32, i32), hole: Option<IVec3>) -> Object {
    let mut o = Object::new(s);
    for k in 0..z {
        for j in 0..y {
            for i in 0..x {
                let skin = i == 0 || j == 0 || k == 0 || i == x - 1 || j == y - 1 || k == z - 1;
                let row = if skin { ALUMINIUM } else { WATER };
                o.set(IVec3::new(i, j, k), Some(Voxel::new(row, 0)));
            }
        }
    }
    if let Some(h) = hole {
        o.set(h, None);
    }
    o
}

fn water_voxels(p: &Physics, owner: Owner) -> usize {
    p.object(owner).map_or(0, |o| {
        o.voxels().filter(|(_, v)| v.material == WATER).count()
    })
}

/// T13 (third clause), a sealed tank keeps its liquid: a tank of water
/// voxels thrown tumbling onto the ground loses none of it and makes no
/// drop, 16 of 16 over its spin and where it lands.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_sealed_tank_tumbled_loses_nothing() {
    let mut kept = 0;
    for i in 0..16 {
        let mut p = basin(0.1, 64, 0, table());
        let turn = Quat::from_rotation_y(0.2 * i as f32);
        let id = p.add(
            tank(0.1, (12, 8, 6), None),
            Pose::new(Vec3::new(2.0 + 0.013 * i as f32, 3.0, 1.5), turn),
            Kind::Dynamic,
        );
        p.set_velocity(
            id,
            Vec3::new(2.0, 0.5, 0.0),
            Vec3::new(3.0, 5.0 - 0.5 * i as f32, 1.0),
        );
        let before = water_voxels(&p, Owner::Body(id));
        let mut flew = 0;
        for _ in 0..480 {
            run(&mut p, 1);
            flew += p.drops().len();
        }
        let after = water_voxels(&p, Owner::Body(id));
        let l = p.liquid_ledger(WATER);
        eprintln!(
            "spin {i}: {before} → {after} voxels, drops seen {flew}, imbalance {:e}",
            l.imbalance()
        );
        kept += usize::from(after == before && flew == 0 && l.imbalance().abs() < 1e-9);
    }
    assert_eq!(kept, 16, "{kept} of 16 kept their water");
}

/// T13 (fourth clause), Torricelli: a tank of water 2 m deep drains through
/// a hole of one voxel in its side at its foot at `C A √(2 g h)`, `C`
/// within 0.5 to 0.8, over its first 2 s.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_tank_drains_through_a_hole_at_torricellis_rate() {
    let s = 0.1;
    let mut p = basin(s, 64, 0, table());
    // (12 × 12 × 22 outside: water 10 × 10 × 20 voxels, 2 m deep; the
    // hole in the skin beside the lowest water.)
    let hole = IVec3::new(11, 6, 1);
    let id = p.add(
        tank(s, (12, 12, 22), Some(hole)),
        Pose::new(Vec3::new(2.0, 2.0, 0.05), Quat::IDENTITY),
        Kind::Kinematic,
    );
    let before = water_voxels(&p, Owner::Body(id)) as f64 * 1e-3;
    let t = 2.0;
    run(&mut p, (t / DT) as usize);
    let after = water_voxels(&p, Owner::Body(id)) as f64 * 1e-3;
    let drained = before - after;
    // (The surface falls by the drained volume over its 1 m²; the hole's
    // middle is 0.15 m up the tank, the water's top 2.1 m.)
    let h = |v: f64| (0.1 + v / 1.0) - 0.15;
    let mean = 0.5 * ((2.0 * 9.80665 * h(before)).sqrt() + (2.0 * 9.80665 * h(after)).sqrt());
    let c = drained / (1e-2 * mean * f64::from(t));
    eprintln!("drained {drained:.4} m³ in {t} s: C = {c:.3}");
    assert!((0.5..=0.8).contains(&c), "C = {c}");
    let l = p.liquid_ledger(WATER);
    assert!(
        l.imbalance().abs() < 1e-9 * l.poured,
        "imbalance {:e}",
        l.imbalance()
    );
}

/// A box of steel voxels `s` a side, `n` × `n` × `h` outside, hollow (a
/// skin one voxel thick, sealed) or solid, of row `row`.
fn steel_box(s: f32, (n, h): (i32, i32), hollow: bool, row: MaterialId) -> Object {
    let mut o = Object::new(s);
    for k in 0..h {
        for j in 0..n {
            for i in 0..n {
                let skin = i == 0 || j == 0 || k == 0 || i == n - 1 || j == n - 1 || k == h - 1;
                if skin || !hollow {
                    o.set(IVec3::new(i, j, k), Some(Voxel::new(row, 0)));
                }
            }
        }
    }
    o
}

/// T14, Archimedes: a sealed hollow steel box of mean density 400 kg/m³
/// put in water floats at the draft `m / (ρ_w A)` (±1 voxel), coming to
/// rest, 15 of 16 over where it is put; a solid steel block sinks to the
/// floor, 16 of 16.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_hollow_box_floats_at_its_draft_and_a_block_sinks() {
    const N: usize = 16;
    let s = 0.1;
    let mut m = table();
    // (A 1 × 1 × 0.5 m box of 308 skin voxels weighing 200 kg: its steel
    // smeared to 649 kg/m³.)
    let shell = m.share(STEEL, 200.0 / (0.308 * 7850.0)).unwrap();
    let (mut floated, mut sank) = (0, 0);
    for i in 0..N {
        let mut p = basin(s, 30, 10, m.clone());
        // (0.6 m of water, laid over the whole basin.)
        for j in 0..30 {
            for i in 0..30 {
                let at = Vec3::new(0.05 + 0.1 * i as f32, 0.05 + 0.1 * j as f32, 0.5);
                p.pour(Owner::Still, at, WATER, 0.6 * 0.01);
            }
        }
        run(&mut p, 1200);
        let at = Vec3::new(1.0 + 0.01 * i as f32, 1.0, 0.65 + 0.005 * i as f32);
        let id = p.add(
            steel_box(s, (10, 5), true, shell),
            Pose::new(at, Quat::IDENTITY),
            Kind::Dynamic,
        );
        let block = p.add(
            steel_box(s, (3, 3), false, STEEL),
            Pose::new(Vec3::new(2.3, 2.3, 0.7), Quat::IDENTITY),
            Kind::Dynamic,
        );
        run(&mut p, 3600);
        let eta = p.films(Owner::Still).iter().map(|f| f.top.z).sum::<f32>()
            / p.films(Owner::Still).len().max(1) as f32;
        let b = p.body(id).unwrap();
        let bottom = b.pose().at.z;
        let draft = eta - bottom;
        let mass = b.mass().kg;
        let want = mass / (1000.0 * 1.0);
        let rest = b.linear().length() < 0.05;
        let low = p.body(block).unwrap().pose().at.z;
        eprintln!(
            "start {i}: η {eta:.3}, draft {draft:.3} m (want {want:.3}), v {:.3?}, block foot {low:.3}, cells {}",
            b.linear(),
            p.films(Owner::Still).len()
        );
        floated += usize::from((draft - want).abs() <= s && rest);
        sank += usize::from(low < 0.05);
    }
    assert!(floated >= 15, "{floated} of 16 floated at their draft");
    assert_eq!(sank, 16, "{sank} of 16 blocks sank");
}

/// §7.6, the first law with water's latent heat: a litre of water poured
/// on a steel floor at 400 °C takes the floor's heat by conduction, boils
/// off whole, each kilogram taking `c (100 − 20) + L` with it (0.1 %), and the
/// steel is the cooler for it; the energy books balance at every second to
/// 1e-5 of the heat the floor held (its temperatures are f32: the books
/// wander by that much with no water at all).
#[test]
fn water_on_hot_steel_boils_off_and_cools_it() {
    let mut m = table();
    let hot = m
        .add(Material {
            crush_mpa: 250.0,
            knock_j: 40.0,
            thermal: Some(voxphys_matter::Thermal::STEEL),
            ..Material::solid("hot steel", 7850.0)
        })
        .unwrap();
    let ground = Object::from_columns(0.25, (IVec2::splat(-1), IVec2::splat(5)), |x, y, out| {
        let inside = (0..4).contains(&x) && (0..4).contains(&y);
        out.push((-2, if inside { 0 } else { 1 }, Voxel::new(hot, 0)));
    });
    let surfaces = Surfaces {
        rows: vec![
            Surface {
                friction: 0.6,
                restitution: 0.0,
                rolling: 0.0
            };
            8
        ],
        ..Surfaces::default()
    };
    let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
    let floor: Vec<IVec3> = (0..4)
        .flat_map(|y| (0..4).map(move |x| IVec3::new(x, y, -1)))
        .collect();
    for v in &floor {
        p.set_temperature(Owner::Still, *v, Some(400.0));
    }
    run(&mut p, 12);
    for v in &floor {
        p.set_temperature(Owner::Still, *v, None);
    }
    let steel_before: f32 = floor
        .iter()
        .map(|v| p.temperature(Owner::Still, *v))
        .sum::<f32>();
    let (heat_before, litre) = (p.ledger(), 1e-3);
    // (What the books leave out before the water, the holds' writes.)
    let base = heat_before.imbalance(0.0);
    for j in 0..4 {
        for i in 0..4 {
            let at = Vec3::new(0.125 + 0.25 * i as f32, 0.125 + 0.25 * j as f32, 0.3);
            p.pour(Owner::Still, at, WATER, litre / 16.0);
        }
    }
    let mut worst = 0.0f64;
    for _ in 0..90 {
        run(&mut p, 120);
        let l = p.ledger();
        worst = worst.max((l.imbalance(0.0) - base).abs());
    }
    let water = p.liquid_ledger(WATER);
    let heat = p.ledger();
    let boiled_j = heat.boiled - heat_before.boiled;
    let expected = 1000.0 * litre * (4186.0 * 80.0 + 2.26e6);
    let steel_after: f32 = floor
        .iter()
        .map(|v| p.temperature(Owner::Still, *v))
        .sum::<f32>();
    eprintln!(
        "boiled {:.6e} m³ (held {:.3e}), {boiled_j:.6e} J of {expected:.6e}, worst imbalance \
         {worst:.3e} J, floor mean {:.1} -> {:.1} °C",
        water.boiled,
        water.held,
        steel_before / 16.0,
        steel_after / 16.0,
    );
    assert!(
        (water.boiled - litre).abs() < 1e-9 * litre,
        "all boiled: {}",
        water.boiled
    );
    assert!(
        water.imbalance().abs() < 1e-12,
        "volume books: {}",
        water.imbalance()
    );
    // (The last of it leaves superheated by what one tick gave it.)
    assert!(
        (boiled_j - expected).abs() < 1e-3 * expected,
        "heat boiled: {boiled_j}"
    );
    assert!(worst < 1e-5 * heat_before.stored, "energy books: {worst}");
    assert!(steel_after < steel_before - 16.0, "the floor cooled");
}

/// §7.5, mass conservation: a steel block let down into a pool comes to
/// rest on its floor and squeezes out the water under it, into the cells
/// round it (under 1 % of a cell's worth left under it), every drop kept to
/// 1e-9; over nearby starts (15 of 16).
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_block_at_rest_in_a_pool_squeezes_it_out() {
    const N: usize = 16;
    let mut held = 0;
    for i in 0..N {
        let mut p = basin(0.25, 16, 4, table());
        for y in 0..16 {
            for x in 0..16 {
                let at = Vec3::new(0.125 + 0.25 * x as f32, 0.125 + 0.25 * y as f32, 0.5);
                p.pour(Owner::Still, at, WATER, 0.5 / 256.0);
            }
        }
        run(&mut p, 600);
        // (A 1 m block over the middle of the basin.)
        let at = Vec3::new(
            1.5 + 0.01 * i as f32,
            1.5 - 0.007 * i as f32,
            0.1 + 0.01 * i as f32,
        );
        let id = p.add(
            steel_box(0.25, (4, 4), false, STEEL),
            Pose::new(at, Quat::IDENTITY),
            Kind::Dynamic,
        );
        let mut slept = false;
        for _ in 0..40 {
            run(&mut p, 120);
            slept |= p.body(id).is_some_and(|b| b.asleep());
        }
        let b = p.body(id).unwrap();
        let (lo, hi) = (b.pose().at, b.pose().at + Vec3::splat(1.0));
        let under: f64 = p
            .films(Owner::Still)
            .iter()
            .filter(|f| {
                f.top.x > lo.x + 0.1
                    && f.top.x < hi.x - 0.1
                    && f.top.y > lo.y + 0.1
                    && f.top.y < hi.y - 0.1
            })
            .map(|f| f64::from(f.depth_m) * 0.0625)
            .sum();
        let l = p.liquid_ledger(WATER);
        let cell = 0.5 / 256.0;
        eprintln!(
            "start {i}: slept {slept}, under the block {under:.3e} m³ (a cell's worth {cell:.3e})"
        );
        assert!(l.imbalance().abs() < 1e-9 * 0.5, "books: {}", l.imbalance());
        assert!((l.held - 0.5).abs() < 1e-9 * 0.5, "kept: {}", l.held);
        held += usize::from(slept && under < 0.01 * cell);
    }
    assert!(held >= 15, "{held} of 16 squeezed out");
}

/// A basin of 0.25 m voxels split by a concrete wall `layers` high, two
/// thick, across its middle (y 7 and 8), and a metre of water on its low
/// half: the wall laid first, or laid on the wet floor once the water has
/// spread over it. Gives what came past the wall in 15 s, from a second
/// after it stood whole (m³).
fn past_a_wall(first: bool, gap: Option<f32>) -> f64 {
    let wall: Vec<_> = (0..16)
        .flat_map(|x| (7..9).flat_map(move |y| (0..8).map(move |z| IVec3::new(x, y, z))))
        .map(|p| (p, Some(Voxel::new(CONCRETE, 0))))
        .collect();
    let mut p = basin(0.25, 16, 12, table());
    if first {
        p.edit(Owner::Still, &wall);
    }
    for x in 0..16 {
        for y in 0..7 {
            let at = Vec3::new(0.25 * x as f32 + 0.125, 0.25 * y as f32 + 0.125, 0.5);
            p.pour(Owner::Still, at, WATER, 4.0 * 1.75 / 112.0);
        }
    }
    if !first {
        run(&mut p, 60);
        p.edit(Owner::Still, &wall);
    }
    if let Some(seconds) = gap {
        // (A hole through its foot, then the hole filled again.)
        let hole = [IVec3::new(8, 7, 0), IVec3::new(8, 8, 0)];
        p.edit(Owner::Still, &hole.map(|h| (h, None)));
        run(&mut p, (seconds / DT) as usize);
        p.edit(
            Owner::Still,
            &hole.map(|h| (h, Some(Voxel::new(CONCRETE, 0)))),
        );
    }
    let past = |p: &Physics| -> f64 {
        p.films(Owner::Still)
            .iter()
            .filter(|f| f.cell.y >= 9)
            .map(|f| f64::from(f.depth_m) * 0.0625)
            .sum()
    };
    run(&mut p, 120);
    let settled = past(&p);
    run(&mut p, 1800);
    let l = p.liquid_ledger(WATER);
    assert!(l.imbalance().abs() < 1e-6, "books: {}", l.imbalance());
    past(&p) - settled
}

/// A wall laid on wet ground holds the water as one laid on dry ground
/// does: what it covers goes to the water beside it, none under it.
#[test]
fn a_wall_laid_over_a_film_holds_the_water() {
    assert!(past_a_wall(true, None) < 1e-6);
    let past = past_a_wall(false, None);
    assert!(past < 1e-3, "{past:.4} m³ went past the wall");
}

/// A hole through a wall let the water through; filled again, it stops it.
#[test]
fn a_hole_filled_again_stops_the_flow() {
    let more = past_a_wall(true, Some(2.0));
    assert!(
        more < 1e-3,
        "{more:.4} m³ more came through the filled hole"
    );
}

/// Matter laid on a film moves the film out from under it, whether the
/// film was flowing or long still.
#[test]
fn a_still_film_under_new_matter_moves_out() {
    let mut p = basin(0.25, 8, 4, table());
    dump(&mut p, (0.5, 0.5), 0.05);
    run(&mut p, 1200);
    let covered = IVec3::new(3, 3, 0);
    p.edit(Owner::Still, &[(covered, Some(Voxel::new(CONCRETE, 0)))]);
    run(&mut p, 120);
    let under = p
        .films(Owner::Still)
        .into_iter()
        .filter(|f| f.cell == covered - IVec3::Z);
    assert_eq!(under.count(), 0, "a film lies under the new matter");
    let l = p.liquid_ledger(WATER);
    assert!((l.held - 0.05).abs() < 1e-9, "kept: {}", l.held);
}

/// The thin front of a spill that reaches a trench falls in: no film holds
/// at the lip of a step down.
#[test]
fn a_thin_front_falls_into_a_trench() {
    let mut p = basin(0.25, 24, 4, table());
    let cut: Vec<_> = (0..24)
        .flat_map(|x| (14..16).flat_map(move |y| (-3..0).map(move |z| (IVec3::new(x, y, z), None))))
        .collect();
    p.edit(Owner::Still, &cut);
    dump(&mut p, (2.0, 2.5), 0.02);
    run(&mut p, 2400);
    let fell = p
        .films(Owner::Still)
        .iter()
        .filter(|f| f.cell.z < -1)
        .count();
    assert!(fell > 0, "no water in the trench");
    assert!(p.liquid_ledger(WATER).imbalance().abs() < 1e-9);
}

/// A pump takes water off a cell, and the books say so; what was left
/// flows in to where it was.
#[test]
fn a_pump_takes_a_film_away() {
    let mut p = basin(0.25, 8, 4, table());
    dump(&mut p, (0.5, 0.5), 0.2);
    run(&mut p, 600);
    let taken = p.take_film(Owner::Still, IVec3::new(3, 3, -1), 0.001);
    assert_eq!(taken, vec![(WATER, 0.001)]);
    run(&mut p, 240);
    let l = p.liquid_ledger(WATER);
    assert!(
        (l.held - 0.199).abs() < 1e-9 && l.imbalance().abs() < 1e-9,
        "{l:?}"
    );
    let depth = |p: &Physics, c: IVec3| {
        p.films(Owner::Still)
            .iter()
            .find(|f| f.cell == c)
            .unwrap()
            .depth_m
    };
    let (at, far) = (
        depth(&p, IVec3::new(3, 3, -1)),
        depth(&p, IVec3::new(6, 6, -1)),
    );
    assert!((at - far).abs() < 5e-3, "not level: {at} and {far}");
}

/// A heavy dynamic wall across a basin, water behind it: the water past it
/// after `seconds` (m³), and the wall's movement along the flow (m).
fn past_a_body(kind: Kind, barrier: bool, seconds: usize) -> (f64, f32) {
    let s = 0.25;
    let mut p = basin(s, 32, 16, table());
    let mut wall = Object::new(s);
    for y in 0..32 {
        for x in 0..2 {
            for z in 0..8 {
                wall.set(IVec3::new(x, y, z), Some(Voxel::new(STEEL, 0)));
            }
        }
    }
    let id = p.add(
        wall,
        Pose::new(Vec3::new(4.0, 0.0, 0.002), Quat::IDENTITY),
        kind,
    );
    p.set_barrier(id, barrier);
    run(&mut p, 60);
    for j in 0..32 {
        for i in 0..16 {
            let at = Vec3::new(0.125 + 0.25 * i as f32, 0.125 + 0.25 * j as f32, 0.5);
            p.pour(Owner::Still, at, WATER, 0.0625 * 0.5);
        }
    }
    let start = p.body(id).unwrap().middle().x;
    run(&mut p, seconds * 120);
    let past: f64 = p
        .films(Owner::Still)
        .iter()
        .filter(|f| f.cell.x >= 18)
        .map(|f| f64::from(f.depth_m) * 0.0625)
        .sum();
    (past, p.body(id).unwrap().middle().x - start)
}

/// A moving body that is a barrier dams the film as still matter does; one
/// that is not lets it by (only a body asleep blocks the cells it fills).
#[test]
fn a_dynamic_barrier_dams_a_film() {
    let (leak, _) = past_a_body(Kind::Kinematic, false, 8);
    let (past, moved) = past_a_body(Kind::Dynamic, true, 8);
    assert!(leak > 1.0, "{leak:.2} m3 past a wall that is no barrier");
    assert!(past < 0.01, "{past:.3} m3 past the barrier");
    assert!(moved.abs() < 0.1, "the wall moved {moved:.2} m");
}

/// Lifted out of the way, a barrier lets the water go.
#[test]
fn water_goes_when_a_barrier_is_lifted() {
    let s = 0.25;
    let mut p = basin(s, 32, 16, table());
    let mut gate = Object::new(s);
    for y in 0..32 {
        for z in 0..8 {
            gate.set(IVec3::new(0, y, z), Some(Voxel::new(STEEL, 0)));
        }
    }
    let shut = Pose::new(Vec3::new(4.0, 0.0, 0.0), Quat::IDENTITY);
    let id = p.add(gate, shut, Kind::Kinematic);
    p.set_barrier(id, true);
    for j in 0..32 {
        for i in 0..16 {
            let at = Vec3::new(0.125 + 0.25 * i as f32, 0.125 + 0.25 * j as f32, 0.5);
            p.pour(Owner::Still, at, WATER, 0.0625 * 0.5);
        }
    }
    run(&mut p, 240);
    let past = |p: &Physics| {
        p.films(Owner::Still)
            .iter()
            .filter(|f| f.cell.x > 16)
            .count()
    };
    assert_eq!(past(&p), 0, "the shut gate leaks");
    p.set_velocity(id, Vec3::Z * 2.0, Vec3::ZERO);
    run(&mut p, 240);
    assert!(
        past(&p) > 100,
        "{} cells wet past the lifted gate",
        past(&p)
    );
}

/// A tray of `s` voxels as a kinematic body over the slab, its rim two
/// high: its id, and water poured on it from above.
fn tray_with_water(keeps: bool) -> (Physics, voxphys::BodyId) {
    let s = 0.25;
    let mut p = basin(s, 32, 0, table());
    let mut tray = Object::new(s);
    for y in 0..8 {
        for x in 0..8 {
            tray.set(IVec3::new(x, y, 0), Some(Voxel::new(STEEL, 0)));
            if x == 0 || y == 0 || x == 7 || y == 7 {
                tray.set(IVec3::new(x, y, 1), Some(Voxel::new(STEEL, 0)));
                tray.set(IVec3::new(x, y, 2), Some(Voxel::new(STEEL, 0)));
            }
        }
    }
    let id = p.add(
        tray,
        Pose::new(Vec3::new(1.0, 1.0, 1.0), Quat::IDENTITY),
        Kind::Kinematic,
    );
    p.set_keeps_films(id, keeps);
    for i in 0..120 {
        let at = Vec3::new(2.0 + 0.1 * (i % 5) as f32, 2.0 + 0.1 * (i % 3) as f32, 2.5);
        p.spray((at, Vec3::ZERO), WATER, 0.001, 20.0);
        p.step(DT);
    }
    run(&mut p, 240);
    (p, id)
}

/// A moving body told to keeps what lands on it, carries it, and sheds it
/// when it tips; a body not told lets it run off.
#[test]
fn a_keeping_body_carries_its_film_and_sheds_it_tipped() {
    let (_, id) = tray_with_water(false);
    let (plain, _) = tray_with_water(false);
    assert!(plain.films(Owner::Body(id)).is_empty());
    let (mut p, id) = tray_with_water(true);
    let held = |p: &Physics| -> f64 {
        p.films(Owner::Body(id))
            .iter()
            .map(|f| f64::from(f.depth_m) * 0.0625)
            .sum()
    };
    assert!(held(&p) > 0.1, "{:.3} m3 on the tray", held(&p));
    let before = held(&p);
    p.set_velocity(id, Vec3::X * 3.0, Vec3::ZERO);
    run(&mut p, 120);
    assert!(
        held(&p) > 0.9 * before,
        "{:.3} m3 left of {before:.3}",
        held(&p)
    );
    let at = p.films(Owner::Body(id))[0].top;
    assert!(at.x > 3.5, "the film is at {at}");
    p.set_velocity(id, Vec3::ZERO, Vec3::X * 2.0);
    run(&mut p, 60);
    assert!(
        held(&p) == 0.0,
        "{:.3} m3 left on the tipped tray",
        held(&p)
    );
    run(&mut p, 240);
    let down: f64 = p
        .films(Owner::Still)
        .iter()
        .map(|f| f64::from(f.depth_m) * 0.0625)
        .sum();
    assert!(
        down > 0.5 * before,
        "{down:.3} m3 reached the floor of {before:.3}"
    );
}

/// A drip falls as a drop does, not as a thin cloud: a hundredth of a millilitre let go
/// 10 m up land in under 2.5 s (a 3 mm drop's terminal speed is 8 m/s).
#[test]
fn a_drip_falls_as_a_drop() {
    let mut p = basin(0.25, 8, 0, table());
    p.spray((Vec3::new(1.0, 1.0, 10.0), Vec3::ZERO), WATER, 1e-8, 15.0);
    run(&mut p, 300);
    assert!(
        p.drops().is_empty(),
        "still at {:?}",
        p.drops().first().map(|d| d.at.z)
    );
}
