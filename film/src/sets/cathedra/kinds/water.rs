//! What crosses or meets water: bridges (plain, with houses on them, with
//! a gate tower), stepping stones at a ford, a quay with its crane.
//!
//! A bridge's or a ford's lot lies across the water: its road runs along
//! x, in at x = 0 and out at x = `size.x`, on the banks' level (y = 0) at
//! both ends; the lot's depth is the road's width. How deep the water is
//! does not come with the lot: a bridge's deck meets the banks at y = 0
//! and rises gently over the water, its arches spring about a metre under
//! the banks (lower for a wide round or pointed arch) and its piers and
//! abutments are founded 8 m down, so the water and its bed may lie
//! anywhere from about half a metre to 8 m under the banks: the world's
//! ground hides what is under the bed. Stepping stones stand from 1.5 m
//! down. Nothing here goes below the ground as a pit: the river's bed is
//! real ground.
//!
//! A quay's lot has the land at its front (the street) and the water at
//! its back: the quay's face stands [`REACH`] in front of the back edge,
//! and what is behind it is the world's water.

use super::compose::{self, Looks};
use super::{Built, District, Door, Kind, Lot, Need, Room, RoomKind, ground, secular};
use crate::sets::cathedra::church::FLAME;
use crate::sets::cathedra::geom::{Builder, Frame, arch_height, lancet, mat, ring};
use glam::{Vec2, Vec3};
use seed::Rng;
use std::f32::consts::{FRAC_PI_4, PI, TAU};

/// How deep a bridge's piers and a quay's face go under the banks.
const FOUND: f32 = 8.0;
/// Where a quay's face stands, in front of its lot's back edge.
pub const REACH: f32 = 3.5;
/// A stair's step.
const RISE: f32 = 0.2;
const RUN: f32 = 0.26;

/// How much ground each kind wants (x along its road or its quay, y
/// across). A bridge's x is the water's width and a little over (it rests
/// a metre on each bank), its y the road's width; it wants open ground at
/// both ends (`around`), where its ways in are. The water may be 0.5 to
/// 8 m under the banks (see the module's notes).
pub fn need(kind: Kind) -> Need {
    let (min, max, around) = match kind {
        Kind::Bridge => (Vec2::new(6.0, 3.5), Vec2::new(60.0, 8.0), true),
        Kind::HouseBridge => (Vec2::new(24.0, 22.0), Vec2::new(48.0, 28.0), true),
        Kind::FortifiedBridge => (Vec2::new(14.0, 7.0), Vec2::new(60.0, 10.0), true),
        Kind::Ford => (Vec2::new(5.0, 2.5), Vec2::new(30.0, 8.0), true),
        _ => (Vec2::new(14.0, 10.0), Vec2::new(40.0, 18.0), false),
    };
    Need { min, max, around }
}

/// What stands on `lot`, and what tells it apart from others of its kind.
pub fn build(kind: Kind, lot: &Lot) -> (Built, String) {
    match kind {
        Kind::Bridge => bridge(lot),
        Kind::HouseBridge => house_bridge(lot),
        Kind::FortifiedBridge => fortified(lot),
        Kind::Ford => ford(lot),
        _ => quay(lot),
    }
}

/// The stones bridges and quays are built of.
const STONES: [[u8; 3]; 5] = [
    [190, 182, 166],
    [212, 198, 168],
    [172, 116, 90],
    [140, 132, 120],
    [200, 176, 140],
];

fn stone(rng: &mut Rng) -> [u8; 3] {
    STONES
        .get(rng.below(STONES.len()))
        .copied()
        .unwrap_or([190; 3])
}

const WOODS: [[u8; 3]; 3] = [[74, 50, 32], [58, 40, 26], [92, 64, 40]];

fn wood(rng: &mut Rng) -> [u8; 3] {
    WOODS
        .get(rng.below(WOODS.len()))
        .copied()
        .unwrap_or([70, 50, 30])
}

/// The curve of a bridge's arches.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Round,
    Pointed,
    /// Less than a half circle, springing a metre under the banks.
    Segmental,
}

impl Shape {
    fn name(self) -> &'static str {
        match self {
            Shape::Round => "round",
            Shape::Pointed => "pointed",
            Shape::Segmental => "segmental",
        }
    }
}

/// What a bridge's body was built as.
struct Body {
    shape: Shape,
    arches: usize,
    /// Each pier's x range.
    piers: Vec<(f32, f32)>,
}

/// A bridge's body over the lot `l` long and `d` across: abutments on the
/// banks, piers with cutwaters on the front (upstream) side, arches
/// between, the deck rising `hump` at its middle. With `refuge`, one
/// pier's cutwater rises to the deck and the parapet goes round it.
/// Parapets when `parapets`.
#[allow(clippy::too_many_arguments)]
fn body(
    b: &mut Builder,
    rng: &mut Rng,
    l: f32,
    d: f32,
    hump: f32,
    refuge: bool,
    parapets: bool,
    tint: [u8; 3],
) -> Body {
    let deck = move |x: f32| {
        let u = (x - l * 0.5) / (l * 0.5);
        hump * (1.0 - u * u).max(0.0)
    };
    let shape = match rng.below(3) {
        0 => Shape::Round,
        1 => Shape::Pointed,
        _ => Shape::Segmental,
    };
    let abut = 1.0;
    let pier = rng.range(1.2, 1.8);
    let longest = rng.range(7.0, 9.0);
    let water = l - 2.0 * abut;
    let arches = (1..=7)
        .find(|&n| (water - (n - 1) as f32 * pier) / n as f32 <= longest)
        .unwrap_or(7);
    let span = (water - (arches - 1) as f32 * pier) / arches as f32;
    let hw = span * 0.5;
    let rise_of = |crown: f32| match shape {
        Shape::Round => hw,
        Shape::Pointed => hw * 1.25,
        Shape::Segmental => (crown + 1.0).clamp(0.6, hw * 0.8),
    };
    let ring_depth = 0.6 + 0.04 * span;
    b.of(mat::STONE).tinted(tint);
    // The abutments, founded deep, as high as the deck over them.
    for (x0, x1) in [(0.0, abut), (l - abut, l)] {
        compose::profile(b, &compose::steps(x0, x1, 2), |_| -FOUND, deck, 0.0, d);
    }
    let mut piers = Vec::new();
    for i in 0..arches {
        let x0 = abut + i as f32 * (span + pier);
        let xc = x0 + hw;
        let crown = deck(xc) - ring_depth;
        let rise = rise_of(crown);
        let spring = crown - rise;
        let lo = move |x: f32| {
            let u = (x - xc).clamp(-hw, hw);
            match shape {
                Shape::Segmental => {
                    let r = (hw * hw + rise * rise) / (2.0 * rise);
                    spring + (r * r - u * u).max(0.0).sqrt() - (r - rise)
                }
                _ => spring + arch_height(hw, rise, u),
            }
        };
        compose::profile(b, &compose::steps(x0, x0 + span, 16), lo, deck, 0.0, d);
        if i + 1 < arches {
            piers.push((x0 + span, x0 + span + pier));
        }
    }
    let refuge_at = (refuge && !piers.is_empty()).then(|| rng.below(piers.len()));
    for (k, &(x0, x1)) in piers.iter().enumerate() {
        compose::profile(b, &compose::steps(x0, x1, 2), |_| -FOUND, deck, 0.0, d);
        // The cutwater, its point upstream.
        let xm = (x0 + x1) * 0.5;
        let flush = refuge_at == Some(k);
        let top = if flush {
            deck(xm)
        } else {
            (deck(xm) - ring_depth - 0.6).min(0.2)
        };
        let base = [
            Vec3::new(x0, -FOUND, 0.0),
            Vec3::new(xm, -FOUND, -1.3),
            Vec3::new(x1, -FOUND, 0.0),
        ];
        b.prism(&base, Vec3::Y * (top + FOUND));
        if !flush {
            b.cone(
                &base.map(|p| p.with_y(top)),
                Vec3::new(xm, top + 0.6, -0.35),
            );
        }
    }
    if parapets {
        let (high, thick) = (0.95, 0.35);
        // The front parapet, broken where a refuge stands out from it.
        let mut runs = vec![(0.0, l)];
        if let Some(&(x0, x1)) = refuge_at.and_then(|k| piers.get(k)) {
            runs = vec![(0.0, x0), (x1, l)];
            let xm = (x0 + x1) * 0.5;
            let y = deck(xm) + high * 0.5;
            b.bar(
                &[
                    Vec3::new(x0 - 0.15, y, thick * 0.5),
                    Vec3::new(xm, y, -1.1),
                    Vec3::new(x1 + 0.15, y, thick * 0.5),
                ],
                Vec3::Y,
                high,
                thick,
                false,
            );
        }
        for (x0, x1) in runs {
            let n = ((x1 - x0) / 1.5).ceil().max(1.0) as usize;
            compose::profile(
                b,
                &compose::steps(x0, x1, n),
                |x| deck(x) - 0.01,
                |x| deck(x) + high,
                0.0,
                thick,
            );
        }
        let n = (l / 1.5).ceil().max(1.0) as usize;
        compose::profile(
            b,
            &compose::steps(0.0, l, n),
            |x| deck(x) - 0.01,
            |x| deck(x) + high,
            d - thick,
            d,
        );
    }
    b.tinted([255; 3]);
    Body {
        shape,
        arches,
        piers,
    }
}

/// The ways onto a bridge: from the bank before each end onto its deck.
fn ends(l: f32, z: f32, deck: impl Fn(f32) -> f32) -> Vec<Door> {
    vec![
        Door {
            outside: Vec3::new(-1.0, 0.0, z),
            inside: Vec3::new(1.5, deck(1.5), z),
        },
        Door {
            outside: Vec3::new(l + 1.0, 0.0, z),
            inside: Vec3::new(l - 1.5, deck(l - 1.5), z),
        },
    ]
}

/// A plain arched stone bridge, its deck humped gently over the water.
fn bridge(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xb41d, 1);
    let (l, d) = (lot.size.x, lot.size.y);
    let tint = stone(rng);
    // A grade of 0.12 at most where the deck leaves the banks.
    let hump = l * 0.03 * rng.range(0.2, 1.0);
    let refuge = rng.chance(0.4);
    let mut b = Builder::default();
    let body = body(&mut b, rng, l, d, hump, refuge, true, tint);
    let mut built = Built::from(b);
    let deck = |x: f32| {
        let u = (x - l * 0.5) / (l * 0.5);
        hump * (1.0 - u * u).max(0.0)
    };
    built.doors = ends(l, d * 0.5, deck);
    let said = format!(
        "{} {} arch{}{}{}",
        body.arches,
        body.shape.name(),
        if body.arches > 1 { "es" } else { "" },
        if hump > 0.5 { ", humped" } else { "" },
        if refuge && !body.piers.is_empty() {
            ", a refuge"
        } else {
            ""
        },
    );
    (built, said)
}

/// A town building on a lot of `size` (clamped to what its kind needs),
/// as a bridge holds it: with no cellar and no jetties.
fn house(kind: Kind, size: Vec2, seed: u64, district: District) -> (Built, Vec2) {
    let need = kind.need();
    let lot = Lot {
        size: size.clamp(need.min, need.max),
        seed,
        district,
    };
    let mut spec = secular::spec(kind, &lot);
    spec.cellar = None;
    spec.jetty = 0.0;
    (secular::raise(&lot, &spec), lot.size)
}

/// A bridge with a level deck and a row of houses each side of its road,
/// their fronts to the road and their backs over the water.
fn house_bridge(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xb41d, 2);
    let (l, d) = (lot.size.x, lot.size.y);
    let tint = stone(rng);
    let mut b = Builder::default();
    let body = body(&mut b, rng, l, d, 0.0, false, false, tint);
    let mut built = Built::from(b);
    // The houses' depth: the road between them 4 m wide or more.
    let deep = ((d - rng.range(4.0, 5.0)) * 0.5).clamp(9.0, 12.5);
    let road = d - 2.0 * deep;
    let n = (l / 7.5).round().max(1.0) as usize;
    let wide = l / n as f32;
    let mut kinds: Vec<Kind> = vec![Kind::House, Kind::Shop, Kind::Shop];
    if deep <= 10.5 {
        kinds.push(Kind::Cottage);
    }
    let mut shops = 0;
    for (row, looks) in [(0.0, Looks::Back), (d - deep, Looks::Front)] {
        for i in 0..n {
            let kind = rng.pick(&kinds).copied().unwrap_or(Kind::House);
            shops += usize::from(kind == Kind::Shop);
            let seed = seed::mix(lot.seed, (row as u64) << 8 | i as u64);
            let (h, size) = house(kind, Vec2::new(wide, deep), seed, lot.district);
            compose::join(
                &mut built,
                compose::set(h, looks, Vec2::new(i as f32 * wide, row), size),
            );
        }
    }
    built.doors.extend(ends(l, d * 0.5, |_| 0.0));
    let said = format!(
        "{} {} arch{}, {} houses a side, {shops} shops, a road of {:.0} m",
        body.arches,
        body.shape.name(),
        if body.arches > 1 { "es" } else { "" },
        n,
        road.round()
    );
    (built, said)
}

/// Steps along x from `foot` (going `dir`, ±1), across `z`, from `y0` to `y1`.
fn flight(b: &mut Builder, foot: f32, dir: f32, z: (f32, f32), y0: f32, y1: f32) -> f32 {
    let n = ((y1 - y0) / RISE).ceil().max(1.0) as usize;
    let rise = (y1 - y0) / n as f32;
    for i in 0..n {
        let (xa, xb) = (
            foot + dir * i as f32 * RUN,
            foot + dir * (i + 1) as f32 * RUN,
        );
        b.block(
            Vec3::new(xa.min(xb), y0 - 0.02, z.0),
            Vec3::new(xa.max(xb), y0 + (i + 1) as f32 * rise, z.1),
        );
    }
    foot + dir * n as f32 * RUN
}

/// A level bridge with a gate tower over its road: a passage through the
/// tower's ground storey shut by a portcullis, a stair beside it up to a
/// guard room and on to a battlemented top.
fn fortified(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xb41d, 3);
    let (l, d) = (lot.size.x, lot.size.y);
    let tint = stone(rng);
    let mut b = Builder::default();
    let body = body(&mut b, rng, l, d, 0.0, false, true, tint);
    // The tower: as deep as the bridge is wide, 10 m along it.
    let (t, long) = (0.9, 10.0);
    let middle = l >= long + 12.0 && rng.chance(0.5);
    let tx = if middle { (l - long) * 0.5 } else { 0.5 };
    let (xi0, xi1, zi0, zi1) = (tx + t, tx + long - t, t, d - t);
    // The stair's room beside the passage, behind a partition.
    let zp = zi0 + 1.4;
    let (y1, y2) = (4.4, rng.range(7.6, 8.4));
    let zc = (zp + zi1) * 0.5;
    b.of(mat::STONE).tinted(tint);
    // Side walls, with arrow slits in the guard room.
    for (z0, z1) in [(0.0, t), (d - t, d)] {
        let f = Frame::wall(Vec3::new(xi0, 0.0, z0), Vec3::new(xi1, 0.0, z0));
        let half = (xi1 - xi0) * 0.5;
        for k in 0..2 {
            let u = k as f32 * half;
            let slit = vec![
                Vec2::new(u + half * 0.5 + 0.07, y1 + 0.9),
                Vec2::new(u + half * 0.5 + 0.07, y1 + 1.9),
                Vec2::new(u + half * 0.5 - 0.07, y1 + 1.9),
                Vec2::new(u + half * 0.5 - 0.07, y1 + 0.9),
            ];
            b.panel(
                &f,
                Vec2::new(u, -0.3),
                Vec2::new(u + half, y2 + 0.5),
                &slit,
                0.0,
                z1 - z0,
            );
        }
    }
    // End walls, the passage's arch through each.
    let hw = ((zi1 - zp) * 0.5 - 0.05).min(1.7);
    let rise = hw * 1.1;
    let spring = y1 - 0.45 - rise;
    for (from, to, at) in [
        (Vec3::new(tx, 0.0, 0.0), Vec3::new(tx, 0.0, d), zc),
        (
            Vec3::new(tx + long, 0.0, d),
            Vec3::new(tx + long, 0.0, 0.0),
            d - zc,
        ),
    ] {
        let f = Frame::wall(from, to);
        b.panel(
            &f,
            Vec2::new(0.0, -0.3),
            Vec2::new(d, y2 + 0.5),
            &lancet(at, hw, 0.0, spring, rise, 8),
            -t,
            0.0,
        );
    }
    // Battlements on the walls' top.
    let merlons = |b: &mut Builder, a: Vec3, c: Vec3, n: usize, across: Vec3| {
        for k in 0..n {
            let p = a + (c - a) * ((k as f32 + 0.25) / n as f32);
            let q = a + (c - a) * ((k as f32 + 0.75) / n as f32);
            let (lo, hi) = (p.min(q), p.max(q) + across);
            b.block(lo.with_y(y2 + 0.5), hi.with_y(y2 + 1.25));
        }
    };
    let nx = (long / 1.2).floor() as usize;
    let nz = (d / 1.2).floor() as usize;
    merlons(
        &mut b,
        Vec3::new(tx, 0.0, 0.0),
        Vec3::new(tx + long, 0.0, 0.0),
        nx,
        Vec3::Z * t,
    );
    merlons(
        &mut b,
        Vec3::new(tx, 0.0, d - t),
        Vec3::new(tx + long, 0.0, d - t),
        nx,
        Vec3::Z * t,
    );
    merlons(
        &mut b,
        Vec3::new(tx, 0.0, t),
        Vec3::new(tx, 0.0, d - t),
        nz,
        Vec3::X * t,
    );
    merlons(
        &mut b,
        Vec3::new(tx + long - t, 0.0, t),
        Vec3::new(tx + long - t, 0.0, d - t),
        nz,
        Vec3::X * t,
    );
    // The top's floor, with the hatch over the upper stair.
    let foot2 = xi1 - 1.3;
    let head2 = foot2 - ((y2 - y1) / RISE).ceil() * RUN;
    let back = (zi1 - 1.1, zi1);
    for (lo, hi) in ground(
        Vec2::new(xi0, zi0),
        Vec2::new(xi1, zi1),
        &[(Vec2::new(head2, back.0), Vec2::new(foot2, back.1))],
    ) {
        b.block(Vec3::new(lo.x, y2 - 0.2, lo.y), Vec3::new(hi.x, y2, hi.y));
    }
    // The portcullis, drawn up out of a head's way.
    b.of(mat::IRON).tinted([60, 56, 52]);
    b.fine(|b| {
        let n = 7;
        for k in 0..n {
            let z = zc - hw + 2.0 * hw * (k as f32 + 0.5) / n as f32;
            b.block(
                Vec3::new(xi0 + 0.08, 2.5, z - 0.03),
                Vec3::new(xi0 + 0.14, y1 - 0.2, z + 0.03),
            );
        }
        b.block(
            Vec3::new(xi0 + 0.06, 2.5, zc - hw),
            Vec3::new(xi0 + 0.16, 2.6, zc + hw),
        );
    });
    b.of(mat::STONE).tinted(tint);
    b.light(Vec3::new(tx + long * 0.5, 3.4, zc), FLAME * 1.2, 12.0);
    // The inside: the partition with its door, the guard room's floor, the stairs.
    b.inner(true);
    let f = Frame::wall(Vec3::new(xi0, 0.0, zp - 0.3), Vec3::new(xi1, 0.0, zp - 0.3));
    b.of(mat::STONE).tinted(tint);
    b.panel(
        &f,
        Vec2::new(0.0, -0.3),
        Vec2::new(xi1 - xi0, y1 - 0.2),
        &[
            Vec2::new(1.05, 0.0),
            Vec2::new(1.05, 2.1),
            Vec2::new(0.15, 2.1),
            Vec2::new(0.15, 0.0),
        ],
        0.0,
        0.3,
    );
    let foot1 = xi0 + 1.2;
    let head1 = foot1 + (y1 / RISE).ceil() * RUN;
    b.of(mat::WOOD).tinted(wood(rng));
    for (lo, hi) in ground(
        Vec2::new(xi0, zi0),
        Vec2::new(xi1, zi1),
        &[(Vec2::new(foot1, zi0), Vec2::new(head1, zp - 0.3))],
    ) {
        b.block(Vec3::new(lo.x, y1 - 0.2, lo.y), Vec3::new(hi.x, y1, hi.y));
    }
    b.of(mat::STONE).tinted(tint);
    flight(&mut b, foot1, 1.0, (zi0, zp - 0.3), 0.0, y1);
    flight(&mut b, foot2, -1.0, back, y1, y2);
    b.light(Vec3::new(head1 + 0.5, y1 + 2.0, zc), FLAME, 9.0);
    b.inner(false);
    b.tinted([255; 3]);
    let mut built = Built::from(b);
    let mut doors = ends(l, zc, |_| 0.0);
    let stair = Door {
        outside: Vec3::new(xi0 + 0.6, 0.0, zp + 0.9),
        inside: Vec3::new(xi0 + 0.6, 0.0, zi0 + 0.55),
    };
    doors.push(stair);
    built.doors = doors;
    let zs = zi0 + 0.55;
    let to_guard = vec![
        stair.outside,
        stair.inside,
        Vec3::new(foot1 - 0.3, 0.0, zs),
        Vec3::new(head1 + 0.45, y1, zs),
        Vec3::new(head1 + 0.45, y1, zp + 0.5),
    ];
    let mut to_top = to_guard.clone();
    let zb = (back.0 + back.1) * 0.5;
    to_top.extend([
        Vec3::new(foot2 + 0.6, y1, zb),
        Vec3::new(head2 - 0.6, y2, zb),
    ]);
    built.rooms = vec![
        Room {
            kind: RoomKind::Chamber,
            name: "the guard room",
            lo: Vec3::new(xi0, y1, zi0),
            hi: Vec3::new(xi1, y2 - 0.2, zi1),
            way: to_guard,
        },
        Room {
            kind: RoomKind::Roof,
            name: "the tower's top",
            lo: Vec3::new(xi0, y2, zi0),
            hi: Vec3::new(xi1, y2 + 2.0, zi1),
            way: to_top,
        },
    ];
    let said = format!(
        "{} {} arch{}, the tower {}",
        body.arches,
        body.shape.name(),
        if body.arches > 1 { "es" } else { "" },
        if middle { "midstream" } else { "at its end" },
    );
    (built, said)
}

/// Stepping stones across a ford, in one line or two, ford posts at its
/// ends for some; or a clapper bridge: slabs on low piers of stone.
fn ford(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0xf04d, 1);
    let (l, d) = (lot.size.x, lot.size.y);
    let tint = stone(rng);
    let mut b = Builder::default();
    b.of(mat::STONE).tinted(tint);
    let mid = d * 0.5;
    let form = rng.below(3);
    let mut doors = Vec::new();
    let said = if form < 2 {
        let lines: Vec<f32> = if form == 0 {
            vec![mid]
        } else {
            vec![mid - 0.45, mid + 0.45]
        };
        let n = ((l - 0.4) / 0.65).floor().max(1.0) as usize;
        let gap = (l - 0.4) / n as f32;
        for (k, &z) in lines.iter().enumerate() {
            let shift = if k == 1 { gap * 0.5 } else { 0.0 };
            for i in 0..n {
                let x = 0.2 + gap * (i as f32 + 0.5) + shift;
                if x > l - 0.3 {
                    continue;
                }
                let r = rng.range(0.24, 0.3);
                let top = rng.range(0.15, 0.25);
                b.column(
                    Vec3::new(x, -1.5, z + rng.range(-0.06, 0.06)),
                    r,
                    1.5 + top,
                    6,
                    rng.range(0.0, TAU),
                );
            }
        }
        format!(
            "stepping stones in {} line{}",
            lines.len(),
            if lines.len() > 1 { "s" } else { "" }
        )
    } else {
        // Piers every two metres or so, a slab from each to the next.
        let n = (l / rng.range(1.7, 2.3)).round().max(1.0) as usize;
        let span = l / n as f32;
        let (top, wide) = (0.25, rng.range(1.0, 1.3).min(d - 0.4));
        for i in 0..=n {
            let x = (i as f32 * span).clamp(0.3, l - 0.3);
            b.block(
                Vec3::new(x - 0.3, -1.5, mid - wide * 0.5 - 0.1),
                Vec3::new(x + 0.3, top, mid + wide * 0.5 + 0.1),
            );
        }
        for i in 0..n {
            let (x0, x1) = (i as f32 * span, (i + 1) as f32 * span);
            b.block(
                Vec3::new(x0 + 0.02, top, mid - wide * 0.5),
                Vec3::new(x1 - 0.02, top + 0.16, mid + wide * 0.5),
            );
        }
        let up = top + 0.16;
        doors = vec![
            Door {
                outside: Vec3::new(-1.0, 0.0, mid),
                inside: Vec3::new(1.0, up, mid),
            },
            Door {
                outside: Vec3::new(l + 1.0, 0.0, mid),
                inside: Vec3::new(l - 1.0, up, mid),
            },
        ];
        format!("a clapper bridge of {n} slabs")
    };
    let posts = rng.chance(0.5) && d >= 2.5;
    if posts {
        b.of(mat::WOOD).tinted(wood(rng));
        for x in [0.15, l - 0.15] {
            for z in [mid - 1.0, mid + 1.0] {
                let z = z.clamp(0.15, d - 0.15);
                b.block(
                    Vec3::new(x - 0.08, -0.4, z - 0.08),
                    Vec3::new(x + 0.08, 1.3, z + 0.08),
                );
            }
        }
    }
    b.tinted([255; 3]);
    let mut built = Built::from(b);
    built.doors = doors;
    (
        built,
        format!("{said}{}", if posts { ", posts" } else { "" }),
    )
}

/// A quay along the water at the lot's back: paving to its face, bollards
/// and rings, a ladder down, goods waiting, and a crane: a treadwheel
/// crane's timber house or a round stone crane tower, its jib out over
/// the water.
fn quay(lot: &Lot) -> (Built, String) {
    let rng = &mut Rng::stream(lot.seed, 0x9a4e, 1);
    let (w, d) = (lot.size.x, lot.size.y);
    let zf = d - REACH;
    let tint = stone(rng);
    let timber = wood(rng);
    let mut b = Builder::default();
    b.of(mat::PAVING).tinted([170, 160, 146]);
    b.block(Vec3::new(0.0, -0.3, 0.0), Vec3::new(w, 0.08, zf - 1.2));
    b.of(mat::STONE).tinted(tint);
    b.block(Vec3::new(0.0, -6.0, zf - 1.2), Vec3::new(w, 0.12, zf));
    let left = rng.chance(0.5);
    let tower = rng.chance(0.45);
    let floor = 0.3;
    // The crane's ground, x from `cx0` to `cx1`.
    let (cx0, cx1) = if left { (1.0, 6.6) } else { (w - 6.6, w - 1.0) };
    let mut rooms = Vec::new();
    let mut doors = Vec::new();
    if tower {
        let (r, t, h) = (2.8, 0.6, rng.range(5.2, 6.2));
        let c = Vec3::new((cx0 + cx1) * 0.5, 0.0, zf - 0.8 - r);
        let n = 12;
        let turn = -PI * 0.5 + PI / n as f32;
        let (outer, inner) = (ring(c, r, n, turn), ring(c, r - t, n, turn));
        b.of(mat::STONE).tinted(tint);
        b.column(c - Vec3::Y * 0.3, r - t + 0.05, 0.3 + floor, n, turn);
        for i in 0..n {
            let j = (i + 1) % n;
            let (Some(&a), Some(&e), Some(&ia), Some(&ie)) =
                (outer.get(i), outer.get(j), inner.get(i), inner.get(j))
            else {
                continue;
            };
            // The door is in the segment that faces the land.
            let y0 = if i == 0 { floor + 2.2 } else { -0.3 };
            b.prism(&[a, e, ie, ia].map(|p| p.with_y(y0)), Vec3::Y * (h - y0));
        }
        b.block(
            Vec3::new(c.x - 0.7, -0.3, c.z - r - 0.5),
            Vec3::new(c.x + 0.7, 0.15, c.z - r + 0.1),
        );
        b.of(mat::ROOF).tinted([84, 90, 96]);
        b.cone(
            &ring(c + Vec3::Y * h, r + 0.3, n, turn),
            c + Vec3::Y * (h + 3.2),
        );
        // The wheel, on its axle from the wall.
        b.of(mat::WOOD).tinted(timber);
        wheel(&mut b, Vec3::new(c.x - 1.6, floor + 1.45, c.z), 1.3, 1.0);
        axle(&mut b, Vec3::new(c.x - 2.35, floor + 1.45, c.z), 1.8);
        b.bar(
            &[
                Vec3::new(c.x, h - 0.4, c.z + r - 0.3),
                Vec3::new(c.x, h + 0.6, d - 0.3),
            ],
            Vec3::X,
            0.26,
            0.26,
            false,
        );
        hook(&mut b, Vec3::new(c.x, h + 0.45, d - 0.35));
        b.light(Vec3::new(c.x + 0.8, floor + 2.0, c.z), FLAME, 7.0);
        let door = Door {
            outside: Vec3::new(c.x, 0.0, c.z - r - 1.0),
            inside: Vec3::new(c.x, floor, c.z - r + t + 0.9),
        };
        doors.push(door);
        rooms.push(Room {
            kind: RoomKind::Workshop,
            name: "the crane's wheel house",
            lo: Vec3::new(c.x - r + t, floor, c.z - r + t),
            hi: Vec3::new(c.x + r - t, h - 0.3, c.z + r - t),
            way: vec![door.outside, door.inside],
        });
    } else {
        let (t, side, h) = (0.25, 4.9, rng.range(4.4, 5.0));
        let (x0, z0) = (cx0 + 0.35, zf - 0.7 - side);
        let (xi, zi) = (x0 + t, z0 + t);
        let inner = side - 2.0 * t;
        b.of(mat::STONE).tinted(tint);
        b.block(
            Vec3::new(x0, -0.3, z0),
            Vec3::new(x0 + side, floor, z0 + side),
        );
        let xd = xi + inner - 1.4;
        b.block(
            Vec3::new(xd - 0.6, -0.3, z0 - 0.5),
            Vec3::new(xd + 0.6, 0.15, z0),
        );
        b.of(mat::WOOD).tinted(timber);
        let top = floor + h;
        b.block(Vec3::new(x0, floor, z0), Vec3::new(xi, top, z0 + side));
        b.block(
            Vec3::new(x0 + side - t, floor, z0),
            Vec3::new(x0 + side, top, z0 + side),
        );
        b.block(
            Vec3::new(xi, floor, z0 + side - t),
            Vec3::new(x0 + side - t, top, z0 + side),
        );
        let f = Frame::wall(Vec3::new(xi, 0.0, z0), Vec3::new(xi + inner, 0.0, z0));
        b.panel(
            &f,
            Vec2::new(0.0, floor - 0.2),
            Vec2::new(inner, top),
            &[
                Vec2::new(xd - xi + 0.55, floor),
                Vec2::new(xd - xi + 0.55, floor + 2.1),
                Vec2::new(xd - xi - 0.55, floor + 2.1),
                Vec2::new(xd - xi - 0.55, floor),
            ],
            0.0,
            t,
        );
        let mid = Vec3::new(x0 + side * 0.5, top, z0 + side * 0.5);
        b.of(mat::TILE).tinted([150, 72, 44]);
        b.cone(
            &ring(
                mid,
                (side * 0.5 + 0.3) * std::f32::consts::SQRT_2,
                4,
                FRAC_PI_4,
            ),
            mid + Vec3::Y * rng.range(2.0, 2.8),
        );
        b.of(mat::WOOD).tinted(timber);
        wheel(
            &mut b,
            Vec3::new(xi + 0.2, floor + 1.95, zi + inner * 0.5),
            1.8,
            1.0,
        );
        axle(
            &mut b,
            Vec3::new(xi - 0.1, floor + 1.95, zi + inner * 0.5),
            1.5,
        );
        b.bar(
            &[
                Vec3::new(mid.x, top - 0.3, z0 + side - 0.1),
                Vec3::new(mid.x, top + 0.8, d - 0.3),
            ],
            Vec3::X,
            0.26,
            0.26,
            false,
        );
        hook(&mut b, Vec3::new(mid.x, top + 0.65, d - 0.35));
        b.light(Vec3::new(xd, floor + 2.2, zi + inner * 0.5), FLAME, 7.0);
        let door = Door {
            outside: Vec3::new(xd, 0.0, z0 - 1.0),
            inside: Vec3::new(xd, floor, zi + 0.9),
        };
        doors.push(door);
        rooms.push(Room {
            kind: RoomKind::Workshop,
            name: "the crane's wheel house",
            lo: Vec3::new(xi, floor, zi),
            hi: Vec3::new(xi + inner, top - 0.2, zi + inner),
            way: vec![door.outside, door.inside],
        });
    }
    // Bollards along the edge, clear of the crane.
    b.of(mat::STONE).tinted(tint);
    let mut bollards = 0;
    let mut x = 1.2;
    while x < w - 1.0 {
        if x < cx0 - 0.5 || x > cx1 + 0.5 {
            b.column(Vec3::new(x, 0.12, zf - 0.6), 0.22, 0.6, 8, 0.0);
            bollards += 1;
        }
        x += rng.range(4.0, 6.0);
    }
    // Rings and a ladder down the face.
    let ladder = rng.chance(0.6);
    b.of(mat::IRON).tinted([70, 66, 62]);
    b.fine(|b| {
        let mut x = 2.5;
        while x < w - 1.0 {
            if x < cx0 || x > cx1 {
                b.block(
                    Vec3::new(x - 0.12, -0.6, zf),
                    Vec3::new(x + 0.12, -0.4, zf + 0.05),
                );
            }
            x += 5.0;
        }
        if ladder {
            let lx = if left { w - 2.0 } else { 2.0 };
            for s in [-0.25, 0.25] {
                b.block(
                    Vec3::new(lx + s - 0.03, -3.0, zf + 0.06),
                    Vec3::new(lx + s + 0.03, 0.1, zf + 0.12),
                );
            }
            for k in 0..10 {
                let y = -2.8 + k as f32 * 0.3;
                b.block(
                    Vec3::new(lx - 0.25, y, zf + 0.06),
                    Vec3::new(lx + 0.25, y + 0.04, zf + 0.12),
                );
            }
        }
    });
    // Goods waiting on the far side from the crane: barrels and bales.
    let goods = 1 + rng.below(4);
    let (gx0, gx1) = if left {
        (cx1 + 1.5, w - 1.0)
    } else {
        (1.0, cx0 - 1.5)
    };
    let mut at = gx0;
    let mut laid = 0;
    for _ in 0..goods {
        if at + 1.6 > gx1 {
            break;
        }
        let z = rng.range(1.5, (zf - 3.0).max(1.6));
        if rng.chance(0.5) {
            b.of(mat::WOOD).tinted([110, 76, 44]);
            for k in 0..2 {
                b.column(
                    Vec3::new(at + 0.4 + k as f32 * 0.8, 0.08, z + 0.4),
                    0.35,
                    0.9,
                    8,
                    0.0,
                );
            }
        } else {
            b.of(mat::CLOTH).tinted([196, 180, 140]);
            b.block(Vec3::new(at, 0.08, z), Vec3::new(at + 1.5, 0.8, z + 1.0));
        }
        laid += 1;
        at += 2.4;
    }
    b.tinted([255; 3]);
    let mut built = Built::from(b);
    built.doors = doors;
    built.rooms = rooms;
    let said = format!(
        "{}, {bollards} bollards, {laid} lots of goods{}",
        if tower {
            "a crane tower"
        } else {
            "a crane house"
        },
        if ladder { ", a ladder" } else { "" }
    );
    (built, said)
}

/// A treadwheel: a disc `r` across, `wide` thick along x from `at.x`, upright, its middle at `at`.
fn wheel(b: &mut Builder, at: Vec3, r: f32, wide: f32) {
    let rim: Vec<Vec3> = (0..16)
        .map(|i| {
            let a = i as f32 / 16.0 * TAU;
            Vec3::new(at.x, at.y + a.sin() * r, at.z + a.cos() * r)
        })
        .collect();
    b.prism(&rim, Vec3::X * wide);
}

/// An axle from `at` along x, `long` long.
fn axle(b: &mut Builder, at: Vec3, long: f32) {
    let round: Vec<Vec3> = (0..8)
        .map(|i| {
            let a = i as f32 / 8.0 * TAU;
            Vec3::new(at.x, at.y + a.sin() * 0.1, at.z + a.cos() * 0.1)
        })
        .collect();
    b.prism(&round, Vec3::X * long);
}

/// A rope from the jib's end at `tip` down over the water, its hook.
fn hook(b: &mut Builder, tip: Vec3) {
    b.of(mat::CLOTH).tinted([150, 128, 90]);
    b.fine(|b| {
        b.bar(&[tip, tip - Vec3::Y * 2.6], Vec3::X, 0.04, 0.04, false);
        b.of(mat::IRON).tinted([60, 56, 52]);
        b.block(
            tip - Vec3::new(0.08, 2.85, 0.03),
            tip - Vec3::new(-0.08, 2.6, -0.03),
        );
    });
    b.of(mat::WOOD);
}
