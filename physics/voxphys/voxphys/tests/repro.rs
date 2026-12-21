//! What the small games once built on the engine (billiards, brawler,
//! bridge, factory, mining, pinball, platformer, racer, siege, tower) met,
//! each as a plain scene with no game code: the faults they found, and the
//! physical facts they stood on that no other engine test holds. A fault
//! still open is `#[ignore = "open: cause <n> ..."]`; run those with
//! `cargo test --release -p voxphys --test repro -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use glam::{IVec2, IVec3, Quat, Vec3};
use voxphys::{BodyId, Frame, Holds, Joining, JointId, Kind, Owner, Surface, Surfaces};
use voxphys::matter::{Material, MaterialId, Materials, Object, Pose, Voxel};

type Physics = voxphys::Physics<Owner>;
const STEP: f32 = 1.0 / 120.0;

fn surface(friction: f32, restitution: f32) -> Surface {
    Surface {
        friction,
        restitution,
        rolling: 0.0,
    }
}

/// A box of `n` voxels of `voxel_m` of material `m`, its corner at nought.
fn block(n: IVec3, voxel_m: f32, m: MaterialId) -> Object {
    let mut o = Object::new(voxel_m);
    for z in 0..n.z {
        for y in 0..n.y {
            for x in 0..n.x {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(m, 0)));
            }
        }
    }
    o
}

// ---- A sled onto a deck of plates (met in the bridge game) ----

/// How a deck of two 1 m plates of `thick` voxels (0.05 m) is laid between two
/// banks of still ground (tops flush at 0.1 m).
struct Deck {
    thick: i32,
    /// A static slab under the left bank and the deck's first 0.2 m.
    apron: bool,
    /// Plates dynamic and hung on the still matter by a fixed joint that holds
    /// this much (N, N, N m); None: static plates.
    hung: Option<f32>,
}

/// Where a sled (a block 0.6 x 0.5 x 0.3 m of 0.05 m voxels, 90 kg) ends 4 s
/// after being sent at 2 m/s from `back` (m) towards the deck (whose far end
/// is at 2 m); friction 0.05 would coast it to about 2.6 m.
fn slide(deck: &Deck, back: f32) -> f32 {
    let mut m = Materials::default();
    m.add(Material::solid("plate", 1000.0));
    m.add(Material::solid("sled", 1000.0));
    let ground = Object::from_columns(
        0.1,
        (IVec2::new(-100, -100), IVec2::new(120, 100)),
        |x, _, out| {
            if !(0..20).contains(&x) {
                out.push((-16, 1, Voxel::new(MaterialId(1), 0)));
            }
        },
    );
    let surfaces = Surfaces {
        rows: vec![surface(0.05, 0.0); 2],
        ..Surfaces::default()
    };
    let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
    let slab = |from: i32, to: i32| {
        let mut o = Object::new(0.05);
        for z in (2 - deck.thick)..2 {
            for y in 0..20 {
                for x in from..to {
                    o.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
                }
            }
        }
        o
    };
    if deck.apron {
        p.add(
            slab(-20, 4),
            Pose::new(Vec3::new(0.0, -0.5, 0.0), Quat::IDENTITY),
            Kind::Static,
        );
    }
    for i in 0..2 {
        let x0 = i as f32;
        let at = Pose::new(Vec3::new(x0, -0.5, 0.0), Quat::IDENTITY);
        match deck.hung {
            Some(hold) => {
                let id = p.add(slab(0, 20), at, Kind::Dynamic);
                let holds = Holds {
                    along: hold,
                    across: hold,
                    torque: hold,
                };
                p.fix(
                    id,
                    Owner::Still,
                    Vec3::new(x0 + 0.5, 0.0, 0.05),
                    Vec3::X,
                    holds,
                );
            }
            None => {
                p.add(slab(0, 20), at, Kind::Static);
            }
        }
    }
    let sled = block(IVec3::new(12, 10, 6), 0.05, MaterialId(1));
    let s = p.add(
        sled,
        Pose::new(Vec3::new(back, -0.25, 0.1), Quat::IDENTITY),
        Kind::Dynamic,
    );
    p.set_velocity(s, Vec3::X * 2.0, Vec3::ZERO);
    for _ in 0..(4.0 / STEP) as usize {
        p.step(STEP);
    }
    p.body(s).unwrap().middle().x
}

const STARTS: [f32; 3] = [-1.6, -1.5, -1.4];

/// A sled sliding at 2 m/s from the still ground onto a static plate laid flush
/// with it gets across (friction 0.05 coasts it to about 2.6 m); on the pin it
/// stops dead at the seam (its middle at x = -0.28 m), for 2 and for 4 voxels
/// of thickness, at every start.
#[test]
fn a_sled_is_not_stopped_at_the_seam_of_a_flush_static_plate() {
    for back in STARTS {
        let deck = Deck {
            thick: 4,
            apron: false,
            hung: None,
        };
        let x = slide(&deck, back);
        assert!(
            x > 1.5,
            "from {back}: the sled ended at x = {x:.2} m, short of the deck"
        );
    }
}

/// Control: with a static apron under the last 0.8 m of the bank and the first
/// 0.2 m of the deck, and the plates hung, the sled gets across.
#[test]
fn control_an_apron_lets_the_sled_across() {
    for back in STARTS {
        let deck = Deck {
            thick: 4,
            apron: true,
            hung: Some(1e9),
        };
        let x = slide(&deck, back);
        assert!(x > 1.5, "from {back}: ended at {x}");
    }
}

/// The same deck, its plates dynamic and each hung on the still matter by a
/// fixed joint holding 100 kN, keeps the sled in the world (on the pin it was
/// flung to x = -1e6 .. -1e10 m within 4 s).
#[test]
fn a_sled_on_plates_hung_by_fixed_joints_stays_in_the_world() {
    for back in STARTS {
        let deck = Deck {
            thick: 4,
            apron: false,
            hung: Some(1e5),
        };
        let x = slide(&deck, back);
        assert!(
            x.is_finite() && x.abs() < 100.0,
            "from {back}: the sled ended at x = {x} m"
        );
    }
}

// ---- What is laid flush beside another, and what is not (the seam's rule) ----

/// Two materials of 1000 kg/m³ and friction 0.6, and still matter of
/// `voxel` (m) whose columns `top` gives (in voxels, from -4 up; none:
/// no column).
fn flush_world(voxel: f32, top: impl Fn(i32, i32) -> Option<i32> + Sync) -> Physics {
    let mut m = Materials::default();
    m.add(Material::solid("rock", 1000.0));
    m.add(Material::solid("wood", 1000.0));
    let still = Object::from_columns(voxel, (IVec2::splat(-16), IVec2::splat(16)), |x, y, out| {
        if let Some(top) = top(x, y) {
            out.push((-4, top, Voxel::new(MaterialId(0), 0)));
        }
    });
    let surfaces = Surfaces {
        rows: vec![surface(0.6, 0.0); 2],
        ..Surfaces::default()
    };
    Physics::new(m, surfaces, (Owner::Still, still))
}

/// On ground of metre voxels, a crate 0.2 m a side with a taller one (0.6
/// m) laid flush beside it, both on the one voxel of ground: the small one
/// rests on the ground within the slop. The taller crate covers the ground
/// only under itself (the small one lost all its ground there and sank).
#[test]
fn a_small_crate_beside_a_tall_one_rests_on_ground_of_metre_voxels() {
    let mut p = flush_world(1.0, |_, _| Some(0));
    let small = p.add(
        block(IVec3::splat(4), 0.05, MaterialId(1)),
        Pose::new(Vec3::new(0.02, 0.3, 0.0), Quat::IDENTITY),
        Kind::Dynamic,
    );
    p.add(
        block(IVec3::splat(6), 0.1, MaterialId(1)),
        Pose::new(Vec3::new(0.22, 0.1, 0.0), Quat::IDENTITY),
        Kind::Dynamic,
    );
    let mut lowest = f32::INFINITY;
    for _ in 0..120 {
        p.step(STEP);
        lowest = lowest.min(p.body(small).unwrap().middle().z);
    }
    assert!(
        lowest > 0.1 - 0.006,
        "the small crate's middle sank to {lowest:.4} m (resting, 0.1)"
    );
}

/// On ground of metre voxels, under a static slab whose underside is 0.1
/// m over the ground, a crate 8 cm a side: it rests on the ground within
/// the slop. What is across a gap does not cover a face (the slab, a
/// quarter of the ground's voxel over it, was taken to cover the ground's
/// top there, and the crate lost its ground and sank).
#[test]
fn a_crate_under_a_slab_rests_on_the_ground() {
    let mut p = flush_world(1.0, |_, _| Some(0));
    p.add(
        block(IVec3::new(40, 40, 8), 0.05, MaterialId(0)),
        Pose::new(Vec3::new(-1.0, -1.0, 0.1), Quat::IDENTITY),
        Kind::Static,
    );
    let id = p.add(
        block(IVec3::splat(4), 0.02, MaterialId(1)),
        Pose::new(Vec3::new(0.3, 0.3, 0.0005), Quat::IDENTITY),
        Kind::Dynamic,
    );
    let mut lowest = f32::INFINITY;
    for _ in 0..120 {
        p.step(STEP);
        lowest = lowest.min(p.body(id).unwrap().middle().z);
    }
    assert!(
        lowest > 0.04 - 0.006,
        "the crate's middle sank to {lowest:.4} m (resting, 0.04)"
    );
}

/// Ground of metre voxels four columns round, with a step a voxel high
/// over x < 0; a plank 0.8 m thick (0.1 m voxels, dynamic) laid flush
/// against the step's face, its top 0.2 m under the step's top; and on it
/// `body`, let go at `at`. How high `body`'s middle goes over 1 to 3 s.
fn on_a_plank_below_a_step(body: Object, at: Vec3) -> f32 {
    let mut p = flush_world(1.0, |x, y| {
        (x.abs().max(y.abs()) <= 4).then_some(if x < 0 { 1 } else { 0 })
    });
    p.add(
        block(IVec3::new(20, 20, 8), 0.1, MaterialId(0)),
        Pose::new(Vec3::new(0.0, -1.0, 0.0), Quat::IDENTITY),
        Kind::Dynamic,
    );
    let id = p.add(body, Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
    let mut high = f32::NEG_INFINITY;
    for i in 0..360 {
        p.step(STEP);
        if i >= 120 {
            high = high.max(p.body(id).unwrap().middle().z);
        }
    }
    high
}

/// What rests on a plank laid against a step, its top under the step's,
/// rests on the plank, not on a shelf at the step's height: the plank
/// covers the step's face only up to its own top, so a touch with the step
/// is never read off the step's top run on as a plane over the plank. A
/// block of eight 0.5 m voxels a few centimetres out from the step and a
/// ball (0.3 m round, 0.1 m voxels) half a voxel out, each let go 5 cm
/// over the plank from nearby starts: its middle never goes more than the
/// slop (5 mm) over where the same body rests on the same plank a metre
/// from the step.
#[test]
fn what_rests_on_a_plank_below_a_step_rests_on_the_plank() {
    let ball = || {
        let mut o = Object::new(0.1);
        for x in -3..3 {
            for y in -3..3 {
                for z in -3..3 {
                    let v = IVec3::new(x, y, z);
                    if o.centre_of(v).length() <= 0.3 {
                        o.set(v, Some(Voxel::new(MaterialId(1), 0)));
                    }
                }
            }
        }
        o
    };
    let cube = || block(IVec3::splat(2), 0.5, MaterialId(1));
    let block_rests = on_a_plank_below_a_step(cube(), Vec3::new(0.9, -0.5, 0.85));
    let ball_rests = on_a_plank_below_a_step(ball(), Vec3::new(1.5, 0.0, 1.15));
    let mut off = Vec::new();
    for (k, x) in [0.025f32, 0.03, 0.04, 0.05].into_iter().enumerate() {
        let at = Vec3::new(x, -0.5 + 0.01 * k as f32, 0.85);
        let high = on_a_plank_below_a_step(cube(), at);
        if high > block_rests + 0.005 {
            off.push(("block", x, high - block_rests));
        }
    }
    for x in [0.5f32, 0.52, 0.55] {
        let high = on_a_plank_below_a_step(ball(), Vec3::new(x, 0.0, 1.15));
        if high > ball_rests + 0.005 {
            off.push(("ball", x, high - ball_rests));
        }
    }
    assert!(
        off.is_empty(),
        "over where it rests on the plank (body, x, m): {off:?}"
    );
}

// ---- A hinged plank and a chipped pane (met in the pinball game) ----

/// The pinball table's voxel (m).
const PIN: f32 = 0.005;

/// A floor with a wall block on it, and a plank hinged to the floor by its
/// end (axis z), put `into` m into the wall.
fn plank_hinged_into_wall(into: f32, range: (f32, f32)) -> (Physics, BodyId) {
    let mut m = Materials::default();
    m.add(Material::solid("floor", 700.0));
    m.add(Material::solid("plastic", 1200.0));
    let n = (1.0 / PIN) as i32;
    let wall_x0 = (0.20 / PIN) as i32;
    let floor = Object::from_columns(PIN, (IVec2::splat(-n), IVec2::splat(n)), |x, _, out| {
        out.push((-16, 0, Voxel::new(MaterialId(0), 0)));
        if x >= wall_x0 {
            out.push((0, 40, Voxel::new(MaterialId(0), 0)));
        }
    });
    let surfaces = Surfaces {
        rows: vec![surface(0.2, 0.1); 2],
        ..Surfaces::default()
    };
    let mut p = Physics::new(m, surfaces, (Owner::Still, floor));
    let mut plank = Object::new(PIN);
    for x in 0..((0.17 / PIN) as i32) {
        for y in -6..6 {
            for z in 4..28 {
                plank.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(1), 0)));
            }
        }
    }
    // The pivot is at x = 0.03 + into: the plank's far end `into` in the wall.
    let pivot = Vec3::new(0.03 + into, 0.0, 0.0);
    let id = p.add(plank, Pose::new(pivot, Quat::IDENTITY), Kind::Dynamic);
    let axis = Vec3::new(0.0, 0.0, 0.07);
    let frames = [
        Frame {
            at: axis,
            turn: Quat::IDENTITY,
        },
        Frame {
            at: pivot + axis,
            turn: Quat::IDENTITY,
        },
    ];
    p.join(id, Owner::Still, frames, Joining::Hinge { range })
        .unwrap();
    (p, id)
}

/// A plank hinged to the floor (range -0.5..0.5 rad, nothing else on it), its
/// far end in or a few millimetres from a wall, stays finite; on the pin it
/// blew up (a middle at 1e6 m within 30 steps).
#[test]
fn a_hinged_body_with_a_narrow_range_near_a_wall_stays_finite() {
    let mut bad = Vec::new();
    for into in [-0.02f32, -0.01, -0.006, -0.003, 0.0, 0.01, 0.03] {
        for range in [(-0.5f32, 0.5f32), (-3.0, 3.0)] {
            let (mut p, id) = plank_hinged_into_wall(into, range);
            for _ in 0..30 {
                p.step(STEP);
            }
            let b = p.body(id).unwrap();
            let fine = b.middle().is_finite() && b.linear().length() < 20.0;
            if !fine {
                bad.push((into, range));
            }
        }
    }
    assert!(bad.is_empty(), "blew up at (into m, range): {bad:?}");
}

/// The end of a glass pane after a ball chipped it in the game: 2 x 16 x
/// 12 voxels of 5 mm, as (x, y, z from, z to) runs; its first rows (y 0 and
/// 1, the bottom, nearest the ball) are bitten.
const CHIPPED_PANE: &str = "(0,0,2,4),(0,0,5,9),(0,0,10,14),(0,1,2,3),(0,1,11,14),(0,2,2,14),(0,3,2,14),(0,4,2,14),(0,5,2,14),(0,6,2,14),(0,7,2,14),(0,8,2,14),(0,9,2,14),(0,10,2,14),(0,11,2,14),(0,12,2,14),(0,13,2,14),(0,14,2,14),(0,15,2,14),(1,0,2,9),(1,0,10,14),(1,1,2,5),(1,1,9,14),(1,2,2,14),(1,3,2,14),(1,4,2,14),(1,5,2,14),(1,6,2,14),(1,7,2,14),(1,8,2,14),(1,9,2,14),(1,10,2,14),(1,11,2,14),(1,12,2,14),(1,13,2,14),(1,14,2,14),(1,15,2,14)";

/// A ball (7 cm, 14 voxels across) on a floor tipped 14 degrees (down is
/// -y), at rest against the end of a pane given as `runs` (a static body at
/// nought) on its downhill side, `overlap` m of the ball in the bite. How far
/// it has rolled away after 3 s.
fn ball_at_a_pane(overlap: f32, runs: &str) -> f32 {
    let mut m = Materials::default();
    m.add(Material::solid("floor", 700.0));
    m.add(Material::solid("glass", 2500.0));
    let surfaces = Surfaces {
        rows: vec![surface(0.12, 0.0); 2],
        ..Surfaces::default()
    };
    let n = (1.0 / PIN) as i32;
    let floor = Object::from_columns(PIN, (IVec2::splat(-n), IVec2::splat(n)), |_, _, out| {
        out.push((-16, 0, Voxel::new(MaterialId(0), 0)));
    });
    let mut p = Physics::new(m, surfaces, (Owner::Still, floor));
    p.set_gravity(Vec3::new(0.0, -2.4, -9.80665));
    let mut pane = Object::new(PIN);
    for run in runs.trim_matches(|c| c == '(' || c == ')').split("),(") {
        let v: Vec<i32> = run.split(',').map(|n| n.parse().unwrap()).collect();
        for z in v[2]..v[3] {
            pane.set(
                IVec3::new(v[0], v[1], z),
                Some(Voxel::new(MaterialId(1), 0)),
            );
        }
    }
    p.add(pane, Pose::IDENTITY, Kind::Static);
    let mut ball = Object::new(PIN);
    for z in 0..14 {
        for y in 0..14 {
            for x in 0..14 {
                let q = Vec3::new(x as f32, y as f32, z as f32) + Vec3::splat(0.5 - 7.0);
                if q.length() <= 7.0 {
                    ball.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(1), 0)));
                }
            }
        }
    }
    let centre = Vec3::new(0.0074, -0.035 + overlap, 0.0355);
    let id = p.add(
        ball,
        Pose::new(centre - Vec3::splat(0.035), Quat::IDENTITY),
        Kind::Dynamic,
    );
    for _ in 0..360 {
        p.step(STEP);
    }
    centre.y - p.body(id).unwrap().middle().y
}

/// A ball touching the bitten end of a static glass pane on its downhill side
/// rolls away down the 14 degree slope (as it does from the same pane whole);
/// in the game it stayed, asleep, for minutes.
#[test]
#[ignore = "open: cause 19 (a ball at rest against a bitten edge never rolls away)"]
fn a_ball_rolls_away_from_the_bitten_end_of_a_pane() {
    for overlap in [0.0f32, 0.003, 0.006, 0.01] {
        let moved = ball_at_a_pane(overlap, CHIPPED_PANE);
        assert!(moved > 0.2, "overlap {overlap}: moved only {moved} m");
    }
}

// ---- A crate on a slab (met in the platformer game) ----

/// The platformer's voxel (m).
const PLAT: f32 = 1.0 / 16.0;

/// A concrete slab of x in 0..64, y in `y0..y1` voxels, its top at nought.
fn slab_world(y0: i32, y1: i32) -> Physics {
    let mut m = Materials::default();
    m.add(Material::solid("concrete", 2400.0));
    m.add(Material::solid("wood", 500.0));
    let ground = Object::from_columns(
        PLAT,
        (IVec2::new(0, y0), IVec2::new(64, y1)),
        |_, _, out| out.push((-16, 0, Voxel::new(MaterialId(0), 0))),
    );
    let surfaces = Surfaces {
        rows: vec![surface(0.6, 0.0); 2],
        ..Surfaces::default()
    };
    Physics::new(m, surfaces, (Owner::Still, ground))
}

/// A wood crate 10 x 6 x 10 voxels, its corner at `at`.
fn crate_at(p: &mut Physics, at: Vec3) -> BodyId {
    let o = block(IVec3::new(10, 6, 10), PLAT, MaterialId(1));
    p.add(o, Pose::new(at, Quat::IDENTITY), Kind::Dynamic)
}

/// A wood crate dropped flat from 0.5 m onto the middle of a wide slab, a
/// scene symmetric in y, gets no sideways speed and no turn about x or z; on
/// the pin it got |vy| 0.40 m/s and |w| 1.2 rad/s.
#[test]
#[ignore = "open: cause 9 (a flat drop on a symmetric scene turns)"]
fn a_flat_drop_stays_in_its_plane() {
    let mut p = slab_world(-20, 26);
    let id = crate_at(&mut p, Vec3::new(1.5, 0.0, 0.5));
    let (mut vy, mut w) = (0.0f32, 0.0f32);
    for _ in 0..120 {
        p.step(STEP);
        let b = p.body(id).unwrap();
        vy = vy.max(b.linear().y.abs());
        w = w.max(b.angular().x.abs().max(b.angular().z.abs()));
    }
    assert!(vy < 0.05 && w < 0.1, "max |vy| {vy}, |w| {w}");
}

/// A crate resting wholly on a slab but two voxels in from its side edge stays
/// on it (the still matter's edge is rounded 3.5 voxels in, `docs/engine.md`
/// §3); on the pin it was pushed off and fell.
#[test]
fn a_crate_near_the_slab_edge_stays_put() {
    // The slab spans y in 0..10 voxels; the crate (6 deep) sits at 2..8.
    let mut p = slab_world(0, 10);
    let id = crate_at(&mut p, Vec3::new(1.5, 2.0 * PLAT, 0.0));
    for _ in 0..240 {
        p.step(STEP);
    }
    let z = p.body(id).unwrap().middle().z;
    assert!(z > 0.2, "fell to z {z}");
}

// ---- A rubber cylinder on concrete (met in the racer game) ----

/// A world of concrete of friction `friction`, and a rubber cylinder 0.15 m
/// round and 0.5 m wide (1/32 m voxels) lying across x at `at`, turned `turn`.
fn cylinder_on_the_flat(friction: f32, at: Vec3, turn: Quat) -> (Physics, BodyId) {
    let s = 1.0 / 32.0;
    let r = 0.15;
    let mut m = Materials::default();
    m.add(Material::solid("concrete", 2400.0));
    let rubber = Material {
        modulus_mpa: 3.0,
        poisson: 0.49,
        ..Material::solid("rubber", 1100.0)
    };
    let rubber = m.add(rubber).unwrap();
    let surfaces = Surfaces {
        rows: vec![surface(friction, 0.0); 2],
        ..Surfaces::default()
    };
    let ground = Object::from_columns(
        s,
        (IVec2::new(-64, -64), IVec2::new(512, 64)),
        |_, _, out| out.push((-16, 0, Voxel::new(MaterialId(0), 0))),
    );
    let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
    let mut o = Object::new(s);
    let n = (r / s).ceil() as i32 + 1;
    for x in -n..n {
        for y in -8..8 {
            for z in -n..n {
                let v = IVec3::new(x, y, z);
                let c = o.centre_of(v);
                if Vec3::new(c.x, 0.0, c.z).length() <= r {
                    o.set(v, Some(Voxel::new(rubber, 0)));
                }
            }
        }
    }
    let b = p.add(o, Pose::new(at, turn), Kind::Dynamic);
    (p, b)
}

/// Where nothing grips it (friction nought), a cylinder spinning on its axis
/// as it slides keeps its spin: the ground's push on a round body passes
/// through its axis. (A ball of the same matter keeps 0.97 of its spin over
/// 1.7 s; on the pin the cylinder's went from 13.3 rad/s to about nought
/// within a second.)
#[test]
#[ignore = "open: cause 7 (normal pushes turn a round body)"]
fn a_wheel_spins_on_where_nothing_grips_it() {
    for k in 0..3 {
        let at = Vec3::new(0.3 + 0.013 * k as f32, 0.02 * k as f32, 0.16);
        let (mut p, b) = cylinder_on_the_flat(0.0, at, Quat::from_rotation_y(0.1 * k as f32));
        let spin = 2.0 / 0.15;
        p.set_velocity(b, Vec3::X * 2.0, Vec3::Y * spin);
        for _ in 0..200 {
            p.step(STEP);
        }
        let kept = p.body(b).unwrap().angular().y / spin;
        assert!(
            kept >= 0.9,
            "start {k}: a wheel on ice kept {kept:.3} of its spin"
        );
    }
}

/// A cylinder rolls on as a ball of its radius and matter does (rubber 0.15 m
/// round on concrete, hysteresis nought, sent rolling at 2 m/s: a ball keeps
/// 0.98 of its energy over 2 s, `tests/physics.rs`) and rolls straight; on the
/// pin it kept 0.04 and drifted 11 cm sideways.
#[test]
#[ignore = "open: cause 7 (normal pushes turn a round body)"]
fn a_wheel_rolls_on_as_a_ball_does() {
    let r = 0.15;
    for k in 0..3 {
        let at = Vec3::new(0.3 + 0.013 * k as f32, 0.02 * k as f32, r + 0.01);
        let (mut p, b) = cylinder_on_the_flat(0.6, at, Quat::from_rotation_y(0.1 * k as f32));
        p.set_velocity(b, Vec3::X * 2.0, Vec3::Y * (2.0 / r));
        for _ in 0..12 {
            p.step(STEP);
        }
        let e0 = p.body(b).unwrap().energy();
        for _ in 0..240 {
            p.step(STEP);
        }
        let body = p.body(b).unwrap();
        let (e, drift) = (body.energy() / e0, body.middle().y - at.y);
        assert!(
            e >= 0.9,
            "start {k}: a wheel kept {e:.3} of its energy rolling 2 s"
        );
        assert!(
            drift.abs() < 0.02,
            "start {k}: rolling straight it drifted {drift:.3} m"
        );
    }
}

// ---- Bolted blocks and a post in a mine (met in the mining game) ----

/// The mine's still voxel (m) and its bodies' voxel.
const MINE: f32 = 0.125;
const MINE_BODY: f32 = 0.25;
const ROCK: MaterialId = MaterialId(0);
const SHALE: MaterialId = MaterialId(1);
const TIMBER: MaterialId = MaterialId(2);
/// The tunnel, in still voxels: across y 0..14 (1.75 m), the seam z 0..16
/// (2 m), its face at x 24 (3 m); the roof's bed a slot open to the sky
/// `MINE_GAP` voxels round 16 blocks 8 voxels long, `MINE_SLOT` either side.
const WIDE: i32 = 14;
const SEAM: i32 = 16;
const FACE0: i32 = 24;
const BLOCK: i32 = 8;
const END: i32 = FACE0 + 16 * BLOCK;
const MINE_GAP: i32 = 12;
const MINE_SLOT: i32 = 24;
const TOP: i32 = 40;
const HILL_END: i32 = END + 24;

/// Whether still voxel (x, y, z) of the mine is rock: ground under z 0, a
/// yard at x under 0, an adit dug to the face, a slot over the seam for the
/// roof's bed.
fn rock(x: i32, y: i32, z: i32) -> bool {
    let inside = (-16..TOP).contains(&z)
        && (-MINE_SLOT - 16..WIDE + MINE_SLOT + 16).contains(&y)
        && (-48..HILL_END).contains(&x);
    let adit = (0..WIDE).contains(&y) && z < SEAM && x < FACE0;
    let bed = (FACE0 - MINE_GAP..END + MINE_GAP).contains(&x)
        && (-MINE_SLOT..WIDE + MINE_SLOT).contains(&y)
        && z >= SEAM;
    inside && (z < 0 || (x >= 0 && !adit && !bed))
}

/// The mine's still matter and nothing else; every surface of friction 0.6.
fn mine() -> Physics {
    let mut m = Materials::default();
    for (name, kg) in [("rock", 2600.0), ("shale", 2600.0), ("timber", 600.0)] {
        m.add(Material::solid(name, kg));
    }
    let surfaces = Surfaces {
        rows: vec![surface(0.6, 0.0); 3],
        ..Surfaces::default()
    };
    let still = Object::from_columns(
        MINE,
        (
            IVec2::new(-48, -MINE_SLOT - 16),
            IVec2::new(HILL_END, WIDE + MINE_SLOT + 16),
        ),
        |x, y, out| {
            let mut z = -16;
            while z < TOP {
                if rock(x, y, z) {
                    let from = z;
                    while z < TOP && rock(x, y, z) {
                        z += 1;
                    }
                    out.push((from, z, Voxel::new(ROCK, 0)));
                } else {
                    z += 1;
                }
            }
        },
    );
    Physics::new(m, surfaces, (Owner::Still, still))
}

const STRONG: Holds = Holds {
    along: 1e9,
    across: 1e9,
    torque: 1e9,
};

/// `n` shale blocks (1 x 1.75 x 1 m) side by side, face to face, at `at` (the
/// first's corner), each bolted to the next at their faces' middle; `meet`
/// whether bolted neighbours meet.
fn bolted_row(p: &mut Physics, n: i32, at: Vec3, meet: bool) -> (Vec<BodyId>, Vec<JointId>) {
    let ids: Vec<BodyId> = (0..n)
        .map(|i| {
            let pose = Pose::new(at + Vec3::X * i as f32, Quat::IDENTITY);
            p.add(
                block(IVec3::new(4, 7, 4), MINE_BODY, SHALE),
                pose,
                Kind::Dynamic,
            )
        })
        .collect();
    let mut bolts = Vec::new();
    for i in 0..(n as usize - 1) {
        let point = at + Vec3::new(i as f32 + 1.0, 0.75, 0.5);
        let j = p
            .fix(ids[i], Owner::Body(ids[i + 1]), point, Vec3::X, STRONG)
            .unwrap();
        p.set_collide(j, meet);
        bolts.push(j);
    }
    (ids, bolts)
}

/// The fastest of `ids` (m/s); NaN if one is gone.
fn top_speed(p: &Physics, ids: &[BodyId]) -> f32 {
    ids.iter()
        .map(|id| p.body(*id).map_or(f32::NAN, |b| b.linear().length()))
        .fold(0.0, f32::max)
}

/// Two blocks resting on flat ground, face to face, joined by a fixed joint
/// that leaves them meeting (the default): over nearby starts none moves
/// faster than 1 m/s. On the pin they were flung at km/s within a second (the
/// joint and the contact between the flush faces fought).
#[test]
fn two_bolted_blocks_that_meet_rest_on_the_ground() {
    let mut flung = 0;
    for k in 0..4 {
        let mut p = mine();
        let at = Vec3::new(-5.5 + 0.01 * k as f32, 0.0, 0.0);
        let (ids, _) = bolted_row(&mut p, 2, at, true);
        let mut most = 0.0f32;
        for _ in 0..120 {
            p.step(STEP);
            most = most.max(top_speed(&p, &ids));
        }
        flung += usize::from(most.is_nan() || most >= 1.0);
    }
    assert_eq!(flung, 0, "of 4 starts, {flung} flung");
}

/// Six blocks resting on the seam's flat top, bolted in a row (their meeting
/// turned off) and the first bolted to the still matter: nothing moves faster
/// than 1 m/s. On the pin the row was flung at up to 5e9 m/s within half a
/// second.
#[test]
fn a_bolted_row_anchored_at_one_end_rests() {
    let mut flung = 0;
    for k in 0..4 {
        let mut p = mine();
        let at = Vec3::new(
            FACE0 as f32 * MINE + 0.01 * k as f32,
            0.0,
            SEAM as f32 * MINE,
        );
        let (ids, _) = bolted_row(&mut p, 6, at, false);
        let anchor = at + Vec3::new(-MINE_GAP as f32 * MINE * 0.5, 0.75, 0.5);
        p.fix(ids[0], Owner::Still, anchor, Vec3::X, STRONG)
            .unwrap();
        let mut most = 0.0f32;
        for _ in 0..60 {
            p.step(STEP);
            most = most.max(top_speed(&p, &ids));
        }
        flung += usize::from(most.is_nan() || most >= 1.0);
    }
    assert_eq!(flung, 0, "of 4 starts, {flung} flung");
}

/// A timber post 2 m tall (0.5 x 0.25 m, voxels of 0.25 m) stood on the flat
/// floor of a pocket 1 m long, 1.75 m wide and 2 m tall dug in the still
/// matter, a voxel off its wall, stands: tilted under 0.05 rad, its middle
/// within 2 cm of 1 m up. On the pin it tipped 0.10 to 0.22 rad: the still
/// matter's field, smoothed 3.5 voxels round with its edges left rounded
/// (`docs/engine.md` §3), fills the pocket's concave corners.
#[test]
fn a_post_stands_in_a_narrow_pocket() {
    let mut tipped = 0;
    for k in 0..4 {
        let mut p = mine();
        // The roof's blocks laid in their bed, static.
        for i in 0..16 {
            let at = Vec3::new((FACE0 + i * BLOCK) as f32, 0.0, SEAM as f32) * MINE;
            p.add(
                block(IVec3::new(4, 7, 4), MINE_BODY, SHALE),
                Pose::new(at, Quat::IDENTITY),
                Kind::Static,
            );
        }
        for x in FACE0 + BLOCK..FACE0 + 2 * BLOCK {
            let still = p.object(Owner::Still).unwrap();
            let column: Vec<IVec3> = (0..SEAM)
                .flat_map(|z| (0..WIDE).map(move |y| IVec3::new(x, y, z)))
                .filter(|v| still.get(*v).is_some())
                .collect();
            p.knock(Owner::Still, &column, Owner::Body);
        }
        let at = Vec3::new(
            (FACE0 + BLOCK) as f32 * MINE + 0.25 + 0.01 * k as f32,
            MINE,
            0.0,
        );
        let post = block(IVec3::new(2, 1, 8), 0.2475, TIMBER);
        let id = p.add(post, Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
        for _ in 0..120 {
            p.step(STEP);
        }
        let b = p.body(id).unwrap();
        let tilt = b.pose().rot.angle_between(Quat::IDENTITY);
        tipped += usize::from(!(tilt < 0.05 && (b.middle().z - 0.99).abs() < 0.02));
    }
    assert_eq!(tipped, 0, "of 4 starts, {tipped} tipped or lifted");
}

// ---- Blocks on a plinth (met in the tower game) ----

/// The tower's voxel (m).
const TOWER: f32 = 1.0 / 16.0;
const WOOD: MaterialId = MaterialId(0);
const STONE: MaterialId = MaterialId(1);
const CONCRETE: MaterialId = MaterialId(5);

/// The tower's matter: handbook densities and moduli (wood along the grain,
/// granite, ice, natural rubber, mild steel, concrete) and its surfaces.
fn tower_matter() -> (Materials, Surfaces) {
    let mut m = Materials::default();
    let stiff = |name: &str, kg: f32, e: f32, nu: f32| Material {
        modulus_mpa: e,
        poisson: nu,
        ..Material::solid(name, kg)
    };
    m.add(stiff("wood", 500.0, 10_000.0, 0.3));
    m.add(stiff("stone", 2_600.0, 50_000.0, 0.25));
    m.add(stiff("ice", 917.0, 9_000.0, 0.33));
    m.add(Material {
        hysteresis: 0.2,
        ..stiff("rubber", 1_100.0, 5.0, 0.49)
    });
    m.add(stiff("steel", 7_800.0, 200_000.0, 0.3));
    m.add(stiff("concrete", 2_400.0, 30_000.0, 0.2));
    let surfaces = Surfaces {
        rows: vec![
            surface(0.5, 0.1),
            surface(0.6, 0.05),
            surface(0.1, 0.05),
            surface(0.9, 0.6),
            surface(0.4, 0.1),
            surface(0.6, 0.0),
        ],
        ..Surfaces::default()
    };
    (m, surfaces)
}

/// A box of `n` voxels of material `m`, its frame at its middle.
fn centred(n: IVec3, m: MaterialId) -> Object {
    let mut o = Object::new(TOWER);
    for v in block(n, TOWER, m).voxels().map(|(v, _)| v) {
        o.set(v - n / 2, Some(Voxel::new(m, 0)));
    }
    o
}

/// A concrete floor, its top at nought, the still matter raised to `still`
/// voxels over x in -9..9, y in -5..5.
fn floor(still: i32) -> Physics {
    let (m, s) = tower_matter();
    let c = Voxel::new(CONCRETE, 0);
    let ground = Object::from_columns(
        TOWER,
        (IVec2::new(-40, -16), IVec2::new(40, 16)),
        |x, y, out| {
            let on = (-9..9).contains(&x) && (-5..5).contains(&y);
            out.push((-4, if on { still } else { 0 }, c));
        },
    );
    Physics::new(m, s, (Owner::Still, ground))
}

/// A static concrete plinth over x in -9..9, y in -5..5, z from `z0` to 8
/// voxels (its top at 0.5 m).
fn plinth(p: &mut Physics, z0: i32) {
    let mut o = Object::new(TOWER);
    for x in -9..9 {
        for y in -5..5 {
            for z in z0..8 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(CONCRETE, 0)));
            }
        }
    }
    p.add(o, Pose::IDENTITY, Kind::Static);
}

/// The lowest matter of body `id` (m).
fn lowest(p: &Physics, id: BodyId) -> f32 {
    let key = p.key(Owner::Body(id)).unwrap();
    let (o, pose) = (p.scene().object(key).unwrap(), p.scene().pose(key).unwrap());
    o.voxels()
        .map(|(q, _)| pose.to_world(o.centre_of(q)).z - TOWER * 0.5)
        .fold(f32::MAX, f32::min)
}

/// `o` let go 1 cm over where a sweep straight down from `at` meets.
fn landed(p: &mut Physics, o: Object, at: Vec3) -> BodyId {
    let from = Pose::new(at, Quat::IDENTITY);
    let fall = Vec3::new(0.0, 0.0, -at.z - 1.0);
    let hit = p.sweep(&o, from, fall).unwrap();
    let pose = Pose::new(
        at + fall * hit.share + Vec3::new(0.0, 0.0, 0.01),
        Quat::IDENTITY,
    );
    p.add(o, pose, Kind::Dynamic)
}

/// A wooden bar (8 by 4 by 2 voxels) set 1 cm over a raised still-matter
/// plinth 18 by 10 voxels and 8 high rests on its face (within the 5 mm slop
/// and a few mm). On the pin it rested 5 to 7 cm inside it; on a plinth 24
/// deep, or a static body of the same voxels, within 2 mm.
#[test]
fn a_block_rests_on_a_narrow_raised_face_of_the_still_matter() {
    for dx in [-0.02, 0.0, 0.013, 0.031] {
        let mut p = floor(8);
        let at = Vec3::new(dx, 0.0, 0.5 + TOWER + 0.01);
        let bar = centred(IVec3::new(8, 4, 2), WOOD);
        let id = p.add(bar, Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
        for _ in 0..240 {
            p.step(STEP);
        }
        let sunk = 0.5 - lowest(&p, id);
        assert!(
            sunk < 0.01,
            "start {dx}: the bar rests {sunk:.4} m inside the plinth's face"
        );
    }
}

/// A wooden pillar 2 by 4 voxels across and 6 tall, set 5 mm over the middle
/// of a static concrete plinth 18 by 10 voxels and 8 tall, stands and sleeps
/// within 6 s (it does in 152 steps on a plinth 5 tall with the same top
/// face). On the pin it rocked at 0.7 rad/s for the whole 6 s.
#[test]
fn a_narrow_pillar_on_a_tall_static_plinth_sleeps() {
    for dx in [0.0, 0.007, -0.011, 0.019] {
        let mut p = floor(0);
        plinth(&mut p, 0);
        let at = Vec3::new(dx, 0.0, 0.5 + 3.0 * TOWER + 0.005);
        let pillar = centred(IVec3::new(2, 4, 6), WOOD);
        let id = p.add(pillar, Pose::new(at, Quat::IDENTITY), Kind::Dynamic);
        for _ in 0..720 {
            p.step(STEP);
        }
        let b = p.body(id).unwrap();
        assert!(
            b.asleep(),
            "start {dx}: still rocking at {:.3} rad/s after 6 s",
            b.angular().length()
        );
    }
}

/// A stone slab 6 by 4 by 4 voxels (39 kg) let go 1 cm over a wooden bar 6
/// by 4 by 2 (2.9 kg) lying on a plinth (still foot, static cap 4 voxels), as
/// wide as the bar, comes to rest on it. On the pin it was flung off,
/// spinning at up to 13 rad/s, from most nearby starts.
#[test]
#[ignore = "open: cause 8 (a heavy body on a light one as wide is flung)"]
fn a_heavy_slab_on_a_light_bar_as_wide_comes_to_rest() {
    let mut flung = Vec::new();
    for dx in [0.0, 0.006, -0.009, 0.013, 0.003, -0.004] {
        let mut p = floor(4);
        plinth(&mut p, 4);
        let bar = landed(
            &mut p,
            centred(IVec3::new(6, 4, 2), WOOD),
            Vec3::new(0.0, 0.0, 1.5),
        );
        for _ in 0..120 {
            p.step(STEP);
        }
        let slab = landed(
            &mut p,
            centred(IVec3::new(6, 4, 4), STONE),
            Vec3::new(dx, 0.0, 1.5),
        );
        let mut spin = 0.0f32;
        for _ in 0..480 {
            p.step(STEP);
            spin = spin.max(p.body(slab).unwrap().angular().length());
        }
        let on = p.body(slab).unwrap().middle().z > p.body(bar).unwrap().middle().z;
        if !on || spin > 1.0 {
            flung.push((dx, spin));
        }
    }
    assert!(
        flung.is_empty(),
        "flung off or spun (start, rad/s): {flung:?}"
    );
}

// ---- Balls on a cloth (met in the billiards game) ----

/// The table's voxel (m) and a ball's radius.
const CLOTH: f32 = 1.0 / 32.0;
const BALL_R: f32 = 0.14;
const SLATE: MaterialId = MaterialId(0);
const RUBBER: MaterialId = MaterialId(1);
const RESIN: MaterialId = MaterialId(2);

/// What the table's far end is: none, a static rubber cushion 6 voxels
/// tall, or a rubber step of the still matter `h` voxels tall.
#[derive(Clone, Copy)]
enum Cushion {
    None,
    Rubber,
    Step(i32),
}

/// A slate bed, its top at nought, 4 by 2 m from the origin, its cloth of
/// rolling resistance `rolling`, the far end at x 2.5 m as `cushion`; balls
/// of `resin` (a pair's surfaces: cloth friction 0.2 and restitution 0.1,
/// rubber 0.2 and 0.75, ball on ball 0.06 and 0.92).
fn table(rolling: f32, resin: Material, cushion: Cushion) -> Physics {
    let mut m = Materials::default();
    m.add(Material::solid("slate", 2700.0));
    m.add(Material {
        modulus_mpa: 5.0,
        poisson: 0.49,
        hysteresis: 0.1,
        ..Material::solid("rubber", 1100.0)
    });
    m.add(resin);
    let cloth = Surface {
        friction: 0.2,
        restitution: 0.1,
        rolling,
    };
    let pairs = [
        ((SLATE, RESIN), cloth),
        ((RUBBER, RESIN), surface(0.2, 0.75)),
        ((RESIN, RESIN), surface(0.06, 0.92)),
    ];
    let surfaces = Surfaces {
        rows: vec![cloth, surface(0.2, 0.75), surface(0.06, 0.92)],
        pairs: pairs.into_iter().collect(),
    };
    let end = (2.5 / CLOTH) as i32;
    let bed = Object::from_columns(
        CLOTH,
        (IVec2::new(-8, -8), IVec2::new(128, 72)),
        |x, _, out| {
            out.push((-16, 0, Voxel::new(SLATE, 0)));
            if let Cushion::Step(h) = cushion
                && x >= end
            {
                out.push((0, h, Voxel::new(RUBBER, 0)));
            }
        },
    );
    let mut p = Physics::new(m, surfaces, (Owner::Still, bed));
    if let Cushion::Rubber = cushion {
        let mut o = Object::new(CLOTH);
        for x in end..end + 8 {
            for y in -8..72 {
                for z in 0..6 {
                    o.set(IVec3::new(x, y, z), Some(Voxel::new(RUBBER, 0)));
                }
            }
        }
        p.add(o, Pose::IDENTITY, Kind::Static);
    }
    p
}

/// The game's resin: stiff, a little lossy.
fn resin() -> Material {
    Material {
        modulus_mpa: 3000.0,
        poisson: 0.35,
        hysteresis: 0.02,
        ..Material::solid("resin", 1700.0)
    }
}

/// A resin ball of voxels `voxel` (m) resting on the bed at (x, y): laid a
/// hair over it and let settle half a second.
fn ball_on(p: &mut Physics, voxel: f32, x: f32, y: f32) -> BodyId {
    let mut o = Object::new(voxel);
    let n = (BALL_R / voxel).ceil() as i32 + 1;
    for vx in -n..n {
        for vy in -n..n {
            for vz in -n..n {
                let v = IVec3::new(vx, vy, vz);
                if o.centre_of(v).length() <= BALL_R {
                    o.set(v, Some(Voxel::new(RESIN, 0)));
                }
            }
        }
    }
    let pose = Pose::new(Vec3::new(x, y, BALL_R + 0.002), Quat::IDENTITY);
    let id = p.add(o, pose, Kind::Dynamic);
    for _ in 0..60 {
        p.step(STEP);
    }
    id
}

/// Sets ball `id` rolling at `v` (m/s) along x, turning as it rolls.
fn roll(p: &mut Physics, id: BodyId, v: f32) {
    p.set_velocity(id, Vec3::X * v, Vec3::Y * (v / BALL_R));
}

/// A ball rolling at 0.7 m/s on a cloth of rolling resistance 0.02 (a rigid
/// ball, so nothing else takes its going) stops where the resisting torque
/// (0.02 x its arm x its weight) says: rolling, it slows at 5/7 x 0.02 g,
/// so it runs 7 v² / (10 x 0.02 g) = 1.75 m; held here to a quarter of that.
/// It runs straight (a lumpy nine-voxel ball strays 4 to 6 cm a metre) and
/// rests on the bed.
#[test]
fn a_rolling_ball_stops_where_the_cloth_s_resistance_says() {
    let run = 7.0 * 0.7f32.powi(2) / (10.0 * 0.02 * 9.80665);
    for k in 0..3 {
        let mut p = table(0.02, Material::solid("resin", 1700.0), Cushion::None);
        let id = ball_on(&mut p, CLOTH, 0.3 + 0.01 * k as f32, 1.0);
        let from = p.body(id).unwrap().middle();
        roll(&mut p, id, 0.7);
        for _ in 0..840 {
            p.step(STEP);
        }
        let b = p.body(id).unwrap();
        let to = b.middle();
        let ran = to.x - from.x;
        assert!(
            (ran - run).abs() < 0.25 * run,
            "start {k}: ran {ran:.2} m, the cloth says {run:.2}"
        );
        assert!(
            (to.y - from.y).abs() < 0.15,
            "start {k}: strayed {:.3} m",
            to.y - from.y
        );
        assert!(
            b.linear().length() < 0.01,
            "start {k}: still going at {:.3} m/s",
            b.linear().length()
        );
        assert!(
            (to.z - BALL_R).abs() < 0.02,
            "start {k}: rests at z {:.3}",
            to.z
        );
    }
}

/// A ball rolled square at 2 m/s into what stands taller than its radius
/// comes back and never climbs it: a static rubber cushion (pair restitution
/// 0.75) sends it back at between a third and all of its speed; a step of
/// the still matter 6 or 10 voxels tall (19 or 31 cm, over the ball's 14)
/// turns it back too.
#[test]
fn a_ball_rolled_into_a_wall_taller_than_it_comes_back() {
    let v = 2.0;
    for (k, cushion) in [
        Cushion::Rubber,
        Cushion::Rubber,
        Cushion::Step(6),
        Cushion::Step(10),
    ]
    .into_iter()
    .enumerate()
    {
        let mut p = table(0.02, resin(), cushion);
        let id = ball_on(&mut p, CLOTH, 1.7, 0.7 + 0.1 * k as f32);
        roll(&mut p, id, v);
        let (mut top, mut back) = (0.0f32, None);
        for _ in 0..240 {
            p.step(STEP);
            let b = p.body(id).unwrap();
            top = top.max(b.middle().z);
            if b.linear().x < -0.05 && back.is_none() {
                back = Some(0);
            }
            // (Read 12 steps after the turn, once clear of the wall.)
            if let Some(n) = back.as_mut() {
                *n += 1;
                if *n == 12 {
                    break;
                }
            }
        }
        let share = -p.body(id).unwrap().linear().x / v;
        assert!(back.is_some(), "wall {k}: never came back");
        assert!(top < BALL_R + 0.04, "wall {k}: climbed to z {top:.3}");
        if let Cushion::Rubber = cushion {
            assert!(
                (0.33..=1.0).contains(&share),
                "wall {k}: came back at {share:.2} of its speed"
            );
        }
    }
}

/// Two balls rolled into each other square: the one rolled at 2 m/s hands
/// the other more than half its speed going on and keeps less than half
/// (with restitution 0.92 the struck ball takes 0.96 of it and the striker
/// keeps 0.04), over three gaps, so three turns of the ball at the meeting.
#[test]
fn a_full_hit_hands_the_speed_on() {
    let v = 2.0;
    for k in 0..3 {
        let mut p = table(0.02, resin(), Cushion::None);
        let y = 1.0 + 0.05 * k as f32;
        let cue = ball_on(&mut p, CLOTH, 0.3, y);
        let other = ball_on(&mut p, CLOTH, 0.8 + 0.3 * k as f32, y);
        roll(&mut p, cue, v);
        let mut after = None;
        for _ in 0..240 {
            p.step(STEP);
            if p.body(other).unwrap().linear().length() > 0.1 && after.is_none() {
                after = Some(0);
            }
            if let Some(n) = after.as_mut() {
                *n += 1;
                if *n == 6 {
                    break;
                }
            }
        }
        let (kept, given) = (
            p.body(cue).unwrap().linear().x / v,
            p.body(other).unwrap().linear().x / v,
        );
        assert!(after.is_some(), "gap {k}: never met");
        assert!(given > 0.5, "gap {k}: the struck ball took only {given:.2}");
        assert!(kept < 0.5, "gap {k}: the striker kept {kept:.2}");
    }
}

/// Two balls meeting square meet along their centre line: the struck ball
/// goes straight on, under 0.05 of the speed sideways. On the pin a
/// nine-voxel ball's contact normal is 12 to 16 degrees off the centre line
/// at some turns of the ball (4 of these 11), the struck ball leaving at 0.15
/// of the speed sideways; an eighteen-voxel ball is within 6 degrees.
#[test]
#[ignore = "open: cause 16 (a lumpy ball's contact normal is off its centre line)"]
fn a_square_hit_sends_the_struck_ball_straight_on() {
    let v = 2.0;
    let mut off = Vec::new();
    for k in 0..11 {
        let gap = 0.5 + 0.1 * k as f32;
        let mut p = table(0.02, resin(), Cushion::None);
        let cue = ball_on(&mut p, CLOTH, 0.3, 1.0);
        let other = ball_on(&mut p, CLOTH, 0.3 + gap, 1.0);
        roll(&mut p, cue, v);
        for _ in 0..240 {
            p.step(STEP);
            let o = p.body(other).unwrap();
            if o.linear().length() > 0.1 {
                if (o.linear().y / v).abs() > 0.05 {
                    off.push(gap);
                }
                break;
            }
        }
    }
    assert!(off.is_empty(), "struck off the centre line at gaps {off:?}");
}

/// A ball rolling on a cloth with no rolling resistance keeps its speed (over
/// 0.95 of it from 0.5 s to 2 s), at 1/32 and at 1/64 m voxels. On the pin a
/// nine-voxel ball does; an eighteen-voxel one loses 17 % in 2 s.
#[test]
#[ignore = "open: cause 7 (normal pushes turn a round body)"]
fn a_finer_ball_rolls_on_where_nothing_resists_it() {
    for voxel in [CLOTH, CLOTH / 2.0] {
        let mut p = table(0.0, resin(), Cushion::None);
        let id = ball_on(&mut p, voxel, 0.3, 1.0);
        roll(&mut p, id, 1.5);
        let mut speeds = Vec::new();
        for i in 0..240 {
            p.step(STEP);
            if i % 60 == 59 {
                speeds.push(p.body(id).unwrap().linear().length());
            }
        }
        let (first, last) = (speeds[0], speeds[speeds.len() - 1]);
        assert!(
            last > 0.95 * first,
            "voxel {voxel:.4}: speeds each 0.5 s {speeds:.2?}"
        );
    }
}

// ---- A crate on a moving belt (met in the factory and platformer games) ----

/// A wooden crate (0.4 m, 8 voxels a side) set at rest on a kinematic slab
/// moving at 0.8 m/s, friction 0.5, is brought to the slab's speed by
/// friction (at 0.5 g it takes 0.16 s) and carried at it: over the second
/// after the first 1.5 s it goes 0.8 m, held to a tenth, from 4 nearby
/// places on the slab.
#[test]
fn a_moving_kinematic_body_carries_what_rests_on_it() {
    for k in 0..4 {
        let mut m = Materials::default();
        m.add(Material::solid("steel", 7800.0));
        m.add(Material::solid("wood", 500.0));
        let surfaces = Surfaces {
            rows: vec![surface(0.5, 0.0); 2],
            ..Surfaces::default()
        };
        // (The ground far under, out of reach.)
        let ground = Object::from_columns(0.5, (IVec2::splat(-8), IVec2::splat(8)), |_, _, out| {
            out.push((-12, -10, Voxel::new(MaterialId(0), 0)));
        });
        let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
        let belt = p.add(
            block(IVec3::new(40, 16, 2), 0.05, MaterialId(0)),
            Pose::new(Vec3::new(-0.5, -0.4, 0.0), Quat::IDENTITY),
            Kind::Kinematic,
        );
        let at = Vec3::new(0.01 * k as f32, -0.2 + 0.013 * k as f32, 0.1005);
        let crate_ = p.add(
            block(IVec3::splat(8), 0.05, MaterialId(1)),
            Pose::new(at, Quat::IDENTITY),
            Kind::Dynamic,
        );
        p.set_velocity(belt, Vec3::X * 0.8, Vec3::ZERO);
        for _ in 0..180 {
            p.step(STEP);
        }
        let from = p.body(crate_).unwrap().middle();
        for _ in 0..120 {
            p.step(STEP);
        }
        let went = p.body(crate_).unwrap().middle() - from;
        assert!(
            (went.x - 0.8).abs() < 0.08 && went.y.abs() < 0.08,
            "start {k}: carried {went:.3} in a second, the belt 0.8 m along x"
        );
    }
}

// ---- A ball into walls of mudbrick and of sandstone (met in the siege game) ----

/// A granite ball (0.35 m, 0.1 m voxels) at 20 m/s into a static wall (0.6 m
/// thick, 2 m wide, 0.8 m tall) of material `wall`; what the engine knocks
/// out of it (`knock_yields`) over half a second.
fn knocked_out(wall: Material) -> usize {
    let mut m = Materials::default();
    m.add(Material {
        crush_mpa: 120.0,
        knock_j: 90.0,
        ..Material::solid("granite", 2700.0)
    });
    m.add(wall);
    let surfaces = Surfaces {
        rows: vec![surface(0.6, 0.05); 2],
        ..Surfaces::default()
    };
    let ground = Object::from_columns(0.1, (IVec2::splat(-30), IVec2::splat(30)), |_, _, out| {
        out.push((-4, 0, Voxel::new(MaterialId(0), 0)));
    });
    let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
    let wall = p.add(
        block(IVec3::new(6, 20, 8), 0.1, MaterialId(1)),
        Pose::new(Vec3::new(1.5, -1.0, 0.0), Quat::IDENTITY),
        Kind::Static,
    );
    let mut ball = Object::new(0.1);
    for z in -4..4 {
        for y in -4..4 {
            for x in -4..4 {
                let c = (IVec3::new(x, y, z).as_vec3() + 0.5) * 0.1;
                if c.length() <= 0.35 {
                    ball.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
                }
            }
        }
    }
    let id = p.add(
        ball,
        Pose::new(Vec3::new(0.0, 0.0, 0.45), Quat::IDENTITY),
        Kind::Dynamic,
    );
    p.set_gravity(Vec3::ZERO);
    p.set_velocity(id, Vec3::X * 20.0, Vec3::ZERO);
    let before = p.object(Owner::Body(wall)).unwrap().voxels().count();
    for _ in 0..60 {
        p.step(STEP);
        p.knock_yields(|o| o == Owner::Body(wall), Owner::Body);
    }
    // (What is left of it: the wall and the pieces cut off it.)
    let left: usize = p
        .bodies()
        .filter(|(b, _)| *b != id)
        .filter_map(|(b, _)| p.object(Owner::Body(b)))
        .map(|o| o.voxels().count())
        .sum();
    before - left.min(before)
}

/// The same blow knocks out of a wall what its matter's strength says: a
/// granite ball at 20 m/s knocks 20 voxels or more out of mudbrick (crush
/// 1.5 MPa, knock 10 J) and under a quarter as many out of sandstone (25
/// MPa, 50 J), the same wall otherwise.
#[test]
fn crush_strength_decides_what_a_blow_knocks_out() {
    let mud = knocked_out(Material {
        crush_mpa: 1.5,
        knock_j: 10.0,
        ..Material::solid("mudbrick", 1500.0)
    });
    let stone = knocked_out(Material {
        crush_mpa: 25.0,
        knock_j: 50.0,
        ..Material::solid("sandstone", 2000.0)
    });
    assert!(mud >= 20, "mudbrick lost only {mud} voxels");
    assert!(
        stone * 4 < mud,
        "sandstone lost {stone} voxels, mudbrick {mud}"
    );
}

/// A stone block (6 voxels of 0.1 m a side) dropped square onto flat ground
/// from 2 m, no sideways speed and no spin, lands with neither (under 0.1
/// m/s and 0.3 rad/s); on the pin it left the landing at up to 0.85 m/s
/// sideways and 2.5 rad/s.
#[test]
#[ignore = "open: cause 9 (a flat drop on a symmetric scene turns)"]
fn a_square_landing_gives_no_sideways_kick() {
    for i in 0..3 {
        let mut m = Materials::default();
        m.add(Material::solid("earth", 1800.0));
        m.add(Material::solid("sandstone", 2000.0));
        let surfaces = Surfaces {
            rows: vec![surface(0.7, 0.0), surface(0.65, 0.05)],
            ..Surfaces::default()
        };
        let ground =
            Object::from_columns(0.1, (IVec2::splat(-30), IVec2::splat(30)), |_, _, out| {
                out.push((-4, 0, Voxel::new(MaterialId(0), 0)));
            });
        let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
        let h = 2.0 + 0.05 * i as f32;
        let id = p.add(
            block(IVec3::splat(6), 0.1, MaterialId(1)),
            Pose::new(Vec3::new(0.4, -0.3, h), Quat::IDENTITY),
            Kind::Dynamic,
        );
        let (mut side, mut spin) = (0.0f32, 0.0f32);
        for _ in 0..120 {
            p.step(STEP);
            let b = p.body(id).unwrap();
            side = side.max(b.linear().truncate().length());
            spin = spin.max(b.angular().length());
        }
        assert!(
            side < 0.1 && spin < 0.3,
            "from {h:.2} m: {side:.2} m/s sideways, {spin:.2} rad/s"
        );
    }
}

// ---- Off a plinth's edge (met in the tower game) ----

/// A stone bar (16 by 4 by 2 voxels of 1/16 m) laid on a static plinth with
/// its middle 4, 5 or 6.5 cm past the plinth's edge tips off: its weight's
/// turn about the edge is held by nothing. After 4 s its middle is under
/// the plinth's top.
#[test]
fn a_bar_laid_with_its_middle_past_the_edge_tips_off() {
    let edge = 9.0 * TOWER;
    for over in [0.04, 0.05, 0.065] {
        let mut p = floor(0);
        plinth(&mut p, 0);
        let id = landed(
            &mut p,
            centred(IVec3::new(16, 4, 2), STONE),
            Vec3::new(edge + over, 0.0, 1.0),
        );
        for _ in 0..480 {
            p.step(STEP);
        }
        let z = p.body(id).unwrap().middle().z;
        assert!(z < 0.5, "{over} m past the edge: still up at z {z:.3}");
    }
}

/// A wooden crate (0.4 m) set 0.3 rad up on its edge and let go (no
/// restitution) keeps, rocking back over its other edge, no more than twice
/// the share of its energy Housner's rocking block keeps (Housner 1963:
/// (1 - 3/2 sin²α)², a cube's 1/16), at 8, 16 and 32 voxels a side.
#[test]
#[ignore = "open: cause 8 (a landing keeps more energy than a rigid block can)"]
fn a_toppled_crate_keeps_no_more_than_housners_share() {
    let rise = |t: f32| 0.2 * (t.cos() + t.sin()) - 0.2;
    for n in [8, 16, 32] {
        let mut kept = Vec::new();
        for tilt in [0.28f32, 0.3, 0.32] {
            let mut m = Materials::default();
            m.add(Material::solid("concrete", 2400.0));
            m.add(Material::solid("wood", 500.0));
            let ground =
                Object::from_columns(0.05, (IVec2::splat(-40), IVec2::splat(40)), |_, _, out| {
                    out.push((-4, 0, Voxel::new(MaterialId(0), 0)));
                });
            let surfaces = Surfaces {
                rows: vec![surface(0.55, 0.0); 2],
                ..Surfaces::default()
            };
            let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
            let o = block(IVec3::splat(n), 0.4 / n as f32, MaterialId(1));
            let rot = Quat::from_rotation_x(tilt);
            let at = Vec3::new(0.0, 0.0, 0.2 + rise(tilt) + 0.002) - rot * Vec3::splat(0.2);
            let id = p.add(o, Pose::new(at, rot), Kind::Dynamic);
            let (mut flat, mut back) = (false, 0.0f32);
            for _ in 0..300 {
                p.step(STEP);
                let (ax, ang) = p.body(id).unwrap().pose().rot.to_axis_angle();
                let tip = ang * ax.x.signum();
                flat |= tip < 0.01;
                if flat {
                    back = back.max(-tip);
                }
            }
            kept.push(rise(back) / rise(tilt));
        }
        let mean = kept.iter().sum::<f32>() / kept.len() as f32;
        assert!(
            mean < 0.125,
            "{n} voxels: kept {mean:.3} ({kept:.3?}), Housner's 0.0625"
        );
    }
}

// ---- What a joint reports it holds (met in the bridge game) ----

/// A block hung by a ball joint from the still matter reports what it holds:
/// at rest, the joint presses the still matter with the block's weight (m g,
/// to 5 %); a second block as heavy fixed under it, twice that.
#[test]
fn a_joint_reports_the_weight_it_holds() {
    let mut m = Materials::default();
    m.add(Material::solid("steel", 7800.0));
    m.add(Material::solid("timber", 600.0));
    let surfaces = Surfaces {
        rows: vec![surface(0.5, 0.0); 2],
        ..Surfaces::default()
    };
    // A beam of the still matter 2 m up to hang from; the ground far under.
    let still = Object::from_columns(0.1, (IVec2::splat(-10), IVec2::splat(10)), |x, y, out| {
        out.push((-30, -28, Voxel::new(MaterialId(0), 0)));
        if (-1..1).contains(&x) && (-1..1).contains(&y) {
            out.push((20, 22, Voxel::new(MaterialId(0), 0)));
        }
    });
    let mut p = Physics::new(m, surfaces, (Owner::Still, still));
    let g = 9.80665;
    // A timber block 0.25 m a side (9.375 kg), its top 5 cm under the beam.
    let hang = |p: &mut Physics, top: f32| {
        let o = block(IVec3::splat(5), 0.05, MaterialId(1));
        p.add(
            o,
            Pose::new(Vec3::new(-0.125, -0.125, top - 0.25), Quat::IDENTITY),
            Kind::Dynamic,
        )
    };
    let a = hang(&mut p, 1.95);
    let kg = p.body(a).unwrap().mass().kg;
    let frames = [
        Frame {
            at: Vec3::new(0.125, 0.125, 0.25),
            turn: Quat::IDENTITY,
        },
        Frame {
            at: Vec3::new(0.0, 0.0, 1.95),
            turn: Quat::IDENTITY,
        },
    ];
    let joint = p
        .join(
            a,
            Owner::Still,
            frames,
            Joining::Ball {
                swing: 3.0,
                twist: (-3.0, 3.0),
            },
        )
        .unwrap();
    p.set_collide(joint, false);
    for _ in 0..240 {
        p.step(STEP);
    }
    let (force, _) = p.joint_force(joint).unwrap();
    let weight = kg * g;
    assert!(
        (force.length() - weight).abs() < 0.05 * weight,
        "one block: the joint holds {:.1} N, its weight {weight:.1} N",
        force.length()
    );
    let b = hang(&mut p, 1.7);
    p.fix(
        b,
        Owner::Body(a),
        Vec3::new(0.0, 0.0, 1.7),
        Vec3::X,
        Holds {
            along: 1e9,
            across: 1e9,
            torque: 1e9,
        },
    )
    .unwrap();
    for _ in 0..240 {
        p.step(STEP);
    }
    let (force, _) = p.joint_force(joint).unwrap();
    assert!(
        (force.length() - 2.0 * weight).abs() < 0.1 * weight,
        "two blocks: the joint holds {:.1} N, their weight {:.1} N",
        force.length(),
        2.0 * weight
    );
}

// ---- Flesh dragged across concrete (met in the brawler game) ----

/// A foot of soft flesh (a box 0.25 by 0.1 by 0.1 m of 5 cm voxels, modulus
/// 0.085 MPa) under a steel block of its size (19.5 kg) fixed on it, the
/// pair driven across concrete at 1.5, 2.5 and 3.5 m/s for a second (the
/// block's speed along x set each step, its fall left free, so its weight
/// presses the flesh down as it drags): the flesh sinks no deeper than its
/// voxel's own half plus the soft spring's give, no voxel middle more than
/// one voxel (5 cm) under the ground's top.
#[test]
fn flesh_dragged_across_the_ground_sinks_no_more_than_a_voxel() {
    for speed in [1.5f32, 2.5, 3.5] {
        let mut m = Materials::default();
        m.add(Material::solid("concrete", 2400.0));
        m.add(Material {
            modulus_mpa: 0.085,
            poisson: 0.45,
            hysteresis: 0.28,
            ..Material::solid("flesh", 1100.0)
        });
        m.add(Material::solid("steel", 7800.0));
        let surfaces = Surfaces {
            rows: vec![surface(0.6, 0.0); 3],
            pairs: [((MaterialId(0), MaterialId(1)), surface(0.35, 0.0))]
                .into_iter()
                .collect(),
        };
        let ground = Object::from_columns(
            0.05,
            (IVec2::new(-20, -20), IVec2::new(120, 20)),
            |_, _, out| out.push((-10, 0, Voxel::new(MaterialId(0), 0))),
        );
        let mut p = Physics::new(m, surfaces, (Owner::Still, ground));
        let piece = |p: &mut Physics, z: f32, m: u8| {
            let o = block(IVec3::new(5, 2, 2), 0.05, MaterialId(m));
            let at = Pose::new(Vec3::new(0.0, -0.05, z), Quat::IDENTITY);
            p.add(o, at, Kind::Dynamic)
        };
        let foot = piece(&mut p, 0.001, 1);
        let weight = piece(&mut p, 0.101, 2);
        let strong = Holds {
            along: 1e9,
            across: 1e9,
            torque: 1e9,
        };
        p.fix(
            weight,
            Owner::Body(foot),
            Vec3::new(0.125, 0.0, 0.101),
            Vec3::X,
            strong,
        )
        .unwrap();
        for _ in 0..60 {
            p.step(STEP);
        }
        let mut deepest = f32::MIN;
        for _ in 0..120 {
            let b = p.body(weight).unwrap();
            let (v, w) = (b.linear(), b.angular());
            p.set_velocity(weight, Vec3::new(speed, 0.0, v.z), w);
            p.step(STEP);
            let key = p.key(Owner::Body(foot)).unwrap();
            let (o, pose) = (p.scene().object(key).unwrap(), p.scene().pose(key).unwrap());
            for (v, _) in o.voxels() {
                deepest = deepest.max(-pose.to_world(o.centre_of(v)).z);
            }
        }
        assert!(
            deepest <= 0.05,
            "at {speed} m/s a voxel middle went {deepest:.3} m under"
        );
    }
}
