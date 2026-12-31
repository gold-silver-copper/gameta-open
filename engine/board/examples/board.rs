//! A small game of everything the kit has, and CI's smoke test of it: four
//! invented powers spread over Europe from their capitals (a toy, not a
//! model of anything). Click a town to back it, draw to send strength along
//! a stroke, and watch the front.
//!
//!   cargo run --release -p board --example board
//!   ... --shots DIR [--size WxH]    pictures of a tour of it
//!   ... --bench                     how long its frames take

use board::{
    Align, Base, Board, Borders, Cx, Event, Face, Field, FieldLook, Hand, Map, Name, Now, Phase,
    Reading, Region, RegionMap, Regions, Setup, State, Style, Theme, Ui, earth, rgba, shown,
};
use engine::geo::{Feed, Projection, Side, lines::Line};
use gpu::{Rect, rgb};
use std::sync::Arc;
use window::{KeyCode, Launch, MouseButton, Seeded};

const BOUNDS: [f64; 4] = [66.0, 34.0, -12.0, 44.0];
const SIZE: [u32; 2] = [224, 200];
const TICKS: u32 = 10;

const POWERS: [(&str, u32); 4] = [
    ("Western League", 0x4f86c6),
    ("Northern Pact", 0x4fae8e),
    ("Eastern Union", 0xc4553f),
    ("Southern Compact", 0xd0a23c),
];

const TOWNS: [(&str, f64, f64, usize); 12] = [
    ("Paris", 48.85, 2.35, 0),
    ("London", 51.5, -0.1, 0),
    ("Madrid", 40.4, -3.7, 0),
    ("Stockholm", 59.3, 18.1, 1),
    ("København", 55.7, 12.6, 1),
    ("Kraków", 50.1, 19.9, 1),
    ("Москва", 55.75, 37.6, 2),
    ("Київ", 50.45, 30.5, 2),
    ("București", 44.4, 26.1, 2),
    ("Roma", 41.9, 12.5, 3),
    ("Αθήνα", 38.0, 23.7, 3),
    ("İstanbul", 41.0, 29.0, 3),
];

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Begin,
    Help,
    Draw,
    Globe,
    Countries,
    Look(usize),
    Speed,
    Town(usize),
}

const LOOKS: [(&str, Style, Theme); 4] = [
    ("Night", Style::NIGHT, Theme::NIGHT),
    ("Paper", Style::PAPER, Theme::PAPER),
    ("Clay", Style::CLAY, Theme::CLAY),
    ("Living", Style::LIVING, Theme::NIGHT),
];

struct Toy {
    title: bool,
    help: bool,
    look: usize,
    countries: bool,
    speed: f32,
    day: u32,
    /// Each cell's four strengths, and whether it can be held.
    strength: Vec<[f32; 4]>,
    land: Vec<bool>,
    map: RegionMap,
    hovered: u16,
    backed: usize,
    news: Vec<String>,
    stroke: Vec<(f64, f64)>,
}

fn cell(lat: f64, lon: f64) -> Option<usize> {
    let [n, s, w, e] = BOUNDS;
    let x = (lon - w) / (e - w) * f64::from(SIZE[0]);
    let y = (n - lat) / (n - s) * f64::from(SIZE[1]);
    let inside = (0.0..f64::from(SIZE[0])).contains(&x) && (0.0..f64::from(SIZE[1])).contains(&y);
    inside.then(|| y as usize * SIZE[0] as usize + x as usize)
}

impl Toy {
    fn new() -> Toy {
        let land = RegionMap::of(BOUNDS, SIZE, |lat, lon| u16::from(earth::is_land(lat, lon)));
        let mut toy = Toy {
            title: true,
            help: false,
            look: 0,
            countries: false,
            speed: 0.5,
            day: 0,
            strength: vec![[0.0; 4]; land.ids.len()],
            land: land.ids.iter().map(|i| *i == 1).collect(),
            map: RegionMap::countries(),
            hovered: 0,
            backed: 0,
            news: vec!["The four powers mobilise.".into()],
            stroke: Vec::new(),
        };
        // Each power begins with the land about its towns.
        let [n, south, w, e] = BOUNDS;
        for (i, s) in toy.strength.iter_mut().enumerate() {
            let (x, y) = (i % SIZE[0] as usize, i / SIZE[0] as usize);
            let lat = n + (south - n) * (y as f64 + 0.5) / f64::from(SIZE[1]);
            let lon = w + (e - w) * (x as f64 + 0.5) / f64::from(SIZE[0]);
            for (_, tlat, tlon, power) in TOWNS {
                let km = earth::distance_km((lat, lon), (tlat, tlon)) as f32;
                if let Some(v) = s.get_mut(power) {
                    *v += 14.0 * (-km / 260.0).exp();
                }
            }
        }
        for _ in 0..40 {
            toy.day();
        }
        toy.day = 0;
        toy
    }

    /// Strength flows from the towns to the cells about, over land better
    /// than over sea, and wears itself out where powers meet.
    fn day(&mut self) {
        self.day += 1;
        for (i, (_, lat, lon, power)) in TOWNS.iter().enumerate() {
            let wave = (self.day as f32 * 0.021 + i as f32 * 1.7).sin() * 0.5 + 1.0;
            let more = if i == self.backed { 2.2 } else { 1.0 };
            if let Some(s) = cell(*lat, *lon).and_then(|c| self.strength.get_mut(c))
                && let Some(v) = s.get_mut(*power)
            {
                *v += 6.0 * wave * more;
            }
        }
        let (w, old) = (SIZE[0] as usize, self.strength.clone());
        let at = |i: Option<usize>| i.and_then(|i| old.get(i));
        for (i, now) in self.strength.iter_mut().enumerate() {
            let beside = [
                (i % w > 0).then(|| i.wrapping_sub(1)),
                (i % w + 1 < w).then_some(i + 1),
                i.checked_sub(w),
                Some(i + w),
            ];
            let here = self.land.get(i) == Some(&true);
            let (flow, keep) = if here { (0.23, 0.9985) } else { (0.16, 0.93) };
            let foes: f32 = now.iter().sum();
            for (p, v) in now.iter_mut().enumerate() {
                let sum: f32 = beside
                    .iter()
                    .filter_map(|b| at(*b).and_then(|s| s.get(p)))
                    .sum();
                let was = *v;
                *v += (sum - 4.0 * was) * flow;
                *v = (*v * keep - (foes - was) * 0.012).max(0.0);
            }
        }
    }

    fn send(&mut self, path: &[(f64, f64)]) {
        let power = TOWNS.get(self.backed).map_or(0, |t| t.3);
        for (lat, lon) in path {
            if let Some(v) = cell(*lat, *lon)
                .and_then(|c| self.strength.get_mut(c))
                .and_then(|s| s.get_mut(power))
            {
                *v += 25.0;
            }
        }
        let name = POWERS.get(power).map_or("", |p| p.0);
        self.news
            .push(format!("Day {}: the {name} attacks.", self.day));
    }
}

fn close_map() -> Side {
    let mut side = Side::new(Projection::Lambert, 50.0, 15.0);
    side.zoom = 2.9;
    side
}

impl Board for Toy {
    type Act = Act;

    fn layers(&mut self, map: &mut Map<'_>) -> Result<(), String> {
        map.rivers(5, 5, shown(0x4f7f95, 0.55), 1.5);
        map.regions("countries", 10, &self.map, Borders::default());
        let look = FieldLook {
            reading: Reading::Powers {
                colours: POWERS.map(|p| shown(p.1, 0.62)),
                full: 6.0,
            },
            line: shown(0xffd58a, 1.0).map(|v| v * 1.3),
            line_px: 2.6,
            glow_px: 16.0,
            on_land: true,
        };
        map.field("front", 20, SIZE, BOUNDS, look);
        map.lines("stroke", 30);
        Ok(())
    }

    fn event(&mut self, event: Event<Act>, cx: &mut Cx<'_>) {
        match event {
            Event::Press(Act::Begin) => self.title = false,
            Event::Press(Act::Help) | Event::Key(KeyCode::KeyH, _) => self.help = !self.help,
            Event::Press(Act::Draw) => {
                *cx.hand = if *cx.hand == Hand::Pan {
                    Hand::Draw
                } else {
                    Hand::Pan
                };
            }
            Event::Press(Act::Globe) | Event::Key(KeyCode::KeyG, _) => {
                if cx.view.target().proj == Projection::Globe {
                    cx.project(Projection::Lambert);
                } else {
                    cx.project(Projection::Globe);
                }
            }
            Event::Press(Act::Countries) => self.countries = !self.countries,
            Event::Press(Act::Look(i)) => {
                self.look = i;
                if let (Some(base), Some(l)) = (cx.layer::<Base>("base"), LOOKS.get(i)) {
                    base.style = l.1;
                }
            }
            Event::Slide(Act::Speed, v) => self.speed = v,
            Event::Press(Act::Town(i)) => {
                self.backed = i;
                if let Some(t) = TOWNS.get(i) {
                    self.news
                        .push(format!("Day {}: {} is reinforced.", self.day, t.0));
                    cx.fly(t.1, t.2, 3.6);
                }
            }
            Event::Click {
                at,
                button: MouseButton::Left,
                ..
            } => {
                let id = self.map.at(at.0, at.1);
                let name = usize::from(id).checked_sub(1);
                let name = name.and_then(|i| earth::earth().countries.get(i));
                let place = name.map_or("open water", |c| c.name.as_str());
                let high = earth::elevation(at.0, at.1);
                self.news.push(format!("You look at {place} ({high} m)."));
            }
            Event::Stroke { path, phase, .. } => {
                if phase == Phase::Done {
                    self.send(&path);
                }
                self.stroke = if phase == Phase::Drawing {
                    path
                } else {
                    Vec::new()
                };
                let points = self.stroke.iter().map(|p| [p.0 as f32, p.1 as f32, 0.0]);
                let line = Line::new(points.collect(), shown(0xfff0c8, 0.9), 9.0);
                cx.feed("stroke", Feed::Lines(Arc::new(vec![line])));
            }
            Event::Key(KeyCode::Escape, _) => {
                if self.help {
                    self.help = false;
                } else {
                    cx.quit();
                }
            }
            _ => {}
        }
    }

    fn tick(&mut self, cx: &mut Cx<'_>) {
        if self.title || self.help {
            return;
        }
        for _ in 0..(self.speed * 4.0).round() as u32 {
            self.day();
        }
        if let Some(f) = cx.layer::<Field>("front") {
            f.set(self.strength.as_flattened(), 1.0 / TICKS as f32);
        }
    }

    fn frame(&mut self, cx: &mut Cx<'_>, _dt: f32) {
        cx.show("countries", self.countries);
        cx.show("front", !self.countries && !self.title);
        self.hovered = cx.hover.map_or(0, |(lat, lon)| self.map.at(lat, lon));
        let hovered = u32::from(self.hovered);
        if let Some(r) = cx.layer::<Regions>("countries") {
            let looks: Vec<Region> = (0..=earth::earth().countries.len() as u32)
                .map(|i| Region {
                    colour: shown(POWERS[i as usize * 7 % 4].1, 0.5),
                    stripe: shown(0xe8d8b0, if i % 9 == 4 { 0.7 } else { 0.0 }),
                    owner: i,
                    light: if i == hovered { 0.5 } else { 0.0 },
                    ..Region::default()
                })
                .collect();
            r.set(&looks);
        }
    }

    fn draw(&mut self, ui: &mut Ui<Act>, now: &Now) {
        if let Some(l) = LOOKS.get(self.look) {
            ui.theme = l.2;
        }
        let t = ui.theme;
        let [w, h] = [ui.width(), ui.height()];
        let dark = matches!(self.look, 1 | 2);
        let (ink, halo) = if dark {
            (rgb(0x2a1a10), rgba(0xf4e8cc, 0.55))
        } else {
            (rgb(0xf2ead8), rgba(0x06080c, 0.75))
        };
        for (i, (name, lat, lon, power)) in TOWNS.iter().enumerate() {
            let Some(at) = ui.at(*lat, *lon) else {
                continue;
            };
            let colour = POWERS.get(*power).map_or(ink, |p| rgb(p.1));
            ui.paint.disc(at, 6.0, rgba(0x000000, 0.6));
            ui.paint.disc(at, 4.5, colour);
            if ui.spot(at, 11.0, Act::Town(i)) || i == self.backed {
                ui.paint.ring(at, 11.0, 2.0, ink);
            }
            let r = Rect::new(at[0] - 11.0, at[1] - 11.0, 22.0, 22.0);
            ui.tip(
                r,
                &format!("{name}: click to reinforce the {}", POWERS[*power].0),
            );
        }
        let names: Vec<Name> = TOWNS
            .iter()
            .map(|(name, lat, lon, _)| Name {
                halo,
                ..Name::new(
                    (lat - 22.0 / now.view.target().zoom.exp2() / 2.4, *lon),
                    *name,
                    17.0,
                    ink,
                )
            })
            .collect();
        ui.names(&names);

        if self.title {
            ui.paint.rect(ui.whole(), 0.0, rgba(0x000000, 0.35));
            let mut r = ui.modal(560.0, 270.0);
            ui.write(
                r.take_top(64.0),
                "Four Powers",
                46.0,
                Face::SerifBold,
                t.text,
                Align::Centre,
            );
            let words = "A toy that shows the kit for strategy games. The powers are invented; the coast, rivers and heights are real.";
            ui.text(r.take_top(90.0), words);
            r.take_bottom(8.0);
            let b = r.take_bottom(44.0);
            ui.button(
                Rect::new(b.x + b.w * 0.25, b.y, b.w * 0.5, b.h),
                "Begin",
                State::On,
                Act::Begin,
            );
            return;
        }

        let mut r = ui.panel(Rect::new(12.0, 12.0, 290.0, 260.0));
        ui.heading(r.take_top(32.0), &format!("Day {}", self.day));
        r.take_top(8.0);
        let shown = format!("{:.0}x", (self.speed * 4.0).round());
        ui.slider(r.take_top(44.0), "Speed", self.speed, &shown, Act::Speed);
        let on = |b: bool| if b { State::On } else { State::Plain };
        let globe = now.view.target().proj == Projection::Globe;
        for (label, state, act) in [
            ("Draw attacks", on(now.hand == Hand::Draw), Act::Draw),
            ("Globe", on(globe), Act::Globe),
            ("Countries", on(self.countries), Act::Countries),
            ("Help", on(self.help), Act::Help),
        ] {
            r.take_top(6.0);
            ui.button(r.take_top(32.0), label, state, act);
        }

        let mut r = ui.panel(Rect::new(w - 302.0, 12.0, 290.0, 250.0));
        ui.heading(r.take_top(32.0), "News");
        r.take_top(6.0);
        let news = &self.news;
        ui.list("news", r, 24.0, news.len(), |ui, i, row| {
            if let Some(s) = news.get(news.len() - 1 - i) {
                ui.write(row, s, 15.0, t.face, t.text, Align::Left);
                ui.tip(row, s);
            }
        });

        let mut r = ui.panel(Rect::new(w * 0.5 - 230.0, h - 62.0, 460.0, 50.0));
        for (i, (name, ..)) in LOOKS.iter().enumerate() {
            let b = r.take_left(103.0);
            r.take_left(6.0);
            ui.button(b, name, on(i == self.look), Act::Look(i));
        }

        if self.help {
            let mut r = ui.modal(520.0, 300.0);
            ui.heading(r.take_top(34.0), "How to play");
            r.take_top(10.0);
            let b = r.take_bottom(36.0);
            ui.text(r, "Drag to move the map, turn the wheel to zoom, G for the globe.\nClick a town to reinforce it.\nWith \u{201c}Draw attacks\u{201d} on, drag to send strength along a stroke; the right button still moves the map, and Escape gives a stroke up.");
            ui.button(b, "Close", State::On, Act::Help);
        }
    }

    fn status(&self) -> String {
        format!(
            "title={} help={} day={} backed={} news={} stroke={}",
            self.title,
            self.help,
            self.day,
            self.backed,
            self.news.len(),
            self.stroke.len()
        )
    }
}

const TOUR: &str = "\
frames 20
shot 1-title
cursor #Begin
mouse tap left
frames 60
status
shot 2-front
cursor #Draw_attacks
mouse tap left
frames 2
cursor @49.5,5
mouse down left
frames 1
cursor @50.5,9
frames 1
cursor @51.5,14
frames 1
cursor @52,18
frames 1
status
shot 3-stroke
mouse up left
frames 30
cursor #Draw_attacks
mouse tap left
frames 2
cursor #Countries
mouse tap left
frames 2
cursor #Paper
mouse tap left
frames 40
cursor @47,2.5
frames 2
shot 4-countries
cursor #Countries
mouse tap left
frames 2
cursor #Clay
mouse tap left
frames 40
cursor @50.1,19.9
frames 2
shot 5-clay
mouse tap left
frames 90
shot 6-close
cursor #Living
mouse tap left
frames 2
cursor #Globe
mouse tap left
frames 70
shot 7-morph
frames 120
cursor 960 640
wheel 0 -8
frames 90
wheel 0 -8
frames 90
shot 8-globe
cursor #Paper
mouse tap left
frames 2
shot 9-paper-globe
cursor #Help
mouse tap left
frames 10
shot 10-help
status
";

fn main() -> Result<(), String> {
    let launch = Launch::from_env(Seeded::No)?;
    let setup = Setup {
        view: close_map(),
        zoom: [-0.3, 6.5],
        close: Some([72.0, 28.0, -26.0, 50.0]),
        ticks: TICKS,
        tour: TOUR,
        ..Setup::new("board-example", "Four Powers")
    };
    board::run(setup, &launch, || Ok(Toy::new()))
}
