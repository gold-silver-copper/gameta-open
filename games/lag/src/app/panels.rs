//! The papers round the chart.

use super::{Act, App, INK, PAPER, Pick, Screen, Tab, Tale, bright, is_cable, is_rival_station};
use crate::sim::atlas::{Kind, Place, Power, atlas};
use crate::sim::desk::{Belief, Case, Desk, Found, OwnFleet, Reach, Report, Source};
use crate::sim::orders::{Channel, Mark, Order};
use crate::sim::rules::{self, DAY, MAX_STRENGTH, Resolve, SEASON, price, value};
use crate::sim::world::WIRELESS_YEAR;
use crate::words;
use board::{Align, Face, State, Ui, rgba};
use gpu::{Color, Rect, rgb};

const LEFT: f32 = 300.0;
const RIGHT: f32 = 348.0;
const TOP: f32 = 52.0;

fn on(b: bool) -> State {
    if b { State::On } else { State::Plain }
}

fn can(b: bool) -> State {
    if b { State::Plain } else { State::Off }
}

fn small(ui: &mut Ui<Act>, r: Rect, s: &str, c: Color) {
    ui.write(r, s, 14.0, Face::Serif, c, Align::Left);
}

/// Wrapped text that says how far it got.
fn prose(ui: &mut Ui<Act>, r: &mut Rect, s: &str, size: f32, c: Color) {
    let h = ui.paint.paragraph(r.x, r.y, r.w, s, size, ui.theme.face, c);
    r.take_top(h + 3.0);
}

pub fn room(app: &App, ui: &mut Ui<Act>) {
    let Some(d) = app.desk() else { return };
    left(app, d, ui);
    right(app, d, ui);
    bottom(app, d, ui);
    top(app, d, ui);
    if let Some(l) = &app.lesson
        && app.notices.is_empty()
        && app.screen == Screen::Room
    {
        l.draw(app, d, ui);
    }
    notices(app, ui);
    if let Some((s, _)) = &app.note
        && app.notices.is_empty()
    {
        let w = ui.paint.width(s, 17.0, Face::SerifBold) + 40.0;
        let x = LEFT + (ui.width() - LEFT - RIGHT - w) * 0.5;
        let y = if app.lesson.is_some() {
            250.0
        } else {
            TOP + 12.0
        };
        let r = Rect::new(x, y, w, 34.0);
        ui.paint.rect(r, 3.0, rgba(0x2c1d12, 0.95));
        ui.write(r, s, 17.0, Face::SerifBold, ui.theme.accent, Align::Centre);
    }
}

fn top(app: &App, d: &Desk, ui: &mut Ui<Act>) {
    let t = ui.theme;
    let mut r = ui.panel(Rect::new(0.0, -4.0, ui.width(), TOP));
    r.y += 4.0;
    r.h -= 2.0;
    let day = r.take_left(200.0);
    let words = format!("{} {}", words::date(d.now), words::year(d.now));
    ui.write(day, &words, 21.0, Face::SerifBold, t.text, Align::Left);
    ui.tip(
        day,
        &format!(
            "The season ends in {}. Then the ships come in, and the year is judged.",
            words::span(d.left())
        ),
    );
    let track = Rect::new(day.x, day.bottom() + 1.0, 178.0, 3.0);
    ui.paint.rect(track, 1.5, t.edge.with_alpha(0.4));
    let done = (d.now % SEASON) as f32 / SEASON as f32;
    ui.paint.rect(
        Rect::new(track.x, track.y, track.w * done, 3.0),
        1.5,
        t.accent,
    );

    for (label, act, state, w) in [
        ("Menu", Act::Menu, State::Plain, 62.0),
        ("Help", Act::Help, State::Plain, 58.0),
    ] {
        let b = r.take_right(w);
        r.take_right(6.0);
        ui.button(b, label, state, act);
    }
    r.take_right(10.0);
    for (i, label) in ["Fast", "Steady", "Slow"].iter().enumerate() {
        let i = 2 - i;
        let b = r.take_right(62.0);
        r.take_right(4.0);
        ui.button(b, label, on(!app.paused && app.speed == i), Act::Speed(i));
    }
    let b = r.take_right(74.0);
    ui.button(
        b,
        if app.paused { "Go on" } else { "Pause" },
        on(app.paused),
        Act::Pause,
    );
    r.take_right(16.0);
    let m = r.take_right(74.0);
    ui.write(
        m,
        &format!("£{}", d.money),
        22.0,
        Face::SerifBold,
        t.accent,
        Align::Centre,
    );
    ui.tip(m, "What the treasury has left us, in hundred thousands. The next vote is on the first of April.");
    let each = (r.w / 4.0).min(150.0);
    for p in Power::ALL {
        let c = r.take_left(each);
        let mine = p == d.me;
        let face = if mine { Face::SerifBold } else { Face::Serif };
        ui.paint
            .rect(Rect::new(c.x, c.y + 6.0, 5.0, c.h - 12.0), 2.0, bright(p));
        let cell = Rect::new(c.x + 11.0, c.y, c.w - 14.0, c.h);
        let n = if d.fallen[p] {
            "fallen".into()
        } else {
            d.standing[p].to_string()
        };
        ui.write(
            cell,
            &format!("{} {n}", p.name()),
            18.0,
            face,
            if mine { t.text } else { t.dim },
            Align::Left,
        );
        let mut tip = format!(
            "{}'s standing in the world, as far as the news has come.",
            p.name()
        );
        if mine {
            tip.push_str(" If ours reaches nothing, the government falls.");
        } else if d.war[p] {
            tip.push_str(" We are at war.");
            ui.paint.rect(
                Rect::new(c.x + 11.0, c.bottom() - 4.0, c.w - 24.0, 3.0),
                1.0,
                rgb(0xd8402c),
            );
        } else {
            let k = d.tension[p] as f32 / 100.0;
            tip.push_str(&format!(
                " Ill will between us: {} of 100. At 100 it is war.",
                d.tension[p]
            ));
            ui.paint.rect(
                Rect::new(c.x + 11.0, c.bottom() - 4.0, (c.w - 24.0) * k, 3.0),
                1.0,
                rgb(0xc27a35),
            );
        }
        ui.tip(c, &tip);
    }
}

/// A row of blocks: what is there, what is coming, what could come.
fn strength(ui: &mut Ui<Act>, r: Rect, there: i32, coming: i32, could: i32, c: Color) {
    let each = 11.0_f32.min((r.w - 2.0) / (there + coming + could).max(1) as f32);
    let mut x = r.x;
    for (n, kind) in [(there, 0), (coming, 1), (could, 2)] {
        for _ in 0..n {
            let b = Rect::new(x, r.y + 3.0, each - 2.0, r.h - 6.0);
            match kind {
                0 => ui.paint.rect(b, 1.0, c),
                1 => {
                    ui.paint.rect(b, 1.0, c.with_alpha(0.38));
                    ui.paint.frame(b, 1.0, 1.0, c);
                }
                _ => ui.paint.frame(b, 1.0, 1.0, c.with_alpha(0.28)),
            }
            x += each;
        }
    }
}

fn card(app: &App, d: &Desk, ui: &mut Ui<Act>, case: &Case, mut r: Rect) {
    let t = ui.theme;
    let place = Desk::case_place(case);
    let chosen = app.pick == Some(Pick::Quarrel(case.quarrel))
        || app.draft.is_some_and(|x| x.to == Some(place));
    let over = ui.press(r, Act::Pick(Pick::Quarrel(case.quarrel)));
    ui.paint.rect(
        r,
        3.0,
        if chosen || over {
            rgba(0x5a3c22, 0.95)
        } else {
            rgba(0x3d2817, 0.9)
        },
    );
    ui.paint.frame(
        r,
        3.0,
        if chosen { 2.0 } else { 1.0 },
        if chosen { t.accent } else { t.edge },
    );
    r = r.shrink(8.0);
    let mut line = r.take_top(22.0);
    let left = case.deadline.saturating_sub(d.now);
    let when = line.take_right(92.0);
    let hot = left < 6 * DAY;
    ui.write(
        line,
        words::port(place),
        19.0,
        Face::SerifBold,
        t.text,
        Align::Left,
    );
    ui.write(
        when,
        &words::span(left),
        17.0,
        Face::SerifBold,
        if hot { rgb(0xff8a5c) } else { t.accent },
        Align::Right,
    );
    let i = d.interest(case, d.me);
    let worth = value(case.stake, i);
    small(
        ui,
        r.take_top(18.0),
        &format!(
            "{}. For us: {}, worth {worth}",
            words::quarrel(case.quarrel).0,
            words::interest(i)
        ),
        t.dim,
    );
    let w = d.weigh_up(case);
    let here: i32 = d
        .fleets
        .iter()
        .filter(|f| f.at == place && f.bound() == place)
        .map(|f| f.strength)
        .sum();
    let ours = d.ours(place, case.deadline);
    for p in Power::ALL {
        let mut row = r.take_top(17.0);
        let name = row.take_left(68.0);
        small(ui, name, p.name(), if p == d.me { t.text } else { t.dim });
        let (a, b, c) = if p == d.me {
            (here, ours - here, 0)
        } else {
            (w[p].there, w[p].coming, w[p].could)
        };
        // Whose honour is touched will not leave quietly.
        if d.interest(case, p) >= 3 {
            let x = name.x + ui.paint.width(p.name(), 14.0, Face::Serif) + 3.0;
            ui.write(
                Rect::new(x, name.y, 8.0, name.h),
                "!",
                15.0,
                Face::SerifBold,
                rgb(0xff8a5c),
                Align::Left,
            );
        }
        let about = if p == d.me { ours * 10 } else { w[p].expected };
        let count = row.take_right(26.0);
        let c2 = if p == d.me { t.text } else { t.dim };
        ui.write(
            count,
            &format!("{}", (about + 5) / 10),
            15.0,
            Face::SerifBold,
            c2,
            Align::Right,
        );
        strength(ui, row, a, b, c, bright(p));
        let tip = if p == d.me {
            format!(
                "Ours: {} there, {} on the way and in time.",
                words::ships(a),
                b
            )
        } else {
            format!(
                "{} ({}): {} reported there, {} reported coming, {} more could be there in time. Weighed by how sure we are: about {:.1}.",
                p.name(),
                words::interest(d.interest(case, p)),
                a,
                b,
                c,
                w[p].expected as f32 / 10.0
            )
        };
        ui.tip(Rect::new(name.x, name.y, r.w, 17.0), &tip);
    }
}

fn left(app: &App, d: &Desk, ui: &mut Ui<Act>) {
    let t = ui.theme;
    let h = ui.height() - TOP;
    let mut r = ui.panel(Rect::new(-4.0, TOP - 2.0, LEFT, h + 8.0));
    r.x += 2.0;
    ui.heading(r.take_top(26.0), "Quarrels");
    r.take_top(6.0);
    let cases: Vec<Case> = d.open_cases().copied().collect();
    if cases.is_empty() {
        let mut q = r.take_top(60.0);
        prose(
            ui,
            &mut q,
            "All quiet, as far as anyone has written. A season brings two or three.",
            15.0,
            t.dim,
        );
    }
    for c in &cases {
        let area = r.take_top(128.0);
        card(app, d, ui, c, area);
        r.take_top(7.0);
    }
    if !cases.is_empty() {
        let key = r.take_top(18.0);
        small(
            ui,
            key,
            "solid there, shaded coming, outline could; ! honour",
            t.dim,
        );
    }
    r.take_top(4.0);
    ui.heading(r.take_top(26.0), "Our squadrons");
    r.take_top(4.0);
    for o in &d.fleets {
        let row = r.take_top(41.0);
        squadron(app, d, ui, o, row);
    }
}

/// What a squadron of ours is doing, in a few words.
fn doing(d: &Desk, o: &OwnFleet) -> String {
    if o.strength <= 0 {
        return "lost".into();
    }
    if let Some(p) = &o.pending {
        let left = words::span(p.expected.saturating_sub(d.now).max(1));
        return match p.to {
            Some(to) => format!("letter reaches him in {left}, then {}", words::port(to)),
            None => format!("new page reaches him in {left}"),
        };
    }
    let to = o.bound();
    if o.arrives() > d.now {
        format!(
            "for {}, due in {}",
            words::port(to),
            words::span(o.arrives() - d.now)
        )
    } else {
        format!("at {}", words::port(to))
    }
}

fn squadron(app: &App, d: &Desk, ui: &mut Ui<Act>, o: &OwnFleet, mut r: Rect) {
    let t = ui.theme;
    let chosen = app.pick == Some(Pick::Own(o.fleet));
    let over = if o.strength > 0 {
        ui.press(r, Act::Pick(Pick::Own(o.fleet)))
    } else {
        false
    };
    if chosen || over {
        ui.paint.rect(r, 3.0, rgba(0x5a3c22, 0.9));
    }
    if chosen {
        ui.paint.frame(r, 3.0, 1.5, t.accent);
    }
    let badge = r.take_left(34.0);
    ui.write(
        badge,
        &o.strength.to_string(),
        20.0,
        Face::SerifBold,
        bright(d.me),
        Align::Centre,
    );
    r.y += 2.0;
    ui.write(
        r.take_top(20.0),
        words::fleet(o.fleet),
        15.5,
        Face::SerifBold,
        t.text,
        Align::Left,
    );
    small(ui, r.take_top(17.0), &doing(d, o), t.dim);
}

// ------------------------------------------------------------------ telegrams

fn right(app: &App, d: &Desk, ui: &mut Ui<Act>) {
    let t = ui.theme;
    let x = ui.width() - RIGHT + 4.0;
    let mut r = ui.panel(Rect::new(x, TOP - 2.0, RIGHT, ui.height() - TOP + 8.0));
    r.w -= 4.0;
    let mut tabs = r.take_top(30.0);
    let each = tabs.w / 3.0;
    for (tab, name) in [
        (Tab::Telegrams, "Telegrams"),
        (Tab::Treasury, "Treasury"),
        (Tab::Secret, "Secret"),
    ] {
        let b = tabs.take_left(each);
        ui.button(
            Rect::new(b.x, b.y, b.w - 5.0, b.h),
            name,
            on(app.tab == tab),
            Act::Tab(tab),
        );
    }
    r.take_top(8.0);
    r.h -= 6.0;
    match app.tab {
        Tab::Telegrams => telegrams(app, d, ui, r),
        Tab::Treasury => treasury(d, ui, r),
        Tab::Secret => secret(app, d, ui, r, t.dim),
    }
}

enum Paper<'a> {
    Report(&'a Report),
    News(usize),
}

fn telegrams(app: &App, d: &Desk, ui: &mut Ui<Act>, mut r: Rect) {
    let t = ui.theme;
    let about = match app.pick {
        Some(Pick::Rival(f)) => Some(f),
        _ => None,
    };
    let begin = d.season * SEASON;
    let mut list: Vec<(u32, Paper<'_>)> = d
        .reports
        .iter()
        .filter(|p| p.source != Source::Annual || about.is_some())
        .filter(|p| about.is_none_or(|f| p.sight.fleet == f))
        .map(|p| (p.received, Paper::Report(p)))
        .collect();
    if about.is_none() {
        list.extend(
            d.news
                .iter()
                .enumerate()
                .filter(|(_, n)| n.received >= begin)
                .map(|(i, n)| (n.received, Paper::News(i))),
        );
    }
    list.sort_by_key(|(when, _)| std::cmp::Reverse(*when));
    let head = match about {
        Some(f) => format!("About the {}", words::fleet(f)),
        None => "Everything that has come in".into(),
    };
    small(ui, r.take_top(20.0), &head, t.dim);
    if list.is_empty() {
        let mut q = r;
        prose(
            ui,
            &mut q,
            "Nothing yet. The wire will tell you when there is something.",
            15.0,
            t.dim,
        );
        return;
    }
    // The chosen telegram has its own place, with what can be done about it.
    if let Some(rep) = app.read.and_then(|id| d.report(id)) {
        let area = r.take_top(212.0);
        r.take_top(8.0);
        opened(d, ui, rep, area);
    }
    ui.list("telegrams", r, 84.0, list.len(), |ui, i, row| {
        match list.get(i) {
            Some((_, Paper::Report(p))) => slip(app, d, ui, p, row),
            Some((_, Paper::News(n))) => {
                if let Some(n) = d.news.get(*n) {
                    let (head, text) = words::news(n);
                    let mut a = Rect::new(row.x, row.y, row.w - 3.0, row.h - 7.0);
                    ui.paint.rect(a, 2.0, rgba(0xe6d9b8, 0.92));
                    a = a.shrink(7.0);
                    ui.write(
                        a.take_top(18.0),
                        &head,
                        15.5,
                        Face::SerifBold,
                        INK,
                        Align::Left,
                    );
                    let age = words::age(n.sent, n.received);
                    small(
                        ui,
                        a.take_bottom(17.0),
                        &format!("{}, {age} when it came", words::port(n.from)),
                        rgb(0x6d5b44),
                    );
                    ui.write(a, &text, 14.5, Face::Serif, INK, Align::Left);
                    ui.tip(row, &text);
                }
            }
            None => {}
        }
    });
}

fn stamp(d: &Desk, p: &Report) -> Option<(&'static str, Color)> {
    match (p.mark, p.found) {
        (_, Some(Found::Nobody(_))) => Some(("FALSE", rgb(0x9c2a1c))),
        (Mark::Doubted, _) => Some(("DOUBTED", rgb(0x9c2a1c))),
        (_, Some(Found::Witness(_))) => Some(("SEEN", rgb(0x1f6a3d))),
        (Mark::Trusted, _) => Some(("TRUSTED", rgb(0x1f6a3d))),
        _ if p.asked => Some(("ASKED", rgb(0x8a5a10))),
        _ if d.our_man_is_silent(p) => Some(("UNCONFIRMED", rgb(0x8a5a10))),
        _ => None,
    }
}

fn slip(app: &App, d: &Desk, ui: &mut Ui<Act>, p: &Report, row: Rect) {
    let mut a = Rect::new(row.x, row.y, row.w - 3.0, row.h - 7.0);
    let over = ui.press(a, Act::Read(p.id));
    let chosen = app.read == Some(p.id);
    ui.paint
        .rect(a, 2.0, if over || chosen { rgb(0xfff4d6) } else { PAPER });
    let who = atlas().squadron(p.sight.fleet).owner;
    ui.paint
        .rect(Rect::new(a.x, a.y, 5.0, a.h), 1.0, super::colour(who));
    if chosen {
        ui.paint.frame(a, 2.0, 2.0, ui.theme.accent);
    }
    a = Rect::new(a.x + 5.0, a.y, a.w - 5.0, a.h).shrink(6.0);
    let mut top = a.take_top(17.0);
    if let Some((s, c)) = stamp(d, p) {
        let w = ui.paint.width(s, 12.0, Face::Bold) + 8.0;
        let b = top.take_right(w);
        ui.paint.frame(b, 2.0, 1.4, c);
        ui.write(b, s, 12.0, Face::Bold, c, Align::Centre);
    }
    let age = d.now.saturating_sub(p.sent);
    ui.write(
        top,
        p.source.name(),
        14.5,
        Face::SerifBold,
        INK,
        Align::Left,
    );
    let foot = a.take_bottom(16.0);
    let copies = d.echoes(p).count();
    let same = if copies > 0 && matches!(p.source, Source::Press(_)) {
        format!("   {} with the same words", copies + 1)
    } else {
        String::new()
    };
    small(
        ui,
        foot,
        &format!(
            "{}, {} old{same}",
            words::port(p.from),
            words::span(age.max(1))
        ),
        rgb(0x6d5b44),
    );
    let ink = if p.mark == Mark::Doubted {
        INK.with_alpha(0.5)
    } else {
        INK
    };
    let lines = ui.paint.wrap(&words::wording(p), 14.0, Face::Serif, a.w);
    for (i, l) in lines.iter().take(2).enumerate() {
        let more = i == 1 && lines.len() > 2;
        let s = if more { format!("{l}…") } else { l.clone() };
        ui.write(a.take_top(17.0), &s, 14.0, Face::Serif, ink, Align::Left);
    }
}

fn opened(d: &Desk, ui: &mut Ui<Act>, p: &Report, area: Rect) {
    let brown = rgb(0x6d5b44);
    ui.block(area);
    ui.paint.rect(area, 2.0, rgb(0xfff4d6));
    ui.paint.frame(area, 2.0, 2.0, ui.theme.accent);
    let mut a = area.shrink(9.0);
    let buttons = a.take_bottom(30.0);
    ui.write(
        a.take_top(20.0),
        p.source.name(),
        17.0,
        Face::SerifBold,
        INK,
        Align::Left,
    );
    small(
        ui,
        a.take_top(18.0),
        &format!(
            "Sent {} from {}, came {}",
            words::date(p.sent),
            words::port(p.from),
            words::date(p.received)
        ),
        brown,
    );
    prose(ui, &mut a, &words::wording(p), 15.0, INK);
    let copies = d.echoes(p).count();
    let note = if let Some(f) = p.found {
        words::found(f)
    } else if p.asked {
        format!(
            "We have asked at {}. The answer is on its way.",
            words::port(p.sight.at)
        )
    } else if copies > 0 && matches!(p.source, Source::Press(_)) {
        format!(
            "{} of these say it in the same words: perhaps one story, copied.",
            copies + 1
        )
    } else if d.our_man_is_silent(p) {
        format!(
            "Our own man at {} should have seen this. He has not written.",
            words::port(p.sight.at)
        )
    } else {
        format!("One such word counts {} with us.", p.source.weight())
    };
    prose(ui, &mut a, &note, 14.0, brown);
    let there = d.chart().post.ticks(d.capital(), p.sight.at);
    let back = there + d.chart().post.ticks(p.sight.at, d.capital()) + 2;
    let each = buttons.w / 3.0;
    let mut b = buttons;
    let ask = b.take_left(each);
    let free =
        !p.asked && p.found.is_none() && p.source != Source::Annual && d.money >= price::TRACE;
    dark(
        ui,
        Rect::new(ask.x, ask.y, ask.w - 5.0, ask.h),
        &format!("Ask, £{}", price::TRACE),
        can(free),
        Act::Ask(p.id),
    );
    ui.tip(
        ask,
        &format!(
            "Ask at {} who really saw it. The answer takes {}.",
            words::port(p.sight.at),
            words::span(back)
        ),
    );
    let (doubted, trusted) = (p.mark == Mark::Doubted, p.mark == Mark::Trusted);
    let q = b.take_left(each);
    let all = copies > 0 && !doubted;
    dark(
        ui,
        Rect::new(q.x, q.y, q.w - 5.0, q.h),
        if all && b_first(d, p) {
            "One is enough"
        } else {
            "Doubt"
        },
        on(doubted),
        if all && b_first(d, p) {
            Act::MarkCopies(p.id, Mark::Doubted)
        } else {
            Act::Mark(p.id, if doubted { Mark::Plain } else { Mark::Doubted })
        },
    );
    ui.tip(
        q,
        if all && b_first(d, p) {
            "Keep this copy and strike out the others that use the same words."
        } else {
            "Strike it out: it no longer counts here, or in what we tell our captains."
        },
    );
    let w = b.take_left(each);
    dark(
        ui,
        Rect::new(w.x, w.y, w.w - 1.0, w.h),
        "Trust",
        on(trusted),
        Act::Mark(p.id, if trusted { Mark::Plain } else { Mark::Trusted }),
    );
    ui.tip(w, "Let it count four times.");
}

/// Whether copies of this report are still counted beside it.
fn b_first(d: &Desk, p: &Report) -> bool {
    d.echoes(p).any(|e| e.mark != Mark::Doubted) && matches!(p.source, Source::Press(_))
}

/// A button on paper: the theme's ink is for wood.
fn dark(ui: &mut Ui<Act>, r: Rect, s: &str, state: State, act: Act) {
    let keep = ui.theme;
    ui.theme.text = INK;
    ui.theme.dim = rgb(0x8a7a60);
    ui.theme.size = 15.0;
    ui.button(r, s, state, act);
    ui.theme = keep;
}

// ------------------------------------------------------------------- treasury

fn buy(ui: &mut Ui<Act>, r: &mut Rect, name: &str, cost: i32, ok: bool, tip: &str, o: Order) {
    let mut row = r.take_top(30.0);
    r.take_top(4.0);
    let b = row.take_right(64.0);
    ui.button(b, &format!("£{cost}"), can(ok), Act::Give(o));
    ui.write(row, name, 15.5, Face::Serif, ui.theme.text, Align::Left);
    ui.tip(row, tip);
}

fn treasury(d: &Desk, ui: &mut Ui<Act>, mut r: Rect) {
    let t = ui.theme;
    ui.heading(r.take_top(26.0), &format!("£{} to spend", d.money));
    r.take_top(4.0);
    prose(
        ui,
        &mut r,
        "A keel laid now is a ship on the first of April.",
        14.5,
        t.dim,
    );
    for o in &d.fleets {
        buy(
            ui,
            &mut r,
            &format!("A ship for the {}", words::fleet(o.fleet)),
            price::SHIP,
            d.money >= price::SHIP && o.strength < MAX_STRENGTH,
            "Joins next season. Damaged squadrons also mend one ship a winter for nothing.",
            Order::BuyShip(o.fleet),
        );
    }
    r.take_top(6.0);
    ui.heading(r.take_top(26.0), "Wireless");
    r.take_top(4.0);
    if words::year(d.now) < WIRELESS_YEAR {
        prose(
            ui,
            &mut r,
            &format!("No set small enough for a cruiser until {WIRELESS_YEAR}."),
            14.5,
            t.dim,
        );
    } else {
        for o in d.fleets.iter().filter(|o| !o.wireless && o.strength > 0) {
            buy(
                ui,
                &mut r,
                words::fleet(o.fleet),
                price::WIRELESS,
                d.money >= price::WIRELESS,
                "Orders reach him at sea at once. Every rival hears him answer, and knows where he is.",
                Order::BuyWireless(o.fleet),
            );
        }
    }
    r.take_top(6.0);
    ui.heading(r.take_top(26.0), "The watch");
    r.take_top(6.0);
    let v = (f32::from(d.alarm) - 10.0) / 90.0;
    ui.slider(
        r.take_top(44.0),
        "Man the guns when",
        v,
        &format!("{}% sure", d.alarm),
        Act::Alarm,
    );
    r.take_top(4.0);
    let up: Vec<&str> = d
        .alerted
        .iter()
        .filter(|a| a.1 > d.now)
        .map(|a| words::port(a.0))
        .collect();
    let state = if up.is_empty() {
        "No station is on alert.".into()
    } else {
        format!("On alert: {}.", up.join(", "))
    };
    prose(
        ui,
        &mut r,
        &format!(
            "{state} Each alarm costs £{} and gives offence. A station asleep can be taken in a morning.",
            price::ALERT
        ),
        14.5,
        t.dim,
    );
    r.take_top(4.0);
    prose(
        ui,
        &mut r,
        "Consuls and new cables: click a port. Listening rooms: click the bead on a wire.",
        14.5,
        t.dim,
    );
}

fn secret(app: &App, d: &Desk, ui: &mut Ui<Act>, mut r: Rect, dim: Color) {
    ui.heading(r.take_top(26.0), "Tell a story");
    r.take_top(4.0);
    prose(
        ui,
        &mut r,
        "What the papers print, other cabinets weigh. Several will copy it, and it will look like several witnesses. Best is a lie that could be true.",
        14.5,
        dim,
    );
    let Some(Tale { story, sham }) = app.tale else {
        return;
    };
    let mut row = |ui: &mut Ui<Act>, name: &str, v: &str, act: Act| {
        let mut a = r.take_top(30.0);
        r.take_top(5.0);
        let n = a.take_left(84.0);
        ui.write(n, name, 15.5, Face::Serif, dim, Align::Left);
        ui.button(a, v, State::Plain, act);
    };
    let sq = atlas().squadron(story.fleet);
    row(
        ui,
        "Squadron",
        &format!("{} {}", sq.owner.adjective(), sq.name),
        Act::StoryFleet,
    );
    if !sham {
        row(ui, "Seen at", words::port(story.at), Act::StoryAt);
    }
    row(
        ui,
        "Bound for",
        story.bound.map_or("nowhere", words::port),
        Act::StoryBound,
    );
    if !sham {
        let mut a = r.take_top(30.0);
        r.take_top(5.0);
        let n = a.take_left(84.0);
        ui.write(n, "Ships", 15.5, Face::Serif, dim, Align::Left);
        let (less, more) = (a.take_left(40.0), a.take_right(40.0));
        ui.button(less, "-", State::Plain, Act::StoryShips(-1));
        ui.button(more, "+", State::Plain, Act::StoryShips(1));
        ui.write(
            a,
            &story.strength.to_string(),
            19.0,
            Face::SerifBold,
            ui.theme.text,
            Align::Centre,
        );
    }
    ui.button(
        r.take_top(30.0),
        "As a sham telegram",
        on(sham),
        Act::StorySham,
    );
    r.take_top(6.0);
    let post = &d.chart().post;
    let mut text = if sham {
        "An order to our own squadron, sent in clear and never meant. It costs little and is worth something only if a rival listens on our wires.".to_string()
    } else {
        let far = d
            .chart()
            .steam
            .ticks(d.own(story.fleet).map_or(story.at, |o| o.at), story.at);
        let mut s = format!(
            "It reaches an editor at {} in {}.",
            words::port(story.at),
            words::span(post.ticks(d.capital(), story.at).max(1))
        );
        if sq.owner == d.me && far > 0 {
            s.push_str(&format!(
                " Anyone who knows where the {} last lay will count {} for the voyage.",
                sq.name,
                words::span(far)
            ));
        }
        s
    };
    if story.bound == Some(story.at) {
        text = "It cannot be bound for where it is.".into();
    }
    prose(ui, &mut r, &text, 14.5, dim);
    let cost = if sham { price::SHAM } else { price::STORY };
    ui.button(
        r.take_top(34.0),
        &format!(
            "{}, £{cost}",
            if sham { "Send it" } else { "Have it printed" }
        ),
        can(d.money >= cost && story.bound != Some(story.at)),
        Act::StoryTell,
    );
    r.take_top(12.0);
    ui.heading(r.take_top(26.0), "Ears");
    r.take_top(4.0);
    let ears: Vec<String> = d
        .listening
        .iter()
        .filter_map(|i| d.wires.get(usize::from(*i)))
        .map(|w| format!("{} to {}", words::port(w.a), words::port(w.b)))
        .collect();
    let text = if ears.is_empty() {
        "We listen on no wire but our own. Click the bead on a wire to open a room there, or to have it cut.".to_string()
    } else {
        format!("We listen on: {}.", ears.join("; "))
    };
    prose(ui, &mut r, &text, 14.5, dim);
}

// --------------------------------------------------------------------- bottom

fn bottom(app: &App, d: &Desk, ui: &mut Ui<Act>) {
    let Some(pick) = app.pick else { return };
    let w = (ui.width() - LEFT - RIGHT - 24.0).min(800.0);
    let x = LEFT + (ui.width() - LEFT - RIGHT - w) * 0.5;
    let h = match pick {
        Pick::Own(_) => 270.0,
        Pick::Rival(f) => {
            let lines = d.belief(f).map_or(1, |b| words::why(d, b).len());
            88.0 + 22.0 * (lines + d.open_cases().count()) as f32
        }
        Pick::Quarrel(_) => 236.0,
        Pick::Port(_) | Pick::Wire(_) => 150.0,
    };
    let mut r = ui.panel(Rect::new(x, ui.height() - h - 10.0, w, h));
    let close = Rect::new(r.right() - 24.0, r.y - 4.0, 26.0, 26.0);
    match pick {
        Pick::Own(f) => {
            if let Some(o) = d.own(f) {
                order(app, d, ui, o, &mut r);
            }
        }
        Pick::Rival(f) => match d.belief(f) {
            Some(b) => dossier(d, ui, b, &mut r),
            None => {
                ui.heading(r.take_top(28.0), words::fleet(f));
                prose(
                    ui,
                    &mut r,
                    "We believe nothing about it now: every report is struck out.",
                    16.0,
                    ui.theme.dim,
                );
            }
        },
        Pick::Quarrel(q) => quarrel(d, ui, q, &mut r),
        Pick::Port(p) => port(d, ui, p, &mut r),
        Pick::Wire(i) => wire(d, ui, i, &mut r),
    }
    ui.button(close, "x", State::Plain, Act::Drop);
}

fn chip(ui: &mut Ui<Act>, r: &mut Rect, s: &str, state: State, act: Act, tip: &str) {
    let w = ui.paint.width(s, ui.theme.size, ui.theme.strong) + 18.0;
    let b = r.take_left(w);
    r.take_left(5.0);
    ui.button(b, s, state, act);
    ui.tip(b, tip);
}

fn order(app: &App, d: &Desk, ui: &mut Ui<Act>, o: &OwnFleet, r: &mut Rect) {
    let t = ui.theme;
    ui.theme.size = 15.0;
    let Some(x) = app.draft else { return };
    let head = format!(
        "{}, {}, a {} captain",
        words::fleet(o.fleet),
        words::ships(o.strength),
        o.temper.name()
    );
    let mut line = r.take_top(27.0);
    line.w -= 30.0;
    ui.heading(line, &head);
    ui.tip(
        line,
        "A bold captain halves the ships he is only told of; a steady one counts them; a careful one adds one for luck.",
    );
    r.take_top(4.0);
    small(
        ui,
        r.take_top(18.0),
        &format!(
            "Last heard from at {}, {}. Now, we think: {}.",
            words::port(o.at),
            words::age(o.seen, d.now),
            doing(d, o)
        ),
        t.dim,
    );
    r.take_top(3.0);
    // Where to.
    let mut row = r.take_top(27.0);
    let send = row.take_right(104.0);
    row.take_right(8.0);
    small(ui, row.take_left(52.0), "Sail to", t.text);
    let cases: Vec<Case> = d.open_cases().copied().collect();
    for c in &cases {
        let p = Desk::case_place(c);
        chip(
            ui,
            &mut row,
            words::port(p),
            on(x.to == Some(p)),
            Act::Pick(Pick::Port(p)),
            "Or click any port on the chart.",
        );
    }
    if let Some(p) = x.to
        && !cases.iter().any(|c| Desk::case_place(c) == p)
    {
        chip(
            ui,
            &mut row,
            words::port(p),
            State::On,
            Act::Pick(Pick::Port(p)),
            "Click again to let him stay.",
        );
    }
    if x.to.is_none() {
        small(
            ui,
            row,
            "or click a port. None: he stays, with a new page",
            t.dim,
        );
    }
    ui.button(send, "Send order", State::On, Act::Send);
    r.take_top(5.0);
    // How.
    let mut row = r.take_top(27.0);
    small(ui, row.take_left(52.0), "Letter", t.text);
    for (c, name, tip) in [
        (
            Channel::Fastest,
            "Fastest",
            "Over anybody's wires. A rival with a room on one may read it.",
        ),
        (
            Channel::OwnWires,
            "Our wires",
            "Never over a rival's wire. Often slower.",
        ),
        (
            Channel::Wireless,
            "Wireless",
            "At once, wherever he is. Every rival hears where that is.",
        ),
    ] {
        let s = if c == Channel::Wireless && !o.wireless {
            State::Off
        } else {
            on(x.channel == c)
        };
        chip(ui, &mut row, name, s, Act::Way(c), tip);
    }
    if x.to.is_some() {
        row.take_left(12.0);
        small(ui, row.take_left(50.0), "Course", t.text);
        chip(
            ui,
            &mut row,
            "Shortest",
            on(!x.quiet),
            Act::Quiet(false),
            "By the quickest coaling ports, whoever watches them.",
        );
        chip(
            ui,
            &mut row,
            "Unseen",
            on(x.quiet),
            Act::Quiet(true),
            "Round the ports where a rival's officers would report him.",
        );
    }
    r.take_top(5.0);
    // The page he acts on.
    small(
        ui,
        r.take_top(18.0),
        "His page, for the day nobody can ask us:",
        t.text,
    );
    let mut row = r.take_top(27.0);
    for (q, name) in Resolve::ALL.iter().zip([
        "Stand",
        "Unless he sees more",
        "Unless told of more",
        "Give way",
    ]) {
        chip(
            ui,
            &mut row,
            name,
            on(x.page.resolve == *q),
            Act::Resolve(*q),
            q.words(),
        );
    }
    r.take_top(5.0);
    let mut row = r.take_top(27.0);
    if x.to.is_some_and(|p| is_rival_station(d, p)) {
        chip(
            ui,
            &mut row,
            "Take it by surprise",
            on(x.page.descend),
            Act::Surprise,
            "He falls on the station the hour he arrives. In peace it is an outrage, and probably a war.",
        );
    } else if x.to.is_some() {
        small(
            ui,
            row.take_left(212.0),
            "If a stronger squadron is there,",
            t.text,
        );
        let name = x
            .page
            .fallback
            .map_or("he stays".into(), |p| format!("on to {}", words::port(p)));
        chip(
            ui,
            &mut row,
            &name,
            State::Plain,
            Act::NextFallback,
            "Click for the next port.",
        );
    }
    r.take_top(4.0);
    let own = x.channel == Channel::OwnWires;
    let mut text = match d.courier(o.fleet, own) {
        Some(_) if x.channel == Channel::Wireless => "He has it within the hour.".into(),
        Some(c) => format!(
            "The letter finds him at {} on {} ({}).",
            words::port(c.address),
            words::date(c.arrives),
            words::span((c.arrives - d.now).max(1))
        ),
        None => String::new(),
    };
    let mut c = t.accent;
    if let Some(to) = x.to
        && let Some(v) = d.plan(o.fleet, to, x.quiet, own)
        && let Some(end) = v.last()
    {
        text.push_str(&format!(
            " He should be at {} on {}",
            words::port(to),
            words::date(end.arrives)
        ));
        if end.arrives / SEASON > d.season {
            text.push_str(", after the season");
        }
        match cases.iter().find(|c| Desk::case_place(c) == to) {
            Some(k) if end.arrives <= k.deadline => {
                text.push_str(&format!(
                    ", {} before it is settled.",
                    words::span(k.deadline - end.arrives)
                ));
            }
            Some(k) if end.arrives <= k.deadline + rules::IN_TIME => {
                text.push_str(": late, but near enough to count.");
            }
            Some(_) => {
                text.push_str(": too late.");
                c = rgb(0xff8a5c);
            }
            None => text.push('.'),
        }
    }
    prose(ui, r, &text, 15.0, c);
    ui.theme = t;
}

fn dossier(d: &Desk, ui: &mut Ui<Act>, b: &Belief, r: &mut Rect) {
    let t = ui.theme;
    let owner = atlas().squadron(b.fleet).owner;
    let mut head = r.take_top(28.0);
    head.w -= 30.0;
    ui.heading(
        head,
        &format!(
            "{} {}, {}: {} ({}%)",
            owner.adjective(),
            words::fleet(b.fleet),
            words::ships(b.strength),
            words::sureness(b.sure),
            b.sure
        ),
    );
    r.take_top(5.0);
    for s in &words::why(d, b) {
        prose(ui, r, s, 15.5, t.text);
    }
    let cases: Vec<Case> = d.open_cases().copied().collect();
    let mut out = Vec::new();
    for c in &cases {
        let i = crate::sim::atlas::By::from_fn(|p| d.interest(c, p));
        if let Some(x) = d
            .threats(Desk::case_place(c), c.deadline, i)
            .iter()
            .find(|x| x.fleet == b.fleet)
            && x.reach != Reach::Cannot
        {
            out.push(format!(
                "{}: {} ({}%).",
                words::port(Desk::case_place(c)),
                words::reach(x.reach),
                x.chance
            ));
        }
    }
    if !out.is_empty() {
        prose(ui, r, &out.join(" "), 15.0, t.accent);
    }
}

fn quarrel(d: &Desk, ui: &mut Ui<Act>, q: u8, r: &mut Rect) {
    let t = ui.theme;
    let (title, story, locals) = words::quarrel(q);
    let mut head = r.take_top(28.0);
    head.w -= 30.0;
    ui.heading(head, title);
    r.take_top(5.0);
    prose(ui, r, story, 15.0, t.dim);
    r.take_top(2.0);
    let Some(c) = d.case(q) else { return };
    let local = atlas()
        .quarrels
        .get(usize::from(q))
        .map_or(0, |q| q.local_strength);
    let (rival, about) = words::main_rival(d, c);
    let ours = d.ours(Desk::case_place(c), c.deadline);
    prose(
        ui,
        r,
        &format!(
            "Settled on {}. It takes {} to impose on {locals}.",
            words::date(c.deadline),
            words::ships(local)
        ),
        15.5,
        t.text,
    );
    let odds = rules::odds(ours * 10, about) / 10;
    let text = match c.outcome {
        Some(o) => words::outcome(o, locals),
        None if ours == 0 => format!(
            "We have nobody there and nobody coming. {} may bring about {:.0}.",
            rival.name(),
            about as f32 / 10.0
        ),
        None => format!(
            "We count on {}. {} may bring about {:.0}. If it came to guns, about {odds} in 100 for us.",
            words::ships(ours),
            rival.name(),
            about as f32 / 10.0
        ),
    };
    prose(ui, r, &text, 15.5, t.accent);
    // The nearest dangers by name.
    let i = crate::sim::atlas::By::from_fn(|p| d.interest(c, p));
    let mut near = d.threats(Desk::case_place(c), c.deadline, i);
    near.retain(|x| x.chance > 5 && c.outcome.is_none());
    near.sort_by_key(|x| std::cmp::Reverse((x.strength * x.chance, x.fleet)));
    for x in near.iter().take(3) {
        let s = atlas().squadron(x.fleet);
        let line = format!(
            "{} {}, {}: {} ({}%).",
            s.owner.adjective(),
            s.name,
            words::ships(x.strength),
            words::reach(x.reach),
            x.chance
        );
        let row = r.take_top(18.0);
        ui.paint.rect(
            Rect::new(row.x, row.y + 4.0, 5.0, 11.0),
            1.0,
            bright(s.owner),
        );
        let act = Act::Pick(Pick::Rival(x.fleet));
        let over = ui.press(row, act);
        small(
            ui,
            Rect::new(row.x + 11.0, row.y, row.w - 11.0, row.h),
            &line,
            if over { t.accent } else { t.text },
        );
    }
}

fn port(d: &Desk, ui: &mut Ui<Act>, p: Place, r: &mut Rect) {
    let t = ui.theme;
    let s = atlas().site(p);
    let mut head = r.take_top(28.0);
    head.w -= 30.0;
    let who = match (s.kind, d.owner(p)) {
        (Kind::Disputed, _) => d.rights(p).map_or("its own".into(), |r| {
            format!("coaling rights: {}", r.name())
        }),
        (_, Some(o)) => o.name().into(),
        _ => "neutral".into(),
    };
    ui.heading(head, &format!("{} ({who})", s.name));
    r.take_top(5.0);
    let news = words::span(d.chart().post.ticks(p, d.capital()));
    let watch = if d.watched(p) {
        "We have eyes there."
    } else {
        "Nobody there writes to us."
    };
    prose(
        ui,
        r,
        &format!("{watch} News from there takes {news}."),
        15.5,
        t.text,
    );
    let mut row = r.take_top(30.0);
    if d.owner(p) == Some(d.me) && s.kind == Kind::Station {
        let a = d.is_alerted(p);
        chip(
            ui,
            &mut row,
            &format!("Man the guns, £{}", price::ALERT),
            if a {
                State::Off
            } else {
                can(d.money >= price::ALERT)
            },
            Act::Give(Order::Alert { place: p }),
            "For a fortnight from the day the order arrives.",
        );
    } else if atlas().is_port(p) && !d.agents.contains(&p) && d.owner(p) != Some(d.me) {
        chip(
            ui,
            &mut row,
            &format!("A consul here, £{}", price::AGENT),
            can(d.money >= price::AGENT),
            Act::Give(Order::BuyAgent(p)),
            "He writes whenever a squadron comes or goes. He counts wrong about one time in three.",
        );
    }
    r.take_top(6.0);
    let mut row = r.take_top(30.0);
    small(ui, row.take_left(66.0), "Lay cable:", t.dim);
    let mut near: Vec<(u32, Place)> = atlas()
        .seas
        .iter()
        .filter_map(|s| {
            if s.a == p {
                Some((s.nm, s.b))
            } else if s.b == p {
                Some((s.nm, s.a))
            } else {
                None
            }
        })
        .filter(|(_, q)| {
            !d.wires.iter().any(|w| {
                w.owner == Some(d.me) && w.open && ((w.a, w.b) == (p, *q) || (w.b, w.a) == (p, *q))
            })
        })
        .collect();
    near.sort_unstable();
    for (nm, q) in near.into_iter().take(4) {
        let cost = price::cable(nm);
        chip(
            ui,
            &mut row,
            &format!("{} £{cost}", words::port(q)),
            can(d.money >= cost),
            Act::Give(Order::BuyCable { a: p, b: q }),
            "A cable of our own. It opens on the first of April.",
        );
    }
}

fn wire(d: &Desk, ui: &mut Ui<Act>, i: u8, r: &mut Rect) {
    let t = ui.theme;
    let Some(w) = d.wires.get(usize::from(i)) else {
        return;
    };
    let mut head = r.take_top(28.0);
    head.w -= 30.0;
    let company = atlas()
        .lines
        .get(usize::from(i))
        .map_or("our own cable", |l| l.company);
    ui.heading(
        head,
        &format!("{} to {}: {company}", words::port(w.a), words::port(w.b)),
    );
    r.take_top(5.0);
    let who = w
        .owner
        .map_or("Neutral".into(), |o| format!("A {} wire", o.adjective()));
    let state = if w.up { "It works." } else { "It is dead." };
    prose(
        ui,
        r,
        &format!(
            "{who}, {} miles. {state} Orders and letters of any power may cross it.",
            w.nm
        ),
        15.5,
        t.text,
    );
    let mut row = r.take_top(30.0);
    let heard = d.listening.contains(&i);
    chip(
        ui,
        &mut row,
        &if heard {
            "We listen here".to_string()
        } else {
            format!("Listen here, £{}", price::LISTEN)
        },
        if heard {
            State::On
        } else {
            can(d.money >= price::LISTEN)
        },
        Act::Give(Order::BuyListening { wire: i }),
        "A clerk copies rivals' orders as they pass. Two in three can be read. For good.",
    );
    if is_cable(w.medium) {
        chip(
            ui,
            &mut row,
            &format!("Have it cut, £{}", price::CUT),
            can(w.up && d.money >= price::CUT),
            Act::Give(Order::Cut { wire: i }),
            "A grapnel on a dark night, three days from now. Dead for about a month. One time in three we are caught.",
        );
    }
}

// --------------------------------------------------------------------- sheets

fn notices(app: &App, ui: &mut Ui<Act>) {
    let Some(n) = app.notices.front() else { return };
    let w = 460.0;
    let text = ui.paint.wrap(&n.text, 16.5, Face::Serif, w - 36.0).len() as f32;
    let h = 104.0 + text * 21.5;
    let x = LEFT + (ui.width() - LEFT - RIGHT - w) * 0.5;
    let area = Rect::new(x, TOP + 26.0, w, h);
    ui.block(area);
    ui.paint.shape(
        area,
        2.0,
        [rgba(0x000000, 0.5), rgba(0x000000, 0.5)],
        18.0,
        0.0,
    );
    ui.paint.rect(area, 2.0, rgb(0xf6e9c8));
    ui.paint.frame(area, 2.0, 1.0, INK);
    let mut r = area.shrink(16.0);
    ui.write(
        r.take_top(30.0),
        &n.head,
        23.0,
        Face::SerifBold,
        INK,
        Align::Left,
    );
    let mut b = r.take_bottom(32.0);
    ui.paint
        .paragraph(r.x, r.y + 4.0, r.w, &n.text, 16.5, Face::Serif, INK);
    let keep = ui.theme;
    ui.theme.text = INK;
    let more = app.notices.len() - 1;
    let read = b.take_right(120.0);
    let label = if more > 0 {
        format!("Next ({more})")
    } else {
        "Read".into()
    };
    ui.button(read, &label, State::On, Act::Close);
    b.take_right(8.0);
    if let Some(p) = n.pick {
        let look = b.take_right(120.0);
        ui.button(look, "Look at it", State::Plain, Act::Look(p));
    }
    b.take_right(8.0);
    let go = b.take_right(110.0);
    if app.paused {
        ui.button(go, "Go on", State::Plain, Act::Pause);
    }
    ui.theme = keep;
}

pub fn title(app: &App, ui: &mut Ui<Act>) {
    let t = ui.theme;
    let (w, h) = (ui.width(), ui.height());
    ui.paint.rect(ui.whole(), 0.0, rgba(0x0c0704, 0.28));
    let mut r = Rect::new(w * 0.5 - 470.0, h * 0.09, 940.0, h * 0.86);
    ui.write(
        r.take_top(112.0),
        "LAG",
        118.0,
        Face::SerifBold,
        rgb(0xf6e2b0),
        Align::Centre,
    );
    ui.write(
        r.take_top(34.0),
        "A war of old news",
        27.0,
        Face::Italic,
        rgb(0xf6e2b0),
        Align::Centre,
    );
    let foot = r.take_bottom(212.0);
    let mut p = ui.panel(foot);
    let words = match app.me {
        Power::Britain => {
            "Britain: the most wires and the most to lose. Your orders travel fastest and your stations lie everywhere."
        }
        Power::France => {
            "France: strong at Toulon and Saigon, and much in between hangs on British cables."
        }
        Power::Germany => {
            "Germany: one great squadron at home, a few cruisers far away, and hardly a wire of its own."
        }
        Power::Russia => {
            "Russia: a telegraph across Siberia, and two fleets with the whole world between them."
        }
    };
    let mut row = p.take_top(40.0);
    let each = row.w / 4.0;
    for q in Power::ALL {
        let b = row.take_left(each);
        ui.button(
            Rect::new(b.x + 3.0, b.y, b.w - 6.0, b.h),
            q.name(),
            on(q == app.me),
            Act::Choose(q),
        );
    }
    p.take_top(10.0);
    prose(ui, &mut p, words, 18.0, t.text);
    prose(
        ui,
        &mut p,
        "You run the cable room, 1899 to 1907. You never see the world, only reports of it, each as old as the wire or ship that brought it. Your orders leave at the same speed. The other cabinets see no more than you do, and all of you lie.",
        16.5,
        t.dim,
    );
    let mut b = p.take_bottom(40.0);
    let go = b.take_right(210.0);
    ui.button(go, "Begin", State::On, Act::Begin);
    b.take_right(10.0);
    let c = b.take_right(210.0);
    ui.button(c, "Continue", can(App::saved()), Act::Continue);
    let q = b.take_left(110.0);
    ui.button(q, "Quit", State::Plain, Act::Quit);
    b.take_left(10.0);
    let q = b.take_left(110.0);
    ui.button(q, "Help", State::Plain, Act::Help);
}

pub fn year(app: &App, ui: &mut Ui<Act>) {
    let Some(d) = app.desk() else { return };
    let t = ui.theme;
    let mut r = ui.modal(720.0, 560.0);
    let now = words::year(d.now);
    ui.heading(r.take_top(36.0), &format!("The first of April, {now}"));
    r.take_top(8.0);
    prose(
        ui,
        &mut r,
        &format!(
            "What the season of {} brought, as the papers now agree:",
            now - 1
        ),
        16.0,
        t.dim,
    );
    let foot = r.take_bottom(40.0);
    r.take_bottom(10.0);
    let mut table = r.take_bottom(120.0);
    let lines = &app.ledger.lines;
    ui.list("year", r, 42.0, lines.len(), |ui, i, mut row| {
        if let Some((head, text, gain)) = lines.get(i) {
            let g = row.take_right(54.0);
            if *gain != 0 {
                let c = if *gain > 0 {
                    rgb(0x8fd08a)
                } else {
                    rgb(0xff8a5c)
                };
                ui.write(
                    g,
                    &format!("{gain:+}"),
                    20.0,
                    Face::SerifBold,
                    c,
                    Align::Right,
                );
            }
            ui.write(
                row.take_top(20.0),
                head,
                16.5,
                Face::SerifBold,
                t.text,
                Align::Left,
            );
            ui.write(
                row.take_top(18.0),
                text,
                14.5,
                Face::Serif,
                t.dim,
                Align::Left,
            );
        }
    });
    for (p, start) in Power::ALL.iter().zip(app.ledger.start) {
        let mut row = table.take_top(27.0);
        let name = row.take_left(110.0);
        ui.write(
            name,
            p.name(),
            17.0,
            if *p == d.me {
                Face::SerifBold
            } else {
                Face::Serif
            },
            t.text,
            Align::Left,
        );
        let n = row.take_right(110.0);
        let end = d.standing[*p];
        ui.write(
            n,
            &format!("{start} to {end}"),
            17.0,
            Face::SerifBold,
            t.text,
            Align::Right,
        );
        let k = |v: i32| row.w * (v as f32 / 130.0).min(1.0);
        ui.paint
            .rect(Rect::new(row.x, row.y + 9.0, k(end), 9.0), 2.0, bright(*p));
        ui.paint.rect(
            Rect::new(row.x + k(start), row.y + 5.0, 2.0, 17.0),
            0.0,
            t.text,
        );
    }
    let mut foot = foot;
    let b = foot.take_right(230.0);
    ui.button(b, "Spend the year's vote", State::On, Act::Resume);
    small(
        ui,
        foot,
        &format!(
            "The treasury votes £{}. We have £{}.",
            price::vote(d.me),
            d.money
        ),
        t.accent,
    );
}

pub fn menu(app: &App, ui: &mut Ui<Act>) {
    let mut r = ui.modal(360.0, 392.0);
    ui.heading(r.take_top(32.0), "The cable room");
    let room = app.screen == Screen::Room;
    for (name, act, state) in [
        ("Back to work", Act::Menu, State::On),
        ("Save", Act::Save, can(room)),
        (
            if app.autopause {
                "Stops for news: yes"
            } else {
                "Stops for news: no"
            },
            Act::Autopause,
            State::Plain,
        ),
        (
            if app.muted { "Sound: off" } else { "Sound: on" },
            Act::Mute,
            State::Plain,
        ),
        ("Globe or chart", Act::Globe, State::Plain),
        ("Resign, and see the truth", Act::Concede, can(room)),
        ("Save, and to the title", Act::Title, State::Plain),
        ("Save, and quit", Act::Quit, State::Plain),
    ] {
        r.take_top(7.0);
        ui.button(r.take_top(34.0), name, state, act);
    }
}

pub fn help(ui: &mut Ui<Act>) {
    let t = ui.theme;
    let mut r = ui.modal(860.0, 700.0);
    ui.heading(r.take_top(34.0), "How to run a cable room");
    r.take_top(8.0);
    let b = r.take_bottom(38.0);
    for (head, text) in [
        (
            "What you win",
            "Quarrels over ports are settled on a named day by who stands there and how strong. Each moves your standing. First in standing after nine seasons wins; at nothing, your government falls.",
        ),
        (
            "How a quarrel is settled",
            "Ships in the harbour count, and ships within eight days of it. Each captain decides from his page to stand or give way. One stands: it is his, if he outweighs the townspeople. Several stand: guns, the strongest against the rest.",
        ),
        (
            "What you see",
            "Never the world. Marks are last reports. They fade with age and bear a question mark when the evidence is thin. Click one to see why we believe it and where it could be by now.",
        ),
        (
            "What to doubt",
            "Papers copy each other, so four telegrams may be one rumour. The same words are the sign. Ask who saw it, for money and time; or strike copies out. What you believe is what your captains are told.",
        ),
        (
            "Orders",
            "They go by wire, and by steamer where the wire ends. After the last day a letter can arrive, a captain has only his page. Unless he sees more: he trusts his eyes. Unless told of more: he also trusts your last letter.",
        ),
        (
            "Lies",
            "Hand papers a story, send a sham order down a wire someone reads, or show a squadron where it will be reported. Rivals read as you do, and can be fooled.",
        ),
        (
            "Keys",
            "Space pauses. 1, 2, 3 set the pace. Drag moves the chart, the wheel zooms, G is the globe. Tab turns the papers. Enter sends an order. M is silence, F5 saves, Escape goes back.",
        ),
        (
            "True and invented",
            "The wires, companies and quarrels are real, simplified; ship numbers, dates of settlement and outcomes are the game's. These ports were people's homes, and most of what the powers did to them was theft.",
        ),
    ] {
        ui.write(
            r.take_top(21.0),
            head,
            17.0,
            Face::SerifBold,
            t.accent,
            Align::Left,
        );
        prose(ui, &mut r, text, 15.5, t.text);
        r.take_top(3.0);
    }
    ui.button(
        Rect::new(b.right() - 160.0, b.y, 160.0, b.h),
        "Close",
        State::On,
        Act::Help,
    );
}
