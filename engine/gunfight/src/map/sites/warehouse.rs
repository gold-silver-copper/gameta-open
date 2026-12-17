//! A warehouse: one big hall, aisles of racks running across it with a
//! cross-aisle, a receiving strip at the east with containers, forklifts
//! and loading bays open to a yard with lorries, the site office in a
//! corner at floor level.

use glam::Vec2;

use super::{Plot, opening};
use crate::{
    content::plan::Wall,
    map::{
        dice::Roll,
        layout::{Bounds, Spot},
        plot::{Gaps, Side, on},
        theme::Warehouse,
    },
};

/// Racks stand this deep and this long (m); the yard east of the bays and
/// the receiving strip inside them.
const RACK_DEPTH_M: f32 = 0.9;
const RACK_LEN_M: f32 = 2.4;
const YARD_M: f32 = 7.0;
const RECEIVING_M: f32 = 7.5;

pub fn lay(plot: &mut Plot, n: &Warehouse) -> Option<()> {
    let site = plot.bounds;
    let outer = Bounds {
        min: site.min + Vec2::splat(0.4),
        max: site.max - Vec2::new(YARD_M, 0.4),
    };
    let wall = plot.outer_wall()?;
    plot.floor(outer);
    let mut gaps = Gaps::default();
    // Multiple distinct entries: west main door, north side door, south
    // service door (plus east loading bays added in `receiving`).
    let (w, fill) = plot.door();
    let west = outer.centre().y + plot.dice.between(-4.0, 2.5);
    on(&mut gaps, Side::West).push((west, w, fill));
    plot.entry = Vec2::new(outer.min.x - 1.5, west);
    plot.add_entry(plot.entry);
    let (w2, fill2) = plot.door();
    let north = outer.centre().x + plot.dice.between(-3.0, 5.0);
    on(&mut gaps, Side::North).push((north, w2, fill2));
    plot.add_entry(Vec2::new(north, outer.max.y + 1.5));
    let (w3, fill3) = plot.door();
    let south = outer.centre().x + plot.dice.between(-4.0, 4.0);
    on(&mut gaps, Side::South).push((south, w3, fill3));
    plot.add_entry(Vec2::new(south, outer.min.y - 1.5));
    let office = site_office(plot, outer, n)?;
    let hall = Bounds {
        min: outer.min,
        max: Vec2::new(outer.max.x - RECEIVING_M, outer.max.y),
    };
    aisles(plot, hall, n, office);
    receiving(plot, outer, n, &mut gaps);
    plot.shell(outer, &wall, gaps);
    // Coherent pallet+crate storage clusters in the receiving bay plus a low
    // earth/gravel loading berm in the eastern yard.
    let recv_area = Bounds {
        min: Vec2::new(hall.max.x, outer.min.y),
        max: outer.max,
    }
    .grown(-0.5);
    for _ in 0..2 {
        let _ = plot.cluster_storage(recv_area);
    }
    let count = plot.dice.count(plot.theme.cover_count);
    plot.scatter(recv_area, count);
    let yard_berm = Vec2::new(outer.max.x + YARD_M * 0.5, outer.min.y + 2.4);
    let _ = plot.mound(yard_berm, Vec2::new(3.4, 1.1), 0.8);
    let _ = plot.prop_in("barrel", recv_area, 0.7, 0);
    Some(())
}

/// The site office in the hall's north-west corner: walls of drywall and
/// a glass front, a door, its desks. Returns its footprint.
fn site_office(plot: &mut Plot, outer: Bounds, n: &Warehouse) -> Option<Bounds> {
    let (w, d) = (n.office_m.0, n.office_m.1);
    let at = Vec2::new(outer.min.x, outer.max.y);
    let office = Bounds {
        min: Vec2::new(at.x, at.y - d),
        max: Vec2::new(at.x + w, at.y),
    };
    let inner = plot.inner_wall()?;
    let glass = Wall::of(n.glass.clone(), 0.012);
    let south = Vec2::new(office.min.x, office.min.y);
    let (width, fill) = plot.door();
    let m = plot.dice.between(office.min.x + 1.2, office.max.x - 1.2);
    plot.wall(
        &glass,
        south,
        Vec2::new(office.max.x, office.min.y),
        vec![(m, width, fill)],
    );
    plot.wall(
        &inner,
        Vec2::new(office.max.x, office.min.y),
        office.max,
        Vec::new(),
    );
    plot.room(office, "office");
    Some(office)
}

/// Rows of racks up the hall, each with a cross-aisle through it.
fn aisles(plot: &mut Plot, hall: Bounds, n: &Warehouse, office: Bounds) {
    let (y0, y1) = (hall.min.y + 1.2, hall.max.y - 1.2);
    let cross = plot.dice.between(y0 + 3.5, y1 - 3.5);
    let looks = Vec2::new(hall.min.x - 10.0, hall.centre().y);
    let mut x = hall.min.x + 2.2;
    let count = plot.dice.count(n.racks);
    for _ in 0..count {
        if x + RACK_DEPTH_M > hall.max.x - 1.2 {
            break;
        }
        rack_row(plot, x, (y0, y1), cross, office);
        let aisle = x + RACK_DEPTH_M * 0.5 + n.aisle_m * 0.5;
        // Hard concrete structural column at the cross-aisle edge contrasting
        // with soft wooden pallet/crate cover.
        let _ = plot.pillar(Vec2::new(x, cross + 1.4), "concrete");
        for y in [y0 + 0.6, y1 - 0.6, cross] {
            let at = Vec2::new(aisle, y);
            plot.spots.push(Spot { at, looks });
        }
        plot.beats
            .push((Vec2::new(aisle, y0 + 0.6), Vec2::new(aisle, y1 - 0.6)));
        x += RACK_DEPTH_M + n.aisle_m;
    }
}

/// One row of racks at `x`, broken at the cross-aisle and now and then
/// where a rack is gone.
fn rack_row(plot: &mut Plot, x: f32, (y0, y1): (f32, f32), cross: f32, office: Bounds) {
    let mut y = y0 + RACK_LEN_M * 0.5;
    while y + RACK_LEN_M * 0.5 <= y1 {
        let clear = (y - cross).abs() < RACK_LEN_M * 0.5 + 1.0;
        let b = Bounds::around(Vec2::new(x, y), Vec2::new(RACK_DEPTH_M, RACK_LEN_M));
        if !clear && !b.overlaps(office.grown(0.8)) && !plot.dice.chance(0.12) {
            let _ = plot.prop("rack", Vec2::new(x, y), 1);
        }
        y += RACK_LEN_M;
    }
}

/// The receiving strip at the east: containers against the north and
/// south walls, forklifts, the bays and the lorries in the yard.
fn receiving(plot: &mut Plot, outer: Bounds, n: &Warehouse, gaps: &mut Gaps) {
    let strip = Bounds {
        min: Vec2::new(outer.max.x - RECEIVING_M, outer.min.y),
        max: outer.max,
    };
    for _ in 0..plot.dice.count(n.containers) {
        plot.prop_in("container", strip.grown(-1.0), 0.8, 1);
    }
    for _ in 0..plot.dice.count(n.forklifts) {
        let turn = plot.dice.count((0, 3));
        plot.prop_in("forklift", strip.grown(-0.8), 0.6, turn);
    }
    let bays = plot.dice.count(n.bays).max(1);
    let high = outer.size().y;
    for i in 0..bays {
        let t = (i as f32 + 0.5) / bays as f32;
        let m = outer.min.y + high * (t * 0.8 + 0.1);
        opening(gaps, Side::East, m, n.bay_m);
        plot.add_entry(Vec2::new(outer.max.x + 1.5, m));
        let yard_at = Vec2::new(outer.max.x + YARD_M * 0.5, m);
        if plot.dice.chance(0.75) {
            let _ = plot.prop("lorry", yard_at, 0);
        }
        let inside = Vec2::new(outer.max.x - RECEIVING_M * 0.5, m);
        plot.spots.push(Spot {
            at: inside,
            looks: Vec2::new(outer.max.x + 5.0, m),
        });
    }
    let looks = Vec2::new(outer.min.x, outer.centre().y);
    plot.spots.push(Spot {
        at: strip.grown(-1.0).centre(),
        looks,
    });
    plot.beats.push((
        Vec2::new(strip.min.x + 1.0, outer.min.y + 1.0),
        Vec2::new(strip.min.x + 1.0, outer.max.y - 1.0),
    ));
}
