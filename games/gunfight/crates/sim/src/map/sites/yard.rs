//! A goods yard: roads of wagons and containers running east, each road's
//! gaps where its neighbours' are not, so a lane is long to look down and
//! short to cross; a cabin at the far end, loading gear between the roads.

use glam::Vec2;

use super::{Plot, outbuilding};
use crate::map::{
    dice::Roll,
    layout::{Bounds, Spot},
    theme::Yard,
};

/// The open apron at either end of the roads (m).
const APRON_M: f32 = 4.0;

pub fn lay(plot: &mut Plot, n: &Yard) -> Option<()> {
    let b = plot.bounds;
    plot.entry = Vec2::new(b.min.x - 1.5, b.centre().y);
    plot.add_entry(plot.entry);
    for t in [0.15, 0.85] {
        let y = b.min.y + b.size().y * t;
        plot.add_entry(Vec2::new(b.min.x - 1.5, y));
        plot.add_entry(Vec2::new(b.max.x + 1.5, y));
    }
    // The cabin before the roads: a road stops short of it.
    let east = Bounds {
        min: Vec2::new(b.centre().x, b.min.y),
        max: b.max,
    };
    outbuilding(plot, east, Vec2::from(n.cabin_m), (2.8, 6.0), "office")?;
    let roads = ((b.size().y - 2.0) / n.road_m).floor().max(2.0);
    let margin = (b.size().y - (roads - 1.0) * n.road_m) * 0.5;
    let looks = |y: f32| Vec2::new(b.min.x - 10.0, y);
    for i in 0..roads as usize {
        let y = b.min.y + margin + n.road_m * i as f32;
        // The road itself, under what stands on it.
        let bed = Bounds {
            min: Vec2::new(b.min.x, y - 1.5),
            max: Vec2::new(b.max.x, y + 1.5),
        };
        plot.out.zones.push((bed, "asphalt".to_owned()));
        road(plot, n, (y, i % 2 == 1));
        let lane = y + n.road_m * 0.5;
        if lane < b.max.y - 1.0 {
            let (from, to) = (Vec2::new(b.min.x + APRON_M, lane), Vec2::new(b.max.x - APRON_M, lane));
            plot.beats.push((from, to));
            plot.spots.push(Spot { at: to, looks: looks(lane) });
        }
    }
    for _ in 0..2 {
        let _ = plot.prop_in("barrel", b.grown(-1.5), 0.7, 0);
    }
    let count = plot.dice.count(plot.theme.cover_count);
    plot.scatter(b, count);
    Some(())
}

/// One road of stock at `y`; every other road begins half a wagon on.
fn road(plot: &mut Plot, n: &Yard, (y, odd): (f32, bool)) {
    let b = plot.bounds;
    let mut x = b.min.x + APRON_M + if odd { 3.5 } else { 0.0 } + plot.dice.between(0.0, 1.5);
    while let Some(kind) = plot.dice.by_weight(n.stock.iter().map(|(p, w)| (p, *w))) {
        let turn = if plot.dice.chance(0.5) { 0 } else { 2 };
        let Some(size) = plot.footprint(kind, turn) else {
            return;
        };
        if x + size.x > b.max.x - APRON_M {
            return;
        }
        let at = Vec2::new(x + size.x * 0.5, y);
        // Now and then a place stands empty.
        if !plot.dice.chance(0.15) {
            let _ = plot.place_if_clear(kind, at, turn, 0.6);
        }
        let gap = plot.dice.between(n.gap_m.0, n.gap_m.1);
        // In the gap behind it, looking back down the lane.
        plot.spots.push(Spot {
            at: Vec2::new(x + size.x + gap * 0.5, y),
            looks: Vec2::new(b.min.x - 10.0, y + n.road_m * 0.5),
        });
        x += size.x + gap;
    }
}
