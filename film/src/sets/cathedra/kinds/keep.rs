//! A small castle: a keep and a bailey inside a curtain wall, for a crag's
//! top. The curtain runs round the lot with a wall walk behind its
//! battlements, a tower at each corner and a gatehouse in its front; a
//! stair climbs the inside of its left wall to the walk. The keep stands
//! at the back of the bailey: three or four storeys, a straight flight to
//! each, the last up through a hatch to its battlemented roof. A large
//! bailey has a hall range too, and every bailey a well.

use super::compose::{self, Looks};
use super::{Built, District, Door, Kind, Lot, Need, Room, RoomKind, ground, works};
use crate::sets::cathedra::church::FLAME;
use crate::sets::cathedra::geom::{Builder, Frame, lancet, mat, ring};
use glam::{Vec2, Vec3};
use seed::Rng;
use std::f32::consts::TAU;

/// The curtain's thickness.
const T: f32 = 2.0;
/// The keep's walls, a floor's thickness, a stair's run and the landing behind its head.
const WALL: f32 = 1.2;
const SLAB: f32 = 0.22;
const RUN: f32 = 0.26;
const STAIR: f32 = 1.0;
const LANDING: f32 = 1.4;
/// The keep's ground floor over the bailey.
const FLOOR: f32 = 0.2;
/// How far anything stands from a wall with windows in it.
const CLEAR: f32 = 3.6;

pub fn need(_: Kind) -> Need {
    Need {
        min: Vec2::splat(30.0),
        max: Vec2::splat(60.0),
        around: false,
    }
}

/// Merlons along the line from `a` to `b` (level, at the wall's top `y`),
/// `thick` deep, on the side the frame's z looks to from the line.
fn merlons(b: &mut Builder, a: Vec3, e: Vec3, y: f32, thick: f32) {
    let len = (e - a).with_y(0.0).length();
    if len < 1.2 {
        return;
    }
    let f = Frame::wall(a.with_y(0.0), e.with_y(0.0));
    let n = ((len + 0.8) / 1.8).floor().max(1.0) as usize;
    let gap = (len - n as f32 * 1.0) / (n as f32 - 1.0).max(1.0);
    for k in 0..n {
        let x = if n == 1 {
            (len - 1.0) * 0.5
        } else {
            k as f32 * (1.0 + gap)
        };
        b.block_in(&f, Vec3::new(x, y, 0.0), Vec3::new(x + 1.0, y + 1.2, thick));
    }
}

/// A pane of glass in the opening `hole` of the wall `f` (whose z looks in), `depth` into it.
fn pane(b: &mut Builder, f: &Frame, hole: &[Vec2], depth: f32, seed: u8) {
    let (lo, hi) = hole.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), &p| {
        (lo.min(p), hi.max(p))
    });
    let pts: Vec<Vec3> = hole.iter().rev().map(|&p| f.at(p, depth)).collect();
    let hw = (hi.x - lo.x) * 0.5;
    let local = f.moved((lo.x + hi.x) * 0.5, lo.y, 0.0);
    b.of_all([mat::GLASS, seed, 0, (hw * 20.0).min(255.0) as u8]);
    b.tinted([255, (hw * 20.0).min(255.0) as u8, 0]);
    b.mapped(local, |b| b.face(&pts));
    b.tinted([255; 3]);
}

fn rect(x: f32, hw: f32, sill: f32, top: f32) -> Vec<Vec2> {
    vec![
        Vec2::new(x + hw, sill),
        Vec2::new(x + hw, top),
        Vec2::new(x - hw, top),
        Vec2::new(x - hw, sill),
    ]
}

/// One storey's flight in the keep: along which side, from its foot to its head.
struct Flight {
    x: (f32, f32),
    well: (f32, f32),
    z: (f32, f32),
    steps: usize,
}

impl Flight {
    fn hole(&self) -> (Vec2, Vec2) {
        (
            Vec2::new(self.well.0, self.z.0),
            Vec2::new(self.well.1, self.z.1),
        )
    }
}

/// What tells two castles apart, and how each is built.
struct Plan {
    high: f32,
    tower: f32,
    round: bool,
    drums: bool,
    keep: f32,
    storeys: usize,
    storey: f32,
    turrets: bool,
    hall: bool,
}

/// What stands on `lot`, and what tells it apart from others of its kind.
pub fn build(_: Kind, lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xcea5, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let p = Plan {
        high: rng.range(6.0, 9.0),
        tower: rng.range(5.0, 6.5),
        round: rng.chance(0.5),
        drums: rng.chance(0.6),
        keep: rng
            .range(9.6, 12.0)
            .min(w.min(d) - 2.0 * T - 2.0 * CLEAR - 4.0),
        storeys: 3 + rng.below(2),
        storey: rng.range(3.0, 3.4),
        turrets: rng.chance(0.5),
        hall: w >= 46.0 && d >= 46.0 && rng.chance(0.8),
    };
    let stone = [
        [176, 170, 156],
        [196, 184, 156],
        [150, 140, 128],
        [184, 150, 120],
    ];
    let tint = stone
        .get(rng.below(stone.len()))
        .copied()
        .unwrap_or([176; 3]);
    let mut b = Builder::default();
    b.of(mat::STONE).tinted(tint);
    let h = p.high;
    let s = p.tower;
    let gx = w * 0.5;
    let gw = 3.2;
    let g = gw * 0.5 + 1.0;

    // --- The curtain: front (either side of the gate), back, sides.
    b.block(Vec3::new(0.0, -0.3, 0.0), Vec3::new(gx - g, h, T));
    b.block(Vec3::new(gx + g, -0.3, 0.0), Vec3::new(w, h, T));
    b.block(Vec3::new(0.0, -0.3, d - T), Vec3::new(w, h, d));
    b.block(Vec3::new(0.0, -0.3, T), Vec3::new(T, h, d - T));
    b.block(Vec3::new(w - T, -0.3, T), Vec3::new(w, h, d - T));
    // Its battlements, on the outer edge between the towers.
    merlons(
        &mut b,
        Vec3::new(s, 0.0, 0.0),
        Vec3::new(gx - g - 1.9 * 2.0, 0.0, 0.0),
        h,
        0.5,
    );
    merlons(
        &mut b,
        Vec3::new(gx + g + 3.8, 0.0, 0.0),
        Vec3::new(w - s, 0.0, 0.0),
        h,
        0.5,
    );
    merlons(
        &mut b,
        Vec3::new(w - s, 0.0, d),
        Vec3::new(s, 0.0, d),
        h,
        0.5,
    );
    merlons(
        &mut b,
        Vec3::new(0.0, 0.0, d - s),
        Vec3::new(0.0, 0.0, s),
        h,
        0.5,
    );
    merlons(
        &mut b,
        Vec3::new(w, 0.0, s),
        Vec3::new(w, 0.0, d - s),
        h,
        0.5,
    );
    // --- A tower at each corner, its top level with the walk.
    for (cx, cz) in [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)] {
        let sx: f32 = if cx > 0.0 { -1.0 } else { 1.0 };
        let sz: f32 = if cz > 0.0 { -1.0 } else { 1.0 };
        let (a, e) = (
            Vec3::new(cx, -0.3, cz),
            Vec3::new(cx + sx * s, h, cz + sz * s),
        );
        if p.round {
            let c = Vec3::new(cx + sx * s * 0.5, -0.3, cz + sz * s * 0.5);
            b.column(c, s * 0.5, h + 0.3, 12, 0.0);
            // Merlons round the outer side.
            let out = (-sz).atan2(-sx);
            for i in 0..5 {
                let a = out + (i as f32 - 2.0) * TAU / 12.0;
                let q = c.with_y(h) + Vec3::new(a.cos(), 0.0, a.sin()) * (s * 0.5 - 0.35);
                b.block(q - Vec3::new(0.3, 0.0, 0.3), q + Vec3::new(0.3, 1.2, 0.3));
            }
        } else {
            b.block(a, e);
            let corner = Vec3::new(cx, 0.0, cz);
            // Along both outer faces, the frame's z turned into the tower.
            let (u, v) = (Vec3::X * sx * s, Vec3::Z * sz * s);
            let (p0, p1) = if sx * sz > 0.0 {
                (corner + v, corner + u)
            } else {
                (corner + u, corner + v)
            };
            merlons(&mut b, p0, corner, h, 0.5);
            merlons(&mut b, corner, p1, h, 0.5);
        }
    }
    // --- The gatehouse: a passage through a block over the gap, a grille over it.
    let top = h + if p.drums { 2.5 } else { 4.0 };
    let f = Frame::wall(Vec3::new(gx - g, 0.0, -1.0), Vec3::new(gx + g, 0.0, -1.0));
    let (spring, rise) = (3.0, 1.6);
    let deep = T + 2.0;
    b.panel(
        &f,
        Vec2::new(0.0, -0.3),
        Vec2::new(2.0 * g, top),
        &lancet(g, gw * 0.5, 0.0, spring, rise, 8),
        0.0,
        deep,
    );
    merlons(
        &mut b,
        Vec3::new(gx - g, 0.0, -1.0),
        Vec3::new(gx + g, 0.0, -1.0),
        top,
        0.5,
    );
    merlons(
        &mut b,
        Vec3::new(gx + g, 0.0, deep - 1.0),
        Vec3::new(gx - g, 0.0, deep - 1.0),
        top,
        0.5,
    );
    if p.drums {
        for side in [-1.0, 1.0] {
            let c = Vec3::new(gx + side * (g + 1.6), -0.3, 0.6);
            b.column(c, 1.9, top + 0.3, 10, 0.0);
            for i in 0..4 {
                let a = -std::f32::consts::FRAC_PI_2 + side * (i as f32 - 0.5) * TAU / 10.0;
                let q = c.with_y(top) + Vec3::new(a.cos(), 0.0, a.sin()) * 1.55;
                b.block(
                    q - Vec3::new(0.28, 0.0, 0.28),
                    q + Vec3::new(0.28, 1.2, 0.28),
                );
            }
        }
    }
    // The portcullis, drawn up: its foot well over a head.
    b.of(mat::IRON).tinted([60, 56, 52]);
    b.fine(|b| {
        for k in 0..7 {
            let x = gx - gw * 0.5 + gw * (k as f32 + 0.5) / 7.0;
            b.block(
                Vec3::new(x - 0.04, 2.9, 0.3),
                Vec3::new(x + 0.04, spring + rise + 0.3, 0.38),
            );
        }
        b.block(
            Vec3::new(gx - gw * 0.5, 3.0, 0.29),
            Vec3::new(gx + gw * 0.5, 3.08, 0.39),
        );
    });
    b.of(mat::STONE).tinted(tint);
    b.light(Vec3::new(gx, 2.6, T + 1.6), FLAME * 1.3, 14.0);
    // --- The bailey's ground.
    b.of(mat::DIRT).tinted([150, 132, 104]);
    b.block(Vec3::new(T, -0.3, T), Vec3::new(w - T, 0.05, d - T));
    // --- The stair up the inside of the left wall to the walk.
    b.of(mat::STONE).tinted(tint);
    let n = (h / 0.2).ceil() as usize;
    let rise_step = h / n as f32;
    let run = 0.28;
    let z0 = s + 1.5;
    for i in 0..n {
        b.block(
            Vec3::new(T - 0.05, -0.3, z0 + i as f32 * run),
            Vec3::new(
                T + 1.2,
                (i + 1) as f32 * rise_step,
                z0 + (i + 1) as f32 * run,
            ),
        );
    }
    b.tinted([255; 3]);

    // --- The keep.
    let k = p.keep;
    let (x0, x1) = (w - T - CLEAR - k, w - T - CLEAR);
    let (kz0, kz1) = (d - T - CLEAR - k, d - T - CLEAR);
    let mut built_rooms = Vec::new();
    let mut doors = vec![Door {
        outside: Vec3::new(gx, 0.0, -1.6),
        inside: Vec3::new(gx, 0.05, T + 2.0),
    }];
    let keep_door = keep(
        &mut b,
        &p,
        (x0, x1),
        (kz0, kz1),
        tint,
        rng,
        &mut built_rooms,
    );
    doors.push(keep_door);
    let mut built = Built::from(b);

    // --- A well in the bailey's front left.
    let well_lot = Lot {
        size: Vec2::splat(5.0),
        seed: seed::mix(lot.seed, 0x3e11),
        district: lot.district,
    };
    compose::join(
        &mut built,
        compose::set(
            works::well(&well_lot),
            Looks::Front,
            Vec2::new(T + 3.0, p.tower + 1.0),
            well_lot.size,
        ),
    );
    // --- A hall range along the left, its front to the bailey.
    if p.hall {
        let size = Vec2::new(rng.range(12.0, 16.0), rng.range(11.5, 13.0));
        let (hall, size) = compose::secular(
            Kind::Dormitory,
            size,
            seed::mix(lot.seed, 0x4a11),
            District::Clerical,
        );
        compose::join(
            &mut built,
            compose::set(
                hall,
                Looks::Right,
                Vec2::new(T + 1.2 + CLEAR, d * 0.36),
                size,
            ),
        );
    }
    built.doors.extend(doors);
    built.rooms.extend(built_rooms);
    built.rooms.push(Room {
        kind: RoomKind::Yard,
        name: "the bailey",
        lo: Vec3::new(T, 0.0, T),
        hi: Vec3::new(w - T, 4.0, d - T),
        way: Vec::new(),
    });
    built.rooms.push(Room {
        kind: RoomKind::Roof,
        name: "the wall walk",
        lo: Vec3::new(0.5, h, s),
        hi: Vec3::new(T, h + 2.2, d - s),
        way: Vec::new(),
    });
    let said = format!(
        "{} towers, {}, a keep of {} storeys{}{}",
        if p.round { "round" } else { "square" },
        if p.drums {
            "a gate between drums"
        } else {
            "a gate tower"
        },
        p.storeys,
        if p.turrets { " with turrets" } else { "" },
        if p.hall { ", a hall" } else { "" },
    );
    (built, said)
}

/// The keep over `x` and `z` (its outer faces): walls a storey at a time
/// with a door in the front, slits and glazed windows, floors and flights
/// inside, a roof behind battlements. Returns its door.
fn keep(
    b: &mut Builder,
    p: &Plan,
    x: (f32, f32),
    z: (f32, f32),
    tint: [u8; 3],
    rng: &mut Rng,
    rooms: &mut Vec<Room>,
) -> Door {
    const NAMES: [&str; 4] = [
        "the keep's store",
        "the keep's hall",
        "the keep's great chamber",
        "the keep's upper chamber",
    ];
    let (x0, x1) = x;
    let (z0, z1) = z;
    let t = WALL;
    let (ix0, ix1, iz0, iz1) = (x0 + t, x1 - t, z0 + t, z1 - t);
    let level = |k: usize| FLOOR + k as f32 * p.storey;
    let roof = level(p.storeys);
    let glass = rng.below(256) as u8;
    let mid = (x0 + x1) * 0.5;
    // Each storey's flight: along the other side from the one below, climbing to the back.
    let flights: Vec<Flight> = (0..p.storeys)
        .map(|k| {
            let steps = ((level(k + 1) - level(k)) / 0.21).ceil() as usize;
            let head = iz1 - LANDING;
            let (fx, well) = if k % 2 == 0 {
                ((ix1 - STAIR, ix1), (ix1 - STAIR - 0.4, ix1))
            } else {
                ((ix0, ix0 + STAIR), (ix0, ix0 + STAIR + 0.4))
            };
            Flight {
                x: fx,
                well,
                z: (head - steps as f32 * RUN, head),
                steps,
            }
        })
        .collect();
    b.of(mat::STONE).tinted(tint);
    // The ground floor, and the roof over the top storey with its hatch.
    b.block(
        Vec3::new(ix0 - 0.05, -0.3, iz0 - 0.05),
        Vec3::new(ix1 + 0.05, FLOOR, iz1 + 0.05),
    );
    // (The floors over each storey from the walls' inner faces: into the
    // walls, beside a stair's well a sliver of them would lie in a wall's
    // face and fight it for depth.)
    let inner = (Vec2::new(ix0, iz0), Vec2::new(ix1, iz1));
    let hatch: Vec<(Vec2, Vec2)> = flights.last().map(Flight::hole).into_iter().collect();
    for (lo, hi) in ground(inner.0, inner.1, &hatch) {
        b.block(
            Vec3::new(lo.x, roof - SLAB, lo.y),
            Vec3::new(hi.x, roof, hi.y),
        );
    }
    // The walls, a storey at a time: front, back, left, right (each frame looks in).
    let walls = [
        (
            Frame::wall(Vec3::new(x0, 0.0, z0), Vec3::new(x1, 0.0, z0)),
            x1 - x0,
            true,
        ),
        (
            Frame::wall(Vec3::new(x1, 0.0, z1), Vec3::new(x0, 0.0, z1)),
            x1 - x0,
            true,
        ),
        (
            Frame::wall(Vec3::new(x0, 0.0, iz1), Vec3::new(x0, 0.0, iz0)),
            iz1 - iz0,
            false,
        ),
        (
            Frame::wall(Vec3::new(x1, 0.0, iz0), Vec3::new(x1, 0.0, iz1)),
            iz1 - iz0,
            false,
        ),
    ];
    for k in 0..p.storeys {
        let (y0, y1) = (level(k), level(k + 1));
        let foot = if k == 0 { -0.3 } else { y0 };
        for (n, (f, len, glazed)) in walls.iter().enumerate() {
            let c = len * 0.5;
            let hole = if k == 0 && n == 0 {
                rect(c, 0.6, FLOOR, FLOOR + 2.3)
            } else if *glazed && k > 0 {
                lancet(c, 0.45, y0 + 1.0, y0 + 2.0, 0.6, 5)
            } else {
                rect(c, 0.08, y0 + 0.9, y0 + 2.0)
            };
            b.of(mat::STONE).tinted(tint);
            b.panel(f, Vec2::new(0.0, foot), Vec2::new(*len, y1), &hole, 0.0, t);
            if *glazed && k > 0 {
                pane(b, f, &hole, t * 0.5, glass.wrapping_add((k * 4 + n) as u8));
            }
        }
    }
    // The parapet and its merlons, and turrets at the corners.
    b.of(mat::STONE).tinted(tint);
    for (lo, hi) in [
        (Vec2::new(x0, z0), Vec2::new(x1, iz0)),
        (Vec2::new(x0, iz1), Vec2::new(x1, z1)),
        (Vec2::new(x0, iz0), Vec2::new(ix0, iz1)),
        (Vec2::new(ix1, iz0), Vec2::new(x1, iz1)),
    ] {
        b.block(
            Vec3::new(lo.x, roof, lo.y),
            Vec3::new(hi.x, roof + 0.5, hi.y),
        );
    }
    merlons(
        b,
        Vec3::new(x0, 0.0, z0),
        Vec3::new(x1, 0.0, z0),
        roof + 0.5,
        0.5,
    );
    merlons(
        b,
        Vec3::new(x1, 0.0, z1),
        Vec3::new(x0, 0.0, z1),
        roof + 0.5,
        0.5,
    );
    merlons(
        b,
        Vec3::new(x0, 0.0, z1),
        Vec3::new(x0, 0.0, z0),
        roof + 0.5,
        0.5,
    );
    merlons(
        b,
        Vec3::new(x1, 0.0, z0),
        Vec3::new(x1, 0.0, z1),
        roof + 0.5,
        0.5,
    );
    if p.turrets {
        for (cx, cz) in [(x0, z0), (x1, z0), (x1, z1), (x0, z1)] {
            let c = Vec3::new(cx, roof, cz);
            let sx = if cx > mid { -1.0 } else { 1.0 };
            let sz = if cz > (z0 + z1) * 0.5 { -1.0 } else { 1.0 };
            b.block(c, c + Vec3::new(sx * 1.6, 2.6, sz * 1.6));
            b.of(mat::ROOF).tinted([84, 90, 96]);
            b.cone(
                &ring(c + Vec3::new(sx * 0.8, 2.6, sz * 0.8), 1.1, 8, 0.0),
                c + Vec3::new(sx * 0.8, 4.6, sz * 0.8),
            );
            b.of(mat::STONE).tinted(tint);
        }
    }
    // --- Inside: floors with their wells, the flights, a light a storey.
    b.inner(true);
    for k in 0..p.storeys {
        let (y0, y1) = (level(k), level(k + 1));
        if k + 1 < p.storeys {
            let wells: Vec<(Vec2, Vec2)> = flights.get(k).map(Flight::hole).into_iter().collect();
            b.of(mat::WOOD).tinted([90, 64, 40]);
            for (lo, hi) in ground(inner.0, inner.1, &wells) {
                b.block(Vec3::new(lo.x, y1 - SLAB, lo.y), Vec3::new(hi.x, y1, hi.y));
            }
        }
        if let Some(f) = flights.get(k) {
            b.of(mat::STONE).tinted(tint);
            let rise = (y1 - y0) / f.steps as f32;
            for i in 0..f.steps {
                let zz = f.z.0 + i as f32 * RUN;
                b.block(
                    Vec3::new(f.x.0, y0 - 0.02, zz),
                    Vec3::new(f.x.1, y0 + (i + 1) as f32 * rise, zz + RUN),
                );
            }
        }
        b.light(
            Vec3::new(mid, y0 + 2.3, (iz0 + iz1) * 0.5),
            FLAME * 1.1,
            9.0,
        );
        rooms.push(Room {
            kind: if k == 1 {
                RoomKind::Hall
            } else if k == 0 {
                RoomKind::Store
            } else {
                RoomKind::Chamber
            },
            name: NAMES.get(k).copied().unwrap_or("a chamber"),
            lo: Vec3::new(ix0, y0, iz0),
            hi: Vec3::new(ix1, y1 - SLAB, iz1),
            way: Vec::new(),
        });
    }
    b.inner(false);
    b.tinted([255; 3]);
    rooms.push(Room {
        kind: RoomKind::Roof,
        name: "the keep's roof",
        lo: Vec3::new(ix0, roof, iz0),
        hi: Vec3::new(ix1, roof + 2.0, iz1),
        way: Vec::new(),
    });
    Door {
        outside: Vec3::new(mid, 0.05, z0 - 1.0),
        inside: Vec3::new(mid, FLOOR, z0 + t + 0.9),
    }
}
