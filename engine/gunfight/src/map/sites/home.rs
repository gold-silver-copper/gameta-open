//! A suburban plot: a fenced garden and a house or two whose rooms make
//! sense: a living room and kitchen to the front, bedrooms and a bath to
//! the back off a hallway, the garage at one end; furniture against walls.

use glam::Vec2;

use super::{Plot, door_into, opening};
use crate::{
    content::plan::{DoorStyle, Wall},
    map::{
        dice::Roll,
        layout::Bounds,
        plot::{Fill, Gaps, Side, on},
        theme::Home,
    },
};

pub fn lay(plot: &mut Plot, n: Home) -> Option<()> {
    let Home {
        houses,
        house_m,
        fence,
    } = n;
    let b = plot.bounds.grown(-0.2);
    let fence = Wall::of(fence, 0.05);
    // Round the garden: west front gate, east rear gate, and a side breach gap.
    let mut gaps = Gaps::default();
    let gate = b.centre().y + plot.dice.between(-3.0, 3.0);
    opening(&mut gaps, Side::West, gate, 1.8);
    let rear = b.centre().y + plot.dice.between(-3.0, 3.0);
    opening(&mut gaps, Side::East, rear, 1.4);
    let side_wall = if plot.dice.chance(0.5) {
        Side::North
    } else {
        Side::South
    };
    let side_gap = b.centre().x + plot.dice.between(-4.0, 4.0);
    opening(&mut gaps, side_wall, side_gap, 1.4);
    plot.shell(b, &fence, gaps);
    plot.entry = Vec2::new(b.min.x - 1.5, gate);
    plot.add_entry(plot.entry);
    plot.add_entry(Vec2::new(b.max.x + 1.5, rear));
    plot.add_entry(side_wall.at(side_gap, side_wall.line(b)) + side_wall.out() * 1.5);
    // Low yard cover near the front gate so attackers & defenders have immediate cover.
    let _ = plot.prop_in(
        "crate",
        Bounds::around(Vec2::new(b.min.x + 2.8, gate + 1.8), Vec2::new(3.0, 3.0)),
        0.5,
        0,
    );
    let count = plot.dice.count(houses).max(1);
    let mut houses: Vec<Bounds> = Vec::new();
    let lots = count as f32;
    for i in 0..count {
        let w = b.size().x / lots;
        let lot = Bounds {
            min: Vec2::new(b.min.x + w * i as f32, b.min.y),
            max: Vec2::new(b.min.x + w * (i + 1) as f32, b.max.y),
        };
        houses.push(house(plot, lot, house_m)?);
    }
    let furnished = plot.out.props.len();
    garden(plot, b);
    // What found room indoors is taken out again, not laid elsewhere: the
    // dice have been asked what they always were.
    let indoors = |p: Vec2| houses.iter().any(|h| h.contains(p));
    let (mut kept, mut gone) = (Vec::new(), Vec::new());
    for (n, prop) in std::mem::take(&mut plot.out.props).into_iter().enumerate() {
        let out = n >= furnished && indoors(prop.at);
        (if out { &mut gone } else { &mut kept }).push(prop);
    }
    plot.out.props = kept;
    for prop in gone {
        let size = plot.footprint(&prop.kind, prop.turn);
        let stood = size.map(|s| Bounds::around(prop.at, s));
        if let Some(i) = plot.solid.iter().rposition(|s| Some(*s) == stood) {
            plot.solid.remove(i);
        }
    }
    Some(())
}

/// What is about the garden: trees, a shed, and whatever else the theme
/// scatters.
fn garden(plot: &mut Plot, b: Bounds) {
    for _ in 0..plot.dice.count((3, 7)) {
        let turn = plot.dice.count((0, 3));
        plot.prop_in("tree", b.grown(-0.8), 0.6, turn);
    }
    let count = plot.dice.count(plot.theme.cover_count);
    plot.scatter(b.grown(-0.6), count);
}

/// A house in `lot`: facing south or north, the garage at either end.
fn house(plot: &mut Plot, lot: Bounds, (least, most): ((f32, f32), (f32, f32))) -> Option<Bounds> {
    let room = lot.size() - 4.0;
    if room.x < least.0 || room.y < least.1 {
        return Some(Bounds::around(lot.centre(), Vec2::ZERO));
    }
    let size = Vec2::new(
        plot.dice.between(least.0, most.0.min(room.x)),
        plot.dice.between(least.1, most.1.min(room.y)),
    );
    let at = lot
        .point(0.0, plot.dice)
        .clamp(lot.min + size * 0.5 + 2.0, lot.max - size * 0.5 - 2.0);
    let outer = Bounds::around(at, size);
    let house = Rooms::lay(plot, outer, None)?;
    house.furnish(plot);
    Some(outer)
}

/// A house laid by itself for a street's parcel: its rooms by what they
/// are, and its garage if it has one.
pub struct Dwelling {
    pub rooms: Vec<(Bounds, &'static str)>,
    pub garage: Option<Bounds>,
}

/// The house `outer`, walled, furnished, its front (door and garage) to the
/// north or to the south as told.
pub fn dwelling(plot: &mut Plot, outer: Bounds, front_north: bool) -> Option<Dwelling> {
    let house = Rooms::lay(plot, outer, Some(front_north))?;
    house.furnish(plot);
    let mut rooms = vec![
        (house.kitchen, "kitchen"),
        (house.living, "living"),
        (house.hall, "hall"),
        (house.bath, "bath"),
    ];
    rooms.extend(house.beds.iter().map(|b| (*b, "bedroom")));
    rooms.extend(house.garage.map(|g| (g, "garage")));
    Some(Dwelling {
        rooms,
        garage: house.garage,
    })
}

/// A house's rooms, by what they are.
struct Rooms {
    living: Bounds,
    kitchen: Bounds,
    hall: Bounds,
    bath: Bounds,
    beds: Vec<Bounds>,
    garage: Option<Bounds>,
}

impl Rooms {
    /// The walls and doors of the house `outer`, its front as `facing`
    /// says (north if true) or as the dice do.
    fn lay(plot: &mut Plot, outer: Bounds, facing: Option<bool>) -> Option<Self> {
        let shell = plot.outer_wall()?;
        let inner = plot.inner_wall()?;
        // Rolled either way, so a house the dice face rolls as it always did.
        let rolled = plot.dice.chance(0.5);
        let front_north = facing.unwrap_or(rolled);
        let garage_w = if outer.size().x > 12.0 {
            plot.dice.between(3.2, 3.8)
        } else {
            0.0
        };
        let garage_west = plot.dice.chance(0.5);
        let main_x = if garage_west {
            (outer.min.x + garage_w, outer.max.x)
        } else {
            (outer.min.x, outer.max.x - garage_w)
        };
        let garage = (garage_w > 0.0).then(|| {
            let x = if garage_west {
                (outer.min.x, outer.min.x + garage_w)
            } else {
                (outer.max.x - garage_w, outer.max.x)
            };
            // Recess the garage's back side by 2.0-2.6 m so the house has an
            // L-shaped silhouette with a sheltered patio nook instead of a plain box.
            let recess = plot
                .dice
                .between(2.0, 2.6)
                .min((outer.size().y - 4.8).max(0.0));
            let (gy0, gy1) = if front_north {
                (outer.min.y + recess, outer.max.y)
            } else {
                (outer.min.y, outer.max.y - recess)
            };
            Bounds {
                min: Vec2::new(x.0, gy0),
                max: Vec2::new(x.1, gy1),
            }
        });
        // Depths from the front: rooms, the hall, the back rooms.
        let (h, hall_d) = (outer.size().y, 1.4);
        let front_d = plot.dice.between(3.4, (h - hall_d - 3.0).max(3.5));
        let y = |d: f32| {
            if front_north {
                outer.max.y - d
            } else {
                outer.min.y + d
            }
        };
        let (y0, y1, y2, y3) = (y(0.0), y(front_d), y(front_d + hall_d), y(h));
        let band = |a: f32, b: f32, x0: f32, x1: f32| Bounds {
            min: Vec2::new(x0, a.min(b)),
            max: Vec2::new(x1, a.max(b)),
        };
        let w = main_x.1 - main_x.0;
        let split = main_x.0 + w * plot.dice.between(0.45, 0.6);
        let living = band(y0, y1, main_x.0, split);
        let kitchen = band(y0, y1, split, main_x.1);
        let hall = band(y1, y2, main_x.0, main_x.1);
        let bath_w = plot.dice.between(2.0, 2.8);
        let bed_w = (w - bath_w) * 0.5;
        let (b1, b2) = (main_x.0 + bed_w, main_x.0 + bed_w + bath_w);
        let bed_a = band(y2, y3, main_x.0, b1);
        let bath = band(y2, y3, b1, b2);
        let bed_b = band(y2, y3, b2, main_x.1);
        let beds = vec![bed_a, bed_b];
        // Inner walls, each room a door onto the hall.
        let mut front_gaps = Vec::new();
        for room in [&living, &kitchen] {
            let m = room.centre().x + plot.dice.between(-0.4, 0.4);
            front_gaps.push((m, 1.0, door_fill(plot)));
        }
        plot.wall(
            &inner,
            Vec2::new(main_x.0, y1),
            Vec2::new(main_x.1, y1),
            front_gaps,
        );
        let mut back_gaps = Vec::new();
        for room in [&bed_a, &bath, &bed_b] {
            let m = room.centre().x + plot.dice.between(-0.3, 0.3);
            back_gaps.push((m, 1.0, door_fill(plot)));
        }
        plot.wall(
            &inner,
            Vec2::new(main_x.0, y2),
            Vec2::new(main_x.1, y2),
            back_gaps,
        );
        // Living to kitchen: an open way through. The bath's walls.
        let arch = (y0 + y1) * 0.5;
        plot.wall(
            &inner,
            Vec2::new(split, y0),
            Vec2::new(split, y1),
            vec![(arch, 1.2, Fill::Open)],
        );
        plot.wall(&inner, Vec2::new(b1, y2), Vec2::new(b1, y3), Vec::new());
        plot.wall(&inner, Vec2::new(b2, y2), Vec2::new(b2, y3), Vec::new());
        // The garage's inner wall, a door into the hall's end, plus L-shaped outer walls.
        let mut gaps = Gaps::default();
        let (front, back) = if front_north {
            (Side::North, Side::South)
        } else {
            (Side::South, Side::North)
        };
        let main_box = Bounds {
            min: Vec2::new(main_x.0, outer.min.y),
            max: Vec2::new(main_x.1, outer.max.y),
        };
        if let Some(g) = garage {
            let line = if garage_west { g.max.x } else { g.min.x };
            let door = (y1 + y2) * 0.5;
            let fill = door_fill(plot);
            // Shared wall between garage and main house.
            plot.wall(
                &inner,
                Vec2::new(line, g.min.y),
                Vec2::new(line, g.max.y),
                vec![(door, 1.0, fill)],
            );
            // Exterior stub of main house where garage is recessed (forming the L-notch).
            if front_north && g.min.y > outer.min.y + 0.2 {
                plot.wall(
                    &shell,
                    Vec2::new(line, outer.min.y),
                    Vec2::new(line, g.min.y),
                    Vec::new(),
                );
            } else if !front_north && g.max.y < outer.max.y - 0.2 {
                plot.wall(
                    &shell,
                    Vec2::new(line, g.max.y),
                    Vec2::new(line, outer.max.y),
                    Vec::new(),
                );
            }
            // Garage's own 3 exterior walls (wide front opening, rear door, outer flank).
            let g_front_y = front.line(g);
            let g_back_y = back.line(g);
            let g_flank_x = if garage_west { g.min.x } else { g.max.x };
            plot.wall(
                &shell,
                Vec2::new(g.min.x, g_front_y),
                Vec2::new(g.max.x, g_front_y),
                vec![(g.centre().x, 2.6, Fill::Open)],
            );
            let (gw, gfill) = plot.door();
            plot.wall(
                &shell,
                Vec2::new(g.min.x, g_back_y),
                Vec2::new(g.max.x, g_back_y),
                vec![(g.centre().x, gw, gfill)],
            );
            plot.wall(
                &shell,
                Vec2::new(g_flank_x, g.min.y),
                Vec2::new(g_flank_x, g.max.y),
                Vec::new(),
            );
            // Patio cover in the recessed L-notch behind the garage.
            let patio = if front_north {
                Bounds {
                    min: Vec2::new(g.min.x, outer.min.y),
                    max: Vec2::new(g.max.x, g.min.y),
                }
            } else {
                Bounds {
                    min: Vec2::new(g.min.x, g.max.y),
                    max: Vec2::new(g.max.x, outer.max.y),
                }
            };
            if patio.size().y > 1.4 {
                plot.out.zones.push((patio, "concrete".to_owned()));
                let _ = plot.prop_in("crate", patio.grown(-0.2), 0.3, 0);
            }
        }
        // Main house exterior shell (front, back, and non-garage flank(s)).
        let rooms = [living, kitchen, bed_a, bed_b, bath];
        door_into(plot, (main_box, &[living]), front, &mut gaps)?;
        door_into(plot, (main_box, &[bed_a, bed_b, bath]), back, &mut gaps);
        let free_flank = if garage.is_some() {
            if garage_west {
                Some(Side::East)
            } else {
                Some(Side::West)
            }
        } else {
            None
        };
        if let Some(flank) = free_flank {
            let _ = door_into(
                plot,
                (main_box, &[kitchen, living, bed_a, bed_b]),
                flank,
                &mut gaps,
            );
        } else {
            let _ = door_into(plot, (main_box, &[kitchen, living]), Side::East, &mut gaps);
        }
        for side in Side::ALL {
            if garage.is_some()
                && ((garage_west && side == Side::West) || (!garage_west && side == Side::East))
            {
                continue;
            }
            plot.windows_on((main_box, &rooms), side, on(&mut gaps, side));
        }
        let t = shell.thick_m * 0.5;
        if !(garage.is_some() && garage_west) {
            plot.wall(
                &shell,
                main_box.min,
                Vec2::new(main_box.min.x, main_box.max.y),
                std::mem::take(on(&mut gaps, Side::West)),
            );
        }
        if !(garage.is_some() && !garage_west) {
            plot.wall(
                &shell,
                Vec2::new(main_box.max.x, main_box.min.y),
                main_box.max,
                std::mem::take(on(&mut gaps, Side::East)),
            );
        }
        plot.wall(
            &shell,
            Vec2::new(main_box.min.x - t, main_box.min.y),
            Vec2::new(main_box.max.x + t, main_box.min.y),
            std::mem::take(on(&mut gaps, Side::South)),
        );
        plot.wall(
            &shell,
            Vec2::new(main_box.min.x - t, main_box.max.y),
            Vec2::new(main_box.max.x + t, main_box.max.y),
            std::mem::take(on(&mut gaps, Side::North)),
        );
        Some(Self {
            living,
            kitchen,
            hall,
            bath,
            beds,
            garage,
        })
    }

    fn furnish(&self, plot: &mut Plot) {
        let rooms = [
            (self.living, "living"),
            (self.kitchen, "kitchen"),
            (self.hall, "hall"),
            (self.bath, "bath"),
        ];
        let beds = self.beds.iter().map(|bed| (*bed, "bedroom"));
        let garage = self.garage.map(|g| (g, "garage"));
        for (room, role) in rooms.into_iter().chain(beds).chain(garage) {
            plot.room(room, role);
        }
    }
}

fn door_fill(plot: &mut Plot) -> Fill {
    let (_, fill) = plot.door();
    match fill {
        Fill::Door(DoorStyle::Double) => Fill::Door(DoorStyle::Hinged),
        other => other,
    }
}
