//! The paper map, unfolded over the world: the sheet the player carries
//! (or stands over), drawn as paper on a dark board with its key beside it.
//!
//! The print is the place only: where a body may stand, and the named
//! places. Nobody is on it but the reader. A left click pencils the chosen
//! sign onto this one sheet, a right click rubs the nearest mark out; both
//! go through `gunfight_sim::atlas`, which refuses a sheet out of reach.
//! `frame` uses up the mouse while the map is open, so a click on the
//! paper is never a shot.

use glam::{Vec2, vec2};

use gunfight_draw::{Quad, text_width};
use gunfight_sim::{
    ItemId, World,
    atlas::{self as sheets, Sign},
};
use window::{Button, MouseButton};

use crate::hud::{DIM, GRID, INK, LINE, MARGIN, inside, snap, words};

const VEIL: [f32; 4] = [0.0, 0.0, 0.0, 0.5];
const BOARD: [f32; 4] = [0.07, 0.06, 0.05, 0.94];
const EDGE: [f32; 4] = [0.0, 0.0, 0.0, 0.6];
const PAPER: [f32; 4] = [0.87, 0.82, 0.68, 1.0];
const BUILT: [f32; 4] = [0.66, 0.6, 0.47, 1.0];
const PRINT: [f32; 4] = [0.22, 0.18, 0.14, 1.0];
const RULE: [f32; 4] = [0.22, 0.18, 0.14, 0.14];
const PENCIL: [f32; 4] = [0.14, 0.2, 0.5, 1.0];
const ALARM: [f32; 4] = [0.72, 0.12, 0.08, 1.0];
const LIT: [f32; 4] = [1.0, 1.0, 1.0, 0.1];
const SCREEN: [f32; 4] = [0.035, 0.09, 0.12, 1.0];
const STRUCTURE: [f32; 4] = [0.1, 0.21, 0.24, 1.0];
const PING: [f32; 4] = [1.0, 0.72, 0.29, 1.0];
const STOCK: [f32; 4] = [0.43, 0.94, 0.81, 1.0];

fn tint(report: sheets::Report) -> [f32; 4] {
    if report == sheets::Report::Phone {
        PING
    } else {
        STOCK
    }
}

/// The most cells the print is surveyed at, across and down.
const CELLS: Vec2 = vec2(128.0, 84.0);
/// How near a mark the cursor rubs it out or reads its date (pixels).
const NEAR_PX: f32 = 12.0;
/// The rows under the key: four signs, two hints, next sheet, close, gaps.
const ROWS: usize = 11;
/// Title, sheet information and the scrolling range.
const HEADER: usize = 4;
const DETAILS: usize = 12;

/// What a click in the sidebar does.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Sign(Sign),
    Next,
    Close,
}

/// The sheet's print as surveyed when it was unfolded: its ground (m) and
/// the runs of it where nothing can stand.
#[derive(Default)]
struct Print {
    lo: Vec2,
    hi: Vec2,
    built: Vec<(Vec2, Vec2)>,
}

impl Print {
    fn survey(world: &World) -> Self {
        let (lo, hi) = sheets::extent(world);
        let mut built = Vec::new();
        // A world with no walking grid has nothing to print.
        if world.nav.open(Vec2::splat(1.0e6)) {
            return Self { lo, hi, built };
        }
        let cell = ((hi - lo) / CELLS).max_element().max(0.5);
        let (cols, rows) = (
            ((hi.x - lo.x) / cell).ceil() as u32,
            ((hi.y - lo.y) / cell).ceil() as u32,
        );
        for r in 0..rows {
            let y = lo.y + r as f32 * cell;
            let mut from: Option<u32> = None;
            for c in 0..=cols {
                let middle = vec2(lo.x + (c as f32 + 0.5) * cell, y + 0.5 * cell);
                let solid = c < cols && !world.nav.open(middle);
                match (from, solid) {
                    (None, true) => from = Some(c),
                    (Some(f), false) => {
                        let a = vec2(lo.x + f as f32 * cell, y);
                        let b = vec2(lo.x + c as f32 * cell, y + cell);
                        built.push((a, b.min(hi)));
                        from = None;
                    }
                    _ => {}
                }
            }
        }
        Self { lo, hi, built }
    }
}

/// Where everything is for a picture of some size.
struct Layout {
    board: (Vec2, Vec2),
    paper: (Vec2, Vec2),
    /// Pixels a metre on the paper.
    scale: f32,
    lo: Vec2,
    hi: Vec2,
    /// The sidebar's top left, its width, and where its buttons begin.
    side: Vec2,
    wide: f32,
    rows_y: f32,
    line: f32,
    font: f32,
    capacity: usize,
    details: usize,
    paired: bool,
    buttons: [(Hit, Vec2, Vec2); 6],
    button_count: usize,
}

impl Layout {
    fn new([w, h]: [u32; 2], print: &Print, several: bool) -> Self {
        let screen = vec2(w as f32, h as f32);
        // Keep whole font pixels even when the normal sidebar won't fit.
        let compact = h < 600 || w < 800;
        let font = if compact { 0.5 } else { 1.0 };
        let line = (LINE * font / GRID).ceil() * GRID;
        let pad = MARGIN * GRID * font;
        let wide = snap(Vec2::splat((screen.x * 0.3).clamp(360.0 * font, 372.0))).x;
        let room = (screen - vec2(wide + 5.0 * pad, 4.0 * pad)).max(Vec2::splat(64.0));
        let span = (print.hi - print.lo).max(Vec2::splat(1.0));
        let scale = (room / span).min_element();
        let sheet = snap(span * scale);
        let tall = room.y;
        // Compact type cannot shrink further. Pair the controls until a
        // full street and its description both fit beside the map.
        let street = 7;
        let lines = (tall / line) as usize;
        let paired = compact && lines < HEADER + ROWS + street + DETAILS;
        let rows = if paired { 4 } else { ROWS };
        let available = lines.saturating_sub(HEADER + rows);
        let details = if compact {
            DETAILS
        } else {
            available.saturating_sub(street).clamp(7, DETAILS)
        }
        .min(available.saturating_sub(1));
        let capacity = available - details;
        let inner = vec2(sheet.x + pad + wide, tall);
        let outer = inner + 2.0 * pad;
        let at = snap((screen - outer) / 2.0);
        let paper = at + pad;
        let side = paper + vec2(sheet.x + pad, 0.0);
        let rows_y = paper.y + tall - rows as f32 * line;
        let row = |n: u8| {
            let (col, row, width) = if paired {
                (n % 2, n / 2, wide / 2.0)
            } else {
                (0, n, wide)
            };
            (
                vec2(
                    side.x + f32::from(col) * width,
                    rows_y + f32::from(row) * line,
                ),
                vec2(width, line),
            )
        };
        let mut buttons = [(Hit::Close, Vec2::ZERO, Vec2::ZERO); 6];
        let mut button_count = 0;
        let mut push_btn = |hit, (at, size)| {
            if let Some(slot) = buttons.get_mut(button_count) {
                *slot = (hit, at, size);
                button_count += 1;
            }
        };
        for (n, sign) in (0u8..).zip(Sign::PENCIL) {
            push_btn(Hit::Sign(sign), row(n));
        }
        if several {
            push_btn(Hit::Next, row(if paired { 6 } else { 8 }));
        }
        push_btn(Hit::Close, row(if paired { 7 } else { 10 }));
        Self {
            board: (at, outer),
            paper: (paper + snap(vec2(0.0, (tall - sheet.y) / 2.0)), sheet),
            scale,
            lo: print.lo,
            hi: print.hi,
            side,
            wide,
            rows_y,
            line,
            font,
            capacity,
            details,
            paired,
            buttons,
            button_count,
        }
    }

    /// Where ground point `p` (m) is printed; north is up.
    fn on_paper(&self, p: Vec2) -> Vec2 {
        self.paper.0 + vec2(p.x - self.lo.x, self.hi.y - p.y) * self.scale
    }

    /// The ground under `pixel`, if it is on the paper.
    fn ground(&self, pixel: Vec2) -> Option<Vec2> {
        let off = (pixel - self.paper.0) / self.scale;
        inside(pixel, self.paper.0, self.paper.1)
            .then(|| vec2(self.lo.x + off.x, self.hi.y - off.y))
    }

    fn buttons(&self) -> &[(Hit, Vec2, Vec2)] {
        self.buttons.get(..self.button_count).unwrap_or_default()
    }

    fn hit(&self, pixel: Vec2) -> Option<Hit> {
        self.buttons()
            .iter()
            .find(|(_, at, size)| inside(pixel, *at, *size))
            .map(|(hit, ..)| *hit)
    }

    /// A named place's number on the paper: its box's top left and size.
    fn badge(&self, at: Vec2, number: &str) -> (Vec2, Vec2) {
        let dot = GRID * self.font;
        let size = vec2(text_width(number, dot) + 4.0 * dot, 11.0 * dot);
        let (lo, span) = self.paper;
        let start = snap(self.on_paper(at) - size / 2.0);
        (start.clamp(lo, (lo + span - size).max(lo)), size)
    }

    /// How many letters a sidebar line holds.
    fn letters(&self) -> usize {
        // Leave room for both the inset and the text shadow.
        ((self.wide - 2.0 * GRID * self.font - GRID) / (6.0 * GRID * self.font)).floor() as usize
    }

    /// Clamp again at draw time in case the window grew since the last input.
    fn visible(&self, count: usize, scroll: f32) -> std::ops::Range<usize> {
        let first = (scroll.round() as usize).min(count.saturating_sub(self.capacity));
        first..first + count.min(self.capacity)
    }

    /// The key's row relative to the first visible address.
    fn key(&self, row: usize) -> (Vec2, Vec2) {
        let at = self.side + vec2(0.0, (HEADER + row) as f32 * self.line);
        (at, vec2(self.wide, self.line))
    }

    fn detail_at(&self) -> Vec2 {
        vec2(self.side.x, self.rows_y - self.details as f32 * self.line)
    }
}

/// The map panel: which sheet lies open, if one does, and the sign in hand.
#[derive(Default)]
pub struct Atlas {
    sheet: Option<ItemId>,
    sign: Sign,
    print: Print,
    note: Option<String>,
    /// Address rows, including partial wheel turns.
    scroll: f32,
}

impl Atlas {
    pub fn open(&self) -> bool {
        self.sheet.is_some()
    }

    fn close(&mut self) {
        self.sheet = None;
        self.note = None;
        self.scroll = 0.0;
    }

    /// Read a found phone in place, or unfold the first accessible map.
    pub fn toggle(&mut self, world: &World) -> Result<(), String> {
        if self.open() {
            self.close();
            return Ok(());
        }
        let who = world.player.ok_or("No one to read a map")?;
        let sheet = sheets::readable(world, who)
            .first()
            .copied()
            .ok_or("No map or messages within reach")?;
        self.print = Print::survey(world);
        self.sheet = Some(sheet);
        self.note = None;
        Ok(())
    }

    /// One frame of the open map. Every mouse press, click and wheel turn
    /// is used up here, whatever it landed on. A sheet no longer in reach
    /// (dropped and left, taken, its reader down) folds itself away.
    pub fn frame(
        &mut self,
        world: &mut World,
        input: &mut window::Input,
        size: [u32; 2],
        cursor: Option<Vec2>,
    ) {
        let Some(sheet) = self.sheet else {
            return;
        };
        let left = input.take(Button::Mouse(MouseButton::Left));
        let right = input.take(Button::Mouse(MouseButton::Right));
        for button in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
            input.take(Button::Mouse(button));
            input.release(Button::Mouse(button));
        }
        input.clicks.clear();
        let [_, wheel] = std::mem::take(&mut input.wheel);
        let Some(who) = world.player else {
            self.close();
            return;
        };
        let readable = sheets::readable(world, who);
        if !readable.contains(&sheet) {
            self.close();
            return;
        }
        let l = Layout::new(size, &self.print, readable.len() > 1);
        let last = world.settlement.places.len().saturating_sub(l.capacity);
        self.scroll = (self.scroll.min(last as f32) - wheel).clamp(0.0, last as f32);
        let Some(cursor) = cursor else {
            return;
        };
        let phone = sheets::has_texts(world, sheet);
        if left {
            match l.hit(cursor) {
                Some(Hit::Sign(_)) | None if phone => {}
                Some(Hit::Sign(sign)) => {
                    self.sign = sign;
                    self.note = None;
                }
                Some(Hit::Next) => {
                    let at = readable.iter().position(|s| *s == sheet).unwrap_or(0);
                    self.sheet = readable.get((at + 1) % readable.len()).copied();
                    self.note = None;
                }
                Some(Hit::Close) => self.close(),
                None => {
                    if let Some(at) = l.ground(cursor) {
                        self.note = sheets::mark(world, who, sheet, at, self.sign).err();
                    }
                }
            }
        } else if right
            && !phone
            && let Some(at) = l.ground(cursor)
        {
            self.note = sheets::erase(world, who, sheet, at, NEAR_PX / l.scale).err();
        }
    }

    pub fn draw(&self, world: &World, quads: &mut Vec<Quad>, size: [u32; 2], cursor: Option<Vec2>) {
        let Some((sheet, who)) = self.sheet.zip(world.player) else {
            return;
        };
        let readable = sheets::readable(world, who);
        let l = Layout::new(size, &self.print, readable.len() > 1);
        let [w, h] = size;
        quads.push(Quad::rect(Vec2::ZERO, vec2(w as f32, h as f32), VEIL));
        quads.push(Quad::rect(l.board.0, l.board.1, BOARD));
        let phone = sheets::has_texts(world, sheet);
        let lit = if phone {
            None
        } else {
            self.place_under(world, &l, cursor)
        };
        self.paper(world, quads, &l, sheet, lit);
        if phone {
            Self::messages(world, quads, &l, sheet, cursor);
            return;
        }
        self.sidebar(
            world,
            quads,
            &l,
            (sheet, readable.as_slice()),
            (cursor, lit),
        );
    }

    /// The named place the cursor is on, by its number or its key row.
    fn place_under(&self, world: &World, l: &Layout, cursor: Option<Vec2>) -> Option<usize> {
        let c = cursor?;
        let places = &world.settlement.places;
        for (row, i) in l.visible(places.len(), self.scroll).enumerate() {
            let (at, size) = l.key(row);
            if inside(c, at, size) {
                return Some(i);
            }
        }
        if c.x >= l.side.x {
            return None;
        }
        places.iter().enumerate().position(|(i, (p, _))| {
            let (at, size) = l.badge(*p, &(i + 1).to_string());
            inside(c, at, size)
        })
    }

    fn paper(
        &self,
        world: &World,
        quads: &mut Vec<Quad>,
        l: &Layout,
        sheet: ItemId,
        lit: Option<usize>,
    ) {
        let (at, size) = l.paper;
        quads.push(Quad::rect(at + Vec2::splat(2.0 * GRID), size, EDGE));
        let phone = sheets::has_texts(world, sheet);
        let (paper, built, print) = if phone {
            (SCREEN, STRUCTURE, DIM)
        } else {
            (PAPER, BUILT, PRINT)
        };
        quads.push(Quad::rect(at, size, paper));
        for (a, b) in &self.print.built {
            let (p, q) = (l.on_paper(vec2(a.x, b.y)), l.on_paper(vec2(b.x, a.y)));
            quads.push(Quad::rect(p, (q - p).max(Vec2::ONE), built));
        }
        // A ruled grid, and the bar that says how far a square is.
        let span = l.hi - l.lo;
        let square = [5.0, 10.0, 25.0, 50.0, 100.0, 250.0]
            .into_iter()
            .find(|m| span.max_element() / m <= 12.0)
            .unwrap_or(500.0);
        let mut x = (l.lo.x / square).ceil() * square;
        while x < l.hi.x {
            let p = vec2(snap(l.on_paper(vec2(x, 0.0))).x, at.y);
            quads.push(Quad::rect(p, vec2(GRID, size.y), RULE));
            x += square;
        }
        let mut y = (l.lo.y / square).ceil() * square;
        while y < l.hi.y {
            let p = vec2(at.x, snap(l.on_paper(vec2(0.0, y))).y);
            quads.push(Quad::rect(p, vec2(size.x, GRID), RULE));
            y += square;
        }
        let bar = at + vec2(4.0 * GRID, size.y - 6.0 * GRID);
        quads.push(Quad::rect(bar, vec2(square * l.scale, GRID), print));
        for end in [0.0, square * l.scale - GRID] {
            let tick = bar + vec2(end, -2.0 * GRID);
            quads.push(Quad::rect(tick, vec2(GRID, 3.0 * GRID), print));
        }
        let label = format!("{square:.0} m");
        quads.push(Quad::text(
            bar - vec2(0.0, 11.0 * GRID),
            GRID,
            print,
            &label,
        ));
        let north = at + vec2(size.x - 9.0 * GRID, 4.0 * GRID);
        quads.push(Quad::text(north, GRID, print, "N"));
        quads.push(Quad::rect(
            north + vec2(2.0 * GRID, 8.0 * GRID),
            vec2(GRID, 8.0 * GRID),
            print,
        ));

        for (i, (p, _)) in world.settlement.places.iter().enumerate() {
            let number = (i + 1).to_string();
            let (b, size) = l.badge(*p, &number);
            let (ink, text) = if phone {
                sheets::marks(world, sheet)
                    .iter()
                    .find_map(|m| match m.sign {
                        Sign::Text { parcel, report } if usize::from(parcel) == i => {
                            Some((tint(report), paper))
                        }
                        _ => None,
                    })
                    .unwrap_or((STRUCTURE, DIM))
            } else {
                (if lit == Some(i) { ALARM } else { print }, paper)
            };
            quads.push(Quad::rect(b, size, ink));
            quads.push(Quad::text(
                b + Vec2::splat(2.0 * GRID * l.font),
                GRID * l.font,
                text,
                &number,
            ));
        }
        for m in sheets::marks(world, sheet) {
            if matches!(m.sign, Sign::Text { .. }) {
                continue;
            }
            let glyph = m.sign.glyph();
            let dot = 2.0 * GRID;
            let half = vec2(text_width(glyph, dot), 7.0 * dot) / 2.0;
            let ink = if m.sign == Sign::Warning {
                ALARM
            } else {
                PENCIL
            };
            quads.push(Quad::text(snap(l.on_paper(m.at) - half), dot, ink, glyph));
        }
        if let Some(road) = gunfight_sim::map::travel::road(world) {
            let (p, size) = l.badge(road.at, "EXIT");
            quads.push(Quad::rect(p, size, PENCIL));
            quads.push(Quad::text(
                p + Vec2::splat(2. * GRID * l.font),
                GRID * l.font,
                PAPER,
                "EXIT",
            ));
        }
        // The reader knows where they stand; nobody else is on the paper.
        if let Some(me) = world.me()
            && l.ground(l.on_paper(me.at.truncate())).is_some()
        {
            let p = snap(l.on_paper(me.at.truncate()));
            let (outer, core) = (Vec2::splat(5.0 * GRID), Vec2::splat(3.0 * GRID));
            quads.push(Quad::rect(p - outer / 2.0, outer, PAPER));
            quads.push(Quad::rect(p - core / 2.0, core, ALARM));
        }
    }

    /// Each message names one printed lot, not a live item. Keep the
    /// thread in view even at compact sizes; paper has the full directory.
    fn messages(
        world: &World,
        quads: &mut Vec<Quad>,
        l: &Layout,
        sheet: ItemId,
        cursor: Option<Vec2>,
    ) {
        let name = world.def(sheet).map_or("Phone", |d| d.name.as_str());
        words(quads, l.side, 2.0 * l.font, STOCK, "LAST TEXTS");
        words(quads, l.side + vec2(0., 2. * l.line), l.font, INK, name);
        words(
            quads,
            l.side + vec2(0., 3. * l.line),
            l.font,
            DIM,
            "OFFLINE / old locations",
        );
        let mut at = l.side + vec2(0., 5. * l.line);
        for m in sheets::marks(world, sheet) {
            let Sign::Text { parcel, report } = m.sign else {
                continue;
            };
            let i = usize::from(parcel);
            let Some((_, address)) = world.settlement.places.get(i) else {
                continue;
            };
            let short = address.split([',', ':']).next().unwrap_or(address);
            let heading = format!("{:>2} / {short}", i + 1);
            words(quads, at, l.font, tint(report), &heading);
            words(quads, at + vec2(0., l.line), l.font, INK, report.message());
            at.y += 3. * l.line;
        }
        for (hit, at, size) in l.buttons() {
            let label = match hit {
                Hit::Sign(_) => continue,
                Hit::Next => "next map",
                Hit::Close => "close",
            };
            if cursor.is_some_and(|c| inside(c, *at, *size)) {
                quads.push(Quad::rect(*at, *size, LIT));
            }
            words(quads, *at, l.font, INK, label);
        }
    }

    fn sidebar(
        &self,
        world: &World,
        quads: &mut Vec<Quad>,
        l: &Layout,
        (sheet, readable): (ItemId, &[ItemId]),
        (cursor, lit): (Option<Vec2>, Option<usize>),
    ) {
        let letters = l.letters();
        let name = world.def(sheet).map_or("MAP", |d| d.name.as_str());
        words(quads, l.side, 2.0 * l.font, INK, &name.to_uppercase());
        let count = sheets::marks(world, sheet).len();
        let which = readable.iter().position(|s| *s == sheet).unwrap_or(0) + 1;
        let about = if readable.len() > 1 {
            format!("sheet {which} of {}   {count} marks", readable.len())
        } else {
            format!("{count} of {} marks", sheets::MOST_MARKS)
        };
        words(
            quads,
            l.side + vec2(0.0, 1.75 * l.line),
            l.font,
            DIM,
            &about,
        );

        // The key: each numbered place by its short name, the one under
        // the cursor told in full beneath.
        let places = &world.settlement.places;
        let visible = l.visible(places.len(), self.scroll);
        if visible.len() < places.len() && !visible.is_empty() {
            let range = format!(
                "wheel: {}-{} of {}",
                visible.start + 1,
                visible.end,
                places.len()
            );
            words(quads, l.side + vec2(0.0, 3.0 * l.line), l.font, INK, &range);
        }
        let inset = 2.0 * GRID * l.font;
        for (row, i) in visible.enumerate() {
            let Some((_, said)) = places.get(i) else {
                break;
            };
            let (at, size) = l.key(row);
            if lit == Some(i) {
                quads.push(Quad::rect(at, size, LIT));
            }
            let short = said.split([',', ':']).next().unwrap_or(said);
            let line: String = format!("{:>2}: {short}", i + 1)
                .chars()
                .take(letters)
                .collect();
            let ink = if lit == Some(i) { INK } else { DIM };
            words(quads, at + vec2(0.0, inset), l.font, ink, &line);
        }
        let mut paragraphs = Vec::new();
        if let Some(note) = &self.note {
            paragraphs.push(note.clone());
        } else {
            // A mark may lie directly on top of a numbered building.
            if let Some(m) = cursor
                .filter(|c| c.x < l.side.x)
                .and_then(|c| self.mark_under(world, l, sheet, c))
            {
                paragraphs.push(format!("{} {}", m.sign.glyph(), m.sign.name()));
                paragraphs.push(format!("pencilled {}", sheets::dated(m.step)));
            }
            if let Some((_, said)) = lit.and_then(|i| places.get(i)) {
                paragraphs.push(said.clone());
            } else if paragraphs.is_empty()
                && readable.iter().any(|&id| sheets::has_texts(world, id))
            {
                paragraphs.push("Next map: saved phone messages. Amber numbers mark last pings, green ones mark supplies.".into());
            } else if paragraphs.is_empty()
                && world
                    .items
                    .iter()
                    .any(|(id, _)| sheets::has_texts(world, id))
            {
                paragraphs.push("Someone left a phone in one of the two western kitchens. Open the map beside it to read the last texts.".into());
            } else if paragraphs.is_empty() && places.is_empty() {
                paragraphs.push("No names are printed on this sheet.".to_owned());
            }
        }
        if self.note.is_none()
            && lit.is_none()
            && let Some(road) = gunfight_sim::map::travel::road(world)
        {
            paragraphs.extend(crate::hud::route_quote(world, &road));
        }
        let lines = |width| {
            paragraphs
                .iter()
                .flat_map(|p| wrap(p, width))
                .collect::<Vec<_>>()
        };
        let mut told = lines(letters);
        let dense = told.len() > l.details && l.font > 0.5;
        let (font, step) = if dense {
            told = lines(2 * letters);
            (0.5, 10.0)
        } else {
            (l.font, l.line)
        };
        let mut at = l.detail_at();
        for line in told {
            if at.y + step > l.rows_y {
                break;
            }
            words(quads, at, font, INK, &line);
            at.y += step;
        }

        for (hit, at, size) in l.buttons() {
            let chosen = *hit == Hit::Sign(self.sign);
            if chosen || cursor.is_some_and(|c| inside(c, *at, *size)) {
                quads.push(Quad::rect(*at, *size, LIT));
            }
            let ink = if chosen { INK } else { DIM };
            let pos = *at + Vec2::splat(inset);
            match hit {
                Hit::Sign(s) => {
                    let line = format!("{}  {}", s.glyph(), s.name());
                    words(quads, pos, l.font, ink, &line);
                }
                Hit::Next => words(
                    quads,
                    pos,
                    l.font,
                    ink,
                    if l.paired { "next map" } else { "next map / phone" },
                ),
                Hit::Close => words(quads, pos, l.font, ink, "fold away"),
            }
        }
        let (first, hints): (u8, &[&str]) = if l.paired {
            (2, &["left: mark   right: erase"])
        } else {
            (5, &["click paper: pencil it", "right click: rub out"])
        };
        for (n, hint) in (first..).zip(hints) {
            let at = vec2(l.side.x + inset, l.rows_y + f32::from(n) * l.line);
            let cut = hint.char_indices().nth(letters).map_or(hint.len(), |(i, _)| i);
            words(quads, at + vec2(0.0, inset), l.font, DIM, hint.get(..cut).unwrap_or(hint));
        }
    }

    /// The mark nearest `cursor`, if one is close.
    fn mark_under(
        &self,
        world: &World,
        l: &Layout,
        sheet: ItemId,
        cursor: Vec2,
    ) -> Option<sheets::Mark> {
        sheets::marks(world, sheet)
            .iter()
            .map(|m| (l.on_paper(m.at).distance(cursor), *m))
            .filter(|(d, _)| *d <= NEAR_PX)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, m)| m)
    }
}

/// `text` in lines of at most `letters`, broken between words.
fn wrap(text: &str, letters: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let letters = letters.max(1);
    for mut word in text.split_whitespace() {
        if !line.is_empty() {
            if line.chars().count() + 1 + word.chars().count() > letters {
                lines.push(std::mem::take(&mut line));
            } else {
                line.push(' ');
            }
        }
        while let Some((end, _)) = word.char_indices().nth(letters) {
            lines.push(word[..end].to_owned());
            word = &word[end..];
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const SIZE: [u32; 2] = [1280, 720];

    fn street() -> World {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/data");
        let content = Arc::new(gunfight_sim::Content::load(&data).unwrap());
        let mut world = gunfight_sim::map::neighborhood(content, 19).unwrap();
        let who = world.player.unwrap();
        if sheets::readable(&world, who).is_empty() {
            sheets::issue(&mut world, who).unwrap();
        }
        world
    }

    fn click(atlas: &mut Atlas, world: &mut World, button: MouseButton, at: Vec2) -> window::Input {
        let mut input = window::Input::default();
        input.press(Button::Mouse(button));
        input.wheel = [0.0, 2.0];
        atlas.frame(world, &mut input, SIZE, Some(at));
        input
    }

    #[test]
    fn clicks_mark_the_open_sheet_and_never_reach_the_game() {
        let mut world = street();
        let mut atlas = Atlas::default();
        assert!(!atlas.open());
        atlas.toggle(&world).unwrap();
        let sheet = atlas.sheet.unwrap();
        let l = Layout::new(SIZE, &atlas.print, false);
        assert!(l.paper.1.cmpgt(Vec2::ZERO).all());
        assert!(inside(l.paper.0, l.board.0, l.board.1));
        for (at, _) in &world.settlement.places {
            let back = l.ground(l.on_paper(*at)).unwrap();
            assert!(back.distance(*at) < 0.01);
        }

        // A sign chosen in the sidebar marks nothing.
        let (_, at, size) = *l
            .buttons()
            .iter()
            .find(|(h, ..)| *h == Hit::Sign(Sign::Warning))
            .unwrap();
        let input = click(&mut atlas, &mut world, MouseButton::Left, at + size / 2.0);
        assert!(sheets::marks(&world, sheet).is_empty());
        assert_eq!(atlas.sign, Sign::Warning);
        assert!(!input.pressed(Button::Mouse(MouseButton::Left)));
        assert!(!input.held(Button::Mouse(MouseButton::Left)));
        assert!(input.clicks.is_empty());
        assert_eq!(input.wheel, [0.0, 0.0]);

        let target = world.settlement.arrival + vec2(3.0, 2.0);
        let pixel = l.on_paper(target);
        click(&mut atlas, &mut world, MouseButton::Left, pixel);
        let marks = sheets::marks(&world, sheet).to_vec();
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].sign, Sign::Warning);
        assert!(marks[0].at.distance(target) < 2.0 / l.scale);

        let mut quads = Vec::new();
        atlas.draw(&world, &mut quads, SIZE, Some(pixel));
        assert!(quads.iter().all(|q| q.at.is_finite() && q.size.is_finite()));
        assert!(quads.iter().any(|q| q.text.as_deref() == Some("!")));

        click(&mut atlas, &mut world, MouseButton::Right, pixel);
        assert!(sheets::marks(&world, sheet).is_empty());

        // Off the board: used up all the same, and nothing written.
        let input = click(&mut atlas, &mut world, MouseButton::Left, Vec2::ONE);
        assert!(!input.pressed(Button::Mouse(MouseButton::Left)));
        assert!(sheets::marks(&world, sheet).is_empty());
        assert!(atlas.open());

        // The reader gone, the sheet folds itself and cannot be unfolded.
        world.player = None;
        click(&mut atlas, &mut world, MouseButton::Left, pixel);
        assert!(!atlas.open());
        assert!(atlas.toggle(&world).is_err());
        assert!(sheets::marks(&world, sheet).is_empty());
    }

    #[test]
    fn a_found_phone_opens_in_place_is_read_only_and_closes_out_of_reach() {
        let mut world = street();
        let who = world.player.unwrap();
        let arrival = world.me().unwrap().at;
        let phones: Vec<_> = world
            .items
            .iter()
            .filter_map(|(id, _)| sheets::has_texts(&world, id).then_some(id))
            .collect();
        assert!(
            sheets::readable(&world, who)
                .iter()
                .all(|id| !phones.contains(id))
        );
        // Someone can already be standing between us and a handset.
        let id = phones
            .into_iter()
            .find(|id| {
                let at = gunfight_sim::items::ops::position(&world, *id).unwrap();
                world.people.get_mut(who).unwrap().at = at;
                sheets::readable(&world, who).first() == Some(id)
            })
            .unwrap();
        let pins = sheets::marks(&world, id).to_vec();
        let mut atlas = Atlas::default();
        atlas.toggle(&world).unwrap();
        assert_eq!(atlas.sheet, Some(id));
        let layout = Layout::new(SIZE, &atlas.print, true);
        let cursor = layout.on_paper(pins[0].at);
        for button in [MouseButton::Right, MouseButton::Left] {
            click(&mut atlas, &mut world, button, cursor);
        }
        assert!(sheets::erase(&mut world, who, id, pins[0].at, 1.).is_err());
        assert_eq!(pins, sheets::marks(&world, id));
        for size in [SIZE, [320, 240], [960, 600]] {
            let mut quads = Vec::new();
            atlas.draw(&world, &mut quads, size, None);
            for m in &pins {
                let Sign::Text { report, .. } = m.sign else {
                    panic!("missing text")
                };
                assert!(
                    quads
                        .iter()
                        .any(|q| q.text.as_deref() == Some(report.message()))
                );
            }
            let screen = vec2(size[0] as f32, size[1] as f32);
            assert!(
                quads
                    .iter()
                    .all(|q| q.at.cmpge(Vec2::ZERO).all() && (q.at + q.size).cmple(screen).all())
            );
        }
        world.people.get_mut(who).unwrap().at = arrival;
        click(&mut atlas, &mut world, MouseButton::Left, cursor);
        assert!(!atlas.open());
    }

    #[test]
    fn wheel_scrolls_only_the_visible_addresses_and_keeps_their_numbers() {
        let mut world = street();
        let mut atlas = Atlas::default();
        atlas.toggle(&world).unwrap();
        let point = world.settlement.arrival;
        world.settlement.places = (1..=28)
            .map(|n| (point, format!("Home {n}: occupied")))
            .collect();

        for size in [SIZE, [640, 360], [320, 240]] {
            let l = Layout::new(size, &atlas.print, false);
            assert!((1..28).contains(&l.capacity));
            let (last, cell) = l.key(l.capacity - 1);
            assert!(last.y + cell.y <= l.detail_at().y);
            let cursor = Some(last + cell / 2.0);
            let mut input = window::Input::default();
            for (wheel, expected) in [(-100.0, 27), (100.0, l.capacity - 1)] {
                input.wheel = [0.0, wheel];
                atlas.frame(&mut world, &mut input, size, cursor);
                assert_eq!(input.wheel, [0.0; 2]);
                assert_eq!(atlas.place_under(&world, &l, cursor), Some(expected));
                let mut quads = Vec::new();
                atlas.draw(&world, &mut quads, size, cursor);
                let n = expected + 1;
                let label = format!("{n:>2}: Home {n}");
                let description = format!("Home {n}: occupied");
                assert!(quads.iter().any(|q| {
                    q.text.as_deref() == Some(label.as_str()) && inside(q.at, last, cell)
                }));
                assert!(quads.iter().any(|q| {
                    q.text.as_deref() == Some(description.as_str())
                        && q.at.y >= l.detail_at().y
                        && q.at.y + q.size.y <= l.rows_y
                }));
                assert!(
                    quads
                        .iter()
                        .any(|q| { q.text.as_deref().is_some_and(|s| s.contains("wheel")) })
                );
            }
            // The first clipped row and the controls are not addresses.
            let below = last + vec2(0.5 * cell.x, 1.5 * cell.y);
            assert_eq!(atlas.place_under(&world, &l, Some(below)), None);
            for (hit, at, size) in l.buttons() {
                let centre = *at + *size / 2.0;
                assert_eq!(l.hit(centre), Some(*hit));
                assert_eq!(atlas.place_under(&world, &l, Some(centre)), None);
            }
        }
    }

    #[test]
    fn off_list_badge_mark_and_error_still_have_room_for_details() {
        let mut world = street();
        let mut atlas = Atlas::default();
        atlas.toggle(&world).unwrap();
        let l = Layout::new(SIZE, &atlas.print, false);
        let point = (l.lo + l.hi) / 2.0;
        world.settlement.places = vec![(l.lo, "House".into()); 27];
        world.settlement.places.push((point, "Shop: closed".into()));
        let cursor = l.on_paper(point);
        assert_eq!(atlas.place_under(&world, &l, Some(cursor)), Some(27));
        click(&mut atlas, &mut world, MouseButton::Left, cursor);
        let mark = sheets::marks(&world, atlas.sheet.unwrap())[0];
        let date = sheets::dated(mark.step);
        let mut quads = Vec::new();
        atlas.draw(&world, &mut quads, SIZE, Some(cursor));
        for text in ["Shop: closed", date.as_str()] {
            assert!(quads.iter().any(|q| {
                q.text.as_deref().is_some_and(|s| s.contains(text))
                    && q.at.y >= l.detail_at().y
                    && q.at.y + q.size.y <= l.rows_y
            }));
        }
        atlas.note = Some("Map full".into());
        quads.clear();
        atlas.draw(&world, &mut quads, SIZE, Some(cursor));
        assert!(quads.iter().any(|q| q.text.as_deref() == Some("Map full")));
    }

    #[test]
    fn the_street_key_fits_without_cutting_an_address_in_half() {
        let world = street();
        let mut atlas = Atlas::default();
        atlas.toggle(&world).unwrap();
        for size in [[960, 600], SIZE] {
            let l = Layout::new(size, &atlas.print, false);
            assert!(l.capacity >= world.settlement.places.len());
            let mut quads = Vec::new();
            atlas.draw(&world, &mut quads, size, Some(l.key(0).0));
            for (i, (_, name)) in world.settlement.places.iter().enumerate() {
                let address = name.split([',', ':']).next().unwrap();
                let line = format!("{:>2}: {address}", i + 1);
                assert!(
                    quads
                        .iter()
                        .any(|q| q.text.as_deref() == Some(line.as_str()))
                );
            }
            for q in quads
                .iter()
                .filter(|q| q.text.is_some() && q.at.x >= l.side.x)
            {
                assert!(q.at.x + q.size.x <= l.side.x + l.wide);
            }
        }
    }

    #[test]
    fn each_description_survives_the_small_map_and_dense_type() {
        let mut world = street();
        let mut atlas = Atlas::default();
        atlas.toggle(&world).unwrap();
        for size in [
            [320, 240],
            [320, 280],
            [320, 320],
            [320, 360],
            [320, 370],
            [320, 372],
            [960, 600],
        ] {
            let l = Layout::new(size, &atlas.print, false);
            if l.font > 0.5 {
                // This word splits at full size but fits at half size.
                world.settlement.places[0].1 =
                    "longunbrokenaddresswithoutanyspaces ".repeat(l.details + 1);
            }
            for (i, (_, name)) in world.settlement.places.iter().enumerate() {
                let mut quads = Vec::new();
                atlas.scroll = i as f32;
                let row = i - l.visible(world.settlement.places.len(), atlas.scroll).start;
                atlas.draw(&world, &mut quads, size, Some(l.key(row).0));
                let text = quads
                    .iter()
                    .filter(|q| {
                        q.colour == INK
                            && q.at.x >= l.side.x
                            && q.at.y >= l.detail_at().y
                            && q.at.y < l.rows_y
                    })
                    .filter_map(|q| q.text.as_deref())
                    .collect::<Vec<_>>()
                    .join(" ");
                assert_eq!(text, name.trim(), "size {size:?}, address {}", i + 1);
                let screen = vec2(size[0] as f32, size[1] as f32);
                assert!(
                    quads.iter().all(
                        |q| q.at.cmpge(Vec2::ZERO).all() && (q.at + q.size).cmple(screen).all()
                    )
                );
            }
        }
    }

    #[test]
    fn long_words_and_lines_wrap_within_the_sidebar() {
        let lines = wrap("the corner shop at the end of Mill Lane", 12);
        assert!(lines.iter().all(|l| l.chars().count() <= 12));
        assert_eq!(lines.join(" "), "the corner shop at the end of Mill Lane");
        let word = "Schoenbrünnerstrasse";
        let parts = wrap(word, 7);
        assert!(parts.iter().all(|s| s.chars().count() <= 7));
        assert_eq!(parts.concat(), word);
    }
}
