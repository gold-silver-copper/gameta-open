//! A walled compound: a stepped bastion perimeter with multiple breach
//! entries (main vehicle gate, side breach door, rear sally port, and a
//! wooden-patched weak wall section), sandbag bunkers, earth berms, huts
//! and mixed hard/soft cover.

use glam::Vec2;

use super::{Plot, opening, outbuilding};
use crate::{
    content::plan::{Build, Wall},
    map::{
        dice::Roll,
        layout::{Bounds, Spot},
        plot::{Gaps, Side, on},
        theme::Compound,
    },
};

pub fn lay(plot: &mut Plot, n: Compound) -> Option<()> {
    let Compound {
        huts,
        hut_m,
        gate_m,
        sandbag,
    } = n;
    let site = plot.bounds;
    let wall = plot.outer_wall()?;
    // Carve an exterior L-shaped bastion vestibule on the north-west or
    // south-west corner so the perimeter is non-rectangular and offers
    // flanking cover outside the gate.
    let notch_w = plot.dice.between(4.5, 6.5);
    let notch_h = plot.dice.between(5.0, (site.size().y * 0.34).max(5.5));
    let notch_north = plot.dice.chance(0.5);
    let (main_y0, main_y1, notch_box) = if notch_north {
        (
            site.min.y,
            site.max.y - notch_h,
            Bounds {
                min: Vec2::new(site.min.x, site.max.y - notch_h),
                max: Vec2::new(site.min.x + notch_w, site.max.y),
            },
        )
    } else {
        (
            site.min.y + notch_h,
            site.max.y,
            Bounds {
                min: site.min,
                max: Vec2::new(site.min.x + notch_w, site.min.y + notch_h),
            },
        )
    };
    let gate = (main_y0 + main_y1) * 0.5 + plot.dice.between(-2.0, 2.0);
    let mut gaps = Gaps::default();
    opening(&mut gaps, Side::West, gate, gate_m);
    plot.entry = Vec2::new(site.min.x - 1.5, gate);
    plot.add_entry(plot.entry);
    // Secondary breach entries: side door on north or south, plus rear sally port.
    let (sw, sfill) = plot.door();
    let side_wall = if notch_north {
        Side::South
    } else {
        Side::North
    };
    let side_x = site.centre().x + plot.dice.between(-3.0, 4.0);
    on(&mut gaps, side_wall).push((side_x, sw, sfill));
    plot.add_entry(side_wall.at(side_x, side_wall.line(site)) + side_wall.out() * 1.5);
    let (ew, efill) = plot.door();
    let east_y = site.centre().y + plot.dice.between(-4.0, 4.0);
    on(&mut gaps, Side::East).push((east_y, ew, efill));
    plot.add_entry(Vec2::new(site.max.x + 1.5, east_y));
    // Notch flank wall (facing west into the exterior vestibule) gets a
    // deliberate breachable wooden repair patch + side door!
    let patch_wall = Wall::of(Build::Thin("wood".to_owned()), 0.06);
    let notch_x = site.min.x + notch_w;
    let notch_door_y = (notch_box.min.y + notch_box.max.y) * 0.5;
    let (nw, nfill) = plot.door();
    plot.wall(
        &patch_wall,
        Vec2::new(notch_x, notch_box.min.y),
        Vec2::new(notch_x, notch_box.max.y),
        vec![(notch_door_y, nw, nfill)],
    );
    plot.add_entry(Vec2::new(notch_x - 1.5, notch_door_y));
    // Horizontal wall closing the notch between west wall and notch_x.
    let notch_y = if notch_north {
        notch_box.min.y
    } else {
        notch_box.max.y
    };
    plot.wall(
        &wall,
        Vec2::new(site.min.x, notch_y),
        Vec2::new(notch_x, notch_y),
        Vec::new(),
    );
    // Remaining 4 perimeter segments of the stepped L-compound.
    let t = wall.thick_m * 0.5;
    plot.wall(
        &wall,
        Vec2::new(site.min.x, main_y0),
        Vec2::new(site.min.x, main_y1),
        std::mem::take(on(&mut gaps, Side::West)),
    );
    plot.wall(
        &wall,
        Vec2::new(site.max.x, site.min.y),
        site.max,
        std::mem::take(on(&mut gaps, Side::East)),
    );
    let south_x0 = if notch_north { site.min.x } else { notch_x };
    let north_x0 = if notch_north { notch_x } else { site.min.x };
    plot.wall(
        &wall,
        Vec2::new(south_x0 - t, site.min.y),
        Vec2::new(site.max.x + t, site.min.y),
        std::mem::take(on(&mut gaps, Side::South)),
    );
    plot.wall(
        &wall,
        Vec2::new(north_x0 - t, site.max.y),
        Vec2::new(site.max.x + t, site.max.y),
        std::mem::take(on(&mut gaps, Side::North)),
    );
    // Sandbag cover & barrier outside the notch vestibule.
    plot.piece(&sandbag, notch_box.centre(), Vec2::new(2.0, 0.6));
    let _ = plot.prop_in("barrier", notch_box.grown(-0.5), 0.5, 1);
    let yard = Bounds {
        min: Vec2::new(site.min.x + 0.6, site.min.y + 0.6),
        max: site.max - Vec2::splat(0.6),
    };
    plot.keep.push(notch_box.grown(0.5));
    plot.keep.push(Bounds::around(
        Vec2::new(site.min.x + 3.0, gate),
        Vec2::new(6.0, gate_m + 1.5),
    ));
    sandbag_posts(plot, yard, gate, &sandbag);
    // Low interior earth firing berm for crouched defenders.
    let _ = plot.mound(
        Vec2::new(yard.centre().x, gate + if notch_north { -3.5 } else { 3.5 }),
        Vec2::new(1.1, 4.2),
        0.85,
    );
    for _ in 0..plot.dice.count(huts) {
        hut(plot, yard, hut_m);
    }
    let _ = plot.cluster_storage(yard.grown(-1.0));
    let _ = plot.prop_in("barrel", yard.grown(-1.2), 0.7, 0);
    let count = plot.dice.count(plot.theme.cover_count);
    plot.scatter(yard.grown(-1.0), count);
    let pad = 1.6;
    let corners = [
        (
            Vec2::new(yard.min.x + notch_w + pad, yard.min.y + pad),
            Vec2::new(yard.max.x - pad, yard.min.y + pad),
        ),
        (
            Vec2::new(yard.max.x - pad, yard.max.y - pad),
            Vec2::new(yard.min.x + notch_w + pad, yard.max.y - pad),
        ),
    ];
    plot.beats.extend(corners);
    Some(())
}

/// Sandbag walls: an L in each far corner, a short wall inside the gate.
fn sandbag_posts(plot: &mut Plot, yard: Bounds, gate: f32, sandbag: &Build) {
    let (long, t) = (2.4, 0.6);
    let looks = Vec2::new(yard.min.x, gate);
    for (corner, sx, sy) in [
        (Vec2::new(yard.max.x, yard.min.y), -1.0, 1.0),
        (Vec2::new(yard.max.x, yard.max.y), -1.0, -1.0),
    ] {
        let at = corner + Vec2::new(sx * (long * 0.5 + 1.2), sy * 1.2);
        plot.piece(sandbag, at, Vec2::new(long, t));
        let side = corner + Vec2::new(sx * 1.2, sy * (long * 0.5 + 1.2));
        plot.piece(sandbag, side, Vec2::new(t, long));
        let spot = corner + Vec2::new(sx * 2.0, sy * 2.0);
        plot.spots.push(Spot { at: spot, looks });
    }
    let inside = Vec2::new(yard.min.x + 4.5, gate + 1.5);
    plot.piece(sandbag, inside, Vec2::new(t, long));
    plot.spots.push(Spot {
        at: inside + Vec2::new(1.1, 0.0),
        looks,
    });
}

/// A hut in the yard: its walls, a door or two, a room or more, floors.
fn hut(plot: &mut Plot, yard: Bounds, (least, most): ((f32, f32), (f32, f32))) -> Option<()> {
    let size = Vec2::new(
        plot.dice.between(least.0, most.0),
        plot.dice.between(least.1, most.1),
    );
    outbuilding(plot, yard, size, (2.8, 6.0), "hut")
}
