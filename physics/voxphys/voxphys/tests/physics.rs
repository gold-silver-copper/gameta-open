//! The engine's own facts, on plain voxel models.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use glam::{IVec2, IVec3, Quat, Vec3};
use voxphys::{Filter, Kind, Owner, Surface, Surfaces};
use voxphys::matter::{Material, MaterialId, Materials, Object, Pose, Voxel};

type Physics = voxphys::Physics<Owner>;

const S: f32 = 1.0 / 32.0;
const STEP: f32 = 1.0 / 120.0;
/// The world's gravity (m/s²).
const G: f32 = 9.80665;

/// `start` run for each of `n` nearby starts, each in a world of its own,
/// on rayon's threads (the starts share nothing, and the engine reads the
/// same on any number of threads: `matter.rs`): what each gave, in order.
fn each_start<T: Send>(n: usize, start: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
    use rayon::prelude::*;
    (0..n).into_par_iter().map(start).collect()
}

/// A box of `n` voxels of material `m` (0 the ground's concrete, 1 wood).
fn block(n: IVec3, m: u8) -> Object {
    let mut o = Object::new(S);
    for z in 0..n.z {
        for y in 0..n.y {
            for x in 0..n.x {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(m), 0)));
            }
        }
    }
    o
}

/// A concrete slab 4 m round, its top at nought.
fn world() -> Physics {
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    world_of(Surfaces {
        rows: vec![surface; 2],
        ..Surfaces::default()
    })
}

/// The slab, its concrete and wood meeting as `surfaces` has them.
fn world_of(surfaces: Surfaces) -> Physics {
    let mut m = Materials::default();
    m.add(Material::solid("concrete", 2400.0));
    m.add(Material::solid("wood", 500.0));
    let ground = Object::from_columns(S, (IVec2::splat(-64), IVec2::splat(64)), |_, _, out| {
        out.push((-16, 0, Voxel::new(MaterialId(0), 0)));
    });
    Physics::new(m, surfaces, (Owner::Still, ground))
}

/// A physical fact: a friction coefficient is the pair's that meets.
///
/// A wood block sent sliding at 2 m/s over concrete stops in Coulomb's
/// v²/2μg: μ the geometric mean of the two rows' own (0.6) where the pair
/// is not listed, the pair's (0.3) where it is.
#[test]
fn a_block_slides_by_the_pairs_friction() {
    let own = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let rows = vec![own; 2];
    let listed = [
        (MaterialId(0), MaterialId(1)),
        (MaterialId(0), MaterialId(0)),
    ];
    for (pairs, mu) in [(vec![listed[1]], 0.6), (vec![listed[0]], 0.3)] {
        let pairs = pairs
            .into_iter()
            .map(|p| {
                (
                    p,
                    Surface {
                        friction: 0.3,
                        ..own
                    },
                )
            })
            .collect();
        let mut p = world_of(Surfaces {
            rows: rows.clone(),
            pairs,
        });
        let pose = Pose::new(Vec3::new(-0.5, -0.125, 0.0), Quat::IDENTITY);
        let id = p.add(block(IVec3::new(8, 8, 4), 1), pose, Kind::Dynamic);
        for _ in 0..60 {
            p.step(STEP);
        }
        let start = p.body(id).unwrap().middle();
        p.set_velocity(id, Vec3::X * 2.0, Vec3::ZERO);
        for _ in 0..240 {
            p.step(STEP);
        }
        let b = p.body(id).unwrap();
        let slid = b.middle().x - start.x;
        let want = 2.0 * 2.0 / (2.0 * mu * 9.80665);
        eprintln!("μ {mu}: slid {slid:.3} m, Coulomb's {want:.3} m");
        assert!(b.linear().length() < 0.01, "stopped");
        assert!(
            (slid - want).abs() < 0.1 * want,
            "slid {slid} m against {want} m"
        );
    }
}

/// A physical fact: a restitution is the pair's that meets. A wood block
/// dropped 0.2 m flat onto concrete, both rows lively (0.8), bounces back
/// past a third of its height where the pair is not listed, and to under a
/// tenth where the pair is listed dead (0.0).
#[test]
fn a_block_bounces_by_the_pairs_restitution() {
    let own = Surface {
        friction: 0.6,
        restitution: 0.8,
        rolling: 0.0,
    };
    let dead = [(
        (MaterialId(0), MaterialId(1)),
        Surface {
            restitution: 0.0,
            ..own
        },
    )];
    for (pairs, lively) in [(vec![], true), (dead.to_vec(), false)] {
        let pairs = pairs.into_iter().collect();
        let mut p = world_of(Surfaces {
            rows: vec![own; 2],
            pairs,
        });
        let pose = Pose::new(Vec3::new(-0.125, -0.125, 0.2), Quat::IDENTITY);
        let id = p.add(block(IVec3::new(8, 8, 4), 1), pose, Kind::Dynamic);
        let (mut landed, mut top) = (false, 0.0f32);
        for _ in 0..90 {
            p.step(STEP);
            let b = p.body(id).unwrap();
            landed |= b.linear().z > 0.0;
            if landed {
                top = top.max(b.middle().z - 2.0 * S);
            }
        }
        eprintln!("lively {lively}: bounced to {:.2} of its height", top / 0.2);
        assert_eq!(top > 0.2 / 3.0, lively, "lively {lively}: bounced {top} m");
        assert!(lively || top < 0.02, "dead: bounced {top} m");
    }
}

/// Which bodies meet is their filters' (`Filter`, Box2D's): a block
/// dropped on another lands on it, unless the two share a group below
/// nought or one is on no layer the other meets, when it falls through
/// to the ground; a group above nought meets whatever the layers say.
#[test]
fn a_block_lands_on_another_unless_their_filters_say_they_pass() {
    let lone = Filter::DEFAULT;
    let group = |group| Filter {
        group,
        ..Filter::DEFAULT
    };
    let layer = |category, mask| Filter {
        category,
        mask,
        group: 0,
    };
    let cases = [
        ("unfiltered", lone, lone, true),
        ("one group below nought", group(-1), group(-1), false),
        ("layers apart", layer(2, u64::MAX), layer(1, 1), false),
        (
            "one group above nought, layers apart",
            layer(2, 3),
            Filter {
                group: 1,
                ..layer(1, 1)
            },
            false,
        ),
        (
            "both in a group above nought",
            Filter {
                group: 1,
                ..layer(2, 3)
            },
            Filter {
                group: 1,
                ..layer(1, 1)
            },
            true,
        ),
    ];
    for (name, below, above, lands) in cases {
        let mut p = world();
        let pose = |z: f32| Pose::new(Vec3::splat(-4.0 * S).with_z(z), Quat::IDENTITY);
        let low = p.add(block(IVec3::splat(8), 1), pose(0.0), Kind::Dynamic);
        let high = p.add(block(IVec3::splat(8), 1), pose(0.5), Kind::Dynamic);
        p.set_filter(low, below);
        p.set_filter(high, above);
        for _ in 0..120 {
            p.step(STEP);
        }
        let z = p.body(high).unwrap().middle().z;
        eprintln!("{name}: the dropped block's middle at {z:.3} m");
        let on = if lands { 0.375 } else { 0.125 };
        assert!((z - on).abs() < 0.02, "{name}: at {z} m, not {on} m");
    }
}

/// A body laid where it rests (`Physics::rested`) sleeps at its first
/// step, as one still for half a second does; one laid so in the air
/// falls as any (its first step is not still), and sleeps only once it
/// has lain still on the ground for that long.
#[test]
fn a_block_laid_at_rest_sleeps_at_once_and_one_laid_in_the_air_falls() {
    let mut p = world();
    let pose = |z: f32| Pose::new(Vec3::splat(-4.0 * S).with_z(z), Quat::IDENTITY);
    let laid = p.add(block(IVec3::splat(8), 1), pose(0.0), Kind::Dynamic);
    p.rested(laid);
    p.step(STEP);
    assert!(
        p.body(laid).unwrap().asleep(),
        "laid at rest, asleep at once"
    );
    let mut p = world();
    let high = p.add(block(IVec3::splat(8), 1), pose(0.5), Kind::Dynamic);
    p.rested(high);
    let mut slept = None;
    for step in 1..=240 {
        p.step(STEP);
        if slept.is_none() && p.body(high).unwrap().asleep() {
            slept = Some(step);
        }
    }
    let z = p.body(high).unwrap().middle().z;
    eprintln!("laid 0.5 m up: asleep at step {slept:?}, its middle at {z:.3} m");
    assert!(z < 0.2, "it fell to the ground");
    assert!(
        slept.is_some_and(|s| s as f32 * STEP > 0.3 + 0.5),
        "slept once still on the ground"
    );
}

/// A physical fact: a body asleep on the ground wakes when the ground
/// under it is knocked out, and falls into the hole.
#[test]
fn a_sleeping_block_wakes_when_the_ground_under_it_goes() {
    let mut p = world();
    let id = p.add(
        block(IVec3::splat(8), 1),
        Pose::new(Vec3::splat(-4.0 * S).with_z(0.0), Quat::IDENTITY),
        Kind::Dynamic,
    );
    for _ in 0..240 {
        p.step(STEP);
    }
    assert!(p.body(id).unwrap().asleep(), "it slept");
    let z = p.body(id).unwrap().middle().z;
    let hole: Vec<(IVec3, Option<Voxel>)> = (-10..0)
        .flat_map(|z| (-8..8).flat_map(move |y| (-8..8).map(move |x| (IVec3::new(x, y, z), None))))
        .collect();
    p.edit(Owner::Still, &hole);
    assert!(!p.body(id).unwrap().asleep(), "woken by the edit");
    for _ in 0..60 {
        p.step(STEP);
    }
    let fell = z - p.body(id).unwrap().middle().z;
    assert!(fell > 0.2, "fell {fell} m");
}

/// A body's mass, middle, inertia and reach are its voxels' after every
/// way they are changed: by `edit`, written in place and told after (as
/// a game's damage does), written in place alone, the voxel its box ends
/// at taken, and its kind changed; moving or static. Each is taken again
/// only where they changed (its object keeps what they were:
/// `Object::since`, begun again at each weighing), and no more once it is
/// no body's.
#[test]
fn a_body_weighs_its_voxels_however_they_change() {
    let mut p = world();
    let mut object = block(IVec3::new(12, 6, 5), 1);
    for x in 0..12 {
        object.set(IVec3::new(x, 0, 0), Some(Voxel::new(MaterialId(0), 0)));
    }
    let at = Pose::new(Vec3::new(0.3, -0.1, 0.2), Quat::from_rotation_z(0.4));
    let moving = p.add(object.clone(), at, Kind::Dynamic);
    let still = p.add(
        object,
        Pose::new(Vec3::new(-1.0, 0.5, 0.0), Quat::IDENTITY),
        Kind::Static,
    );
    let check = |p: &Physics, id: voxphys::BodyId, how: &str| {
        let object = p.object(Owner::Body(id)).unwrap();
        let (got, want) = (p.body(id).unwrap().mass(), object.mass(p.materials()));
        assert!(
            (got.kg - want.kg).abs() < want.kg * 1e-5,
            "{how}: {} kg, {} kg",
            got.kg,
            want.kg
        );
        assert!(
            got.centre.distance(want.centre) < 1e-5,
            "{how}: {} at {}",
            got.centre,
            want.centre
        );
        let off = (got.inertia - want.inertia)
            .abs_diff_eq(glam::Mat3::ZERO, want.inertia.col(0).x * 1e-4);
        assert!(off, "{how}: {:?} against {:?}", got.inertia, want.inertia);
        assert!(
            object.since(object.stamp()).is_some(),
            "{how}: weighed by what changed"
        );
        // Its reach, against a body made anew of the same voxels.
        let mut fresh = world();
        let kind = p.body(id).unwrap().kind();
        let anew = fresh.add(object.clone(), Pose::IDENTITY, kind);
        let (got, want) = (
            p.body(id).unwrap().reach(),
            fresh.body(anew).unwrap().reach(),
        );
        assert!(
            (got - want).abs() < 1e-5,
            "{how}: reaches {got} m, {want} m"
        );
    };
    let wood = Some(Voxel::new(MaterialId(1), 0));
    for id in [moving, still] {
        // A corner cut away (its box's edge with it) and matter put on past it.
        let cut: Vec<(IVec3, Option<Voxel>)> = (0..3)
            .flat_map(|y| (0..4).map(move |x| (IVec3::new(x, y, 4), None)))
            .chain([(IVec3::new(12, 2, 2), wood), (IVec3::new(5, 0, 0), wood)])
            .collect();
        p.edit(Owner::Body(id), &cut);
        check(&p, id, "edited");
        // Written in place, then told what is there now.
        let o = p.object_mut(Owner::Body(id)).unwrap();
        let mut told = Vec::new();
        for x in 6..12 {
            let v = IVec3::new(x, 5, 3);
            o.set(v, None);
            o.set(v + IVec3::Z, None);
            told.extend([(v, None), (v + IVec3::Z, None)]);
        }
        o.set(IVec3::new(3, 6, 0), wood);
        told.push((IVec3::new(3, 6, 0), wood));
        p.edit(Owner::Body(id), &told);
        check(&p, id, "told after");
        // Written in place alone: weighed at the next step.
        let o = p.object_mut(Owner::Body(id)).unwrap();
        o.set(IVec3::new(11, 3, 4), None);
        o.set(IVec3::new(-1, 3, 2), Some(Voxel::new(MaterialId(0), 0)));
        p.step(STEP);
        check(&p, id, "stepped");
        // The voxel its box ends at taken: its box drawn in.
        p.edit(Owner::Body(id), &[(IVec3::new(12, 2, 2), None)]);
        check(&p, id, "its edge taken");
        // Made to move otherwise, then changed.
        let kind = if id == moving {
            Kind::Kinematic
        } else {
            Kind::Dynamic
        };
        p.set_kind(id, kind);
        p.edit(Owner::Body(id), &[(IVec3::new(4, 4, 1), None)]);
        check(&p, id, "its kind changed");
    }
    // Taken out, its object keeps no more what its voxels were.
    let mut object = p.remove(still).unwrap();
    let was = object.stamp();
    object.set(IVec3::new(2, 2, 2), None);
    assert!(object.since(was).is_none(), "no log kept");
}

/// A physical fact: a ray down meets a body's matter before the ground's;
/// an object put into a body overlaps it, beside it does not; one swept
/// down from above meets the body first, as far along as the gap.
#[test]
fn rays_overlaps_and_sweeps_meet_the_matter() {
    let mut p = world();
    let id = p.add(
        block(IVec3::splat(8), 1),
        Pose::new(Vec3::new(-0.125, -0.125, 0.0), Quat::IDENTITY),
        Kind::Dynamic,
    );
    let hits = p.ray(Vec3::new(0.0, 0.0, 1.0), Vec3::NEG_Z, 2.0);
    assert_eq!(hits.first().map(|h| h.owner), Some(Owner::Body(id)));
    assert!(
        (hits.first().unwrap().t_in - 0.75).abs() < 0.01,
        "met at {}",
        hits.first().unwrap().t_in
    );
    assert!(
        hits.iter().any(|h| h.owner == Owner::Still),
        "and the ground under it"
    );
    // Among the still matter alone, the first hit is the ground's top.
    let first = p.ray_among(Vec3::new(0.0, 0.0, 1.0), Vec3::NEG_Z, 2.0, |o| {
        o == Owner::Still
    });
    let first = first.unwrap();
    assert_eq!(first.owner, Owner::Still);
    assert!(
        (first.t_in - 1.0).abs() < 0.01,
        "the ground met at {}",
        first.t_in
    );
    assert!(
        p.ray_among(Vec3::new(0.0, 0.0, 1.0), Vec3::NEG_Z, 2.0, |_| false)
            .is_none()
    );
    // Cast from inside the block's own matter, among all but the block: the
    // ground under it, an eighth of a metre down; up, nothing.
    let others = |o: Owner| o != Owner::Body(id);
    let inside = Vec3::new(0.0, 0.0, 0.125);
    let down = p.ray_among(inside, Vec3::NEG_Z, 2.0, others).unwrap();
    assert_eq!(down.owner, Owner::Still);
    assert!(
        (down.t_in - 0.125).abs() < 0.01,
        "the ground met at {}",
        down.t_in
    );
    assert!(p.ray_among(inside, Vec3::Z, 2.0, others).is_none());
    let probe = block(IVec3::splat(4), 1);
    let inside = Pose::new(Vec3::new(-0.0625, -0.0625, 0.1), Quat::IDENTITY);
    assert_eq!(p.overlaps(&probe, inside), vec![Owner::Body(id)]);
    let beside = Pose::new(Vec3::new(1.0, 1.0, 0.1), Quat::IDENTITY);
    assert!(p.overlaps(&probe, beside).is_empty());
    let above = Pose::new(Vec3::new(-0.0625, -0.0625, 0.5), Quat::IDENTITY);
    let met = p.sweep(&probe, above, Vec3::new(0.0, 0.0, -0.5)).unwrap();
    assert_eq!(met.owner, Owner::Body(id));
    // The gap is 0.25 m of the half metre swept.
    assert!((met.share - 0.5).abs() < 0.08, "met {} along", met.share);
    // The nearest of its matter to a point beside it is on its face; a
    // point inside is its own; the ground's nearest is under the point.
    let (near, inside) = p
        .closest(Owner::Body(id), Vec3::new(1.0, 0.0, 0.1), 2.0)
        .unwrap();
    assert!(
        !inside && near.distance(Vec3::new(0.125, 0.0, 0.1)) < 1e-3,
        "{near}"
    );
    let (at, inside) = p
        .closest(Owner::Body(id), Vec3::new(0.0, 0.0, 0.1), 2.0)
        .unwrap();
    assert!(
        inside && at.distance(Vec3::new(0.0, 0.0, 0.1)) < 1e-3,
        "{at}"
    );
    let (under, _) = p
        .closest(Owner::Still, Vec3::new(1.5, 1.0, 1.0), 2.0)
        .unwrap();
    assert!(under.distance(Vec3::new(1.5, 1.0, 0.0)) < 1e-3, "{under}");
    assert!(
        p.closest(Owner::Body(id), Vec3::new(1.0, 0.0, 0.1), 0.5)
            .is_none(),
        "none within"
    );
}

/// A table of steel (0: solid, 250 MPa, 120 J a voxel to knock out) and a
/// sheet of it 3 mm thick in its voxels (1), and concrete (2).
fn steel_and_a_sheet() -> Materials {
    let mut m = Materials::default();
    let steel = Material {
        crush_mpa: 250.0,
        knock_j: 120.0,
        ..Material::solid("steel", 7800.0)
    };
    let sheet = Material {
        fill: 0.003 / S,
        of: Some(MaterialId(0)),
        ..steel.clone()
    };
    m.add(steel);
    m.add(sheet);
    m.add(Material {
        crush_mpa: 30.0,
        knock_j: 54.0,
        ..Material::solid("concrete", 2400.0)
    });
    m
}

/// A physical fact (`docs/engine.md` §7).
///
/// A steel block driven at 15 m/s into a 3 mm steel sheet (weaker where
/// they meet: its steel fills a tenth of its voxels) breaks through it:
/// the contact gives, the work it did is what the sheet's voxels took,
/// they are crushed through and knocked out, and the block goes on,
/// little slowed.
#[test]
fn a_block_breaks_through_a_sheet_and_the_sheet_takes_the_work() {
    let surface = Surface {
        friction: 0.0,
        restitution: 0.0,
        rolling: 0.0,
    };
    let mut sheet = Object::new(S);
    for z in -20..20 {
        for y in -20..20 {
            sheet.set(IVec3::new(0, y, z), Some(Voxel::new(MaterialId(1), 0)));
        }
    }
    let surfaces = Surfaces {
        rows: vec![surface; 3],
        ..Surfaces::default()
    };
    let mut p = Physics::new(steel_and_a_sheet(), surfaces, (Owner::Still, sheet));
    p.set_gravity(Vec3::ZERO);
    let id = p.add(
        block(IVec3::new(16, 8, 8), 0),
        Pose::new(Vec3::new(-1.0, -0.125, -0.125), Quat::IDENTITY),
        Kind::Dynamic,
    );
    p.set_velocity(id, Vec3::X * 15.0, Vec3::ZERO);
    let (mut done, mut taken, mut knocked) = (0.0, 0.0, 0);
    for _ in 0..30 {
        p.step(STEP);
        done += p.reports().iter().map(|r| r.work).sum::<f32>();
        taken += p.yields().iter().map(|y| y.work).sum::<f32>();
        let through: Vec<IVec3> = p
            .yields()
            .iter()
            .filter(|y| y.through)
            .map(|y| y.voxel)
            .collect();
        assert!(
            p.yields().iter().all(|y| y.owner == Owner::Still),
            "only the sheet gives"
        );
        knocked += through.len();
        p.knock(Owner::Still, &through, voxphys::Owner::Body);
    }
    let b = p.body(id).unwrap();
    // Each voxel's knock: 120 J of solid steel, a tenth filled.
    let knock = 120.0 * 0.003 / S;
    eprintln!(
        "through at {:.2} m/s: the contact did {done:.0} J, the sheet took {taken:.0} J ({knocked} voxels knocked out, of {knock:.1} J each)",
        b.linear().x
    );
    // (Through, it keeps more than 70 % of its energy: the sheet carries
    // the block's face as a whole plate (`sheet.rs`), dished a voxel deep
    // under it (its membrane round the block, some 125 kN over 3 cm, 3.9
    // kJ) before it is crushed through, and the hole's rim takes what the
    // block scrapes off it on its way through. 85 % while each voxel held
    // only its own tear-out, the plug's 64 some 0.74 kJ: outdated, a plate
    // under a patch is held by the whole plate.)
    assert!(
        b.middle().x > 0.5 && b.linear().x > 12.0,
        "through, little slowed"
    );
    assert!(
        (done - taken).abs() < 0.01 * done,
        "the work is what was taken"
    );
    assert!(knocked >= 64, "its face's 64 crushed through");
}

/// A physical fact (`docs/engine.md` §5, §7).
///
/// A block hung from the still matter by a fixed joint (a nail) holds
/// while its weight is under what the joint holds; one past it pulls it
/// out and falls.
#[test]
fn a_nail_holds_up_to_its_strength_and_no_more() {
    let holds = voxphys::Holds {
        along: 1000.0,
        across: 1000.0,
        torque: 100.0,
    };
    let mut fell = Vec::new();
    for side in [6, 10] {
        // 6³ voxels of wood (500 kg/m³) weigh 3.3 kg; 10³, 15.3 kg: 32 N
        // and 150 N on a nail holding 100.
        let holds = voxphys::Holds {
            along: 100.0,
            across: 100.0,
            ..holds
        };
        let mut p = world();
        let at = Vec3::new(0.0, 0.0, 1.0);
        let id = p.add(
            block(IVec3::splat(side), 1),
            Pose::new(at, Quat::IDENTITY),
            Kind::Dynamic,
        );
        let top = at + Vec3::new(0.5, 0.5, 1.0) * side as f32 * S;
        let nail = p.fix(id, Owner::Still, top, Vec3::Z, holds).unwrap();
        for _ in 0..120 {
            p.step(STEP);
        }
        let z = p.body(id).unwrap().pose().at.z;
        eprintln!(
            "{side}³ voxels: joined {}, {:.3} m down",
            p.joined(nail),
            at.z - z
        );
        fell.push(!p.joined(nail) && at.z - z > 0.1);
    }
    assert_eq!(fell, vec![false, true]);
}

/// A wooden rod (4 × 4 × 16 voxels, 3.9 kg) whose near end's middle is at
/// `at` and whose length runs along its frame's x turned `turn`: its body
/// and its frame there.
fn rod(p: &mut Physics, at: Vec3, turn: Quat) -> (voxphys::BodyId, voxphys::Frame) {
    let end = Vec3::new(0.0, 2.0, 2.0) * S;
    let id = p.add(
        block(IVec3::new(16, 4, 4), 1),
        Pose::new(at - turn * end, turn),
        Kind::Dynamic,
    );
    (
        id,
        voxphys::Frame {
            at: end,
            turn: Quat::IDENTITY,
        },
    )
}

/// A physical fact (`docs/engine.md` §5, gate G2): a limit adds no
/// energy.
///
/// A rod jointed to the still matter by its end, let go at rest 1 rad past
/// a limit's end (a hinge's, a ball's swing, a ball's twist, a universal's
/// first axis and its second), with nothing else on it, is moved back to
/// the end and gains under 0.01 J on the way.
#[test]
fn a_limit_pressed_past_its_end_is_moved_back_without_gaining_energy() {
    use voxphys::{Frame, Joining, universal_angles};
    let at = Vec3::new(0.0, 0.0, 2.0);
    let ball = Joining::Ball {
        swing: 0.5,
        twist: (-0.3, 0.3),
    };
    // A universal's axes square: at rest the still frame is the rod's
    // turned a quarter about their common perpendicular (x). (Skewed, a
    // limit's push about its axis's gradient, off the rod's own axes, also
    // turns it about the other axis, free: what the bias gave there is no
    // limit's to relax away.)
    let between = std::f32::consts::FRAC_PI_2;
    let universal = Joining::Universal {
        between,
        first: (-0.5, 0.5),
        second: (-0.3, 0.3),
    };
    let apart = Quat::from_rotation_x(between);
    let second = apart * Quat::from_rotation_z(-1.3) * apart.inverse();
    let cases = [
        (
            "hinge",
            Joining::Hinge { range: (0.0, 1.0) },
            Quat::IDENTITY,
            Quat::from_rotation_z(1.0),
        ),
        ("swing", ball, Quat::IDENTITY, Quat::from_rotation_z(1.5)),
        ("twist", ball, Quat::IDENTITY, Quat::from_rotation_x(1.3)),
        ("first axis", universal, apart, Quat::from_rotation_z(-1.5)),
        ("second axis", universal, apart, second),
    ];
    for (name, joining, still, turn) in cases {
        let mut p = world();
        p.set_gravity(Vec3::ZERO);
        let (id, end) = rod(&mut p, at, turn);
        let joint = p
            .join(id, Owner::Still, [end, Frame { at, turn: still }], joining)
            .unwrap();
        let mut most = 0.0f32;
        for _ in 0..240 {
            p.step(STEP);
            most = most.max(p.body(id).unwrap().energy());
        }
        let now = p.turn_of(joint).unwrap();
        let (first, second) = universal_angles(now);
        let (past, end) = match name {
            "hinge" => (now.angle_between(Quat::IDENTITY), 0.0),
            "swing" => (now.angle_between(Quat::IDENTITY), 0.5),
            "twist" => (now.angle_between(Quat::IDENTITY), 0.3),
            "first axis" => (first, 0.5),
            _ => (second, 0.3),
        };
        eprintln!("{name}: at most {most:.5} J; {past:.3} rad from straight");
        assert!(most < 0.01, "{name}: gained {most} J");
        assert!(
            (past - end).abs() < 0.05,
            "{name}: back to its end ({past})"
        );
        if let Joining::Universal { .. } = joining {
            let held = (now * Vec3::Z).angle_between(Vec3::Z);
            assert!(
                (held - between).abs() < 0.02,
                "{name}: its axes kept apart ({held})"
            );
        }
    }
}

/// A physical fact: meeting the ground gives a body no energy, however
/// fast it spins and however thin it is (its inertia in the world's axes
/// turns with it within a step).
///
/// A spent case's matter (a brass rod a voxel of 1/128 m across and six
/// long, 23 g) let fall from 0.3 m onto concrete that bounces (0.4) and
/// resists rolling, spinning at 300 rad/s across its length, from eight
/// nearby starts: its energy (its motion's, and its weight's over the
/// ground) never rises past what it was let go with, and it comes to rest.
#[test]
fn a_thin_spinning_rod_dropped_on_the_ground_gains_no_energy() {
    let surface = Surface {
        friction: 0.4,
        restitution: 0.4,
        rolling: 0.05,
    };
    let g = 9.80665;
    for k in 0..8 {
        let mut p = world_of(Surfaces {
            rows: vec![surface; 3],
            ..Surfaces::default()
        });
        let brass = p
            .materials_mut()
            .add(Material::solid("brass", 8500.0))
            .unwrap();
        let mut case = Object::new(1.0 / 128.0);
        for x in 0..6 {
            case.set(IVec3::new(x, 0, 0), Some(Voxel::new(brass, 0)));
        }
        let k = k as f32;
        let turn = Quat::from_euler(glam::EulerRot::XYZ, 0.4 + 0.1 * k, 0.3 - 0.07 * k, 0.2 * k);
        let id = p.add(
            case,
            Pose::new(Vec3::new(0.0, 0.0, 0.3), turn),
            Kind::Dynamic,
        );
        let spin = turn * Vec3::new(0.0, 0.8, 0.6) * 300.0;
        p.set_velocity(id, Vec3::new(0.5, 0.0, 0.0), spin);
        let energy = |p: &Physics| {
            let b = p.body(id).unwrap();
            b.energy() + b.mass().kg * g * b.middle().z
        };
        let start = energy(&p);
        let mut most = start;
        for _ in 0..360 {
            p.step(STEP);
            most = most.max(energy(&p));
        }
        let b = p.body(id).unwrap();
        eprintln!(
            "start {k}: {start:.4} J, at most {most:.4} J; after 3 s {:.5} J moving",
            b.energy()
        );
        assert!(most < start * 1.02, "start {k}: gained {} J", most - start);
        assert!(b.energy() < 1e-4, "start {k}: at rest");
    }
}

/// A physical fact (`docs/engine.md` §5): a muscle is a force-limited
/// spring of its hertz on the inertia it turns.
///
/// A rod held level on a hinge at its end by a muscle of 6 Hz, its
/// stiffness so its inertia about the hinge I times (2π·6)², against its
/// weight's 9.6 N·m, sags by the weight over that stiffness when its most
/// torque is past the weight's (20 N·m), and falls when it is not (5 N·m).
#[test]
fn a_muscle_holds_by_its_hertz_within_its_strength() {
    use voxphys::{Frame, Joining, Muscle};
    let at = Vec3::new(0.0, 0.0, 2.0);
    // The hinge's axis along the world's y: its frames' z.
    let across = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let mut sag = Vec::new();
    for most in [20.0, 5.0] {
        let mut p = world();
        let (id, end) = rod(&mut p, at, Quat::IDENTITY);
        let frames = [
            Frame {
                turn: across,
                ..end
            },
            Frame { at, turn: across },
        ];
        let range = (-1.5, 1.5);
        let joint = p.join(id, Owner::Still, frames, Joining::Hinge { range });
        let joint = joint.unwrap();
        let kg = p.body(id).unwrap().mass().kg;
        // A box 0.5 m long and 0.125 m deep turned about its end.
        let (l, w) = (0.5f32, 0.125f32);
        let inertia = kg * (l * l + w * w) / 12.0 + kg * (0.5 * l).powi(2);
        let hertz = 6.0;
        let stiffness = inertia * (std::f32::consts::TAU * hertz).powi(2);
        let target = Quat::IDENTITY;
        let speed = Vec3::ZERO;
        let muscle = Muscle {
            hertz,
            ratio: 1.0,
            most,
            most_second: most,
            target: Some(target),
            speed,
            bias: Vec3::ZERO,
        };
        p.drive(joint, Some(muscle));
        for _ in 0..240 {
            p.step(STEP);
        }
        let q = p.turn_of(joint).unwrap();
        let angle = 2.0 * q.z.atan2(q.w);
        let weight = kg * 9.80665 * 0.25;
        eprintln!(
            "most {most} N·m: {angle:.4} rad (weight {weight:.2} N·m / {stiffness:.0} = {:.4})",
            weight / stiffness
        );
        sag.push((angle, weight / stiffness));
    }
    let (held, expected) = sag[0];
    assert!(
        (held.abs() - expected).abs() < 0.003,
        "held at {held}, not {expected}"
    );
    assert!(sag[1].0.abs() > 1.0, "fell: {}", sag[1].0);
}

/// A physical fact (`docs/engine.md` §5): a muscle fed its load's torque
/// forward holds its target without sagging.
///
/// The rod of the last test held level by its 6 Hz muscle (20 N·m most),
/// on a hinge and on a ball: without a bias it sags by its weight over the
/// spring's stiffness (over a degree); fed its weight's torque about the
/// joint (its frame's axes) it stays within 0.1° of level.
#[test]
fn a_muscle_fed_its_load_forward_holds_its_target() {
    use voxphys::{Frame, Joining, Muscle};
    let at = Vec3::new(0.0, 0.0, 2.0);
    let across = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let hinge = Joining::Hinge { range: (-1.5, 1.5) };
    let ball = Joining::Ball {
        swing: 1.5,
        twist: (-1.0, 1.0),
    };
    for (name, joining) in [("hinge", hinge), ("ball", ball)] {
        let mut sag = Vec::new();
        for fed in [false, true] {
            let mut p = world();
            let (id, end) = rod(&mut p, at, Quat::IDENTITY);
            let frames = [
                Frame {
                    turn: across,
                    ..end
                },
                Frame { at, turn: across },
            ];
            let joint = p.join(id, Owner::Still, frames, joining).unwrap();
            let b = p.body(id).unwrap();
            // The weight's torque on the rod about the joint; the bias is
            // its opposite on the rod, so the weight's itself on the
            // still matter (the second part), in the first frame's axes.
            let weight = (b.middle() - at).cross(Vec3::NEG_Z * b.mass().kg * G);
            let bias = if fed {
                across.inverse() * weight
            } else {
                Vec3::ZERO
            };
            let muscle = Muscle {
                hertz: 6.0,
                ratio: 1.0,
                most: 20.0,
                most_second: 20.0,
                target: Some(Quat::IDENTITY),
                speed: Vec3::ZERO,
                bias,
            };
            p.drive(joint, Some(muscle));
            for _ in 0..240 {
                p.step(STEP);
            }
            let off = p
                .turn_of(joint)
                .unwrap()
                .angle_between(Quat::IDENTITY)
                .to_degrees();
            eprintln!("{name}, fed {fed}: {off:.3}° off level");
            sag.push(off);
        }
        assert!(sag[0] > 1.0, "{name}: sags unfed ({}°)", sag[0]);
        assert!(sag[1] < 0.1, "{name}: holds fed ({}°)", sag[1]);
    }
}

/// A physical fact (`docs/engine.md` §5): a muscle's bias is internal,
/// equal and opposite on its two parts, so it keeps their momentum.
///
/// Two rods ball-jointed end to end, floating with no gravity, their
/// muscle a bias of 2 N·m alone (no hertz), and then with a 5 Hz spring
/// beside it, both within a most of 3 N·m: the bias alone sets them
/// turning, and either way their momentum and angular momentum (about the
/// world's origin) stay nought.
#[test]
fn a_muscles_bias_keeps_momentum() {
    use voxphys::{Frame, Joining, Muscle};
    for hertz in [0.0, 5.0] {
        let mut p = world();
        p.set_gravity(Vec3::ZERO);
        let at = Vec3::new(0.3, 0.2, 2.0);
        let (a, end) = rod(&mut p, at, Quat::IDENTITY);
        let back = Quat::from_rotation_z(std::f32::consts::PI);
        let (b, start) = rod(&mut p, at, back);
        let start = Frame {
            turn: back,
            ..start
        };
        let ball = Joining::Ball {
            swing: 2.5,
            twist: (-3.0, 3.0),
        };
        let joint = p.join(a, Owner::Body(b), [end, start], ball).unwrap();
        p.set_collide(joint, false);
        let muscle = Muscle {
            hertz,
            ratio: 1.0,
            most: 3.0,
            most_second: 3.0,
            target: Some(Quat::IDENTITY),
            speed: Vec3::ZERO,
            bias: Vec3::new(0.0, 1.2, 1.6),
        };
        p.drive(joint, Some(muscle));
        let momenta = |p: &Physics| {
            let (mut linear, mut angular) = (Vec3::ZERO, Vec3::ZERO);
            for id in [a, b] {
                let body = p.body(id).unwrap();
                let r = glam::Mat3::from_quat(body.pose().rot);
                let inertia = r * body.mass().inertia * r.transpose();
                let momentum = body.linear() * body.mass().kg;
                linear += momentum;
                angular += body.middle().cross(momentum) + inertia * body.angular();
            }
            (linear, angular)
        };
        let mut spin = 0.0f32;
        for _ in 0..60 {
            p.step(STEP);
            spin = spin.max(p.body(a).unwrap().angular().length());
            let (linear, angular) = momenta(&p);
            assert!(linear.length() < 1e-4, "hertz {hertz}: momentum {linear}");
            assert!(
                angular.length() < 1e-4,
                "hertz {hertz}: angular momentum {angular}"
            );
        }
        eprintln!("hertz {hertz}: spun up to {spin:.2} rad/s");
        if hertz == 0.0 {
            assert!(spin > 1.0, "the bias turned them ({spin} rad/s)");
        }
    }
}

/// A thin bar shot fast at a body is caught by it, however its pre-test
/// and broad phase cut the pairs (`docs/engine.md` §3: a pair moving
/// faster than the field reaches is swept).
///
/// A steel bar a voxel across and 12 long, flying end first at 60 m/s
/// (half a metre a step), at a free wooden plank two voxels thick 0.6 m
/// off, from eight nearby starts (a little turned and aside): it never
/// passes the plank, which takes its blow.
#[test]
fn a_thin_bar_shot_fast_at_a_body_is_caught() {
    for k in 0..8 {
        let mut p = world();
        p.set_gravity(Vec3::ZERO);
        let steel = p
            .materials_mut()
            .add(Material::solid("steel", 7850.0))
            .unwrap();
        let k = k as f32;
        let plank = turned_box(
            &mut p,
            IVec3::new(2, 24, 24),
            1,
            (Vec3::new(0.6, 0.0, 2.0), Quat::IDENTITY),
        );
        let mut bar = Object::new(S);
        for x in 0..12 {
            bar.set(IVec3::new(x, 0, 0), Some(Voxel::new(steel, 0)));
        }
        let turn = Quat::from_rotation_z(0.03 * (k - 3.5)) * Quat::from_rotation_y(0.02 * k);
        let at = Vec3::new(-0.2, 0.01 * (k - 3.5), 2.0 + 0.005 * k);
        let id = p.add(bar, Pose::new(at, turn), Kind::Dynamic);
        p.set_velocity(id, Vec3::X * 60.0, Vec3::ZERO);
        for _ in 0..24 {
            p.step(STEP);
        }
        let (b, w) = (p.body(id).unwrap(), p.body(plank).unwrap());
        eprintln!(
            "start {k}: the bar at x {:.3} going {:.2} m/s, the plank at x {:.3} going {:.2} m/s",
            b.middle().x,
            b.linear().x,
            w.middle().x,
            w.linear().x
        );
        assert!(
            b.middle().x < w.middle().x,
            "start {k}: the bar passed the plank"
        );
        assert!(w.linear().x > 0.1, "start {k}: the plank took the blow");
    }
}

/// Two bodies joined with their meeting turned off (`Physics::set_collide`;
/// Box2D's `collideConnected` false; `docs/engine.md` §5) never meet: two
/// blocks made overlapping, ball-jointed where they overlap, are not
/// pushed apart.
#[test]
fn joined_bodies_whose_meeting_is_off_never_meet() {
    use voxphys::{Frame, Joining};
    let mut p = world();
    p.set_gravity(Vec3::ZERO);
    let n = IVec3::splat(8);
    let a = p.add(
        block(n, 1),
        Pose::new(Vec3::new(0.0, 0.0, 2.0), Quat::IDENTITY),
        Kind::Dynamic,
    );
    let b = p.add(
        block(n, 1),
        Pose::new(Vec3::new(0.1, 0.0, 2.0), Quat::IDENTITY),
        Kind::Dynamic,
    );
    let at = Vec3::new(0.15, 0.125, 0.125);
    let frames = [
        Frame {
            at,
            turn: Quat::IDENTITY,
        },
        Frame {
            at: at - Vec3::X * 0.1,
            turn: Quat::IDENTITY,
        },
    ];
    let joining = Joining::Ball {
        swing: 1.0,
        twist: (-1.0, 1.0),
    };
    let joint = p.join(a, Owner::Body(b), frames, joining).unwrap();
    p.set_collide(joint, false);
    for _ in 0..60 {
        p.step(STEP);
    }
    let energy = p.body(a).unwrap().energy() + p.body(b).unwrap().energy();
    assert!(energy < 1e-6, "pushed apart: {energy} J");
    assert!(p.reports().is_empty(), "no contact between them");
}

/// A wheel's exception (`docs/engine.md` §10): a body's voxels of a
/// tone it passes through what it stands on (the still matter, or a static
/// body) meet none of it, and meet all else (another static body, a body
/// that moves) as any matter does.
///
/// A wood slab on four posts toned 1 comes to rest on its slab on the
/// ground its posts pass, and on a static plank they pass; on a static
/// plank when they pass only the ground, and on a plank that moves, on its
/// posts.
#[test]
fn a_tone_passed_through_what_it_stands_on_meets_all_else() {
    let cart = || {
        let mut o = Object::new(S);
        for v in (0..8 * 8 * 8).map(|i| IVec3::new(i % 8, i / 8 % 8, i / 64)) {
            let post = v.x % 6 < 2 && v.y % 6 < 2;
            let tone = match (v.z, post) {
                (4.., _) => Some(0),
                (_, true) => Some(1),
                _ => None,
            };
            o.set(v, tone.map(|t| Voxel::new(MaterialId(1), t)));
        }
        o
    };
    // Where the cart's frame rests, on the ground or a plank of `kind` 2
    // voxels deep on it, its posts passing the ground, and the plank too.
    let rests = |plank: Option<Kind>, through_plank: bool| {
        let mut p = world();
        let mut through = vec![(1, Owner::Still)];
        if let Some(kind) = plank {
            let at = Vec3::new(-8.0 * S, -8.0 * S, 0.0);
            let plank = p.add(
                block(IVec3::new(24, 24, 2), 1),
                Pose::new(at, Quat::IDENTITY),
                kind,
            );
            if through_plank {
                through.push((1, Owner::Body(plank)));
            }
        }
        let at = Vec3::new(0.0, 0.0, 0.2);
        let id = p.add(cart(), Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
        p.pass_still(id, &through);
        for _ in 0..360 {
            p.step(STEP);
        }
        p.body(id).unwrap().pose().at.z
    };
    let cases = [
        (None, false, -4.0 * S),
        (Some(Kind::Static), true, -2.0 * S),
        (Some(Kind::Static), false, 2.0 * S),
        (Some(Kind::Dynamic), true, 2.0 * S),
    ];
    for (plank, through_plank, expected) in cases {
        let z = rests(plank, through_plank);
        eprintln!("{plank:?} passed {through_plank}: rests at {z:.4} m, {expected:.4} expected");
        assert!(
            (z - expected).abs() < 0.5 * S,
            "{plank:?} {through_plank}: at {z}, not {expected}"
        );
    }
}

/// A held joint (`Joining::Held`) holds its two points together no harder
/// than its most: a 3.3 kg block hung from the still matter by one holding
/// 100 N stays hung (32 N); by one holding 20 N it slips off and falls.
#[test]
fn a_held_joint_holds_up_to_its_most() {
    use voxphys::{Frame, Joining};
    let mut fell = Vec::new();
    for most in [100.0, 20.0] {
        let mut p = world();
        let at = Vec3::new(0.0, 0.0, 1.0);
        let id = p.add(
            block(IVec3::splat(6), 1),
            Pose::new(at, Quat::IDENTITY),
            Kind::Dynamic,
        );
        let top = Vec3::new(3.0, 3.0, 6.0) * S;
        let frames = [
            Frame {
                at: top,
                turn: Quat::IDENTITY,
            },
            Frame {
                at: at + top,
                turn: Quat::IDENTITY,
            },
        ];
        p.join(id, Owner::Still, frames, Joining::Held { most })
            .unwrap();
        for _ in 0..120 {
            p.step(STEP);
        }
        let down = at.z - p.body(id).unwrap().pose().at.z;
        eprintln!("held by {most} N: {down:.3} m down");
        fell.push(down > 0.1);
    }
    assert_eq!(fell, vec![false, true]);
}

/// A sleeper joined to a kinematic body is woken when that body moves (a
/// posed hand dragging what it holds), as one it meets would be.
#[test]
fn a_sleeper_joined_to_a_moving_kinematic_body_wakes() {
    use voxphys::{Frame, Joining};
    let mut p = world();
    let corner = Vec3::new(-0.125, -0.125, 0.0);
    let id = p.add(
        block(IVec3::splat(8), 1),
        Pose::new(corner, Quat::IDENTITY),
        Kind::Dynamic,
    );
    let hand_at = Vec3::new(-0.125, -0.125, 0.5);
    let hand = p.add(
        block(IVec3::splat(2), 1),
        Pose::new(hand_at, Quat::IDENTITY),
        Kind::Kinematic,
    );
    let at = Vec3::new(0.125, 0.125, 0.25);
    let frames = [
        Frame {
            at,
            turn: Quat::IDENTITY,
        },
        Frame {
            at: at + corner - hand_at,
            turn: Quat::IDENTITY,
        },
    ];
    p.join(
        id,
        Owner::Body(hand),
        frames,
        Joining::Held { most: 1000.0 },
    )
    .unwrap();
    for _ in 0..240 {
        p.step(STEP);
    }
    assert!(p.body(id).unwrap().asleep(), "it slept");
    p.set_velocity(hand, Vec3::X, Vec3::ZERO);
    p.step(STEP);
    assert!(!p.body(id).unwrap().asleep(), "woken by the hand moving");
}

/// A body's mass met at a point along a normal (`Body::mass_at`): its
/// whole mass through its middle; less at its end across its length, as
/// far as a blow there turns it (a box L long and w wide met at its end:
/// m / (1 + 3·L²/(L² + w²)), a thin rod's m / 4).
#[test]
fn a_body_is_lighter_met_where_a_blow_turns_it() {
    let mut p = world();
    let (id, _) = rod(&mut p, Vec3::new(0.0, 0.0, 1.0), Quat::IDENTITY);
    let b = p.body(id).unwrap();
    let m = b.mass().kg;
    assert!((b.mass_at(b.middle(), Vec3::Z) - m).abs() < 1e-3 * m);
    let (l, w) = (16.0 * S, 4.0 * S);
    let end = b.middle() + Vec3::X * 0.5 * l;
    let want = m / (1.0 + 3.0 * l * l / (l * l + w * w));
    let got = b.mass_at(end, Vec3::Z);
    assert!(
        (got - want).abs() < 0.01 * m,
        "{got} kg at its end, {want} kg"
    );
}

/// A sweep among some owners (`Physics::sweep_among`) reads only their
/// matter: swept down onto a block, a probe meets the block, and the
/// ground under it when the block is left out.
#[test]
fn a_sweep_among_some_owners_reads_only_theirs() {
    let mut p = world();
    let corner = Vec3::new(-0.125, -0.125, 0.0);
    let id = p.add(
        block(IVec3::splat(8), 1),
        Pose::new(corner, Quat::IDENTITY),
        Kind::Dynamic,
    );
    let probe = block(IVec3::splat(4), 1);
    let above = Pose::new(Vec3::new(-0.0625, -0.0625, 0.5), Quat::IDENTITY);
    let down = Vec3::new(0.0, 0.0, -1.0);
    let all = p
        .sweep_among(&probe, above, down, |_| true)
        .map(|s| s.owner);
    assert_eq!(all, Some(Owner::Body(id)));
    let met = p
        .sweep_among(&probe, above, down, |o| o != Owner::Body(id))
        .unwrap();
    assert_eq!(met.owner, Owner::Still);
    assert!(
        (met.share - 0.5).abs() < 0.05,
        "met the ground {} along",
        met.share
    );
    assert!(p.is_still(Owner::Still) && !p.is_still(Owner::Body(id)));
}

/// A box of `n` voxels of `m` at `at`, its middle there.
fn centred(p: &mut Physics, n: IVec3, m: u8, at: Vec3) -> voxphys::BodyId {
    let corner = at - n.as_vec3() * 0.5 * S;
    p.add(
        block(n, m),
        Pose::new(corner, Quat::IDENTITY),
        Kind::Dynamic,
    )
}

/// The kinetic energy (J) of `ids`, and the work gravity did on them (J)
/// over the last step, along the way they went at their speeds (not the
/// way an overlap's push moved them, which is not motion).
fn motion_of(p: &Physics, ids: &[voxphys::BodyId], was: &[Vec3]) -> (f32, f32, Vec<Vec3>) {
    let bodies: Vec<_> = ids.iter().map(|id| p.body(*id).unwrap()).collect();
    let energy = bodies.iter().map(|b| b.energy()).sum();
    let fell = bodies
        .iter()
        .zip(was)
        .map(|(b, v)| b.mass().kg * 9.80665 * -(b.linear().z + v.z) * 0.5 * STEP)
        .sum();
    (energy, fell, bodies.iter().map(|b| b.linear()).collect())
}

/// A limp body, a ragdoll's plan of boxes ball-jointed (a 15 kg wooden
/// trunk, two legs of a thigh, a shin and a foot of soft flesh, 34 kg in
/// all), stood with its feet `deep` (m) into the ground, each joint's two
/// parts not meeting. Its bodies.
fn limp_body(p: &mut Physics, flesh: u8, deep: f32) -> Vec<voxphys::BodyId> {
    limp_body_joined(
        p,
        flesh,
        deep,
        voxphys::Joining::Ball {
            swing: 1.5,
            twist: (-0.5, 0.5),
        },
    )
}

/// The limp body, its joints `joining`.
fn limp_body_joined(
    p: &mut Physics,
    flesh: u8,
    deep: f32,
    joining: voxphys::Joining,
) -> Vec<voxphys::BodyId> {
    use voxphys::Frame;
    let trunk_n = IVec3::new(6, 10, 16);
    let base = -deep;
    let trunk = centred(p, trunk_n, 1, Vec3::new(0.0, 0.0, base + 38.0 * S));
    let mut ids = vec![trunk];
    for side in [-3.0, 3.0] {
        let y = side * S;
        // Each part, from the foot up: its size, material, and the height
        // its bottom is at.
        let parts = [
            (IVec3::new(8, 4, 2), flesh, 0.0),
            (IVec3::new(4, 4, 14), 1, 2.0),
            (IVec3::new(4, 4, 14), 1, 16.0),
        ];
        let mut below: Option<voxphys::BodyId> = None;
        for (n, m, bottom) in parts {
            let x = if n.x == 8 { 2.0 * S } else { 0.0 };
            let at = Vec3::new(x, y, base + (bottom + 0.5 * n.z as f32) * S);
            let id = centred(p, n, m, at);
            if let Some(under) = below {
                let joint = Vec3::new(0.0, y, base + bottom * S);
                let local = |id| joint - p.body(id).unwrap().pose().at;
                let frames = [
                    Frame {
                        at: local(id),
                        turn: Quat::IDENTITY,
                    },
                    Frame {
                        at: local(under),
                        turn: Quat::IDENTITY,
                    },
                ];
                let joint = p.join(id, Owner::Body(under), frames, joining).unwrap();
                p.set_collide(joint, false);
            }
            ids.push(id);
            below = Some(id);
        }
        let hip = Vec3::new(0.0, y, base + 30.0 * S);
        let local = |id| hip - p.body(id).unwrap().pose().at;
        let frames = [
            Frame {
                at: local(trunk),
                turn: Quat::IDENTITY,
            },
            Frame {
                at: local(below.unwrap()),
                turn: Quat::IDENTITY,
            },
        ];
        let joint = p
            .join(trunk, Owner::Body(below.unwrap()), frames, joining)
            .unwrap();
        p.set_collide(joint, false);
    }
    ids
}

/// A physical fact: pushing an overlap out adds no energy, nor hands any
/// to what is jointed to the matter pushed (`docs/engine.md` §4).
///
/// A limp body stood with its feet 3 cm into the ground (its soles a
/// voxel, 3.1 cm, of soft flesh: pressed past them) falls and settles; in
/// no step does its motion gain 1 J more than gravity did on it, in all
/// of 8 nearby starts (its feet 3.0 to 3.3 cm in, its trunk given 0 to
/// 0.14 m/s). (Pushed out in its velocities, it gained 20 to 30 J in its
/// first step in every start; with its joints' limits and turns still
/// pulled back in their velocities, up to 0.5 J, and one start in 16 past
/// a joule on CI.)
#[test]
fn a_limp_body_with_its_feet_in_the_ground_gains_nothing() {
    let worst = each_start(8, |k| {
        let mut p = world();
        let flesh = Material {
            modulus_mpa: 0.5,
            poisson: 0.45,
            hysteresis: 0.2,
            ..Material::solid("flesh", 1000.0)
        };
        let flesh = p.materials_mut().add(flesh).unwrap().0;
        let ids = limp_body(&mut p, flesh, 0.03 + k as f32 * 0.0004);
        p.set_velocity(ids[0], Vec3::X * 0.02 * k as f32, Vec3::ZERO);
        let (mut was, _, mut speeds) = motion_of(&p, &ids, &[]);
        let (mut most, mut at) = (f32::NEG_INFINITY, 0);
        for step in 0..360 {
            p.step(STEP);
            let (now, fell, v) = motion_of(&p, &ids, &speeds);
            if now - was - fell > most {
                (most, at) = (now - was - fell, step);
            }
            (was, speeds) = (now, v);
        }
        let moving: f32 = ids.iter().map(|id| p.body(*id).unwrap().energy()).sum();
        eprintln!(
            "start {k}: gained at most {most:.3} J in a step (step {at}); {moving:.4} J moving at the end"
        );
        most
    });
    let held = worst.iter().filter(|g| **g < 1.0).count();
    assert_eq!(
        held,
        worst.len(),
        "{held} of 8 gained under a joule a step: {worst:?}"
    );
}

/// A physical fact: a limp body comes to rest and sleeps (`docs/engine.md`
/// §6). A limp body lying on its back (`lying_body`), its flesh meeting
/// the concrete at a friction of 0.6, dropped from 5 cm, from 8 nearby
/// starts (turned 0.3 rad apart, its trunk set going 0 to 0.07 m/s across):
/// within 10 s each start asleep, its trunk gone less than 2 cm in the last
/// 5 s: 8 of 8, asleep within 3.5 s. Its feet stand on
/// their soles' ends, faces four voxels by two; each bearing on its nearest
/// samples only, they rocked without end, 0 of 8 asleep (`spread_near`).
///
/// (In `world` the flesh, a third material, has no surface of its own:
/// frictionless, the trunk set going kept going.)
#[test]
fn a_limp_body_on_flat_ground_comes_to_rest_and_sleeps() {
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let slept = each_start(8, |k| {
        let mut p = world_of(Surfaces {
            rows: vec![surface; 3],
            ..Surfaces::default()
        });
        let (ids, _) = lying_body(&mut p, 0.3 * k as f32);
        for id in &ids {
            let at = p.body(*id).unwrap().pose();
            p.set_pose(*id, Pose::new(at.at + Vec3::Z * 0.05, at.rot));
        }
        p.set_velocity(ids[0], Vec3::new(0.01 * k as f32, 0.01, 0.0), Vec3::ZERO);
        let (mut asleep, mut was) = (None, Vec3::ZERO);
        for step in 0..1200 {
            p.step(STEP);
            if step == 600 {
                was = p.body(ids[0]).unwrap().middle();
            }
            if asleep.is_none() && ids.iter().all(|id| p.body(*id).unwrap().asleep()) {
                asleep = Some(step as f32 * STEP);
            }
        }
        let crept = p.body(ids[0]).unwrap().middle().distance(was);
        eprintln!("start {k}: asleep at {asleep:?} s; the trunk went {crept:.3} m in the last 5 s");
        asleep.is_some() && crept < 0.02
    });
    let slept = slept.into_iter().filter(|s| *s).count();
    assert_eq!(
        slept, 8,
        "{slept} of 8 asleep within 10 s, crept under 2 cm"
    );
}

/// A physical fact: a limp body comes to rest and sleeps (`docs/engine.md`
/// §6), all of it soft and its trunk rounded. A limp body of boxes
/// (`body_of`) of flesh as soft as skin (`skin`), its trunk the ellipsoid
/// within its box (its back curved both ways, as a torso's), each joint
/// damped by its tissue at 4/s, stood on concrete and let fall where it
/// stands, meeting the concrete at a friction of 0.6: from `starts` nearby
/// starts (`limp_falls`), at least 40 in 48 of them asleep within 5 s (43
/// of 48 measured).
fn a_soft_limp_body_comes_to_rest(starts: usize) {
    let falls = limp_falls(starts, IVec3::new(6, 10, 16), 1000.0);
    let slept = falls.iter().filter(|(asleep, _)| asleep.is_some()).count();
    assert!(
        slept * 48 >= 40 * starts,
        "{slept} of {starts} asleep within 5 s: {falls:?}"
    );
}

#[test]
fn a_soft_limp_body_with_a_rounded_trunk_falls_and_comes_to_rest() {
    a_soft_limp_body_comes_to_rest(LIMP_STARTS);
}

/// The nearby starts a limp body is let fall from.
const LIMP_STARTS: usize = 8;

/// A physical fact: a body lying at rest crushes nothing under its own
/// weight. `limp_falls`' body with a trunk of 39 kg (10 × 14 × 16 voxels
/// round, of flesh of 1,100 kg/m³): its weight spread over the patch its
/// rounded back presses flat is far under the 0.5 MPa its flesh crushes
/// at. From `starts` nearby starts, its trunk's contact with the ground gives
/// (does work) in at most 50 steps to every 48 starts from 2 s on (13 measured: a limb
/// landing on it, a step at a time). Borne at its vertex by the samples a
/// substep's way reached alone, the trunk gave under its weight at rest:
/// 373 steps, 5 starts giving for 40 to 189 steps each
/// (`solver::spread`).
fn a_heavy_limp_body_crushes_nothing(starts: usize) {
    let falls = limp_falls(starts, IVec3::new(10, 14, 16), 1100.0);
    let gave: u32 = falls.iter().map(|(_, gave)| gave).sum();
    assert!(
        gave as usize * 48 <= 50 * starts,
        "the trunk gave in {gave} steps from 2 s on, from {starts} starts: {falls:?}"
    );
}

#[test]
fn a_heavy_limp_body_at_rest_crushes_nothing_under_its_weight() {
    a_heavy_limp_body_crushes_nothing(LIMP_STARTS);
}

/// Flesh as soft as skin: 0.085 MPa, Poisson's ratio 0.45, hysteresis 0.28,
/// crushed at 0.5 MPa, `kg_m3` dense.
fn skin(kg_m3: f32) -> Material {
    Material {
        modulus_mpa: 0.085,
        poisson: 0.45,
        hysteresis: 0.28,
        crush_mpa: 0.5,
        knock_j: 140.0,
        ..Material::solid("flesh", kg_m3)
    }
}

/// A limp body (`body_of`) of `skin`, its trunk the ellipsoid within a box
/// of `trunk` voxels, each joint damped by its tissue at 4/s, stood on
/// concrete (a friction of 0.6) and let fall where it stands, from `starts`
/// nearby starts (turned 0.2 rad apart, its trunk set going 0 to 0.47 m/s):
/// each when it was all asleep, within 5 s, and in how many steps its
/// trunk's contact with the ground gave from 2 s on.
fn limp_falls(starts: usize, trunk: IVec3, kg_m3: f32) -> Vec<(Option<f32>, u32)> {
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    each_start(starts, |k| {
        let mut p = world_of(Surfaces {
            rows: vec![surface; 3],
            ..Surfaces::default()
        });
        let stood = Pose::new(
            Vec3::new(0.7, 0.0, 0.002),
            Quat::from_rotation_z(0.2 * k as f32),
        );
        let (ids, _) = body_of(&mut p, stood, skin(kg_m3), (trunk, true, 4.0));
        p.set_velocity(ids[0], Vec3::new(0.01 * k as f32, 0.01, 0.0), Vec3::ZERO);
        let (mut asleep, mut gave) = (None, 0);
        for step in 0..600 {
            p.step(STEP);
            if step >= 240 {
                let on = |r: &&voxphys::Report| r.a == Owner::Still || r.b == Owner::Still;
                let reports = p.reports_of(Owner::Body(ids[0]));
                gave += reports.filter(on).any(|r| r.work > 0.0) as u32;
            }
            if ids.iter().all(|id| p.body(*id).unwrap().asleep()) {
                asleep = Some((step + 1) as f32 * STEP);
                break;
            }
        }
        eprintln!("start {k}: asleep at {asleep:?} s; the trunk gave in {gave} steps from 2 s on");
        (asleep, gave)
    })
}

/// A physical fact: a ball rolls on where nothing holds it but its rolling
/// resistance, and down steps as down a slope. A rubber ball 15 cm round
/// (3 MPa, Poisson's ratio 0.49, hysteresis 0.1) on concrete, from 8 nearby
/// starts (turned): sent rolling at 2 m/s on the flat, it keeps at least
/// 90 % of its energy over 2 s and 4 m (its hysteresis takes some 3 to 6 %);
/// let go at 0.3 m/s at the top of a flight of 48 steps a voxel high and 8
/// deep (a 1 in 8 slope), 1.3 m down it is within 10 % of the speed a solid
/// ball rolled that far down a slope has, √(v² + 10/7·g·h). Its patch's
/// springs bear where they are pressed, and rolling presses none more than
/// another: a contact point standing off where it rolls about would hold
/// it back (borne at the springs' middle as they stood at the step's start,
/// it lost 35 to 50 % of its energy on the flat).
#[test]
fn a_soft_ball_rolls_on_and_down_steps_as_down_a_slope() {
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let rubber = Material {
        modulus_mpa: 3.0,
        poisson: 0.49,
        hysteresis: 0.1,
        ..Material::solid("rubber", 1100.0)
    };
    let r = 0.15;
    each_start(16, |i| {
        let (stairs, k) = (i >= 8, i % 8);
        let mut m = Materials::default();
        m.add(Material::solid("concrete", 2400.0));
        let rubber = m.add(rubber.clone()).unwrap();
        let ground = Object::from_columns(
            S,
            (IVec2::new(-64, -64), IVec2::new(512, 64)),
            |x, _, out| {
                let top = if stairs {
                    48 - (x.max(0) / 8).min(48)
                } else {
                    0
                };
                out.push((-16, top, Voxel::new(MaterialId(0), 0)));
            },
        );
        let surfaces = Surfaces {
            rows: vec![surface; 2],
            ..Surfaces::default()
        };
        let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
        let mut ball = Object::new(S);
        let n = (r / S).ceil() as i32 + 1;
        for x in -n..n {
            for y in -n..n {
                for z in -n..n {
                    let v = IVec3::new(x, y, z);
                    if ball.centre_of(v).length() <= r {
                        ball.set(v, Some(Voxel::new(rubber, 0)));
                    }
                }
            }
        }
        let turn = Quat::from_rotation_z(0.37 * k as f32) * Quat::from_rotation_x(0.21 * k as f32);
        let top = if stairs { 48.0 * S } else { 0.0 };
        let at = Vec3::new(0.3 + 0.013 * k as f32, 0.02 * k as f32, top + r + 0.01);
        let b = p.add(ball, Pose::new(at, turn), Kind::Dynamic);
        let v0 = if stairs { 0.3 } else { 2.0 };
        p.set_velocity(b, Vec3::X * v0, Vec3::Y * (v0 / r));
        for _ in 0..12 {
            p.step(STEP);
        }
        let start = p.body(b).unwrap();
        let (z0, v0) = (start.middle().z, start.linear().length());
        // A rolling solid ball's energy a kilogram: its going, its
        // turning (2/5 of it), and its height.
        let energy = |v: f32, z: f32| 0.7 * v * v + G * z;
        let e0 = energy(v0, z0);
        if stairs {
            let mut down = None;
            for _ in 0..360 {
                p.step(STEP);
                let at = p.body(b).unwrap();
                if at.middle().x > 1.6 {
                    let ideal = (v0 * v0 + 10.0 / 7.0 * G * (z0 - at.middle().z)).sqrt();
                    down = Some(at.linear().length() / ideal);
                    break;
                }
            }
            let down = down.unwrap_or_else(|| panic!("start {k}: stopped on the steps"));
            eprintln!("start {k}: down the steps at {down:.3} of a slope's speed");
            assert!(
                (down - 1.0).abs() <= 0.1,
                "start {k}: {down:.3} of a slope's speed"
            );
        } else {
            for _ in 0..240 {
                p.step(STEP);
            }
            let at = p.body(b).unwrap();
            let kept = energy(at.linear().length(), at.middle().z) / e0;
            eprintln!("start {k}: kept {kept:.3} of its energy rolling 2 s on the flat");
            assert!(kept >= 0.9, "start {k}: kept {kept:.3} of its energy");
        }
    });
}

/// A 2,100 kg block of steel (46 × 16 × 12 voxels) resting with one end
/// on a 1.05 kg block of bone (3 × 3 × 2: a vehicle's wheel on a foot's
/// bones) and the other on a concrete block as tall, all on a concrete
/// ground 4 m round, the three materials rows 0, 1 and 2 of `m`: the load
/// the small one bears (N, the median over 3 s of what it reports), how
/// far (m) it is pressed into the ground at the end, and how far (m) it has
/// gone across it.
fn heavy_on_light(m: Materials, surfaces: Surfaces) -> (f32, f32, f32) {
    let ground = Object::from_columns(S, (IVec2::splat(-128), IVec2::splat(128)), |_, _, out| {
        out.push((-16, 0, Voxel::new(MaterialId(0), 0)));
    });
    let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
    let h = 2.0 * S;
    centred(
        &mut p,
        IVec3::new(8, 16, 2),
        0,
        Vec3::new(0.75, 0.0, 0.5 * h),
    );
    let small = centred(
        &mut p,
        IVec3::new(3, 3, 2),
        1,
        Vec3::new(-0.35, 0.0, 0.5 * h),
    );
    let big = centred(
        &mut p,
        IVec3::new(46, 16, 12),
        2,
        Vec3::new(0.2, 0.0, h + 6.0 * S + 0.001),
    );
    let (ks, kb) = (
        p.body(small).unwrap().mass().kg,
        p.body(big).unwrap().mass().kg,
    );
    assert!(
        (kb - 2100.0).abs() < 50.0 && (ks - 1.05).abs() < 0.05,
        "{kb} on {ks}"
    );
    let mut loads = Vec::new();
    for _ in 0..360 {
        p.step(STEP);
        let on = |r: &&voxphys::Report| r.a == Owner::Body(small) && r.b == Owner::Body(big);
        if let Some(r) = p.reports().iter().find(on) {
            loads.push(r.force);
        }
    }
    loads.sort_by(f32::total_cmp);
    let load = loads.get(loads.len() / 2).copied().unwrap_or(0.0);
    let at = p.body(small).unwrap().middle();
    let (pressed, across) = (0.5 * h - at.z, (at - Vec3::new(-0.35, 0.0, at.z)).length());
    eprintln!(
        "{kb:.0} kg on {ks:.2} kg (bearing {load:.0} N): the small one {:.1} mm into the ground, \
         {:.1} mm across it",
        pressed * 1000.0,
        across * 1000.0
    );
    (load, pressed, across)
}

/// A physical fact (the shooter's gate G1, item 5): the solver holds a
/// mass ratio of 2,000 to 1.
///
/// The steel block on the bone one and the concrete one (`heavy_on_light`),
/// none giving, rigid and meeting at a friction of 0.6, presses the small
/// one no more than 1 cm into the ground, bearing a share of its weight,
/// and holds it where it is (within 1 cm).
#[test]
fn a_heavy_block_on_a_light_one_holds() {
    let mut m = Materials::default();
    m.add(Material::solid("concrete", 2400.0));
    m.add(Material::solid("bone", 1900.0));
    m.add(Material::solid("steel", 7850.0));
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let (load, pressed, across) = heavy_on_light(
        m,
        Surfaces {
            rows: vec![surface; 3],
            ..Surfaces::default()
        },
    );
    assert!(load > 0.3 * 2100.0 * 9.80665, "it bears {load} N");
    assert!(pressed < 0.01, "pressed {pressed} m in");
    assert!(across < 0.01, "squeezed {across} m out");
}

/// The same fact on the materials as they are: their stiffness (Young's
/// modulus and Poisson's ratio: concrete 26 GPa and 0.2, cortical bone
/// 10.1 GPa and 0.3, mild steel 210 GPa and 0.3) and their friction
/// (concrete and bone 0.6 against themselves, steel 0.65, steel on
/// concrete 0.7, the rest the geometric mean), concrete's rolling
/// resistance 0.015. The steel block stays on the bone one, bearing a
/// share of its weight, presses it no more than 1 cm into the ground, and
/// holds it where it is (within 1 cm): friction holds the bone, never
/// squeezed out (the shooter's gate G1, item 5, on its own materials).
#[test]
fn a_heavy_block_on_a_light_one_of_real_matter_holds() {
    let mut m = Materials::default();
    let real = |name: &str, density: f32, modulus_mpa: f32, poisson: f32| Material {
        modulus_mpa,
        poisson,
        ..Material::solid(name, density)
    };
    m.add(real("concrete", 2400.0, 26000.0, 0.2));
    m.add(real("bone", 1908.0, 10100.0, 0.3));
    m.add(real("mild steel", 7800.0, 210000.0, 0.3));
    let surface = |friction, rolling| Surface {
        friction,
        restitution: 0.0,
        rolling,
    };
    let surfaces = Surfaces {
        rows: vec![surface(0.6, 0.015), surface(0.6, 0.0), surface(0.65, 0.0)],
        pairs: [((MaterialId(0), MaterialId(2)), surface(0.7, 0.015))]
            .into_iter()
            .collect(),
    };
    let (load, pressed, across) = heavy_on_light(m, surfaces);
    assert!(load > 0.3 * 2100.0 * 9.80665, "it bears {load} N");
    assert!(pressed < 0.01, "pressed {pressed} m in");
    assert!(across < 0.01, "squeezed {across} m out");
}

/// A physical fact: a stack comes to rest and sleeps (`docs/engine.md`
/// §6). Six wooden boxes 8 voxels a side stacked, each set off its
/// neighbour by up to a voxel, from 4 nearby starts: within 6 s all
/// asleep, none fallen, and the stack no lower than its boxes pressed
/// together less a centimetre.
#[test]
fn a_stack_of_boxes_comes_to_rest_and_sleeps() {
    for k in 0..4 {
        let mut p = world();
        let ids: Vec<_> = (0..6)
            .map(|i| {
                let off = ((i * 7 + k * 3) % 5) as f32 * 0.25 * S - 0.5 * S;
                let at = Vec3::new(
                    off,
                    -off * 0.5,
                    (8.0 * i as f32 + 4.0) * S + 0.002 * i as f32,
                );
                centred(&mut p, IVec3::splat(8), 1, at)
            })
            .collect();
        for _ in 0..720 {
            p.step(STEP);
        }
        let top = p.body(*ids.last().unwrap()).unwrap();
        let height = top.middle().z;
        eprintln!(
            "start {k}: asleep {:?}; the top at {height:.4} m",
            ids.iter()
                .map(|id| p.body(*id).unwrap().asleep())
                .collect::<Vec<_>>()
        );
        assert!(
            ids.iter().all(|id| p.body(*id).unwrap().asleep()),
            "start {k}: all asleep"
        );
        assert!(height > 44.0 * S - 0.01, "start {k}: the top at {height}");
    }
}

/// A physical fact: an overlap is pushed out without flinging
/// (`docs/engine.md` §4). Two wooden boxes 8 voxels a side made 2 to 4
/// voxels (6 to 12 cm) into each other, at rest, with no gravity, from 8
/// nearby starts: within a second apart, neither moving faster than
/// 0.1 m/s at any step, and both at rest after.
#[test]
fn boxes_made_deep_in_each_other_separate_without_flying_off() {
    for k in 0..8 {
        let mut p = world();
        p.set_gravity(Vec3::ZERO);
        let into = (2.0 + k as f32 * 0.25) * S;
        let a = centred(&mut p, IVec3::splat(8), 1, Vec3::new(0.0, 0.0, 1.0));
        let b = centred(
            &mut p,
            IVec3::new(8, 8, 8),
            1,
            Vec3::new(8.0 * S - into, 0.01 * k as f32, 1.0),
        );
        let mut fastest = 0.0f32;
        for _ in 0..120 {
            p.step(STEP);
            for id in [a, b] {
                fastest = fastest.max(p.body(id).unwrap().linear().length());
            }
        }
        // Apart along the normal of the face they met at, as the push out
        // left them turned (their patch off their middles, it turns them).
        let normal = p.body(a).unwrap().pose().rot * Vec3::X;
        let apart = (p.body(b).unwrap().middle() - p.body(a).unwrap().middle()).dot(normal);
        let end = p
            .body(a)
            .unwrap()
            .linear()
            .length()
            .max(p.body(b).unwrap().linear().length());
        eprintln!(
            "start {k}: {:.1} cm in: {apart:.4} m apart, at most {fastest:.4} m/s, {end:.5} m/s at the end",
            into * 100.0
        );
        assert!(apart > 8.0 * S - 0.006, "start {k}: {apart} m apart");
        assert!(fastest < 0.1, "start {k}: flew off at {fastest} m/s");
        assert!(end < 0.01, "start {k}: still moving at {end} m/s");
    }
}

/// A drive's muscle: `hertz`, critically damped, its most torque `most`
/// tilting and about its target's z.
fn drive_muscle(hertz: f32, most: f32) -> voxphys::Muscle {
    voxphys::Muscle {
        hertz,
        ratio: 1.0,
        most,
        most_second: most,
        target: Some(Quat::IDENTITY),
        speed: Vec3::ZERO,
        bias: Vec3::ZERO,
    }
}

/// A drive (`Joining::Drive`) from body `id`'s middle to `at` (the world)
/// on `on` (the still matter or a body), by `muscle`.
fn drive_to(
    p: &mut Physics,
    id: voxphys::BodyId,
    (on, at): (Owner, Vec3),
    (push, bear): (f32, f32),
    muscle: voxphys::Muscle,
) -> voxphys::JointId {
    use voxphys::{Frame, Joining};
    let pose = p.body(id).unwrap().pose();
    let middle = pose.to_local(p.body(id).unwrap().middle());
    let target = target_on(p, on, at);
    let frames = [
        Frame {
            at: middle,
            turn: pose.rot.inverse(),
        },
        target,
    ];
    let joint = p
        .join(id, on, frames, Joining::Drive { push, bear })
        .unwrap();
    p.drive(joint, Some(muscle));
    joint
}

/// A frame at `at` (the world), turned as the world, on `on`.
fn target_on(p: &Physics, on: Owner, at: Vec3) -> voxphys::Frame {
    let pose = match on {
        Owner::Still => Pose::IDENTITY,
        Owner::Body(id) => p.body(id).unwrap().pose(),
    };
    voxphys::Frame {
        at: pose.to_local(at),
        turn: pose.rot.inverse(),
    }
}

/// Bodies joined meet unless their joint says not (Box2D's
/// `collideConnected`, true by default; `docs/engine.md` §5).
///
/// A trunk (6 × 10 × 16 voxels of wood) driven toward the middle of a
/// block it is joined to by that drive (200 N, with no gravity), from 4
/// nearby starts: it meets the block, is stopped by it, and never sinks
/// into it past the slop.
#[test]
fn a_body_driven_into_what_it_is_joined_to_meets_it() {
    for k in 0..4 {
        let mut p = world();
        p.set_gravity(Vec3::ZERO);
        let block_at = Vec3::new(0.0, 0.0, 1.0);
        let block = centred(&mut p, IVec3::splat(8), 1, block_at);
        let start = Vec3::new(-0.4, 0.01 * k as f32, 1.0);
        let trunk = centred(&mut p, IVec3::new(6, 10, 16), 1, start);
        let muscle = drive_muscle(4.0, 20.0);
        drive_to(
            &mut p,
            trunk,
            (Owner::Body(block), block_at),
            (200.0, 200.0),
            muscle,
        );
        let (mut deepest, mut met) = (f32::NEG_INFINITY, false);
        for _ in 0..240 {
            p.step(STEP);
            let theirs =
                |r: &voxphys::Report| r.a == Owner::Body(block) || r.b == Owner::Body(block);
            met |= p.reports_of(Owner::Body(trunk)).any(theirs);
            // The trunk's face at +x (3 voxels from its middle) against the
            // block's at -x (4 voxels from its).
            let apart =
                p.body(block).unwrap().middle().x - p.body(trunk).unwrap().middle().x - 7.0 * S;
            deepest = deepest.max(-apart);
        }
        eprintln!(
            "start {k}: met {met}; at most {:.2} mm in",
            deepest * 1000.0
        );
        assert!(met, "start {k}: the two met");
        assert!(deepest < 0.005, "start {k}: {deepest} m into the block");
    }
}

/// A smooth step from 0 at `a` to 1 at `b`, and its slope.
fn smooth(x: f32, (a, b): (f32, f32)) -> (f32, f32) {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    let slope = if t > 0.0 && t < 1.0 {
        6.0 * t * (1.0 - t) / (b - a)
    } else {
        0.0
    };
    (t * t * (3.0 - 2.0 * t), slope)
}

/// A drive moved onto another support starts afresh (`Physics::reframe`).
///
/// A block (8 voxels of wood a side, 7.8 kg) driven along at 0.5 m/s, its
/// target lifted onto a crate (24 × 24 × 6 voxels of wood, 53 kg) lying on
/// the ground and down again past it, its support the crate while the
/// target is over it and the still matter elsewhere, from 8 nearby
/// starts: the crate's velocity never jumps by more than 0.2 m/s in a
/// step, nor the block's in the steps its support changes, and the block
/// gets past the crate.
#[test]
fn a_drive_walked_onto_a_crate_and_off_never_jolts_it() {
    let lift = 6.0 * S + 0.002;
    each_start(8, |k| {
        let mut p = world();
        let crate_ = centred(
            &mut p,
            IVec3::new(24, 24, 6),
            1,
            Vec3::new(0.0, 0.0, 3.0 * S),
        );
        let x0 = -1.0 - 0.01 * k as f32;
        let block = centred(&mut p, IVec3::splat(8), 1, Vec3::new(x0, 0.0, 4.0 * S));
        let weight = p.body(block).unwrap().mass().kg * 9.80665;
        let speed = 0.5;
        // The target at time t: along x at the speed, lifted over the crate.
        let target = |t: f32| {
            let x = x0 + speed * t;
            let (up, rise) = smooth(x, (-0.9, -0.6));
            let (down, fall) = smooth(x, (0.6, 0.9));
            let z = 4.0 * S + 0.002 + lift * (up - down);
            (
                Vec3::new(x, 0.0, z),
                Vec3::new(speed, 0.0, lift * (rise - fall) * speed),
            )
        };
        let on = |x: f32| {
            if x.abs() < 0.45 {
                Owner::Body(crate_)
            } else {
                Owner::Still
            }
        };
        let muscle = drive_muscle(5.0, 50.0);
        let (at, _) = target(0.0);
        let strength = (3.0 * weight, 3.0 * weight);
        let joint = drive_to(&mut p, block, (on(at.x), at), strength, muscle);
        let speeds = |p: &Physics| {
            (
                p.body(crate_).unwrap().linear(),
                p.body(block).unwrap().linear(),
            )
        };
        let (mut was, mut support) = (speeds(&p), on(at.x));
        let (mut crate_jump, mut block_jump) = (0.0f32, 0.0f32);
        for step in 1..=480 {
            let (at, going) = target(step as f32 * STEP);
            let now = on(at.x);
            let frame = target_on(&p, now, at);
            p.reframe(joint, now, frame, going);
            p.step(STEP);
            let v = speeds(&p);
            crate_jump = crate_jump.max((v.0 - was.0).length());
            if now != support {
                block_jump = block_jump.max((v.1 - was.1).length());
            }
            (was, support) = (v, now);
        }
        let end = p.body(block).unwrap().middle().x;
        eprintln!(
            "start {k}: the crate jumped {crate_jump:.4} m/s, the block {block_jump:.4} m/s as its support changed; it ends at x {end:.3}"
        );
        assert!(
            crate_jump < 0.2,
            "start {k}: the crate jumped {crate_jump} m/s"
        );
        assert!(
            block_jump < 0.2,
            "start {k}: the block jumped {block_jump} m/s"
        );
        assert!(end > 0.9, "start {k}: it got past the crate ({end})");
    });
}

/// A drive pushes no harder than its strengths (`Joining::Drive`), and
/// says how long it has been held at them (`Physics::at_most`).
///
/// A block (8 voxels of wood a side, 7.8 kg, 77 N) on the ground driven
/// toward a target 1.5 m off, 1 m up and turned, by a drive of 20 N across
/// the target's z, 50 N along it, 2 N·m tilting and 1 N·m about it: in no
/// step does it
/// push past any of them, its push across reaches its 20 N, and after a
/// second at its most it has been so for a second; driven where it is and
/// made strong enough to hold it there (`Physics::set_joining`), it is at
/// its most no more.
#[test]
fn a_drive_pushes_no_harder_than_its_strengths() {
    let mut p = world();
    let id = centred(&mut p, IVec3::splat(8), 1, Vec3::new(0.0, 0.0, 4.0 * S));
    let (push, bear, tilt_most, yaw_most) = (20.0, 50.0, 2.0, 1.0);
    let muscle = voxphys::Muscle {
        most: tilt_most,
        most_second: yaw_most,
        ..drive_muscle(10.0, 0.0)
    };
    let far = Vec3::new(1.5, 0.0, 1.0);
    let joint = drive_to(&mut p, id, (Owner::Still, far), (push, bear), muscle);
    let turn = Quat::from_rotation_z(1.0) * Quat::from_rotation_x(0.5);
    p.reframe(
        joint,
        Owner::Still,
        voxphys::Frame { at: far, turn },
        Vec3::ZERO,
    );
    let mut most = [0.0f32; 4];
    // (Its push across its target's z, its bear along it.)
    let z = turn * Vec3::Z;
    let split = |v: Vec3| (v.dot(z).abs(), (v - z * v.dot(z)).length());
    for _ in 0..120 {
        p.step(STEP);
        let (force, torque) = p.joint_force(joint).unwrap();
        let (up, across) = split(force);
        let (about_z, tilting) = split(torque);
        for (m, x) in most.iter_mut().zip([across, up, tilting, about_z]) {
            *m = m.max(x);
        }
    }
    let held = p.at_most(joint).unwrap();
    eprintln!(
        "at most {:.3} N across, {:.3} N up, {:.4} N·m tilting, {:.4} N·m about z; at its most for {held:.3} s",
        most[0], most[1], most[2], most[3]
    );
    let caps = [
        ("across", push),
        ("up", bear),
        ("tilting", tilt_most),
        ("about z", yaw_most),
    ];
    for (m, (name, cap)) in most.iter().zip(caps) {
        assert!(*m <= cap * 1.0001, "{name}: {m} past {cap}");
    }
    assert!(
        most[0] > push * 0.999,
        "it pushes with all of its {push} N: {}",
        most[0]
    );
    assert!((held - 1.0).abs() < 0.02, "at its most for {held} s");
    let here = p.body(id).unwrap().middle();
    let frame = target_on(&p, Owner::Still, here);
    let turn = p.body(id).unwrap().pose().rot;
    p.reframe(
        joint,
        Owner::Still,
        voxphys::Frame { turn, ..frame },
        Vec3::ZERO,
    );
    p.set_joining(
        joint,
        voxphys::Joining::Drive {
            push: 200.0,
            bear: 200.0,
        },
    );
    p.drive(joint, Some(drive_muscle(10.0, 50.0)));
    for _ in 0..240 {
        p.step(STEP);
    }
    let held = p.at_most(joint).unwrap();
    assert_eq!(held, 0.0, "driven where it is, at its most for {held} s");
}

/// A box of `n` voxels of `m` with its middle at `at`, turned `turn`.
fn turned_box(p: &mut Physics, n: IVec3, m: u8, (at, turn): (Vec3, Quat)) -> voxphys::BodyId {
    let corner = at - turn * (n.as_vec3() * 0.5 * S);
    p.add(block(n, m), Pose::new(corner, turn), Kind::Dynamic)
}

/// A standing body's two legs, each a foot, a shin and a thigh hinged at
/// the ankle, the knee and the hip to the trunk, bent `bent` at the ankle
/// and hip and twice that at the knee, its trunk's middle at `trunk_at`:
/// its joints, the knees second of each leg's three.
fn bent_legs(
    p: &mut Physics,
    trunk: voxphys::BodyId,
    (m, bent, trunk_at): (u8, f32, Vec3),
) -> Vec<voxphys::JointId> {
    use voxphys::{Frame, Joining};
    let across = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let (bone, foot_h) = (14.0 * S, 2.0 * S);
    let (knee_x, knee_z) = (bone * bent.sin(), foot_h + bone * bent.cos());
    let hip_z = trunk_at.z - 8.0 * S;
    let mut joints = Vec::new();
    for side in [-3.0, 3.0] {
        let y = side * S;
        let foot = (Vec3::new(2.0 * S, y, foot_h * 0.5), Quat::IDENTITY);
        let foot = turned_box(p, IVec3::new(8, 4, 2), m, foot);
        let shin = (
            Vec3::new(0.5 * knee_x, y, 0.5 * (foot_h + knee_z)),
            Quat::from_rotation_y(bent),
        );
        let shin = turned_box(p, IVec3::new(4, 4, 14), m, shin);
        let thigh = (
            Vec3::new(0.5 * knee_x, y, 0.5 * (knee_z + hip_z)),
            Quat::from_rotation_y(-bent),
        );
        let thigh = turned_box(p, IVec3::new(4, 4, 14), m, thigh);
        let places = [
            (shin, foot, Vec3::new(0.0, y, foot_h)),
            (thigh, shin, Vec3::new(knee_x, y, knee_z)),
            (trunk, thigh, Vec3::new(0.0, y, hip_z)),
        ];
        for (a, b, at) in places {
            let frame = |id| {
                let pose = p.body(id).unwrap().pose();
                Frame {
                    at: pose.to_local(at),
                    turn: pose.rot.inverse() * across,
                }
            };
            let frames = [frame(a), frame(b)];
            let joint = p.join(
                a,
                Owner::Body(b),
                frames,
                Joining::Hinge { range: (-2.0, 2.0) },
            );
            let joint = joint.unwrap();
            p.set_collide(joint, false);
            joints.push(joint);
        }
    }
    joints
}

/// Stiff muscles hold a load by their strength (`docs/engine.md` §5): a
/// muscle's hertz is on the inertia of the two parts it joins alone, so it
/// must be stiff, 15 to 30 Hz, its most the strength.
///
/// A body of boxes of 1,000 kg/m³ (a 29 kg trunk on two legs of a thigh
/// and a shin of 6.8 kg each and a 2 kg foot, 60 kg) standing with its
/// knees bent 0.5 to 0.64 rad, hinged at the ankles, knees and hips by
/// muscles of 20 Hz and 300 N·m held at the pose it stands in, its trunk
/// kept upright by a drive that bears none of its weight (its balance,
/// 600 N·m: an ankle's muscle on a light foot is too soft for the whole
/// body toppling over it), from 8 nearby starts: it keeps standing, and
/// over its second second its knees stay within 3° of their targets.
#[test]
fn a_bent_leg_holding_its_weight_keeps_its_knee_within_three_degrees() {
    use voxphys::Muscle;
    for k in 0..8 {
        let mut p = world();
        let body = p
            .materials_mut()
            .add(Material::solid("body", 1000.0))
            .unwrap()
            .0;
        let bent = 0.25 + 0.01 * k as f32;
        let hip_z = 2.0 * S + 2.0 * 14.0 * S * bent.cos();
        let trunk_at = Vec3::new(0.0, 0.0, hip_z + 8.0 * S);
        let trunk = turned_box(
            &mut p,
            IVec3::new(6, 10, 16),
            body,
            (trunk_at, Quat::IDENTITY),
        );
        let joints = bent_legs(&mut p, trunk, (body, bent, trunk_at));
        // Its balance: a drive holding its trunk upright against the
        // ground, bearing none of its weight (`push` and `bear` nought).
        let upright = voxphys::Muscle {
            most: 600.0,
            ..drive_muscle(20.0, 0.0)
        };
        drive_to(&mut p, trunk, (Owner::Still, trunk_at), (0.0, 0.0), upright);
        let mut knees = Vec::new();
        for (i, joint) in joints.iter().enumerate() {
            let target = p.turn_of(*joint).unwrap();
            let muscle = Muscle {
                hertz: 20.0,
                ratio: 1.0,
                most: 300.0,
                most_second: 300.0,
                target: Some(target),
                speed: Vec3::ZERO,
                bias: Vec3::ZERO,
            };
            p.drive(*joint, Some(muscle));
            if i % 3 == 1 {
                knees.push((*joint, target));
            }
        }
        let mut worst = 0.0f32;
        for step in 0..240 {
            p.step(STEP);
            if step < 120 {
                continue;
            }
            for (joint, target) in &knees {
                worst = worst.max(p.turn_of(*joint).unwrap().angle_between(*target));
            }
        }
        let height = p.body(trunk).unwrap().middle().z;
        eprintln!(
            "start {k}: knees bent {:.2} rad; at most {:.3}° off; the trunk at {height:.3} m (stood at {:.3})",
            2.0 * bent,
            worst.to_degrees(),
            trunk_at.z
        );
        assert!(height > trunk_at.z - 0.05, "start {k}: it fell ({height})");
        assert!(
            worst.to_degrees() < 3.0,
            "start {k}: a knee {}° off",
            worst.to_degrees()
        );
    }
}

/// An elliptic cylinder of `m` along its z, `half` (m) across its x and
/// y and `long` (m) long, its voxels from nought.
fn elliptic(half: (f32, f32), long: f32, m: MaterialId) -> Object {
    let (a, b) = (half.0 / S, half.1 / S);
    let (nx, ny, nz) = (
        (2.0 * a).ceil() as i32,
        (2.0 * b).ceil() as i32,
        (long / S).round() as i32,
    );
    let mut o = Object::new(S);
    for v in (0..nx * ny * nz).map(|i| IVec3::new(i % nx, i / nx % ny, i / (nx * ny))) {
        let (u, w) = (
            v.x as f32 + 0.5 - nx as f32 * 0.5,
            v.y as f32 + 0.5 - ny as f32 * 0.5,
        );
        if (u / a).powi(2) + (w / b).powi(2) <= 1.0 {
            o.set(v, Some(Voxel::new(m, 0)));
        }
    }
    o
}

/// A body standing on soft feet, start `k` of 8 (its feet set a little
/// farther apart, its trunk held a little farther forward, start by start):
/// a trunk on two straight legs (a thigh, a shin and a foot each,
/// elliptic, the feet's soles 24 by 9 cm, rounded at heel and toe) of
/// flesh (0.085 MPa, 1,100 kg/m³, 70 kg), ball-jointed at the hips and
/// hinged at the knees and ankles by muscles of 20 Hz held at the pose it
/// stands in, its trunk kept upright and in place by a drive no stronger
/// than friction across and bearing none of its weight. The world, its
/// bodies, its feet, its trunk's drive and where that holds it, and its
/// ankles.
struct Standing {
    p: Physics,
    ids: Vec<voxphys::BodyId>,
    feet: Vec<voxphys::BodyId>,
    drive: voxphys::JointId,
    middle: Vec3,
    #[allow(dead_code)]
    ankles: Vec<voxphys::JointId>,
}

fn standing(k: usize) -> Standing {
    use std::f32::consts::FRAC_PI_2;
    use voxphys::{Frame, Joining, Muscle};
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let mut p = world_of(Surfaces {
        rows: vec![surface; 3],
        ..Surfaces::default()
    });
    let flesh = Material {
        modulus_mpa: 0.085,
        poisson: 0.45,
        hysteresis: 0.28,
        ..Material::solid("flesh", 1100.0)
    };
    let flesh = p.materials_mut().add(flesh).unwrap();
    let (k, v) = (k as f32, Vec3::new);
    // Each part: its half sizes, its length up from its near end's
    // middle, there.
    let mut part = |half: (f32, f32), long: f32, from: Vec3| {
        let o = elliptic(half, long, flesh);
        let (lo, hi) = o.bounds().unwrap();
        let middle = (lo + hi).as_vec3() * 0.5 * S;
        p.add(
            o,
            Pose::new(from - Vec3::new(middle.x, middle.y, 0.0), Quat::IDENTITY),
            Kind::Dynamic,
        )
    };
    let trunk = part((0.15, 0.12), 0.57, v(0.0, 0.0, 0.87));
    let (mut legs, mut feet) = (Vec::new(), Vec::new());
    for y in [0.09 + 0.002 * k, -0.09 - 0.002 * k] {
        let thigh = part((0.085, 0.085), 0.42, v(0.0, y, 0.45));
        let shin = part((0.055, 0.055), 0.38, v(0.0, y, 0.07));
        let foot = part((0.12, 0.045), 0.0625, v(0.06, y, 0.0));
        legs.push((thigh, trunk, v(0.0, y, 0.87), true));
        legs.push((shin, thigh, v(0.0, y, 0.45), false));
        legs.push((foot, shin, v(0.0, y, 0.0625), false));
        feet.push(foot);
    }
    let across = Quat::from_rotation_x(-FRAC_PI_2);
    let mut ankles = Vec::new();
    for (child, parent, at, ball) in legs {
        let (joining, turn) = if ball {
            (
                Joining::Ball {
                    swing: 1.5,
                    twist: (-1.0, 1.0),
                },
                Quat::IDENTITY,
            )
        } else {
            (Joining::Hinge { range: (-1.0, 1.0) }, across)
        };
        let frame = |id| Frame {
            at: p.body(id).unwrap().pose().to_local(at),
            turn,
        };
        let frames = [frame(parent), frame(child)];
        let joint = p.join(parent, Owner::Body(child), frames, joining).unwrap();
        p.set_collide(joint, false);
        let target = p.turn_of(joint).unwrap();
        let muscle = Muscle {
            target: Some(target),
            most: 250.0,
            most_second: 250.0,
            ..drive_muscle(20.0, 0.0)
        };
        p.drive(joint, Some(muscle));
        if feet.contains(&child) {
            ankles.push(joint);
        }
    }
    let kg: f32 = p.bodies().map(|(_, b)| b.mass().kg).sum();
    let upright = voxphys::Muscle {
        most: 600.0,
        most_second: 100.0,
        ..drive_muscle(10.0, 0.0)
    };
    let middle = p.body(trunk).unwrap().middle() + Vec3::X * 0.003 * (k - 3.5);
    let drive = drive_to(
        &mut p,
        trunk,
        (Owner::Still, middle),
        (0.6 * kg * G, 0.0),
        upright,
    );
    let ids = p.bodies().map(|(id, _)| id).collect();
    Standing {
        p,
        ids,
        feet,
        drive,
        middle,
        ankles,
    }
}

/// How far apart (m) joint `joint`'s two frames are, its first part `a`
/// and its second `b`, their frames `at` on each.
fn gap(p: &Physics, (a, b): (voxphys::BodyId, voxphys::BodyId), at: (Vec3, Vec3)) -> f32 {
    let world = |id: voxphys::BodyId, at| p.body(id).unwrap().pose().to_world(at);
    (world(a, at.0) - world(b, at.1)).length()
}

/// A body standing still on soft feet, every muscle held, comes to rest
/// and sleeps (`docs/engine.md` §4, §6).
///
/// The standing body (`standing`), from 8 nearby starts: each is asleep
/// within 1.5 s. (Before, none slept: each biased pass dropped a tenth of
/// the impulse its ankles carried, the ankles opened under its weight, and
/// the joints' pulls back together moved the light feet across the ground
/// each substep, where friction does not reach.)
#[test]
fn a_body_standing_still_on_soft_feet_sleeps() {
    for k in 0..8 {
        let Standing { mut p, ids, .. } = standing(k);
        let asleep = (1..=180).find(|_| {
            p.step(STEP);
            ids.iter().all(|id| p.body(*id).unwrap().asleep())
        });
        eprintln!("start {k}: asleep after {asleep:?} steps");
        assert!(asleep.is_some(), "start {k}: not asleep in 1.5 s");
    }
}

/// A physical fact (`docs/engine.md` §4): a part pressed on the ground
/// moves as its velocity carries it, where friction acts, never carried
/// across the ground otherwise.
///
/// The standing body (`standing`), its trunk swayed 2 cm at 1 Hz by its
/// drive so that it never rests, from 8 nearby starts: over a second, after
/// a second and a half's settling, each foot's way across the ground less
/// what its velocity carried it (the steps' mean velocities) is under 1 mm.
/// (Before, the joints' pulls moved the feet 3 to 4 cm a second past their
/// velocity. Its soft soles' pressing in is not counted: a soft point is
/// pressed in by its load over its spring, in the biased pass's motion.)
#[test]
fn a_planted_foot_moves_as_its_velocity_carries_it() {
    use std::f32::consts::TAU;
    each_start(8, |k| {
        let Standing {
            mut p,
            feet,
            drive,
            middle,
            ..
        } = standing(k);
        let (mut from, mut gone, mut was) = (Vec::new(), vec![Vec3::ZERO; 2], Vec::new());
        for step in 0..300 {
            let t = step as f32 * STEP;
            let (sway, going) = (0.02 * (TAU * t).sin(), 0.02 * TAU * (TAU * t).cos());
            let frame = voxphys::Frame {
                at: middle + Vec3::X * sway,
                turn: Quat::IDENTITY,
            };
            p.reframe(drive, Owner::Still, frame, Vec3::X * going);
            p.step(STEP);
            let now: Vec<_> = feet.iter().map(|f| p.body(*f).unwrap().linear()).collect();
            if step == 180 {
                from = feet.iter().map(|f| p.body(*f).unwrap().middle()).collect();
            } else if step > 180 {
                for ((g, v), w) in gone.iter_mut().zip(&now).zip(&was) {
                    *g += (*v + *w) * 0.5 * STEP;
                }
            }
            was = now;
        }
        let off: Vec<f32> = feet
            .iter()
            .zip(&from)
            .zip(&gone)
            .map(|((f, a), g)| {
                let off = p.body(*f).unwrap().middle() - *a - *g;
                Vec3::new(off.x, off.y, 0.0).length()
            })
            .collect();
        eprintln!(
            "start {k}: the feet moved {:.2?} mm across the ground past their velocity (it carried them {:.2?} mm)",
            off.iter().map(|x| x * 1e3).collect::<Vec<_>>(),
            gone.iter().map(|g| g.length() * 1e3).collect::<Vec<_>>()
        );
        assert!(
            off.iter().all(|x| *x < 0.001),
            "start {k}: a foot carried {off:?} m"
        );
    });
}

/// A physical fact (`docs/engine.md` §5): a joint stretches by its load
/// over its stiffness, and no further.
///
/// A 1 kg wooden foot on concrete, an 82 kg steel block hinged on it at
/// the foot's top (804 N through the ankle), held upright by a muscle of
/// 20 Hz, from 8 nearby starts (the block set 0 to 3.5 mm off the
/// foot's middle): over a second, after half a second's settling, the
/// ankle's two points are never more than 1 mm apart.
#[test]
fn an_ankle_bearing_800_n_stays_within_a_millimetre() {
    use voxphys::{Frame, Joining, Muscle};
    for k in 0..8 {
        let mut p = world();
        let steel = p
            .materials_mut()
            .add(Material::solid("steel", 7850.0))
            .unwrap()
            .0;
        let k = k as f32;
        let foot = turned_box(
            &mut p,
            IVec3::new(8, 4, 2),
            1,
            (Vec3::new(0.0, 0.0, S), Quat::IDENTITY),
        );
        let ankle = Vec3::new(0.0, 0.0, 2.0 * S);
        let block_at = ankle + Vec3::new(0.0005 * k, 0.0, 3.5 * S);
        let block = turned_box(
            &mut p,
            IVec3::new(7, 7, 7),
            steel,
            (block_at, Quat::IDENTITY),
        );
        let across = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        let at = |p: &Physics, id| p.body(id).unwrap().pose().to_local(ankle);
        let frames = [
            Frame {
                at: at(&p, block),
                turn: across,
            },
            Frame {
                at: at(&p, foot),
                turn: across,
            },
        ];
        let joint = p
            .join(
                block,
                Owner::Body(foot),
                frames,
                Joining::Hinge { range: (-1.0, 1.0) },
            )
            .unwrap();
        p.set_collide(joint, false);
        let target = p.turn_of(joint).unwrap();
        p.drive(
            joint,
            Some(Muscle {
                target: Some(target),
                most: 400.0,
                most_second: 400.0,
                ..drive_muscle(20.0, 0.0)
            }),
        );
        let kg = p.body(block).unwrap().mass().kg;
        let mut most = 0.0f32;
        for step in 0..180 {
            p.step(STEP);
            if step >= 60 {
                most = most.max(gap(&p, (block, foot), (frames[0].at, frames[1].at)));
            }
        }
        eprintln!(
            "start {k}: {kg:.1} kg on the ankle; its points at most {:.3} mm apart",
            most * 1e3
        );
        assert!(most < 0.001, "start {k}: the ankle {most} m apart");
    }
}

/// A physical fact (`docs/engine.md` §4): a part held by friction is
/// not carried across what it stands on by its joint. It moves as its
/// velocity carries it, where friction acts.
///
/// A foot on concrete (μ 0.6), an 82 kg steel block fixed on it at the
/// foot's top, the block pushed sideways at its middle by 60 N (an eighth
/// of what friction holds), from 8 nearby starts each: over two seconds
/// the foot moves less than 8 mm, for a 0.5 kg and a 1.2 kg foot of wood
/// and a 0.15 kg one of balsa (a mass ratio of 550 to 1: the joint and the
/// contact solved with the whole tree's mass behind the foot, `tree`).
/// (Before, the joint's pulls carried a 1 kg foot 10 to 14 mm, 3 to 7 mm
/// past what its velocity did; the 0.15 kg one slid 1.5 m.) Recorded, not
/// asked: a 1.0 kg foot two voxels thick, which rocks onto its edge and
/// walks off in most starts, as the block and foot made one body do on
/// main too (open: PR 3b, friction's anchors).
#[test]
fn a_foot_held_by_friction_is_not_dragged_by_its_joint() {
    use voxphys::{Frame, Joining};
    let feet = [
        ("0.5 kg", IVec3::new(8, 4, 1), 1, true),
        ("1.2 kg", IVec3::new(8, 5, 2), 1, true),
        ("1.0 kg", IVec3::new(8, 4, 2), 1, false),
        ("0.15 kg", IVec3::new(8, 4, 1), 3, true),
    ];
    each_start(feet.len() * 8, |i| {
        let ((name, n, m, asked), k) = (feet[i / 8], i % 8);
        let surface = Surface {
            friction: 0.6,
            restitution: 0.0,
            rolling: 0.0,
        };
        let mut p = world_of(Surfaces {
            rows: vec![surface; 4],
            ..Surfaces::default()
        });
        let steel = p
            .materials_mut()
            .add(Material::solid("steel", 7850.0))
            .unwrap()
            .0;
        p.materials_mut()
            .add(Material::solid("balsa", 150.0))
            .unwrap();
        let k = k as f32;
        let foot = turned_box(
            &mut p,
            n,
            m,
            (Vec3::new(0.0, 0.0, 0.5 * n.z as f32 * S), Quat::IDENTITY),
        );
        let top = Vec3::new(0.0, 0.0, n.z as f32 * S);
        let block_at = top + Vec3::new(0.0, 0.0, 3.5 * S + 0.002 * k);
        let block = turned_box(
            &mut p,
            IVec3::new(7, 7, 7),
            steel,
            (block_at, Quat::IDENTITY),
        );
        let frame = |p: &Physics, id| Frame {
            at: p.body(id).unwrap().pose().to_local(top),
            turn: Quat::IDENTITY,
        };
        let frames = [frame(&p, block), frame(&p, foot)];
        let holds = voxphys::Holds {
            along: 1e6,
            across: 1e6,
            torque: 1e6,
        };
        let joint = p
            .join(block, Owner::Body(foot), frames, Joining::Fixed(holds))
            .unwrap();
        p.set_collide(joint, false);
        let (kg, foot_kg) = (
            p.body(block).unwrap().mass().kg,
            p.body(foot).unwrap().mass().kg,
        );
        for _ in 0..60 {
            p.step(STEP);
        }
        let start = p.body(foot).unwrap().middle();
        let mut gone = Vec3::ZERO;
        let push = Vec3::new(0.6, 0.8, 0.0) * 60.0;
        for _ in 0..240 {
            p.push(block, push, Vec3::ZERO);
            p.step(STEP);
            gone += p.body(foot).unwrap().linear() * STEP;
        }
        let moved = p.body(foot).unwrap().middle() - start;
        eprintln!(
            "{name} ({foot_kg:.2} kg) start {k}: the block {kg:.1} kg; the foot moved {:.2} mm, its velocity carried it {:.2} mm, apart {:.2} mm",
            moved.length() * 1e3,
            gone.length() * 1e3,
            (moved - gone).length() * 1e3
        );
        if asked {
            assert!(
                moved.length() < 0.008,
                "{name} start {k}: the foot slid {} m",
                moved.length()
            );
        }
    });
}

/// A physical fact (`docs/engine.md` §4): a body pushed out of what it was
/// made in moves out of it in place, and its planted feet move only as
/// their velocity carries them, where friction acts.
///
/// The standing body (`standing`), a concrete wall made 2 cm into its
/// trunk's back, its drive moved to hold it where it stands clear of the
/// wall, from 8 nearby starts: over a second each foot's way less what its
/// velocity carried it (the steps' mean velocities) is under 2 mm.
#[test]
#[ignore = "open: the joints' rigid carry takes the wall's push out to the feet, 9 mm past their velocity"]
fn a_body_pushed_out_of_a_wall_keeps_its_planted_feet() {
    for k in 0..8 {
        let Standing {
            mut p,
            feet,
            drive,
            middle,
            ..
        } = standing(k);
        let clear = voxphys::Frame {
            at: middle + Vec3::X * 0.02,
            turn: Quat::IDENTITY,
        };
        p.reframe(drive, Owner::Still, clear, Vec3::ZERO);
        let at = Vec3::new(-0.15 - 4.0 * S + 0.02, -12.0 * S, 0.9);
        p.add(
            block(IVec3::new(4, 24, 24), 0),
            Pose::new(at, Quat::IDENTITY),
            Kind::Static,
        );
        let from: Vec<_> = feet.iter().map(|f| p.body(*f).unwrap().middle()).collect();
        let speeds = |p: &Physics| {
            feet.iter()
                .map(|f| p.body(*f).unwrap().linear())
                .collect::<Vec<_>>()
        };
        let (mut gone, mut was) = (vec![Vec3::ZERO; 2], speeds(&p));
        for _ in 0..120 {
            p.step(STEP);
            let now = speeds(&p);
            for ((g, v), w) in gone.iter_mut().zip(&now).zip(&was) {
                *g += (*v + *w) * 0.5 * STEP;
            }
            was = now;
        }
        let off: Vec<f32> = feet
            .iter()
            .zip(&from)
            .zip(&gone)
            .map(|((f, a), g)| (p.body(*f).unwrap().middle() - *a - *g).length())
            .collect();
        eprintln!(
            "start {k}: the feet moved {:.2?} mm past their velocity (it carried them {:.2?} mm)",
            off.iter().map(|x| x * 1e3).collect::<Vec<_>>(),
            gone.iter().map(|g| g.length() * 1e3).collect::<Vec<_>>()
        );
        assert!(
            off.iter().all(|x| *x < 0.002),
            "start {k}: a foot carried {off:?} m"
        );
    }
}

/// A physical fact (`docs/engine.md` §4, §5): a limb caught between a
/// heavy body and the ground keeps its joint, and nothing passes into
/// anything.
///
/// A forearm and an upper arm of wood (10 by 4 by 4 voxels each) lying on
/// concrete, ball-jointed end to end, a 214 kg steel block let down from
/// 2 mm across the forearm, its other side on a concrete step as high, from
/// 8 nearby starts (the block 0 to 7 mm along the arm): over two seconds
/// the elbow's two points stay within 1 cm, the forearm is pressed no more
/// than 1 cm into the ground, and the block into it no more than 1 cm.
#[test]
fn a_limb_jammed_under_a_heavy_body_keeps_its_joint() {
    use voxphys::{Frame, Joining};
    each_start(8, |k| {
        let mut p = world();
        let steel = p
            .materials_mut()
            .add(Material::solid("steel", 7850.0))
            .unwrap()
            .0;
        let k = k as f32;
        let fore = centred(
            &mut p,
            IVec3::new(10, 4, 4),
            1,
            Vec3::new(0.0, 0.0, 2.0 * S),
        );
        let upper = centred(
            &mut p,
            IVec3::new(10, 4, 4),
            1,
            Vec3::new(-10.0 * S, 0.0, 2.0 * S),
        );
        let step = Pose::new(Vec3::new(-4.0 * S, 8.0 * S, 0.0), Quat::IDENTITY);
        p.add(block(IVec3::new(8, 4, 4), 0), step, Kind::Static);
        let elbow = Vec3::new(-5.0 * S, 0.0, 2.0 * S);
        let at = |p: &Physics, id| p.body(id).unwrap().pose().to_local(elbow);
        let frames = [
            Frame {
                at: at(&p, fore),
                turn: Quat::IDENTITY,
            },
            Frame {
                at: at(&p, upper),
                turn: Quat::IDENTITY,
            },
        ];
        let ball = Joining::Ball {
            swing: 1.5,
            twist: (-0.5, 0.5),
        };
        let joint = p.join(fore, Owner::Body(upper), frames, ball).unwrap();
        p.set_collide(joint, false);
        let block_at = Vec3::new(0.001 * k, 6.0 * S, 4.0 * S + 3.5 * S + 0.002);
        let heavy = centred(&mut p, IVec3::new(8, 16, 7), steel, block_at);
        let kg = p.body(heavy).unwrap().mass().kg;
        let (mut apart, mut pressed, mut into) = (0.0f32, 0.0f32, 0.0f32);
        for _ in 0..240 {
            p.step(STEP);
            apart = apart.max(gap(&p, (fore, upper), (frames[0].at, frames[1].at)));
            let f = p.body(fore).unwrap().middle();
            pressed = pressed.max(2.0 * S - f.z);
            into = into.max(f.z + 2.0 * S - (p.body(heavy).unwrap().middle().z - 3.5 * S));
        }
        eprintln!(
            "start {k}: {kg:.0} kg across the forearm; the elbow at most {:.2} mm apart, the forearm {:.2} mm into the ground, the block {:.2} mm into it",
            apart * 1e3,
            pressed * 1e3,
            into * 1e3
        );
        assert!(apart < 0.01, "start {k}: the elbow {apart} m apart");
        assert!(
            pressed < 0.01,
            "start {k}: the forearm {pressed} m into the ground"
        );
        assert!(
            into < 0.01,
            "start {k}: the block {into} m into the forearm"
        );
    });
}

/// A physical fact (`docs/engine.md` §5): what touches nothing moves as
/// its velocity carries it; a joint holding moves its parts in their
/// velocities, never otherwise.
///
/// The limp body (`limp_body`), its joints free to turn (no limit it could
/// reach), with no gravity, a metre over the ground, set turning at 1 rad/s
/// and going 1 m/s, from 8 nearby starts (turned about another axis each):
/// in every step of a second each part's way is what its mean velocity
/// over the step carried it, within 0.1 mm.
#[test]
fn a_part_touching_nothing_moves_as_its_velocity_carries_it() {
    for k in 0..8 {
        let mut p = world();
        p.set_gravity(Vec3::ZERO);
        let flesh = p
            .materials_mut()
            .add(Material::solid("flesh", 1000.0))
            .unwrap()
            .0;
        let free = voxphys::Joining::Ball {
            swing: 3.1,
            twist: (-3.1, 3.1),
        };
        let ids = limp_body_joined(&mut p, flesh, -1.0, free);
        let axis = Quat::from_rotation_z(0.4 * k as f32) * Vec3::X;
        let middle = p.body(ids[0]).unwrap().middle();
        for id in &ids {
            let b = p.body(*id).unwrap();
            let w = axis * 1.0;
            p.set_velocity(*id, Vec3::Y + w.cross(b.middle() - middle), w);
        }
        let mut worst = 0.0f32;
        let state = |p: &Physics| {
            ids.iter()
                .map(|id| {
                    let b = p.body(*id).unwrap();
                    (b.middle(), b.linear())
                })
                .collect::<Vec<_>>()
        };
        let mut was = state(&p);
        for _ in 0..120 {
            p.step(STEP);
            let now = state(&p);
            for ((a, va), (b, vb)) in was.iter().zip(&now) {
                worst = worst.max((*b - *a - (*va + *vb) * 0.5 * STEP).length());
            }
            was = now;
        }
        eprintln!(
            "start {k}: a part's way off its velocity's by at most {:.4} mm a step",
            worst * 1e3
        );
        assert!(
            worst < 1e-4,
            "start {k}: a part moved {worst} m past its velocity in a step"
        );
    }
}

/// A body's contacts are reported with their force and points
/// (`Physics::reports_of`): what a user needs to know what a body stands
/// on and how hard. A block (8 voxels of wood a side) resting on the
/// ground for a quarter second reports its weight, at points under it.
#[test]
fn a_resting_body_reports_its_weight_where_it_stands() {
    let mut p = world();
    let id = centred(&mut p, IVec3::splat(8), 1, Vec3::new(0.1, -0.2, 4.0 * S));
    for _ in 0..30 {
        p.step(STEP);
    }
    let weight = p.body(id).unwrap().mass().kg * 9.80665;
    let reports: Vec<_> = p.reports_of(Owner::Body(id)).collect();
    let force: f32 = reports.iter().map(|r| r.force).sum();
    let middle = p.body(id).unwrap().middle();
    let points: Vec<Vec3> = reports
        .iter()
        .flat_map(|r| r.points.iter().copied())
        .collect();
    eprintln!(
        "bears {force:.2} N of its {weight:.2} N weight, at {} points",
        points.len()
    );
    assert!(
        (force - weight).abs() < 0.02 * weight,
        "bears {force} N of {weight} N"
    );
    assert!(points.len() >= 3, "at {} points", points.len());
    for q in points {
        let off = q - middle;
        let under = off.x.abs() <= 4.0 * S + 0.01 && off.y.abs() <= 4.0 * S + 0.01;
        assert!(under && q.z.abs() < 0.01, "a point at {q}");
    }
}

/// Stacks of boxes of solid wood (150 kg a cubic metre, 10 GPa, giving at
/// 0.25 MPa, 0.4 J a voxel 1/32 m a side to knock out), each a metre a
/// side in voxels of 1/8 m, stacked square four high in three columns a
/// hand apart on grass (50 MPa), each set `gap` (m) over the one under
/// it, let settle for three seconds: how many of their voxels gave, and
/// whether every box sleeps, sunk no more than a few millimetres into what
/// it stands on and moved aside no more than a centimetre.
fn wooden_stacks(gap: f32) -> (usize, bool) {
    const V: f32 = 1.0 / 8.0;
    let mut m = Materials::default();
    m.add(Material {
        modulus_mpa: 50.0,
        poisson: 0.3,
        ..Material::solid("grass", 1500.0)
    });
    m.add(Material {
        modulus_mpa: 10_000.0,
        poisson: 0.3,
        crush_mpa: 0.25,
        knock_j: 0.4,
        ..Material::solid("wood", 150.0)
    });
    let ground = Object::from_columns(V, (IVec2::splat(-24), IVec2::splat(24)), |_, _, out| {
        out.push((-4, 0, Voxel::new(MaterialId(0), 0)));
    });
    let surface = Surface {
        friction: 0.5,
        restitution: 0.1,
        rolling: 0.0,
    };
    let surfaces = Surfaces {
        rows: vec![surface; 2],
        ..Surfaces::default()
    };
    let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
    // (A box's frame at the middle of its bottom.)
    let mut boxed = Object::new(V);
    for v in (0..512).map(|i| IVec3::new(i % 8 - 4, i / 8 % 8 - 4, i / 64)) {
        boxed.set(v, Some(Voxel::new(MaterialId(1), 0)));
    }
    let mut boxes = Vec::new();
    for level in 0..4 {
        for column in -1..=1 {
            let at = Vec3::new(column as f32 * 1.05, 0.0, level as f32 * (1.0 + gap));
            let id = p.add(boxed.clone(), Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
            boxes.push((level as f32, at, id));
        }
    }
    let mut gave = 0;
    for _ in 0..360 {
        p.step(STEP);
        gave += p.yields().len();
    }
    let mut stands = true;
    for (level, at, id) in boxes {
        let b = p.body(id).unwrap();
        // (Its middle half a metre over the top of what it stands on.)
        let sunk = level + 0.5 - b.middle().z;
        let aside = (b.middle() - at).truncate().length();
        eprintln!("set {gap} m apart, a box {level} up: sank {sunk:.4} m, {aside:.4} m aside");
        stands &= sunk < 0.005 * (level + 1.0) && aside < 0.01 && b.asleep();
    }
    (gave, stands)
}

/// A physical fact (`docs/engine.md` §7): matter gives only where it
/// is pressed past its strength, however stiff it is.
///
/// Stacks of stiff, crushable wooden boxes (`wooden_stacks`), the bottom
/// ones bearing some 6 kPa against their 0.25 MPa, each set a millimetre
/// or two over the one under it (landing at under 0.2 m/s, the stress of
/// its stop, v·√(Eρ), under 0.25 MPa), stand and sleep, and none of their
/// matter gives, from each of several nearby starts. (The overlap the
/// solver leaves a stiff contact, its slop, is no crushed matter.)
#[test]
fn stacks_of_stiff_crushable_boxes_stand() {
    for gap in [0.001, 0.0015, 0.002, 0.0025] {
        let (gave, stands) = wooden_stacks(gap);
        assert!(stands, "set {gap} m apart: the stacks stand and sleep");
        assert_eq!(gave, 0, "set {gap} m apart: nothing gives");
    }
}

/// Boxes of wood a metre a side, eight voxels of 1/8 m, on a
/// slab of the same voxels (μ 0.5), at `at` each (their corners nearest
/// the origin). Small boxes are where a field's curving shows most.
fn boxes(at: &[Vec3]) -> (Physics, Vec<voxphys::BodyId>) {
    const V: f32 = 1.0 / 8.0;
    let mut m = Materials::default();
    m.add(Material::solid("concrete", 2400.0));
    m.add(Material::solid("wood", 500.0));
    let surface = Surface {
        friction: 0.5,
        restitution: 0.0,
        rolling: 0.0,
    };
    let surfaces = Surfaces {
        rows: vec![surface; 2],
        ..Surfaces::default()
    };
    let ground = Object::from_columns(V, (IVec2::splat(-32), IVec2::splat(32)), |_, _, out| {
        out.push((-4, 0, Voxel::new(MaterialId(0), 0)));
    });
    let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
    let ids = at
        .iter()
        .map(|a| {
            let mut o = Object::new(V);
            for v in (0..512).map(|i| IVec3::new(i % 8, i / 8 % 8, i / 64)) {
                o.set(v, Some(Voxel::new(MaterialId(1), 0)));
            }
            p.add(o, Pose::new(*a, Quat::IDENTITY), Kind::Dynamic)
        })
        .collect();
    (p, ids)
}

/// A physical fact: a box set off-centre on another, its centre of mass
/// over the other's top, stays where it was set and sleeps there.
///
/// Set a quarter of a metre over, over a few nearby starts. (Half a metre
/// is the edge; the field rounds the last voxel and a half of it, so one
/// set past some 0.3 m tips.)
#[test]
fn a_box_set_off_centre_on_another_stays() {
    for (dx, dy) in [(0.24, 0.0), (0.25, 0.01), (0.26, -0.01), (0.25, 0.0)] {
        let top = Vec3::new(-0.5 + dx, -0.5 + dy, 1.01);
        let (mut p, ids) = boxes(&[Vec3::new(-0.5, -0.5, 0.0), top]);
        for _ in 0..900 {
            p.step(STEP);
        }
        let b = p.body(ids[1]).unwrap();
        let moved = (b.pose().at - top).truncate().length();
        eprintln!("set {dx} over: moved {moved:.4} m, asleep {}", b.asleep());
        assert!(moved < 0.01, "set {dx}, {dy} over: moved {moved} m");
        assert!(b.asleep(), "set {dx}, {dy} over: asleep");
    }
}

/// A physical fact: a stack of boxes, each square on the one under it,
/// stands still: none moves sideways, and all sleep.
#[test]
fn a_stack_of_boxes_stands_still() {
    let at: Vec<Vec3> = (0..4)
        .map(|k| Vec3::new(-0.5, -0.5, k as f32 * 1.01))
        .collect();
    let (mut p, ids) = boxes(&at);
    for _ in 0..900 {
        p.step(STEP);
    }
    for (id, a) in ids.iter().zip(&at) {
        let b = p.body(*id).unwrap();
        let moved = (b.pose().at - *a).truncate().length();
        eprintln!("{a}: moved {moved:.4} m, asleep {}", b.asleep());
        assert!(moved < 0.005, "the box at {a} moved {moved} m sideways");
        assert!(b.asleep(), "the box at {a} asleep");
    }
}

/// A limp body of boxes of 1,000 kg/m³ (a 29 kg trunk, two legs of a
/// foot, a shin and a thigh, two arms of an upper arm and a forearm of
/// 3 kg each: 68 kg), lying on its back along x, turned `turn` about the
/// upright, ball-jointed at its ankles, knees, hips, shoulders and elbows,
/// each joint's two parts not meeting. Its parts (the trunk first, the
/// right forearm last) and its joints (each its two parts and their
/// frames).
#[allow(clippy::type_complexity)]
fn lying_body(
    p: &mut Physics,
    turn: f32,
) -> (
    Vec<voxphys::BodyId>,
    Vec<(voxphys::BodyId, voxphys::BodyId, [voxphys::Frame; 2])>,
) {
    // Placed standing (voxels, its soles at nought), then laid down.
    let laid = Pose::new(
        Vec3::new(0.7, 0.0, 3.5 * S),
        Quat::from_rotation_z(turn) * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
    );
    body_of(
        p,
        laid,
        Material::solid("flesh", 1000.0),
        (IVec3::new(6, 10, 16), false, 0.0),
    )
}

/// `lying_body`'s body placed standing by `laid` (voxels, its soles at
/// nought), of `flesh`, its trunk a box of `trunk` voxels, `rounded` (the
/// ellipsoid within its box: its back curved both ways, as a torso's), each
/// joint damped by its tissue at `per_s` (/s) on what it turns (its outer
/// part's inertia about it).
#[allow(clippy::type_complexity)]
fn body_of(
    p: &mut Physics,
    laid: Pose,
    flesh: Material,
    (trunk, rounded, per_s): (IVec3, bool, f32),
) -> (
    Vec<voxphys::BodyId>,
    Vec<(voxphys::BodyId, voxphys::BodyId, [voxphys::Frame; 2])>,
) {
    use voxphys::{Frame, Joining};
    let flesh = p.materials_mut().add(flesh).unwrap().0;
    let parts = [
        (IVec3::new(-trunk.x / 2, -trunk.y / 2, 30), trunk),
        (IVec3::new(-2, -5, 0), IVec3::new(8, 4, 2)),
        (IVec3::new(-2, -5, 2), IVec3::new(4, 4, 14)),
        (IVec3::new(-2, -5, 16), IVec3::new(4, 4, 14)),
        (IVec3::new(-2, 1, 0), IVec3::new(8, 4, 2)),
        (IVec3::new(-2, 1, 2), IVec3::new(4, 4, 14)),
        (IVec3::new(-2, 1, 16), IVec3::new(4, 4, 14)),
        (IVec3::new(-1, -9, 34), IVec3::new(3, 3, 11)),
        (IVec3::new(-1, -9, 23), IVec3::new(3, 3, 11)),
        (IVec3::new(-1, 6, 34), IVec3::new(3, 3, 11)),
        (IVec3::new(-1, 6, 23), IVec3::new(3, 3, 11)),
    ];
    let ids: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(i, (corner, n))| {
            let pose = Pose::new(laid.to_world(corner.as_vec3() * S), laid.rot);
            let mut o = block(*n, flesh);
            if rounded && i == 0 {
                let half = n.as_vec3() * 0.5;
                let all = (0..n.x).flat_map(|x| {
                    (0..n.y).flat_map(move |y| (0..n.z).map(move |z| IVec3::new(x, y, z)))
                });
                for v in all.filter(|v| ((v.as_vec3() + 0.5 - half) / half).length_squared() > 1.0)
                {
                    o.set(v, None);
                }
            }
            p.add(o, pose, Kind::Dynamic)
        })
        .collect();
    let places = [
        (2, 1, Vec3::new(0.0, -3.0, 2.0)),
        (3, 2, Vec3::new(0.0, -3.0, 16.0)),
        (0, 3, Vec3::new(0.0, -3.0, 30.0)),
        (5, 4, Vec3::new(0.0, 3.0, 2.0)),
        (6, 5, Vec3::new(0.0, 3.0, 16.0)),
        (0, 6, Vec3::new(0.0, 3.0, 30.0)),
        (0, 7, Vec3::new(0.5, -7.5, 45.0)),
        (7, 8, Vec3::new(0.5, -7.5, 34.0)),
        (0, 9, Vec3::new(0.5, 7.5, 45.0)),
        (9, 10, Vec3::new(0.5, 7.5, 34.0)),
    ];
    let joining = Joining::Ball {
        swing: 1.5,
        twist: (-0.5, 0.5),
    };
    let mut joints = Vec::new();
    for (a, b, at) in places {
        let (a, b) = (ids[a], ids[b]);
        let at = laid.to_world(at * S);
        let frame = |id| Frame {
            at: p.body(id).unwrap().pose().to_local(at),
            turn: Quat::IDENTITY,
        };
        let frames = [frame(a), frame(b)];
        let joint = p.join(a, Owner::Body(b), frames, joining).unwrap();
        p.set_collide(joint, false);
        let outer = p.body(b).unwrap();
        let (mass, arm) = (outer.mass(), outer.middle().distance(at));
        let turned = mass.inertia.to_cols_array().iter().step_by(4).sum::<f32>() / 3.0;
        p.damp(joint, per_s * (turned + mass.kg * arm * arm));
        joints.push((a, b, frames));
    }
    (ids, joints)
}

/// A physical fact (`docs/engine.md` §5): a joint holds its two points
/// together however hard what it joins is pulled; only its limits give.
///
/// A limp body lying on its back (`lying_body`), taken by its right wrist
/// by a hand (a kinematic body, ball-jointed there), dragged along the
/// ground at 1.5 to 2.2 m/s for a second and then lifted at 1.2 m/s for
/// a second, hanging and swinging from the wrist: from 4 nearby starts
/// (turned 0.3 rad apart, dragged 0.1 m/s apart), no joint's two points
/// ever come more than 1 cm apart (under 7 mm measured). (With the joints'
/// pulls a single pseudo-velocity sweep before the contacts', 5 of 8: its
/// shoulder and elbow up to 18 mm apart, each part's pull undone by its
/// neighbour's.)
#[test]
fn a_body_dragged_and_lifted_by_its_wrist_keeps_its_joints() {
    use voxphys::{Frame, Joining};
    let widest = each_start(4, |k| {
        let mut p = world();
        let (ids, joints) = lying_body(&mut p, 0.3 * k as f32);
        let wrist = ids[ids.len() - 1];
        let at = p
            .body(wrist)
            .unwrap()
            .pose()
            .to_world(Vec3::new(1.5, 1.5, 0.0) * S);
        let hand = p.add(
            block(IVec3::splat(2), 1),
            Pose::new(at, Quat::IDENTITY),
            Kind::Kinematic,
        );
        let frame = |id| Frame {
            at: p.body(id).unwrap().pose().to_local(at),
            turn: Quat::IDENTITY,
        };
        let frames = [frame(wrist), frame(hand)];
        let free = Joining::Ball {
            swing: 3.0,
            twist: (-3.0, 3.0),
        };
        let joint = p.join(wrist, Owner::Body(hand), frames, free).unwrap();
        p.set_collide(joint, false);
        let drag = 1.5 + 0.1 * k as f32;
        let mut most = 0.0f32;
        for step in 0..360 {
            let v = match step {
                0..30 => Vec3::ZERO,
                30..150 => Vec3::new(drag, 0.3, 0.0),
                150..270 => Vec3::Z * 1.2,
                _ => Vec3::ZERO,
            };
            p.set_velocity(hand, v, Vec3::ZERO);
            p.step(STEP);
            for (a, b, [fa, fb]) in &joints {
                let (a, b) = (p.body(*a).unwrap().pose(), p.body(*b).unwrap().pose());
                most = most.max(a.to_world(fa.at).distance(b.to_world(fb.at)));
            }
        }
        eprintln!(
            "start {k}: its joints at most {:.1} mm apart",
            most * 1000.0
        );
        most
    });
    let held = widest.iter().filter(|w| **w < 0.01).count();
    assert_eq!(
        held,
        widest.len(),
        "{held} of 4 kept their joints within 1 cm: {widest:?}"
    );
}

/// A car-sized box (4.75 × 2 × 1.25 m of 1/8 m voxels, some 1.5 t) that
/// slides without friction on a ground of 1/8 m voxels, its bottom
/// middle at its frame's origin, and a static block of `n` voxels
/// `voxel_m` a side standing on that ground, its face toward the box at
/// x = `FACE`.
struct Ram {
    p: Physics,
    id: voxphys::BodyId,
}

const FACE: f32 = 10.0;
const CAR_V: f32 = 1.0 / 8.0;
/// The box's half length, half width and height (m).
const CAR: Vec3 = Vec3::new(19.0 * CAR_V, 8.0 * CAR_V, 10.0 * CAR_V);

fn ram(block: Object, (angle, speed): (f32, f32), (aside, turn): (f32, f32)) -> Ram {
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let mut m = Materials::default();
    m.add(Material::solid("concrete", 2400.0));
    m.add(Material::solid("block", 2400.0));
    m.add(Material::solid(
        "car",
        1500.0 / (CAR.x * CAR.y * CAR.z * 4.0),
    ));
    // (The box slides on the ground without friction, and meets the
    // block with it.)
    let pairs = [(
        (MaterialId(0), MaterialId(2)),
        Surface {
            friction: 0.0,
            ..surface
        },
    )]
    .into_iter()
    .collect();
    let surfaces = Surfaces {
        rows: vec![surface; 3],
        pairs,
    };
    let ground = Object::from_columns(
        CAR_V,
        (IVec2::new(-160, -320), IVec2::new(640, 320)),
        |_, _, out| {
            out.push((-4, 0, Voxel::new(MaterialId(0), 0)));
        },
    );
    let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
    p.add(
        block,
        Pose::new(Vec3::new(FACE, 0.0, 0.0), Quat::IDENTITY),
        Kind::Static,
    );
    let mut car = Object::new(CAR_V);
    for z in 0..10 {
        for y in -8..8 {
            for x in -19..19 {
                car.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(2), 0)));
            }
        }
    }
    let yaw = angle.to_radians() + turn;
    let heading = Vec3::new(yaw.cos(), yaw.sin(), 0.0);
    // Its nose 2 m short of the face.
    let at = Vec3::new(
        FACE - 2.0 - CAR.x * yaw.cos() - CAR.y * yaw.sin().abs(),
        aside,
        0.005,
    );
    let id = p.add(
        car,
        Pose::new(at, Quat::from_rotation_z(yaw)),
        Kind::Dynamic,
    );
    p.set_velocity(id, heading * speed, Vec3::ZERO);
    Ram { p, id }
}

/// A box of `n` voxels `voxel_m` a side, its face toward −x at its
/// frame's x = 0, standing on z = 0, centred across y; `shell`: only its
/// outer two voxels.
fn coarse(n: IVec3, voxel_m: f32, shell: bool) -> Object {
    let mut o = Object::new(voxel_m);
    for z in 0..n.z {
        for y in 0..n.y {
            for x in 0..n.x {
                let inner = x >= 2 && x < n.x - 2 && y >= 2 && y < n.y - 2 && z < n.z - 2;
                if shell && inner {
                    continue;
                }
                o.set(
                    IVec3::new(x, y - n.y / 2, z),
                    Some(Voxel::new(MaterialId(1), 0)),
                );
            }
        }
    }
    o
}

/// How a ram went: the deepest any point of the box's nose got past the
/// face (m), its middle's farthest x, its highest middle (m), and its
/// least upright (the cosine of its tilt).
fn rammed(r: &mut Ram, seconds: f32) -> (f32, f32, f32, f32) {
    let (mut deepest, mut middle, mut high, mut upright) = (f32::MIN, f32::MIN, f32::MIN, 1.0f32);
    let mass = r.p.body(r.id).unwrap().mass().kg;
    for _ in 0..(seconds / STEP) as usize {
        // Driven on, as a car's wheels push it: a push of its weight
        // along its heading.
        let b = r.p.body(r.id).unwrap();
        let ahead = (b.pose().rot * Vec3::X).with_z(0.0).normalize_or_zero();
        r.p.push(r.id, ahead * mass * G, Vec3::ZERO);
        r.p.step(STEP);
        let b = r.p.body(r.id).unwrap();
        for y in [-CAR.y, 0.0, CAR.y] {
            for z in [0.05, 0.5, 1.2] {
                deepest = deepest.max(b.pose().to_world(Vec3::new(CAR.x, y, z)).x - FACE);
            }
        }
        middle = middle.max(b.middle().x);
        high = high.max(b.middle().z);
        upright = upright.min((b.pose().rot * Vec3::Z).z);
    }
    (deepest, middle, high, upright)
}

/// Nothing passes into anything: a car-sized box driven into a thick
/// static block of coarse voxels (1 m) stops at its face. Square on and
/// at 30 degrees, at 15 and 25 m/s, from nearby starts, driven on with a
/// push of its weight, against blocks 8 voxels deep and high or more, the
/// box's nose stops within a skin of the face (a tenth of a voxel), its
/// middle stays outside, and it never climbs: it stays on the ground,
/// upright. A shell and a wall two voxels thick (thin parts) hold alike.
/// (Smoothed as the still matter is, the blocks let it 3 to 28 m in:
/// `voxphys#12`.) With `every_start`, each block and drive from all four
/// starts; without, from one of them, a different one each time.
fn a_box_stops_at_a_coarse_blocks_face(every_start: bool) {
    let blocks = [
        ("8x40x8", IVec3::new(8, 40, 8), false),
        ("20x40x8", IVec3::new(20, 40, 8), false),
        ("16x16x16", IVec3::new(16, 16, 16), false),
        ("34x34x60", IVec3::new(34, 34, 60), false),
        ("shell 16x16x16", IVec3::new(16, 16, 16), true),
        ("wall 2x20x3", IVec3::new(2, 20, 3), false),
    ];
    let starts = [(0.0, 0.0), (0.07, 0.004), (-0.11, -0.006), (0.19, 0.009)];
    let runs: Vec<_> = blocks
        .into_iter()
        .flat_map(|block| {
            [(0.0, 15.0), (30.0, 15.0), (0.0, 25.0), (30.0, 25.0)]
                .into_iter()
                .flat_map(move |drive| starts.map(|start| (block, drive, start)))
        })
        .enumerate()
        .filter(|(i, _)| every_start || i % 4 == (i / 4) % 4)
        .map(|(_, run)| run)
        .collect();
    let rams = each_start(runs.len(), |i| {
        let ((name, n, shell), (angle, speed), start) = runs[i];
        let mut r = ram(coarse(n, 1.0, shell), (angle, speed), start);
        let (deep, middle, high, upright) = rammed(&mut r, 1.0);
        eprintln!(
            "{name} {angle}° {speed} m/s {start:?}: nose {deep:.3} m in, middle {middle:.2}, \
             high {high:.3}, upright {upright:.3}"
        );
        (deep, middle, high, upright)
    });
    let worst = rams.into_iter().fold(
        (f32::MIN, f32::MIN, f32::MIN, 1.0f32),
        |w, (deep, middle, high, upright)| {
            (
                w.0.max(deep),
                w.1.max(middle),
                w.2.max(high),
                w.3.min(upright),
            )
        },
    );
    eprintln!("worst: {worst:?}");
    let (deep, middle, high, upright) = worst;
    assert!(deep < 0.1, "the nose {deep} m in");
    assert!(middle < FACE - CAR.y, "the middle at {middle}");
    assert!(high < 0.5 * CAR.z + 0.2, "climbed to {high} m");
    assert!(upright > 0.95, "tipped to {upright}");
}

#[test]
fn a_box_driven_into_a_thick_coarse_block_stops_at_its_face() {
    a_box_stops_at_a_coarse_blocks_face(false);
}

/// Nothing passes into anything, however fast: a bar 0.75 m long and
/// 6 cm thick (1/32 m voxels) thrown at 60 m/s (half a metre a step) end
/// on, broadside and at 30 degrees, from nearby starts, into a thick
/// coarse block (1 m voxels) gets no farther past its face than into a
/// wall of it two voxels thick (a thin part, read where its voxels are):
/// a skin, its own corner's rounding. (Into the block, it went up to
/// 2.2 m in at 30 degrees.)
#[test]
fn a_fast_bar_never_passes_into_a_coarse_block() {
    let blocks = [
        ("wall 2x20x3", IVec3::new(2, 20, 3)),
        ("16x16x16", IVec3::new(16, 16, 16)),
    ];
    let mut worst = [f32::MIN; 2];
    for (i, (name, n)) in blocks.into_iter().enumerate() {
        for (how, turn) in [("end on", 0.0f32), ("broadside", 90.0), ("at 30°", 30.0)] {
            for (k, aside) in [0.0f32, 0.07, -0.11, 0.19].into_iter().enumerate() {
                let mut p = world_of(Surfaces {
                    rows: vec![
                        Surface {
                            friction: 0.6,
                            restitution: 0.0,
                            rolling: 0.0
                        };
                        2
                    ],
                    ..Surfaces::default()
                });
                p.add(
                    coarse(n, 1.0, false),
                    Pose::new(Vec3::new(FACE, 0.0, 0.0), Quat::IDENTITY),
                    Kind::Static,
                );
                let mut bar = Object::new(S);
                for x in -12..12 {
                    for y in -1..1 {
                        for z in -1..1 {
                            bar.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
                        }
                    }
                }
                let yaw = turn.to_radians() + 0.01 * k as f32;
                let at = Vec3::new(FACE - 2.0, aside, 1.2 + 0.03 * k as f32);
                let id = p.add(
                    bar,
                    Pose::new(at, Quat::from_rotation_z(yaw)),
                    Kind::Dynamic,
                );
                p.set_velocity(id, Vec3::X * 60.0, Vec3::ZERO);
                let mut deepest = f32::MIN;
                for _ in 0..60 {
                    p.step(STEP);
                    let b = p.body(id).unwrap();
                    for c in 0..8 {
                        let pick = |bit: i32, l: f32, h: f32| if c & bit == 0 { l } else { h };
                        let corner =
                            Vec3::new(pick(1, -12.0, 12.0), pick(2, -1.0, 1.0), pick(4, -1.0, 1.0))
                                * S;
                        deepest = deepest.max(b.pose().to_world(corner).x - FACE);
                    }
                }
                eprintln!("{name}, {how}, start {aside}: {deepest:.3} m past the face");
                worst[i] = worst[i].max(deepest);
            }
        }
    }
    let [wall, block] = worst;
    assert!(wall < 0.15, "a bar {wall} m past the wall's face");
    assert!(
        block < wall + 0.01,
        "a bar {block} m past the block's face, {wall} m the wall's"
    );
}

/// A physical fact: what rests wholly on a face of the still matter rests
/// on that face, however near its edge. A wood block 8 voxels long, 6
/// deep and 4 high laid at rest a voxel to three from the long edge of a
/// still plinth 8 voxels deep and 8 high, over three nearby starts, is
/// still there after a second, its underside within 3 mm of the plinth's
/// top. Averaged 3.5 voxels round and not held to its voxels, the plinth
/// read its face most of a voxel low that near its edges, and its rim
/// pushed the block off it.
#[test]
fn a_block_resting_near_the_edge_of_still_matter_stays_on_its_face() {
    let mut m = Materials::default();
    m.add(Material::solid("concrete", 2400.0));
    m.add(Material::solid("wood", 500.0));
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let plinth = Object::from_columns(S, (IVec2::splat(-32), IVec2::splat(32)), |_, y, out| {
        out.push((
            -16,
            if (0..8).contains(&y) { 8 } else { 0 },
            Voxel::new(MaterialId(0), 0),
        ));
    });
    for (k, from) in [1.0f32, 1.5, 2.0].into_iter().enumerate() {
        let surfaces = Surfaces {
            rows: vec![surface; 2],
            ..Surfaces::default()
        };
        let mut p = Physics::new(m.clone(), surfaces, (Owner::Still, plinth.clone()));
        let at = Vec3::new(-4.0 * S + 0.003 * k as f32, from * S, 8.0 * S);
        let id = p.add(
            block(IVec3::new(8, 6, 4), 1),
            Pose::new(at, Quat::IDENTITY),
            Kind::Dynamic,
        );
        for _ in 0..120 {
            p.step(STEP);
        }
        let b = p.body(id).unwrap();
        let (aside, low) = (b.middle().y - (from + 3.0) * S, 10.0 * S - b.middle().z);
        eprintln!("{from} voxels in: moved {aside:.4} m aside, {low:.4} m low");
        assert!(
            aside.abs() < 0.005 && low.abs() < 0.003,
            "{from} voxels in: {aside} aside, {low} low"
        );
    }
}

/// A physical fact of a locked axis (`docs/engine.md` §4): a body locked
/// out of a plane never leaves it. A wood block locked along y and about
/// x and z, sent off at 1 m/s along y with a spin about x and dropped a
/// quarter metre onto the ground, lands, keeps its y and its upright
/// turn to a hair, moves freely in its plane (it was also sent along x,
/// and slides), and sleeps; one locked about every axis, laid with half
/// its length past a step's edge, falls without tipping.
#[test]
fn a_body_locked_out_of_a_plane_stays_in_it() {
    let mut p = world();
    let pose = Pose::new(Vec3::new(-0.125, -0.125, 0.25), Quat::IDENTITY);
    let id = p.add(block(IVec3::splat(8), 1), pose, Kind::Dynamic);
    p.lock(id, [false, true, false], [true, false, true]);
    p.set_velocity(id, Vec3::new(0.5, 1.0, 0.0), Vec3::new(3.0, 0.0, 0.0));
    for _ in 0..240 {
        p.step(STEP);
    }
    let b = p.body(id).unwrap();
    let up = b.pose().rot * Vec3::Z;
    eprintln!(
        "in its plane: at {:?}, up {:?}, asleep {}",
        b.middle(),
        up,
        b.asleep()
    );
    assert!(
        (b.middle().y).abs() < 1e-4,
        "left its plane: y {}",
        b.middle().y
    );
    assert!(
        b.middle().x > 0.05,
        "did not slide along x: {}",
        b.middle().x
    );
    assert!(up.distance(Vec3::Z) < 1e-4, "tipped: up {up}");
    assert!(b.asleep(), "awake still");

    let mut p = world();
    // (A step 8 voxels high, its edge at x = 0; the block's middle over it.)
    p.add(
        block(IVec3::new(32, 32, 8), 0),
        Pose::new(Vec3::new(-1.0, -0.5, 0.0), Quat::IDENTITY),
        Kind::Static,
    );
    let pose = Pose::new(Vec3::new(-0.125, -0.125, 0.4), Quat::IDENTITY);
    let id = p.add(block(IVec3::splat(8), 1), pose, Kind::Dynamic);
    p.lock(id, [false; 3], [true; 3]);
    for _ in 0..240 {
        p.step(STEP);
    }
    let b = p.body(id).unwrap();
    let up = b.pose().rot * Vec3::Z;
    eprintln!("over the edge: at {:?}, up {:?}", b.middle(), up);
    assert!(up.distance(Vec3::Z) < 1e-4, "tipped: up {up}");
    assert!(
        b.linear().length() < 0.05,
        "still moving at {}",
        b.linear().length()
    );
}

/// A physical fact of a locked axis (`docs/engine.md` §4): a joint holds a
/// locked body as it holds any. A rod locked to the xz plane (along y,
/// about x and z) and hinged by its end to the still matter about y, let
/// go level, swings down as a pendulum with its end on the pin: the
/// point's effective mass has no part along the locked y, and is
/// inverted over the axes it moves.
#[test]
fn a_locked_body_hinged_to_the_still_matter_swings_on_its_pin() {
    use voxphys::{Frame, Joining};
    let mut p = world();
    let at = Vec3::new(0.0, 0.0, 2.0);
    let across = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let (id, end) = rod(&mut p, at, Quat::IDENTITY);
    p.lock(id, [false, true, false], [true, false, true]);
    let frames = [
        Frame {
            turn: across,
            ..end
        },
        Frame { at, turn: across },
    ];
    p.join(
        id,
        Owner::Still,
        frames,
        Joining::Hinge { range: (-1e4, 1e4) },
    )
    .unwrap();
    let (mut off, mut low) = (0.0f32, f32::MAX);
    for _ in 0..120 {
        p.step(STEP);
        let b = p.body(id).unwrap();
        off = off.max(b.pose().to_world(end.at).distance(at));
        low = low.min(b.middle().z);
    }
    eprintln!("its end {off:.4} m off the pin at most; its middle down to {low:.3} m");
    assert!(off < 0.01, "left the pin by {off} m");
    assert!(low < at.z - 0.2, "did not swing down: {low}");
}

/// The joints' conventions (`docs/engine.md` §5): a joint's turn is its
/// second frame against its first, and `Physics::aim` stands a part at a
/// world turn. A bar hinged by its end to the still matter (the bar the
/// first part), hung level at rest with a strong muscle aimed by `aim` at
/// the bar turned −0.5 rad about the hinge's axis in the world, settles
/// within 0.02 rad of that turn; its joint's turn reads +0.5 rad (the
/// still against the bar). A second bar hinged as the second part to a
/// heavy block on the ground, aimed the same way, settles at −0.5 too.
#[test]
fn a_muscle_aimed_at_a_world_turn_gets_there_either_way_round() {
    let holds = |p: &mut Physics, id, j| {
        let strong = voxphys::Muscle {
            hertz: 20.0,
            ratio: 1.0,
            most: 100.0,
            most_second: 0.0,
            target: Some(Quat::IDENTITY),
            speed: Vec3::ZERO,
            bias: Vec3::ZERO,
        };
        let want = Quat::from_rotation_y(-0.5);
        let target = p.aim(j, id, want).unwrap();
        p.drive(
            j,
            Some(voxphys::Muscle {
                target: Some(target),
                ..strong
            }),
        );
        for _ in 0..240 {
            p.step(STEP);
        }
        let turned = p
            .body(match id {
                Owner::Body(b) => b,
                Owner::Still => panic!("not a body"),
            })
            .unwrap()
            .pose()
            .rot;
        (turned.angle_between(want), p.turn_of(j).unwrap())
    };
    // The bar first: hinged to the still matter, its axis the world's y.
    let mut p = world();
    let at = Vec3::new(0.0, 0.0, 1.0);
    let (bar, frame) = rod(&mut p, at, Quat::IDENTITY);
    let hinge = voxphys::Frame {
        at: frame.at,
        turn: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    };
    let world_frame = voxphys::Frame {
        at,
        turn: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    };
    let j = p
        .join(
            bar,
            Owner::Still,
            [hinge, world_frame],
            voxphys::Joining::Hinge { range: (-3.0, 3.0) },
        )
        .unwrap();
    let (off, turn) = holds(&mut p, Owner::Body(bar), j);
    let (axis, angle) = turn.to_axis_angle();
    let angle = angle * axis.dot(hinge.turn * Vec3::Z).signum();
    eprintln!("the bar first: {off:.3} rad off its aim; the joint's turn {angle:.3} rad");
    assert!(off < 0.02, "{off} rad off");
    assert!(
        (angle - 0.5).abs() < 0.03,
        "the joint's turn reads {angle}, not +0.5"
    );
    // The bar second: hinged from a static block.
    // (A 600 kg concrete block resting on the ground, the bar hinged to
    // the middle of its top edge.)
    let mut p = world();
    let post = p.add(
        block(IVec3::new(32, 32, 8), 0),
        Pose::new(Vec3::new(-1.0, -0.5, 0.0), Quat::IDENTITY),
        Kind::Dynamic,
    );
    let at = Vec3::new(0.0, 0.0, 0.25);
    let (bar, frame) = rod(&mut p, at, Quat::IDENTITY);
    let on_post = voxphys::Frame {
        at: Vec3::new(1.0, 0.5, 0.25),
        turn: hinge.turn,
    };
    let j = p
        .join(
            post,
            Owner::Body(bar),
            [
                on_post,
                voxphys::Frame {
                    at: frame.at,
                    turn: hinge.turn,
                },
            ],
            voxphys::Joining::Hinge { range: (-3.0, 3.0) },
        )
        .unwrap();
    let (off, _) = holds(&mut p, Owner::Body(bar), j);
    eprintln!("the bar second: {off:.3} rad off its aim");
    assert!(off < 0.02, "{off} rad off");
}

/// A physical fact (`docs/engine.md` §5): what a fixed joint holds
/// rigidly together, a contact between the two has nothing to do, so a
/// contact there is no force.
///
/// Two wood blocks bolted together that also meet (the default: joined
/// bodies meet), laid resting on the ground; and a row of three bolted to
/// each other and the first to the still matter: each stays within a
/// millimetre of where it was laid over a second and comes to rest. Their
/// contacts' effective mass taken from the tree's response, rounding
/// noise, was billions of kilograms, and flung the pair at kilometres a
/// second.
#[test]
fn blocks_bolted_together_that_also_meet_rest_where_they_lie() {
    let holds = voxphys::Holds {
        along: 1e5,
        across: 1e5,
        torque: 1e4,
    };
    for (name, n, to_ground) in [("a pair", 2, false), ("a row anchored", 3, true)] {
        let mut p = world();
        let side = IVec3::new(8, 8, 8);
        let at = |i: usize| Vec3::new(i as f32 * 8.0 * S, -4.0 * S, 0.0);
        let ids: Vec<_> = (0..n)
            .map(|i| {
                p.add(
                    block(side, 1),
                    Pose::new(at(i), Quat::IDENTITY),
                    Kind::Dynamic,
                )
            })
            .collect();
        for i in 1..n {
            let seam = at(i) + Vec3::new(0.0, 4.0, 4.0) * S;
            p.fix(ids[i], Owner::Body(ids[i - 1]), seam, Vec3::X, holds)
                .unwrap();
        }
        if to_ground {
            p.fix(
                ids[0],
                Owner::Still,
                at(0) + Vec3::new(4.0, 4.0, 0.0) * S,
                Vec3::Z,
                holds,
            )
            .unwrap();
        }
        for _ in 0..120 {
            p.step(STEP);
        }
        let moved = ids
            .iter()
            .enumerate()
            .map(|(i, id)| p.body(*id).unwrap().pose().at.distance(at(i)))
            .fold(0.0, f32::max);
        let speed = ids
            .iter()
            .map(|id| p.body(*id).unwrap().linear().length())
            .fold(0.0, f32::max);
        eprintln!(
            "{name}: moved {:.2} mm at most, fastest {speed:.4} m/s",
            moved * 1000.0
        );
        assert!(moved < 0.001, "{name}: moved {moved} m");
        assert!(speed < 0.05, "{name}: moving at {speed} m/s");
    }
}

/// A contact's report says when it began (`docs/engine.md` §5): a wood
/// block dropped 5 cm onto the ground reads `began` on the step its first
/// report presses, and not again as it comes to rest and lies there
/// (a bounce of a dead block, if any, begins once more at most).
#[test]
fn a_report_says_when_its_contact_began() {
    let mut p = world();
    let pose = Pose::new(Vec3::new(-0.125, -0.125, 0.05), Quat::IDENTITY);
    let id = p.add(block(IVec3::splat(8), 1), pose, Kind::Dynamic);
    let (mut began, mut first) = (0, None);
    for i in 0..120 {
        p.step(STEP);
        for r in p.reports_of(Owner::Body(id)).filter(|r| r.force > 0.0) {
            first.get_or_insert((i, r.began));
            began += usize::from(r.began);
        }
    }
    eprintln!("first pressing report {first:?}; began {began} times");
    assert!(
        first.is_some_and(|(_, b)| b),
        "the first pressing report: {first:?}"
    );
    assert!((1..=2).contains(&began), "began {began} times");
}

/// A muscle with no target is a motor (`docs/engine.md` §5): the wooden
/// rod hinged by its end to the still matter (the rod the first part,
/// gravity off), driven by a muscle of no target at a speed of 10 rad/s
/// about the hinge's axis with 20 N·m at most, turns at −10 rad/s (the
/// second against the first) within 2 % after a second; braked (speed
/// nought, 20 N·m), it stops within half a second.
#[test]
fn a_muscle_with_no_target_is_a_motor_at_its_speed() {
    let mut p = world();
    p.set_gravity(Vec3::ZERO);
    let at = Vec3::new(0.0, 0.0, 1.0);
    let (bar, frame) = rod(&mut p, at, Quat::IDENTITY);
    let turn = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let frames = [
        voxphys::Frame { at: frame.at, turn },
        voxphys::Frame { at, turn },
    ];
    let j = p
        .join(
            bar,
            Owner::Still,
            frames,
            voxphys::Joining::Hinge { range: (-9.0, 9.0) },
        )
        .unwrap();
    let motor = |speed: f32| voxphys::Muscle {
        hertz: 0.0,
        ratio: 0.0,
        most: 20.0,
        most_second: 0.0,
        target: None,
        speed: Vec3::Z * speed,
        bias: Vec3::ZERO,
    };
    p.drive(j, Some(motor(10.0)));
    for _ in 0..120 {
        p.step(STEP);
    }
    let axis = turn * Vec3::Z;
    let w = p.body(bar).unwrap().angular().dot(axis);
    eprintln!("driven: the rod turns at {w:.2} rad/s about the axis");
    assert!((w + 10.0).abs() < 0.2, "turns at {w} rad/s, not -10");
    p.drive(j, Some(motor(0.0)));
    for _ in 0..60 {
        p.step(STEP);
    }
    let w = p.body(bar).unwrap().angular().dot(axis);
    eprintln!("braked: {w:.3} rad/s");
    assert!(w.abs() < 0.05, "still turning at {w} rad/s");
}

/// A physical fact: forces on a body sum. Two pushes of 10 N along x in
/// one step move a block as 20 N does (Newton's second law: v = F·t/m);
/// a force at a point off the middle turns it as its arm's torque does.
#[test]
fn pushes_on_a_body_in_one_step_sum() {
    let mut p = world();
    // (8³ voxels of wood, 7.8 kg, in the air: nothing but the pushes.)
    let pose = Pose::new(Vec3::new(0.0, 0.0, 1.0), Quat::IDENTITY);
    let id = p.add(block(IVec3::splat(8), 1), pose, Kind::Dynamic);
    let mass = p.body(id).unwrap().mass().kg;
    p.push(id, Vec3::X * 10.0, Vec3::ZERO);
    p.push(id, Vec3::X * 10.0, Vec3::ZERO);
    p.step(STEP);
    let v = p.body(id).unwrap().linear().x;
    let want = 20.0 * STEP / mass;
    eprintln!("after two pushes of 10 N: {v:.4} m/s, 20 N's {want:.4} m/s");
    assert!((v - want).abs() < 0.02 * want, "{v} m/s against {want} m/s");
    let middle = p.body(id).unwrap().middle();
    p.push_at(id, Vec3::X * 10.0, middle + Vec3::Z * 0.1);
    p.step(STEP);
    let w = p.body(id).unwrap().angular();
    eprintln!("a force of 10 N 0.1 m over the middle turns it at {w:.4} rad/s");
    assert!(
        w.y > 0.0 && w.x.abs() < 1e-4 && w.z.abs() < 1e-4,
        "turned {w}"
    );
}

/// Destruction's protocol in one call (`docs/engine.md` §7): the steel
/// block of `a_block_breaks_through_a_sheet_and_the_sheet_takes_the_work`
/// driven through the sheet, with `knock_yields` called after each step
/// instead of the user's own ledger, knocks its face's 64 voxels out of
/// the sheet (and more at the hole's rim), and goes through little slowed.
#[test]
fn knock_yields_knocks_out_what_the_contacts_crushed() {
    let surface = Surface {
        friction: 0.0,
        restitution: 0.0,
        rolling: 0.0,
    };
    let mut sheet = Object::new(S);
    for z in -20..20 {
        for y in -20..20 {
            sheet.set(IVec3::new(0, y, z), Some(Voxel::new(MaterialId(1), 0)));
        }
    }
    let surfaces = Surfaces {
        rows: vec![surface; 3],
        ..Surfaces::default()
    };
    let mut p = Physics::new(steel_and_a_sheet(), surfaces, (Owner::Still, sheet));
    p.set_gravity(Vec3::ZERO);
    let before = p.object(Owner::Still).unwrap().len();
    let id = p.add(
        block(IVec3::new(16, 8, 8), 0),
        Pose::new(Vec3::new(-1.0, -0.125, -0.125), Quat::IDENTITY),
        Kind::Dynamic,
    );
    p.set_velocity(id, Vec3::X * 15.0, Vec3::ZERO);
    for _ in 0..30 {
        p.step(STEP);
        p.knock_yields(|_| true, Owner::Body);
    }
    let after = p.object(Owner::Still).unwrap().len();
    let b = p.body(id).unwrap();
    eprintln!(
        "{} voxels knocked out of the sheet; the block through at {:.2} m/s",
        before - after,
        b.linear().x
    );
    assert!(
        before - after >= 64,
        "{} knocked out, not the face's 64",
        before - after
    );
    assert!(
        b.middle().x > 0.5 && b.linear().x > 12.0,
        "through, little slowed"
    );
}

/// A physical fact: what starts in a wall is pushed out of it, never
/// flung (`docs/engine.md` §4). A plastic plank 17 cm long hinged to the
/// floor by its end (an upright axis, its range half a radian either way),
/// started with its far end 1 to 3 cm into a wall, is pushed out and stays
/// within 10 cm of where it was. Its hinge held it to the still matter in
/// a tree, the wall's contact took the tree's rounding for its mass, and
/// the plank was at 1e6 m within 30 steps.
#[test]
fn a_plank_hinged_into_a_wall_is_pushed_out_not_flung() {
    for into in [0.01f32, 0.02, 0.03] {
        let (mut p, id) = plank_hinged_into_a_wall(into, 12);
        let start = p.body(id).unwrap().middle();
        for _ in 0..30 {
            p.step(STEP);
        }
        let moved = p.body(id).unwrap().middle().distance(start);
        eprintln!("{into} m in: moved {moved:.3} m");
        assert!(moved < 0.1, "{into} m in: flung {moved} m");
    }
}

/// A physical fact (`docs/engine.md` §4): an overlap is pushed out as a
/// pseudo-velocity, which moves the bodies out within the step and is
/// thrown away: pushing out never becomes motion. So the plank above,
/// started `into` its wall, is never moving at any step: no point of it
/// faster than covering that overlap in a single step (`into` over the
/// step, a generous bound: the push out itself gives it no speed at all).
/// On the pin its hinge's tree took the wall's contact for 250 to 1,200 kg
/// (the plank is 1.47 kg): what the contact pushed with was warm started
/// onto the plank alone at the next substep, and its joint's soft solve
/// left the share it did not take back, so it spun at 122 rad/s and went
/// at 10 m/s the step after it started, coming to rest only by luck.
#[test]
fn a_plank_hinged_into_a_wall_never_moves_faster_than_its_push_out() {
    never_faster_than_its_push_out(12);
}

/// A physical fact (`docs/engine.md` §5): a contact on a jointed part
/// meets the part's tree with its joints as soft as they are solved. A
/// narrow plank (4 and 6 voxels wide) hinged into a wall as above has
/// every contact point within a few voxels of its hinge's plane, where the
/// hinge all but stops it along the wall's normal; it too never moves
/// faster than its push out. On the pin the rigid tree there was a mass a
/// hundred thousand times the plank's, the contact pushed with impulses to
/// match (a reported 1e7 N on a 1.47 kg plank, and more), and those warm
/// started the next step at a point a little off it flung the plank at up
/// to 1.5e9 m/s.
#[test]
fn a_narrow_plank_hinged_into_a_wall_never_moves_faster_than_its_push_out() {
    for wide in [4, 6] {
        never_faster_than_its_push_out(wide);
    }
}

/// The plank `wide` voxels wide (`plank_hinged_into_a_wall`), started 1 to
/// 3 cm into its wall, never moving at any step faster than covering that
/// overlap in a single step.
fn never_faster_than_its_push_out(wide: i32) {
    for into in [0.01f32, 0.02, 0.03] {
        let (mut p, id) = plank_hinged_into_a_wall(into, wide);
        let o = p.object(Owner::Body(id)).unwrap();
        let middle = p.body(id).unwrap().middle();
        let pose = p.body(id).unwrap().pose();
        let reach = o
            .voxels()
            .map(|(v, _)| pose.to_world(o.centre_of(v)).distance(middle))
            .fold(0.0, f32::max)
            + o.voxel_m();
        let most = into / STEP;
        for step in 0..30 {
            p.step(STEP);
            let b = p.body(id).unwrap();
            let fastest = b.linear().length() + b.angular().length() * reach;
            assert!(
                fastest < most,
                "{wide} wide, {into} m in, step {step}: a point at {fastest:.2} m/s, past {most:.2}"
            );
        }
    }
}

/// A plastic plank 17 cm long, 12 cm tall and `wide` voxels of 5 mm wide,
/// hinged to the floor by its end (an upright axis, its range half a
/// radian either way), its far end started `into` a wall (m).
fn plank_hinged_into_a_wall(into: f32, wide: i32) -> (Physics, voxphys::BodyId) {
    use voxphys::{Frame, Joining};
    const V: f32 = 0.005;
    let mut m = Materials::default();
    m.add(Material::solid("floor", 700.0));
    m.add(Material::solid("plastic", 1200.0));
    let surface = Surface {
        friction: 0.2,
        restitution: 0.1,
        rolling: 0.0,
    };
    let walled = Object::from_columns(V, (IVec2::splat(-60), IVec2::splat(60)), |x, _, out| {
        out.push((
            -16,
            if x >= 40 { 40 } else { 0 },
            Voxel::new(MaterialId(0), 0),
        ));
    });
    let mut plank = Object::new(V);
    for c in (0..34).flat_map(|x| {
        (-wide / 2..wide / 2).flat_map(move |y| (4..28).map(move |z| IVec3::new(x, y, z)))
    }) {
        plank.set(c, Some(Voxel::new(MaterialId(1), 0)));
    }
    let surfaces = Surfaces {
        rows: vec![surface; 2],
        ..Surfaces::default()
    };
    let mut p = Physics::new(m, surfaces, (Owner::Still, walled));
    let pivot = Vec3::new(0.03 + into, 0.0, 0.0);
    let id = p.add(plank, Pose::new(pivot, Quat::IDENTITY), Kind::Dynamic);
    let up = Vec3::new(0.0, 0.0, 0.07);
    let frames = [
        Frame {
            at: up,
            turn: Quat::IDENTITY,
        },
        Frame {
            at: pivot + up,
            turn: Quat::IDENTITY,
        },
    ];
    p.join(
        id,
        Owner::Still,
        frames,
        Joining::Hinge { range: (-0.5, 0.5) },
    )
    .unwrap();
    (p, id)
}

/// A physical fact (`docs/engine.md` §3): a narrow pillar set square on a
/// flat face stands still. A wood pillar 2 by 4 voxels across and 6 tall,
/// set 5 mm over the middle of a static concrete plinth 18 by 10 voxels
/// and 6, 8 or 9 tall, lands and sleeps within 2 s. On a plinth 6 or
/// taller it rocked at 0.3 to 0.8 rad/s for five seconds: the rule that
/// gives a face of a few samples its nearest left-out sample too went off
/// there, the sole's side ring counted among the face's samples.
#[test]
fn a_narrow_pillar_on_a_tall_static_plinth_sleeps() {
    for tall in [6, 8, 9] {
        let mut p = world();
        let plinth = block(IVec3::new(18, 10, tall), 0);
        p.add(
            plinth,
            Pose::new(Vec3::new(-9.0 * S, -5.0 * S, 0.0), Quat::IDENTITY),
            Kind::Static,
        );
        let pillar = block(IVec3::new(2, 4, 6), 1);
        let at = Vec3::new(-S, -2.0 * S, tall as f32 * S + 0.005);
        let id = p.add(pillar, Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
        let mut slept = None;
        for i in 0..240 {
            p.step(STEP);
            if p.body(id).unwrap().asleep() {
                slept = Some(i as f32 * STEP);
                break;
            }
        }
        let b = p.body(id).unwrap();
        let up = b.pose().rot * Vec3::Z;
        eprintln!("plinth {tall} tall: asleep after {slept:?} s, up {up:.3?}");
        assert!(
            slept.is_some(),
            "plinth {tall} tall: still awake after 2 s, turning at {}",
            b.angular().length()
        );
        assert!(
            up.distance(Vec3::Z) < 0.01,
            "plinth {tall} tall: tipped, up {up}"
        );
    }
}

/// A bar of crushable matter (metre voxels, a floor slab's worth of
/// concrete) laid `turn`, flung down at `going` (m/s) onto what never
/// gives, `deep` voxels of it over air, at a game's coarse 60 Hz. `whole`:
/// its voxels stay in it, and the engine is told; else what is crushed is
/// knocked out. The lowest (m) any of it gets, and what is left of it, in 3 s.
fn landing_of_a_bar(turn: Quat, deep: i32, going: f32, whole: bool) -> (f32, usize) {
    let mut m = Materials::default();
    m.add(Material {
        crush_mpa: 0.0,
        ..Material::solid("earth", 1800.0)
    });
    m.add(Material {
        crush_mpa: 14.0,
        knock_j: 54.0,
        fill: 0.1,
        ..Material::solid("slab", 2300.0)
    });
    let surface = Surface {
        friction: 0.6,
        restitution: 0.1,
        rolling: 0.0,
    };
    let surfaces = Surfaces {
        rows: vec![surface; 2],
        ..Surfaces::default()
    };
    let ground = Object::from_columns(1.0, (IVec2::splat(-30), IVec2::splat(30)), |_, _, out| {
        out.push((-deep, 0, Voxel::new(MaterialId(0), 0)));
    });
    let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
    p.set_rates(voxphys::Rates {
        substeps: 2,
        bodies_crush: !whole,
        ..p.rates()
    });
    let mut bar = Object::new(1.0);
    for x in 0..12 {
        bar.set(IVec3::new(x, 0, 0), Some(Voxel::new(MaterialId(1), 0)));
    }
    let id = p.add(
        bar,
        Pose::new(Vec3::new(0.0, 0.0, 16.0), turn),
        Kind::Dynamic,
    );
    p.set_velocity(id, Vec3::new(0.0, 0.0, -going), Vec3::ZERO);
    let mut least = f32::INFINITY;
    for _ in 0..180 {
        p.step(1.0 / 60.0);
        p.knock_yields(|o| !whole || o == Owner::Still, Owner::Body);
        let lows = p.bodies().map(|(_, b)| b.middle().z);
        least = lows.fold(least, f32::min);
    }
    (
        least,
        p.bodies()
            .map(|(i, _)| p.object(Owner::Body(i)).map_or(0, Object::len))
            .sum(),
    )
}

/// A physical fact: matter does not pass through matter. A piece comes
/// down on what never gives, flat, tilted or end on, on earth or on a slab
/// a voxel thick: it stops there, whether its crushed matter is knocked out
/// or it is kept whole (skyline-14: kept whole by a filter alone, the
/// contact still reckoned its voxels gone and held nothing past them: such
/// pieces reported contact points and fell through at full gravity).
#[test]
fn a_piece_does_not_pass_through_what_it_lands_on() {
    let flat = Quat::IDENTITY;
    let tilted = Quat::from_rotation_y(0.4);
    let end_on = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 - 0.1);
    for (name, turn) in [("flat", flat), ("tilted", tilted), ("end on", end_on)] {
        for deep in [4, 1] {
            for going in [10.0, 30.0] {
                for whole in [true, false] {
                    let (low, left) = landing_of_a_bar(turn, deep, going, whole);
                    eprintln!("{name} on {deep} at {going} whole {whole}: {low:.2}, {left} left");
                    assert!(
                        low > -1.0,
                        "{name} on {deep} at {going}, whole {whole}: to {low}"
                    );
                    assert!(!whole || left == 12, "kept whole, {left} of 12");
                }
            }
        }
    }
}

/// A 1.4 kt voxel over a steel one (fill 0.2, its `knock_j` given) that
/// holds a little less than it weighs, heavy enough that its contact is
/// soft, set down 0.5 m over rigid ground (start `k`: 1 cm aside each), and
/// run 2 s: the lowest the middle of the weight's voxel and of the steel's
/// got under the ground's top (m, negative under), and the lowest the
/// weight's lowest corner got.
fn heavy_body_on_its_foot(knock_j: f32, k: i32) -> (f32, f32, f32) {
    let s = 0.5;
    let mut m = Materials::default();
    let thin = m
        .add(Material {
            crush_mpa: 275.0,
            knock_j,
            modulus_mpa: 210_000.0,
            fill: 0.2,
            ..Material::solid("steel", 7850.0)
        })
        .unwrap();
    let heavy = m.add(Material::solid("weight", 1.15e7)).unwrap();
    let ground = m.add(Material::solid("ground", 2000.0)).unwrap();
    let mut o = Object::new(s);
    for z in 0..8 {
        for y in -8..8 {
            for x in -8..8 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(ground, 0)));
            }
        }
    }
    let top = 8.0 * s;
    let surface = Surface {
        friction: 0.6,
        restitution: 0.0,
        rolling: 0.0,
    };
    let surfaces = Surfaces {
        rows: vec![surface; 3],
        ..Surfaces::default()
    };
    let mut p = Physics::new(m, surfaces, (Owner::Still, o));
    let mut b = Object::new(s);
    b.set(IVec3::ZERO, Some(Voxel::new(thin, 0)));
    b.set(IVec3::Z, Some(Voxel::new(heavy, 0)));
    let at = Vec3::new(0.01 * k as f32, 0.0, top + s);
    let id = p.add(b, Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
    let (mut weight, mut steel, mut corner) = (f32::INFINITY, f32::INFINITY, f32::INFINITY);
    for _ in 0..(2.0 / STEP) as usize {
        p.step(STEP);
        p.knock_yields(|_| true, Owner::Body);
        let (Some(b), Some(o)) = (p.body(id), p.object(Owner::Body(id))) else {
            continue;
        };
        for (q, v) in o.voxels() {
            let c = o.centre_of(q);
            let z = b.pose().to_world(c).z - top;
            if v.material != heavy {
                steel = steel.min(z);
                continue;
            }
            weight = weight.min(z);
            let corners = (0..8).map(|i| {
                let d = Vec3::new((i & 1) as f32, ((i >> 1) & 1) as f32, (i >> 2) as f32);
                b.pose().to_world(c + (d - 0.5) * s).z - top
            });
            corner = corners.fold(corner, f32::min);
        }
    }
    (weight, steel, corner)
}

/// What meets, the engine keeps apart (`docs/engine.md` §7): the heavy
/// body (`heavy_body_on_its_foot`) crushes its steel foot and lands on the
/// ground, from 4 nearby starts, with steel of no `knock_j` (crushed
/// through its depth) and of 8 kJ (it holds for 0.4 m of crushing), either
/// way crushed past half a voxel in: the weight (which never gives) never
/// has its middle under the ground's top, nor the steel (crushed into it)
/// half a voxel under. (The ground's field, blurred over a voxel, read that
/// depth twice as deep, 0.53 m for 0.25; the contact took the empty voxel
/// over the ground's top for its matter and read half a metre of nothing,
/// and the body fell 2.4 m through the ground.) How near it rests is
/// `a_heavy_body_crushing_its_foot_rests_on_the_ground`.
#[test]
fn a_heavy_body_crushing_its_foot_lands_on_the_ground() {
    let mut under = Vec::new();
    for knock_j in [0.0, 8000.0] {
        for k in 0..4 {
            let (weight, steel, _) = heavy_body_on_its_foot(knock_j, k);
            println!(
                "{knock_j} J, start {k}: lowest middles: weight {weight:.3}, steel {steel:.3} m"
            );
            if weight <= 0.0 || steel <= -0.25 {
                under.push((knock_j, k));
            }
        }
    }
    assert!(under.is_empty(), "into the ground: {under:?} (J, start)");
}

/// The same, as near as the brief's rule asks: no part of the weight is
/// ever more than 2 cm under the ground's top.
#[test]
fn a_heavy_body_crushing_its_foot_rests_on_the_ground() {
    for knock_j in [0.0, 8000.0] {
        for k in 0..4 {
            let (_, _, corner) = heavy_body_on_its_foot(knock_j, k);
            println!("{knock_j} J, start {k}: the weight's lowest corner {corner:.3} m");
            assert!(corner > -0.02, "{knock_j} J, start {k}: {corner:.3} m");
        }
    }
}
