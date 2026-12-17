//! What grows and lies under and between the trees, a spot to every
//! patch of [`PATCH`] metres: bushes and ferns in the woods and along
//! their edges, heather and gorse on the heath and the mountains' feet,
//! fallen logs and stumps where a wood is cut, boulders on the scree and
//! the heights and mossy ones on the banks, reeds in the marsh and along
//! the water, and in the fields the standing corn and a rick here and
//! there.
//!
//! Leaves, reeds, corn and logs are drawn only; a stump, a boulder and a
//! rick are solid and stand, their whole foot dry, clear of every way,
//! lot, step and pad. Each spot belongs to the one cell its point is in.

#[cfg(test)]
use super::What;
use super::shapes::{self, Top, Turn, lift};
use super::{Ground, Props};
use crate::land::{self, Cover, Strip};
use glam::Vec2;
use gothic::stone::mat;
use ::world::scatter::{Scatter, Spot};
use seed::Rng;
use std::f32::consts::TAU;

/// Metres between spots, and the salt of their scatter.
pub(super) const PATCH: f32 = 4.0;
const SALT: u64 = 0x5c2b;
/// How far a bush, a fern and a clump of heather reach from their
/// middles (a bush's and the heather's furthest mound, a fern's tips).
pub(super) const BUSH: f32 = 1.8;
const FERN: f32 = 1.1;
const HEATHER: f32 = 1.3;
/// Reeds and mossy boulders keep within this of the water's edge.
const SHORE: f32 = 12.0;
/// From this height the meadows are the mountains' feet.
const FOOTHILL: f32 = 170.0;
/// The room a walker is left round anything solid.
pub(super) const ROOM: f32 = 1.0;
/// How far a wood's edge is looked for from a meadow's spot.
const MARGIN: f32 = 9.0;
/// How far a boulder's axis leans, metres a metre of its height.
const LEAN: f32 = 0.12;
/// How much wider a rick is at its eaves than at its foot.
const BULGE: f32 = 1.04;

/// What a spot of the wild may hold.
#[derive(Clone, Copy)]
enum Grows {
    Bush,
    Fern,
    Heather,
    Log,
    Stump,
    Boulder,
    Reeds,
    Rick,
}

/// What a spot may hold: each with its share of the spots.
fn shares(cover: Cover, h: f32, shore: bool) -> &'static [(Grows, f32)] {
    match cover {
        Cover::Forest if shore => &[
            (Grows::Reeds, 0.14),
            (Grows::Boulder, 0.04),
            (Grows::Bush, 0.07),
            (Grows::Fern, 0.1),
        ],
        Cover::Forest if h > FOOTHILL => &[
            (Grows::Bush, 0.06),
            (Grows::Fern, 0.1),
            (Grows::Log, 0.02),
            (Grows::Stump, 0.012),
            (Grows::Boulder, 0.04),
        ],
        Cover::Forest => &[
            (Grows::Bush, 0.08),
            (Grows::Fern, 0.12),
            (Grows::Log, 0.02),
            (Grows::Stump, 0.012),
            (Grows::Boulder, 0.012),
        ],
        Cover::Heath => &[
            (Grows::Heather, 0.14),
            (Grows::Bush, 0.04),
            (Grows::Boulder, 0.04),
        ],
        Cover::Rock => &[(Grows::Boulder, 0.12)],
        Cover::Marsh => &[(Grows::Reeds, 0.25)],
        Cover::Meadow if shore => &[(Grows::Reeds, 0.2), (Grows::Boulder, 0.04)],
        Cover::Meadow if h > FOOTHILL => &[
            (Grows::Heather, 0.05),
            (Grows::Boulder, 0.03),
            (Grows::Bush, 0.02),
        ],
        Cover::Meadow => &[(Grows::Rick, 0.0008), (Grows::Bush, 0.012)],
        _ => &[],
    }
}

/// The scatter of the spots of the world of `seed`.
pub(super) fn patches(seed: u64) -> Scatter {
    Scatter::new(seed, SALT, PATCH)
}

/// The spots of cell `(i, j)` of the world of `seed`, each owned by the
/// one cell its point is in: the patches of the cell and a ring of them
/// round it are asked, and a spot is the cell's if its point, as it is
/// in numbers, is in the cell (a patch's point can round onto the next
/// cell's edge).
pub(super) fn spots(seed: u64, i: i32, j: i32) -> Vec<Spot> {
    let n = (land::CELL / PATCH) as i32;
    let patches = patches(seed);
    (-1..=n)
        .flat_map(|gj| (-1..=n).map(move |gi| (i * n + gi, j * n + gj)))
        .map(|(qi, qj)| patches.spot(qi, qj))
        .filter(|spot| crate::world::cell_of(spot.at) == (i, j))
        .collect()
}

/// The spots of the cell, each with what the land's cover grows there.
pub(super) fn scatter(g: &Ground, out: &mut Props) {
    for spot in spots(g.land.seed, g.i, g.j) {
        let (p, mut dice) = (spot.at, spot.dice);
        let roll = dice.unit();
        let (cover, s) = g.land.growth(p);
        if !s.dry() {
            continue;
        }
        let shore = s.wet.edge < SHORE;
        if cover == Cover::Field {
            crop(g, out, p, roll, &mut dice);
            continue;
        }
        let mut left = roll;
        let mut what = None;
        for &(w, share) in shares(cover, s.h, shore) {
            if left < share {
                what = Some(w);
                break;
            }
            left -= share;
        }
        // Bushes thicken along a wood's edge.
        if what.is_none() && cover == Cover::Meadow && roll > 0.85 {
            let out_to = p + Vec2::from_angle(dice.range(0.0, TAU)) * MARGIN;
            if g.land.cover(out_to) == Cover::Forest {
                what = Some(Grows::Bush);
            }
        }
        match what {
            Some(Grows::Bush) => {
                if g.clear(p, BUSH) {
                    bush(g, out, p, cover, &mut dice);
                    #[cfg(test)]
                    out.note(What::Bush, p, BUSH, false);
                }
            }
            Some(Grows::Fern) => fern(g, out, p, &mut dice),
            Some(Grows::Heather) => heather(g, out, p, &mut dice),
            Some(Grows::Log) => log(g, out, p, &mut dice),
            Some(Grows::Stump) => stump(g, out, p, &mut dice),
            Some(Grows::Boulder) => {
                let big = if cover == Cover::Rock { 1.9 } else { 1.3 };
                boulder(g, out, p, dice.range(0.45, big), shore, &mut dice);
            }
            Some(Grows::Reeds) => reeds(g, out, p, &mut dice),
            Some(Grows::Rick) => haystack(g, out, p, &mut dice),
            None => {}
        }
    }
}

/// One of `of`, by a draw.
fn one<const N: usize>(dice: &mut Rng, of: [[u8; 3]; N]) -> [u8; 3] {
    of.get(dice.below(N)).copied().unwrap_or([255; 3])
}

/// A bush: two or three low mounds of leaves together, dark olive, warm
/// green or russet (gorse-gold on the heath). It is the caller's to
/// see that it reaches ([`BUSH`]) over no way or lot.
pub(super) fn bush(g: &Ground, out: &mut Props, p: Vec2, cover: Cover, dice: &mut Rng) {
    let tint = if cover == Cover::Heath {
        one(dice, [[150, 140, 60], [96, 110, 58], [112, 96, 60]])
    } else {
        one(
            dice,
            [[48, 82, 44], [86, 128, 58], [150, 86, 46], [62, 100, 48]],
        )
    };
    out.soft.of(mat::LEAF).tinted(tint);
    let turn = dice.range(0.0, TAU);
    let mounds = 2 + dice.below(2);
    for k in 0..mounds {
        let r = dice.range(0.55, 0.95);
        let at = p + Vec2::from_angle(turn + k as f32 * 2.2) * if k == 0 { 0.0 } else { 0.85 };
        let Some(root) = g.root(at, r) else {
            continue;
        };
        Turn::of(5, turn + k as f32)
            .twist(0.5)
            .top(Top::Point(root.up + r * 1.25))
            .build(
                &mut out.soft,
                root.base,
                &[(0.0, r * 0.85), (root.up + r * 0.5, r)],
            );
    }
}

/// A fern: five fronds fanned out from one foot, each arching up and
/// out to a point.
fn fern(g: &Ground, out: &mut Props, p: Vec2, dice: &mut Rng) {
    if !g.clear(p, FERN) {
        return;
    }
    let Some(root) = g.root(p, 0.9) else {
        return;
    };
    out.soft
        .of(mat::LEAF)
        .tinted(one(dice, [[62, 122, 58], [84, 140, 62]]));
    let turn = dice.range(0.0, TAU);
    let size = dice.range(0.7, 1.1);
    for k in 0..5 {
        let way = Vec2::from_angle(turn + k as f32 * TAU / 5.0);
        let (out_to, side) = (lift(way, 0.0) * size, lift(way.perp(), 0.0) * size);
        let middle = root.over(0.55 * size) + out_to * 0.5;
        let tip = root.over(0.3 * size) + out_to * 0.95;
        shapes::sheet(
            &mut out.soft,
            [root.base, middle - side * 0.2, tip, middle + side * 0.2],
        );
    }
    #[cfg(test)]
    out.note(What::Fern, p, FERN, false);
}

/// A clump of heather (purple-rose) or gorse (gold-olive): two low
/// cushions side by side.
fn heather(g: &Ground, out: &mut Props, p: Vec2, dice: &mut Rng) {
    if !g.clear(p, HEATHER) {
        return;
    }
    let tint = one(
        dice,
        [
            [146, 84, 142],
            [170, 104, 150],
            [164, 148, 62],
            [126, 78, 120],
        ],
    );
    out.soft.of(mat::LEAF).tinted(tint);
    let turn = dice.range(0.0, TAU);
    for k in 0..2 {
        let r = dice.range(0.4, 0.7);
        let at = p + Vec2::from_angle(turn) * 0.55 * k as f32;
        let Some(root) = g.root(at, r) else {
            continue;
        };
        Turn::of(5, turn + k as f32 * 0.9)
            .top(Top::Point(root.up + r * 0.7))
            .build(
                &mut out.soft,
                root.base,
                &[(0.0, r), (root.up + r * 0.3, r * 0.85)],
            );
    }
    #[cfg(test)]
    out.note(What::Heather, p, HEATHER, false);
}

/// A fallen log, lying along the ground: drawn only, bedded along its
/// whole span so it never bridges a dip in mid-air or crosses water.
fn log(g: &Ground, out: &mut Props, p: Vec2, dice: &mut Rng) {
    let half = Vec2::from_angle(dice.range(0.0, TAU)) * dice.range(1.1, 1.9);
    let r = dice.range(0.17, 0.26);
    let (a, c) = (p - half, p + half);
    if !g.clear(p, half.length() + 0.5) {
        return;
    }
    let Some((end_a, end_c)) = g.log_span(a, c, r) else {
        return;
    };
    out.soft
        .of(mat::WOOD)
        .tinted(one(dice, [[104, 80, 58], [128, 110, 92]]));
    shapes::beam(&mut out.soft, end_a, end_c, r, 5);
    #[cfg(test)]
    out.note(What::Log, p, half.length(), false);
}

/// A stump, low enough to step onto, its foot wider than its top: solid.
pub(super) fn stump(g: &Ground, out: &mut Props, p: Vec2, dice: &mut Rng) {
    let r = dice.range(0.24, 0.4);
    let foot = r * 1.3;
    let turn = Turn::of(5, dice.range(0.0, TAU));
    if !g.stands(p, foot, ROOM) {
        return;
    }
    let Some(root) = g.seat(&turn, p, foot) else {
        return;
    };
    out.solid.of(mat::WOOD).tinted([122, 96, 70]);
    turn.build(
        &mut out.solid,
        root.base,
        &[(0.0, foot), (root.up + dice.range(0.28, 0.44), r)],
    );
    #[cfg(test)]
    out.note(What::Stump, p, foot, true);
}

/// A boulder of radius `r`, sunk into the ground, mossy by the water:
/// solid. Its axis leans from its buried foot, so its widest ring (over
/// the ground) stands off its middle by its lean over that height: it
/// stands only where all of that is dry and out of a walker's way.
pub(super) fn boulder(g: &Ground, out: &mut Props, p: Vec2, r: f32, mossy: bool, dice: &mut Rng) {
    let turn = Turn::of(5, dice.range(0.0, TAU))
        .twist(dice.range(-0.5, 0.5))
        .stretch(dice.range(0.75, 1.0))
        .lean(Vec2::from_angle(dice.range(0.0, TAU)) * LEAN);
    let tall = r * dice.range(0.7, 1.2);
    if !g.clear(p, r + ROOM) {
        return;
    }
    let Some(root) = g.seat(&turn, p, r * 0.95) else {
        return;
    };
    let reach = r + LEAN * (root.up + tall * 0.4);
    if !g.stands(p, reach, ROOM) {
        return;
    }
    let tint = if mossy {
        one(dice, [[122, 146, 108], [148, 150, 132]])
    } else {
        one(dice, [[255; 3], [206, 200, 196], [176, 172, 178]])
    };
    out.solid.of(mat::ROCK).tinted(tint);
    turn.build(
        &mut out.solid,
        root.base,
        &[
            (0.0, r * 0.95),
            (root.up + tall * 0.4, r),
            (root.up + tall, r * dice.range(0.35, 0.6)),
        ],
    );
    #[cfg(test)]
    out.note(What::Boulder, p, reach, true);
}

/// A stand of reeds, green or ochre: slender stalks together, each
/// leaning its own way to a point, a cattail's head on one.
fn reeds(g: &Ground, out: &mut Props, p: Vec2, dice: &mut Rng) {
    if !g.clear(p, 1.0) {
        return;
    }
    let Some(root) = g.root(p, 0.7) else {
        return;
    };
    let tint = one(dice, [[112, 144, 72], [188, 160, 92], [140, 156, 80]]);
    let turn = dice.range(0.0, TAU);
    for k in 0..5 {
        let off = Vec2::from_angle(turn + k as f32 * 2.4) * (0.1 + 0.12 * k as f32);
        let foot = root.base + lift(off, 0.0);
        let tall = dice.range(1.1, 1.9);
        let stalk = Turn::of(3, k as f32)
            .lean(Vec2::from_angle(turn + k as f32 * 1.7) * dice.range(0.0, 0.12));
        out.soft.of(mat::LEAF).tinted(tint);
        stalk
            .top(Top::Point(root.up + tall))
            .build(&mut out.soft, foot, &[(0.0, 0.07)]);
        if k == 0 {
            let at = root.up + tall * 0.68;
            out.soft.of(mat::WOOD).tinted([96, 62, 40]);
            Turn { n: 4, ..stalk }.under().build(
                &mut out.soft,
                foot,
                &[(at, 0.06), (at + 0.28, 0.06)],
            );
        }
    }
    #[cfg(test)]
    out.note(What::Reeds, p, 1.0, false);
}

/// A rick of hay or straw: a round stack, widest at its eaves, under a
/// cone of thatch. Solid.
pub(super) fn haystack(g: &Ground, out: &mut Props, p: Vec2, dice: &mut Rng) {
    let r = dice.range(1.2, 1.7);
    let turn = Turn::of(6, dice.range(0.0, TAU));
    if !g.stands(p, r * BULGE, ROOM + 0.5) {
        return;
    }
    let Some(root) = g.seat(&turn, p, r) else {
        return;
    };
    out.solid
        .of(mat::WOOD)
        .tinted(one(dice, [[216, 180, 100], [202, 164, 88]]));
    turn.top(Top::Point(root.up + r * 1.9)).build(
        &mut out.solid,
        root.base,
        &[(0.0, r), (root.up + r * 0.8, r * BULGE)],
    );
    #[cfg(test)]
    out.note(What::Haystack, p, r * BULGE, true);
}

/// What a field's spot holds: a length of standing corn along its
/// strip (a bank of it, its top narrower than its foot), a lower one of
/// green on a green strip, and now and then a rick.
fn crop(g: &Ground, out: &mut Props, p: Vec2, roll: f32, dice: &mut Rng) {
    if roll < 0.005 {
        haystack(g, out, p, dice);
        return;
    }
    let (strip, along) = land::strip(g.land.seed, p);
    let (share, tall, tints) = match strip {
        Strip::Corn => (0.5, 0.8, [[226, 194, 108], [212, 178, 92]]),
        Strip::Green => (0.2, 0.4, [[124, 168, 78], [140, 180, 86]]),
        Strip::Ploughed => return,
    };
    if roll > share || !g.clear(p, 2.0) {
        return;
    }
    let tint = one(dice, tints);
    let tall = tall * dice.range(0.85, 1.15);
    let row = along * dice.range(1.3, 1.8);
    let Some((a, c)) = g.span(p - row, p + row, 0.6) else {
        return;
    };
    out.soft.of(mat::GRASS).tinted(tint);
    shapes::ridge(
        &mut out.soft,
        a.base,
        c.base,
        (a.up + tall, c.up + tall),
        1.2,
        0.55,
    );
    #[cfg(test)]
    out.note(What::Crop, p, 1.8, false);
}
