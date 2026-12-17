//! The game: the map to choose where to set down, and walking there under
//! the real sky, on a clock that runs at real time unless moved.

mod accident;

use crate::chunks::{self, Builders, Eye, Node, Sun};
use crate::cockpit::{Cab, Instruments};
use crate::coords::{self, Coords};
use crate::explorer::Gait;
use crate::flight::Kind;
use crate::names::{Names, PLACES, VIEWS};
use crate::port;
use crate::render::{Renderer, View};
use crate::sky::{self, Clock};
use crate::spires::{Book, Cell, Lens, Photo, Print, Study};
use crate::stream::{Fetch, Stream, Work};
use crate::terrain::{Sampler, Store};
use crate::traverse::Traverse;
use crate::walker::{Intent, Walker};
use crate::yard::{Machine, Vehicle, Yard};
use antarctica_tiles::{Level, proj};
use glam::Vec3;
use gpu::{Paint, Painter, Rect, Surface, rgb};
use seed::num::smoothstep;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use window::{Button, Capture, Ctx, Game, Input, KeyCode, MouseButton};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// A place from the list.
    Place(usize),
    /// A view from the list ([`VIEWS`]).
    View(usize),
    /// A point on the map picture.
    Map,
    Hours(i32),
    Days(i32),
    Faster,
    Slower,
    Now,
    Walk,
    Port,
    NewExpedition,
    Traverse,
    Spires,
    Book,
    MapFromBook,
    Contacts,
    Pick(Cell),
    Launch(Study),
    Print(Study),
    Quit,
    /// The credits: where the land, rock and names come from, and their licences.
    Credits,
    /// The chosen latitude, or longitude, moved by so many minutes.
    Lat(i32),
    Lon(i32),
    /// Set down at the chosen coordinates.
    Go,
    /// The 32 m data fetched as the walker goes, or not ([`crate::stream`]).
    Streaming,
    /// The 32 m tiles kept on disk deleted.
    Forget,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Photo(Photo),
    Map,
    Book(Option<Study>),
    Walk,
}

impl Screen {
    fn in_scene(&self) -> bool {
        matches!(
            self,
            Self::Walk | Self::Photo(Photo::Finder(_) | Photo::Shutter(_))
        )
    }
}

struct Gfx {
    gpu: gpu::Gpu,
    surface: Surface,
    painter: Painter,
    renderer: work::Later<Result<Renderer, String>>,
    /// The map's picture, drawn on a thread of its own (a tenth of a second
    /// of work), until it is handed to the renderer.
    map: Option<work::Later<Vec<u8>>>,
}

pub struct App {
    store: Arc<Store>,
    names: Names,
    vehicle: Option<Vehicle>,
    yard: Yard,
    life: accident::Life,
    tracks: crate::tracks::Tracks,
    /// The field radio stays at the last successful map landing.
    base: glam::DVec2,
    head: glam::Vec2,
    /// The research stations and field camps, built as the walker nears them.
    stations: crate::stations::Stations,
    builders: Option<Builders>,
    gfx: Option<Gfx>,
    pub walker: Option<Walker>,
    traverse: Option<Traverse>,
    book: Book,
    pub screen: Screen,
    clock: Clock,
    ui: ui::Ui<Act>,
    times: gpu::Times,
    /// The light the land was last traced for, and its number.
    light: (u64, Sun),
    /// The map picture's rectangle on screen last frame.
    map_rect: Rect,
    /// The credit line on the map screen last frame.
    credit_rect: Rect,
    /// The credits' page open over the map, if they are open, and how many
    /// pages they took when last drawn.
    credits: Option<usize>,
    credit_count: usize,
    message: String,
    /// Seconds since the walker last moved (the line at the bottom fades).
    still: f32,
    /// Seconds the game has run.
    age: f32,
    /// Seconds since the walker was last set down or walking was taken up
    /// again (the controls are shown, and the pointer taken, from then).
    since_walk: f32,
    hide_instruments: bool,
    headlamp: bool,
    /// The gazetteer place the walker was set down at by name, and where.
    named: Option<(String, f64, f64)>,
    /// A scripted run: the passes are waited for.
    scripted: bool,
    /// Each frame waits for the land under the eye (a script's pictures).
    settle: bool,
    /// Don't show the provisional continental mesh intersecting the pier.
    arriving: bool,
    last_frame: std::time::Instant,
    /// Nodes drawn last frame, and nodes on the GPU.
    counts: (usize, usize),
    /// The air where the walker is, this frame.
    pub air: crate::weather::Air,
    /// Snow blown past the eye.
    drift: crate::spindrift::Spindrift,
    /// Where the eye was last frame (map metres and height), for the snow's motion.
    last_eye: Option<(f64, f64, f64)>,
    /// Seconds since the last frame was drawn.
    frame_dt: f32,
    /// The sound card (none in a scripted run), the wind and steps on it, and the music.
    out: Option<play::Out>,
    sounds: Option<crate::sound::Sounds>,
    music: Option<crate::sound::Score>,
    /// The ground around the walker as the wind and the music hear it, read
    /// where the walker was then and how long ago: the rock share and how
    /// open the land is (read only every 25 m or 2 s, not every frame).
    heard: Heard,
    gait: Gait,
    /// The coordinates chosen on the map screen to set down at.
    pub coords: Coords,
    /// Only missing or successfully loaded files may be replaced.
    coords_path: Option<PathBuf>,
    streaming_path: Option<PathBuf>,
    settings_warning: &'static str,
    /// Where the 32 m tiles come from (none: they are not fetched), whether
    /// they are (the setting), and the worker fetching them.
    fetch: Option<Arc<dyn Fetch>>,
    pub streaming: bool,
    stream: Option<Stream>,
    /// What it is doing, and how much its corner mark shows (0 to 1), with
    /// its words; whether a failure has been said (once until a tile comes).
    pub stream_work: Work,
    shown: f32,
    stream_text: (String, f32),
    failure_said: bool,
    /// The 32 m tiles' arrivals ([`Store::arrived_since`]) caught up with, and
    /// the bytes the kept ones take.
    seen: u64,
    pub cache_bytes: u64,
    /// Offset keeping the eye still when new terrain moves the feet,
    /// and the instant the corresponding meshes began to fade in.
    lift: (f64, Option<std::time::Instant>),
}

const LIGHT_STEP_DEG: f64 = 0.4;
/// How far from a gazetteer summit's point its top is looked for, metres
/// (the gazetteer gives older maps' positions, good to a kilometre or so).
const SUMMIT_REACH: f64 = 2000.0;

/// How far from a gazetteer place on the water its shore is looked for, metres.
const SHORE_REACH: f64 = 2000.0;
/// How far from an ice front's face a walker set down on it is moved to
/// stand, metres (the face is a few metres wide).
const FACE_REACH: f64 = 100.0;

/// Metres from a place set down at by name within which it keeps that name.
const NAMED_REACH: f64 = 2000.0;

/// The walking controls, as shown on entering a walk and on the map.
const CONTROLS: &str =
    "WASD walk   Shift run   E board   G skis   F camera   L lamp   M map   F1 HUD";

/// The files the chosen coordinates and the streaming setting are kept in.
const COORDINATES: &str = "coordinates.txt";
const STREAMING: &str = "streaming.txt";

/// Return a write destination only if the previous value is known.
fn setting<T>(path: PathBuf, value: &mut T, parse: fn(&str) -> Option<T>) -> Option<PathBuf> {
    match window::data::read_known(&path) {
        Ok(None) => (),
        Ok(Some(text)) => match parse(&text) {
            Some(saved) => *value = saved,
            None => {
                eprintln!("invalid setting in {}", path.display());
                return None;
            }
        },
        Err(e) => {
            eprintln!("cannot read {e}");
            return None;
        }
    }
    Some(path)
}

/// What the streaming is doing, in a few words.
fn stream_words(w: &Work) -> String {
    match w {
        Work::Idle => "idle".into(),
        Work::Fetching {
            done, of: Some(n), ..
        } if *n > 0 => {
            format!("32 m data {}%", done.saturating_mul(100) / n)
        }
        Work::Fetching { done, .. } => format!("32 m data {:.0} MB", *done as f64 / 1e6),
        Work::Baking { .. } => "32 m data, baking".into(),
        Work::Failed { .. } => "32 m data not fetched, trying later".into(),
    }
}

/// Bytes the 32 m tiles kept in `dir` take.
fn cached_bytes(dir: Option<&std::path::Path>) -> u64 {
    dir.map(|d| d.join(Level::Fine.dir()))
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

/// The map picture's side, pixels.
const MAP_SIZE: u32 = 1024;

/// The size of a text dot in pixels for a window `w` by `h`: one for each
/// 540 pixels high or 960 wide, whichever gives fewer (a tall narrow
/// window's side column has no more room than a 960-wide one's).
fn ui_dot(w: f32, h: f32) -> f32 {
    (h / 540.0).min(w / 960.0).round().max(1.0)
}

/// `text` at `x`, `y` in `ink`, a dark edge (of alpha `edge`) under the
/// letters so they read on white ice and snow.
fn edged(p: &mut Paint, x: f32, y: f32, text: &str, ink: gpu::Color, edge: f32) {
    p.text(x + p.dot, y + p.dot, text, rgb(0x0b1220).with_alpha(edge));
    p.text(x, y, text, ink);
}

/// Instrument tape on the glass. Keep the type on whole dots, including when
/// a long place name needs a smaller size than the other instruments.
fn tape(p: &mut Paint, x: f32, y: f32, text: &str, ink: gpu::Color, opacity: f32) {
    let dot = p.dot;
    let width = p.clip().w - 2.0 * x;
    let step = p.line_height();
    p.dot = dot.min((width * dot / p.text_width(text).max(dot)).floor().max(1.0));
    let pad = 3.0 * dot;
    p.rect(
        Rect::new(x - pad, y, p.text_width(text) + 2.0 * pad, step),
        rgb(0x081422).with_alpha(0.84 * opacity),
    );
    p.text(
        x,
        y + (step - p.line_height()) * 0.5,
        text,
        ink.with_alpha(opacity),
    );
    p.dot = dot;
}

fn theme() -> ui::Theme {
    ui::Theme {
        panel: rgb(0x0b1220).with_alpha(0.82),
        line: rgb(0x4a6080),
        text: rgb(0xe8f0ff),
        dim: rgb(0x8090a8),
        accent: rgb(0xffd27a),
    }
}

impl App {
    pub fn new(store: Arc<Store>, names: Names, clock: Clock, out: Option<play::Out>) -> App {
        App {
            stations: crate::stations::Stations::new(&names),
            store,
            names,
            builders: None,
            gfx: None,
            vehicle: None,
            yard: Yard::default(),
            life: Default::default(),
            tracks: Default::default(),
            base: glam::DVec2::ZERO,
            head: glam::Vec2::ZERO,
            walker: None,
            traverse: None,
            book: Book::default(),
            screen: Screen::Map,
            clock,
            ui: ui::Ui::new(theme()),
            times: gpu::Times::new(240),
            light: (
                0,
                Sun {
                    map: [0.0, 1.0],
                    elevation: -90.0,
                },
            ),
            map_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
            credit_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            credits: None,
            credit_count: 1,
            message: String::new(),
            still: 0.0,
            age: 0.0,
            since_walk: 0.0,
            hide_instruments: false,
            headlamp: false,
            named: None,
            scripted: false,
            settle: false,
            arriving: false,
            last_frame: std::time::Instant::now(),
            counts: (0, 0),
            air: crate::weather::Air::default(),
            drift: crate::spindrift::Spindrift::new(),
            last_eye: None,
            frame_dt: 0.0,
            out,
            sounds: None,
            music: None,
            heard: Heard::default(),
            gait: Gait::default(),
            coords: Coords::default(),
            coords_path: None,
            streaming_path: None,
            settings_warning: "",
            fetch: None,
            streaming: true,
            stream: None,
            stream_work: Work::Idle,
            shown: 0.0,
            stream_text: (String::new(), 0.0),
            failure_said: false,
            seen: 0,
            cache_bytes: 0,
            lift: Default::default(),
        }
    }

    /// Keeps the chosen coordinates in `dir` between runs, starting from
    /// those kept there last (none: they are not kept).
    pub fn keeping(mut self, dir: Option<std::path::PathBuf>) -> App {
        if let Some(dir) = dir {
            self.coords_path = setting(dir.join(COORDINATES), &mut self.coords, Coords::read);
            self.streaming_path =
                setting(
                    dir.join(STREAMING),
                    &mut self.streaming,
                    |text| match text.trim() {
                        "on" => Some(true),
                        "off" => Some(false),
                        _ => None,
                    },
                );
        } else if window::scripted() {
            // Scripts without a data folder explicitly opt in with --stream.
            return self;
        }
        if self.streaming_path.is_none() {
            self.streaming = false;
        }
        self.settings_warning = match (self.coords_path.is_some(), self.streaming_path.is_some()) {
            (true, true) => "",
            (false, true) => "Cannot load coordinates. Changes won't be saved.",
            (true, false) => "Cannot load download setting. Changes won't be saved.",
            (false, false) => "Cannot load settings. Changes won't be saved.",
        };
        self
    }

    /// Fetches the 32 m tiles the walker comes to from `fetch` (while the
    /// setting is on), into the store's [`Store::full_dir`].
    pub fn streaming(mut self, fetch: Arc<dyn Fetch>) -> App {
        self.fetch = Some(fetch);
        self.cache_bytes = cached_bytes(self.store.full_dir());
        self.restream();
        self
    }

    /// The worker started or stopped as the setting says.
    fn restream(&mut self) {
        self.stream = None;
        self.stream_work = Work::Idle;
        self.shown = 0.0;
        // A vehicle and its parked contact patch must see the same terrain
        // for the entire trip. Do not overwrite the saved preference.
        if !self.streaming || self.traverse.is_some() || self.yard.dispatched {
            return;
        }
        let Some(fetch) = self.fetch.clone() else {
            return;
        };
        let data = self.store.dir().to_path_buf();
        match Stream::start(self.store.clone(), fetch, move || {
            crate::stream::Tools::open(&data)
        }) {
            Ok(s) => self.stream = Some(s),
            Err(e) => self.message = format!("The 32 m data cannot be fetched: {e}"),
        }
    }

    /// The 32 m data fetched as the walker goes, or not (kept).
    fn set_streaming(&mut self, on: bool) {
        self.streaming = on;
        Self::keep(
            self.streaming_path.as_deref(),
            if on { "on\n" } else { "off\n" },
            &mut self.message,
        );
        self.restream();
    }

    fn keep(path: Option<&Path>, text: &str, message: &mut String) {
        if let Some(p) = path
            && let Err(e) = window::data::write_whole(p, text.as_bytes())
        {
            *message = format!("{} could not be kept: {e}", p.display());
        }
    }

    /// Deletes the 32 m tiles kept on disk (fetched, or seeded), and their
    /// records; the land there is 500 m again until they are fetched again.
    fn forget_cache(&mut self) {
        self.stream = None;
        // (A tile the worker is still making is not published after this.)
        let dir = self.store.full_dir().map(std::path::Path::to_path_buf);
        self.store.forget_full(|| {
            if let Some(d) = dir {
                let tiles = d.join(Level::Fine.dir());
                for e in std::fs::read_dir(&tiles).into_iter().flatten().flatten() {
                    let _ = std::fs::remove_file(e.path());
                }
                for f in [crate::stream::MANIFEST, "none.txt"] {
                    let _ = std::fs::remove_file(d.join(f));
                }
            }
        });
        self.cache_bytes = cached_bytes(self.store.full_dir());
        self.restream();
    }

    /// Each frame: the tiles where the walker is going wanted, what the
    /// worker is doing shown, and the eye eased onto ground new data moved.
    fn stream_tick(&mut self, dt: f32) {
        if let (Some(st), Some(w)) = (&self.stream, self.walker) {
            let yaw = f64::from(w.yaw());
            st.want(&self.store, w.x(), w.y(), Some((yaw.sin(), yaw.cos())));
        }
        if let Some(st) = &self.stream {
            self.stream_work = st.work();
        }
        let failed = matches!(self.stream_work, Work::Failed { .. });
        // A failure is said once (for a few seconds), until a tile comes.
        if failed && !self.failure_said {
            self.failure_said = true;
            self.stream_text = (stream_words(&self.stream_work), 0.0);
        }
        let busy = matches!(
            self.stream_work,
            Work::Fetching { .. } | Work::Baking { .. }
        );
        if busy {
            self.stream_text = (stream_words(&self.stream_work), 0.0);
        } else {
            self.stream_text.1 += dt;
        }
        let want = if busy || (failed && self.stream_text.1 < 5.0) {
            1.0
        } else {
            0.0
        };
        self.shown += (want - self.shown) * (dt * 3.0).min(1.0);
        let (new, generation) = self.store.arrived_since(self.seen);
        if !new.is_empty() {
            // Rebase grounded feet here, not in the next movement step:
            // there is no such step while composing or reviewing a print.
            // Cancel precisely that change at the eye until the mesh fades.
            let offset = self.lift_at(std::time::Instant::now());
            if self.traverse.is_none()
                && self.vehicle.is_none()
                && let Some(w) = self.walker.as_mut().filter(|w| w.on.grounded)
            {
                let mut ground = crate::stations::Built {
                    land: &mut Sampler::new(&self.store),
                    stations: &self.stations,
                };
                let floor =
                    crate::terrain::Land::ground(&mut ground, w.x(), w.y(), crate::walker::FOOTING);
                let rise = f64::from(floor.h) - w.h();
                if !floor.sea && rise != 0. {
                    w.on.pos.y += rise;
                    w.on.before.y += rise;
                    self.lift = (offset - rise, None);
                }
            }
            self.seen = generation;
            self.failure_said = false;
            self.cache_bytes = cached_bytes(self.store.full_dir());
        }
    }

    fn lift_at(&self, at: std::time::Instant) -> f64 {
        self.lift.0 * f64::from(1. - crate::render::fade(self.lift.1, at))
    }

    /// A click on the map picture at `at` (pixels): its point is chosen and
    /// set down at.
    fn click_map(&mut self, at: (f32, f32)) {
        let r = self.map_rect;
        let (u, v) = ((at.0 - r.x) / r.w, (at.1 - r.y) / r.h);
        let (x, y) = crate::mapview::at(f64::from(u), f64::from(v));
        let (lat, lon) = proj::to_geo(x, y);
        // The map's corners lie north of the coordinates' 60 S: refused, not
        // moved to 60 S.
        if lat > f64::from(coords::NORTHMOST) / 60.0 {
            self.message = "That is beyond the map's data. Choose a point on the continent.".into();
            return;
        }
        self.choose(Coords::of(lat, lon));
        self.set_down(x, y);
    }

    /// Sets down at the chosen coordinates, as `--spot` does.
    fn go(&mut self) {
        let (x, y) = self.coords.map();
        self.set_down(x, y);
    }

    /// Where on screen the marker of the chosen coordinates is drawn: on
    /// the map, at its edge where they lie past it (toward 60 S the map's
    /// square cuts the circle of latitude).
    fn marker(&self) -> (f32, f32) {
        let (x, y) = self.coords.map();
        let (u, v) = crate::mapview::place(x, y);
        let r = self.map_rect;
        (
            r.x + u.clamp(0.0, 1.0) as f32 * r.w,
            r.y + v.clamp(0.0, 1.0) as f32 * r.h,
        )
    }

    /// The coordinates to set down at are now `c` (and kept).
    fn choose(&mut self, c: Coords) {
        self.coords = c;
        Self::keep(self.coords_path.as_deref(), &c.line(), &mut self.message);
    }

    /// A scripted run; with `settle`, each frame waits for the land under the
    /// eye (a script's pictures show the place, not half of it).
    pub fn scripted(mut self, settle: bool) -> App {
        self.scripted = true;
        self.settle = settle;
        self
    }

    /// The highest ground within `reach` metres of `x`, `y` (a gazetteer's
    /// summit is a point from older maps; the data's top is near it).
    fn highest_near(&self, x: f64, y: f64, reach: f64) -> (f64, f64) {
        let mut s = Sampler::new(&self.store);
        let mut best = (f32::MIN, x, y);
        let n = 60;
        for j in -n..=n {
            for i in -n..=n {
                let (px, py) = (
                    x + reach * f64::from(i) / f64::from(n),
                    y + reach * f64::from(j) / f64::from(n),
                );
                if (px - x).hypot(py - y) > reach {
                    continue;
                }
                let h = s.data(px, py, Level::Fine).h;
                if h > best.0 {
                    best = (h, px, py);
                }
            }
        }
        (best.1, best.2)
    }

    /// The nearest point to `x`, `y` within `reach` metres the walker can
    /// stand on (a gazetteer's cape or bay may lie just off the shore; an
    /// ice front's face is no place to stand), or the point itself if there
    /// is none.
    fn land_near(&self, x: f64, y: f64, reach: f64) -> (f64, f64) {
        let mut s = Sampler::new(&self.store);
        if crate::walker::stands(&mut s, x, y) {
            return (x, y);
        }
        let step = 25.0;
        let n = (reach / step) as i32;
        let mut best: Option<(f64, f64, f64)> = None;
        for j in -n..=n {
            for i in -n..=n {
                let (px, py) = (x + f64::from(i) * step, y + f64::from(j) * step);
                let d = (px - x).hypot(py - y);
                if d > reach || best.is_some_and(|b| b.0 <= d) {
                    continue;
                }
                if crate::walker::stands(&mut s, px, py) {
                    best = Some((d, px, py));
                }
            }
        }
        best.map_or((x, y), |b| (b.1, b.2))
    }

    /// Begins standing at the gazetteer's place `n` (on a summit's top);
    /// while the walker stays near, the place is called by that name.
    pub fn start_at(&mut self, n: &crate::names::Name) {
        let (x, y) = if crate::names::is_summit(&n.kind) {
            self.highest_near(n.x, n.y, SUMMIT_REACH)
        } else {
            self.land_near(n.x, n.y, SHORE_REACH)
        };
        self.set_down(x, y);
        if self.walker.is_some() {
            self.named = Some((n.name.clone(), x, y));
        }
    }

    /// Sets down at view `v`: where it says to stand, facing its point, at
    /// its hour of the day (on the clock's day).
    pub fn look_from(&mut self, v: &crate::names::View) {
        let (tx, ty) = proj::to_map(v.at.0, v.at.1);
        let (xn, yn) = proj::north(tx, ty);
        let b = v.bearing.to_radians();
        // The compass bearing turned from north toward east.
        let (dx, dy) = (xn * b.cos() + yn * b.sin(), yn * b.cos() - xn * b.sin());
        let (x, y) = (tx + dx * v.off, ty + dy * v.off);
        // Local sun time runs a day's hour ahead for each 15 degrees east.
        let t = self.clock.time();
        let day = (t / 86400.0).floor() * 86400.0;
        let want = day + ((v.hour - v.at.1 / 15.0).rem_euclid(24.0)) * 3600.0;
        self.clock.shift(want - t);
        self.set_down(x, y);
        if let Some(w) = &mut self.walker {
            // Facing the point (yaw clockwise from map north, +y).
            w.set_yaw(((tx - w.x()).atan2(ty - w.y()) as f32).rem_euclid(std::f32::consts::TAU));
            self.named = Some((v.label.into(), x, y));
        }
    }

    /// Begins standing at `x`, `y` (map metres) instead of on the map; on
    /// water the map says so instead.
    pub fn set_down(&mut self, x: f64, y: f64) {
        self.named = None;
        let mut s = Sampler::new(&self.store);
        // Not inside a building: a place at a station (the Pole) sets you
        // down on the nearest clear ground, walking out in a widening spiral.
        self.stations.build_near(&mut s, x, y);
        let (x, y) = if s.ground(x, y, crate::walker::FOOTING).sea {
            (x, y)
        } else {
            self.land_near(x, y, FACE_REACH)
        };
        let Some((x, y)) = (0..400)
            .map(|k| {
                let (r, a) = (f64::from(k) * 1.5, f64::from(k) * 0.7);
                (x + r * a.cos(), y + r * a.sin())
            })
            .find(|&(px, py)| {
                !self
                    .stations
                    .near(px, py, 8.0)
                    .any(|b| b.covers(px, py, 2.0 * crate::walker::FOOTING))
                    && (px == x && py == y || crate::walker::stands(&mut s, px, py))
            })
        else {
            self.message = "No clear ground here. Choose another point.".into();
            return;
        };
        // Face the way the land falls, so the first view looks out over it.
        let mut g = |dx: f64, dy: f64| f64::from(s.data(x + dx, y + dy, Level::Coarse).h);
        let d = 2000.0;
        let (gx, gy) = (g(d, 0.0) - g(-d, 0.0), g(0.0, d) - g(0.0, -d));
        let yaw = if gx.hypot(gy) > 1.0 {
            (-gx).atan2(-gy) as f32
        } else {
            0.0
        };
        // Water is judged where the feet would stand (the walker's own ground).
        let Some(w) = Walker::set_down(&mut s, x, y, yaw) else {
            let shown = crate::mapview::SHOWN;
            self.message = if x.abs() > shown || y.abs() > shown {
                "That is beyond the map's data. Choose a point on the continent.".into()
            } else {
                "That is open sea. Choose land or ice.".into()
            };
            return;
        };
        self.base = glam::dvec2(w.x(), w.y());
        self.tracks = Default::default();
        self.arriving = self.stations.port.is_some() && port::near(w.x(), w.y(), 500.);
        if self.arriving {
            self.tracks.apron();
        }
        if self.traverse.take().is_some() {
            self.restream();
        }
        self.head = glam::Vec2::ZERO;
        self.walker = Some(w);
        self.lift = Default::default();
        self.gait = Gait::default();
        self.enter_walk();
        self.message.clear();
        self.still = 0.0;
    }

    pub fn traverse(&mut self) {
        // A clear summer evening unless the player chose a time.
        if self.clock.is_now() {
            self.clock = Clock::at(sky::unix_of(1964, 12, 9, 18, 0), sky::wall());
        }
        let p = crate::traverse::START;
        self.set_down(p.x, p.y);
        if let Some(w) = &mut self.walker
            && w.x() == p.x
            && w.y() == p.y
        {
            self.traverse = Traverse::survey(w, &mut Sampler::new(&self.store), &self.stations);
            self.restream();
        }
        if self.traverse.is_none() {
            self.screen = Screen::Map;
            self.message = "The snowcat needs a clear start on the Ulvetanna survey line.".into();
        }
    }

    pub fn spires(&mut self) {
        self.traverse();
        self.pack_camera();
    }

    fn launch(&mut self, study: Study) {
        self.clock = Clock::at(study.brief().departure, sky::wall());
        self.hide_instruments = false;
        if study == Study::Spires {
            self.spires();
            return;
        }
        let p = study.brief().launch;
        self.screen = Screen::Map;
        self.set_down(p.x, p.y);
        if self.screen == Screen::Walk
            && let Some(w) = &mut self.walker
        {
            self.traverse =
                Traverse::field(study, w, &mut Sampler::new(&self.store), &self.stations);
            self.restream();
            if self.traverse.is_none() {
                self.screen = Screen::Map;
                self.message = "No safe camera drop-off here.".into();
            }
        }
    }

    fn pack_camera(&mut self) {
        if let (Some(t), Some(w)) = (&mut self.traverse, self.walker) {
            t.pack_camera(w, &mut Sampler::new(&self.store));
        }
    }

    /// The only fleet reset, used at startup and on explicit new expedition.
    pub fn outfit(&mut self) -> Result<(), String> {
        let mut s = Sampler::new(&self.store);
        let mut stations = crate::stations::Stations::new(&self.names);
        stations.build_near(&mut s, port::ORIGIN.x, port::ORIGIN.y);
        stations.port = Some(port::Port::build(&mut s));
        let yard = Yard::stock(&mut s, &mut stations)?;
        self.stations = stations;
        self.yard = yard;
        self.life = Default::default();
        self.vehicle = None;
        self.traverse = None;
        self.restream();
        Ok(())
    }

    pub fn port(&mut self, dawn: bool) {
        if dawn {
            self.clock = Clock::at(port::departure(), sky::wall());
        }
        let p = port::map(0., 26.);
        self.set_down(p.x, p.y);
        if let Some(w) = &mut self.walker {
            w.set_yaw(0.);
            w.pitch = 0.015;
            self.hide_instruments = false;
            self.headlamp = false;
        }
        self.air_here();
    }

    fn change_seat(&mut self) {
        self.gait = Gait::default();
        self.head = glam::Vec2::ZERO;
        self.tracks.break_line();
        self.last_eye = None;
        self.message.clear();
        self.enter_walk();
    }

    fn board(&mut self) {
        let Some(w) = &mut self.walker else { return };
        if let Some(m) = self
            .yard
            .board(w, &mut Sampler::new(&self.store), &mut self.stations)
        {
            match m {
                Machine::Motor(v) => self.vehicle = Some(v),
                Machine::Tractor(t) => self.traverse = Some(*t),
            }
            self.change_seat();
            self.restream();
        }
    }

    fn leave(&mut self) -> bool {
        let Some(w) = &mut self.walker else {
            return false;
        };
        let mut s = Sampler::new(&self.store);
        let m = if let Some(v) = self.vehicle {
            let Some((m, outside)) = v.park(&mut s, &self.stations) else {
                return false;
            };
            *w = outside;
            self.vehicle = None;
            m
        } else if let Some(t) = self.traverse.as_mut().filter(|t| t.roaming() && t.aboard)
            && t.board_or_leave(w, &mut s, &self.stations)
            && let Some(trip) = self.traverse.take()
        {
            Machine::Tractor(Box::new(trip))
        } else {
            return false;
        };
        self.yard.park(m, &mut self.stations);
        self.change_seat();
        true
    }

    fn air_here(&mut self) {
        if let Some(w) = self.walker {
            let mut s = Sampler::new(&self.store);
            let t = self.clock.time();
            let (lat, lon) = proj::to_geo(w.x(), w.y());
            let sun = sky::sun(t, lat, lon).elevation;
            self.air = crate::weather::air(&mut s, w.x(), w.y(), w.h(), t, sun);
        }
    }

    fn step_camera_clock(&mut self, input: &Input) {
        if input.key_pressed(KeyCode::KeyJ) {
            self.clock.shift(-300.);
        }
        if input.key_pressed(KeyCode::KeyK) {
            self.clock.shift(300.);
        }
    }

    fn aboard(&self) -> bool {
        self.traverse.as_ref().is_some_and(|t| t.aboard)
    }

    fn inside(&self) -> bool {
        self.traverse
            .as_ref()
            .zip(self.walker)
            .is_some_and(|(t, w)| t.inside(w))
    }

    fn act(&mut self, ctx: &mut Ctx, a: Act, at: (f32, f32)) {
        // A map click is a transfer on foot. It never packs a vehicle or
        // abandons a pilot in flight; starting over is a separate action.
        if matches!(
            a,
            Act::View(_)
                | Act::Place(_)
                | Act::Map
                | Act::Go
                | Act::Port
                | Act::Traverse
                | Act::Spires
                | Act::Launch(_)
        ) && (self.vehicle.is_some() || self.aboard())
        {
            self.screen = Screen::Map;
            self.message = "Park and step out first. N starts a new expedition.".into();
            return;
        }
        match a {
            Act::Port => self.port(false),
            Act::NewExpedition => match self.outfit() {
                Ok(()) => self.port(true),
                Err(e) => self.message = e,
            },
            Act::View(i) => {
                if let Some(v) = VIEWS.get(i) {
                    self.look_from(v);
                }
            }
            Act::Place(i) => {
                if let Some(n) = PLACES.get(i).and_then(|(_, name)| self.names.named(name)) {
                    let n = n.clone();
                    self.choose(Coords::of(n.lat, n.lon));
                    self.start_at(&n);
                } else {
                    self.message = "That place is not in the gazetteer.".into();
                }
            }
            Act::Map => self.click_map(at),
            Act::Traverse | Act::Spires => {
                self.clock = Clock::at(sky::unix_of(1964, 12, 9, 18, 0), sky::wall());
                if a == Act::Traverse {
                    self.traverse();
                } else {
                    self.spires();
                }
            }
            Act::Book => self.screen = Screen::Book(None),
            Act::MapFromBook => self.screen = Screen::Map,
            Act::Contacts => self.screen = Screen::Photo(Photo::Sheet(None)),
            Act::Pick(cell) => {
                if let Screen::Photo(Photo::Sheet(ref pending)) = self.screen
                    && let Some(page) = self.book.pick(cell, pending.as_ref())
                {
                    self.screen = Screen::Photo(page);
                }
            }
            Act::Launch(study) => self.launch(study),
            Act::Print(study) => self.screen = Screen::Book(Some(study)),
            Act::Lat(m) => self.choose(self.coords.lat_by(m)),
            Act::Lon(m) => self.choose(self.coords.lon_by(m)),
            Act::Go => self.go(),
            Act::Streaming => self.set_streaming(!self.streaming),
            Act::Forget => self.forget_cache(),
            Act::Hours(n) => self.clock.shift(f64::from(n) * 3600.0),
            Act::Days(n) => self.clock.shift(f64::from(n) * 86400.0),
            Act::Faster => self.clock.rate = (self.clock.rate * 10.0).min(10_000.0),
            Act::Slower => self.clock.rate = (self.clock.rate / 10.0).max(1.0),
            Act::Now => self.clock = Clock::at(sky::unix_of(1964, 12, 9, 18, 0), sky::wall()),
            Act::Walk => {
                if self.walker.is_some() {
                    self.enter_walk();
                }
            }
            Act::Quit => ctx.exit(),
            // Open on the first page, a click turns to the next, the last closes.
            Act::Credits => {
                self.credits = match self.credits {
                    None => Some(0),
                    Some(k) if k + 1 < self.credit_count => Some(k + 1),
                    Some(_) => None,
                }
            }
        }
    }

    /// Where the walker is (or the pole, before setting down).
    fn here(&self) -> (f64, f64) {
        self.walker.map(|w| (w.x(), w.y())).unwrap_or((0.0, 0.0))
    }

    /// The key light now: the sun, or the moon while the sun is well down.
    fn key_light(&self) -> (sky::Place, Vec3, bool) {
        let (x, y) = self.here();
        let (lat, lon) = proj::to_geo(x, y);
        let t = self.clock.time();
        let s = sky::sun(t, lat, lon);
        if s.elevation > -4.0 {
            let c = sun_color(s.elevation);
            return (s, c, true);
        }
        let (m, lit) = sky::moon(t, lat, lon);
        let c = Vec3::new(0.10, 0.12, 0.17)
            * (0.15 + 0.85 * lit as f32)
            * smoothstep(-1.0, 4.0, m.elevation as f32);
        (m, c, false)
    }

    /// The light's direction on the map at `x`, `y`.
    fn map_dir(p: sky::Place, x: f64, y: f64) -> [f64; 2] {
        let v = sky::vector(p);
        let (nx, ny) = proj::north(x, y);
        let (ex, ey) = (ny, -nx);
        let m = [v[0] * ex + v[1] * nx, v[0] * ey + v[1] * ny];
        let l = m[0].hypot(m[1]).max(1e-9);
        [m[0] / l, m[1] / l]
    }

    fn eye(&self) -> Eye {
        let (x, y) = self.here();
        let above = self
            .walker
            .map(|w| {
                crate::walker::EYE
                    + (w.h() - f64::from(Sampler::new(&self.store).ground(x, y, 3.125).h)).max(0.0)
            })
            .unwrap_or(2_000_000.0);
        Eye {
            x,
            y,
            above,
            // Land the air hides (fog past 99.7 %) is not drawn or built.
            reach: (f64::from(self.air.sight) * 6.0).clamp(2000.0, chunks::REACH),
        }
    }

    /// The light the land should be traced for: renumbered when it moves.
    fn update_light(&mut self) {
        let (p, _, _) = self.key_light();
        let (x, y) = self.here();
        let sun = Sun {
            map: App::map_dir(p, x, y),
            elevation: p.elevation,
        };
        let old = self.light.1;
        let turned = (old.map[0] * sun.map[0] + old.map[1] * sun.map[1])
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
            * p.elevation.to_radians().cos().max(0.2);
        if self.light.0 == 0
            || turned > LIGHT_STEP_DEG
            || (old.elevation - sun.elevation).abs() > LIGHT_STEP_DEG
        {
            self.light = (self.light.0 + 1, sun);
        }
    }

    fn place_name(&self) -> String {
        let (x, y) = self.here();
        // The place chosen by name, while the walker is still there.
        if let Some((name, nx, ny)) = &self.named
            && (nx - x).hypot(ny - y) < NAMED_REACH
        {
            return name.clone();
        }
        if port::near(x, y, 800.) {
            return "Hook Anchorage".into();
        }
        match self.names.nearest(x, y, 25_000.0) {
            Some((n, d)) if d < 1500.0 => n.name.clone(),
            Some((n, d)) => format!("{:.0} km from {}", d / 1000.0, n.name),
            None => "the ice".into(),
        }
    }

    fn line(&self) -> String {
        let (x, y) = self.here();
        let (lat, lon) = proj::to_geo(x, y);
        let t = self.clock.time();
        let (yy, mo, d, h, mi) = sky::calendar(t);
        let solar = sky::solar_hours(t, lon);
        let s = sky::sun(t, lat, lon);
        let height = self.walker.map(|w| w.h()).unwrap_or(0.0);
        let rate = if self.clock.rate > 1.0 {
            format!("  x{:.0}", self.clock.rate)
        } else {
            String::new()
        };
        format!(
            "{}   {:.3} S {:.3} {}   {:.0} m   {yy}-{mo:02}-{d:02} {h:02}:{mi:02} UTC, {:02}:{:02} sun time   sun {:+.1} deg{rate}",
            self.place_name(),
            -lat,
            lon.abs(),
            if lon >= 0.0 { "E" } else { "W" },
            height,
            solar.floor() as u32,
            ((solar.fract()) * 60.0) as u32,
            s.elevation
        )
    }

    /// Clockwise from the vehicle nose, not the direction of the pilot's gaze.
    /// Within the camp the bearing is meaningless, particularly straight overhead.
    fn home(&self, w: Walker, yaw: f32) -> Option<f32> {
        let d = self.base - glam::dvec2(w.x(), w.y());
        (d.length() * chunks::scale_at(w.x(), w.y()) > 10.).then(|| d.x.atan2(d.y) as f32 - yaw)
    }

    fn cab(&self) -> Option<(Cab, Instruments)> {
        let w = self.walker?;
        match &self.vehicle {
            Some(Vehicle::Flight(f)) => Some((
                f.kind.cab(),
                Instruments {
                    home: self.home(w, f.yaw),
                    speed: f.indicated(),
                    ground_speed: f.speed() as f32,
                    trim: f.trim,
                    altitude: f.h as f32,
                    vertical: f.vertical,
                    throttle: f.throttle,
                    yaw: f.yaw,
                    pitch: f.pitch,
                    roll: f.roll,
                    steer: f.stick.x,
                    pull: f.stick.y,
                    rpm: f.motor().revs,
                    ..Default::default()
                },
            )),
            Some(Vehicle::Rover(r)) => Some((
                Cab::Rover,
                Instruments {
                    speed: r.along(),
                    vertical: r.vertical(),
                    altitude: w.h() as f32,
                    home: self.home(w, r.yaw),
                    throttle: r.throttle,
                    yaw: r.yaw,
                    pitch: r.pitch,
                    roll: r.roll,
                    steer: r.steer,
                    rpm: r.motor().revs,
                    gear: r.gear(),
                    slip: r.slip(),
                    ..Default::default()
                },
            )),
            None => self
                .traverse
                .as_ref()
                .filter(|t| t.aboard)
                .map(|t| (Cab::Cat, t.instruments())),
        }
    }

    fn view(&self) -> View {
        let (x, y) = self.here();
        let w = self.walker;
        let (p, color, _) = self.key_light();
        // The way to a light in the sky, as the land is drawn (x east, y up, z south).
        let drawing = |p: sky::Place| {
            let d = App::map_dir(p, x, y);
            let e = p.elevation.to_radians();
            Vec3::new(
                (d[0] * e.cos()) as f32,
                e.sin() as f32,
                (-d[1] * e.cos()) as f32,
            )
        };
        let sun = drawing(p);
        let (lat, lon) = proj::to_geo(x, y);
        let sun_up = sky::sun(self.clock.time(), lat, lon).elevation as f32;
        let (mut zenith, mut horizon) = sky_colors(sun_up);
        // Drifting snow: the sky goes to the snow's own grey-white, lit by what light there is.
        let a = self.air;
        let white = Vec3::splat(0.55 + 0.35 * smoothstep(-6.0, 10.0, sun_up))
            * Vec3::new(0.92, 0.95, 1.0)
            * (0.08 + 0.92 * smoothstep(-10.0, 2.0, sun_up));
        let veil = a.drift.powf(0.7);
        zenith = zenith.lerp(white, veil);
        horizon = horizon.lerp(white, veil);
        let color = color * (1.0 - 0.75 * veil);
        let wind = [a.wind[0] as f32, -a.wind[1] as f32];
        let t = self.clock.time();
        let (moon, lit) = sky::moon(t, lat, lon);
        let (glow, band, toward) = sky::aurora(t, lat, lon, f64::from(sun_up));
        let way = drawing(sky::Place {
            elevation: 0.0,
            azimuth: toward,
        });
        // Drifting snow hides the sky's lights too.
        let clear = 1.0 - veil;
        let (eye, axes, lamp) = if let Some((cab, i)) = self.cab() {
            let axes = glam::Mat3::from_rotation_y(-i.yaw)
                * glam::Mat3::from_rotation_x(i.pitch)
                * glam::Mat3::from_rotation_z(-i.roll);
            let eye = match &self.vehicle {
                Some(Vehicle::Flight(f)) => f.h,
                _ => w.map_or(0., |w| w.h()) + if cab == Cab::Cat { 2.14 } else { 1.58 },
            };
            // Dipped driving lamps and a steeper landing light. Their
            // aim follows the hull, never the pilot's head.
            let dip: f32 = match cab {
                Cab::Cat | Cab::Rover => 0.11,
                Cab::Plane => 0.20,
                Cab::Heli => 0.48,
            };
            let beam = axes * Vec3::new(0., -dip.sin(), -dip.cos());
            (
                eye,
                axes * glam::Mat3::from_rotation_y(-self.head.x)
                    * glam::Mat3::from_rotation_x(self.head.y - 0.10),
                beam.extend(1. - smoothstep(-6., 1., sun_up)),
            )
        } else {
            let yaw = w.map_or(0., |w| w.yaw());
            let pitch = w.map_or(0., |w| w.pitch);
            let roll = w.filter(|w| w.skis).map_or(0., |w| w.ski.roll());
            let axes = glam::Mat3::from_rotation_y(-yaw)
                * glam::Mat3::from_rotation_x(pitch)
                * glam::Mat3::from_rotation_z(-roll);
            // Aim just below eye level to pick out the next few strides.
            let lamp = if self.headlamp && w.is_some() {
                (axes * Vec3::new(0., -0.15, -1.).normalize()).extend(0.42)
            } else {
                glam::Vec4::ZERO
            };
            (w.map_or(3000., |w| w.eye()), axes, lamp)
        };
        let axes = axes * glam::Mat3::from_rotation_z(-self.life.roll());
        let sampled = std::time::Instant::now();
        let h = eye + self.lift_at(sampled);
        View {
            sampled,
            x,
            y,
            h,
            shelters: self.yard.shelters(x, y, self.stations.port.as_ref()),
            pier: self
                .stations
                .port
                .as_ref()
                .map_or([0.; 4], |p| p.pier_from(x, y, h)),
            tractor: self
                .traverse
                .as_ref()
                .or_else(|| self.yard.cat())
                .map_or([0.; 4], |trip| trip.parked(x, y)),
            hut: self
                .traverse
                .as_ref()
                .map_or(glam::Vec4::ZERO, |trip| trip.room(x, y, h)),
            axes,
            lamp,
            fov: 70f32.to_radians(),
            sun,
            sun_disc: drawing(sky::sun(t, lat, lon)),
            sun_disc_elevation: sun_up,
            sun_elevation: p.elevation as f32,
            sun_color: color,
            zenith,
            horizon,
            wind,
            haze: a.sight,
            moon: drawing(moon),
            moon_lit: lit as f32 * clear,
            aurora: [glow as f32 * clear, band.to_radians() as f32, way.x, way.z],
            time: t.rem_euclid(100_000.0) as f32,
            above: self.eye().above as f32,
            contact: Default::default(),
        }
    }

    fn draw_ui(&mut self, small: &mut Paint, big: &mut Paint, w: f32, h: f32) {
        self.ui.begin();
        let t = theme();
        // Margins as the text is scaled: by the height a 16:9 window of this
        // width would have, where this one is taller.
        let pad = (h.min(w * 9.0 / 16.0) * 0.02).round();
        if matches!(
            self.screen,
            Screen::Walk | Screen::Book(Some(_)) | Screen::Photo(_)
        ) {
            small.dot = (w / 540.0).min(h / 300.0).round().max(1.);
        }
        match self.screen {
            Screen::Photo(ref page) => page.draw(
                small,
                &self.book,
                &mut self.ui,
                self.walker,
                self.clock.time(),
            ),
            Screen::Book(open) => self.book.draw(small, &mut self.ui, open),
            Screen::Map => {
                // The map at most 54 % of the width (all of a 960x540 window's
                // height), so a tall window's side column is no narrower.
                let side = (h - 2.0 * pad).min(w * 0.54);
                self.map_rect = Rect::new(pad, pad, side, side);
                self.ui.area(self.map_rect, Act::Map);
                // Names of the places (a name that would cover one already
                // written is left out; its dot stays), and where the walker is.
                let mut written: Vec<Rect> = Vec::new();
                let spots: Vec<(&str, f64, f64)> = PLACES
                    .iter()
                    .filter_map(|(label, name)| self.names.named(name).map(|n| (*label, n.x, n.y)))
                    .chain(VIEWS.iter().map(|v| {
                        let (x, y) = proj::to_map(v.at.0, v.at.1);
                        (v.label, x, y)
                    }))
                    .collect();
                for (label, x, y) in spots {
                    let (u, v) = crate::mapview::place(x, y);
                    let (px, py) = (pad + u as f32 * side, pad + v as f32 * side);
                    small.disc((px, py), small.dot * 2.0, t.accent);
                    let short = label.split([':', '(']).next().unwrap_or(label).trim_end();
                    let r = Rect::new(
                        px + small.dot * 4.0,
                        py - small.line_height() / 2.0,
                        small.text_width(short),
                        small.line_height(),
                    );
                    let overlaps = |o: &Rect| {
                        r.x < o.right() && o.x < r.right() && r.y < o.bottom() && o.y < r.bottom()
                    };
                    if written.iter().any(overlaps) {
                        continue;
                    }
                    written.push(r);
                    edged(small, r.x, r.y, short, t.text, 0.85);
                }
                // The chosen coordinates: a cross in a ring.
                {
                    let c = self.marker();
                    let (r, d) = (small.dot * 5.0, small.dot);
                    for (a, b) in [((-r, 0.0), (r, 0.0)), ((0.0, -r), (0.0, r))] {
                        small.line((c.0 + a.0, c.1 + a.1), (c.0 + b.0, c.1 + b.1), d, t.accent);
                    }
                    small.arc(
                        c,
                        r * 0.6,
                        r * 0.6 + d,
                        0.0,
                        std::f32::consts::TAU,
                        t.accent,
                    );
                }
                if let Some(wk) = self.walker {
                    let (u, v) = crate::mapview::place(wk.x(), wk.y());
                    let c = (pad + u as f32 * side, pad + v as f32 * side);
                    small.arc(
                        c,
                        small.dot * 4.0,
                        small.dot * 5.5,
                        0.0,
                        std::f32::consts::TAU,
                        rgb(0xff6040),
                    );
                }
                // The side: the title, the places, the clock.
                let x0 = pad * 2.0 + side;
                let col = Rect::new(x0, pad, (w - x0 - pad).max(10.0), h - 2.0 * pad);
                let mut r = col;
                let title = r.take_top(big.line_height() * 1.6);
                let tab = title.w * 0.32;
                self.ui.label(
                    big,
                    Rect {
                        w: title.w - tab - 4.,
                        ..title
                    },
                    "ANTARCTICA 64",
                    t.text,
                    ui::Align::Left,
                );
                self.ui.button(
                    small,
                    Rect::new(
                        title.right() - tab,
                        title.y + title.h * 0.21,
                        tab,
                        title.h * 0.58,
                    ),
                    "B  Fieldbook",
                    true,
                    Act::Book,
                );
                let sub = r.take_top(small.line_height() * 3.8);
                self.ui.label(
                    small,
                    sub,
                    "Click to explore on foot. Parked vehicles stay put. F contact sheet. M resume. N starts over with a fresh fleet.",
                    t.dim,
                    ui::Align::Left,
                );
                // What sits under the places, from the bottom up: the credit
                // line, room for a message, the buttons and the clock. The
                // places take what is left: one column of rows up to two lines
                // high, or two columns when one would be cramped.
                let line = small.line_height();
                let row = line * 2.0;
                let credit_h = line * 3.2;
                let message_h = line * 2.5;
                // (The settings' row took the half rows that were between
                // the groups: the places keep the room they had.)
                let below = line * 1.5 + row * 5.0 + message_h + credit_h;
                let room = (r.h - below).max(0.0);
                // The places, then the views.
                let items: Vec<(&str, Act)> = PLACES
                    .iter()
                    .enumerate()
                    .map(|(i, (label, _))| (*label, Act::Place(i)))
                    .chain(
                        VIEWS
                            .iter()
                            .enumerate()
                            .map(|(i, v)| (v.label, Act::View(i))),
                    )
                    .chain([
                        ("R  Hook Anchorage", Act::Port),
                        ("N  New expedition", Act::NewExpedition),
                        ("X  Kestrel: Ulvetanna survey", Act::Traverse),
                        ("P  Twin Spires: ski camera", Act::Spires),
                    ])
                    .collect();
                let n = items.len();
                let (cols, rows) = if room / n as f32 >= line * 1.6 {
                    (1, n)
                } else {
                    (2, n.div_ceil(2))
                };
                let place_h = (room / rows as f32).min(row);
                let places = r.take_top(place_h * rows as f32);
                let cw = (places.w - 4.0 * (cols as f32 - 1.0)) / cols as f32;
                for (i, (label, act)) in items.iter().enumerate() {
                    let (cx, cy) = (i / rows, i % rows);
                    let b = Rect::new(
                        places.x + cx as f32 * (cw + 4.0),
                        places.y + cy as f32 * place_h,
                        cw,
                        place_h,
                    );
                    self.ui.button(
                        small,
                        Rect::new(b.x, b.y + 2.0, b.w, (b.h - 4.0).max(1.0)),
                        label,
                        false,
                        *act,
                    );
                }
                let clock = r.take_top(line * 1.5);
                let tt = self.clock.time();
                let (yy, mo, d, hh, mi) = sky::calendar(tt);
                let rate = if self.clock.rate > 1.0 {
                    format!("   x{:.0}", self.clock.rate)
                } else if self.clock.is_now() {
                    "   now".into()
                } else {
                    String::new()
                };
                self.ui.label(
                    small,
                    clock,
                    &format!("{yy}-{mo:02}-{d:02}  {hh:02}:{mi:02} UTC{rate}"),
                    t.text,
                    ui::Align::Left,
                );
                let b = r.take_top(row);
                let bw = (b.w - 4.0 * 6.0) / 7.0;
                let items = [
                    ("-1 day", Act::Days(-1)),
                    ("-1 h", Act::Hours(-1)),
                    ("+1 h", Act::Hours(1)),
                    ("+1 day", Act::Days(1)),
                    ("1964", Act::Now),
                    ("slower", Act::Slower),
                    ("faster", Act::Faster),
                ];
                self.ui.buttons(
                    small,
                    items.iter().enumerate().map(|(i, (l, a))| {
                        (
                            Rect::new(b.x + i as f32 * (bw + 4.0), b.y + 2.0, bw, b.h - 4.0),
                            *l,
                            false,
                            *a,
                        )
                    }),
                );
                // The coordinates to set down at, each stepped by the
                // buttons either side of it.
                let value_w = small.text_width("180°00' W") + small.dot * 4.0;
                let values = [
                    (self.coords.lat_text(), Act::Lat as fn(i32) -> Act),
                    (self.coords.lon_text(), Act::Lon as fn(i32) -> Act),
                ];
                for (text, act) in values {
                    let b = r.take_top(row);
                    let gap = 2.0;
                    let sw = ((b.w - value_w - 9.0 * gap) / 8.0).max(1.0);
                    let mut x = b.x;
                    for (i, (label, m)) in coords::STEPS.iter().enumerate() {
                        if i == 4 {
                            let v = Rect::new(x, b.y + 2.0, value_w, b.h - 4.0);
                            self.ui.label(small, v, &text, t.text, ui::Align::Centre);
                            x += value_w + gap;
                        }
                        let s = Rect::new(x, b.y + 2.0, sw, b.h - 4.0);
                        self.ui.button(small, s, label, false, act(*m));
                        x += sw + gap;
                    }
                }
                let b = r.take_top(row);
                let bw4 = (b.w - 12.0) / 4.0;
                let quarter = |k: f32| Rect::new(b.x + k * (bw4 + 4.0), b.y + 2.0, bw4, b.h - 4.0);
                self.ui.button(small, quarter(0.0), "go", false, Act::Go);
                if self.walker.is_some() {
                    self.ui
                        .button(small, quarter(1.0), "walk on", false, Act::Walk);
                }
                self.ui.button(
                    small,
                    quarter(2.0),
                    "credits",
                    self.credits.is_some(),
                    Act::Credits,
                );
                self.ui
                    .button(small, quarter(3.0), "quit", false, Act::Quit);
                // The 32 m data: fetched as the walker goes, or not; and the
                // tiles kept, which take room.
                let b = r.take_top(row);
                if self.fetch.is_none() || self.traverse.is_some() || self.yard.dispatched {
                    self.ui.label(
                        small,
                        b,
                        "Offline   /   installed terrain",
                        t.dim,
                        ui::Align::Left,
                    );
                } else {
                    let bw2 = (b.w - 4.0) / 2.0;
                    let half = |k: f32| Rect::new(b.x + k * (bw2 + 4.0), b.y + 2.0, bw2, b.h - 4.0);
                    let on = if self.streaming { "on" } else { "off" };
                    self.ui.button(
                        small,
                        half(0.0),
                        &format!("32 m downloads: {on}"),
                        self.streaming,
                        Act::Streaming,
                    );
                    self.ui.button(
                        small,
                        half(1.0),
                        &format!("clear 32 m cache ({:.0} MB)", self.cache_bytes as f64 / 1e6),
                        false,
                        Act::Forget,
                    );
                }
                let message = if self.message.is_empty() {
                    self.settings_warning
                } else {
                    &self.message
                };
                if !message.is_empty() {
                    let m = r.take_top(message_h);
                    self.ui
                        .label(small, m, message, rgb(0xff9070), ui::Align::Left);
                }
                let credit = Rect::new(col.x, h - pad - credit_h, col.w, credit_h);
                self.credit_rect = credit;
                self.ui.label(
                    small,
                    credit,
                    "Heights: REMA (PGC, Byrd Polar; NSF). Rock: SCAR Antarctic Digital Database. Names: SCAR Composite Gazetteer. All CC BY 4.0: the credits button has the citations.",
                    t.dim,
                    ui::Align::Left,
                );
                // The credits over everything, a click anywhere closes them.
                if let Some(k) = self.credits {
                    let pages = self.credit_pages(small, w, h);
                    self.credit_count = pages.len();
                    let page = pages.get(k).cloned().unwrap_or_default();
                    let more = if k + 1 < pages.len() {
                        format!(
                            "\n\n(page {} of {}: click for the next)",
                            k + 1,
                            pages.len()
                        )
                    } else if pages.len() > 1 {
                        format!("\n\n(page {} of {}: click to close)", k + 1, pages.len())
                    } else {
                        String::new()
                    };
                    let text = format!("{}{more}", page.trim_end());
                    self.ui
                        .sheet(small, Rect::new(0.0, 0.0, w, h), &text, Act::Credits);
                }
                self.draw_stream(small, w, pad);
            }
            Screen::Walk => {
                if self.accident_ui(small, big, w, h) {
                    return;
                }
                small.dot = (w / 540.0).min(h / 300.0).round().max(1.0);
                if let (Some(trip), Some(wk)) = (&self.traverse, self.walker)
                    && let Some(camera) = trip.optics()
                    && camera.draw(
                        small,
                        wk,
                        self.air.sight,
                        trip.warmth,
                        self.clock.time(),
                        &self.store,
                    )
                {
                    return;
                }
                if self.hide_instruments {
                    return;
                }
                // Fade secondary information in motion.
                let alpha = 0.72 + 0.28 * smoothstep(0.5, 2.0, self.still);
                let y = h - pad - small.line_height();
                tape(small, pad, y, &self.line(), t.text, alpha);
                let skiing = self.walker.filter(|wk| wk.skis);
                if let (Some(trip), Some(wk)) = (&self.traverse, self.walker) {
                    if let Some(angle) = trip.needle(wk) {
                        let d = small.dot;
                        let pivot = (w * 0.5, pad + 3.5 * small.line_height());
                        let point =
                            |a: f32, r: f32| (pivot.0 + d * r * a.sin(), pivot.1 - d * r * a.cos());
                        small.disc(pivot, 13.0 * d, rgb(0x0b1220).with_alpha(0.78));
                        small.arc(pivot, 11.0 * d, 12.0 * d, -1.7, -1.44, t.text);
                        small.poly(
                            &[
                                point(angle, 10.),
                                point(angle + 2.2, 6.),
                                point(angle - 2.2, 6.),
                            ],
                            t.accent,
                        );
                    }
                    if let Some(forecast) = trip.forecast(wk, &self.store, self.clock.time()) {
                        for (i, line) in forecast.lines().rev().enumerate() {
                            tape(
                                small,
                                pad,
                                y - (4.0 + i as f32) * small.line_height(),
                                line,
                                t.text,
                                0.9,
                            );
                        }
                    }
                    if let Some(note) = trip.field_note(wk, self.clock.time(), &self.store) {
                        tape(
                            small,
                            pad,
                            y - 3.0 * small.line_height(),
                            &note,
                            t.text,
                            0.9,
                        );
                    }
                    tape(
                        small,
                        pad,
                        y - 2.0 * small.line_height(),
                        &trip.guide(wk, self.air.sight, self.clock.time()),
                        t.accent,
                        0.9,
                    );
                }
                if self.traverse.is_none()
                    && self.vehicle.is_none()
                    && let Some(walker) = self.walker
                    && let Some(bay) = self.yard.approach(walker, &self.stations)
                {
                    let (range, turn) = (bay.range, bay.turn);
                    let action = if bay.ready {
                        format!("E   Board {}", bay.name)
                    } else if range < 5. {
                        format!("{}   Move alongside the cab", bay.name)
                    } else if range < 2000. && (self.yard.dispatched || self.hint_shown()) {
                        format!(
                            "{}   {range:.0} m   {} {:.0} deg",
                            bay.name,
                            if turn < 0. { "left" } else { "right" },
                            turn.abs()
                        )
                    } else {
                        String::new()
                    };
                    if !action.is_empty() {
                        tape(
                            small,
                            pad,
                            y - 2. * small.line_height(),
                            &action,
                            t.accent,
                            0.9,
                        );
                    }
                }
                if let Some(Vehicle::Flight(f)) = &self.vehicle {
                    tape(
                        small,
                        pad,
                        y - small.line_height(),
                        &f.status(),
                        t.text,
                        0.9,
                    );
                }
                if let Some(wk) = self.walker {
                    let speed = wk.speed() * 3.6;
                    let reading = match &self.vehicle {
                        Some(Vehicle::Rover(r)) => {
                            let gear = if r.gear() < 0 { "R".into() } else { r.gear().to_string() };
                            let slip = if r.slip() > 1. { "  SLIP" } else { "" };
                            Some(format!("Truck   {speed:.0} km/h   {gear}   {:.0} rpm{slip}", r.motor().revs))
                        }
                        None if self.aboard() => self.cab().map(|(_, i)| {
                            let [left, right] = i.belts;
                            format!("Snowcat   {speed:.0} km/h   {left:+.1} / {right:+.1} m/s   {:.0} rpm", i.rpm)
                        }),
                        None if wk.skis => {
                            let state = if wk.ski.recovery > 0. { "Recovering" }
                            else if !wk.on.grounded { "Airborne" }
                            else if wk.ski.slip.abs() > 1.5 { "Skid" }
                            else if wk.ski.carve > 0.2 { "Carve" }
                            else if wk.ski.crouch > 0.7 { "Tuck" }
                            else { "Skis" };
                            Some(format!("{state}   {speed:.0} km/h"))
                        }
                        _ => None,
                    };
                    if let Some(reading) = reading {
                        tape(small, pad, y - small.line_height(), &reading, t.text, 1.0);
                    }
                }
                if self.hint_shown() {
                    let fade = 1.0 - smoothstep(8.0, 12.0, self.since_walk);
                    tape(
                        small,
                        pad,
                        pad,
                        if let Some(vehicle) = &self.vehicle {
                            match vehicle {
                                Vehicle::Flight(f) if f.kind == Kind::Heli => {
                                    "W/S collective   arrows cyclic   Q/E yaw   [ ] trim   Space stop drift   Enter jump out"
                                }
                                Vehicle::Flight(_) => {
                                    "W/S power   arrows pitch/bank   Q/E pedals   [ ] trim   Space brake   Enter exit/jump"
                                }
                                Vehicle::Rover(_) => {
                                    "W/S drive   A/D steer   Space brake   Enter exit/jump   mouse look   R centre"
                                }
                            }
                        } else if self.aboard()
                            && self.traverse.as_ref().is_some_and(Traverse::roaming)
                        {
                            "W/S drive   A/D steer   Space brake   Enter exit/jump   mouse look   R centre"
                        } else if self.aboard() {
                            "W/S drive   A/D steer   Space brake   E park + ski   mouse look   R centre"
                        } else if !self.message.is_empty() && self.traverse.is_none() {
                            &self.message
                        } else if skiing.is_some() {
                            "W skate  S brake  A/D carve  Z/X lean  Shift tuck  click poles  Space jump  G walk"
                        } else if self.traverse.as_ref().and_then(Traverse::optics).is_some() {
                            "WASD walk   G skis   E survey   F free camera   M map"
                        } else if self.traverse.is_some() {
                            "G skis  WASD walk  Shift run  E board at cat  F camera  L lamp  M map"
                        } else {
                            CONTROLS
                        },
                        t.text,
                        fade,
                    );
                }
                let below_hint = if self.hint_shown() {
                    small.line_height()
                } else {
                    0.
                };
                small.dot = ui_dot(w, h);
                self.draw_stream(small, w, pad + below_hint);
            }
        }
    }

    /// The streaming's mark in the top right corner, while a tile is
    /// fetched or baked (or once, a moment, when one could not be): a thin
    /// ring filling as it comes, and a word, quiet; nothing otherwise.
    fn draw_stream(&mut self, small: &mut Paint, w: f32, pad: f32) {
        if self.shown < 0.01 {
            return;
        }
        let a = self.shown;
        let ink = theme().dim.with_alpha(0.6 * a);
        let line = small.line_height();
        let r = (line * 0.4).max(small.dot * 3.0);
        let c = (w - pad - r, pad + line * 0.5);
        let start = -std::f32::consts::FRAC_PI_2;
        small.arc(
            c,
            r - small.dot,
            r,
            0.0,
            std::f32::consts::TAU,
            ink.with_alpha(0.15 * a),
        );
        let part = match &self.stream_work {
            Work::Fetching {
                done, of: Some(n), ..
            } if *n > 0 => (*done as f32 / *n as f32).clamp(0.0, 1.0),
            Work::Baking { .. } => 1.0,
            _ => 0.0,
        };
        if part > 0.0 {
            small.arc(
                c,
                r - small.dot,
                r,
                start,
                start + std::f32::consts::TAU * part,
                ink,
            );
        }
        let text = self.stream_text.0.clone();
        let tw = small.text_width(&text) + small.dot;
        let at = Rect::new(c.0 - r - small.dot * 3.0 - tw, pad, tw, line);
        self.ui.label(small, at, &text, ink, ui::Align::Left);
    }

    /// What the feet stand on (what the steps sound like).
    fn footing(&self) -> &'static str {
        let Some(w) = self.walker else { return "none" };
        if self
            .stations
            .port
            .as_ref()
            .is_some_and(|p| p.deck.covers(w.x(), w.y(), 0.))
        {
            return "pier";
        }
        let mut s = Sampler::new(&self.store);
        crate::sound::footing(crate::sound::underfoot(&mut s, w.x(), w.y(), &self.air)).name()
    }

    /// The wind's sound and the music follow the place, the light and the weather.
    fn listen(&mut self, dt: f32) {
        let walking = self.screen.in_scene() && self.walker.is_some();
        let a = self.air;
        // How exposed the walker stands (above the land around, a summit or a
        // plateau, the room is wide and the wind full; down in a valley it is
        // close and sheltered) and how much rock is around: read again only
        // when the walker has gone 25 m or 2 s have passed.
        self.heard.age += dt;
        if let Some(w) = self.walker
            && ((w.x() - self.heard.at.0).hypot(w.y() - self.heard.at.1) > 25.0
                || self.heard.age > 2.0)
        {
            let mut s = Sampler::new(&self.store);
            self.heard = Heard {
                at: (w.x(), w.y()),
                age: 0.0,
                open: openness(&mut s, &w),
                rock: crate::sound::rock_around(&mut s, w.x(), w.y()),
            };
        }
        let open = if self.walker.is_some() {
            self.heard.open
        } else {
            0.5
        };
        if let Some(snd) = &self.sounds {
            let walking = walking && !self.life.dead() && !self.wrecked();
            let here = self.walker.filter(|_| walking);
            if let Some(v) = self.vehicle.as_ref().filter(|_| walking) {
                match v {
                    Vehicle::Flight(f) => snd.running(f.kind.cab(), f.motor(), f.airspeed, 0.35),
                    Vehicle::Rover(r) => snd.running(Cab::Rover, r.motor(), r.wheel_speed(), 0.35),
                }
            } else if let Some((t, w)) =
                self.traverse.as_ref().or_else(|| self.yard.cat()).zip(here)
            {
                let (note, level) = t.motor(w);
                snd.running(Cab::Cat, note, t.belt_speed(), level);
            } else {
                snd.stopped();
            }
            if let Some(w) = here.filter(|w| w.skis && w.on.grounded) {
                // Lateral slip, not a pressed key, makes the edge rasp.
                let slip = w.ski.slip;
                let ice = Sampler::new(&self.store).blue(w.x(), w.y());
                snd.snow.ski.set(w.speed() as f32);
                snd.snow
                    .carve
                    .set((slip.abs() as f32 / 3. + 0.55 * w.ski.carve as f32).min(1.));
                snd.snow.ice.set(if ice { 1.0 } else { 0.0 });
                snd.snow.powder.set(if ice { 0.0 } else { a.drift });
            } else {
                snd.snow.ski.set(0.0);
            }
            let k = &snd.wind;
            let leak = if self.inside() { 0.15 } else { 1.0 };
            k.speed.set(if walking { a.speed * leak } else { 0.0 });
            k.drift.set(a.drift * leak);
            k.shelter.set(1.0 - open * leak);
            k.rock.set(self.heard.rock);
        }
        if self.music.is_none() {
            return;
        }
        let (x, y) = self.here();
        let (lat, lon) = proj::to_geo(x, y);
        let sun = sky::sun(self.clock.time(), lat, lon).elevation as f32;
        let weather = crate::sound::Weather {
            moving: 1.0 - smoothstep(0.5, 4.0, self.still),
            wind: a.speed,
            drift: a.drift,
            dark: 1.0 - smoothstep(-8.0, 15.0, sun),
            open,
        };
        if let Some(m) = &mut self.music {
            m.tell(&weather, dt);
        }
    }

    /// The credits' text: data/LICENSES.md, as the repository has it (the
    /// one place the sources, citations, acknowledgements, licences and
    /// changes are written), without its Markdown marks.
    fn credits_text(&self) -> String {
        include_str!("../data/LICENSES.md")
            .lines()
            .map(|l| l.trim_start_matches('#').trim_start().replace('`', ""))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The credits cut into pages that each fit the sheet at this size, at
    /// the text's own size (the sheet would shrink a long text past reading):
    /// whole lines to a page, the pages together the whole text.
    fn credit_pages(&self, small: &Paint, w: f32, h: f32) -> Vec<String> {
        let screen = Rect::new(0.0, 0.0, w, h);
        let card = screen.shrink(screen.w.min(screen.h) * 0.06);
        let room = card.shrink(small.dot * 8.0);
        // Wrapped lines a line of the text takes, with a margin for where words break.
        let wraps = |line: &str| (small.text_width(line) / (room.w * 0.85)).ceil().max(1.0);
        // Leave two lines for the page's footer.
        let most = (room.h / small.line_height()).floor() - 2.0;
        let mut pages = Vec::new();
        let (mut page, mut used) = (String::new(), 0.0);
        for line in self.credits_text().split_inclusive('\n') {
            let n = wraps(line.trim_end());
            if used + n > most && !page.is_empty() {
                pages.push(std::mem::take(&mut page));
                used = 0.0;
            }
            page.push_str(line);
            used += n;
        }
        if !page.is_empty() {
            pages.push(page);
        }
        pages
    }

    /// Whether the walking controls are on screen: for twelve seconds from
    /// setting down or taking up walking again.
    pub fn hint_shown(&self) -> bool {
        !self.hide_instruments && self.since_walk < 12.0
    }

    /// To the walking screen: the controls shown again, the pointer taken.
    fn enter_walk(&mut self) {
        self.screen = Screen::Walk;
        self.since_walk = 0.0;
    }

    pub fn status_line(&self) -> String {
        let (x, y) = self.here();
        let (lat, lon) = proj::to_geo(x, y);
        let s = sky::sun(self.clock.time(), lat, lon);
        let (drawn, resident) = self.counts;
        let idle = self.builders.as_ref().is_some_and(Builders::idle);
        let (tx, ty) = Level::Fine.tile_at(x, y);
        let fine = self.store.has(Level::Fine, tx, ty);
        let stream = stream_words(&self.stream_work).replace(' ', "_");
        let mode = match &self.vehicle {
            Some(Vehicle::Flight(f)) => {
                if f.kind == Kind::Plane {
                    "plane"
                } else {
                    "heli"
                }
            }
            Some(Vehicle::Rover(_)) => "truck",
            None => match self.walker {
                Some(_) if self.aboard() => "cat",
                Some(w) if w.skis => "ski",
                Some(_) => "walk",
                None => "none",
            },
        };
        let route = self
            .traverse
            .as_ref()
            .zip(self.walker)
            .map(|(t, w)| {
                let mut status = t.status(w);
                if let Some(camera) = t.optics() {
                    status.push_str(&camera.status(
                        w,
                        self.air.sight,
                        self.clock.time(),
                        &self.store,
                    ));
                }
                status
            })
            .unwrap_or_default();
        let (route, speed) = if let Some(Vehicle::Flight(f)) = &self.vehicle {
            (
                format!(
                    " {} bank {:.1} pitch {:.1}",
                    f.status(),
                    f.roll.to_degrees(),
                    f.pitch.to_degrees()
                ),
                f.speed(),
            )
        } else {
            let mut route = route;
            if let Some(Vehicle::Rover(r)) = &self.vehicle {
                route.push_str(&format!(
                    " gear {} rpm {:.0} slip {:.2} yaw_rate {:.1} wheel {:.2}",
                    r.gear(),
                    r.motor().revs,
                    r.slip(),
                    r.yaw_rate.to_degrees(),
                    r.wheel_speed()
                ));
            } else if let Some(w) = self.walker.filter(|w| w.skis && !self.aboard()) {
                route.push_str(&format!(" skis {:.1} edge {:.2} slip {:.2} vz {:.2} air {:.2} tuck {:.2} recovery {:.2}", w.on.yaw.to_degrees(), w.ski.edge,w.ski.slip,w.on.vel.y,w.ski.air,w.ski.crouch,w.ski.recovery));
            }
            (route, self.walker.map_or(0.0, |w| w.speed()))
        };
        let life = self.accident_status();
        let yaw = self.walker.map_or(0.0, |w| w.yaw().to_degrees());
        let nearby = if self.vehicle.is_none()
            && self.traverse.is_none()
            && let Some(w) = self.walker
            && let Some(bay) = self.yard.approach(w, &self.stations)
        {
            format!(
                " nearest {} range {:.1} turn {:.1} board {}",
                bay.name.replace(' ', "_"),
                bay.range,
                bay.turn,
                bay.ready
            )
        } else {
            String::new()
        };
        format!(
            "screen {} lat {lat:.4} lon {lon:.4} h {:.1} place {} ground {} sun {:.2} az {:.1} wind {:.1} drift {:.2} sight {:.0} temp {:.1} nodes {drawn}/{resident} idle {idle} data32 {fine} stream {stream} mode {mode} speed {speed:.2} yaw {yaw:.1}{route}{nearby}{life} prints {} personal {} times {}",
            match self.screen {
                Screen::Map => "map",
                Screen::Book(None) => "book",
                Screen::Book(Some(_)) => "print",
                Screen::Walk => "walk",
                Screen::Photo(ref photo) => photo.name(),
            },
            self.walker.map(|w| w.h()).unwrap_or(0.0),
            self.place_name().replace(' ', "_"),
            self.footing(),
            s.elevation,
            s.azimuth,
            self.air.speed,
            self.air.drift,
            self.air.sight,
            self.air.temperature,
            self.book.len(),
            self.book.own(),
            self.times.line()
        )
    }
}

/// How exposed the walker stands, 0..1: above the land around (a summit, a
/// plateau) the room is wide; down in a valley it is close.
/// The ground around the walker as last read for the sound.
#[derive(Clone, Copy, Debug)]
struct Heard {
    at: (f64, f64),
    age: f32,
    open: f32,
    rock: f32,
}

impl Default for Heard {
    fn default() -> Heard {
        // Never read: the next frame with a walker reads it.
        Heard {
            at: (f64::MAX, f64::MAX),
            age: 0.0,
            open: 0.5,
            rock: 0.0,
        }
    }
}

pub fn openness(s: &mut Sampler, w: &Walker) -> f32 {
    let d = 3000.0;
    let around: f32 = [(d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)]
        .iter()
        .map(|(dx, dy)| s.data(w.x() + dx, w.y() + dy, Level::Coarse).h)
        .sum::<f32>()
        / 4.0;
    smoothstep(-300.0, 300.0, w.h() as f32 - around)
}

/// Sunlight on the ground for a sun `el` degrees up: through more air the
/// lower it is, so warmer and weaker; none below the horizon.
fn sun_color(el: f64) -> Vec3 {
    let e = el as f32;
    let low = smoothstep(-1.0, 3.0, e);
    let high = smoothstep(2.0, 30.0, e);
    let warm = Vec3::new(1.55, 0.78, 0.42);
    let white = Vec3::new(2.3, 2.2, 2.05);
    warm.lerp(white, high) * low
}

/// The sky's zenith and horizon colours for a sun `el` degrees up.
fn sky_colors(el: f32) -> (Vec3, Vec3) {
    let night_z = Vec3::new(0.004, 0.006, 0.016);
    let dusk_z = Vec3::new(0.03, 0.063, 0.116);
    let day_z = Vec3::new(0.07, 0.20, 0.52);
    let night_h = Vec3::new(0.010, 0.013, 0.028);
    // The warm afterglow is directional (sky in land.wgsl); the rest
    // of the horizon returns cold skylight to the snow and machinery.
    let dusk_h = Vec3::new(0.27, 0.385, 0.49);
    let day_h = Vec3::new(0.62, 0.74, 0.90);
    let a = smoothstep(-14.0, -3.0, el);
    let b = smoothstep(-1.0, 14.0, el);
    let z = night_z.lerp(dusk_z, a).lerp(day_z, b);
    let h = night_h.lerp(dusk_h, a).lerp(day_h, b);
    (z, h)
}

fn footing_plane(s: &mut Sampler, w: Walker) -> Vec3 {
    let k = chunks::scale_at(w.x(), w.y());
    let mut h = |dx, dy| s.ground(w.x() + dx, w.y() + dy, crate::walker::FOOTING).h;
    Vec3::new(h(-0.5, 0.) - h(0.5, 0.), k as f32, h(0., 0.5) - h(0., -0.5)).normalize_or(Vec3::Y)
}

impl Game for App {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        let (gpu, surface) = Surface::open(ctx, &crate::render::options())?;
        let painter = Painter::new(&gpu.device, surface.format());
        let theirs = gpu.clone();
        let (format, size) = (surface.format(), surface.size());
        let mut renderer =
            work::Later::new("land passes", move || Renderer::new(&theirs, format, size));
        if self.scripted {
            renderer.wait();
        }
        let store = self.store.clone();
        self.gfx = Some(Gfx {
            gpu,
            surface,
            painter,
            renderer,
            map: Some(work::Later::new("map picture", move || {
                store
                    .tile(Level::Continent, 0, 0)
                    .map(|t| crate::mapview::picture(&t, MAP_SIZE))
                    .unwrap_or_default()
            })),
        });
        let workers = std::thread::available_parallelism()
            .map(|n| n.get().saturating_sub(2))
            .unwrap_or(2)
            .clamp(1, 6);
        self.builders = Some(Builders::start(self.store.clone(), workers));
        if let Some(out) = &self.out {
            self.sounds = Some(crate::sound::Sounds::start(out.clone()));
            // Cold, slow and sparse in calm weather; a storm has its own.
            self.music = Some(crate::sound::Score::start(out, sky::wall() as u64));
        }
        Ok(())
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        if let Some(g) = &mut self.gfx {
            if let Err(e) = g.surface.resize(&g.gpu, size) {
                eprintln!("antarctica: resize: {e}");
            }
            if let Some(Ok(r)) = g.renderer.get() {
                r.resize(&g.gpu, size);
            }
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        self.age += dt;
        self.stream_tick(dt);
        // The script's pilot and the weather must see the same elapsed
        // time. Waiting on a renderer or --settle doesn't advance wind.
        if self.scripted {
            self.clock.shift(f64::from(dt) * self.clock.rate);
            self.frame_dt = dt;
        } else {
            self.clock.tick(sky::wall());
        }
        self.listen(dt);
        if self.screen == Screen::Walk && self.accident_step(ctx, input, dt) {
            return;
        }
        for e in self.ui.input(input) {
            if let ui::Kind::Click = e.kind {
                self.act(ctx, e.action, e.at);
                // Crossing the menu to click a launch is not a mouse drag
                // in the field. Begin looking on the next frame, as with keys.
                if self.screen == Screen::Walk {
                    return;
                }
            }
        }
        let esc =
            input.take(Button::Key(KeyCode::Escape)) || input.take(Button::Key(KeyCode::KeyM));
        match self.screen.clone() {
            Screen::Photo(state) => {
                if let Photo::Finder(_) = state
                    && let Some(w) = &mut self.walker
                {
                    let turn = view::Look::default().turn(input);
                    w.look(turn.x, -turn.y, 1.);
                    self.step_camera_clock(input);
                    self.air_here();
                }
                if let Some(next) = state.key(&mut self.book, input, esc, self.walker.is_some()) {
                    if next == Screen::Walk {
                        self.enter_walk();
                    } else {
                        self.screen = next;
                    }
                }
                ctx.capture(if self.screen.in_scene() {
                    Capture::Locked
                } else {
                    Capture::Off
                });
            }
            Screen::Book(open) => {
                ctx.capture(Capture::Off);
                if open.is_some() {
                    if esc || input.key_pressed(KeyCode::KeyE) {
                        self.screen = Screen::Book(None);
                    }
                } else if input.key_pressed(KeyCode::KeyF) {
                    self.screen = Screen::Photo(Photo::Sheet(None));
                } else if esc || input.key_pressed(KeyCode::KeyB) {
                    self.screen = Screen::Map;
                } else {
                    let start = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3];
                    let show = [KeyCode::KeyQ, KeyCode::KeyW, KeyCode::KeyE];
                    for ((study, key), view) in Study::ALL.into_iter().zip(start).zip(show) {
                        if input.key_pressed(key) {
                            self.act(ctx, Act::Launch(study), (0., 0.));
                            break;
                        }
                        if input.key_pressed(view) && self.book.has(study) {
                            self.screen = Screen::Book(Some(study));
                            break;
                        }
                    }
                }
            }
            Screen::Map => {
                ctx.capture(Capture::Off);
                if self.credits.is_none() && input.key_pressed(KeyCode::KeyF) {
                    self.screen = Screen::Photo(Photo::Sheet(None));
                } else if self.credits.is_none() && input.key_pressed(KeyCode::KeyB) {
                    self.screen = Screen::Book(None);
                } else if self.credits.is_none() && input.key_pressed(KeyCode::KeyX) {
                    self.act(ctx, Act::Traverse, (0., 0.));
                } else if self.credits.is_none() && input.key_pressed(KeyCode::KeyP) {
                    self.act(ctx, Act::Spires, (0., 0.));
                } else if self.credits.is_none() && input.key_pressed(KeyCode::KeyR) {
                    self.act(ctx, Act::Port, (0., 0.));
                } else if self.credits.is_none() && input.key_pressed(KeyCode::KeyN) {
                    self.act(ctx, Act::NewExpedition, (0., 0.));
                } else if esc && self.walker.is_some() {
                    self.enter_walk();
                }
            }
            Screen::Walk => {
                if esc {
                    self.screen = Screen::Map;
                    ctx.capture(Capture::Off);
                    return;
                }
                if input.captured == Capture::Off && input.pressed(Button::Mouse(MouseButton::Left))
                {
                    ctx.capture(Capture::Locked);
                }
                if input.key_pressed(KeyCode::F1) {
                    self.hide_instruments = !self.hide_instruments;
                    self.since_walk = 0.0;
                }
                self.since_walk += dt;
                // Taken on entering, and held; let go only for the map.
                if self.since_walk < 0.5 || input.captured != Capture::Off {
                    ctx.capture(Capture::Locked);
                }
                if let Some(trip) = self.traverse.as_ref().and_then(Traverse::optics) {
                    if input.key_pressed(KeyCode::KeyR) {
                        self.clock = Clock::at(trip.study.brief().departure, sky::wall());
                    } else if trip.study == Study::Transit && trip.on_tripod() {
                        self.step_camera_clock(input);
                    }
                }
                self.air_here();
                if input.key_pressed(KeyCode::KeyF)
                    && self.walker.is_some_and(|w| w.on.grounded)
                    && self.vehicle.is_none()
                    && !self.aboard()
                    && !self
                        .traverse
                        .as_ref()
                        .and_then(Traverse::optics)
                        .is_some_and(crate::spires::Trip::busy)
                {
                    self.screen = Screen::Photo(Photo::Finder(Lens::Normal));
                    return;
                }
                // The wind leans on the walker: barely in a breeze, hard in a storm.
                let shove = (f64::from(self.air.speed) - 6.0).max(0.0) * 0.09;
                let mut want = Intent {
                    blue: false,
                    lean: input.axis(KeyCode::KeyX, KeyCode::KeyZ),
                    fore: input.axis(KeyCode::ArrowUp, KeyCode::ArrowDown),
                    plant: input.held(Button::Mouse(MouseButton::Left)),
                    drift: self.air.drift,
                    wind: self.air.wind.map(|v| v * f64::from(self.air.speed)),
                    push: [self.air.wind[0] * shove, self.air.wind[1] * shove],
                    forward: input.axis(KeyCode::KeyW, KeyCode::KeyS),
                    right: input.axis(KeyCode::KeyD, KeyCode::KeyA),
                    run: input.key(KeyCode::ShiftLeft) || input.key(KeyCode::ShiftRight),
                    jump: input.key_pressed(KeyCode::Space),
                };
                let turn = view::Look::default().turn(input);
                if self.cab().is_some() {
                    if !matches!(self.vehicle, Some(Vehicle::Rover(_))) {
                        self.tracks.break_line();
                    }
                    self.head =
                        (self.head + turn).clamp(glam::vec2(-2.45, -1.1), glam::vec2(2.45, 0.9));
                    if input.key_pressed(KeyCode::KeyR) {
                        self.head = glam::Vec2::ZERO;
                    }
                }
                if self.vehicle.is_none()
                    && self.traverse.is_none()
                    && input.key_pressed(KeyCode::KeyE)
                {
                    self.board();
                    return;
                }
                if (input.key_pressed(KeyCode::Enter)
                    || input.key_pressed(KeyCode::KeyE) && self.aboard())
                    && (self.leave() || self.bail())
                {
                    return;
                }
                if input.key_pressed(KeyCode::KeyP) {
                    self.pack_camera();
                }
                let broken = self.wrecked();
                if let Some(w) = &mut self.walker {
                    let mut s = Sampler::new(&self.store);
                    self.stations.build_near(&mut s, w.x(), w.y());
                    if let Some(v) = &mut self.vehicle {
                        match v {
                            Vehicle::Flight(f) => {
                                let mut built = crate::stations::Built {
                                    land: &mut s,
                                    stations: &self.stations,
                                };
                                f.step(&mut built, input, &self.air, dt);
                                w.on.pos = glam::DVec3::new(f.x, f.h - crate::walker::EYE, -f.y);
                                w.set_yaw(f.yaw);
                            }
                            Vehicle::Rover(r) => {
                                r.drive(
                                    &mut s,
                                    &self.stations,
                                    w,
                                    want,
                                    input.key(KeyCode::Space),
                                    dt,
                                );
                                self.tracks.drive(r, s.blue(w.x(), w.y()));
                            }
                        }
                        self.check_impact(broken);
                        return;
                    }
                    if let Some(t) = &mut self.traverse {
                        if input.key_pressed(KeyCode::KeyQ) {
                            t.change_line(*w, &mut s);
                        }
                        if t.advance(w, &mut s, dt, self.air, input.key_pressed(KeyCode::KeyT))
                            || ((input.key_pressed(KeyCode::KeyE)
                                || (t.aboard && input.key_pressed(KeyCode::Enter)))
                                && !t.roaming()
                                && t.interact(w, &mut s, &self.stations))
                        {
                            self.since_walk = 0.0;
                            self.head = glam::Vec2::ZERO;
                            self.gait = Gait::default();
                            self.last_eye = None;
                            return;
                        }
                        if t.optics().is_some() {
                            let action = if input.key_pressed(KeyCode::KeyQ) {
                                crate::spires::Action::Pack
                            } else if input.key_pressed(KeyCode::KeyE) {
                                crate::spires::Action::Use(self.clock.time())
                            } else {
                                crate::spires::Action::Look(turn)
                            };
                            if t.camera(w, &mut s, self.air.sight, action) {
                                if matches!(action, crate::spires::Action::Use(_))
                                    && let Some(photo) = t.optics()
                                {
                                    self.book.file(photo);
                                }
                                return;
                            }
                        }
                        if t.aboard {
                            t.drive(
                                &mut s,
                                &self.stations,
                                w,
                                want,
                                input.key(KeyCode::Space),
                                dt,
                            );
                            self.still = if w.speed() > 0.1 {
                                0.0
                            } else {
                                self.still + dt
                            };
                            self.check_impact(broken);
                            return;
                        }
                    }
                    if input.key_pressed(KeyCode::KeyL) {
                        self.headlamp = !self.headlamp;
                    }
                    if input.key_pressed(KeyCode::KeyG)
                        && w.on.grounded
                        && (!w.skis || w.speed() < 2.)
                    {
                        w.set_yaw(w.yaw());
                        w.ski = Default::default();
                        w.skis = !w.skis;
                        self.since_walk = 0.0;
                    }
                    if w.skis && input.key_pressed(KeyCode::KeyR) {
                        w.ski.neck = 0.;
                    }
                    w.look(turn.x, -turn.y, 1.0);
                    let before = (w.x(), w.y());
                    want.blue = w.skis && s.blue(w.x(), w.y());
                    // The ground with the stations' buildings on it.
                    let mut s = crate::stations::Built {
                        land: &mut s,
                        stations: &self.stations,
                    };
                    // Small steps, so a fast frame and a slow one walk the same.
                    let n = (dt / 0.01).ceil().clamp(1.0, 12.0) as u32;
                    for _ in 0..n {
                        let prev = *w;
                        let step = f64::from(dt) / f64::from(n);
                        // Edges are impulses, not held throughout every substep.
                        let input = want;
                        want.jump = false;
                        if let Some(t) = &mut self.traverse {
                            t.walk(&mut s, w, input, step);
                            if t.on_deck(*w) {
                                self.tracks.break_line();
                                self.gait.advance(prev, *w);
                                continue;
                            }
                        } else {
                            w.step(&mut s, input, step);
                        }
                        if !prev.on.grounded && w.on.grounded {
                            self.life.landing(prev, *w, footing_plane(s.land, *w));
                            if self.life.dead() {
                                return;
                            }
                        }
                        if self
                            .stations
                            .port
                            .as_ref()
                            .is_some_and(|p| p.deck.covers(w.x(), w.y(), 0.))
                        {
                            self.tracks.break_line();
                            self.gait.advance(prev, *w);
                            continue;
                        }
                        self.tracks.ski(w, want.blue, || footing_plane(s.land, *w));
                        if self.gait.advance(prev, *w) {
                            let under = crate::sound::underfoot(s.land, w.x(), w.y(), &self.air);
                            if !under.blue && under.rock <= 0.5 {
                                self.tracks.boot(w, self.gait, footing_plane(s.land, *w));
                            }
                            if let Some(snd) = &mut self.sounds {
                                snd.step(
                                    crate::sound::footing(under),
                                    if want.run { 1.0 } else { 0.75 },
                                    self.gait.planted(),
                                );
                            }
                        }
                    }
                    if (w.x(), w.y()) != before {
                        self.still = 0.0;
                    } else {
                        self.still += dt;
                    }
                }
            }
        }
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        let now = std::time::Instant::now();
        let elapsed = (now - self.last_frame).as_secs_f32();
        if !self.scripted {
            self.frame_dt = elapsed;
        }
        self.times.push("frame", elapsed * 1000.0);
        self.last_frame = now;
        self.update_light();
        let eye = self.eye();
        let light = self.light;
        let [w, h] = ctx.size().map(|v| v as f32);
        let dot = ui_dot(w, h);
        let mut small = Paint::new(Rect::new(0.0, 0.0, w, h), dot);
        let mut big = Paint::new(Rect::new(0.0, 0.0, w, h), dot * 3.0);
        self.draw_ui(&mut small, &mut big, w, h);
        let mut view = self.view();
        let shutter = if let Screen::Photo(Photo::Shutter(lens)) = self.screen {
            Some(lens)
        } else {
            None
        };
        let [w, h] = if let Some(lens) = shutter {
            view.fov = lens.fov(2.);
            crate::spires::SIZE.map(|n| n as f32)
        } else {
            [w, h]
        };
        if let Screen::Photo(Photo::Finder(lens)) = self.screen {
            view.fov = lens.finder(small.clip());
        } else if let Some(fov) = self
            .traverse
            .as_ref()
            .and_then(Traverse::optics)
            .and_then(|c| c.fov(small.clip()))
        {
            view.fov = fov;
        }
        // The buildings in sight, placed around the eye (within 20 km; the
        // air hides them long before that in most weather).
        let things = match self.walker {
            Some(_) if self.screen.in_scene() => {
                let k = chunks::scale_at(view.x, view.y);
                // Cull against the projection actually used for the surface,
                // including the survey camera's independently fitted field.
                let [width, height] = if shutter.is_some() {
                    crate::spires::SIZE
                } else {
                    self.gfx.as_ref().map_or(ctx.size(), |g| g.surface.size())
                };
                let clip = crate::render::Frustum::new(
                    view.view_proj(width as f32 / height.max(1) as f32),
                );
                let mut things = self.stations.faces(view.x, view.y, view.h, k, 20_000.0);
                if let Some(port) = &self.stations.port {
                    port.faces(&mut things, &view, &clip);
                }
                self.yard
                    .faces(&mut things, &view, &clip, &mut Sampler::new(&self.store));
                if let Some(t) = &self.traverse {
                    t.faces(&mut things, &view, &mut Sampler::new(&self.store), &clip);
                }
                if let Some((cab, i)) = self.cab() {
                    let phase = match &self.vehicle {
                        Some(Vehicle::Flight(f)) => f.phase,
                        _ => 0.,
                    };
                    crate::cockpit::faces(&mut things, cab, i, phase);
                    crate::explorer::seated(&mut things, cab, &i, &clip);
                } else if let Some(w) = self.walker
                    && self.screen == Screen::Walk
                {
                    let mut s = Sampler::new(&self.store);
                    let up = if self.inside() {
                        Vec3::Y
                    } else {
                        footing_plane(&mut s, w)
                    };
                    let start = things.len();
                    let meter = self.traverse.as_ref().and_then(|t| t.meter(self.air));
                    view.contact = crate::explorer::on_foot(
                        &mut things,
                        w,
                        self.age,
                        up,
                        self.gait,
                        meter,
                        &clip,
                    );
                    // Keep the body in the foreground while the ground mesh
                    // refines underfoot. Scale around the eye, so the projected
                    // pose is unchanged and the landscape never moves for it.
                    for v in things.iter_mut().skip(start) {
                        v.pos = v.pos.map(|x| x * 0.5);
                    }
                }
                things
            }
            _ => Vec::new(),
        };
        // Blown snow, between the land and the words.
        let mut fx = Paint::new(Rect::new(0.0, 0.0, w, h), dot);
        if self.screen.in_scene() && self.walker.is_some() {
            let k = chunks::scale_at(view.x, view.y);
            let moved = match self.last_eye {
                Some((lx, ly, lh)) => Vec3::new(
                    ((view.x - lx) * k) as f32,
                    (view.h - lh) as f32,
                    (-(view.y - ly) * k) as f32,
                ),
                None => Vec3::ZERO,
            };
            self.last_eye = Some((view.x, view.y, view.h));
            let a = self.air;
            let wind = Vec3::new(a.wind[0] as f32, 0.0, -a.wind[1] as f32) * a.speed;
            let dt = self.frame_dt;
            self.drift.advance(dt, wind, moved);
            let vp = view.view_proj(w / h.max(1.0));
            // Lit snow is white; in the dark it is the sky's grey.
            let lit = view.sun_color.length().min(1.0);
            let tint = rgb(0x3a4252).mix(rgb(0xeef3ff), 0.2 + 0.8 * lit);
            if self.cab().is_none() && !self.inside() {
                for (a, b, bright) in self.drift.streaks(&vp, wind, self.air.drift, w, h) {
                    fx.line(a, b, dot, tint.with_alpha(0.55 * bright));
                }
            }
        }
        let screen = self.screen.clone();
        let exposure = shutter.map(|lens| {
            let place = if self.inside() {
                "Kestrel".to_owned()
            } else {
                self.place_name()
            };
            (lens, place, self.clock.time())
        });
        let walking = self.walker.is_some() && (screen.in_scene() || screen == Screen::Map);
        let scripted = self.scripted;
        let settle = self.settle || self.arriving;
        let Some(g) = &mut self.gfx else {
            return Ok(());
        };
        let Some(builders) = &mut self.builders else {
            return Ok(());
        };
        let t0 = std::time::Instant::now();
        let renderer = if scripted || self.arriving {
            g.renderer.wait()
        } else {
            g.renderer.get()
        };
        // A renderer that could not be made ends the game, said.
        let renderer = match renderer {
            Some(Err(e)) => return Err(format!("antarctica: the land's renderer: {e}")),
            Some(Ok(r)) => Some(r),
            None => None,
        };
        if let Some(r) = renderer {
            let picture = g
                .map
                .as_mut()
                .and_then(|m| if scripted { m.wait() } else { m.get() });
            if let Some(rgba) = picture {
                if let Err(e) = r.set_map(&g.gpu, rgba, [MAP_SIZE, MAP_SIZE]) {
                    eprintln!("antarctica: {e}; no map");
                }
                g.map = None;
            }
            if walking {
                // With --settle a frame waits until the land under the eye is all built.
                let mut rounds = 0;
                loop {
                    let have = r.have();
                    let (arrived, data) = self.store.arrived_since(0);
                    let (todo, sharpening) = chunks::to_build(eye, &have, light.0, &arrived, 192);
                    builders.ask(todo.iter().copied(), light.1, light.0, data);
                    let rank = |n: Node| (n.distance(eye.x, eye.y) / n.size()) as f32;
                    r.take(
                        &g.gpu,
                        builders.finished(),
                        rank,
                        if settle { usize::MAX } else { 3 << 20 },
                    );
                    // The new land fades in all at once, and the eye with it.
                    if let Some(born) = r.start_fades(!sharpening)
                        && self.lift.0 != 0.
                    {
                        self.lift.1.get_or_insert(born);
                    }
                    // (A node given up on is not missing: its parent stands in.)
                    let missing = todo
                        .iter()
                        .any(|n| !have.contains_key(n) && !builders.given_up(*n));
                    if !settle || (!missing && builders.idle()) || rounds > 6000 {
                        break;
                    }
                    rounds += 1;
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                self.arriving = false;
                r.evict(3000);
                self.store.forget_far(eye.x, eye.y);
            }
            self.times.since("cpu land", t0);
        }
        let Some(frame) = g.surface.frame(&g.gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        let target = (&frame.view, g.surface.size());
        let mut encoder = g.gpu.device.create_command_encoder(&Default::default());
        let mut negative = None;
        if let Some(Ok(r)) = g.renderer.get() {
            r.clock.begin(&g.gpu.device, &mut encoder);
            if !screen.in_scene() {
                g.painter
                    .draw(&g.gpu, &mut encoder, target, Some(rgb(0x03060c)), &[]);
                if screen == Screen::Map {
                    r.draw_map(&g.gpu, &mut encoder, target, self.map_rect);
                }
            } else {
                let nodes = chunks::cover(eye, &|n| r.ready(n));
                r.tracks(&g.gpu, &view, &mut self.tracks);
                if shutter.is_some() {
                    let film =
                        gpu::Picture::with_format(&g.gpu, crate::spires::SIZE, g.surface.format());
                    r.draw(
                        &g.gpu,
                        &mut encoder,
                        crate::render::Output::Film(&film),
                        &view,
                        &nodes,
                        &things,
                    );
                    g.painter.draw(
                        &g.gpu,
                        &mut encoder,
                        (&film.view, film.size()),
                        None,
                        &[&fx],
                    );
                    negative = Some(film);
                } else {
                    r.draw(
                        &g.gpu,
                        &mut encoder,
                        crate::render::Output::Window(target.0, target.1),
                        &view,
                        &nodes,
                        &things,
                    );
                }
            }
            if negative.is_some() {
                g.painter
                    .draw(&g.gpu, &mut encoder, target, Some(rgb(0x142238)), &[]);
            } else {
                g.painter
                    .draw(&g.gpu, &mut encoder, target, None, &[&fx, &small, &big]);
            }
            self.times.gpu(&r.clock);
            self.counts = (r.drawn, r.resident());
            r.clock.submit(&g.gpu, encoder);
        } else {
            g.painter.draw(
                &g.gpu,
                &mut encoder,
                target,
                Some(rgb(0x03060c)),
                &[&fx, &small, &big],
            );
            g.gpu.queue.submit([encoder.finish()]);
        }
        frame.present(&g.gpu);
        if let (Some(film), Some((lens, place, time))) = (negative, exposure) {
            self.screen = Screen::Photo(
                match Print::develop(&film, &g.gpu, &view, lens, place, time) {
                    Ok(print) => Photo::Proof(Arc::new(print)),
                    Err(error) => {
                        eprintln!("antarctica: {error}");
                        Photo::Failed
                    }
                },
            );
        }
        Ok(())
    }

    fn status(&self) -> String {
        self.status_line()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(clock: Clock) -> Result<App, String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let store = Arc::new(Store::open(&dir)?);
        let names = Names::parse(
            &std::fs::read_to_string(dir.join("names.tsv")).map_err(|e| e.to_string())?,
        );
        Ok(App::new(store, names, clock, None))
    }

    // Exercise the real frame loop, without opening a GPU or audio device.
    struct Walk(App);
    impl Game for Walk {
        fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
            self.0.frame(ctx, input, dt);
        }
        fn render(&mut self, _: &mut Ctx, _: f32) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn the_fieldbook_click_does_not_turn_the_lens() -> Result<(), String> {
        let launch = |click: bool| -> Result<Walker, String> {
            let mut a = app(Clock::real(sky::wall()))?;
            a.screen = Screen::Book(None);
            let r = Rect::new(0., 0., 960., 540.);
            a.draw_ui(&mut Paint::new(r, 1.), &mut Paint::new(r, 3.), r.w, r.h);
            let (target, _) =
                a.ui.targets()
                    .find(|(_, act)| **act == Act::Launch(Study::Organ))
                    .ok_or("no organ card")?;
            let mut h = window::Headless::new(&window::Config::new("book"), Walk(a))?;
            // The window discards motion in its first frame after focus.
            h.input(|i| i.moved_to([890., 37.], true));
            h.frame(std::time::Duration::from_millis(19))?;
            h.input(|i| {
                if click {
                    i.moved_to([target.x + target.w / 2., target.y + target.h / 2.], true);
                    i.press(Button::Mouse(MouseButton::Left));
                } else {
                    i.press(Button::Key(KeyCode::Digit2));
                }
            });
            h.frame(std::time::Duration::from_millis(19))?;
            h.game().0.walker.ok_or_else(|| "no drop-off".into())
        };
        let (mouse, keys) = (launch(true)?, launch(false)?);
        assert!(
            (mouse.yaw() - keys.yaw()).abs() < 0.001 && (mouse.pitch - keys.pitch).abs() < 0.001,
            "mouse {:?} vs keys {:?}",
            (mouse.yaw(), mouse.pitch),
            (keys.yaw(), keys.pitch)
        );
        Ok(())
    }

    #[test]
    fn contact_matches_the_sounding_boot() -> Result<(), String> {
        let mut a = app(Clock::real(sky::wall()))?;
        a.set_down(1800., 1800.);
        let mut h = window::Headless::new(&window::Config::new("gait"), Walk(a))?;
        h.input(|i| i.press(Button::Key(KeyCode::KeyW)));
        let mut steps = 0;
        for frame in 0..180 {
            if frame == 70 {
                h.input(|i| i.press(Button::Key(KeyCode::ShiftLeft)));
            }
            let before = h.game().0.gait.planted();
            h.frame(std::time::Duration::from_millis(19))?;
            let a = &h.game().0;
            if before == a.gait.planted() {
                continue;
            }
            let w = a.walker.ok_or("no walker")?;
            let pose = crate::explorer::on_foot(
                &mut Vec::new(),
                w,
                a.age,
                Vec3::Y,
                a.gait,
                None,
                &crate::render::Frustum::ALL,
            );
            let [left, right] = pose.soles;
            let side = a.gait.planted();
            let lift = if side < 0. { left[3] } else { right[3] };
            assert!(
                lift < 0.02,
                "sounded side {side} at {lift} m off the snow after {} m",
                w.walked()
            );
            steps += 1;
        }
        assert!(steps > 3);
        Ok(())
    }

    #[test]
    fn headlamp_follows_the_gaze_both_walking_and_skiing() -> Result<(), String> {
        let mut a = app(Clock::real(sky::wall()))?;
        a.set_down(1800., 1800.);
        a.headlamp = true;
        for (skis, pitch) in [(false, 0.), (true, -0.85)] {
            let walker = a.walker.as_mut().ok_or("no walker")?;
            walker.skis = skis;
            walker.pitch = pitch;
            let v = a.view();
            let beam = v.axes.transpose() * v.lamp.truncate();
            assert!(v.lamp.w > 0. && beam.is_normalized());
            assert!(beam.z < -0.95 && beam.y < 0.);
        }
        Ok(())
    }

    #[test]
    fn polar_night_lights_follow_the_vehicle_not_the_head() -> Result<(), String> {
        let mut a = app(Clock::at(sky::unix_of(1964, 6, 4, 12, 0), sky::wall()))?;
        let (x, y) = proj::to_map(-89.7, 0.);
        a.set_down(x, y);
        assert_eq!(a.view().lamp, glam::Vec4::ZERO);
        let mut truck = crate::rover::Rover::new(
            a.walker.as_mut().ok_or("no driver")?,
            &mut Sampler::new(&a.store),
            &a.stations,
        )?;
        a.vehicle = Some(Vehicle::Rover(truck));
        let beam = a.view().lamp;
        assert!(beam.w > 0.9 && beam.truncate().is_normalized());
        a.head.x = 1.5;
        assert_eq!(a.view().lamp, beam);
        truck.yaw += std::f32::consts::PI;
        a.vehicle = Some(Vehicle::Rover(truck));
        assert!(a.view().lamp.truncate().dot(beam.truncate()) < -0.8);
        a.clock = Clock::at(sky::unix_of(1964, 12, 9, 12, 0), sky::wall());
        assert_eq!(a.view().lamp.w, 0.);
        Ok(())
    }

    #[test]
    fn looking_around_never_leaves_the_drivers_seat() -> Result<(), String> {
        let mut h = on_apron()?;
        walk_to_cat(&mut h)?;
        let a = &mut h.game_mut().0;
        a.board();
        assert!(a.aboard());
        let front = a.view();
        let w = a.walker.ok_or("no driver")?;
        assert_eq!((front.x, front.y), (w.x(), w.y()));
        a.head = glam::vec2(1.2, -0.3);
        let turned = a.view();
        assert_eq!((front.x, front.y, front.h), (turned.x, turned.y, turned.h));
        assert!(front.axes.z_axis.dot(turned.axes.z_axis) < 0.6);
        Ok(())
    }

    #[test]
    fn radio_bearing_uses_the_last_landing_and_the_hull_not_head_yaw() -> Result<(), String> {
        let mut a = app(Clock::real(sky::wall()))?;
        a.start_at(&taylor(&a)?);
        let mut w = a.walker.ok_or("no camp")?;
        assert!(a.home(w, 0.).is_none());
        w.on.pos.x -= 100.;
        let east = a.home(w, 0.).ok_or("no signal")?;
        assert!((east.sin() - 1.).abs() < 1e-5);
        a.head.x = -1.;
        assert!(a.home(w, east).is_some_and(|a| a.cos() > 0.999));
        a.set_down(9e6, 9e6);
        assert!(a.home(w, east).is_some_and(|a| a.cos() > 0.999));
        Ok(())
    }

    fn taylor(a: &App) -> Result<crate::names::Name, String> {
        Ok(a.names
            .named("Taylor Valley")
            .ok_or("no Taylor Valley")?
            .clone())
    }

    #[test]
    fn hiding_the_field_instruments_keeps_the_map_usable() -> Result<(), String> {
        let mut a = app(Clock::real(sky::wall()))?;
        a.start_at(&taylor(&a)?);
        let r = Rect::new(0., 0., 1280., 720.);
        let mut small = Paint::new(r, 1.);
        let mut big = Paint::new(r, 3.);
        a.hide_instruments = true;
        a.draw_ui(&mut small, &mut big, r.w, r.h);
        assert!(!a.hint_shown() && small.marks.is_empty() && big.marks.is_empty());
        a.screen = Screen::Map;
        a.draw_ui(&mut small, &mut big, r.w, r.h);
        assert!(a.ui.targets().next().is_some() && !small.marks.is_empty());
        Ok(())
    }

    #[test]
    fn setting_down_from_the_map_shows_the_controls_and_counts_steps_afresh() -> Result<(), String>
    {
        let mut a = app(Clock::real(sky::wall()))?;
        // A minute on the map, and mid-stride from walking somewhere before.
        a.age = 60.0;
        a.set_down(1800., 1800.);
        let mut w = a.walker.ok_or("no land")?;
        let before = w;
        w.on.grounded = true;
        w.on.stride += 0.5;
        assert!(a.gait.advance(before, w));
        let n = taylor(&a)?;
        a.start_at(&n);
        assert!(a.screen == Screen::Walk);
        assert!(a.hint_shown(), "no controls shown after setting down");
        assert_eq!(a.gait, Gait::default());
        Ok(())
    }

    #[test]
    fn every_place_offered_sets_down_on_land_and_keeps_its_name_on_the_map() -> Result<(), String> {
        // Each map button: walking on land there, called by the place's own
        // name, also once back on the map (the Pole read Sur, Polo there).
        for (label, name) in PLACES {
            let mut a = app(Clock::real(sky::wall()))?;
            let n = a.names.named(name).ok_or("no such place")?.clone();
            a.start_at(&n);
            assert!(a.walker.is_some(), "{label}: not set down ({})", a.message);
            a.screen = Screen::Map;
            assert_eq!(a.place_name(), *name, "{label}");
        }
        Ok(())
    }

    #[test]
    fn by_the_ice_shelfs_front_the_walker_is_set_down_on_its_top_not_its_face() -> Result<(), String>
    {
        // Discovery Inlet lies off the Ross Ice Shelf's cliff: from wherever
        // near it the search for land starts, the walker is set down on the
        // shelf, never on the face (where it could neither climb, step down
        // nor slide). The same for a spot chosen on the map, every metre
        // across the face at 170 W. (The Bay of Whales's point is 10 km out
        // to sea in the data: the bay has calved away.)
        let mut a = app(Clock::real(sky::wall()))?;
        let n = a
            .names
            .named("Discovery Inlet")
            .ok_or("no Discovery Inlet")?
            .clone();
        let mut spots = Vec::new();
        for k in 0..16 {
            let (dx, dy) = (f64::from(k % 4) * 6.25, f64::from(k / 4) * 6.25);
            a.start_at(&crate::names::Name {
                x: n.x + dx,
                y: n.y + dy,
                ..n.clone()
            });
            spots.push((
                format!("Discovery Inlet, {dx} m east, {dy} m north"),
                a.walker,
            ));
        }
        // The barrier at 170 W crosses half its height 6477 m north of 78.46 S.
        let (x0, y0) = antarctica_tiles::proj::to_map(-78.46, -170.0);
        let (xn, yn) = antarctica_tiles::proj::north(x0, y0);
        for m in 0..16 {
            let d = 6465.0 + f64::from(m);
            a.set_down(x0 + xn * d, y0 + yn * d);
            spots.push((format!("{d} m north of 78.46 S"), a.walker));
        }
        let mut s = Sampler::new(&a.store);
        for (at, w) in spots {
            if let Some(w) = w {
                assert!(
                    crate::walker::stands(&mut s, w.x(), w.y()),
                    "{at}: set down on a cliff's face at {} m",
                    w.h()
                );
            } else {
                assert!(at.contains("north"), "{at}: not set down");
            }
        }
        Ok(())
    }

    #[test]
    fn go_sets_down_at_the_chosen_coordinates_as_spot_does() -> Result<(), String> {
        // Stepped to 77°36' S 163°00' E from the pole (the Dry Valleys' mouth):
        // go stands where --spot -77.6,163 does.
        let mut a = app(Clock::real(sky::wall()))?;
        for m in [600, 60, 60, 10, 10, 1, 1, 1, 1] {
            a.coords = a.coords.lat_by(m);
        }
        a.coords = a.coords.lon_by(163 * 60);
        assert_eq!(
            (a.coords.lat_text(), a.coords.lon_text()),
            ("77°36' S".into(), "163°00' E".into())
        );
        a.go();
        let mut b = app(Clock::real(sky::wall()))?;
        let (x, y) = proj::to_map(-77.6, 163.0);
        b.set_down(x, y);
        let (wa, wb) = (
            a.walker.ok_or("go: not set down")?,
            b.walker.ok_or("spot: not set down")?,
        );
        assert!((wa.x() - wb.x()).hypot(wa.y() - wb.y()) < 0.01 && wa.h() == wb.h());
        // On open sea: the map stays, and says so.
        let mut c = app(Clock::real(sky::wall()))?;
        c.coords = Coords::of(-70.0, -170.0);
        c.go();
        assert!(c.walker.is_none() && c.screen == Screen::Map && c.message.contains("open sea"));
        Ok(())
    }

    #[test]
    fn a_click_on_the_map_chooses_its_coordinates() -> Result<(), String> {
        // The map's middle is the pole; a point right of it lies at 90 E.
        let mut a = app(Clock::real(sky::wall()))?;
        a.map_rect = Rect::new(0.0, 0.0, 1000.0, 1000.0);
        a.click_map((700.0, 500.0));
        let (lat, lon) = a.coords.degrees();
        let (x, y) = crate::mapview::at(0.7, 0.5);
        let (la, lo) = proj::to_geo(x, y);
        assert!((lat - la).abs() <= 1.0 / 60.0 && (lon - lo).abs() <= 1.0 / 60.0);
        assert!((lon - 90.0).abs() < 1.0, "{lon}");
        Ok(())
    }

    #[test]
    fn a_click_on_the_map_beyond_60_s_is_refused_not_moved() -> Result<(), String> {
        // The map's corner lies north of 60 S: the click says so and
        // chooses nothing (it was moved to 60 S on its longitude).
        let mut a = app(Clock::real(sky::wall()))?;
        a.map_rect = Rect::new(0.0, 0.0, 1000.0, 1000.0);
        let before = a.coords;
        a.click_map((2.0, 2.0));
        assert_eq!(a.coords, before);
        assert!(
            a.walker.is_none() && a.message.contains("beyond"),
            "{}",
            a.message
        );
        Ok(())
    }

    #[test]
    fn the_marker_stays_on_the_map_whatever_the_coordinates() -> Result<(), String> {
        // At 60 S the coordinates lie past the map's edge: the marker is
        // held on the map, at its edge.
        let mut a = app(Clock::real(sky::wall()))?;
        a.map_rect = Rect::new(10.0, 10.0, 500.0, 500.0);
        for (lat, lon) in [
            (-60.0, 0.0),
            (-60.0, 90.0),
            (-60.0, -135.0),
            (-90.0, 0.0),
            (-75.0, 45.0),
        ] {
            a.coords = Coords::of(lat, lon);
            let (x, y) = a.marker();
            assert!(
                a.map_rect.contains((x, y)) || (x - 510.0).abs() < 1e-3 || (y - 510.0).abs() < 1e-3,
                "{lat}, {lon}: marker at {x}, {y}"
            );
        }
        Ok(())
    }

    #[test]
    fn the_chosen_coordinates_are_kept_between_runs() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("antarctica-kept-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut a = app(Clock::real(sky::wall()))?.keeping(Some(dir.clone()));
        assert_eq!(a.coords, Coords::default(), "nothing kept yet");
        a.choose(Coords::of(-79.9776, -81.9589));
        let b = app(Clock::real(sky::wall()))?.keeping(Some(dir.clone()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(b.coords, Coords::of(-79.9776, -81.9589));
        Ok(())
    }

    #[test]
    fn the_pyramid_view_sets_down_facing_the_peak() -> Result<(), String> {
        // Its button: 3 km south-east of the summit, on land, facing it,
        // at six in the morning by the sun there.
        let mut a = app(Clock::real(sky::wall()))?;
        let v = VIEWS.first().ok_or("no view")?;
        a.look_from(v);
        let w = a.walker.ok_or(format!("not set down ({})", a.message))?;
        let (tx, ty) = proj::to_map(v.at.0, v.at.1);
        let off = (tx - w.x()).hypot(ty - w.y());
        assert!((off - 3000.0).abs() < 300.0, "{off} m off");
        let toward = ((tx - w.x()).atan2(ty - w.y()) as f32).rem_euclid(std::f32::consts::TAU);
        let turn = (w.yaw() - toward)
            .abs()
            .min(std::f32::consts::TAU - (w.yaw() - toward).abs());
        assert!(turn < 0.01, "facing {} rad off the peak", turn);
        let sun_hour = (a.clock.time() / 3600.0 + v.at.1 / 15.0).rem_euclid(24.0);
        assert!((sun_hour - 6.0).abs() < 0.01, "at {sun_hour} h sun time");
        Ok(())
    }

    #[test]
    fn the_map_screen_fits_every_window_from_the_smallest_up() -> Result<(), String> {
        // Every button on screen, none over another, none over the credit
        // line, and no text cut, from the smallest window allowed up.
        for (w, h) in [
            (960.0, 540.0),
            (1280.0, 720.0),
            (1366.0, 768.0),
            (1600.0, 900.0),
            (1280.0, 1024.0),
            (1920.0, 1080.0),
            (2560.0, 1440.0),
            (3024.0, 1964.0),
            (3840.0, 2160.0),
            // Tall and wide.
            (960.0, 2160.0),
            (1280.0, 2160.0),
            (960.0, 1440.0),
            (2560.0, 1080.0),
            (3840.0, 1080.0),
        ] {
            let mut a = app(Clock::real(sky::wall()))?;
            a.message = "That is open sea. Choose land or ice.".into();
            // The streaming's corner mark at its longest.
            a.stream_work = Work::Fetching {
                name: "32_20".into(),
                done: 42,
                of: Some(100),
            };
            a.stream_tick(10.0);
            a.stream_text = (
                stream_words(&Work::Failed {
                    name: String::new(),
                    why: String::new(),
                }),
                0.0,
            );
            assert!(a.shown > 0.9);
            let dot = ui_dot(w, h);
            let mut small = Paint::new(Rect::new(0.0, 0.0, w, h), dot);
            let mut big = Paint::new(Rect::new(0.0, 0.0, w, h), dot * 3.0);
            a.draw_ui(&mut small, &mut big, w, h);
            assert_eq!(a.ui.clipped(), 0, "{w}x{h}: text cut");
            let rects: Vec<Rect> = a.ui.targets().map(|(r, _)| r).collect();
            let overlap = |p: &Rect, q: &Rect| {
                p.x < q.right() && q.x < p.right() && p.y < q.bottom() && q.y < p.bottom()
            };
            for (k, r) in rects.iter().enumerate() {
                assert!(
                    r.x >= 0.0 && r.y >= 0.0 && r.right() <= w + 0.5 && r.bottom() <= h + 0.5,
                    "{w}x{h}: {r:?} off screen"
                );
                assert!(
                    !overlap(r, &a.credit_rect),
                    "{w}x{h}: {r:?} over the credit line"
                );
                for q in rects.iter().skip(k + 1) {
                    assert!(
                        !overlap(r, q) || *q == a.map_rect || *r == a.map_rect,
                        "{w}x{h}: {r:?} over {q:?}"
                    );
                }
            }
            assert!(a.ui.targets().any(|(_, act)| *act == Act::Book));
            a.screen = Screen::Book(None);
            a.draw_ui(&mut small, &mut big, w, h);
            assert_eq!(a.ui.clipped(), 0, "{w}x{h}: fieldbook cut");
            for study in Study::ALL {
                assert!(a.ui.targets().any(|(r, act)| *act == Act::Launch(study)
                    && r.x >= 0.
                    && r.right() <= w
                    && r.y >= 0.
                    && r.bottom() <= h));
            }
            a.screen = Screen::Map;
            // The credits, page by page: nothing cut, and all of them there.
            let pages = a.credit_pages(&small, w, h);
            assert_eq!(
                pages.concat(),
                a.credits_text(),
                "{w}x{h}: the pages leave text out"
            );
            for k in 0..pages.len() {
                a.credits = Some(k);
                let mut small = Paint::new(Rect::new(0.0, 0.0, w, h), dot);
                let mut big = Paint::new(Rect::new(0.0, 0.0, w, h), dot * 3.0);
                a.draw_ui(&mut small, &mut big, w, h);
                assert_eq!(
                    a.ui.clipped(),
                    0,
                    "{w}x{h}: credits page {k} of {} cut",
                    pages.len()
                );
            }
            a.credits = None;
        }
        Ok(())
    }

    #[test]
    fn the_credits_are_one_click_away_and_name_every_source() -> Result<(), String> {
        let mut a = app(Clock::real(sky::wall()))?;
        let (w, h) = (1280.0, 720.0);
        let mut small = Paint::new(Rect::new(0.0, 0.0, w, h), 1.0);
        let mut big = Paint::new(Rect::new(0.0, 0.0, w, h), 3.0);
        a.draw_ui(&mut small, &mut big, w, h);
        assert!(
            a.ui.targets().any(|(_, act)| *act == Act::Credits),
            "no credits button"
        );
        a.credits = Some(0);
        let text = a.credits_text();
        for needed in [
            "Howat",
            "DEMs provided by the Byrd Polar",
            "Gerrish",
            "Composite Gazetteer",
            "EGM96",
            "CC BY 4.0",
            "Changed here",
        ] {
            assert!(text.contains(needed), "the credits lack {needed}");
        }
        Ok(())
    }

    #[test]
    fn the_licence_text_is_beside_the_data() -> Result<(), String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let text = std::fs::read_to_string(dir.join("CC-BY-4.0.txt"))
            .map_err(|e| format!("CC-BY-4.0.txt: {e}"))?;
        assert!(
            text.contains("Attribution 4.0 International")
                && text.contains("Section 3 -- License Conditions.")
        );
        Ok(())
    }

    #[test]
    fn the_summit_and_dome_places_stand_at_their_data_tops() -> Result<(), String> {
        // Each offered summit or dome: set down within a few metres of the
        // highest ground of the data within 5 km (Dome Argus once stood 73 km
        // off its top, at a gazetteer position given in whole degrees).
        for (label, name) in PLACES {
            let mut a = app(Clock::real(sky::wall()))?;
            let n = a.names.named(name).ok_or("no such place")?.clone();
            if !(crate::names::is_summit(&n.kind) || n.kind.contains("Dome")) {
                continue;
            }
            a.start_at(&n);
            let w = a.walker.ok_or("not set down")?;
            let mut s = Sampler::new(&a.store);
            let mut top = f32::MIN;
            for j in -25..=25 {
                for i in -25..=25 {
                    let (x, y) = (n.x + f64::from(i) * 200.0, n.y + f64::from(j) * 200.0);
                    top = top.max(s.data(x, y, Level::Fine).h);
                }
            }
            assert!(
                w.h() as f32 > top - 40.0,
                "{label}: set down at {:.0} m, the top near it is {top:.0} m",
                w.h()
            );
        }
        // And Dome Argus is the ice sheet's top: 4,091 m in REMA (it read
        // 4,052 m when set down at the whole-degree position).
        let mut a = app(Clock::real(sky::wall()))?;
        let n = a.names.named("Dome Argus").ok_or("no Dome Argus")?.clone();
        a.start_at(&n);
        let h = a.walker.map_or(0.0, |w| w.h());
        assert!((4080.0..4100.0).contains(&h), "Dome Argus at {h:.0} m");
        Ok(())
    }

    #[test]
    fn setting_down_at_a_station_is_on_the_snow_beside_it_not_on_a_roof() -> Result<(), String> {
        let mut a = app(Clock::real(sky::wall()))?;
        let n = a
            .names
            .named("Amundsen Scott South Pole Station")
            .ok_or("no station")?
            .clone();
        a.start_at(&n);
        let w = a.walker.ok_or("not set down")?;
        assert!(
            a.stations.roof(w.x(), w.y()).is_none(),
            "set down on a roof"
        );
        assert!(
            a.stations.near(w.x(), w.y(), 500.0).count() >= 4,
            "no station around"
        );
        Ok(())
    }

    #[test]
    fn standing_on_a_named_summit_the_place_is_the_summit() -> Result<(), String> {
        // Erebus's top is its crater: the gazetteer's Inner Crater is nearer
        // than Mount Erebus's point, but the place chosen is Mount Erebus.
        let mut a = app(Clock::real(sky::wall()))?;
        let n = a
            .names
            .named("Mount Erebus")
            .ok_or("no Mount Erebus")?
            .clone();
        a.start_at(&n);
        assert_eq!(a.place_name(), "Mount Erebus");
        Ok(())
    }

    /// A picture: width, height, RGBA.
    type Shot = (u32, u32, Vec<u8>);

    /// A picture of `place` at `at` (UTC), the eye turned by `turns` mouse
    /// eighths of a turn with a picture after each; `None` with no GPU.
    fn pictures(place: &str, at: &str, turns: usize) -> Result<Option<Vec<Shot>>, String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let store = Arc::new(Store::open(&dir)?);
        let names = Names::parse(
            &std::fs::read_to_string(dir.join("names.tsv")).map_err(|e| e.to_string())?,
        );
        // A gazetteer name, or "lat,lon" for a point of no name.
        let spot = place
            .split_once(',')
            .and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?)));
        let n = match spot {
            Some((lat, lon)) => {
                let (x, y) = proj::to_map(lat, lon);
                crate::names::Name {
                    name: place.into(),
                    kind: String::new(),
                    lat,
                    lon,
                    x,
                    y,
                }
            }
            None => names.named(place).ok_or("no such place")?.clone(),
        };
        let t = sky::parse(at).ok_or("bad time")?;
        let made = window::Script::new(
            &crate::config(),
            move || {
                let mut a = App::new(store, names, Clock::at(t, sky::wall()), None).scripted(true);
                a.start_at(&n);
                // Measure the land, not the dark instrument tape over it.
                a.hide_instruments = true;
                Ok(a)
            },
            [640, 360].try_into().unwrap(),
            true,
        );
        let Ok(mut s) = made else {
            eprintln!("no GPU here: not run");
            return Ok(None);
        };
        // A folder of each test's own (tests run side by side), beside the
        // test program in the target folder (never the system's /tmp).
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let tmp = exe
            .parent()
            .ok_or("the test program has no folder")?
            .join(format!(
                "antarctica-test-{}-{}-{}",
                std::process::id(),
                place.replace(' ', "-"),
                at.replace(':', "")
            ));
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        s.command("frames 2", &|| false)?;
        for k in 0..=turns {
            if k > 0 {
                // An eighth of a turn (0.0022 radians a count).
                s.command("move 357 0", &|| false)?;
            }
            let path = tmp.join(format!("{k}.png"));
            s.command(&format!("shot {}", path.display()), &|| false)?;
            let file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
            let mut dec = png::Decoder::new(std::io::BufReader::new(file));
            dec.set_transformations(png::Transformations::EXPAND);
            let mut r = dec.read_info().map_err(|e| e.to_string())?;
            let mut buf = vec![0; r.output_buffer_size().unwrap_or(0)];
            let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
            buf.truncate(info.buffer_size());
            out.push((info.width, info.height, buf));
        }
        let _ = std::fs::remove_dir_all(&tmp);
        Ok(Some(out))
    }

    /// Brightness (0..1, as shown) of the pixels in rows `from`..`to` (shares of the height).
    fn brightness(p: &Shot, from: f32, to: f32) -> Vec<f32> {
        let (w, h, px) = p;
        let (r0, r1) = ((*h as f32 * from) as usize, (*h as f32 * to) as usize);
        px.as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(i, _)| (r0..r1).contains(&(i / *w as usize)))
            .map(|(_, c)| {
                let v = |k: usize| f32::from(c.get(k).copied().unwrap_or(0)) / 255.0;
                0.2126 * v(0) + 0.7152 * v(1) + 0.0722 * v(2)
            })
            .collect()
    }

    #[test]
    fn snow_in_the_shade_of_a_valley_still_reads_as_snow() -> Result<(), String> {
        // Lake Vanda near local midnight: the sun 11 degrees up behind the
        // valley's wall, the lake ice all in shade: lit by the sky, not a hole.
        let Some(shots) = pictures("Lake Vanda", "2026-12-15T13:00Z", 0)? else {
            return Ok(());
        };
        let shot = shots.first().ok_or("no picture")?;
        let ground = brightness(shot, 0.75, 0.95);
        let mean = ground.iter().sum::<f32>() / ground.len().max(1) as f32;
        assert!(mean > 0.42, "the shaded snow shows at {mean:.2}");
        Ok(())
    }

    #[test]
    fn the_flat_plateau_has_no_false_shadows_seams_or_stripes() -> Result<(), String> {
        // The polar plateau 33 km from the Pole at 23 degrees of sun: snow as
        // flat as anywhere on Earth (the Pole's station is drawn within 20 km).
        quiet_snow("-89.7,0.0", "2026-12-15T09:00Z", 0.53)
    }

    #[test]
    fn lake_ice_has_no_stripes_at_any_heading() -> Result<(), String> {
        // Lake Vanda at local noon, eight headings (the tester's stripes
        // fanned to the horizon at two of them).
        quiet_snow("Lake Vanda", "2026-12-15T01:14Z", 0.62)
    }

    #[test]
    fn the_status_says_what_the_feet_stand_on() -> Result<(), String> {
        let mut a = app(Clock::at(sky::unix_of(2026, 12, 15, 1, 0), sky::wall()))?;
        let n = taylor(&a)?;
        a.start_at(&n);
        let line = a.status_line();
        // One of the grounds a step knows (Taylor Valley's floor, swept by
        // the katabatic wind off the ice sheet, is blue ice).
        assert!(
            crate::sound::Ground::ALL
                .iter()
                .any(|g| line.contains(&format!("ground {}", g.name()))),
            "{line}"
        );
        Ok(())
    }

    /// Eight headings of `place` at `at`: below row share `from` the snow
    /// has no patch much darker than itself, no bands, and no stripes
    /// fanning to the horizon (brightness that keeps along the rays to the
    /// vanishing point and changes across them).
    fn quiet_snow(place: &str, at: &str, from: f32) -> Result<(), String> {
        let Some(shots) = pictures(place, at, 7)? else {
            return Ok(());
        };
        for (k, shot) in shots.iter().enumerate() {
            let mut ground = brightness(shot, from, 0.97);
            ground.sort_by(f32::total_cmp);
            let median = ground.get(ground.len() / 2).copied().unwrap_or(0.0);
            // Nothing much darker than the snow around it (no shadow where nothing casts one)...
            let low = ground.get(ground.len() / 500).copied().unwrap_or(0.0);
            assert!(
                low > 0.75 * median,
                "view {k}: a patch at {low:.2} in snow at {median:.2}"
            );
            // ...the snow near the eye quiet, not banded...
            let mean = ground.iter().sum::<f32>() / ground.len().max(1) as f32;
            let sd = (ground.iter().map(|v| (v - mean).powi(2)).sum::<f32>()
                / ground.len().max(1) as f32)
                .sqrt();
            assert!(
                sd < 0.05,
                "view {k}: the snow varies by {sd:.3} around {mean:.2}"
            );
            // ...and not fanning: brightness changing across the rays to the
            // vanishing point no more than a little beyond how it changes
            // along them (an even texture on the ground changes as much both ways).
            let (along, across) = fanning(shot);
            assert!(
                across - along < 0.002,
                "view {k}: stripes fan to the horizon (across {across:.4}, along {along:.4})"
            );
        }
        Ok(())
    }

    #[test]
    fn crevasses_where_the_ice_stretches_weakly_are_still_openings() -> Result<(), String> {
        // The Lambert Glacier stretches less than the Byrd's margin: fewer or
        // narrower slots, but each a dark blue opening, not a pale stripe
        // painted on the snow (the slots were once blended in by the rate).
        let Some(shots) = pictures("Lambert Glacier", "2026-12-15T05:00Z", 7)? else {
            return Ok(());
        };
        let blue_dark = shots
            .iter()
            .flat_map(|(w, h, px)| {
                let start = (*w * *h / 2 * 4) as usize;
                px.get(start..).unwrap_or(&[]).as_chunks::<4>().0.to_vec()
            })
            .filter(|c| {
                let [r, g, b, _] = c.map(|v| f32::from(v) / 255.0);
                0.2126 * r + 0.7152 * g + 0.0722 * b < 0.5 && b > r + 0.1
            })
            .count();
        assert!(
            blue_dark > 200,
            "{blue_dark} dark blue slot pixels at the Lambert Glacier"
        );
        // From every side, a slot is an opening with a hard edge, not a
        // pale soft band (a slot seen across its run once showed as a broad
        // shade where neighbouring cells blended their slots): where a view
        // holds a slot, few pixels sit between it and the snow.
        for (k, shot) in shots.iter().enumerate() {
            let mut ground = brightness(shot, 0.6, 0.97);
            ground.sort_by(f32::total_cmp);
            let median = ground.get(ground.len() / 2).copied().unwrap_or(0.0);
            let dark = ground.iter().filter(|&&l| l < 0.5 * median).count();
            let pale = ground
                .iter()
                .filter(|&&l| (0.5 * median..0.85 * median).contains(&l))
                .count();
            assert!(
                dark < 500 || pale * 8 < dark,
                "view {k}: {pale} pale pixels beside {dark} dark ones"
            );
        }
        Ok(())
    }

    /// How much the ground's brightness changes along the rays to the
    /// vanishing point (the middle of the picture, the eye level) and across
    /// them, a pixel on average, in the lower quarter of the picture.
    fn fanning(shot: &Shot) -> (f32, f32) {
        let (w, h, px) = shot;
        let (w, h) = (*w as i64, *h as i64);
        let at = |x: i64, y: i64| -> Option<f32> {
            if !(0..w).contains(&x) || !(0..h).contains(&y) {
                return None;
            }
            let i = ((y * w + x) * 4) as usize;
            let v = |k: usize| f32::from(px.get(i + k).copied().unwrap_or(0)) / 255.0;
            Some(0.2126 * v(0) + 0.7152 * v(1) + 0.0722 * v(2))
        };
        let (vx, vy) = (w as f32 / 2.0, h as f32 / 2.0);
        let step = w as f32 / 128.0;
        let (mut along, mut across, mut n) = (0.0f32, 0.0f32, 0.0f32);
        for y in (h * 70 / 100..h * 95 / 100).step_by(2) {
            for x in (w * 15 / 100..w * 85 / 100).step_by(2) {
                let (dx, dy) = (x as f32 - vx, y as f32 - vy);
                let s = step / dx.hypot(dy).max(1.0);
                let (Some(l), Some(a), Some(c)) = (
                    at(x, y),
                    at((x as f32 - dx * s) as i64, (y as f32 - dy * s) as i64),
                    at((x as f32 - dy * s) as i64, (y as f32 + dx * s) as i64),
                ) else {
                    continue;
                };
                along += (a - l).abs();
                across += (c - l).abs();
                n += 1.0;
            }
        }
        (along / n.max(1.0), across / n.max(1.0))
    }

    #[test]
    fn a_click_on_open_water_stays_on_the_map_and_says_so() -> Result<(), String> {
        let mut a = app(Clock::real(sky::wall()))?;
        // The Southern Ocean north of the Ross Sea.
        let (x, y) = proj::to_map(-70.0, 180.0);
        a.set_down(x, y);
        assert!(
            a.screen == Screen::Map && a.walker.is_none(),
            "set down on water"
        );
        assert!(!a.message.is_empty());
        Ok(())
    }

    #[test]
    fn the_suns_disc_is_the_sun_when_the_moon_lights_the_land() -> Result<(), String> {
        // McMurdo at midwinter midnight: the sun far below, the moon the light.
        let mut a = app(Clock::at(sky::unix_of(2026, 6, 21, 12, 0), sky::wall()))?;
        let n = taylor(&a)?;
        a.start_at(&n);
        let v = a.view();
        assert!(
            v.sun_disc.y < -0.2,
            "the sun is well below the horizon: {:?}",
            v.sun_disc
        );
        assert!(
            v.sun.dot(v.sun_disc) < 0.999,
            "the land's light is the sun's disc: {:?} {:?}",
            v.sun,
            v.sun_disc
        );
        Ok(())
    }

    /// The game on the repository's data, its 32 m tiles kept in a new
    /// folder, fetching from `stub`.
    fn streaming_app(
        name: &str,
        stub: Arc<crate::stream::tests::Stub>,
    ) -> Result<(App, std::path::PathBuf), String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let kept =
            std::env::temp_dir().join(format!("antarctica-app-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&kept);
        std::fs::create_dir_all(kept.join("32m")).map_err(|e| e.to_string())?;
        let store = Arc::new(Store::open(&dir)?.with_full(&kept));
        let a = App::new(store, Names::parse(""), Clock::real(sky::wall()), None)
            .keeping(Some(kept.clone()))
            .streaming(stub);
        Ok((a, kept))
    }

    fn on_apron() -> Result<window::Headless<Walk>, String> {
        let mut a = app(Clock::real(sky::wall()))?;
        a.outfit()?;
        a.port(true);
        let mut h = window::Headless::new(&window::Config::new("port"), Walk(a))?;
        h.frame(std::time::Duration::from_millis(20))?;
        Ok(h)
    }

    fn tap(h: &mut window::Headless<Walk>, key: KeyCode) -> Result<(), String> {
        h.input(|i| i.press(Button::Key(key)));
        h.frame(std::time::Duration::from_millis(17))?;
        h.input(|i| i.release(Button::Key(key)));
        h.frame(std::time::Duration::from_millis(17))
    }

    fn walk_to_cat(h: &mut window::Headless<Walk>) -> Result<(), String> {
        let a = &mut h.game_mut().0;
        let cat = a.yard.cat().ok_or("no cat")?.tractor();
        let w = a.walker.as_mut().ok_or("no walker")?;
        w.set_yaw((cat.x - w.x()).atan2(cat.y - w.y()) as f32);
        h.input(|i| {
            i.press(Button::Key(KeyCode::KeyW));
            i.press(Button::Key(KeyCode::ShiftLeft));
        });
        for _ in 0..150 {
            h.frame(std::time::Duration::from_millis(50))?;
            let (x, y) = h.game().0.here();
            if (cat.x - x).hypot(cat.y - y) < 2.8 {
                break;
            }
        }
        h.input(|i| {
            i.release(Button::Key(KeyCode::KeyW));
            i.release(Button::Key(KeyCode::ShiftLeft));
        });
        h.frame(std::time::Duration::from_millis(17))
    }

    #[test]
    fn a_drop_on_the_motor_pool_still_requires_a_walk_to_a_door() -> Result<(), String> {
        let mut h = on_apron()?;
        let a = &mut h.game_mut().0;
        let targets: Vec<_> = a
            .stations
            .parked
            .iter()
            .flat_map(|h| h.all())
            .chain(a.stations.port.iter().flat_map(|p| p.houses()))
            .map(|b| (b.x, b.y))
            .collect();
        for (x, y) in targets {
            a.set_down(x, y);
            let w = a.walker.as_mut().ok_or("missing transfer")?;
            w.on.grounded = true;
            assert!(
                !a.stations
                    .near(w.x(), w.y(), 10.)
                    .any(|b| b.covers(w.x(), w.y(), 0.3))
            );
            a.board();
            assert!(a.cab().is_none(), "transfer bypassed walk-up");
        }
        Ok(())
    }

    #[test]
    fn leaving_a_moving_cat_separates_driver_and_machine() -> Result<(), String> {
        use KeyCode::*;
        let mut h = on_apron()?;
        walk_to_cat(&mut h)?;
        tap(&mut h, KeyE)?;
        h.input(|i| i.press(Button::Key(KeyW)));
        for _ in 0..48 {
            h.frame(std::time::Duration::from_millis(50))?;
        }
        h.input(|i| i.release(Button::Key(KeyW)));
        let driver = h.game().0.here();
        tap(&mut h, Enter)?;
        let a = &h.game().0;
        assert!(a.cab().is_none() && a.walker.is_some_and(|w| !w.on.grounded && w.speed() > 1.));
        let released = a.yard.cat().ok_or("no coasting cat")?.tractor();
        tap(&mut h, KeyM)?;
        assert_eq!(h.game().0.screen, Screen::Walk);
        for _ in 0..100 {
            h.frame(std::time::Duration::from_millis(50))?;
        }
        let a = &h.game().0;
        let after = a.yard.cat().ok_or("lost cat")?.tractor();
        assert!((released.x - after.x).hypot(released.y - after.y) > 1.);
        assert!(a.walker.is_some_and(|w| w.on.grounded) && !a.life.dead());
        assert_ne!(a.here(), driver);
        Ok(())
    }

    #[test]
    fn fatal_fall_holds_the_scene_until_an_explicit_new_expedition() -> Result<(), String> {
        use KeyCode::*;
        let mut h = on_apron()?;
        let port = h.game().0.here();
        walk_to_cat(&mut h)?;
        let w = h.game_mut().0.walker.as_mut().ok_or("no walker")?;
        w.on.pos.y += 26.;
        w.on.grounded = false;
        let site = h.game().0.here();
        for _ in 0..75 {
            h.frame(std::time::Duration::from_millis(50))?;
        }
        assert!(h.game().0.life.dead());
        for key in [KeyM, KeyR, Enter, KeyE, KeyW, KeyF] {
            tap(&mut h, key)?;
        }
        let a = &h.game().0;
        assert_eq!(a.screen, Screen::Walk);
        assert!(a.life.dead() && a.cab().is_none());
        let (x, y) = a.here();
        assert!((x - site.0).hypot(y - site.1) < 1.);
        tap(&mut h, KeyN)?;
        let a = &h.game().0;
        assert!(!a.life.dead() && a.here() == port && a.yard.wrecks() == 0);
        Ok(())
    }

    #[test]
    fn only_a_walk_up_can_board_and_only_a_new_expedition_replaces_the_fleet() -> Result<(), String>
    {
        use KeyCode::*;
        let mut h = on_apron()?;
        let start = h.game().0.here();
        for key in [KeyV, KeyB, KeyC, KeyH, Enter, KeyE] {
            tap(&mut h, key)?;
            let a = &h.game().0;
            assert!(a.cab().is_none() && a.stations.parked.len() == 4);
        }
        walk_to_cat(&mut h)?;
        tap(&mut h, KeyE)?;
        let a = &h.game().0;
        assert!(a.aboard() && a.status_line().contains("leg roam"));
        let (idle, close) = a
            .traverse
            .as_ref()
            .ok_or("no cat")?
            .motor(a.walker.ok_or("no cab")?);
        assert!(idle.revs > 700. && close > 0.);
        let before = a.here();
        for key in [KeyM, KeyR, KeyX, KeyP, KeyM] {
            tap(&mut h, key)?;
        }
        assert!(h.game().0.aboard() && h.game().0.here() == before);
        h.input(|i| i.press(Button::Key(KeyW)));
        for _ in 0..50 {
            h.frame(std::time::Duration::from_millis(50))?;
        }
        assert!(h.game().0.aboard());
        h.input(|i| {
            i.release(Button::Key(KeyW));
            i.press(Button::Key(Space));
        });
        for _ in 0..60 {
            h.frame(std::time::Duration::from_millis(50))?;
        }
        h.input(|i| i.release(Button::Key(Space)));
        let parked = h.game().0.here();
        assert!((before.0 - parked.0).hypot(before.1 - parked.1) > 4.);
        tap(&mut h, Enter)?;
        assert!(!h.game().0.aboard());
        tap(&mut h, KeyE)?;
        assert!(h.game().0.aboard() && h.game().0.here() == parked);
        for key in [Enter, KeyM, KeyR, KeyV, KeyE] {
            tap(&mut h, key)?;
        }
        let a = &h.game().0;
        let t = a.yard.cat().ok_or("lost parked cat")?;
        assert_eq!((t.tractor().x, t.tractor().y), parked);
        assert!(t.motor(a.walker.ok_or("no walker")?).1 < close * 0.5);
        assert!(a.cab().is_none() && a.here() == start);
        for key in [KeyM, KeyN] {
            tap(&mut h, key)?;
        }
        let cat = h.game().0.yard.cat().ok_or("no new fleet")?.tractor();
        assert_eq!((cat.x, cat.y), before);
        Ok(())
    }

    #[test]
    fn traverse_keeps_the_parked_cats_terrain_static() -> Result<(), String> {
        let stub = Arc::new(crate::stream::tests::Stub::new());
        let (mut a, kept) = streaming_app("static-survey", stub)?;
        assert!(a.stream.is_some());
        a.traverse();
        assert!(a.inside() && !a.aboard());
        assert!(a.stream.is_none(), "no tile arrivals on the traverse");
        a.set_down(1800.0, 1800.0);
        assert!(a.traverse.is_none() && a.stream.is_some());
        drop(a);
        std::fs::remove_dir_all(kept).map_err(|e| e.to_string())
    }

    #[test]
    fn new_32_m_data_under_the_walker_eases_the_eye_onto_it_without_a_jump() -> Result<(), String> {
        // By the Pole, its 32 m tile served 400 m above the 500 m data's
        // ice (as REMA's are not, but a jump would show).
        let key = (32, 32);
        let stub = Arc::new(crate::stream::tests::Stub::new());
        let (x, y) = (1800.0, 1800.0);
        let ice = {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
            let store = Store::open(&dir)?;
            Sampler::new(&store).ground(x, y, 3.125).h
        };
        stub.serve(key, 64, ice + 400.0)?;
        let (mut a, kept) = streaming_app("ease", stub)?;
        a.walker = Walker::set_down(&mut Sampler::new(&a.store), x, y, 0.0);
        if let Some(w) = &mut a.walker {
            w.on.pos.y = f64::from(ice);
            w.on.grounded = true;
            a.screen = Screen::Photo(Photo::Finder(Lens::Normal));
        }
        a.stream_tick(0.02);
        let store = a.store.clone();
        assert!(crate::stream::tests::until(|| store.has(
            Level::Fine,
            key.0,
            key.1
        )));
        let eye = a.view().h;
        // The finder holds the observer still. A movement step must not
        // be needed to lift the feet before easing the eye.
        a.stream_tick(0.0);
        let ground = f64::from(Sampler::new(&a.store).ground(x, y, 3.125).h);
        // (The stub's heights are above the ellipsoid, as REMA's: the
        // geoid at the Pole, -29.5 m, comes off.)
        assert!((ground - f64::from(ice) - 430.0).abs() < 2.0, "{ground}");
        assert!((a.walker.ok_or("no observer")?.h() - ground).abs() < 0.05);
        assert!(
            (a.view().h - eye).abs() < 0.05,
            "{} after {eye}",
            a.view().h
        );
        // Held while the land waits to fade in.
        a.stream_tick(0.5);
        assert!((a.view().h - eye).abs() < 0.05, "{}", a.view().h);
        // The land begins to fade in (Renderer::start_fades): so does the eye.
        let start = std::time::Instant::now();
        let duration = std::time::Duration::from_secs_f32(crate::render::FADE);
        a.lift.1 = Some(start);
        let standing = ground + crate::walker::EYE;
        // A delayed frame must not leave the finder below the rising
        // surface. No extra simulation steps are needed to track it.
        let half = standing + a.lift_at(start + duration / 2);
        assert!((half - (standing + eye) * 0.5).abs() < 0.05, "{half}");
        assert!(a.lift_at(start + duration).abs() < 0.05);
        // Cleared, with the downloads off: the tiles are gone from the disk
        // and the land, and none is fetched again.
        a.set_streaming(false);
        assert!(a.cache_bytes > 0);
        a.forget_cache();
        assert!(!a.store.has(Level::Fine, key.0, key.1));
        assert_eq!(a.cache_bytes, 0);
        assert!(!kept.join(Level::Fine.file(key.0, key.1)).exists());
        let _ = std::fs::remove_dir_all(&kept);
        Ok(())
    }

    #[test]
    fn bad_download_settings_neither_fetch_nor_get_replaced() -> Result<(), String> {
        let stub = Arc::new(crate::stream::tests::Stub::new());
        let (a, kept) = streaming_app("bad-setting", stub.clone())?;
        let path = kept.join(STREAMING);
        let chosen = Coords::of(-80.0, 60.0);
        for bytes in [b"off\xff".as_slice(), b"o", b""] {
            std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
            for args in [
                vec!["--stream".into()],
                vec!["--stream".into(), "--offline".into()],
            ] {
                let mut b = App::new(
                    a.store.clone(),
                    Names::parse(""),
                    Clock::real(sky::wall()),
                    None,
                )
                .keeping(Some(kept.clone()));
                if crate::fetches(&args) {
                    b = b.streaming(stub.clone());
                }
                b.walker = Walker::set_down(&mut Sampler::new(&b.store), 1800.0, 1800.0, 0.0);
                assert!(b.walker.is_some());
                b.stream_tick(0.05);
                assert!(!b.streaming && b.stream.is_none());
                assert!(!b.settings_warning.is_empty());
                b.set_streaming(true);
                if !crate::fetches(&args) {
                    b.stream_tick(0.05);
                    assert!(b.stream.is_none(), "--offline overrides the toggle");
                }
                b.set_streaming(false);
                assert_eq!(std::fs::read(&path).map_err(|e| e.to_string())?, bytes);
                b.choose(chosen);
            }
        }
        assert_eq!(stub.asked.load(std::sync::atomic::Ordering::Relaxed), 0);
        assert_eq!(
            app(Clock::real(sky::wall()))?
                .keeping(Some(kept.clone()))
                .coords,
            chosen
        );
        let _ = std::fs::remove_dir_all(kept);
        Ok(())
    }

    #[test]
    fn bad_coordinates_are_preserved_without_blocking_download_preferences() -> Result<(), String> {
        let (a, kept) = streaming_app("bad-coords", Arc::new(crate::stream::tests::Stub::new()))?;
        let path = kept.join(COORDINATES);
        for bytes in [b"\xff".as_slice(), b"-6000 42"] {
            std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
            let mut b = App::new(
                a.store.clone(),
                Names::parse(""),
                Clock::real(sky::wall()),
                None,
            )
            .keeping(Some(kept.clone()));
            b.choose(Coords::of(-80.0, 60.0));
            b.set_streaming(false);
            assert_eq!(std::fs::read(&path).map_err(|e| e.to_string())?, bytes);
            assert!(
                !app(Clock::real(sky::wall()))?
                    .keeping(Some(kept.clone()))
                    .streaming
            );
        }
        let _ = std::fs::remove_dir_all(kept);
        Ok(())
    }

    #[test]
    fn the_downloads_setting_is_kept_and_off_nothing_is_fetched() -> Result<(), String> {
        let stub = Arc::new(crate::stream::tests::Stub::new());
        let (mut a, kept) = streaming_app("setting", stub.clone())?;
        assert!(a.streaming && a.stream.is_some(), "on unless turned off");
        a.set_streaming(false);
        assert!(a.stream.is_none());
        // Next run: still off, and walking about asks the host for nothing.
        let store = a.store.clone();
        let mut b = App::new(store, Names::parse(""), Clock::real(sky::wall()), None)
            .keeping(Some(kept.clone()))
            .streaming(stub.clone());
        assert!(!b.streaming && b.stream.is_none());
        b.walker = Walker::set_down(&mut Sampler::new(&b.store), 1800.0, 1800.0, 0.0);
        for _ in 0..20 {
            b.stream_tick(0.05);
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(stub.asked.load(std::sync::atomic::Ordering::Relaxed), 0);
        let _ = std::fs::remove_dir_all(&kept);
        Ok(())
    }
}
