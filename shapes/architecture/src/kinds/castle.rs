//! A castle's own buildings, each on a lot of its own, for a castle laid
//! out in wards (`compound.rs`): the barbican its lane comes in through, a
//! hollow tower for each corner of its curtain, its great hall and its
//! chapel. The town's wall (`works::wall`) is its curtain: a barbican's
//! roof and a corner tower's upper floor are level with that wall's walk
//! ([`works::WALK`]), and open onto it where it comes in.

use super::fittings::{self, Bay, Fit};
use super::fort;
use super::keep::{SLATE, WOOD, drum, pane};
use super::{Built, Door, Lot, Room, RoomKind, rect, slabs, works};
use glam::{Vec2, Vec3};
use gothic::church::{FLAME, sconce};
use gothic::stone::{Builder, Frame, circle, lancet, mat};
use seed::Rng;

/// A corner tower: half its side, and its lot (the tower at its left, a
/// strip for its door's leaf to stand open on at its right).
pub const TOWER_HALF: f32 = 4.4;
pub const TOWER: Vec2 = Vec2::new(2.0 * TOWER_HALF + 1.1, 2.0 * TOWER_HALF);
/// How far behind a barbican's front the middle of the curtain's walk
/// comes in at its sides, from its back.
pub const BARBICAN_WALK: f32 = 1.7;
/// A paved floor's colour, and how far a hall's and a chapel's floor
/// stands over the ground.
const PAVED: [u8; 3] = [150, 140, 128];
const FLOOR: f32 = 0.12;

/// The stones a castle is built of.
const STONES: [(&str, [u8; 3]); 4] = [
    ("grey", [176, 170, 156]),
    ("buff", [196, 184, 156]),
    ("dark", [150, 140, 128]),
    ("red", [184, 150, 120]),
];

fn stone(rng: &mut Rng) -> (&'static str, [u8; 3]) {
    STONES
        .get(rng.below(STONES.len()))
        .copied()
        .unwrap_or(("grey", [176; 3]))
}

/// The colour of a castle's banners.
fn livery(rng: &mut Rng) -> [u8; 3] {
    let liveries = [[150, 40, 36], [44, 62, 132], [40, 100, 62], [118, 44, 108]];
    liveries
        .get(rng.below(liveries.len()))
        .copied()
        .unwrap_or([150, 40, 36])
}

/// A barbican: the castle's outer gate. Its lane comes in at the lot's
/// front (the field's side) under a pointed arch between two drum towers,
/// through a vaulted passage with its portcullis drawn up, and out at the
/// back into the bailey. Off the passage, on one hand a guardroom, on the
/// other a stair (two flights about a landing) up to the roof, which is
/// level with the curtain's walk and open to it on either side near the
/// back; on the roof, over the passage, the winch chamber under a slate
/// pyramid.
pub(super) fn barbican(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xba5b, 1);
    let (name, tint) = stone(rng);
    let tall = rng.chance(0.5);
    let cloth = livery(rng);
    let (w, d) = (lot.size.x, lot.size.y);
    let (t, top) = (1.0, works::WALK);
    let mid = w * 0.5;
    let (p0, p1) = (mid - 3.0, mid + 3.0);
    let hw = 2.7;
    let (zf, zb) = (t, d - t);
    // (The drums stand into the towers behind them this far.)
    let clear = 5.0;
    let mut b = Builder::default();
    b.of(mat::STONE).tinted(tint);
    // The two towers' outer walls, and their sides to the passage: the
    // stair's door in the left, the guardroom's in the right (so each way
    // in is on the lane's level, whatever the ground does beside it).
    for (x0, x1) in [(0.0, p0), (p1, w)] {
        b.block(Vec3::new(x0, -0.3, 0.0), Vec3::new(x1, top, t));
        b.block(Vec3::new(x0, -0.3, zb), Vec3::new(x1, top, d));
    }
    b.block(Vec3::new(0.0, -0.3, zf), Vec3::new(t, top, zb));
    b.block(Vec3::new(w - t, -0.3, zf), Vec3::new(w, top, zb));
    let stair_door = zb - 0.65;
    let guard_door = (clear + zb) * 0.5;
    let left = Frame::wall(Vec3::new(p0 - t, 0.0, zf), Vec3::new(p0 - t, 0.0, zb));
    b.panel(
        &left,
        Vec2::new(0.0, -0.3),
        Vec2::new(zb - zf, top),
        &lancet(stair_door - zf, 0.5, 0.0, 2.1, 0.6, 4),
        -t,
        0.0,
    );
    let right = Frame::wall(Vec3::new(p1 + t, 0.0, zb), Vec3::new(p1 + t, 0.0, zf));
    b.panel(
        &right,
        Vec2::new(0.0, -0.3),
        Vec2::new(zb - zf, top),
        &lancet(zb - guard_door, 0.5, 0.0, 2.1, 0.6, 4),
        -t,
        0.0,
    );
    // The passage's pointed arches at either face, the stone over it.
    for z0 in [0.0, zb] {
        let f = Frame::wall(Vec3::new(p0, 0.0, z0), Vec3::new(p1, 0.0, z0));
        b.panel(
            &f,
            Vec2::new(0.0, -0.3),
            Vec2::new(p1 - p0, top),
            &lancet(mid - p0, hw, 0.0, 2.6, hw * 1.4, 8),
            0.0,
            t,
        );
    }
    b.block(Vec3::new(p0, 7.0, zf), Vec3::new(p1, top, zb));
    // The drums before the towers, a storey over the roof under their cones.
    let storey = if tall { 3.8 } else { 2.8 };
    for cx in [3.0, w - 3.0] {
        let c = Vec3::new(cx, -0.3, 1.5);
        b.column(c, 3.0, top + 0.3, 12, 0.0);
        drum(&mut b, c.with_y(top), 3.0, storey, &[], 0.0, tint);
    }
    // The roof: open over the stair's last flight.
    let (fx, foot, landing) = (p0 * 0.5, zb - 1.2, 4.4);
    let (steps, run) = (22, 0.26);
    let z1 = foot - steps as f32 * run;
    let hatch = (Vec2::new(fx, z1), Vec2::new(p0 - t, foot));
    slabs(
        &mut b,
        Vec2::ZERO,
        Vec2::new(p0, d),
        &[hatch],
        (top - 0.2, top),
    );
    b.block(Vec3::new(p1, top - 0.2, 0.0), Vec3::new(w, top, d));
    // Its battlements: between the drums, along the back, and down each
    // side as far as where the curtain's walk comes in.
    let merlon = |b: &mut Builder, a: Vec2, c: Vec2| works::merlons(b, top, a, c);
    let walk = d - BARBICAN_WALK;
    merlon(&mut b, Vec2::new(6.3, 0.25), Vec2::new(w - 6.3, 0.25));
    merlon(
        &mut b,
        Vec2::new(0.25, d - 0.25),
        Vec2::new(w - 0.25, d - 0.25),
    );
    for x in [0.25, w - 0.25] {
        merlon(&mut b, Vec2::new(x, 3.3), Vec2::new(x, walk - 1.8));
    }
    // The winch chamber on the roof over the passage: its door in its back.
    let (cx0, cx1, cz0, cz1) = (p0 - 0.5, p1 + 0.5, clear, d - 3.4);
    let (ct, ch) = (0.5, 3.2);
    let f = Frame::wall(Vec3::new(cx0, 0.0, cz0), Vec3::new(cx1, 0.0, cz0));
    b.panel(
        &f,
        Vec2::new(0.0, top),
        Vec2::new(cx1 - cx0, top + ch),
        &rect((cx1 - cx0) * 0.5, 0.08, top + 1.0, top + 2.2),
        0.0,
        ct,
    );
    b.block(
        Vec3::new(cx0, top, cz0 + ct),
        Vec3::new(cx0 + ct, top + ch, cz1),
    );
    b.block(
        Vec3::new(cx1 - ct, top, cz0 + ct),
        Vec3::new(cx1, top + ch, cz1),
    );
    b.block(
        Vec3::new(cx0 + ct, top, cz1 - ct),
        Vec3::new(mid - 0.6, top + ch, cz1),
    );
    b.block(
        Vec3::new(mid + 0.6, top, cz1 - ct),
        Vec3::new(cx1 - ct, top + ch, cz1),
    );
    b.block(
        Vec3::new(mid - 0.6, top + 2.2, cz1 - ct),
        Vec3::new(mid + 0.6, top + ch, cz1),
    );
    b.of(mat::SLATE).tinted(SLATE);
    b.cone(
        &[
            Vec3::new(cx0 - 0.3, top + ch, cz0 - 0.3),
            Vec3::new(cx0 - 0.3, top + ch, cz1 + 0.3),
            Vec3::new(cx1 + 0.3, top + ch, cz1 + 0.3),
            Vec3::new(cx1 + 0.3, top + ch, cz0 - 0.3),
        ],
        Vec3::new(mid, top + ch + 3.6, (cz0 + cz1) * 0.5),
    );
    // The passage: cobbles underfoot, a rib vault behind the portcullis,
    // which is drawn up out of a head's way inside the outer arch.
    b.of(mat::COBBLES).tinted([255; 3]);
    b.block(Vec3::new(p0, -0.3, zf), Vec3::new(p1, 0.03, zb));
    fort::vaulted_ceiling(
        &mut b,
        Vec2::new(p0, zf + 0.5),
        Vec2::new(p1, zb),
        (1, 2),
        4.6,
        2.3,
        tint,
    );
    // (It hangs in the stone: its bars go up into the slab over the
    // passage, and its foot runs into a guide rail down each jamb.)
    b.of(mat::IRON).tinted([60, 56, 52]);
    b.fine(|b| {
        let n = 9;
        for k in 0..n {
            let x = mid - hw + 2.0 * hw * (k as f32 + 0.5) / n as f32;
            b.block(
                Vec3::new(x - 0.04, 4.4, zf + 0.15),
                Vec3::new(x + 0.04, 7.05, zf + 0.25),
            );
        }
        b.block(
            Vec3::new(p0 + 0.04, 4.4, zf + 0.13),
            Vec3::new(p1 - 0.04, 4.5, zf + 0.27),
        );
        for x in [p0 - 0.02, p1 - 0.08] {
            b.block(
                Vec3::new(x, 0.0, zf + 0.11),
                Vec3::new(x + 0.1, 7.05, zf + 0.29),
            );
        }
    });
    // The guardroom's floor, and the floor over it.
    let guard = 3.6;
    b.of(mat::FLOOR).tinted(PAVED);
    b.block(Vec3::new(p1 + t, -0.3, zf), Vec3::new(w - t, 0.04, zb));
    b.of(mat::STONE).tinted(tint);
    b.block(
        Vec3::new(p1 + t, guard, zf),
        Vec3::new(w - t, guard + 0.3, zb),
    );

    // --- The inside: the stair, the guardroom's things, the winch, the lights.
    b.inner(true);
    b.of(mat::STONE).tinted(tint);
    // Up along the tower's outer wall from the door at the back, a landing
    // at the front, back up to the hatch.
    for i in 0..steps {
        let z = foot - i as f32 * run;
        b.block(
            Vec3::new(t, -0.02, z - run),
            Vec3::new(fx, (i + 1) as f32 * landing / steps as f32, z),
        );
    }
    b.block(Vec3::new(t, -0.02, zf), Vec3::new(p0 - t, landing, z1));
    for i in 0..steps {
        let z = z1 + i as f32 * run;
        b.block(
            Vec3::new(fx, landing - 0.02, z),
            Vec3::new(
                p0 - t,
                landing + (i + 1) as f32 * (top - 0.2 - landing) / steps as f32,
                z + run,
            ),
        );
    }
    b.light(Vec3::new((t + fx) * 0.5, 3.2, foot - 2.0), FLAME, 8.0);
    b.light(Vec3::new(mid, 4.0, d * 0.5), FLAME * 1.4, 16.0);
    let fit = Fit {
        wood: WOOD,
        cloth,
        high: guard - 0.04,
        light: true,
    };
    let along = (zb - 0.2 - clear - 0.2) / 3.0;
    let bays: Vec<Bay> = (0..3)
        .map(|k| Bay {
            at: Vec3::new(w - t, 0.04, clear + 0.2 + k as f32 * along),
            along: Vec3::Z,
            out: -Vec3::X,
            len: along - 0.2,
            deep: 1.0,
        })
        .collect();
    fittings::furnish_guardroom(&mut b, &bays, &fit);
    sconce(
        &mut b,
        Vec3::new((p1 + t + w - t) * 0.5, 0.04, zb),
        -Vec3::Z,
        0.04,
        9.0,
    );
    // The winch: a drum on two posts, the portcullis's chain down from it.
    let wz = cz0 + ct + 1.2;
    b.of(mat::WOOD).tinted(WOOD);
    for x in [mid - 1.5, mid + 1.36] {
        b.block(
            Vec3::new(x, top, wz - 0.1),
            Vec3::new(x + 0.14, top + 1.15, wz + 0.3),
        );
    }
    b.block(
        Vec3::new(mid - 1.36, top + 0.8, wz),
        Vec3::new(mid + 1.36, top + 1.05, wz + 0.2),
    );
    b.of(mat::IRON).tinted([70, 70, 76]);
    b.block(
        Vec3::new(mid - 0.04, top, wz + 0.06),
        Vec3::new(mid + 0.04, top + 0.8, wz + 0.14),
    );
    sconce(
        &mut b,
        Vec3::new(mid + 2.0, top, cz0 + ct),
        Vec3::Z,
        top,
        9.0,
    );
    b.inner(false);
    b.tinted([255; 3]);

    let mut built = Built::from(b);
    let door = |outside: Vec3, inside: Vec3| Door { outside, inside };
    built.doors = vec![
        door(
            Vec3::new(p0 + 0.6, 0.0, stair_door),
            Vec3::new(p0 - t - 0.15, 0.0, stair_door),
        ),
        door(
            Vec3::new(p1 - 0.6, 0.0, guard_door),
            Vec3::new(p1 + t + 0.6, 0.04, guard_door),
        ),
    ];
    // The passage: steps down to the lane at either end where it lies
    // lower, three flights side by side across its width.
    for x in [mid - 1.8, mid, mid + 1.8] {
        built.doors.extend([
            door(Vec3::new(x, 0.0, -0.8), Vec3::new(x, 0.0, zf + 0.5)),
            door(Vec3::new(x, 0.0, d + 0.8), Vec3::new(x, 0.0, zb - 0.5)),
        ]);
    }
    let up = (fx + p0 - t) * 0.5;
    let stair = vec![
        Vec3::new(p0 + 0.6, 0.0, stair_door),
        Vec3::new(p0 - t - 0.2, 0.0, stair_door),
        Vec3::new((t + fx) * 0.5, 0.0, foot + 0.1),
        Vec3::new((t + fx) * 0.5, landing, z1 - 0.4),
        Vec3::new(up, landing, z1 - 0.6),
        Vec3::new(up, top - 0.2, foot - 0.1),
    ];
    let mut roof = stair.clone();
    roof.push(Vec3::new(up, top, foot + 0.7));
    let mut winch = roof.clone();
    winch.extend([
        Vec3::new(mid, top, cz1 + 1.2),
        Vec3::new(mid, top, cz1 - 1.8),
    ]);
    built.rooms = vec![
        Room {
            kind: RoomKind::Hall,
            name: "the gate passage",
            lo: Vec3::new(p0, 0.0, zf),
            hi: Vec3::new(p1, 7.0, zb),
            way: vec![Vec3::new(mid, 0.0, -0.8), Vec3::new(mid, 0.0, d * 0.5)],
        },
        Room {
            kind: RoomKind::Chamber,
            name: "the gate's guardroom",
            lo: Vec3::new(p1 + t, 0.0, zf),
            hi: Vec3::new(w - t, guard, zb),
            way: vec![
                Vec3::new(p1 - 0.6, 0.0, guard_door),
                Vec3::new(p1 + t + 0.9, 0.04, guard_door),
            ],
        },
        Room {
            kind: RoomKind::TowerStair,
            name: "the gate's stair",
            lo: Vec3::new(t, 0.0, zf),
            hi: Vec3::new(p0 - t, top - 0.2, zb),
            way: stair,
        },
        Room {
            kind: RoomKind::Chamber,
            name: "the winch chamber",
            lo: Vec3::new(cx0 + ct, top, cz0 + ct),
            hi: Vec3::new(cx1 - ct, top + ch, cz1 - ct),
            way: winch,
        },
        Room {
            kind: RoomKind::Roof,
            name: "the gate's top",
            lo: Vec3::new(0.0, top, 0.0),
            hi: Vec3::new(w, top + 2.0, d),
            way: roof,
        },
    ];
    let said = format!("{name} stone, {} drums", if tall { "tall" } else { "low" });
    (built, said)
}

/// A hollow square tower for a corner of the curtain: its outer corner is
/// the lot's back left one. The curtain comes in along the lot's back edge
/// from the right and along its left edge from the front, each onto a door
/// of the tower's upper chamber, level with its walk; the tower's ground
/// door opens to the right (the bailey), a stair inside it winds up to the
/// upper chamber.
pub(super) fn corner_tower(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xc0a2, 1);
    let (name, tint) = stone(rng);
    let cone = rng.chance(0.6);
    let r = TOWER_HALF;
    let wall = r - works::WALL_THICK * 0.5;
    // (Angles round its middle from +x towards +z: the door is in its
    // right face before the middle, the curtain's in its right face at the
    // back and in its front face at the left.)
    let entry = (-1.9f32).atan2(r);
    let mut b = Builder::default();
    let raised = fort::hollow_tower(
        &mut b,
        &fort::Tower {
            at: Vec3::new(r, 0.0, r),
            plan: fort::Plan::Square,
            turn: 0.0,
            r,
            thick: 0.9,
            h: works::WALK,
            upper: 3.4,
            entry,
            clockwise: false,
            doors: &[wall.atan2(r), (-r).atan2(-wall)],
            door_half: works::WAY_HALF,
            slits: &[2.0, -2.9],
            top: if cone {
                fort::Top::Cone {
                    rise: r * 1.8,
                    tint: SLATE,
                }
            } else {
                fort::Top::Battlements
            },
            tint,
            names: ("a corner tower's guardroom", "a corner tower's chamber"),
        },
    );
    b.tinted([255; 3]);
    let mut built = Built::from(b);
    if let Some(raised) = raised {
        built.doors = vec![raised.door];
        built.rooms = raised.rooms;
    }
    let said = format!(
        "{name} stone under {}",
        if cone { "a slate roof" } else { "battlements" }
    );
    (built, said)
}

/// The stores in the vaulted chamber of a cellar dug by
/// [`fort::dungeon_pit`]: barrels and crates along its far wall and
/// beside its door.
fn stores(b: &mut Builder, pit: &fort::Pit, cloth: [u8; 3]) {
    let (lo, hi) = pit.chamber;
    let mid = (lo.x + hi.x) * 0.5;
    let bays = [
        Bay {
            at: Vec3::new(hi.x, pit.floor, lo.y + 0.5),
            along: Vec3::Z,
            out: -Vec3::X,
            len: (hi.y - lo.y - 1.0).min(4.0),
            deep: 1.0,
        },
        Bay {
            at: Vec3::new(mid + 1.3, pit.floor, lo.y),
            along: Vec3::X,
            out: Vec3::Z,
            len: hi.x - 0.6 - mid - 1.3,
            deep: 1.0,
        },
        Bay {
            at: Vec3::new(lo.x + 0.4, pit.floor, hi.y),
            along: Vec3::X,
            out: -Vec3::Z,
            len: (hi.x - lo.x - 0.8).min(2.4),
            deep: 1.0,
        },
    ];
    let was = b.inner_now();
    b.inner(true);
    fittings::furnish_dungeon(
        b,
        None,
        &bays,
        &Fit {
            wood: WOOD,
            cloth,
            high: 2.8,
            light: false,
        },
    );
    b.inner(was);
}

/// A castle's great hall, its long side to the bailey: ashlar walls with
/// glazed lancets, a steep slate roof between stone gables, a rib vault
/// over the hall; a door in its front, a hearth against its back wall
/// under a chimney, a dais and the high table at its far end, the banquet
/// table down its middle, banners; and through a door beside the dais a
/// kitchen, with a stair down to a vaulted undercroft.
pub(super) fn great_hall(lot: &Lot) -> (Built, String) {
    /// The kitchen's width, and the wall between it and the hall.
    const KITCHEN: f32 = 5.2;
    const PART: f32 = 0.4;
    let rng = &mut Rng::stream(lot.seed, 0x6a11, 1);
    let (name, tint) = stone(rng);
    let cloth = livery(rng);
    let glass = rng.below(256) as u8;
    let (w, d) = (lot.size.x, lot.size.y);
    let t = 1.0;
    let eaves = rng.range(6.2, 7.0);
    let steep = rng.chance(0.5);
    let apex = eaves + d * 0.5 * if steep { 1.25 } else { 1.0 };
    // The hall from the left wall to the partition, the kitchen beyond.
    let kx0 = w - t - KITCHEN;
    let hx1 = kx0 - PART;
    let bays = (((hx1 - t) / 4.4).round() as usize).clamp(2, 4);
    let bay = (hx1 - t) / bays as f32;
    let centre = |k: usize| t + (k as f32 + 0.5) * bay;
    let (door_bay, hearth_bay) = ((bays - 1) / 2, bays / 2);
    let (dc, hc) = (centre(door_bay), centre(hearth_bay));
    let mut b = Builder::default();
    // --- The shell: the long walls a bay at a time, each with its opening.
    let front = Frame::wall(Vec3::ZERO, Vec3::new(w, 0.0, 0.0));
    let back = Frame::wall(Vec3::new(w, 0.0, d), Vec3::new(0.0, 0.0, d));
    let window = |c: f32| lancet(c, 0.5, 1.6, 3.1, 1.0, 5);
    let slit = |c: f32| rect(c, 0.08, 1.3, 2.4);
    let kitchen_mid = (kx0 + w - t) * 0.5;
    for k in 0..=bays {
        // (The last stretch is the kitchen's.)
        let (x0, x1) = (
            if k == 0 { 0.0 } else { t + k as f32 * bay },
            if k + 1 < bays {
                t + (k + 1) as f32 * bay
            } else if k + 1 == bays {
                hx1 + PART * 0.5
            } else {
                w
            },
        );
        let of_hall = k < bays;
        let c = if of_hall { centre(k) } else { kitchen_mid };
        let hole = if !of_hall {
            slit(c)
        } else if k == door_bay {
            lancet(c, 0.75, 0.0, 2.0, 0.9, 6)
        } else {
            window(c)
        };
        b.of(mat::STONE).tinted(tint);
        b.panel(
            &front,
            Vec2::new(x0, -0.3),
            Vec2::new(x1, eaves),
            &hole,
            0.0,
            t,
        );
        if of_hall && k != door_bay {
            pane(&mut b, &front, &hole, t * 0.5, glass.wrapping_add(k as u8));
        }
        // (The back wall's frame runs the other way; no window behind the hearth.)
        let hole = if !of_hall {
            slit(w - c)
        } else if k == hearth_bay {
            Vec::new()
        } else {
            window(w - c)
        };
        b.of(mat::STONE).tinted(tint);
        b.panel(
            &back,
            Vec2::new(w - x1, -0.3),
            Vec2::new(w - x0, eaves),
            &hole,
            0.0,
            t,
        );
        if of_hall && !hole.is_empty() {
            pane(
                &mut b,
                &back,
                &hole,
                t * 0.5,
                glass.wrapping_add(8 + k as u8),
            );
        }
    }
    // The end walls and their gables, the roof between, the chimney.
    b.of(mat::STONE).tinted(tint);
    for x in [0.0, w - t] {
        b.block(Vec3::new(x, -0.3, t), Vec3::new(x + t, eaves, d - t));
        b.prism(
            &[
                Vec3::new(x, eaves, 0.0),
                Vec3::new(x, eaves, d),
                Vec3::new(x, apex, d * 0.5),
            ],
            Vec3::X * t,
        );
    }
    b.block(
        Vec3::new(hc - 0.7, eaves - 0.3, d - t + 0.06),
        Vec3::new(hc + 0.7, apex + 0.7, d - 0.06),
    );
    b.of(mat::SLATE).tinted(SLATE);
    b.prism(
        &[
            Vec3::new(t, eaves, 0.0),
            Vec3::new(t, eaves, d),
            Vec3::new(t, apex, d * 0.5),
        ],
        Vec3::X * (w - 2.0 * t),
    );
    // The door's leaf of studded planks, stood open against the wall.
    b.of(mat::DOOR).tinted([255; 3]);
    b.block(
        Vec3::new(dc + 0.77, -0.1, -0.07),
        Vec3::new(dc + 1.87, 2.2, 0.0),
    );
    // The floors: the hall's, and the kitchen's round the stair down to
    // the undercroft dug under it.
    b.of(mat::FLOOR).tinted(PAVED);
    b.block(Vec3::new(t, -0.3, t), Vec3::new(kx0, FLOOR, d - t));
    let inner = (Vec2::new(kx0, t), Vec2::new(w - t, d - t));
    let pit = fort::dungeon_pit(&mut b, inner, t, (FLOOR, -0.3), tint);
    stores(&mut b, &pit, cloth);
    b.of(mat::FLOOR).tinted(PAVED);
    slabs(&mut b, inner.0, inner.1, &[pit.hole], (-0.3, FLOOR));

    // --- The inside.
    b.inner(true);
    // The partition, its door past the head of the undercroft's stair.
    let pz = (pit.hole.1.y + d - t) * 0.5 + 0.3;
    b.of(mat::STONE).tinted(tint);
    b.block(Vec3::new(hx1, FLOOR, t), Vec3::new(kx0, eaves, pz - 0.6));
    b.block(
        Vec3::new(hx1, FLOOR, pz + 0.6),
        Vec3::new(kx0, eaves, d - t),
    );
    b.block(
        Vec3::new(hx1, FLOOR + 2.2, pz - 0.6),
        Vec3::new(kx0, eaves, pz + 0.6),
    );
    let (spring, crown) = (3.4, eaves - 0.2);
    fort::vaulted_ceiling(
        &mut b,
        Vec2::new(t, t),
        Vec2::new(hx1, d - t),
        (bays, 1),
        spring,
        crown - spring,
        tint,
    );
    let fit = Fit {
        wood: WOOD,
        cloth,
        high: spring + 1.2 - FLOOR,
        light: true,
    };
    let table = Bay {
        at: Vec3::new(t + 2.2, FLOOR, d * 0.5 - 1.3),
        along: Vec3::X,
        out: Vec3::Z,
        len: hx1 - t - 3.2,
        deep: 2.6,
    };
    let hearth = Bay {
        at: Vec3::new(hc - 1.2, FLOOR, d - t),
        along: Vec3::X,
        out: -Vec3::Z,
        len: 2.4,
        deep: 0.95,
    };
    // Banners on the end wall, and behind the high table.
    let hangings = [
        Bay {
            at: Vec3::new(t, FLOOR, d * 0.5 - 2.6),
            along: Vec3::Z,
            out: Vec3::X,
            len: 1.0,
            deep: 0.5,
        },
        Bay {
            at: Vec3::new(t, FLOOR, d * 0.5 + 1.6),
            along: Vec3::Z,
            out: Vec3::X,
            len: 1.0,
            deep: 0.5,
        },
        Bay {
            at: Vec3::new(hx1, FLOOR, d * 0.5 - 0.5),
            along: Vec3::Z,
            out: -Vec3::X,
            len: 1.0,
            deep: 0.5,
        },
    ];
    // Benches under the front windows.
    let seats: Vec<Bay> = (0..bays)
        .filter(|&k| k != door_bay)
        .map(|k| Bay {
            at: Vec3::new(centre(k) - 0.9, FLOOR, t),
            along: Vec3::X,
            out: Vec3::Z,
            len: 1.8,
            deep: 0.95,
        })
        .collect();
    fittings::furnish_great_hall(&mut b, &table, Some(&hearth), &hangings, &seats, &fit);
    sconce(&mut b, Vec3::new(dc - 1.3, FLOOR, t), Vec3::Z, FLOOR, 10.0);
    // The kitchen: its fire against the end wall, stores along the walls.
    let kitchen = Fit {
        high: eaves - FLOOR - 0.05,
        ..fit
    };
    let fire = Bay {
        at: Vec3::new(w - t, FLOOR, d * 0.5 - 1.2),
        along: Vec3::Z,
        out: -Vec3::X,
        len: 2.4,
        deep: 0.95,
    };
    fittings::furnish_chamber(&mut b, Some(&fire), &[], &kitchen);
    let larder = [
        Bay {
            at: Vec3::new(kx0 + 1.5, FLOOR, t),
            along: Vec3::X,
            out: Vec3::Z,
            len: w - t - 0.2 - kx0 - 1.5,
            deep: 1.0,
        },
        Bay {
            at: Vec3::new(kx0 + 1.7, FLOOR, d - t),
            along: Vec3::X,
            out: -Vec3::Z,
            len: w - t - 0.2 - kx0 - 1.7,
            deep: 1.0,
        },
    ];
    fittings::furnish_dungeon(
        &mut b,
        None,
        &larder,
        &Fit {
            light: false,
            ..kitchen
        },
    );
    b.inner(false);
    b.tinted([255; 3]);

    let mut built = Built::from(b);
    built.pits.push(pit.hole);
    built.chimneys = vec![Vec3::new(hc, apex + 0.7, d - t * 0.5)];
    built.doors = vec![Door {
        outside: Vec3::new(dc, 0.0, -1.0),
        inside: Vec3::new(dc, FLOOR, t + 0.9),
    }];
    built.rooms = vec![
        Room {
            kind: RoomKind::Hall,
            name: "the great hall",
            lo: Vec3::new(t, FLOOR, t),
            hi: Vec3::new(hx1, eaves, d - t),
            way: Vec::new(),
        },
        Room {
            kind: RoomKind::Kitchen,
            name: "the hall's kitchen",
            lo: Vec3::new(kx0, FLOOR, t),
            hi: Vec3::new(w - t, eaves, d - t),
            way: Vec::new(),
        },
        Room {
            name: "the hall's undercroft",
            ..pit.room.clone()
        },
        Room {
            name: "the undercroft's vault",
            lo: Vec3::new(pit.chamber.0.x, pit.room.lo.y, pit.chamber.0.y),
            hi: Vec3::new(pit.chamber.1.x, pit.room.hi.y, pit.chamber.1.y),
            ..pit.room.clone()
        },
    ];
    let said = format!(
        "{name} stone, {bays} bays, a {} roof",
        if steep { "steep" } else { "square-pitched" }
    );
    (built, said)
}

/// A castle's chapel, its west door to the bailey: an aisleless nave of
/// stone under a slate roof and a rib vault, glazed lancets down its sides
/// and a taller one over the altar at its east end, a round window over
/// the pointed portal and a bellcote on the gable above it; and, on a lot
/// deep enough, a stair down along its wall to a vaulted crypt.
pub(super) fn chapel(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xc4a9, 1);
    let (name, tint) = stone(rng);
    let glass = rng.below(256) as u8;
    let (w, d) = (lot.size.x, lot.size.y);
    let t = 0.9;
    let mid = w * 0.5;
    let eaves = rng.range(6.0, 6.8);
    let apex = eaves + mid * 1.15;
    let crypt = d >= 15.5;
    let bays = (((d - 2.0 * t) / 4.0).round() as usize).clamp(3, 4);
    let bay = (d - 2.0 * t) / bays as f32;
    let mut b = Builder::default();
    // --- The shell. The west front: the portal below, a round window above.
    let front = Frame::wall(Vec3::ZERO, Vec3::new(w, 0.0, 0.0));
    b.of(mat::STONE).tinted(tint);
    b.panel(
        &front,
        Vec2::new(0.0, -0.3),
        Vec2::new(w, 3.6),
        &lancet(mid, 0.8, 0.0, 2.0, 1.1, 6),
        0.0,
        t,
    );
    let rose = circle(Vec2::new(mid, 4.8), 0.75, 12);
    b.panel(
        &front,
        Vec2::new(0.0, 3.6),
        Vec2::new(w, eaves),
        &rose,
        0.0,
        t,
    );
    pane(&mut b, &front, &rose, t * 0.5, glass);
    // The east wall and its window over the altar.
    let east = Frame::wall(Vec3::new(w, 0.0, d), Vec3::new(0.0, 0.0, d));
    let light = lancet(mid, 0.6, 2.2, 4.0, 1.2, 6);
    b.of(mat::STONE).tinted(tint);
    b.panel(
        &east,
        Vec2::new(0.0, -0.3),
        Vec2::new(w, eaves),
        &light,
        0.0,
        t,
    );
    pane(&mut b, &east, &light, t * 0.5, glass.wrapping_add(1));
    // The side walls, a lancet a bay.
    let sides = [
        Frame::wall(Vec3::new(0.0, 0.0, d - t), Vec3::new(0.0, 0.0, t)),
        Frame::wall(Vec3::new(w, 0.0, t), Vec3::new(w, 0.0, d - t)),
    ];
    for (n, f) in sides.iter().enumerate() {
        for k in 0..bays {
            let hole = lancet((k as f32 + 0.5) * bay, 0.45, 1.7, 3.0, 0.95, 5);
            b.of(mat::STONE).tinted(tint);
            b.panel(
                f,
                Vec2::new(k as f32 * bay, -0.3),
                Vec2::new((k + 1) as f32 * bay, eaves),
                &hole,
                0.0,
                t,
            );
            pane(
                &mut b,
                f,
                &hole,
                t * 0.5,
                glass.wrapping_add((2 + n * 4 + k) as u8),
            );
        }
    }
    // The gables, the roof between them, the bellcote on the west gable.
    b.of(mat::STONE).tinted(tint);
    for z in [0.0, d - t] {
        b.prism(
            &[
                Vec3::new(0.0, eaves, z),
                Vec3::new(w, eaves, z),
                Vec3::new(mid, apex, z),
            ],
            Vec3::Z * t,
        );
    }
    for x in [mid - 0.75, mid + 0.45] {
        b.block(
            Vec3::new(x, apex - 0.7, 0.1),
            Vec3::new(x + 0.3, apex + 1.5, 0.8),
        );
    }
    b.block(
        Vec3::new(mid - 0.85, apex + 1.5, 0.05),
        Vec3::new(mid + 0.85, apex + 1.72, 0.85),
    );
    b.of(mat::SLATE).tinted(SLATE);
    b.prism(
        &[
            Vec3::new(mid - 0.95, apex + 1.72, 0.0),
            Vec3::new(mid + 0.95, apex + 1.72, 0.0),
            Vec3::new(mid, apex + 2.5, 0.0),
        ],
        Vec3::Z * 0.9,
    );
    b.prism(
        &[
            Vec3::new(0.0, eaves, t),
            Vec3::new(w, eaves, t),
            Vec3::new(mid, apex, t),
        ],
        Vec3::Z * (d - 2.0 * t),
    );
    b.of(mat::GOLD).tinted([255; 3]);
    b.column(Vec3::new(mid, apex + 0.95, 0.45), 0.2, 0.42, 6, 0.0);
    // (It hangs from the lintel by an iron rod, set into both.)
    b.of(mat::IRON).tinted([60, 56, 52]);
    b.block(
        Vec3::new(mid - 0.03, apex + 1.33, 0.42),
        Vec3::new(mid + 0.03, apex + 1.54, 0.48),
    );
    // The door's leaf, stood open against the front.
    b.of(mat::DOOR).tinted([255; 3]);
    b.block(
        Vec3::new(mid + 0.82, -0.1, -0.07),
        Vec3::new(mid + 1.92, 2.2, 0.0),
    );
    // The floor, and the crypt dug under it with its stair's well.
    let inner = (Vec2::new(t, t), Vec2::new(w - t, d - t));
    let pit = crypt.then(|| fort::dungeon_pit(&mut b, inner, t, (FLOOR, -0.3), tint));
    let wells: Vec<(Vec2, Vec2)> = pit.iter().map(|p| p.hole).collect();
    b.of(mat::FLOOR).tinted(PAVED);
    slabs(&mut b, inner.0, inner.1, &wells, (-0.3, FLOOR));

    // --- The inside.
    b.inner(true);
    let (spring, crown) = (3.2, eaves - 0.2);
    fort::vaulted_ceiling(
        &mut b,
        inner.0,
        inner.1,
        (1, bays),
        spring,
        crown - spring,
        tint,
    );
    let fit = Fit {
        wood: WOOD,
        cloth: [230, 226, 214],
        high: spring - FLOOR,
        light: true,
    };
    let altar = Bay {
        at: Vec3::new(mid - 1.2, FLOOR, d - t),
        along: Vec3::X,
        out: -Vec3::Z,
        len: 2.4,
        deep: 0.95,
    };
    // Pews either side of the aisle, clear of the crypt's stair and of the
    // way to its head along the wall.
    let left = t + if crypt { 2.0 } else { 0.5 };
    let rows = ((d - t - 4.4 - 4.2) / 1.5).floor().max(0.0) as usize + 1;
    let pews: Vec<Bay> = (0..rows)
        .flat_map(|r| {
            let z = 4.2 + r as f32 * 1.5;
            [(left, mid - 0.75), (mid + 0.75, w - t - 0.5)].map(|(x0, x1)| Bay {
                at: Vec3::new(x0, FLOOR, z),
                along: Vec3::X,
                out: Vec3::Z,
                len: x1 - x0,
                deep: 0.6,
            })
        })
        .collect();
    fittings::furnish_chapel(&mut b, &altar, &pews, &fit);
    // A sconce on each side wall, between two windows.
    for (x, out) in [(t, Vec3::X), (w - t, -Vec3::X)] {
        sconce(
            &mut b,
            Vec3::new(x, FLOOR, t + bay * (bays - 1) as f32),
            out,
            FLOOR,
            10.0,
        );
    }
    // In the crypt: two tombs, each a chest of stone under its slab.
    if let Some(pit) = &pit {
        let (lo, hi) = pit.chamber;
        let cx = (lo.x + hi.x) * 0.5;
        for x in [cx - 1.6, cx + 0.7] {
            let z = hi.y - 3.2;
            b.of(mat::STONE).tinted([200, 194, 180]);
            b.block(
                Vec3::new(x, pit.floor, z),
                Vec3::new(x + 0.9, pit.floor + 0.7, z + 2.0),
            );
            b.block(
                Vec3::new(x - 0.06, pit.floor + 0.7, z - 0.06),
                Vec3::new(x + 0.96, pit.floor + 0.82, z + 2.06),
            );
        }
    }
    b.inner(false);
    b.tinted([255; 3]);

    let mut built = Built::from(b);
    built.pits.extend(wells);
    built.doors = vec![Door {
        outside: Vec3::new(mid, 0.0, -1.0),
        inside: Vec3::new(mid, FLOOR, t + 0.9),
    }];
    built.rooms = vec![Room {
        kind: RoomKind::Chapel,
        name: "the castle chapel",
        lo: Vec3::new(t, FLOOR, t),
        hi: Vec3::new(w - t, eaves, d - t),
        way: Vec::new(),
    }];
    if let Some(pit) = &pit {
        built.rooms.extend([
            Room {
                kind: RoomKind::Crypt,
                name: "the chapel's crypt",
                ..pit.room.clone()
            },
            Room {
                kind: RoomKind::Crypt,
                name: "the crypt's vault",
                lo: Vec3::new(pit.chamber.0.x, pit.room.lo.y, pit.chamber.0.y),
                hi: Vec3::new(pit.chamber.1.x, pit.room.hi.y, pit.chamber.1.y),
                ..pit.room.clone()
            },
        ]);
    }
    let said = format!(
        "{name} stone, {bays} bays{}",
        if crypt { ", a crypt" } else { "" }
    );
    (built, said)
}
