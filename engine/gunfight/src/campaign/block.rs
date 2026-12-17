//! A building of storeys (Carver Block is one), climbed or gone down into:
//! one storey of it, laid here and not by a site generator. A brick shell
//! with no way outside, a corridor down its middle, bays off both sides (a
//! front room on the corridor, rooms behind it, or one long room), and a
//! stairwell at each end. The shell, the corridor and the stairwells are the
//! same on every storey (the building stands on itself); the bays differ by
//! storey and seed, and the last storey is fitted as what the others are
//! not: Carver Block's is the clinic the block made of itself.

use glam::Vec2;

use crate::{
    content::{Fixtures, plan::DoorStyle},
    doors::Doorway,
    map::{
        dice::{Rng, Roll},
        layout::{Bounds, Form, Laid, Piece, Prop, Site, Spot},
    },
};

/// What a storey's bays are fitted as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Flats: a front room, rooms behind it.
    Flats,
    /// The same, as offices.
    Offices,
    /// Wards: one long room a bay, tiled.
    Wards,
    /// The same, bare and stacked with stores.
    Stores,
}

impl Fit {
    pub fn name(self) -> &'static str {
        match self {
            Self::Flats => "FLATS",
            Self::Offices => "OFFICES",
            Self::Wards => "WARDS",
            Self::Stores => "STORES",
        }
    }

    /// One long room a bay, its doorway bare.
    fn long(self) -> bool {
        matches!(self, Self::Wards | Self::Stores)
    }

    /// Whose people hold it.
    pub fn theme(self) -> &'static str {
        match self {
            Self::Flats => "home",
            Self::Offices | Self::Wards => "office",
            Self::Stores => "cells",
        }
    }
}

/// A building of storeys as a scenario gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Building {
    /// Half its length, and its depth either side of the corridor's middle
    /// (m). A shallow side has front rooms only.
    pub half: (f32, f32, f32),
    /// Bays a side (one fewer where they are wards).
    pub bays: usize,
    /// How many storeys it may have, the first at the street door.
    pub storeys: (u8, u8),
    /// The way in is down, not up.
    pub down: bool,
    /// Every storey but the last, and the last.
    pub fit: (Fit, Fit),
    /// What the last storey is, as the section names it.
    pub last: &'static str,
    /// The light on the way, and on the last storey.
    pub light: (&'static str, &'static str),
}

impl Building {
    /// How its last storey is fitted, or any other.
    pub fn fitted(&self, last: bool) -> Fit {
        if last { self.fit.1 } else { self.fit.0 }
    }

    pub fn shell(&self) -> Bounds {
        let (x, north, south) = self.half;
        Bounds { min: Vec2::new(-x, -south), max: Vec2::new(x, north) }
    }

    /// Where its stairwells begin (m).
    fn stairs_x(&self) -> f32 {
        self.half.0 - STAIRWELL_M
    }
}

/// Half the corridor's width, how long a stairwell is and half its depth (m).
const CORRIDOR: f32 = 1.3;
const STAIRWELL_M: f32 = 4.0;
const STAIRS_Y: f32 = 3.0;
const DOOR_M: f32 = 1.0;
/// The least depth that has rooms behind the front ones (m).
const DEEP_M: f32 = 8.5;

/// A storey as laid, and the middles of its west and east stairwells.
pub struct Storey {
    pub laid: Laid,
    pub west: Vec2,
    pub east: Vec2,
    /// Every way through a wall: its middle, whether its wall runs along
    /// x, its width.
    pub ways: Vec<(Vec2, bool, f32)>,
}

struct Draft {
    laid: Laid,
    high: f32,
    spots: Vec<Spot>,
    /// Every way through a wall: its middle, whether its wall runs along x,
    /// its width.
    gaps: Vec<(Vec2, bool, f32)>,
    /// Where each prop of `laid.props` may stand (its room, or the corridor).
    homes: Vec<Bounds>,
}

/// What a body needs beside a thing to pass it (m), and how far either
/// side of a doorway is kept free of furniture (m).
pub(super) const BODY_M: f32 = 0.4;
const THRESHOLD_M: f32 = 1.3;

/// The ground kept free at a way through a wall: the gap's own width, a
/// threshold deep on both sides.
pub(crate) fn threshold((at, along_x, wide): (Vec2, bool, f32)) -> Bounds {
    let half = if along_x {
        Vec2::new(wide * 0.5, THRESHOLD_M)
    } else {
        Vec2::new(THRESHOLD_M, wide * 0.5)
    };
    Bounds { min: at - half, max: at + half }
}

/// A prop's footprint where it stands, with a body's room round it.
pub(crate) fn stands(fixtures: &Fixtures, prop: &Prop) -> Bounds {
    let size = fixtures.props.get(&prop.kind).map_or((1.0, 1.0), |p| p.shape.size_m());
    let size = if prop.turn % 2 == 1 { (size.1, size.0) } else { size };
    Bounds::around(prop.at, Vec2::from(size)).grown(BODY_M)
}

impl Draft {
    /// A wall from `a` to `b` (along x or along y), `thick`, of `material`,
    /// left open at each gap: where along the wall its middle is, and how
    /// wide.
    fn wall(&mut self, (a, b): (Vec2, Vec2), (thick, material): (f32, &str), gaps: &[(f32, f32)]) {
        let along_x = (a.y - b.y).abs() < 1e-3;
        let (from, to) = if along_x { (a.x.min(b.x), a.x.max(b.x)) } else { (a.y.min(b.y), a.y.max(b.y)) };
        let mut gaps: Vec<(f32, f32)> = gaps.to_vec();
        gaps.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut cuts = vec![from];
        for (middle, wide) in gaps {
            cuts.extend([middle - wide * 0.5, middle + wide * 0.5]);
            let at = if along_x { Vec2::new(middle, a.y) } else { Vec2::new(a.x, middle) };
            self.gaps.push((at, along_x, wide));
        }
        cuts.push(to);
        for pair in cuts.chunks(2) {
            let [lo, hi] = pair else { continue };
            if hi - lo < 0.02 {
                continue;
            }
            let half = thick * 0.5;
            let bounds = if along_x {
                Bounds { min: Vec2::new(*lo, a.y - half), max: Vec2::new(*hi, a.y + half) }
            } else {
                Bounds { min: Vec2::new(a.x - half, *lo), max: Vec2::new(a.x + half, *hi) }
            };
            self.laid.pieces.push(Piece {
                bounds,
                z: (0.0, self.high),
                material: material.to_owned(),
                form: Form::Solid,
            });
        }
    }

    /// An interior partition wall with a solid waist-high sill (`0..1.05 m`),
    /// a destructible transparent glass observation pane (`1.05..2.05 m`), and
    /// a solid lintel above, preserving doorway gaps identically to `wall`.
    fn glazed_wall(&mut self, (a, b): (Vec2, Vec2), (thick, material): (f32, &str), gaps: &[(f32, f32)]) {
        let along_x = (a.y - b.y).abs() < 1e-3;
        let (from, to) = if along_x { (a.x.min(b.x), a.x.max(b.x)) } else { (a.y.min(b.y), a.y.max(b.y)) };
        let mut gaps: Vec<(f32, f32)> = gaps.to_vec();
        gaps.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut cuts = vec![from];
        for (middle, wide) in gaps {
            cuts.extend([middle - wide * 0.5, middle + wide * 0.5]);
            let at = if along_x { Vec2::new(middle, a.y) } else { Vec2::new(a.x, middle) };
            self.gaps.push((at, along_x, wide));
        }
        cuts.push(to);
        let sill = 1.05f32.min(self.high);
        let head = 2.05f32.min(self.high);
        for pair in cuts.chunks(2) {
            let [lo, hi] = pair else { continue };
            if hi - lo < 0.02 {
                continue;
            }
            let make_bounds = |t: f32| {
                let half = t * 0.5;
                if along_x {
                    Bounds { min: Vec2::new(*lo, a.y - half), max: Vec2::new(*hi, a.y + half) }
                } else {
                    Bounds { min: Vec2::new(a.x - half, *lo), max: Vec2::new(a.x + half, *hi) }
                }
            };
            let solid_b = make_bounds(thick);
            if hi - lo < 0.9 || head <= sill + 0.2 {
                self.laid.pieces.push(Piece {
                    bounds: solid_b,
                    z: (0.0, self.high),
                    material: material.to_owned(),
                    form: Form::Solid,
                });
                continue;
            }
            // Waist-high solid sill, transparent glass pane, and top lintel.
            self.laid.pieces.push(Piece {
                bounds: solid_b,
                z: (0.0, sill),
                material: material.to_owned(),
                form: Form::Solid,
            });
            self.laid.pieces.push(Piece {
                bounds: make_bounds(0.06),
                z: (sill, head),
                material: "glass".to_owned(),
                form: Form::Solid,
            });
            if self.high > head + 0.05 {
                self.laid.pieces.push(Piece {
                    bounds: solid_b,
                    z: (head, self.high),
                    material: material.to_owned(),
                    form: Form::Solid,
                });
            }
        }
    }

    /// A door of `style` in a gap at `at`, in a wall running `along`.
    fn door(&mut self, at: Vec2, along: Vec2, style: Option<DoorStyle>) {
        if let Some(style) = style {
            self.laid.doorways.push(Doorway { at, along, width: DOOR_M, style });
        }
    }

    /// Every way through a wall is passable: a prop that stands in a
    /// doorway's threshold (its footprint and a body's room against the gap
    /// and a threshold either side) is moved the least way, inside its own
    /// room or its side of the corridor and off the other props, to where
    /// it does not; with nowhere to go it is left out. A prop that blocks
    /// nothing is not touched: a storey already passable is laid as before.
    fn clear_doorways(&mut self, fixtures: &Fixtures) {
        let thresholds: Vec<Bounds> = self.gaps.iter().copied().map(threshold).collect();
        let blocks = |b: Bounds| thresholds.iter().any(|t| t.overlaps(b));
        let props = std::mem::take(&mut self.laid.props);
        // Everything that blocks nothing keeps its place, and its place is
        // taken before anything is moved: a prop that must move never
        // lands on one laid after it.
        let mut placed: Vec<Option<Prop>> = props
            .iter()
            .map(|p| (!blocks(stands(fixtures, p))).then(|| p.clone()))
            .collect();
        for (n, (prop, home)) in props.into_iter().zip(self.homes.iter().copied()).enumerate() {
            if placed.get(n).is_some_and(Option::is_some) {
                continue;
            }
            let fits = |at: Vec2| {
                let moved = Prop { at, ..prop.clone() };
                let b = stands(fixtures, &moved);
                let solid = b.grown(-BODY_M);
                home.contains(solid.min)
                    && home.contains(solid.max)
                    && !blocks(b)
                    && placed.iter().flatten().all(|k| !stands(fixtures, k).grown(-BODY_M).overlaps(solid))
            };
            // Along its wall first; across the room too, but cover in the
            // corridor (a strip) only ever slides along it.
            let strip = home.size().y < 1.4;
            let nearest = (1..=24)
                .flat_map(|k| {
                    let far = 0.25 * k as f32;
                    [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y].map(|way| (way, prop.at + way * far))
                })
                .filter(|(way, _)| !strip || way.y == 0.0)
                .map(|(_, at)| at)
                .find(|at| fits(*at));
            if let (Some(at), Some(slot)) = (nearest, placed.get_mut(n)) {
                *slot = Some(Prop { at, ..prop });
            }
        }
        self.laid.props = placed.into_iter().flatten().collect();
    }

    /// A room: its floor, a place to stand at its middle looking at its
    /// door, and its furniture against the walls away from the door.
    fn room(&mut self, fixtures: &Fixtures, bounds: Bounds, floor: &str, door: Vec2, props: &[&str]) {
        self.laid.zones.push((bounds, floor.to_owned()));
        self.spots.push(Spot { at: bounds.centre(), looks: door });
        let inner = bounds.grown(-1.25);
        if inner.size().min_element() <= 0.2 {
            return;
        }
        // The corners, the farthest from the door first.
        let mut corners = [
            inner.min,
            inner.max,
            Vec2::new(inner.min.x, inner.max.y),
            Vec2::new(inner.max.x, inner.min.y),
        ];
        corners.sort_by(|p, q| q.distance(door).total_cmp(&p.distance(door)));
        // Each piece to the first corner still free where its own footprint
        // lies inside the room and on no other piece (as it is, or turned a
        // quarter): in a small room a bathtub and a toilet do not share a
        // corner. A piece with no such corner is left out. Where every
        // piece fits its corner as before, nothing changes.
        let first = self.laid.props.len();
        let mut used = [false; 4];
        for kind in props {
            let fit = corners.iter().enumerate().filter(|(i, _)| !used.get(*i).copied().unwrap_or(true)).find_map(|(i, at)| {
                [0u8, 1].into_iter().find_map(|turn| {
                    let prop = Prop { kind: (*kind).to_owned(), at: *at, turn };
                    let solid = stands(fixtures, &prop).grown(-BODY_M);
                    let inside = bounds.contains(solid.min) && bounds.contains(solid.max);
                    let apart = self.laid.props.iter().skip(first).all(|other| {
                        !stands(fixtures, other).grown(-BODY_M).grown(0.05).overlaps(solid)
                    });
                    (inside && apart).then_some((i, prop))
                })
            });
            if let Some((i, prop)) = fit {
                if let Some(slot) = used.get_mut(i) {
                    *slot = true;
                }
                self.laid.props.push(prop);
                self.homes.push(bounds);
            }
        }
    }
}

/// What a door between rooms is: more of them hang lower down, more are
/// gone higher up.
fn inner_door(dice: &mut Rng, floor: u8) -> Option<DoorStyle> {
    let gone = 0.2 + 0.2 * f32::from(floor);
    if dice.chance(gone) {
        None
    } else if dice.chance(0.25) {
        Some(DoorStyle::Broken)
    } else {
        Some(DoorStyle::Hinged)
    }
}

/// Storey `floor` (from 0, at the street door) of `building`; `last` for
/// the one farthest from it.
pub fn storey(building: &Building, fixtures: &Fixtures, dice: &mut Rng, floor: u8, last: bool) -> Storey {
    let fit = building.fitted(last);
    let shell = building.shell();
    let stairs_x = building.stairs_x();
    let mut d = Draft {
        // Asphalt well past the shell: from inside, nothing is out there.
        laid: Laid { half: shell.max.max(-shell.min) + Vec2::splat(12.0), ..Laid::default() },
        high: fixtures.heights.wall_m,
        spots: Vec::new(),
        gaps: Vec::new(),
        homes: Vec::new(),
    };
    let hx = shell.max.x;
    let (west, east) = (Vec2::new(-(hx + stairs_x) * 0.5, 0.0), Vec2::new((hx + stairs_x) * 0.5, 0.0));
    // The shell: no window, no door but the street's, which is a way out
    // and not a hole.
    let brick = (0.3, "brick");
    for y in [shell.min.y, shell.max.y] {
        d.wall((Vec2::new(-hx, y), Vec2::new(hx, y)), brick, &[]);
    }
    for x in [-hx, hx] {
        d.wall((Vec2::new(x, shell.min.y), Vec2::new(x, shell.max.y)), brick, &[]);
    }
    // The stairwells: a landing at each end of the corridor, open to it.
    let block = (0.15, "block");
    for s in [-1.0f32, 1.0] {
        for y in [-STAIRS_Y, STAIRS_Y] {
            d.wall((Vec2::new(s * stairs_x, y), Vec2::new(s * hx, y)), block, &[]);
        }
        d.wall(
            (Vec2::new(s * stairs_x, shell.min.y), Vec2::new(s * stairs_x, shell.max.y)),
            block,
            &[(0.0, 1.8)],
        );
        let landing = Bounds {
            min: Vec2::new((s * stairs_x).min(s * hx), -STAIRS_Y),
            max: Vec2::new((s * stairs_x).max(s * hx), STAIRS_Y),
        };
        d.laid.zones.push((landing, "concrete".to_owned()));
        // The flight itself, against the shell: treads, light and dark.
        for tread in 0..7 {
            let x = s * (hx - 0.4 - 0.35 * tread as f32);
            let strip = Bounds {
                min: Vec2::new(x.min(x - s * 0.35), -STAIRS_Y + 0.5),
                max: Vec2::new(x.max(x - s * 0.35), STAIRS_Y - 0.5),
            };
            let floor = if tread % 2 == 0 { "tile" } else { "concrete" };
            d.laid.zones.push((strip, floor.to_owned()));
        }
    }
    // The bays, north and south of the corridor.
    let count = building.bays.saturating_sub(usize::from(fit == Fit::Wards)).max(2);
    for (n, hy) in [(-1.0f32, -shell.min.y), (1.0, shell.max.y)] {
        let deep = hy >= DEEP_M;
        let mut cuts: Vec<f32> = (0..=count)
            .map(|i| {
                let even = -stairs_x + 2.0 * stairs_x * i as f32 / count as f32;
                if i == 0 || i == count { even } else { even + dice.between(-1.4, 1.4) }
            })
            .collect();
        cuts.dedup();
        let mut doors: Vec<(f32, f32)> = Vec::new();
        for (i, pair) in cuts.windows(2).enumerate() {
            let [x0, x1] = pair else { continue };
            let (x0, x1) = (*x0, *x1);
            if i + 1 < count {
                d.wall((Vec2::new(x1, n * CORRIDOR), Vec2::new(x1, n * hy)), block, &[]);
            }
            // The flat's door on the corridor.
            let door_x = (x0 + x1) * 0.5 + dice.between(-1.0, 1.0);
            doors.push((door_x, DOOR_M));
            let door = Vec2::new(door_x, n * CORRIDOR);
            let style = if fit.long() { None } else { inner_door(dice, floor).or(Some(DoorStyle::Broken)) };
            d.door(door, Vec2::X, style);
            let depth = dice.between(4.0, 4.8);
            let split = n * (CORRIDOR + depth);
            let band = |a: f32, b: f32, x: (f32, f32)| Bounds {
                min: Vec2::new(x.0, a.min(b)),
                max: Vec2::new(x.1, a.max(b)),
            };
            let front = band(n * CORRIDOR, split, (x0, x1));
            let drywall = (0.1, "drywall");
            if !deep {
                // No room behind: the front room is the bay.
                let bay = band(n * CORRIDOR, n * hy, (x0, x1));
                let (floor_name, props): (&str, &[&str]) = match fit {
                    Fit::Flats => ("carpet", &["single_bed", "stove", "armchair", "wardrobe"]),
                    Fit::Offices => ("linoleum", &["desk", "filing", "lockers", "plant"]),
                    Fit::Wards => ("tile", &["single_bed", "single_bed", "sink", "filing"]),
                    Fit::Stores => (
                        "concrete",
                        if i % 2 == 0 {
                            &["crate", "pallet", "barrel"]
                        } else {
                            &["crate", "pallet", "drum"]
                        },
                    ),
                };
                d.room(fixtures, bay, floor_name, door, props);
                continue;
            }
            if fit.long() {
                // A ward: one long room, a glazed partition or stores divider across part of it.
                let ward = band(n * CORRIDOR, n * hy, (x0, x1));
                if fit == Fit::Wards {
                    d.glazed_wall((Vec2::new(x0, split), Vec2::new(x1, split)), drywall, &[((x0 + x1) * 0.5, x1 - x0 - 3.0)]);
                } else {
                    d.wall((Vec2::new(x0, split), Vec2::new(x1, split)), drywall, &[((x0 + x1) * 0.5, x1 - x0 - 3.0)]);
                }
                let (floors, props): ([&str; 2], &[&str]) = if fit == Fit::Stores {
                    (
                        ["concrete", "concrete"],
                        if i % 2 == 0 {
                            &["rack", "crate", "pallet", "barrel"]
                        } else {
                            &["rack", "crate", "pallet", "drum"]
                        },
                    )
                } else {
                    (["tile", "linoleum"], &["bed", "bed", "filing", "sink"])
                };
                let floor_name = floors.get(i % floors.len()).copied().unwrap_or("tile");
                d.room(fixtures, ward, floor_name, door, props);
                d.spots.push(Spot { at: front.centre(), looks: door });
                continue;
            }
            let middle = dice.between(x0 + 3.0, x1 - 3.0);
            let (left, right) = ((x0 + middle) * 0.5, (middle + x1) * 0.5);
            if fit == Fit::Offices {
                d.glazed_wall(
                    (Vec2::new(x0, split), Vec2::new(x1, split)),
                    drywall,
                    &[(left, DOOR_M), (right, DOOR_M)],
                );
            } else {
                d.wall(
                    (Vec2::new(x0, split), Vec2::new(x1, split)),
                    drywall,
                    &[(left, DOOR_M), (right, DOOR_M)],
                );
            }
            d.wall((Vec2::new(middle, split), Vec2::new(middle, n * hy)), drywall, &[]);
            for x in [left, right] {
                let style = inner_door(dice, floor);
                d.door(Vec2::new(x, split), Vec2::X, style);
            }
            if fit == Fit::Offices {
                let carpet = if dice.chance(0.5) { "carpet" } else { "linoleum" };
                d.room(fixtures, front, carpet, door, &["desk", "filing", "copier", "chair"]);
                for (x, at) in [((x0, middle), left), ((middle, x1), right)] {
                    let props: &[&str] = if dice.chance(0.5) { &["desk", "filing"] } else { &["lockers", "desk", "plant"] };
                    d.room(fixtures, band(split, n * hy, x), carpet, Vec2::new(at, split), props);
                }
                continue;
            }
            let kitchen = dice.chance(0.5);
            let living: &[&str] = if kitchen {
                &["fridge", "stove", "dining_table"]
            } else {
                &["sofa", "tv_unit", "armchair", "coffee_table"]
            };
            d.room(fixtures, front, if kitchen { "linoleum" } else { "carpet" }, door, living);
            let bed = band(split, n * hy, (x0, middle));
            d.room(fixtures, bed, "carpet", Vec2::new(left, split), &["bed", "wardrobe", "nightstand"]);
            let other = band(split, n * hy, (middle, x1));
            let bath = dice.chance(0.5);
            let fittings: &[&str] = if bath { &["bathtub", "toilet", "sink"] } else { &["bed", "bookshelf"] };
            d.room(fixtures, other, if bath { "tile" } else { "carpet" }, Vec2::new(right, split), fittings);
        }
        d.wall(
            (Vec2::new(-stairs_x, n * CORRIDOR), Vec2::new(stairs_x, n * CORRIDOR)),
            block,
            &doors,
        );
    }
    let corridor = Bounds {
        min: Vec2::new(-stairs_x, -CORRIDOR),
        max: Vec2::new(stairs_x, CORRIDOR),
    };
    let underfoot = if fit == Fit::Stores { "concrete" } else { "linoleum" };
    d.laid.zones.push((corridor, underfoot.to_owned()));
    // Nobody is posted in the corridor: it is a forty-metre lane from either
    // landing, and whoever arrives would be shot down it. They hold the
    // rooms and come out to noise. What was dragged into it is cover for
    // whoever gets there first.
    for (t, side) in [(-0.58f32, 1.0f32), (-0.105, -1.0), (0.37, 1.0), (0.735, -1.0)] {
        let x = stairs_x * t + dice.between(-1.5, 1.5);
        let kind = if dice.chance(0.5) { "crate" } else if fit == Fit::Flats { "wardrobe" } else { "lockers" };
        d.laid.props.push(Prop {
            kind: kind.to_owned(),
            at: Vec2::new(x, side * (CORRIDOR - 0.55)),
            turn: 0,
        });
        // Cover keeps to its own side of the corridor.
        d.homes.push(Bounds {
            min: Vec2::new(-stairs_x, (side * CORRIDOR).min(0.0)),
            max: Vec2::new(stairs_x, (side * CORRIDOR).max(0.0)),
        });
    }
    d.clear_doorways(fixtures);
    let whole = Bounds { min: -d.laid.half, max: d.laid.half };
    d.laid.zones.insert(0, (whole, "asphalt".to_owned()));
    d.laid.start = west;
    d.laid.sites.push(Site {
        bounds: shell,
        entry: west,
        entries: vec![west, east],
        // Who holds it: squatters in the flats, guards in the clinic.
        theme: fit.theme().to_owned(),
        spots: d.spots,
        beats: vec![(Vec2::new(-stairs_x + 2.0, 0.0), Vec2::new(stairs_x - 2.0, 0.0))],
    });
    Storey { laid: d.laid, west, east, ways: d.gaps }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::scenarios::{Ground, POOLS};

    /// Every building a journey may go through.
    fn buildings() -> Vec<&'static Building> {
        let all = POOLS.iter().flat_map(|pool| pool.iter());
        all.filter_map(|s| match s.ground {
            Ground::Storeys(b) => Some(b),
            Ground::Sites(..) => None,
        })
        .collect()
    }

    /// A prop that must move never lands on one that need not: the room a
    /// reviewer drew (9.5 by 4.1 m, a front door and two rear gaps, two
    /// crates along the west wall, the rear one in a threshold), on the
    /// real crate. The front crate stays where it was; the rear one ends
    /// clear of every threshold and of the front one.
    #[test]
    fn a_moved_prop_never_lands_on_one_that_stayed() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = crate::Content::load(&data).unwrap();
        let fixtures = &content.fixtures;
        let home = Bounds { min: Vec2::ZERO, max: Vec2::new(9.5, 4.1) };
        let (rear, front) = (Vec2::new(1.25, 2.85), Vec2::new(1.25, 1.25));
        let crate_at = |at| Prop { kind: "crate".to_owned(), at, turn: 0 };
        let mut d = Draft {
            laid: Laid::default(),
            high: 2.5,
            spots: Vec::new(),
            gaps: vec![
                (Vec2::new(5.25, 0.0), true, 1.0),
                (Vec2::new(1.6, 4.1), true, 1.0),
                (Vec2::new(6.35, 4.1), true, 1.0),
            ],
            homes: vec![home, home],
        };
        d.laid.props = vec![crate_at(rear), crate_at(front)];
        let blocked = |p: &Prop, d: &Draft| d.gaps.iter().any(|g| threshold(*g).overlaps(stands(fixtures, p)));
        assert!(blocked(&d.laid.props[0], &d) && !blocked(&d.laid.props[1], &d), "the case as drawn");
        d.clear_doorways(fixtures);
        assert_eq!(d.laid.props.len(), 2, "there was room for both");
        assert_eq!(d.laid.props[1].at, front, "what blocked nothing was not touched");
        assert_ne!(d.laid.props[0].at, rear);
        let solid = |p: &Prop| stands(fixtures, p).grown(-BODY_M);
        assert!(!solid(&d.laid.props[0]).overlaps(solid(&d.laid.props[1])), "one crate in another");
        for p in &d.laid.props {
            assert!(!blocked(p, &d) && home.contains(solid(p).min) && home.contains(solid(p).max));
        }
        // The same with the order turned round: the result does not depend on it.
        d.laid.props = vec![crate_at(front), crate_at(rear)];
        d.clear_doorways(fixtures);
        assert_eq!(d.laid.props[0].at, front);
        assert!(!solid(&d.laid.props[0]).overlaps(solid(&d.laid.props[1])) && !blocked(&d.laid.props[1], &d));
    }

    /// Every way through a wall can be walked through: over many storeys,
    /// no prop's footprint, with a body's room round it, reaches into any
    /// doorway's threshold (the gap's width, 1.3 m deep on both sides);
    /// the corridor keeps cover, and a body's width beside each piece of it.
    #[test]
    fn every_doorway_can_be_walked_through() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = crate::Content::load(&data).unwrap();
        let all = buildings();
        for (seed, &b) in (0..700u64).zip(all.iter().cycle()) {
            let floor = (seed / all.len() as u64 % 3) as u8;
            let s = storey(b, &content.fixtures, &mut Rng::new(seed), floor, floor == 2);
            assert!(s.ways.len() >= 2 + 2 * 2, "seed {seed}: {} ways", s.ways.len());
            for way in &s.ways {
                let free = threshold(*way);
                for prop in &s.laid.props {
                    let b = stands(&content.fixtures, prop);
                    assert!(!free.overlaps(b), "seed {seed} floor {floor}: {} at {} in the doorway at {}", prop.kind, prop.at, way.0);
                }
            }
            // No piece of furniture stands in another.
            for (i, a) in s.laid.props.iter().enumerate() {
                let a_solid = stands(&content.fixtures, a).grown(-BODY_M);
                for b in s.laid.props.iter().skip(i + 1) {
                    let b_solid = stands(&content.fixtures, b).grown(-BODY_M);
                    assert!(!a_solid.overlaps(b_solid), "seed {seed} floor {floor}: {} in {}", a.kind, b.kind);
                }
            }
            let cover: Vec<&Prop> = s.laid.props.iter().filter(|p| p.at.y.abs() < CORRIDOR).collect();
            assert!(cover.len() >= 2, "seed {seed}: a bare corridor");
            for prop in &cover {
                let solid = stands(&content.fixtures, prop).grown(-BODY_M);
                let beside = (2.0 * CORRIDOR) - solid.size().y;
                assert!(beside >= 2.0 * BODY_M + 0.6, "seed {seed}: {beside} m beside {}", prop.kind);
                // Cover is moved along its wall, never off it.
                assert!((prop.at.y.abs() - (CORRIDOR - 0.55)).abs() < 1e-3, "seed {seed}: off its wall");
            }
        }
    }

    /// Every storey stands on the one below: the same shell, corridor and
    /// stairwells; nothing built reaches outside the shell, every room's
    /// floor lies inside it, and no floor is a yard's.
    #[test]
    fn every_storey_is_the_same_closed_building() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = crate::Content::load(&data).unwrap();
        let mut flats = std::collections::BTreeSet::new();
        let all = buildings();
        for (seed, &b) in (0..28u64).zip(all.iter().cycle()) {
            let shell = b.shell().grown(0.2);
            let mut ends = None;
            for floor in 0..3u8 {
                let s = storey(b, &content.fixtures, &mut Rng::new(seed * 3 + u64::from(floor)), floor, floor == 2);
                assert_eq!(*ends.get_or_insert((s.west, s.east)), (s.west, s.east), "the stairs do not meet");
                assert!(s.west.x < 0.0 && s.east.x > 0.0);
                assert_eq!(s.laid.start, s.west);
                let wall_h = content.fixtures.heights.wall_m;
                for p in &s.laid.pieces {
                    assert!(shell.contains(p.bounds.min) && shell.contains(p.bounds.max));
                    if p.material == "brick" {
                        assert_eq!(p.z, (0.0, wall_h), "outer shell must be full height");
                    } else {
                        assert!(
                            p.z.0 >= 0.0 && p.z.1 <= wall_h && p.z.1 > p.z.0,
                            "interior partition within storey height: {:?}",
                            p.z
                        );
                    }
                }
                let site = &s.laid.sites[0];
                for (b, floor_name) in s.laid.zones.iter().skip(1) {
                    assert!(shell.contains(b.min) && shell.contains(b.max));
                    assert!(["carpet", "linoleum", "tile", "concrete"].contains(&floor_name.as_str()));
                }
                for spot in &site.spots {
                    assert!(site.bounds.grown(-1.0).contains(spot.at));
                }
                for door in &s.laid.doorways {
                    assert!(site.bounds.grown(-1.0).contains(door.at), "a door in the shell");
                }
                // The four outer walls are whole: one piece each.
                let outer = s.laid.pieces.iter().filter(|p| p.material == "brick").count();
                assert_eq!(outer, 4);
                flats.insert(format!("{:?}", s.laid.doorways.len() * 100 + s.laid.pieces.len()));
                assert!(s.laid.props.len() >= 6, "seed {seed} floor {floor}: stripped bare");
                for prop in &s.laid.props {
                    assert!(content.fixtures.props.contains_key(&prop.kind));
                    let solid = stands(&content.fixtures, prop).grown(-BODY_M);
                    assert!(shell.contains(solid.min) && shell.contains(solid.max), "{} outside", prop.kind);
                }
            }
        }
        assert!(flats.len() > 6, "the flats do not vary");
    }
}
