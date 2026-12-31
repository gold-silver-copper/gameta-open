//! The last pages: the whole campaign again, truth beside belief, and the
//! three moments we were most wrong.

use super::{Act, INK, PAPER, RED, bright, colour};
use crate::lanes::{self, Point};
use crate::sim::atlas::{Power, atlas};
use crate::sim::bots::Style as Cabinet;
use crate::sim::game::Game;
use crate::sim::rules::{DAY, SEASON};
use crate::sim::world::{Day, Moment, Reveal};
use crate::words;
use board::{Align, Face, Name, Now, State, Ui};
use gpu::{Rect, rgb};

pub struct Ending {
    me: Power,
    reveal: Reveal,
    cabinets: Vec<(Power, Cabinet)>,
    pub worst: Vec<Moment>,
    /// Which day is shown, in days since the beginning.
    at: f32,
    pub play: bool,
}

impl Ending {
    pub fn new(g: &Game, r: &Reveal) -> Ending {
        let me = g.player();
        let mut wrong: Vec<Moment> = r
            .moments
            .iter()
            .filter(|m| m.power == me && (m.believed != m.real || m.at_sea))
            .filter(|m| m.stayed.is_none() || m.cost >= 10)
            .copied()
            .collect();
        wrong.sort_by_key(|m| std::cmp::Reverse((m.cost, m.believed.abs_diff(m.real), m.tick)));
        wrong.truncate(3);
        Ending {
            me,
            reveal: r.clone(),
            cabinets: g.cabinets().unwrap_or_default(),
            worst: wrong,
            at: 0.0,
            play: true,
        }
    }

    pub fn frame(&mut self, dt: f32) {
        let last = self.reveal.days.len().saturating_sub(1) as f32;
        if self.play {
            self.at = (self.at + dt * 9.0).min(last);
        }
        if self.at >= last {
            self.play = false;
        }
    }

    pub fn scrub(&mut self, v: f32) {
        self.play = false;
        self.at = v.clamp(0.0, 1.0) * self.reveal.days.len().saturating_sub(1) as f32;
    }

    /// Go to a moment; where on the chart it was.
    pub fn jump(&mut self, i: usize) -> Option<Point> {
        let m = self.worst.get(i)?;
        self.play = false;
        self.at = (m.tick / DAY) as f32 - 1.0;
        atlas()
            .quarrels
            .get(usize::from(m.quarrel))
            .map(|q| lanes::spot(q.place))
    }

    fn day(&self) -> Option<&Day> {
        self.reveal.days.get(self.at as usize)
    }

    fn verdict(&self) -> (&'static str, String) {
        let mine = self.reveal.standing[self.me];
        let rank = Power::ALL
            .iter()
            .filter(|p| self.reveal.standing[**p] > mine)
            .count();
        let name = self.me.name();
        match (mine, rank) {
            (0, _) => (
                "The government has fallen",
                format!("{name} is no longer asked. Others ran on without us."),
            ),
            (_, 0) => (
                "First among the powers",
                format!("{name} stands highest, on what it guessed and what others believed."),
            ),
            (_, 1) => (
                "Second, and still standing",
                format!("{name} is listened to. One other is listened to first."),
            ),
            (_, 2) => (
                "Third: diminished",
                format!("{name} is told of decisions, by letter, afterwards."),
            ),
            _ => (
                "Last of the four",
                format!("{name} is still in the room. Nobody turns to look."),
            ),
        }
    }
}

/// One of the worst moments as a sentence.
fn tell(m: &Moment) -> String {
    let place = atlas()
        .quarrels
        .get(usize::from(m.quarrel))
        .map_or("", |q| words::port(q.place));
    if let Some(could) = m.stayed {
        return format!(
            "We sent nobody to {place}. Three weeks before, we counted {} {} there or coming. In the end there were {}. {} of ours could have been in time. It cost about {} of standing.",
            words::ships(m.believed),
            m.rival.adjective(),
            m.real,
            words::ships(could),
            (m.cost + 5) / 10
        );
    }
    let thought = format!(
        "At {place} our captain counted on {} {} there or near, from a letter {} days old. There were {}.",
        words::ships(m.believed),
        m.rival.adjective(),
        m.age,
        m.real
    );
    let did = match (m.stood, m.gained) {
        (true, g) if g > 0 => "He stood, and it went well.",
        (true, _) => "He stood, and should not have.",
        (false, _) => "He gave way.",
    };
    let sea = if m.at_sea {
        " Another order was still on its way to him."
    } else {
        ""
    };
    let cost = if m.cost >= 10 {
        format!(" It cost about {} of standing.", (m.cost + 5) / 10)
    } else {
        " By luck it cost nothing.".into()
    };
    format!("{thought} {did}{sea}{cost}")
}

pub fn draw(e: &Ending, ui: &mut Ui<Act>, _now: &Now) {
    let t = ui.theme;
    let Some(day) = e.day() else { return };
    let mut names = Vec::new();
    for p in atlas().places() {
        let s = atlas().site(p);
        if let Some(at) = ui.at(s.lat, s.lon) {
            ui.paint.disc(at, 2.6, INK);
        }
        let mut n = Name::new((s.lat, s.lon), s.name, 12.0, INK).under(3.0);
        n.face = Face::Italic;
        names.push(n);
    }
    ui.names(&names);
    // What we believed, and a red line to what was.
    for f in &day.truth {
        let owner = atlas().squadron(f.fleet).owner;
        let real = lanes::along(f.from, f.to, f64::from(f.part) / 1000.0);
        if owner != e.me
            && let Some(g) = day.belief[e.me].iter().find(|g| g.fleet == f.fleet)
        {
            let (lat, lon) = lanes::spot(g.at);
            if let (Some(a), Some(b)) = (ui.at(lat, lon), ui.at(real.0, real.1)) {
                let far = (a[0] - b[0]).hypot(a[1] - b[1]);
                if far > 14.0 {
                    super::chart::trace(
                        ui,
                        &[(lat, lon), real],
                        1.8,
                        RED.with_alpha(0.65),
                        Some((5.0, 4.0)),
                    );
                    let r = Rect::new(a[0] - 11.0, a[1] - 9.0, 22.0, 18.0);
                    ui.paint.rect(r, 2.0, PAPER.with_alpha(0.55));
                    ui.paint.frame(r, 2.0, 1.2, colour(owner).with_alpha(0.7));
                    ui.write(
                        r,
                        &format!("{}?", g.strength),
                        13.0,
                        Face::SerifBold,
                        colour(owner).with_alpha(0.8),
                        Align::Centre,
                    );
                }
            }
        }
        if let Some([x, y]) = ui.at(real.0, real.1) {
            super::chart::ship(ui, [x, y - 5.0], 0.8, colour(owner), false);
            ui.paint.text(
                x + 11.0,
                y - 15.0,
                &f.strength.to_string(),
                14.0,
                Face::Bold,
                colour(owner),
            );
        }
    }

    let (w, h) = (ui.width(), ui.height());
    let mut r = ui.panel(Rect::new(12.0, 12.0, 400.0, 262.0));
    let (head, text) = e.verdict();
    ui.heading(r.take_top(36.0), head);
    r.take_top(6.0);
    let k = ui
        .paint
        .paragraph(r.x, r.y, r.w, &text, 16.0, Face::Serif, t.text);
    r.take_top(k + 6.0);
    for p in Power::ALL {
        let mut row = r.take_top(27.0);
        let name = row.take_left(78.0);
        ui.write(
            name,
            p.name(),
            16.0,
            if p == e.me {
                Face::SerifBold
            } else {
                Face::Serif
            },
            t.text,
            Align::Left,
        );
        let n = row.take_right(40.0);
        ui.write(
            n,
            &day.standing[p].to_string(),
            18.0,
            Face::SerifBold,
            t.text,
            Align::Right,
        );
        let style = e
            .cabinets
            .iter()
            .find(|c| c.0 == p)
            .map_or("you", |c| nickname(c.1));
        let k = (day.standing[p] as f32 / 130.0).min(1.0);
        ui.paint.rect(
            Rect::new(row.x, row.y + 18.0, row.w * k, 5.0),
            2.0,
            bright(p),
        );
        ui.write(
            Rect::new(row.x, row.y - 2.0, row.w, 20.0),
            style,
            14.0,
            Face::Italic,
            t.dim,
            Align::Left,
        );
    }
    r.take_top(4.0);
    let lies: u32 = e.me.rivals().map(|p| e.reveal.planted[p]).sum();
    let foot = format!(
        "{} battles, {} wars, {} ports taken. The others planted {lies} stories, you {}.",
        e.reveal.battles, e.reveal.wars, e.reveal.taken, e.reveal.planted[e.me]
    );
    ui.paint
        .paragraph(r.x, r.y, r.w, &foot, 14.0, Face::Serif, t.dim);

    let mut r = ui.panel(Rect::new(
        w - 412.0,
        12.0,
        400.0,
        74.0 + 136.0 * e.worst.len().max(1) as f32,
    ));
    ui.heading(r.take_top(32.0), "Where we were most wrong");
    r.take_top(6.0);
    if e.worst.is_empty() {
        ui.paint.paragraph(
            r.x,
            r.y,
            r.w,
            "Nowhere that it mattered. Either you read well, or you never went.",
            16.0,
            Face::Serif,
            t.text,
        );
    }
    for (i, m) in e.worst.iter().enumerate() {
        let a = r.take_top(130.0);
        r.take_top(6.0);
        let over = ui.press(a, Act::Moment(i));
        ui.paint
            .rect(a, 2.0, if over { rgb(0xfff4d6) } else { PAPER });
        let mut a = a.shrink(8.0);
        let top = a.take_top(20.0);
        ui.write(
            top,
            &format!("{} {}", words::date(m.tick), words::year(m.tick)),
            16.0,
            Face::SerifBold,
            RED,
            Align::Left,
        );
        ui.paint
            .paragraph(a.x, a.y, a.w, &tell(m), 14.5, Face::Serif, INK);
        ui.tip(a, "Click to see that day.");
    }

    let mut r = ui.panel(Rect::new(w * 0.5 - 380.0, h - 118.0, 760.0, 106.0));
    let mut top = r.take_top(44.0);
    let b = top.take_right(150.0);
    ui.button(
        Rect::new(b.x, b.y, b.w, 34.0),
        "To the title",
        State::Plain,
        Act::Title,
    );
    top.take_right(8.0);
    let b = top.take_right(110.0);
    ui.button(
        Rect::new(b.x, b.y, b.w, 34.0),
        if e.play { "Stop" } else { "Play" },
        State::On,
        Act::Resume,
    );
    top.take_right(12.0);
    let last = e.reveal.days.len().saturating_sub(1).max(1) as f32;
    let when = format!(
        "{} {}",
        words::date(day.tick.min(day.tick / SEASON * SEASON + SEASON - 1)),
        words::year(day.tick)
    );
    ui.slider(top, "The truth, day by day", e.at / last, &when, Act::Scrub);
    small_key(ui, r);
}

fn small_key(ui: &mut Ui<Act>, r: Rect) {
    let t = ui.theme;
    ui.write(r, "Ships: where they were. Cards with a question mark: where we thought they were. Red: how wrong.", 15.0, Face::Serif, t.dim, Align::Centre);
}

fn nickname(s: Cabinet) -> &'static str {
    match s {
        Cabinet::Mahan => "put its faith in big ships",
        Cabinet::Wire => "lived by its wires",
        Cabinet::Fox => "lied to the newspapers",
        Cabinet::Nelson => "trusted its captains",
        Cabinet::Sceptic => "believed nobody",
        Cabinet::Raider => "took what was asleep",
        Cabinet::Random => "had no plan",
        Cabinet::Idle => "did nothing",
    }
}
