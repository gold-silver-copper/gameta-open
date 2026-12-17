//! The hot layer's facts (contract §12 T18, T19 c): a room's layer rises
//! as McCaffrey, Quintiere and Harkleroad's correlation gives, and a
//! flame's radiation reaches a face near it as a point source.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use glam::Quat;
use glam::{IVec2, IVec3, Vec3};
use voxphys::{Kind, Owner, Surface, Surfaces};
use voxphys_matter::{Material, MaterialId, Materials, Object, Pose, Thermal, Voxel};
use voxphys_systems::{Air, Burner, Face};

type Physics = voxphys_systems::Physics<Owner>;

const DT: f32 = 1.0 / 120.0;

fn surfaces() -> Surfaces {
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    Surfaces {
        rows: vec![surface; 4],
        ..Surfaces::default()
    }
}

fn gypsum() -> (Materials, MaterialId) {
    let mut m = Materials::default();
    let g = m
        .add(Material {
            crush_mpa: 5.0,
            knock_j: 9.0,
            thermal: Some(Thermal::GYPSUM),
            ..Material::solid("gypsum", 800.0)
        })
        .unwrap();
    (m, g)
}

/// T19 (c), the point-source model (Beyler, SFPE Handbook): before any
/// layer forms (no ceiling), a face 3 m from a 1 m² kerosene pool fire's
/// flame (1.65 MW, `χ_r` 0.35), facing it, takes `χ_r Q/(4π r²)` (±25 %),
/// times its emissivity.
#[test]
fn a_flame_radiates_to_a_face_as_a_point_source() {
    let (m, g) = gypsum();
    let s = 0.25;
    let ground = Object::from_columns(s, (IVec2::splat(-24), IVec2::splat(24)), |x, y, out| {
        out.push((-4, 0, Voxel::new(g, 0)));
        // (A wall 3 m off, along +x, from the floor up 4 m.)
        if x == 12 && (-4..4).contains(&y) {
            out.push((0, 16, Voxel::new(g, 0)));
        }
    });
    let mut p = Physics::new(m, surfaces(), (Owner::Still, ground));
    let (q, d, chi) = (1.65e6f32, 1.128f32, 0.35f32);
    p.add_burner(Burner {
        at: Vec3::new(0.0, 0.0, 0.0),
        power_w: q,
        diameter_m: d,
        radiant: chi,
    });
    for _ in 0..8 {
        p.step(DT);
    }
    let l_f = 0.235 * (q / 1000.0).powf(0.4) - 1.02 * d;
    let source = Vec3::new(0.0, 0.0, l_f / 3.0);
    let at = Vec3::new(3.0, 0.0, source.z);
    let voxel = IVec3::new(12, 0, (source.z / s) as i32);
    let face = Face {
        owner: Owner::Still,
        voxel,
        dir: 1,
        at,
        normal: Vec3::NEG_X,
    };
    let gas = p.gas(&face);
    let want = chi * q / (4.0 * std::f32::consts::PI * 9.0) * Thermal::GYPSUM.emissivity;
    let off = (gas.extra_w_m2 - want).abs() / want;
    eprintln!(
        "flux {:.0} W/m² against {want:.0} ({:.1} % off); {:?}",
        gas.extra_w_m2,
        off * 100.0,
        gas
    );
    assert!(off <= 0.25, "{} against {want}", gas.extra_w_m2);
    assert!(p.smoke().is_empty(), "no layer forms in the open");
}

/// The ISO 9705 room (3.6 × 2.4 × 2.4 m inside, gypsum, a door 0.8 × 2.0 m
/// in a short wall), voxels of 0.2 m, layer cells of 0.6 m.
fn iso_room(m: Materials, g: MaterialId) -> Physics {
    let ground = Object::from_columns(
        0.2,
        (IVec2::new(-6, -6), IVec2::new(30, 18)),
        |x, y, out| {
            out.push((-2, 0, Voxel::new(g, 0)));
            let wall = (x == -1 || x == 18) && (-1..=12).contains(&y)
                || (y == -1 || y == 12) && (-1..=18).contains(&x);
            let roof = (-1..=18).contains(&x) && (-1..=12).contains(&y);
            let door = x == 18 && (4..8).contains(&y);
            if wall && !door {
                out.push((0, 13, Voxel::new(g, 0)));
            } else if door {
                out.push((10, 13, Voxel::new(g, 0)));
            } else if roof {
                out.push((12, 13, Voxel::new(g, 0)));
            }
        },
    );
    let mut p = Physics::new(m, surfaces(), (Owner::Still, ground));
    p.set_air(Air {
        cell_m: 0.6,
        ..Air::default()
    });
    p
}

/// T18 (first half), McCaffrey, Quintiere & Harkleroad (1981): a 300 kW
/// burner in the ISO 9705 room raises its layer's mean temperature at
/// 600 s by `ΔT = 6.85 (Q²/(A_o √H_o h_k A_T))^{1/3}`, `h_k = √(kρc/t)` of
/// the gypsum (thick at 600 s), `A_T` the inside less the door (±30 %).
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn a_room_layer_rises_as_mqh_gives() {
    let (m, g) = gypsum();
    let mut p = iso_room(m, g);
    let q = 300e3f32;
    p.add_burner(Burner {
        at: Vec3::new(1.2, 1.2, 0.0),
        power_w: q,
        diameter_m: 0.19,
        radiant: 0.3,
    });
    let mut rises = Vec::new();
    for second in 1..=600 {
        for _ in 0..120 {
            p.step(DT);
        }
        let inside: Vec<f32> = p
            .smoke()
            .iter()
            .filter(|c| c.hi.x <= 3.6 + 1e-3 && c.lo.x >= -1e-3 && c.hi.z <= 2.4 + 1e-3)
            .map(|c| c.temperature_c - 20.0)
            .collect();
        let mean = inside.iter().sum::<f32>() / inside.len().max(1) as f32;
        if second % 60 == 0 {
            let w = p.matter_work();
            eprintln!(
                "{second} s: {} cells inside, mean rise {mean:.1} K, plumes {:.3} kg/s, air {:?} heat {:?}",
                inside.len(),
                p.plumes().iter().map(|x| x.kg_s).sum::<f32>(),
                w.air.time,
                w.heat.time
            );
        }
        rises.push(mean);
    }
    let (k, rho, c) = (0.48f64, 800.0f64, 840.0f64);
    let h_k = (k * rho * c / 600.0).sqrt() / 1000.0;
    let (a_o, h_o) = (0.8 * 2.0, 2.0f64);
    let a_t = 2.0 * (3.6 * 2.4) * 2.0 + 2.0 * (2.4 * 2.4) - a_o;
    let q_kw = f64::from(q) / 1000.0;
    let want = 6.85 * (q_kw * q_kw / (a_o * h_o.sqrt() * h_k * a_t)).cbrt();
    let got = f64::from(*rises.last().unwrap());
    let off = (got - want).abs() / want;
    eprintln!(
        "layer rise at 600 s {got:.1} K against MQH {want:.1} K ({:.1} % off)",
        off * 100.0
    );
    assert!(off <= 0.3, "{got} against {want}");
}

/// §5.4, Kawagoe (1958) and Huggett (1980): a 4 × 4 × 3 m room with a
/// 1.5 × 1.5 m window lets in air for `1.5 A √H` = 4.1 MW released inside
/// (the limit T19 (b) burns against; ±10 %), and none is read in the open.
#[test]
fn a_rooms_window_sets_its_ventilation_limit() {
    let (m, g) = gypsum();
    let ground = Object::from_columns(
        0.25,
        (IVec2::new(-6, -6), IVec2::new(24, 22)),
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
    let mut p = Physics::new(m, surfaces(), (Owner::Still, ground));
    p.set_air(Air {
        cell_m: 0.5,
        ..Air::default()
    });
    let got = p.ventilation_limit(Vec3::new(2.0, 2.0, 1.0)).unwrap();
    let want = 1.5e6 * 1.5 * 1.5 * 1.5f32.sqrt();
    let off = (got - want).abs() / want;
    eprintln!(
        "limit {got:.0} W against {want:.0} ({:.1} % off)",
        off * 100.0
    );
    assert!(off <= 0.1, "{got} against {want}");
    assert!(
        p.ventilation_limit(Vec3::new(10.0, 10.0, 1.0)).is_none(),
        "the open has none"
    );
}

/// The flux (W/m²) on the top face of still voxel `q` (voxels `s`) were it
/// at ambient: what lights it (contract §6.1).
fn flux_on(p: &Physics, q: IVec3, s: f32) -> f32 {
    let at = (q.as_vec3() + Vec3::new(0.5, 0.5, 1.0)) * s;
    let face = Face {
        owner: Owner::Still,
        voxel: q,
        dir: 4,
        at,
        normal: Vec3::Z,
    };
    let g = p.gas(&face);
    let k = |t: f32| (t + 273.15).powi(4);
    g.alpha * (g.t_c - 20.0) + g.eps_rad * 5.670_374e-8 * (k(g.t_rad_c) - k(20.0)) + g.extra_w_m2
}

/// The ISO 9705 room with wood pads (0.4 m square, a voxel thick) on its
/// floor's door half and a burner growing as a fast t² fire (0.0469 kW/s²,
/// to 1.5 MW) at `at`, for 600 s: the flux on the first pad as it lights (W/m²) and
/// the layer's mean temperature then (°C, by volume).
fn first_pad_lights(at: Vec3) -> Option<(f32, f32)> {
    let (mut m, g) = gypsum();
    let wood = m
        .add(Material {
            thermal: Some(Thermal::WOOD),
            burns: Some(voxphys_matter::Burns::WOOD),
            ..Material::solid("wood", 450.0)
        })
        .unwrap();
    let mut p = iso_room(m, g);
    let s = 0.2;
    let pads: Vec<IVec3> = [(12, 2), (12, 8), (15, 4), (15, 9)]
        .iter()
        .flat_map(|(x, y)| {
            (0..2).flat_map(move |i| (0..2).map(move |j| IVec3::new(x + i, y + j, 0)))
        })
        .collect();
    let cells: Vec<(IVec3, Option<Voxel>)> = pads
        .iter()
        .map(|q| (*q, Some(Voxel::new(wood, 0))))
        .collect();
    p.edit(Owner::Still, &cells);
    let burner = |t: f32| Burner {
        at,
        power_w: (46.9 * t * t).min(1.5e6),
        diameter_m: 0.3,
        radiant: 0.3,
    };
    let i = p.add_burner(burner(0.0));
    for step in 0..(600 * 120) {
        if step % 12 == 0 {
            p.set_burner(i, Some(burner(step as f32 * DT)));
            let o = p.object(Owner::Still).unwrap();
            if let Some(q) = pads.iter().find(|q| o.layers().burn.get(**q).state == 2) {
                let smoke = p.smoke();
                let v = |c: &voxphys_systems::Smoke| (c.hi - c.lo).element_product();
                let all: f32 = smoke.iter().map(v).sum();
                let mean =
                    smoke.iter().map(|c| c.temperature_c * v(c)).sum::<f32>() / all.max(1e-9);
                return Some((flux_on(&p, *q, s), mean));
            }
        }
        p.step(DT);
    }
    None
}

/// T18 (second half), Waterman (1968) and Babrauskas: floor items in the
/// ISO 9705 room under a growing fire ignite when the flux on them is
/// 15–25 kW/m² (its layer at 500–650 °C): flashover reached by the
/// model, no rule of its own; 7 of 8 burner positions. (The pads are wood,
/// which takes minutes to light at 15–20 kW/m², so the room burns 600 s.)
#[test]
#[ignore = "open: 0 of 8 in band; the pads light at 28.8 kW/m² with the layer at 700 °C: the flux climbs past 25 kW/m² before wood's ignition inertia (fitted to Babrauskas' 60-100 s at 30 kW/m²) lets a pad light"]
fn floor_items_ignite_at_flashovers_flux() {
    let mut good = 0;
    for k in 0..8 {
        let at = Vec3::new(0.3 + 0.2 * (k % 2) as f32, 0.5 + 0.2 * (k / 2) as f32, 0.0);
        let got = first_pad_lights(at);
        let ok = got.is_some_and(|(q, _)| (15e3..=25e3).contains(&q));
        eprintln!(
            "burner at {at}: {got:?} ({})",
            if ok { "in band" } else { "out" }
        );
        good += usize::from(ok);
    }
    assert!(good >= 7, "{good} of 8 positions in band");
}

/// A thin sheet (a voxel of a thin row) as a body `distance` metres off a
/// burner, facing it: what its hottest voxel reaches in `seconds`.
fn body_beside_a_burner(kind: Kind, wall: bool, distance: f32, seconds: f32) -> f32 {
    let mut m = Materials::default();
    let g = m
        .add(Material {
            thermal: Some(Thermal::GYPSUM),
            ..Material::solid("g", 800.0)
        })
        .unwrap();
    let steel = m
        .add(Material {
            thermal: Some(Thermal::STEEL),
            ..Material::solid("sheet", 400.0)
        })
        .unwrap();
    let s = 0.25;
    let ground = Object::from_columns(s, (IVec2::splat(-32), IVec2::splat(32)), |x, _, out| {
        out.push((-4, 0, Voxel::new(g, 0)));
        if wall && x == 3 {
            out.push((0, 24, Voxel::new(g, 0)));
        }
    });
    let mut p = Physics::new(m, surfaces(), (Owner::Still, ground));
    let mut plate = Object::new(s);
    for y in 0..8 {
        for z in 0..8 {
            plate.set(IVec3::new(0, y, z), Some(Voxel::new(steel, 0)));
        }
    }
    let at = Pose::new(Vec3::new(distance, -1.0, 0.0), Quat::IDENTITY);
    let id = p.add(plate, at, kind);
    p.add_burner(Burner {
        at: Vec3::ZERO,
        power_w: 30e6,
        diameter_m: 3.0,
        radiant: 0.35,
    });
    for _ in 0..(seconds / DT) as u32 {
        p.step(DT);
    }
    p.hot(Owner::Body(id))
        .into_iter()
        .map(|h| h.1)
        .fold(p.air().ambient_c, f32::max)
}

/// A body takes a flame's radiation as the still matter does, and a wall
/// between them shades it.
#[test]
fn a_body_warms_beside_a_fire_unless_a_wall_shades_it() {
    let open = body_beside_a_burner(Kind::Kinematic, false, 2.0, 10.0);
    let shaded = body_beside_a_burner(Kind::Kinematic, true, 2.0, 10.0);
    assert!(open > 30.0, "the plate reached {open:.0} C");
    assert!(
        shaded < 21.0,
        "the plate behind the wall reached {shaded:.0} C"
    );
}

/// A cold timber body in a room's hot layer takes its heat.
#[test]
fn a_body_in_a_hot_layer_warms() {
    let (m, g) = gypsum();
    let room = |x: i32, y: i32, out: &mut Vec<(i32, i32, Voxel)>| {
        let wall = x == 0 || y == 0 || x == 23 || y == 23;
        out.push((-4, 0, Voxel::new(g, 0)));
        if wall {
            out.push((0, 12, Voxel::new(g, 0)));
        }
        out.push((12, 16, Voxel::new(g, 0)));
    };
    let ground = Object::from_columns(0.25, (IVec2::ZERO, IVec2::splat(24)), |x, y, out| {
        room(x, y, out)
    });
    let mut p = Physics::new(m, surfaces(), (Owner::Still, ground));
    let mut beam = Object::new(0.25);
    for x in 0..4 {
        beam.set(IVec3::new(x, 0, 0), Some(Voxel::new(MaterialId(0), 0)));
    }
    let id = p.add(
        beam,
        Pose::new(Vec3::new(1.0, 1.0, 2.6), Quat::IDENTITY),
        Kind::Static,
    );
    p.add_burner(Burner {
        at: Vec3::new(3.0, 3.0, 0.0),
        power_w: 2e6,
        diameter_m: 1.0,
        radiant: 0.3,
    });
    for _ in 0..(30.0 / DT) as u32 {
        p.step(DT);
    }
    assert!(
        !p.hot(Owner::Body(id)).is_empty(),
        "the beam under the ceiling stayed cold"
    );
}

/// Two rooms with a doorway between them, a fire in the first: the layer's
/// temperature in the second after `seconds`, the doorway shut by a body
/// (a barrier, if `barrier`) or left open.
fn beyond_a_doorway(door: Option<bool>, seconds: f32) -> f32 {
    let (m, g) = gypsum();
    let s = 0.25;
    let ground = Object::from_columns(s, (IVec2::ZERO, IVec2::new(48, 24)), |x, y, out| {
        let wall = x == 0 || y == 0 || x == 47 || y == 23;
        let doorway = (11..13).contains(&y);
        out.push((-4, 0, Voxel::new(g, 0)));
        if wall || (x == 24 && !doorway) {
            out.push((0, 12, Voxel::new(g, 0)));
        } else if x == 24 {
            out.push((10, 12, Voxel::new(g, 0)));
        }
        out.push((12, 16, Voxel::new(g, 0)));
    });
    let mut p = Physics::new(m, surfaces(), (Owner::Still, ground));
    if let Some(barrier) = door {
        let mut leaf = Object::new(s);
        for y in 0..2 {
            for z in 0..10 {
                leaf.set(IVec3::new(0, y, z), Some(Voxel::new(g, 0)));
            }
        }
        let id = p.add(
            leaf,
            Pose::new(Vec3::new(6.0, 2.75, 0.0), Quat::IDENTITY),
            Kind::Static,
        );
        p.set_barrier(id, barrier);
    }
    p.add_burner(Burner {
        at: Vec3::new(3.0, 3.0, 0.0),
        power_w: 1e6,
        diameter_m: 1.0,
        radiant: 0.3,
    });
    for _ in 0..(seconds / DT) as u32 {
        p.step(DT);
    }
    p.smoke()
        .iter()
        .filter(|c| c.lo.x >= 6.5)
        .map(|c| c.temperature_c)
        .fold(p.air().ambient_c, f32::max)
}

/// A door that is a body stops the layer when it is a barrier, as the same
/// matter in the wall would.
#[test]
fn a_door_that_is_a_barrier_stops_the_layer() {
    let open = beyond_a_doorway(None, 40.0);
    let plain = beyond_a_doorway(Some(false), 40.0);
    let shut = beyond_a_doorway(Some(true), 40.0);
    assert!(open > 60.0, "through the open doorway: {open:.0} C");
    assert!(plain > 60.0, "past a body that is no barrier: {plain:.0} C");
    assert!(shut < 25.0, "past the shut door: {shut:.0} C");
}

/// A static body that is a barrier is a room: its roof holds a layer.
#[test]
fn a_barrier_with_a_roof_holds_a_layer_under_it() {
    let (m, g) = gypsum();
    let s = 0.25;
    let ground = Object::from_columns(s, (IVec2::splat(-16), IVec2::splat(16)), |_, _, out| {
        out.push((-4, 0, Voxel::new(g, 0)));
    });
    let mut p = Physics::new(m, surfaces(), (Owner::Still, ground));
    let mut hut = Object::new(s);
    for x in 0..16 {
        for y in 0..16 {
            for z in 0..12 {
                let shell = x == 0 || y == 0 || x == 15 || y == 15 || z == 11;
                let door = x == 0 && (7..9).contains(&y) && z < 8;
                if shell && !door {
                    hut.set(IVec3::new(x, y, z), Some(Voxel::new(g, 0)));
                }
            }
        }
    }
    let id = p.add(
        hut,
        Pose::new(Vec3::splat(0.0), Quat::IDENTITY),
        Kind::Static,
    );
    p.set_barrier(id, true);
    p.add_burner(Burner {
        at: Vec3::new(2.0, 2.0, 0.0),
        power_w: 5e5,
        diameter_m: 0.6,
        radiant: 0.3,
    });
    for _ in 0..(30.0 / DT) as u32 {
        p.step(DT);
    }
    let hottest = p
        .smoke()
        .iter()
        .map(|c| c.temperature_c)
        .fold(0.0, f32::max);
    assert!(hottest > 100.0, "the hut's layer is {hottest:.0} C");
}

/// A shut box of gypsum, 4 × 4 × 2.5 m, with `q` watts burning on its floor.
fn shut_room(q: f32) -> Physics {
    let (m, g) = gypsum();
    let s = 0.25;
    let ground = Object::from_columns(s, (IVec2::splat(-8), IVec2::splat(24)), |x, y, out| {
        out.push((-4, 0, Voxel::new(g, 0)));
        let inside = (0..16).contains(&x) && (0..16).contains(&y);
        let about = (-1..=16).contains(&x) && (-1..=16).contains(&y);
        if about && !inside {
            out.push((0, 11, Voxel::new(g, 0)));
        } else if inside {
            out.push((10, 11, Voxel::new(g, 0)));
        }
    });
    let mut p = Physics::new(m, surfaces(), (Owner::Still, ground));
    p.set_air(Air {
        cell_m: 0.5,
        ..Air::default()
    });
    let at = Vec3::new(2.0, 2.0, 0.0);
    p.add_burner(Burner {
        at,
        power_w: q,
        diameter_m: 0.6,
        radiant: 0.3,
    });
    p
}

/// A small fire in a shut room heats the room's own gas: 300 kW for 30 s is
/// 9 MJ into some 48 kg of air, a few hundred degrees (Drysdale ch. 10), and
/// no cell of it is hotter than a flame because little air leaks in.
#[test]
fn a_small_fire_in_a_shut_room_heats_its_gas_not_a_cell_past_a_flame() {
    let mut p = shut_room(3.0e5);
    let mut hottest = 0.0f32;
    for _ in 0..120 * 30 {
        p.step(DT);
        hottest = p
            .smoke()
            .iter()
            .map(|c| c.temperature_c)
            .fold(hottest, f32::max);
    }
    assert!(hottest < 800.0, "its layer reached {hottest:.0} °C");
}

/// However much burns, gas holds no more than a flame's temperature: the
/// 3.0 MJ its kilogram of air burns with takes it to some 2,300 K, not the
/// 3,000 K of a specific heat that stays as it is cold.
#[test]
fn no_gas_passes_a_flames_temperature() {
    let mut p = shut_room(2.0e7);
    let mut hottest = 0.0f32;
    for _ in 0..120 * 10 {
        p.step(DT);
        hottest = p
            .smoke()
            .iter()
            .map(|c| c.temperature_c)
            .fold(hottest, f32::max);
    }
    assert!(hottest < 2400.0, "its layer reached {hottest:.0} °C");
}
