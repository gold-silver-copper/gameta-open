//! What stands by the road: wayside shrines, gallows, a quarry.

use super::compose::{self, Looks};
use super::{Built, District, Door, Kind, Lot, Need, Room, RoomKind};
use crate::sets::cathedra::church::FLAME;
use crate::sets::cathedra::geom::{Builder, Frame, lancet, mat, ring};
use glam::{Vec2, Vec3};
use seed::Rng;
use std::f32::consts::{FRAC_PI_8, TAU};

pub fn need(kind: Kind) -> Need {
    let (min, max, around) = match kind {
        Kind::Shrine => (Vec2::splat(5.0), Vec2::splat(9.0), true),
        Kind::Gallows => (Vec2::splat(5.5), Vec2::splat(9.0), true),
        _ => (Vec2::new(26.0, 20.0), Vec2::new(48.0, 36.0), false),
    };
    Need { min, max, around }
}

/// What stands on `lot`, and what tells it apart from others of its kind.
pub fn build(kind: Kind, lot: &Lot) -> (Built, String) {
    match kind {
        Kind::Shrine => shrine(lot),
        Kind::Gallows => gallows(lot),
        _ => quarry(lot),
    }
}

/// Stone of the country round about: a grey limestone, a cream one, a red
/// sandstone, a dark gritstone.
const STONES: [[u8; 3]; 4] = [
    [178, 174, 164],
    [214, 200, 168],
    [176, 110, 84],
    [128, 120, 108],
];

fn stone(rng: &mut Rng) -> (usize, [u8; 3]) {
    let i = rng.below(STONES.len());
    (i, STONES.get(i).copied().unwrap_or([180; 3]))
}

const WOODS: [[u8; 3]; 3] = [[74, 50, 32], [58, 40, 26], [92, 64, 40]];

/// A little roofed box open to the front with a figure in it, on a shaft
/// or a post whose top is at `y0`.
fn niche(b: &mut Builder, c: Vec3, y0: f32, body: (u8, [u8; 3]), roof: (u8, [u8; 3]), lamp: bool) {
    let (hx, hz, h) = (0.42, 0.32, 0.75);
    let at = |x: f32, y: f32, z: f32| c + Vec3::new(x, y, z);
    b.of(body.0).tinted(body.1);
    b.block(at(-hx, y0, -hz), at(hx, y0 + 0.1, hz));
    b.block(at(-hx, y0 + 0.1, hz - 0.1), at(hx, y0 + h, hz));
    for s in [-1.0, 1.0] {
        let (x0, x1) = if s < 0.0 {
            (-hx, -hx + 0.08)
        } else {
            (hx - 0.08, hx)
        };
        b.block(at(x0, y0 + 0.1, -hz), at(x1, y0 + h, hz - 0.1));
    }
    b.block(
        at(-hx - 0.05, y0 + h, -hz - 0.05),
        at(hx + 0.05, y0 + h + 0.1, hz + 0.05),
    );
    let top = y0 + h + 0.1;
    b.of(roof.0).tinted(roof.1);
    b.prism(
        &[
            at(-hx - 0.14, top, -hz - 0.14),
            at(hx + 0.14, top, -hz - 0.14),
            at(0.0, top + 0.45, -hz - 0.14),
        ],
        Vec3::Z * (2.0 * hz + 0.28),
    );
    // A little cross on the gable's point.
    b.of(body.0).tinted(body.1);
    b.block(
        at(-0.03, top + 0.4, -hz - 0.1),
        at(0.03, top + 0.75, -hz - 0.04),
    );
    b.block(
        at(-0.12, top + 0.58, -hz - 0.1),
        at(0.12, top + 0.64, -hz - 0.04),
    );
    // The figure, painted.
    b.of(mat::STONE).tinted([160, 70, 60]);
    b.column(at(0.0, y0 + 0.1, 0.04), 0.08, 0.36, 6, 0.0);
    b.of(mat::STONE).tinted([226, 200, 170]);
    b.block(at(-0.05, y0 + 0.46, -0.01), at(0.05, y0 + 0.56, 0.09));
    b.tinted([255; 3]);
    if lamp {
        let p = at(0.26, y0 + 0.1, -0.12);
        b.of(mat::GLOW);
        b.fine(|b| b.column(p, 0.04, 0.1, 4, 0.0));
        b.of(mat::STONE);
        b.light(p + Vec3::new(0.0, 0.2, -0.3), FLAME * 0.8, 6.0);
    }
}

/// A shrine by the road: a figure in a roofed niche on a stone shaft or a
/// timber post, or a little chapel one walks into, open to the road.
fn shrine(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0x5421, 1);
    let mut b = Builder::default();
    let c = Vec3::new(lot.size.x * 0.5, 0.0, lot.size.y * 0.5);
    let (which, tint) = stone(rng);
    let roof = if rng.chance(0.5) {
        (mat::TILE, [150, 72, 44])
    } else {
        (mat::ROOF, [84, 90, 96])
    };
    let lamp = rng.chance(0.6);
    let form = rng.below(3);
    let mut doors = Vec::new();
    let mut rooms = Vec::new();
    let said = match form {
        0 => {
            b.of(mat::STONE).tinted(tint);
            let steps = 1 + rng.below(2);
            for i in 0..steps {
                let r = 0.9 - i as f32 * 0.25;
                let y0 = if i == 0 { -0.3 } else { i as f32 * 0.22 };
                b.block(
                    c + Vec3::new(-r, y0, -r),
                    c + Vec3::new(r, (i + 1) as f32 * 0.22, r),
                );
            }
            let base = steps as f32 * 0.22;
            let tall = rng.range(1.5, 2.1);
            b.column(c + Vec3::Y * base, 0.24, tall, 8, FRAC_PI_8);
            niche(&mut b, c, base + tall, (mat::STONE, tint), roof, lamp);
            format!("a niche on a shaft of {steps} steps")
        }
        1 => {
            let wood = WOODS
                .get(rng.below(WOODS.len()))
                .copied()
                .unwrap_or([70, 50, 30]);
            let tall = rng.range(1.6, 2.0);
            b.of(mat::WOOD).tinted(wood);
            b.block(
                c + Vec3::new(-0.1, -0.3, -0.1),
                c + Vec3::new(0.1, tall, 0.1),
            );
            // Two braces under the box.
            for s in [-1.0, 1.0] {
                b.bar(
                    &[
                        c + Vec3::new(0.0, tall - 0.55, 0.0),
                        c + Vec3::new(s * 0.36, tall + 0.02, 0.0),
                    ],
                    Vec3::Z,
                    0.08,
                    0.08,
                    false,
                );
            }
            niche(&mut b, c, tall, (mat::WOOD, wood), roof, lamp);
            "a niche on a post".to_string()
        }
        _ => {
            let t = 0.32;
            let iw = rng.range(2.2, 2.8).min(lot.size.x - 1.8 - 2.0 * t);
            let id = rng.range(2.4, 3.2).min(lot.size.y - 1.8 - 2.0 * t);
            let h = rng.range(2.9, 3.4);
            let (x0, x1) = (c.x - iw * 0.5 - t, c.x + iw * 0.5 + t);
            let (z0, z1) = (c.z - id * 0.5 - t, c.z + id * 0.5 + t);
            let floor = 0.12;
            b.of(mat::STONE).tinted(tint);
            b.block(Vec3::new(x0, -0.3, z0), Vec3::new(x1, floor, z1));
            b.block(Vec3::new(x0, -0.3, z0), Vec3::new(x0 + t, h, z1));
            b.block(Vec3::new(x1 - t, -0.3, z0), Vec3::new(x1, h, z1));
            b.block(Vec3::new(x0 + t, -0.3, z1 - t), Vec3::new(x1 - t, h, z1));
            let f = Frame::wall(Vec3::new(x0 + t, 0.0, z0), Vec3::new(x1 - t, 0.0, z0));
            let (hw, rise) = (0.7, 0.75);
            let spring = (h - 0.3 - rise).min(2.0);
            b.panel(
                &f,
                Vec2::new(0.0, -0.3),
                Vec2::new(iw, h),
                &lancet(iw * 0.5, hw, floor, spring, rise, 6),
                0.0,
                t,
            );
            let pitch = rng.range(0.7, 1.0);
            let half = iw * 0.5 + t + 0.25;
            b.of(roof.0).tinted(roof.1);
            b.prism(
                &[
                    Vec3::new(x0 - 0.25, h, z0 - 0.25),
                    Vec3::new(x1 + 0.25, h, z0 - 0.25),
                    Vec3::new(c.x, h + half * pitch, z0 - 0.25),
                ],
                Vec3::Z * (z1 - z0 + 0.5),
            );
            // The altar, the figure on it, its candles.
            b.of(mat::STONE).tinted(tint);
            b.block(
                Vec3::new(c.x - 0.5, floor, z1 - t - 0.55),
                Vec3::new(c.x + 0.5, 1.0, z1 - t),
            );
            b.of(mat::STONE).tinted([60, 90, 150]);
            b.column(Vec3::new(c.x, 1.0, z1 - t - 0.22), 0.1, 0.5, 6, 0.0);
            b.of(mat::STONE).tinted([226, 200, 170]);
            b.block(
                Vec3::new(c.x - 0.06, 1.5, z1 - t - 0.28),
                Vec3::new(c.x + 0.06, 1.62, z1 - t - 0.16),
            );
            for s in [-1.0, 1.0] {
                let p = Vec3::new(c.x + s * 0.36, 1.0, z1 - t - 0.3);
                b.of(mat::WAX);
                b.column(p, 0.03, 0.14, 4, 0.0);
                b.of(mat::GLOW);
                b.fine(|b| b.column(p + Vec3::Y * 0.14, 0.02, 0.05, 4, 0.0));
            }
            b.of(mat::STONE).tinted([255; 3]);
            b.light(Vec3::new(c.x, 1.45, z1 - t - 0.7), FLAME * 0.9, 6.0);
            let door = Door {
                outside: Vec3::new(c.x, 0.0, z0 - 1.0),
                inside: Vec3::new(c.x, floor, z0 + t + 0.8),
            };
            rooms.push(Room {
                kind: RoomKind::Chapel,
                name: "the shrine",
                lo: Vec3::new(x0 + t, floor, z0 + t),
                hi: Vec3::new(x1 - t, h - 0.2, z1 - t),
                way: vec![door.outside, door.inside],
            });
            doors.push(door);
            "a little chapel".to_string()
        }
    };
    b.tinted([255; 3]);
    let mut built = Built::from(b);
    built.doors = doors;
    built.rooms = rooms;
    let roofed = if roof.0 == mat::TILE {
        "tiled"
    } else {
        "slated"
    };
    let lit = if lamp || form == 2 { ", lit" } else { "" };
    (built, format!("{said}, {roofed}, stone {which}{lit}"))
}

/// Gallows on a mound: two posts and a beam, three posts and three beams
/// (a "triple tree"), or a gibbet's post and arm with its cage.
fn gallows(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0x6a11, 1);
    let mut b = Builder::default();
    let c = Vec3::new(lot.size.x * 0.5, 0.0, lot.size.y * 0.5);
    let r = (lot.size.min_element() * 0.5 - 0.2).min(rng.range(2.4, 3.4));
    let high = rng.range(0.35, 0.6);
    let sides = *rng.pick(&[8usize, 10, 12]).unwrap_or(&10);
    let top_r = r * 0.62;
    b.of(mat::GRASS).tinted([150, 150, 110]);
    b.taper(
        &ring(c - Vec3::Y * 0.3, r, sides, 0.0),
        &ring(c + Vec3::Y * high, top_r, sides, 0.0),
    );
    let wood = WOODS
        .get(rng.below(WOODS.len()))
        .copied()
        .unwrap_or([70, 50, 30]);
    let tall = high + rng.range(3.4, 3.9);
    let post = |b: &mut Builder, p: Vec3| {
        b.block(
            Vec3::new(p.x - 0.13, high - 0.2, p.z - 0.13),
            Vec3::new(p.x + 0.13, tall, p.z + 0.13),
        );
    };
    let beam = |b: &mut Builder, a: Vec3, e: Vec3| {
        let (a, e) = (a.with_y(tall - 0.12), e.with_y(tall - 0.12));
        let along = (e - a).normalize_or(Vec3::X) * 0.2;
        b.bar(&[a - along, e + along], Vec3::Y, 0.24, 0.24, false);
    };
    let rope = |b: &mut Builder, p: Vec3| {
        b.of(mat::CLOTH).tinted([150, 128, 90]);
        b.fine(|b| {
            b.bar(
                &[p.with_y(tall - 0.24), p.with_y(tall - 1.0)],
                Vec3::X,
                0.03,
                0.03,
                false,
            );
            b.column(p.with_y(tall - 1.32), 0.1, 0.32, 5, 0.0);
        });
        b.of(mat::WOOD).tinted(wood);
    };
    let form = rng.below(3);
    b.of(mat::WOOD).tinted(wood);
    let said = match form {
        0 => {
            let half = (rng.range(0.9, 1.3)).min(top_r - 0.25);
            let (p, q) = (c - Vec3::X * half, c + Vec3::X * half);
            post(&mut b, p);
            post(&mut b, q);
            beam(&mut b, p, q);
            for (foot, s) in [(p, 1.0), (q, -1.0)] {
                b.bar(
                    &[
                        foot.with_y(tall - 0.9),
                        (foot + Vec3::X * s * 0.6).with_y(tall - 0.14),
                    ],
                    Vec3::Z,
                    0.12,
                    0.12,
                    false,
                );
            }
            let n = 1 + rng.below(2);
            for k in 0..n {
                rope(
                    &mut b,
                    c + Vec3::X * half * (k as f32 - (n - 1) as f32 * 0.5),
                );
            }
            format!("two posts, {n} ropes")
        }
        1 => {
            let rr = top_r - 0.25;
            let turn = rng.range(0.0, TAU);
            let corners: Vec<Vec3> = (0..3)
                .map(|i| {
                    let a = turn + i as f32 * TAU / 3.0;
                    c + Vec3::new(a.cos(), 0.0, a.sin()) * rr
                })
                .collect();
            for &p in &corners {
                post(&mut b, p);
            }
            for i in 0..3 {
                let (Some(&a), Some(&e)) = (corners.get(i), corners.get((i + 1) % 3)) else {
                    continue;
                };
                beam(&mut b, a, e);
            }
            let ropes = rng.below(3);
            for i in 0..ropes {
                let (Some(&a), Some(&e)) = (corners.get(i), corners.get((i + 1) % 3)) else {
                    continue;
                };
                rope(&mut b, (a + e) * 0.5);
            }
            format!("a triple tree, {ropes} ropes")
        }
        _ => {
            let p = c - Vec3::X * 0.5;
            post(&mut b, p);
            let arm = (top_r + 0.5).min(lot.size.x * 0.5 - 0.3);
            let end = p + Vec3::X * arm;
            b.block(
                Vec3::new(p.x - 0.13, tall - 0.24, p.z - 0.12),
                Vec3::new(end.x + 0.1, tall, p.z + 0.12),
            );
            b.bar(
                &[
                    p.with_y(tall - 1.0) + Vec3::X * 0.12,
                    p.with_y(tall - 0.22) + Vec3::X * 0.8,
                ],
                Vec3::Z,
                0.12,
                0.12,
                false,
            );
            // The cage, on its chain.
            b.of(mat::IRON).tinted([70, 64, 60]);
            b.fine(|b| {
                b.bar(
                    &[end.with_y(tall - 0.24), end.with_y(tall - 0.6)],
                    Vec3::X,
                    0.04,
                    0.04,
                    false,
                )
            });
            let cage = end.with_y(tall - 1.45);
            for i in 0..6 {
                let a = i as f32 / 6.0 * TAU;
                let q = cage + Vec3::new(a.cos(), 0.0, a.sin()) * 0.28;
                b.block(
                    q - Vec3::new(0.025, 0.0, 0.025),
                    q + Vec3::new(0.025, 0.85, 0.025),
                );
            }
            b.column(cage - Vec3::Y * 0.05, 0.32, 0.06, 6, 0.0);
            b.column(cage + Vec3::Y * 0.85, 0.32, 0.06, 6, 0.0);
            "a gibbet and its cage".to_string()
        }
    };
    b.tinted([255; 3]);
    (Built::from(b), format!("{said}, a mound of {sides} sides"))
}

/// A quarry cut into a hill at the back of its lot: a face in two to four
/// benches, rough steps up its side, a derrick to lift the blocks, blocks
/// lying cut, and a lodge for the masons by the road.
fn quarry(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0x9a44, 1);
    let mut b = Builder::default();
    let (w, d) = (lot.size.x, lot.size.y);
    let (which, rock) = stone(rng);
    let ledge = rng.range(1.9, 2.6);
    // The face's foot is clear of the lodge's back windows; what is left
    // of the lot in front of it is the floor.
    const LODGE_BACK: f32 = 1.6 + 9.0;
    let clear = LODGE_BACK + 3.6;
    let room = ((d - clear - 1.0) / ledge).floor().max(1.0) as usize;
    let benches = (2 + rng.below(3)).min(room);
    let high = rng.range(2.2, 3.0) * benches as f32;
    let foot = (d - benches as f32 * ledge - 1.0).max(clear);
    b.of(mat::PAVING).tinted([150, 140, 124]);
    b.block(Vec3::new(0.0, -0.3, 0.0), Vec3::new(w, 0.03, foot));
    // The benches: each a block of rock on the one below, set back by a ledge.
    b.of(mat::STONE).tinted(rock);
    let mut tops = Vec::new();
    for k in 0..benches {
        let z = foot + k as f32 * ledge;
        let (y0, y1) = (
            if k == 0 {
                -0.3
            } else {
                high * k as f32 / benches as f32
            },
            high * (k + 1) as f32 / benches as f32,
        );
        // Each bench's face is a little broken: three blocks a little apart in depth.
        let n = 3;
        for i in 0..n {
            let (x0, x1) = (w * i as f32 / n as f32, w * (i + 1) as f32 / n as f32);
            let jut = rng.range(0.0, 0.35);
            b.block(Vec3::new(x0, y0, z - jut), Vec3::new(x1, y1, d));
        }
        tops.push((z, y1));
    }
    // The sides of the cut, stepping down to the floor.
    for (x0, x1, least) in [(0.0, 1.6, clear), (w - 1.6, w, 2.0)] {
        let mut z = foot;
        let mut y = high * 0.7;
        while y > 0.6 && z - 2.2 >= least {
            let z0 = z - 2.2;
            b.block(Vec3::new(x0, -0.3, z0), Vec3::new(x1, y, z));
            z = z0;
            y -= high * 0.25;
        }
    }
    // Rough steps up the left of the face, from ledge to ledge.
    let sx = 2.2;
    let mut floor = 0.03;
    let mut z = foot - 1.0;
    for &(zk, yk) in &tops {
        let n = ((yk - floor) / 0.25).ceil().max(1.0) as usize;
        let rise = (yk - floor) / n as f32;
        // Up along x on the ledge (or the floor) below, against the face.
        for i in 0..n {
            b.block(
                Vec3::new(sx + i as f32 * 0.3, floor - 0.02, z),
                Vec3::new(
                    sx + (i + 1) as f32 * 0.3 + 0.3,
                    floor + (i + 1) as f32 * rise,
                    zk + 0.01,
                ),
            );
        }
        floor = yk;
        z = zk + 0.2;
        if zk + ledge > d - 0.5 {
            break;
        }
    }
    // A derrick: a mast, a jib leaning to the face, a windlass at its foot.
    let wood = WOODS
        .get(rng.below(WOODS.len()))
        .copied()
        .unwrap_or([70, 50, 30]);
    let mast = Vec3::new(w * rng.range(0.55, 0.7), 0.03, foot - rng.range(3.0, 4.0));
    let tall = rng.range(6.0, 8.0).min(high + 3.0);
    b.of(mat::WOOD).tinted(wood);
    b.block(
        mast + Vec3::new(-0.15, -0.3, -0.15),
        mast + Vec3::new(0.15, tall, 0.15),
    );
    let tip = mast
        + Vec3::new(
            0.0,
            tall * 0.85,
            (foot - mast.z + 1.2).min(d - mast.z - 0.5),
        );
    b.bar(&[mast + Vec3::Y * 1.0, tip], Vec3::X, 0.18, 0.18, false);
    let stays = rng.chance(0.6);
    if stays {
        for s in [-1.0, 1.0] {
            b.bar(
                &[
                    mast + Vec3::new(s * 2.2, -0.2, -2.0),
                    mast + Vec3::Y * (tall - 0.3),
                ],
                Vec3::X,
                0.14,
                0.14,
                false,
            );
        }
    }
    for s in [-1.0, 1.0] {
        b.block(
            mast + Vec3::new(s * 0.7 - 0.08, -0.3, -0.9),
            mast + Vec3::new(s * 0.7 + 0.08, 1.0, -0.74),
        );
    }
    b.prism(
        &ring(mast + Vec3::new(-0.78, 0.82, -0.82), 0.14, 8, 0.0)
            .into_iter()
            .map(|p| {
                let q = p - (mast + Vec3::new(-0.78, 0.82, -0.82));
                mast + Vec3::new(-0.78, 0.82 + q.z, -0.82 + q.x)
            })
            .collect::<Vec<_>>(),
        Vec3::X * 1.56,
    );
    // A block on the rope, high.
    b.of(mat::STONE).tinted(rock);
    let hang = tip - Vec3::Y * 1.2;
    b.block(
        hang - Vec3::new(0.4, 0.35, 0.3),
        hang + Vec3::new(0.4, 0.0, 0.3),
    );
    b.of(mat::CLOTH).tinted([150, 128, 90]);
    b.fine(|b| b.bar(&[tip, hang], Vec3::X, 0.04, 0.04, false));
    // Blocks lying cut, in a row along the right of the floor.
    b.of(mat::STONE).tinted(rock);
    let mut x = w - 2.6;
    let rows = 2 + rng.below(4);
    for _ in 0..rows {
        let (lx, ly, lz) = (
            rng.range(0.9, 1.4),
            rng.range(0.5, 0.7),
            rng.range(0.6, 0.9),
        );
        let z = 2.0 + rng.range(0.0, 1.0);
        b.block(Vec3::new(x - lx, -0.3, z), Vec3::new(x, ly, z + lz));
        if rng.chance(0.5) {
            b.block(
                Vec3::new(x - lx * 0.9, ly, z + 0.05),
                Vec3::new(x - 0.1, ly + 0.5, z + lz - 0.05),
            );
        }
        x -= lx + 0.6;
        if x < w * 0.6 {
            break;
        }
    }
    b.tinted([255; 3]);
    let mut built = Built::from(b);
    // The masons' lodge, by the road on the left.
    let size = Vec2::new(rng.range(6.0, 7.5), LODGE_BACK - 1.6);
    let (lodge, size) = compose::secular(
        Kind::Cottage,
        size,
        seed::mix(lot.seed, 0x10d6e),
        District::Poor,
    );
    compose::join(
        &mut built,
        compose::set(lodge, Looks::Front, Vec2::new(0.6, 1.6), size),
    );
    built.rooms.push(Room {
        kind: RoomKind::Yard,
        name: "the quarry floor",
        lo: Vec3::new(size.x + 1.0, 0.0, 0.0),
        hi: Vec3::new(w - 0.5, 3.0, foot - 0.5),
        way: Vec::new(),
    });
    (
        built,
        format!(
            "{benches} benches of {:.0} m, stone {which}{}",
            (high / 3.0).round() * 3.0,
            if stays { ", stayed" } else { "" }
        ),
    )
}
