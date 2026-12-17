//! Windmills and water mills.
//!
//! A windmill is a post mill (a timber body on a post and trestle, turned
//! to the wind as a whole, its door at the back up a ladder of steps) or a
//! tower mill (a tower of stone or brick under a cap that turns, floors
//! inside joined by flights to the top under the cap). Either has its
//! sails on its front, and its lot is wide enough for them to sweep.
//!
//! A watermill is the town's mill (its wheel on its right side) set back
//! from a stream that runs along the lot's front, its wheel in a walled
//! leat taken off the stream upstream: in at the lot's back right, out
//! into the stream at its front.

use super::compose::{self, Looks};
use super::{Built, Door, Kind, Lot, Need, Room, RoomKind, ground};
use crate::sets::cathedra::geom::{Builder, Frame, mat, ring};
use glam::{Vec2, Vec3};
use seed::Rng;
use std::f32::consts::{PI, TAU};

/// A floor's thickness, and a stair's step.
const SLAB: f32 = 0.22;
const RISE: f32 = 0.2;
const RUN: f32 = 0.26;
/// The ground floor over the ground.
const FLOOR: f32 = 0.15;
/// The lowest a sail comes to the ground: over a head and an arm.
const SAIL_CLEAR: f32 = 2.4;

pub fn need(kind: Kind) -> Need {
    match kind {
        // The sails sweep a circle up to 9 m across: the lot holds it.
        Kind::Windmill => Need {
            min: Vec2::new(18.0, 16.0),
            max: Vec2::new(26.0, 22.0),
            around: true,
        },
        // The town's mill and a leat beside it, a bank before it.
        _ => Need {
            min: Vec2::new(12.0, 12.0),
            max: Vec2::new(18.0, 16.0),
            around: false,
        },
    }
}

/// What stands on `lot`, and what tells it apart from others of its kind.
pub fn build(kind: Kind, lot: &Lot) -> (Built, String) {
    match kind {
        Kind::Windmill => {
            let rng = &mut Rng::stream(lot.seed, 0x3111d, 1);
            if rng.chance(0.45) {
                post_mill(lot, rng)
            } else {
                tower_mill(lot, rng)
            }
        }
        _ => watermill(lot),
    }
}

/// A regular polygon in the upright plane across z (x and y), round `centre`.
fn disc(centre: Vec3, r: f32, n: usize, turn: f32) -> Vec<Vec3> {
    (0..n)
        .map(|i| {
            let a = turn + i as f32 / n as f32 * TAU;
            centre + Vec3::new(a.cos() * r, a.sin() * r, 0.0)
        })
        .collect()
}

/// A square-headed opening.
fn rect(x: f32, hw: f32, sill: f32, top: f32) -> Vec<Vec2> {
    vec![
        Vec2::new(x + hw, sill),
        Vec2::new(x + hw, top),
        Vec2::new(x - hw, top),
        Vec2::new(x - hw, sill),
    ]
}

/// A window pane in the opening `hole` of the wall `f`, whose z looks out.
fn pane(b: &mut Builder, f: &Frame, hole: &[Vec2], depth: f32, seed: u8) {
    let (lo, hi) = hole.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), &p| {
        (lo.min(p), hi.max(p))
    });
    let pts: Vec<Vec3> = hole.iter().map(|&p| f.at(p, depth)).collect();
    let hw = (hi.x - lo.x) * 0.5;
    let local = f.moved((lo.x + hi.x) * 0.5, lo.y, 0.0);
    b.of_all([mat::GLASS, seed, 0, (hw * 20.0).min(255.0) as u8]);
    b.tinted([255, (hw * 20.0).min(255.0) as u8, 0]);
    b.mapped(local, |b| b.face(&pts));
    b.tinted([255; 3]);
}

/// The sails: `n` of them round the hub at `hub`, each a whip with a
/// lattice to one side reaching `reach` from the hub (all drawn only),
/// spread with cloth or bare.
fn sails(b: &mut Builder, hub: Vec3, reach: f32, n: usize, turn: f32, cloth: bool, wood: [u8; 3]) {
    let wide = reach * 0.22;
    let long = (reach * reach - wide * wide).max(1.0).sqrt();
    let from = long * 0.22;
    b.of(mat::WOOD).tinted(wood);
    b.fine(|b| {
        for k in 0..n {
            let a = turn + k as f32 / n as f32 * TAU;
            let u = Vec3::new(a.cos(), a.sin(), 0.0);
            let v = Vec3::new(-a.sin(), a.cos(), 0.0);
            let at = |r: f32, s: f32| hub + u * r + v * s;
            b.bar(&[at(0.25, 0.0), at(long, 0.0)], Vec3::Z, 0.16, 0.14, false);
            b.bar(
                &[at(from, wide), at(long, wide)],
                Vec3::Z,
                0.08,
                0.08,
                false,
            );
            b.bar(
                &[at(from, -0.3), at(long, -0.3)],
                Vec3::Z,
                0.06,
                0.06,
                false,
            );
            let bars = ((long - from) / 0.5).floor().max(1.0) as usize;
            for i in 0..=bars {
                let r = from + (long - from) * i as f32 / bars as f32;
                b.bar(&[at(r, -0.3), at(r, wide)], Vec3::Z, 0.05, 0.05, false);
            }
            if cloth {
                b.of(mat::CLOTH).tinted([214, 204, 182]);
                let (p, q, r, s) = (
                    at(from, 0.05),
                    at(long, 0.05),
                    at(long, wide),
                    at(from, wide),
                );
                let back = Vec3::Z * 0.04;
                b.face(&[p - back, s - back, r - back, q - back]);
                b.face(&[p + back, q + back, r + back, s + back]);
                b.of(mat::WOOD).tinted(wood);
            }
        }
    });
    b.tinted([255; 3]);
}

/// The part of the convex polygon `poly` where `n·p <= c`.
fn keep(poly: &[Vec2], n: Vec2, c: f32) -> Vec<Vec2> {
    let side = |p: Vec2| c - n.dot(p);
    let mut out = Vec::new();
    for (i, &p) in poly.iter().enumerate() {
        let Some(&q) = poly.get((i + 1) % poly.len()) else {
            continue;
        };
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            out.push(p);
        }
        if (sp > 0.0 && sq < 0.0) || (sp < 0.0 && sq > 0.0) {
            out.push(p + (q - p) * (sp / (sp - sq)));
        }
    }
    out
}

/// A slab over the convex polygon `poly` (x and z) from `y0` to `y1`,
/// without the rectangle `hole`.
fn slab(b: &mut Builder, poly: &[Vec2], hole: Option<(Vec2, Vec2)>, y0: f32, y1: f32) {
    let parts = match hole {
        None => vec![poly.to_vec()],
        Some((lo, hi)) => {
            let mid = keep(&keep(poly, Vec2::NEG_X, -lo.x), Vec2::X, hi.x);
            vec![
                keep(poly, Vec2::X, lo.x),
                keep(poly, Vec2::NEG_X, -hi.x),
                keep(&mid, Vec2::Y, lo.y),
                keep(&mid, Vec2::NEG_Y, -hi.y),
            ]
        }
    };
    for p in parts {
        if p.len() < 3 {
            continue;
        }
        let base: Vec<Vec3> = p.iter().map(|q| Vec3::new(q.x, y0, q.y)).collect();
        b.prism(&base, Vec3::Y * (y1 - y0));
    }
}

/// A flight's steps from `y0` to `y1` between `x`, climbing along z from
/// `foot` towards `head` (either way).
fn flight(b: &mut Builder, x: (f32, f32), foot: f32, head: f32, y0: f32, y1: f32) {
    let n = ((y1 - y0) / RISE).ceil().max(1.0) as usize;
    let rise = (y1 - y0) / n as f32;
    let run = (head - foot) / n as f32;
    for i in 0..n {
        let (za, zb) = (foot + i as f32 * run, foot + (i + 1) as f32 * run);
        b.block(
            Vec3::new(x.0, y0 - 0.02, za.min(zb)),
            Vec3::new(x.1, y0 + (i + 1) as f32 * rise, za.max(zb)),
        );
    }
}

/// How many steps a flight from `y0` to `y1` takes, and how long it runs.
fn steps_of(y0: f32, y1: f32) -> (usize, f32) {
    let n = ((y1 - y0) / RISE).ceil().max(1.0) as usize;
    (n, n as f32 * RUN)
}

/// A tower mill: a tower of stone or brick, many-sided or round, stepping
/// in a little at each floor; three or four floors joined by flights near
/// its middle (each climbing to the back, on the other side of the middle
/// from the one below); a cap that turns, with its windshaft and sails to
/// the front and sometimes a fantail behind.
fn tower_mill(lot: &Lot, rng: &mut Rng) -> (Built, String) {
    let mut b = Builder::default();
    let (w, d) = (lot.size.x, lot.size.y);
    let sides = if rng.chance(0.5) { 8 } else { 16 };
    let (fabric, tint, what) = match rng.below(3) {
        0 => (mat::STONE, [196, 184, 160], "stone"),
        1 => (mat::BRICK, [158, 80, 56], "brick"),
        _ => (mat::BRICK, [52, 48, 46], "tarred brick"),
    };
    let wood = [74, 52, 34];
    let t = 0.6;
    let step_in = 0.12;
    let r0 = rng.range(4.7, 5.4);
    let cos = (PI / sides as f32).cos();
    let storeys = 3 + rng.below(2);
    // Each floor's level; the walls' top.
    let mut y = vec![FLOOR];
    for k in 0..storeys - 1 {
        let h = if k == 0 {
            rng.range(2.8, 3.1)
        } else {
            rng.range(2.6, 2.9)
        };
        y.push(y.last().copied().unwrap_or(FLOOR) + h);
    }
    let level = |k: usize| y.get(k).copied().unwrap_or(FLOOR);
    let top = level(storeys - 1) + 2.4;
    let c = Vec3::new(w * 0.5, 0.0, r0 + 0.3);
    let turn = PI / sides as f32;
    // Storey k's walls: the corners' radius, and the inner faces' distance from the middle.
    let outer = |k: usize| r0 - step_in * k as f32;
    let inner = |k: usize| outer(k) * cos - t;
    let flat = |r: f32| -> Vec<Vec2> {
        ring(c, r, sides, turn)
            .into_iter()
            .map(|p| Vec2::new(p.x, p.z))
            .collect()
    };
    // Which way each side looks (its middle's angle), and the openings in it.
    let facing = |i: usize| -(2.0 * PI * i as f32) / sides as f32;
    let looks = |i: usize, a: f32| {
        let d = (facing(i) - a).rem_euclid(TAU);
        d < 1e-3 || d > TAU - 1e-3
    };
    let door_side = sides / 2;
    let glass = rng.below(256) as u8;
    // The ground floor.
    b.of(mat::FLOOR).tinted([150, 140, 126]);
    slab(&mut b, &flat(outer(0) - t * 0.5), None, -0.3, FLOOR);
    // The walls, a storey at a time, a panel a side.
    for k in 0..storeys {
        let (w0, w1) = (
            if k == 0 { -0.3 } else { level(k) - SLAB },
            if k + 1 == storeys {
                top
            } else {
                level(k + 1) - SLAB
            },
        );
        let corners = ring(c, outer(k), sides, turn);
        for i in 0..sides {
            let (Some(&a), Some(&e)) = (corners.get(i), corners.get((i + 1) % sides)) else {
                continue;
            };
            let f = Frame::wall(a, e);
            let len = a.distance(e);
            let y0 = level(k);
            let hole = if k == 0 && i == door_side {
                rect(len * 0.5, 0.55, FLOOR, FLOOR + 2.05)
            } else if (looks(i, PI * 0.5) || looks(i, 0.0) || (k > 0 && looks(i, PI)))
                && (k + i) % 2 == 0
                || (k + 1 == storeys && looks(i, PI * 0.5))
            {
                rect(len * 0.5, 0.3, y0 + 0.9, (y0 + 1.75).min(w1 - 0.3))
            } else {
                Vec::new()
            };
            b.of(fabric).tinted(tint);
            b.panel(&f, Vec2::new(0.0, w0), Vec2::new(len, w1), &hole, -t, 0.0);
            if !hole.is_empty() && !(k == 0 && i == door_side) {
                pane(
                    &mut b,
                    &f,
                    &hole,
                    -t * 0.5,
                    glass.wrapping_add((k * 16 + i) as u8),
                );
            }
        }
    }
    // The floors above, each with the well of the flight that comes up to it.
    let xs = |k: usize| {
        if k.is_multiple_of(2) {
            (c.x + 0.2, c.x + 1.2)
        } else {
            (c.x - 1.2, c.x - 0.2)
        }
    };
    let mut wells: Vec<(Vec2, Vec2)> = Vec::new();
    let mut rooms = Vec::new();
    let names = [
        "the meal floor",
        "the stone floor",
        "the bin floor",
        "the dust floor under the cap",
    ];
    b.inner(true);
    for k in 0..storeys {
        if k + 1 < storeys {
            // The flight up from this floor, its head a landing's length from the back wall.
            let (_, run) = steps_of(level(k), level(k + 1));
            let room = (inner(k).powi(2) - 1.5f32.powi(2)).max(0.0).sqrt();
            let head = c.z + room - 1.0;
            let foot = head - run;
            let x = xs(k);
            b.of(mat::WOOD).tinted(wood);
            flight(&mut b, x, foot, head, level(k), level(k + 1));
            let well = (Vec2::new(x.0 - 0.3, foot - 0.5), Vec2::new(x.1 + 0.3, head));
            wells.push(well);
            // (The floor to the inner face of the wall over it: under that
            // wall, which stands in a little, it would lie in its underside
            // and fight it for depth.)
            b.of(mat::WOOD).tinted([120, 92, 62]);
            slab(
                &mut b,
                &flat(inner(k + 1) / cos),
                Some(well),
                level(k + 1) - SLAB,
                level(k + 1),
            );
        }
        // What stands on the floor, on the side the way up does not pass.
        // (The ground floor's way runs from the door on the left.)
        let s = if k.is_multiple_of(2) && k > 0 {
            -1.0
        } else {
            1.0
        };
        let (x0, x1) = if s > 0.0 {
            (c.x + 1.6, c.x + 2.3)
        } else {
            (c.x - 2.3, c.x - 1.6)
        };
        if k == 1 {
            b.of(mat::STONE).tinted([150, 146, 140]);
            let at = Vec3::new((x0 + x1) * 0.5 + s * 0.15, level(k), c.z);
            b.column(at, 0.55, 0.3, 12, 0.0);
            b.column(at + Vec3::Y * 0.3, 0.55, 0.22, 12, 0.0);
            b.of(mat::WOOD).tinted(wood);
            b.block(
                at + Vec3::new(-0.25, 0.52, -0.25),
                at + Vec3::new(0.25, 0.95, 0.25),
            );
        } else if k + 1 < storeys || storeys == 3 {
            b.of(mat::CLOTH).tinted([196, 180, 140]);
            for j in 0..2 {
                let z = c.z - 0.6 + j as f32 * 0.65;
                b.block(
                    Vec3::new(x0, level(k), z),
                    Vec3::new(x1, level(k) + 0.55, z + 0.55),
                );
            }
        }
        let r = inner(k) * 0.7;
        let hi = if k + 1 == storeys {
            top
        } else {
            level(k + 1) - SLAB
        };
        rooms.push(Room {
            kind: if k == 1 {
                RoomKind::Workshop
            } else {
                RoomKind::Store
            },
            name: names.get(k).copied().unwrap_or("a floor"),
            lo: Vec3::new(c.x - r, level(k), c.z - r),
            hi: Vec3::new(c.x + r, hi, c.z + r),
            way: Vec::new(),
        });
    }
    b.inner(false);
    // The cap.
    let rt = outer(storeys - 1) + 0.15;
    let cap_wood = if rng.chance(0.5) {
        [228, 224, 214]
    } else {
        [60, 82, 70]
    };
    let cap = rng.below(3);
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    b.of(mat::WOOD).tinted(cap_wood);
    b.column(at(c.x, top - 0.02, c.z), rt, 0.35, sides, turn);
    let cap_y = top + 0.33;
    let cap_name = match cap {
        0 => {
            let rise = rt * rng.range(0.8, 1.0);
            b.prism(
                &[
                    at(c.x - rt, cap_y, c.z - rt),
                    at(c.x + rt, cap_y, c.z - rt),
                    at(c.x, cap_y + rise, c.z - rt),
                ],
                Vec3::Z * 2.0 * rt,
            );
            "ridged"
        }
        1 => {
            let h = rt * 0.95;
            b.prism(
                &[
                    at(c.x - rt, cap_y, c.z - rt),
                    at(c.x + rt, cap_y, c.z - rt),
                    at(c.x + rt * 0.85, cap_y + h * 0.55, c.z - rt),
                    at(c.x + rt * 0.45, cap_y + h, c.z - rt),
                    at(c.x - rt * 0.45, cap_y + h, c.z - rt),
                    at(c.x - rt * 0.85, cap_y + h * 0.55, c.z - rt),
                ],
                Vec3::Z * (2.0 * rt + 0.6),
            );
            "boat"
        }
        _ => {
            let low = ring(at(c.x, cap_y, c.z), rt, 16, 0.0);
            let mid = ring(at(c.x, cap_y + rt * 0.5, c.z), rt * 0.8, 16, 0.0);
            b.taper(&low, &mid);
            b.cone(&mid, at(c.x, cap_y + rt * 1.05, c.z));
            "domed"
        }
    };
    // The windshaft and its hub, in front of the widest of the tower.
    let hub_y = cap_y + 0.55;
    let hub_z = c.z - r0 - 0.4;
    b.of(mat::WOOD).tinted(wood);
    b.prism(
        &disc(at(c.x, hub_y, c.z - rt + 0.5), 0.22, 8, 0.0),
        Vec3::Z * (hub_z - (c.z - rt + 0.5)),
    );
    b.block(
        at(c.x - 0.32, hub_y - 0.32, hub_z - 0.3),
        at(c.x + 0.32, hub_y + 0.32, hub_z + 0.1),
    );
    let n = *rng.pick(&[4usize, 4, 4, 5, 6]).unwrap_or(&4);
    let reach = rng
        .range(7.5, 9.5)
        .min(w * 0.5 - 0.3)
        .min(hub_y - SAIL_CLEAR);
    let cloth = rng.chance(0.4);
    sails(
        &mut b,
        at(c.x, hub_y, hub_z - 0.38),
        reach,
        n,
        rng.range(0.0, TAU),
        cloth,
        [70, 56, 44],
    );
    // A fantail behind the cap, to turn it to the wind.
    let behind = c.z + rt + if cap == 1 { 1.5 } else { 0.9 };
    let fantail = rng.chance(0.5) && behind + 1.0 < d;
    if fantail {
        let o = at(c.x, cap_y + 1.0, behind);
        b.of(mat::WOOD).tinted(wood);
        b.fine(|b| {
            for s in [-0.3, 0.3] {
                b.bar(
                    &[at(c.x + s, cap_y + 0.2, c.z + rt - 0.3), o + Vec3::X * s],
                    Vec3::X,
                    0.08,
                    0.08,
                    false,
                );
            }
            for i in 0..8 {
                let a = i as f32 / 8.0 * TAU;
                let tip = o + Vec3::new(0.0, a.sin(), a.cos()) * 0.9;
                b.bar(&[o, tip], Vec3::X, 0.05, 0.25, false);
            }
        });
    }
    b.tinted([255; 3]);
    let mut built = Built::from(b);
    let a = inner(0);
    built.doors = vec![Door {
        outside: Vec3::new(c.x - outer(0) - 1.0, 0.0, c.z),
        inside: Vec3::new(c.x - a + 0.9, FLOOR, c.z),
    }];
    built.rooms = rooms;
    let said = format!(
        "tower mill, {what}, {}, {storeys} floors, {n} sails{}, {cap_name} cap{}",
        if sides == 8 { "eight-sided" } else { "round" },
        if cloth { " spread" } else { "" },
        if fantail { ", fantail" } else { "" }
    );
    (built, said)
}

/// A post mill: a timber body of one or two floors on a post, its
/// trestle on four piers, its door at the back up a long ladder of steps,
/// its sails on its front gable.
fn post_mill(lot: &Lot, rng: &mut Rng) -> (Built, String) {
    let mut b = Builder::default();
    let w = lot.size.x;
    let two = rng.chance(0.55);
    let bw = rng.range(3.6, 4.2);
    let bl = if two {
        rng.range(6.1, 6.6)
    } else {
        rng.range(5.4, 6.4)
    };
    let yb = rng.range(3.2, 3.8);
    let t = 0.18;
    let (h1, h2) = if two { (2.35, 2.25) } else { (2.8, 0.0) };
    let wall_top = yb + h1 + h2;
    let cz = (bl * 0.5 + 0.3).max(2.7);
    let cx = w * 0.5;
    let (x0, x1, zf, zb) = (cx - bw * 0.5, cx + bw * 0.5, cz - bl * 0.5, cz + bl * 0.5);
    let (paint, body) = match rng.below(3) {
        0 => ("white", [226, 222, 210]),
        1 => ("tarred", [56, 50, 46]),
        _ => ("bare", [128, 98, 66]),
    };
    let wood = [74, 52, 34];
    let (piers, pier) = if rng.chance(0.5) {
        ("brick", (mat::BRICK, [158, 80, 56]))
    } else {
        ("stone", (mat::STONE, [186, 178, 160]))
    };
    // The trestle: four piers, two crossed beams on them, the post, its quarter bars.
    let reach = 2.3;
    b.of(pier.0).tinted(pier.1);
    for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let p = Vec3::new(cx + dx * reach, 0.0, cz + dz * reach);
        b.block(
            p + Vec3::new(-0.35, -0.3, -0.35),
            p + Vec3::new(0.35, 0.6, 0.35),
        );
    }
    b.of(mat::WOOD).tinted(wood);
    b.block(
        Vec3::new(cx - reach - 0.3, 0.6, cz - 0.17),
        Vec3::new(cx + reach + 0.3, 0.95, cz + 0.17),
    );
    b.block(
        Vec3::new(cx - 0.17, 0.6, cz - reach - 0.3),
        Vec3::new(cx + 0.17, 0.95, cz + reach + 0.3),
    );
    b.block(
        Vec3::new(cx - 0.26, 0.95, cz - 0.26),
        Vec3::new(cx + 0.26, yb - 0.2, cz + 0.26),
    );
    for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let side = if dx == 0.0 { Vec3::X } else { Vec3::Z };
        b.bar(
            &[
                Vec3::new(cx + dx * (reach - 0.1), 0.9, cz + dz * (reach - 0.1)),
                Vec3::new(cx + dx * 0.24, 2.5, cz + dz * 0.24),
            ],
            side,
            0.2,
            0.2,
            false,
        );
    }
    // The body's floor, and its walls of boards with a door at the back.
    b.of(mat::WOOD).tinted([120, 92, 62]);
    b.block(Vec3::new(x0, yb - 0.2, zf), Vec3::new(x1, yb, zb));
    let walls = [
        (Vec3::new(x0, 0.0, zf), Vec3::new(x0, 0.0, zb)),
        (Vec3::new(x1, 0.0, zb), Vec3::new(x1, 0.0, zf)),
        (Vec3::new(x0, 0.0, zb), Vec3::new(x1, 0.0, zb)),
        (Vec3::new(x1, 0.0, zf), Vec3::new(x0, 0.0, zf)),
    ];
    let glass = rng.below(256) as u8;
    for (i, (a, e)) in walls.into_iter().enumerate() {
        let f = Frame::wall(a, e);
        let len = a.distance(e);
        let hole = match i {
            2 => rect(len * 0.5, 0.55, yb, yb + 1.95),
            0 | 1 => rect(len * 0.5, 0.28, yb + 1.0, yb + 1.6),
            _ => Vec::new(),
        };
        b.of(mat::WOOD).tinted(body);
        b.panel(
            &f,
            Vec2::new(0.0, yb - 0.2),
            Vec2::new(len, wall_top),
            &hole,
            -t,
            0.0,
        );
        if i < 2 {
            pane(&mut b, &f, &hole, -t * 0.5, glass.wrapping_add(i as u8));
        }
    }
    // The roof: a gable to the sails and one to the ladder.
    let rise = bw * rng.range(0.4, 0.55);
    b.of(mat::ROOF).tinted([84, 80, 74]);
    b.prism(
        &[
            Vec3::new(x0 - 0.15, wall_top, zf - 0.15),
            Vec3::new(x1 + 0.15, wall_top, zf - 0.15),
            Vec3::new(cx, wall_top + rise, zf - 0.15),
        ],
        Vec3::Z * (bl + 0.3),
    );
    // The ladder: from the door's sill down to the ground behind.
    let (n, run) = steps_of(0.0, yb);
    let rise_l = yb / n as f32;
    let step = run / n as f32;
    b.of(mat::WOOD).tinted(wood);
    for j in 0..n {
        let y = yb - j as f32 * rise_l;
        let z = zb + j as f32 * step;
        b.block(
            Vec3::new(cx - 0.5, y - 0.12, z),
            Vec3::new(cx + 0.5, y, z + step),
        );
    }
    for s in [-1.0, 1.0] {
        b.bar(
            &[
                Vec3::new(cx + s * 0.56, yb - 0.05, zb),
                Vec3::new(cx + s * 0.56, 0.0, zb + run),
            ],
            Vec3::X,
            0.1,
            0.24,
            false,
        );
    }
    // Inside: a flight up to the stone floor, the stones, sacks.
    b.inner(true);
    let mut rooms = vec![Room {
        kind: RoomKind::Workshop,
        name: if two {
            "the spout floor"
        } else {
            "the mill floor"
        },
        lo: Vec3::new(x0 + t, yb, zf + t),
        hi: Vec3::new(x1 - t, yb + h1 - SLAB, zb - t),
        way: Vec::new(),
    }];
    let stones = |b: &mut Builder, at: Vec3| {
        b.of(mat::STONE).tinted([150, 146, 140]);
        b.column(at, 0.55, 0.3, 12, 0.0);
        b.column(at + Vec3::Y * 0.3, 0.55, 0.22, 12, 0.0);
        b.of(mat::WOOD).tinted(wood);
        b.block(
            at + Vec3::new(-0.25, 0.52, -0.25),
            at + Vec3::new(0.25, 0.95, 0.25),
        );
    };
    if two {
        let y2 = yb + h1;
        let fx = (x1 - t - 1.0, x1 - t);
        let foot = zb - t - 0.7;
        let (_, frun) = steps_of(yb, y2);
        let head = foot - frun;
        b.of(mat::WOOD).tinted(wood);
        flight(&mut b, fx, foot, head, yb, y2);
        b.of(mat::WOOD).tinted([120, 92, 62]);
        let well = (
            Vec2::new(fx.0 - 0.45, head),
            Vec2::new(fx.1 + 0.05, foot + 0.5),
        );
        for (lo, hi) in ground(
            Vec2::new(x0 + 0.05, zf + 0.05),
            Vec2::new(x1 - 0.05, zb - 0.05),
            &[well],
        ) {
            b.block(Vec3::new(lo.x, y2 - SLAB, lo.y), Vec3::new(hi.x, y2, hi.y));
        }
        stones(&mut b, Vec3::new(x0 + t + 0.75, y2, zf + t + 0.8));
        b.of(mat::CLOTH).tinted([196, 180, 140]);
        b.block(
            Vec3::new(x0 + t, yb, cz - 0.3),
            Vec3::new(x0 + t + 0.55, yb + 0.55, cz + 0.3),
        );
        rooms.push(Room {
            kind: RoomKind::Workshop,
            name: "the stone floor",
            lo: Vec3::new(x0 + t, y2, zf + t),
            hi: Vec3::new(x1 - t, wall_top, zb - t),
            way: Vec::new(),
        });
    } else {
        stones(&mut b, Vec3::new(cx, yb, zf + t + 0.85));
    }
    b.inner(false);
    // The windshaft out of the front gable, and the sails.
    let hub_y = wall_top + 0.55;
    let hub_z = zf - 0.7;
    b.of(mat::WOOD).tinted(wood);
    b.prism(
        &disc(Vec3::new(cx, hub_y, zf + 0.4), 0.2, 8, 0.0),
        Vec3::Z * (hub_z - zf - 0.4),
    );
    b.block(
        Vec3::new(cx - 0.3, hub_y - 0.3, hub_z - 0.3),
        Vec3::new(cx + 0.3, hub_y + 0.3, hub_z + 0.1),
    );
    let reach = rng
        .range(6.0, 8.5)
        .min(w * 0.5 - 0.3)
        .min(hub_y - SAIL_CLEAR);
    let cloth = rng.chance(0.5);
    sails(
        &mut b,
        Vec3::new(cx, hub_y, hub_z - 0.38),
        reach,
        4,
        rng.range(0.0, TAU),
        cloth,
        [70, 56, 44],
    );
    b.tinted([255; 3]);
    let mut built = Built::from(b);
    built.doors = vec![Door {
        outside: Vec3::new(cx, 0.0, zb + run + 1.0),
        inside: Vec3::new(cx, yb, zb - t - 0.9),
    }];
    built.rooms = rooms;
    let said = format!(
        "post mill, {} floor{}, {piers} piers, {paint}{}",
        if two { 2 } else { 1 },
        if two { "s" } else { "" },
        if cloth { ", spread" } else { "" }
    );
    (built, said)
}

/// A watermill: the town's mill set back from the stream along the lot's
/// front, its wheel in a leat walled in stone that comes in at the lot's
/// back right and goes out to the stream at its front, a sluice gate at
/// the back; for some an overshot launder over the wheel, for some a
/// millpond behind.
fn watermill(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0x3a7e, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let mill_need = Kind::Mill.need();
    let set_back = rng.range(1.5, 2.5).min(d - mill_need.min.y);
    let deep = (d - set_back - rng.range(0.0, 3.0)).clamp(mill_need.min.y, mill_need.max.y);
    let wide = (w - 0.6).clamp(mill_need.min.x, mill_need.max.x);
    let x0 = w - 0.6 - wide;
    let (mill, size) = compose::secular(Kind::Mill, Vec2::new(wide, deep), lot.seed, lot.district);
    let mut built = compose::set(mill, Looks::Front, Vec2::new(x0, set_back), size);
    // The leat: where the mill's wheel turns, walled on both sides, the length of the lot.
    let x1 = x0 + size.x - 2.4;
    let (zm0, zm1) = (set_back, set_back + size.y);
    let mut b = Builder::default();
    let stone = [176, 168, 150];
    b.of(mat::STONE).tinted(stone);
    b.block(
        Vec3::new(x1 + 2.15, -0.3, 0.0),
        Vec3::new(x1 + 2.55, 0.5, d),
    );
    for (z0, z1) in [(0.0, zm0), (zm1, d)] {
        if z1 - z0 > 0.05 {
            b.block(
                Vec3::new(x1 - 0.35, -0.3, z0),
                Vec3::new(x1 + 0.05, 0.5, z1),
            );
        }
    }
    b.of(mat::WATER).tinted([60, 90, 110]);
    b.fine(|b| {
        b.block(
            Vec3::new(x1 + 0.1, -0.3, 0.0),
            Vec3::new(x1 + 2.1, 0.06, zm0 + 0.4),
        );
        b.block(
            Vec3::new(x1 + 0.1, -0.3, zm1 - 0.4),
            Vec3::new(x1 + 2.1, 0.06, d),
        );
    });
    // The sluice: two posts on the walls, a beam, the gate half raised.
    let wood = [70, 50, 34];
    let zs = d - 0.9;
    b.of(mat::WOOD).tinted(wood);
    for x in [x1 - 0.3, x1 + 2.2] {
        b.block(
            Vec3::new(x, 0.5, zs - 0.12),
            Vec3::new(x + 0.25, 1.9, zs + 0.12),
        );
    }
    b.block(
        Vec3::new(x1 - 0.3, 1.7, zs - 0.12),
        Vec3::new(x1 + 2.45, 1.9, zs + 0.12),
    );
    let raised = rng.range(0.3, 0.9);
    b.block(
        Vec3::new(x1 + 0.05, raised - 0.2, zs - 0.05),
        Vec3::new(x1 + 2.15, raised + 0.6, zs + 0.05),
    );
    b.block(
        Vec3::new(x1 + 1.05, raised + 0.6, zs - 0.04),
        Vec3::new(x1 + 1.15, 1.7, zs + 0.04),
    );
    // An overshot launder: a trough on posts from the sluice over the wheel.
    let overshot = rng.chance(0.4);
    if overshot {
        let wheel_z = (zm0 + zm1) * 0.5;
        let (lz0, lz1) = (wheel_z + 0.3, zs - 0.15);
        let ly = 3.4;
        b.of(mat::WOOD).tinted(wood);
        b.block(
            Vec3::new(x1 + 0.6, ly, lz0),
            Vec3::new(x1 + 1.5, ly + 0.08, lz1),
        );
        for x in [x1 + 0.6, x1 + 1.42] {
            b.block(
                Vec3::new(x, ly + 0.08, lz0),
                Vec3::new(x + 0.08, ly + 0.45, lz1),
            );
        }
        let mut z = lz1 - 0.1;
        while z > lz0 + 1.0 {
            b.block(
                Vec3::new(x1 + 2.2, 0.5, z - 0.1),
                Vec3::new(x1 + 2.42, ly + 0.1, z + 0.1),
            );
            b.block(
                Vec3::new(x1 + 1.42, ly - 0.2, z - 0.1),
                Vec3::new(x1 + 2.42, ly, z + 0.1),
            );
            z -= 2.4;
        }
        b.of(mat::WATER).tinted([60, 90, 110]);
        b.fine(|b| {
            b.block(
                Vec3::new(x1 + 0.68, ly + 0.08, lz0),
                Vec3::new(x1 + 1.42, ly + 0.36, lz1),
            )
        });
    }
    // A millpond behind the mill, held by a low bank.
    let pond = d - zm1 > 2.5;
    if pond {
        b.of(mat::STONE).tinted(stone);
        b.block(
            Vec3::new(x0 + 0.4, -0.3, zm1 + 0.6),
            Vec3::new(x1 - 0.35, 0.3, zm1 + 0.9),
        );
        b.block(
            Vec3::new(x0 + 0.4, -0.3, d - 0.3),
            Vec3::new(x1 - 0.35, 0.3, d),
        );
        b.block(
            Vec3::new(x0 + 0.4, -0.3, zm1 + 0.9),
            Vec3::new(x0 + 0.7, 0.3, d - 0.3),
        );
        b.of(mat::WATER).tinted([56, 84, 100]);
        b.fine(|b| {
            b.block(
                Vec3::new(x0 + 0.7, -0.3, zm1 + 0.9),
                Vec3::new(x1 - 0.35, 0.05, d - 0.3),
            )
        });
    }
    b.tinted([255; 3]);
    compose::join(&mut built, Built::from(b));
    let mill = super::secular::spec(
        Kind::Mill,
        &Lot {
            size,
            seed: lot.seed,
            district: lot.district,
        },
    )
    .fingerprint(&Lot {
        size,
        seed: lot.seed,
        district: lot.district,
    });
    let said = format!(
        "{mill}, {}{}",
        if overshot { "overshot" } else { "undershot" },
        if pond { ", pond" } else { "" }
    );
    (built, said)
}
