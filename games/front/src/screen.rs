//! Everything drawn over the map: strokes, names, panels, the title and the
//! ending.

use crate::game::{Act, Draft, Front, INKS, LESSONS, Page, Screen, Tool};
use crate::sim::intel::OFFICERS;
use crate::sim::orders::{ASKING, PLANNING};
use crate::sim::{DIALS, GREAT, Kind, NAMES, Op, Phase, SHORT, Sim, date, get, season};
use board::{Align, Face, Name, Now, State, Style, Theme, Ui, rgba};
use gpu::{Color, Rect, rgb};

/// A dark table, a warm lamp.
pub const THEME: Theme = Theme {
    face: Face::Sans,
    strong: Face::Bold,
    size: 16.0,
    radius: 3.0,
    panel: [rgba(0x2a231b, 0.95), rgba(0x1b1611, 0.95)],
    edge: rgba(0x8a7452, 0.6),
    text: rgb(0xf3e9d6),
    dim: rgb(0xb5a589),
    accent: rgb(0xf2a93b),
    on_accent: rgb(0x1f1405),
    shadow: rgba(0x000000, 0.5),
};

/// The table's map: brown paper under one lamp.
pub const TABLE: Style = Style {
    back: 0x0c0906,
    shore: 0x2c3a3c,
    shelf: 0x202c30,
    deep: 0x121a1e,
    lake: 0x26363b,
    low: 0x5a4c37,
    hill: 0x64533a,
    high: 0x7c6648,
    snow: 0xa99d88,
    coast: 0xc9b083,
    coast_px: 1.1,
    relief: 1.0,
    waterlines: 0.25,
    grain: 0.45,
    grid: 5.0,
    grid_ink: 0.09,
    bloom: 0.30,
    vignette: 0.42,
    ..Style::NIGHT
};

const CREAM: Color = rgb(0xf6ead2);
const FIRE: Color = rgb(0xff8a3c);
const GOOD: Color = rgb(0x9fd08a);
const BAD: Color = rgb(0xf08a6a);

fn ink(p: u8) -> Color {
    rgb(get(&INKS, p))
}

fn men(divisions: f32) -> String {
    // A division is ten thousand men.
    let n = divisions * 10_000.0;
    if n >= 995_000.0 { format!("{:.1} million", n / 1e6) } else { format!("{:.0},000", (n / 1000.0).max(0.0)) }
}

pub fn draw(f: &mut Front, ui: &mut Ui<Act>, now: &Now) {
    match f.screen {
        Screen::Title => title(f, ui),
        Screen::End => ending(f, ui),
        Screen::War | Screen::Menu => {
            on_map(f, ui, now);
            bar(f, ui);
            tools(f, ui);
            side(f, ui);
            news(f, ui);
            card(f, ui);
            lesson(f, ui);
            banner(f, ui, now);
            if f.screen == Screen::Menu {
                menu(f, ui);
            }
        }
    }
    if let Some((text, until)) = f.note.clone().filter(|n| n.1 > now.time) {
        let w = ui.paint.width(&text, 16.0, Face::Bold) + 40.0;
        let fade = ((until - now.time) as f32).min(1.0);
        let r = Rect::new((ui.width() - w) * 0.5, ui.height() - 226.0, w, 34.0);
        ui.paint.rect(r, 4.0, rgba(0x120d08, 0.92 * fade));
        ui.paint.frame(r, 4.0, 1.0, FIRE.with_alpha(0.8 * fade));
        ui.write(r, &text, 16.0, Face::Bold, CREAM.with_alpha(fade), Align::Centre);
    }
}

// ---- The map ----

fn cities(sim: &Sim, ui: &mut Ui<Act>, marked: &[u16]) {
    let near = ui.km(50.0, 10.0, 100.0);
    let mut names = Vec::new();
    for c in &sim.land.cities {
        let i = usize::from(c.cell);
        let (lat, lon) = sim.land.latlon(i);
        let at = (f64::from(lat), f64::from(lon));
        let Some(p) = ui.at(at.0, at.1) else { continue };
        let r = 2.2 + c.points * 0.55;
        let (owner, title) = (sim.owner.at(i), sim.title.at(i));
        ui.paint.disc(p, r + 1.6, rgba(0x0d0a07, 0.85));
        ui.paint.disc(p, r, CREAM);
        ui.paint.disc(p, r - 1.3, ink(owner));
        if owner != title {
            ui.paint.ring(p, r + 4.0, 1.8, ink(title));
        }
        if c.capital {
            ui.paint.ring(p, r + 3.0, 1.2, CREAM);
        }
        if marked.contains(&c.cell) {
            ui.paint.ring(p, r + 8.0, 2.5, FIRE);
        }
        if near > 26.0 || c.points >= 2.0 || c.capital {
            let mut n = Name::new((at.0, at.1), c.name, if c.points >= 4.0 { 16.0 } else { 13.5 }, CREAM);
            n.face = if c.points >= 4.0 { Face::Bold } else { Face::Sans };
            n.halo = rgba(0x140e08, 0.85);
            n.rank = c.points + if c.capital { 5.0 } else { 0.0 };
            // (Beside its dot, not on it.)
            n.at.0 -= f64::from((r + 9.0) / near.max(1.0)) * 0.9;
            names.push(n);
        }
    }
    ui.names(&names);
}

/// A smooth line through the points of a stroke, on the screen.
fn smooth(ui: &Ui<Act>, points: impl Iterator<Item = (f32, f32)>) -> Vec<[f32; 2]> {
    let raw: Vec<[f32; 2]> = points.filter_map(|(a, b)| ui.at(f64::from(a), f64::from(b))).collect();
    let mut line = raw;
    for _ in 0..2 {
        let mut next = Vec::with_capacity(line.len() * 2);
        next.extend(line.first().copied());
        for w in line.windows(2) {
            let [a, b] = w else { continue };
            next.push([a[0] * 0.75 + b[0] * 0.25, a[1] * 0.75 + b[1] * 0.25]);
            next.push([a[0] * 0.25 + b[0] * 0.75, a[1] * 0.25 + b[1] * 0.75]);
        }
        next.extend(line.last().copied());
        line = next;
    }
    line
}

/// How an arrow is inked.
struct Brush {
    colour: Color,
    alpha: f32,
    /// Half its width at the head, units.
    half: f32,
    /// How much of it is filled, from the tail.
    filled: f32,
}

fn arrow(ui: &mut Ui<Act>, line: &[[f32; 2]], brush: &Brush, time: f64) {
    let long: f32 = line.windows(2).map(|w| if let [a, b] = w { (a[0] - b[0]).hypot(a[1] - b[1]) } else { 0.0 }).sum();
    if long < 4.0 {
        return;
    }
    let half = brush.half.clamp(3.0, 70.0);
    let head = (half * 2.2).min(long * 0.45);
    let body = long - head;
    // It swells from the tail to the shoulder, as a brush is pressed.
    let wide = |s: f32| half * (0.28 + 0.72 * (s / body.max(1.0)).clamp(0.0, 1.0).powf(0.8));
    let mut along = 0.0;
    let mut edges: Vec<([f32; 2], [f32; 2], f32)> = Vec::new();
    let mut tip = ([0.0; 2], [1.0, 0.0]);
    for w in line.windows(2) {
        let [a, b] = w else { continue };
        let step = (b[0] - a[0]).hypot(b[1] - a[1]);
        if step < 0.01 {
            continue;
        }
        let way = [(b[0] - a[0]) / step, (b[1] - a[1]) / step];
        let cut = ((body - along) / step).clamp(0.0, 1.0);
        for t in [0.0, 1.0f32] {
            if along + t * step <= body + 0.01 || (t == 1.0 && cut > 0.0 && cut < 1.0) {
                let t = if along + t * step > body { cut } else { t };
                let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                let h = wide(along + t * step);
                edges.push(([p[0] - way[1] * h, p[1] + way[0] * h], [p[0] + way[1] * h, p[1] - way[0] * h], along + t * step));
                tip = (p, way);
            }
        }
        along += step;
    }
    for w in edges.windows(2) {
        let [a, b] = w else { continue };
        if b.2 - a.2 < 0.05 {
            continue;
        }
        let full = b.2 / long <= brush.filled;
        // Pulses run up it: the way it moves.
        let beat = ((b.2 * 0.02 - time as f32 * 0.9).rem_euclid(1.0) - 0.5).abs() * 2.0;
        let k = if full { 0.62 + 0.22 * (1.0 - beat) } else { 0.20 + 0.10 * (1.0 - beat) };
        ui.paint.poly(&[a.0, b.0, b.1, a.1], brush.colour.with_alpha(brush.alpha * k));
    }
    let outline = |ui: &mut Ui<Act>, side: bool| {
        let pts: Vec<[f32; 2]> = edges.iter().map(|e| if side { e.0 } else { e.1 }).collect();
        ui.paint.path(&pts, 1.6, CREAM.with_alpha(0.75 * brush.alpha));
    };
    outline(ui, true);
    outline(ui, false);
    let (p, _) = tip;
    let end = line.last().copied().unwrap_or(p);
    let d = (end[0] - p[0]).hypot(end[1] - p[1]).max(0.01);
    let way = [(end[0] - p[0]) / d, (end[1] - p[1]) / d];
    let wing = half * 1.6;
    let (l, r) = ([p[0] - way[1] * wing, p[1] + way[0] * wing], [p[0] + way[1] * wing, p[1] - way[0] * wing]);
    ui.paint.poly(&[l, end, r], brush.colour.with_alpha(brush.alpha * if brush.filled >= 1.0 { 0.85 } else { 0.35 }));
    ui.paint.path(&[l, end, r, l], 1.8, CREAM.with_alpha(0.9 * brush.alpha));
}

fn cells<'a>(sim: &'a Sim, path: &'a [u16]) -> impl Iterator<Item = (f32, f32)> + 'a {
    // Every other cell, so that a stroke's stairs are ironed out.
    let last = path.len().saturating_sub(1);
    path.iter().enumerate().filter(move |(k, _)| k % 3 == 0 || *k == last).map(|(_, c)| sim.land.latlon(usize::from(*c)))
}

fn op_arrow(sim: &Sim, ui: &mut Ui<Act>, op: &Op, time: f64, mine: bool) {
    let line = smooth(ui, cells(sim, &op.path));
    let half = ui.km(50.0, 10.0, f64::from(op.width) * 13.0);
    let (alpha, filled) = match op.phase {
        Phase::Gathering => {
            let there: f32 = op
                .lane
                .iter()
                .filter(|(i, a)| sim.owner.at(usize::from(*i)) == op.power && usize::from(*a) <= op.cross)
                .map(|(i, _)| sim.mass.at(usize::from(*i)))
                .sum();
            (0.75, (there / op.need.max(0.1)).min(0.99))
        }
        Phase::Rolling => (0.95, 1.0),
        Phase::Done { on, .. } => ((1.0 - (sim.day - on) as f32 / 14.0).max(0.0) * 0.4, 1.0),
    };
    if alpha <= 0.02 {
        return;
    }
    let colour = if mine { rgb(0xffc45e) } else { ink(op.power) };
    arrow(ui, &line, &Brush { colour, alpha, half, filled }, time);
}

fn on_map(f: &mut Front, ui: &mut Ui<Act>, now: &Now) {
    let sim = f.sim.clone();
    // Lines to hold are barbed; ground to leave is struck through.
    for m in sim.marks.iter().filter(|m| m.power == f.me) {
        for (k, i) in m.cells.iter().enumerate() {
            let (lat, lon) = sim.land.latlon(usize::from(*i));
            let Some([x, y]) = ui.at(f64::from(lat), f64::from(lon)) else { continue };
            let r = ui.km(50.0, 10.0, 9.0).clamp(2.5, 9.0);
            if m.hold {
                ui.paint.line([x - r, y - r], [x + r, y + r], 2.0, CREAM.with_alpha(0.85));
                ui.paint.line([x - r, y + r], [x + r, y - r], 2.0, CREAM.with_alpha(0.85));
            } else if k % 2 == 0 {
                ui.paint.line([x - r, y], [x + r, y], 2.0, rgba(0x9fb6c8, 0.7));
            }
        }
    }
    // Trains, small lights on their way.
    for t in sim.trains.iter().filter(|t| t.power == f.me && t.mass > 0.15) {
        let k = ((sim.day - t.left.min(sim.day)) as f32) / (t.due - t.left).max(1) as f32;
        let (a, b) = (sim.land.latlon(usize::from(t.from)), sim.land.latlon(usize::from(t.to)));
        let k = k.clamp(0.0, 1.0);
        if let Some(p) = ui.at(f64::from(a.0 + (b.0 - a.0) * k), f64::from(a.1 + (b.1 - a.1) * k)) {
            ui.paint.disc(p, 1.8 + t.mass.min(3.0) * 0.6, rgba(0xfff0c0, 0.9));
        }
    }
    for op in &sim.ops {
        let mine = op.power == f.me;
        // An enemy's arrow is only seen once it is on our ground's doorstep.
        if mine || (op.phase != Phase::Gathering && (sim.at_war(f.me, op.power) || f.supply)) || op.phase == Phase::Rolling {
            op_arrow(&sim, ui, op, now.time, mine);
        }
    }
    let mut marked: Vec<u16> = Vec::new();
    if let Some(t) = &f.treaty {
        for (i, to) in &t.deal.swaps {
            let (lat, lon) = sim.land.latlon(usize::from(*i));
            if let Some(p) = ui.at(f64::from(lat), f64::from(lon)) {
                let r = ui.km(50.0, 10.0, 11.0).max(3.0);
                ui.paint.disc(p, r, if *to == f.me { rgba(0xffd27a, 0.55) } else { rgba(0x8fb8d8, 0.55) });
            }
        }
        marked.extend(t.deal.swaps.iter().map(|s| s.0));
        let line = smooth(ui, t.stroke.iter().copied());
        ui.paint.path(&line, 4.0, CREAM);
    }
    if let Some(fc) = &f.forecast {
        for run in &fc.fronts {
            for [a, b] in run {
                if let (Some(a), Some(b)) = (ui.at(f64::from(a.0), f64::from(a.1)), ui.at(f64::from(b.0), f64::from(b.1))) {
                    ui.paint.line(a, b, 1.8, rgba(0xbfe6ff, 0.55));
                }
            }
        }
    }
    if let Some(h) = &f.hint {
        let line = smooth(ui, h.iter().copied());
        let pulse = 0.55 + 0.3 * (now.time * 3.0).sin() as f32;
        ui.paint.path(&line, 5.0, CREAM.with_alpha(pulse));
        if let (Some(a), Some(b)) = (line.first(), line.last()) {
            ui.paint.ring(*a, 13.0, 3.0, CREAM.with_alpha(pulse));
            ui.paint.disc(*b, 7.0, FIRE.with_alpha(pulse));
        }
    }
    if let Some(d) = &f.draft {
        draft_arrow(&sim, ui, d, now.time);
    } else if !f.stroke.is_empty() {
        let line = smooth(ui, f.stroke.iter().copied());
        ui.paint.path(&line, 4.0, CREAM.with_alpha(0.9));
    }
    cities(&sim, ui, &marked);
}

fn draft_arrow(sim: &Sim, ui: &mut Ui<Act>, d: &Draft, time: f64) {
    let line = smooth(ui, d.stroke.iter().step_by((d.stroke.len() / 40).max(1)).chain(d.stroke.last()).copied());
    let Ok(plan) = &d.plan else {
        ui.paint.path(&line, 4.0, BAD);
        return;
    };
    for i in &plan.tail {
        let i = usize::from(*i);
        let (lat, lon) = sim.land.latlon(i);
        if let Some(p) = ui.at(f64::from(lat), f64::from(lon)) {
            ui.paint.disc(p, 1.5 + 2.2 * sim.mass.at(i).min(3.0), rgba(0xffe2a0, 0.45));
        }
    }
    let half = ui.km(50.0, 10.0, f64::from(d.width) * 13.0);
    let filled = (plan.spare / plan.need).min(1.0);
    arrow(ui, &line, &Brush { colour: rgb(0xffc45e), alpha: 0.9, half, filled }, time);
}

// ---- The panels ----

fn bar(f: &mut Front, ui: &mut Ui<Act>) {
    let (sim, w) = (f.sim.clone(), ui.width());
    let r = Rect::new(0.0, 0.0, w, 46.0);
    ui.block(r);
    ui.paint.shape(r, 0.0, [rgba(0x241d15, 0.97), rgba(0x17120d, 0.97)], 0.0, 0.0);
    ui.paint.line([0.0, 46.0], [w, 46.0], 1.0, THEME.edge);
    ui.paint.rect(Rect::new(12.0, 13.0, 20.0, 20.0), 3.0, ink(f.me));
    ui.write(Rect::new(40.0, 0.0, 200.0, 46.0), get(&NAMES, f.me), 18.0, Face::SerifBold, CREAM, Align::Left);
    let (cold, mud) = season(sim.day);
    let sky = if cold > 0.5 { "winter" } else if mud > 0.4 { "mud" } else { "firm ground" };
    ui.write(Rect::new(236.0, 0.0, 240.0, 46.0), &format!("{}  ·  {sky}", date(sim.day)), 17.0, Face::Serif, THEME.text, Align::Left);
    let mut x = 480.0;
    let state = |on| if on { State::On } else { State::Plain };
    ui.button(Rect::new(x, 8.0, 74.0, 30.0), if f.paused { "Go" } else { "Pause" }, state(f.paused), Act::Pause);
    ui.tip(Rect::new(x, 8.0, 74.0, 30.0), "Space. Orders can be given while time stands still.");
    x += 80.0;
    for (k, name) in ["slow", "day", "fast", "rush"].iter().enumerate() {
        ui.button(Rect::new(x, 8.0, 50.0, 30.0), name, state(!f.paused && usize::from(f.speed) == k), Act::Speed(k as u8));
        x += 54.0;
    }
    ui.button(Rect::new(w - 78.0, 8.0, 66.0, 30.0), "Menu", State::Plain, Act::Menu);
    // The standings: what the end will be judged by.
    let mut order: Vec<(u8, f32)> = (0..GREAT as u8).map(|p| (p, sim.standing(p))).collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    let step = ((w - 92.0 - x - 16.0) / 4.0).min(118.0);
    let mut x = w - 92.0 - step * 4.0;
    for (p, s) in order {
        let r = Rect::new(x, 8.0, step - 6.0, 30.0);
        ui.paint.rect(r, 3.0, ink(p).with_alpha(if p == f.me { 0.55 } else { 0.25 }));
        if p == f.me {
            ui.paint.frame(r, 3.0, 1.2, CREAM);
        }
        ui.write(r.shrink(7.0), get(&SHORT, p), 14.0, Face::Sans, CREAM, Align::Left);
        ui.write(r.shrink(7.0), &format!("{s:.0}"), 16.0, Face::Bold, CREAM, Align::Right);
        ui.tip(r, "Standing: 100 is where everyone began. Land that is yours by treaty counts whole, land you only occupy half, and weariness counts against you. The first in standing when the war ends has won it.");
        x += step;
    }
}

fn tools(f: &mut Front, ui: &mut Ui<Act>) {
    let all = [
        (Tool::Look, "1  Look", "Drag to move the map. The right button does so with every tool."),
        (Tool::Attack, "2  Arrow", "Draw an offensive. The tail says where troops come from, the head how far they go."),
        (Tool::Hold, "3  Hold", "Draw a line to hold: it draws more troops, digs deeper, and does not retreat."),
        (Tool::Yield, "4  Give up", "Sweep over ground to give up: its troops go where they are needed."),
        (Tool::Rub, "5  Rub out", "Sweep over lines to hold or give up to take them back."),
    ];
    let r = Rect::new(12.0, 58.0, 128.0, 38.0 * 6.0 + 14.0);
    ui.block(r);
    ui.paint.shape(r, 4.0, THEME.panel, 0.0, 0.0);
    ui.paint.frame(r, 4.0, 1.0, THEME.edge);
    let mut y = r.y + 8.0;
    for (tool, name, tip) in all {
        let b = Rect::new(r.x + 8.0, y, r.w - 16.0, 32.0);
        ui.button(b, name, if f.tool == tool { State::On } else { State::Plain }, Act::Pick(tool));
        ui.tip(b, tip);
        y += 38.0;
    }
    let b = Rect::new(r.x + 8.0, y, r.w - 16.0, 32.0);
    ui.button(b, "6  Supply", if f.supply { State::On } else { State::Plain }, Act::Supply);
    ui.tip(b, "Shows how well your troops are fed, and the roads and railways that feed them. Bright is fed, dark is hungry.");
}

fn side(f: &mut Front, ui: &mut Ui<Act>) {
    let w = 326.0;
    let most = ui.height() - 72.0;
    let tall = match f.page {
        Page::Staff => 660.0 + if f.forecast.is_some() { 100.0 } else { 0.0 },
        Page::Home => 570.0,
        Page::Powers => most,
    };
    let r = Rect::new(ui.width() - w - 12.0, 58.0, w, tall.min(most));
    let mut inside = ui.panel(r);
    let tabs = inside.take_top(34.0);
    let third = tabs.w / 3.0;
    let offers = f.sim.offers.iter().filter(|o| o.to == f.me).count();
    let powers = if offers > 0 { format!("Powers ({offers})") } else { "Powers".into() };
    for (k, (page, name)) in [(Page::Staff, "Staff"), (Page::Home, "Home"), (Page::Powers, powers.as_str())].into_iter().enumerate() {
        let b = Rect::new(tabs.x + third * k as f32 + 2.0, tabs.y, third - 4.0, 30.0);
        ui.button(b, name, if f.page == page { State::On } else { State::Plain }, Act::Page(page));
    }
    inside.take_top(8.0);
    match f.page {
        Page::Staff => staff(f, ui, inside),
        Page::Home => home(f, ui, inside),
        Page::Powers => powers_page(f, ui, inside),
    }
}

fn line(ui: &mut Ui<Act>, r: &mut Rect, left: &str, right: &str, c: Color) {
    let row = r.take_top(23.0);
    ui.write(row, left, 15.0, Face::Sans, THEME.dim, Align::Left);
    ui.write(row, right, 15.5, Face::Bold, c, Align::Right);
}

fn staff(f: &mut Front, ui: &mut Ui<Act>, mut r: Rect) {
    let sim = f.sim.clone();
    let Some(own) = sim.power(f.me) else { return };
    line(ui, &mut r, "Under arms", &men(sim.army(f.me)), CREAM);
    line(ui, &mut r, "Tanks, in divisions", &format!("{:.0}", sim.tanks(f.me)), CREAM);
    let fire = sim.rules.fire * 14.0;
    let days = own.shells / fire;
    line(ui, &mut r, "Shells for one offensive", &format!("{days:.0} days"), if days < 20.0 { BAD } else { CREAM });
    line(ui, &mut r, "Staff-hours", &format!("{:.0}", own.hours), if own.hours < ASKING { BAD } else { CREAM });
    r.take_top(8.0);
    ui.heading(r.take_top(28.0), "Offensives");
    r.take_top(6.0);
    let mine: Vec<&Op> = sim.ops.iter().filter(|o| o.power == f.me && !matches!(o.phase, Phase::Done { on, .. } if sim.day > on + 12)).collect();
    if mine.is_empty() {
        let h = ui.text(r, "None. Take the Arrow and draw one: from troops you can spare, over the front, to what you want.");
        r.take_top(h + 10.0);
    }
    for op in mine.into_iter().take(4) {
        let mut row = r.take_top(62.0);
        let end = op.path.last().map_or(0, |c| usize::from(*c));
        ui.paint.rect(Rect::new(row.x, row.y, row.w, 56.0), 3.0, rgba(0x000000, 0.22));
        ui.press(Rect::new(row.x, row.y, row.w - 64.0, 56.0), Act::GoTo(op.path.get(op.cross).copied().unwrap_or(0)));
        row = row.shrink(7.0);
        let head = row.take_top(22.0);
        ui.write(Rect::new(head.x, head.y, head.w - 64.0, head.h), &format!("Towards {}", sim.place(end)), 15.5, Face::Bold, CREAM, Align::Left);
        let there: f32 = op.lane.iter().map(|(i, _)| usize::from(*i)).filter(|i| sim.owner.at(*i) == op.power).map(|i| sim.mass.at(i)).sum();
        let (text, c) = match op.phase {
            Phase::Gathering => (format!("gathering {there:.0} of {:.0}, starts in {} days", op.need, op.start.saturating_sub(sim.day)), THEME.dim),
            Phase::Rolling => {
                let (at, all) = (usize::from(op.tip).saturating_sub(op.cross - 1), op.path.len() - op.cross);
                (format!("{:.0}% of the way; lost {:.1}, destroyed {:.1}", 100.0 * at as f32 / all.max(1) as f32, op.cost, op.toll), FIRE)
            }
            Phase::Done { arrived, .. } => ((if arrived { "arrived" } else { "over" }).into(), THEME.dim),
        };
        ui.write(row.take_top(20.0), &text, 14.0, Face::Sans, c, Align::Left);
        if !matches!(op.phase, Phase::Done { .. }) {
            ui.button(Rect::new(head.right() - 54.0, head.y, 54.0, 24.0), "Halt", State::Plain, Act::Halt(op.id));
        }
    }
    r.take_top(6.0);
    ui.heading(r.take_top(28.0), "Ask an officer");
    r.take_top(6.0);
    let what = if f.draft.is_some() { "Each runs the war on with your arrow in it," } else { "Each runs the war on as it stands," };
    let h = ui.text(r, &format!("{what} from what we know, for {ASKING:.0} staff-hours. All of them are wrong in their own way."));
    r.take_top(h + 6.0);
    let can = own.hours >= ASKING && !f.asking();
    for (k, o) in OFFICERS.iter().enumerate() {
        let row = r.take_top(44.0);
        let b = Rect::new(row.x, row.y + 4.0, 118.0, 32.0);
        let on = f.forecast.as_ref().is_some_and(|c| usize::from(c.officer) == k);
        ui.button(b, o.name, if on { State::On } else if can { State::Plain } else { State::Off }, Act::Ask(k as u8));
        let words = Rect::new(b.right() + 8.0, row.y + 1.0, row.w - b.w - 8.0, 40.0);
        ui.paint.paragraph(words.x, words.y, words.w, o.about, 13.0, Face::Italic, THEME.dim);
        let rec = get(&f.records, k);
        if rec.of > 0 {
            ui.tip(row, &format!("Right {} times of {} on whether a city would fall.", rec.right, rec.of));
        }
    }
    if f.asking() {
        ui.write(r.take_top(24.0), "He is at the table with his runs...", 15.0, Face::Italic, THEME.accent, Align::Left);
    }
    if let Some(c) = &f.forecast {
        let name = OFFICERS.get(usize::from(c.officer)).map_or("", |o| o.name);
        let city = c.city.and_then(|k| sim.land.cities.get(k)).map(|t| t.name);
        let text = match city {
            Some(t) => format!("{name}: in {} of {} runs {t} is ours by {}. We lose {:.0} divisions, they lose {:.0}. The pale lines are where the front ends.", c.taken, c.runs, date(c.due), c.cost, c.toll),
            None => format!("{name}: by {} we lose {:.0} divisions, they lose {:.0}. The pale lines are where the front ends.", date(c.due), c.cost, c.toll),
        };
        ui.paint.rect(Rect::new(r.x - 4.0, r.y, r.w + 8.0, 96.0), 3.0, rgba(0x8fc8e8, 0.12));
        ui.text(Rect::new(r.x + 4.0, r.y + 6.0, r.w - 8.0, 90.0), &text);
    }
}

fn home(f: &mut Front, ui: &mut Ui<Act>, mut r: Rect) {
    let sim = f.sim.clone();
    let Some(own) = sim.power(f.me) else { return };
    let word = match own.tired {
        t if t < 15.0 => "willing",
        t if t < 35.0 => "grumbling",
        t if t < 60.0 => "weary",
        t if t < 85.0 => "near its end",
        _ => "breaking",
    };
    line(ui, &mut r, "The country is", word, if own.tired > 50.0 { BAD } else { CREAM });
    meter(ui, r.take_top(16.0), own.tired / 100.0, BAD);
    line(ui, &mut r, "Dead, taken and lost", &men(own.lost), CREAM);
    line(ui, &mut r, "City points held", &format!("{:.0} of {:.0} at first", sim.held(f.me), own.born), CREAM);
    r.take_top(8.0);
    ui.heading(r.take_top(28.0), "What the factories make");
    r.take_top(4.0);
    let h = ui.text(r, "They take about 45 days to come half way round. The mark is what they make now.");
    r.take_top(h + 8.0);
    let rows = [
        ("Shells", "Every attack burns them. With none left it strikes at half its strength."),
        ("Tanks and fuel", "Tanks break fronts in open country and carry an offensive far. They are little use in hills, and none without fuel."),
        ("Railways", "More trains, more bread through every line, and broken track mended faster in taken land."),
        ("Aircraft", "They see behind the enemy's front, and help every attack in good weather."),
        ("Bread", "Calms the country and fills the barracks."),
    ];
    for (k, (name, tip)) in rows.into_iter().enumerate().take(DIALS) {
        let row = r.take_top(52.0);
        let b = Rect::new(row.x, row.y, row.w, 44.0);
        let share = get(&own.dials, k);
        ui.slider(b, name, share, &format!("{:.0}%", share * 100.0), Act::Dial(k));
        let now = get(&own.works, k) / own.works.iter().sum::<f32>().max(0.1);
        let x = b.x + 7.0 + (b.w - 14.0) * now;
        ui.paint.rect(Rect::new(x - 1.0, b.bottom() - 16.0, 2.0, 14.0), 0.0, CREAM);
        ui.tip(Rect::new(b.x, b.y, b.w, 22.0), tip);
    }
}

fn meter(ui: &mut Ui<Act>, r: Rect, v: f32, c: Color) {
    let bar = Rect::new(r.x, r.y + 3.0, r.w, 7.0);
    ui.paint.rect(bar, 3.0, rgba(0x000000, 0.4));
    ui.paint.rect(Rect::new(bar.x, bar.y, bar.w * v.clamp(0.0, 1.0), bar.h), 3.0, c);
}

/// What the strongest reasons of a verdict are, in words.
fn reasons(v: &crate::sim::peace::Verdict) -> String {
    let mut all = [
        (v.land, "the land suits them", "it costs them land"),
        (v.hope, "they fear what more fighting brings", "they hope for more by fighting"),
        (v.weary, "their country wants quiet", "their war is too young to end"),
        (v.other, "they need their hands free against another", ""),
        (v.dread, "", "they will not make you greater still"),
    ];
    all.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    let words: Vec<&str> = all.iter().filter(|r| r.0.abs() > 0.7).map(|r| if r.0 > 0.0 { r.1 } else { r.2 }).filter(|w| !w.is_empty()).take(2).collect();
    words.join("; ")
}

fn powers_page(f: &mut Front, ui: &mut Ui<Act>, mut r: Rect) {
    let (sim, me) = (f.sim.clone(), f.me);
    for o in sim.offers.iter().filter(|o| o.to == me) {
        let mut b = r.take_top(112.0);
        ui.paint.rect(Rect::new(b.x, b.y, b.w, 104.0), 3.0, rgba(0xf2a93b, 0.16));
        b = b.shrink(8.0);
        ui.write(b.take_top(22.0), &format!("{} offers peace", get(&SHORT, o.from)), 17.0, Face::Bold, CREAM, Align::Left);
        let what = if o.deal.swaps.is_empty() { "The border: the front as it runs today.".into() } else { swaps(&sim, &o.deal, me) };
        ui.text(b, &what);
        let y = b.y + 38.0;
        ui.button(Rect::new(b.x, y, 100.0, 28.0), "Sign", State::Plain, Act::Answer(o.from, true));
        ui.button(Rect::new(b.x + 108.0, y, 100.0, 28.0), "Refuse", State::Plain, Act::Answer(o.from, false));
    }
    if let Some(t) = f.treaty.clone() {
        let mut b = r.take_top(196.0);
        ui.paint.rect(Rect::new(b.x, b.y, b.w, 188.0), 3.0, rgba(0x8fc8e8, 0.14));
        b = b.shrink(8.0);
        ui.write(b.take_top(24.0), &format!("A border with {}", get(&NAMES, t.with)), 16.0, Face::Bold, CREAM, Align::Left);
        let what = if t.deal.swaps.is_empty() { "The front as it runs. What each side holds becomes its own.".into() } else { swaps(&sim, &t.deal, me) };
        let h = ui.text(b, &what);
        b.take_top(h + 4.0);
        let (word, c) = match t.verdict.total {
            v if v > 2.0 => ("They would sign.", GOOD),
            v if v > -2.0 => ("They waver.", THEME.accent),
            _ => ("They would not hear of it.", BAD),
        };
        ui.write(b.take_top(24.0), word, 17.0, Face::Bold, c, Align::Left);
        let h = ui.text(b, &format!("Our envoy says: {}.", reasons(&t.verdict)));
        b.take_top(h + 4.0);
        ui.button(Rect::new(b.x, b.y, 124.0, 28.0), "Send it", State::Plain, Act::Send);
        ui.button(Rect::new(b.x + 132.0, b.y, 100.0, 28.0), "Tear it up", State::Plain, Act::Drop);
    } else if let Tool::Border(q) = f.tool {
        let h = ui.text(r, &format!("Draw the border you want with {}, from front to front. What the line cuts off changes hands, yours or theirs.", get(&NAMES, q)));
        r.take_top(h + 10.0);
    }
    for q in (0..crate::sim::POWERS as u8).filter(|q| *q != me && !sim.fallen(*q)) {
        let great = usize::from(q) < GREAT;
        let war = sim.at_war(me, q);
        if !great && !war && sim.enemies(q).next().is_none() {
            continue;
        }
        let mut b = r.take_top(if war { 100.0 } else { 62.0 });
        if b.bottom() > ui.height() - 14.0 {
            break;
        }
        ui.paint.rect(Rect::new(b.x, b.y, 5.0, b.h - 8.0), 2.0, ink(q));
        b.take_left(13.0);
        let head = b.take_top(22.0);
        ui.write(head, get(&NAMES, q), 16.0, Face::Bold, CREAM, Align::Left);
        let truce = sim.truce_until(me, q);
        let (state, c) = if war { ("at war with us".to_string(), BAD) } else if truce > sim.day { (format!("truce to {}", date(truce)), GOOD) } else { ("at peace".into(), THEME.dim) };
        ui.write(head, &state, 14.0, Face::Sans, c, Align::Right);
        let foes: Vec<&str> = sim.enemies(q).filter(|e| *e != me).map(|e| get(&SHORT, e)).collect();
        let fear = match sim.fear(q) {
            v if v > sim.rules.fear => "feared by all",
            v if v > sim.rules.fear - 0.15 => "watched closely",
            _ => "not feared",
        };
        let also = if foes.is_empty() { String::new() } else { format!("; fights {}", foes.join(", ")) };
        ui.write(b.take_top(20.0), &format!("about {} men; {fear}{also}", men(sim.believed_army(me, q))), 13.5, Face::Sans, THEME.dim, Align::Left);
        if war {
            let y = b.y + 6.0;
            ui.button(Rect::new(b.x, y, 132.0, 28.0), "Draw a border", if f.tool == Tool::Border(q) { State::On } else { State::Plain }, Act::Border(q));
            ui.button(Rect::new(b.x + 140.0, y, 132.0, 28.0), "As the front runs", State::Plain, Act::AsItRuns(q));
        }
    }
    let ours = sim.fear(me);
    let edge = sim.rules.fear;
    let text = if ours > edge {
        "The others fear you. They will join hands against you unless you stop, sign, and let it be forgotten."
    } else if ours > edge - 0.15 {
        "The others are watching how large you grow. A little more and they will act together."
    } else {
        "To attack a power at peace with you, draw an arrow into it. Whoever grows too fast makes enemies of all."
    };
    if r.h > 90.0 {
        r.take_top(6.0);
        meter(ui, r.take_top(16.0), ours / (edge * 1.3), if ours > edge { BAD } else { THEME.accent });
        ui.text(r, text);
    }
}

/// What a deal gives and takes, by its cities.
fn swaps(sim: &Sim, deal: &crate::sim::peace::Deal, me: u8) -> String {
    let named = |to_me: bool| {
        let all: Vec<&str> = sim
            .land
            .cities
            .iter()
            .filter(|c| deal.swaps.iter().any(|s| s.0 == c.cell && (s.1 == me) == to_me))
            .map(|c| c.name)
            .collect();
        if all.is_empty() { "no city".to_string() } else { all.join(", ") }
    };
    let (get, give) = (deal.swaps.iter().filter(|s| s.1 == me).count(), deal.swaps.iter().filter(|s| s.1 != me).count());
    match (get, give) {
        (0, 0) => "The front as it runs.".into(),
        (_, 0) => format!("We gain ground with {}.", named(true)),
        (0, _) => format!("We give ground with {}.", named(false)),
        _ => format!("We gain ground with {}, and give ground with {}.", named(true), named(false)),
    }
}

fn news(f: &mut Front, ui: &mut Ui<Act>) {
    let sim = f.sim.clone();
    let shown: Vec<&crate::sim::News> = sim.news.iter().rev().filter(|n| n.who == f.me || n.whom == f.me || !matches!(n.kind, Kind::Spent | Kind::Refused | Kind::Launch)).take(60).collect();
    if shown.is_empty() {
        return;
    }
    let tall = 16.0 + 21.0 * shown.len().min(7) as f32;
    let r = Rect::new(12.0, ui.height() - 12.0 - tall, 330.0, tall);
    ui.block(r);
    ui.paint.shape(r, 4.0, [rgba(0x1b1611, 0.82), rgba(0x120e0a, 0.88)], 0.0, 0.0);
    ui.paint.frame(r, 4.0, 1.0, THEME.edge);
    ui.list("news", r.shrink(8.0), 21.0, shown.len(), |ui, k, row| {
        let Some(n) = shown.get(k) else { return };
        let c = match n.kind {
            Kind::War | Kind::Fallen => FIRE,
            Kind::Peace => GOOD,
            _ if n.who == f.me || n.whom == f.me => CREAM,
            _ => THEME.dim,
        };
        ui.write(row, &format!("{}  {}", short(n.day), n.text), 13.5, Face::Sans, c, Align::Left);
        ui.press(row, Act::GoTo(n.at));
        ui.tip(row, &n.text);
    });
}

fn short(day: u32) -> String {
    let d = date(day);
    let mut words = d.split(' ');
    let (n, m) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    format!("{n} {}", m.get(..3).unwrap_or(m))
}

fn card(f: &mut Front, ui: &mut Ui<Act>) {
    let Some(d) = f.draft.clone() else { return };
    let drawing = !f.stroke.is_empty();
    let sim = f.sim.clone();
    let w = 520.0;
    let left = 354.0 + (ui.width() - 354.0 - 350.0 - w).max(0.0) * 0.5;
    let r = Rect::new(left, ui.height() - 180.0, w, 168.0);
    let mut b = ui.panel(r);
    let plan = match &d.plan {
        Err(why) => {
            ui.write(b.take_top(26.0), "This arrow cannot be ordered", 18.0, Face::SerifBold, BAD, Align::Left);
            ui.text(b, why);
            if !drawing {
                ui.button(Rect::new(b.right() - 110.0, b.bottom() - 32.0, 110.0, 30.0), "Rub it out", State::Plain, Act::Drop);
            }
            return;
        }
        Ok(p) => p,
    };
    let end = plan.path.last().map_or(0, |c| usize::from(*c));
    let brk = plan.path.get(plan.cross).map_or(0, |c| usize::from(*c));
    let to = if sim.at_war(f.me, plan.target) { get(&NAMES, plan.target).to_string() } else { format!("{}: THIS IS A NEW WAR", get(&NAMES, plan.target)) };
    ui.write(b.take_top(26.0), &if sim.place(brk) == sim.place(end) { format!("Towards {}", sim.place(end)) } else { format!("By {} towards {}", sim.place(brk), sim.place(end)) }, 18.0, Face::SerifBold, CREAM, Align::Left);
    ui.write(b.take_top(20.0), &to, 14.0, Face::Bold, if sim.at_war(f.me, plan.target) { THEME.dim } else { FIRE }, Align::Left);
    let full = (plan.spare / plan.need).min(1.0);
    let manned = format!("It wants {:.0} divisions; the tail can give {:.0}.", plan.need, plan.spare.min(plan.need));
    ui.write(b.take_top(21.0), &manned, 15.5, Face::Sans, if full < 0.6 { BAD } else { THEME.text }, Align::Left);
    let bring = sim.rules.gathers(f.me) * full;
    let edge = bring / plan.faced.max(0.3);
    let faced = format!("Reports say {:.1} divisions a cell face it; it brings {bring:.1}. {}", plan.faced, match edge {
        e if e > 3.0 => "They are thin there.",
        e if e > 1.8 => "It should break them.",
        e if e > 1.2 => "It will be slow and bloody.",
        _ => "It will fail unless they are weaker than we think.",
    });
    ui.write(b.take_top(21.0), &faced, 15.5, Face::Sans, if edge < 1.2 { BAD } else { THEME.text }, Align::Left);
    if drawing {
        return;
    }
    b.take_top(8.0);
    let y = b.y;
    let mut x = b.x;
    let mut small = |ui: &mut Ui<Act>, w: f32, s: &str, act: Act| {
        ui.button(Rect::new(x, y, w, 32.0), s, State::Plain, act);
        x += w + 4.0;
    };
    small(ui, 74.0, "Narrower", Act::Wider(-1));
    small(ui, 58.0, "Wider", Act::Wider(1));
    small(ui, 58.0, "Earlier", Act::Later(-5));
    small(ui, 50.0, "Later", Act::Later(5));
    ui.write(Rect::new(x + 2.0, y - 2.0, 82.0, 18.0), &format!("{} km wide", u32::from(d.width) * 27), 13.0, Face::Sans, THEME.dim, Align::Left);
    ui.write(Rect::new(x + 2.0, y + 14.0, 82.0, 18.0), &format!("in {} days", d.days()), 13.0, Face::Bold, CREAM, Align::Left);
    ui.button(Rect::new(b.right() - 148.0, y, 60.0, 32.0), "No", State::Plain, Act::Drop);
    let can = sim.power(f.me).is_some_and(|p| p.hours >= PLANNING);
    ui.button(Rect::new(b.right() - 82.0, y, 82.0, 32.0), "Order it", if can { State::On } else { State::Off }, Act::Commit);
}

const TEACH: [(&str, &str); LESSONS] = [
    ("The front", "The glowing line is the front. The small lights are armies: yours as they are, the enemy's as they are reported. Turn the wheel to come closer, and drag to move."),
    ("One stroke is an offensive", "Take the Arrow and trace the pale line. Where you begin is where the troops come from. Where you cross the front is where they break in. Where you end is how far they go."),
    ("Read the card, then order it", "It says how many divisions the arrow wants, how many its tail can give, and what is believed to stand before it. When you agree, press Order it."),
    ("Let time run", "Press Go, or Space. The trains leave the tail: that stretch of front is weaker from now on, and the enemy may see it. On its day the arrow starts by itself."),
    ("What feeds them", "Press Supply. Light runs from your cities down the railways. Where the way is narrow or the track is broken little comes through, and an army without bread stops."),
    ("Where you will not give way", "Take Hold and draw a line, best along a river or hills: you took troops from somewhere, and the enemy knows how to draw arrows too."),
    ("The country behind", "Open Home, at the right. Factories take months to change over, so decide now what kind of war you will fight next spring."),
    ("Peace is drawn too", "Open Powers. For every enemy you can draw the border you would sign. Land counts whole only when a treaty gives it to you. Whoever grows too fast is attacked by all."),
    ("The rest is yours", "The war ends by 26 December 1938 at the latest, and sooner if all sign. Who then stands highest has won. Knowing when to stop is most of it."),
];

fn lesson(f: &mut Front, ui: &mut Ui<Act>) {
    let Some(step) = f.lesson.filter(|_| f.stroke.is_empty()) else { return };
    let Some((head, text)) = TEACH.get(step) else { return };
    let w = 540.0;
    let left = 150.0 + (ui.width() - 150.0 - 350.0 - w).max(0.0) * 0.5;
    let lines = ui.paint.wrap(text, 16.0, THEME.face, w - 24.0).len() as f32;
    let r = Rect::new(left, 58.0, w, 74.0 + lines * ui.paint.line_height(16.0));
    let mut b = ui.panel(r);
    ui.paint.rect(Rect::new(r.x, r.y, 4.0, r.h), 0.0, THEME.accent);
    let top = b.take_top(26.0);
    ui.write(top, head, 18.0, Face::SerifBold, THEME.accent, Align::Left);
    ui.write(top, &format!("{} of {LESSONS}", step + 1), 13.0, Face::Sans, THEME.dim, Align::Right);
    ui.text(b, text);
    let y = r.bottom() - 32.0;
    ui.button(Rect::new(r.right() - 90.0, y, 80.0, 24.0), if step + 1 == LESSONS { "Begin" } else { "Next" }, State::Plain, Act::Next);
    ui.button(Rect::new(r.right() - 190.0, y, 94.0, 24.0), "No lessons", State::Plain, Act::Skip);
}

fn banner(f: &mut Front, ui: &mut Ui<Act>, now: &Now) {
    let Some((text, until)) = f.banner.clone().filter(|b| b.1 > now.time && f.lesson.is_none()) else { return };
    let left = (until - now.time) as f32;
    let fade = left.min(1.0).min((5.0 - left).max(0.0) * 4.0);
    let w = ui.paint.width(&text, 27.0, Face::SerifBold) + 70.0;
    let x = 150.0 + (ui.width() - 150.0 - 350.0 - w) * 0.5;
    let r = Rect::new(x, 66.0, w, 50.0);
    ui.paint.shape(r, 3.0, [rgba(0x3a1c0c, 0.94 * fade), rgba(0x1c0e06, 0.94 * fade)], 0.0, 0.0);
    ui.paint.frame(r, 3.0, 1.5, FIRE.with_alpha(0.9 * fade));
    ui.write(r, &text, 27.0, Face::SerifBold, CREAM.with_alpha(fade), Align::Centre);
}

fn menu(f: &mut Front, ui: &mut Ui<Act>) {
    let mut b = ui.modal(340.0, 330.0);
    ui.write(b.take_top(44.0), "The war waits", 28.0, Face::SerifBold, CREAM, Align::Centre);
    b.take_top(8.0);
    let sound = if f.muted { "Sound: off" } else { "Sound: on" };
    for (name, act) in [("Back to the war", Act::Menu), ("Save", Act::Save), (sound, Act::Volume), ("Save and go to the title", Act::Title), ("Save and leave", Act::Quit)] {
        let r = b.take_top(46.0);
        ui.button(Rect::new(r.x + 20.0, r.y, r.w - 40.0, 38.0), name, State::Plain, act);
    }
}

// ---- The title and the ending ----

const ABOUT: [&str; GREAT] = [
    "Rich and safe behind the Channel and the Alps. Its long eastern border meets the Hansa and the Crown.",
    "The best factories in the middle of everything, and an enemy on every side of them.",
    "Mountains guard it and divide it: few railways cross the Alps and the Carpathians.",
    "Endless room and few railways. Winter and mud fight for it, and slow its own armies too.",
];

fn title(f: &mut Front, ui: &mut Ui<Act>) {
    let sim = f.sim.clone();
    cities(&sim, ui, &[]);
    let r = Rect::new(36.0, 36.0, 470.0, ui.height() - 72.0);
    let mut b = ui.panel(r).shrink(10.0);
    let head = b.take_top(92.0);
    ui.write(head, "FRONT", 84.0, Face::SerifBold, CREAM, Align::Left);
    ui.write(b.take_top(30.0), "A war you draw", 23.0, Face::Italic, THEME.accent, Align::Left);
    b.take_top(8.0);
    let h = ui.text(b, "Europe, 1936, as it never was. Four powers that never existed fight over the real map. There are no provinces and no units: an army is a tide of men, and you command it by drawing on the map.");
    b.take_top(h + 14.0);
    ui.heading(b.take_top(28.0), "Take command of");
    b.take_top(8.0);
    for (p, about) in ABOUT.iter().enumerate() {
        let row = b.take_top(70.0);
        let r = Rect::new(row.x, row.y, row.w, 64.0);
        let on = usize::from(f.seat) == p;
        let over = ui.press(r, Act::Seat(p as u8));
        ui.paint.rect(r, 3.0, ink(p as u8).with_alpha(if on { 0.42 } else if over { 0.26 } else { 0.12 }));
        ui.paint.frame(r, 3.0, if on { 2.0 } else { 1.0 }, if on { CREAM } else { THEME.edge });
        ui.write(Rect::new(r.x + 12.0, r.y + 5.0, r.w - 24.0, 20.0), get(&NAMES, p), 17.0, Face::Bold, CREAM, Align::Left);
        ui.paint.paragraph(r.x + 12.0, r.y + 25.0, r.w - 24.0, about, 13.5, Face::Sans, THEME.dim);
    }
    b.take_top(4.0);
    let foe = sim.enemies(f.seat).next().map_or("no one", |q| get(&NAMES, q));
    let row = b.take_top(36.0);
    ui.write(Rect::new(row.x, row.y, row.w - 128.0, 30.0), &format!("War {}: at war with {foe}", f.seed), 15.0, Face::Sans, THEME.text, Align::Left);
    ui.button(Rect::new(row.right() - 120.0, row.y, 120.0, 30.0), "Another war", State::Plain, Act::Reseed);
    b.take_top(8.0);
    let row = b.take_top(50.0);
    ui.button(Rect::new(row.x, row.y, row.w, 46.0), "Go to war", State::On, Act::Begin);
    let row = b.take_top(44.0);
    let half = (row.w - 8.0) * 0.5;
    let word = if f.loading() { "Playing it back..." } else { "Go on with the last" };
    ui.button(Rect::new(row.x, row.y, half, 36.0), word, if f.saved.is_some() && !f.loading() { State::Plain } else { State::Off }, Act::Continue);
    ui.button(Rect::new(row.x + half + 8.0, row.y, half, 36.0), "Leave", State::Plain, Act::Quit);
    let small = Rect::new(b.x, r.bottom() - 74.0, b.w, 60.0);
    if small.y > b.y {
        ui.paint.paragraph(small.x, small.y, small.w, "Invented: the powers, their borders, armies, industry, railways and officers. Real: coast, heights and rivers (Natural Earth; Mapzen terrain tiles) and where the cities are.", 12.5, Face::Italic, THEME.dim);
    }
}

fn ending(f: &mut Front, ui: &mut Ui<Act>) {
    let sim = f.sim.clone();
    let at = f.film.at as usize;
    let frame = f.film.frames.get(at).cloned();
    let day = frame.as_ref().map_or(0, |x| x.day);
    // Names of the cities under whoever held them that day.
    if let Some(x) = &frame {
        let mut then = (*sim).clone();
        then.owner = (*x.owner).clone();
        cities(&then, ui, &[]);
    }
    let order = sim.over.as_ref().map(|e| e.order.clone()).unwrap_or_default();
    let place = order.iter().position(|o| o.0 == f.me).unwrap_or(3);
    let gain = sim.standing(f.me) - 100.0;
    let (head, text) = if sim.fallen(f.me) {
        ("Struck from the map", "Your armies laid down their arms, and others drew your borders.")
    } else {
        match (place, gain) {
            (0, g) if g > 25.0 => ("Master of the peace", "You took much, and stopped in time to keep it. The others signed."),
            (0, _) => ("First among the tired", "No one won much. You lost least, and the map says so."),
            (1, _) => ("A place at the table", "Another power drew the new map. You held the pen beside it."),
            (2, _) => ("What was left", "You are still a power, on a map that others drew."),
            _ => ("The last to sign", "The war went over you. What remains of your country will remember it."),
        }
    };
    let w = 400.0;
    let r = Rect::new(ui.width() - w - 16.0, 16.0, w, ui.height() - 32.0);
    let mut b = ui.panel(r).shrink(4.0);
    ui.write(b.take_top(44.0), head, 31.0, Face::SerifBold, CREAM, Align::Left);
    let h = ui.text(b, text);
    b.take_top(h + 10.0);
    let who = f.commanders();
    for (k, (p, s)) in order.iter().enumerate() {
        let row = b.take_top(32.0);
        let row = Rect::new(row.x, row.y, row.w, 28.0);
        ui.paint.rect(row, 3.0, ink(*p).with_alpha(if *p == f.me { 0.5 } else { 0.22 }));
        let style = if *p == f.me { "you".to_string() } else { format!("the {}", get2_style(&who, *p)) };
        ui.write(row.shrink(6.0), &format!("{}.  {}, {style}", k + 1, get(&NAMES, *p)), 15.0, Face::Bold, CREAM, Align::Left);
        ui.write(row.shrink(6.0), &format!("{s:.0}"), 17.0, Face::Bold, CREAM, Align::Right);
    }
    b.take_top(8.0);
    chart(f, ui, b.take_top(130.0), day);
    b.take_top(8.0);
    ui.heading(b.take_top(26.0), "What decided it");
    b.take_top(4.0);
    for (k, (n, _)) in f.film.moments.iter().enumerate() {
        let row = b.take_top(40.0);
        if row.bottom() > r.bottom() - 60.0 {
            break;
        }
        let now = day + 2 >= n.day && day <= n.day + 16;
        let over = ui.press(row, Act::Moment(k));
        if now || over {
            ui.paint.rect(row, 2.0, FIRE.with_alpha(if now { 0.28 } else { 0.12 }));
        }
        ui.write(Rect::new(row.x + 6.0, row.y + 1.0, row.w - 12.0, 18.0), &date(n.day), 13.0, Face::Italic, THEME.accent, Align::Left);
        ui.write(Rect::new(row.x + 6.0, row.y + 17.0, row.w - 12.0, 20.0), &n.text, 15.0, Face::Sans, CREAM, Align::Left);
        if now {
            let (lat, lon) = sim.land.latlon(usize::from(n.at));
            if let Some(p) = ui.at(f64::from(lat), f64::from(lon)) {
                let k = ((day as f32 + f.film.at.fract() * 4.0 - n.day as f32) / 18.0).clamp(0.0, 1.0);
                ui.paint.ring(p, 14.0 + 60.0 * k, 4.0, FIRE.with_alpha(1.0 - k));
            }
        }
    }
    let y = r.bottom() - 46.0;
    ui.button(Rect::new(r.x + 14.0, y, 150.0, 34.0), "Show it again", State::Plain, Act::Again);
    ui.button(Rect::new(r.x + 172.0, y, 214.0, 34.0), "Another war", State::On, Act::Title);
    let line = Rect::new(24.0, ui.height() - 84.0, 420.0, 60.0);
    ui.write(line, &date(day), 40.0, Face::SerifBold, CREAM, Align::Left);
}

fn get2_style(all: &[crate::bots::Style], p: u8) -> &'static str {
    all.get(usize::from(p)).map_or("", |s| s.name())
}

/// The four standings through the war.
fn chart(f: &Front, ui: &mut Ui<Act>, r: Rect, day: u32) {
    ui.paint.rect(r, 2.0, rgba(0x000000, 0.3));
    let frames = &f.film.frames;
    let (mut low, mut high) = (60.0f32, 130.0f32);
    for s in frames.iter().flat_map(|x| x.standing) {
        (low, high) = (low.min(s), high.max(s));
    }
    let last = frames.last().map_or(1, |x| x.day).max(1) as f32;
    let x = |d: u32| r.x + 4.0 + (r.w - 8.0) * d as f32 / last;
    let y = |s: f32| r.bottom() - 4.0 - (r.h - 8.0) * (s - low) / (high - low).max(1.0);
    ui.paint.line([r.x, y(100.0)], [r.right(), y(100.0)], 1.0, THEME.edge);
    for p in 0..GREAT {
        let pts: Vec<[f32; 2]> = frames.iter().step_by(3).map(|fr| [x(fr.day), y(get(&fr.standing, p))]).collect();
        ui.paint.path(&pts, if p == usize::from(f.me) { 3.0 } else { 1.8 }, ink(p as u8));
    }
    ui.paint.line([x(day), r.y], [x(day), r.bottom()], 1.5, CREAM);
}
