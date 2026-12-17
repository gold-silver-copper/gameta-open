//! Fire in the matter: solid fuels lit by the flux-time product, burning
//! and charring; pools lit at their flash point; against published
//! numbers.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use glam::{IVec3, Vec3};
use voxphys::{Owner, Surface, Surfaces};
use voxphys_matter::{Burns, Flows, Material, MaterialId, Materials, Object, Thermal, Voxel};
use voxphys_systems::{Burner, Face, Gas, Surroundings};

type Physics = voxphys_systems::Physics<Owner>;

const STEP: f32 = 1.0 / 120.0;
/// A heat tick at the default rates (s).
const TICK: f64 = 0.1;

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

/// A table with wood (row 0, its burn rows after it) as softwood is
/// stated (`Thermal::WOOD`, `Burns::WOOD`).
fn wood_table() -> (Materials, MaterialId) {
    let mut m = Materials::default();
    let wood = m
        .add(Material {
            thermal: Some(Thermal::WOOD),
            burns: Some(Burns::WOOD),
            ..Material::solid("wood", 450.0)
        })
        .unwrap();
    (m, wood)
}

/// A fixed flux on the faces looking up (W/m², absorbed), convection to
/// ambient air there; nothing on the others.
struct Panel {
    flux: f32,
}

impl Surroundings for Panel {
    fn gas(&self, face: &Face) -> Gas {
        if face.dir != 4 {
            return Gas::NONE;
        }
        Gas {
            t_c: 20.0,
            alpha: 10.0,
            t_rad_c: 20.0,
            eps_rad: 0.0,
            extra_w_m2: self.flux,
        }
    }
}

/// A wood block (4 × 4 × 4 voxels of 2 cm) whose top faces take `flux`
/// (W/m²): the time (s) its first voxel lights, within `most` s.
fn lights_under(flux: f32, most: f64) -> Option<f64> {
    let (m, wood) = wood_table();
    let mut o = Object::new(0.02);
    for x in 0..4 {
        for y in 0..4 {
            for z in 0..4 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(wood, 0)));
            }
        }
    }
    let mut p = Physics::new(m, surfaces(8), (Owner::Still, o));
    p.set_surroundings(Some(Box::new(Panel { flux })));
    let steps = (most / f64::from(STEP)).ceil() as usize;
    for n in 1..=steps {
        p.step(STEP);
        let lit = p
            .object(Owner::Still)
            .unwrap()
            .layers()
            .burn
            .bricks()
            .any(|(_, b)| b.iter().any(|b| b.state == 2));
        if lit {
            return Some(n as f64 * f64::from(STEP));
        }
    }
    None
}

/// The thermally thick piloted ignition time (Drysdale; Quintiere)
/// `(π/4) kρc ((T_ig − T_0)/q'')²` of wood's rows at flux `q` (W/m²), with
/// their apparent ignition `kρc`.
fn ignition_time(q: f64) -> f64 {
    let rise = f64::from(Burns::WOOD.ignites_c) - 20.0;
    std::f64::consts::FRAC_PI_4 * f64::from(Burns::WOOD.ignition_inertia) * (rise / q).powi(2)
}

/// T22: a wood face under a fixed 30 kW/m² lights when its flux-time
/// product reaches `(π/4) kρc (T_ig − T_0)²`, the thermally thick
/// ignition time from its row, within one heat tick; under 8 kW/m² (below
/// its 12 kW/m² critical flux) it never lights in 600 s.
#[test]
fn a_wood_face_lights_at_its_thermally_thick_ignition_time() {
    let want = ignition_time(30e3);
    let got = lights_under(30e3, 150.0).expect("lit at 30 kW/m²");
    eprintln!("30 kW/m²: lit at {got:.3} s against {want:.3} s");
    assert!(
        (got - want).abs() <= TICK + 1e-6,
        "lit at {got} s, not {want} s"
    );
    assert_eq!(
        lights_under(8e3, 600.0),
        None,
        "lit under its critical flux"
    );
}

/// T22's second check (A5): piloted ignition of a softwood face at 30
/// kW/m² against Babrauskas' 60-100 s (±50 %: 30-150 s), through wood's
/// apparent ignition `kρc` (`Burns::ignition_inertia`).
#[test]
fn a_softwood_face_at_30_kw_lights_in_babrauskas_time() {
    let got = lights_under(30e3, 300.0).expect("lit");
    eprintln!("30 kW/m²: lit at {got:.1} s");
    assert!((30.0..=150.0).contains(&got), "lit at {got:.1} s");
}

/// The ISO 834 standard fire (°C) at `t` s (EN 1991-1-2 eq. 3.4).
fn iso(t: f64) -> f64 {
    20.0 + 345.0 * (8.0 * t / 60.0 + 1.0).log10()
}

/// The ISO gas on the faces looking up (α 25, ε 0.8: EN 1991-1-2 §3.1,
/// EN 1995-1-2 for timber), nothing on the others.
struct IsoTop {
    clock: Arc<AtomicU32>,
}

impl Surroundings for IsoTop {
    fn gas(&self, face: &Face) -> Gas {
        if face.dir != 4 {
            return Gas::NONE;
        }
        let t = iso(f64::from(f32::from_bits(
            self.clock.load(Ordering::Relaxed),
        ))) as f32;
        Gas {
            t_c: t,
            alpha: 25.0,
            t_rad_c: t,
            eps_rad: 0.8,
            extra_w_m2: 0.0,
        }
    }
}

/// A softwood slab (2 × 2 voxels of 1/128 m, 24 deep, in a mould that
/// takes no heat) with its top in the ISO gas: the depth (mm) burned (to char or through) of one of its
/// voxel columns at each of `at` (s), give_way applied every step; the
/// flame's flux on wood's burning faces `flame` (kW/m²).
fn charred(flame: f32, at: &[f64]) -> Vec<f64> {
    let mut m = Materials::default();
    let burns = Burns {
        flame_kw_m2: flame,
        ..Burns::WOOD
    };
    let wood = m
        .add(Material {
            thermal: Some(Thermal::WOOD),
            burns: Some(burns),
            ..Material::solid("softwood", 450.0)
        })
        .unwrap();
    // (A mould round it that takes no heat: its sides are the slab's.)
    let mould = m.add(Material::solid("mould", 1000.0)).unwrap();
    let s = 1.0 / 128.0;
    let depth = 24;
    let mut o = Object::new(s);
    for x in -1..3 {
        for y in -1..3 {
            let row = if (0..2).contains(&x) && (0..2).contains(&y) {
                wood
            } else {
                mould
            };
            for z in 0..depth {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(row, 0)));
            }
        }
    }
    let mut p = Physics::new(m, surfaces(8), (Owner::Still, o));
    let clock = Arc::new(AtomicU32::new(0.0f32.to_bits()));
    p.set_surroundings(Some(Box::new(IsoTop {
        clock: clock.clone(),
    })));
    let full = 450.0 * (1.0 - f64::from(burns.char)) * f64::from(s).powi(3);
    let mut out = Vec::new();
    let mut n = 0usize;
    for &t in at {
        while (n as f64) * f64::from(STEP) < t - 1e-9 {
            let now = ((n as f64 + 0.5) * f64::from(STEP)) as f32;
            clock.store(now.to_bits(), Ordering::Relaxed);
            p.step(STEP);
            p.give_way(|_| true, Owner::Body);
            n += 1;
        }
        let o = p.object(Owner::Still).unwrap();
        if std::env::var("CHAR_DEBUG").is_ok() {
            for z in (0..depth).rev().take(8) {
                let v = IVec3::new(0, 0, z);
                eprintln!(
                    "  t {t} z {z}: {:?} {:?} {:.1} °C",
                    o.get(v).map(|v| v.material),
                    o.layers().burn.get(v),
                    p.temperature(Owner::Still, v)
                );
            }
        }
        let burned: f64 = (0..depth)
            .map(|z| {
                let v = IVec3::new(0, 0, z);
                let b = o.layers().burn.get(v);
                match (o.get(v), b.state) {
                    (None, _) => 1.0,
                    (Some(_), 0 | 1) => 0.0,
                    (Some(_), _) => 1.0 - f64::from(b.fuel_kg) / full,
                }
            })
            .sum();
        out.push(burned * f64::from(s) * 1000.0);
    }
    let books = p.ledger();
    let moved = books.released + books.added + books.air.abs() + books.boiled;
    let off = books.imbalance(0.0) / moved;
    eprintln!("books: {books:?}, imbalance {off:.2e} of what moved");
    assert!(off.abs() < 1e-4, "the books are off by {off:.2e}");
    out
}

/// T21, EN 1995-1-2 §3.4.2, Table 3.1: a softwood slab's face in the ISO
/// gas chars at β0 = 0.65 mm/min. `Burns::WOOD.flame_kw_m2` is fitted on
/// the 30-minute point (19.5 mm) and held; the 60-minute point (39 mm)
/// is then within 25 %.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_softwood_slab_chars_at_the_eurocodes_rate() {
    let got = charred(Burns::WOOD.flame_kw_m2, &[1800.0, 3600.0]);
    eprintln!(
        "flame {} kW/m²: {:.1} mm at 30 min (19.5), {:.1} mm at 60 min (39.0)",
        Burns::WOOD.flame_kw_m2,
        got[0],
        got[1]
    );
    assert!(
        (got[0] - 19.5).abs() < 0.1 * 19.5,
        "the fit: {:.1} mm at 30 min",
        got[0]
    );
    assert!(
        (got[1] - 39.0).abs() < 0.25 * 39.0,
        "{:.1} mm at 60 min",
        got[1]
    );
}

/// The fit for T21 (not a test of the engine): the char depths at 30 and
/// 60 minutes for the flame flux in `FLAME` (kW/m²).
#[test]
#[ignore = "probe: FLAME=<kW/m²> cargo test --test fire -- --ignored char_probe"]
fn char_probe() {
    let flame: f32 = std::env::var("FLAME")
        .ok()
        .and_then(|f| f.parse().ok())
        .unwrap_or(25.0);
    let got = charred(flame, &[600.0, 1200.0, 1800.0, 2700.0, 3600.0]);
    eprintln!("flame {flame} kW/m²: 10/20/30/45/60 min: {got:.1?} mm");
}

/// A concrete pan (12 × 12 voxels of 0.1 m, a rim one voxel high) with
/// `litres` of Jet A in it at `t_c` (°C, the pan held there too) and a
/// small burner 10 cm over the middle of the pool: whether a film is lit
/// after 10 s.
fn pool_lit(t_c: f32) -> bool {
    let mut m = Materials::default();
    let concrete = m
        .add(Material {
            thermal: Some(Thermal::CONCRETE),
            ..Material::solid("concrete", 2300.0)
        })
        .unwrap();
    let jet = m
        .add(Material::liquid("Jet A", 800.0, Flows::KEROSENE))
        .unwrap();
    let s = 0.1;
    let mut o = Object::new(s);
    for x in 0..12 {
        for y in 0..12 {
            o.set(IVec3::new(x, y, 0), Some(Voxel::new(concrete, 0)));
            if x == 0 || y == 0 || x == 11 || y == 11 {
                o.set(IVec3::new(x, y, 1), Some(Voxel::new(concrete, 0)));
            }
        }
    }
    let mut p = Physics::new(m, surfaces(8), (Owner::Still, o));
    for x in 0..12 {
        for y in 0..12 {
            p.set_temperature(Owner::Still, IVec3::new(x, y, 0), Some(t_c));
        }
    }
    p.pour(Owner::Still, Vec3::new(0.6, 0.6, 0.3), jet, 0.02);
    for _ in 0..240 {
        p.step(STEP);
    }
    // (The pool at t_c: its films' temperature written, as the pan's is.)
    let o = p.object_mut(Owner::Still).unwrap();
    let mut films = Vec::new();
    for (key, b) in o.layers().films.bricks() {
        for (i, f) in b.iter().enumerate() {
            if f.lower.1 + f.upper.1 > 0.0 {
                let i = i as i32;
                films.push((IVec3::new(key.x * 8 + i % 8, key.y * 8 + i / 8, key.z), *f));
            }
        }
    }
    assert!(!films.is_empty(), "a pool");
    for (at, mut f) in films {
        f.theta = t_c - 20.0;
        o.layers_mut().films.set(at, f);
    }
    let surface = p
        .films(Owner::Still)
        .iter()
        .map(|f| f.top.z)
        .fold(0.0f32, f32::max);
    p.add_burner(Burner {
        at: Vec3::new(0.6, 0.6, surface + 0.1),
        power_w: 500.0,
        diameter_m: 0.02,
        radiant: 0.3,
    });
    for _ in 0..1200 {
        p.step(STEP);
    }
    p.films(Owner::Still).iter().any(|f| f.lit)
}

/// T20, ASTM D1655 (Jet A's flash point ≥ 38 °C): a small Jet A pool with
/// a pilot 10 cm over it is not lit within 10 s at 20 and 30 °C, and is
/// at 45 and 60 °C.
#[test]
fn a_jet_a_pool_lights_from_a_pilot_only_over_its_flash_point() {
    for (t, lit) in [(20.0, false), (30.0, false), (45.0, true), (60.0, true)] {
        assert_eq!(pool_lit(t), lit, "a pool at {t} °C");
    }
}

/// A fuel voxel of `burns` (wood's rows otherwise, 5 cm) set in a mould
/// that takes no heat, its top face alone under a fixed `flux` (W/m²),
/// lit at once: the books and gave() after `seconds`, with give_way
/// applied every step; the steps each burn row was told at.
fn burnt_under(
    burns: Burns,
    flux: f32,
    seconds: f64,
) -> (Physics, Vec<(usize, voxphys_systems::How)>) {
    let mut m = Materials::default();
    let fuel = m
        .add(Material {
            thermal: Some(Thermal::WOOD),
            burns: Some(burns),
            ..Material::solid("fuel", 450.0)
        })
        .unwrap();
    let mould = m.add(Material::solid("mould", 1000.0)).unwrap();
    let mut o = Object::new(0.05);
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=0 {
                let row = if x == 0 && y == 0 && z == 0 {
                    fuel
                } else {
                    mould
                };
                o.set(IVec3::new(x, y, z), Some(Voxel::new(row, 0)));
            }
        }
    }
    let mut p = Physics::new(m, surfaces(16), (Owner::Still, o));
    p.set_surroundings(Some(Box::new(Panel { flux })));
    assert!(p.ignite(Owner::Still, IVec3::ZERO), "lit");
    let mut told = Vec::new();
    for n in 1..=(seconds / f64::from(STEP)).ceil() as usize {
        p.step(STEP);
        told.extend(p.gave().iter().map(|g| (n, g.how)));
        p.give_way(|_| true, Owner::Body);
    }
    (p, told)
}

/// Tewarson's burning rate (SFPE Handbook): a fuel's bare face burns at
/// `m'' = (q''_f + q''_e − q''_loss)/L_g`, here its own flame's 5 kW/m²
/// and a fixed 50 kW/m² less the convection (10 W/m²K) of a surface at its
/// ignition temperature: its fuel over its char goes in `fuel/(m'' A)`
/// (its fuel kept in f32: to 1e-4),
/// within a heat tick, stepping down its four burn rows to its char (each
/// told Charred), and the heat released is the fuel burned times its heat
/// of combustion. With no char it burns through and is knocked out
/// (BurntOut).
#[test]
fn a_burning_face_gasifies_at_tewarsons_rate_down_to_its_char() {
    let w = Burns::WOOD;
    let net = 50e3 + f64::from(w.flame_kw_m2) * 1e3 - 10.0 * (f64::from(w.ignites_c) - 20.0);
    let rate = net / (f64::from(w.gasify_mj_kg) * 1e6) * 0.05 * 0.05;
    let fuel = 450.0 * (1.0 - f64::from(w.char)) * 0.05f64.powi(3);
    let want = fuel / rate;
    let (p, told) = burnt_under(w, 50e3, want + 1.0);
    let books = p.fire_books();
    eprintln!(
        "burned {:.6} kg of {fuel:.6} in {want:.2} s; told {told:?}",
        books.burned_kg
    );
    assert!(
        (books.burned_kg - fuel).abs() < 1e-4 * fuel,
        "burned {}",
        books.burned_kg
    );
    let rel = (books.released_j - books.burned_kg * f64::from(w.heat_mj_kg) * 1e6).abs();
    assert!(
        rel < 1e-6 * books.released_j,
        "released {}",
        books.released_j
    );
    let charred: Vec<usize> = told
        .iter()
        .filter(|t| t.1 == voxphys_systems::How::Charred)
        .map(|t| t.0)
        .collect();
    assert_eq!(charred.len(), 4, "a row at a time: {charred:?}");
    let last = *charred.last().expect("told") as f64 * f64::from(STEP);
    assert!(
        (last - want).abs() <= TICK + 1e-6,
        "charred at {last} s, not {want} s"
    );
    let o = p.object(Owner::Still).unwrap();
    let row = o.get(IVec3::ZERO).expect("its char stays").material;
    assert!(
        p.materials().get(row).unwrap().name.ends_with("char"),
        "ended as its char"
    );
    assert_eq!(o.layers().burn.get(IVec3::ZERO).state, 3, "out");
    // (No char: burnt through.)
    let (p, told) = burnt_under(
        Burns { char: 0.0, ..w },
        50e3,
        want / (1.0 - f64::from(w.char)) + 1.0,
    );
    assert!(
        p.object(Owner::Still).unwrap().get(IVec3::ZERO).is_none(),
        "knocked out"
    );
    assert!(
        told.iter().any(|t| t.1 == voxphys_systems::How::BurntOut),
        "told BurntOut"
    );
}

/// Tewarson's balance the other way: wood's own flame (5 kW/m²) is less
/// than what a surface at its ignition temperature loses to still ambient
/// air (re-radiation 0.9 σ (T_ig⁴ − T_0⁴) ≈ 7.3 kW/m², and convection), so
/// a block lit alone goes out at once, its fuel all but whole.
#[test]
fn a_wood_block_lit_alone_in_still_air_goes_out() {
    let (m, wood) = wood_table();
    let mut o = Object::new(0.1);
    o.set(IVec3::ZERO, Some(Voxel::new(wood, 0)));
    let mut p = Physics::new(m, surfaces(8), (Owner::Still, o));
    assert!(p.ignite(Owner::Still, IVec3::ZERO));
    for _ in 0..240 {
        p.step(STEP);
    }
    let b = p
        .object(Owner::Still)
        .unwrap()
        .layers()
        .burn
        .get(IVec3::ZERO);
    let full = 450.0 * (1.0 - Burns::WOOD.char) * 0.001;
    assert_eq!(b.state, 3, "out: {b:?}");
    assert!(b.fuel_kg > 0.99 * full, "fuel left {} of {full}", b.fuel_kg);
}

/// Each film of the still matter holding liquid set to `t_c` (°C).
fn films_at(p: &mut Physics, t_c: f32) {
    let o = p.object_mut(Owner::Still).unwrap();
    let mut films = Vec::new();
    for (key, b) in o.layers().films.bricks() {
        for (i, f) in b.iter().enumerate() {
            if f.lower.1 + f.upper.1 > 0.0 {
                let i = i as i32;
                films.push((IVec3::new(key.x * 8 + i % 8, key.y * 8 + i / 8, key.z), *f));
            }
        }
    }
    for (at, mut f) in films {
        f.theta = t_c - 20.0;
        o.layers_mut().films.set(at, f);
    }
}

/// The flames of a kind's heat release (W): pools', and vents'.
fn flame_power(p: &Physics) -> (f64, f64) {
    let mut pools = 0.0;
    let mut vents = 0.0;
    for f in p.flames() {
        match f.kind {
            voxphys_systems::FlameKind::Pool(..) => pools += f64::from(f.power_w),
            voxphys_systems::FlameKind::Vent => vents += f64::from(f.power_w),
            _ => {}
        }
    }
    (pools, vents)
}

/// T19 (a), Babrauskas (SFPE Handbook, pool burning rates): a deep 1 m²
/// kerosene pool (20 mm in a concrete pan, in the open, lit at 45 °C)
/// burns at `m''∞ (1 − e^(−kβ D))` = 0.039 (1 − e^(−3.5·1.128)) = 0.0382
/// kg/m²·s, releasing 1.65 MW (±10 %).
#[test]
fn a_deep_kerosene_pool_burns_at_babrauskas_rate() {
    let mut m = Materials::default();
    let concrete = m
        .add(Material {
            thermal: Some(Thermal::CONCRETE),
            ..Material::solid("concrete", 2300.0)
        })
        .unwrap();
    let jet = m
        .add(Material::liquid("kerosene", 800.0, Flows::KEROSENE))
        .unwrap();
    let s = 0.25;
    let mut o = Object::new(s);
    for x in 0..6 {
        for y in 0..6 {
            o.set(IVec3::new(x, y, 0), Some(Voxel::new(concrete, 0)));
            if x == 0 || y == 0 || x == 5 || y == 5 {
                o.set(IVec3::new(x, y, 1), Some(Voxel::new(concrete, 0)));
            }
        }
    }
    let mut p = Physics::new(m, surfaces(8), (Owner::Still, o));
    p.pour(Owner::Still, Vec3::new(0.75, 0.75, 0.6), jet, 0.02);
    for _ in 0..600 {
        p.step(STEP);
    }
    films_at(&mut p, 45.0);
    assert!(p.ignite_at(Vec3::new(0.75, 0.75, 0.3)), "lit at its centre");
    // (Lit across within a second or two; then 10 s burning.)
    for _ in 0..600 {
        p.step(STEP);
    }
    let before = p.fire_books().burned_kg;
    for _ in 0..1200 {
        p.step(STEP);
    }
    let rate = (p.fire_books().burned_kg - before) / 10.0;
    let pool = Flows::KEROSENE.pool.unwrap();
    let d = (4.0f64 / std::f64::consts::PI).sqrt();
    let want = f64::from(pool.burn_kg_m2s) * (1.0 - (-f64::from(pool.k_beta) * d).exp());
    let off = (rate - want).abs() / want;
    let (q, _) = flame_power(&p);
    let q_want = want * f64::from(pool.heat_mj_kg) * 1e6;
    eprintln!(
        "{rate:.5} kg/m²·s against {want:.5} ({:.1} % off); flame {q:.0} W against {q_want:.0}",
        off * 100.0
    );
    assert!(off <= 0.1, "{rate} against {want}");
    assert!((q - q_want).abs() <= 0.1 * q_want, "{q} against {q_want}");
    let books = p.liquid_ledger(jet);
    assert!(books.imbalance().abs() <= 1e-9 * books.poured, "{books:?}");
}

/// T19 (b), Kawagoe (1958) and Huggett (1980): a 4 × 4 × 3 m room with a
/// 1.5 × 1.5 m window and more fuel than its air burns (a kerosene spill
/// over its floor, lit) releases `1.5 A √H` = 4.1 MW inside (±10 %) once
/// the air it held is burnt (by about 10 s: 27 MW till then), 15-20 s
/// after lighting; the rest burns at the window as vent flames.
#[test]
fn a_room_with_too_much_fuel_burns_its_ventilation_limit_inside() {
    let mut m = Materials::default();
    let g = m
        .add(Material {
            crush_mpa: 5.0,
            knock_j: 9.0,
            thermal: Some(Thermal::GYPSUM),
            ..Material::solid("gypsum", 800.0)
        })
        .unwrap();
    let jet = m
        .add(Material::liquid("kerosene", 800.0, Flows::KEROSENE))
        .unwrap();
    let ground = Object::from_columns(
        0.25,
        (glam::IVec2::new(-6, -6), glam::IVec2::new(24, 22)),
        |x, y, out| {
            out.push((-2, 0, Voxel::new(g, 0)));
            let wall = (x == -1 || x == 16) && (-1..=16).contains(&y)
                || (y == -1 || y == 16) && (-1..=16).contains(&x);
            let roof = (-1..=16).contains(&x) && (-1..=16).contains(&y);
            let window = x == 16 && (5..11).contains(&y);
            if window {
                out.push((0, 4, Voxel::new(g, 0)));
                out.push((10, 13, Voxel::new(g, 0)));
            } else if wall {
                out.push((0, 13, Voxel::new(g, 0)));
            } else if roof {
                out.push((12, 13, Voxel::new(g, 0)));
            }
        },
    );
    let mut p = Physics::new(m, surfaces(4), (Owner::Still, ground));
    p.set_air(voxphys_systems::Air {
        cell_m: 0.5,
        ..voxphys_systems::Air::default()
    });
    p.pour(Owner::Still, Vec3::new(2.0, 2.0, 0.5), jet, 0.2);
    for _ in 0..1200 {
        p.step(STEP);
    }
    films_at(&mut p, 45.0);
    assert!(p.ignite_at(Vec3::new(2.0, 2.0, 0.1)), "lit");
    let limit = f64::from(p.ventilation_limit(Vec3::new(2.0, 2.0, 1.0)).unwrap());
    let mut inside = Vec::new();
    // (Past the air it held, which goes in tens of seconds.)
    for i in 0..120 * 120 {
        p.step(STEP);
        if i >= 120 * 100 && i % 4 == 0 {
            inside.push(flame_power(&p));
        }
    }
    let n = inside.len() as f64;
    let (q, vent) = inside
        .iter()
        .fold((0.0, 0.0), |a, b| (a.0 + b.0 / n, a.1 + b.1 / n));
    let want = 1.5e6 * 1.5 * 1.5 * 1.5f64.sqrt();
    let off = (q - want).abs() / want;
    eprintln!(
        "inside {q:.0} W against {want:.0} ({:.1} % off; limit read {limit:.0}); vents {vent:.0} W",
        off * 100.0
    );
    assert!(off <= 0.1, "{q} against {want}");
    assert!(vent > 0.0, "the rest burns at the window");
}

/// T2 (second half), the first law: a burning room (4 × 4 × 3 m of gypsum
/// with a window, a 2 × 2 m patch of wood on its floor beside a kerosene
/// spill, both lit; the hot layer, the pool, the wood, their flames and the
/// films' heat all running, 60 s): the heat's books balance at every step
/// to 1e-4 of the energy moved.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_burning_rooms_books_balance() {
    let mut m = Materials::default();
    let g = m
        .add(Material {
            crush_mpa: 5.0,
            knock_j: 9.0,
            thermal: Some(Thermal::GYPSUM),
            ..Material::solid("gypsum", 800.0)
        })
        .unwrap();
    let wood = m
        .add(Material {
            thermal: Some(Thermal::WOOD),
            burns: Some(Burns::WOOD),
            ..Material::solid("wood", 450.0)
        })
        .unwrap();
    let jet = m
        .add(Material::liquid("kerosene", 800.0, Flows::KEROSENE))
        .unwrap();
    let ground = Object::from_columns(
        0.25,
        (glam::IVec2::new(-6, -6), glam::IVec2::new(24, 22)),
        |x, y, out| {
            out.push((-2, 0, Voxel::new(g, 0)));
            let wall = (x == -1 || x == 16) && (-1..=16).contains(&y)
                || (y == -1 || y == 16) && (-1..=16).contains(&x);
            let roof = (-1..=16).contains(&x) && (-1..=16).contains(&y);
            let window = x == 16 && (5..11).contains(&y);
            if window {
                out.push((0, 4, Voxel::new(g, 0)));
                out.push((10, 13, Voxel::new(g, 0)));
            } else if wall {
                out.push((0, 13, Voxel::new(g, 0)));
            } else if roof {
                out.push((12, 13, Voxel::new(g, 0)));
            }
            if (2..10).contains(&x) && (2..10).contains(&y) {
                out.push((0, 1, Voxel::new(wood, 0)));
            }
        },
    );
    let mut p = Physics::new(m, surfaces(16), (Owner::Still, ground));
    p.set_air(voxphys_systems::Air {
        cell_m: 0.5,
        ..voxphys_systems::Air::default()
    });
    p.pour(Owner::Still, Vec3::new(3.0, 3.0, 0.5), jet, 0.05);
    for _ in 0..600 {
        p.step(STEP);
    }
    films_at(&mut p, 45.0);
    assert!(p.ignite_at(Vec3::new(3.0, 3.0, 0.1)), "the spill lit");
    for x in 2..10 {
        p.ignite(Owner::Still, IVec3::new(x, 5, 0));
    }
    // (The films' temperatures were written, unbooked: counted from here.)
    let base = p.ledger().imbalance(0.0);
    let mut worst: f64 = 0.0;
    let mut moved: f64 = 0.0;
    let mut burned = 0.0;
    for step in 0..7200usize {
        p.step(STEP);
        let l = p.ledger();
        moved = moved.max(l.released + l.added + l.crush + l.air.abs() + l.gone + l.boiled);
        let off = (l.imbalance(0.0) - base).abs();
        worst = worst.max(off / moved.max(1.0));
        assert!(
            off <= 1e-4 * moved.max(1.0),
            "step {step}: the books are {off} J out of {moved} J"
        );
        burned = p.fire_books().burned_kg;
    }
    let l = p.ledger();
    eprintln!("books: {l:?}; worst {worst:.2e} of {moved:.0} J moved; {burned:.2} kg burned");
    assert!(
        burned > 0.0 && !p.smoke().is_empty(),
        "it burned under a layer"
    );
}

/// The hot layer of a ventilated room past flashover: a 4 × 4 × 3 m room
/// of gypsum with a 1.5 × 1.5 m window and a kerosene spill over its floor,
/// lit, burns at its ventilation limit (4.1 MW inside, the rest at the
/// window); from 4 to 8 minutes its layer holds at 800–1,300 °C, as
/// post-flashover compartments do (Drysdale, *An Introduction to Fire
/// Dynamics*, ch. 10; EN 1991-1-2's parametric and hydrocarbon curves;
/// NIST NCSTAR 1's upper layers near 1,000 °C), not near the 2,900 °C of
/// its air burnt with nothing lost: the walls take heat as their surface
/// warms, the plumes draw in only the air the window lets in, and the fuel
/// that air cannot burn is heated in the layer before it leaves. Read as
/// the layer's mean by volume inside the room, each second.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_ventilated_rooms_layer_past_flashover_holds_at_800_to_1300_c() {
    let mut m = Materials::default();
    let g = m
        .add(Material {
            crush_mpa: 5.0,
            knock_j: 9.0,
            thermal: Some(Thermal::GYPSUM),
            ..Material::solid("gypsum", 800.0)
        })
        .unwrap();
    let jet = m
        .add(Material::liquid("kerosene", 800.0, Flows::KEROSENE))
        .unwrap();
    let ground = Object::from_columns(
        0.25,
        (glam::IVec2::new(-6, -6), glam::IVec2::new(24, 22)),
        |x, y, out| {
            out.push((-2, 0, Voxel::new(g, 0)));
            let wall = (x == -1 || x == 16) && (-1..=16).contains(&y)
                || (y == -1 || y == 16) && (-1..=16).contains(&x);
            let roof = (-1..=16).contains(&x) && (-1..=16).contains(&y);
            let window = x == 16 && (5..11).contains(&y);
            if window {
                out.push((0, 4, Voxel::new(g, 0)));
                out.push((10, 13, Voxel::new(g, 0)));
            } else if wall {
                out.push((0, 13, Voxel::new(g, 0)));
            } else if roof {
                out.push((12, 13, Voxel::new(g, 0)));
            }
        },
    );
    let mut p = Physics::new(m, surfaces(4), (Owner::Still, ground));
    p.set_air(voxphys_systems::Air {
        cell_m: 0.5,
        ..voxphys_systems::Air::default()
    });
    p.pour(Owner::Still, Vec3::new(2.0, 2.0, 0.5), jet, 0.4);
    for _ in 0..1200 {
        p.step(STEP);
    }
    films_at(&mut p, 45.0);
    assert!(p.ignite_at(Vec3::new(2.0, 2.0, 0.1)), "lit");
    let limit = f64::from(p.ventilation_limit(Vec3::new(2.0, 2.0, 1.0)).unwrap());
    let (mut lo, mut hi, mut hottest) = (f32::MAX, f32::MIN, f32::MIN);
    for second in 1..=480 {
        for _ in 0..120 {
            p.step(STEP);
        }
        let smoke = p.smoke();
        let inside: Vec<_> = smoke
            .iter()
            .filter(|c| c.lo.x >= -1e-3 && c.hi.x <= 4.0 + 1e-3 && c.hi.z <= 3.0 + 1e-3)
            .collect();
        let volume = |c: &&voxphys_systems::Smoke| (c.hi - c.lo).element_product();
        let all: f32 = inside.iter().map(volume).sum();
        let mean = inside
            .iter()
            .map(|c| c.temperature_c * volume(c))
            .sum::<f32>()
            / all.max(1e-9);
        let top = inside
            .iter()
            .map(|c| c.temperature_c)
            .fold(f32::MIN, f32::max);
        if second % 60 == 0 {
            let (q, vent) = flame_power(&p);
            eprintln!(
                "{second} s: layer mean {mean:.0} °C over {all:.1} m³, hottest cell {top:.0} °C; \
                 inside {:.2} MW (limit {:.2}), vents {:.2} MW",
                q / 1e6,
                limit / 1e6,
                vent / 1e6
            );
        }
        if second >= 240 {
            (lo, hi, hottest) = (lo.min(mean), hi.max(mean), hottest.max(top));
        }
    }
    eprintln!("layer mean from 4 to 8 min: {lo:.0}–{hi:.0} °C; its hottest cell {hottest:.0} °C");
    assert!(
        lo >= 800.0 && hi <= 1300.0,
        "the layer held at {lo}–{hi} °C"
    );
}

/// A table with wood and steel with their heat, and water.
fn wet_table() -> (Materials, MaterialId, MaterialId, MaterialId) {
    let (mut m, wood) = wood_table();
    let steel = m
        .add(Material {
            thermal: Some(Thermal::STEEL),
            ..Material::solid("steel", 7850.0)
        })
        .unwrap();
    let water = m
        .add(Material::liquid("water", 1000.0, Flows::WATER))
        .unwrap();
    (m, wood, steel, water)
}

/// A wood slab 4 m square, 0.5 m voxels, 2 thick, alight on its top under
/// 30 kW/m²: left to itself, or `l_s` litres a second laid on what burns.
fn slab_fire(l_s: f64) -> (usize, usize, f64) {
    let (m, wood, _, water) = wet_table();
    let mut o = Object::new(0.5);
    for x in 0..8 {
        for y in 0..8 {
            for z in 0..2 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(wood, 0)));
            }
        }
    }
    let mut p = Physics::new(m, surfaces(8), (Owner::Still, o));
    p.set_surroundings(Some(Box::new(Panel { flux: 30e3 })));
    for x in 2..6 {
        for y in 2..6 {
            p.ignite(Owner::Still, IVec3::new(x, y, 1));
        }
    }
    for _ in 0..600 {
        p.step(STEP);
    }
    let before = p.ledger();
    let lit = p.burning(Owner::Still).len();
    for _ in 0..3600 {
        let now = p.burning(Owner::Still);
        for q in &now {
            let at = (q.as_vec3() + Vec3::new(0.5, 0.5, 2.0)) * 0.5;
            p.pour(
                Owner::Still,
                at,
                water,
                l_s * 1e-3 * f64::from(STEP) / now.len() as f64,
            );
        }
        p.step(STEP);
    }
    let after = p.ledger();
    let imbalance = after.imbalance(before.stored) - before.imbalance(before.stored);
    let l = p.liquid_ledger(water);
    assert!(
        imbalance.abs() < 1e-3 * (after.released - before.released).abs().max(1e6),
        "heat books: {imbalance}"
    );
    assert!(
        l.imbalance().abs() < 1e-9,
        "liquid books: {}",
        l.imbalance()
    );
    (lit, p.burning(Owner::Still).len(), l.boiled)
}

/// Water laid on a fire puts it out, boiling on it; left alone it burns on.
#[test]
fn water_on_burning_wood_puts_it_out() {
    let (lit, dry, _) = slab_fire(0.0);
    let (_, wet, boiled) = slab_fire(10.0);
    assert!(
        lit >= 16 && dry >= 8,
        "{lit} lit, {dry} burning after 30 s dry"
    );
    assert_eq!(wet, 0, "{wet} voxels burning under 300 l of water");
    assert!(boiled > 1e-3, "{boiled} m³ boiled");
}

/// A trickle too small for what the fire gasifies does not win.
#[test]
fn a_trickle_does_not_put_a_big_fire_out() {
    let (_, burning, _) = slab_fire(0.002);
    assert!(burning > 0);
}

/// A steel wall at 650 °C, 0.5 m voxels: `struck`: a jet of 25 l/s on it
/// for 10 s. Gives its temperature, what boiled and the rest's books.
fn wall_after(struck: bool) -> f32 {
    let (m, _, steel, water) = wet_table();
    let mut o = Object::new(0.5);
    for x in 0..4 {
        for y in -4..12 {
            o.set(IVec3::new(x, y, -1), Some(Voxel::new(steel, 0)));
        }
    }
    let foot = IVec3::new(1, 8, 2);
    for x in 0..4 {
        for z in 0..6 {
            o.set(IVec3::new(x, 8, z), Some(Voxel::new(steel, 0)));
        }
    }
    let mut p = Physics::new(m, surfaces(8), (Owner::Still, o));
    p.set_temperature(Owner::Still, foot, Some(650.0));
    for _ in 0..12 {
        p.step(STEP);
    }
    p.set_temperature(Owner::Still, foot, None);
    let before = p.ledger();
    for _ in 0..1200 {
        if struck {
            let at = Vec3::new(0.75, 1.0, 1.3);
            p.spray((at, Vec3::Y * 25.0), water, 0.025 * f64::from(STEP), 15.0);
        }
        p.step(STEP);
    }
    let after = p.ledger();
    let imbalance = after.imbalance(before.stored) - before.imbalance(before.stored);
    assert!(imbalance.abs() < 1e4, "heat books: {imbalance}");
    p.temperature(Owner::Still, foot)
}

#[test]
fn a_jet_on_hot_steel_cools_it() {
    let (dry, wet) = (wall_after(false), wall_after(true));
    assert!(wet < dry - 100.0, "dry {dry} °C, under the jet {wet} °C");
}

/// A room with a hot layer: a spray through it takes its heat, and water
/// lying under it warms.
#[test]
fn water_cools_a_hot_layer_and_warms_under_it() {
    let run = |jet: bool| -> (f32, f32) {
        let (m, _, steel, water) = wet_table();
        let ground = Object::from_columns(
            0.25,
            (glam::IVec2::splat(-2), glam::IVec2::splat(18)),
            |x, y, out| {
                out.push((-2, 0, Voxel::new(steel, 0)));
                if x <= -1 || x >= 16 || y <= -1 || y >= 16 {
                    out.push((0, 13, Voxel::new(steel, 0)));
                }
                out.push((12, 13, Voxel::new(steel, 0)));
            },
        );
        let mut p = Physics::new(m, surfaces(8), (Owner::Still, ground));
        p.set_air(voxphys_systems::Air {
            cell_m: 0.5,
            ..voxphys_systems::Air::default()
        });
        p.pour(Owner::Still, Vec3::new(3.5, 3.5, 0.2), water, 0.01);
        let burner = p.add_burner(Burner {
            at: Vec3::new(2.0, 2.0, 0.1),
            power_w: 800e3,
            diameter_m: 0.5,
            radiant: 0.3,
        });
        for _ in 0..(60.0 / STEP) as usize {
            p.step(STEP);
        }
        p.set_burner(burner, None);
        for _ in 0..(10.0 / STEP) as usize {
            if jet {
                let at = Vec3::new(0.5, 2.0, 2.5);
                p.spray((at, Vec3::X * 12.0), water, 0.005 * f64::from(STEP), 15.0);
            }
            p.step(STEP);
        }
        let hottest = p
            .smoke()
            .iter()
            .map(|c| c.temperature_c)
            .fold(0.0, f32::max);
        let film = p
            .films(Owner::Still)
            .iter()
            .map(|f| f.temperature_c)
            .fold(0.0, f32::max);
        (hottest, film)
    };
    let (dry, film) = run(false);
    let (wet, _) = run(true);
    assert!(dry > 100.0, "the layer is {dry} °C");
    assert!(film > 25.0, "water under a {dry} °C layer at {film} °C");
    assert!(
        wet < dry - 30.0,
        "the layer dry {dry} °C, under the spray {wet} °C"
    );
}

/// Kerosene on a floor, lit, then covered with what does not burn, or thin
/// on water: its films are marked out.
#[test]
fn a_film_covered_or_a_thin_slick_on_water_goes_out() {
    let run = |foam: bool| {
        let mut m = Materials::default();
        let ground = m.add(Material::solid("ground", 2000.0)).unwrap();
        let water = m
            .add(Material::liquid("water", 1000.0, Flows::WATER))
            .unwrap();
        let cover = Flows {
            latent_j_kg: 0.0,
            ..Flows::WATER
        };
        let foam_row = m.add(Material::liquid("foam", 120.0, cover)).unwrap();
        let kerosene = m
            .add(Material::liquid("kerosene", 800.0, Flows::KEROSENE))
            .unwrap();
        let o = Object::from_columns(
            0.25,
            (glam::IVec2::splat(-2), glam::IVec2::splat(10)),
            |x, y, out| {
                let inside = (0..8).contains(&x) && (0..8).contains(&y);
                out.push((-2, if inside { 0 } else { 4 }, Voxel::new(ground, 0)));
            },
        );
        let mut p = Physics::new(m, surfaces(4), (Owner::Still, o));
        let cell =
            |x: i32, y: i32, z: f32| Vec3::new(0.25 * x as f32 + 0.125, 0.25 * y as f32 + 0.125, z);
        for x in 0..8 {
            for y in 0..8 {
                if !foam {
                    p.pour(Owner::Still, cell(x, y, 0.5), water, 0.0625 * 0.05);
                }
                p.pour(
                    Owner::Still,
                    cell(x, y, 0.5),
                    kerosene,
                    0.0625 * if foam { 0.02 } else { 0.0005 },
                );
            }
        }
        films_at(&mut p, 45.0);
        let lit = p.ignite_at(cell(3, 3, 0.1));
        for _ in 0..240 {
            p.step(STEP);
        }
        if foam {
            for x in 0..8 {
                for y in 0..8 {
                    p.pour(Owner::Still, cell(x, y, 0.5), foam_row, 0.0625 * 0.03);
                }
            }
        }
        for _ in 0..600 {
            p.step(STEP);
        }
        (lit, p.films(Owner::Still).iter().filter(|f| f.lit).count())
    };
    let (lit, left) = run(true);
    assert!(lit && left == 0, "lit {lit}, foamed over {left} films lit");
    let (lit, left) = run(false);
    assert!(
        !lit && left == 0,
        "a thin slick lit {lit}, {left} films lit"
    );
}

/// A room burns its own air as its gas goes round, not in a moment: a floor
/// of spilled kerosene in a room with a small window, 16 m² of pool that
/// would burn at tens of megawatts, stays within what its air gives over the
/// tens of seconds a flashover takes.
#[test]
fn a_room_burns_its_own_air_over_seconds() {
    let mut m = Materials::default();
    let g = m
        .add(Material {
            crush_mpa: 5.0,
            knock_j: 9.0,
            thermal: Some(Thermal::GYPSUM),
            ..Material::solid("gypsum", 800.0)
        })
        .unwrap();
    let jet = m
        .add(Material::liquid("kerosene", 800.0, Flows::KEROSENE))
        .unwrap();
    let ground = Object::from_columns(
        0.25,
        (glam::IVec2::new(-6, -6), glam::IVec2::new(24, 22)),
        |x, y, out| {
            out.push((-2, 0, Voxel::new(g, 0)));
            let wall = (x == -1 || x == 16) && (-1..=16).contains(&y)
                || (y == -1 || y == 16) && (-1..=16).contains(&x);
            let roof = (-1..=16).contains(&x) && (-1..=16).contains(&y);
            if x == 16 && (7..9).contains(&y) {
                out.push((0, 4, Voxel::new(g, 0)));
                out.push((10, 13, Voxel::new(g, 0)));
            } else if wall {
                out.push((0, 13, Voxel::new(g, 0)));
            } else if roof {
                out.push((12, 13, Voxel::new(g, 0)));
            }
        },
    );
    let mut p = Physics::new(m, surfaces(4), (Owner::Still, ground));
    p.set_air(voxphys_systems::Air {
        cell_m: 0.5,
        ..voxphys_systems::Air::default()
    });
    p.pour(Owner::Still, Vec3::new(2.0, 2.0, 0.5), jet, 0.4);
    for _ in 0..1200 {
        p.step(STEP);
    }
    films_at(&mut p, 45.0);
    assert!(p.ignite_at(Vec3::new(2.0, 2.0, 0.1)), "lit");
    let limit = f64::from(p.ventilation_limit(Vec3::new(2.0, 2.0, 1.0)).unwrap());
    // (All 48 m³ of its air, 57 kg, over 20 s is 8.6 MW.)
    let mut most = 0.0f64;
    for _ in 0..120 * 40 {
        p.step(STEP);
        most = most.max(flame_power(&p).0);
    }
    assert!(
        most > limit,
        "it burned some of its own air: {most:.0} W, limit {limit:.0} W"
    );
    assert!(
        most < limit + 10e6,
        "{:.1} MW inside, its vents' limit {:.1} MW",
        most / 1e6,
        limit / 1e6
    );
}

/// A burning voxel warms through as it burns, by the share of its `L_g`
/// that goes into the solid: it does not stay at the air's temperature for
/// the load to read at full strength.
#[test]
fn a_burning_voxel_warms_through() {
    let (m, wood) = wood_table();
    let mut o = Object::new(0.02);
    for x in 0..4 {
        for y in 0..4 {
            for z in 0..4 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(wood, 0)));
            }
        }
    }
    let mut p = Physics::new(m, surfaces(16), (Owner::Still, o));
    p.set_surroundings(Some(Box::new(Panel { flux: 30e3 })));
    for _ in 0..120 * 120 {
        p.step(STEP);
    }
    let lit = p.burning(Owner::Still);
    assert!(!lit.is_empty(), "it lit");
    let t = lit
        .iter()
        .map(|q| p.temperature(Owner::Still, *q))
        .fold(f32::MAX, f32::min);
    assert!(t > 150.0, "the coolest burning voxel is at {t:.0} °C");
}

/// How far a fire on a thin bed of grass runs along and against a wind of
/// `wind` m/s in 30 s (voxels of 0.5 m), lit at the middle.
fn grass_fire(wind: f32) -> (i32, i32) {
    let mut m = Materials::default();
    let earth = m.add(Material::solid("earth", 1800.0)).unwrap();
    let grass = m
        .add(Material {
            fill: 0.003,
            thermal: Some(Thermal::WOOD),
            burns: Some(Burns {
                ignites_c: 300.0,
                critical_kw_m2: 10.0,
                ignition_inertia: 4.2e5,
                flame_kw_m2: 60.0,
                char: 0.1,
                steps: 2,
                ..Burns::WOOD
            }),
            ..Material::solid("grass", 500.0)
        })
        .unwrap();
    let ground = Object::from_columns(
        0.5,
        (glam::IVec2::splat(-40), glam::IVec2::splat(40)),
        |_, _, out| {
            out.push((-2, 0, Voxel::new(earth, 0)));
            out.push((0, 1, Voxel::new(grass, 0)));
        },
    );
    let mut p = Physics::new(m, surfaces(16), (Owner::Still, ground));
    p.set_wind(glam::Vec2::new(wind, 0.0));
    assert!(p.ignite(Owner::Still, IVec3::ZERO));
    for _ in 0..120 * 30 {
        p.step(STEP);
    }
    let lit = p.burning(Owner::Still);
    let along = lit.iter().map(|v| v.x).max().unwrap_or(0);
    let against = lit.iter().map(|v| -v.x).max().unwrap_or(0);
    (along, against)
}

/// A wind leans a fire's flames over what lies ahead of it: a grass fire
/// runs along the wind faster than against it (Rothermel's wind factor is
/// several times over at 4 m/s), and in still air alike both ways.
#[test]
fn a_fire_runs_with_the_wind() {
    let (along, against) = grass_fire(4.0);
    assert!(
        along >= 2 * against.max(1),
        "{along} voxels along the wind, {against} against"
    );
    let (a, b) = grass_fire(0.0);
    assert!((a - b).abs() <= 1, "{a} and {b} in still air");
}

/// `Burns::FURNISHINGS` grows a room fire by itself: one lit voxel of a
/// room's contents, no burner, is a megawatt fire within a few minutes, the
/// time a real room takes to flash over (Drysdale ch. 9).
#[test]
fn furnishings_grow_a_room_fire_from_one_lit_voxel() {
    let mut m = Materials::default();
    let g = m
        .add(Material {
            crush_mpa: 5.0,
            knock_j: 9.0,
            thermal: Some(Thermal::GYPSUM),
            ..Material::solid("gypsum", 800.0)
        })
        .unwrap();
    let stock = m
        .add(Material {
            thermal: Some(Thermal::WOOD),
            burns: Some(Burns::FURNISHINGS),
            ..Material::solid("contents", 450.0)
        })
        .unwrap();
    let contents = m.share(stock, 0.15).unwrap();
    let ground = Object::from_columns(
        0.5,
        (glam::IVec2::new(-3, -3), glam::IVec2::new(12, 11)),
        |x, y, out| {
            out.push((-2, 0, Voxel::new(g, 0)));
            let wall = (x == -1 || x == 8) && (-1..=8).contains(&y)
                || (y == -1 || y == 8) && (-1..=8).contains(&x);
            let roof = (-1..=8).contains(&x) && (-1..=8).contains(&y);
            if x == 8 && (3..5).contains(&y) {
                out.push((4, 6, Voxel::new(g, 0)));
            } else if wall {
                out.push((0, 6, Voxel::new(g, 0)));
            } else if roof {
                out.push((5, 6, Voxel::new(g, 0)));
                if (1..7).contains(&x) && (1..7).contains(&y) {
                    out.push((0, 1, Voxel::new(contents, 0)));
                }
            }
        },
    );
    let mut p = Physics::new(m, surfaces(16), (Owner::Still, ground));
    assert!(p.ignite(Owner::Still, IVec3::new(3, 3, 0)), "lit");
    let mut most = 0.0f64;
    for _ in 0..120 * 240 {
        p.step(STEP);
        p.give_way(|_| true, Owner::Body);
        let (inside, vent) = flame_power(&p);
        most = most.max(inside + vent);
    }
    assert!(most > 1e6, "it grew to {:.2} MW", most / 1e6);
}

/// Two rooms one over the other inside one brick of the matter, joined by a
/// stair or not: each fire heats the room it burns in, not their middle. (A
/// brick's fires were one flame, stood between the storeys and so all in the
/// lower room: the upper room stayed cold round its burning contents.)
#[test]
fn a_fire_heats_its_own_room_in_a_brick_of_two_storeys() {
    for stair in [false, true] {
        two_rooms_in_a_brick(stair);
    }
}

fn two_rooms_in_a_brick(stair: bool) {
    let mut m = Materials::default();
    let g = m
        .add(Material {
            crush_mpa: 5.0,
            knock_j: 9.0,
            thermal: Some(Thermal::GYPSUM),
            ..Material::solid("gypsum", 800.0)
        })
        .unwrap();
    let stock = m
        .add(Material {
            thermal: Some(Thermal::WOOD),
            burns: Some(Burns::FURNISHINGS),
            ..Material::solid("contents", 450.0)
        })
        .unwrap();
    let contents = m.share(stock, 0.15).unwrap();
    // (Voxels of 0.5 m: floors at z 0 and 4, roof at 8; contents at z 1
    // and 5, both in the brick z 0..8; a window in each room's east wall.)
    let ground = Object::from_columns(
        0.5,
        (glam::IVec2::new(-3, -3), glam::IVec2::new(12, 11)),
        |x, y, out| {
            out.push((-2, 1, Voxel::new(g, 0)));
            let wall = (x == -1 || x == 8) && (-1..=8).contains(&y)
                || (y == -1 || y == 8) && (-1..=8).contains(&x);
            let inside = (0..8).contains(&x) && (0..8).contains(&y);
            if x == 8 && (3..5).contains(&y) {
                out.push((1, 2, Voxel::new(g, 0)));
                out.push((3, 6, Voxel::new(g, 0)));
                out.push((7, 9, Voxel::new(g, 0)));
            } else if wall {
                out.push((1, 9, Voxel::new(g, 0)));
            } else if inside {
                out.push((1, 2, Voxel::new(contents, 0)));
                if !(stair && x < 2 && y < 2) {
                    out.push((4, 5, Voxel::new(g, 0)));
                }
                out.push((5, 6, Voxel::new(contents, 0)));
                out.push((8, 9, Voxel::new(g, 0)));
            }
        },
    );
    let mut p = Physics::new(m, surfaces(16), (Owner::Still, ground));
    for z in [1, 5] {
        for (x, y) in [(2, 2), (5, 5), (2, 5), (5, 2)] {
            assert!(p.ignite(Owner::Still, IVec3::new(x, y, z)), "lit");
        }
    }
    for _ in 0..120 * 40 {
        p.step(STEP);
    }
    let by = |lo: f32, hi: f32| -> f32 {
        let of = p.flames().iter().filter(|f| f.at.z >= lo && f.at.z < hi);
        of.map(|f| f.power_w).sum()
    };
    let hottest = |lo: f32, hi: f32| {
        let cells = p.smoke();
        let of = cells.iter().filter(|c| c.hi.z > lo && c.hi.z <= hi);
        of.map(|c| c.temperature_c).fold(0.0, f32::max)
    };
    let (lower, upper) = (by(0.5, 2.0), by(2.5, 4.0));
    let (t_lower, t_upper) = (hottest(0.5, 2.0), hottest(2.5, 4.0));
    assert!(
        upper > 0.3 * lower && lower > 0.3 * upper,
        "stair {stair}: flames {:.2} MW below, {:.2} MW above",
        lower / 1e6,
        upper / 1e6
    );
    assert!(
        t_upper > 0.5 * t_lower,
        "stair {stair}: gas {t_lower:.0} C below, {t_upper:.0} C above"
    );
}
