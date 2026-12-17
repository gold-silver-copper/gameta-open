//! Landmarks of the country and the coast, each alone on its lot: a
//! lighthouse on a headland, what is left of an aqueduct in a valley, a
//! ring of standing stones on a height, and a catacomb under its porch in
//! a walled graveyard.

use super::fittings::{self, Bay, Fit};
use super::fort;
use super::{Built, Door, Lot, Room, RoomKind, slabs};
use glam::{Vec2, Vec3};
use gothic::church::{FLAME, sconce};
use gothic::stone::{Builder, Frame, lancet, mat, ring};
use seed::Rng;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The stones a landmark is built of.
const STONES: [(&str, [u8; 3]); 4] = [
    ("grey", [172, 168, 158]),
    ("pale", [204, 196, 172]),
    ("dark", [140, 134, 126]),
    ("warm", [186, 160, 132]),
];

fn stone(rng: &mut Rng) -> (&'static str, [u8; 3]) {
    STONES
        .get(rng.below(STONES.len()))
        .copied()
        .unwrap_or(("grey", [172; 3]))
}

/// A paved floor's colour, and how far a floor indoors stands over the ground.
const PAVED: [u8; 3] = [150, 140, 128];
const FLOOR: f32 = 0.12;

/// What the lighthouse's rooms are called, from the ground up.
pub(super) const KEEPER: &str = "the keeper's chamber";
pub(super) const WATCH: &str = "the lighthouse's watch chamber";
pub(super) const BEACON: &str = "the lighthouse beacon";

/// A lighthouse: a round stone tower on a headland. A door in its front,
/// the keeper's chamber on the ground, a stair winding up the inside of
/// its wall to a watch chamber and on through a hatch to its battlemented
/// roof, where a fire burns in an iron basket: the beacon.
pub(super) fn lighthouse(lot: &Lot) -> (Built, String) {
    const THICK: f32 = 0.8;
    let rng = &mut Rng::stream(lot.seed, 0x11a7, 1);
    let (name, tint) = stone(rng);
    let (w, d) = (lot.size.x, lot.size.y);
    let c = Vec3::new(w * 0.5, 0.0, d * 0.5);
    let half = w.min(d) * 0.5;
    let r = rng.range(3.7, 4.1).min(half - 1.6);
    let tall = rng.range(9.0, 13.0).round();
    let clockwise = rng.chance(0.5);
    let entry = -FRAC_PI_2;
    let mut b = Builder::default();
    // (A tower no stair fits in is not built: then a lower one.)
    let raised = [tall, 9.0, 7.0].into_iter().find_map(|h| {
        fort::hollow_tower(
            &mut b,
            &fort::Tower {
                at: c,
                plan: fort::Plan::Round,
                turn: 0.0,
                r,
                thick: THICK,
                h,
                upper: 3.0,
                entry,
                clockwise,
                doors: &[],
                door_half: 0.0,
                slits: &[FRAC_PI_2, 0.0, PI],
                top: fort::Top::Platform,
                tint,
                names: (KEEPER, WATCH),
            },
        )
        .map(|raised| (h, raised))
    });
    let mut rocks = 0;
    let mut built_rooms = Vec::new();
    let mut doors = Vec::new();
    let mut stood = 0.0;
    if let Some((h, mut raised)) = raised {
        stood = h;
        let floor = raised.rooms.first().map_or(FLOOR, |room| room.lo.y);
        // The keeper's things, against the wall where the stair is high
        // overhead or not at all: a bed, a chest, a lectern, a shelf.
        let ri = r - THICK;
        let low: Vec<f32> = raised
            .rooms
            .get(1)
            .into_iter()
            .flat_map(|room| room.way.iter().skip(2))
            .filter(|p| p.y < floor + 2.9)
            .map(|p| (p.z - c.z).atan2(p.x - c.x))
            .collect();
        let wrap = |a: f32| (a + PI).rem_euclid(TAU) - PI;
        const LONG: f32 = 2.1;
        let out_by = (ri * ri - LONG * LONG * 0.25).max(0.0).sqrt() - 0.02;
        let bays: Vec<Bay> = [(Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X), (-Vec3::X, Vec3::Z)]
            .into_iter()
            .filter(|(to, _)| {
                let a = to.z.atan2(to.x);
                low.iter().all(|l| wrap(l - a).abs() > 0.75)
            })
            .map(|(to, along)| Bay {
                at: c.with_y(floor) + to * out_by - along * (LONG * 0.5),
                along,
                out: -to,
                len: LONG,
                deep: 1.0,
            })
            .collect();
        b.inner(true);
        fittings::furnish_chamber(
            &mut b,
            None,
            &bays,
            &Fit {
                wood: [90, 64, 40],
                cloth: [60, 84, 120],
                high: 2.6,
                light: false,
            },
        );
        b.inner(false);
        // The beacon, in the middle of the roof: a stone pillar, an iron
        // basket on its stem, the fire in it, well over the merlons (it
        // is seen from the ground and from far off).
        if let Some(roof) = raised.rooms.get_mut(2) {
            roof.name = BEACON;
            let at = c.with_y(roof.lo.y);
            b.of(mat::STONE).tinted(tint);
            b.column(at, 0.7, 1.3, 8, 0.0);
            b.of(mat::IRON).tinted([60, 56, 52]);
            b.column(at + Vec3::Y * 1.3, 0.14, 0.44, 6, 0.0);
            b.column(at + Vec3::Y * 1.74, 0.95, 0.06, 8, 0.0);
            fittings::ring_wall(&mut b, at + Vec3::Y * 1.8, 0.95, 0.08, 0.4, 8);
            b.of(mat::GLOW).tinted([255; 3]);
            b.fine(|b| {
                b.cone(&ring(at + Vec3::Y * 1.8, 0.82, 6, 0.0), at + Vec3::Y * 4.2);
            });
            b.light(at + Vec3::Y * 2.3, FLAME * 3.0, 30.0);
        }
        doors.push(raised.door);
        built_rooms = raised.rooms;
    }
    // Rocks at its foot, on the side away from its door.
    b.of(mat::ROCK);
    for _ in 0..2 + rng.below(4) {
        let a = rng.range(0.5, PI - 0.5);
        let size = rng.range(0.45, 0.8);
        let far = (r + size + rng.range(0.1, 0.5)).min(half - size - 0.1);
        if far - size < r + 0.05 {
            continue;
        }
        let at = c + Vec3::new(a.cos(), 0.0, a.sin()) * far;
        let grey = 120 + rng.below(40) as u8;
        b.tinted([grey, grey, grey - 8]);
        b.taper(
            &ring(at - Vec3::Y * 0.3, size, 6, a),
            &ring(at + Vec3::Y * rng.range(0.4, 1.0), size * 0.6, 6, a + 0.4),
        );
        rocks += 1;
    }
    b.tinted([255; 3]);
    let mut built = Built::from(b);
    built.doors = doors;
    built.rooms = built_rooms;
    let said = format!(
        "{name} stone, {stood:.0} m to its watch, {} rocks, climbing {}",
        rocks,
        if clockwise {
            "clockwise"
        } else {
            "widdershins"
        }
    );
    (built, said)
}

/// What is left of an aqueduct: an arcade of round arches on stone piers
/// along its lot, a tier of smaller arches over it carrying the water's
/// channel, and one end fallen: its upper tier gone first, then the
/// arches, their piers broken off and their stones lying about. Every
/// arch still standing is walked under.
pub(super) fn aqueduct(lot: &Lot) -> (Built, String) {
    /// The arcade's depth, a bay's length, the lower tier's top, the
    /// cornice on it, the upper tier's top.
    const DEEP: f32 = 2.4;
    const BAY: f32 = 6.0;
    const LOWER: f32 = 7.0;
    const CORNICE: f32 = 0.3;
    const UPPER: f32 = 11.4;
    let rng = &mut Rng::stream(lot.seed, 0xa9ed, 1);
    let (name, tint) = stone(rng);
    let (w, d) = (lot.size.x, lot.size.y);
    let (z0, z1) = ((d - DEEP) * 0.5, (d + DEEP) * 0.5);
    let n = (((w - 2.0) / BAY).floor() as usize).max(3);
    let x0 = (w - n as f32 * BAY) * 0.5;
    let left = rng.chance(0.5);
    let lost = 1 + rng.below(2);
    let bare = lost + 1;
    let water = rng.chance(0.5);
    // How far a bay is from the fallen end, in bays.
    let from_end = |i: usize| if left { i } else { n - 1 - i };
    let at = |i: usize| x0 + i as f32 * BAY;
    let weathered = [tint[0] - 26, tint[1] - 22, tint[2] - 22];
    let mut b = Builder::default();
    let f = Frame::wall(Vec3::new(0.0, 0.0, z0), Vec3::new(w, 0.0, z0));
    // The arches that stand, and over all but the first of them the
    // upper tier: two small arches to each one below.
    for i in (0..n).filter(|&i| from_end(i) >= lost) {
        b.of(mat::STONE).tinted(tint);
        b.panel(
            &f,
            Vec2::new(at(i), -0.3),
            Vec2::new(at(i + 1), LOWER),
            &lancet(at(i) + BAY * 0.5, 2.3, 0.0, 4.0, 2.3, 8),
            0.0,
            DEEP,
        );
        if from_end(i) < bare {
            continue;
        }
        for k in 0..2 {
            let x = at(i) + k as f32 * BAY * 0.5;
            b.panel(
                &f,
                Vec2::new(x, LOWER + 0.1),
                Vec2::new(x + BAY * 0.5, UPPER),
                &lancet(x + BAY * 0.25, 1.0, LOWER + CORNICE + 0.25, 9.6, 1.0, 6),
                0.3,
                DEEP - 0.3,
            );
        }
    }
    // Where each tier stands, along the lot.
    let span = |from: usize| {
        if left {
            (at(from), at(n))
        } else {
            (at(0), at(n - from))
        }
    };
    let (low, high) = (span(lost), span(bare));
    b.of(mat::STONE).tinted(weathered);
    // (The cornice stands proud of the arcade all round.)
    b.block(
        Vec3::new(low.0 - 0.1, LOWER, z0 - 0.15),
        Vec3::new(low.1 + 0.1, LOWER + CORNICE, z1 + 0.15),
    );
    // The channel: its floor and its two sides, and maybe water still in it.
    b.block(
        Vec3::new(high.0, UPPER, z0 + 0.15),
        Vec3::new(high.1, UPPER + 0.25, z1 - 0.15),
    );
    for z in [z0 + 0.15, z1 - 0.45] {
        b.block(
            Vec3::new(high.0, UPPER + 0.25, z),
            Vec3::new(high.1, UPPER + 0.85, z + 0.3),
        );
    }
    if water {
        b.of(mat::WATER).tinted([50, 80, 96]);
        b.fine(|b| {
            b.block(
                Vec3::new(high.0 + 0.1, UPPER + 0.25, z0 + 0.45),
                Vec3::new(high.1 - 0.1, UPPER + 0.5, z1 - 0.45),
            );
        });
    }
    // What is left of the upper tier where it broke off: a stump on the cornice.
    let broke = if left { high.0 } else { high.1 };
    let toward = if left { -1.0 } else { 1.0 };
    b.of(mat::STONE).tinted(tint);
    for (k, tall) in [rng.range(2.0, 3.2), rng.range(0.6, 1.4)]
        .into_iter()
        .enumerate()
    {
        let (xa, xb) = (
            broke + toward * k as f32 * 0.9,
            broke + toward * (k + 1) as f32 * 0.9,
        );
        b.block(
            Vec3::new(xa.min(xb), LOWER + CORNICE, z0 + 0.3),
            Vec3::new(xa.max(xb), LOWER + CORNICE + tall, z1 - 0.3),
        );
    }
    // The piers' weathered feet; and of the arches that fell, their piers'
    // stumps.
    for i in 0..=n {
        let standing = (i < n && from_end(i) >= lost) || (i > 0 && from_end(i - 1) >= lost);
        if !standing {
            b.of(mat::STONE).tinted(tint);
            b.block(
                Vec3::new(at(i) - 0.7, -0.3, z0),
                Vec3::new(at(i) + 0.7, rng.range(1.6, 3.6), z1),
            );
        }
        b.of(mat::ROCK).tinted(weathered);
        b.block(
            Vec3::new(at(i) - 0.95, -0.3, z0 - 0.2),
            Vec3::new(at(i) + 0.95, 1.1, z1 + 0.2),
        );
    }
    // Its fallen stones, where the arches fell: clear of every arch that stands.
    let fell = if left {
        (at(0) + 1.2, at(lost) - 1.2)
    } else {
        (at(n - lost) + 1.2, at(n) - 1.2)
    };
    let stones = 5 + rng.below(5);
    for k in 0..stones {
        let size = Vec3::new(
            rng.range(0.7, 1.4),
            rng.range(0.45, 0.9),
            rng.range(0.6, 1.1),
        );
        let x = rng.range(fell.0, (fell.1 - size.x).max(fell.0 + 0.1));
        let z = rng.range(0.4, d - 0.4 - size.z);
        if k % 2 == 0 {
            b.of(mat::STONE).tinted(tint);
        } else {
            b.of(mat::ROCK).tinted(weathered);
        }
        b.block(
            Vec3::new(x, -0.2, z),
            Vec3::new(x, size.y, z) + size.with_y(0.0),
        );
    }
    b.tinted([255; 3]);
    let mut built = Built::from(b);
    // The way in: under the standing arch nearest the lot's middle.
    let under = (0..n)
        .filter(|&i| from_end(i) >= lost)
        .map(|i| at(i) + BAY * 0.5)
        .min_by(|a, c| (a - w * 0.5).abs().total_cmp(&(c - w * 0.5).abs()))
        .unwrap_or(w * 0.5);
    built.doors = vec![Door {
        outside: Vec3::new(under, 0.0, -1.0),
        inside: Vec3::new(under, 0.0, d * 0.5),
    }];
    built.rooms = vec![Room {
        kind: RoomKind::Yard,
        name: "the aqueduct's arches",
        lo: Vec3::new(low.0, 0.0, 0.3),
        hi: Vec3::new(low.1, LOWER, d - 0.3),
        way: Vec::new(),
    }];
    let said = format!(
        "{} arches of {name} stone, {lost} fallen at its {} end, {stones} stones{}",
        n - lost,
        if left { "left" } else { "right" },
        if water { ", water" } else { "" }
    );
    (built, said)
}

/// Where each arch of the aqueduct on `lot` that still stands is walked
/// under: the middle of its opening, on the ground.
#[cfg(test)]
pub(super) fn arches(lot: &Lot) -> Vec<Vec3> {
    let (built, _) = aqueduct(lot);
    let room = built.rooms.first();
    let (lo, hi) = room.map_or((0.0, 0.0), |r| (r.lo.x, r.hi.x));
    let n = ((hi - lo) / 6.0).round() as usize;
    (0..n)
        .map(|i| Vec3::new(lo + (i as f32 + 0.5) * 6.0, 0.0, lot.size.y * 0.5))
        .collect()
}

/// The turf a stone circle stands on, over the ground round it.
const TURF: f32 = 0.14;

/// A ring of standing stones on a low round of turf: weathered uprights a
/// few paces apart (some fallen, some gone), a run of them still under
/// their lintels; inside it a horseshoe of taller trilithons, each lintel
/// on its two uprights, open to the front; and in the middle, on trodden
/// earth, the altar stone. One walks between any two stones.
pub(super) fn stone_circle(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0x57c1, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let c = Vec3::new(w * 0.5, 0.0, d * 0.5);
    let half = w.min(d) * 0.5;
    let around = half - 2.6;
    let shade = rng.below(3);
    // Grey stone, some of it green with moss.
    let rock = |rng: &mut Rng| {
        let tints = [[150, 150, 138], [128, 138, 116], [164, 158, 146]];
        tints
            .get((shade + rng.below(2)) % tints.len())
            .copied()
            .unwrap_or([150; 3])
    };
    let mut b = Builder::default();
    b.of(mat::GRASS).tinted([122, 136, 92]);
    b.taper(
        &ring(c - Vec3::Y * 0.3, half - 0.3, 16, 0.0),
        &ring(c + Vec3::Y * TURF, half - 1.0, 16, 0.0),
    );
    b.of(mat::DIRT).tinted([255; 3]);
    b.column(c + Vec3::Y * (TURF - 0.2), 2.6, 0.23, 12, 0.0);
    // An upright at `at`, `wide` across `side` and `thick` the other way,
    // `tall` over the ground, a little narrower at its top: seated in the turf.
    let upright = |b: &mut Builder, at: Vec3, side: Vec3, (wide, thick, tall): (f32, f32, f32)| {
        let out = side.cross(Vec3::Y);
        let corners = |y: f32, k: f32| {
            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(s, o)| {
                at.with_y(y) + side * (s * wide * 0.5 * k) + out * (o * thick * 0.5 * k)
            })
        };
        b.taper(&corners(-0.4, 1.0), &corners(tall, 0.86));
    };
    // A lintel from over `a` to over `e`, lying on what stands `on` high.
    let lintel = |b: &mut Builder, a: Vec3, e: Vec3, on: f32, deep: f32| {
        let along = (e - a).with_y(0.0).normalize_or(Vec3::X);
        let out = along.cross(Vec3::Y) * (deep * 0.5);
        let (a, e) = (a.with_y(on), e.with_y(on));
        b.prism(&[a - out, e - out, e + out, a + out], Vec3::Y * 0.6);
    };
    let toward = |a: f32| Vec3::new(a.cos(), 0.0, a.sin());
    // --- The ring: the way in from the front is between two of its stones.
    let n = ((TAU * around / 3.3).round() as usize).max(8);
    let turn = -FRAC_PI_2 + PI / n as f32;
    let angle = |i: usize| turn + i as f32 * TAU / n as f32;
    let run = 3 + rng.below(3);
    let first = rng.below(n);
    let under = |i: usize| (i + n - first) % n < run;
    let high = rng.range(3.2, 3.8);
    let (mut fallen, mut gone) = (0, 0);
    b.of(mat::ROCK);
    for i in 0..n {
        let a = angle(i);
        let (at, side) = (c + toward(a) * around, toward(a + FRAC_PI_2));
        let size = (
            rng.range(1.0, 1.5),
            rng.range(0.55, 0.8),
            rng.range(2.4, 3.6),
        );
        let fate = rng.unit();
        let tint = rock(rng);
        b.tinted(tint);
        if under(i) {
            upright(&mut b, at, side, (size.0.max(1.2), size.1, high));
        } else if fate < 0.12 {
            gone += 1;
        } else if fate < 0.24 {
            // Fallen outward, and lying half in the turf.
            fallen += 1;
            let lying = at + toward(a) * 0.6;
            let (along, across) = (toward(a) * (size.2 * 0.5), side * (size.0 * 0.5));
            b.prism(
                &[
                    lying - along - across,
                    lying + along - across,
                    lying + along + across,
                    lying - along + across,
                ]
                .map(|p| p.with_y(-0.2)),
                Vec3::Y * (0.2 + size.1 * 0.8),
            );
        } else {
            upright(&mut b, at, side, size);
        }
    }
    // (The run's lintels are of one stone: they meet over each upright.)
    b.tinted(rock(rng));
    for i in (0..n).filter(|&i| under(i) && under((i + 1) % n)) {
        lintel(
            &mut b,
            c + toward(angle(i)) * around,
            c + toward(angle(i + 1)) * around,
            high,
            0.7,
        );
    }
    // --- The horseshoe: trilithons round the back of the middle.
    let within = around * 0.5;
    let pairs = if within >= 5.0 && rng.chance(0.6) {
        5
    } else {
        3
    };
    let apart = 4.2 / within;
    let tall = high + rng.range(0.7, 1.3);
    for k in 0..pairs {
        let a = FRAC_PI_2 + (k as f32 - (pairs - 1) as f32 * 0.5) * apart;
        let (at, side) = (c + toward(a) * within, toward(a + FRAC_PI_2));
        b.tinted(rock(rng));
        for s in [-1.0, 1.0] {
            upright(&mut b, at + side * (s * 1.1), side, (1.0, 0.75, tall));
        }
        b.tinted(rock(rng));
        lintel(&mut b, at - side * 1.6, at + side * 1.6, tall, 0.8);
    }
    // --- The altar stone.
    b.tinted([118, 118, 110]);
    b.block(
        c + Vec3::new(-1.2, TURF - 0.1, -0.55),
        c + Vec3::new(1.2, TURF + 0.72, 0.55),
    );
    b.tinted([255; 3]);
    let mut built = Built::from(b);
    built.doors = vec![Door {
        outside: Vec3::new(c.x, 0.0, -1.0),
        inside: Vec3::new(c.x, TURF, c.z - half + 1.6),
    }];
    built.rooms = vec![Room {
        kind: RoomKind::Yard,
        name: "the stone circle",
        lo: Vec3::new(c.x - half + 1.2, 0.0, c.z - half + 1.2),
        hi: Vec3::new(c.x + half - 1.2, tall + 0.6, c.z + half - 1.2),
        way: Vec::new(),
    }];
    let said = format!(
        "{} stones, {fallen} fallen, {} under lintels, {pairs} trilithons",
        n - gone,
        run
    );
    (built, said)
}

/// What the catacomb's rooms are called.
pub(super) const PORCH: &str = "the catacomb's porch";
pub(super) const CATACOMB: &str = "the catacomb";

/// A catacomb: in a graveyard inside a low wall, a small stone house of
/// the dead under a slate roof, a pointed door in its front; inside it a
/// stair goes down along its left wall to a vaulted nave deep under the
/// graves behind it, a bay at a time between piers, with a burial alcove
/// off either side of each bay (racks of bones in some, a stone tomb
/// under a candle in the others) and an altar at its far end. The house,
/// the yard and the walls, floors and roof of what is dug are the shell;
/// the stair, the vault and what stands down there the inside.
pub(super) fn catacomb(lot: &Lot) -> (Built, String) {
    /// Walls' thickness; the house's front, its half width and depth
    /// inside, its eaves; the stair's width and its treads; the dug
    /// floor, and the underside of what covers it.
    const T: f32 = 0.5;
    const FRONT: f32 = 2.0;
    const HALF: f32 = 2.1;
    const WITHIN: f32 = 7.9;
    const EAVES: f32 = 3.4;
    const WIDE: f32 = 1.2;
    const RUN: f32 = 0.26;
    const DUG: f32 = -4.6;
    const UNDER: f32 = -0.3;
    const FOOT: f32 = 0.3;
    /// The vault's crown and an alcove's ceiling: a metre and more under
    /// the graveyard's ground (the sky's light is counted on a grid of 4 m,
    /// and bleeds into what lies just under open ground).
    const CROWN: f32 = -1.3;
    const NICHE: f32 = -1.5;
    /// An alcove's depth, and a pier's half length between two.
    const ALCOVE: f32 = 1.6;
    const PIER: f32 = 0.5;
    let rng = &mut Rng::stream(lot.seed, 0xca7a, 1);
    let (name, tint) = stone(rng);
    let (w, d) = (lot.size.x, lot.size.y);
    let cx = w * 0.5;
    let mut b = Builder::default();
    // --- Where things are. The house: its inner faces.
    let (xl, xr) = (cx - HALF, cx + HALF);
    let (zi, zb) = (FRONT + T, FRONT + T + WITHIN);
    // The stair, down along the left wall away from the door.
    let steps = ((FLOOR - DUG) / fort::RISE).ceil().max(1.0) as usize;
    let rise = (FLOOR - DUG) / steps as f32;
    let head = zi + 1.6;
    let foot = head + steps as f32 * RUN;
    let (sl, sr) = (xl, xl + WIDE);
    let well = (Vec2::new(sl, head), Vec2::new(sr, foot));
    // The nave, from the stair's foot back under the graves, and its bays.
    let (n0, n1) = (foot, d - 1.5);
    let bays = (((n1 - n0) / 3.4).round() as usize).max(2);
    let bay = (n1 - n0) / bays as f32;
    let alcove = |k: usize| (n0 + k as f32 * bay + PIER, n0 + (k + 1) as f32 * bay - PIER);
    // (Each side: its sign, the nave's face, the alcoves' backs, the dug wall's outer face.)
    let sides = [-1.0f32, 1.0].map(|s| (s, cx + s * HALF, cx + s * (HALF + ALCOVE)));

    // --- The shell: the house.
    let front = Frame::wall(Vec3::new(xl - T, 0.0, FRONT), Vec3::new(xr + T, 0.0, FRONT));
    b.of(mat::STONE).tinted(tint);
    b.panel(
        &front,
        Vec2::new(0.0, -0.3),
        Vec2::new(2.0 * (HALF + T), EAVES),
        &lancet(HALF + T, 0.7, 0.0, 1.6, 1.0, 6),
        0.0,
        T,
    );
    b.block(
        Vec3::new(xl - T, -0.3, zb),
        Vec3::new(xr + T, EAVES, zb + T),
    );
    b.block(Vec3::new(xl - T, -0.3, zi), Vec3::new(xl, EAVES, zb));
    b.block(Vec3::new(xr, -0.3, zi), Vec3::new(xr + T, EAVES, zb));
    let apex = EAVES + (HALF + T) * 0.9;
    let gable = |z: f32| {
        [
            Vec3::new(xl - T, EAVES, z),
            Vec3::new(xr + T, EAVES, z),
            Vec3::new(cx, apex, z),
        ]
    };
    b.prism(&gable(FRONT), Vec3::Z * T);
    b.prism(&gable(zb), Vec3::Z * T);
    b.of(mat::SLATE).tinted([96, 104, 122]);
    b.prism(&gable(zi), Vec3::Z * WITHIN);
    // Its door's leaf, stood open against the front.
    b.of(mat::DOOR).tinted([255; 3]);
    b.block(
        Vec3::new(cx + 0.72, -0.1, FRONT - 0.07),
        Vec3::new(cx + 1.82, 2.2, FRONT),
    );
    // Its floor, open over the stair.
    b.of(mat::FLOOR).tinted(PAVED);
    slabs(
        &mut b,
        Vec2::new(xl, zi),
        Vec2::new(xr, zb),
        &[well],
        (-0.3, FLOOR),
    );
    // --- The shell: what is dug. Its walls keep the ground out from the
    // floor up to what covers it.
    let dug = |b: &mut Builder, x: (f32, f32), z: (f32, f32)| {
        b.block(Vec3::new(x.0, DUG - FOOT, z.0), Vec3::new(x.1, UNDER, z.1));
    };
    b.of(mat::STONE).tinted(tint);
    // Round the stair: its left wall, the wall behind its head, its right wall.
    dug(&mut b, (sl - T, sl), (head - T, foot));
    dug(&mut b, (sl, sr), (head - T, head));
    dug(&mut b, (sr, sr + T), (head - T, foot));
    // The nave's front wall beside the stair's foot, and its end wall.
    dug(&mut b, (sr + T, xr), (foot - T, foot));
    dug(&mut b, (xl, xr), (n1, n1 + T));
    for (s, face, back) in sides {
        let order = |a: f32, c: f32| (a.min(c), a.max(c));
        dug(&mut b, order(back, back + s * T), (foot - T, n1 + T));
        // The piers between the alcoves.
        for k in 0..=bays {
            let from = if k == 0 { n0 } else { alcove(k - 1).1 };
            let to = if k == bays { n1 + T } else { alcove(k).0 };
            dug(&mut b, order(face, back), (from, to));
        }
    }
    // Its floors: the stair's, the nave's, each alcove's.
    b.of(mat::FLOOR).tinted(PAVED);
    let paved = |b: &mut Builder, x: (f32, f32), z: (f32, f32)| {
        b.block(Vec3::new(x.0, DUG - FOOT, z.0), Vec3::new(x.1, DUG, z.1));
    };
    paved(&mut b, (sl, sr), (head, foot));
    paved(&mut b, (xl, xr), (n0, n1));
    for (_, face, back) in sides {
        for k in 0..bays {
            paved(&mut b, (face.min(back), face.max(back)), alcove(k));
        }
    }
    // Each alcove's ceiling: stone from over its head up to what covers it.
    b.of(mat::STONE).tinted(tint);
    for (_, face, back) in sides {
        for k in 0..bays {
            let (a0, a1) = alcove(k);
            b.block(
                Vec3::new(face.min(back), NICHE, a0),
                Vec3::new(face.max(back), UNDER, a1),
            );
        }
    }
    // What covers it, under the graveyard's ground (the house covers its own).
    b.of(mat::STONE).tinted(tint);
    let covered = (
        Vec2::new(cx - HALF - ALCOVE - T, foot - T),
        Vec2::new(cx + HALF + ALCOVE + T, n1 + T),
    );
    let house = (Vec2::new(xl - T, FRONT), Vec2::new(xr + T, zb + T));
    slabs(&mut b, covered.0, covered.1, &[house], (UNDER, -0.06));
    // --- The shell: the graveyard's wall, its gate before the door, the graves.
    let (high, thick) = (1.1, 0.4);
    for (x0, x1) in [(0.0, cx - 1.6), (cx + 1.6, w)] {
        b.block(Vec3::new(x0, -0.3, 0.0), Vec3::new(x1, high, thick));
    }
    for x in [cx - 1.6, cx + 1.1] {
        b.block(Vec3::new(x, -0.3, 0.0), Vec3::new(x + 0.5, 1.7, thick));
    }
    b.block(Vec3::new(0.0, -0.3, d - thick), Vec3::new(w, high, d));
    for x in [0.0, w - thick] {
        b.block(
            Vec3::new(x, -0.3, thick),
            Vec3::new(x + thick, high, d - thick),
        );
    }
    let mut graves = 0;
    let mut z = 1.3;
    while z < d - 3.0 {
        let mut x = 1.1;
        while x < w - 2.0 {
            let by_house = x + 0.8 > house.0.x - 0.8
                && x < house.1.x + 0.8
                && z + 1.9 > house.0.y - 0.8
                && z < house.1.y + 0.8;
            let on_path = (x + 0.4 - cx).abs() < 2.0 && z < FRONT + 0.8;
            if !by_house && !on_path && rng.chance(0.6) {
                graves += 1;
                let grey = 150 + rng.below(50) as u8;
                b.of(mat::STONE).tinted([grey; 3]);
                b.block(Vec3::new(x, -0.2, z), Vec3::new(x + 0.8, 0.14, z + 1.7));
                // Its headstone, seated in the ground and let into the slab's end.
                let tall = rng.range(0.75, 1.15);
                b.block(
                    Vec3::new(x + 0.1, -0.05, z + 1.66),
                    Vec3::new(x + 0.7, tall, z + 1.86),
                );
            }
            x += 1.9;
        }
        z += 3.1;
    }

    // --- The inside: the stair, solid under every step, and a low wall
    // along its well.
    b.inner(true);
    b.of(mat::STONE).tinted(tint);
    for i in 0..steps {
        let z = foot - (i + 1) as f32 * RUN;
        b.block(
            Vec3::new(sl, DUG - 0.02, z),
            Vec3::new(sr, DUG + (i + 1) as f32 * rise, z + RUN),
        );
    }
    b.block(
        Vec3::new(sr, FLOOR, head),
        Vec3::new(sr + 0.18, FLOOR + 0.9, zb),
    );
    // The vault over the nave.
    let spring = DUG + 1.5;
    fort::vaulted_ceiling(
        &mut b,
        Vec2::new(xl, n0),
        Vec2::new(xr, n1),
        (1, bays),
        spring,
        CROWN - spring,
        tint,
    );
    // The alcoves: bones in racks, or a tomb under a candle, by turns.
    let fit = Fit {
        wood: [90, 64, 40],
        cloth: [230, 226, 214],
        high: 2.6,
        light: true,
    };
    let mut racks = Vec::new();
    for (n, (s, _, back)) in sides.into_iter().enumerate() {
        for k in 0..bays {
            let (a0, a1) = alcove(k);
            if (k + n) % 2 == 0 {
                racks.push(Bay {
                    at: Vec3::new(back, DUG, a0),
                    along: Vec3::Z,
                    out: Vec3::X * -s,
                    len: a1 - a0,
                    deep: ALCOVE,
                });
                continue;
            }
            let mid = (a0 + a1) * 0.5;
            let long = ((a1 - a0) * 0.5 - 0.1).min(0.95);
            let (x0, x1) = (back - s * 0.3, back - s * 1.2);
            let (x0, x1) = (x0.min(x1), x0.max(x1));
            b.of(mat::STONE).tinted([200, 194, 180]);
            b.block(
                Vec3::new(x0, DUG, mid - long),
                Vec3::new(x1, DUG + 0.7, mid + long),
            );
            b.block(
                Vec3::new(x0 - 0.06, DUG + 0.7, mid - long - 0.04),
                Vec3::new(x1 + 0.06, DUG + 0.82, mid + long + 0.04),
            );
            sconce(&mut b, Vec3::new(back, DUG, mid), Vec3::X * -s, DUG, 7.0);
        }
    }
    let stood = fittings::furnish_ossuary(&mut b, &racks, &fit);
    // The altar at the nave's end, its candles lit.
    fittings::furnish_chapel(
        &mut b,
        &Bay {
            at: Vec3::new(cx - 1.2, DUG, n1),
            along: Vec3::X,
            out: -Vec3::Z,
            len: 2.4,
            deep: 0.95,
        },
        &[],
        &fit,
    );
    // A sconce in the house, on its back wall.
    sconce(&mut b, Vec3::new(cx + 1.0, FLOOR, zb), -Vec3::Z, FLOOR, 8.0);
    b.inner(false);
    b.tinted([255; 3]);

    let mut built = Built::from(b);
    built.pits = vec![well];
    let door = Door {
        outside: Vec3::new(cx, 0.0, -1.0),
        inside: Vec3::new(cx, FLOOR, zi + 0.9),
    };
    let down = (sl + sr) * 0.5;
    built.rooms = vec![
        Room {
            kind: RoomKind::Chapel,
            name: PORCH,
            lo: Vec3::new(xl, FLOOR, zi),
            hi: Vec3::new(xr, EAVES, zb),
            way: vec![door.outside, door.inside],
        },
        Room {
            kind: RoomKind::Crypt,
            name: CATACOMB,
            lo: Vec3::new(cx - HALF - ALCOVE, DUG, n0),
            hi: Vec3::new(cx + HALF + ALCOVE, UNDER, n1),
            way: vec![
                door.outside,
                door.inside,
                Vec3::new(down, FLOOR, head - 0.5),
                Vec3::new(down, DUG, foot + 0.6),
                Vec3::new(cx, DUG, (n0 + n1) * 0.5),
            ],
        },
        Room {
            kind: RoomKind::Yard,
            name: "the catacomb's graveyard",
            lo: Vec3::new(thick, 0.0, thick),
            hi: Vec3::new(w - thick, 2.4, d - thick),
            way: Vec::new(),
        },
    ];
    built.doors = vec![door];
    let said = format!("{name} stone, {bays} bays, {stood} racks of bones, {graves} graves");
    (built, said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::District;
    use crate::kinds::Kind;
    use crate::kinds::tests::solid_of;
    use crate::walk::{Walker, Wish, tests::follow};

    /// A few lots of `kind`: its smallest, its largest, and sizes between.
    fn lots(kind: Kind) -> Vec<Lot> {
        let need = kind.need();
        (0..6u64)
            .map(|i| {
                let mut rng = Rng::stream(i, 0x1a2d, 1);
                let t = match i {
                    0 => Vec2::ZERO,
                    1 => Vec2::ONE,
                    _ => Vec2::new(rng.unit(), rng.unit()),
                };
                Lot {
                    size: need.min + (need.max - need.min) * t,
                    seed: i + 1,
                    district: District::default(),
                }
            })
            .collect()
    }

    /// Where the walker comes to rest, standing still.
    fn rest(walker: &mut Walker, solid: &crate::solid::Solid) -> Vec3 {
        for _ in 0..60 {
            walker.step(solid, &Wish::default());
        }
        walker.pos()
    }

    /// A lighthouse is climbed from outside its door, up the stair inside
    /// its wall and through the hatch, to its roof: the walker stands
    /// there under the open sky, higher than the watch chamber's ceiling,
    /// and the beacon burns beside them, a light of the shell (it is seen
    /// from far off) that reaches well beyond the tower.
    #[test]
    fn a_lighthouse_is_climbed_to_its_beacon() -> Result<(), String> {
        for lot in lots(Kind::Lighthouse) {
            let name = format!("the lighthouse of seed {}", lot.seed);
            let (built, _) = lighthouse(&lot);
            let roof = built
                .rooms
                .iter()
                .find(|r| r.name == BEACON)
                .ok_or(format!("{name}: no beacon"))?;
            let watch = built
                .rooms
                .iter()
                .find(|r| r.name == WATCH)
                .ok_or(format!("{name}: no watch chamber"))?;
            assert!(built.rooms.iter().any(|r| r.name == KEEPER), "{name}");
            assert_eq!(roof.kind, RoomKind::Roof, "{name}");
            let beacon = built
                .lights
                .iter()
                .find(|l| roof.holds(l.pos))
                .ok_or(format!("{name}: no light on its roof"))?;
            assert!(
                beacon.radius >= 20.0 && beacon.colour.max_element() > 1.5,
                "{name}: a beacon of {beacon:?}"
            );
            let solid = solid_of(&built.clone().whole(), &lot);
            let start = roof.way.first().copied().unwrap_or_default();
            assert!(start.y.abs() < 1e-3 && start.z < lot.size.y * 0.5, "{name}");
            // The flight from the watch chamber to the roof keeps the
            // stair's law (its way has a point on each tread): no step
            // taller than a step's most, a head's room over every tread.
            let flight: Vec<Vec3> = roof
                .way
                .iter()
                .copied()
                .filter(|p| p.y > watch.lo.y - 1e-3 && p.y <= roof.lo.y + 1e-3)
                .collect();
            assert!(flight.len() > 12, "{name}: its flight's way");
            for (a, c) in flight.iter().zip(flight.iter().skip(1)) {
                assert!(
                    c.y - a.y <= fort::RISE + 1e-3,
                    "{name}: a step of {} m at {c}",
                    c.y - a.y
                );
                let over = solid.headroom(*c + Vec3::Y * 0.05);
                assert!(
                    over.is_none_or(|h| h + 0.05 >= fort::HEADROOM - 1e-3),
                    "{name}: {over:?} m over the tread at {c}"
                );
            }
            let mut walker = Walker::new(start, 0.0);
            follow(&mut walker, &solid, &roof.way, false).map_err(|e| format!("{name}: {e}"))?;
            let p = rest(&mut walker, &solid);
            assert!(
                walker.grounded() && (p.y - roof.lo.y).abs() < 0.05 && p.y > watch.hi.y,
                "{name}: the climb ends at {p}, the roof is at {}",
                roof.lo.y
            );
            assert!(
                solid.headroom(p + Vec3::Y * 0.1).is_none(),
                "{name}: something is over the roof at {p}"
            );
            assert!(
                p.distance(beacon.pos) < 4.0,
                "{name}: the beacon is {} m from the stair's head",
                p.distance(beacon.pos)
            );
        }
        Ok(())
    }

    /// A catacomb is walked into and out again: from outside its gate,
    /// through the porch and down the stair to the vaulted nave, under the
    /// ground and under a vault; then back up the same way to the gate.
    #[test]
    fn a_catacomb_is_walked_down_into_and_out_again() -> Result<(), String> {
        for lot in lots(Kind::Catacomb) {
            let name = format!("the catacomb of seed {}", lot.seed);
            let (built, _) = catacomb(&lot);
            let crypt = built
                .rooms
                .iter()
                .find(|r| r.name == CATACOMB)
                .ok_or(format!("{name}: no catacomb"))?;
            assert_eq!(crypt.kind, RoomKind::Crypt, "{name}");
            assert!(crypt.kind.sacred() && crypt.hi.y < 0.0, "{name}");
            assert!(!built.pits.is_empty(), "{name}: nothing dug");
            // Lit down there, by flames that come with the inside.
            assert!(
                built.inside.lights.iter().any(|l| crypt.holds(l.pos)),
                "{name}: no flame in the catacomb"
            );
            let solid = solid_of(&built.clone().whole(), &lot);
            let start = crypt.way.first().copied().unwrap_or_default();
            let mut walker = Walker::new(start, 0.0);
            follow(&mut walker, &solid, &crypt.way, false)
                .map_err(|e| format!("{name}, down: {e}"))?;
            let p = rest(&mut walker, &solid);
            assert!(
                walker.grounded() && crypt.holds(p + Vec3::Y * 0.1),
                "{name}: the way down ends at {p}"
            );
            let over = solid.headroom(p + Vec3::Y * 0.1);
            assert!(
                over.is_some_and(|h| (1.9..3.4).contains(&h)),
                "{name}: {over:?} m over the nave's floor at {p}"
            );
            // Nowhere down there is open to the sky: over every place in
            // the nave and its alcoves there is stone (the stair's well is
            // under the porch's roof).
            // (Of its own stone: the ground over it is no ceiling.)
            let own = crate::solid::of(built.clone().whole().stone.triangles());
            let mut open = Vec::new();
            let (lo, hi) = (crypt.lo, crypt.hi);
            let n = ((hi - lo) / 0.3).ceil();
            for j in 1..n.z as usize {
                for i in 1..n.x as usize {
                    let at = Vec3::new(lo.x + i as f32 * 0.3, lo.y + 1.0, lo.z + j as f32 * 0.3);
                    if own.push(at, 0.2).is_none() && own.headroom(at).is_none() {
                        open.push(at);
                    }
                }
            }
            assert!(
                open.is_empty(),
                "{name}: open to the sky at {} places, the first {:?}",
                open.len(),
                open.first()
            );
            let back: Vec<Vec3> = crypt.way.iter().rev().skip(1).copied().collect();
            follow(&mut walker, &solid, &back, false).map_err(|e| format!("{name}, up: {e}"))?;
            let p = rest(&mut walker, &solid);
            assert!(
                walker.grounded() && p.y.abs() < 0.05 && p.distance(start) < 0.6,
                "{name}: the way back ends at {p}, not at {start}"
            );
        }
        Ok(())
    }

    /// No one outside a lighthouse is in one of its chambers: a point just
    /// out from its round wall, on any diagonal of the lot (where a box
    /// round the drum reaches furthest), at any height of the tower, is in
    /// no room of it; and the middle of each chamber is in that chamber.
    #[test]
    fn outside_a_lighthouses_round_wall_is_in_none_of_its_chambers() {
        for lot in lots(Kind::Lighthouse) {
            let (built, _) = lighthouse(&lot);
            let c = Vec3::new(lot.size.x * 0.5, 0.0, lot.size.y * 0.5);
            let solid = solid_of(&built.clone().whole(), &lot);
            // (Its wall's outer face on a diagonal, found by coming in
            // at it from outside, over the rocks and its door's leaf.)
            let toward = Vec3::new(1.0, 0.0, 1.0).normalize();
            let r = (0..500)
                .map(|i| 7.0 - i as f32 * 0.01)
                .find(|&far| solid.push(c + toward * far + Vec3::Y * 4.0, 0.02).is_some())
                .unwrap_or(0.0);
            assert!(
                (3.0..5.0).contains(&r),
                "seed {}: a wall {r} m out",
                lot.seed
            );
            for turn in [0.0, std::f32::consts::FRAC_PI_4] {
                let place = crate::kinds::Place::new(turn, Vec3::ZERO);
                let placed = built.clone().placed(place);
                let mid_xz = place.point(c);
                let chambers: Vec<&Room> = placed
                    .rooms
                    .iter()
                    .filter(|room| room.kind != RoomKind::Roof)
                    .collect();
                assert_eq!(chambers.len(), 2, "seed {}, turn {turn}", lot.seed);
                for room in &chambers {
                    let mid = mid_xz.with_y((room.lo.y + room.hi.y) * 0.5);
                    assert!(
                        room.holds(mid),
                        "seed {}, turn {turn}: {}",
                        lot.seed,
                        room.name
                    );
                    for k in 0..4 {
                        let a = FRAC_PI_2 * (k as f32 + 0.5);
                        let p = mid + Vec3::new(a.cos(), 0.0, a.sin()) * (r + 0.15);
                        let inside = chambers.iter().find(|o| o.holds(p));
                        assert!(
                            inside.is_none(),
                            "seed {}, turn {turn}: {p}, outside the wall, is in {:?}",
                            lot.seed,
                            inside.map(|o| o.name)
                        );
                    }
                }
            }
        }
    }

    /// Every headstone in a catacomb's graveyard stands in the ground, at
    /// the head of its grave: none floats over the turf. (A headstone: a
    /// thin upright slab of the yard; a grave: the long low one before it.)
    #[test]
    fn a_catacombs_headstones_stand_in_the_ground() {
        let mut seen = 0;
        for lot in lots(Kind::Catacomb) {
            let (built, _) = catacomb(&lot);
            let ends = built
                .pieces
                .iter()
                .skip(1)
                .copied()
                .chain([built.stone.indices.len() as u32]);
            let boxes: Vec<(Vec3, Vec3)> = built
                .pieces
                .iter()
                .zip(ends)
                .map(|(&from, to)| {
                    built
                        .stone
                        .indices
                        .iter()
                        .take(to as usize)
                        .skip(from as usize)
                        .filter_map(|&i| built.stone.vertices.get(i as usize))
                        .map(|v| Vec3::from(v.pos))
                        .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)))
                })
                .collect();
            let sized = |lo: Vec3, hi: Vec3, x: f32, z: (f32, f32)| {
                let size = hi - lo;
                (size.x - x).abs() < 1e-3 && size.z >= z.0 && size.z <= z.1
            };
            let graves: Vec<&(Vec3, Vec3)> = boxes
                .iter()
                .filter(|(lo, hi)| sized(*lo, *hi, 0.8, (1.69, 1.71)) && hi.y < 0.3)
                .collect();
            let stones: Vec<&(Vec3, Vec3)> = boxes
                .iter()
                .filter(|(lo, hi)| sized(*lo, *hi, 0.6, (0.1, 0.3)) && (0.7..1.2).contains(&hi.y))
                .collect();
            assert_eq!(
                stones.len(),
                graves.len(),
                "seed {}: headstones and graves",
                lot.seed
            );
            for (lo, hi) in &stones {
                assert!(
                    lo.y <= 0.01,
                    "seed {}: the headstone at {lo} floats {} m over the ground",
                    lot.seed,
                    lo.y
                );
                // Against its grave's slab, or in it: no gap between them.
                let at_head = graves.iter().any(|(g0, g1)| {
                    lo.x >= g0.x && hi.x <= g1.x && lo.z <= g1.z + 1e-3 && hi.z > g1.z
                });
                assert!(at_head, "seed {}: the headstone at {lo}", lot.seed);
            }
            seen += stones.len();
        }
        assert!(seen > 0, "no headstone in any graveyard");
    }

    /// Every arch of an aqueduct that still stands is walked under, from
    /// before it to behind it; and its upper tier stands on its lower one.
    #[test]
    fn every_standing_arch_of_an_aqueduct_is_walked_under() -> Result<(), String> {
        for lot in lots(Kind::Aqueduct) {
            let name = format!("the aqueduct of seed {}", lot.seed);
            let (built, _) = aqueduct(&lot);
            let solid = solid_of(&built.clone().whole(), &lot);
            let under = arches(&lot);
            assert!(under.len() >= 3, "{name}: {} arches stand", under.len());
            for (k, mid) in under.iter().enumerate() {
                let over = solid.headroom(*mid + Vec3::Y * 0.1);
                assert!(
                    over.is_some_and(|h| h > 5.0),
                    "{name}, arch {k}: {over:?} m under its crown"
                );
                let (before, behind) = (mid.with_z(0.5), mid.with_z(lot.size.y - 0.5));
                let mut walker = Walker::new(before, 0.0);
                follow(&mut walker, &solid, &[*mid, behind], false)
                    .map_err(|e| format!("{name}, arch {k}: {e}"))?;
            }
            let top = built
                .stone
                .vertices
                .iter()
                .map(|v| v.pos[1])
                .fold(0.0, f32::max);
            assert!(top > 11.0, "{name}: it stands {top} m high");
        }
        Ok(())
    }

    /// A stone circle is open between any two of its ring's stones (one
    /// walks out of it and in again through every gap), and each lintel
    /// lies on its uprights: under each end of every stone that is wholly
    /// over a head there is stone right up to it.
    #[test]
    fn a_stone_circle_is_walked_between_its_stones_and_its_lintels_rest() -> Result<(), String> {
        for lot in lots(Kind::StoneCircle) {
            let name = format!("the stone circle of seed {}", lot.seed);
            let (built, _) = stone_circle(&lot);
            let solid = solid_of(&built.clone().whole(), &lot);
            let c = Vec3::new(lot.size.x * 0.5, 0.0, lot.size.y * 0.5);
            let around = lot.size.min_element() * 0.5 - 2.6;
            let n = ((TAU * around / 3.3).round() as usize).max(8);
            for i in 0..n {
                let a = -FRAC_PI_2 + i as f32 * TAU / n as f32;
                let at = |r: f32| c + Vec3::new(a.cos(), 0.0, a.sin()) * r + Vec3::Y * TURF;
                let mut walker = Walker::new(at(around - 1.4), 0.0);
                follow(
                    &mut walker,
                    &solid,
                    &[at(around + 1.4), at(around - 1.4)],
                    false,
                )
                .map_err(|e| format!("{name}, gap {i}: {e}"))?;
            }
            // The lintels: the pieces whose every point is over a head.
            let ends = built
                .pieces
                .iter()
                .skip(1)
                .copied()
                .chain([built.stone.indices.len() as u32]);
            let mut lintels = 0;
            for (&from, to) in built.pieces.iter().zip(ends) {
                let mut points: Vec<Vec3> = built
                    .stone
                    .indices
                    .iter()
                    .take(to as usize)
                    .skip(from as usize)
                    .filter_map(|&i| built.stone.vertices.get(i as usize))
                    .map(|v| Vec3::from(v.pos))
                    .collect();
                points.sort_by(|a, c| {
                    a.to_array()
                        .partial_cmp(&c.to_array())
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                points.dedup_by(|a, c| a.distance(*c) < 1e-4);
                let low = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
                if low < 2.0 {
                    continue;
                }
                lintels += 1;
                // Its two ends: the middle of the corners nearer each of
                // the two corners furthest apart; under a point a foot in
                // from each, an upright's top is right under the lintel.
                let mid = points.iter().sum::<Vec3>() / points.len().max(1) as f32;
                let far = |from: Vec3| {
                    points
                        .iter()
                        .copied()
                        .max_by(|a, c| a.distance(from).total_cmp(&c.distance(from)))
                        .unwrap_or(mid)
                };
                let a = far(mid);
                let e = far(a);
                for (near, other) in [(a, e), (e, a)] {
                    let end: Vec<Vec3> = points
                        .iter()
                        .copied()
                        .filter(|p| p.distance(near) < p.distance(other))
                        .collect();
                    let end = end.iter().sum::<Vec3>() / end.len().max(1) as f32;
                    let p = end + (mid - end).with_y(0.0).normalize_or_zero() * 0.3;
                    let on = crate::solid::ground(&solid, p.x, p.z, low + 0.1, low - 0.1);
                    assert!(
                        on.is_some_and(|y| (y - low).abs() < 0.01),
                        "{name}: a lintel's end near {end} lies on {on:?}, its underside is at {low}"
                    );
                }
            }
            assert!(lintels >= 5, "{name}: {lintels} lintels");
        }
        Ok(())
    }
}
