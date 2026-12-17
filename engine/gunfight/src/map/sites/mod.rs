//! The generators, one a theme's `layout`: each lays a site on a `Plot`
//! and says where its way in is, the places hostiles may stand and the
//! beats they may walk. What is common to them, a floor split into rooms
//! with doors between them and the door in an outer wall, is here.

mod causeway;
mod compound;
mod home;
mod kill_house;
mod market;
mod office;
mod open;
mod warehouse;
mod yard;

use glam::Vec2;

pub use home::{Dwelling, dwelling};

use super::{
    dice::Roll,
    layout::Bounds,
    plot::{Fill, Gap, Gaps, Plot, Side, on, rooms_on},
    theme::Generator,
};
use crate::content::plan::Wall;

/// Lays out the site `plot` is for, with its theme's generator.
pub fn lay(plot: &mut Plot) -> Option<()> {
    match plot.theme.layout.clone() {
        Generator::Open(n) => open::lay(plot, n),
        Generator::KillHouse(n) => kill_house::lay(plot, n.room_m, n.extra_doors),
        Generator::Office(n) => office::lay(plot, &n),
        Generator::Home(n) => home::lay(plot, n),
        Generator::Warehouse(n) => warehouse::lay(plot, &n),
        Generator::Compound(n) => compound::lay(plot, n),
        Generator::Market(n) => market::lay(plot, n),
        Generator::Yard(n) => yard::lay(plot, &n),
        Generator::Causeway(n) => causeway::lay(plot, &n),
    }
}

/// `area` split into rooms no longer than `most` and no shorter than
/// `least` (m), a wall of `wall` across each split and in it a doorway
/// between the rooms it separates (with chance `extra`, more than one).
pub fn divide(
    plot: &mut Plot,
    area: Bounds,
    (least, most): (f32, f32),
    extra: f32,
    wall: &Wall,
) -> Vec<Bounds> {
    let size = area.size();
    let upright = size.x >= size.y;
    let long = size.max_element();
    if !(least > 0.0 && least.is_finite())
        || long < least * 2.0
        || (long <= most && plot.dice.chance(0.3))
    {
        return vec![area];
    }
    // The wall across the longer way: from the area's low edge to its high.
    let side = if upright { Side::West } else { Side::South };
    let start = side.line(area);
    let line = start + plot.dice.between(least, long - least);
    if !(line > start && line < start + long) {
        return vec![area];
    }
    let (low, high) = side.span(area);
    let (from, to) = (side.at(low, line), side.at(high, line));
    let (min, max) = (area.min, area.max);
    let (a, b) = (Bounds { min, max: to }, Bounds { min: from, max });
    let mut rooms = divide(plot, a, (least, most), extra, wall);
    let others = divide(plot, b, (least, most), extra, wall);
    let gaps = doors_between(plot, (&rooms, &others), upright, line, extra);
    plot.wall(wall, from, to, gaps);
    rooms.extend(others);
    rooms
}

/// Doorways for the wall on `line` between the rooms either side of it.
fn doors_between(
    plot: &mut Plot,
    (a, b): (&[Bounds], &[Bounds]),
    upright: bool,
    line: f32,
    extra: f32,
) -> Vec<Gap> {
    let side_a = if upright { Side::East } else { Side::North };
    let side_b = if upright { Side::West } else { Side::South };
    let mut shared: Vec<(f32, f32)> = Vec::new();
    for ra in a.iter().filter(|r| (side_a.line(**r) - line).abs() < 0.01) {
        for rb in b.iter().filter(|r| (side_b.line(**r) - line).abs() < 0.01) {
            let (a0, a1) = side_a.span(*ra);
            let (b0, b1) = side_b.span(*rb);
            let (lo, hi) = (a0.max(b0), a1.min(b1));
            if hi - lo > 1.6 {
                shared.push((lo, hi));
            }
        }
    }
    for i in (1..shared.len()).rev() {
        shared.swap(i, (plot.dice.unit() * (i + 1) as f32) as usize % (i + 1));
    }
    let mut gaps: Vec<Gap> = Vec::new();
    for (k, &(lo, hi)) in shared.iter().enumerate() {
        if k > 0 && !plot.dice.chance(extra) {
            continue;
        }
        let (width, fill) = plot.door();
        let (low, high) = (lo + 0.5 + width * 0.5, hi - 0.5 - width * 0.5);
        let m = plot.dice.between(low, high.max(low));
        if gaps
            .iter()
            .all(|&(o, w, _)| (o - m).abs() > (w + width) * 0.5 + 0.5)
        {
            gaps.push((m, width, fill));
        }
    }
    gaps
}

/// A way through the wall on `side` of the building `outer`, into one of
/// `rooms`; its place in that wall's gaps, and where the way is outside.
fn door_into(
    plot: &mut Plot,
    (outer, rooms): (Bounds, &[Bounds]),
    side: Side,
    gaps: &mut Gaps,
) -> Option<Vec2> {
    let rooms = rooms_on(rooms, outer, side);
    let room = plot.dice.pick(&rooms).copied()?;
    let (width, fill) = plot.door();
    let m = plot.gap_on(room, side, width, on(gaps, side))?;
    on(gaps, side).push((m, width, fill));
    let out = side.at(m, side.line(outer)) + side.out() * 1.5;
    Some(out)
}

/// Like `door_into`, and also registers the exterior doorway point as one of
/// the site's outer breach entries.
fn site_door_into(
    plot: &mut Plot,
    (outer, rooms): (Bounds, &[Bounds]),
    side: Side,
    gaps: &mut Gaps,
) -> Option<Vec2> {
    let out = door_into(plot, (outer, rooms), side, gaps)?;
    plot.add_entry(out);
    Some(out)
}

/// A building of `size` by itself, somewhere free in `within`: its outer
/// wall with a door in its west side (and in its east, where one fits), its
/// rooms `span` (m) long each a room of `role`.
fn outbuilding(
    plot: &mut Plot,
    within: Bounds,
    size: Vec2,
    span: (f32, f32),
    role: &str,
) -> Option<()> {
    let at = plot.free_point(within, size.max_element() * 0.5 + 1.0, size, 1.5)?;
    let outer = Bounds::around(at, size);
    let wall = plot.outer_wall()?;
    let inner = plot.inner_wall()?;
    let rooms = divide(plot, outer, span, 0.3, &inner);
    let mut gaps = Gaps::default();
    door_into(plot, (outer, &rooms), Side::West, &mut gaps)?;
    door_into(plot, (outer, &rooms), Side::East, &mut gaps);
    walled(plot, (outer, &rooms), &wall, gaps);
    for room in rooms {
        plot.room(room, role);
    }
    Some(())
}

/// A bare opening in the wall on `side`, at `m` along it.
fn opening(gaps: &mut Gaps, side: Side, m: f32, width: f32) {
    on(gaps, side).push((m, width, Fill::Open));
}

/// `outer` walled in `wall` with windows drawn on every side where the
/// rooms meet it.
fn walled(plot: &mut Plot, (outer, rooms): (Bounds, &[Bounds]), wall: &Wall, mut gaps: Gaps) {
    for side in Side::ALL {
        plot.windows_on((outer, rooms), side, on(&mut gaps, side));
    }
    plot.shell(outer, wall, gaps);
}
