//! A kill house: an L-shaped block of small plywood and block rooms with a
//! recessed breach courtyard, multiple outer entries, interior flanking
//! loops, and mixed hard-cover columns beside shootable plywood partitions.

use glam::Vec2;

use super::{Plot, divide, site_door_into};
use crate::map::{
    dice::Roll,
    layout::{Bounds, Spot},
    plot::{Gap, Gaps, Side, on},
};

pub fn lay(plot: &mut Plot, room_m: (f32, f32), extra: f32) -> Option<()> {
    let outer = plot.bounds.grown(-0.6);
    let shell = plot.outer_wall()?;
    let inner = plot.inner_wall()?;
    let loop_extra = extra.max(0.45);
    // Carve an L-shaped breach courtyard on the west-north or west-south
    // corner so the silhouette is non-rectangular and offers two angled walls.
    let notch_w = plot.dice.between(5.0, (outer.size().x * 0.34).max(5.5));
    let notch_h = plot.dice.between(4.5, (outer.size().y * 0.42).max(5.0));
    let notch_north = plot.dice.chance(0.5);
    let (wing_a, wing_b, courtyard) = if notch_north {
        let split_y = outer.max.y - notch_h;
        let split_x = outer.min.x + notch_w;
        (
            // Full-width southern bar.
            Bounds {
                min: outer.min,
                max: Vec2::new(outer.max.x, split_y),
            },
            // Eastern northern wing.
            Bounds {
                min: Vec2::new(split_x, split_y),
                max: outer.max,
            },
            // Recessed north-west breach courtyard.
            Bounds {
                min: Vec2::new(outer.min.x, split_y),
                max: Vec2::new(split_x, outer.max.y),
            },
        )
    } else {
        let split_y = outer.min.y + notch_h;
        let split_x = outer.min.x + notch_w;
        (
            // Full-width northern bar.
            Bounds {
                min: Vec2::new(outer.min.x, split_y),
                max: outer.max,
            },
            // Eastern southern wing.
            Bounds {
                min: Vec2::new(split_x, outer.min.y),
                max: Vec2::new(outer.max.x, split_y),
            },
            // Recessed south-west breach courtyard.
            Bounds {
                min: outer.min,
                max: Vec2::new(split_x, split_y),
            },
        )
    };
    let rooms_a = divide(plot, wing_a, room_m, loop_extra, &inner);
    let rooms_b = divide(plot, wing_b, room_m, loop_extra, &inner);
    // Shared seam between wing_a and wing_b: internal wall with 2 connecting doors.
    let seam_y = if notch_north {
        wing_a.max.y
    } else {
        wing_a.min.y
    };
    let seam_x0 = wing_b.min.x;
    let seam_x1 = wing_b.max.x;
    let mut seam_gaps: Vec<Gap> = Vec::new();
    for t in [0.28, 0.72] {
        let (w, fill) = plot.door();
        let m = seam_x0 + (seam_x1 - seam_x0) * t;
        seam_gaps.push((m, w, fill));
    }
    plot.wall(
        &inner,
        Vec2::new(seam_x0, seam_y),
        Vec2::new(seam_x1, seam_y),
        seam_gaps,
    );
    // Outer shell of wing_a (excluding the shared seam portion with wing_b).
    let mut gaps_a = Gaps::default();
    plot.entry = site_door_into(plot, (wing_a, &rooms_a), Side::West, &mut gaps_a)?;
    let side_a = if notch_north {
        Side::South
    } else {
        Side::North
    };
    let _ = site_door_into(plot, (wing_a, &rooms_a), side_a, &mut gaps_a);
    let _ = site_door_into(plot, (wing_a, &rooms_a), Side::East, &mut gaps_a);
    // Outer courtyard wall of wing_a (from outer.min.x to seam_x0 along seam_y).
    let (cw, cfill) = plot.door();
    let court_door_x = (outer.min.x + seam_x0) * 0.5;
    let court_side = if notch_north {
        Side::North
    } else {
        Side::South
    };
    plot.facade(
        &shell,
        Vec2::new(outer.min.x, seam_y),
        Vec2::new(seam_x0, seam_y),
        vec![(court_door_x, cw, cfill)],
    );
    plot.add_entry(Vec2::new(court_door_x, seam_y) + court_side.out() * 1.5);
    // Remaining 3 outer walls of wing_a.
    plot.facade(
        &shell,
        wing_a.min,
        Vec2::new(wing_a.min.x, wing_a.max.y),
        std::mem::take(on(&mut gaps_a, Side::West)),
    );
    plot.facade(
        &shell,
        Vec2::new(wing_a.max.x, wing_a.min.y),
        wing_a.max,
        std::mem::take(on(&mut gaps_a, Side::East)),
    );
    let far_y_a = side_a.line(wing_a);
    plot.facade(
        &shell,
        Vec2::new(wing_a.min.x, far_y_a),
        Vec2::new(wing_a.max.x, far_y_a),
        std::mem::take(on(&mut gaps_a, side_a)),
    );
    // Outer 3 walls of wing_b (West facing courtyard, East, and outer North/South).
    let mut gaps_b = Gaps::default();
    let _ = site_door_into(plot, (wing_b, &rooms_b), Side::West, &mut gaps_b);
    let side_b = if notch_north {
        Side::North
    } else {
        Side::South
    };
    let _ = site_door_into(plot, (wing_b, &rooms_b), side_b, &mut gaps_b);
    plot.facade(
        &shell,
        wing_b.min,
        Vec2::new(wing_b.min.x, wing_b.max.y),
        std::mem::take(on(&mut gaps_b, Side::West)),
    );
    plot.facade(
        &shell,
        Vec2::new(wing_b.max.x, wing_b.min.y),
        wing_b.max,
        std::mem::take(on(&mut gaps_b, Side::East)),
    );
    let far_y_b = side_b.line(wing_b);
    plot.facade(
        &shell,
        Vec2::new(wing_b.min.x, far_y_b),
        Vec2::new(wing_b.max.x, far_y_b),
        std::mem::take(on(&mut gaps_b, side_b)),
    );
    // Courtyard cover (hard Jersey barrier + crate) for breach staging.
    let _ = plot.prop_in("barrier", courtyard.grown(-0.6), 0.7, 1);
    let _ = plot.prop_in("crate", courtyard.grown(-0.6), 0.6, 0);
    plot.spots.push(Spot {
        at: courtyard.centre(),
        looks: plot.entry,
    });
    // Floor rooms, place occasional hard-cover concrete pillars & barricades
    // inside larger rooms so plywood rooms contrast with solid cover.
    let all_rooms = rooms_a.into_iter().chain(rooms_b);
    for room in all_rooms {
        plot.floor(room);
        if room.size().x > 4.2 && room.size().y > 4.0 {
            let _ = plot.pillar(room.centre(), "concrete");
        } else if plot.dice.chance(0.35) {
            let _ = plot.prop_in("crate", room.grown(-0.5), 0.7, 0);
        }
        plot.room_spots(room);
    }
    Some(())
}
