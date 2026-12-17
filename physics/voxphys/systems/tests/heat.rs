//! Heat in the matter: conduction, exchange with a stated gas, insulation,
//! crush heat and the energy books, against published numbers.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use glam::{IVec2, IVec3, Quat, Vec3};
use voxphys::{Kind, Owner, Surface, Surfaces};
use voxphys_matter::{Material, MaterialId, Materials, Object, Pose, Table16, Thermal, Voxel};
use voxphys_systems::{Air, Face, Gas, Surroundings};

type Physics = voxphys_systems::Physics<Owner>;

const STEP: f32 = 1.0 / 120.0;
const SIGMA: f64 = 5.670374e-8;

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

/// erfc, to 1.2e-7 (Numerical Recipes' Chebyshev fit).
fn erfc(x: f64) -> f64 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.5 * z);
    let poly = -z * z - 1.26551223
        + t * (1.00002368
            + t * (0.37409196
                + t * (0.09678418
                    + t * (-0.18628806
                        + t * (0.27886807
                            + t * (-1.13520398
                                + t * (1.48851587 + t * (-0.82215223 + t * 0.17087277))))))));
    let r = t * poly.exp();
    if x >= 0.0 { r } else { 2.0 - r }
}

/// T1, Carslaw & Jaeger's semi-infinite solid: a steel bar of 1/20 m
/// voxels (k 45 W/m·K, c 600 J/kg·K, ρ 7850: α = 9.55e-6 m²/s), its faces
/// losing nothing, one end held 500 K over ambient. At 600 s its
/// temperature rise is θ_s erfc(x/(2√(αt))), within 2 % of θ_s at voxels 2
/// to 8 from the end.
#[test]
fn a_bar_heated_at_one_end_follows_the_error_function() {
    let s = 0.05;
    let (k, c, rho) = (45.0, 600.0, 7850.0);
    let thermal = Thermal {
        conductivity: Table16::constant(k),
        specific_heat: Table16::constant(c),
        emissivity: 0.7,
    };
    let mut m = Materials::default();
    m.add(Material {
        thermal: Some(thermal),
        ..Material::solid("steel", rho)
    });
    let mut bar = Object::new(s);
    for x in 0..40 {
        bar.set(IVec3::new(x, 0, 0), Some(Voxel::new(MaterialId(0), 0)));
    }
    let mut p = Physics::new(m, surfaces(1), (Owner::Still, bar));
    p.set_air(Air {
        surface_loss: false,
        ..Air::default()
    });
    let ambient = p.air().ambient_c;
    p.set_temperature(Owner::Still, IVec3::ZERO, Some(ambient + 500.0));
    let seconds: f64 = 600.0;
    for _ in 0..(seconds * 120.0) as usize {
        p.step(STEP);
    }
    let alpha = f64::from(k) / (f64::from(rho) * f64::from(c));
    let spread = 2.0 * (alpha * seconds).sqrt();
    for i in 2..=8 {
        let x = f64::from(i) * f64::from(s);
        let want = 500.0 * erfc(x / spread);
        let got = f64::from(p.temperature(Owner::Still, IVec3::new(i, 0, 0)) - ambient);
        eprintln!("voxel {i}: {got:.2} K against {want:.2} K");
        assert!(
            (got - want).abs() < 0.02 * 500.0,
            "voxel {i}: {got:.2} K, not {want:.2} K"
        );
    }
}

/// A steel block (with `thermal`) driven at 15 m/s through a 3 mm sheet,
/// half of it of a row with `thermal` and half of one without.
fn crushing() -> (Physics, MaterialId) {
    let s = 1.0 / 32.0;
    let mut m = Materials::default();
    let steel = Material {
        crush_mpa: 250.0,
        knock_j: 120.0,
        thermal: Some(Thermal::STEEL),
        ..Material::solid("steel", 7850.0)
    };
    let hot = Material {
        fill: 0.003 / s,
        of: Some(MaterialId(0)),
        ..steel.clone()
    };
    let cold = Material {
        thermal: None,
        name: "cold sheet".into(),
        ..hot.clone()
    };
    m.add(steel);
    let hot = m.add(hot).unwrap();
    m.add(cold);
    let mut sheet = Object::new(s);
    for z in -20..20 {
        for y in -20..20 {
            let row = if y < 0 { 1 } else { 2 };
            sheet.set(IVec3::new(0, y, z), Some(Voxel::new(MaterialId(row), 0)));
        }
    }
    let mut p = Physics::new(m, surfaces(3), (Owner::Still, sheet));
    p.set_gravity(Vec3::ZERO);
    let mut block = Object::new(s);
    for z in 0..8 {
        for y in 0..8 {
            for x in 0..16 {
                block.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
            }
        }
    }
    let at = Pose::new(Vec3::new(-0.55, -0.125, -0.125), Quat::IDENTITY);
    let id = p.add(block, at, Kind::Dynamic);
    p.set_velocity(id, Vec3::X * 15.0, Vec3::ZERO);
    (p, hot)
}

/// T15, Taylor & Quinney (1934): the heat booked from crushing is 0.9 of
/// the work the contacts did giving, on the rows with `thermal` only,
/// every step, to 1e-6.
#[test]
fn crushing_heats_by_nine_tenths_of_its_work() {
    let (mut p, hot) = crushing();
    let (mut before, mut thermal_work, mut cold_work) = (0.0f64, 0.0f64, 0.0f64);
    for _ in 0..60 {
        p.step(STEP);
        let want: f64 = p
            .yields()
            .iter()
            .filter(|y| y.material == MaterialId(0) || y.material == hot)
            .map(|y| 0.9 * f64::from(y.work))
            .sum();
        cold_work += p
            .yields()
            .iter()
            .filter(|y| y.material != MaterialId(0) && y.material != hot)
            .map(|y| f64::from(y.work))
            .sum::<f64>();
        let crush = p.ledger().crush;
        let booked = crush - before;
        assert!(
            (booked - want).abs() <= 1e-6 * want.max(1e-9),
            "booked {booked} J, not 0.9 × the work, {want} J"
        );
        thermal_work += want;
        before = crush;
        let through: Vec<IVec3> = p
            .yields()
            .iter()
            .filter(|y| y.through)
            .map(|y| y.voxel)
            .collect();
        p.knock(Owner::Still, &through, Owner::Body);
    }
    eprintln!("crush heat {thermal_work:.0} J booked; {cold_work:.0} J of work on the cold row");
    assert!(thermal_work > 0.0 && cold_work > 0.0, "both halves gave");
}

/// T2 (first half), the first law: a closed concrete cube (1 cm voxels,
/// its faces losing nothing) with a hot core, 10,000 heat ticks, a voxel
/// knocked out and a piece split off in the middle of a tick (the piece
/// falling back onto it, its contacts conducting): the books balance at
/// every step to 1e-4 of the energy moved.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_cubes_books_balance_through_edits_in_a_tick() {
    let s = 0.01;
    let mut m = Materials::default();
    m.add(Material {
        crush_mpa: 30.0,
        knock_j: 54.0,
        thermal: Some(Thermal::CONCRETE),
        ..Material::solid("concrete", 2300.0)
    });
    let mut cube = Object::new(s);
    for z in 0..16 {
        for y in 0..16 {
            for x in 0..16 {
                cube.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
            }
        }
    }
    let mut p = Physics::new(m, surfaces(1), (Owner::Still, cube));
    p.set_air(Air {
        surface_loss: false,
        ..Air::default()
    });
    for z in 6..10 {
        for y in 6..10 {
            for x in 6..10 {
                let v = IVec3::new(x, y, z);
                p.set_temperature(Owner::Still, v, Some(520.0));
                p.set_temperature(Owner::Still, v, None);
            }
        }
    }
    // (What the core was given, and every book, counted from nought.)
    let stored0 = p.ledger().added;
    let mut worst: f64 = 0.0;
    for step in 0..120_000usize {
        p.step(STEP);
        if step == 60_006 {
            p.edit(Owner::Still, &[(IVec3::new(9, 9, 9), None)]);
        }
        if step == 60_030 {
            // (A slab off the top: its face to the rest knocked out.)
            let cut: Vec<(IVec3, Option<Voxel>)> = (0..16)
                .flat_map(|y| (0..16).map(move |x| (IVec3::new(x, y, 12), None)))
                .collect();
            p.edit(Owner::Still, &cut);
            let from: Vec<IVec3> = cut.iter().map(|(v, _)| *v + IVec3::Z).collect();
            let made = p.release(Owner::Still, &from, Owner::Body);
            assert_eq!(made.len(), 1, "the slab is let go");
        }
        let l = p.ledger();
        let off = l.imbalance(0.0).abs();
        worst = worst.max(off / stored0);
        assert!(
            off <= 1e-4 * stored0,
            "step {step}: the books are {off} J out of {stored0} J"
        );
    }
    let l = p.ledger();
    eprintln!("books: {l:?}; worst {worst:.2e} of {stored0:.0} J");
    assert!(l.gone > 0.0, "the knocked voxel took its heat");
}

/// ISO 834's standard fire: the gas at `t` (s), °C (EN 1991-1-2 eq. 3.4).
fn iso(t: f64) -> f64 {
    20.0 + 345.0 * (8.0 * t / 60.0 + 1.0).log10()
}

/// EN 1993-1-2 §3.4.1.2's specific heat of steel (J/kg·K) at `t` °C.
fn steel_c(t: f64) -> f64 {
    if t < 600.0 {
        425.0 + 0.773 * t - 1.69e-3 * t * t + 2.22e-6 * t * t * t
    } else if t < 735.0 {
        666.0 + 13002.0 / (738.0 - t)
    } else if t < 900.0 {
        545.0 + 17820.0 / (t - 731.0)
    } else {
        650.0
    }
}

/// The ISO gas, from a clock the test keeps, on the faces whose ways are
/// in `faces` (`Face::dir`); the rest adiabatic.
struct IsoGas {
    clock: Arc<AtomicU32>,
    faces: Vec<u8>,
}

impl Surroundings for IsoGas {
    fn gas(&self, face: &Face) -> Gas {
        if !self.faces.contains(&face.dir) {
            return Gas::NONE;
        }
        let t = iso(f64::from(f32::from_bits(
            self.clock.load(Ordering::Relaxed),
        ))) as f32;
        Gas {
            t_c: t,
            alpha: 25.0,
            t_rad_c: t,
            eps_rad: 0.7,
            extra_w_m2: 0.0,
        }
    }
}

/// One steel voxel (0.25 m, fill `fill`) as the still matter, in the ISO
/// gas on `faces` of its faces, coated with `coat_kg` of insulation (row
/// 1) if any; its temperatures at `at` (s) given.
fn heated_voxel(fill: f32, faces: &[u8], coat_kg: f32, at: &[f64]) -> Vec<f64> {
    let s = 0.25;
    let mut m = Materials::default();
    let steel = m
        .add(Material {
            thermal: Some(Thermal::STEEL),
            ..Material::solid("steel", 7850.0)
        })
        .unwrap();
    let insulation = m
        .add(Material {
            crush_mpa: 0.1,
            thermal: Some(Thermal::INSULATION),
            ..Material::solid("sprayed insulation", 300.0)
        })
        .unwrap();
    let row = m.share(steel, fill).unwrap();
    let mut o = Object::new(s);
    o.set(IVec3::ZERO, Some(Voxel::new(row, 0)));
    if coat_kg > 0.0 {
        o.lay_coat(IVec3::ZERO, insulation, coat_kg);
    }
    let mut p = Physics::new(m, surfaces(3), (Owner::Still, o));
    let clock = Arc::new(AtomicU32::new(0.0f32.to_bits()));
    p.set_surroundings(Some(Box::new(IsoGas {
        clock: clock.clone(),
        faces: faces.to_vec(),
    })));
    let mut out = Vec::new();
    let mut n = 0usize;
    for &t in at {
        while (n as f64) * f64::from(STEP) < t - 1e-9 {
            let now = ((n as f64 + 0.5) * f64::from(STEP)) as f32;
            clock.store(now.to_bits(), Ordering::Relaxed);
            p.step(STEP);
            n += 1;
        }
        out.push(f64::from(p.temperature(Owner::Still, IVec3::ZERO)));
    }
    out
}

/// EN 1993-1-2 eq. 4.25 stepped at 5 s from 20 °C: unprotected steel of
/// section factor `am_v` (1/m) in the ISO gas, α_c 25, ε 0.7; its
/// temperatures at `at` (s).
fn eq_4_25(am_v: f64, at: &[f64]) -> Vec<f64> {
    let (mut t, mut theta, dt) = (0.0, 20.0, 5.0);
    let mut out = Vec::new();
    for &end in at {
        while t < end - 1e-9 {
            let g = iso(t);
            let net =
                25.0 * (g - theta) + 0.7 * SIGMA * ((g + 273.0).powi(4) - (theta + 273.0).powi(4));
            theta += am_v / (steel_c(theta) * 7850.0) * net * dt;
            t += dt;
        }
        out.push(theta);
    }
    out
}

/// T3, EN 1993-1-2 §4.2.5.1: a steel voxel of fill f exposed on n faces
/// (A_m/V = n/(f s)) in the ISO 834 gas through a fixed `Surroundings`
/// heats as eq. 4.25 stepped at 5 s with the exact c_a(θ): within 5 % of
/// the rise at 10, 15 and 20 minutes.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_steel_voxel_heats_in_the_standard_fire_as_the_eurocode_steps_it() {
    let at = [600.0, 900.0, 1200.0];
    for (fill, faces) in [(0.22f32, vec![0u8, 1, 2, 3]), (0.5, vec![0, 2, 4])] {
        let am_v = faces.len() as f64 / (f64::from(fill) * 0.25);
        let want = eq_4_25(am_v, &at);
        let got = heated_voxel(fill, &faces, 0.0, &at);
        for ((t, w), g) in at.iter().zip(&want).zip(&got) {
            let rise = w - 20.0;
            eprintln!("A/V {am_v:.0} 1/m at {t} s: {g:.1} °C against {w:.1} °C");
            assert!(
                (g - w).abs() < 0.05 * rise,
                "A/V {am_v:.0} at {t} s: {g:.1}, not {w:.1} °C"
            );
        }
    }
}

/// T10 (first half), EN 1993-1-2 §4.2.5.2: T3's voxel at A_p/V = 100 1/m
/// under 20 mm of sprayed insulation (0.12 W/m·K, 300 kg/m³), in the ISO
/// gas, heats as eq. 4.27 with φ = 0 stepped at 5 s: within 5 % of the
/// rise at 30 and 60 minutes.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn insulated_steel_heats_as_the_eurocode_steps_it() {
    let at = [1800.0, 3600.0];
    let (fill, faces) = (0.16f32, vec![0u8, 1, 2, 3]);
    let am_v = faces.len() as f64 / (f64::from(fill) * 0.25);
    // (The coat over all six of its bare faces, 20 mm thick.)
    let coat_kg = 0.02 * 300.0 * 6.0 * 0.25 * 0.25;
    let got = heated_voxel(fill, &faces, coat_kg, &at);
    let (mut t, mut theta, dt) = (0.0, 20.0, 5.0);
    let mut want = Vec::new();
    for &end in &at {
        while t < end - 1e-9 {
            let rise = (0.12 / 0.02) * am_v / (steel_c(theta) * 7850.0) * (iso(t) - theta) * dt;
            theta += rise.max(0.0);
            t += dt;
        }
        want.push(theta);
    }
    for ((t, w), g) in at.iter().zip(&want).zip(&got) {
        eprintln!("protected at {t} s: {g:.1} °C against {w:.1} °C");
        assert!(
            (g - w).abs() < 0.05 * (w - 20.0),
            "at {t} s: {g:.1}, not {w:.1} °C"
        );
    }
}

/// A coated steel floor (0.1 m voxels, its top coated with sprayed
/// insulation stripped above 0.1 MPa) under a block 0.5 m tall pressing it
/// at `mu` of that by its weight. Gives the voxels stripped, and the most
/// a sample pressed (Pa).
fn pressed_coat(mu: f32) -> (usize, f32) {
    let s = 0.1;
    let g = 9.80665;
    let mut m = Materials::default();
    let stiff = |m: Material| Material {
        crush_mpa: 250.0,
        knock_j: 120.0,
        modulus_mpa: 210_000.0,
        poisson: 0.3,
        ..m
    };
    m.add(Material {
        thermal: Some(Thermal::STEEL),
        ..stiff(Material::solid("steel", 7850.0))
    });
    let insulation = m
        .add(Material {
            crush_mpa: 0.1,
            thermal: Some(Thermal::INSULATION),
            ..Material::solid("sprayed insulation", 300.0)
        })
        .unwrap();
    let heavy = mu * 0.1e6 / (g * 0.5);
    m.add(stiff(Material::solid("weight", heavy)));
    let mut floor = Object::from_columns(s, (IVec2::splat(-8), IVec2::splat(8)), |_, _, out| {
        out.push((-16, 0, Voxel::new(MaterialId(0), 0)));
    });
    for y in -8..8 {
        for x in -8..8 {
            floor.lay_coat(IVec3::new(x, y, -1), insulation, 0.02 * 300.0 * s * s);
        }
    }
    let mut p = Physics::new(m, surfaces(3), (Owner::Still, floor));
    let mut block = Object::new(s);
    for z in 0..5 {
        for y in 0..4 {
            for x in 0..4 {
                block.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(2), 0)));
            }
        }
    }
    p.add(
        block,
        Pose::new(Vec3::new(-0.2, -0.2, 0.0), Quat::IDENTITY),
        Kind::Dynamic,
    );
    let (mut stripped, mut peak) = (0, 0.0f32);
    for _ in 0..240 {
        p.step(STEP);
        stripped += p.gave().len();
        let pressed = |r: &voxphys::Report| r.peak.max(r.force / (r.samples as f32 * s * s));
        peak = p.reports().iter().map(pressed).fold(peak, f32::max);
    }

    (stripped, peak)
}

/// T10 (second half): a contact pressing an insulating coat at 0.9 of its
/// row's `crush_mpa` keeps it; at 1.1, strips it.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_coat_pressed_past_its_strength_is_stripped() {
    let (kept, low) = pressed_coat(0.9);
    let (stripped, high) = pressed_coat(1.1);
    eprintln!(
        "at 0.9: {kept} stripped, peak {low:.0} Pa; at 1.1: {stripped} stripped, peak {high:.0} Pa"
    );
    assert_eq!(kept, 0, "kept at 0.9");
    assert!(stripped > 0, "stripped at 1.1");
}

/// Glass falls out of its frame hot: a row that gives into nothing at
/// 300 °C (`Gives`, no latent heat) is knocked out once a voxel of it
/// passes that, told in `gave()` as `FellOut`, and one under it stays.
#[test]
fn glass_past_the_temperature_it_gives_at_falls_out() {
    let mut m = Materials::default();
    let frame = m
        .add(Material {
            thermal: Some(Thermal::STEEL),
            ..Material::solid("frame", 7850.0)
        })
        .unwrap();
    let glass = m
        .add(Material {
            thermal: Some(Thermal::GLASS),
            gives: Some(voxphys_matter::Gives {
                at_c: 300.0,
                latent_j_kg: 0.0,
                into: None,
            }),
            ..Material::solid("glass", 2500.0)
        })
        .unwrap();
    let s = 0.1;
    let mut o = Object::new(s);
    for x in 0..3 {
        o.set(IVec3::new(x, 0, 0), Some(Voxel::new(frame, 0)));
    }
    o.set(IVec3::new(0, 0, 1), Some(Voxel::new(glass, 0)));
    o.set(IVec3::new(2, 0, 1), Some(Voxel::new(glass, 0)));
    let mut p = Physics::new(m, surfaces(2), (Owner::Still, o));
    // (One pane taken to about 400 °C, the other left cold.)
    let kg = 2500.0 * f64::from(s).powi(3);
    p.heat(Owner::Still, IVec3::new(0, 0, 1), kg * 840.0 * 380.0);
    let mut fell = Vec::new();
    for _ in 0..240 {
        p.step(STEP);
        fell.extend(
            p.gave()
                .iter()
                .filter(|g| g.how == voxphys_systems::How::FellOut)
                .map(|g| g.voxel),
        );
        p.give_way(|_| true, Owner::Body);
    }
    let o = p.object(Owner::Still).unwrap();
    assert!(
        o.get(IVec3::new(0, 0, 1)).is_none(),
        "the hot pane fell out"
    );
    assert!(o.get(IVec3::new(2, 0, 1)).is_some(), "the cold pane stays");
    assert!(
        fell.contains(&IVec3::new(0, 0, 1)),
        "told as FellOut: {fell:?}"
    );
}
