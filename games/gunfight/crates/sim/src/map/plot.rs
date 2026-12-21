//! A site being laid: the generators' tools. Walls (a run of one build
//! between its gaps, each gap a doorway, a window, or kept clear), props
//! and furniture against the walls, rooms split out of a floor with a door
//! between every pair that needs one, and at the end the check that a body
//! can reach what the site says it can. What it lays is kept apart so a
//! layout that fails can be dropped.

use glam::Vec2;

use super::{
    dice::{Rng, Roll},
    layout::{Bounds, Form, Laid, Piece, Prop, Site, Spot},
    theme::{Theme, material},
};
use crate::{
    content::{
        Fixtures,
        plan::{Build, Cover, DoorStyle, Wall, WindowStyle},
    },
    doors::Doorway,
};

/// How many places are tried for each thing placed.
pub const TRIES: usize = 24;
/// How far in front of a doorway stays clear of furniture (m).
const DOOR_CLEAR_M: f32 = 1.3;
/// A body's half breadth, what the walking grid keeps off walls (m).
const BODY_M: f32 = 0.25;
/// The grid the reachability is checked on (m).
const CELL_M: f32 = 0.25;

/// A side of a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    West,
    East,
    South,
    North,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::West, Self::East, Self::South, Self::North];

    pub fn out(self) -> Vec2 {
        match self {
            Self::West => Vec2::NEG_X,
            Self::East => Vec2::X,
            Self::South => Vec2::NEG_Y,
            Self::North => Vec2::Y,
        }
    }

    pub fn upright(self) -> bool {
        matches!(self, Self::West | Self::East)
    }

    /// The line it is on, of `b`.
    pub fn line(self, b: Bounds) -> f32 {
        match self {
            Self::West => b.min.x,
            Self::East => b.max.x,
            Self::South => b.min.y,
            Self::North => b.max.y,
        }
    }

    /// Where along it `b` runs.
    pub fn span(self, b: Bounds) -> (f32, f32) {
        if self.upright() {
            (b.min.y, b.max.y)
        } else {
            (b.min.x, b.max.x)
        }
    }

    pub fn at(self, along: f32, line: f32) -> Vec2 {
        if self.upright() {
            Vec2::new(line, along)
        } else {
            Vec2::new(along, line)
        }
    }

    /// A prop's quarter turns with its back to this wall (the model's
    /// back to its -y side), its long side along the wall.
    pub fn back_turn(self) -> u8 {
        match self {
            Self::South => 0,
            Self::East => 1,
            Self::North => 2,
            Self::West => 3,
        }
    }
}

/// What fills a gap in a wall.
#[derive(Debug, Clone, Copy)]
pub enum Fill {
    /// A doorway, its leaves hung by `doors`.
    Door(DoorStyle),
    Window(WindowStyle),
    /// An opening left bare (a gate, a loading bay).
    Open,
}

/// A gap in a wall: its middle along it, its width, what fills it.
pub type Gap = (f32, f32, Fill);

/// A site's four sides' gaps, in `Side::ALL`'s order.
pub type Gaps = [Vec<Gap>; 4];

/// `side`'s gaps.
pub fn on(gaps: &mut Gaps, side: Side) -> &mut Vec<Gap> {
    let [west, east, south, north] = gaps;
    match side {
        Side::West => west,
        Side::East => east,
        Side::South => south,
        Side::North => north,
    }
}

/// A site being laid.
pub struct Plot<'a> {
    pub theme: &'a Theme,
    pub fixtures: &'a Fixtures,
    pub dice: &'a mut Rng,
    pub bounds: Bounds,
    pub out: Laid,
    /// What a body cannot stand in.
    pub solid: Vec<Bounds>,
    /// What furniture stays out of (before doors).
    pub keep: Vec<Bounds>,
    pub spots: Vec<Spot>,
    pub beats: Vec<(Vec2, Vec2)>,
    pub entry: Vec2,
    pub entries: Vec<Vec2>,
}

/// A prop's footprint (m) at `turn` quarter turns.
pub fn turned(size: Vec2, turn: u8) -> Vec2 {
    if turn % 2 == 1 {
        Vec2::new(size.y, size.x)
    } else {
        size
    }
}

impl<'a> Plot<'a> {
    pub fn new(
        theme: &'a Theme,
        fixtures: &'a Fixtures,
        bounds: Bounds,
        dice: &'a mut Rng,
    ) -> Self {
        let entry = Vec2::new(bounds.min.x - 1.5, bounds.centre().y);
        Self {
            theme,
            fixtures,
            dice,
            bounds,
            out: Laid::default(),
            solid: Vec::new(),
            keep: Vec::new(),
            spots: Vec::new(),
            beats: Vec::new(),
            entry,
            entries: Vec::new(),
        }
    }

    /// Registers an outer entry/breach point for this site.
    pub fn add_entry(&mut self, p: Vec2) {
        if self.entries.iter().all(|e| e.distance(p) > 1.0) {
            self.entries.push(p);
        }
    }

    /// Places a structural full-height hard-cover pillar (concrete/brick) if clear.
    pub fn pillar(&mut self, at: Vec2, mat: &str) -> bool {
        let size = Vec2::splat(0.45);
        let b = Bounds::around(at, size);
        if !self.fits(b.grown(0.5)) {
            return false;
        }
        self.solid.push(b);
        let z = (0.0, self.fixtures.heights.wall_m);
        self.put(b, z, mat, Form::Solid);
        true
    }

    /// Places a crouch-height earth/gravel berm (`Form::Mound`) if clear.
    pub fn mound(&mut self, at: Vec2, size: Vec2, height_m: f32) -> bool {
        let b = Bounds::around(at, size);
        if !self.fits(b.grown(0.6)) {
            return false;
        }
        self.solid.push(b);
        let mat = self.fixtures.berm.material.clone();
        self.put(b, (0.0, height_m), &mat, Form::Mound);
        true
    }

    /// Places a prop at an exact pose if its footprint plus `clear` fits cleanly.
    pub fn place_if_clear(&mut self, kind: &str, at: Vec2, turn: u8, clear: f32) -> bool {
        let Some(size) = self.footprint(kind, turn) else {
            return false;
        };
        if !self.fits(Bounds::around(at, size).grown(clear)) {
            return false;
        }
        self.prop(kind, at, turn).is_some()
    }

    /// Places a coherent desk + chair (+ optional filing cabinet) office cluster.
    pub fn cluster_office(&mut self, room: Bounds) -> bool {
        let inner = room.grown(-0.35);
        if inner.size().x < 2.6 || inner.size().y < 2.4 {
            return false;
        }
        let turn = self.dice.count((0, 3));
        let Some(desk_sz) = self.footprint("desk", turn) else {
            return false;
        };
        let Some(at) = self.free_point(inner, 0.9, desk_sz, 0.45) else {
            return false;
        };
        if self.prop("desk", at, turn).is_none() {
            return false;
        }
        let front = match turn % 4 {
            0 => Vec2::Y,
            1 => Vec2::NEG_X,
            2 => Vec2::NEG_Y,
            _ => Vec2::X,
        };
        let side = front.perp();
        let _ = self.place_if_clear(
            "chair",
            at + front * (desk_sz.y * 0.5 + 0.35),
            (turn + 2) % 4,
            0.08,
        );
        let _ = self.place_if_clear("filing", at + side * (desk_sz.x * 0.5 + 0.45), turn, 0.08);
        true
    }

    /// Places a coherent sofa + coffee table living-room cluster.
    pub fn cluster_living(&mut self, room: Bounds) -> bool {
        let inner = room.grown(-0.3);
        if inner.size().x < 3.0 || inner.size().y < 2.8 {
            return false;
        }
        let turn = self.dice.count((0, 3));
        let Some(sofa_sz) = self.footprint("sofa", turn) else {
            return false;
        };
        let Some(at) = self.free_point(inner, 1.0, sofa_sz, 0.4) else {
            return false;
        };
        if self.prop("sofa", at, turn).is_none() {
            return false;
        }
        let front = match turn % 4 {
            0 => Vec2::Y,
            1 => Vec2::NEG_X,
            2 => Vec2::NEG_Y,
            _ => Vec2::X,
        };
        let _ = self.place_if_clear("coffee_table", at + front * 0.95, turn, 0.08);
        true
    }

    /// Places a coherent dining table + pair of facing chairs.
    pub fn cluster_dining(&mut self, room: Bounds) -> bool {
        let inner = room.grown(-0.3);
        if inner.size().x < 2.8 || inner.size().y < 2.8 {
            return false;
        }
        let turn = self.dice.count((0, 1));
        let Some(tbl_sz) = self.footprint("dining_table", turn) else {
            return false;
        };
        let Some(at) = self.free_point(inner, 0.9, tbl_sz, 0.45) else {
            return false;
        };
        if self.prop("dining_table", at, turn).is_none() {
            return false;
        }
        let axis = if turn.is_multiple_of(2) {
            Vec2::Y
        } else {
            Vec2::X
        };
        let offset = (if turn.is_multiple_of(2) {
            tbl_sz.y
        } else {
            tbl_sz.x
        }) * 0.5
            + 0.35;
        let _ = self.place_if_clear("chair", at + axis * offset, (turn + 2) % 4, 0.06);
        let _ = self.place_if_clear("chair", at - axis * offset, turn % 4, 0.06);
        true
    }

    /// Places a coherent pallet + adjacent crate/barrel storage cluster.
    pub fn cluster_storage(&mut self, area: Bounds) -> bool {
        let turn = self.dice.count((0, 1));
        let Some(pal_sz) = self.footprint("pallet", turn) else {
            return false;
        };
        let Some(at) = self.free_point(area, 1.0, pal_sz, 0.55) else {
            return false;
        };
        if self.prop("pallet", at, turn).is_none() {
            return false;
        }
        let side = if turn.is_multiple_of(2) {
            Vec2::X
        } else {
            Vec2::Y
        };
        let step = (if turn.is_multiple_of(2) {
            pal_sz.x
        } else {
            pal_sz.y
        }) * 0.5
            + 0.6;
        let _ = self.place_if_clear("crate", at + side * step, 0, 0.08);
        let _ = self.place_if_clear("barrel", at - side * (step * 0.8), 0, 0.08);
        true
    }

    /// Whether a box stands inside the site's edge, off every solid and
    /// every kept place.
    pub fn fits(&self, b: Bounds) -> bool {
        let edge = self.bounds.grown(0.2);
        edge.contains(b.min)
            && edge.contains(b.max)
            && self.solid.iter().all(|s| !s.overlaps(b))
            && self.keep.iter().all(|k| !k.overlaps(b))
    }

    fn height(&self, build: &Build) -> f32 {
        let h = &self.fixtures.heights;
        match build {
            Build::Low(_) => h.low_m,
            Build::Panel(_, m) => *m,
            Build::Wall(_) | Build::Thin(_) => h.wall_m,
        }
    }

    pub fn put(&mut self, bounds: Bounds, z: (f32, f32), material: &str, form: Form) {
        let material = material.to_owned();
        self.out.pieces.push(Piece {
            bounds,
            z,
            material,
            form,
        });
    }

    /// A built piece standing at `at`, `size` across.
    pub fn piece(&mut self, build: &Build, at: Vec2, size: Vec2) {
        let b = Bounds::around(at, size);
        self.solid.push(b);
        let z = (0.0, self.height(build));
        self.put(b, z, material(build), Form::Solid);
    }

    /// A floor over `b`, of the theme's floors.
    pub fn floor(&mut self, b: Bounds) {
        if let Some(f) = self
            .dice
            .by_weight(self.theme.floors.iter().map(|(f, w)| (f, *w)))
        {
            self.out.zones.push((b, f.clone()));
        }
    }

    /// A prop at `at`, its footprint solid.
    pub fn prop(&mut self, kind: &str, at: Vec2, turn: u8) -> Option<()> {
        let size = self.footprint(kind, turn)?;
        self.solid.push(Bounds::around(at, size));
        self.out.props.push(Prop {
            kind: kind.to_owned(),
            at,
            turn,
        });
        Some(())
    }

    /// What a body cannot stand in of a prop by that name at `turn`, if
    /// there is such a prop.
    pub fn footprint(&self, kind: &str, turn: u8) -> Option<Vec2> {
        let def = self.fixtures.props.get(kind)?;
        let size = def
            .solid_m
            .map_or_else(|| Vec2::from(def.shape.size_m()), Vec2::from);
        Some(turned(size, turn))
    }

    /// A place in `area`, `margin` in from its sides, where `size` fits
    /// with `clear` (m) around it.
    pub fn free_point(
        &mut self,
        area: Bounds,
        margin: f32,
        size: Vec2,
        clear: f32,
    ) -> Option<Vec2> {
        for _ in 0..TRIES {
            let at = area.point(margin, self.dice);
            if self.fits(Bounds::around(at, size).grown(clear)) {
                return Some(at);
            }
        }
        None
    }

    /// A prop somewhere in `area` it fits, `clear` (m) around it; whether
    /// it found a place.
    pub fn prop_in(&mut self, kind: &str, area: Bounds, clear: f32, turn: u8) -> bool {
        let Some(size) = self.footprint(kind, turn) else {
            return false;
        };
        match self.free_point(area, size.max_element() * 0.5 + 0.1, size, clear) {
            Some(at) => self.prop(kind, at, turn).is_some(),
            None => false,
        }
    }

    /// A wall of `w` from `from` to `to` (along one axis) between its
    /// gaps, each gap's filling put in it.
    pub fn wall(&mut self, w: &Wall, from: Vec2, to: Vec2, mut gaps: Vec<Gap>) {
        let upright = (from.x - to.x).abs() < 1e-3;
        let (line, a, b) = if upright {
            (from.x, from.y.min(to.y), from.y.max(to.y))
        } else {
            (from.y, from.x.min(to.x), from.x.max(to.x))
        };
        let side = if upright { Side::West } else { Side::South };
        let t = w.thick_m;
        let size = |length: f32| side.at(length, t);
        gaps.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut at = a;
        for (middle, width, fill) in gaps {
            let end = middle - width * 0.5;
            if end - at > 0.02 {
                self.piece(&w.build, side.at((at + end) * 0.5, line), size(end - at));
            }
            at = middle + width * 0.5;
            self.fill(side.at(middle, line), (side, width, t.max(0.1)), fill);
        }
        if b - at > 0.02 {
            self.piece(&w.build, side.at((at + b) * 0.5, line), size(b - at));
        }
    }

    /// What fills the gap at `place` in a wall along `side`.
    fn fill(&mut self, place: Vec2, (side, width, t): (Side, f32, f32), fill: Fill) {
        match fill {
            Fill::Window(style) => self.window(style, place, (side, width, t)),
            Fill::Door(style) => {
                self.out.doorways.push(Doorway {
                    at: place,
                    along: side.at(1.0, 0.0),
                    width,
                    style,
                });
                self.clear_door(place, side, width);
            }
            Fill::Open => self.clear_door(place, side, width),
        }
    }

    /// Furniture is kept out of the way through a doorway.
    fn clear_door(&mut self, place: Vec2, side: Side, width: f32) {
        let size = side.at(width, DOOR_CLEAR_M * 2.0);
        self.keep.push(Bounds::around(place, size));
    }

    /// A window's filling, `width` along `side` and `t` thick: a sill, and
    /// over it what is left of its pane or the boards nailed across it.
    fn window(&mut self, style: WindowStyle, at: Vec2, (side, width, t): (Side, f32, f32)) {
        let f = self.fixtures;
        let (sill, low, boards_m) = (&f.sill, f.heights.low_m, f.heights.boards_m);
        let layer = |t: f32| Bounds::around(at, side.at(width, t));
        let b = layer(t);
        self.solid.push(b);
        self.put(b, (0.0, low), sill, Form::Solid);
        match style {
            WindowStyle::Sill => {}
            WindowStyle::Broken => {
                let m = &f.shards;
                self.put(
                    layer(m.thick_m),
                    (low, low + 0.12),
                    &m.material,
                    Form::Solid,
                );
            }
            WindowStyle::Boarded => {
                let m = &f.boards;
                self.put(layer(m.thick_m), (low, boards_m), &m.material, Form::Solid);
            }
        }
    }

    /// A door style drawn from the theme's, and its width.
    pub fn door(&mut self) -> (f32, Fill) {
        let style = self
            .dice
            .by_weight(self.theme.doors.iter().copied())
            .unwrap_or(DoorStyle::Hinged);
        (door_width(style), Fill::Door(style))
    }

    /// The theme's outer and inner walls, drawn.
    pub fn outer_wall(&mut self) -> Option<Wall> {
        let walls = self.theme.outer.iter().map(|w| (w, w.weight));
        self.dice.by_weight(walls).cloned()
    }

    pub fn inner_wall(&mut self) -> Option<Wall> {
        let walls = self.theme.inner.iter().map(|w| (w, w.weight));
        self.dice.by_weight(walls).cloned()
    }

    /// A gap's middle along `side` of `room`, a width in from its corners,
    /// clear of `gaps`; none if it does not fit.
    pub fn gap_on(&mut self, room: Bounds, side: Side, width: f32, gaps: &[Gap]) -> Option<f32> {
        let (from, to) = side.span(room);
        let (low, high) = (from + 0.6 + width * 0.5, to - 0.6 - width * 0.5);
        if low > high {
            return None;
        }
        (0..TRIES).map(|_| self.dice.between(low, high)).find(|&m| {
            gaps.iter()
                .all(|&(o, w, _)| (o - m).abs() > (w + width) * 0.5 + 0.4)
        })
    }

    /// Windows, drawn for the theme, in the wall on `side` of the building
    /// `outer`, only where `rooms` meet it.
    pub fn windows_on(
        &mut self,
        (outer, rooms): (Bounds, &[Bounds]),
        side: Side,
        gaps: &mut Vec<Gap>,
    ) {
        let t = self.theme;
        for _ in 0..self.dice.count(t.windows_per_wall) {
            let Some(style) = self.dice.by_weight(t.windows.iter().copied()) else {
                return;
            };
            let on = rooms_on(rooms, outer, side);
            let Some(room) = self.dice.pick(&on).copied() else {
                return;
            };
            if let Some(m) = self.gap_on(room, side, t.window_m, gaps) {
                gaps.push((m, t.window_m, Fill::Window(style)));
            }
        }
    }

    /// Build the same openings as an interior wall, but carry the shell
    /// over them. As in Cathedra's roof_of, a long front is a row of
    /// gables, not one enormous triangle. Leave the plan open from above.
    pub(super) fn facade(&mut self, w: &Wall, from: Vec2, to: Vec2, gaps: Vec<Gap>) {
        let end = (from.x - to.x).abs() < 1e-3;
        let side = if end { Side::West } else { Side::South };
        let axis = side.at(1.0, 0.0);
        let a = from.min(to).dot(axis);
        let length = (to - from).length();
        let line = from.dot(side.at(0.0, 1.0));
        let section = |at, width, depth| Bounds::around(side.at(at, line), side.at(width, depth));
        let h = self.height(&w.build);
        let t = w.thick_m.max(0.16);
        let masonry = material(&w.build);
        let lintel = self.fixtures.heights.boards_m;
        if length < 0.5 || h <= lintel {
            self.wall(w, from, to, gaps);
            return;
        }
        for &(centre, width, fill) in &gaps {
            let head = if matches!(fill, Fill::Open) {
                h
            } else {
                lintel
            };
            // Projecting hoods and a shadow line under the cornice. Nothing
            // intrudes into a door's swing or the navigation head band.
            self.put(
                section(centre, width + 0.32, t + 0.24),
                (head, head + 0.12),
                "concrete",
                Form::Solid,
            );
            if head + 0.12 < h {
                self.put(
                    section(centre, width, t),
                    (head + 0.12, h),
                    masonry,
                    Form::Solid,
                );
            }
            if matches!(fill, Fill::Window(_)) {
                let sill = self.fixtures.heights.low_m;
                self.put(
                    section(centre, width + 0.1, t + 0.16),
                    (sill - 0.08, sill),
                    "concrete",
                    Form::Solid,
                );
            }
        }
        self.wall(w, from, to, gaps);
        let middle = a + length * 0.5;
        self.put(
            section(middle, length, t),
            (h, h + 0.32),
            masonry,
            Form::Solid,
        );
        self.put(
            section(middle, length + 0.16, t + 0.18),
            (h + 0.32, h + 0.44),
            "concrete",
            Form::Solid,
        );
        let eave = h + 0.44;
        if !end {
            self.put(
                section(middle, length + 0.24, t + 0.52),
                (eave, eave + 0.1),
                "wood",
                Form::Solid,
            );
            return;
        }
        let bays = (length / 8.0).ceil() as i32;
        let span = length / bays as f32;
        let courses = (span * 1.5).round().max(1.0) as i32;
        for bay in 0..bays {
            let centre = a + (bay as f32 + 0.5) * span;
            for row in 0..courses {
                let width = span * (1.0 - row as f32 / courses as f32);
                let z = eave + row as f32 * 0.125;
                self.put(
                    section(centre, width, t),
                    (z, z + 0.125),
                    masonry,
                    Form::Solid,
                );
                for sign in [-1.0, 1.0] {
                    let edge = centre + sign * width * 0.5;
                    self.put(
                        section(edge, span / courses as f32 * 0.5 + 0.08, t + 0.24),
                        (z, z + 0.125),
                        "wood",
                        Form::Solid,
                    );
                }
            }
        }
    }

    /// The four walls of `outer`, their gaps per side.
    pub fn shell(&mut self, outer: Bounds, w: &Wall, gaps: Gaps) {
        let t = w.thick_m * 0.5;
        let corners = [
            (outer.min, Vec2::new(outer.min.x, outer.max.y)),
            (Vec2::new(outer.max.x, outer.min.y), outer.max),
            (
                outer.min - Vec2::new(t, 0.0),
                Vec2::new(outer.max.x + t, outer.min.y),
            ),
            (
                Vec2::new(outer.min.x - t, outer.max.y),
                outer.max + Vec2::new(t, 0.0),
            ),
        ];
        for ((from, to), on) in corners.into_iter().zip(gaps) {
            self.facade(w, from, to, on);
        }
    }

    /// Cover from the theme's, `count` of it, scattered over `area`.
    pub fn scatter(&mut self, area: Bounds, count: u8) {
        for _ in 0..count {
            let covers = self.theme.cover.iter().map(|(c, w)| (c, *w));
            let Some(cover) = self.dice.by_weight(covers) else {
                return;
            };
            let flip = self.dice.chance(0.5);
            let size = match cover {
                Cover::Piece { size, .. } if flip => Vec2::new(size.1, size.0),
                Cover::Piece { size, .. } => Vec2::from(*size),
                Cover::Prop(kind) => {
                    let Some(prop) = self.fixtures.props.get(kind) else {
                        continue;
                    };
                    let s = Vec2::from(prop.shape.size_m());
                    if flip { Vec2::new(s.y, s.x) } else { s }
                }
            };
            let margin = 1.0 + size.max_element() * 0.5;
            let Some(at) = self.free_point(area, margin, size, 1.0) else {
                continue;
            };
            match cover {
                Cover::Piece { build, .. } => self.piece(build, at, size),
                Cover::Prop(kind) => {
                    let _ = self.prop(kind, at, u8::from(flip));
                }
            }
            // Behind what was just put, a place to stand.
            self.spots.push(Spot {
                at: at + Vec2::new(size.x * 0.5 + 0.7, 0.0),
                looks: Vec2::new(self.bounds.min.x - 10.0, at.y),
            });
        }
    }

    /// `room` furnished as `role` says, with coherent furniture clusters plus
    /// the theme's room pieces.
    pub fn furnish(&mut self, room: Bounds, role: &str) {
        // Place one coherent cluster first so rooms feel purposefully laid out
        // while keeping `keep` (door clearance >= 1.3 m) strictly respected.
        match role {
            "office" => {
                let _ = self.cluster_office(room);
            }
            "living" => {
                let _ = self.cluster_living(room);
            }
            "kitchen" => {
                let _ = self.cluster_dining(room);
            }
            "barn" | "hut" => {
                let _ = self.cluster_storage(room.grown(-0.3));
            }
            _ => {}
        }
        let t = self.theme;
        let Some(list) = t.furniture.get(role) else {
            return;
        };
        for f in list {
            for _ in 0..self.dice.count(f.count) {
                if f.wall {
                    self.against_wall(&f.prop, room);
                } else {
                    let turn = self.dice.count((0, 3));
                    self.prop_in(&f.prop, room.grown(-0.3), 0.55, turn);
                }
            }
        }
    }

    /// A prop against one of the walls of `room`, back to it.
    fn against_wall(&mut self, kind: &str, room: Bounds) -> bool {
        let inner = room.grown(-0.08);
        for _ in 0..TRIES {
            let Some(&side) = self.dice.pick(&Side::ALL) else {
                return false;
            };
            let turn = side.back_turn();
            let Some(size) = self.footprint(kind, turn) else {
                return false;
            };
            let (w, d) = if side.upright() {
                (size.y, size.x)
            } else {
                (size.x, size.y)
            };
            let (from, to) = side.span(inner);
            let along = self.dice.between(from + w * 0.5, to - w * 0.5);
            let line = side.line(inner)
                - if side.out().x + side.out().y > 0.0 {
                    d * 0.5
                } else {
                    -d * 0.5
                };
            let at = side.at(along, line);
            let b = Bounds::around(at, size);
            if inner.contains(b.min) && inner.contains(b.max) && self.fits(b.grown(0.05)) {
                return self.prop(kind, at, turn).is_some();
            }
        }
        false
    }

    /// `room` made a room of `role`: floored, furnished, its spots found.
    pub fn room(&mut self, room: Bounds, role: &str) {
        self.floor(room);
        self.furnish(room, role);
        self.room_spots(room);
    }

    /// Spots in `room`: the corner farthest from its doorways, looking at
    /// the nearest of them, and its middle.
    pub fn room_spots(&mut self, room: Bounds) {
        let near: Vec<Vec2> = self
            .out
            .doorways
            .iter()
            .map(|d| d.at)
            .filter(|&d| room.grown(0.6).contains(d))
            .collect();
        let inset = room.grown(-0.7);
        let corners = [
            inset.min,
            inset.max,
            Vec2::new(inset.min.x, inset.max.y),
            Vec2::new(inset.max.x, inset.min.y),
        ];
        let door = near.first().copied().unwrap_or_else(|| room.centre());
        let score = |c: Vec2| near.iter().map(|d| d.distance(c)).fold(0.0, f32::max);
        let far = corners
            .iter()
            .copied()
            .max_by(|a, b| score(*a).total_cmp(&score(*b)))
            .unwrap_or(door);
        self.spots.push(Spot {
            at: far,
            looks: door,
        });
        self.spots.push(Spot {
            at: room.centre(),
            looks: door,
        });
    }

    /// Whether a body walking from the way in reaches every one of `points`.
    pub fn reaches(&self, points: &[Vec2]) -> bool {
        let grid = Grid::new(&self.solid, self.bounds.grown(4.0));
        grid.flood(self.entry)
            .is_some_and(|reach| points.iter().all(|p| grid.has(&reach, *p)))
    }

    /// The site as laid, the way in and the spots a body can reach from
    /// it kept; none if the way in is enclosed or too few are left.
    pub fn reached(&mut self, theme: &str) -> Option<Site> {
        let field = self.bounds.grown(4.0);
        let grid = Grid::new(&self.solid, field);
        let reach = grid.flood(self.entry)?;
        let spots: Vec<Spot> = self
            .spots
            .iter()
            .copied()
            .filter(|s| self.bounds.contains(s.at) && grid.has(&reach, s.at))
            .collect();
        let beats: Vec<(Vec2, Vec2)> = self
            .beats
            .iter()
            .copied()
            .filter(|(a, b)| grid.has(&reach, *a) && grid.has(&reach, *b))
            .collect();
        let mut entries = Vec::new();
        if grid.has(&reach, self.entry) {
            entries.push(self.entry);
        }
        for &e in &self.entries {
            if grid.has(&reach, e) && entries.iter().all(|prev| prev.distance(e) > 1.0) {
                entries.push(e);
            }
        }
        (spots.len() >= 2 && entries.len() >= 2).then(|| Site {
            bounds: self.bounds,
            entry: self.entry,
            entries,
            theme: theme.to_owned(),
            spots,
            beats,
        })
    }
}

/// A door's width (m) by its style.
pub fn door_width(style: DoorStyle) -> f32 {
    if style == DoorStyle::Double { 1.9 } else { 1.0 }
}

/// Those of `rooms` that meet the wall on `side` of `outer`.
pub fn rooms_on(rooms: &[Bounds], outer: Bounds, side: Side) -> Vec<Bounds> {
    rooms
        .iter()
        .copied()
        .filter(|r| (side.line(*r) - side.line(outer)).abs() < 0.01)
        .collect()
}

/// A flat grid of what a body can stand in over `field`: a cell is solid
/// if its middle is within a body's half breadth of something solid.
struct Grid {
    field: Bounds,
    cols: usize,
    rows: usize,
    solid: Vec<bool>,
}

impl Grid {
    fn new(solid: &[Bounds], field: Bounds) -> Self {
        let size = field.size();
        let (cols, rows) = (
            (size.x / CELL_M).ceil() as usize + 1,
            (size.y / CELL_M).ceil() as usize + 1,
        );
        let mut cells = vec![false; cols * rows];
        for b in solid {
            let grown = b.grown(BODY_M);
            let lo = ((grown.min - field.min) / CELL_M).floor();
            let hi = ((grown.max - field.min) / CELL_M).ceil();
            let (x0, y0) = (lo.x.max(0.0) as usize, lo.y.max(0.0) as usize);
            let (x1, y1) = (hi.x.max(0.0) as usize, hi.y.max(0.0) as usize);
            for y in y0..y1.min(rows) {
                for x in x0..x1.min(cols) {
                    let c = field.min + Vec2::new(x as f32, y as f32) * CELL_M;
                    if grown.contains(c)
                        && let Some(s) = cells.get_mut(y * cols + x)
                    {
                        *s = true;
                    }
                }
            }
        }
        Self {
            field,
            cols,
            rows,
            solid: cells,
        }
    }

    fn cell(&self, p: Vec2) -> Option<(usize, usize)> {
        let d = (p - self.field.min) / CELL_M;
        if d.x < 0.0 || d.y < 0.0 {
            return None;
        }
        let (x, y) = (d.x.round() as usize, d.y.round() as usize);
        (x < self.cols && y < self.rows).then_some((x, y))
    }

    fn flood(&self, from: Vec2) -> Option<Vec<bool>> {
        let (cx, cy) = self.cell(from)?;
        let mut seen = vec![false; self.cols * self.rows];
        let mut stack = vec![(cx, cy)];
        while let Some((x, y)) = stack.pop() {
            let i = y * self.cols + x;
            if seen.get(i).copied().unwrap_or(true) || self.solid.get(i).copied().unwrap_or(true) {
                continue;
            }
            if let Some(s) = seen.get_mut(i) {
                *s = true;
            }
            if x > 0 {
                stack.push((x - 1, y));
            }
            if y > 0 {
                stack.push((x, y - 1));
            }
            if x + 1 < self.cols {
                stack.push((x + 1, y));
            }
            if y + 1 < self.rows {
                stack.push((x, y + 1));
            }
        }
        seen.iter().any(|s| *s).then_some(seen)
    }

    fn has(&self, reach: &[bool], p: Vec2) -> bool {
        self.cell(p)
            .is_some_and(|(x, y)| reach.get(y * self.cols + x).copied().unwrap_or(false))
    }
}

/// Whether every one of `ways` is reached from `start` over the field,
/// past `solid`.
pub fn all_reached(solid: &[Bounds], half: Vec2, start: Vec2, ways: &[Vec2]) -> bool {
    let field = Bounds {
        min: -half,
        max: half,
    };
    let grid = Grid::new(solid, field);
    grid.flood(start)
        .is_some_and(|reach| ways.iter().all(|w| grid.has(&reach, *w)))
}
