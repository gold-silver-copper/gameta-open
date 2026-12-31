//! The chart: wires, ports, our squadrons where they should be by now, and
//! rivals where somebody last said they were.

use super::{Act, App, INK, PAPER, Pick, RED, Tab, colour};
use crate::lanes::{self, Point};
use crate::sim::atlas::{Fleet, Kind, Medium, Place, Power, atlas};
use crate::sim::desk::{Belief, Desk, OwnFleet, Reach};
use crate::sim::rules::DAY;
use crate::words;
use board::{Face, Name, Now, Ui, rgba};
use gpu::{Color, Rect, rgb};

/// A line on the chart, broken where it leaves the sheet.
pub fn trace(ui: &mut Ui<Act>, points: &[Point], width: f32, c: Color, dash: Option<(f32, f32)>) {
    let mut last: Option<[f32; 2]> = None;
    let mut run = 0.0_f32;
    for p in points {
        let Some(at) = ui.at(p.0, p.1) else {
            last = None;
            continue;
        };
        if let Some(l) = last {
            let d = (at[0] - l[0]).hypot(at[1] - l[1]);
            if d < 260.0 {
                match dash {
                    None => ui.paint.line(l, at, width, c),
                    Some((on, off)) => {
                        // Dashes keep their step from one short line to the next.
                        let mut s = 0.0;
                        while s < d {
                            let phase = (run + s) % (on + off);
                            let (draw, go) = if phase < on {
                                (true, on - phase)
                            } else {
                                (false, on + off - phase)
                            };
                            let e = (s + go.max(0.5)).min(d);
                            if draw {
                                let q = |k: f32| {
                                    [l[0] + (at[0] - l[0]) * k / d, l[1] + (at[1] - l[1]) * k / d]
                                };
                                ui.paint.line(q(s), q(e), width, c);
                            }
                            s = e;
                        }
                    }
                }
                run += d;
            }
        }
        last = Some(at);
    }
}

/// A little warship seen from the side.
pub fn ship(ui: &mut Ui<Act>, [x, y]: [f32; 2], k: f32, c: Color, west: bool) {
    let m = if west { -1.0 } else { 1.0 };
    let q = |a: f32, b: f32| [x + a * k * m, y + b * k];
    ui.paint.poly(
        &[q(-13.0, 0.0), q(14.0, -1.0), q(11.0, 5.0), q(-11.0, 5.0)],
        c,
    );
    ui.paint
        .poly(&[q(-7.0, -4.0), q(7.0, -4.0), q(8.0, 0.0), q(-8.0, 0.0)], c);
    for f in [-4.0, 0.5, 5.0] {
        ui.paint.line(q(f, -4.0), q(f - 0.4, -9.5), 2.4 * k, c);
    }
    ui.paint.line(q(-9.5, 0.0), q(-9.5, -11.0), 1.0 * k, c);
}

/// A squadron's mark with its strength; whether the mouse is on it.
#[expect(clippy::too_many_arguments, reason = "one mark, wholly described")]
fn mark(
    ui: &mut Ui<Act>,
    at: [f32; 2],
    who: Power,
    strength: &str,
    alpha: f32,
    chosen: bool,
    act: Act,
    tip: &str,
) -> bool {
    let c = colour(who).with_alpha(alpha);
    let card = Rect::new(at[0] - 23.0, at[1] - 13.0, 46.0, 24.0);
    ui.paint.shape(
        Rect::new(card.x, card.y + 2.0, card.w, card.h),
        3.0,
        [rgba(0x000000, 0.35 * alpha), rgba(0x000000, 0.35 * alpha)],
        5.0,
        0.0,
    );
    ui.paint
        .rect(card, 3.0, PAPER.with_alpha(0.35 + 0.6 * alpha));
    ship(ui, [at[0] - 7.0, at[1] + 1.5], 0.82, c, false);
    ui.paint
        .text(at[0] + 8.5, at[1] - 10.5, strength, 15.0, Face::Bold, c);
    let r = 14.0;
    let over = ui.spot(at, r, act);
    ui.paint.frame(
        card,
        3.0,
        if chosen || over { 2.4 } else { 1.0 },
        if chosen { RED } else { c },
    );
    ui.tip(card, tip);
    over
}

/// Where a squadron of ours should be at `t`.
fn reckon(o: &OwnFleet, t: f64) -> (Point, bool) {
    for (a, b) in o.voyage.iter().zip(o.voyage.iter().skip(1)) {
        if t < f64::from(a.leaves) {
            return (lanes::spot(a.place), true);
        }
        if t < f64::from(b.arrives) {
            let k = (t - f64::from(a.leaves)) / f64::from(b.arrives - a.leaves).max(1.0);
            return (lanes::along(a.place, b.place, k), false);
        }
    }
    let p = o.voyage.last().map_or(o.at, |s| s.place);
    (lanes::spot(p), true)
}

/// Every stretch of sea a squadron could have reached since it was seen.
fn wash(ui: &mut Ui<Act>, d: &Desk, b: &Belief, t: f64, alpha: f32) {
    let owner = atlas().squadron(b.fleet).owner;
    let c = colour(owner).with_alpha(alpha);
    let age = t - f64::from(b.seen);
    if let Some(to) = b.bound {
        // On his way: between the quickest and the usual passage.
        let mut at = b.at;
        let mut least = 0.0;
        let path = d.chart().steam.path(b.at, to);
        for p in path {
            let long = f64::from(d.chart().steam.ticks(at, p)).max(1.0);
            let far = ((age * 1.1 - least) / long).clamp(0.0, 1.0);
            let near = ((age * 0.7 - 6.0 - least) / long).clamp(0.0, 1.0);
            trace(
                ui,
                &lanes::whole(at, p),
                1.6,
                c.with_alpha(alpha * 0.8),
                Some((3.0, 6.0)),
            );
            if far > near {
                trace(ui, &lanes::way(at, p, near, far), 9.0, c, None);
            }
            least += long + 4.0;
            at = p;
        }
        return;
    }
    let steam = &d.chart().steam;
    for s in &atlas().seas {
        let long = f64::from(steam.ticks(s.a, s.b)).max(1.0);
        let from_a = (age - f64::from(steam.ticks(b.at, s.a))) / long;
        let from_b = (age - f64::from(steam.ticks(b.at, s.b))) / long;
        if from_a + from_b >= 1.0 && from_a.max(from_b) > 0.0 {
            trace(ui, &lanes::whole(s.a, s.b), 9.0, c, None);
            continue;
        }
        if from_a > 0.0 {
            trace(
                ui,
                &lanes::way(s.a, s.b, 0.0, from_a.min(1.0)),
                9.0,
                c,
                None,
            );
        }
        if from_b > 0.0 {
            trace(
                ui,
                &lanes::way(s.a, s.b, 1.0 - from_b.min(1.0), 1.0),
                9.0,
                c,
                None,
            );
        }
    }
}

fn wires(app: &App, d: &Desk, ui: &mut Ui<Act>) {
    for (i, w) in d.wires.iter().enumerate().filter(|(_, w)| w.open) {
        let chosen = app.pick == Some(Pick::Wire(i as u8));
        let c = w.owner.map_or(rgb(0x6b4a26), colour);
        let thin = if w.medium == Medium::Land { 1.0 } else { 1.5 };
        let points = lanes::whole(w.a, w.b);
        if w.up {
            trace(
                ui,
                &points,
                if chosen { 3.5 } else { thin },
                c.with_alpha(if chosen { 1.0 } else { 0.55 }),
                None,
            );
        } else {
            trace(ui, &points, 2.0, RED, Some((3.0, 5.0)));
        }
        let (lat, lon) = lanes::along(w.a, w.b, 0.5);
        if let Some(at) = ui.at(lat, lon) {
            let ear = d.listening.contains(&(i as u8));
            ui.paint.disc(
                at,
                if ear { 4.0 } else { 2.4 },
                if ear {
                    rgb(0xc98a1e)
                } else {
                    c.with_alpha(0.8)
                },
            );
            let over = ui.spot(at, 7.0, Act::Pick(Pick::Wire(i as u8)));
            if over || chosen {
                ui.paint.ring(at, 8.0, 1.5, INK);
            }
            let r = Rect::new(at[0] - 7.0, at[1] - 7.0, 14.0, 14.0);
            let who = w.owner.map_or("neutral", Power::adjective);
            let state = if w.up { "" } else { " It is dead." };
            let ears = if ear { " We listen on it." } else { "" };
            ui.tip(
                r,
                &format!(
                    "{} to {}: a {who} wire.{state}{ears}",
                    words::port(w.a),
                    words::port(w.b)
                ),
            );
        }
    }
}

/// The voyage and the letter of an order being written.
fn plan(app: &App, d: &Desk, ui: &mut Ui<Act>, time: f64) {
    let Some(draft) = &app.draft else { return };
    let own = draft.channel == crate::sim::orders::Channel::OwnWires;
    if let Some(c) = d.courier(draft.fleet, own) {
        for (a, b) in c.path.iter().zip(c.path.iter().skip(1)) {
            trace(
                ui,
                &lanes::whole(a.0, b.0),
                3.0,
                rgb(0xd08a12).with_alpha(0.7),
                Some((2.0, 5.0)),
            );
        }
    }
    let Some(to) = draft.to else { return };
    let Some(v) = d.plan(draft.fleet, to, draft.quiet, own) else {
        return;
    };
    let glow = 0.75 + 0.2 * (time * 4.0).sin() as f32;
    for (a, b) in v.iter().zip(v.iter().skip(1)) {
        trace(
            ui,
            &lanes::whole(a.place, b.place),
            5.0,
            colour(d.me).with_alpha(glow),
            Some((10.0, 6.0)),
        );
    }
}

fn letters(d: &Desk, ui: &mut Ui<Act>, t: f64) {
    for o in &d.fleets {
        let Some(s) = &o.pending else { continue };
        for (a, b) in s.path.iter().zip(s.path.iter().skip(1)) {
            let (t0, t1) = (f64::from(a.1), f64::from(b.1));
            if t >= t1 {
                continue;
            }
            trace(
                ui,
                &lanes::whole(a.0, b.0),
                2.5,
                rgb(0xd08a12).with_alpha(0.55),
                Some((2.0, 5.0)),
            );
            if t >= t0 {
                let p = lanes::along(a.0, b.0, (t - t0) / (t1 - t0).max(0.1));
                if let Some([x, y]) = ui.at(p.0, p.1) {
                    // An envelope on its way.
                    let r = Rect::new(x - 8.0, y - 5.5, 16.0, 11.0);
                    ui.paint
                        .shape(r, 1.0, [rgba(0xffc850, 0.9), rgba(0xffc850, 0.9)], 9.0, 0.0);
                    ui.paint.rect(r, 1.0, PAPER);
                    ui.paint.frame(r, 1.0, 1.2, INK);
                    ui.paint.line([r.x, r.y], [x, y + 1.0], 1.2, INK);
                    ui.paint.line([r.right(), r.y], [x, y + 1.0], 1.2, INK);
                    let left = words::span(s.expected.saturating_sub(d.now).max(1));
                    ui.tip(
                        r,
                        &format!(
                            "Your order to the {}. It should reach him in {left}.",
                            words::fleet(o.fleet)
                        ),
                    );
                }
            }
        }
    }
}

/// News that just came in runs home along its wire.
fn flashes(app: &App, d: &Desk, ui: &mut Ui<Act>) {
    for (from, when) in &app.flashes {
        let k = (app.time - when) / 1.5;
        if !(0.0..1.0).contains(&k) {
            continue;
        }
        let path = d.chart().post.path(*from, d.capital());
        let n = path.len().max(1) as f64;
        let mut at = *from;
        for (i, p) in path.into_iter().enumerate() {
            let s = (k * n - i as f64).clamp(0.0, 1.0);
            if s > 0.0 && s < 1.0 {
                let q = lanes::along(at, p, s);
                if let Some(q) = ui.at(q.0, q.1) {
                    ui.paint.shape(
                        Rect::new(q[0] - 3.0, q[1] - 3.0, 6.0, 6.0),
                        3.0,
                        [rgba(0xffd060, 1.0), rgba(0xffd060, 1.0)],
                        12.0,
                        0.0,
                    );
                }
            }
            at = p;
        }
    }
}

fn ports(app: &App, d: &Desk, ui: &mut Ui<Act>, time: f64, names: &mut Vec<Name>) {
    let halo = rgba(0xefe2c0, 0.8);
    for p in atlas().places() {
        let s = atlas().site(p);
        let Some(at) = ui.at(s.lat, s.lon) else {
            continue;
        };
        let open = d.open_cases().find(|c| Desk::case_place(c) == p);
        let owner = d.owner(p);
        let c = owner.or(d.rights(p)).map_or(rgb(0x6b4a26), colour);
        let mut rank = 1.0;
        let mut size = 12.5;
        match s.kind {
            Kind::Capital => {
                ui.paint
                    .rect(Rect::new(at[0] - 5.5, at[1] - 5.5, 11.0, 11.0), 1.0, c);
                ui.paint.frame(
                    Rect::new(at[0] - 5.5, at[1] - 5.5, 11.0, 11.0),
                    1.0,
                    1.4,
                    INK,
                );
                (rank, size) = (5.0, 16.0);
            }
            Kind::Disputed => {
                let k = if open.is_some() { 8.0 } else { 4.5 };
                let q = [
                    [at[0], at[1] - k],
                    [at[0] + k, at[1]],
                    [at[0], at[1] + k],
                    [at[0] - k, at[1]],
                ];
                ui.paint.poly(&q, if open.is_some() { RED } else { PAPER });
                for (a, b) in q.iter().zip(q.iter().cycle().skip(1)) {
                    ui.paint
                        .line(*a, *b, 1.4, if d.rights(p).is_some() { c } else { INK });
                }
                (rank, size) = if open.is_some() {
                    (9.0, 19.0)
                } else {
                    (1.5, 12.5)
                };
            }
            _ => {
                ui.paint.disc(at, 4.2, INK);
                ui.paint.disc(at, 3.0, c);
            }
        }
        if let Some(case) = open {
            let days = (case.deadline - d.now) / DAY;
            let fast = if days < 6 { 5.0 } else { 2.0 };
            let k = (time * fast * 0.5).fract() as f32;
            ui.paint
                .ring(at, 9.0 + 17.0 * k, 2.2, RED.with_alpha(0.8 * (1.0 - k)));
        }
        if d.is_alerted(p) {
            ui.paint.ring(at, 9.0, 1.8, rgb(0xc98a1e));
        }
        let target = app.draft.is_some_and(|x| x.to == Some(p)) || app.pick == Some(Pick::Port(p));
        let act = match open {
            Some(c) if app.draft.is_none() => Act::Pick(Pick::Quarrel(c.quarrel)),
            _ => Act::Pick(Pick::Port(p)),
        };
        let over = ui.spot(at, if open.is_some() { 12.0 } else { 9.0 }, act);
        if target || over {
            ui.paint.ring(at, 13.0, 2.4, INK);
        }
        let state = match (s.kind, owner, d.rights(p)) {
            (Kind::Disputed, _, Some(r)) => format!("{} has the coaling rights.", r.name()),
            (Kind::Disputed, ..) => "Nobody's but its own.".into(),
            (_, Some(o), _) => format!("{} holds it.", o.name()),
            _ => "Neutral.".into(),
        };
        let watch = if d.watched(p) {
            " We have a man there."
        } else {
            ""
        };
        let days = words::span(d.chart().post.ticks(p, d.capital()));
        let r = Rect::new(at[0] - 10.0, at[1] - 10.0, 20.0, 20.0);
        ui.tip(
            r,
            &format!("{}. {state}{watch} News from here takes {days}.", s.name),
        );
        let drop = if open.is_some() { 21.0 } else { 13.0 };
        let mut n = Name::new((s.lat, s.lon), s.name, size, INK);
        n.halo = halo;
        n.rank = rank + if target { 10.0 } else { 0.0 };
        n.face = if rank > 4.0 {
            Face::SerifBold
        } else {
            Face::SerifItalic
        };
        // Names sit under their ports whatever the zoom.
        if let Some(q) = below(ui, (s.lat, s.lon), drop) {
            n.at = q;
        }
        names.push(n);
    }
}

/// The place that is drawn `units` below another.
fn below(ui: &Ui<Act>, p: Point, units: f32) -> Option<Point> {
    let a = ui.at(p.0, p.1)?;
    let b = ui.at(p.0 - 1.0, p.1)?;
    let step = (b[1] - a[1]).max(0.5);
    Some((p.0 - f64::from(units / step), p.1))
}

pub fn draw(app: &App, ui: &mut Ui<Act>, now: &Now, part: f32) {
    let Some(d) = app.desk() else { return };
    let t = f64::from(d.now) + f64::from(part);
    if app.draft.is_some() {
        for s in &atlas().seas {
            trace(ui, &lanes::whole(s.a, s.b), 1.0, INK.with_alpha(0.16), None);
        }
    }
    wires(app, d, ui);
    // Whose whereabouts are in question now.
    let asked: Vec<Fleet> = match app.pick {
        Some(Pick::Rival(f)) => vec![f],
        Some(Pick::Quarrel(q)) => d.case(q).map_or(Vec::new(), |c| {
            let i = crate::sim::atlas::By::from_fn(|p| d.interest(c, p));
            d.threats(Desk::case_place(c), c.deadline, i)
                .into_iter()
                .filter(|t| t.reach == Reach::Coming)
                .map(|t| t.fleet)
                .collect()
        }),
        _ => Vec::new(),
    };
    for f in &asked {
        if let Some(b) = d.belief(*f) {
            wash(ui, d, b, t, if asked.len() > 1 { 0.3 } else { 0.42 });
        }
    }
    plan(app, d, ui, now.time);
    for o in d.fleets.iter().filter(|o| o.strength > 0) {
        for (a, b) in o.voyage.iter().zip(o.voyage.iter().skip(1)) {
            if t < f64::from(b.arrives) {
                trace(
                    ui,
                    &lanes::whole(a.place, b.place),
                    2.4,
                    colour(d.me).with_alpha(0.75),
                    Some((7.0, 5.0)),
                );
            }
        }
    }
    letters(d, ui, t);
    let mut names = Vec::new();
    ports(app, d, ui, now.time, &mut names);
    ui.names(&names);

    // Marks that share a port stand in a small stack above it.
    let mut stack: Vec<(Place, usize)> = Vec::new();
    let mut lift = |p: Place| {
        let i = match stack.iter_mut().find(|s| s.0 == p) {
            Some(s) => {
                s.1 += 1;
                s.1
            }
            None => {
                stack.push((p, 0));
                0
            }
        };
        [((i % 2) as f32) * 49.0, -24.0 - (i / 2) as f32 * 27.0]
    };
    for b in d.beliefs() {
        let (lat, lon) = lanes::spot(b.at);
        let Some([x, y]) = ui.at(lat, lon) else {
            continue;
        };
        let [dx, dy] = lift(b.at);
        let at = [x + dx, y + dy];
        let owner = atlas().squadron(b.fleet).owner;
        let days = d.now.saturating_sub(b.seen) / DAY;
        let alpha = (b.sure as f32 / 100.0 * (1.0 - days.min(40) as f32 / 70.0)).clamp(0.28, 1.0);
        // Doubt grows with every day of silence.
        let blot = (days as f32 * 0.9).min(34.0);
        if days > 1 && !asked.contains(&b.fleet) {
            let r = Rect::new(at[0] - 14.0, at[1] - 6.0, 28.0, 12.0);
            let c = colour(owner).with_alpha(0.16);
            ui.paint.shape(r, 6.0, [c, c], blot, 0.0);
        }
        let text = if b.sure < 60 {
            format!("{}?", b.strength)
        } else {
            b.strength.to_string()
        };
        let tip = format!(
            "{} {}: {}. {}, {}.",
            owner.adjective(),
            words::fleet(b.fleet),
            words::ships(b.strength),
            words::why(d, b).first().cloned().unwrap_or_default(),
            words::sureness(b.sure)
        );
        let chosen = app.pick == Some(Pick::Rival(b.fleet));
        mark(
            ui,
            at,
            owner,
            &text,
            alpha,
            chosen,
            Act::Pick(Pick::Rival(b.fleet)),
            &tip,
        );
    }
    for o in d.fleets.iter().filter(|o| o.strength > 0) {
        let ((lat, lon), in_port) = reckon(o, t);
        let Some([x, y]) = ui.at(lat, lon) else {
            continue;
        };
        let place = o
            .voyage
            .iter()
            .rev()
            .find(|s| f64::from(s.arrives) <= t)
            .map_or(o.at, |s| s.place);
        let [dx, dy] = if in_port { lift(place) } else { [0.0, 0.0] };
        let chosen = app.pick == Some(Pick::Own(o.fleet));
        let tip = format!(
            "{}: {}, {} captain. Last heard from at {}, {}.",
            words::fleet(o.fleet),
            words::ships(o.strength),
            o.temper.name(),
            words::port(o.at),
            words::age(o.seen, d.now)
        );
        mark(
            ui,
            [x + dx, y + dy],
            d.me,
            &o.strength.to_string(),
            1.0,
            chosen,
            Act::Pick(Pick::Own(o.fleet)),
            &tip,
        );
    }
    flashes(app, d, ui);
    if app.tab == Tab::Secret
        && let Some(tale) = &app.tale
    {
        let (lat, lon) = lanes::spot(tale.story.at);
        if let (Some(at), false) = (ui.at(lat, lon), tale.sham) {
            ui.paint.ring(at, 16.0, 2.0, rgb(0x6a2f8a));
        }
        if let Some(b) = tale.story.bound {
            let mut at = tale.story.at;
            for p in d.chart().steam.path(at, b) {
                trace(
                    ui,
                    &lanes::whole(at, p),
                    2.5,
                    rgb(0x6a2f8a).with_alpha(0.7),
                    Some((4.0, 6.0)),
                );
                at = p;
            }
        }
    }
}
