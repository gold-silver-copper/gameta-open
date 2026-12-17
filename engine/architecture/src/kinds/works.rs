//! The town's works: its wall, the wall's towers and gates, the cross in the square.

use super::fittings::ring_wall;
use super::{Built, Door, Lot, Room, RoomKind};
use glam::{Vec2, Vec3};
use gothic::church::FLAME;
use gothic::stone::{Builder, Frame, lancet, mat, ring};
use seed::Rng;
use std::f32::consts::FRAC_PI_8;

/// A gatehouse's lot, the wall's thickness, a wall tower's lot and the cross's.
pub const GATE: Vec2 = Vec2::new(17.0, 10.0);
/// A postern's lot: the wall, thickened to 4 m about its arch.
pub const POSTERN: Vec2 = Vec2::new(8.0, 4.0);
pub const WALL_THICK: f32 = 2.4;
pub const TOWER: f32 = 9.8;
pub const CROSS: f32 = 6.8;
/// The top of the town wall's walk, and of a gatehouse's roof (the same).
pub const WALK: f32 = 9.0;

/// A gatehouse's battlements from `a` to `c` on its roof at `top`: a
/// merlon to every 1.2 m, half a metre thick, each as long as its gap.
pub(super) fn merlons(b: &mut Builder, top: f32, a: Vec2, c: Vec2) {
    let n = (a.distance(c) / 1.2).floor().max(1.0) as usize;
    for k in 0..n {
        let p = a + (c - a) * ((k as f32 + 0.25) / n as f32);
        let q = a + (c - a) * ((k as f32 + 0.75) / n as f32);
        let (lo, hi) = (p.min(q) - 0.25, p.max(q) + 0.25);
        b.block(Vec3::new(lo.x, top, lo.y), Vec3::new(hi.x, top + 1.3, hi.y));
    }
}

/// A gatehouse the road passes through: a vaulted passage from the town
/// (the lot's front) to the country (its back) under pointed arches, its
/// portcullis drawn up; a solid tower on one hand, on the other a tower
/// with a stair (two flights about a landing) up to the roof, which is
/// level with the wall's walk and open to it where the wall comes in on
/// either side; a gate chamber over the passage under a pyramid roof.
pub fn gate(_: &Lot) -> Built {
    let mut b = Builder::default();
    let (w, d) = (GATE.x, GATE.y);
    // The passage between the towers, and the stair tower's walls.
    let (p0, p1) = (5.2, w - 5.2);
    let t = 1.0;
    let top = WALK;
    b.of(mat::STONE);
    // The stair tower (on the left, seen from the town): its faces, and
    // its side to the passage with the stair's door in it (so its way in is
    // on the road's level, whatever the ground does beside the road).
    let door_z = t + 0.65;
    b.block(Vec3::new(0.0, -0.3, 0.0), Vec3::new(p0, top, t));
    b.block(Vec3::new(0.0, -0.3, d - t), Vec3::new(p0, top, d));
    b.block(Vec3::new(0.0, -0.3, t), Vec3::new(t, top, d - t));
    let side = Frame::wall(Vec3::new(p0 - t, 0.0, t), Vec3::new(p0 - t, 0.0, d - t));
    b.panel(
        &side,
        Vec2::new(0.0, -0.3),
        Vec2::new(d - 2.0 * t, top),
        &lancet(door_z - t, 0.5, 0.0, 2.1, 0.6, 4),
        -t,
        0.0,
    );
    // The solid tower.
    b.block(Vec3::new(p1, -0.3, 0.0), Vec3::new(w, top, d));
    // The passage's arches at either face (pointed, their apex under the
    // vault), the vault between.
    let hw = (p1 - p0) * 0.5 - 0.3;
    let mid = (p0 + p1) * 0.5;
    for (z0, z1) in [(0.0, t), (d - t, d)] {
        let f = Frame::wall(Vec3::new(p0, 0.0, z0), Vec3::new(p1, 0.0, z0));
        b.panel(
            &f,
            Vec2::new(0.0, -0.3),
            Vec2::new(p1 - p0, top),
            &lancet(mid - p0, hw, 0.0, 2.6, hw * 1.4, 8),
            0.0,
            z1 - z0,
        );
    }
    b.block(Vec3::new(p0, 7.0, t), Vec3::new(p1, top, d - t));
    // The roof (with the stair's hatch), its battlements, open where the
    // wall's walk comes in on either side.
    // (The stair's foot clear of its door by more than a stride; its landing
    // at the back, half way up.)
    let (fx, foot) = (p0 * 0.5, 2.2);
    let z1 = foot + (4.4f32 / 0.2).round() * 0.26;
    let hatch = (Vec2::new(fx, foot), Vec2::new(p0 - t, z1));
    super::slabs(
        &mut b,
        Vec2::new(0.0, 0.0),
        Vec2::new(p0, d),
        &[hatch],
        (top - 0.2, top),
    );
    let merlon = |b: &mut Builder, a: Vec2, c: Vec2| merlons(b, top, a, c);
    let gap = (d * 0.5 - 1.8, d * 0.5 + 1.8);
    merlon(&mut b, Vec2::new(0.25, 0.25), Vec2::new(w - 0.25, 0.25));
    merlon(
        &mut b,
        Vec2::new(0.25, d - 0.25),
        Vec2::new(w - 0.25, d - 0.25),
    );
    for x in [0.25, w - 0.25] {
        merlon(&mut b, Vec2::new(x, 0.25), Vec2::new(x, gap.0));
        merlon(&mut b, Vec2::new(x, gap.1), Vec2::new(x, d - 0.25));
    }
    // The gate chamber over the passage, and its roof.
    let (c0, c1) = (2.4, d - 2.4);
    b.block(Vec3::new(p0, top, c0), Vec3::new(p1, top + 4.0, c1));
    b.of(mat::ROOF);
    b.cone(
        &[
            Vec3::new(p0 - 0.3, top + 4.0, c0 - 0.3),
            Vec3::new(p0 - 0.3, top + 4.0, c1 + 0.3),
            Vec3::new(p1 + 0.3, top + 4.0, c1 + 0.3),
            Vec3::new(p1 + 0.3, top + 4.0, c0 - 0.3),
        ],
        Vec3::new(mid, top + 7.5, d * 0.5),
    );
    // The portcullis, drawn up out of a head's way near the outer arch.
    b.of(mat::IRON);
    b.fine(|b| {
        let n = 9;
        for k in 0..n {
            let x = mid - hw + 2.0 * hw * (k as f32 + 0.5) / n as f32;
            b.block(
                Vec3::new(x - 0.04, 4.4, d - t - 0.3),
                Vec3::new(x + 0.04, 6.6, d - t - 0.2),
            );
        }
        b.block(
            Vec3::new(mid - hw, 4.4, d - t - 0.32),
            Vec3::new(mid + hw, 4.5, d - t - 0.18),
        );
    });
    b.of(mat::STONE);
    b.light(Vec3::new(mid, 5.4, d * 0.5), FLAME * 1.4, 16.0);
    // The stair: up along the tower from the door, a landing, back up to the hatch.
    b.inner(true);
    let landing = 4.4;
    let (n1, run) = (((landing / 0.2) as usize).max(1), 0.26);
    for i in 0..n1 {
        let za = foot + i as f32 * run;
        b.block(
            Vec3::new(t, -0.02, za),
            Vec3::new(fx, (i + 1) as f32 * landing / n1 as f32, za + run),
        );
    }
    b.block(Vec3::new(t, -0.02, z1), Vec3::new(p0 - t, landing, d - t));
    for i in 0..n1 {
        let zb = z1 - i as f32 * run;
        b.block(
            Vec3::new(fx, landing - 0.02, zb - run),
            Vec3::new(
                p0 - t,
                landing + (i + 1) as f32 * (top - 0.2 - landing) / n1 as f32,
                zb,
            ),
        );
    }
    b.light(Vec3::new(2.6, 3.0, 4.0), FLAME, 8.0);
    b.inner(false);
    let mut built = Built::from(b);
    let door = |out: Vec3, inside: Vec3| Door {
        outside: out,
        inside,
    };
    built.doors = vec![door(
        Vec3::new(p0 + 0.6, 0.0, door_z),
        Vec3::new(p0 - t - 0.15, 0.0, door_z),
    )];
    // The passage: steps down to the road at either end where it falls
    // away, three flights side by side across the road's width.
    for x in [mid - 1.8, mid, mid + 1.8] {
        built.doors.extend([
            door(Vec3::new(x, 0.0, -0.8), Vec3::new(x, 0.0, t + 0.5)),
            door(Vec3::new(x, 0.0, d + 0.8), Vec3::new(x, 0.0, d - t - 0.5)),
        ]);
    }
    let way = vec![
        Vec3::new(p0 + 0.6, 0.0, door_z),
        Vec3::new(p0 - t - 0.2, 0.0, door_z),
        Vec3::new((t + fx) * 0.5, 0.0, foot - 0.1),
        Vec3::new((t + fx) * 0.5, landing, z1 + 0.4),
        Vec3::new((fx + p0 - t) * 0.5, landing, z1 + 0.6),
        Vec3::new((fx + p0 - t) * 0.5, top - 0.2, foot + 0.1),
    ];
    let mut roof = way.clone();
    roof.push(Vec3::new((fx + p0 - t) * 0.5, top, foot - 0.6));
    roof.push(Vec3::new(mid, top, 1.2));
    built.rooms = vec![
        Room {
            kind: RoomKind::TowerStair,
            name: "the gate's stair",
            lo: Vec3::new(t, 0.0, t),
            hi: Vec3::new(p0 - t, top, d - t),
            way,
        },
        Room {
            kind: RoomKind::Roof,
            name: "the gate's top",
            lo: Vec3::new(0.0, top, 0.0),
            hi: Vec3::new(w, top + 2.0, d),
            way: roof,
        },
    ];
    built
}

/// A postern: the wall, thickened, with an arch through it 3.2 m wide
/// for a lane (from the town at the lot's front to the outside at its
/// back), battlements over it level with the wall's walk.
pub fn postern(lot: &Lot) -> Built {
    let mut b = Builder::default();
    let (w, d) = (lot.size.x, lot.size.y);
    let f = Frame::wall(Vec3::ZERO, Vec3::new(w, 0.0, 0.0));
    b.of(mat::STONE);
    b.panel(
        &f,
        Vec2::new(0.0, -0.3),
        Vec2::new(w, WALK),
        &lancet(w * 0.5, 1.6, 0.0, 2.6, 2.3, 6),
        0.0,
        d,
    );
    for z in [0.0, d - 0.5] {
        let n = (w / 1.2).floor().max(1.0) as usize;
        for k in 0..n {
            let x = (k as f32 + 0.25) * w / n as f32;
            b.block(
                Vec3::new(x, WALK, z),
                Vec3::new(x + w / n as f32 * 0.5, WALK + 1.3, z + 0.5),
            );
        }
    }
    b.light(Vec3::new(w * 0.5, 3.4, -0.3), FLAME, 10.0);
    let mut built = Built::from(b);
    // (Its way through: steps down to the lane at either end where it lies
    // lower, two flights side by side across the arch.)
    for x in [w * 0.5 - 0.7, w * 0.5 + 0.7] {
        built.doors.extend([
            Door {
                outside: Vec3::new(x, 0.0, -0.8),
                inside: Vec3::new(x, 0.0, 0.5),
            },
            Door {
                outside: Vec3::new(x, 0.0, d + 0.8),
                inside: Vec3::new(x, 0.0, d - 0.5),
            },
        ]);
    }
    built
}

/// A stretch of the town wall along the lot's front: a walk behind
/// battlements on both faces (whichever is the outside).
pub fn wall(lot: &Lot) -> Built {
    let mut b = Builder::default();
    let half = WALL_THICK * 0.5;
    let f = Frame::wall(Vec3::new(0.0, 0.0, half), Vec3::new(lot.size.x, 0.0, half));
    let len = lot.size.x;
    b.of(mat::STONE);
    b.block_in(&f, Vec3::new(0.0, -0.3, -half), Vec3::new(len, WALK, half));
    // The battlements on both faces, from where it meets the next stretch
    // to where it meets the one beyond (it reaches half its thickness past
    // the corners of its line, under the next one's walk).
    let span = len - 2.0 * half;
    // (One on each face where it has room for no more.)
    let n = ((span / 2.4).floor() as usize).max(usize::from(span >= 1.6));
    for k in 0..n {
        let x = half + (k as f32 + 0.25) * span / n as f32;
        for (d0, d1) in [(-half, -half + MERLON), (half - MERLON, half)] {
            b.block_in(
                &f,
                Vec3::new(x, WALK, d0),
                Vec3::new(x + 1.2, WALK + 1.3, d1),
            );
        }
    }
    b.into()
}

/// How deep a merlon stands into the wall's top from its face.
const MERLON: f32 = 0.5;
/// Half the width of the walk between the battlements, and of the way it
/// takes through a tower: from the wall's middle line to a merlon's back.
pub const WAY_HALF: f32 = WALL_THICK * 0.5 - MERLON;
/// The height of the way the wall's walk takes through a tower: a door's.
const HEADROOM: f32 = 2.4;

/// A round tower of the town wall under a pointed roof, in the middle of
/// its lot, astride the wall (its line along the lot's width): the wall's
/// walk goes through it on its floor's level, by a way as wide as the
/// walk between the battlements.
pub fn wall_tower(lot: &Lot) -> Built {
    let mut b = Builder::default();
    let foot = Vec3::new(lot.size.x * 0.5, -0.3, lot.size.y * 0.5);
    let (r, sides, top) = (4.4, 10, 14.3);
    let way = WAY_HALF;
    b.of(mat::STONE);
    b.column(foot, r, WALK - foot.y, sides, 0.0);
    // (Either side of the way through.)
    let floor = ring(Vec3::new(foot.x, WALK, foot.z), r, sides, 0.0);
    for side in [-1.0, 1.0] {
        let half = clipped(&floor, |p| way - side * (p.z - foot.z));
        b.prism(&half, Vec3::Y * HEADROOM);
    }
    b.column(
        Vec3::new(foot.x, WALK + HEADROOM, foot.z),
        r,
        top + foot.y - WALK - HEADROOM,
        sides,
        0.0,
    );
    b.of(mat::ROOF);
    b.cone(
        &ring(foot + Vec3::Y * top, r + 0.5, sides, 0.0),
        foot + Vec3::Y * 22.0,
    );
    b.into()
}

/// The part of a flat convex polygon where `out` is not above 0 (`out`
/// changing evenly across it, as a distance past a line does).
fn clipped(poly: &[Vec3], out: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
    let mut kept = Vec::new();
    for (k, &a) in poly.iter().enumerate() {
        let Some(&b) = poly.get((k + 1) % poly.len()) else {
            continue;
        };
        let (da, db) = (out(a), out(b));
        if da <= 0.0 {
            kept.push(a);
        }
        if (da < 0.0) != (db < 0.0) && da != db {
            kept.push(a + (b - a) * (da / (da - db)));
        }
    }
    kept
}

/// A cross on steps, in the middle of its lot.
pub fn cross(lot: &Lot) -> Built {
    let mut b = Builder::default();
    let at = Vec3::new(lot.size.x * 0.5, 0.0, lot.size.y * 0.5);
    b.of(mat::STONE);
    for (k, r) in [3.4, 2.7, 2.0].into_iter().enumerate() {
        b.column(
            at + Vec3::Y * (k as f32 * 0.3 - if k == 0 { 0.3 } else { 0.0 }),
            r,
            0.3 + if k == 0 { 0.3 } else { 0.0 },
            8,
            FRAC_PI_8,
        );
    }
    b.column(at + Vec3::Y * 0.9, 0.55, 1.1, 8, FRAC_PI_8);
    b.taper(
        &ring(at + Vec3::Y * 2.0, 0.55, 8, FRAC_PI_8),
        &ring(at + Vec3::Y * 2.5, 0.3, 8, FRAC_PI_8),
    );
    b.column(at + Vec3::Y * 2.5, 0.3, 5.0, 8, FRAC_PI_8);
    b.block(
        at + Vec3::new(-0.18, 7.5, -0.18),
        at + Vec3::new(0.18, 9.4, 0.18),
    );
    b.block(
        at + Vec3::new(-0.18, 8.3, -0.8),
        at + Vec3::new(0.18, 8.66, 0.8),
    );
    for s in [-1.0, 1.0] {
        let p = at + Vec3::new(0.0, 2.6, s * 0.7);
        b.of(mat::GLOW);
        b.fine(|b| b.column(p, 0.14, 0.36, 4, 0.0));
        b.of(mat::STONE);
        b.light(p + Vec3::new(0.0, 0.2, s * 0.3), FLAME * 1.2, 14.0);
    }
    b.into()
}

/// A well in the middle of its lot: a round wall, water, a windlass under a little roof (or none).
pub fn well(lot: &Lot) -> Built {
    let mut rng = Rng::stream(lot.seed, 0x3e11, 1);
    let mut b = Builder::default();
    let at = Vec3::new(lot.size.x * 0.5, -0.3, lot.size.y * 0.5);
    let r = rng.range(0.9, 1.25);
    let sides = if rng.chance(0.5) { 8 } else { 6 };
    b.of(mat::STONE);
    ring_wall(&mut b, at, r, 0.28, 1.15, sides);
    b.column(at, r - 0.2, 0.25, sides, 0.0);
    b.of(mat::WATER).tinted([40, 60, 70]);
    b.fine(|b| b.column(at + Vec3::Y * 0.25, r - 0.3, 0.02, sides, 0.0));
    b.tinted([255; 3]);
    if rng.chance(0.7) {
        b.of(mat::WOOD).tinted([70, 48, 30]);
        for s in [-1.0, 1.0] {
            let p = at + Vec3::X * s * (r - 0.14);
            b.block(
                p + Vec3::new(-0.08, 1.1, -0.08),
                p + Vec3::new(0.08, 2.5, 0.08),
            );
        }
        b.block(
            at + Vec3::new(-r, 2.0, -0.06),
            at + Vec3::new(r, 2.12, 0.06),
        );
        if rng.chance(0.6) {
            b.of(mat::TILE).tinted([150, 72, 44]);
            b.prism(
                &[
                    at + Vec3::new(-r - 0.2, 2.5, -0.7),
                    at + Vec3::new(-r - 0.2, 2.5, 0.7),
                    at + Vec3::new(-r - 0.2, 3.1, 0.0),
                ],
                Vec3::X * (2.0 * r + 0.4),
            );
        }
        b.tinted([255; 3]);
    }
    b.into()
}

/// A fountain in the middle of its lot: a basin, a shaft, a bowl or a figure's plinth.
pub fn fountain(lot: &Lot) -> Built {
    let mut rng = Rng::stream(lot.seed, 0xf047, 1);
    let mut b = Builder::default();
    let at = Vec3::new(lot.size.x * 0.5, -0.3, lot.size.y * 0.5);
    let r = (lot.size.x.min(lot.size.y) * 0.5 - 0.6).min(rng.range(2.0, 3.2));
    let sides = *rng.pick(&[8usize, 12, 6]).unwrap_or(&8);
    b.of(mat::STONE);
    b.column(at, r + 0.4, 0.45, sides, 0.0);
    ring_wall(&mut b, at + Vec3::Y * 0.45, r, 0.3, 0.7, sides);
    b.of(mat::WATER).tinted([50, 80, 96]);
    b.fine(|b| b.column(at + Vec3::Y * 0.45, r - 0.3, 0.5, sides, 0.0));
    b.of(mat::STONE).tinted([255; 3]);
    let h = rng.range(2.2, 3.6);
    b.column(at + Vec3::Y * 0.45, 0.32, h, 8, FRAC_PI_8);
    if rng.chance(0.6) {
        b.taper(
            &ring(at + Vec3::Y * (0.45 + h * 0.6), 0.32, 8, FRAC_PI_8),
            &ring(at + Vec3::Y * (0.45 + h * 0.6 + 0.3), 1.0, 8, FRAC_PI_8),
        );
    }
    b.cone(
        &ring(at + Vec3::Y * (0.45 + h), 0.42, 8, FRAC_PI_8),
        at + Vec3::Y * (0.45 + h + 0.8),
    );
    b.into()
}

/// A walled graveyard: a gate to the street, slabs and crosses in rows,
/// a lantern of the dead.
pub fn cemetery(lot: &Lot) -> Built {
    let mut rng = Rng::stream(lot.seed, 0xce3e, 1);
    let mut b = Builder::default();
    let (w, d) = (lot.size.x, lot.size.y);
    let (h, t) = (rng.range(1.7, 2.3), 0.4);
    b.of(mat::STONE);
    // The wall, with the gate in its front.
    let gate = w * rng.range(0.35, 0.65);
    let f = Frame::wall(Vec3::ZERO, Vec3::new(w, 0.0, 0.0));
    b.panel(
        &f,
        Vec2::new(0.0, -0.3),
        Vec2::new(w, h + 0.9),
        &lancet(gate, 0.9, 0.0, 1.5, 1.0, 6),
        0.0,
        t,
    );
    b.block(Vec3::new(0.0, -0.3, d - t), Vec3::new(w, h, d));
    b.block(Vec3::new(0.0, -0.3, t), Vec3::new(t, h, d - t));
    b.block(Vec3::new(w - t, -0.3, t), Vec3::new(w, h, d - t));
    // Graves in rows either side of the path from the gate.
    let mut z = 2.6;
    while z < d - 2.4 {
        let mut x = 1.4;
        while x < w - 1.6 {
            if (x + 0.4 - gate).abs() > 1.5 && rng.chance(0.7) {
                b.of(mat::STONE).tinted([150 + rng.below(50) as u8; 3]);
                b.block(Vec3::new(x, -0.2, z), Vec3::new(x + 0.8, 0.14, z + 1.7));
                if rng.chance(0.5) {
                    b.block(
                        Vec3::new(x + 0.32, 0.1, z + 1.72),
                        Vec3::new(x + 0.48, 1.3, z + 1.86),
                    );
                    b.block(
                        Vec3::new(x + 0.1, 0.85, z + 1.72),
                        Vec3::new(x + 0.7, 1.0, z + 1.86),
                    );
                } else {
                    b.block(
                        Vec3::new(x + 0.1, 0.1, z + 1.72),
                        Vec3::new(x + 0.7, 0.95, z + 1.86),
                    );
                }
            }
            x += 1.9;
        }
        z += 3.1;
    }
    b.tinted([255; 3]);
    // The lantern of the dead, at the back of the path.
    let at = Vec3::new(gate, -0.3, d - 1.6);
    b.column(at, 0.5, 0.7, 6, 0.0);
    b.column(at + Vec3::Y * 0.7, 0.2, 2.2, 6, 0.0);
    b.of(mat::GLOW);
    b.fine(|b| b.column(at + Vec3::Y * 2.9, 0.16, 0.34, 4, 0.0));
    b.of(mat::STONE);
    b.cone(&ring(at + Vec3::Y * 3.24, 0.3, 6, 0.0), at + Vec3::Y * 3.8);
    b.light(at + Vec3::new(0.0, 3.1, -0.3), FLAME * 1.1, 10.0);
    let mut built = Built::from(b);
    built.doors = vec![Door {
        outside: Vec3::new(gate, 0.0, -1.0),
        inside: Vec3::new(gate, 0.0, 1.6),
    }];
    built.rooms = vec![Room {
        kind: RoomKind::Yard,
        name: "the graveyard",
        lo: Vec3::new(t, 0.0, t),
        hi: Vec3::new(w - t, h, d - t),
        way: Vec::new(),
    }];
    built
}
