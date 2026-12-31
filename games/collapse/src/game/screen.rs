//! What is drawn over the map: the title, the desk, the tablets.

use super::{Act, Game, LESSONS, PROVINCES, Stage, colour};
use crate::clay::{self, Look};
use crate::sim::remains::Score;
use crate::sim::{
    Clay, Good, HOUSEHOLDS, MOST_WALLS, Order, Pact, RAISE_COST, Region, SOOTHE_COST, SPARK, Seat,
    Tablet, bots,
};
use crate::words;
use board::{Align, Face, Name, Now, State, Ui, rgba};
use gpu::{Rect, rgb};

type Screen = Ui<Act>;

const INK: u32 = 0x24140a;
const ALARM: u32 = 0x8c1f12;

fn sky(rain: f32) -> (&'static str, u32) {
    match rain {
        r if r < 0.62 => ("drought", 0xb03a1c),
        r if r < 0.85 => ("dry", 0xd9923a),
        r if r < 1.12 => ("fair", 0x6f9a4a),
        _ => ("good rain", 0x2f74b0),
    }
}

/// How the other court would take it, from this court's guess at its books.
fn guess(lean: f32) -> (&'static str, u32) {
    match lean {
        v if v < -0.8 => ("They would be insulted.", ALARM),
        v if v < 0.1 => ("They would refuse.", ALARM),
        v if v < 0.35 => ("It could go either way.", 0x8a5a10),
        v if v < 1.2 => ("They would probably seal it.", 0x2f5a24),
        _ => ("They would seal it gladly.", 0x2f5a24),
    }
}

impl Game {
    pub(super) fn screen(&mut self, ui: &mut Screen, now: &Now) {
        let held = self.held;
        if let Stage::Dig(dig) = &mut self.stage {
            dig.draw(ui, held, now.time);
            return;
        }
        self.map(ui, now);
        if let (Some(s), Stage::Play) = (self.c.court, &self.stage)
            && self.looked != Some(s)
        {
            self.looked = Some(s);
            let site = s.site();
            let page = Game::middle(ui, 330.0);
            let edge = ui.width() - 370.0;
            let free = ui
                .at(site.lat, site.lon)
                .is_some_and(|[x, y]| y < page.y && y > 90.0 && x > 350.0 && x < edge);
            self.hidden = (!free).then_some(s);
        }
        if matches!(self.stage, Stage::Title) {
            self.title(ui);
        } else {
            self.top(ui);
            self.home(ui);
            self.desk(ui);
            self.shelf(ui, now);
            if let Some(d) = self.c.draft {
                self.draft(ui, d);
            } else if let Some(id) = self.c.tablet {
                self.tablet(ui, id, now);
            } else if let Some(s) = self.c.court {
                self.court(ui, s);
            }
            self.lesson(ui);
            self.banner(ui, now);
        }
        if self.help {
            help(ui);
        }
    }

    /// A palace is gone: the whole world stops to hear it.
    fn banner(&self, ui: &mut Screen, now: &Now) {
        let Some((what, why, at)) = &self.banner else {
            return;
        };
        let since = (now.time - at) as f32;
        if since > 6.0 {
            return;
        }
        let fade = (since * 3.0).min(1.0) * ((6.0 - since) * 1.2).min(1.0);
        let r = Rect::new(330.0, ui.height() * 0.3, ui.width() - 682.0, 104.0);
        let (clear, full) = (rgba(0x140804, 0.0), rgba(0x140804, 0.78 * fade));
        let edge = |y: f32| Rect::new(r.x, y, r.w, 40.0);
        ui.paint
            .shape(edge(r.y - 20.0), 0.0, [clear, full], 0.0, 0.0);
        let middle = Rect::new(r.x, r.y + 20.0, r.w, r.h - 40.0);
        ui.paint.rect(middle, 0.0, full);
        ui.paint
            .shape(edge(r.bottom() - 20.0), 0.0, [full, clear], 0.0, 0.0);
        let line = Rect::new(r.x, r.y + 2.0, r.w, 58.0);
        ui.write(
            line,
            what,
            44.0,
            Face::SerifBold,
            rgba(0xffc27a, fade),
            Align::Centre,
        );
        let line = Rect::new(r.x, r.y + 60.0, r.w, 30.0);
        ui.write(
            line,
            why,
            19.0,
            Face::Italic,
            rgba(0xf6e3cb, fade),
            Align::Centre,
        );
    }

    /// Palaces, people on the road, armies and names.
    fn map(&self, ui: &mut Screen, now: &Now) {
        let (w, title) = (&self.c.seen, matches!(self.stage, Stage::Title));
        let me = if title { self.pick } else { self.c.me };
        let mut names = Vec::new();
        for seat in Seat::ALL {
            let site = seat.site();
            let Some([x, y]) = ui.at(site.lat, site.lon) else {
                continue;
            };
            let p = &w.palaces[seat];
            let k = 9.0 + p.people().sqrt() * 2.2;
            let fresh = self
                .c
                .smoke
                .iter()
                .rev()
                .find(|(s, _)| *s == seat)
                .map(|(_, t)| (now.time - t) as f32);
            if p.standing() {
                palace(ui, [x, y], k, colour(seat), p.walls);
            } else {
                ruin(ui, [x, y], k, fresh, now.time as f32);
            }
            if seat == me {
                ui.paint
                    .ring([x, y - k * 0.3], k * 1.5, 2.5, rgba(0xffe2a8, 0.95));
            }
            let act = if title {
                Act::Pick(seat)
            } else {
                Act::Court(seat)
            };
            let over = ui.spot([x, y - k * 0.3], k * 1.2, act);
            if over || self.c.court == Some(seat) {
                ui.paint
                    .ring([x, y - k * 0.3], k * 1.5, 2.0, rgba(0xffffff, 0.9));
            }
            if self.c.lesson == 0 && !title && seat == self.c.teacher() {
                let beat = (now.time as f32 * 1.4).fract();
                ui.paint.ring(
                    [x, y - k * 0.3],
                    k * (1.4 + 1.6 * beat),
                    3.0,
                    rgba(0x1f4e8c, 1.0 - beat),
                );
            }
            let words = if p.standing() {
                seat.name().to_string()
            } else {
                format!("{} (ruins)", seat.name())
            };
            let name = Name {
                face: if seat == me {
                    Face::SerifBold
                } else {
                    Face::Serif
                },
                // Your own is always written.
                rank: if seat == me { 99.0 } else { p.people() },
                halo: rgba(0xf0d8b4, 0.75),
                ..Name::new(
                    (site.lat, site.lon),
                    words,
                    if seat == me { 21.0 } else { 18.0 },
                    rgb(INK),
                )
            };
            names.push(name.under(k * 0.55));
        }
        if !title {
            self.roads(ui, now);
        }
        ui.names(&names);
    }

    /// Bands and armies, moving as the year does.
    fn roads(&self, ui: &mut Screen, now: &Now) {
        let w = &self.c.seen;
        for b in &w.bands {
            let (a, z) = (b.at.site(), b.to.site());
            let t = f64::from(0.25 + 0.6 * self.c.clock);
            let near = if b.at == b.to { 0.0 } else { t };
            let at = ui.at(
                a.lat + (z.lat - a.lat) * near + 0.35,
                a.lon + (z.lon - a.lon) * near + 0.3,
            );
            let Some([x, y]) = at else { continue };
            let count = (b.people() * 3.0).ceil().clamp(2.0, 26.0) as usize;
            let c = colour(b.mostly());
            let angry = b.temper >= 0.45;
            for i in 0..count {
                let turn = i as f32 * 2.4;
                let r = 3.2 * (i as f32).sqrt();
                let step = (now.time as f32 * 5.0 + i as f32).sin() * 0.8;
                let at = [x + r * turn.cos() * 1.3, y + r * turn.sin() * 0.8 + step];
                ui.paint
                    .disc([at[0] + 0.8, at[1] + 1.4], 2.6, rgba(0x1a0c04, 0.5));
                ui.paint.disc(at, 2.5, rgb(c));
            }
            let mine = b.lead == Some(self.c.me);
            let size = 7.0 + 3.2 * (count as f32).sqrt() * 1.4;
            if mine || angry {
                ui.paint.ring(
                    [x, y],
                    size,
                    2.0,
                    if mine {
                        rgba(0xffe2a8, 0.95)
                    } else {
                        rgba(ALARM, 0.85)
                    },
                );
            }
            let r = Rect::new(x - size, y - size, 2.0 * size, 2.0 * size);
            let to = if b.at == b.to {
                "staying where they are".into()
            } else {
                format!("on the road to {}", b.to.name())
            };
            let mood = if angry {
                "They will take what they are refused."
            } else {
                "They ask for bread."
            };
            ui.tip(
                r,
                &format!(
                    "{} people of {}, {to}. {mood}",
                    words::people(b.people()),
                    b.mostly().name()
                ),
            );
        }
        for (from, p) in w.palaces.iter() {
            let Some((to, _)) = p.marching else { continue };
            let (a, z) = (from.site(), to.site());
            let t = f64::from(self.c.clock) * 0.8;
            if let Some([x, y]) = ui.at(a.lat + (z.lat - a.lat) * t, a.lon + (z.lon - a.lon) * t) {
                ui.paint.poly(
                    &[[x - 11.0, y + 8.0], [x, y - 12.0], [x + 11.0, y + 8.0]],
                    rgb(ALARM),
                );
                ui.paint.poly(
                    &[[x - 6.0, y + 5.0], [x, y - 6.0], [x + 6.0, y + 5.0]],
                    rgb(colour(from)),
                );
                ui.tip(
                    Rect::new(x - 12.0, y - 12.0, 24.0, 24.0),
                    &format!("The army of {}, bound for {}.", from.name(), to.name()),
                );
            }
        }
    }

    fn title(&self, ui: &mut Screen) {
        let t = ui.theme;
        let h = ui.height();
        let mut r = ui.panel(Rect::new(36.0, 36.0, 520.0, h - 72.0));
        ui.write(
            r.take_top(76.0),
            "COLLAPSE",
            62.0,
            Face::SerifBold,
            t.text,
            Align::Left,
        );
        ui.write(
            r.take_top(30.0),
            "1250 to 1150 BC, and 3,200 years after",
            21.0,
            Face::Italic,
            t.dim,
            Align::Left,
        );
        r.take_top(12.0);
        let about = "Ten palaces live on each other's bronze and bread. A dry century is coming. You will not keep them all standing, perhaps not even your own.\n\nEverything you promise is written on clay. Wet clay can be changed, by you or by whoever carries it. Fired clay cannot, and it is all that anyone will ever dig up.";
        let high = ui.text(r, about);
        r.take_top(high + 16.0);
        ui.heading(
            r.take_top(32.0),
            &format!("Your court: {}", self.pick.name()),
        );
        r.take_top(6.0);
        let high = ui.text(r, character(self.pick));
        r.take_top(high + 10.0);
        ui.write(
            r.take_top(24.0),
            "Or choose another on the map.",
            16.0,
            Face::Italic,
            t.dim,
            Align::Left,
        );
        let small = "The places, the goods and the droughts are history. The causes of the collapse are disputed; the numbers, the treaties and what follows here are invented.";
        let foot = r.take_bottom(66.0);
        for (i, line) in ui
            .paint
            .wrap(small, 14.0, Face::Italic, foot.w)
            .iter()
            .enumerate()
        {
            ui.write(
                Rect::new(foot.x, foot.y + 19.0 * i as f32, foot.w, 20.0),
                line,
                14.0,
                Face::Italic,
                t.dim,
                Align::Left,
            );
        }
        r.take_bottom(8.0);
        let row = r.take_bottom(46.0);
        ui.button(
            Rect::new(row.x, row.y, row.w * 0.6, row.h),
            "Begin the century",
            State::On,
            Act::Start,
        );
        let state = if self.can_continue {
            State::Plain
        } else {
            State::Off
        };
        ui.button(
            Rect::new(row.x + row.w * 0.63, row.y, row.w * 0.37, row.h),
            "Continue",
            state,
            Act::Continue,
        );
    }

    /// The year, the sky, the seals, and time.
    fn top(&self, ui: &mut Screen) {
        let (c, w) = (&self.c, &self.c.seen);
        let t = ui.theme;
        let mut r = ui.panel(Rect::new(12.0, 10.0, ui.width() - 24.0, 62.0));
        r = Rect::new(r.x, r.y - 4.0, r.w, r.h + 8.0);
        let mut year = r.take_left(152.0);
        ui.write(
            year.take_top(30.0),
            &format!("{} BC", w.year_bc()),
            29.0,
            Face::SerifBold,
            t.text,
            Align::Left,
        );
        year.take_top(3.0);
        let bar = year.take_top(5.0);
        ui.paint.rect(bar, 2.5, t.edge.with_alpha(0.35));
        ui.paint.rect(
            Rect::new(bar.x, bar.y, bar.w * c.clock, bar.h),
            2.5,
            t.accent,
        );
        r.take_left(22.0);
        let region = c.me.site().region;
        let omens = r.take_left(330.0);
        ui.write(
            Rect::new(omens.x, omens.y - 2.0, omens.w, 20.0),
            &format!("Omens for {}", region.name()),
            15.0,
            Face::Italic,
            t.dim,
            Align::Left,
        );
        for (k, (when, rain)) in [
            ("this year", w.omens.now),
            ("next", w.omens.next),
            ("after", w.omens.after),
        ]
        .into_iter()
        .enumerate()
        {
            let (word, c) = sky(rain[region]);
            let x = omens.x + 114.0 * k as f32;
            ui.paint.disc([x + 8.0, omens.y + 31.0], 7.0, rgb(c));
            ui.write(
                Rect::new(x + 20.0, omens.y + 20.0, 94.0, 22.0),
                word,
                16.0,
                t.face,
                t.text,
                Align::Left,
            );
            let all: Vec<String> = Region::ALL
                .map(|g| format!("{}: {}", g.name(), sky(rain[g]).0))
                .to_vec();
            let sure = [
                "The readers are fairly sure.",
                "The readers are less sure.",
                "The readers are guessing.",
            ]
            .get(k)
            .unwrap_or(&"");
            ui.tip(
                Rect::new(x, omens.y, 110.0, 44.0),
                &format!("The sky, {when}\n{}\n{sure}", all.join("\n")),
            );
        }
        r.take_left(10.0);
        let seals = r.take_left(178.0);
        ui.write(
            Rect::new(seals.x, seals.y - 2.0, seals.w, 20.0),
            "Seals to give",
            15.0,
            Face::Italic,
            t.dim,
            Align::Left,
        );
        let have = w.palaces[c.me].seals;
        for k in 0..3_u8 {
            let r = Rect::new(seals.x + 26.0 * f32::from(k), seals.y + 20.0, 18.0, 23.0);
            let on = k < have;
            ui.paint.shape(
                r,
                5.0,
                if on {
                    [rgb(0x3a74bd), rgb(0x173a70)]
                } else {
                    [rgba(0x4f2f1a, 0.25); 2]
                },
                0.0,
                0.0,
            );
            if on {
                ui.paint
                    .rect(Rect::new(r.x, r.y + 4.0, r.w, 2.0), 0.0, rgb(0xf0c24a));
                ui.paint.rect(
                    Rect::new(r.x, r.bottom() - 6.0, r.w, 2.0),
                    0.0,
                    rgb(0xf0c24a),
                );
            }
        }
        ui.tip(seals, "Your court's attention. Writing, asking, building and gifts each take a seal; one more is cut every year, and three can be saved.");
        let mut buttons = r.take_right(470.0);
        let ending = c.speed == 0;
        for (label, act, on, wide) in [
            (
                if ending { "Paused" } else { "Pause" },
                Act::Speed(0),
                ending,
                78.0,
            ),
            ("Years 1x", Act::Speed(1), c.speed == 1, 82.0),
            ("2x", Act::Speed(2), c.speed == 2, 44.0),
            ("5x", Act::Speed(3), c.speed == 3, 44.0),
            ("Save", Act::Save, false, 56.0),
            ("Load", Act::Load, false, 56.0),
            ("Help", Act::Help, false, 56.0),
        ] {
            let b = buttons.take_left(wide);
            buttons.take_left(7.0);
            ui.button(
                Rect::new(b.x, b.y + 5.0, b.w, 34.0),
                label,
                if on { State::On } else { State::Plain },
                act,
            );
        }
        // What the seals were spent on, to be taken back.
        let n = c.orders.len();
        if n > 0 {
            let b = Rect::new(r.x + 4.0, r.y + 5.0, (r.w - 14.0).min(170.0), 34.0);
            ui.button(b, &format!("Take back ({n})"), State::Plain, Act::Undo);
            let list: Vec<&str> = c.orders.iter().map(Order::kind).collect();
            ui.tip(
                b,
                &format!(
                    "Given this year: {}. The last one is taken back first.",
                    list.join(", ")
                ),
            );
        }
    }

    /// The palace's own page: bread, bronze, provinces, stone.
    fn home(&self, ui: &mut Screen) {
        let (c, w) = (&self.c, &self.c.seen);
        let t = ui.theme;
        let h = ui.height();
        let tall: f32 = if self.c.standing() { 552.0 } else { 330.0 };
        let mut r = ui.panel(Rect::new(12.0, 80.0, 318.0, tall.min(h - 90.0)));
        let p = &w.palaces[c.me];
        let mut head = r.take_top(30.0);
        let people = head.take_right(120.0);
        ui.write(
            head,
            c.me.name(),
            24.0,
            Face::SerifBold,
            t.text,
            Align::Left,
        );
        ui.write(
            people,
            &format!("{} people", words::people(p.people())),
            15.0,
            Face::Italic,
            t.dim,
            Align::Right,
        );
        if !p.standing() {
            let words = match w.band_of(c.me) {
                Some(b) => format!("Your palace is gone. {} people follow you still, at {}. Choose on the right where they go; each year on the road costs some of them.", words::people(b.people()), b.at.name()),
                None => "Your palace is gone, and your people have found places in other people's lands. They are not yours to order any more.".into(),
            };
            r.take_top(10.0);
            let high = ui.text(r, &words);
            r.take_top(high + 16.0);
            if c.over() {
                ui.button(
                    r.take_top(44.0),
                    "Let the centuries pass",
                    State::On,
                    Act::Onward,
                );
            }
            r.take_top(16.0);
            self.measures(ui, &mut r);
            return;
        }
        let f = w.forecast(c.me);
        let line = |ui: &mut Screen, r: &mut Rect, what: &str, v: String, col: u32| {
            let row = r.take_top(20.0);
            ui.write(row, what, 15.5, t.face, t.text, Align::Left);
            ui.write(row, &v, 15.5, Face::SerifBold, rgb(col), Align::Right);
            row
        };
        r.take_top(3.0);
        let bread = Rect::new(r.x, r.y, r.w, 124.0);
        line(
            ui,
            &mut r,
            "Grain in store",
            format!("{:.1}", f.stored),
            INK,
        );
        line(
            ui,
            &mut r,
            "Harvest, by the omens",
            format!("+{:.1}", f.harvest),
            INK,
        );
        if f.due + f.owed > 0.0 {
            line(
                ui,
                &mut r,
                "Promised to you / by you",
                format!("+{:.1} / \u{2212}{:.1}", f.due, f.owed),
                INK,
            );
        }
        line(
            ui,
            &mut r,
            "Your people eat",
            format!("\u{2212}{:.1}", f.need),
            INK,
        );
        let short = f.hunger * f.need;
        let (what, v, col) = if f.hunger > 0.0 {
            ("Missing", format!("{short:.1}"), ALARM)
        } else {
            ("Left at the year's end", format!("{:.1}", f.left), 0x2f5a24)
        };
        line(ui, &mut r, what, v, col);
        let bar = r.take_top(9.0);
        let full = (f.stored + f.harvest + f.due - f.owed).max(0.0) / (1.6 * f.need).max(1.0);
        ui.paint.rect(bar, 4.0, t.edge.with_alpha(0.3));
        ui.paint.rect(
            Rect::new(bar.x, bar.y, bar.w * full.min(1.0), bar.h),
            4.0,
            rgb(if f.hunger > 0.0 { 0xb03a1c } else { 0xe8b93c }),
        );
        ui.paint.rect(
            Rect::new(bar.x + bar.w / 1.6, bar.y - 2.0, 2.0, bar.h + 4.0),
            0.0,
            t.text,
        );
        ui.tip(bread, "One load of grain feeds ten thousand people for a year. The mark on the bar is what they eat. An eighth of what is left over spoils.");
        r.take_top(8.0);
        let need = w.needs(c.me);
        let mut row = r.take_top(30.0);
        for g in [Good::Copper, Good::Tin, Good::Finery] {
            let cell = row.take_left(94.0);
            clay::good(&mut ui.paint, [cell.x + 12.0, cell.y + 14.0], 10.0, g);
            let low = p.store[g] < need[g];
            ui.write(
                Rect::new(cell.x + 28.0, cell.y, 60.0, 28.0),
                &format!("{:.1}", p.store[g]),
                17.0,
                Face::SerifBold,
                rgb(if low { ALARM } else { INK }),
                Align::Left,
            );
            let use_ = match g {
                Good::Finery => format!(
                    "Your {}. Gifts take {SOOTHE_COST:.0}, a monument {RAISE_COST:.0}.",
                    c.me.site().ware
                ),
                _ => "Copper and tin together make bronze.".into(),
            };
            ui.tip(
                cell,
                &format!(
                    "{}: {:.1} in store, {:.1} used in a year. {use_}",
                    g.name(),
                    p.store[g],
                    need[g]
                ),
            );
        }
        let row = r.take_top(22.0);
        ui.write(
            row,
            "Bronze tools and spears",
            15.5,
            t.face,
            t.text,
            Align::Left,
        );
        let bar = Rect::new(row.right() - 96.0, row.y + 7.0, 96.0, 8.0);
        ui.paint.rect(bar, 4.0, t.edge.with_alpha(0.3));
        ui.paint.rect(
            Rect::new(bar.x, bar.y, bar.w * p.bronze, bar.h),
            4.0,
            rgb(if p.bronze < 0.4 { 0xb03a1c } else { 0xb87a2a }),
        );
        ui.tip(row, &format!("{:.0} in 100 hands have good bronze. With none, a third of every harvest is lost and two thirds of your strength.", p.bronze * 100.0));
        let row = r.take_top(22.0);
        ui.write(
            row,
            "Leaning on fired promises",
            15.5,
            t.face,
            t.text,
            Align::Left,
        );
        ui.write(
            row,
            &format!("{:.0}%", p.reliance * 100.0),
            15.5,
            Face::SerifBold,
            t.text,
            Align::Right,
        );
        ui.tip(row, "What fired tablets bring, your people stop making for themselves. All work goes better for it, and far worse in the years when a promise fails.");
        if p.sick > 0 {
            ui.write(
                r.take_top(22.0),
                "Plague is in the city.",
                16.0,
                Face::SerifBold,
                rgb(ALARM),
                Align::Left,
            );
        }
        r.take_top(6.0);
        self.provinces(ui, &mut r);
        r.take_top(6.0);
        self.stone(ui, &mut r);
        r.take_top(8.0);
        let mut row = r.take_top(30.0);
        let mut toggles = vec![
            (
                "Half rations",
                p.rationing,
                Order::Ration(!w.palaces[c.me].rationing),
                "Eat a fifth less. It stretches the grain, and nobody thanks you.",
            ),
            (
                "Shut gates",
                p.shut,
                Order::Shut(!w.palaces[c.me].shut),
                "Nothing comes or goes this year. It keeps plague out, and breaks every promise of goods.",
            ),
        ];
        if c.me.upstream_of(Seat::Babylon) {
            toggles.push((
                "Hold water",
                p.holds_water,
                Order::HoldWater(!w.palaces[c.me].holds_water),
                "Keep the river for your own fields. Babylon goes thirsty.",
            ));
        }
        let wide = (row.w - 6.0 * (toggles.len() - 1) as f32) / toggles.len() as f32;
        let size = std::mem::replace(&mut ui.theme.size, 15.0);
        for (label, on, order, tip) in toggles {
            let b = row.take_left(wide);
            row.take_left(6.0);
            ui.button(
                b,
                label,
                if on { State::On } else { State::Plain },
                Act::Give(order),
            );
            ui.tip(b, tip);
        }
        ui.theme.size = size;
        r.take_top(8.0);
        self.measures(ui, &mut r);
    }

    /// The two scores as they stand.
    fn measures(&self, ui: &mut Screen, r: &mut Rect) {
        let t = ui.theme;
        let Score { lived, remembered } = self.c.seen.score(self.c.me);
        for (what, v, tip) in [
            (
                "Lived",
                lived,
                "If it all ended now: how many live under you or came from you, for each you began with.",
            ),
            (
                "Remembered",
                remembered,
                "If it all ended now: how much of you could be dug up and read. Only stone and fired clay last, unless the palace burns.",
            ),
        ] {
            if r.h < 20.0 {
                return;
            }
            let row = r.take_top(20.0);
            ui.write(row, what, 15.5, Face::Italic, t.text, Align::Left);
            let bar = Rect::new(row.x + 108.0, row.y + 7.0, row.w - 146.0, 7.0);
            ui.paint.rect(bar, 3.5, t.edge.with_alpha(0.3));
            ui.paint.rect(
                Rect::new(bar.x, bar.y, bar.w * v / 100.0, bar.h),
                3.5,
                t.accent,
            );
            ui.write(
                row,
                &format!("{v:.0}"),
                15.5,
                Face::SerifBold,
                t.accent,
                Align::Right,
            );
            ui.tip(row, tip);
        }
    }

    fn provinces(&self, ui: &mut Screen, r: &mut Rect) {
        let (c, w) = (&self.c, &self.c.seen);
        let t = ui.theme;
        let p = &w.palaces[c.me];
        for (k, v) in p.provinces.iter().enumerate() {
            let mut row = r.take_top(40.0);
            let name = PROVINCES.get(k).unwrap_or(&"far");
            let mut words = row.take_left(116.0);
            ui.write(
                words.take_top(19.0),
                &format!("The {name} land"),
                15.5,
                Face::SerifBold,
                t.text,
                Align::Left,
            );
            let mood = if v.lost > 0 {
                format!("lost, {} years", v.lost)
            } else {
                format!("loyal {:.0}%", (v.loyalty() * 160.0).min(100.0))
            };
            ui.write(
                words,
                &mood,
                14.5,
                Face::Italic,
                if v.lost > 0 { rgb(ALARM) } else { t.dim },
                Align::Left,
            );
            let gift = row.take_right(42.0);
            row.take_right(4.0);
            let ask = row.take_right(40.0);
            let known = v.asked.is_some();
            // Ten households: how much more anger each would bear before it rises.
            let wide = row.w / HOUSEHOLDS as f32;
            let risen = v.risen(0.0);
            for (i, point) in v.households.iter().enumerate() {
                let x = row.x + wide * i as f32;
                let foot = row.y + 34.0;
                if !known {
                    ui.paint.rect(
                        Rect::new(x, foot - 13.0, wide - 2.5, 13.0),
                        2.0,
                        t.edge.with_alpha(0.22),
                    );
                    continue;
                }
                let margin = point - v.grievance - SPARK * i as f32 / HOUSEHOLDS as f32;
                let tall = (6.0 + 46.0 * margin.max(0.0)).min(31.0);
                let col = if i < risen {
                    0x8c1f12
                } else if margin < 0.0 {
                    0xd0632a
                } else if margin < 0.1 {
                    0xd9a03a
                } else {
                    0x4f7a3c
                };
                ui.paint
                    .rect(Rect::new(x, foot - tall, wide - 2.5, tall), 2.0, rgb(col));
            }
            let tip = if known {
                "Each reed is a household, the easiest to anger first; its height is what more it would bear. Orange ones rise as soon as those before them do: five in a row and the whole land goes. A tall reed early in the row stops it."
            } else {
                "Nobody has asked. Two lands equally loyal can be solid or one spark from revolt; only asking tells which."
            };
            ui.tip(row, tip);
            let size = std::mem::replace(&mut ui.theme.size, 14.0);
            let province = k as u8;
            for (b, label, order, tip) in [
                (
                    ask,
                    "Ask",
                    Order::Ask { province },
                    "Send someone to every household (1 seal). It stays true for about twelve years.",
                ),
                (
                    gift,
                    "Gifts",
                    Order::Soothe { province },
                    "Two finery and a seal. If you have asked, they go to the three who hold the rest back; if not, to whoever is at the door.",
                ),
            ] {
                let state = if c.gave(&order) {
                    State::On
                } else if w.legal(c.me, &order).is_ok() {
                    State::Plain
                } else {
                    State::Off
                };
                let b = Rect::new(b.x, b.y + 5.0, b.w, 28.0);
                ui.button(b, label, state, Act::Give(order));
                ui.tip(b, tip);
            }
            ui.theme.size = size;
        }
    }

    /// The finite stone: walls, monuments, and what is still in the hill.
    fn stone(&self, ui: &mut Screen, r: &mut Rect) {
        let (c, w) = (&self.c, &self.c.seen);
        let t = ui.theme;
        let p = &w.palaces[c.me];
        let mut row = r.take_top(38.0);
        ui.tip(row, &format!("Stone is finite: {} courses of wall (at most {MOST_WALLS}), {} monuments, {} blocks still in the hill. A monument can become a wall; a wall is never read by anyone.", p.walls, p.monuments.len(), p.quarry));
        let parts = [
            ("walls", usize::from(p.walls), 0x8a7f70),
            ("stones", p.monuments.len(), 0xe6dcc6),
            ("in the hill", usize::from(p.quarry), 0xb09a7c),
        ];
        for (label, n, col) in parts {
            let mut cell = row.take_left(row.w.min(96.0));
            ui.write(
                cell.take_top(18.0),
                &format!("{n} {label}"),
                14.5,
                Face::Italic,
                t.text,
                Align::Left,
            );
            for i in 0..n.min(12) {
                let (x, y) = (
                    cell.x + 14.0 * (i % 6) as f32,
                    cell.y + 9.0 * (i / 6) as f32,
                );
                ui.paint.shape(
                    Rect::new(x, y, 12.0, 7.5),
                    1.0,
                    [rgb(col), rgb(col).mix(rgb(0), 0.25)],
                    0.0,
                    0.0,
                );
            }
        }
        let mut row = r.take_top(30.0);
        let size = std::mem::replace(&mut ui.theme.size, 14.0);
        let deed = bots::deed(w, c.me);
        let truth = if w.is_true(c.me, deed) {
            "It is true."
        } else {
            "It is not true. The diggers will believe it all the same, if less warmly."
        };
        for (label, order, tip) in [
            ("Wall", Order::Wall { monument: false }, "One course of wall from the hill (1 seal).".to_string()),
            ("Stone to wall", Order::Wall { monument: true }, "Pull down your newest monument and build it into the wall (1 seal). It saves lives, and it is a name nobody will find.".to_string()),
            ("Raise a stone", Order::Raise { deed }, format!("A monument from the hill (2 seals, {RAISE_COST:.0} finery). It would say {}. {truth}", words::deed(deed))),
        ] {
            let b = row.take_left(if label == "Wall" { 58.0 } else { 110.0 });
            row.take_left(6.0);
            let state = if w.legal(c.me, &order).is_ok() { State::Plain } else { State::Off };
            ui.button(b, label, state, Act::Give(order));
            ui.tip(b, &tip);
        }
        ui.theme.size = size;
    }

    /// What waits for an answer, and the chronicle under it.
    fn desk(&self, ui: &mut Screen) {
        let c = &self.c;
        let t = ui.theme;
        let (w, h) = (ui.width(), ui.height());
        let waits = 118.0 * c.matters.len().min(3) as f32;
        let tall = (270.0 + waits).min(h - 250.0);
        let mut r = ui.panel(Rect::new(w - 352.0, 80.0, 340.0, tall));
        let title = if c.matters.is_empty() {
            "Nothing waits for you"
        } else {
            "Waiting for your word"
        };
        ui.heading(r.take_top(30.0), title);
        r.take_top(6.0);
        if !c.notice.is_empty() {
            let lines = ui.paint.wrap(&c.notice, 16.0, Face::SerifBold, r.w);
            for l in lines {
                ui.write(
                    r.take_top(21.0),
                    &l,
                    16.0,
                    Face::SerifBold,
                    rgb(ALARM),
                    Align::Left,
                );
            }
        }
        let room = if c.matters.is_empty() {
            0.0
        } else {
            waits.min(r.h - 110.0)
        };
        let area = r.take_top(room);
        let size = std::mem::replace(&mut ui.theme.size, 15.0);
        ui.list("matters", area, 118.0, c.matters.len(), |ui, i, row| {
            let Some(m) = c.matters.get(i) else { return };
            let mut row = Rect::new(row.x, row.y, row.w, row.h - 8.0);
            ui.paint
                .rect(row, 7.0, rgba(0xf0d8b4, if m.urgent { 0.5 } else { 0.28 }));
            if m.urgent {
                ui.paint.rect(
                    Rect::new(row.x, row.y + 6.0, 4.0, row.h - 12.0),
                    2.0,
                    rgb(ALARM),
                );
            }
            row = Rect::new(row.x + 10.0, row.y + 5.0, row.w - 18.0, row.h - 11.0);
            let mut foot = row.take_bottom(28.0);
            for (k, l) in ui
                .paint
                .wrap(&m.text, 15.5, t.face, row.w)
                .iter()
                .take(3)
                .enumerate()
            {
                ui.write(
                    Rect::new(row.x, row.y + 21.0 * k as f32, row.w, 21.0),
                    l,
                    15.5,
                    t.face,
                    t.text,
                    Align::Left,
                );
            }
            ui.tip(row, &m.text);
            let wide =
                (foot.w - 6.0 * (m.ways.len().max(1) - 1) as f32) / m.ways.len().max(1) as f32;
            for (label, act) in &m.ways {
                let b = foot.take_left(wide.min(168.0));
                foot.take_left(6.0);
                let state = match act {
                    Act::Give(o) if c.gave(o) => State::On,
                    Act::Give(o) => match c.seen.legal(c.me, o) {
                        // (An answer already given can be changed for another.)
                        Err(_) if !matches!(o, Order::Answer { .. } | Order::Ration(_)) => {
                            State::Off
                        }
                        _ => State::Plain,
                    },
                    _ => State::Plain,
                };
                ui.button(b, label, state, *act);
            }
        });
        ui.theme.size = size;
        r.take_top(8.0);
        ui.heading(r.take_top(28.0), "What is told");
        r.take_top(4.0);
        // Your own affairs and the falls of palaces, newest first.
        let me = Some(c.me);
        let loud = |e: &crate::sim::Event| e.about().contains(&me) || words::grave(e, c.me);
        let news: Vec<(u16, crate::sim::Event)> = c
            .world
            .log
            .iter()
            .rev()
            .filter(|(_, e)| loud(e))
            .take(60)
            .copied()
            .collect();
        let mut lines: Vec<(String, gpu::Color)> = Vec::new();
        for (year, e) in &news {
            let words = format!("{}  {}", words::bc(*year), words::event(e, c.me));
            let col = if words::grave(e, c.me) {
                rgb(ALARM)
            } else {
                t.text
            };
            for l in ui.paint.wrap(&words, 14.5, t.face, r.w - 14.0) {
                lines.push((l, col));
            }
        }
        ui.list("news", r, 19.0, lines.len(), |ui, i, row| {
            if let Some((l, col)) = lines.get(i) {
                ui.write(row, l, 14.5, t.face, *col, Align::Left);
            }
        });
    }

    fn look(&self, t: &Tablet, now: &Now) -> Look {
        let since = self
            .c
            .kiln
            .get(&t.id)
            .map_or(99.0, |at| (now.time - at) as f32);
        Look {
            fired: if t.fired() {
                (since / 2.5).min(1.0)
            } else {
                0.0
            },
            glow: (1.0 - since / 5.0).max(0.0),
            offered: t.clay == Clay::Offered,
            over: self.c.tablet == Some(t.id),
        }
    }

    /// Your tablets, along the foot of the screen.
    fn shelf(&self, ui: &mut Screen, now: &Now) {
        let c = &self.c;
        let (w, h) = (ui.width(), ui.height());
        // They lie on the map itself: nothing under them but their own shadow.
        let tablets: Vec<&Tablet> = c.seen.desk(c.me).collect();
        let t = ui.theme;
        let count = tablets.len().min(9) as f32;
        let from = 342.0;
        let wide = ((w - from - 366.0 - 64.0) / count.max(6.0)).clamp(84.0, 132.0);
        let mut r = Rect::new(from, h - 148.0, w - from, 136.0);
        if tablets.is_empty() {
            if c.standing() {
                let note = ui.panel(Rect::new(from + 60.0, h - 62.0, 430.0, 46.0));
                let words = "No tablets. Choose a court on the map and write to it.";
                ui.write(note, words, 17.0, Face::Italic, t.dim, Align::Centre);
            }
            return;
        }
        for tablet in tablets.iter().take(9) {
            let slot = r.take_left(wide);
            r.take_left(8.0);
            let mut look = self.look(tablet, now);
            look.over |= ui.press(slot, Act::Tablet(tablet.id));
            clay::slab(&mut ui.paint, slot, look);
            let ink = clay::ink(look);
            let mut s = slot.shrink(9.0);
            ui.write(
                s.take_top(21.0),
                tablet.other(c.me).name(),
                17.0,
                Face::SerifBold,
                ink,
                Align::Centre,
            );
            match (tablet.gives(c.me), tablet.takes(c.me)) {
                (Some(gives), Some(takes)) => {
                    for (load, word) in [(gives, "give"), (takes, "get")] {
                        let row = s.take_top(33.0);
                        ui.write(
                            Rect::new(row.x, row.y, 32.0, 33.0),
                            word,
                            13.5,
                            Face::Italic,
                            ink.with_alpha(0.85),
                            Align::Left,
                        );
                        clay::good(&mut ui.paint, [row.x + 43.0, row.y + 15.0], 9.5, load.good);
                        clay::number(
                            &mut ui.paint,
                            [row.x + 58.0, row.y + 2.0],
                            load.amount,
                            25.0,
                            look,
                        );
                    }
                }
                _ => {
                    ui.write(
                        s.take_top(26.0),
                        "brothers",
                        17.0,
                        Face::Italic,
                        ink,
                        Align::Centre,
                    );
                    clay::seal(
                        &mut ui.paint,
                        s.take_top(34.0),
                        c.me.index() + tablet.other(c.me).index(),
                        look,
                    );
                }
            }
            let left = (match tablet.clay {
                Clay::Fired(y) => y,
                _ => tablet.written,
            } + c.seen.rules.term as u16)
                .saturating_sub(c.seen.year);
            let state = match tablet.clay {
                Clay::Offered if tablet.to == c.me => "for your seal".to_string(),
                Clay::Offered => "on its way".to_string(),
                _ if !tablet.fired() && *tablet.asked.side(tablet.from == c.me) => {
                    "kiln asked for".to_string()
                }
                _ => format!("{}, {left} years", words::clay(tablet)),
            };
            let mine = tablet.from == c.me;
            let trouble = *tablet.missed.side(!mine) > 0 && tablet.sealed();
            let word = if *tablet.withheld.side(mine) {
                "kept back".into()
            } else if trouble {
                "they did not send".into()
            } else {
                state
            };
            let ink = if trouble {
                rgb(if look.fired > 0.5 { ALARM } else { 0xffb090 })
            } else {
                ink.with_alpha(0.9)
            };
            ui.write(s, &word, 13.5, Face::Italic, ink, Align::Centre);
        }
    }

    /// Where the open tablet, court or draft is drawn: over the map, between the two pages.
    fn middle(ui: &Screen, tall: f32) -> Rect {
        let (w, h) = (ui.width(), ui.height());
        let wide = (w - 330.0 - 352.0 - 30.0).min(560.0);
        Rect::new(
            (330.0 + w - 352.0 - wide) * 0.5,
            h - 158.0 - tall,
            wide,
            tall,
        )
    }

    fn tablet(&self, ui: &mut Screen, id: u32, now: &Now) {
        let c = &self.c;
        let Some(t) = c.seen.tablet(id) else { return };
        let look = Look {
            over: false,
            ..self.look(t, now)
        };
        let ink = clay::ink(look);
        let all = Game::middle(ui, 336.0);
        ui.block(all);
        clay::slab(&mut ui.paint, all, look);
        let mut r = all.shrink(22.0);
        let other = t.other(c.me);
        let mine = t.from == c.me;
        let title = if t.pact == Pact::Brothers {
            format!("{} and {}, brothers", c.me.name(), other.name())
        } else {
            format!("{} and {}", c.me.name(), other.name())
        };
        ui.write(
            r.take_top(32.0),
            &title,
            25.0,
            Face::SerifBold,
            ink,
            Align::Left,
        );
        clay::seal(&mut ui.paint, r.take_top(30.0), c.me.index() * 3 + 1, look);
        r.take_top(8.0);
        match (t.gives(c.me), t.takes(c.me)) {
            (Some(gives), Some(takes)) => {
                for (words, l) in [("Each year you give", gives), ("and you get", takes)] {
                    let mut row = r.take_top(38.0);
                    ui.write(
                        row.take_left(150.0),
                        words,
                        18.0,
                        Face::Serif,
                        ink,
                        Align::Left,
                    );
                    clay::good(&mut ui.paint, [row.x + 14.0, row.y + 18.0], 13.0, l.good);
                    let wide = clay::number(
                        &mut ui.paint,
                        [row.x + 38.0, row.y + 4.0],
                        l.amount,
                        30.0,
                        look,
                    );
                    ui.write(
                        Rect::new(row.x + 50.0 + wide, row.y, 200.0, 38.0),
                        &words::load(l),
                        18.0,
                        Face::Italic,
                        ink,
                        Align::Left,
                    );
                }
            }
            _ => {
                let row = r.take_top(76.0);
                paragraph(
                    ui,
                    row,
                    "Whoever starves is sent bread by the other; whoever is attacked is sent spears. A child of the one house lives in the other.",
                    ink,
                );
            }
        }
        let belief = c.seen.trust[c.me][other];
        let kept = format!(
            "Kept by you {} years, by them {}. {} trusts your word {:.0} in 100.",
            t.kept.side(mine),
            t.kept.side(!mine),
            other.name(),
            belief * 100.0
        );
        ui.write(r.take_top(26.0), &kept, 16.0, Face::Serif, ink, Align::Left);
        let words = match t.clay {
            Clay::Offered if mine => "It is on the road, unsealed. You will hear next year.",
            Clay::Offered => "Press your seal, or let it lie: next year it is dust.",
            Clay::Wet if *t.asked.side(mine) => {
                "You have asked for the kiln. They will agree when they trust your word, about 60 in 100, and gain by it. Deliver, and wait."
            }
            Clay::Wet => {
                "Wet. Either of you can change it or wipe it, and so can whoever carries it. In a hard year they will send what is over, or nothing."
            }
            Clay::Fired(_) => {
                "Fired. It is owed before your own bread. Two years unpaid, or broken, and every court will hear of it."
            }
        };
        let row = r.take_top(46.0);
        paragraph(ui, row, words, ink);
        let mut foot = r.take_bottom(36.0);
        let mut ways: Vec<(&str, Act, String)> = Vec::new();
        match t.clay {
            Clay::Offered if mine => {}
            Clay::Offered => ways.push((
                "Press your seal",
                Act::Give(Order::Seal { tablet: id }),
                "Agree to it, wet.".into(),
            )),
            Clay::Wet => {
                let asked = *t.asked.side(!mine);
                let tip = if asked {
                    "They have asked. It is free to agree."
                } else {
                    "Ask them to fire it (1 seal). They agree once they gain by it and trust your word about 60 in 100: every year you deliver raises it. The two copies are compared first, so whoever changed the figures on the way is found out."
                };
                ways.push((
                    if asked { "Fire it" } else { "Ask for the kiln" },
                    Act::Give(Order::Fire { tablet: id }),
                    tip.into(),
                ));
                if t.pact != Pact::Brothers {
                    ways.push((
                        "New figures",
                        Act::Change(id),
                        "New figures on wet clay (1 seal). They may wipe it if they dislike them."
                            .into(),
                    ));
                }
            }
            Clay::Fired(_) => {}
        }
        if t.sealed() {
            ways.push((
                "Keep back",
                Act::Give(Order::Withhold { tablet: id }),
                "Send nothing this year. It is noticed.".into(),
            ));
            let tip = if t.fired() {
                "Break your oath. They, and all who live by your word, will remember it. So will the diggers."
            } else {
                "Wipe it smooth. They will like you a little less."
            };
            ways.push((
                if t.fired() { "Break it" } else { "Wipe it" },
                Act::Give(Order::Break { tablet: id }),
                tip.into(),
            ));
        }
        ways.push(("Close", Act::Close, String::new()));
        // Each as wide as its words, and the rest shared out.
        let words = |ui: &Screen, label: &str| ui.paint.width(label, 16.0, ui.theme.strong) + 18.0;
        let all: f32 = ways.iter().map(|(label, ..)| words(ui, label)).sum();
        let count = ways.len() as f32;
        let more = ((foot.w - 8.0 * (count - 1.0) - all) / count).clamp(0.0, 40.0);
        clay_buttons(ui, |ui| {
            for (label, act, tip) in ways {
                let wide = words(ui, label) + more;
                let b = foot.take_left(wide);
                foot.take_left(8.0);
                let state = match act {
                    Act::Give(o) if c.gave(&o) => State::On,
                    Act::Give(o) if c.seen.legal(c.me, &o).is_err() => State::Off,
                    // What the game turns on.
                    Act::Give(Order::Fire { .. } | Order::Seal { .. }) => State::On,
                    _ => State::Plain,
                };
                ui.button(b, label, state, act);
                if !tip.is_empty() {
                    ui.tip(b, &tip);
                }
            }
        });
    }

    fn court(&self, ui: &mut Screen, seat: Seat) {
        let c = &self.c;
        let w = &c.seen;
        let t = ui.theme;
        let mut r = ui.panel(Game::middle(ui, 292.0));
        let p = &w.palaces[seat];
        let site = seat.site();
        let mut head = r.take_top(34.0);
        let close = head.take_right(70.0);
        ui.button(
            Rect::new(close.x, close.y, close.w, 28.0),
            "Close",
            State::Plain,
            Act::Close,
        );
        ui.write(
            head,
            &format!("{}, in {}", seat.name(), site.realm),
            24.0,
            Face::SerifBold,
            t.text,
            Align::Left,
        );
        r.take_top(4.0);
        if !p.standing() {
            let words = format!(
                "Nobody rules here. About {} people farm between the walls, and owe nobody anything.",
                words::people(p.people())
            );
            ui.text(r, &words);
            return;
        }
        if seat == c.me {
            ui.text(
                r,
                &format!("{} The page on the left is yours.", character(seat)),
            );
            return;
        }
        let close_to = w.desk(c.me).any(|t| t.has(seat) && t.sealed());
        let source = if close_to {
            "Your traders say"
        } else {
            "It is said"
        };
        let years = p.store[Good::Grain] / p.people().max(0.1);
        let bread = match years {
            y if y < 0.1 => "the granaries are swept bare",
            y if y < 0.4 => "bread is short",
            y if y < 0.9 => "there is bread enough",
            _ => "the granaries are full",
        };
        let arms = if p.bronze < 0.35 {
            "the spears are old"
        } else if p.bronze < 0.7 {
            "bronze is wearing thin"
        } else {
            "the smiths are busy"
        };
        let gives: Vec<&str> = Good::ALL
            .into_iter()
            .filter(|g| *g != Good::Water && c.books.spare(seat, *g) >= 1.0)
            .map(Good::name)
            .collect();
        let lacks: Vec<&str> = Good::ALL
            .into_iter()
            .filter(|g| c.books.spare(seat, *g) < -0.3)
            .map(Good::name)
            .collect();
        let list = |v: &[&str]| {
            if v.is_empty() {
                "nothing".to_string()
            } else {
                v.join(", ")
            }
        };
        let words = format!(
            "{source}: {} people behind {} courses of wall; {bread}, {arms}. It can spare {}. It lacks {}.",
            words::people(p.people()),
            p.walls,
            list(&gives),
            list(&lacks)
        );
        let high = ui.text(r, &words);
        r.take_top(high + 8.0);
        for (what, v, tip) in [
            (
                "They trust your word",
                w.trust[c.me][seat],
                "Promises kept raise it, a broken one ruins it. They fire clay only with those they trust.",
            ),
            (
                "You can trust theirs",
                w.trust[seat][c.me],
                "How their promises to you have gone, and what you have heard.",
            ),
        ] {
            let row = r.take_top(24.0);
            ui.write(row, what, 16.0, t.face, t.text, Align::Left);
            let bar = Rect::new(row.x + 190.0, row.y + 8.0, row.w - 190.0, 8.0);
            ui.paint.rect(bar, 4.0, t.edge.with_alpha(0.3));
            ui.paint
                .rect(Rect::new(bar.x, bar.y, bar.w * v, bar.h), 4.0, t.accent);
            ui.tip(row, tip);
        }
        r.take_top(8.0);
        let fear = {
            let (army, wall) = (w.army(c.me), w.defence(seat));
            let (plundered, burned) = crate::sim::odds(army, wall, w.rules.burn);
            format!(
                "An army takes a year to arrive (2 seals). By this guess it would break in {:.0} times in 100; it burns the palace only when no wall is left. Every court will trust you less.",
                100.0 * (plundered + burned)
            )
        };
        let lean = w.leaning(&c.books, seat, c.me, &Pact::Brothers, false);
        let mut foot = r.take_bottom(40.0);
        for (label, act, tip) in [
            (
                "Write a tablet",
                Act::Compose(seat),
                "Offer a yearly exchange, or a gift (1 seal).".to_string(),
            ),
            (
                "Offer brotherhood",
                Act::Give(Order::Offer {
                    to: seat,
                    pact: Pact::Brothers,
                }),
                format!(
                    "Marry a child of your house into theirs (1 seal; you have {} to marry). Each sends grain to the other in hunger and spears in war. {}",
                    w.palaces[c.me].heirs,
                    guess(lean + 0.1).0
                ),
            ),
            ("March", Act::Give(Order::March { to: seat }), fear),
        ] {
            let b = foot.take_left((r.w - 16.0) / 3.0);
            foot.take_left(8.0);
            let state = match act {
                Act::Give(o) if c.gave(&o) => State::On,
                Act::Give(o) if w.legal(c.me, &o).is_err() => State::Off,
                Act::Compose(_) if !c.standing() => State::Off,
                Act::Compose(_) => State::On,
                _ => State::Plain,
            };
            ui.button(b, label, state, act);
            ui.tip(b, &tip);
        }
        let stops = c.me.between(seat);
        if !stops.is_empty() {
            let through: Vec<&str> = stops.iter().map(|s| s.name()).collect();
            let row = r.take_bottom(28.0);
            ui.write(
                row,
                &format!("Everything between you passes {}.", through.join(" and ")),
                15.5,
                Face::Italic,
                t.dim,
                Align::Left,
            );
        }
    }

    fn draft(&self, ui: &mut Screen, d: super::Draft) {
        let c = &self.c;
        let look = Look {
            fired: 0.0,
            glow: 0.0,
            offered: d.changes.is_none(),
            over: false,
        };
        let ink = clay::ink(look);
        let all = Game::middle(ui, 336.0);
        ui.block(all);
        clay::slab(&mut ui.paint, all, look);
        let mut r = all.shrink(22.0);
        let title = if d.changes.is_some() {
            format!("New figures for {}", d.to.name())
        } else {
            format!("To {}, my brother, say:", d.to.name())
        };
        ui.write(
            r.take_top(34.0),
            &title,
            25.0,
            Face::SerifBold,
            ink,
            Align::Left,
        );
        r.take_top(6.0);
        for (ours, words, load) in [
            (true, "Each year I give", d.give),
            (false, "and you give me", d.take),
        ] {
            let mut row = r.take_top(52.0);
            ui.write(
                row.take_left(136.0),
                words,
                18.0,
                Face::Serif,
                ink,
                Align::Left,
            );
            clay_buttons(ui, |ui| {
                let b = Rect::new(row.x, row.y + 9.0, 32.0, 32.0);
                ui.button(b, "\u{2212}", State::Plain, Act::More(ours, -1));
                let b = Rect::new(row.x + 36.0, row.y + 9.0, 32.0, 32.0);
                ui.button(b, "+", State::Plain, Act::More(ours, 1));
            });
            let at = [row.x + 80.0, row.y + 8.0];
            clay::number(&mut ui.paint, at, load.amount, 33.0, look);
            let b = Rect::new(row.right() - 158.0, row.y + 6.0, 158.0, 38.0);
            let label = if load.good == Good::Water {
                "the water".to_string()
            } else {
                format!("{} {}", load.amount, load.good.name())
            };
            clay_buttons(ui, |ui| {
                ui.button(
                    b,
                    &label,
                    if d.changes.is_some() {
                        State::Off
                    } else {
                        State::Plain
                    },
                    Act::Kind(ours),
                );
            });
            clay::good(&mut ui.paint, [b.x + 18.0, b.y + 19.0], 10.0, load.good);
            if d.changes.is_none() {
                ui.tip(b, "Click for another good.");
            }
        }
        r.take_top(6.0);
        let pact = Pact::Trade {
            give: d.give,
            take: d.take,
        };
        let theirs = c.seen.leaning(&c.books, d.to, c.me, &pact, false);
        let mine = c.seen.leaning(&c.books, c.me, d.to, &pact, true);
        let (word, _) = guess(theirs);
        ui.write(
            r.take_top(26.0),
            &format!("Your scribe thinks: {word}"),
            18.0,
            Face::SerifBold,
            ink,
            Align::Left,
        );
        let own = match mine {
            v if v < -0.4 => "It would cost you more than it brings.",
            v if v < 0.3 => "It would change little for you.",
            v if v < 1.5 => "It would help you.",
            _ => "You need this.",
        };
        ui.write(r.take_top(24.0), own, 17.0, Face::Italic, ink, Align::Left);
        let left = c.books.spare(c.me, d.give.good) - f32::from(d.give.amount);
        if left < -0.5 && d.give.good != Good::Water {
            ui.write(
                r.take_top(24.0),
                &format!(
                    "You would be {:.0} {} short in an ordinary year.",
                    -left,
                    d.give.good.name()
                ),
                16.0,
                Face::Serif,
                rgb(0xffb090),
                Align::Left,
            );
        }
        let mut foot = r.take_bottom(40.0);
        let seals = c.seen.palaces[c.me].seals;
        clay_buttons(ui, |ui| {
            let b = foot.take_left(240.0);
            ui.button(
                b,
                "Press your seal",
                if seals > 0 { State::On } else { State::Off },
                Act::Send,
            );
            ui.tip(
                b,
                "One seal. A tablet travels for a year; whoever it passes on the way can read it.",
            );
            foot.take_left(10.0);
            let b = foot.take_left(120.0);
            ui.button(b, "Never mind", State::Plain, Act::Close);
        });
    }

    fn lesson(&self, ui: &mut Screen) {
        let c = &self.c;
        if c.lesson >= LESSONS || !c.standing() {
            return;
        }
        let other = c.teacher();
        let gets = match c.offer(other) {
            Some(Pact::Trade { take, .. }) => take.good.name(),
            _ => "what you lack",
        };
        let text = match c.lesson {
            0 => format!("This is your palace, {}. Your bread is counted on the left. You cannot live alone: {} has {gets}. Click it on the map.", c.me.name(), other.name()),
            1 => "Everything you want from another court is written on a tablet. Click \u{201c}Write a tablet\u{201d}.".into(),
            2 => "Your scribe has put down fair figures. Change them if you like, then press your seal.".into(),
            3 => "Nothing happens until time runs. Press Space, or \u{201c}Years 1x\u{201d}. It stops by itself when something needs you.".into(),
            4 => "The tablets on your shelf are wet clay: useful, and worth nothing in a bad year. Click one.".into(),
            5 => "Fired clay is paid before anything else, and it is what the diggers will find. But you cannot take it back. Ask for the kiln on a tablet you mean to keep.".into(),
            _ => "One thing more: \u{201c}Ask\u{201d} in your lands before they are angry, not after. The good years last about forty. Save whom you can, and leave something to be found.".into(),
        };
        let wide = (ui.width() - 330.0 - 352.0 - 60.0).min(620.0);
        let x = (330.0 + ui.width() - 352.0 - wide) * 0.5;
        let lines = ui.paint.wrap(&text, 18.0, Face::Serif, wide - 48.0).len() as f32;
        let mut r = ui.panel(Rect::new(x, 82.0, wide, 66.0 + 24.0 * lines));
        ui.text(Rect::new(r.x, r.y, r.w, 24.0 * lines + 6.0), &text);
        let mut foot = r.take_bottom(30.0);
        let size = std::mem::replace(&mut ui.theme.size, 15.0);
        ui.button(
            foot.take_right(120.0),
            "Skip lessons",
            State::Plain,
            Act::SkipLessons,
        );
        foot.take_right(8.0);
        ui.button(
            foot.take_right(90.0),
            if c.lesson + 1 == LESSONS {
                "I see"
            } else {
                "Next"
            },
            State::Plain,
            Act::NextLesson,
        );
        ui.theme.size = size;
    }
}

/// Buttons on clay: pale edges that show on wet and fired alike.
fn clay_buttons(ui: &mut Screen, f: impl FnOnce(&mut Screen)) {
    let old = ui.theme;
    ui.theme.text = rgb(0xfff0dc);
    ui.theme.edge = rgba(0x1c0b03, 0.9);
    ui.theme.dim = rgb(0xd8bfa4);
    ui.theme.size = 16.0;
    f(ui);
    ui.theme = old;
}

fn paragraph(ui: &mut Screen, r: Rect, s: &str, ink: gpu::Color) {
    for (k, l) in ui.paint.wrap(s, 16.5, Face::Italic, r.w).iter().enumerate() {
        ui.write(
            Rect::new(r.x, r.y + 22.0 * k as f32, r.w, 22.0),
            l,
            16.5,
            Face::Italic,
            ink,
            Align::Left,
        );
    }
}

fn palace(ui: &mut Screen, [x, y]: [f32; 2], k: f32, c: u32, walls: u8) {
    let p = &mut ui.paint;
    p.shape(
        Rect::new(x - k, y - k * 0.2, 2.0 * k, k * 0.8),
        k * 0.4,
        [rgba(0x1a0c04, 0.45); 2],
        6.0,
        0.0,
    );
    for (i, (wide, tall)) in [(1.0, 0.0), (0.7, 0.42), (0.4, 0.84)]
        .into_iter()
        .enumerate()
    {
        let r = Rect::new(
            x - k * wide,
            y - k * (tall + 0.05),
            2.0 * k * wide,
            k * 0.46,
        );
        let body = rgb(0xe2c49a).mix(rgb(c), if i == 2 { 1.0 } else { 0.35 });
        p.shape(r, 2.0, [body, body.mix(rgb(0x2a1408), 0.35)], 0.0, 0.0);
        p.frame(r, 2.0, 1.2, rgba(0x2a1408, 0.7));
    }
    p.rect(
        Rect::new(x - k * 0.12, y + k * 0.08, k * 0.24, k * 0.33),
        1.0,
        rgba(0x2a1408, 0.85),
    );
    if walls > 0 {
        p.ring(
            [x, y - k * 0.3],
            k * 1.32,
            1.0 + 0.45 * f32::from(walls),
            rgba(0x6e6456, 0.75),
        );
    }
}

fn ruin(ui: &mut Screen, [x, y]: [f32; 2], k: f32, since: Option<f32>, time: f32) {
    let p = &mut ui.paint;
    for (dx, wide, tall) in [(-0.8, 0.5, 0.5), (-0.1, 0.4, 0.9), (0.5, 0.45, 0.35)] {
        let r = Rect::new(x + dx * k, y + k * (0.4 - tall), k * wide, k * tall);
        p.shape(r, 1.0, [rgb(0x6d6258), rgb(0x3e352e)], 0.0, 0.0);
    }
    if let Some(s) = since.filter(|s| *s < 40.0) {
        for i in 0..7 {
            let t = (time * 0.18 + i as f32 / 7.0).fract();
            let sway = (time * 0.7 + i as f32 * 2.0).sin() * 5.0 * t;
            let fade = (1.0 - t) * 0.55 * (1.0 - s / 40.0);
            p.disc(
                [x + sway + 10.0 * t, y - k * 0.3 - 62.0 * t],
                5.0 + 13.0 * t,
                rgba(0x1c1512, fade),
            );
        }
        if s < 14.0 {
            let lick = 0.8 + 0.2 * (time * 17.0).sin();
            p.shape(
                Rect::new(x - k * 0.5, y - k * 0.4, k, k * 0.6),
                k * 0.3,
                [rgba(0xff9a30, 0.75 * lick); 2],
                14.0,
                0.0,
            );
        }
    }
}

fn character(s: Seat) -> &'static str {
    match s {
        Seat::Ugarit => {
            "A small rich harbour where every road crosses. Purple cloth, no metal, too little bread, and everybody's letters pass through your house. A good first century."
        }
        Seat::Hattusa => {
            "The great king of Hatti: silver, some copper, thin fields, high walls, and a hand on the river that Babylon drinks."
        }
        Seat::PiRamesses => {
            "Egypt: gold, the Nile's grain, and more people than anyone. All that bread, and not one ingot. Everyone will ask you."
        }
        Seat::Mycenae => "Strong walls on dry hills, far from everything you need.",
        Seat::Pylos => {
            "Scented oil, good land, and no walls at all. Your archive will be read, if the worst happens."
        }
        Seat::Troy => {
            "Horses, and walls people will talk about. The straits are yours; little else is."
        }
        Seat::Enkomi => {
            "The copper island. Nine palaces cannot live without you, and all nine can reach you by ship."
        }
        Seat::Ashur => {
            "The tin road from the east ends in your warehouses. You hold the river above Babylon."
        }
        Seat::Babylon => {
            "Deep fields and old gods, at the wrong end of two rivers other people can close."
        }
        Seat::Knossos => "An old island between everyone. No walls; it never needed them.",
    }
}

fn help(ui: &mut Screen) {
    let t = ui.theme;
    let mut r = ui.modal(760.0, 610.0);
    ui.heading(r.take_top(36.0), "How to live through it");
    r.take_top(8.0);
    let foot = r.take_bottom(42.0);
    for (what, about) in [
        (
            "Time",
            "Space stops and starts the years; 1, 2 and 3 set their speed; Enter ends the year at once. It stops by itself when something needs you. Orders are carried out when the year ends; Z takes one back.",
        ),
        (
            "Promises",
            "Click a court, write a tablet. It is agreed wet. Wet clay is paid out of what is over; fired clay is paid first, and makes both sides work better, until it fails.",
        ),
        (
            "Hunger",
            "Those who find no bread die, or leave. Those who leave become the people at somebody's gate, perhaps yours. There are no other raiders in this world.",
        ),
        (
            "Your lands",
            "Loyalty is an average. Ask, and you see which households hold the others back.",
        ),
        (
            "Stone",
            "There is no more of it than you see. A wall saves lives now; a monument is read later.",
        ),
        (
            "The end",
            "In 1150 BC, or when your palace has fallen and your people have settled, you dig the place up. Lived and Remembered are multiplied: a rich museum of the dead is worth no more than a happy mound.",
        ),
        (
            "Keys",
            "Drag to move the map, wheel to zoom. M music, H help, Escape closes. The game is saved every year.",
        ),
    ] {
        let lines = ui.paint.wrap(about, 16.0, t.face, r.w - 120.0);
        let mut row = r.take_top(21.0 * lines.len() as f32 + 11.0);
        ui.write(
            row.take_left(120.0).take_top(21.0),
            what,
            17.0,
            Face::SerifBold,
            t.accent,
            Align::Left,
        );
        for (k, l) in lines.iter().enumerate() {
            ui.write(
                Rect::new(row.x, row.y + 21.0 * k as f32, row.w, 21.0),
                l,
                16.0,
                t.face,
                t.text,
                Align::Left,
            );
        }
    }
    let mut foot = foot;
    ui.button(foot.take_right(150.0), "Go on", State::On, Act::Help);
    ui.button(
        foot.take_left(130.0),
        "Music on / off",
        State::Plain,
        Act::Music,
    );
}
