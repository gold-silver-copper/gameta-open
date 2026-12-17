//! What the matter carries: the load solve against statics and plate
//! theory. A linear solve, judged in one run.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use glam::{IVec3, Quat, Vec2, Vec3};
use voxphys::{Kind, Owner, Rates, Surface, Surfaces};
use voxphys_matter::{Material, MaterialId, Materials, Object, Pose, Thermal, Voxel, Weakens};

type Physics = voxphys_systems::Physics<Owner>;

const STEP: f32 = 1.0 / 120.0;
const G: f64 = 9.80665;
/// Voxels (and cells: one voxel each at 0.5 m) a side (m).
const S: f32 = 0.5;
/// The slab's level: the supports run from the ground (z 0, held below
/// its lowest brick layer, z 8) up to it.
const TOP: i32 = 10;
/// The first voxel up not held (the ground is z 0 to 7, in no stack).
const GROUND: i32 = 8;

fn surfaces(n: usize) -> Surfaces {
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    Surfaces {
        rows: vec![surface; n],
        ..Surfaces::default()
    }
}

/// A steel support row and a concrete slab row (brittle: it snaps bent at
/// `bend_mpa`).
fn rows(bend_mpa: f32) -> (Materials, MaterialId, MaterialId) {
    let mut m = Materials::default();
    let steel = m
        .add(Material {
            crush_mpa: 275.0,
            shear_mpa: 159.0,
            modulus_mpa: 210_000.0,
            ..Material::solid("steel", 7850.0)
        })
        .unwrap();
    let slab = m
        .add(Material {
            brittle: true,
            crush_mpa: 30.0,
            knock_j: 54.0,
            shear_mpa: 30.0,
            bend_mpa,
            modulus_mpa: 30_000.0,
            ..Material::solid("concrete", 2400.0)
        })
        .unwrap();
    (m, steel, slab)
}

/// One voxel's weight of `row` (N).
fn weight(m: &Materials, row: MaterialId) -> f64 {
    f64::from(m.get(row).unwrap().voxel_density()) * f64::from(S).powi(3) * G
}

/// Still matter: a support of `steel` under each of `supports` (x, y) from
/// the ground to the slab, and a slab of `slab` one voxel deep over every
/// (x, y) of `plan`.
fn world(
    (m, steel, slab): (Materials, MaterialId, MaterialId),
    supports: &[(i32, i32)],
    plan: impl Iterator<Item = (i32, i32)>,
) -> Physics {
    let mut o = Object::new(S);
    for (x, y) in supports {
        for z in 0..TOP {
            o.set(IVec3::new(*x, *y, z), Some(Voxel::new(steel, 0)));
        }
    }
    for (x, y) in plan {
        o.set(IVec3::new(x, y, TOP), Some(Voxel::new(slab, 0)));
    }
    Physics::new(m, surfaces(2), (Owner::Still, o))
}

fn within(got: f64, want: f64, band: f64, what: &str) {
    let off = (got - want).abs() / want.abs();
    println!(
        "{what}: {got:.1} against {want:.1} ({:.3} % off)",
        off * 100.0
    );
    assert!(
        off <= band,
        "{what}: {got:.1} against {want:.1} ({:.2} % off, band {:.0} %)",
        off * 100.0,
        band * 100.0
    );
}

/// T7 (first clause), beam statics: a strip on two supports, under its own
/// weight `w`, has `M = w L²/8` at its middle, `L` the span between the
/// supports' middles.
#[test]
fn a_strip_on_two_supports_carries_its_simple_moment() {
    let rows = rows(4.0);
    let w = weight(&rows.0, rows.2) / f64::from(S);
    let n = 21;
    let mut p = world(rows, &[(0, 0), (n + 1, 0)], (0..=n + 1).map(|x| (x, 0)));
    let stand = p.stand();
    assert!(stand.unconverged.is_empty() && stand.skipped.is_empty());
    let span = f64::from(n + 1) * f64::from(S);
    let mid = p
        .carries(Owner::Still, IVec3::new(n / 2 + 1, 0, TOP))
        .unwrap();
    within(
        f64::from(mid.moment_nm),
        w * span * span / 8.0,
        0.02,
        "midspan moment",
    );
    let end = p.carries(Owner::Still, IVec3::new(1, 0, TOP)).unwrap();
    within(
        f64::from(end.shear_n),
        w * (span - f64::from(S)) / 2.0,
        0.02,
        "the shear at a support",
    );
}

/// T7 (second clause), Timoshenko & Woinowsky-Krieger (Navier's
/// solution): a square plate simply supported on four sides, under its
/// own weight `q`, has the moment sum `(M_x + M_y)/(1 + ν) = 0.0737 q a²`
/// at its middle (ν = 0.3), here over a strip a cell wide.
#[test]
fn a_square_plate_on_four_sides_carries_navier_moment_sum() {
    let rows = rows(4.0);
    let q = weight(&rows.0, rows.2) / f64::from(S * S);
    let n = 15;
    let edge = |x: i32, y: i32| x == 0 || y == 0 || x == n + 1 || y == n + 1;
    let all: Vec<(i32, i32)> = (0..=n + 1)
        .flat_map(|y| (0..=n + 1).map(move |x| (x, y)))
        .collect();
    let walls: Vec<(i32, i32)> = all.iter().copied().filter(|(x, y)| edge(*x, *y)).collect();
    let mut p = world(rows, &walls, all.into_iter());
    p.stand();
    let a = f64::from(n + 1) * f64::from(S);
    let mid = p
        .carries(Owner::Still, IVec3::new(n / 2 + 1, n / 2 + 1, TOP))
        .unwrap();
    within(
        f64::from(mid.moment_nm),
        0.0737 * q * a * a * f64::from(S),
        0.05,
        "moment sum at the middle",
    );
}

/// T7 (third and fourth clauses), equilibrium: a slab on a 3 × 3 grid of
/// columns, reaching half a bay past the outer ones (so each column's
/// share of the plan is one bay square), puts its tributary weight on
/// every column; with a corner column taken out, the rest carry it all,
/// and none fails where each has the strength to spare.
#[test]
fn a_grid_of_columns_carries_its_tributary_weight() {
    let rows = rows(4.0);
    let (wc, ws) = (weight(&rows.0, rows.1), weight(&rows.0, rows.2));
    let bay = 7;
    let columns: Vec<(i32, i32)> = (0..3)
        .flat_map(|j| (0..3).map(move |i| (i * bay, j * bay)))
        .collect();
    let plan = || (-3..3 * bay - 3).flat_map(|y| (-3..3 * bay - 3).map(move |x| (x, y)));
    let total = f64::from(9 * bay * bay) * ws + 9.0 * f64::from(TOP - GROUND) * wc;
    let mut p = world(rows.clone(), &columns, plan());
    p.stand();
    for (x, y) in &columns {
        let foot = p.carries(Owner::Still, IVec3::new(*x, *y, GROUND)).unwrap();
        within(
            f64::from(foot.axial_n),
            total / 9.0,
            0.01,
            "a column's tributary weight",
        );
    }
    let mut p = world(rows, &columns[1..], plan());
    let stand = p.stand();
    let carried: f64 = columns[1..]
        .iter()
        .map(|(x, y)| {
            f64::from(
                p.carries(Owner::Still, IVec3::new(*x, *y, GROUND))
                    .unwrap()
                    .axial_n,
            )
        })
        .sum();
    within(
        carried,
        total - f64::from(TOP - GROUND) * wc,
        0.01,
        "what the eight columns left carry",
    );
    assert!(
        stand.worst.unwrap().2 < 1.0,
        "none fails: {:?}",
        stand.worst
    );
    assert!(p.give_way(|_| true, Owner::Body).is_empty());
}

/// T8, statics: an overloaded cantilever crumbles from its tip until the
/// stub that holds is left, `√(2 M_cap / w)` long (±1 cell), `M_cap` its
/// slab's elastic moment (`bend · s t²/6`, `t` its depth).
#[test]
fn an_overloaded_cantilever_leaves_the_stub_that_holds() {
    let bend_mpa = 3.5;
    let rows = rows(bend_mpa);
    let w = weight(&rows.0, rows.2) / f64::from(S);
    let cap = f64::from(bend_mpa) * 1e6 * f64::from(S).powi(3) / 6.0;
    let reach = 24;
    let mut p = world(rows, &[(0, 0)], (0..=reach).map(|x| (x, 0)));
    let stand = p.stand();
    assert!(
        !stand.over.is_empty(),
        "the overload is found while loading"
    );
    let mut quiet = 0;
    for _ in 0..2000 {
        p.step(STEP);
        let made = p.give_way(|_| true, Owner::Body);
        quiet = if made.is_empty() { quiet + 1 } else { 0 };
        for id in made {
            p.remove(id);
        }
        if quiet > 60 {
            break;
        }
    }
    let still = p.object(Owner::Still).unwrap();
    let stub = (1..=reach)
        .take_while(|x| still.get(IVec3::new(*x, 0, TOP)).is_some())
        .count();
    let want = (2.0 * cap / w).sqrt() / f64::from(S);
    println!("stub {stub} cells against {want:.2}");
    assert!(
        (stub as f64 - want).abs() <= 1.0,
        "stub {stub} cells against {want:.2}"
    );
    assert_eq!(
        p.object(Owner::Still).unwrap().len() as i32,
        TOP + 1 + stub as i32
    );
}

/// A column of `row` `h` voxels tall on rigid ground (40 m square), under
/// one voxel of a row weighing `load` (N) that carries nothing; each column
/// voxel held at `hot_c` (°C), if given.
fn column(row: Material, h: i32, load: f64, hot_c: Option<f32>) -> Physics {
    let mut m = Materials::default();
    let col = m.add(row).unwrap();
    let density = (load / (G * f64::from(S).powi(3))) as f32;
    let weight = m.add(Material::solid("weight", density)).unwrap();
    let ground = m.add(Material::solid("ground", 2000.0)).unwrap();
    let mut o = Object::new(S);
    for z in 0..GROUND {
        for y in -40..40 {
            for x in -40..40 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(ground, 0)));
            }
        }
    }
    for z in GROUND..GROUND + h {
        o.set(IVec3::new(0, 0, z), Some(Voxel::new(col, 0)));
    }
    o.set(IVec3::new(0, 0, GROUND + h), Some(Voxel::new(weight, 0)));
    let mut p = Physics::new(m, surfaces(3), (Owner::Still, o));
    if let Some(t) = hot_c {
        for z in GROUND..GROUND + h {
            p.set_temperature(Owner::Still, IVec3::new(0, 0, z), Some(t));
        }
    }
    p
}

/// Steel of `fill` and `section` (EN 1993-1-2's tables, S275).
fn steel(fill: f32, section: f32) -> Material {
    Material {
        crush_mpa: 275.0,
        shear_mpa: 159.0,
        modulus_mpa: 210_000.0,
        fill,
        section,
        thermal: Some(Thermal::STEEL),
        weakens: Weakens::STEEL,
        ..Material::solid("steel", 7850.0)
    }
}

/// The column's own weight above its foot's bottom face (N), `h` voxels of
/// `row`.
fn own_weight(row: &Material, h: i32) -> f64 {
    f64::from(row.density_kg_m3 * row.fill) * f64::from(S).powi(3) * G * f64::from(h)
}

/// The utilisation of the foot of the column `p` (`h` tall), and what gave
/// way after a few steps (each knocked voxel's way, and the bodies made).
fn foot_and_gave(p: &mut Physics) -> (f32, Vec<voxphys_systems::How>, usize) {
    let u = p.strain(Owner::Still, IVec3::new(0, 0, GROUND)).unwrap();
    let mut gave = Vec::new();
    let mut made = 0;
    for _ in 0..4 {
        p.step(STEP);
        gave.extend(p.gave().iter().map(|g| g.how));
        made += p.give_way(|_| true, Owner::Body).len();
    }
    (u, gave, made)
}

/// T4 again, read by the load (EN 1993-1-2 Table 3.1; EN 1992-1-2 Table
/// 3.1): a stocky column's foot under a fixed weight is utilised `1/k_y,θ`
/// times as much at 500, 600 and 700 °C as cold (0.78, 0.47, 0.23), and a
/// siliceous concrete one at 600 °C `1/0.45` times; to 1e-6.
#[test]
fn a_hot_columns_strength_falls_by_the_eurocodes_factor() {
    let load = 1e6;
    let cold = column(steel(1.0, 1.0), 1, load, None)
        .stand()
        .worst
        .unwrap()
        .2;
    for (t, k) in [(500.0, 0.78), (600.0, 0.47), (700.0, 0.23)] {
        let hot = column(steel(1.0, 1.0), 1, load, Some(t))
            .stand()
            .worst
            .unwrap()
            .2;
        let off = (f64::from(hot) * k / f64::from(cold) - 1.0).abs();
        println!("steel at {t} °C: u {hot} against {cold} / {k} ({off:.1e} off)");
        assert!(off <= 1e-6, "steel at {t} °C: u {hot}, cold {cold}, k {k}");
    }
    let concrete = |weakens| Material {
        brittle: true,
        crush_mpa: 30.0,
        knock_j: 54.0,
        shear_mpa: 6.0,
        bend_mpa: 4.0,
        modulus_mpa: 30_000.0,
        thermal: Some(Thermal::CONCRETE),
        weakens,
        ..Material::solid("concrete", 2400.0)
    };
    let cold = column(concrete(Weakens::CONCRETE_SILICEOUS), 1, load, None).stand();
    let hot = column(concrete(Weakens::CONCRETE_SILICEOUS), 1, load, Some(600.0)).stand();
    let (cold, hot) = (cold.worst.unwrap().2, hot.worst.unwrap().2);
    let off = (f64::from(hot) * 0.45 / f64::from(cold) - 1.0).abs();
    println!("concrete at 600 °C: u {hot} against {cold} / 0.45 ({off:.1e} off)");
    assert!(off <= 1e-6);
}

/// `N_b` of a pinned column of `row` (fill `f`, section `k`), `h` voxels
/// long, at `t` °C, by EN 1993-1-2 §4.2.3.2 (with EN 1993-1-1
/// §6.3.1.2(4): none below `λ̄ 0.2`), computed here from the row; and its
/// cold `λ̄`.
fn n_b(row: &Material, h: i32, t: f32) -> (f64, f64) {
    let s = f64::from(S);
    let (fy, e, f) = (
        f64::from(row.crush_mpa) * 1e6,
        f64::from(row.modulus_mpa) * 1e6,
        f64::from(row.fill),
    );
    let (ky, ke) = (
        f64::from(row.weakens.strength(t)),
        f64::from(row.weakens.modulus(t)),
    );
    let area = f * s * s;
    let i = (f64::from(row.section) * s * s * (2.0 - f) / 12.0).sqrt();
    let l = f64::from(h) * s;
    let lambda = (l / i) / (std::f64::consts::PI * (e / fy).sqrt());
    let lt = lambda * (ky / ke).sqrt();
    let alpha = 0.65 * (235e6 / fy).sqrt();
    let phi = 0.5 * (1.0 + alpha * lt + lt * lt);
    let chi = if lt <= 0.2 {
        1.0
    } else {
        (1.0 / (phi + (phi * phi - lt * lt).sqrt())).min(1.0)
    };
    (chi * ky * fy * area, lambda)
}

/// T5 (a), EN 1993-1-1 §6.2.4: a stocky steel column (λ̄ < 0.2) under a
/// weight of `μ N_pl` on its foot, cold, stands at μ = 0.95; at 1.05 it
/// crushes: a gap is knocked out of it and what it held falls.
#[test]
fn a_stocky_column_stands_under_its_squash_load_and_crushes_past_it() {
    let (row, h) = (steel(0.2, 1.0), 2);
    let (npl, lambda) = n_b(&row, h, 20.0);
    assert!(lambda < 0.2, "stocky: λ̄ {lambda}");
    for mu in [0.95, 1.05] {
        let mut p = column(row.clone(), h, mu * npl - own_weight(&row, h), None);
        let stand = p.stand();
        let (u, gave, made) = foot_and_gave(&mut p);
        println!(
            "μ {mu}: foot u {u:.4}, over {}, gave {gave:?}, {made} bodies",
            stand.over.len()
        );
        assert!((f64::from(u) - mu).abs() < 1e-4, "u {u} at μ {mu}");
        if mu < 1.0 {
            assert!(gave.is_empty() && made == 0);
        } else {
            assert!(!gave.is_empty() && gave.iter().all(|h| *h == voxphys_systems::How::Crushed));
            assert_eq!(made, 1, "what it held falls");
        }
    }
}

/// T5 (b), EN 1993-1-2 §4.2.3.2: a slender steel column (λ̄ = 1.0) under
/// `0.95 N_b` stands and under `1.05 N_b` buckles, cold and at 500 °C: the
/// middle third of it knocked out, and what it held falls.
#[test]
fn a_slender_column_buckles_past_its_buckling_load_cold_and_hot() {
    let (h, fill) = (24, 0.5);
    let l = f64::from(h) * f64::from(S);
    let lambda1 = std::f64::consts::PI * (210_000.0f64 / 275.0).sqrt();
    let i = l / lambda1;
    let section = (i * i * 12.0 / (f64::from(S * S) * (2.0 - f64::from(fill)))) as f32;
    let row = steel(fill, section);
    for t in [20.0, 500.0] {
        let (nb, lambda) = n_b(&row, h, t);
        assert!((lambda - 1.0).abs() < 1e-3, "λ̄ {lambda}");
        for mu in [0.95, 1.05] {
            let hot = (t > 20.0).then_some(t);
            let mut p = column(row.clone(), h, mu * nb - own_weight(&row, h), hot);
            p.stand();
            let (u, gave, made) = foot_and_gave(&mut p);
            let knocked = gave.len();
            println!("{t} °C, μ {mu}: foot u {u:.4}, {knocked} voxels gave, {made} bodies");
            assert!((f64::from(u) - mu).abs() < 2e-3, "u {u} at μ {mu}, {t} °C");
            if mu < 1.0 {
                assert!(gave.is_empty() && made == 0);
            } else {
                assert!(gave.iter().all(|h| *h == voxphys_systems::How::Buckled));
                assert_eq!(knocked, (h as usize + 1) / 3, "the middle third");
                assert_eq!(made, 1, "what it held falls");
            }
        }
    }
}

/// The temperature (°C) at which steel's `k_y,θ` falls to `mu`: EN
/// 1993-1-2 eq. 4.22, and Table 3.1 read linearly between its knots.
fn critical(mu: f64) -> (f64, f64) {
    let eq = 39.19 * (1.0 / (0.9674 * mu.powf(3.833)) - 1.0).ln() + 482.0;
    let knots = [(500.0, 0.78), (600.0, 0.47), (700.0, 0.23), (800.0, 0.11)];
    let table = knots
        .windows(2)
        .find(|w| w[0].1 >= mu && mu >= w[1].1)
        .map(|w| w[0].0 + (w[0].1 - mu) / (w[0].1 - w[1].1) * (w[1].0 - w[0].0))
        .unwrap();
    (eq, table)
}

/// Heats `voxels` of `p` uniformly at 10 K/min from 400 °C (steel keeps
/// its strength to 400 °C) until `gives` says so; gives the temperature
/// then.
fn ramp(p: &mut Physics, voxels: &[IVec3], mut gives: impl FnMut(&mut Physics) -> bool) -> f32 {
    let rate = 10.0 / 60.0;
    for k in 0..(60.0 * 60.0 / STEP) as usize {
        let t = 400.0 + rate * STEP * k as f32;
        for v in voxels {
            p.set_temperature(Owner::Still, *v, Some(t));
        }
        p.step(STEP);
        if gives(p) {
            return t;
        }
    }
    f32::NAN
}

fn near_critical(what: &str, mu: f64, t: f32) {
    let (eq, table) = critical(mu);
    println!("{what} at μ {mu}: gives at {t:.1} °C; eq. 4.22 {eq:.1}, Table 3.1 {table:.1}");
    assert!(
        (f64::from(t) - eq).abs() <= 20.0,
        "{what} at μ {mu}: {t} against eq. 4.22 {eq:.1}"
    );
    assert!(
        (f64::from(t) - table).abs() <= 5.0,
        "{what} at μ {mu}: {t} against the table {table:.1}"
    );
}

/// T6 (a), EN 1993-1-2 eq. 4.22 and Table 3.1: a stocky steel column under
/// `μ N_pl,20` (μ 0.3, 0.5, 0.7), heated uniformly at 10 K/min, crushes
/// where `k_y,θ = μ`: within 20 °C of eq. 4.22 (664, 585, 526 °C) and 5 °C
/// of the table read linearly (671, 590, 526 °C).
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_stocky_column_heated_gives_at_its_critical_temperature() {
    let (row, h) = (steel(0.2, 1.0), 2);
    let (npl, _) = n_b(&row, h, 20.0);
    let voxels: Vec<IVec3> = (GROUND..GROUND + h).map(|z| IVec3::new(0, 0, z)).collect();
    for mu in [0.3, 0.5, 0.7] {
        let mut p = column(row.clone(), h, mu * npl - own_weight(&row, h), None);
        p.stand();
        let t = ramp(&mut p, &voxels, |p| {
            let crushed = p
                .gave()
                .iter()
                .any(|g| g.how == voxphys_systems::How::Crushed);
            p.give_way(|_| true, Owner::Body);
            crushed
        });
        near_critical("a stocky column", mu, t);
    }
}

/// T6 (b), the same for a ductile steel strip on two supports under its
/// load, `M = μ M_p,20` at its middle (`M_p` of its smeared section,
/// §9.5), heated uniformly: its middle reaches its plastic moment where
/// `k_y,θ = μ`.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_floor_strip_heated_reaches_its_plastic_moment_at_its_critical_temperature() {
    let (n, fill) = (21, 0.2);
    let strip = steel(fill, 1.0);
    let (s, f) = (f64::from(S), f64::from(fill));
    let mp = 275e6 * f * s * s * s * (0.25 + 0.125 * (1.0 - f));
    let span = f64::from(n + 1) * s;
    for mu in [0.3, 0.5, 0.7] {
        let own = own_weight(&strip, 1);
        let w = 8.0 * mu * mp / (span * span);
        let (mut m, steel_row, _) = rows(4.0);
        let deck = m.add(strip.clone()).unwrap();
        let load = (w * s - own) / (G * s.powi(3));
        let weight = m.add(Material::solid("weight", load as f32)).unwrap();
        let mut o = Object::new(S);
        for x in [0, n + 1] {
            for z in 0..TOP {
                o.set(IVec3::new(x, 0, z), Some(Voxel::new(steel_row, 0)));
            }
        }
        for x in 0..=n + 1 {
            o.set(IVec3::new(x, 0, TOP), Some(Voxel::new(deck, 0)));
        }
        for x in 1..=n {
            o.set(IVec3::new(x, 0, TOP + 1), Some(Voxel::new(weight, 0)));
        }
        let mut p = Physics::new(m, surfaces(4), (Owner::Still, o));
        p.stand();
        let mid = IVec3::new(n / 2 + 1, 0, TOP);
        let cold = f64::from(p.strain(Owner::Still, mid).unwrap());
        assert!((cold - mu).abs() <= 0.02 * mu, "cold u {cold} at μ {mu}");
        let voxels: Vec<IVec3> = (1..=n).map(|x| IVec3::new(x, 0, TOP)).collect();
        let t = ramp(&mut p, &voxels, |p| {
            p.strain(Owner::Still, mid).unwrap() > 1.0
        });
        near_critical("a floor strip", mu, t);
    }
}

/// The world height (m) of the middle of the weight's voxel (row 1) of the
/// column `p`, wherever it is.
fn weight_z(p: &Physics) -> f32 {
    let still = p.object(Owner::Still).unwrap();
    let mine = |o: &Object| {
        o.voxels()
            .find(|(_, v)| v.material == MaterialId(1))
            .map(|(q, _)| q)
    };
    if let Some(q) = mine(still) {
        return still.centre_of(q).z;
    }
    p.bodies()
        .find_map(|(id, b)| {
            let o = p.object(Owner::Body(id))?;
            mine(o).map(|q| b.pose().to_world(o.centre_of(q)).z)
        })
        .unwrap_or(f32::NAN)
}

/// T5 (c): a column that gives drops its load: the weight comes to rest
/// (moving under 2 cm in its last 5 of 30 s) at least the knocked gap
/// lower, 15 of 16 (eight stocky columns crushed, eight slender ones
/// buckled, under 1.03 to 1.10 times what they take).
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_column_that_gives_drops_its_load_by_its_gap() {
    let fill = 0.2;
    let slender = {
        let h = 24;
        let l = f64::from(h) * f64::from(S);
        let i = l / (std::f64::consts::PI * (210_000.0f64 / 275.0).sqrt());
        (
            h,
            steel(
                fill,
                (i * i * 12.0 / (f64::from(S * S) * (2.0 - f64::from(fill)))) as f32,
            ),
        )
    };
    let mut dropped = 0;
    for k in 0..16 {
        let (h, row) = if k < 8 {
            (2, steel(fill, 1.0))
        } else {
            slender.clone()
        };
        let mu = 1.03 + 0.01 * f64::from(k % 8);
        let (nb, _) = n_b(&row, h, 20.0);
        let mut p = column(row.clone(), h, mu * nb - own_weight(&row, h), None);
        p.stand();
        let z0 = weight_z(&p);
        let mut gap = 0;
        let mut late = f32::NAN;
        for k in 0..(30.0 / STEP) as usize {
            p.step(STEP);
            p.knock_yields(|_| true, Owner::Body);
            gap += p.gave().len();
            p.give_way(|_| true, Owner::Body);
            if k == (25.0 / STEP) as usize {
                late = weight_z(&p);
            }
        }
        let fell = z0 - weight_z(&p);
        let rest = (late - weight_z(&p)).abs() < 0.02;
        let ok = gap > 0 && fell >= gap as f32 * S - 0.01 && rest;
        println!(
            "start {k} (μ {mu:.2}, {h} tall): gap {gap} voxels, fell {fell:.2} m, at rest {rest}"
        );
        dropped += usize::from(ok);
    }
    assert!(
        dropped >= 15,
        "{dropped} of 16 dropped their load by their gap"
    );
}

/// The stub's row's crush strength (MPa): steel's tables, its strength a
/// hundredth of steel's, so the block that presses it weighs 7 t, not 700.
const STUB_MPA: f32 = 2.5;
/// The stub's side (voxels).
const STUB: i32 = 6;

/// The most pressure (Pa, force over the stub's area) a rigid block of the
/// stub's footprint laid at rest on a steel stub (6 × 6 voxels of 0.1 m, 6
/// tall, on rigid ground) puts on it while it crushes the stub's top layer
/// (the median, over the steps it presses), weighing 1.5 crush over the
/// stub's area and guided (it moves only up and down), the stub held at
/// `hot_c` (°C), the block set `off` (m) aside; and the stub voxels left.
fn pressed_stub(hot_c: Option<f32>, off: Vec2) -> (f32, usize) {
    let s = 0.1;
    let crush = STUB_MPA * 1e6;
    let mut m = Materials::default();
    let stub = m
        .add(Material {
            crush_mpa: STUB_MPA,
            knock_j: 120.0,
            modulus_mpa: 210_000.0,
            poisson: 0.3,
            thermal: Some(Thermal::STEEL),
            weakens: Weakens::STEEL,
            ..Material::solid("steel", 7850.0)
        })
        .unwrap();
    let ground = m.add(Material::solid("ground", 2000.0)).unwrap();
    let (nx, nz) = (STUB, 6);
    let area = (STUB * STUB) as f32 * s * s;
    let heavy = 1.5 * crush * area / (9.80665 * s * s * s * (nx * nx * nz) as f32);
    let heavy = m
        .add(Material {
            modulus_mpa: 210_000.0,
            poisson: 0.3,
            ..Material::solid("weight", heavy)
        })
        .unwrap();
    let mut o = Object::new(s);
    for z in 0..8 {
        for y in -8..8 {
            for x in -8..8 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(ground, 0)));
            }
        }
    }
    let stub_voxels: Vec<IVec3> = (8..14)
        .flat_map(|z| (0..STUB).flat_map(move |y| (0..STUB).map(move |x| IVec3::new(x, y, z))))
        .collect();
    for v in &stub_voxels {
        o.set(*v, Some(Voxel::new(stub, 0)));
    }
    let mut p = Physics::new(m, surfaces(3), (Owner::Still, o));
    if let Some(t) = hot_c {
        for v in &stub_voxels {
            p.set_temperature(Owner::Still, *v, Some(t));
        }
    }
    let mut b = Object::new(s);
    for z in 0..nz {
        for y in 0..nx {
            for x in 0..nx {
                b.set(IVec3::new(x, y, z), Some(Voxel::new(heavy, 0)));
            }
        }
    }
    let at = Vec3::new(off.x, off.y, 1.4 + 0.002);
    let id = p.add(
        b,
        voxphys_matter::Pose::new(at, glam::Quat::IDENTITY),
        voxphys::Kind::Dynamic,
    );
    // (A press: it moves only up and down.)
    p.lock(id, [true, true, false], [true; 3]);
    let mut pressures = Vec::new();
    for _ in 0..(4.0 / STEP) as usize {
        p.step(STEP);
        // (Its middle less than a voxel under where it lay on the stub.)
        let top = p.body(id).unwrap().middle().z > 1.4 + 0.3 - s;
        let force: f32 = p
            .reports()
            .iter()
            .filter(|r| [r.a, r.b].contains(&Owner::Body(id)))
            .map(|r| r.force)
            .sum();
        if top && force > 0.0 {
            pressures.push(force / area);
        }
        p.knock_yields(|_| true, Owner::Body);
    }
    pressures.sort_by(f32::total_cmp);
    let most = pressures.get(pressures.len() / 2).copied().unwrap_or(0.0);
    let left = stub_voxels
        .iter()
        .filter(|v| p.object(Owner::Still).unwrap().get(**v).is_some())
        .count();
    (most, left)
}

/// T5 (d), EN 1993-1-2 Table 3.1 through the contacts: a block too heavy
/// for a steel stub, pressed onto it, crushes its top layer at a pressure
/// that, held at 600 °C, is 0.47 of the cold one (±5 %, 15 of 16 offsets
/// of the block). (The contacts crush the stub at under `crush` over its
/// area, their samples pressing unevenly, in steps of the columns that
/// bear: the hot factor is judged against the cold run. Past its top
/// layer the block, 1.5 times what the stub holds cold and 3.2 times hot,
/// has gathered speed, and each layer it meets takes its blow as well: hot,
/// faster, 0.47 to 0.55 of cold over the stub's first three layers.)
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_hot_stub_pressed_gives_at_its_hot_strength() {
    let crush = STUB_MPA * 1e6;
    let mut within = 0;
    for k in 0..16 {
        let off = Vec2::new(0.002 * (k % 4) as f32, 0.002 * (k / 4) as f32);
        let (cold, _) = pressed_stub(None, off);
        let (hot, left) = pressed_stub(Some(600.0), off);
        let ratio = hot / cold;
        println!(
            "off {off:?}: cold {:.3} crush, 600 °C {:.3} crush: {ratio:.3} of cold, {left} voxels left",
            cold / crush,
            hot / crush
        );
        within += usize::from((ratio - 0.47).abs() <= 0.05 * 0.47);
    }
    assert!(within >= 15, "{within} of 16 within 5 % of 0.47 of cold");
}

#[path = "../examples/reference_tower/tower.rs"]
#[allow(dead_code)]
mod tower;

/// The reference tower at 0.5 m, its floors' steel and slabs as built, or
/// with storey `k`'s floor `times` as heavy (`heavy`).
fn reference_tower(heavy: Option<(i32, f32)>) -> voxphys_systems::Physics<u32> {
    let s = 0.5;
    let (mut table, rows) = tower::table(s).expect("row");
    let mut object = tower::tower(s, &rows);
    if let Some((k, times)) = heavy {
        let floor = table.get(rows.floor).unwrap().clone();
        let density_kg_m3 = times * floor.density_kg_m3;
        let thick = table
            .add(Material {
                density_kg_m3,
                ..floor
            })
            .unwrap();
        let z = k * 4 * 2;
        let at: Vec<IVec3> = object
            .voxels()
            .filter(|(p, v)| p.z == z && v.material == rows.floor)
            .map(|(p, _)| p)
            .collect();
        for p in at {
            object.set(p, Some(Voxel::new(thick, 0)));
        }
    }
    let n = table.len();
    voxphys_systems::Physics::new(table, surfaces(n), (0, object))
}

/// T11, the brief's rule and equilibrium: the reference tower (0.5 m),
/// cold, stood: nothing over 0.85, every utilisation under 1; ten
/// simulated minutes with no crack, no edit of the still matter, no body
/// made and no solve after `stand()`. One storey's floor made heavier: three
/// times as heavy, nothing is over; past what it carries, `Stand::over`
/// lists that storey only, its floor's span between the core and the
/// perimeter, not the columns holding it.
///
/// What the floor carries, by hand (engine §14): a floor voxel is one cell,
/// 0.1 m of composite slab over 0.5 m (fill 0.2, A = 0.05 m², 14 MPa
/// crushed and pulled, 6 sheared). A link between two floor cells bends at
/// `f_c · Z_own = 14 MPa · A s (0.25 + 0.125 · 0.8) = 122.5 kN·m` and shears
/// at `6 MPa · A = 300 kN`; its joint to a perimeter column (spandrel steel,
/// 0.005 m²) carries the floor's forces, the lesser. Read as a strip 0.5 m
/// wide spanning the 12 m from the perimeter's columns to the core's, it
/// bends through at `q = 8 M_p / (0.5 m · L²) = 13.6 kPa`, sheared at
/// supports far later (`q L / 2 · 0.5 m = 41 kN` at 13.6 kPa). The floor as
/// built weighs 2.26 kPa (2300 kg/m³ × 0.1 m) and its contents and coat
/// about 0.18 more: tripled, 6.96 kPa, 0.51 of the strip's moment (a slab
/// held at points round the core carries more at its corners than a
/// strip: it is checked against 0.85, not 0.51). Nine times as heavy,
/// 20.5 kPa, is 1.5 times the strip's capacity: over, in the span.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn the_reference_tower_stands_cold_and_its_overload_is_found() {
    let mut p = reference_tower(None);
    let stand = p.stand();
    let worst = stand.worst.unwrap();
    println!(
        "stand: {} components, {} stacks, worst {worst:?}",
        stand.components, stand.stacks
    );
    assert!(stand.over.is_empty() && stand.unconverged.is_empty() && stand.skipped.is_empty());
    assert!(worst.2 < 1.0);
    let stamp = p.object(Owner::Still).unwrap().stamp();
    for _ in 0..(600.0 / STEP) as usize {
        p.step(STEP);
        assert_eq!(
            p.matter_work().load,
            voxphys_systems::SystemWork::default(),
            "no solve after stand"
        );
        assert!(p.give_way(|_| true, |id| 1000 + id.0).is_empty() && p.gave().is_empty());
    }
    let still = p.object(Owner::Still).unwrap();
    assert_eq!(still.stamp(), stamp, "no edit of the still matter");
    assert!(still.layers().cracks.is_empty() && p.bodies().count() == 0);

    let heavy = 44;
    let mut p = reference_tower(Some((heavy, 3.0)));
    let stand = p.stand();
    println!(
        "storey {heavy}'s floor tripled: {} over, worst {:?}",
        stand.over.len(),
        stand.worst
    );
    assert!(
        stand.over.is_empty(),
        "{:?}",
        &stand.over[..4.min(stand.over.len())]
    );

    let mut p = reference_tower(Some((heavy, 9.0)));
    let stand = p.stand();
    println!(
        "storey {heavy}'s floor nine times: {} over, worst {:?}",
        stand.over.len(),
        stand.worst
    );
    assert!(!stand.over.is_empty());
    let storey = |z: i32| z.div_euclid(8);
    assert!(
        stand.over.iter().all(|(_, v, _)| storey(v.z) == heavy),
        "{:?}",
        &stand.over[..4.min(stand.over.len())]
    );
    // (In the span: outside the core's 16 m square, two cells or more in
    // from the perimeter's columns at ±20 m.)
    let (_, at, _) = stand.worst.unwrap();
    let r =
        at.x.abs()
            .max(at.y.abs())
            .max((at.x + 1).abs())
            .max((at.y + 1).abs());
    assert!((17..=38).contains(&r), "worst at {at}");
}

/// The span of T9 (m): 12 cells between the supports' middles.
const SPAN: i32 = 12;
/// The column's height under the strip (voxels).
const TALL: i32 = 2;

/// T9's world: a strip of `deck` one voxel deep spanning `SPAN` cells
/// between two steel columns (fill 1, `TALL` voxels tall on rigid
/// ground), weighted to `w` (N/m along it) with a voxel that carries
/// nothing on each of its cells; and `extra` (N) more on the first
/// column. Gives the world and the strip's row.
fn sagging_strip(deck: &Material, w: f64, extra: f64) -> Physics {
    let s = f64::from(S);
    let mut m = Materials::default();
    let col = m.add(steel(1.0, 1.0)).unwrap();
    let strip = m.add(deck.clone()).unwrap();
    let ground = m.add(Material::solid("ground", 2000.0)).unwrap();
    let own = f64::from(deck.density_kg_m3 * deck.fill) * s.powi(3) * G;
    let density = |n: f64| (n / (G * s.powi(3))) as f32;
    let weight = m
        .add(Material::solid("weight", density(w * s - own)))
        .unwrap();
    let on_column = m
        .add(Material::solid("on the column", density(extra.max(0.0))))
        .unwrap();
    let mut o = Object::new(S);
    for z in 0..GROUND {
        for y in -4..4 {
            for x in -4..SPAN + 4 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(ground, 0)));
            }
        }
    }
    let top = GROUND + TALL;
    for x in [0, SPAN] {
        for z in GROUND..top {
            o.set(IVec3::new(x, 0, z), Some(Voxel::new(col, 0)));
        }
    }
    for x in 0..=SPAN {
        o.set(IVec3::new(x, 0, top), Some(Voxel::new(strip, 0)));
    }
    for x in 1..SPAN {
        o.set(IVec3::new(x, 0, top + 1), Some(Voxel::new(weight, 0)));
    }
    if extra > 0.0 {
        o.set(IVec3::new(0, 0, top + 1), Some(Voxel::new(on_column, 0)));
    }
    Physics::new(m, surfaces(5), (Owner::Still, o))
}

/// T9, cable statics and EN 1993-1-1 §6.3.3 (linear): a 6 m ductile steel
/// strip between two columns under `0.8, 1.2, 3.0 × 8 M_p/L²` stands
/// unsagged; sags, with a pull `T = 2wL` on each column (2 %), listed by
/// `sags`; is let go (the links it hangs from cracked) and falls. A column
/// beside the sagging span under a known `N` gives when `N/N_b + H ℓ/(4
/// M_p)` passes 1 (at 0.95 it stands, at 1.05 it buckles).
#[test]
fn a_ductile_strip_sags_pulls_its_columns_in_and_drops() {
    let s = f64::from(S);
    let fill: f64 = 0.5;
    let deck = steel(fill as f32, 1.0);
    let mp = 275e6 * fill * s * s * s * (0.25 + 0.125 * (1.0 - fill));
    let l = f64::from(SPAN) * s;
    let run = |p: &mut Physics| {
        let (mut gave, mut made) = (Vec::new(), 0);
        for _ in 0..4 {
            p.step(STEP);
            gave.extend(p.gave().iter().map(|g| (g.how, g.voxel)));
            made += p.give_way(|_| true, Owner::Body).len();
        }
        (gave, made)
    };
    for k in [0.8f64, 1.2, 3.0] {
        let w = k * 8.0 * mp / (l * l);
        let mut p = sagging_strip(&deck, w, 0.0);
        p.stand();
        let sags = p.sags().to_vec();
        let (gave, made) = run(&mut p);
        println!(
            "{k} × 8 M_p/L²: {} sagging, gave {:?}, {made} bodies",
            sags.len(),
            gave.first()
        );
        if k < 1.0 {
            assert!(sags.is_empty() && gave.is_empty() && made == 0);
        } else if k < 2.0 {
            assert_eq!(sags.len(), 1, "it sags");
            within(
                f64::from(sags[0].pull_n),
                2.0 * w * l,
                0.02,
                "the pull T = 2wL",
            );
            within(f64::from(sags[0].sag_m), l / 16.0, 1e-6, "the sag L/16");
            assert!(
                gave.is_empty() && made == 0,
                "a sagging span carries its load: {gave:?}"
            );
        } else {
            assert!(!gave.is_empty(), "the catenary gives");
            assert!(gave.iter().all(|(h, _)| matches!(
                h,
                voxphys_systems::How::Torn | voxphys_systems::How::Sheared
            )));
            assert_eq!(made, 1, "the span falls whole");
        }
    }

    // (The column beside the span sagging at 1.2: pinned from its foot to
    // the strip's middle, ℓ; stocky, so N_b is N_pl.)
    let w = 1.2 * 8.0 * mp / (l * l);
    let h = 2.0 * w * l;
    let ell = (f64::from(TALL) + 0.5) * s;
    let (fy, e): (f64, f64) = (275e6, 210e9);
    let (area, i) = (s * s, s / 12f64.sqrt());
    let lambda = (ell / i) / (std::f64::consts::PI * (e / fy).sqrt());
    let phi = 0.5 * (1.0 + 0.65 * (235e6 / fy).sqrt() * lambda + lambda * lambda);
    let chi = if lambda <= 0.2 {
        1.0
    } else {
        1.0 / (phi + (phi * phi - lambda * lambda).sqrt())
    };
    let nb = chi * fy * area;
    let mpc = fy * area * s * 0.25;
    let bent = h * ell / (4.0 * mpc);
    println!("column: N_b {nb:.4e} N, H ℓ/(4 M_p) {bent:.3}");
    assert!(bent > 0.2 && bent < 0.8, "the pull matters: {bent}");
    let foot = IVec3::new(0, 0, GROUND);
    let mut p = sagging_strip(&deck, w, 0.0);
    p.stand();
    let n0 = f64::from(p.carries(Owner::Still, foot).unwrap().axial_n);
    for mu in [0.95f64, 1.05] {
        let mut p = sagging_strip(&deck, w, (mu - bent) * nb - n0);
        p.stand();
        let u = f64::from(p.strain(Owner::Still, foot).unwrap());
        let (gave, _) = run(&mut p);
        let buckled = gave
            .iter()
            .any(|(h, v)| *h == voxphys_systems::How::Buckled && v.x == 0);
        println!("μ {mu}: the column's foot u {u:.4}, buckled {buckled}");
        assert!((u - mu).abs() < 2e-3, "u {u} at {mu}");
        assert_eq!(buckled, mu > 1.0);
    }
}

/// The storey whose floor T17 heats, of its six (0 the lowest).
const HOT_STOREY: i32 = 4;

/// T17's slice: storeys 40–45 of the reference tower (0.5 m) on its
/// ground, its floors weighing `scale` times as built. Gives the world and
/// each storey's floor voxels.
fn tower_slice(scale: f32) -> (voxphys_systems::Physics<u32>, Vec<Vec<IVec3>>) {
    let s = 0.5;
    let (mut table, rows) = tower::table(s).expect("row");
    let mut object = tower::slice(s, &rows, (40, 6));
    let floor = table.get(rows.floor).unwrap().clone();
    let density_kg_m3 = scale * floor.density_kg_m3;
    let mine = table
        .add(Material {
            density_kg_m3,
            ..floor
        })
        .unwrap();
    let mut floors = vec![Vec::new(); 7];
    let at: Vec<IVec3> = object
        .voxels()
        .filter(|(_, v)| v.material == rows.floor)
        .map(|(p, _)| p)
        .collect();
    for p in at {
        let k = p.z.div_euclid(8);
        object.set(p, Some(Voxel::new(mine, 0)));
        if let Some(f) = floors.get_mut(k as usize) {
            f.push(p);
        }
    }
    let n = table.len();
    (
        voxphys_systems::Physics::new(table, surfaces(n), (0, object)),
        floors,
    )
}

/// How many of `floor`'s voxels are still where they were built.
fn kept(p: &voxphys_systems::Physics<u32>, floor: &[IVec3]) -> usize {
    let still = p.object(Owner::Still).unwrap();
    floor.iter().filter(|q| still.get(**q).is_some()).count()
}

/// Runs T17's slice from `scale`: its hot floor's steel
/// held at 750 °C; gives, of each storey's floor under it and its own,
/// whether it is still mostly there after 20 s, and whether it sagged.
fn heat_a_floor(scale: f32) -> (Vec<bool>, bool) {
    let (mut p, floors) = tower_slice(scale);
    let stand = p.stand();
    assert!(stand.over.is_empty(), "{:?}", stand.worst);
    for q in &floors[HOT_STOREY as usize] {
        p.set_temperature(Owner::Still, *q, Some(750.0));
    }
    let mut sagged = false;
    for _ in 0..(20.0 / STEP) as usize {
        p.step(STEP);
        sagged |= !p.sags().is_empty();
        p.knock_yields(|_| true, |id| 1000 + id.0);
        p.give_way(|_| true, |id| 1000 + id.0);
    }
    let standing = (1..=HOT_STOREY as usize)
        .map(|k| kept(&p, &floors[k]) * 2 > floors[k].len())
        .collect();
    (standing, sagged)
}

/// T17, engine §7's contacts and the statics of impact: in a 6-storey
/// slice of the reference tower (0.5 m), one storey's floor steel held at
/// 750 °C sags, gives, falls as a body and strikes the floor below, and
/// the floors below give in turn (15 of 16 starts, the floors' weight
/// ±5 %). (No floor stops it, however strong: a floor dropped a storey
/// (4 m) and stopped within the ~5 cm its connections give before they
/// part must be carried at ~80× its weight; the floors of a tower struck
/// by an airliner fell in turn, NIST NCSTAR 1.)
#[test]
#[ignore = "open: the falling floor is caught by the ones below in some starts (1 of 2)"]
fn a_hot_floor_falls_and_the_floors_below_give_in_turn() {
    let starts: usize = std::env::var("T17_STARTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(16);
    let scale = |k: usize| 0.95 + 0.1 * k as f32 / 15.0;
    let mut cascade = 0;
    for k in 0..starts {
        let (standing, sagged) = heat_a_floor(scale(k));
        let all = sagged && standing.iter().all(|s| !s);
        println!(
            "start {k} (×{:.3}): sagged {sagged}, floors 1..=4 standing {standing:?}",
            scale(k)
        );
        cascade += usize::from(all);
    }
    println!("cascade {cascade} of {starts}");
    assert!(
        cascade * 16 >= 15 * starts,
        "{cascade} of {starts} cascaded"
    );
}

/// §7.6 and §9.2, equilibrium: water lying on a rimmed slab over a 3 × 3
/// grid of columns loads the stacks under it, so the columns' feet carry
/// its weight `ρ g V` beside the slab's (1 %).
#[test]
fn a_film_on_a_slab_loads_the_columns_under_it() {
    let (mut m, steel, slab) = rows(4.0);
    let water = m
        .add(Material::liquid(
            "water",
            1000.0,
            voxphys_matter::Flows::WATER,
        ))
        .unwrap();
    let bay = 7;
    let columns: Vec<(i32, i32)> = (0..3)
        .flat_map(|j| (0..3).map(move |i| (i * bay, j * bay)))
        .collect();
    let (lo, hi) = (-3, 3 * bay - 4);
    let plan = (lo..=hi).flat_map(|y| (lo..=hi).map(move |x| (x, y)));
    let mut p = world((m, steel, slab), &columns, plan);
    let rim: Vec<IVec3> = (lo..=hi)
        .flat_map(|y| (lo..=hi).map(move |x| (x, y)))
        .filter(|(x, y)| *x == lo || *y == lo || *x == hi || *y == hi)
        .flat_map(|(x, y)| [IVec3::new(x, y, TOP + 1), IVec3::new(x, y, TOP + 2)])
        .collect();
    let set: Vec<(IVec3, Option<Voxel>)> = rim
        .iter()
        .map(|v| (*v, Some(Voxel::new(slab, 0))))
        .collect();
    p.edit(Owner::Still, &set);
    p.stand();
    let feet = |p: &Physics| -> f64 {
        columns
            .iter()
            .map(|(x, y)| {
                f64::from(
                    p.carries(Owner::Still, IVec3::new(*x, *y, GROUND))
                        .unwrap()
                        .axial_n,
                )
            })
            .sum()
    };
    let before = feet(&p);
    // (Half a metre over the floor inside the rim, poured evenly: a
    // quarter of what the columns carried dry.)
    let inside = f64::from(hi - lo - 1).powi(2) * f64::from(S * S);
    let litres = 0.5 * inside;
    for y in lo + 1..hi {
        for x in lo + 1..hi {
            let at = Vec3::new(
                (x as f32 + 0.5) * S,
                (y as f32 + 0.5) * S,
                (TOP + 3) as f32 * S,
            );
            p.pour(
                Owner::Still,
                at,
                water,
                litres / f64::from(hi - lo - 1).powi(2),
            );
        }
    }
    for _ in 0..1200 {
        p.step(STEP);
    }
    let held = p.liquid_ledger(water).held;
    within(
        feet(&p) - before,
        1000.0 * G * held,
        0.01,
        "the water's weight on the columns",
    );
    assert!(
        (held - litres).abs() < 1e-9 * litres,
        "the water stays: {held}"
    );
}

/// ISO 834's gas (°C) at `t` s (EN 1991-1-2 eq. 3.4).
fn iso_gas(t: f64) -> f64 {
    20.0 + 345.0 * (8.0 * t / 60.0 + 1.0).log10()
}

/// The joist's fire: the ISO gas (α 25, ε 0.7) on every bare face of the
/// joist's voxels (z under `slab`) but those looking up; still ambient air
/// on the slab's top; nothing elsewhere (the slab's sides run on into a
/// wide floor; the supports are kept cool).
struct UnderSlab {
    clock: std::sync::Arc<std::sync::atomic::AtomicU32>,
    slab: i32,
    span: (i32, i32),
}

impl voxphys_systems::Surroundings for UnderSlab {
    fn gas(&self, face: &voxphys_systems::Face) -> voxphys_systems::Gas {
        let v = face.voxel;
        if v.x <= self.span.0 || v.x >= self.span.1 {
            return voxphys_systems::Gas::NONE;
        }
        if v.z < self.slab && face.dir != 4 {
            let t = f32::from_bits(self.clock.load(std::sync::atomic::Ordering::Relaxed));
            let t = iso_gas(f64::from(t)) as f32;
            return voxphys_systems::Gas {
                t_c: t,
                alpha: 25.0,
                t_rad_c: t,
                eps_rad: 0.7,
                extra_w_m2: 0.0,
            };
        }
        if v.z >= self.slab && face.dir == 4 {
            return voxphys_systems::Gas {
                t_c: 20.0,
                alpha: 4.0,
                t_rad_c: 20.0,
                eps_rad: 0.8,
                extra_w_m2: 0.0,
            };
        }
        voxphys_systems::Gas::NONE
    }
}

/// T6 (c)'s world at voxels of 5 cm: a 10 m steel joist (an I of 30 cm by
/// 15 cm: flanges of 10.7 mm and a web of 7.1 mm as shares of their
/// voxels) under a concrete slab 15 cm wide and 10 cm deep, on two steel
/// columns, with `w` (N/m) more on the slab; its bottom flange's middle
/// voxel, and the slab's level.
fn joist(w: f64) -> (Physics, IVec3, i32, i32) {
    let s = 0.05f32;
    let n = 200;
    let mut m = Materials::default();
    let col = m.add(steel(1.0, 1.0)).unwrap();
    let flange = m.add(steel(10.7 / 50.0, 1.0)).unwrap();
    let web = m.add(steel(7.1 / 50.0, 1.0)).unwrap();
    let slab = m
        .add(Material {
            crush_mpa: 30.0,
            knock_j: 54.0,
            shear_mpa: 6.0,
            modulus_mpa: 30_000.0,
            thermal: Some(Thermal::CONCRETE),
            weakens: Weakens::CONCRETE_SILICEOUS,
            ..Material::solid("concrete", 2400.0)
        })
        .unwrap();
    let ground = m.add(Material::solid("ground", 2000.0)).unwrap();
    let per = (w * f64::from(s) / (G * f64::from(s).powi(3))) as f32;
    let weight = m.add(Material::solid("weight", per.max(1.0))).unwrap();
    let mut o = Object::new(s);
    // (The ground to z 16 (0.8 m); the columns from it to the joist's foot
    // at z 30, so the joist and slab, z 30-37, are one layer of 0.5 m cells.)
    for z in 0..16 {
        for y in -4..4 {
            for x in -4..n + 5 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(ground, 0)));
            }
        }
    }
    let foot = 30;
    for x in [0, n] {
        for z in 16..foot {
            for y in -1..=1 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(col, 0)));
            }
        }
    }
    for x in 0..=n {
        for y in -1..=1 {
            o.set(IVec3::new(x, y, foot), Some(Voxel::new(flange, 0)));
            o.set(IVec3::new(x, y, foot + 5), Some(Voxel::new(flange, 0)));
            o.set(IVec3::new(x, y, foot + 6), Some(Voxel::new(slab, 0)));
            o.set(IVec3::new(x, y, foot + 7), Some(Voxel::new(slab, 0)));
        }
        for z in foot + 1..foot + 5 {
            o.set(IVec3::new(x, 0, z), Some(Voxel::new(web, 0)));
        }
        if x > 0 && x < n && w > 0.0 {
            o.set(IVec3::new(x, 0, foot + 8), Some(Voxel::new(weight, 0)));
        }
    }
    let p = Physics::new(m, surfaces(6), (Owner::Still, o));
    (p, IVec3::new(n / 2, 0, foot), foot + 6, n)
}

/// T6 (c), EN 1993-1-2 §4.2.3.3 with κ1 = 0.7: a 10 m steel joist under a
/// concrete slab at `μ` 0.4 and 0.6 of what it carries cold, heated on
/// three sides by the ISO gas, gives where its bottom flange's `k_y,θ =
/// 0.7 μ` (Table 3.1 read linearly: 679 and 621 °C; ±30 °C).
#[test]
#[ignore = "open: at μ 0.6 it gives with its bottom flange at 574 °C against 621 (at μ 0.4, 677 against 679): its fibres' hot plastic moment, the thinner web hotter than the flange, has no κ1 adaptation"]
fn a_joist_under_a_slab_gives_where_its_bottom_flange_reaches_its_critical_temperature() {
    // (What it carries cold is linear in the weight: two solves give it.)
    let u_at = |w: f64| {
        let (mut p, mid, _, _) = joist(w);
        p.stand();
        f64::from(p.strain(Owner::Still, mid).unwrap())
    };
    let (u0, u1) = (u_at(0.0), u_at(10e3));
    for mu in [0.4, 0.6] {
        let w = (mu - u0) / (u1 - u0) * 10e3;
        let (mut p, mid, slab, n) = joist(w);
        p.stand();
        let cold = f64::from(p.strain(Owner::Still, mid).unwrap());
        assert!((cold - mu).abs() <= 0.02 * mu, "cold u {cold} at μ {mu}");
        let clock = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        p.set_surroundings(Some(Box::new(UnderSlab {
            clock: clock.clone(),
            slab,
            span: (0, n),
        })));
        let mut gave = None;
        for k in 0..(40 * 60 * 120) {
            let t = k as f32 * STEP;
            clock.store(t.to_bits(), std::sync::atomic::Ordering::Relaxed);
            p.step(STEP);
            if k % 12 == 0 && p.strain(Owner::Still, mid).is_none_or(|u| u > 1.0) {
                gave = Some((t, p.temperature(Owner::Still, mid)));
                break;
            }
        }
        let (t, at_c) = gave.expect("the joist gives within 40 minutes");
        let k_y = 0.7 * mu;
        let knots = [(500.0, 0.78), (600.0, 0.47), (700.0, 0.23), (800.0, 0.11)];
        let want = knots
            .windows(2)
            .find(|w| w[0].1 >= k_y && k_y >= w[1].1)
            .map(|w| w[0].0 + (w[0].1 - k_y) / (w[0].1 - w[1].1) * (w[1].0 - w[0].0))
            .unwrap();
        println!(
            "μ {mu}: gives at {t:.0} s, bottom flange {at_c:.0} °C against {want:.0} °C (k_y = 0.7 μ)"
        );
        assert!(
            (f64::from(at_c) - want).abs() <= 30.0,
            "{at_c} against {want}"
        );
    }
}

/// Matter that carries nothing but its weight holds nothing up: a steel
/// post with a gypsum board wall beside it, both on the ground, its foot
/// knocked out: the post over the gap falls (the board is not joined to it
/// sideways: it carries no shear), the wall stands on the ground.
#[test]
fn a_post_cut_from_its_foot_falls_past_the_board_beside_it() {
    let (mut m, steel, _) = rows(3.5);
    let board = m
        .add(Material {
            brittle: true,
            crush_mpa: 3.0,
            knock_j: 9.0,
            bend_mpa: 4.0,
            ..Material::solid("board", 1440.0)
        })
        .unwrap();
    let mut o = Object::new(S);
    for z in 0..TOP + 6 {
        o.set(IVec3::new(0, 0, z), Some(Voxel::new(steel, 0)));
        o.set(IVec3::new(1, 0, z), Some(Voxel::new(board, 0)));
    }
    let mut p = Physics::new(m, surfaces(3), (Owner::Still, o));
    p.knock(Owner::Still, &[IVec3::new(0, 0, GROUND + 1)], Owner::Body);
    p.step(STEP);
    p.give_way(|_| true, Owner::Body);
    let still = p.object(Owner::Still).unwrap();
    assert!(
        still.get(IVec3::new(0, 0, TOP)).is_none(),
        "the post over its gap is held by the board"
    );
    assert!(
        still.get(IVec3::new(1, 0, TOP + 5)).is_some(),
        "the board's wall stands"
    );
    assert_eq!(
        p.bodies().count(),
        1,
        "one piece falls: the post over its gap"
    );
}

/// How many bodies a brittle table (a slab on four legs, of 20 t or so)
/// makes of itself dropped `drop_m` onto the ground, its corner `x` m off,
/// within 3 s (it is watched no longer once it has broken).
fn table_dropped(landing_kg: u32, drop_m: f32, x: f32) -> usize {
    let (m, steel, slab) = rows(1.5);
    let mut ground = Object::new(S);
    for y in -16..24 {
        for x in -16..24 {
            for z in 0..GROUND {
                ground.set(IVec3::new(x, y, z), Some(Voxel::new(steel, 0)));
            }
        }
    }
    let mut p = Physics::new(m, surfaces(4), (Owner::Still, ground));
    p.set_system_rates(voxphys_systems::Rates {
        landing_kg,
        ..p.system_rates()
    });
    p.set_rates(Rates {
        bodies_crush: false,
        ..p.rates()
    });
    let mut table = Object::new(S);
    for y in 0..9 {
        for x in 0..9 {
            table.set(IVec3::new(x, y, 3), Some(Voxel::new(slab, 0)));
        }
    }
    for (x, y) in [(0, 0), (8, 0), (0, 8), (8, 8)] {
        for z in 0..3 {
            table.set(IVec3::new(x, y, z), Some(Voxel::new(steel, 0)));
        }
    }
    let at = Vec3::new(x, 0.0, GROUND as f32 * S + drop_m);
    p.add(table, Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
    for _ in 0..360 {
        p.step(STEP);
        p.knock_yields(|_| true, Owner::Body);
        p.give_way(|_| true, Owner::Body);
        if p.bodies().count() > 1 {
            break;
        }
    }
    p.bodies().count()
}

/// A big body stopped hard is read by the load solve, and what is over its
/// strength in the blow breaks it; set down gently, or with the reading
/// off, it stays whole.
#[test]
fn a_big_body_landing_hard_breaks_where_it_is_over() {
    for x in [0.0, 0.13, 0.31] {
        let hard = table_dropped(1000, 3.0, x);
        assert!(hard > 1, "dropped 3 m it is {hard} pieces");
        assert_eq!(table_dropped(1000, 0.02, x), 1, "set down it broke");
        assert_eq!(table_dropped(0, 3.0, x), 1, "with no reading it broke");
    }
}

/// A table of steel legs carrying a heavy top, a moving body at rest on
/// the ground, its legs heated past what they stand at: how many bodies it
/// makes of itself.
fn hot_table(bears: bool) -> usize {
    let mut m = Materials::default();
    let leg = m
        .add(Material {
            thermal: Some(Thermal::STEEL),
            weakens: Weakens::STEEL,
            ..steel(0.02, 1.0)
        })
        .unwrap();
    let rock = m
        .add(Material {
            crush_mpa: 300.0,
            knock_j: 90.0,
            ..Material::solid("rock", 2600.0)
        })
        .unwrap();
    let top = m
        .add(Material {
            crush_mpa: 275.0,
            shear_mpa: 159.0,
            modulus_mpa: 210_000.0,
            ..Material::solid("steel", 7850.0)
        })
        .unwrap();
    let mut ground = Object::new(S);
    for y in -8..16 {
        for x in -8..16 {
            for z in 0..GROUND {
                ground.set(IVec3::new(x, y, z), Some(Voxel::new(rock, 0)));
            }
        }
    }
    let mut p = Physics::new(m, surfaces(4), (Owner::Still, ground));
    p.set_rates(Rates {
        bodies_crush: false,
        ..p.rates()
    });
    let mut table = Object::new(S);
    for y in 0..5 {
        for x in 0..5 {
            for z in 3..7 {
                table.set(IVec3::new(x, y, z), Some(Voxel::new(top, 0)));
            }
        }
    }
    let legs = [(0, 0), (4, 0), (0, 4), (4, 4)];
    for (x, y) in legs {
        for z in 0..3 {
            table.set(IVec3::new(x, y, z), Some(Voxel::new(leg, 0)));
        }
    }
    let at = Vec3::new(0.0, 0.0, GROUND as f32 * S + 0.01);
    let id = p.add(table, Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
    p.set_bears_load(id, bears);
    let run = |p: &mut Physics, steps: u32| {
        for _ in 0..steps {
            p.step(STEP);
            p.knock_yields(|_| true, Owner::Body);
            p.give_way(|_| true, Owner::Body);
        }
    };
    run(&mut p, 120);
    assert_eq!(p.bodies().count(), 1, "cold it stands whole");
    for (x, y) in legs {
        for z in 0..3 {
            p.set_temperature(Owner::Body(id), IVec3::new(x, y, z), Some(900.0));
        }
    }
    run(&mut p, 240);
    p.bodies().count()
}

/// A moving body told to bears its load gives as a static body gives.
#[test]
fn a_bearing_body_gives_as_its_legs_heat() {
    assert_eq!(hot_table(false), 1, "a rigid body has nothing to give");
    assert!(hot_table(true) > 1, "the hot legs held");
}

/// A thin plate bolted along a deep girder shares its curvature, not its
/// moment: T7's walk along the load's path reads the plate its own span's
/// moment, far under the girder's, and the girder bears the rest.
#[test]
fn a_plate_beside_a_girder_is_not_read_the_girders_moment() {
    let mut m = Materials::default();
    let row = Material {
        crush_mpa: 275.0,
        shear_mpa: 159.0,
        modulus_mpa: 210_000.0,
        ..Material::solid("steel", 7850.0)
    };
    let steel = m.add(row.clone()).unwrap();
    let plate = m.share(steel, 0.05).unwrap();
    let mut o = Object::new(S);
    let n = 23;
    for x in [0, n] {
        for y in 0..=1 {
            for z in 0..TOP {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(steel, 0)));
            }
        }
    }
    for x in 0..=n {
        o.set(IVec3::new(x, 1, TOP), Some(Voxel::new(plate, 0)));
        for z in TOP..TOP + 4 {
            o.set(IVec3::new(x, 0, z), Some(Voxel::new(steel, 0)));
        }
    }
    let mut p = Physics::new(m, surfaces(2), (Owner::Still, o));
    p.set_system_rates(voxphys_systems::Rates {
        plates_share: true,
        ..p.system_rates()
    });
    assert!(p.stand().unconverged.is_empty());
    let at = |p: &Physics, y| {
        p.carries(Owner::Still, IVec3::new(n / 2, y, TOP))
            .unwrap()
            .moment_nm
    };
    let (girder, strip) = (at(&p, 0), at(&p, 1));
    assert!(
        strip < 0.25 * girder,
        "the plate is read {strip:.0} N·m, the girder {girder:.0}"
    );
}

/// A slab that cracks over a room comes down with the weight on it: earth
/// lying on it and on what holds it either side carries no tension, so it
/// hangs nothing up.
#[test]
fn a_cracked_slab_under_weight_only_matter_falls() {
    let (mut m, steel, slab) = rows(0.1);
    let till = m
        .add(Material {
            shear_mpa: 0.0,
            crush_mpa: 1.0,
            ..Material::solid("till", 1800.0)
        })
        .unwrap();
    let mut o = Object::new(S);
    let n = 12;
    for y in 0..3 {
        for x in -3..=n + 3 {
            if x <= 0 || x >= n {
                for z in 0..TOP {
                    o.set(IVec3::new(x, y, z), Some(Voxel::new(steel, 0)));
                }
            }
            o.set(IVec3::new(x, y, TOP), Some(Voxel::new(slab, 0)));
            for z in TOP + 1..TOP + 5 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(till, 0)));
            }
        }
    }
    let mut p = Physics::new(m, surfaces(3), (Owner::Still, o));
    p.stand();
    let mut fell = 0;
    for _ in 0..240 {
        p.step(STEP);
        fell += p.give_way(|_| true, Owner::Body).len();
    }
    assert!(fell > 0, "nothing came down");
}

/// A block on four columns with the two of one side cut: the two left carry
/// twice what they did and give, and with its weight's middle past them it
/// goes over that side, not straight down.
#[test]
fn a_block_cut_down_one_side_goes_over_that_way() {
    let mut m = Materials::default();
    let steel = m
        .add(Material {
            crush_mpa: 275.0,
            shear_mpa: 159.0,
            modulus_mpa: 210_000.0,
            ..Material::solid("steel", 7850.0)
        })
        .unwrap();
    let post = m.share(steel, 0.004).unwrap();
    let block = m
        .add(Material {
            brittle: true,
            crush_mpa: 30.0,
            knock_j: 54.0,
            shear_mpa: 30.0,
            bend_mpa: 30.0,
            modulus_mpa: 30_000.0,
            ..Material::solid("concrete", 2400.0)
        })
        .unwrap();
    let ground = m.add(Material::solid("ground", 2400.0)).unwrap();
    let mut o = Object::new(S);
    for x in -12..=16 {
        for y in -12..=16 {
            for z in 0..GROUND {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(ground, 0)));
            }
        }
    }
    for (x, y) in [(0, 0), (0, 4), (4, 0), (4, 4)] {
        for z in GROUND..GROUND + 2 {
            o.set(IVec3::new(x, y, z), Some(Voxel::new(post, 0)));
        }
    }
    for (x, y) in (0..5).flat_map(|x| (0..5).map(move |y| (x, y))) {
        for z in GROUND + 2..GROUND + 12 {
            o.set(IVec3::new(x, y, z), Some(Voxel::new(block, 0)));
        }
    }
    let mut p = Physics::new(m, surfaces(4), (Owner::Still, o));
    assert!(p.stand().over.is_empty(), "it stands");
    let cut: Vec<IVec3> = (GROUND..GROUND + 2)
        .flat_map(|z| [IVec3::new(4, 0, z), IVec3::new(4, 4, z)])
        .collect();
    p.knock(Owner::Still, &cut, Owner::Body);
    let mut tilt = 1.0f32;
    for _ in 0..120 * 4 {
        p.step(STEP);
        p.knock_yields(|_| true, Owner::Body);
        p.give_way(|_| true, Owner::Body);
        tilt = p
            .bodies()
            .map(|(_, b)| (b.pose().rot * Vec3::Z).z)
            .fold(tilt, f32::min);
    }
    assert!(tilt < 0.2, "the block stayed upright: up.z {tilt:.3}");
}
