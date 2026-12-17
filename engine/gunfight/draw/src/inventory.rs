//! The inventory (Tab): the player's kit, the gun's parts, and what lies in
//! reach (cupboards, the floor at the feet, a body to loot), as places on the
//! interface's grid. It holds no item rules and no item state: every frame
//! it is laid out again from the world, and every change it wants is an
//! item move (`gunfight_sim::items::Move`) planned by `gunfight_sim::items::plan` (the
//! verdict and its reason shown before the release) and carried out by the
//! hands as the player's `Act::Move`, in the hand's own time.
//!
//! It does not pause: the world steps on, the keys still walk, and the
//! mouse belongs to the screen (no aim, no trigger). Moves take the hand's
//! time and the game is a fight: looting under fire costs what it costs.
//!
//! The mouse: drag an item by its picture onto a place (a slot, a pouch's
//! cells, a gun's socket or feed, the floor); R turns it while dragging;
//! Esc lets it go. A right click takes what is not yours into your kit, or
//! lets what is yours fall at your feet. A click on a gun shows its parts.
//! Over an item, X unloads it (a magazine's rounds into the kit as heaps)
//! and Z splits half its heap off. A panel taller than the screen (a big
//! kit on a 720-line screen) scrolls under the wheel, a bar at its edge.

use glam::{Vec2, vec2};

use crate::Quad;
use gunfight_sim::{
    Act, ItemId, PersonId, World,
    items::{self, Move, Place, To, Wear},
};

use crate::layout_ui::{DIM, GRID, INK, LINE, MARGIN, RED, SHADE, inside, snap, words};

#[derive(Default)]
pub struct Gestures {
    pub grab: bool,
    pub held: bool,
    pub turn: bool,
    pub take: bool,
    pub unload: bool,
    pub split: bool,
}

/// A grid cell of a compartment, and an item's footprint cell (pixels).
const CELL: f32 = 10.0 * GRID;
/// The empty slot's box when nothing tells its size (cells): a gun's sling,
/// the hands.
const LONG_SLOT: (u8, u8) = (4, 2);
const PART_SLOT: (u8, u8) = (3, 1);
/// The space between boxes, and a panel's padding (pixels).
const GAP: f32 = 4.0 * GRID;
const PAD: f32 = 6.0 * GRID;
/// How far the pointer may wander between press and release for a click
/// (pixels).
const CLICK_PX: f32 = 6.0;
/// How long a refusal stays said (steps).
const SAID_STEPS: u64 = 180;
/// How far a wheel notch scrolls a panel (pixels).
const NOTCH_PX: f32 = 3.0 * LINE;
const BAR: [f32; 4] = [1.0, 1.0, 1.0, 0.3];

const VEIL: [f32; 4] = [0.0, 0.0, 0.0, 0.35];
const PANEL: [f32; 4] = [0.0, 0.0, 0.0, 0.8];
const WELL: [f32; 4] = [1.0, 1.0, 1.0, 0.06];
const HOVER: [f32; 4] = [1.0, 1.0, 1.0, 0.14];
const YES: [f32; 4] = [0.3, 0.75, 0.35, 0.55];
const NO: [f32; 4] = [0.85, 0.2, 0.15, 0.55];

/// An item being dragged: where on its picture it was taken (pixels from
/// its top left), whether it is turned, and where the press began.
#[derive(Debug, Clone, Copy)]
struct Drag {
    item: ItemId,
    grab: Vec2,
    turned: bool,
    from: Vec2,
}

#[derive(Debug, Default)]
pub struct Inventory {
    pub open: bool,
    drag: Option<Drag>,
    /// The gun clicked to show its parts (none: the one in the hands, or
    /// the first slung).
    gun: Option<ItemId>,
    /// The moves asked, each handed to the hands once they are free (a new
    /// one never takes over from one asked before it).
    moves: std::collections::VecDeque<Act>,
    /// The last refusal, and the step it was said at.
    said: Option<(&'static str, u64)>,
    /// How far each panel (kit, gun, near) is scrolled down (pixels; held
    /// to what it overflows by when laid out).
    scroll: [f32; 3],
}

/// An item's picture as laid out: taken by a drag or a click.
#[derive(Debug, Clone, Copy)]
struct Tile {
    item: ItemId,
    at: Vec2,
    size: Vec2,
    turned: bool,
}

/// A place an item can be dropped.
#[derive(Debug, Clone, Copy)]
struct Spot {
    at: Vec2,
    size: Vec2,
    to: Dest,
}

#[derive(Debug, Clone, Copy)]
enum Dest {
    /// A place with no cell to choose.
    To(To),
    /// A compartment's grid: the cell is where the dragged picture's top
    /// left lies.
    Grid { owner: ItemId, compartment: u8 },
}

/// A panel as laid out: where it is, and how far its content runs past
/// its foot (pixels; 0: it fits).
#[derive(Debug, Clone, Copy)]
struct Panel {
    at: Vec2,
    size: Vec2,
    overflow: f32,
}

/// One frame's layout: the pictures, the places, the panels, and the
/// quads.
#[derive(Default)]
struct Layout {
    tiles: Vec<Tile>,
    spots: Vec<Spot>,
    panels: Vec<Panel>,
    quads: Vec<Quad>,
}

impl Layout {
    /// Whether `p` is on a panel: nothing is taken or dropped off them (a
    /// scrolled panel's places run on past its edges, unseen).
    fn on_panel(&self, p: Vec2) -> bool {
        self.panels
            .iter()
            .any(|panel| inside(p, panel.at, panel.size))
    }

    fn tile_at(&self, p: Vec2) -> Option<Tile> {
        let mut tiles = self.tiles.iter().rev().filter(|_| self.on_panel(p));
        tiles.find(|t| inside(p, t.at, t.size)).copied()
    }

    fn spot_at(&self, p: Vec2) -> Option<Spot> {
        let mut spots = self.spots.iter().rev().filter(|_| self.on_panel(p));
        spots.find(|s| inside(p, s.at, s.size)).copied()
    }

    /// Where the layout stands: what a panel's content begins after.
    fn mark(&self) -> [usize; 3] {
        [self.quads.len(), self.tiles.len(), self.spots.len()]
    }

    /// The content laid since `mark` in the panel at `at` of `size`,
    /// scrolled down by `scroll` (held to what it overflows by), what is
    /// not wholly on the panel left off its picture, a bar at its right
    /// edge when it overflows.
    fn panel(&mut self, mark: [usize; 3], at: Vec2, size: Vec2, scroll: f32) {
        let [quads, tiles, spots] = mark;
        let foot = at.y + size.y;
        let content = self.quads.iter().skip(quads).map(|q| q.at.y + q.size.y);
        let overflow = (content.fold(at.y, f32::max) + PAD - foot).max(0.0);
        let up = vec2(0.0, snap(Vec2::splat(scroll.clamp(0.0, overflow))).y);
        let shown = |top: Vec2, tall: Vec2| top.y >= at.y && top.y + tall.y <= foot;
        let laid = self.quads.split_off(quads.min(self.quads.len()));
        let laid = laid.into_iter().map(|q| Quad { at: q.at - up, ..q });
        self.quads.extend(laid.filter(|q| shown(q.at, q.size)));
        let laid = self.tiles.split_off(tiles.min(self.tiles.len()));
        let laid = laid.into_iter().map(|t| Tile { at: t.at - up, ..t });
        self.tiles.extend(laid.filter(|t| shown(t.at, t.size)));
        for s in self.spots.iter_mut().skip(spots) {
            s.at -= up;
        }
        if overflow > 0.0 {
            let track = size.y - 2.0 * GRID;
            let thumb = (track * size.y / (size.y + overflow)).max(LINE).min(track);
            let down = (track - thumb) * up.y / overflow;
            let x = at.x + size.x - 2.0 * GRID;
            self.rect(snap(vec2(x, at.y + GRID + down)), vec2(GRID, thumb), BAR);
        }
        self.panels.push(Panel { at, size, overflow });
    }

    fn rect(&mut self, at: Vec2, size: Vec2, colour: [f32; 4]) {
        self.quads.push(Quad::rect(at, size, colour));
    }

    fn words(&mut self, at: Vec2, colour: [f32; 4], line: &str) {
        words(&mut self.quads, at, 1.0, colour, line);
    }
}

impl Inventory {
    /// Tab: open or shut; shut, what was asked and not yet begun is let go.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.drag = None;
        self.moves.clear();
    }

    /// Esc: the drag let go if there is one, else the inventory shut.
    pub fn escape(&mut self) {
        if self.drag.take().is_none() {
            self.open = false;
            self.moves.clear();
        }
    }

    /// The next move asked, once the hands are free (`busy`: at a task, or
    /// one waiting).
    pub fn act(&mut self, busy: bool) -> Option<Act> {
        if busy { None } else { self.moves.pop_front() }
    }

    /// The mouse read against this frame's layout: a drag begun, turned or
    /// let go (a move planned, and asked of the hands if it may be); a
    /// right click's quick move; a click on a gun.
    /// (`cursor` and `size` on the interface's picture.)
    pub fn input(&mut self, world: &World, input: Gestures, cursor: Option<Vec2>, size: [u32; 2]) {
        let (Some(player), Some(cursor)) = (world.player, cursor) else {
            return;
        };
        if !self.open {
            return;
        }
        let layout = self.layout(world, player, size);
        let under = layout.tile_at(cursor);
        if self.drag.is_none()
            && input.grab
            && let Some(t) = under
        {
            self.drag = Some(Drag {
                item: t.item,
                grab: cursor - t.at,
                turned: t.turned,
                from: cursor,
            });
        }
        if let Some(drag) = &mut self.drag {
            if input.turn {
                drag.turned = !drag.turned;
            }
            if !input.held {
                let drag = *drag;
                self.drag = None;
                if cursor.distance(drag.from) < CLICK_PX {
                    self.click(world, drag.item);
                } else if let Some(m) = target(world, &layout, drag, cursor) {
                    self.ask(world, player, m);
                }
            }
        }
        if input.take
            && self.drag.is_none()
            && let Some(t) = under
        {
            let mine = world
                .items
                .get(t.item)
                .is_some_and(|i| items::carrier(&world.items, i.place) == Some(player));
            let to = if mine { To::Ground } else { To::Stow };
            self.ask(world, player, Move { item: t.item, to });
        }
        // The hovered item's own keys: its rounds out, half its heap off.
        for (pressed, to) in [(input.unload, To::Unload), (input.split, To::Half)] {
            if pressed
                && self.drag.is_none()
                && let Some(t) = under
            {
                self.ask(world, player, Move { item: t.item, to });
            }
        }
    }

    /// A click on an item: a gun's parts shown.
    fn click(&mut self, world: &World, item: ItemId) {
        let gun = world.def(item).and_then(|d| d.weapon());
        if gun.is_some() {
            self.gun = Some(item);
        }
    }

    /// `m` planned for `player`: asked of the hands if it may be, its
    /// refusal said if not.
    fn ask(&mut self, world: &World, player: PersonId, m: Move) {
        match items::plan(world, player, m) {
            Ok(_) => {
                self.moves.push_back(Act::Move(m));
                self.said = None;
            }
            Err(why) => self.said = Some((why.reason(), world.steps)),
        }
    }

    /// The inventory over the fight, the pointer's drag and its verdict.
    pub fn quads(&self, world: &World, cursor: Option<Vec2>, size: [u32; 2]) -> Vec<Quad> {
        let Some(player) = world.player.filter(|_| self.open) else {
            return Vec::new();
        };
        let mut layout = self.layout(world, player, size);
        let mut line = None;
        match (self.drag, cursor) {
            (Some(drag), Some(c)) => {
                line = Some(self.ghost(world, player, &mut layout, drag, c));
            }
            (None, Some(c)) => {
                if let Some(t) = layout.tile_at(c) {
                    layout.rect(t.at, t.size, HOVER);
                    line = Some((describe(world, t.item), INK));
                }
            }
            _ => {}
        }
        let said = self
            .said
            .filter(|(_, at)| world.steps.saturating_sub(*at) < SAID_STEPS);
        let line = line.or_else(|| said.map(|(why, _)| (why.to_uppercase(), RED)));
        if let Some((line, colour)) = line {
            let [w, h] = size.map(|v| v as f32);
            let y = h - MARGIN * GRID - LINE;
            layout.words(
                vec2((w - crate::text_width(&line, GRID)) / 2.0, y),
                colour,
                &line,
            );
        }
        layout.quads
    }

    /// The dragged item under the pointer, where it would land lit in the
    /// verdict's colour; the line saying what a release would do.
    fn ghost(
        &self,
        world: &World,
        player: PersonId,
        layout: &mut Layout,
        drag: Drag,
        cursor: Vec2,
    ) -> (String, [f32; 4]) {
        let plan = target(world, layout, drag, cursor).map(|m| (m, items::plan(world, player, m)));
        let def = world
            .items
            .get(drag.item)
            .and_then(|i| world.content.item(i.def));
        let (w, h) = def.map_or((1, 1), |d| items::lies(d, drag.turned));
        let size = vec2(f32::from(w), f32::from(h)) * CELL;
        let (at, colour, line) = match &plan {
            Some((m, Ok(_))) => (
                landing(layout, *m, cursor - drag.grab),
                YES,
                (verb(m.to).to_owned(), INK),
            ),
            Some((m, Err(why))) => (
                landing(layout, *m, cursor - drag.grab),
                NO,
                (why.reason().to_uppercase(), RED),
            ),
            None => (
                cursor - drag.grab,
                WELL,
                ("RELEASE OVER NOTHING TO PUT IT BACK".into(), DIM),
            ),
        };
        picture(world, layout, drag.item, cursor - drag.grab, size);
        layout.rect(snap(at), size, colour);
        line
    }

    /// The gun whose parts are shown.
    fn shown_gun(&self, world: &World, player: PersonId) -> Option<ItemId> {
        let is_gun = |g: ItemId| world.def(g).and_then(|d| d.weapon()).is_some();
        let slung =
            || (0..3).find_map(|k| items::worn(&world.items, player, Wear::Slung(k)).next());
        self.gun
            .filter(|g| is_gun(*g))
            .or_else(|| items::in_hands(&world.items, player).filter(|g| is_gun(*g)))
            .or_else(slung)
    }

    /// Everything laid out for a picture of `size`: the world veiled, the
    /// player's kit on the left, the gun's parts in the middle, the floor
    /// and a body in reach on the right.
    fn layout(&self, world: &World, player: PersonId, size: [u32; 2]) -> Layout {
        let mut l = Layout::default();
        let [w, h] = size.map(|v| v as f32);
        l.rect(Vec2::ZERO, vec2(w, h), VEIL);
        let edge = MARGIN * GRID;
        let top = edge + 2.0 * LINE;
        let bottom = h - MARGIN * GRID - 2.0 * LINE;
        let inner = w - 2.0 * edge - 2.0 * GAP;
        let widths = [inner * 0.37, inner * 0.26, inner * 0.37];
        let mut x = edge;
        let mut columns = [Vec2::ZERO; 3];
        for (c, width) in columns.iter_mut().zip(widths) {
            *c = vec2(snap(Vec2::splat(x)).x, width);
            x += width + GAP;
        }
        for c in columns {
            l.rect(vec2(c.x, top), vec2(c.y, bottom - top), PANEL);
        }
        let reach = items::reach(world, player);
        let gun = self.shown_gun(world, player);
        for (i, (c, scroll)) in columns.into_iter().zip(self.scroll).enumerate() {
            let mark = l.mark();
            let mut flow = Flow::new(c.x + PAD, c.x + c.y - PAD, top + PAD);
            match i {
                0 => person(world, &mut l, &mut flow, player, true),
                1 => parts(world, &mut l, &mut flow, gun),
                _ => {
                    for &owner in &reach.fixtures {
                        if let Some(def) = world.def(owner) && let Some(c) = def.container() {
                            flow.title(&mut l, &def.name.to_uppercase());
                            for (n, room) in (0u8..).zip(&c.compartments) {
                                grid(world, &mut l, &mut flow, "", (owner, n), (room.w, room.h));
                            }
                            flow.wrap();
                        }
                    }
                    floor(world, &mut l, &mut flow, &reach.ground, c.x, bottom);
                    if let Some(body) = body_to_search(world, &reach) {
                        flow.title(&mut l, "BODY");
                        person(world, &mut l, &mut flow, body, false);
                    }
                }
            }
            l.panel(mark, vec2(c.x, top), vec2(c.y, bottom - top), scroll);
        }
        l
    }

    /// `lines` of the wheel (up is positive) over the picture of `size`
    /// at `cursor`: the panel under it scrolled, if it overflows. Whether
    /// the wheel was the inventory's (open, over a panel that scrolls).
    pub fn scroll(&mut self, world: &World, lines: f32, cursor: Vec2, size: [u32; 2]) -> bool {
        let Some(player) = world.player.filter(|_| self.open) else {
            return false;
        };
        let layout = self.layout(world, player, size);
        let under = layout
            .panels
            .iter()
            .zip(&mut self.scroll)
            .find(|(p, _)| inside(cursor, p.at, p.size) && p.overflow > 0.0);
        let Some((panel, scroll)) = under else {
            return false;
        };
        *scroll = (*scroll - lines * NOTCH_PX).clamp(0.0, panel.overflow);
        true
    }
}

/// Where the pointer is and what a release there would ask: the place
/// under it, the cell under the dragged picture's top left for a grid.
fn target(world: &World, layout: &Layout, drag: Drag, cursor: Vec2) -> Option<Move> {
    let spot = layout.spot_at(cursor)?;
    let to = match spot.to {
        Dest::To(to) => to,
        Dest::Grid { owner, compartment } => {
            let corner = ((cursor - drag.grab - spot.at) / CELL)
                .round()
                .max(Vec2::ZERO);
            let cell = [corner.x.min(255.0) as u8, corner.y.min(255.0) as u8];
            To::Grid {
                owner,
                compartment,
                cell,
                turned: drag.turned,
            }
        }
    };
    world.items.get(drag.item)?;
    Some(Move {
        item: drag.item,
        to,
    })
}

/// Where the ghost is drawn for `m`: on the grid cell it names, else at
/// the place's own box (`free`: the dragged picture's corner, for a place
/// with no box of its size).
fn landing(layout: &Layout, m: Move, free: Vec2) -> Vec2 {
    match m.to {
        To::Grid { owner, compartment, cell, .. } => layout
            .spots
            .iter()
            .find(|s| {
                matches!(s.to, Dest::Grid { owner: o, compartment: c } if o == owner && c == compartment)
            })
            .map_or(free, |s| s.at + vec2(f32::from(cell[0]), f32::from(cell[1])) * CELL),
        _ => free,
    }
}

/// What a release does, said before it.
fn verb(to: To) -> &'static str {
    match to {
        To::Hands => "RELEASE TO TAKE IT IN HAND",
        To::Worn(Wear::Slung(_)) => "RELEASE TO SLING IT",
        To::Worn(_) => "RELEASE TO PUT IT ON",
        To::Grid { .. } | To::Into(_) | To::Stow => "RELEASE TO STOW IT",
        To::Mounted { .. } => "RELEASE TO FIT IT",
        To::Fed(_) => "RELEASE TO SEAT IT",
        To::Ground => "RELEASE TO LET IT FALL",
        To::Unload => "RELEASE TO UNLOAD IT",
        To::Half => "RELEASE TO SPLIT IT",
    }
}

/// Boxes laid left to right, wrapped at the column's edge.
struct Flow {
    left: f32,
    right: f32,
    x: f32,
    y: f32,
    /// The tallest box on the row so far.
    row: f32,
}

impl Flow {
    fn new(left: f32, right: f32, top: f32) -> Self {
        Self {
            left,
            right,
            x: left,
            y: top,
            row: 0.0,
        }
    }

    /// A box of `size` with `label` over it: its top left.
    fn place(&mut self, l: &mut Layout, label: &str, size: Vec2) -> Vec2 {
        let room = (self.right - self.left).max(CELL);
        // The label whole, as wide as the column allows (its box beside the
        // next a label's width apart).
        let most = ((room / (6.0 * GRID)) as usize).max(1);
        let label: String = label.to_uppercase().chars().take(most).collect();
        let wide = size.x.max(crate::text_width(&label, GRID)).min(room);
        if self.x > self.left && self.x + wide > self.right {
            self.wrap();
        }
        let at = snap(vec2(self.x, self.y));
        if !label.is_empty() {
            l.words(at, DIM, &label);
        }
        let boxed = at + vec2(0.0, LINE);
        self.x += wide + GAP;
        self.row = self.row.max(LINE + size.y);
        boxed
    }

    fn wrap(&mut self) {
        self.x = self.left;
        self.y += self.row + GAP;
        self.row = 0.0;
    }

    /// A heading on a line of its own.
    fn title(&mut self, l: &mut Layout, title: &str) {
        if self.row > 0.0 {
            self.wrap();
        }
        l.words(snap(vec2(self.left, self.y)), INK, title);
        self.y += LINE + GRID;
    }
}

/// A slot's box (cells): its item's footprint, else `empty`.
fn boxed(world: &World, item: Option<ItemId>, empty: (u8, u8)) -> Vec2 {
    let (w, h) = item
        .and_then(|i| items::footprint(world, i))
        .unwrap_or(empty);
    vec2(f32::from(w), f32::from(h)) * CELL
}

/// A slot: its well, the item in it as a picture, a drop place if `to`.
fn slot(
    world: &World,
    l: &mut Layout,
    flow: &mut Flow,
    label: &str,
    item: Option<ItemId>,
    (empty, to): ((u8, u8), Option<To>),
) {
    let size = boxed(world, item, empty);
    let at = flow.place(l, label, size);
    well(world, l, (at, size), item, to);
}

/// A well at `at` of `size`: the item in it as a picture to take, a drop
/// place if `to`.
fn well(
    world: &World,
    l: &mut Layout,
    (at, size): (Vec2, Vec2),
    item: Option<ItemId>,
    to: Option<To>,
) {
    l.rect(at, size, WELL);
    if let Some(item) = item {
        picture(world, l, item, at, size);
        let turned = false;
        l.tiles.push(Tile {
            item,
            at,
            size,
            turned,
        });
    }
    let to = to.map(Dest::To);
    l.spots.extend(to.map(|to| Spot { at, size, to }));
}

/// The first reachable body still carrying a kit, in reach order. Nested
/// items always have a root in the hands or on the body.
pub fn body_to_search(world: &World, reach: &items::Reach) -> Option<PersonId> {
    reach.bodies.iter().copied().find(|&body| {
        world.items.iter().any(|(_, item)| {
            matches!(item.place, Place::Hands(person) | Place::Worn { person, .. } if person == body)
        })
    })
}

/// A person's kit: the hands, the slung guns, and each thing worn with
/// what it holds (a container's compartments, a carrier's plates). The
/// player's own places take drops; a body's only into its containers.
fn person(world: &World, l: &mut Layout, flow: &mut Flow, who: PersonId, mine: bool) {
    if mine {
        flow.title(l, "KIT");
    }
    let hands = items::in_hands(&world.items, who);
    slot(
        world,
        l,
        flow,
        "hands",
        hands,
        (LONG_SLOT, mine.then_some(To::Hands)),
    );
    for k in 0..3u8 {
        let gun = items::worn(&world.items, who, Wear::Slung(k)).next();
        let to = mine.then_some(To::Worn(Wear::Slung(k)));
        // A sling with nothing on it may still be the held gun's (the rule
        // a drop there is refused by, `ops::slot_holder`): named so, not
        // drawn as free, and with no second picture of the gun.
        let kept = gun.is_none() && items::ops::slot_holder(world, who, k).is_some();
        let label = if kept {
            format!("sling {}: held", k + 1)
        } else {
            format!("sling {}", k + 1)
        };
        slot(
            world,
            l,
            flow,
            &label,
            gun,
            (LONG_SLOT, to),
        );
    }
    flow.wrap();
    // What holds nothing (clothes, boots, a helmet, an armband) first, its
    // names laid in rows (the player's own taking a drop: put on); then each
    // thing with room or sockets, its name on a line of its own over them.
    let dressed: Vec<(ItemId, &gunfight_sim::ItemDef)> =
        items::worn(&world.items, who, Wear::Dressed)
            .filter_map(|i| Some((i, world.def(i)?)))
            .collect();
    let holds = |(i, d): &(ItemId, &gunfight_sim::ItemDef)| {
        d.container().is_some() || !items::sockets(world, *i).is_empty()
    };
    let first = l.tiles.len();
    for (item, def) in dressed.iter().filter(|d| !holds(d)) {
        named(l, flow, *item, &def.name, true);
    }
    // The armbands, each saying the arm it is round.
    for (id, item) in world.items.iter() {
        let Place::Worn {
            person,
            on: Wear::Band(part),
        } = item.place
        else {
            continue;
        };
        let Some(def) = world.content.item(item.def).filter(|_| person == who) else {
            continue;
        };
        use gunfight_sim::body::Part;
        let limb = match part {
            Part::UpperArmR => "right arm",
            Part::ThighL => "left leg",
            Part::ThighR => "right leg",
            _ => "left arm",
        };
        named(l, flow, id, &format!("{} ({limb})", def.name), true);
    }
    if mine {
        let put_on = l.tiles.iter().skip(first).map(|t| Spot {
            at: t.at,
            size: t.size,
            to: Dest::To(To::Worn(Wear::Dressed)),
        });
        let put_on: Vec<Spot> = put_on.collect();
        l.spots.extend(put_on);
    }
    for (item, def) in dressed.iter().filter(|d| holds(d)) {
        named(l, flow, *item, &def.name, false);
        if let Some(c) = def.container() {
            let named = c.compartments.len() > 1;
            for (n, room) in (0u8..).zip(&c.compartments) {
                let label = if named { room.name.as_str() } else { "" };
                grid(world, l, flow, label, (*item, n), (room.w, room.h));
            }
        }
        sockets(world, l, flow, *item, false);
        flow.wrap();
    }
    if flow.row > 0.0 {
        flow.wrap();
    }
    if mine {
        // Dropped on this well, a thing is put on: its words inside it.
        let at = vec2(flow.left, flow.y);
        let size = vec2(flow.right - flow.left, LINE);
        l.rect(at, size, WELL);
        l.words(at + Vec2::splat(GRID), DIM, "DROP HERE TO PUT ON");
        l.spots.push(Spot {
            at,
            size,
            to: Dest::To(To::Worn(Wear::Dressed)),
        });
        flow.y += size.y + GAP;
    }
}

/// A thing worn, as its name: taken by its name. On a line of its own, or
/// `inline`, the next in a row of names (wrapped at the column's edge).
fn named(l: &mut Layout, flow: &mut Flow, item: ItemId, name: &str, inline: bool) {
    let name = name.to_uppercase();
    let size = vec2(crate::text_width(&name, GRID) + 2.0 * GRID, LINE);
    if flow.row > 0.0 && (!inline || flow.x + size.x > flow.right) {
        flow.wrap();
    }
    let at = snap(vec2(flow.x, flow.y) + Vec2::splat(GRID));
    l.rect(at - Vec2::splat(GRID), size, WELL);
    l.words(at, INK, &name);
    l.tiles.push(Tile {
        item,
        at: at - Vec2::splat(GRID),
        size,
        turned: false,
    });
    if inline {
        flow.x += size.x + GAP;
        flow.row = flow.row.max(LINE);
    } else {
        flow.y += LINE + GRID;
    }
}

/// A compartment's grid of `w` by `h` cells, and the items in it.
fn grid(
    world: &World,
    l: &mut Layout,
    flow: &mut Flow,
    label: &str,
    (owner, compartment): (ItemId, u8),
    (w, h): (u8, u8),
) {
    let size = vec2(f32::from(w), f32::from(h)) * CELL;
    let at = flow.place(l, label, size);
    for y in 0..h {
        for x in 0..w {
            let cell = at + vec2(f32::from(x), f32::from(y)) * CELL;
            l.rect(cell, Vec2::splat(CELL - GRID), WELL);
        }
    }
    l.spots.push(Spot {
        at,
        size,
        to: Dest::Grid { owner, compartment },
    });
    for (id, item) in world.items.iter() {
        let Place::Grid {
            owner: o,
            compartment: c,
            cell,
            turned,
        } = item.place
        else {
            continue;
        };
        if o != owner || c != compartment {
            continue;
        }
        let (fw, fh) = items::footprint(world, id).unwrap_or((1, 1));
        let tile = vec2(f32::from(fw), f32::from(fh)) * CELL;
        let corner = at + vec2(f32::from(cell[0]), f32::from(cell[1])) * CELL;
        picture(world, l, id, corner, tile);
        l.tiles.push(Tile {
            item: id,
            at: corner,
            size: tile,
            turned,
        });
    }
}

/// How deep parts on parts are shown (a rail on a handguard on a gun).
const PART_DEPTH: u8 = 3;

/// An item's sockets (a gun's, a part's, a carrier's plate slots), each a
/// slot holding what is mounted, taking a drop; then the sockets of each
/// part on them (a rail on a handguard). In `rows`, one a line: the slot,
/// then its name and the tag it takes beside it (a required one starred).
fn sockets(world: &World, l: &mut Layout, flow: &mut Flow, parent: ItemId, rows: bool) {
    let mut parents = vec![(parent, 0u8)];
    while let Some((parent, depth)) = parents.pop() {
        for s in items::sockets(world, parent) {
            let to = To::Mounted {
                parent,
                slot: s.slot,
            };
            // The data's ids said as words ("rail_top": "rail top").
            let takes = match &s.takes {
                items::Takes::Tag(tag) => tag.replace('_', " "),
                items::Takes::Plate => "plate".to_owned(),
            };
            let name = s.name.replace('_', " ");
            let name = if s.required { format!("{name}*") } else { name };
            if rows {
                if flow.row > 0.0 {
                    flow.wrap();
                }
                let indent = f32::from(depth) * 2.0 * CELL;
                let size = boxed(world, s.on, PART_SLOT);
                let at = snap(vec2(flow.left + indent, flow.y));
                well(world, l, (at, size), s.on, Some(to));
                let text = vec2(at.x + size.x.max(PART_SLOT.0 as f32 * CELL) + GAP, at.y);
                l.words(text, INK, &name.to_uppercase());
                l.words(text + vec2(0.0, LINE - 2.0 * GRID), DIM, &takes);
                flow.y += size.y.max(2.0 * LINE - 2.0 * GRID) + GAP;
            } else {
                slot(world, l, flow, &name, s.on, (PART_SLOT, Some(to)));
            }
            if let Some(on) = s.on.filter(|_| depth < PART_DEPTH) {
                parents.push((on, depth + 1));
            }
        }
    }
}

/// The gun shown: its name and picture, what its parts make of it, its
/// feed and its sockets.
fn parts(world: &World, l: &mut Layout, flow: &mut Flow, gun: Option<ItemId>) {
    flow.title(l, "GUN");
    let Some(gun) = gun else {
        flow.title(l, "no gun: click one");
        return;
    };
    let Some(def) = world.def(gun) else {
        return;
    };
    slot(world, l, flow, &def.name, Some(gun), ((1, 1), None));
    flow.wrap();
    if let Some(a) = gunfight_sim::weapon::assembly(world, gun) {
        let stats = [
            format!("BARREL {:.0} CM", a.barrel_length_m * 100.0),
            format!("RECOIL {:.0}%", a.gas_recoil * 100.0),
            format!("LENGTH {:.0} CM", a.hold.length_m * 100.0),
            if a.complete {
                String::new()
            } else {
                "MISSING A PART: IT WILL NOT FIRE".into()
            },
        ];
        for line in stats.iter().filter(|l| !l.is_empty()) {
            let colour = if a.complete { DIM } else { RED };
            l.words(snap(vec2(flow.left, flow.y)), colour, line);
            flow.y += LINE;
        }
        flow.y += GAP;
    }
    if def.weapon().is_some_and(|w| w.magazine_family.is_some()) {
        let fed = items::fed(&world.items, gun);
        slot(world, l, flow, "feed", fed, ((1, 2), Some(To::Fed(gun))));
        flow.wrap();
    }
    sockets(world, l, flow, gun, true);
}

/// What lies in reach on the ground, nearest first, laid out by
/// footprint; the whole panel below the heading takes a drop (let fall).
fn floor(world: &World, l: &mut Layout, flow: &mut Flow, lying: &[ItemId], x: f32, bottom: f32) {
    flow.title(l, "FLOOR");
    let at = vec2(x, flow.y);
    // Tall shelves can push the floor below the fold. Keep a full row
    // in the panel's measured content so there's always a drop target.
    let size = vec2(flow.right + PAD - x, (bottom - flow.y).max(CELL));
    l.rect(at, vec2(size.x, CELL), WELL);
    l.spots.push(Spot {
        at,
        size,
        to: Dest::To(To::Ground),
    });
    if lying.is_empty() {
        l.words(snap(vec2(flow.left, flow.y)), DIM, "NOTHING IN REACH");
        flow.y += CELL;
    }
    for &item in lying {
        slot(world, l, flow, "", Some(item), ((1, 1), None));
    }
    flow.wrap();
}

/// A material's tone (sRGB bytes) as the light the interface draws
/// (linear), by the curve the world draws it with.
fn light(tone: [u8; 3]) -> [f32; 3] {
    seed::num::linear(seed::num::hex(tone))
}

/// An item's picture in a box at `at` of `size`: its colour, a darker
/// edge, its short name where it fits, how many (a heap's count, a
/// magazine's rounds).
fn picture(world: &World, l: &mut Layout, item: ItemId, at: Vec2, size: Vec2) {
    let Some(it) = world.items.get(item) else {
        return;
    };
    let Some(def) = world.content.item(it.def) else {
        return;
    };
    let tone = |name: &str| {
        let id = world.content.materials.id(name)?;
        let [r, g, b] = *world
            .content
            .material(&world.content.materials, id)?
            .look
            .tones
            .first()?;
        Some(light([r, g, b]))
    };
    let base = def
        .look
        .color
        .map(|(r, g, b)| [r, g, b])
        .or_else(|| tone(&def.look.material))
        .unwrap_or([0.35, 0.35, 0.33]);
    let opaque = |[r, g, b]: [f32; 3]| [r, g, b, 0.95];
    let profile = def.profile();
    let inner = size - Vec2::splat(3.0 * GRID);
    if profile.is_empty() {
        let edge = base.map(|c| c * 0.5);
        l.rect(at + Vec2::splat(GRID), size - Vec2::splat(GRID), SHADE);
        l.rect(at, size - Vec2::splat(GRID), opaque(edge));
        l.rect(at + Vec2::splat(GRID), inner, opaque(base));
    } else {
        // Its shape from above, its length along the tile's longer side,
        // as large as it fits.
        l.rect(at, size - Vec2::splat(GRID), [0.0, 0.0, 0.0, 0.35]);
        let (long, wide) = def.size_m;
        let across = inner.y > inner.x;
        let span = if across {
            vec2(wide, long)
        } else {
            vec2(long, wide)
        };
        let scale = (inner / span.max(Vec2::splat(0.01))).min_element();
        let middle = at + Vec2::splat(GRID) + inner / 2.0;
        let accent = def.look.accent.map(|(r, g, b)| [r, g, b]).unwrap_or(base);
        for part in profile {
            let (x, y) = part.at_m;
            let (pl, pw) = part.size_m;
            let (c, s) = if across {
                (vec2(y, -x), vec2(pw, pl))
            } else {
                (vec2(x, -y), vec2(pl, pw))
            };
            let colour = if part.accent {
                accent
            } else {
                part.material.as_deref().and_then(tone).unwrap_or(base)
            };
            let half = (s * scale).max(Vec2::splat(GRID)) / 2.0;
            l.rect(middle + c * scale - half, half * 2.0, opaque(colour));
        }
    }
    let fits = ((size.x - 2.0 * GRID) / (6.0 * GRID)).floor().max(0.0) as usize;
    // Its whole name where it fits, else its short one, cut to the box.
    let name: String = if profile.is_empty() {
        let full = def.name.to_uppercase();
        let said = if full.chars().count() <= fits {
            full
        } else {
            def.short().to_uppercase()
        };
        said.chars().take(fits).collect()
    } else {
        String::new()
    };
    let count = if it.count > 1 {
        Some(it.count.to_string())
    } else if def.magazine().is_some() {
        Some(it.rounds.len().to_string())
    } else {
        None
    };
    // Too low for both: the count says more.
    let room = if count.is_some() {
        2.0 * LINE - 2.0 * GRID
    } else {
        LINE - 2.0 * GRID
    };
    if !name.is_empty() && size.y >= room {
        l.words(at + Vec2::splat(GRID), INK, &name);
    }
    if let Some(count) = count {
        let wide = crate::text_width(&count, GRID);
        // Said even where it overhangs a small picture: it is what a heap
        // is read for.
        let corner = at + size - vec2(wide + GRID, 8.0 * GRID);
        l.words(corner, INK, &count);
    }
}

/// The hovered item said in full: its name, how many, its mass, how
/// many voxels of its armour are knocked out.
fn describe(world: &World, item: ItemId) -> String {
    let Some(it) = world.items.get(item) else {
        return String::new();
    };
    let Some(def) = world.content.item(it.def) else {
        return String::new();
    };
    let mut line = def.name.to_uppercase();
    if it.count > 1 {
        line.push_str(&format!("  X{}", it.count));
    }
    if let Some(m) = def.magazine() {
        line.push_str(&format!("  {}/{}", it.rounds.len(), m.capacity));
    }
    line.push_str(&format!("  {:.2} KG", def.mass_kg * it.count as f32));
    if it.wear > 0 {
        line.push_str(&format!("  {} HITS TAKEN", it.wear));
    }
    line
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, sync::Arc};

    use gunfight_sim::{Content, body::Condition};

    use super::*;

    #[test]
    fn an_empty_body_does_not_hide_the_next_kit_in_reach() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../games/gunfight/assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let mut world = gunfight_sim::map::world(content, 1, None).unwrap();
        let player = world.player.unwrap();
        let at = world.me().unwrap().at;
        let mut fallen = |dx| {
            let id = gunfight_sim::body::spawn(&mut world, at + glam::Vec3::X * dx, 0.0);
            world.people.get_mut(id).unwrap().health.down = true;
            id
        };
        let empty = fallen(0.5);
        let full = fallen(1.0);
        let reach = items::reach(&world, player);
        assert_eq!(reach.bodies, vec![empty, full]);
        assert_eq!(body_to_search(&world, &reach), None);
        let pack = world.content.item_id("pack.small").unwrap();
        let item = world
            .items
            .insert(items::Item::new(pack, Place::worn(full, Wear::Dressed)));
        assert_eq!(body_to_search(&world, &reach), Some(full));
        let layout = Inventory::default().layout(&world, player, [1280, 4000]);
        assert!(
            layout.tiles.iter().any(|tile| tile.item == item),
            "second body's pack missing"
        );
        world
            .items
            .insert(items::Item::new(pack, Place::Hands(empty)));
        assert_eq!(body_to_search(&world, &reach), Some(empty));
    }

    #[test]
    fn tall_shelves_leave_a_scrollable_drop_target_on_the_floor() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../games/gunfight/assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let mut world = gunfight_sim::map::world(content, 1, None).unwrap();
        let player = world.player.unwrap();
        let at = world.me().unwrap().at;
        let locker = world.content.item_id("container.locker").unwrap();
        for sign in [-1., 1.] {
            let place = Place::Fixture {
                at: at + glam::vec3(0., sign, 0.85),
                half: Vec2::splat(0.25),
            };
            world.items.insert(items::Item::new(locker, place));
        }
        let mut inventory = Inventory { open: true, ..Inventory::default() };
        let size = [960, 320];
        assert!(inventory.scroll(&world, -20., vec2(800., 160.), size));
        let layout = inventory.layout(&world, player, size);
        let drop = layout.spots.iter().find(|s| matches!(s.to, Dest::To(To::Ground))).unwrap();
        assert!(drop.size.y >= CELL);
        let middle = drop.at + drop.size * 0.5;
        assert!(matches!(layout.spot_at(middle).map(|s| s.to), Some(Dest::To(To::Ground))));
    }

    /// The inventory fits the smallest screen the game is played on: at
    /// 1280 x 720, everything it draws (the player's kit, the gun, a body
    /// in reach to loot) lies on the picture, however far a panel is
    /// scrolled, and every item a tall screen shows can be scrolled to and
    /// taken, for the kits of every world of seeds 1-2.
    #[test]
    fn the_inventory_fits_a_1280_by_720_screen() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../games/gunfight/assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let size = [1280, 720];
        for seed in 1..=2 {
            let mut world = gunfight_sim::map::world(content.clone(), seed, None).unwrap();
            let player = world.player.unwrap();
            let at = world.people.get(player).unwrap().at;
            // The nearest hostile lying dead at the player's feet, to loot.
            let body = world
                .people
                .iter()
                .filter(|(id, p)| *id != player && p.condition() == Condition::Up)
                .min_by(|a, b| a.1.at.distance(at).total_cmp(&b.1.at.distance(at)))
                .map(|(id, _)| id)
                .unwrap();
            let p = world.people.get_mut(body).unwrap();
            p.at = at + glam::Vec3::X * 0.8;
            p.health.dead = Some(gunfight_sim::body::Death::Hit);
            assert_eq!(items::reach(&world, player).bodies, vec![body]);
            let mut inventory = Inventory {
                open: true,
                ..Inventory::default()
            };
            let items = |l: &Layout| l.tiles.iter().map(|t| t.item).collect::<BTreeSet<_>>();
            let tall = inventory.layout(&world, player, [1280, 4000]);
            assert!(
                tall.panels.iter().all(|p| p.overflow == 0.0),
                "seed {seed}: no scroll on a tall screen"
            );
            let all = items(&tall);
            let mut reached = BTreeSet::new();
            let [w, h] = size.map(|v| v as f32);
            for notch in 0..100 {
                inventory.scroll = [notch as f32 * NOTCH_PX; 3];
                let layout = inventory.layout(&world, player, size);
                reached.extend(items(&layout));
                for q in inventory.quads(&world, None, size) {
                    let end = q.at + q.size;
                    assert!(
                        q.at.x >= 0.0 && q.at.y >= 0.0 && end.x <= w && end.y <= h,
                        "seed {seed}, scrolled {notch}: a quad at {:?} of {:?} off the picture",
                        q.at,
                        q.size
                    );
                }
            }
            assert_eq!(
                reached, all,
                "seed {seed}: an item that can't be scrolled to"
            );
        }
    }

    /// An item drawn in its material's tone takes the light the world
    /// draws that tone with: every sRGB byte goes through the same curve
    /// on both paths, the exact sRGB one (stack plan F2: the inventory
    /// took a 2.2 power, the world's palette the exact curve).
    #[test]
    fn a_tone_is_the_same_light_in_the_inventory_and_the_world() {
        for byte in 0..=255u8 {
            let world = seed::num::srgb_to_linear(f32::from(byte) / 255.0);
            assert_eq!(light([byte; 3]), [world; 3], "byte {byte}");
        }
        // The curve itself, worked by hand from the sRGB definition (a byte
        // b is c = b / 255; c <= 0.04045 gives c / 12.92, above it
        // ((c + 0.055) / 1.055)^2.4), so a wrong shared curve fails here:
        // - byte 10, below the threshold: c = 0.0392157, / 12.92 = 0.0030353;
        // - byte 11, just above it: c = 0.0431373, (c + 0.055) / 1.055 =
        //   0.0930211, ^2.4 = exp(2.4 * ln 0.0930211) = exp(2.4 * -2.374929)
        //   = exp(-5.699830) = 0.0033465 (c / 12.92, carried past the
        //   threshold, would give 0.0033388: the two pieces are told apart);
        // - byte 128, a midtone: c = 0.5019608, (c + 0.055) / 1.055 =
        //   0.5279249, ^2.4 = exp(2.4 * -0.638801) = exp(-1.533123) =
        //   0.2158605 (a 2.2 power would give 0.2195197).
        for (byte, want) in [(10u8, 0.003_035_3), (11, 0.003_346_5), (128, 0.215_860_5)] {
            let [got, ..] = light([byte; 3]);
            assert!(
                (got - want).abs() < 1e-6,
                "byte {byte}: {got}, by hand {want}"
            );
        }
    }
}
