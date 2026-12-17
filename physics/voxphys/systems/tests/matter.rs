//! The matter's own facts: what holds together, what is let go, and what
//! the pieces let go carry with them.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use glam::{IVec2, IVec3, Quat, Vec3};
use voxphys::{Kind, Owner, Surface, Surfaces};
use voxphys_matter::{Flows, Heat, Material, MaterialId, Materials, Object, Pose, Voxel};

type Physics = voxphys_systems::Physics<Owner>;

const S: f32 = 0.1;

/// Concrete (row 0), aluminium sheet (1) and kerosene (2), over a slab of
/// concrete 12.8 m round, its top at nought.
fn world() -> Physics {
    world_with(|_| {})
}

/// `world`, its still matter added to by `build`.
fn world_with(build: impl FnOnce(&mut Object)) -> Physics {
    let mut m = Materials::default();
    m.add(Material {
        crush_mpa: 30.0,
        knock_j: 54.0,
        ..Material::solid("concrete", 2400.0)
    });
    m.add(Material {
        crush_mpa: 300.0,
        ..Material::solid("aluminium", 2780.0)
    });
    m.add(Material::liquid("kerosene", 800.0, Flows::KEROSENE));
    let ground = Object::from_columns(S, (IVec2::splat(-64), IVec2::splat(64)), |_, _, out| {
        out.push((-16, 0, Voxel::new(MaterialId(0), 0)));
    });
    let mut ground = ground;
    build(&mut ground);
    ground.take_edits();
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let surfaces = Surfaces {
        rows: vec![surface; 3],
        ..Surfaces::default()
    };
    Physics::new(m, surfaces, (Owner::Still, ground))
}

/// A tank: an aluminium skin one voxel thick round kerosene, 24 voxels
/// long (x) and 6 across.
fn tank() -> Object {
    let mut o = Object::new(S);
    for z in 0..6 {
        for y in 0..6 {
            for x in 0..24 {
                let skin = y == 0 || y == 5 || z == 0 || z == 5 || x == 0 || x == 23;
                let row = if skin { 1 } else { 2 };
                o.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(row), 0)));
            }
        }
    }
    o
}

/// T13 (last clause), a liquid carries no tension: a tank whose skin is
/// cut through all round, joined across the cut only by its fuel, comes
/// apart into two bodies, every voxel kept by one of them and each half
/// keeping its own fuel; 16 of 16 over
/// where it is cut and how the tank lies.
#[test]
fn a_tank_cut_round_its_skin_comes_apart() {
    let mut apart = 0;
    for i in 0..16 {
        let mut p = world();
        let cut_at = 6 + i % 12;
        let turn = Quat::from_rotation_z(0.1 * i as f32);
        let pose = Pose::new(Vec3::new(0.01 * i as f32, 0.0, 2.0), turn);
        let id = p.add(tank(), pose, Kind::Dynamic);
        let before = p.object(Owner::Body(id)).unwrap().len();
        let ring: Vec<IVec3> = (0..6)
            .flat_map(|z| (0..6).map(move |y| IVec3::new(cut_at, y, z)))
            .filter(|v| v.y == 0 || v.y == 5 || v.z == 0 || v.z == 5)
            .collect();
        let made = p.knock(Owner::Body(id), &ring, Owner::Body);
        let left = p.object(Owner::Body(id)).map_or(0, Object::len);
        let off = made
            .iter()
            .map(|b| p.object(Owner::Body(*b)).map_or(0, Object::len))
            .sum::<usize>();
        eprintln!(
            "cut at {cut_at}: {} made; {left} + {off} of {}",
            made.len(),
            before - ring.len()
        );
        if made.len() == 1
            && left + off == before - ring.len()
            && off >= 36 * cut_at.min(23 - cut_at) as usize
        {
            apart += 1;
        }
    }
    assert_eq!(apart, 16, "{apart} of 16 came apart");
}

/// A content contract: a slab let go of the still matter (its last
/// column knocked out) falls as a body carrying its heat, its coats and
/// its cracks; nothing it carries is dropped.
#[test]
fn what_is_let_go_carries_its_layers() {
    let hot = IVec3::new(5, 5, 10);
    let mut p = world_with(|still| {
        // A column 1 voxel square from the ground to z = 9, a slab 8 × 8 on it.
        for z in 0..10 {
            still.set(IVec3::new(0, 0, z), Some(Voxel::new(MaterialId(0), 0)));
        }
        for y in 0..8 {
            for x in 0..8 {
                still.set(IVec3::new(x, y, 10), Some(Voxel::new(MaterialId(0), 0)));
            }
        }
        still.layers_mut().heat.set(
            hot,
            Heat {
                theta: 500.0,
                gain: 0.0,
            },
        );
        still.lay_coat(hot, MaterialId(1), 0.2);
        assert!(still.crack(hot, 0));
    });
    let made = p.knock(Owner::Still, &[IVec3::new(0, 0, 5)], Owner::Body);
    assert_eq!(made.len(), 1, "what is above the knocked voxel");
    let body = p.object(Owner::Body(made[0])).unwrap();
    assert_eq!(body.len(), 4 + 64);
    assert_eq!(body.layers().heat.get(hot).theta, 500.0);
    assert_eq!(
        body.coat(hot).and_then(|c| c.laid).map(|l| l.0),
        Some(MaterialId(1))
    );
    assert!(body.cracked(hot, 0));
    let still = p.object(Owner::Still).unwrap();
    assert!(still.layers().is_empty() && still.coat(hot).is_none());
}

/// T16's scene at 0.25 m on a gypsum ground: a 4 × 4 × 3 m room with a
/// window, wood on its floor beside a kerosene spill (both lit at 5 s);
/// outside it a steel strip between two columns, weighted to 0.8 of its
/// cold plastic moment and held at 800 °C from 5 s (it gives and falls);
/// and a still tank of water draining through a hole in its side (drops).
fn busy_scene() -> (Physics, MaterialId) {
    use voxphys_matter::{Burns, Thermal, Weakens};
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
    let steel = Material {
        crush_mpa: 275.0,
        shear_mpa: 159.0,
        modulus_mpa: 210_000.0,
        thermal: Some(Thermal::STEEL),
        weakens: Weakens::STEEL,
        ..Material::solid("steel", 7850.0)
    };
    let column = m.add(steel.clone()).unwrap();
    let (fill, s) = (0.5f32, 0.25f64);
    let strip = m
        .add(Material {
            fill,
            ..steel.clone()
        })
        .unwrap();
    let jet = m
        .add(Material::liquid("kerosene", 800.0, Flows::KEROSENE))
        .unwrap();
    let water = m
        .add(Material::liquid("water", 1000.0, Flows::WATER))
        .unwrap();
    let skin = m
        .add(Material {
            crush_mpa: 300.0,
            ..Material::solid("aluminium", 2780.0)
        })
        .unwrap();
    // (The strip spans y 0..=16 at z 4, its columns 4 voxels tall; its
    // weight on each voxel between them, 0.8 × 8 M_p / L².)
    let span = 16.0 * s;
    let f = f64::from(fill);
    let mp = 275e6 * f * s.powi(3) * (0.25 + 0.125 * (1.0 - f));
    let w = 0.8 * 8.0 * mp / (span * span);
    let own = 7850.0 * f * s.powi(3) * 9.80665;
    let load = m
        .add(Material::solid(
            "weight",
            ((w * s - own) / (9.80665 * s.powi(3))) as f32,
        ))
        .unwrap();
    let ground = Object::from_columns(
        0.25,
        (IVec2::new(-6, -6), IVec2::new(28, 26)),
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
            if x == 22 && (y == 0 || y == 16) {
                out.push((0, 4, Voxel::new(column, 0)));
            }
            if x == 22 && (0..=16).contains(&y) {
                out.push((4, 5, Voxel::new(strip, 0)));
            }
            if x == 22 && (1..16).contains(&y) {
                out.push((5, 6, Voxel::new(load, 0)));
            }
        },
    );
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let surfaces = Surfaces {
        rows: vec![surface; 32],
        ..Surfaces::default()
    };
    let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
    p.set_air(voxphys_systems::Air {
        cell_m: 0.5,
        ..voxphys_systems::Air::default()
    });
    let mut tank = Object::new(0.25);
    for k in 0..8 {
        for j in 0..4 {
            for i in 0..4 {
                let wall = i == 0 || j == 0 || k == 0 || i == 3 || j == 3 || k == 7;
                tank.set(
                    IVec3::new(i, j, k),
                    Some(Voxel::new(if wall { skin } else { water }, 0)),
                );
            }
        }
    }
    tank.set(IVec3::new(3, 1, 1), None);
    p.add(
        tank,
        Pose::new(Vec3::new(4.5, 21.0, 0.0), Quat::IDENTITY),
        Kind::Kinematic,
    );
    p.pour(Owner::Still, Vec3::new(3.0, 3.0, 0.5), jet, 0.05);
    (p, jet)
}

/// A hash of everything the matter's systems keep: each owner's voxels
/// (sorted), layers (heat, burning, soaked, films, cracks) and pose; the
/// drops, the hot layer's cells, the flames, and the heat's books.
fn digest(p: &mut Physics) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    let f = |x: f32, h: &mut DefaultHasher| x.to_bits().hash(h);
    let owners: Vec<Owner> = std::iter::once(Owner::Still)
        .chain(p.bodies().map(|(id, _)| Owner::Body(id)))
        .collect();
    for owner in owners {
        owner.hash(&mut h);
        if let Owner::Body(id) = owner {
            let pose = p.body(id).unwrap().pose();
            for x in pose.at.to_array().into_iter().chain(pose.rot.to_array()) {
                f(x, &mut h);
            }
        }
        let o = p.object(owner).unwrap();
        let mut voxels: Vec<_> = o
            .voxels()
            .map(|(q, v)| (q.to_array(), v.material.0, v.tone))
            .collect();
        voxels.sort_unstable();
        voxels.hash(&mut h);
        let l = o.layers();
        for (key, b) in l.heat.bricks() {
            key.to_array().hash(&mut h);
            b.iter()
                .for_each(|c| (c.theta.to_bits(), c.gain.to_bits()).hash(&mut h));
        }
        for (key, b) in l.burn.bricks() {
            key.to_array().hash(&mut h);
            b.iter().for_each(|c| {
                (
                    c.state,
                    c.ftp.to_bits(),
                    c.fuel_kg.to_bits(),
                    c.doused_j.to_bits(),
                )
                    .hash(&mut h);
            });
        }
        for (key, b) in l.wet.bricks() {
            key.to_array().hash(&mut h);
            b.iter().for_each(|c| (c.row, c.m3.to_bits()).hash(&mut h));
        }
        for (key, b) in l.films.bricks() {
            key.to_array().hash(&mut h);
            for c in b.iter() {
                (
                    c.lower.0,
                    c.lower.1.to_bits(),
                    c.upper.0,
                    c.upper.1.to_bits(),
                )
                    .hash(&mut h);
                (c.theta.to_bits(), c.out.map(f32::to_bits), c.lit).hash(&mut h);
            }
        }
        l.cracks.hash(&mut h);
    }
    for d in p.drops() {
        for x in d.at.to_array().into_iter().chain(d.velocity.to_array()) {
            f(x, &mut h);
        }
        (d.volume_m3.to_bits(), d.material.0, d.lit).hash(&mut h);
        f(d.temperature_c, &mut h);
    }
    for c in p.smoke() {
        for x in c.lo.to_array().into_iter().chain(c.hi.to_array()) {
            f(x, &mut h);
        }
        f(c.temperature_c, &mut h);
        f(c.soot_kg_m3, &mut h);
    }
    for fl in p.flames() {
        for x in fl
            .at
            .to_array()
            .into_iter()
            .chain([fl.power_w, fl.height_m, fl.soot_kg_s])
        {
            f(x, &mut h);
        }
    }
    let l = p.ledger();
    for x in [
        l.stored, l.released, l.crush, l.added, l.air, l.gone, l.settled, l.boiled,
    ] {
        x.to_bits().hash(&mut h);
    }
    h.finish()
}

/// What T16's run saw: the digest each second, and how busy each system
/// was at some point (burning voxels or pools, layer cells, drops, film
/// cells, voxels that gave, bodies made).
#[derive(Debug, PartialEq)]
struct Busy {
    digests: Vec<u64>,
    seen: [usize; 6],
}

/// T16's scene run 20 s on `threads` threads.
fn run_busy(threads: usize) -> Busy {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap();
    pool.install(|| {
        let (mut p, _) = busy_scene();
        p.stand();
        let strip: Vec<IVec3> = (0..=16).map(|y| IVec3::new(22, y, 4)).collect();
        let (mut digests, mut seen) = (Vec::new(), [0usize; 6]);
        for step in 0..2400usize {
            if step == 600 {
                let o = p.object_mut(Owner::Still).unwrap();
                let mut films = Vec::new();
                for (key, b) in o.layers().films.bricks() {
                    for (i, film) in b.iter().enumerate() {
                        if film.lower.1 + film.upper.1 > 0.0 {
                            let i = i as i32;
                            films.push((
                                IVec3::new(key.x * 8 + i % 8, key.y * 8 + i / 8, key.z),
                                *film,
                            ));
                        }
                    }
                }
                for (at, mut film) in films {
                    film.theta = 25.0;
                    o.layers_mut().films.set(at, film);
                }
                assert!(p.ignite_at(Vec3::new(3.0, 3.0, 0.1)), "the spill lit");
                for x in 2..10 {
                    let _ = p.ignite(Owner::Still, IVec3::new(x, 5, 0));
                }
                for v in &strip {
                    p.set_temperature(Owner::Still, *v, Some(800.0));
                }
            }
            // (An edit in the middle of a heat tick: the wall by the fire
            // knocked through, and the floor's wood beside the spill.)
            if step == 1206 {
                p.edit(
                    Owner::Still,
                    &[(IVec3::new(-1, 4, 2), None), (IVec3::new(9, 9, 0), None)],
                );
            }
            p.step(1.0 / 120.0);
            p.knock_yields(|_| true, Owner::Body);
            let made = p.give_way(|_| true, Owner::Body).len();
            let now = [
                p.flames().len(),
                p.smoke().len(),
                p.drops().len(),
                p.films(Owner::Still).len(),
            ];
            for (s, n) in seen.iter_mut().zip(now) {
                *s = (*s).max(n);
            }
            seen[4] += p.gave().len();
            seen[5] += made;
            if step % 120 == 119 {
                digests.push(digest(&mut p));
            }
        }
        Busy { digests, seen }
    })
}

/// T16, the engine's determinism rule: a 20 s scene with every system busy
/// (a burning room, a spill, drops, a floor that gives, an edit in the
/// middle of a heat tick), run twice on 4 threads and once on 1, keeps the
/// same hash of every layer, film, drop, layer cell, crack and pose at
/// every second.
#[test]
#[ignore = "slow: scripts/slow-tests.sh"]
fn every_system_busy_runs_the_same_on_one_and_four_threads() {
    let four = run_busy(4);
    eprintln!(
        "4 threads: seen {:?} (flames, layer cells, drops, film cells, gave, bodies)",
        four.seen
    );
    assert!(
        four.seen.iter().all(|n| *n > 0),
        "every system busy: {:?}",
        four.seen
    );
    assert_eq!(run_busy(4), four, "run twice on 4 threads");
    assert_eq!(run_busy(1), four, "on 1 thread");
}

/// What is not used costs nothing (`docs/engine.md`, the matter stage):
/// with nothing hot, wet, burning or stood, a scene of matter dug, knocked
/// out, falling and crushing (a pillar of the still matter cut at its foot
/// so its top falls as a piece, blocks dropped on the ground, what the
/// contacts crush knocked out) gives the matter stage no work in any
/// system, time, items or calls, at every step. (Met in the mining game,
/// whose rounds dug, propped and let fall a roof with nothing hot.)
#[test]
fn nothing_hot_costs_nothing() {
    let mut p = world_with(|o| {
        for z in 0..30 {
            for y in 0..4 {
                for x in 0..4 {
                    o.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
                }
            }
        }
    });
    for i in 0..3 {
        let mut block = Object::new(S);
        for z in 0..4 {
            for y in 0..4 {
                for x in 0..4 {
                    block.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
                }
            }
        }
        let at = Vec3::new(-2.0 + 0.7 * i as f32, -1.0, 1.0 + 0.5 * i as f32);
        p.add(block, Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
    }
    let foot: Vec<IVec3> = (0..4)
        .flat_map(|y| (0..4).map(move |x| IVec3::new(x, y, 2)))
        .collect();
    let pieces = p.knock(Owner::Still, &foot, Owner::Body);
    assert!(!pieces.is_empty(), "the pillar's top is let go as a piece");
    for step in 0..360 {
        p.step(1.0 / 120.0);
        p.knock_yields(|_| true, Owner::Body);
        let work = p.matter_work();
        assert!(work.is_idle(), "step {step}: {work:?}");
    }
    let fell = pieces
        .iter()
        .filter_map(|id| p.body(*id))
        .all(|b| b.middle().z < 2.0);
    assert!(fell, "the piece fell");
}
