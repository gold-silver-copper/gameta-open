//! The rare small places of the wild, one spot to a cell at most, each
//! on dry gentle ground well off every way, lot, step, pad, water and
//! crag: a cairn of stacked stones on a rise of the heath or of a
//! mountain's foot; a dry-stone sheepfold with a gap for its gate on a
//! meadow or the heath; and in the woods a woodcutters' camp, with its
//! pile of firewood, its chopping block, a lean-to, and a fire in a ring
//! of stones that is a real light.

#[cfg(test)]
use super::What;
use super::shapes::{self, Top, Turn};
use super::{Ground, Props};
use crate::land::{self, Cover, Land, Sample};
use glam::Vec2;
use gothic::church::FLAME;
use gothic::stone::mat;
use ::world::scatter::Scatter;
use seed::Rng;
use std::f32::consts::{SQRT_2, TAU};

/// A fold's half side, and how far a camp reaches from its fire.
const FOLD: f32 = 4.0;
const CAMP: f32 = 5.5;
/// The share of a wood's spots with a camp, and the steepest ground one
/// is pitched on.
const CAMPS: f32 = 0.05;
const PITCH: f32 = 0.14;
/// From this height a meadow is a mountain's foot, where cairns stand.
const FOOTHILL: f32 = 170.0;
/// A cairn stands this much over the mean of the ground 22 m round it.
const RISE: f32 = 1.4;
/// A camp's fire reaches this far.
pub(crate) const FIRELIGHT: f32 = 12.0;

/// The ground at eight points `r` round `p`.
fn round(land: &Land, p: Vec2, r: f32) -> [f32; 8] {
    std::array::from_fn(|k| {
        let q = p + Vec2::from_angle(k as f32 * TAU / 8.0) * r;
        land.height(q.x, q.y)
    })
}

/// How steep the ground is from `p` to `r` round it.
fn grade(land: &Land, p: Vec2, r: f32) -> f32 {
    let h = land.height(p.x, p.y);
    round(land, p, r)
        .into_iter()
        .map(|q| (q - h).abs() / r)
        .fold(0.0, f32::max)
}

/// The spot of cell `(i, j)`: where, its draws to come, and its first.
fn spot(land: &Land, i: i32, j: i32) -> (Vec2, Rng, f32) {
    let spot = Scatter::new(land.seed, 0x51735, land::CELL)
        .spread(0.7)
        .spot(i, j);
    let (p, mut dice) = (spot.at, spot.dice);
    let roll = dice.unit();
    (p, dice, roll)
}

/// Whether a place of the wild may be at `p`, whose ground is `s`: dry,
/// off the water's edge and off a crag.
fn wild(land: &Land, p: Vec2, s: &Sample) -> bool {
    s.dry() && s.wet.edge >= 10.0 && land.crag(p).is_none()
}

/// The fire of the camp's clearing of cell `(i, j)`, if it has one: a
/// matter of the land alone, so every cell round it knows it (a clearing
/// is kept wherever a camp may be pitched, also where a way or a lot
/// near leaves no room for the camp itself).
pub(super) fn clearing(land: &Land, i: i32, j: i32) -> Option<Vec2> {
    let (p, _, roll) = spot(land, i, j);
    if roll >= CAMPS {
        return None;
    }
    let (cover, s) = land.growth(p);
    (cover == Cover::Forest && wild(land, p, &s) && grade(land, p, CAMP) < PITCH).then_some(p)
}

pub(super) fn place(g: &Ground, out: &mut Props) {
    let land = g.land;
    let (p, mut dice, roll) = spot(land, g.i, g.j);
    let (cover, s) = land.growth(p);
    // The share of such spots with a camp, a cairn (where the ground
    // rises to one) and a fold.
    let (camps, cairns, folds): (f32, f32, f32) = match cover {
        Cover::Forest => (CAMPS, 0.0, 0.0),
        Cover::Heath => (0.0, 0.6, 0.1),
        Cover::Meadow if s.h > FOOTHILL => (0.0, 0.4, 0.03),
        Cover::Meadow => (0.0, 0.0, 0.03),
        _ => return,
    };
    if roll >= camps.max(cairns).max(folds) || !wild(land, p, &s) {
        return;
    }
    if roll < camps {
        // (Its clearing is its own: `open`, not `clear`.)
        if grade(land, p, CAMP) < PITCH && g.open(p, CAMP + 2.5) && g.dry(p, CAMP) {
            camp(g, out, p, &mut dice);
        }
        return;
    }
    let h = land.height(p.x, p.y);
    let rise = h - round(land, p, 22.0).into_iter().sum::<f32>() / 8.0;
    if roll < cairns && rise > RISE && grade(land, p, 2.0) < 0.5 {
        cairn(g, out, p, &mut dice);
    } else if roll < folds
        && grade(land, p, FOLD * 1.5) < 0.12
        && g.clear(p, FOLD * 1.5 + 3.0)
        && g.dry(p, FOLD * SQRT_2 + 0.3)
    {
        fold(g, out, p, &mut dice);
    }
}

/// Stones stacked on a height: three, each smaller and turned, the
/// lowest 0.8 m (by its size) round its foot. Solid.
pub(super) fn cairn(g: &Ground, out: &mut Props, p: Vec2, dice: &mut Rng) {
    let turn = dice.range(0.0, TAU);
    let size = dice.range(0.85, 1.15);
    let rock = |k: usize| Turn::of(5, turn + k as f32 * 0.8).twist(0.3);
    let foot = 0.8 * size;
    if !(g.clear(p, 2.5) && g.dry(p, foot)) {
        return;
    }
    let Some(root) = g.seat(&rock(0), p, foot) else {
        return;
    };
    out.solid.of(mat::ROCK).tinted([214, 208, 200]);
    let y = |h: f32| root.up + h * size;
    rock(0).build(
        &mut out.solid,
        root.base,
        &[(0.0, foot), (y(0.55), 0.62 * size)],
    );
    rock(1).build(
        &mut out.solid,
        root.base,
        &[(y(0.5), 0.52 * size), (y(1.0), 0.4 * size)],
    );
    rock(2)
        .top(Top::Point(y(1.5)))
        .build(&mut out.solid, root.base, &[(y(0.95), 0.3 * size)]);
    #[cfg(test)]
    out.note(What::Cairn, p, foot, true);
}

/// A sheepfold: four low walls of dry stone about a square of
/// `2 * FOLD` metres, with a gap in one for its gate. Solid. Not built
/// where one of its walls cannot be rooted.
fn fold(g: &Ground, out: &mut Props, p: Vec2, dice: &mut Rng) {
    let along = Vec2::from_angle(dice.range(0.0, TAU));
    let corner = |k: usize| {
        let (x, z) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .get(k % 4)
            .copied()
            .unwrap_or((0.0, 0.0));
        p + (along * x + along.perp() * z) * FOLD
    };
    // Each side in two pieces, each on its own dry ground; the gate is the
    // first side's second half, left open.
    let walls: Option<Vec<_>> = (0..4)
        .flat_map(|side| {
            let (a, c) = (corner(side), corner(side + 1));
            [(0.0, 0.5), (0.5, if side == 0 { 0.62 } else { 1.0 })].map(|(from, to)| {
                let (pa, pc) = (a.lerp(c, from), a.lerp(c, to));
                g.dry_span(pa, pc, 0.3)
                    .then(|| g.span(pa, pc, 0.3))
                    .flatten()
            })
        })
        .collect();
    let Some(walls) = walls else {
        return;
    };
    out.solid.of(mat::ROCK).tinted([206, 200, 190]);
    for (ra, rc) in walls {
        let top = dice.range(0.82, 0.95);
        shapes::wall(
            &mut out.solid,
            ra.base,
            rc.base,
            (ra.up + top, rc.up + top),
            0.5,
        );
    }
    #[cfg(test)]
    out.note(What::Sheepfold, p, FOLD * SQRT_2 + 0.3, true);
}

/// A woodcutters' camp round its fire. Not pitched where a piece of it
/// cannot be rooted.
fn camp(g: &Ground, out: &mut Props, p: Vec2, dice: &mut Rng) {
    let along = Vec2::from_angle(dice.range(0.0, TAU));
    let at = |x: f32, z: f32| p + along * x + along.perp() * z;
    let (front, back, half, tall) = (-2.4, -4.5, 1.4, 1.9);
    let stone = |k: usize| p + Vec2::from_angle(k as f32 * TAU / 6.0) * 0.62;
    let chopping = Turn::of(5, 0.2);
    // Every foot of it must be dry and rooted before any of it is built.
    let feet = || {
        let wood_a = at(1.2, 2.3);
        let wood_c = at(3.0, 2.9);
        let block_at = at(2.3, -1.7);
        let post_pts = [at(front, -half), at(front, half)];
        let back_pts = [at(back, half + 0.2), at(back, -half - 0.2)];
        let dry_all = g.dry(p, 0.75)
            && (0..6).all(|k| g.dry(stone(k), 0.2))
            && post_pts.iter().all(|&q| g.dry(q, 0.1))
            && back_pts.iter().all(|&q| g.dry(q, 0.3))
            && g.dry_span(wood_a, wood_c, 0.4)
            && g.dry(block_at, 0.36);
        if !dry_all {
            return None;
        }
        Some((
            g.root(p, 0.75)?,
            (0..6)
                .map(|k| g.root(stone(k), 0.2))
                .collect::<Option<Vec<_>>>()?,
            [g.root(post_pts[0], 0.1)?, g.root(post_pts[1], 0.1)?],
            [g.root(back_pts[0], 0.3)?, g.root(back_pts[1], 0.3)?],
            g.span(wood_a, wood_c, 0.4)?,
            g.seat(&chopping, block_at, 0.36)?,
        ))
    };
    let Some((fire, stones, posts, [far_right, far_left], (ra, rc), block)) = feet() else {
        return;
    };
    // The fire: a ring of stones, the embers and flame in it (drawn
    // only, glowing), and its light.
    out.solid.of(mat::ROCK).tinted([170, 164, 160]);
    for (k, root) in stones.into_iter().enumerate() {
        Turn::of(4, k as f32)
            .top(Top::Point(root.up + dice.range(0.2, 0.3)))
            .build(
                &mut out.solid,
                root.base,
                &[(0.0, 0.2), (root.up + 0.1, 0.2)],
            );
    }
    out.soft.of(mat::GLOW).tinted([255; 3]);
    Turn::of(5, 0.3).top(Top::Point(fire.up + 0.62)).build(
        &mut out.soft,
        fire.base,
        &[(0.0, 0.4), (fire.up + 0.1, 0.36)],
    );
    out.solid.light(fire.over(0.55), FLAME * 1.6, FIRELIGHT);

    // The lean-to behind it, open to the fire: two posts, and a roof of
    // boards from their heads down to the ground at its back.
    out.solid.of(mat::WOOD).tinted([124, 96, 68]);
    let [left, right] = posts.map(|root| {
        Turn::of(4, 0.5).build(
            &mut out.solid,
            root.base,
            &[(0.0, 0.09), (root.up + tall, 0.08)],
        );
        root.over(tall)
    });
    out.solid.tinted([150, 118, 84]);
    let eave = (right - left).normalize_or_zero() * 0.2;
    shapes::sheet(
        &mut out.solid,
        [left - eave, right + eave, far_right.base, far_left.base],
    );

    // The pile of firewood and the chopping block.
    out.solid.of(mat::WOOD).tinted([138, 104, 70]);
    let high = dice.range(0.6, 0.85);
    shapes::wall(
        &mut out.solid,
        ra.base,
        rc.base,
        (ra.up + high, rc.up + high),
        0.7,
    );
    out.solid.tinted([156, 126, 92]);
    chopping.build(
        &mut out.solid,
        block.base,
        &[(0.0, 0.36), (block.up + 0.42, 0.33)],
    );
    #[cfg(test)]
    out.note(What::Camp, p, CAMP, true);
}
