//! A small castle: a keep and a bailey inside a curtain wall, for a crag's
//! top. The curtain runs round the lot with a wall walk behind its
//! battlements, a tower at each corner and a gatehouse in its front; a
//! stair climbs the inside of its left wall to the walk. The keep stands
//! at the back of the bailey: three or four storeys, a straight flight to
//! each, the last up through a hatch to its battlemented roof, and a
//! dungeon under it; a guardroom on its ground floor, a hall with a hearth
//! over that, chambers above. A large bailey has a hall range too, and
//! every bailey a well. A castle's two front towers are hollow: one goes
//! in from the bailey, climbs the stair inside to the wall walk, and
//! comes down in the other.

use super::compose::{self, Looks};
use super::fittings::{self, Bay, Fit};
use super::fort::{self, crenellated_wall, merlons};
use super::secular::{Flight, stair};
use super::{Built, District, Door, Kind, Lot, Room, RoomKind, rect, slabs, works};
use glam::{Vec2, Vec3};
use gothic::church::FLAME;
use gothic::stone::{Builder, Frame, lancet, mat, ring};
use seed::Rng;
use std::f32::consts::{PI, TAU};

/// The curtain's thickness.
pub(super) const T: f32 = 2.0;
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
/// A hollow tower's wall.
const TOWER_WALL: f32 = 0.7;
/// Slate's colour on a roof.
pub(super) const SLATE: [u8; 3] = [96, 104, 122];
/// What a castle's hollow towers' chambers are called.
pub(super) const TOWER_ROOMS: (&str, &str) = ("a tower's guardroom", "a tower's turret chamber");
/// What a keep's dungeon is called.
pub(super) const DUNGEON: &str = "the keep's dungeon";
/// The vaulted chamber of it, through the door from its stair's foot.
pub(super) const VAULT: &str = "the dungeon's vault";

/// A pane of glass in the opening `hole` of the wall `f` (whose z looks in), `depth` into it.
pub(super) fn pane(b: &mut Builder, f: &Frame, hole: &[Vec2], depth: f32, seed: u8) {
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

/// A drum stage standing at `at` (its floor's middle), `r` across its
/// middle and `high` to its eaves: a ring of wall with a door, as wide as
/// `half` either side, toward each of `doors` (angles round it), under a
/// cone of slate as wide as the drum and twice as tall as it is wide.
pub(super) fn drum(
    b: &mut Builder,
    at: Vec3,
    r: f32,
    high: f32,
    doors: &[f32],
    half: f32,
    tint: [u8; 3],
) {
    const SIDES: usize = 24;
    let thick = (r * 0.2).clamp(0.4, 0.7);
    let side = TAU / SIDES as f32;
    // (A door is as wide as the walk, its sides within the ring's.)
    let open = (half / r).min(1.0).asin();
    let door_top = (high - 0.4).min(2.4);
    let at_r = |a: f32, rr: f32, y: f32| at + Vec3::new(a.cos() * rr, y, a.sin() * rr);
    b.of(mat::STONE).tinted(tint);
    for k in 0..SIDES {
        let (a0, a1) = (k as f32 * side, (k + 1) as f32 * side);
        let mid = (a0 + a1) * 0.5;
        let by_door = doors.iter().any(|&d| {
            let off = (mid - d).rem_euclid(TAU);
            off.min(TAU - off) < open + side * 0.5
        });
        let from = if by_door { door_top } else { 0.0 };
        b.prism(
            &[
                at_r(a0, r - thick, from),
                at_r(a1, r - thick, from),
                at_r(a1, r, from),
                at_r(a0, r, from),
            ],
            Vec3::Y * (high - from),
        );
    }
    b.of(mat::SLATE).tinted(SLATE);
    let eaves = at + Vec3::Y * high;
    b.cone(&ring(eaves, r, SIDES, 0.0), eaves + Vec3::Y * (r * 4.0));
    b.of(mat::STONE).tinted(tint);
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
    /// A castle's: its round towers and its gate's drums rise a storey
    /// over its walk under cones as wide as they are, and its keep, a great
    /// tower, under a pyramid as wide as it is.
    roofs: bool,
    /// A ruin's: its keep has no roof over its top storey.
    open: bool,
}

/// A keep in its bailey as [`raise`] builds it, its curtain broken down:
/// no battlements, each stretch of it standing as high as `wave` (0 to 1,
/// of a place on the lot) says, and its keep with no roof (its slab is
/// stone, as its walls are: a ruin could not tell it from them). What a
/// ruin is made of (`ruin.rs`).
pub(super) fn broken(lot: &Lot, wave: &dyn Fn(Vec2) -> f32) -> (Built, String) {
    raise(Kind::Keep, lot, Some(wave))
}

/// A wall as [`crenellated_wall`] lays it, broken down: stretches of a
/// few metres, each from `foot` up to a part of `top` that `wave` gives.
fn broken_wall(
    b: &mut Builder,
    a: Vec3,
    e: Vec3,
    (foot, top): (f32, f32),
    thick: f32,
    wave: &dyn Fn(Vec2) -> f32,
) {
    let (a, e) = (a.with_y(0.0), e.with_y(0.0));
    let f = Frame::wall(a, e);
    let len = (e - a).length();
    let n = (len / 2.6).ceil().max(1.0) as usize;
    for k in 0..n {
        let (x0, x1) = (len * k as f32 / n as f32, len * (k + 1) as f32 / n as f32);
        let mid = a + f.x * ((x0 + x1) * 0.5);
        let stands = top * (0.25 + 0.7 * wave(Vec2::new(mid.x, mid.z)).clamp(0.0, 1.0));
        b.block_in(&f, Vec3::new(x0, foot, 0.0), Vec3::new(x1, stands, thick));
    }
}

pub(super) fn raise(
    kind: Kind,
    lot: &Lot,
    broken: Option<&dyn Fn(Vec2) -> f32>,
) -> (Built, String) {
    // A castle is a keep in its bailey whose towers are all round and
    // roofed, its gate between two drums, its two front towers hollow.
    let castle = kind == Kind::Castle;
    let rng = &mut Rng::stream(lot.seed, 0xcea5, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let mut p = Plan {
        high: rng.range(6.0, 9.0),
        tower: rng.range(5.0, 6.5),
        round: rng.chance(0.5) || castle,
        drums: rng.chance(0.6) || castle,
        keep: rng
            .range(9.6, 12.0)
            .min(w.min(d) - 2.0 * T - 2.0 * CLEAR - 4.0),
        storeys: 3 + rng.below(2),
        storey: rng.range(3.0, 3.4),
        turrets: rng.chance(0.5) || castle,
        hall: w >= 46.0 && d >= 46.0 && rng.chance(0.8),
        roofs: castle,
        open: broken.is_some(),
    };
    // A castle's keep is a great tower: three times its walls' height.
    if castle {
        p.storeys = ((3.0 * p.high / p.storey).round() as usize).clamp(6, 8);
        p.turrets = false;
    }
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

    // A castle's two front towers are wide, to be hollow: the curtain
    // stops where it meets one's wall (`meet` from the corner), but for a
    // half of its thickness on the outer side, which goes on (to `fill`)
    // under the sill of the tower's door.
    let sf = if castle { rng.range(7.4, 8.2) } else { s };
    let rf = sf * 0.5;
    let (meet, fill) = if castle {
        let ri = rf - TOWER_WALL;
        let reach = |across: f32| rf + (ri * ri - (rf - across).powi(2)).max(0.0).sqrt();
        (reach(T), reach(T * 0.5))
    } else {
        (0.0, 0.0)
    };
    // (Where a wall's merlons begin beside a front tower, and a side
    // wall's stone.)
    let (bare, side) = if castle { (0.0, meet) } else { (s, T) };
    let at = |x: f32, z: f32| Vec3::new(x, 0.0, z);
    let high = (-0.3, h);
    let curtain = |b: &mut Builder, a: Vec3, e: Vec3, bare: (f32, f32)| match broken {
        Some(wave) => broken_wall(b, a, e, high, T, wave),
        None => crenellated_wall(b, a, e, high, T, bare),
    };
    // --- The curtain: front (either side of the gate), back, sides, each
    // with its battlements on the outer edge between the towers.
    curtain(&mut b, at(meet, 0.0), at(gx - g, 0.0), (bare, 3.8));
    curtain(&mut b, at(gx + g, 0.0), at(w - meet, 0.0), (3.8, bare));
    curtain(&mut b, at(w, d), at(0.0, d), (s, s));
    curtain(
        &mut b,
        at(0.0, d - T),
        at(0.0, side),
        (s - T, (bare - T).max(0.0)),
    );
    curtain(
        &mut b,
        at(w, side),
        at(w, d - T),
        ((bare - T).max(0.0), s - T),
    );
    if castle {
        for (a, e) in [
            (at(fill, 0.0), at(meet, 0.0)),
            (at(w - meet, 0.0), at(w - fill, 0.0)),
            (at(0.0, meet), at(0.0, fill)),
            (at(w, fill), at(w, meet)),
        ] {
            crenellated_wall(&mut b, a, e, high, T * 0.5, (0.0, 0.0));
        }
    }
    let mut towers = Vec::new();
    // --- A tower at each corner, its top level with the walk.
    for (cx, cz) in [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)] {
        let sx: f32 = if cx > 0.0 { -1.0 } else { 1.0 };
        let sz: f32 = if cz > 0.0 { -1.0 } else { 1.0 };
        if castle && cz == 0.0 {
            // A castle's front tower: hollow, with a door to the bailey, a
            // stair up inside it to its turret chamber, the walk going in
            // at a door from each wall and out at the other.
            let c = Vec3::new(cx + sx * rf, 0.0, cz + sz * rf);
            let exit = |off: f32| (rf * rf - off * off).max(0.0).sqrt();
            let (wz, wx) = (cz + sz * T * 0.5, cx + sx * T * 0.5);
            let entry = sz.atan2(sx);
            // (Its size, its wall's height and its storey are always
            // ones a stair fits in: a tower refused would be left out.)
            towers.extend(fort::hollow_tower(
                &mut b,
                &fort::Tower {
                    at: c,
                    plan: fort::Plan::Round,
                    turn: 0.0,
                    r: rf,
                    thick: TOWER_WALL,
                    h,
                    upper: p.storey + 0.6,
                    entry,
                    clockwise: sx > 0.0,
                    doors: &[
                        (wz - c.z).atan2(sx * exit(wz - c.z)),
                        (sz * exit(wx - c.x)).atan2(wx - c.x),
                    ],
                    door_half: T * 0.5,
                    slits: &[entry + PI - 0.6, entry + PI + 0.6],
                    top: fort::Top::Cone {
                        rise: rf * 4.0,
                        tint: SLATE,
                    },
                    tint,
                    names: TOWER_ROOMS,
                },
            ));
            continue;
        }
        let (a, e) = (
            Vec3::new(cx, -0.3, cz),
            Vec3::new(cx + sx * s, h, cz + sz * s),
        );
        if p.round {
            let c = Vec3::new(cx + sx * s * 0.5, -0.3, cz + sz * s * 0.5);
            b.column(c, s * 0.5, h + 0.3, 12, 0.0);
            if p.roofs {
                // A castle's: a storey more above the walk under a cone as
                // wide as the tower, the walk going in at a door from each
                // wall and out at the other.
                let r = s * 0.5;
                let exit = |off: f32| (r * r - off * off).max(0.0).sqrt();
                let (wz, wx) = (cz + sz * T * 0.5, cx + sx * T * 0.5);
                let doors = [
                    (wz - c.z).atan2(sx * exit(wz - c.z)),
                    (sz * exit(wx - c.x)).atan2(wx - c.x),
                ];
                drum(
                    &mut b,
                    c.with_y(h),
                    r,
                    p.storey + 0.6,
                    &doors,
                    T * 0.5,
                    tint,
                );
            } else {
                // Merlons round the outer side.
                let out = (-sz).atan2(-sx);
                for i in 0..5 {
                    let a = out + (i as f32 - 2.0) * TAU / 12.0;
                    let q = c.with_y(h) + Vec3::new(a.cos(), 0.0, a.sin()) * (s * 0.5 - 0.35);
                    b.block(q - Vec3::new(0.3, 0.0, 0.3), q + Vec3::new(0.3, 1.2, 0.3));
                }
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
            if p.roofs {
                // A castle's: a storey over the gatehouse, under a cone
                // as wide as the drum.
                drum(&mut b, c.with_y(top), 1.9, p.storey, &[], 0.0, tint);
                continue;
            }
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
    // (The bailey's ground is laid last, round the keep and the hall range,
    // which have floors and cellars of their own.)
    let k = p.keep;
    let footprint = (
        Vec2::new(w - T - CLEAR - k, d - T - CLEAR - k),
        Vec2::new(w - T - CLEAR, d - T - CLEAR),
    );
    // --- The stair up the inside of the left wall to the walk.
    b.of(mat::STONE).tinted(tint);
    let n = (h / 0.2).ceil() as usize;
    let rise_step = h / n as f32;
    let run = 0.28;
    let z0 = sf + 1.5;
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
    let ((x0, kz0), (x1, kz1)) = (footprint.0.into(), footprint.1.into());
    let mut built_rooms = Vec::new();
    let gate = Door {
        outside: Vec3::new(gx, 0.0, -1.6),
        inside: Vec3::new(gx, 0.05, T + 2.0),
    };
    let mut doors = vec![gate];
    let (keep_door, pit) = keep(
        &mut b,
        &p,
        (x0, x1),
        (kz0, kz1),
        tint,
        rng,
        &mut built_rooms,
    );
    doors.push(keep_door);
    // (A tower's chambers are walked to from the gate, across the bailey.)
    for tower in towers {
        doors.push(tower.door);
        built_rooms.extend(tower.rooms.into_iter().map(|mut r| {
            r.way.splice(0..0, [gate.outside, gate.inside]);
            r
        }));
    }
    let mut built = Built::from(b);
    built.pits.push(pit);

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
            Vec2::new(T + 3.0, sf + 1.0),
            well_lot.size,
        ),
    );
    // --- A hall range along the left, its front to the bailey.
    let mut covered = vec![footprint];
    if p.hall {
        let size = Vec2::new(rng.range(12.0, 16.0), rng.range(11.5, 13.0));
        let (hall, size) = compose::secular(
            Kind::Dormitory,
            size,
            seed::mix(lot.seed, 0x4a11),
            District::Clerical,
        );
        let lo = Vec2::new(T + 1.2 + CLEAR, d * 0.36);
        compose::join(&mut built, compose::set(hall, Looks::Right, lo, size));
        covered.push((lo, lo + Looks::Right.extent(size)));
    }
    // --- The bailey's ground, round what stands on it with floors of its own.
    // (Cobbles in a castle; trodden earth on a crag.)
    let mut g = Builder::default();
    if castle {
        g.of(mat::COBBLES).tinted([255; 3]);
    } else {
        g.of(mat::DIRT).tinted([150, 132, 104]);
    }
    slabs(
        &mut g,
        Vec2::new(T, T),
        Vec2::new(w - T, d - T),
        &covered,
        (-0.3, 0.05),
    );
    compose::join_builder(&mut built, g);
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
        lo: Vec3::new(0.5, h, sf),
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
/// inside, a roof behind battlements, a dungeon under it. Returns its
/// door, and the well of the dungeon's stair in its ground floor.
fn keep(
    b: &mut Builder,
    p: &Plan,
    x: (f32, f32),
    z: (f32, f32),
    tint: [u8; 3],
    rng: &mut Rng,
    rooms: &mut Vec<Room>,
) -> (Door, (Vec2, Vec2)) {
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
    // The colour of its banners and its beds' covers.
    let liveries = [[150, 40, 36], [44, 62, 132], [40, 100, 62], [118, 44, 108]];
    let cloth = liveries
        .get(rng.below(liveries.len()))
        .copied()
        .unwrap_or([150, 40, 36]);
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
    // (The floors from the walls' inner faces: into the walls, beside a
    // stair's well a sliver of them would lie in a wall's face and fight
    // it for depth.)
    let inner = (Vec2::new(ix0, iz0), Vec2::new(ix1, iz1));
    // The dungeon under it, and the ground floor round its stair's well.
    let pit = fort::dungeon_pit(b, inner, t, (FLOOR, -0.3), tint);
    dungeon(b, &pit, cloth);
    rooms.push(Room {
        name: DUNGEON,
        ..pit.room.clone()
    });
    rooms.push(Room {
        name: VAULT,
        lo: Vec3::new(pit.chamber.0.x, pit.room.lo.y, pit.chamber.0.y),
        hi: Vec3::new(pit.chamber.1.x, pit.room.hi.y, pit.chamber.1.y),
        ..pit.room.clone()
    });
    b.of(mat::STONE).tinted(tint);
    slabs(b, inner.0, inner.1, &[pit.hole], (-0.3, FLOOR));
    // The roof over the top storey with its hatch (a ruin has none).
    let hatch: Vec<(Vec2, Vec2)> = flights.last().map(Flight::hole).into_iter().collect();
    if !p.open {
        slabs(b, inner.0, inner.1, &hatch, (roof - SLAB, roof));
    }
    // The walls, a storey at a time: front, back, left, right (each frame looks in).
    let side = |a: Vec2, c: Vec2, glazed| {
        let f = Frame::wall(Vec3::new(a.x, 0.0, a.y), Vec3::new(c.x, 0.0, c.y));
        (f, a.distance(c), glazed)
    };
    let walls = [
        side(Vec2::new(x0, z0), Vec2::new(x1, z0), true),
        side(Vec2::new(x1, z1), Vec2::new(x0, z1), true),
        side(Vec2::new(x0, iz1), Vec2::new(x0, iz0), false),
        side(Vec2::new(x1, iz0), Vec2::new(x1, iz1), false),
    ];
    for k in 0..p.storeys {
        let (y0, y1) = (level(k), level(k + 1));
        let foot = if k == 0 { -0.3 } else { y0 };
        for (n, (f, len, glazed)) in walls.iter().enumerate() {
            let c = len * 0.5;
            // (A hearth stands against the back wall of the hall and of
            // the chamber over it: no window there.)
            let hole = if k == 0 && n == 0 {
                rect(c, 0.6, FLOOR, FLOOR + 2.3)
            } else if n == 1 && hearth_on(k) {
                Vec::new()
            } else if *glazed && k > 0 {
                lancet(c, 0.45, y0 + 1.0, y0 + 2.0, 0.6, 5)
            } else {
                rect(c, 0.08, y0 + 0.9, y0 + 2.0)
            };
            b.of(mat::STONE).tinted(tint);
            b.panel(f, Vec2::new(0.0, foot), Vec2::new(*len, y1), &hole, 0.0, t);
            if *glazed && k > 0 && !hole.is_empty() {
                pane(b, f, &hole, t * 0.5, glass.wrapping_add((k * 4 + n) as u8));
            }
            // A sconce on each storey: on the front wall (on the ground
            // floor the back, the door being in the front), beside its
            // opening, between the stairs.
            if n == usize::from(k == 0) {
                let u = gothic::church::beside(&hole);
                let wall = f.at(Vec2::new(u, 0.0), t);
                let out = (f.at(Vec2::new(u, 0.0), t + 1.0) - wall).normalize_or(Vec3::Z);
                gothic::church::sconce(b, wall, out, y0, 9.0);
                b.of(mat::STONE).tinted(tint);
            }
        }
    }
    // The door's leaf of studded planks, stood open against the wall.
    b.of(mat::DOOR).tinted([255; 3]);
    b.block(
        Vec3::new(mid + 0.62, -0.1, z0 - 0.07),
        Vec3::new(mid + 1.72, FLOOR + 2.3, z0),
    );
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
            Vec3::new(hi.x, roof + if p.roofs { p.storey } else { 0.5 }, hi.y),
        );
    }
    if p.roofs {
        // A castle's keep: its top walled a storey high round its roof,
        // under a pyramid as wide as the keep, as tall as it is wide.
        let eaves = roof + p.storey;
        let half = (x1 - x0).max(z1 - z0) * 0.5 + 0.4;
        let centre = Vec3::new((x0 + x1) * 0.5, eaves, (z0 + z1) * 0.5);
        b.of(mat::SLATE).tinted(SLATE);
        b.cone(
            &ring(
                centre,
                half * std::f32::consts::SQRT_2,
                4,
                std::f32::consts::FRAC_PI_4,
            ),
            centre + Vec3::Y * half * 2.0,
        );
        b.of(mat::STONE).tinted(tint);
    } else {
        let round = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)].map(|(x, z)| Vec3::new(x, 0.0, z));
        for (&a, &e) in round.iter().zip(round.iter().cycle().skip(1)) {
            merlons(b, a, e, roof + 0.5, 0.5);
        }
    }
    if p.turrets {
        for (cx, cz) in [(x0, z0), (x1, z0), (x1, z1), (x0, z1)] {
            let c = Vec3::new(cx, roof, cz);
            let sx = if cx > mid { -1.0 } else { 1.0 };
            let sz = if cz > (z0 + z1) * 0.5 { -1.0 } else { 1.0 };
            let (up, cap) = (2.6, 2.0);
            b.block(c, c + Vec3::new(sx * 1.6, up, sz * 1.6));
            b.of(mat::SLATE).tinted(SLATE);
            b.cone(
                &ring(c + Vec3::new(sx * 0.8, up, sz * 0.8), 1.1, 8, 0.0),
                c + Vec3::new(sx * 0.8, up + cap, sz * 0.8),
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
            slabs(b, inner.0, inner.1, &wells, (y1 - SLAB, y1));
        }
        if let Some(f) = flights.get(k) {
            b.of(mat::STONE).tinted(tint);
            stair(b, f, y0, y1);
        }
        furnish(b, k, inner, y0, y1 - SLAB - y0, cloth);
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
    let door = Door {
        outside: Vec3::new(mid, 0.05, z0 - 1.0),
        inside: Vec3::new(mid, FLOOR, z0 + t + 0.9),
    };
    (door, pit.hole)
}

/// Whether storey `k` of a keep has a hearth: its hall, and the lord's
/// chamber over it.
fn hearth_on(k: usize) -> bool {
    k == 1 || k == 2
}

/// The colour of a keep's timber.
pub(super) const WOOD: [u8; 3] = [90, 64, 40];

/// What stands on storey `k` of a keep, whose floor at `y` lies between
/// the walls' inner faces `inner` under a ceiling `high` over it: a
/// guardroom on the ground, the hall over it, the lord's chamber over
/// that, then chambers and guardrooms by turns. A flight climbs the back
/// of one side wall and the well of the flight below is by the other, so
/// things stand clear of both: down the middle of the floor, against the
/// middle of the back wall, and against the front wall beside its door or
/// window, on the side the storey's own flight is not.
fn furnish(b: &mut Builder, k: usize, inner: (Vec2, Vec2), y: f32, high: f32, cloth: [u8; 3]) {
    let (lo, hi) = inner;
    let (wide, deep) = (hi.x - lo.x, hi.y - lo.y);
    let mid = (lo.x + hi.x) * 0.5;
    let middle = Bay {
        at: Vec3::new(lo.x + 2.6, y, lo.y + 2.2),
        along: Vec3::Z,
        out: Vec3::X,
        len: deep - 5.0,
        deep: wide - 5.2,
    };
    let back = Bay {
        at: Vec3::new(lo.x + 2.5, y, hi.y),
        along: Vec3::X,
        out: -Vec3::Z,
        len: wide - 5.0,
        deep: 0.95,
    };
    let front = |from: f32, to: f32| Bay {
        at: Vec3::new(from, y, lo.y),
        along: Vec3::X,
        out: Vec3::Z,
        len: to - from,
        deep: 0.95,
    };
    let beside = if k.is_multiple_of(2) {
        front(lo.x + 0.3, mid - 1.3)
    } else {
        front(mid + 1.6, hi.x - 0.3)
    };
    // The middle of the floor as one row of things or two, each stood
    // along its middle.
    let row = middle.out_by(((middle.deep - 0.9) * 0.5).max(0.0));
    let rows = if row.len >= 3.0 {
        vec![
            row.part(0.0, row.len * 0.5 - 0.15),
            row.part(row.len * 0.5 + 0.15, row.len),
        ]
    } else {
        vec![row]
    };
    let fit = Fit {
        wood: WOOD,
        cloth,
        high,
        light: true,
    };
    match k {
        0 => {
            let bays: Vec<Bay> = [beside].into_iter().chain(rows).collect();
            fittings::furnish_guardroom(b, &bays, &fit);
        }
        1 => {
            let hangings = [front(mid - 2.6, mid - 1.6), front(mid + 1.6, mid + 2.6)];
            fittings::furnish_great_hall(b, &middle, Some(&back), &hangings, &[beside], &fit);
        }
        2 => {
            let bays: Vec<Bay> = [beside].into_iter().chain(rows).collect();
            fittings::furnish_chamber(b, Some(&back), &bays, &fit);
        }
        _ if !k.is_multiple_of(2) => {
            let bays: Vec<Bay> = [beside, back].into_iter().chain(rows).collect();
            fittings::furnish_chamber(b, None, &bays, &fit);
        }
        _ => {
            let bays: Vec<Bay> = [beside].into_iter().chain(rows).chain([back]).collect();
            fittings::furnish_guardroom(b, &bays, &fit);
        }
    }
}

/// What stands in a keep's dungeon: a cell behind bars across the back of
/// its vaulted chamber, barrels and crates along its walls, a dim sconce.
fn dungeon(b: &mut Builder, pit: &fort::Pit, cloth: [u8; 3]) {
    const CELL: f32 = 1.8;
    let (lo, hi) = pit.chamber;
    let mid = (lo.x + hi.x) * 0.5;
    let cell = Bay {
        at: Vec3::new(lo.x, pit.floor, hi.y),
        along: Vec3::X,
        out: -Vec3::Z,
        len: hi.x - lo.x,
        deep: CELL,
    };
    let bays = [
        // Along the far side wall, before the cell.
        Bay {
            at: Vec3::new(hi.x, pit.floor, lo.y + 0.5),
            along: Vec3::Z,
            out: -Vec3::X,
            len: hi.y - CELL - 1.0 - lo.y,
            deep: 1.0,
        },
        // Against the front wall, beside the door.
        Bay {
            at: Vec3::new(mid + 1.3, pit.floor, lo.y),
            along: Vec3::X,
            out: Vec3::Z,
            len: hi.x - 0.6 - mid - 1.3,
            deep: 1.0,
        },
        // The wall the stair is behind: the sconce's.
        Bay {
            at: Vec3::new(lo.x, pit.floor, lo.y + 0.6),
            along: Vec3::Z,
            out: Vec3::X,
            len: 2.0,
            deep: 1.0,
        },
    ];
    let was = b.inner_now();
    b.inner(true);
    fittings::furnish_dungeon(
        b,
        Some((&cell, [false, false])),
        &bays,
        &Fit {
            wood: WOOD,
            cloth,
            high: 2.8,
            light: true,
        },
    );
    b.inner(was);
}
