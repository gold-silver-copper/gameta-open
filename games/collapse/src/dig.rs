//! The last screen: your own site, 3,200 years later, dug by hand. The soil lies in the order it
//! fell; what the diggers write stands beside what happened.

use crate::clay::{self, Look};
use crate::game::Act;
use crate::sim::remains::{Find, Ground, What};
use crate::sim::{Deed, Event, Score, Seat, World};
use crate::words::{self, Telling};
use board::{Align, Face, State, Ui, rgba};
use gpu::{Color, Rect, rgb};
use seed::Rng;

const ACROSS: usize = 76;
const DOWN: usize = 58;
/// The rows the palace's last year and its first lie at.
const LAST: f32 = 17.0;
const FIRST: f32 = 47.0;

/// What a year leaves that nobody meant to leave. It says nothing of who you were, and is counted
/// in neither measure; it is only what happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relic {
    /// Small graves: a famine.
    Graves,
    /// One pit, many people: a plague.
    Pit,
    /// Another country's pots, made here: people who were let in.
    Pots,
    /// A wall that leans: a quake.
    Crack,
    /// Great jars, all empty: grain given away.
    Jars,
    /// Arrowheads in the gate.
    Arrows,
}

/// What lies there.
#[derive(Clone, Debug, PartialEq)]
pub enum Thing {
    Find(Find),
    Relic(Relic, u16),
}

/// Something in the trench, where it lies (in cells) and what is said of it.
pub struct Buried {
    pub thing: Thing,
    pub told: Telling,
    at: [f32; 2],
    size: [f32; 2],
    pub seen: bool,
}

pub struct Dig {
    pub seat: Seat,
    ground: Ground,
    /// Trowel strokes each cell still takes.
    soil: Vec<u8>,
    pub finds: Vec<Buried>,
    pub shown: Option<usize>,
    pub score: Score,
    /// Every court's result, for the last page.
    pub all: Vec<(Seat, Score)>,
    /// The last page is open.
    pub ended: bool,
    last: Option<[f32; 2]>,
    ash: Option<u16>,
}

impl Dig {
    pub fn new(w: &World, seat: Seat) -> Dig {
        let mut rng = Rng::stream(w.seed(), 0xd16, seat.index() as u64);
        let ground = w.ground(seat);
        let mut finds: Vec<Buried> = Vec::new();
        // The old kings' stones lie together; nobody can tell them apart.
        let mut old = 0;
        let mut things: Vec<(Thing, Telling)> = Vec::new();
        for find in w.finds(seat) {
            let ancient = matches!(&find.what, What::Stone(m) if m.deed == Deed::Ancestors);
            old += usize::from(ancient);
            if !ancient || old == 1 {
                let told = words::telling(w, seat, &find);
                things.push((Thing::Find(find), told));
            }
        }
        things.truncate(18);
        things.extend(
            relics(w, seat)
                .into_iter()
                .map(|(r, y, told)| (Thing::Relic(r, y), told)),
        );
        for (thing, mut told) in things {
            let (year, size) = match &thing {
                Thing::Relic(r, y) => (
                    *y,
                    match r {
                        Relic::Graves | Relic::Pit => [8.5, 4.2],
                        Relic::Pots | Relic::Jars => [8.0, 4.6],
                        Relic::Crack => [5.5, 7.0],
                        Relic::Arrows => [6.0, 3.0],
                    },
                ),
                Thing::Find(f) => (
                    f.year,
                    match &f.what {
                        What::Stone(m) if m.deed == Deed::Ancestors => {
                            [3.4 * old.min(6) as f32 + 1.0, 5.6]
                        }
                        What::Stone(_) => [7.0, 6.0],
                        What::Spolia(_) => [10.0, 4.4],
                        What::Ash(_) => [12.0, 2.8],
                        What::Tablet { .. } | What::Letter(_) => [6.2, 4.4],
                        What::Mud(_) => [6.0, 3.2],
                    },
                ),
            };
            if matches!(&thing, Thing::Find(f) if matches!(&f.what, What::Stone(m) if m.deed == Deed::Ancestors))
            {
                told.title = format!("{old} worn stelae");
            }
            let depth = FIRST - f32::from(year) / f32::from(w.rules.last_year()) * (FIRST - LAST);
            let mut at = [0.0, 0.0];
            for tries in 0..200 {
                let lean = rng.range(-2.0, 2.0) * (1.0 + tries as f32 * 0.04);
                at = [
                    rng.range(1.0, ACROSS as f32 - 1.0 - size[0]),
                    (depth + lean).clamp(LAST - 2.0, DOWN as f32 - 1.0 - size[1]),
                ];
                let apart = |b: &Buried| {
                    b.at[0] > at[0] + size[0] + 0.6
                        || at[0] > b.at[0] + b.size[0] + 0.6
                        || b.at[1] > at[1] + size[1] + 0.5
                        || at[1] > b.at[1] + b.size[1] + 0.5
                };
                if finds.iter().all(apart) {
                    break;
                }
            }
            finds.push(Buried {
                thing,
                told,
                at,
                size,
                seen: false,
            });
        }
        Dig {
            seat,
            ground,
            soil: vec![2; ACROSS * DOWN],
            finds,
            shown: None,
            score: w.score(seat),
            all: Seat::ALL.map(|s| (s, w.score(s))).to_vec(),
            ended: false,
            last: None,
            ash: w.palaces[seat]
                .fate
                .map(|(y, _)| y)
                .filter(|_| ground == Ground::Burned),
        }
    }

    pub fn found(&self) -> usize {
        self.finds.iter().filter(|f| f.seen).count()
    }

    /// Takes the soil away round a place in the trench, in cells.
    pub fn brush(&mut self, at: [f32; 2]) {
        for y in 0..DOWN {
            for x in 0..ACROSS {
                let (dx, dy) = (x as f32 + 0.5 - at[0], y as f32 + 0.5 - at[1]);
                if dx * dx + dy * dy < 13.0
                    && let Some(s) = self.soil.get_mut(y * ACROSS + x)
                {
                    *s = s.saturating_sub(1);
                }
            }
        }
        self.look();
    }

    /// Notes every find that is mostly clear.
    fn look(&mut self) {
        let mut newest = None;
        for (k, f) in self.finds.iter_mut().enumerate().filter(|(_, f)| !f.seen) {
            let (mut clear, mut all) = (0, 0);
            for y in f.at[1] as usize..=(f.at[1] + f.size[1]) as usize {
                for x in f.at[0] as usize..=(f.at[0] + f.size[0]) as usize {
                    all += 1;
                    clear += usize::from(self.soil.get(y * ACROSS + x).is_none_or(|s| *s == 0));
                }
            }
            if clear * 10 >= all * 6 {
                f.seen = true;
                newest = Some(k);
            }
        }
        self.shown = newest.or(self.shown);
    }

    pub fn dig_all(&mut self) {
        self.soil.fill(0);
        self.look();
    }

    /// Draws it, and brushes where the mouse is held.
    pub fn draw(&mut self, ui: &mut Ui<Act>, brushing: bool, time: f64) {
        let whole = ui.whole();
        ui.block(whole);
        ui.paint
            .shape(whole, 0.0, [rgb(0xcfd8d4), rgb(0x8a6a48)], 0.0, 0.0);
        let mut page = whole.shrink(26.0);
        let mut top = page.take_top(74.0);
        let title = top.take_left(page.w * 0.62);
        let mut lines = title;
        ui.write(
            lines.take_top(42.0),
            &format!("{}, 3,200 years later", self.seat.name()),
            34.0,
            Face::SerifBold,
            rgb(0x24140a),
            Align::Left,
        );
        ui.write(
            lines,
            words::ground(self.ground),
            18.0,
            Face::Italic,
            rgb(0x4a3018),
            Align::Left,
        );
        let mut side = page.take_right(390.0);
        page.take_right(20.0);
        let cell = (page.w / ACROSS as f32).min(page.h / DOWN as f32);
        let trench = Rect::new(page.x, page.y, cell * ACROSS as f32, cell * DOWN as f32);
        self.trench(ui, trench, cell, time);
        if brushing && !self.ended {
            if let Some([x, y]) = ui.cursor().filter(|c| trench.contains((c[0], c[1]))) {
                let to = [(x - trench.x) / cell, (y - trench.y) / cell];
                let from = self.last.unwrap_or(to);
                let far = ((to[0] - from[0]).abs() + (to[1] - from[1]).abs()).min(40.0);
                // (A still trowel digs nothing more; each cell a stroke crosses is worked once.)
                if self.last.is_none() || far > 1.4 {
                    let steps = (far / 2.4).ceil().max(1.0);
                    for k in 1..=steps as u32 {
                        let t = k as f32 / steps;
                        self.brush([
                            from[0] + (to[0] - from[0]) * t,
                            from[1] + (to[1] - from[1]) * t,
                        ]);
                    }
                    self.last = Some(to);
                }
            }
        } else {
            self.last = None;
        }
        self.notes(ui, &mut side);
        if self.ended {
            self.last_page(ui);
        }
    }

    fn trench(&mut self, ui: &mut Ui<Act>, r: Rect, cell: f32, time: f64) {
        ui.paint.shape(
            Rect::new(r.x - 6.0, r.y - 4.0, r.w + 12.0, r.h + 12.0),
            8.0,
            [rgba(0x1a0c04, 0.6); 2],
            12.0,
            0.0,
        );
        // What is under the soil: the cleared ground.
        ui.paint
            .shape(r, 4.0, [rgb(0xc7a477), rgb(0x9b7449)], 0.0, 0.0);
        let mut rng = Rng::new(self.seat.index() as u64 + 41);
        for _ in 0..70 {
            let (x, y) = (rng.unit() * r.w, rng.unit() * r.h);
            let (size, turn) = (rng.range(0.25, 0.7) * cell, rng.range(0.0, 6.3));
            let shard = [0.0, 2.2, 4.0].map(|a: f32| {
                [
                    r.x + (x + size * (a + turn).cos()).clamp(0.0, r.w),
                    r.y + (y + size * (a + turn).sin()).clamp(0.0, r.h),
                ]
            });
            ui.paint.poly(
                &shard,
                rgba(if rng.chance(0.5) { 0x9a4a28 } else { 0x7a6248 }, 0.8),
            );
        }
        // Footings: later houses above, the palace's own below.
        for (deep, col, count) in [
            (
                8.0,
                0xa58f72,
                if self.ground == Ground::LivedOn { 7 } else { 0 },
            ),
            (30.0, 0x8f7c64, 5),
            (52.0, 0x7d6b56, 6),
        ] {
            for _ in 0..count {
                let x = r.x + rng.unit() * r.w * 0.86;
                let wide = rng.range(4.0, 9.0) * cell;
                for k in 0..2 {
                    let y = r.y + (deep + rng.range(-2.0, 2.0) * 0.4 + k as f32 * 1.3) * cell;
                    ui.paint.shape(
                        Rect::new(x + k as f32 * 5.0, y, wide, cell * 1.15),
                        2.0,
                        [rgb(col), rgb(col).mix(rgb(0), 0.2)],
                        0.0,
                        0.0,
                    );
                }
            }
        }
        for (k, b) in self.finds.iter().enumerate() {
            let at = Rect::new(
                r.x + b.at[0] * cell,
                r.y + b.at[1] * cell,
                b.size[0] * cell,
                b.size[1] * cell,
            );
            picture(ui, at, b, k);
        }
        // The soil, layer over layer: turf, the towns that came after, the palace's century.
        let burned = self
            .ash
            .map(|y| FIRST - f32::from(y) / 100.0 * (FIRST - LAST));
        for y in 0..DOWN {
            for x in 0..ACROSS {
                let left = self.soil.get(y * ACROSS + x).copied().unwrap_or(0);
                if left == 0 {
                    continue;
                }
                let along = x as f32 / ACROSS as f32;
                let bend = 1.5 * (along * 9.0).sin() + 0.8 * (along * 23.0 + 1.0).sin();
                let deep = y as f32 + bend;
                let grain = seed::unit(seed::cell(7, 1, x as i64, y as i64));
                let colour = layer(deep, burned, self.ground).mix(rgb(0x000000), 0.09 * grain);
                let colour = if left == 1 {
                    colour.mix(rgb(0xc7a477), 0.35).with_alpha(0.82)
                } else {
                    colour
                };
                let c = Rect::new(
                    r.x + x as f32 * cell - 0.4,
                    r.y + y as f32 * cell - 0.4,
                    cell + 0.8,
                    cell + 0.8,
                );
                ui.paint.rect(c, 0.0, colour);
                if grain > 0.965 {
                    ui.paint.disc(
                        [c.x + cell * 0.4, c.y + cell * 0.6],
                        cell * 0.16,
                        colour.mix(rgb(0xffffff), 0.25),
                    );
                }
            }
        }
        let later = if self.ground == Ground::LivedOn {
            "Later towns"
        } else {
            "Windblown dust"
        };
        for (deep, name) in [
            (1.8, "Now"),
            (9.0, later),
            (LAST, "1150 BC"),
            ((FIRST + LAST) * 0.5, "1200 BC"),
            (FIRST, "1250 BC"),
        ] {
            let line = Rect::new(r.right() - 132.0, r.y + deep * cell - 10.0, 126.0, 22.0);
            ui.write(
                line,
                name,
                15.0,
                Face::Italic,
                rgba(0xfff4dd, 0.85),
                Align::Right,
            );
        }
        if self.found() == 0 && !self.ended {
            let pulse = 0.75 + 0.25 * (time * 3.0).sin() as f32;
            let words = "Hold the left button and brush the soil away";
            let line = Rect::new(r.x, r.y + r.h * 0.42, r.w, 40.0);
            ui.write(
                line,
                words,
                26.0,
                Face::SerifBold,
                rgba(0xfff4dd, pulse),
                Align::Centre,
            );
        }
    }

    fn notes(&mut self, ui: &mut Ui<Act>, side: &mut Rect) {
        let t = ui.theme;
        let mut foot = side.take_bottom(104.0);
        let mut r = ui.panel(*side);
        ui.heading(
            r.take_top(34.0),
            &format!("Field notes: {} of {}", self.found(), self.finds.len()),
        );
        r.take_top(8.0);
        let mut card = r.take_top(330.0);
        if let Some(b) = self.shown.and_then(|k| self.finds.get(k)) {
            ui.write(
                card.take_top(30.0),
                &b.told.title,
                20.0,
                Face::SerifBold,
                t.text,
                Align::Left,
            );
            let about = match &b.thing {
                Thing::Find(f) if f.weight > 0.0 => {
                    format!(
                        "{:.0}% of it can be read. It speaks of you.",
                        f.whole * 100.0
                    )
                }
                _ => "It says nothing of who you were.".into(),
            };
            ui.write(
                card.take_top(22.0),
                &about,
                15.0,
                Face::Italic,
                t.dim,
                Align::Left,
            );
            card.take_top(6.0);
            ui.write(
                card.take_top(24.0),
                "The diggers write",
                16.0,
                Face::Bold,
                t.accent,
                Align::Left,
            );
            let high = ui.text(card, &b.told.reading);
            card.take_top(high + 12.0);
            let word = if b.told.wrong {
                "What it was"
            } else {
                "What it was, and they are right"
            };
            ui.write(
                card.take_top(24.0),
                word,
                16.0,
                Face::Bold,
                rgb(0x7a1f12),
                Align::Left,
            );
            ui.text(card, &b.told.truth);
        } else {
            ui.text(card, "Each thing you uncover is read twice: once by the people who dig it up, and once by you, who were there.");
        }
        let finds = &self.finds;
        let seen: Vec<usize> = (0..finds.len())
            .filter(|k| finds.get(*k).is_some_and(|f| f.seen))
            .collect();
        let shown = self.shown;
        ui.list("finds", r, 30.0, seen.len(), |ui, i, row| {
            if let Some((k, b)) = seen.get(i).and_then(|k| Some((*k, finds.get(*k)?))) {
                let state = if shown == Some(k) {
                    State::On
                } else {
                    State::Plain
                };
                ui.button(
                    Rect::new(row.x, row.y + 1.0, row.w - 4.0, row.h - 3.0),
                    &b.told.title,
                    state,
                    Act::Find(k),
                );
            }
        });
        foot.take_top(12.0);
        ui.button(
            foot.take_top(40.0),
            "Dig out the rest",
            if self.found() < self.finds.len() {
                State::Plain
            } else {
                State::Off
            },
            Act::DigAll,
        );
        foot.take_top(8.0);
        ui.button(
            foot.take_top(42.0),
            "Close the dig: what was it worth?",
            if self.found() > 0 {
                State::On
            } else {
                State::Plain
            },
            Act::Judge,
        );
    }

    fn last_page(&self, ui: &mut Ui<Act>) {
        let t = ui.theme;
        let mut r = ui.modal(940.0, 640.0);
        let (name, line) = words::verdict(self.score.lived, self.score.remembered, self.ground);
        ui.write(
            r.take_top(56.0),
            name,
            40.0,
            Face::SerifBold,
            t.text,
            Align::Centre,
        );
        ui.write(
            r.take_top(30.0),
            line,
            19.0,
            Face::Italic,
            t.dim,
            Align::Centre,
        );
        r.take_top(14.0);
        let mut foot = r.take_bottom(44.0);
        let mut left = r.take_left(r.w * 0.5);
        let chart = r.shrink(18.0);
        for (what, v, about) in [
            (
                "Lived",
                self.score.lived,
                "Everyone under your roof or in your villages at the end, and your own people wherever they went, for each of those you began with.",
            ),
            (
                "Remembered",
                self.score.remembered,
                "Stone, fired clay, and copies in other archives, by how much of each can still be read.",
            ),
            (
                "Legacy",
                self.score.legacy(),
                "The square root of the one times the other. Neither alone is worth anything.",
            ),
        ] {
            let mut head = left.take_top(28.0);
            ui.write(
                head.take_left(head.w - 70.0),
                what,
                20.0,
                Face::SerifBold,
                t.text,
                Align::Left,
            );
            ui.write(
                head,
                &format!("{v:.0}"),
                24.0,
                Face::SerifBold,
                t.accent,
                Align::Right,
            );
            let bar = left.take_top(10.0);
            ui.paint.rect(bar, 5.0, t.edge.with_alpha(0.35));
            ui.paint.rect(
                Rect::new(bar.x, bar.y, bar.w * v / 100.0, bar.h),
                5.0,
                t.accent,
            );
            left.take_top(5.0);
            let high = ui.text(left, about);
            left.take_top(high + 14.0);
        }
        let mine = self.score.legacy();
        let better = self
            .all
            .iter()
            .filter(|(s, v)| *s != self.seat && v.legacy() > mine)
            .count();
        let rank = match better {
            0 => "No court of the ten left more.".to_string(),
            n => format!("{n} of the other nine courts left more."),
        };
        ui.write(
            left.take_top(28.0),
            &rank,
            19.0,
            Face::SerifBold,
            t.text,
            Align::Left,
        );
        // The ten courts between the two measures.
        ui.paint.rect(chart, 6.0, rgba(0x3a2010, 0.22));
        ui.write(
            Rect::new(chart.x, chart.bottom() - 26.0, chart.w - 8.0, 22.0),
            "more lived",
            15.0,
            Face::Italic,
            t.dim,
            Align::Right,
        );
        ui.write(
            Rect::new(chart.x + 8.0, chart.y + 4.0, 160.0, 22.0),
            "more remembered",
            15.0,
            Face::Italic,
            t.dim,
            Align::Left,
        );
        let at = |s: &Score| {
            [
                chart.x + 14.0 + (chart.w - 96.0) * s.lived / 100.0,
                chart.bottom() - 30.0 - (chart.h - 66.0) * s.remembered / 100.0,
            ]
        };
        for (seat, s) in &self.all {
            let me = *seat == self.seat;
            let p = at(s);
            ui.paint.disc(
                p,
                if me { 8.0 } else { 5.0 },
                if me { t.accent } else { t.dim },
            );
            let words = Rect::new(p[0] + 10.0, p[1] - 11.0, 110.0, 22.0);
            ui.write(
                words,
                seat.name(),
                14.0,
                if me { Face::Bold } else { t.face },
                if me { t.accent } else { t.dim },
                Align::Left,
            );
        }
        ui.button(
            foot.take_left(220.0),
            "Back to the trench",
            State::Plain,
            Act::Judge,
        );
        ui.button(
            foot.take_right(260.0),
            "Another century",
            State::On,
            Act::Title,
        );
    }
}

fn layer(deep: f32, burned: Option<f32>, ground: Ground) -> Color {
    if let Some(ash) = burned
        && (deep - ash).abs() < 1.6
    {
        return rgb(0x2a201c);
    }
    match deep {
        d if d < 3.2 => rgb(0x5f7038),
        d if d < LAST - 1.0 => match ground {
            Ground::LivedOn if (d * 0.45) as i32 % 2 == 0 => rgb(0x8b6a4a),
            Ground::LivedOn => rgb(0x6d5038),
            _ => rgb(0xb79663).mix(rgb(0x9a7a4c), (d / LAST).clamp(0.0, 1.0)),
        },
        d if d < 31.0 => rgb(0x84583a),
        d if d < FIRST + 1.5 => rgb(0x704830),
        _ => rgb(0x5d3b28),
    }
}

/// A find as it lies there.
fn picture(ui: &mut Ui<Act>, r: Rect, b: &Buried, k: usize) {
    let p = &mut ui.paint;
    let find = match &b.thing {
        Thing::Find(f) => f,
        Thing::Relic(relic, _) => {
            remnant(ui, r, *relic);
            if b.seen && ui.press(r, Act::Find(k)) {
                ui.paint
                    .frame(r.shrink(-3.0), 6.0, 2.0, rgba(0xffe2a8, 0.9));
            }
            return;
        }
    };
    let whole = find.whole;
    match &find.what {
        What::Stone(m) if m.deed == Deed::Ancestors => {
            let wide = 3.4 * r.h / 5.6;
            let mut x = r.x;
            let mut i = 0;
            while x + wide <= r.right() + 1.0 {
                let c = Rect::new(
                    x,
                    r.y + if i % 2 == 0 { 0.0 } else { r.h * 0.12 },
                    wide * 0.84,
                    r.h * 0.88,
                );
                p.shape(c, wide * 0.36, [rgb(0xcfc7b2), rgb(0x8f8672)], 0.0, 0.0);
                for line in 0..3 {
                    let y = c.y + c.h * (0.35 + 0.17 * line as f32);
                    p.rect(
                        Rect::new(c.x + c.w * 0.2, y, c.w * 0.5, 2.0),
                        1.0,
                        rgba(0x4a4234, 0.35),
                    );
                }
                x += wide;
                i += 1;
            }
        }
        What::Stone(_) => {
            p.shape(
                Rect::new(r.x + 2.0, r.y + 4.0, r.w, r.h),
                6.0,
                [rgba(0x1a0c04, 0.45); 2],
                5.0,
                0.0,
            );
            p.shape(r, 5.0, [rgb(0xd9d2c0), rgb(0xa39a86)], 0.0, 0.0);
            for line in 0..3 {
                let y = r.y + r.h * (0.2 + 0.25 * line as f32);
                let long = r.w * if line == 2 { 0.5 } else { 0.8 } * (0.5 + 0.5 * whole);
                p.rect(
                    Rect::new(r.x + r.w * 0.1, y, long, r.h * 0.09),
                    1.0,
                    rgba(0x4a4234, 0.7),
                );
            }
            p.path(
                &[
                    [r.x + r.w * 0.62, r.y],
                    [r.x + r.w * 0.7, r.y + r.h * 0.4],
                    [r.x + r.w * 0.58, r.bottom()],
                ],
                2.0,
                rgba(0x3a3226, 0.7),
            );
        }
        What::Spolia(_) => {
            for row in 0..2 {
                for col in 0..4 {
                    let w = r.w / 4.0;
                    let x = r.x + w * col as f32 + if row == 1 { w * 0.2 } else { 0.0 };
                    let c = Rect::new(x, r.y + r.h * 0.5 * row as f32, w - 2.0, r.h * 0.5 - 2.0);
                    p.shape(c, 2.0, [rgb(0xc8bfa9), rgb(0x978d78)], 0.0, 0.0);
                    if (row + col) % 3 == 0 {
                        p.rect(
                            Rect::new(c.x + 4.0, c.y + c.h * 0.5, c.w * 0.6, 2.0),
                            0.0,
                            rgba(0x4a4234, 0.7),
                        );
                    }
                }
            }
        }
        What::Ash(_) => p.shape(r, r.h * 0.5, [rgb(0x2a1d18), rgb(0x120c0a)], 6.0, 0.0),
        What::Mud(_) => p.shape(r, r.h * 0.45, [rgb(0x7d7468), rgb(0x5c5449)], 3.0, 0.0),
        What::Tablet { .. } | What::Letter(_) => {
            let look = Look {
                fired: 1.0,
                glow: 0.0,
                offered: false,
                over: false,
            };
            clay::slab(p, r, look);
            clay::scribble(
                p,
                Rect::new(
                    r.x + r.w * 0.1,
                    r.y + r.h * 0.2,
                    r.w * 0.8 * whole,
                    r.h * 0.26,
                ),
                k as u64 * 3 + 1,
                look,
            );
            clay::scribble(
                p,
                Rect::new(
                    r.x + r.w * 0.1,
                    r.y + r.h * 0.56,
                    r.w * 0.6 * whole,
                    r.h * 0.26,
                ),
                k as u64 * 3 + 2,
                look,
            );
        }
    }
    if b.seen && ui.press(r, Act::Find(k)) {
        ui.paint
            .frame(r.shrink(-3.0), 6.0, 2.0, rgba(0xffe2a8, 0.9));
    }
}

/// What the chronicle of this palace left in its ground, one of each kind, the worst of each.
fn relics(w: &World, me: Seat) -> Vec<(Relic, u16, Telling)> {
    let mut all: Vec<(Relic, u16, Telling)> = Vec::new();
    let mut put = |r: Relic, year: u16, title: &str, reading: String, truth: String| {
        let told = Telling {
            title: title.into(),
            reading,
            truth,
            wrong: true,
        };
        all.push((r, year, told));
    };
    let mine = |f: &dyn Fn(&Event) -> Option<f32>| {
        let years = w.log.iter().filter_map(|(y, e)| Some((*y, *e, f(e)?)));
        years
            .max_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(y, e, _)| (y, e))
    };
    let bc = words::bc;
    if let Some((y, Event::Hunger(_, share))) = mine(&|e| match e {
        Event::Hunger(s, share) if *s == me && *share > 0.12 => Some(*share),
        _ => None,
    }) {
        let truth = format!(
            "The hunger of {} BC. {:.0} in 100 had no bread; the smallest went first.",
            bc(y),
            share * 100.0
        );
        put(
            Relic::Graves,
            y,
            "A row of small graves",
            "A cemetery for children, probably of a cult.".into(),
            truth,
        );
    }
    if let Some((y, _)) = mine(&|e| matches!(e, Event::Plague(s) if *s == me).then_some(1.0)) {
        put(
            Relic::Pit,
            y,
            "One pit, many people",
            "Killed together: the last stand of the garrison.".into(),
            format!(
                "The plague of {} BC. Nobody had the strength to dig more than one.",
                bc(y)
            ),
        );
    }
    if let Some((y, Event::Admitted(_, from, many))) = mine(&|e| match e {
        Event::Admitted(host, _, many) if *host == me => Some(*many),
        _ => None,
    }) {
        put(
            Relic::Pots,
            y,
            "Foreign pots, made of local clay",
            format!(
                "Invaders from the land of {} took the town about this time.",
                from.name()
            ),
            format!(
                "{} people of {} stood at the gate in {} BC, and you gave them land.",
                words::people(many),
                from.name(),
                bc(y)
            ),
        );
    }
    if let Some((y, _)) = mine(&|e| matches!(e, Event::Quake(s) if *s == me).then_some(1.0)) {
        put(
            Relic::Crack,
            y,
            "A wall that leans",
            "Careless building, typical of a declining age.".into(),
            format!(
                "The ground shook in {} BC. It was the best wall you had.",
                bc(y)
            ),
        );
    }
    if let Some((y, e)) = mine(&|e| match e {
        Event::Aided(a, _, much) if *a == me => Some(*much),
        Event::Fed(host, _, many) if *host == me => Some(*many),
        _ => None,
    }) {
        let whom = match e {
            Event::Aided(_, b, _) | Event::Fed(_, b, _) => b.name(),
            _ => "others",
        };
        put(
            Relic::Jars,
            y,
            "Great jars, all of them empty",
            "The treasury, thoroughly looted.".into(),
            format!(
                "Nobody looted them. In {} BC the grain went to the hungry of {whom}.",
                bc(y)
            ),
        );
    }
    if let Some((y, Event::Plundered(_, by))) =
        mine(&|e| matches!(e, Event::Plundered(s, _) if *s == me).then_some(1.0))
    {
        put(
            Relic::Arrows,
            y,
            "Arrowheads in the gate",
            "The armoury was here.".into(),
            format!(
                "They came through it in {} BC. They were people of {}.",
                bc(y),
                by.name()
            ),
        );
    }
    all
}

/// What nobody meant to leave, as it lies.
fn remnant(ui: &mut Ui<Act>, r: Rect, relic: Relic) {
    let p = &mut ui.paint;
    let bone = rgb(0xe6dcc4);
    match relic {
        Relic::Graves => {
            for i in 0..3 {
                let w = r.w / 3.0;
                let c = Rect::new(
                    r.x + w * i as f32 + 3.0,
                    r.y + r.h * 0.1,
                    w - 6.0,
                    r.h * 0.8,
                );
                p.shape(c, c.h * 0.3, [rgb(0x6b4a30), rgb(0x4f3420)], 2.0, 0.0);
                let mid = c.x + c.w * 0.5;
                p.disc([mid, c.y + c.h * 0.24], c.h * 0.12, bone);
                p.line([mid, c.y + c.h * 0.36], [mid, c.y + c.h * 0.66], 2.5, bone);
                for k in 0..3 {
                    let y = c.y + c.h * (0.42 + 0.09 * k as f32);
                    p.line([mid - c.w * 0.14, y], [mid + c.w * 0.14, y], 1.6, bone);
                }
                p.line(
                    [mid, c.y + c.h * 0.66],
                    [mid + c.w * 0.14, c.y + c.h * 0.88],
                    2.2,
                    bone,
                );
            }
        }
        Relic::Pit => {
            p.shape(r, r.h * 0.45, [rgb(0x5d4029), rgb(0x40291a)], 3.0, 0.0);
            let mut rng = Rng::new(5);
            for _ in 0..13 {
                let at = [
                    r.x + r.w * rng.range(0.12, 0.88),
                    r.y + r.h * rng.range(0.22, 0.8),
                ];
                let turn = rng.range(0.0, 6.3);
                let to = [at[0] + 13.0 * turn.cos(), at[1] + 7.0 * turn.sin()];
                p.line(at, to, 2.6, bone.mix(rgb(0x6b4a30), 0.25));
                p.disc(at, 3.6, bone);
            }
        }
        Relic::Pots | Relic::Jars => {
            let great = relic == Relic::Jars;
            for i in 0..3 {
                let w = r.w / 3.0;
                let mid = r.x + w * (i as f32 + 0.5);
                let (body, dark) = if great {
                    (0xb0744a, 0x7c4a2a)
                } else {
                    (0xe0b890, 0x9a4a28)
                };
                let tall = if great { r.h } else { r.h * 0.72 };
                let top = r.bottom() - tall;
                p.shape(
                    Rect::new(mid - w * 0.36, top + tall * 0.2, w * 0.72, tall * 0.8),
                    w * 0.3,
                    [rgb(body), rgb(dark)],
                    0.0,
                    0.0,
                );
                p.rect(
                    Rect::new(mid - w * 0.2, top, w * 0.4, tall * 0.26),
                    2.0,
                    rgb(body),
                );
                if great {
                    p.shape(
                        Rect::new(mid - w * 0.17, top + 1.0, w * 0.34, tall * 0.1),
                        3.0,
                        [rgb(0x1a0e08); 2],
                        0.0,
                        0.0,
                    );
                } else {
                    for k in 0..2 {
                        let y = top + tall * (0.42 + 0.16 * k as f32);
                        p.rect(
                            Rect::new(mid - w * 0.35, y, w * 0.7, 2.5),
                            0.0,
                            rgb(0x7a2c18),
                        );
                    }
                    p.ring([mid, top + tall * 0.5], w * 0.12, 2.0, rgb(0x7a2c18));
                }
            }
        }
        Relic::Crack => {
            for row in 0..5 {
                let y = r.y + r.h * 0.2 * row as f32;
                let lean = r.w * 0.09 * (4 - row) as f32;
                for k in 0..2 {
                    let w = r.w * 0.3;
                    let c = Rect::new(r.x + lean + w * k as f32, y, w - 2.0, r.h * 0.2 - 2.0);
                    p.shape(c, 2.0, [rgb(0xb5a88f), rgb(0x857a66)], 0.0, 0.0);
                }
            }
        }
        Relic::Arrows => {
            for i in 0..5 {
                let x = r.x + r.w * (0.1 + 0.18 * i as f32);
                let y = r.y + r.h * (0.3 + 0.12 * (i * 7 % 5) as f32);
                p.poly(
                    &[[x, y - 7.0], [x + 5.0, y + 6.0], [x - 5.0, y + 6.0]],
                    rgb(0x4f8a72),
                );
                p.line([x, y + 5.0], [x, y + 11.0], 2.0, rgb(0x3f6f5c));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::{company, play};
    use crate::sim::Rules;

    #[test]
    fn everything_buried_can_be_found() {
        for seed in 0..6 {
            let w = play(World::new(seed, Rules::default()), &company(seed), |_| {});
            for seat in Seat::ALL {
                let mut dig = Dig::new(&w, seat);
                assert!(!dig.finds.is_empty() && dig.found() == 0);
                for y in 0..DOWN {
                    for x in 0..ACROSS {
                        dig.brush([x as f32, y as f32]);
                    }
                }
                assert_eq!(dig.found(), dig.finds.len());
            }
        }
    }
}
