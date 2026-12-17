//! A market street: a road down the middle with stalls and parked cars,
//! a row of shops either side (glass fronts on the street, a back door
//! onto an alley), a fence along the alleys; the street is open and the
//! shops are ways round it.

use glam::Vec2;

use super::{Plot, opening};
use crate::map::{
    dice::Roll,
    layout::{Bounds, Spot},
    plot::{Fill, Gap, Gaps, Side},
    theme::Market,
};

pub fn lay(plot: &mut Plot, n: Market) -> Option<()> {
    let Market {
        street_m,
        shop_m,
        stalls,
        alley_m,
        fence,
    } = n;
    let site = plot.bounds;
    // The ends of the street open east and west; the alleys' fences.
    let fence = crate::content::plan::Wall::of(fence, 0.05);
    let middle = site.centre().y;
    let mut gaps = Gaps::default();
    for side in [Side::West, Side::East] {
        let width = street_m + 2.0 * shop_m.1.1 + 2.0 * alley_m;
        opening(&mut gaps, side, middle, width);
    }
    let walled = site.grown(-0.1);
    plot.shell(walled, &fence, gaps);
    plot.entry = Vec2::new(site.min.x - 1.5, middle);
    plot.add_entry(plot.entry);
    plot.add_entry(Vec2::new(site.min.x - 1.5, site.min.y + alley_m * 0.7));
    plot.add_entry(Vec2::new(site.min.x - 1.5, site.max.y - alley_m * 0.7));
    plot.add_entry(Vec2::new(site.max.x + 1.5, middle));
    let road = Bounds {
        min: Vec2::new(site.min.x, middle - street_m * 0.5),
        max: Vec2::new(site.max.x, middle + street_m * 0.5),
    };
    plot.out.zones.push((road, "asphalt".to_owned()));
    let north = row(plot, road.max.y, 1.0, (shop_m, alley_m))?;
    let south = row(plot, road.min.y, -1.0, (shop_m, alley_m))?;
    plot.beats.push((
        Vec2::new(site.min.x + 2.0, north),
        Vec2::new(site.max.x - 2.0, north),
    ));
    plot.beats.push((
        Vec2::new(site.min.x + 2.0, south),
        Vec2::new(site.max.x - 2.0, south),
    ));
    stalls_down(plot, road, stalls);
    Some(())
}

/// A shop's least and most frontage, and its least and most depth (m).
type ShopM = ((f32, f32), (f32, f32));

/// A row of shops along the street edge at `y`, growing `dir` (+1 north,
/// -1 south). Returns the alley's line (the middle of its walk).
fn row(plot: &mut Plot, y: f32, dir: f32, numbers: (ShopM, f32)) -> Option<f32> {
    let (shop_m, alley_m) = numbers;
    let site = plot.bounds;
    let depth = plot.dice.between(shop_m.1.0, shop_m.1.1);
    let back = y + dir * depth;
    let wall = plot.outer_wall()?;
    let inner = plot.inner_wall()?;
    let end = site.max.x - 0.5;
    let mut x = site.min.x + 0.5;
    let mut shops = Vec::new();
    let mut pass_idx = 0usize;
    while x < end && x < site.max.x - shop_m.0.0 {
        let w = plot.dice.between(shop_m.0.0, shop_m.0.1).min(end - x);
        if !(w > 0.0 && x + w > x) {
            break;
        }
        let shop = Bounds {
            min: Vec2::new(x, y.min(back)),
            max: Vec2::new(x + w, y.max(back)),
        };
        shops.push(shop);
        x += w;
        pass_idx += 1;
        // Leave a cross-alley cut-through every 2-3 shops so flanks weave
        // cleanly between the main street and the back alleys.
        if pass_idx.is_multiple_of(2) && x + 2.0 + shop_m.0.0 < end {
            x += 1.8;
        }
    }
    // Build each contiguous block of shops separately so cut-throughs stay open.
    let mut start = 0usize;
    while start < shops.len() {
        let mut stop = start + 1;
        while let (Some(prev), Some(curr)) = (shops.get(stop - 1), shops.get(stop))
            && (curr.min.x - prev.max.x).abs() < 0.05
        {
            stop += 1;
        }
        let Some(group) = shops.get(start..stop) else {
            break;
        };
        for pair in group.windows(2) {
            if let [a, _] = pair {
                plot.wall(
                    &inner,
                    Vec2::new(a.max.x, y),
                    Vec2::new(a.max.x, back),
                    Vec::new(),
                );
            }
        }
        let row_box = Bounds {
            min: Vec2::new(group.first()?.min.x, y.min(back)),
            max: Vec2::new(group.last()?.max.x, y.max(back)),
        };
        let mut front: Vec<Gap> = Vec::new();
        let mut rear: Vec<Gap> = Vec::new();
        for shop in group {
            let (w, fill) = plot.door();
            let m = shop.centre().x + plot.dice.between(-0.6, 0.6);
            front.push((m, w, fill));
            // Most shops have a back door onto the alley for flanking loops.
            if plot.dice.chance(0.65) {
                let (w2, fill2) = plot.door();
                rear.push((shop.centre().x + plot.dice.between(-0.5, 0.5), w2, fill2));
            }
            let style = plot.dice.by_weight(plot.theme.windows.iter().copied());
            if let Some(style) = style {
                let pane = plot.theme.window_m;
                if let Some(g) = plot.gap_on(*shop, Side::South, pane, &front) {
                    front.push((g, pane, Fill::Window(style)));
                }
            }
        }
        plot.wall(
            &wall,
            Vec2::new(row_box.min.x, y),
            Vec2::new(row_box.max.x, y),
            front,
        );
        plot.wall(
            &wall,
            Vec2::new(row_box.min.x, back),
            Vec2::new(row_box.max.x, back),
            rear,
        );
        plot.wall(
            &wall,
            Vec2::new(row_box.min.x, row_box.min.y),
            Vec2::new(row_box.min.x, row_box.max.y),
            Vec::new(),
        );
        plot.wall(
            &wall,
            Vec2::new(row_box.max.x, row_box.min.y),
            Vec2::new(row_box.max.x, row_box.max.y),
            Vec::new(),
        );
        start = stop;
    }
    for shop in shops {
        plot.room(shop, "shop");
    }
    Some(back + dir * alley_m * 0.5)
}

/// Stalls and parked cars down the road, leaving a lane either side.
fn stalls_down(plot: &mut Plot, road: Bounds, stalls: (u8, u8)) {
    for _ in 0..plot.dice.count(stalls) {
        let area = Bounds::around(road.centre(), Vec2::new(road.size().x - 4.0, 2.5));
        if plot.prop_in("stall", area, 0.7, 0)
            && let Some(p) = plot.out.props.last().map(|p| p.at)
        {
            // A stallholder looks at the shops, not down the street.
            let across = if plot.dice.chance(0.5) { 6.0 } else { -6.0 };
            plot.spots.push(Spot {
                at: p + Vec2::new(1.8, 0.0),
                looks: p + Vec2::Y * across,
            });
        }
    }
    for _ in 0..plot.dice.count((1, 3)) {
        let side = if plot.dice.chance(0.5) { 1.0 } else { -1.0 };
        let lane = Bounds::around(
            road.centre() + Vec2::Y * side * (road.size().y * 0.5 - 1.3),
            Vec2::new(road.size().x - 6.0, 2.4),
        );
        let _ = plot.prop_in("car", lane, 0.6, 0);
    }
    let count = plot.dice.count(plot.theme.cover_count);
    plot.scatter(road.grown(-0.5), count);
}
