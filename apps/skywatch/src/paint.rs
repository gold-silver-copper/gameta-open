//! What SKYWATCH draws over the map, in the readable font: the top bar
//! with the clocks, the plane card, the panels (overhead, layers, search,
//! airport board), labels on the map, the legend, the interesting list,
//! the emergency banner, the status bar, the key strip and the help.

use crate::app::{App, BoardKind, Cam, Found, Hit, Overlay, Painted, Panel, Things, inside};
use crate::convert;
use crate::layers;
use crate::pick::{Item, Shape};
use crate::ui::{Paint, Weight, hex};
use skyfeeds::geo::{self, LatLon};
use skyfeeds::lookup::Answer;
use skyfeeds::{Source, State};
use std::cell::RefCell;

const PANEL: u32 = 0x0b1322;
const TEXT: u32 = 0xeef3fa;
const DIM: u32 = 0x9fb0c6;
const ACCENT: u32 = 0xffc857;
const GOOD: u32 = 0x5ee08a;
const BAD: u32 = 0xff5a5a;
const WARN: u32 = 0xffb347;

fn c(rgb: u32) -> [f32; 4] {
    hex(rgb, 1.0)
}

pub use crate::units::thousands;

pub fn ago(s: f64) -> String {
    let s = s.max(0.0);
    if s < 90.0 {
        format!("{s:.0} s ago")
    } else if s < 5400.0 {
        format!("{:.0} min ago", s / 60.0)
    } else if s < 2.0 * 86_400.0 {
        format!("{:.0} h ago", s / 3600.0)
    } else {
        format!("{:.0} days ago", s / 86_400.0)
    }
}

fn state_rgb(s: State) -> u32 {
    match s {
        State::Live => GOOD,
        State::Waiting => DIM,
        State::Stale => WARN,
        State::Offline | State::RateLimited => BAD,
        State::Off => 0x5a6578,
    }
}

fn state_word(s: State) -> &'static str {
    match s {
        State::Live => "live",
        State::Waiting => "waiting",
        State::Stale => "stale",
        State::Offline => "offline",
        State::RateLimited => "rate limited",
        State::Off => "off",
    }
}

/// The layout unit: pixels per point at this window and scale; and what
/// the frame draws that the pointer can meet.
struct L {
    u: f32,
    w: f32,
    h: f32,
    vp: glam::DMat4,
    eye: glam::DVec3,
    pointer: Option<[f32; 2]>,
    painted: RefCell<Painted>,
}

impl L {
    fn px(&self, pt: f32) -> f32 {
        pt * self.u
    }

    fn screen(&self, app: &App, p: LatLon, alt: f64) -> Option<[f32; 2]> {
        app.view
            .screen_with(&self.vp, self.eye, app.scene, p.lat, p.lon, alt)
            .map(|s| to_window(app, s))
    }

    /// Something drawn over the map at `r` (clicks stop there).
    fn cover(&self, r: [f32; 4]) {
        self.painted.borrow_mut().boxes.push(r);
    }

    /// `r` acts as `h` when clicked; lit while the pointer is on it.
    fn hit(&self, p: &mut Paint, r: [f32; 4], h: Hit) {
        if self.pointer.is_some_and(|q| inside(r, q)) {
            p.rect(r[0], r[1], r[2], r[3], self.px(6.0), hex(0x5a7ab0, 0.28));
        }
        self.painted.borrow_mut().hits.push((r, h));
    }
}

/// A panel's box.
fn panel(p: &mut Paint, x: f32, y: f32, w: f32, h: f32, l: &L) {
    p.rect(x, y, w, h, l.px(10.0), hex(PANEL, 0.86));
    l.cover([x, y, w, h]);
}

/// Draws everything over the map.
pub fn paint(app: &mut App, p: &mut Paint, window: [u32; 2]) {
    app.window = window;
    let (vp, eye) = app
        .view
        .matrices(f64::from(app.scene[0]) / f64::from(app.scene[1].max(1)));
    let l = L {
        u: app.layout_unit(),
        w: window[0] as f32,
        h: window[1] as f32,
        vp,
        eye,
        pointer: app.pointer,
        painted: RefCell::default(),
    };
    // Where the panels go: no map label under them.
    let mut taken = vec![
        [0.0, 0.0, l.w, l.px(70.0)],
        [0.0, l.h - l.px(80.0), l.w, l.px(80.0)],
    ];
    if app.panel != Panel::None {
        taken.push([0.0, 0.0, l.px(680.0), l.h * 0.85]);
    } else {
        taken.push([0.0, 0.0, l.px(440.0), l.px(250.0)]);
        taken.push([0.0, l.h - l.px(340.0), l.px(170.0), l.px(340.0)]);
    }
    if (app.sel.is_some() || app.picked.is_some()) && app.settings.card {
        taken.push([l.w - l.px(470.0), 0.0, l.px(470.0), l.h * 0.7]);
    } else if app.sel.is_some() || app.picked.is_some() {
        taken.push([l.w * 0.4, l.px(70.0), l.w * 0.6, l.px(50.0)]);
    }
    if app.overlay == Overlay::None && app.tv.is_none() {
        let _s = crate::profile::scope("paint: highlight");
        highlight(app, p, &l);
    }
    {
        let _s = crate::profile::scope("paint: map labels");
        map_labels(app, p, &l, taken);
    }
    let _s = crate::profile::scope("paint: bars");
    if app.tv.is_some() {
        tv_caption(app, p, &l);
    } else {
        top_bar(app, p, &l);
        let bottom = status_bar(app, p, &l);
        let bottom = key_strip(app, p, &l, bottom);
        drop(_s);
        let _s = crate::profile::scope("paint: panels");
        let bottom = replay_bar(app, p, &l, bottom);
        if app.cam == Cam::Map && app.panel == Panel::None {
            let _s = crate::profile::scope("paint: legend");
            legend(app, p, &l, bottom);
        }
        if app.cam != Cam::Map {
            below(app, p, &l, bottom);
        }
        // The panel slides in from the left and fades in.
        let k = ease(app.t - app.panel_at, 0.22);
        let shift = [-(1.0 - k) * l.px(36.0), 0.0];
        p.with(1.0 - k, shift, |p| match app.panel {
            Panel::None => interesting(app, p, &l),
            Panel::Sky => sky_panel(app, p, &l),
            Panel::Layers => layer_panel(app, p, &l),
            Panel::Search => search(app, p, &l),
            Panel::Board => board(app, p, &l),
            Panel::Settings => settings_panel(app, p, &l),
            Panel::Things => things_panel(app, p, &l),
        });
        app.photo_at = None;
        // The card slides in from the right.
        let k = ease(app.t - app.sel_at, 0.25);
        let shift = [(1.0 - k) * l.px(48.0), 0.0];
        if app.overlay == Overlay::None && !app.settings.card {
            p.with(1.0 - k, shift, |p| slim(app, p, &l));
        } else if app.overlay == Overlay::None {
            if app.sel.is_some() {
                let _s = crate::profile::scope("paint: card");
                p.with(1.0 - k, shift, |p| card(app, p, &l));
            } else if app.picked.is_some() {
                p.with(1.0 - k, shift, |p| thing_card(app, p, &l));
            }
        }
        drop(_s);
        let _s = crate::profile::scope("paint: hover and first run");
        hover_label(app, p, &l);
        first_run(app, p, &l);
    }
    banner(app, p, &l);
    let k = ease(app.t - app.overlay_at, 0.2);
    p.with(1.0 - k, [0.0, (1.0 - k) * l.px(24.0)], |p| {
        match app.overlay {
            Overlay::None => {}
            Overlay::Help => help(app, p, &l),
            Overlay::Credits => credits(app, p, &l),
            Overlay::Welcome => welcome(app, p, &l),
        }
    });
    if let Some((s, _)) = app.hint.clone() {
        let s = app.settings.units.in_dist(&s);
        let px = l.px(22.0);
        let w = p.fonts.width(&s, px, Weight::Bold) + l.px(36.0);
        let y = l.h * 0.5 + l.px(140.0);
        p.rect(
            (l.w - w) * 0.5,
            y,
            w,
            px * 1.9,
            px * 0.95,
            hex(0x101a2c, 0.9),
        );
        p.text_centred(&s, l.w * 0.5, y + px * 0.42, px, Weight::Bold, c(TEXT));
    }
    app.painted = l.painted.take();
}

/// 0 to 1 over `dur` seconds after `t` seconds, eased out.
fn ease(t: f64, dur: f64) -> f32 {
    let k = (t / dur).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - k).powi(3)
}

fn to_window(app: &App, s: [f32; 2]) -> [f32; 2] {
    let k = app.window[0] as f32 / app.scene[0].max(1) as f32;
    [s[0] * k, s[1] * k]
}

/// Labels on the map: home, airports near the view, the planes near the
/// middle when close, the selected one always.
fn map_labels(app: &mut App, p: &mut Paint, l: &L, mut taken: Vec<[f32; 4]>) {
    let place = |p: &mut Paint,
                 at: [f32; 2],
                 s: &str,
                 px: f32,
                 w: Weight,
                 colour: [f32; 4],
                 taken: &mut Vec<[f32; 4]>| {
        let width = p.fonts.width(s, px, w);
        for (dx, dy) in [
            (px * 0.6, -px * 0.6),
            (-width - px * 0.6, -px * 0.6),
            (-width * 0.5, px * 0.5),
            (-width * 0.5, -px * 1.8),
        ] {
            let r = [
                at[0] + dx - px * 0.3,
                at[1] + dy - px * 0.1,
                width + px * 0.6,
                px * 1.35,
            ];
            let clear = taken.iter().all(|t| {
                r[0] > t[0] + t[2] || t[0] > r[0] + r[2] || r[1] > t[1] + t[3] || t[1] > r[1] + r[3]
            });
            if clear && r[0] > 0.0 && r[1] > 0.0 && r[0] + r[2] < l.w && r[1] + r[3] < l.h {
                p.label(s, at[0] + dx, at[1] + dy, px, w, colour);
                taken.push(r);
                return true;
            }
        }
        false
    };
    let fade_of = |app: &App, id: &str| {
        app.layers
            .list()
            .find(|e| e.0.id == id)
            .map_or(0.0, |e| e.2)
    };
    // The selected plane first.
    if let Some(tr) = app.sel.and_then(|h| app.track(h).cloned())
        && let Some((pos, alt, _)) = app.fix_of(&tr)
        && let Some(s) = l.screen(app, pos, alt)
    {
        let pulse = 0.5 + 0.5 * (app.t * 4.0).sin() as f32;
        p.ring(s, l.px(16.0 + 3.0 * pulse), l.px(2.0), hex(ACCENT, 0.9));
        place(
            p,
            s,
            &tr.now.label(),
            l.px(21.0),
            Weight::Bold,
            c(ACCENT),
            &mut taken,
        );
    }
    // Home.
    let home = app.settings.home;
    if let Some(s) = l.screen(app, home, 0.0) {
        p.ring(s, l.px(7.0), l.px(2.5), c(0x7cf0ff));
        p.rect(
            s[0] - l.px(2.0),
            s[1] - l.px(2.0),
            l.px(4.0),
            l.px(4.0),
            l.px(2.0),
            c(0x7cf0ff),
        );
        place(
            p,
            s,
            &format!("Home: {}", app.settings.home_name),
            l.px(18.0),
            Weight::Bold,
            c(0x7cf0ff),
            &mut taken,
        );
    }
    let reach = app.reach_km();
    // Airports.
    let af = fade_of(app, "airports");
    if af > 0.0
        && reach < 2500.0
        && let Some(ap) = app.feeds.airports()
    {
        let centre = app.centre();
        let large_only = reach > 400.0;
        let list = ap.nearest(centre, 40, |a| {
            a.scheduled
                && match a.kind {
                    skyfeeds::reference::AirportKind::Large => true,
                    skyfeeds::reference::AirportKind::Medium => !large_only,
                    _ => false,
                }
        });
        for (a, _) in list {
            if let Some(s) = l.screen(app, a.pos, 0.0) {
                let code = a.iata.as_deref().or(a.icao.as_deref()).unwrap_or(&a.ident);
                let owned;
                let text = match a.city.as_deref().filter(|c| reach < 250.0 && !c.is_empty()) {
                    Some(city) => {
                        owned = format!("{code}  {city}");
                        owned.as_str()
                    }
                    None => code,
                };
                place(
                    p,
                    s,
                    text,
                    l.px(16.0),
                    Weight::Regular,
                    hex(0xe0e6f2, af),
                    &mut taken,
                );
            }
        }
    }
    // Planes near the middle, when close.
    let pf = fade_of(app, "aircraft");
    if pf > 0.0 && reach < 400.0 && app.cam == Cam::Map {
        let mid = [l.w * 0.5, l.h * 0.5];
        // Only the planes within the screen's reach are placed, and only
        // the nearest 45 to the middle are worded.
        let within = reach * 1500.0 + 50_000.0;
        let mut near: Vec<(
            f32,
            &std::sync::Arc<skyfeeds::traffic::Track>,
            [f32; 2],
            f64,
        )> = app
            .traffic
            .near(app.centre(), within, app.now)
            .filter(|t| Some(t.now.hex) != app.sel)
            .filter_map(|t| {
                let (pos, alt, _) = app.fix_of(t)?;
                let s = l.screen(app, pos, alt)?;
                let d2 = (s[0] - mid[0]).powi(2) + (s[1] - mid[1]).powi(2);
                Some((d2, t, s, alt))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(45);
        for (_, t, at, alt) in near {
            let fl = if t.now.on_ground {
                String::from("ground")
            } else {
                app.settings.units.alt_short(app.reported_alt(t))
            };
            place(
                p,
                at,
                &format!("{} {fl}", t.now.label()),
                l.px(15.0),
                Weight::Regular,
                if t.stale(app.now) && app.replay.is_none() {
                    hex(DIM, pf * 0.7)
                } else {
                    hex(convert::alt_rgb(alt, t.now.on_ground), pf)
                },
                &mut taken,
            );
        }
    }
}

fn top_bar(app: &App, p: &mut Paint, l: &L) {
    let pad = l.px(16.0);
    let px = l.px(24.0);
    let stale_sel = app
        .sel
        .and_then(|h| app.track(h))
        .filter(|tr| tr.stale(app.now));
    let mode = match (app.replay, app.cam) {
        (Some(r), _) => format!(
            "REPLAY  {}  ({:.0}x{})",
            clock_local(app, r.t),
            r.rate,
            if r.playing { "" } else { ", paused" }
        ),
        // The selected plane unheard for a while: not called live.
        (None, _) if let Some(tr) = stale_sel => format!(
            "{} LAST HEARD {}",
            tr.now.label(),
            ago(tr.age(app.now)).to_uppercase()
        ),
        (None, Cam::Chase) => "LIVE  chase view".into(),
        (None, Cam::Cockpit) => "LIVE  cockpit view".into(),
        (None, Cam::Map) => format!("LIVE  {}", app.view.target().proj.name()),
    };
    let w1 = p.fonts.width("SKYWATCH", px, Weight::Bold);
    let w2 = p.fonts.width(&mode, l.px(19.0), Weight::Regular);
    panel(p, pad, pad, w1 + w2 + l.px(56.0), px * 1.7, l);
    p.text(
        "SKYWATCH",
        pad + l.px(16.0),
        pad + px * 0.32,
        px,
        Weight::Bold,
        c(ACCENT),
    );
    let mode_rgb = if app.replay.is_some() || stale_sel.is_some() {
        WARN
    } else {
        GOOD
    };
    p.text(
        &mode,
        pad + l.px(36.0) + w1,
        pad + px * 0.42,
        l.px(19.0),
        Weight::Regular,
        c(mode_rgb),
    );
    // No aircraft feed answering: say so, calmly, and how old the data is.
    let st = app.feeds.status();
    let air: Vec<&skyfeeds::Status> = st
        .iter()
        .filter(|s| {
            matches!(
                s.source,
                Source::AdsbFi | Source::AdsbLol | Source::OpenSkyGlobal
            )
        })
        .collect();
    let down = !air.is_empty()
        && air
            .iter()
            .all(|s| matches!(s.state, State::Offline | State::RateLimited | State::Stale));
    if down {
        let last = air
            .iter()
            .filter_map(|s| s.updated)
            .fold(f64::MIN, f64::max);
        let age = if last > 0.0 {
            format!(", last news {}", ago(app.now - last))
        } else {
            String::new()
        };
        let msg = format!("No network: showing the last aircraft{age}; SKYWATCH keeps trying");
        let w = p.fonts.width(&msg, l.px(18.0), Weight::Bold) + l.px(32.0);
        p.rect(
            (l.w - w) * 0.5,
            pad,
            w,
            px * 1.7,
            l.px(10.0),
            hex(0x5a3a10, 0.92),
        );
        p.text_centred(
            &msg,
            l.w * 0.5,
            pad + px * 0.45,
            l.px(18.0),
            Weight::Bold,
            c(TEXT),
        );
    }
    // What the map still lacks (a first start without the network).
    if !app.missing.is_empty() {
        let msg = format!(
            "Still downloading {}: it appears when it arrives",
            app.missing
        );
        let fs = l.px(16.0);
        let w = p.fonts.width(&msg, fs, Weight::Regular) + l.px(28.0);
        // Under the top bar.
        let y = pad + px * 1.7 + l.px(8.0);
        p.rect(
            (l.w - w) * 0.5,
            y,
            w,
            fs * 1.8,
            l.px(8.0),
            hex(0x14233c, 0.92),
        );
        p.text_centred(&msg, l.w * 0.5, y + fs * 0.4, fs, Weight::Regular, c(TEXT));
    }
    // The clocks.
    let (off, zone) = app.settings.offset(app.now);
    let u = &app.settings.units;
    let s = format!(
        "{} {zone}    {} UTC",
        u.clock(app.now, off, true),
        u.clock(app.now, 0.0, false)
    );
    let w = p.fonts.width(&s, l.px(22.0), Weight::Bold) + l.px(32.0);
    panel(p, l.w - pad - w, pad, w, px * 1.7, l);
    p.text_right(
        &s,
        l.w - pad - l.px(16.0),
        pad + px * 0.38,
        l.px(22.0),
        Weight::Bold,
        c(TEXT),
    );
}

fn clock_local(app: &App, t: f64) -> String {
    let (off, zone) = app.settings.offset(t);
    format!("{} {zone}", app.settings.units.clock(t, off, false))
}

/// The feeds' state, one line: returns the y above it.
fn status_bar(app: &App, p: &mut Paint, l: &L) -> f32 {
    let px = l.px(16.0);
    let h = px * 1.8;
    let y = l.h - h;
    p.rect(0.0, y, l.w, h, 0.0, hex(0x060b14, 0.9));
    l.cover([0.0, y, l.w, h]);
    let st = app.feeds.status();
    let mut x = l.px(14.0);
    let n = app.traffic.tracks.len();
    x += p.text(
        &format!("{} aircraft", thousands(n as f64)),
        x,
        y + px * 0.38,
        px,
        Weight::Bold,
        c(TEXT),
    ) + l.px(18.0);
    for s in st.iter().filter(|s| {
        matches!(
            s.source,
            Source::AdsbFi | Source::AdsbLol | Source::OpenSkyGlobal
        )
    }) {
        p.rect(
            x,
            y + h * 0.5 - px * 0.25,
            px * 0.5,
            px * 0.5,
            px * 0.25,
            c(state_rgb(s.state)),
        );
        x += px * 0.8;
        let when = s
            .updated
            .map_or_else(|| state_word(s.state).to_string(), |u| ago(app.now - u));
        x += p.text(
            &format!("{} {when}", s.source.name()),
            x,
            y + px * 0.38,
            px,
            Weight::Regular,
            c(DIM),
        ) + l.px(16.0);
    }
    let others = st.iter().filter(|s| {
        !matches!(
            s.source,
            Source::AdsbFi
                | Source::AdsbLol
                | Source::OpenSkyLocal
                | Source::OpenSkyGlobal
                | Source::OpenSkyTracks
                | Source::Lookups
        )
    });
    let (mut live, mut wait, mut bad) = (0, 0, 0);
    for s in others {
        match s.state {
            State::Live | State::Off => live += 1,
            State::Waiting => wait += 1,
            _ => bad += 1,
        }
    }
    let rest =
        format!("other feeds: {live} live, {wait} waiting, {bad} stale or offline (L for each)");
    p.text(
        &rest,
        x,
        y + px * 0.38,
        px,
        Weight::Regular,
        c(if bad > 0 { WARN } else { DIM }),
    );
    let q = format!("{:.0} fps, quality {}", app.fps, app.quality_name());
    p.text_right(
        &q,
        l.w - l.px(14.0),
        y + px * 0.38,
        px,
        Weight::Regular,
        c(0x6d7b90),
    );
    y
}

/// The keys for what is on screen, about six (the rest are in help), each
/// a chip that does what its key does when clicked: returns the y above it.
fn key_strip(app: &App, p: &mut Paint, l: &L, bottom: f32) -> f32 {
    use crate::app::Act;
    let none = |k: &'static str, d: &'static str| (k, d, None);
    let key = |k: &'static str, d: &'static str, a: Act| (k, d, Some(a));
    let keys: Vec<(&str, &str, Option<Act>)> = match app.panel {
        Panel::Search => vec![
            none("type", "callsign, flight, reg, type or airport"),
            none("Up/Down", "choose"),
            key("Enter", "go", Act::Enter),
            key("Esc", "close", Act::Back),
        ],
        Panel::Layers => vec![
            none("Click or Space", "on or off"),
            key("Enter", "its list", Act::Enter),
            none("Left/Right", "group"),
            key("Esc", "close", Act::Back),
        ],
        Panel::Things => vec![
            none("Click", "a row"),
            key("Enter", "open", Act::Enter),
            key("Esc", "back", Act::Back),
        ],
        Panel::Board => vec![
            none("Click", "a plane"),
            key("Enter", "select", Act::Enter),
            key("Esc", "close", Act::Back),
        ],
        Panel::Sky => vec![
            none("Click", "a plane"),
            none("Left/Right", "tab"),
            key("Enter", "select", Act::Enter),
            key("Esc", "close", Act::Back),
        ],
        Panel::Settings if app.editing.is_some() => vec![
            none("type", "the new value"),
            key("Enter", "save", Act::Enter),
            key("Esc", "cancel", Act::Back),
        ],
        Panel::Settings => vec![
            none("Click or Left/Right", "change"),
            key("Enter", "change or type", Act::Enter),
            key("Esc", "close", Act::Back),
        ],
        Panel::None if app.placing_home => vec![
            none("Click", "the map where home is"),
            key("Esc", "keep it where it is", Act::Back),
        ],
        Panel::None if app.replay.is_some() => vec![
            key("Space", "pause", Act::Space),
            none("Left/Right", "5 min"),
            none("Up/Down", "speed"),
            key("R", "back to live", Act::Replay),
            key("Tab", "next plane", Act::NextPlane),
        ],
        Panel::None if app.picked.is_some() => vec![
            key("Enter", "fly there / its page", Act::Enter),
            key("V", "card", Act::Card),
            key("N", "next thing", Act::NextThing),
            key("Esc", "close", Act::Back),
            key("?", "all keys", Act::Help),
        ],
        Panel::None if app.sel.is_some() => vec![
            key("Tab", "next", Act::NextPlane),
            key(
                "Enter",
                if app.follow {
                    "stop following"
                } else {
                    "follow"
                },
                Act::Enter,
            ),
            key("C", "chase", Act::Chase),
            key("V", "card", Act::Card),
            key("Esc", "back", Act::Back),
            key("?", "all keys", Act::Help),
        ],
        Panel::None => vec![
            key("Space", "what's over me", Act::OverMe),
            key("Tab", "next plane", Act::NextPlane),
            key("/", "search", Act::Toggle(Panel::Search)),
            key("L", "layers", Act::Toggle(Panel::Layers)),
            key("S", "settings", Act::Toggle(Panel::Settings)),
            key("?", "all keys", Act::Help),
        ],
    };
    let px = l.px(17.0);
    let h = px * 2.0;
    let y = bottom - h;
    let total: f32 = keys
        .iter()
        .map(|(k, d, _)| {
            p.fonts.width(k, px, Weight::Bold) + p.fonts.width(d, px, Weight::Regular) + px * 2.2
        })
        .sum();
    let mut x = ((l.w - total) * 0.5).max(l.px(10.0));
    p.rect(
        x - px * 0.6,
        y,
        total + px * 1.2,
        h,
        px * 0.6,
        hex(0x060b14, 0.75),
    );
    l.cover([x - px * 0.6, y, total + px * 1.2, h]);
    for (k, d, act) in keys {
        let kw = p.fonts.width(k, px, Weight::Bold);
        if let Some(a) = act {
            let cw = kw + p.fonts.width(d, px, Weight::Regular) + px * 1.9;
            l.hit(p, [x - px * 0.3, y + px * 0.15, cw, px * 1.7], Hit::Key(a));
        }
        p.rect(
            x,
            y + px * 0.3,
            kw + px * 0.6,
            px * 1.4,
            px * 0.3,
            hex(0x2a3a55, 1.0),
        );
        p.text(k, x + px * 0.3, y + px * 0.45, px, Weight::Bold, c(TEXT));
        x += kw + px * 0.9;
        x += p.text(d, x, y + px * 0.45, px, Weight::Regular, c(DIM)) + px * 1.3;
    }
    y
}

fn replay_bar(app: &App, p: &mut Paint, l: &L, bottom: f32) -> f32 {
    let Some(r) = app.replay else { return bottom };
    let h = l.px(34.0);
    let y = bottom - h - l.px(8.0);
    let (x0, x1) = (l.w * 0.2, l.w * 0.8);
    p.rect(
        x0 - l.px(12.0),
        y,
        x1 - x0 + l.px(24.0),
        h,
        l.px(8.0),
        hex(PANEL, 0.86),
    );
    let from = app.replay_from().min(r.t);
    let k = ((r.t - from) / (app.now - from)).clamp(0.0, 1.0) as f32;
    let my = y + h * 0.5;
    p.rect(
        x0,
        my - l.px(2.0),
        x1 - x0,
        l.px(4.0),
        l.px(2.0),
        hex(0x3a4a66, 1.0),
    );
    p.rect(
        x0,
        my - l.px(2.0),
        (x1 - x0) * k,
        l.px(4.0),
        l.px(2.0),
        c(WARN),
    );
    let kx = x0 + (x1 - x0) * k;
    p.rect(
        kx - l.px(7.0),
        my - l.px(7.0),
        l.px(14.0),
        l.px(14.0),
        l.px(7.0),
        c(TEXT),
    );
    let px = l.px(15.0);
    let first = format!("trails from {}", clock_local(app, from));
    p.text(&first, x0, y - px * 1.4, px, Weight::Regular, c(DIM));
    p.text_right("now", x1, y - px * 1.4, px, Weight::Regular, c(DIM));
    p.text_centred(
        &format!(
            "{}  ({} before now)",
            clock_local(app, r.t),
            ago(app.now - r.t).trim_end_matches(" ago")
        ),
        kx,
        y - px * 1.4,
        px,
        Weight::Bold,
        c(WARN),
    );
    y - px * 1.6
}

/// What the colours of the layers that are on mean, bottom left (M).
fn legend(app: &App, p: &mut Paint, l: &L, bottom: f32) {
    let on = |id: &str| app.layers.is_on(id);
    let mut parts: Vec<(&str, Vec<(String, u32)>)> = Vec::new();
    if on("aircraft") {
        let mut v: Vec<(String, u32)> = convert::ALT_STOPS
            .iter()
            .rev()
            .map(|(m, rgb)| {
                let label = if *m == 0.0 {
                    "near the ground".to_string()
                } else {
                    app.settings.units.alt(*m)
                };
                (label, *rgb)
            })
            .collect();
        v.push(("on the ground".into(), convert::GROUND));
        v.push(("not heard for a minute".into(), 0x5a6068));
        parts.push(("Planes by altitude", v));
    }
    let named = |v: &[(&str, u32)]| {
        v.iter()
            .map(|(s, c)| (s.to_string(), *c))
            .collect::<Vec<_>>()
    };
    if on("nws_alerts") {
        parts.push((
            "Weather warnings",
            named(&[
                ("warning", 0xff3a3a),
                ("watch", 0xff9a30),
                ("advisory", 0xffe050),
            ]),
        ));
    }
    if on("airspace") {
        parts.push((
            "Airspace",
            named(&[
                ("Class B", 0x3c78ff),
                ("Class C", 0xd040d0),
                ("Class D", 0x60a8ff),
                ("restricted", 0xff4040),
                ("military", 0xffa040),
            ]),
        ));
    }
    if on("tfrs") {
        parts.push(("Flight restrictions", named(&[("TFR", 0xff3060)])));
    }
    if on("hazards") {
        parts.push((
            "SIGMET / AIRMET",
            named(&[
                ("turbulence", 0xffb040),
                ("icing", 0x60c0ff),
                ("storms", 0xff4060),
                ("low cloud, mountains", 0xc080ff),
                ("ash", 0xc0a080),
            ]),
        ));
    }
    if on("pireps") {
        parts.push((
            "Pilot reports (square turbulence, diamond ice)",
            named(&[
                ("light", 0xffe060),
                ("moderate", 0xffa030),
                ("severe", 0xff3030),
            ]),
        ));
    }
    if on("metars") {
        parts.push((
            "Airport weather",
            named(&[
                ("VFR good", 0x3cd070),
                ("MVFR marginal", 0x3c8cff),
                ("IFR poor", 0xff4040),
                ("LIFR very poor", 0xe040e0),
            ]),
        ));
    }
    if on("quakes") {
        parts.push((
            "Earthquakes",
            named(&[("a ring: bigger is stronger", 0xff7040)]),
        ));
    }
    if on("smoke") {
        parts.push((
            "Smoke",
            named(&[("light to thick: fainter to darker", 0x9a8a78)]),
        ));
    }
    if on("fires") || on("wildfires") {
        parts.push(("Fires", named(&[("hot spot, perimeter", 0xff6a1a)])));
    }
    if parts.is_empty() {
        return;
    }
    // One panel: a title that folds or opens it (M), then each layer's
    // colours, in columns when they do not fit one.
    let px = l.px(15.0);
    let row = px * 1.45;
    let gap = px * 0.8;
    let x = l.px(16.0);
    let title = if app.legend {
        "Legend  (M or click: fold)"
    } else {
        "Legend  (M or click: open)"
    };
    let title_w = p.fonts.width(title, px, Weight::Bold) + px * 1.6;
    if !app.legend {
        let h = px * 2.0;
        let y = bottom - l.px(12.0) - h;
        panel(p, x, y, title_w, h, l);
        l.hit(p, [x, y, title_w, h], Hit::Legend);
        p.text(title, x + px * 0.8, y + px * 0.5, px, Weight::Bold, c(TEXT));
        return;
    }
    let col_w = l.px(230.0);
    let room = (bottom - l.px(12.0) - l.px(260.0) - px * 2.2).max(row * 6.0);
    type Part<'a> = (&'a str, Vec<(String, u32)>);
    let mut cols: Vec<Vec<Part>> = vec![Vec::new()];
    let mut used = 0.0;
    for part in parts {
        let h = px * 1.6 + row * part.1.len() as f32 + gap;
        if used + h > room && cols.last().is_some_and(|c| !c.is_empty()) {
            cols.push(Vec::new());
            used = 0.0;
        }
        used += h;
        if let Some(c) = cols.last_mut() {
            c.push(part);
        }
    }
    let col_h = |c: &[Part]| {
        c.iter()
            .map(|p| px * 1.6 + row * p.1.len() as f32 + gap)
            .sum::<f32>()
    };
    let body = cols.iter().map(|c| col_h(c)).fold(0.0, f32::max);
    let w = (col_w * cols.len() as f32).max(title_w);
    let h = px * 2.2 + body;
    let y = bottom - l.px(12.0) - h;
    panel(p, x, y, w, h, l);
    l.hit(p, [x, y, w, px * 2.0], Hit::Legend);
    p.text(title, x + px * 0.8, y + px * 0.5, px, Weight::Bold, c(TEXT));
    for (ci, col) in cols.iter().enumerate() {
        let cx = x + col_w * ci as f32;
        let mut yy = y + px * 2.2;
        for (name, rows) in col {
            let t = p.fonts.fit(name, px, Weight::Bold, col_w - px * 1.6);
            p.text(&t, cx + px * 0.8, yy, px, Weight::Bold, c(ACCENT));
            yy += px * 1.6;
            for (label, rgb) in rows {
                p.rect(
                    cx + px * 0.8,
                    yy + px * 0.2,
                    px * 1.6,
                    px * 0.9,
                    px * 0.3,
                    c(*rgb),
                );
                let s = p.fonts.fit(label, px, Weight::Regular, col_w - px * 4.0);
                p.text(&s, cx + px * 3.0, yy, px, Weight::Regular, c(TEXT));
                yy += row;
            }
            yy += gap;
        }
    }
}

/// The interesting aircraft near the middle of the view, top left under
/// the title; a click on one selects it.
fn interesting(app: &mut App, p: &mut Paint, l: &L) {
    let list = app.interesting();
    let px = l.px(17.0);
    let x = l.px(16.0);
    let mut y = l.px(80.0);
    let rows: Vec<(String, u32)> = list
        .iter()
        .take(5)
        .map(|i| {
            (
                format!(
                    "{}: {} ({} away)",
                    i.label,
                    i.reasons.join(", "),
                    app.settings.units.dist(i.distance_m)
                ),
                i.hex,
            )
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    let w = l.px(420.0);
    let h = px * 1.55 * rows.len() as f32 + px * 2.4;
    panel(p, x, y, w, h, l);
    p.text(
        &format!(
            "Worth a look within {}",
            app.settings.units.dist(crate::app::WORTH_A_LOOK_M)
        ),
        x + px,
        y + px * 0.5,
        px,
        Weight::Bold,
        c(ACCENT),
    );
    y += px * 2.0;
    for (r, hex) in rows {
        l.hit(
            p,
            [x + px * 0.4, y - px * 0.2, w - px * 0.8, px * 1.55],
            Hit::Plane(hex),
        );
        let s = p.fonts.fit(&r, px, Weight::Regular, w - px * 2.0);
        p.text(&s, x + px, y, px, Weight::Regular, c(TEXT));
        y += px * 1.55;
    }
}

/// A list panel on the left: title, rows (text, colour), the cursor.
fn list_panel(
    app: &App,
    p: &mut Paint,
    l: &L,
    title: &str,
    sub: &str,
    rows: &[(String, u32)],
    pt: f32,
) {
    list_panel_tabs(app, p, l, title, sub, None, rows, &[], pt);
}

/// A list panel with tabs (names, the one open) under its title; returns
/// its bottom.
#[allow(clippy::too_many_arguments)]
fn list_panel_tabs(
    app: &App,
    p: &mut Paint,
    l: &L,
    title: &str,
    sub: &str,
    tab: Option<(&[&str], usize)>,
    rows: &[(String, u32)],
    planes: &[Option<u32>],
    pt: f32,
) -> f32 {
    let px = l.px(pt);
    let x = l.px(16.0);
    let y = l.px(80.0);
    let w = l.px(680.0).min(l.w * 0.5);
    let row = px * 1.55;
    let subs = p.fonts.wrap(sub, l.px(15.0), Weight::Regular, w - px * 2.0);
    // The tabs' height, measured by drawing them off screen first.
    let tabs_h = tab.map_or(0.0, |(names, _)| {
        let mut probe = Paint::with_fonts(p.fonts.clone());
        let probe_l = L {
            u: l.u,
            w: l.w,
            h: l.h,
            vp: l.vp,
            eye: l.eye,
            pointer: None,
            painted: RefCell::default(),
        };
        tabs(&mut probe, &probe_l, x + px, 0.0, w - px * 2.0, names, 0)
    });
    let head = l.px(46.0) + tabs_h + l.px(20.0) * subs.len() as f32 + px * 0.5;
    let shown = ((l.h * 0.78 - head) / row).max(3.0) as usize;
    let start = app.list_at.saturating_sub(shown.saturating_sub(1));
    let n = rows.len().min(shown).max(1);
    let h = head + row * n as f32 + px * 0.6;
    panel(p, x, y, w, h, l);
    p.text(
        title,
        x + px,
        y + px * 0.5,
        l.px(23.0),
        Weight::Bold,
        c(ACCENT),
    );
    if let Some((names, open)) = tab {
        tabs(p, l, x + px, y + l.px(44.0), w - px * 2.0, names, open);
    }
    for (i, s) in subs.iter().enumerate() {
        p.text(
            s,
            x + px,
            y + l.px(44.0) + tabs_h + l.px(20.0) * i as f32,
            l.px(15.0),
            Weight::Regular,
            c(DIM),
        );
    }
    let mut yy = y + head;
    if rows.is_empty() {
        p.text("Nothing yet", x + px, yy, px, Weight::Regular, c(DIM));
    }
    for (i, (s, rgb)) in rows.iter().enumerate().skip(start).take(shown) {
        if i == app.list_at {
            p.rect(
                x + px * 0.4,
                yy - px * 0.2,
                w - px * 0.8,
                row,
                px * 0.3,
                hex(0x2a3a55, 1.0),
            );
        }
        l.hit(
            p,
            [x + px * 0.4, yy - px * 0.2, w - px * 0.8, row],
            Hit::Row(i, planes.get(i).copied().flatten()),
        );
        let s = p.fonts.fit(s, px, Weight::Regular, w - px * 2.0);
        p.text(&s, x + px, yy, px, Weight::Regular, c(*rgb));
        yy += row;
    }
    l.painted.borrow_mut().list = Some([x, y, w, h]);
    y + h
}

/// Tabs over a panel: the names, the one open lit; returns the height.
fn tabs(p: &mut Paint, l: &L, x: f32, y: f32, w: f32, names: &[&str], open: usize) -> f32 {
    let px = l.px(15.0);
    let mut xx = x;
    let mut yy = y;
    let h = px * 1.8;
    for (i, n) in names.iter().enumerate() {
        let tw = p.fonts.width(n, px, Weight::Bold) + px * 1.4;
        if xx + tw > x + w {
            xx = x;
            yy += h + l.px(4.0);
        }
        let lit = i == open;
        p.rect(
            xx,
            yy,
            tw,
            h,
            px * 0.5,
            hex(if lit { 0x3a5078 } else { 0x141f33 }, 0.95),
        );
        l.hit(p, [xx, yy, tw, h], Hit::Tab(i));
        p.text(
            n,
            xx + px * 0.7,
            yy + px * 0.38,
            px,
            Weight::Bold,
            c(if lit { ACCENT } else { DIM }),
        );
        xx += tw + l.px(6.0);
    }
    yy + h - y + l.px(8.0)
}

fn layer_panel(app: &App, p: &mut Paint, l: &L) {
    let st = app.feeds.status();
    let g = app.group();
    let defs = layers::in_group(g);
    let rows: Vec<(String, u32)> = defs
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let on = app.layers.is_on(d.id);
            let src = d
                .sources
                .first()
                .and_then(|s| st.iter().find(|x| x.source == *s))
                .map(|s| {
                    let when = s
                        .updated
                        .map_or(String::new(), |u| format!(", {}", ago(app.now - u)));
                    format!("{}{when}", state_word(s.state))
                })
                .unwrap_or_else(|| "built in".to_string());
            let mark = if on { "ON " } else { "off" };
            let key = layers::KEYS
                .chars()
                .nth(i)
                .unwrap_or(' ')
                .to_ascii_uppercase();
            (
                format!("[{key}]  {mark}  {}   ({src})", d.name),
                if on { TEXT } else { DIM },
            )
        })
        .collect();
    let names: Vec<&str> = layers::Group::ALL.iter().map(|g| g.name()).collect();
    let bottom = list_panel_tabs(
        app,
        p,
        l,
        "Layers",
        "Left/Right: group. A row's key or Space turns it on or off; Enter lists what it shows, nearest first",
        Some((&names, app.layer_tab)),
        &rows,
        &[],
        16.0,
    );
    // What the chosen one shows, and whose data it is, under the panel.
    if let Some(d) = defs.get(app.list_at) {
        let px = l.px(16.0);
        let credit = d
            .sources
            .iter()
            .map(|s| s.credit().to_string())
            .collect::<Vec<_>>()
            .join("; ");
        let credit = if credit.is_empty() {
            d.credit.to_string()
        } else {
            credit
        };
        let s = format!("{}: {}. Source: {credit}", d.name, d.what);
        let w = l.px(640.0).min(l.w * 0.48);
        let lines = p.fonts.wrap(&s, px, Weight::Regular, w - px * 2.0);
        let x = l.px(16.0);
        let y = bottom + l.px(8.0);
        panel(p, x, y, w, px * 1.4 * lines.len() as f32 + px, l);
        for (i, line) in lines.iter().enumerate() {
            p.text(
                line,
                x + px,
                y + px * 0.5 + px * 1.4 * i as f32,
                px,
                Weight::Regular,
                c(TEXT),
            );
        }
    }
}

fn sky_panel(app: &App, p: &mut Paint, l: &L) {
    let sky = app.sky_rows();
    let planes: Vec<Option<u32>> = sky.iter().map(|r| r.hex).collect();
    let rows: Vec<(String, u32)> = sky.into_iter().map(|r| (r.text, r.rgb)).collect();
    let sub = match app.sky_tab {
        0 => format!(
            "within {}, nearest first, live: where to look and how high",
            app.settings.units.dist(40_000.0)
        ),
        1..=4 => format!(
            "the house log: every aircraft that came within {} of home",
            app.settings.units.dist(crate::sky::LOG_RADIUS_M)
        ),
        _ => "what you can see from home, with the times".to_string(),
    };
    list_panel_tabs(
        app,
        p,
        l,
        &format!("{}'s sky", app.settings.home_name),
        &sub,
        Some((&crate::sky::TABS, app.sky_tab)),
        &rows,
        &planes,
        18.0,
    );
}

fn settings_panel(app: &App, p: &mut Paint, l: &L) {
    let px = l.px(18.0);
    let x = l.px(16.0);
    let y = l.px(80.0);
    let w = l.px(760.0).min(l.w * 0.6);
    let row = px * 1.6;
    let rows = crate::setup::ROWS;
    let sections = rows
        .iter()
        .filter(|r| crate::setup::section(**r).is_some())
        .count();
    let h = l.px(70.0) + row * rows.len() as f32 + sections as f32 * px * 1.9 + px;
    let h = h.min(l.h - y - l.px(90.0));
    panel(p, x, y, w, h, l);
    l.painted.borrow_mut().list = Some([x, y, w, h]);
    p.text(
        "Settings",
        x + px,
        y + px * 0.5,
        l.px(23.0),
        Weight::Bold,
        c(ACCENT),
    );
    p.text(
        &format!(
            "saved at once to {}",
            crate::settings::path()
                .map_or("(no config directory)".into(), |p| p.display().to_string())
        ),
        x + px,
        y + l.px(40.0),
        l.px(14.0),
        Weight::Regular,
        c(DIM),
    );
    let mut yy = y + l.px(70.0);
    let kw = l.px(190.0);
    // Rows from the first that keeps the chosen one on screen.
    let fits = ((h - l.px(70.0) - px) / (row + px * 0.5)).max(3.0) as usize;
    let start = app.list_at.saturating_sub(fits.saturating_sub(2));
    for (i, r) in rows.iter().enumerate().skip(start) {
        if let Some(sec) = crate::setup::section(*r) {
            p.text(
                sec,
                x + px,
                yy + px * 0.4,
                l.px(15.0),
                Weight::Bold,
                c(ACCENT),
            );
            yy += px * 1.9;
        }
        if yy > y + h - row {
            break;
        }
        let (name, value, how) = r.show(app);
        l.hit(
            p,
            [x + px * 0.4, yy - px * 0.2, w - px * 0.8, row],
            Hit::Row(i, None),
        );
        if i == app.list_at {
            p.rect(
                x + px * 0.4,
                yy - px * 0.2,
                w - px * 0.8,
                row,
                px * 0.3,
                hex(0x2a3a55, 1.0),
            );
        }
        p.text(name, x + px, yy, px, Weight::Regular, c(DIM));
        let vw = p.text(&value, x + px + kw, yy, px, Weight::Bold, c(TEXT));
        if i == app.list_at {
            let hint = p
                .fonts
                .fit(how, l.px(15.0), Weight::Regular, w - kw - vw - px * 4.0);
            p.text(
                &hint,
                x + px + kw + vw + px * 1.2,
                yy + px * 0.15,
                l.px(15.0),
                Weight::Regular,
                c(DIM),
            );
        }
        yy += row;
    }
}

fn search(app: &App, p: &mut Paint, l: &L) {
    let ap = app.feeds.airports();
    let rows: Vec<(String, u32)> = app
        .search_results()
        .iter()
        .map(|f| match f {
            Found::Plane(h) => app.track(*h).map_or((String::new(), DIM), |t| {
                let a = &t.now;
                let ty = a.type_code.clone().unwrap_or_default();
                let reg = a.registration.clone().unwrap_or_default();
                (
                    format!(
                        "{}  {reg}  {ty}  {}",
                        a.label(),
                        app.settings.units.alt(a.alt())
                    ),
                    convert::alt_rgb(a.alt(), a.on_ground),
                )
            }),
            Found::Far(a) => (
                format!(
                    "Far away: {}  {}  {}  (Enter flies there)",
                    a.label(),
                    a.type_code.clone().unwrap_or_default(),
                    app.settings.units.alt(a.alt())
                ),
                0xbfd4ff,
            ),
            Found::Airport(id) => {
                let name =
                    ap.as_ref()
                        .and_then(|a| a.get(id))
                        .map_or(id.clone(), |a| match &a.iata {
                            Some(i) => format!("{i} ({})  {}", a.ident, a.name),
                            None => format!("{}  {}", a.ident, a.name),
                        });
                (format!("Airport: {name}"), 0xe0e6f2)
            }
        })
        .collect();
    let title = format!("Search: {}_", app.query);
    list_panel(
        app,
        p,
        l,
        &title,
        "callsign, flight, registration, hex, type or airport code",
        &rows,
        19.0,
    );
}

fn board(app: &App, p: &mut Paint, l: &L) {
    let Some(b) = app.board_now() else {
        list_panel(
            app,
            p,
            l,
            "Airport board",
            "airports still loading",
            &[],
            19.0,
        );
        return;
    };
    let place = |m: &skyfeeds::board::Movement, arriving: bool| {
        m.route.as_ref().map_or(String::new(), |r| {
            let pl = if arriving { &r.origin } else { &r.destination };
            format!(
                "{} {}",
                if arriving { "from" } else { "to" },
                pl.city.clone().unwrap_or(pl.name.clone())
            )
        })
    };
    let u = &app.settings.units;
    let moves = app.board_rows();
    let planes: Vec<Option<u32>> = moves.iter().map(|(_, m)| Some(m.hex)).collect();
    let rows: Vec<(String, u32)> = moves
        .iter()
        .map(|(k, m)| match k {
            BoardKind::Arriving => (
                format!(
                    "ARRIVING  {}  {}  {}  {}",
                    m.label,
                    place(m, true),
                    u.dist(m.distance_m),
                    m.eta_estimate_s
                        .map(skyfeeds::board::describe_eta)
                        .unwrap_or_default()
                ),
                GOOD,
            ),
            BoardKind::Departed => (
                format!(
                    "DEPARTED  {}  {}  {} out, {}",
                    m.label,
                    place(m, false),
                    u.dist(m.distance_m),
                    u.alt(m.alt_m)
                ),
                0x7fb8ff,
            ),
            BoardKind::OnGround => (
                format!(
                    "ON THE GROUND  {}  {}",
                    m.label,
                    m.route.as_ref().map_or(String::new(), |r| format!(
                        "{} to {}",
                        convert::code(&r.origin),
                        convert::code(&r.destination)
                    ))
                ),
                DIM,
            ),
        })
        .collect();
    let wx = b
        .metar
        .as_ref()
        .map_or(String::from("no weather report"), |m| m.plain());
    let taf = b.taf.as_ref().map_or(String::new(), |t| {
        let v: Vec<String> = t
            .periods
            .iter()
            .filter(|p| p.to > app.now)
            .take(3)
            .map(|p| p.plain())
            .collect();
        if v.is_empty() {
            String::new()
        } else {
            format!(" Forecast (TAF): {}.", v.join(". "))
        }
    });
    let runways: Vec<String> = app
        .feeds
        .active_runways(&b.code)
        .iter()
        .take(3)
        .map(|r| {
            if r.by_wind {
                format!("{} (facing the wind)", r.runway)
            } else {
                format!(
                    "{} ({} landings, {} take-offs in 30 min)",
                    r.runway, r.landings, r.takeoffs
                )
            }
        })
        .collect();
    let runways = if runways.is_empty() {
        String::new()
    } else {
        format!(" Runways in use: {}.", runways.join(", "))
    };
    let faa = app.feeds.why_late(&b.code);
    let faa = if faa.is_empty() {
        if app.feeds.nas_status().is_some() && b.code.starts_with('K') {
            " FAA: no delays.".to_string()
        } else {
            String::new()
        }
    } else {
        format!(" FAA: {}", faa.join(" "))
    };
    let freqs: Vec<String> = app
        .feeds
        .frequencies(&b.code)
        .iter()
        .filter(|f| {
            matches!(
                f.kind.as_str(),
                "TWR" | "GND" | "ATIS" | "APP" | "DEP" | "CTAF" | "CLD"
            )
        })
        .take(5)
        .map(|f| format!("{} {:.3}", f.kind.to_lowercase(), f.mhz))
        .collect();
    let freqs = if freqs.is_empty() {
        String::new()
    } else {
        format!(" Radio: {}.", freqs.join(", "))
    };
    let sub = format!(
        "Now: {wx}.{taf}{runways}{faa}{freqs} Routes from adsbdb ({} still being looked up); times are estimates.",
        b.pending
    );
    list_panel_tabs(
        app,
        p,
        l,
        &match app
            .feeds
            .airports()
            .and_then(|ap| ap.get(&b.code).and_then(|a| a.iata.clone()))
        {
            // The code he knows first, the ICAO code once.
            Some(i) => format!("{i} ({}) {}", b.code, b.name),
            None => format!("{} {}", b.code, b.name),
        },
        &sub,
        None,
        &rows,
        &planes,
        18.0,
    );
}

/// A card's rows: label and value.
#[allow(clippy::too_many_arguments)]
fn card_box(
    p: &mut Paint,
    l: &L,
    u: &crate::units::Units,
    title: &str,
    subtitle: &[(String, u32)],
    rows: &[(String, String)],
    foot: &str,
    photo: Option<(u32, std::sync::Arc<skyfeeds::photo::Photo>)>,
) -> Option<[f32; 4]> {
    let px = l.px(16.5);
    let w = l.px(470.0).min(l.w * 0.4);
    let x = l.w - w - l.px(16.0);
    let y = l.px(80.0);
    let lw = l.px(124.0);
    let mut lines: Vec<(String, Vec<String>)> = Vec::new();
    for (k, v) in rows {
        lines.push((
            k.clone(),
            p.fonts
                .wrap(&u.in_dist(v), px, Weight::Regular, w - lw - px * 1.6),
        ));
    }
    let n: usize = lines.iter().map(|x| x.1.len().max(1)).sum();
    let sub_lines: Vec<(String, u32)> = subtitle
        .iter()
        .flat_map(|(s, rgb)| {
            p.fonts
                .wrap(&u.in_dist(s), l.px(17.0), Weight::Regular, w - px * 2.0)
                .into_iter()
                .map(|x| (x, *rgb))
        })
        .collect();
    // It fits above the key strip: the photo shrinks first, then the
    // last rows go.
    let avail = l.h - y - l.px(120.0);
    let fixed = l.px(44.0) + sub_lines.len() as f32 * l.px(22.0) + px * 3.0;
    let mut pw = w - px * 2.0;
    let rows_h = n as f32 * px * 1.45;
    let mut ph = if photo.is_some() {
        pw * 0.6 + l.px(30.0)
    } else {
        0.0
    };
    let over = fixed + rows_h + ph - avail;
    if over > 0.0 && photo.is_some() {
        let img = (pw * 0.6 - over).max(pw * 0.2);
        pw = img / 0.6;
        ph = img + l.px(30.0);
    }
    let room = ((avail - fixed - ph) / (px * 1.45)).max(0.0) as usize;
    let mut left = room;
    let lines: Vec<(String, Vec<String>)> = lines
        .into_iter()
        .filter_map(|(k, mut v)| {
            if left == 0 {
                return None;
            }
            v.truncate(left);
            left -= v.len().max(1);
            Some((k, v))
        })
        .collect();
    let n: usize = lines.iter().map(|x| x.1.len().max(1)).sum();
    let h = fixed + n as f32 * px * 1.45 + ph;
    panel(p, x, y, w, h, l);
    p.text(
        title,
        x + px,
        y + l.px(10.0),
        l.px(27.0),
        Weight::Bold,
        c(ACCENT),
    );
    let mut yy = y + l.px(46.0);
    for (s, rgb) in sub_lines {
        p.text(&s, x + px, yy, l.px(17.0), Weight::Regular, c(rgb));
        yy += l.px(22.0);
    }
    yy += px * 0.4;
    let mut at = None;
    if let Some((key, ph)) = photo {
        let credit = ph.credit.clone();
        p.photo(key, ph, x + px, yy, pw, pw * 0.6);
        at = Some([x + px, yy, pw, pw * 0.6]);
        yy += pw * 0.6 + l.px(4.0);
        let s = p.fonts.fit(
            &format!("{credit}  (I or click: its page)"),
            l.px(14.0),
            Weight::Regular,
            pw,
        );
        p.text(&s, x + px, yy, l.px(14.0), Weight::Regular, c(DIM));
        yy += l.px(26.0);
    }
    for (k, vs) in lines {
        p.text(&k, x + px, yy, l.px(16.0), Weight::Regular, c(DIM));
        for v in vs {
            p.text(
                &v,
                x + px + lw,
                yy - l.px(2.0),
                px,
                Weight::Regular,
                c(TEXT),
            );
            yy += px * 1.45;
        }
    }
    let f = p.fonts.fit(foot, l.px(15.0), Weight::Regular, w - px * 2.0);
    p.text(
        &f,
        x + px,
        yy + px * 0.5,
        l.px(15.0),
        Weight::Regular,
        c(DIM),
    );
    at
}

fn pending<T>(a: &Answer<T>) -> bool {
    matches!(a, Answer::Pending)
}

/// The selected plane's card.
fn card(app: &mut App, p: &mut Paint, l: &L) {
    let Some(tr) = app.sel.and_then(|h| app.track(h).cloned()) else {
        return;
    };
    let a = &tr.now;
    let info = app.feeds.aircraft_info(a.hex);
    let route = a.callsign.as_deref().map(|cs| app.feeds.route(cs));
    let airline = a.callsign.as_deref().and_then(|cs| app.feeds.airline(cs));
    let (pos, alt, heading) = app
        .fix_of(&tr)
        .unwrap_or((a.pos, a.alt(), a.track.unwrap_or(0.0)));
    let mut sub: Vec<(String, u32)> = vec![heard(app, &tr)];
    if let Some(al) = &airline {
        sub.push((al.name.clone(), DIM));
    } else if let Some(op) = info
        .known()
        .and_then(|i| i.operator.clone().or(i.owner.clone()))
    {
        sub.push((op, DIM));
    }
    let fitted = app.route_of(&tr);
    if let Some(r) = &fitted {
        let name = |pl: &skyfeeds::lookup::Place| {
            format!(
                "{} {}",
                convert::code(pl),
                pl.city.clone().unwrap_or(pl.name.clone())
            )
        };
        sub.push((
            format!("{}  to  {}", name(&r.origin), name(&r.destination)),
            TEXT,
        ));
    }
    // The story: what it is doing, whether it is late and why, and how it
    // is where it is going.
    if let Some(ph) = app.phase_words(a.hex) {
        sub.push((ph, ACCENT));
    }
    let late = app.late_reasons(a.hex);
    if !late.is_empty() {
        sub.push((format!("Probably late: {}", late.join("; ")), WARN));
    }
    if let Some(r) = &fitted {
        sub.push((app.destination_line(r), 0xbfd4ff));
    }
    let u = app.settings.units;
    let mut rows: Vec<(String, String)> = Vec::new();
    if let Some(r) = &fitted {
        let flown = geo::distance(r.origin.pos, pos);
        let left = geo::distance(pos, r.destination.pos);
        let eta = a
            .speed
            .filter(|s| *s > 60.0 && !a.on_ground && alt > 3000.0)
            .map(|s| format!(", about {:.0} min at this speed", left / s / 60.0))
            .unwrap_or_default();
        rows.push((
            "Route".into(),
            format!("{} flown, {} to go{eta}", u.dist(flown), u.dist(left)),
        ));
        if let Some(f) = &r.flight {
            rows.push(("Flight".into(), f.clone()));
        }
    } else if let Some(r) = route.as_ref().and_then(|r| r.known()) {
        rows.push((
            "Route".into(),
            format!(
                "not known: the route on file for this callsign ({} to {}) does not fit where it is flying",
                convert::code(&r.origin),
                convert::code(&r.destination)
            ),
        ));
    } else if route.as_ref().is_some_and(pending) {
        rows.push(("Route".into(), "looking it up...".into()));
    } else {
        rows.push((
            "Route".into(),
            "not known (adsbdb has no route for this callsign)".into(),
        ));
    }
    let ty = info
        .known()
        .and_then(|i| match (&i.manufacturer, &i.type_name) {
            (Some(m), Some(t)) if !t.starts_with(m.as_str()) => Some(format!("{m} {t}")),
            (_, Some(t)) => Some(t.clone()),
            _ => None,
        })
        .or_else(|| {
            a.type_code
                .as_deref()
                .and_then(skyfeeds::words::type_name)
                .map(String::from)
        })
        .or_else(|| a.type_name.clone())
        .or(a.type_code.clone());
    let kind = if convert::is_helicopter(&tr) {
        " (helicopter)"
    } else {
        ""
    };
    rows.push((
        "Aircraft".into(),
        format!(
            "{}{kind}",
            ty.unwrap_or_else(|| if pending(&info) {
                "looking it up...".into()
            } else {
                "type not known".into()
            })
        ),
    ));
    let reg = a
        .registration
        .clone()
        .or(info.known().and_then(|i| i.registration.clone()));
    rows.push((
        "Registration".into(),
        format!(
            "{}   (hex {})",
            reg.unwrap_or("not known".into()),
            a.hex_str().to_uppercase()
        ),
    ));
    let more = app.aircraft_words(a.hex);
    if !more.iter().any(|r| r.0 == "Registered to")
        && let Some(o) = info.known().and_then(|i| i.owner.clone())
    {
        rows.push(("Owner".into(), o));
    }
    rows.extend(more);
    if a.flags.military {
        rows.push(("Military".into(), "yes (adsb.lol's military list)".into()));
    }
    rows.push((
        "Altitude".into(),
        if a.on_ground {
            "on the ground".into()
        } else {
            // What it reports; the map draws it at its true height.
            let reported = app.reported_alt(&tr);
            if a.alt_baro.is_some() && (alt - reported).abs() > 30.0 {
                format!(
                    "{} (its altimeter at standard pressure; about {} above the sea with the local setting)",
                    u.alt(reported),
                    u.alt(alt)
                )
            } else {
                u.alt(reported)
            }
        },
    ));
    if let Some(s) = a.speed {
        rows.push(("Speed".into(), format!("{} over the ground", u.speed(s))));
    }
    if let Some(v) = a.vertical_rate.filter(|_| !a.on_ground) {
        let fpm = v / geo::FT * 60.0;
        let s = if fpm.abs() < 200.0 {
            "level".to_string()
        } else if fpm > 0.0 {
            format!("climbing {}", u.climb(v))
        } else {
            format!("descending {}", u.climb(v))
        };
        rows.push(("Climb".into(), s));
    }
    // The track over the ground (where it is going, not where its nose
    // points); none for a plane standing still.
    if let Some(w) = track_words(a, heading) {
        rows.push(("Track".into(), w));
    }
    if let Some(sq) = &a.squawk {
        let what = skyfeeds::words::squawk(sq).map_or(String::new(), |w| format!("  ({w})"));
        rows.push(("Squawk".into(), format!("{sq}{what}")));
    }
    if !a.on_ground {
        let mut inside: Vec<String> = app
            .feeds
            .airspace_at(pos, alt, 0.0)
            .iter()
            .map(|x| x.name.clone())
            .collect();
        inside.dedup();
        if !inside.is_empty() {
            rows.push(("Airspace".into(), inside.join(", ")));
        }
    }
    if let Some(w) = wind_line(app, pos, alt, heading) {
        rows.push(("Wind".into(), w));
    }
    let d = geo::distance(pos, app.settings.home);
    rows.push((
        "From home".into(),
        format!(
            "{} {}",
            u.dist(d),
            geo::compass(geo::bearing(app.settings.home, pos))
        ),
    ));
    let title = a.label();
    let follow = if app.follow {
        "following"
    } else {
        "Enter follows"
    };
    let foot =
        format!("{follow} · C chase · K cockpit · Esc close · type and reg from adsbdb/hexdb");
    let photo = match app.feeds.photo(a.hex) {
        Answer::Known(ph) => Some((a.hex, ph)),
        _ => None,
    };
    let link = photo.as_ref().map(|x| x.1.link.clone());
    app.photo_at = card_box(p, l, &u, &title, &sub, &rows, &foot, photo).zip(link);
}

/// How long since the plane was heard and by which feed, first on its card:
/// "Heard 3 s ago (adsb.fi)", or in the warning colour once it is stale.
fn heard(app: &App, tr: &skyfeeds::traffic::Track) -> (String, u32) {
    let src = match tr.now.origin {
        skyfeeds::aircraft::Origin::OpenSky => "OpenSky",
        skyfeeds::aircraft::Origin::AdsbLol => "adsb.lol",
        skyfeeds::aircraft::Origin::AdsbFi => "adsb.fi",
    };
    let age = ago(tr.age(app.now));
    if app.replay.is_some() {
        (format!("Last heard {age} ({src})"), DIM)
    } else if tr.stale(app.now) {
        (
            format!("Last heard {age} ({src}): drawn where it would be by now"),
            WARN,
        )
    } else {
        (format!("Heard {age} ({src})"), GOOD)
    }
}

/// "312 degrees, flying north-west", "taxiing east"; none when it stands
/// still (under 3 kt on the ground, or no speed reported there).
fn track_words(a: &skyfeeds::aircraft::Aircraft, track: f64) -> Option<String> {
    let moving = a.speed.is_some_and(|s| s > 3.0 * geo::KT);
    match (a.on_ground, moving) {
        (true, false) => None,
        (true, true) => Some(format!(
            "{track:.0} degrees, moving {} on the ground",
            compass_word(track)
        )),
        (false, _) => Some(format!(
            "{track:.0} degrees, flying {}",
            compass_word(track)
        )),
    }
}

fn compass_word(h: f64) -> &'static str {
    match geo::compass(h) {
        "N" => "north",
        "NE" => "north-east",
        "E" => "east",
        "SE" => "south-east",
        "S" => "south",
        "SW" => "south-west",
        "W" => "west",
        _ => "north-west",
    }
}

/// The wind where the plane is (GFS, mixed between the two model levels
/// round its height), as a head or tail wind along its track, and the
/// levels it came from.
fn wind_line(app: &App, pos: LatLon, alt: f64, heading: f64) -> Option<String> {
    let (along, across, (lo, hi)) = app.wind_along(pos, alt, heading)?;
    let u = &app.settings.units;
    let at = if lo == hi {
        format!("GFS at {}", lo.short())
    } else {
        format!(
            "at {}, between GFS {} and {}",
            u.alt(alt),
            lo.short(),
            hi.short()
        )
    };
    let main = if along >= 0.0 {
        format!("tailwind {}", u.speed(along))
    } else {
        format!("headwind {}", u.speed(-along))
    };
    Some(format!(
        "{main}, crosswind {} ({at})",
        u.speed(across.abs())
    ))
}

/// An outline of `shape` on the map: a soft wide glow under a thin line
/// (a ring round a point).
fn outline(
    app: &App,
    p: &mut Paint,
    l: &L,
    shape: &Shape,
    glow: [f32; 4],
    line: [f32; 4],
    strong: bool,
) {
    let (wide, thin) = if strong {
        (l.px(9.0), l.px(2.4))
    } else {
        (l.px(6.0), l.px(1.6))
    };
    let poly = |p: &mut Paint, pts: &[LatLon], closed: bool| {
        let step = pts.len().div_ceil(700).max(1);
        let mut s: Vec<Option<[f32; 2]>> = pts
            .iter()
            .step_by(step)
            .map(|q| l.screen(app, *q, 0.0))
            .collect();
        if closed {
            s.push(s.first().copied().flatten());
        }
        for (w, colour) in [(wide, glow), (thin, line)] {
            for pair in s.windows(2) {
                if let [Some(a), Some(b)] = pair
                    && (a[0] - b[0]).abs() < l.w * 0.5
                    && (a[1] - b[1]).abs() < l.h * 0.5
                {
                    p.line(*a, *b, w, colour);
                }
            }
        }
    };
    match shape {
        Shape::Point { at, alt_m } => {
            if let Some(s) = l.screen(app, *at, *alt_m) {
                let pulse = if strong {
                    0.5 + 0.5 * (app.t * 4.0).sin() as f32
                } else {
                    0.0
                };
                let r = l.px(if strong { 15.0 } else { 12.0 } + 3.0 * pulse);
                p.ring(s, r, wide * 0.6, glow);
                p.ring(s, r, thin, line);
            }
        }
        Shape::Area(polys) => {
            for ring in polys.iter().flatten() {
                poly(p, ring, true);
            }
        }
        Shape::Line(path) => poly(p, path, false),
        Shape::Field => {}
    }
}

/// The picked thing glows; what the pointer rests on, or the list's
/// choice, glows softly.
fn highlight(app: &App, p: &mut Paint, l: &L) {
    if let Some(it) = &app.picked {
        outline(
            app,
            p,
            l,
            &it.shape,
            hex(ACCENT, 0.3),
            hex(ACCENT, 0.95),
            true,
        );
    }
    let soft = |it: &Item| app.picked.as_ref().is_none_or(|x| !x.same(it));
    let chosen = (app.panel == Panel::Things)
        .then(|| app.things.get(app.list_at).map(|x| &x.0))
        .flatten();
    for it in chosen
        .into_iter()
        .chain(app.hover.as_ref().map(|h| &h.0))
        .filter(|it| soft(it))
    {
        outline(
            app,
            p,
            l,
            &it.shape,
            hex(0xffffff, 0.18),
            hex(0xffffff, 0.8),
            false,
        );
    }
}

/// A small label by the pointer naming what it rests on.
fn hover_label(app: &App, p: &mut Paint, l: &L) {
    let Some((it, at)) = &app.hover else { return };
    // The card already says what it is.
    let carded = match &it.src {
        crate::pick::Src::Plane(h) => app.sel == Some(*h),
        _ => app
            .picked
            .as_ref()
            .is_some_and(|x| x.layer == it.layer && x.key == it.key),
    };
    if carded && app.overlay == Overlay::None {
        return;
    }
    if app.panel == Panel::Things && matches!(app.things_how, Things::Here(_)) {
        return;
    }
    let px = l.px(16.0);
    let detail = if it.detail.is_empty() {
        "click for its card".to_string()
    } else {
        app.settings.units.in_dist(&it.detail)
    };
    let w = p.fonts.width(&it.name, px, Weight::Bold).max(p.fonts.width(
        &detail,
        l.px(14.0),
        Weight::Regular,
    )) + px * 1.2;
    let h = px * 2.6;
    let x = (at[0] + l.px(18.0)).min(l.w - w - l.px(8.0));
    let y = (at[1] + l.px(20.0)).min(l.h - h - l.px(8.0));
    p.rect(x, y, w, h, px * 0.4, hex(0x101a2c, 0.92));
    p.rect(x, y, l.px(3.0), h, px * 0.2, c(it.rgb));
    p.text(
        &it.name,
        x + px * 0.6,
        y + px * 0.25,
        px,
        Weight::Bold,
        c(TEXT),
    );
    p.text(
        &detail,
        x + px * 0.6,
        y + px * 1.35,
        l.px(14.0),
        Weight::Regular,
        c(DIM),
    );
}

/// The list of things: a small chooser by the click, or a list on the
/// left (what's here, a layer's items).
fn things_panel(app: &mut App, p: &mut Paint, l: &L) {
    let u = app.settings.units;
    let rows: Vec<(String, u32)> = app
        .things
        .iter()
        .map(|(_, r)| (u.in_dist(r), TEXT))
        .collect();
    match app.things_how {
        Things::Here(at) => {
            let px = l.px(17.0);
            let row = px * 1.7;
            let shown = rows.len().min(10);
            let w = rows
                .iter()
                .take(shown)
                .map(|r| p.fonts.width(&r.0, px, Weight::Regular))
                .fold(l.px(260.0), f32::max)
                .min(l.px(560.0))
                + px * 2.0;
            let h = px * 2.6 + row * shown as f32 + px * 0.4;
            let x = (at[0] + l.px(14.0)).min(l.w - w - l.px(8.0)).max(l.px(8.0));
            let y = (at[1] + l.px(14.0))
                .min(l.h - h - l.px(90.0))
                .max(l.px(8.0));
            p.ring(at, l.px(10.0), l.px(2.0), hex(ACCENT, 0.9));
            panel(p, x, y, w, h, l);
            p.text(
                &format!("{} things here: choose one", rows.len()),
                x + px,
                y + px * 0.5,
                px,
                Weight::Bold,
                c(ACCENT),
            );
            let mut yy = y + px * 2.4;
            for (i, (it, r)) in app.things.iter().enumerate().take(shown) {
                if i == app.list_at {
                    p.rect(
                        x + px * 0.4,
                        yy - px * 0.25,
                        w - px * 0.8,
                        row,
                        px * 0.3,
                        hex(0x2a3a55, 1.0),
                    );
                }
                p.rect(
                    x + px * 0.6,
                    yy + px * 0.2,
                    px * 0.5,
                    px * 0.8,
                    px * 0.2,
                    c(it.rgb),
                );
                let s = p.fonts.fit(r, px, Weight::Regular, w - px * 2.6);
                p.text(&s, x + px * 1.5, yy, px, Weight::Regular, c(TEXT));
                l.hit(p, [x, yy - px * 0.25, w, row], Hit::Row(i, None));
                yy += row;
            }
        }
        Things::Middle => {
            let mid = [l.w * 0.5, l.h * 0.5];
            let (a, b) = (l.px(26.0), l.px(6.0));
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                p.line(
                    [mid[0] + dx * b, mid[1] + dy * b],
                    [mid[0] + dx * (a + b), mid[1] + dy * (a + b)],
                    l.px(2.0),
                    hex(ACCENT, 0.95),
                );
            }
            p.ring(
                mid,
                app.pick_r() * l.w / app.scene[0].max(1) as f32 * 1.5,
                l.px(1.2),
                hex(ACCENT, 0.5),
            );
            list_panel(
                app,
                p,
                l,
                "What's here",
                "Everything under the cross in the middle, from the layers that are on. Enter opens its card",
                &rows,
                17.0,
            );
        }
        Things::Layer(id) => {
            let name = layers::def(id).map_or(id, |d| d.name);
            list_panel(
                app,
                p,
                l,
                name,
                "Nearest the middle of the view first. Enter flies there and opens its card; Esc goes back to the layers",
                &rows,
                17.0,
            );
        }
    }
}

/// The card hidden (V): one line, top right, saying what is selected.
fn slim(app: &App, p: &mut Paint, l: &L) {
    let u = app.settings.units;
    let (text, rgb) = if let Some(tr) = app.sel.and_then(|h| app.track(h).cloned()) {
        let a = &tr.now;
        let mut v = vec![a.label()];
        if let Some(t) = a
            .type_code
            .as_deref()
            .and_then(skyfeeds::words::type_name)
            .map(String::from)
            .or(a.type_code.clone())
        {
            v.push(t);
        }
        v.push(if a.on_ground {
            "on the ground".into()
        } else {
            u.alt(app.reported_alt(&tr))
        });
        if let Some(s) = a.speed {
            v.push(u.speed(s));
        }
        if let Some(r) = app.route_of(&tr) {
            v.push(format!(
                "{} to {}",
                convert::code(&r.origin),
                convert::code(&r.destination)
            ));
        }
        if app.follow {
            v.push("following".into());
        }
        if tr.stale(app.now) && app.replay.is_none() {
            v.insert(1, format!("last heard {}", ago(tr.age(app.now))));
            (v.join("  ·  "), WARN)
        } else {
            (v.join("  ·  "), ACCENT)
        }
    } else if let Some(card) = app.picked.as_ref().and_then(|it| app.card_of(it)) {
        let first = card
            .sub
            .first()
            .map(|s| u.in_dist(&s.0))
            .unwrap_or_default();
        (
            format!("{}  ·  {first}", card.title),
            card.sub.first().map_or(ACCENT, |s| s.1),
        )
    } else {
        return;
    };
    let px = l.px(18.0);
    let hint = "V: full card";
    let hw = p.fonts.width(hint, l.px(14.0), Weight::Regular);
    let max = l.w * 0.6;
    let s = p.fonts.fit(&text, px, Weight::Bold, max - hw - px * 3.0);
    let w = p.fonts.width(&s, px, Weight::Bold) + hw + px * 3.0;
    let (x, y) = (l.w - w - l.px(16.0), l.px(80.0));
    panel(p, x, y, w, px * 2.2, l);
    p.rect(x, y, l.px(4.0), px * 2.2, l.px(2.0), c(rgb));
    p.text(&s, x + px, y + px * 0.55, px, Weight::Bold, c(TEXT));
    p.text_right(
        hint,
        x + w - px * 0.8,
        y + px * 0.75,
        l.px(14.0),
        Weight::Regular,
        c(DIM),
    );
}

/// The card of the picked thing.
fn thing_card(app: &mut App, p: &mut Paint, l: &L) {
    let Some(it) = app.picked.clone() else { return };
    let Some(card) = app.card_of(&it) else { return };
    let mut rows = card.rows;
    if !card.source.is_empty() {
        rows.push(("Source".into(), card.source));
    }
    let foot = match &card.link {
        Some((_, what)) => {
            format!("Enter fly there, again: {what} · I {what} · N next · Esc close")
        }
        None => "Enter fly there · N next thing · Esc close".into(),
    };
    let u = app.settings.units;
    card_box(p, l, &u, &card.title, &card.sub, &rows, &foot, None);
}

/// The alert on screen: it drops in from the top, in its kind's colour.
fn banner(app: &App, p: &mut Paint, l: &L) {
    let Some((b, since)) = app.watch.shown.clone() else {
        return;
    };
    let px = l.px(24.0);
    let left = crate::alerts::SHOWN_S - (app.t - since);
    let k = ease(app.t - since, 0.35).min(ease(left, 0.35));
    let more = app.watch.queue.len();
    let tail = if more > 0 {
        format!("   (+{more} more, Esc: next)")
    } else {
        "   (Esc: close)".to_string()
    };
    let s = format!("{}{tail}", app.settings.units.in_dist(&b.text));
    let w = (p.fonts.width(&s, px, Weight::Bold) + l.px(60.0)).min(l.w - l.px(40.0));
    let pulse = if b.kind == crate::alerts::Kind::Emergency {
        0.8 + 0.2 * ((app.t - since) * 5.0).sin() as f32
    } else {
        1.0
    };
    let y = l.px(84.0) - (1.0 - k) * l.px(60.0);
    p.with(1.0 - k, [0.0, 0.0], |p| {
        p.rect(
            (l.w - w) * 0.5,
            y,
            w,
            px * 2.0,
            px * 0.5,
            hex(b.kind.rgb(), 0.94 * pulse),
        );
        let s = p.fonts.fit(&s, px, Weight::Bold, w - l.px(40.0));
        p.text_centred(&s, l.w * 0.5, y + px * 0.45, px, Weight::Bold, c(0xffffff));
    });
}

/// What is below the plane in the chase and cockpit views: the town, the
/// nearest landmark and a line about it from Wikipedia.
fn below(app: &App, p: &mut Paint, l: &L, bottom: f32) {
    let Some(mut text) = app.below_words() else {
        return;
    };
    text.0 = app.settings.units.in_dist(&text.0);
    let px = l.px(18.0);
    // In the room left of the plane's card.
    let card = l.px(480.0).min(l.w * 0.4) + l.px(32.0);
    let room = l.w - card - l.px(16.0);
    let w = l.px(900.0).min(room - l.px(16.0));
    let lines = p
        .fonts
        .wrap(&text.1, l.px(16.0), Weight::Regular, w - px * 2.0);
    let lines: Vec<String> = lines.into_iter().take(2).collect();
    let h = px * 2.2 + l.px(22.0) * lines.len() as f32 + l.px(6.0);
    let (x, y) = (l.px(16.0) + (room - w) * 0.5, bottom - h - l.px(12.0));
    p.rect(x, y, w, h, l.px(10.0), hex(PANEL, 0.8));
    p.text(&text.0, x + px, y + px * 0.5, px, Weight::Bold, c(ACCENT));
    for (i, line) in lines.iter().enumerate() {
        p.text(
            line,
            x + px,
            y + px * 2.0 + l.px(22.0) * i as f32,
            l.px(16.0),
            Weight::Regular,
            c(TEXT),
        );
    }
}

/// TV mode's caption: the shot's title and line at the lower left, and a
/// quiet note of how to leave.
fn tv_caption(app: &App, p: &mut Paint, l: &L) {
    let Some(tv) = &app.tv else { return };
    let k = ease(app.t - tv.since - 1.0, 1.2).min(ease(tv.since + tv.length - app.t, 1.0));
    let (title, line) = &tv.caption;
    let x = l.px(60.0);
    let y = l.h - l.px(190.0);
    p.with(1.0 - k, [(1.0 - k) * -l.px(30.0), 0.0], |p| {
        let tw = p.fonts.width(title, l.px(40.0), Weight::Bold);
        let lw = p
            .fonts
            .width(line, l.px(22.0), Weight::Regular)
            .min(l.w - x * 2.0);
        p.rect(
            x - l.px(24.0),
            y - l.px(18.0),
            tw.max(lw) + l.px(48.0),
            l.px(112.0),
            l.px(12.0),
            hex(0x060b14, 0.55),
        );
        p.rect(
            x - l.px(24.0),
            y - l.px(18.0),
            l.px(5.0),
            l.px(112.0),
            l.px(2.0),
            c(ACCENT),
        );
        p.text(title, x, y, l.px(40.0), Weight::Bold, c(TEXT));
        let line = p
            .fonts
            .fit(line, l.px(22.0), Weight::Regular, l.w - x * 2.0);
        p.text(
            &line,
            x,
            y + l.px(56.0),
            l.px(22.0),
            Weight::Regular,
            c(0xd0dae8),
        );
    });
    // The clock, small, top right; how to leave, bottom right.
    let (off, zone) = app.settings.offset(app.now);
    let clock = format!("{} {zone}", app.settings.units.clock(app.now, off, false));
    p.text_right(
        &clock,
        l.w - l.px(40.0),
        l.px(30.0),
        l.px(26.0),
        Weight::Bold,
        hex(TEXT, 0.85),
    );
    p.text_right(
        "SKYWATCH TV · any key to stop",
        l.w - l.px(40.0),
        l.h - l.px(50.0),
        l.px(16.0),
        Weight::Regular,
        hex(DIM, 0.7),
    );
}

/// While the first live aircraft are on their way.
fn first_run(app: &App, p: &mut Paint, l: &L) {
    if !app.traffic.tracks.is_empty() || app.t > 90.0 {
        return;
    }
    let st = app.feeds.status();
    let px = l.px(20.0);
    let w = l.px(620.0);
    let rows: Vec<&skyfeeds::Status> = st
        .iter()
        .filter(|s| {
            matches!(
                s.source,
                Source::AdsbLol | Source::OpenSkyLocal | Source::OpenSkyGlobal | Source::Airports
            )
        })
        .collect();
    let h = px * 5.0 + px * 1.5 * rows.len() as f32;
    let (x, y) = ((l.w - w) * 0.5, l.h * 0.5 - h - l.px(40.0));
    panel(p, x, y, w, h, l);
    let dots = ".".repeat((app.t * 2.0) as usize % 4);
    p.text(
        &format!("Connecting to the live aircraft feeds{dots}"),
        x + px,
        y + px * 0.7,
        l.px(24.0),
        Weight::Bold,
        c(TEXT),
    );
    p.text(
        "The first answer takes a few seconds; later starts use the saved copy.",
        x + px,
        y + px * 2.3,
        l.px(16.0),
        Weight::Regular,
        c(DIM),
    );
    let mut yy = y + px * 3.8;
    for s in rows {
        p.rect(
            x + px,
            yy + px * 0.3,
            px * 0.6,
            px * 0.6,
            px * 0.3,
            c(state_rgb(s.state)),
        );
        let note = if s.note.is_empty() {
            String::new()
        } else {
            format!(" ({})", s.note)
        };
        let line = p.fonts.fit(
            &format!("{}: {}{note}", s.source.name(), state_word(s.state)),
            px,
            Weight::Regular,
            w - px * 3.0,
        );
        p.text(&line, x + px * 2.0, yy, px, Weight::Regular, c(TEXT));
        yy += px * 1.5;
    }
}

/// Every key, for the help screen (`?`).
pub const KEYS: [(&str, &str); 50] = [
    ("Space", "what's over me: the nearest plane over home"),
    ("Arrow keys", "move the map (turn the globe)"),
    ("+  -", "zoom in and out (also two-finger scroll, pinch)"),
    ("Click", "anything on the map: its card (planes first)"),
    (
        "Click a row",
        "lists, layers, tabs, settings, the key strip",
    ),
    ("Two fingers", "over a list: move it; on the map: zoom"),
    ("Several there", "a click shows a small list to choose from"),
    ("Pointer", "resting on something names it"),
    ("W", "what's here: everything under the middle"),
    ("N  Shift+N", "the next / previous thing near the middle"),
    ("Click and drag", "move the map"),
    ("Tab", "the next plane near the middle"),
    (",  .", "the previous / next plane"),
    (
        "Enter",
        "follow the selected plane (or take the list's choice)",
    ),
    ("Esc", "back out one step (twice at the top closes)"),
    ("/", "search: callsign, flight, registration, type, airport"),
    (
        "O",
        "my sky: over home now, the house log, passes, launches",
    ),
    ("A", "airport board for the airport in view"),
    ("L", "layers, in groups (Left/Right)"),
    ("P", "next map projection"),
    ("Shift+P", "previous map projection"),
    ("G", "back to the globe"),
    ("H", "home"),
    ("C", "chase view behind the selected plane"),
    ("K", "cockpit view from the selected plane"),
    ("R", "replay the last hours (R again: live)"),
    ("Space in a replay", "pause it"),
    ("T", "TV mode: a slow tour on its own (any key stops)"),
    ("S", "settings: home, units, clock, text, layers, alerts"),
    ("[  ]", "smaller / bigger text"),
    ("F", "full screen"),
    ("I", "open the card's page: photo, NWS, USGS, webcast..."),
    ("Enter on a card", "fly there; again: open its page"),
    (
        "Enter in layers",
        "a layer's list, nearest first (Space: on/off)",
    ),
    ("M", "open or fold the colour legend (or click its title)"),
    ("V", "hide or show the card (a slim line instead)"),
    ("?", "this help (C here: the credits)"),
    (
        "In a panel",
        "Up/Down choose, Left/Right tab or value, Enter",
    ),
    ("Colours", "the legend (M) says what each colour means"),
    ("Red pulse", "an emergency squawk (7500, 7600, 7700)"),
    ("Ring", "a military aircraft"),
    (
        "Grey and faint",
        "a plane not heard for a minute (where it would be)",
    ),
    ("Diamond", "a helicopter"),
    ("Dashed line", "the way to the selected plane's destination"),
    ("Square", "an airport"),
    ("Banner", "an alert you set (S); Esc: the next one"),
    ("Chase, cockpit", "what is below the plane, at the bottom"),
    ("Status bar", "each live feed's state; L for all of them"),
    ("Network", "SKYWATCH keeps the last data when a feed drops"),
    ("Settings file", "~/.config/skywatch/settings.txt"),
];

fn overlay_box(p: &mut Paint, l: &L, w: f32, h: f32, title: &str, note: &str) -> (f32, f32) {
    let w = w.min(l.w - l.px(40.0));
    let h = h.min(l.h - l.px(40.0));
    let (x, y) = ((l.w - w) * 0.5, (l.h - h) * 0.5);
    p.rect(x, y, w, h, l.px(14.0), hex(0x08101e, 0.95));
    p.text(
        title,
        x + l.px(24.0),
        y + l.px(18.0),
        l.px(30.0),
        Weight::Bold,
        c(ACCENT),
    );
    p.text_right(
        note,
        x + w - l.px(24.0),
        y + l.px(28.0),
        l.px(16.0),
        Weight::Regular,
        c(DIM),
    );
    (x, y)
}

fn help(app: &App, p: &mut Paint, l: &L) {
    let px = l.px(18.0);
    let row = px * 1.45;
    let half = KEYS.len().div_ceil(2);
    let w = l.px(1240.0);
    let h = row * half as f32 + px * 5.0;
    let (x, y) = overlay_box(p, l, w, h, "SKYWATCH keys", "Esc closes · C credits");
    let w = w.min(l.w - l.px(40.0));
    for (i, (k, d)) in KEYS.iter().enumerate() {
        let col = (i / half) as f32;
        let r = (i % half) as f32;
        let xx = x + px + col * (w * 0.5);
        let yy = y + px * 3.6 + r * row;
        p.text(k, xx, yy, px, Weight::Bold, c(TEXT));
        let dd = p.fonts.fit(d, px, Weight::Regular, w * 0.5 - l.px(190.0));
        p.text(&dd, xx + l.px(160.0), yy, px, Weight::Regular, c(DIM));
    }
    let _ = app;
}

/// Every source SKYWATCH uses and its terms: the live feeds (each one
/// skyfeeds knows), the layers' built-in data and the app's own parts.
pub fn credit_lines() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    for s in Source::ALL {
        let line = (s.name().to_string(), s.credit().to_string());
        if !v.contains(&line) {
            v.push(line);
        }
    }
    for d in layers::DEFS
        .iter()
        .filter(|d| d.sources.is_empty() && !d.credit.is_empty())
    {
        v.push((d.name.to_string(), d.credit.to_string()));
    }
    for (a, b) in [
        (
            "Stars",
            "HYG database v4.1 (David Nash, astronexus.com), CC BY-SA 4.0",
        ),
        (
            "Buildings and airports in 3D",
            "OpenStreetMap contributors, ODbL (openstreetmap.org/copyright)",
        ),
        (
            "Text",
            "Atkinson Hyperlegible, Braille Institute, SIL Open Font License",
        ),
        (
            "Everything else",
            "SKYWATCH is free and open source, for personal, non-commercial use of its sources",
        ),
    ] {
        v.push((a.to_string(), b.to_string()));
    }
    v
}

fn credits(app: &App, p: &mut Paint, l: &L) {
    let px = l.px(16.0);
    let w = l.px(1240.0);
    let h = l.h - l.px(80.0);
    let (x, y) = overlay_box(p, l, w, h, "Credits", "Up/Down scroll · Esc closes");
    let w = w.min(l.w - l.px(40.0));
    let lines = credit_lines();
    let kw = l.px(260.0);
    let mut rows: Vec<(String, String)> = Vec::new();
    for (k, v) in &lines {
        for (i, part) in p
            .fonts
            .wrap(v, px, Weight::Regular, w - kw - px * 3.0)
            .into_iter()
            .enumerate()
        {
            rows.push((if i == 0 { k.clone() } else { String::new() }, part));
        }
    }
    let row = px * 1.45;
    let fit = ((h.min(l.h - l.px(40.0)) - px * 5.0) / row).max(1.0) as usize;
    let start = app.scroll.min(rows.len().saturating_sub(fit));
    let mut yy = y + px * 4.2;
    for (k, v) in rows.iter().skip(start).take(fit) {
        let k = p.fonts.fit(k, px, Weight::Bold, kw - px);
        p.text(&k, x + px * 1.5, yy, px, Weight::Bold, c(TEXT));
        p.text(v, x + px * 1.5 + kw, yy, px, Weight::Regular, c(DIM));
        yy += row;
    }
}

fn welcome(app: &App, p: &mut Paint, l: &L) {
    let px = l.px(21.0);
    let w = l.px(900.0);
    let h = l.px(600.0);
    let (x, y) = overlay_box(p, l, w, h, "Welcome to SKYWATCH", "Enter to start");
    let w = w.min(l.w - l.px(40.0));
    let intro = format!(
        "Every plane in the sky over {} and the world, live, with the weather, the night sky and \
         satellites, on a globe that turns into any map. It runs on free, open data: S shows the \
         settings, ? every key, and the credits name every source.",
        app.settings.home_name
    );
    let mut yy = y + l.px(80.0);
    for line in p.fonts.wrap(&intro, px, Weight::Regular, w - px * 2.4) {
        p.text(&line, x + px * 1.2, yy, px, Weight::Regular, c(TEXT));
        yy += px * 1.45;
    }
    yy += px * 0.8;
    let first: [(&str, &str); 10] = [
        (
            "Tab",
            "pick the next plane near the middle: its card tells its story",
        ),
        ("C  K", "ride behind it, or sit in its cockpit"),
        (
            "Click  W",
            "click anything for its card; W lists what is in the middle",
        ),
        ("O", "what is over the house now, today's log and records"),
        ("/", "find a flight, a registration, a type or an airport"),
        ("L", "turn on the weather, airspace, satellites and more"),
        ("T", "TV mode: SKYWATCH tours the sky on its own"),
        ("S", "your units, clock, text size and alerts"),
        ("Arrows  + -", "move and zoom; H brings you home"),
        ("Esc", "back out of anything"),
    ];
    for (k, d) in first {
        p.rect(
            x + px * 1.2,
            yy - px * 0.1,
            l.px(150.0),
            px * 1.35,
            px * 0.3,
            hex(0x2a3a55, 1.0),
        );
        p.text(k, x + px * 1.6, yy, px, Weight::Bold, c(TEXT));
        let d = p
            .fonts
            .fit(d, px, Weight::Regular, w - l.px(210.0) - px * 2.0);
        p.text(
            &d,
            x + px * 1.2 + l.px(170.0),
            yy,
            px,
            Weight::Regular,
            c(DIM),
        );
        yy += px * 1.6;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_well() {
        assert_eq!(thousands(1234567.0), "1,234,567");
        assert_eq!(thousands(999.0), "999");
        assert_eq!(ago(30.0), "30 s ago");
        assert_eq!(ago(600.0), "10 min ago");
    }

    /// A parked plane has no direction; one moving on the ground or flying
    /// gives its track over the ground.
    #[test]
    fn a_parked_plane_is_not_flying_anywhere() {
        let mut a = skyfeeds::aircraft::Aircraft {
            hex: 1,
            callsign: None,
            registration: None,
            type_code: None,
            type_name: None,
            pos: skyfeeds::geo::SAN_DIEGO,
            alt_baro: None,
            alt_geom: None,
            on_ground: true,
            speed: Some(0.0),
            track: Some(315.0),
            vertical_rate: None,
            squawk: None,
            category: None,
            emergency: None,
            flags: skyfeeds::aircraft::Flags::default(),
            seen: 0.0,
            origin: skyfeeds::aircraft::Origin::AdsbFi,
        };
        assert_eq!(track_words(&a, 315.0), None);
        a.speed = None;
        assert_eq!(track_words(&a, 315.0), None);
        a.speed = Some(8.0);
        assert_eq!(
            track_words(&a, 90.0).as_deref(),
            Some("90 degrees, moving east on the ground")
        );
        a.on_ground = false;
        a.speed = Some(200.0);
        assert_eq!(
            track_words(&a, 315.0).as_deref(),
            Some("315 degrees, flying north-west")
        );
    }
}
