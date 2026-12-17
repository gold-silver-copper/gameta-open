//! An office floor: an L-shaped building with a recessed exterior entrance
//! plaza, lobby, central corridor, interconnecting north rooms behind drywall
//! or glass, and an open-plan cubicle floor with concrete structural columns.

use glam::Vec2;

use super::{Plot, site_door_into};
use crate::{
    content::plan::{Build, DoorStyle, Wall},
    map::{
        dice::Roll,
        layout::{Bounds, Spot},
        plot::{Fill, Gap, Gaps, Side, door_width, on},
        theme::Office,
    },
};

/// How wide the cubicles' aisles are (m), and every so many cubicles a
/// way through a row.
const AISLE_M: f32 = 1.4;
const THROUGH_EVERY: usize = 3;

pub fn lay(plot: &mut Plot, n: &Office) -> Option<()> {
    let glass = Wall::of(n.glass.clone(), 0.012);
    let outer = plot.bounds.grown(-0.5);
    let shell = plot.outer_wall()?;
    let inner = plot.inner_wall()?;
    let lobby_w = plot.dice.between(n.lobby_m.0, n.lobby_m.1);
    let x1 = outer.min.x + lobby_w;
    let cy = outer.centre().y + plot.dice.between(-1.8, 1.8);
    let half = n.corridor_m * 0.5;
    let (cs, cn) = (cy - half, cy + half);
    // Carve an exterior entrance plaza on the south-west or north-west corner
    // so the building silhouette is L-shaped with covered outdoor staging.
    let plaza_south = plot.dice.chance(0.5);
    let (lobby, plaza) = if plaza_south {
        (
            Bounds {
                min: Vec2::new(outer.min.x, cs),
                max: Vec2::new(x1, outer.max.y),
            },
            Bounds {
                min: outer.min,
                max: Vec2::new(x1, cs),
            },
        )
    } else {
        (
            Bounds {
                min: outer.min,
                max: Vec2::new(x1, cn),
            },
            Bounds {
                min: Vec2::new(outer.min.x, cn),
                max: Vec2::new(x1, outer.max.y),
            },
        )
    };
    let corridor = Bounds {
        min: Vec2::new(x1, cs),
        max: Vec2::new(outer.max.x, cn),
    };
    let north = Bounds {
        min: Vec2::new(x1, cn),
        max: outer.max,
    };
    let south = Bounds {
        min: Vec2::new(x1, outer.min.y),
        max: Vec2::new(outer.max.x, cs),
    };
    // Wall along x1 separating lobby/plaza from corridor, north rooms, and open floor.
    if plaza_south {
        // Upper part (cs..outer.max.y) is interior wall between lobby and corridor/north.
        let main_gap = door_gap(plot, cy, Some(DoorStyle::Double));
        plot.wall(
            &inner,
            Vec2::new(x1, cs),
            Vec2::new(x1, outer.max.y),
            vec![main_gap],
        );
        // Lower part (outer.min.y..cs) is exterior shell wall facing the plaza, with a side breach door!
        let to_floor = plot.dice.between(outer.min.y + 1.5, cs - 1.5);
        let floor_gap = door_gap(plot, to_floor, None);
        plot.wall(
            &shell,
            Vec2::new(x1, outer.min.y),
            Vec2::new(x1, cs),
            vec![floor_gap],
        );
        plot.add_entry(Vec2::new(x1 - 1.5, to_floor));
        // Southern exterior wall of the lobby facing the plaza (glass/shell with door).
        let lobby_side_x = plot.dice.between(outer.min.x + 1.5, x1 - 1.5);
        let side_gap = door_gap(plot, lobby_side_x, None);
        plot.wall(
            &shell,
            Vec2::new(outer.min.x, cs),
            Vec2::new(x1, cs),
            vec![side_gap],
        );
        plot.add_entry(Vec2::new(lobby_side_x, cs - 1.5));
    } else {
        // Lower part (outer.min.y..cn) is interior wall between lobby and south/corridor.
        let to_floor = plot.dice.between(outer.min.y + 1.5, cs - 1.5);
        let g1 = door_gap(plot, cy, Some(DoorStyle::Double));
        let g2 = door_gap(plot, to_floor, None);
        plot.wall(
            &inner,
            Vec2::new(x1, outer.min.y),
            Vec2::new(x1, cn),
            vec![g1, g2],
        );
        // Upper part (cn..outer.max.y) is exterior shell wall facing the plaza, with a side door.
        let to_north = plot.dice.between(cn + 1.5, outer.max.y - 1.5);
        let north_gap = door_gap(plot, to_north, None);
        plot.wall(
            &shell,
            Vec2::new(x1, cn),
            Vec2::new(x1, outer.max.y),
            vec![north_gap],
        );
        plot.add_entry(Vec2::new(x1 - 1.5, to_north));
        // Northern exterior wall of the lobby facing the plaza.
        let lobby_side_x = plot.dice.between(outer.min.x + 1.5, x1 - 1.5);
        let side_gap = door_gap(plot, lobby_side_x, None);
        plot.wall(
            &shell,
            Vec2::new(outer.min.x, cn),
            Vec2::new(x1, cn),
            vec![side_gap],
        );
        plot.add_entry(Vec2::new(lobby_side_x, cn + 1.5));
    }
    let rooms = north_rooms(plot, (north, cn), (n, &glass), &inner)?;
    open_floor(plot, (south, cs), (n, &glass))?;
    // Outer L-shell perimeter walls (West lobby, East full, North, South).
    let mut all = rooms.clone();
    all.extend([lobby, south, corridor]);
    let mut gaps = Gaps::default();
    plot.entry = site_door_into(plot, (lobby, &[lobby]), Side::West, &mut gaps)?;
    let _ = site_door_into(plot, (outer, &all), Side::East, &mut gaps);
    let side_door_wall = if plaza_south {
        Side::North
    } else {
        Side::South
    };
    let _ = site_door_into(plot, (outer, &all), side_door_wall, &mut gaps);
    // Windows on the outer walls of the L-shell.
    plot.windows_on((lobby, &[lobby]), Side::West, on(&mut gaps, Side::West));
    plot.windows_on((outer, &all), Side::East, on(&mut gaps, Side::East));
    let north_bound = if plaza_south {
        outer
    } else {
        Bounds {
            min: Vec2::new(x1, outer.min.y),
            max: outer.max,
        }
    };
    let south_bound = if plaza_south {
        Bounds {
            min: Vec2::new(x1, outer.min.y),
            max: outer.max,
        }
    } else {
        outer
    };
    plot.windows_on((north_bound, &all), Side::North, on(&mut gaps, Side::North));
    plot.windows_on((south_bound, &all), Side::South, on(&mut gaps, Side::South));
    let t = shell.thick_m * 0.5;
    plot.wall(
        &shell,
        lobby.min,
        Vec2::new(lobby.min.x, lobby.max.y),
        std::mem::take(on(&mut gaps, Side::West)),
    );
    plot.wall(
        &shell,
        Vec2::new(outer.max.x, outer.min.y),
        outer.max,
        std::mem::take(on(&mut gaps, Side::East)),
    );
    plot.wall(
        &shell,
        Vec2::new(south_bound.min.x - t, outer.min.y),
        Vec2::new(outer.max.x + t, outer.min.y),
        std::mem::take(on(&mut gaps, Side::South)),
    );
    plot.wall(
        &shell,
        Vec2::new(north_bound.min.x - t, outer.max.y),
        Vec2::new(outer.max.x + t, outer.max.y),
        std::mem::take(on(&mut gaps, Side::North)),
    );
    // Furnish the exterior entrance plaza with hard cover (concrete barrier, car/plant).
    plot.out.zones.push((plaza, "concrete".to_owned()));
    let _ = plot.prop_in("barrier", plaza.grown(-0.6), 0.7, 0);
    let _ = plot.prop_in("car", plaza.grown(-0.6), 0.7, 0);
    let _ = plot.prop_in("plant", plaza.grown(-0.5), 0.5, 0);
    plot.floor(lobby);
    plot.floor(corridor);
    plot.floor(south);
    plot.furnish(lobby, "lobby");
    plot.room_spots(lobby);
    let run = Vec2::new(x1 + 2.0, cy);
    plot.beats.push((run, Vec2::new(outer.max.x - 2.0, cy)));
    plot.spots.push(Spot {
        at: Vec2::new(outer.max.x - 1.5, cy),
        looks: run,
    });
    Some(())
}

/// A doorway at `m`, of the theme's or of `style`.
fn door_gap(plot: &mut Plot, m: f32, style: Option<DoorStyle>) -> Gap {
    match style {
        Some(style) => (m, door_width(style), Fill::Door(style)),
        None => {
            let (width, fill) = plot.door();
            (m, width, fill)
        }
    }
}

/// The rooms on the north side, walled off from the corridor (`cn`) by
/// drywall or glass, each with a door, meeting rooms and offices by turns.
fn north_rooms(
    plot: &mut Plot,
    (north, cn): (Bounds, f32),
    (n, glass): (&Office, &Wall),
    inner: &Wall,
) -> Option<Vec<Bounds>> {
    let mut rooms = Vec::new();
    let mut x = north.min.x;
    while x < north.max.x - 2.0 {
        let w = plot
            .dice
            .between(n.room_m.0, n.room_m.1)
            .min(north.max.x - x);
        let next = if north.max.x - (x + w) < n.room_m.0 {
            north.max.x
        } else {
            x + w
        };
        let room = Bounds {
            min: Vec2::new(x, north.min.y),
            max: Vec2::new(next, north.max.y),
        };
        rooms.push(room);
        x = next;
    }
    let mut front = Vec::new();
    for room in &rooms {
        let meeting = plot.dice.chance(n.glass_share);
        let wall = if meeting {
            glass.clone()
        } else {
            inner.clone()
        };
        let (width, fill) = plot.door();
        let m = plot.dice.between(
            room.min.x + 0.7 + width * 0.5,
            room.max.x - 0.7 - width * 0.5,
        );
        plot.wall(
            &wall,
            Vec2::new(room.min.x, cn),
            Vec2::new(room.max.x, cn),
            vec![(m, width, fill)],
        );
        front.push((*room, meeting));
    }
    // Walls between the rooms (with connecting doors for interior flanking loops), and each furnished.
    for pair in rooms.windows(2) {
        if let [a, _] = pair {
            let wall_x = a.max.x;
            let mut between = Vec::new();
            if plot.dice.chance(0.55) && north.size().y > 3.0 {
                let (width, fill) = plot.door();
                let m = plot.dice.between(north.min.y + 1.1, north.max.y - 1.1);
                between.push((m, width, fill));
            }
            plot.wall(
                inner,
                Vec2::new(wall_x, north.min.y),
                Vec2::new(wall_x, north.max.y),
                between,
            );
        }
    }
    for (room, meeting) in front {
        plot.room(room, if meeting { "meeting" } else { "office" });
    }
    Some(rooms)
}

/// The open-plan floor south of the corridor: glass along its north side
/// with two doors for flanking loops, concrete structural columns for hard
/// cover, and rows of shootable drywall cubicles.
fn open_floor(
    plot: &mut Plot,
    (floor, cs): (Bounds, f32),
    (n, glass): (&Office, &Wall),
) -> Option<()> {
    let mut glass_gaps = Vec::new();
    let (w1, f1) = plot.door();
    let m1 = floor.min.x + floor.size().x * 0.28;
    glass_gaps.push((m1, w1, f1));
    if floor.size().x > 10.0 {
        let (w2, f2) = plot.door();
        let m2 = floor.min.x + floor.size().x * 0.74;
        glass_gaps.push((m2, w2, f2));
    }
    plot.wall(
        glass,
        Vec2::new(floor.min.x, cs),
        Vec2::new(floor.max.x, cs),
        glass_gaps,
    );
    // Hard concrete structural columns down the middle of the open floor
    // contrasting with shootable drywall cubicles.
    let col_y = floor.centre().y;
    let mut col_x = floor.min.x + 4.5;
    while col_x < floor.max.x - 3.5 {
        let _ = plot.pillar(Vec2::new(col_x, col_y), "concrete");
        col_x += 7.0;
    }
    let (cw, cd) = n.cubicle_m;
    let mut y = floor.min.y + AISLE_M;
    while y + 2.0 * cd <= floor.max.y - AISLE_M {
        let mut x = floor.min.x + AISLE_M;
        let mut i = 0;
        while x + cw <= floor.max.x - AISLE_M {
            if i % THROUGH_EVERY == 2 {
                x += AISLE_M + 0.4;
                i += 1;
                continue;
            }
            cubicle(plot, Vec2::new(x, y), (cw, cd), &n.panel)?;
            x += cw;
            i += 1;
        }
        y += 2.0 * cd + AISLE_M;
    }
    let looks = Vec2::new(floor.min.x, cs);
    for _ in 0..6 {
        let at = floor.point(1.0, plot.dice);
        if plot.fits(Bounds::around(at, Vec2::splat(0.8))) {
            plot.spots.push(Spot { at, looks });
        }
    }
    Some(())
}

/// A pair of cubicles back to back at `at`, a panel between them and at
/// their ends, a desk in each.
fn cubicle(plot: &mut Plot, at: Vec2, (cw, cd): (f32, f32), panel: &Build) -> Option<()> {
    let t = 0.05;
    let back = Vec2::new(at.x + cw * 0.5, at.y + cd);
    plot.piece(panel, back, Vec2::new(cw, t));
    plot.piece(panel, Vec2::new(at.x, at.y + cd), Vec2::new(t, 2.0 * cd));
    let desk = plot.footprint("desk", 0)?;
    plot.prop(
        "desk",
        Vec2::new(at.x + cw * 0.5, at.y + cd - desk.y * 0.5 - t),
        2,
    )?;
    plot.prop(
        "desk",
        Vec2::new(at.x + cw * 0.5, at.y + cd + desk.y * 0.5 + t),
        0,
    )?;
    plot.spots.push(Spot {
        at: Vec2::new(at.x + cw * 0.5, at.y + cd * 0.4),
        looks: Vec2::new(at.x + cw * 0.5, at.y - 2.0),
    });
    Some(())
}
