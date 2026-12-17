//! What the worked land has standing on it: a vineyard's rows of posts
//! and vines with aisles to walk between them; dry-stone walls and
//! post-and-rail fences along some of the edges of the fields' blocks
//! (`land::FIELD_BLOCK`), open wherever a way, a stream, a lot or a pad
//! comes near; and by the roads a milestone now and then and clumps of
//! hedge.

#[cfg(test)]
use super::What;
use super::scrub::{self, BUSH, ROOM};
use super::shapes::{self, Top, Turn};
use super::{Ground, Props, Root};
use crate::land::{Cover, FIELD_BLOCK, Place};
use glam::{Vec2, Vec2Swizzles};
use gothic::stone::mat;
use seed::Rng;
use std::f32::consts::TAU;

/// A vineyard's rows are this far apart, a post every `POST` along one.
const AISLE: f32 = 3.2;
const POST: f32 = 4.0;
/// A wall's or a fence's piece is this long, and every `GATE`th is left
/// out for a way through.
const PIECE: f32 = 4.0;
const GATE: i32 = 6;
/// A wall or a fence keeps this far from every way, lot, step, pad and
/// stream.
const OPEN: f32 = 6.0;
/// A milestone and a hedge stand this far beyond a road's edge.
const MILESTONE: f32 = 2.5;
const HEDGE: f32 = 3.2;

pub(super) fn work(g: &Ground, out: &mut Props) {
    vineyards(g, out);
    bounds(g, out);
    wayside(g, out);
}

/// The rows of the vineyards in the cell: each post where the land's
/// cover is vineyard, dry, rooted and clear of every way, lot and step;
/// between a post and the next along its row, a rail and a strip of vine.
fn vineyards(g: &Ground, out: &mut Props) {
    for site in g.sites.iter().filter(|s| s.place == Place::Vineyard) {
        let shape = site.shape();
        let (rows, posts) = (
            (shape.half.y / AISLE).floor() as i32,
            (shape.half.x / POST).floor() as i32,
        );
        let at = |a: i32, b: i32| shape.world(Vec2::new(a as f32 * POST, b as f32 * AISLE));
        // (A post's own foot, whichever cell builds it.)
        let post = |p: Vec2| -> Option<Root> {
            (g.land.cover(p) == Cover::Vineyard && g.stands(p, 0.1, ROOM))
                .then(|| g.root(p, 0.1))
                .flatten()
        };
        for b in -rows..=rows {
            for a in -posts..=posts {
                let p = at(a, b);
                if !g.cell.contains(p) {
                    continue;
                }
                let Some(root) = post(p) else {
                    continue;
                };
                out.solid.of(mat::WOOD).tinted([120, 92, 66]);
                Turn::of(4, 0.6).build(
                    &mut out.solid,
                    root.base,
                    &[(0.0, 0.08), (root.up + 1.5, 0.07)],
                );
                #[cfg(test)]
                out.note(What::Vine, p, 0.1, true);
                if a == posts {
                    continue;
                }
                let Some(far) = post(at(a + 1, b)) else {
                    continue;
                };
                out.soft.of(mat::WOOD).tinted([120, 92, 66]);
                shapes::upright(&mut out.soft, root.over(1.45), far.over(1.45), 0.07);
                let tint = [[104, 148, 60], [122, 160, 66], [92, 134, 58]]
                    .get((a + b).rem_euclid(3) as usize)
                    .copied()
                    .unwrap_or([104, 148, 60]);
                out.soft.of(mat::LEAF).tinted(tint);
                shapes::upright(&mut out.soft, root.over(0.45), far.over(0.45), 1.0);
            }
        }
    }
}

/// What stands along a piece of a field's edge.
#[derive(Clone, Copy, PartialEq)]
enum Bound {
    Wall,
    Fence,
}

/// The walls and fences along the edges of the fields' blocks: a piece
/// from each point of an edge in the cell to the next along it, where
/// the edge is one that has a wall, both its ends are in field or meadow
/// (one in a field), dry, and nothing a walker uses and no stream is
/// within [`OPEN`] of either end. A wall's piece lies on the ground all
/// its length; a fence's rails run from post to post, and a post stands
/// at every point a rail comes to or leaves from: no rail ends in the
/// air, at a gate, a corner or where the next piece is left out.
fn bounds(g: &Ground, out: &mut Props) {
    let seed = g.land.seed;
    for axis in 0..2 {
        let (lo, hi) = if axis == 0 {
            (g.cell.lo, g.cell.hi)
        } else {
            (g.cell.lo.yx(), g.cell.hi.yx())
        };
        // (A cell holds at most one edge each way: a block is wider.)
        let line = (hi.x / FIELD_BLOCK).floor();
        let x = line * FIELD_BLOCK;
        if !(lo.x..hi.x).contains(&x) {
            continue;
        }
        let point = |m: i32| {
            let p = Vec2::new(x, m as f32 * PIECE);
            if axis == 0 { p } else { p.yx() }
        };
        let lies = |p: Vec2| {
            let (cover, s) = g.land.growth(p);
            let open = s.wet.edge > OPEN && g.clear(p, OPEN) && g.dry(p, 0.3);
            (open && matches!(cover, Cover::Field | Cover::Meadow)).then_some(cover)
        };
        // What the piece from point `m` to the next is, if it is there.
        let piece = |m: i32| -> Option<Bound> {
            // Which block's side the piece is on: a side is walled whole
            // or not at all, one in three.
            let side = (m as f32 * PIECE / FIELD_BLOCK).floor() as i32;
            let h = seed::cell3(seed, 0xfe2ce, line as i32, side, axis);
            if h % 3 != 0 || m.rem_euclid(GATE) == GATE - 1 {
                return None;
            }
            let (ca, cc) = (lies(point(m))?, lies(point(m + 1))?);
            (ca == Cover::Field || cc == Cover::Field).then_some(if (h >> 8) % 5 < 3 {
                Bound::Wall
            } else {
                Bound::Fence
            })
        };
        // The feet of the two posts of the rails from point `m` to the next.
        let rails = |m: i32| -> Option<(Root, Root)> {
            (piece(m)? == Bound::Fence)
                .then(|| Some((g.root(point(m), 0.3)?, g.root(point(m + 1), 0.3)?)))
                .flatten()
        };
        let (first, last) = ((lo.y / PIECE).ceil() as i32, (hi.y / PIECE).ceil() as i32);
        for m in first..last {
            let (a, c) = (point(m), point(m + 1));
            let wall_key = (piece(m) == Some(Bound::Wall)).then_some((seed, line as i32, m, axis));
            emit_boundary_slot(g, out, a, c, rails(m - 1), rails(m), wall_key);
        }
    }
}

/// Emits one boundary slot at `a -> c`: fence post and rails whenever rails
/// arrive from the previous slot or leave from this one (independent of any
/// outgoing wall, whether built or refused), and a dry-stone wall when
/// `wall_key` is present and the span is dry and rootable.
pub(super) fn emit_boundary_slot(
    g: &Ground,
    out: &mut Props,
    a: Vec2,
    c: Vec2,
    before: Option<(Root, Root)>,
    after: Option<(Root, Root)>,
    wall_key: Option<(u64, i32, i32, i32)>,
) {
    if let Some(ra) = after.map(|(ra, _)| ra).or(before.map(|(_, ra)| ra)) {
        out.solid.of(mat::WOOD).tinted([132, 104, 76]);
        Turn::of(4, 0.4).build(
            &mut out.solid,
            ra.base,
            &[(0.0, 0.09), (ra.up + 1.15, 0.08)],
        );
        #[cfg(test)]
        out.note(What::Fence, a, 0.1, true);
        if let Some((_, rc)) = after {
            out.soft.of(mat::WOOD).tinted([132, 104, 76]);
            for y in [0.5, 0.95] {
                shapes::upright(&mut out.soft, ra.over(y), rc.over(y), 0.1);
            }
            #[cfg(test)]
            out.note(What::Rail, (a + c) * 0.5, PIECE * 0.5, false);
        }
    }
    if let Some((seed, line, m, axis)) = wall_key {
        if !g.dry_span(a, c, 0.3) {
            return;
        }
        let Some((ra, rc)) = g.span(a, c, 0.3) else {
            return;
        };
        // Dry stone, its top a little uneven.
        let mut dice = Rng::new(seed::cell3(seed, 0x57a11, line, m, axis));
        let tint = *dice
            .pick(&[[255u8; 3], [214, 206, 196], [188, 184, 186]])
            .unwrap_or(&[255; 3]);
        out.solid.of(mat::ROCK).tinted(tint);
        let top = dice.range(0.88, 1.0);
        shapes::wall(
            &mut out.solid,
            ra.base,
            rc.base,
            (ra.up + top, rc.up + top),
            0.5,
        );
        #[cfg(test)]
        out.note(What::Wall, (a + c) * 0.5, PIECE * 0.5, true);
    }
}

/// By the roads: a milestone every so often beside a road, and clumps of
/// hedge (with a sapling in some) beside roads and lanes where they pass
/// fields and meadows. Each belongs to the cell it stands in.
fn wayside(g: &Ground, out: &mut Props) {
    let seed = g.land.seed;
    for w in &g.ways {
        let along = (w.b - w.a).normalize_or_zero();
        if along == Vec2::ZERO {
            continue;
        }
        let h = seed::cell(seed, 0x3117e, w.a.x.to_bits(), w.a.y.to_bits());
        let mut dice = Rng::new(h);
        let side = if dice.chance(0.5) { 1.0 } else { -1.0 };
        let off = along.perp() * side;
        // A milestone: about one stretch of a road in eighteen.
        let p = w.a + off * (w.half + MILESTONE);
        if !w.lane && dice.chance(0.055) && g.cell.contains(p) {
            milestone(g, out, p, off, &mut dice);
        }
        // A hedge on each side, where the land beside the way is worked.
        for (k, side) in [1.0, -1.0].into_iter().enumerate() {
            let mut dice = Rng::new(seed::mix(h, 0x4ed9e + k as u64));
            let p = w.a + along * dice.range(0.0, 6.0) + along.perp() * side * (w.half + HEDGE);
            if !g.cell.contains(p) {
                continue;
            }
            let roll = dice.unit();
            let (cover, s) = g.land.growth(p);
            let share = match cover {
                Cover::Field => 0.4,
                Cover::Meadow => 0.12,
                _ => 0.0,
            };
            if roll >= share || !s.dry() || g.gap(p) < HEDGE - 0.5 {
                continue;
            }
            hedge(g, out, p, along, &mut dice);
        }
    }
}

/// An upright stone with a rounded head, its face to the road. Solid.
pub(super) fn milestone(g: &Ground, out: &mut Props, p: Vec2, off: Vec2, dice: &mut Rng) {
    let on_land = matches!(
        g.land.cover(p),
        Cover::Meadow | Cover::Field | Cover::Forest | Cover::Heath
    );
    let stone = Turn::of(4, off.to_angle() + TAU / 8.0);
    if !(on_land && g.stands(p, 0.3, ROOM)) {
        return;
    }
    let Some(root) = g.seat(&stone, p, 0.3) else {
        return;
    };
    let tall = dice.range(0.9, 1.1);
    out.solid.of(mat::STONE).tinted([188, 180, 166]);
    stone.top(Top::Point(root.up + tall)).build(
        &mut out.solid,
        root.base,
        &[(0.0, 0.3), (root.up + tall * 0.82, 0.27)],
    );
    #[cfg(test)]
    out.note(What::Milestone, p, 0.3, true);
}

/// A clump of hedge along a way: bushes side by side, in some a sapling.
fn hedge(g: &Ground, out: &mut Props, p: Vec2, along: Vec2, dice: &mut Rng) {
    let mut grown = false;
    for k in -1..=1 {
        let at = p + along * (k as f32 * 1.7);
        if g.clear(at, BUSH) {
            scrub::bush(g, out, at, Cover::Meadow, dice);
            grown = true;
        }
    }
    if !grown {
        return;
    }
    if dice.chance(0.3)
        && g.clear(p, 0.8)
        && let Some(root) = g.root(p, 0.2)
    {
        // A sapling: a thin stem and a small head, drawn only.
        let tall = dice.range(2.4, 3.4);
        out.soft.of(mat::WOOD).tinted([110, 84, 60]);
        Turn::of(4, 0.0).top(Top::Open).build(
            &mut out.soft,
            root.base,
            &[(0.0, 0.07), (root.up + tall, 0.05)],
        );
        out.soft.of(mat::LEAF).tinted([96, 140, 62]);
        Turn::of(5, dice.range(0.0, TAU))
            .under()
            .top(Top::Point(1.7))
            .build(
                &mut out.soft,
                root.over(tall - 0.9),
                &[(0.0, 0.45), (0.6, 0.8)],
            );
    }
    #[cfg(test)]
    out.note(What::Hedge, p, 2.5, false);
}
