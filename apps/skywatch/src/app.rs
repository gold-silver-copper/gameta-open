//! SKYWATCH's state: the view and how it moves (fly-tos, follow, chase and
//! cockpit), the selection, the open panel, replay, and the live data
//! turned into the layers' inputs. Input arrives as [`Act`]s (from keys,
//! the touchpad or the scripted tour), the frame is [`App::step`] then
//! [`App::geo_frame`] and [`crate::paint`].

use crate::convert::{self, lin};
use crate::fleet::Surface;
use crate::layers;
use crate::settings::Settings;
use engine::geo::lines::Line;
use engine::geo::points::{Point, Pulse, Shape};
use engine::geo::proj::LocalCam;
use engine::geo::quality::{Governor, Level, Quality};
use engine::geo::surface::Grid;
use engine::geo::{Feed, GeoFrame, Layers, ProjView, Projection, Side, sun};
use skyfeeds::geo::{self, LatLon, Reach};
use skyfeeds::traffic::{Track, Traffic};
use skyfeeds::{Feeds, imagery};
use std::sync::Arc;

/// How the camera works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cam {
    /// The globe or a map, driven by the viewer.
    Map,
    /// Behind and above the selected plane.
    Chase,
    /// From the selected plane, looking along its track.
    Cockpit,
}

/// The panel open on the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    None,
    /// His sky: over home now, the house log, passes and launches (tabs).
    Sky,
    Layers,
    Search,
    Board,
    Settings,
    /// A list of things to choose from (see [`Things`]).
    Things,
}

/// What the list of things is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Things {
    /// Several things under a click: a small chooser by the pointer.
    Here([f32; 2]),
    /// Everything under the middle of the screen (W).
    Middle,
    /// A layer's items, nearest the view first.
    Layer(&'static str),
}

/// Something drawn that a click acts on. Paint records each with its box
/// every frame ([`Painted`]), so a click acts on exactly what was drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    /// Row `i` of the open list panel (the keyboard's cursor goes there),
    /// with the plane the row showed (a live list may have moved since).
    Row(usize, Option<u32>),
    /// Tab `i` over the open panel.
    Tab(usize),
    /// A plane named in a row (Worth a look).
    Plane(u32),
    /// A key-strip chip: what its key does.
    Key(Act),
    /// The legend's title: open or fold it.
    Legend,
}

/// What the last frame drew that the pointer can meet.
#[derive(Clone, Debug, Default)]
pub struct Painted {
    /// Clickable boxes (window pixels: x, y, w, h), in drawing order.
    pub hits: Vec<([f32; 4], Hit)>,
    /// Every panel's box: clicks and scrolls there never reach the map.
    pub boxes: Vec<[f32; 4]>,
    /// The open list panel's box (a scroll over it moves the list).
    pub list: Option<[f32; 4]>,
}

pub fn inside(r: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[0] <= r[0] + r[2] && p[1] >= r[1] && p[1] <= r[1] + r[3]
}

/// A screen over everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    None,
    Help,
    Credits,
    Welcome,
}

/// What the viewer (or the tour) asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Pan or turn by window pixels.
    Pan(f32, f32),
    /// Zoom by wheel notches (+ in) at a window pixel (or the centre).
    Zoom(f32, Option<[f32; 2]>),
    /// Move the open list by wheel notches (+ up).
    Scroll(f32),
    /// Select what is under a window pixel.
    Click([f32; 2]),
    NextPlane,
    PrevPlane,
    Select(u32),
    /// Enter: follow, or take the list's choice.
    Enter,
    Back,
    NextProjection,
    PrevProjection,
    Globe,
    Home,
    Toggle(Panel),
    Chase,
    Cockpit,
    Replay,
    Help,
    UiScale(f32),
    Up,
    Down,
    Left,
    Right,
    /// Space.
    Space,
    /// A typed character (search, layer keys).
    Char(char),
    Backspace,
    /// Open the photo's page (Planespotters asks the photo to lead there).
    OpenPhoto,
    /// The tour's own: show the nearest plane to home with its card.
    SelectNearHome,
    /// The tour's own: turn a layer on or off.
    Layer(&'static str, bool),
    /// The tour's own: a projection by name.
    Projection(Projection),
    /// TV mode on or off.
    Tv,
    /// The credits screen.
    Credits,
    /// The tour's own: an overlay.
    Show(Overlay),
    /// The pointer moved to a window pixel (it names what it rests on).
    Pointer([f32; 2]),
    /// W: everything under the middle of the screen.
    What,
    /// N / Shift+N: the next / previous thing near the middle.
    NextThing,
    PrevThing,
    /// M: the colour legend open or folded.
    Legend,
    /// Space: the nearest plane over home, selected with its card.
    OverMe,
    /// V: the full card or a slim strip (remembered).
    Card,
    /// The tour's own: a click, or the pointer, where a place is drawn.
    ClickAt(f64, f64),
    PointAt(f64, f64),
    /// The tour's own: a layer's list (Enter on its row).
    LayerList(&'static str),
    /// The tour's own: the plane nearest a place (within 6 km) going at
    /// least this fast (m/s), on the ground when the height is 0, else at
    /// most this high (m).
    SelectNear(f64, f64, f64, f64),
    /// The tour's own: the plane nearest home whose height is between these
    /// (m), heard lately (false) or not heard for over a minute (true).
    SelectBand(f64, f64, bool),
    /// The tour's own: every layer on (true), or the start's set again.
    EveryLayer(bool),
    /// The tour's own: the globe over the night side, where the Sun set.
    NightSide,
}

/// Replaying the trails kept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Replay {
    /// The moment shown, Unix seconds.
    pub t: f64,
    /// Seconds of replay a second.
    pub rate: f64,
    pub playing: bool,
}

/// What a plane's cached trail points were worked out from: the span of
/// its trail shown (and the time of its last point) and its surface.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TrailKey {
    first: usize,
    last: usize,
    end_t: f64,
    qnh: Option<f64>,
    low: bool,
}

/// A fly-to: the view eased from one side to another.
#[derive(Clone, Copy, Debug)]
struct Fly {
    from: Side,
    to: Side,
    t0: f64,
    dur: f64,
}

/// A grid made from a feed's `Arc`, rebuilt when the feed's changes.
pub(crate) struct Derived<S, T> {
    from: Option<Arc<S>>,
    out: Option<Arc<T>>,
}

impl<S, T> Default for Derived<S, T> {
    fn default() -> Self {
        Derived {
            from: None,
            out: None,
        }
    }
}

impl<S, T> Derived<S, T> {
    /// What was made last.
    pub(crate) fn last(&self) -> Option<&Arc<T>> {
        self.out.as_ref()
    }

    pub(crate) fn get(
        &mut self,
        src: Option<Arc<S>>,
        make: impl FnOnce(&S) -> Option<T>,
    ) -> Option<Arc<T>> {
        if let Some(s) = src
            && self.from.as_ref().is_none_or(|f| !Arc::ptr_eq(f, &s))
        {
            self.out = make(&s).map(Arc::new);
            self.from = Some(s);
        }
        self.out.clone()
    }
}

/// The radar window: which tiles (zoom, first column and row, frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RadarKey {
    z: u32,
    x0: u32,
    y0: u32,
    nx: u32,
    ny: u32,
    frame: usize,
}

pub struct App {
    pub feeds: Feeds,
    pub settings: Settings,
    /// Unix seconds at app time 0 (the GPU's clock is f32 from here).
    pub epoch: f64,
    /// Unix seconds now (the frame's).
    pub now: f64,
    /// Seconds since the app started.
    pub t: f64,
    pub view: ProjView,
    pub layers: Layers,
    pub quality: Quality,
    governor: Governor,
    pub sel: Option<u32>,
    pub follow: bool,
    pub cam: Cam,
    pub panel: Panel,
    pub overlay: Overlay,
    /// The tab open in the layer panel and in his sky.
    pub layer_tab: usize,
    pub sky_tab: usize,
    /// A settings row being typed into, and its text so far.
    pub editing: Option<String>,
    /// When the panel and the card last changed (app seconds), for their
    /// animations.
    pub panel_at: f64,
    /// When input last came (app seconds): frames run at full rate a
    /// while after.
    pub input_at: f64,
    /// The on-demand sources asked for now (those a layer on shows).
    wanted: Vec<skyfeeds::Source>,
    /// The last middle of a map found ([`App::centre`]'s start).
    centre_seed: std::cell::Cell<Option<(f64, f64)>>,
    /// The planes worth a look near the middle, and when they were found
    /// (once a second is enough for a list that changes in minutes).
    interest: (f64, Arc<Vec<skyfeeds::traffic::Interest>>),
    pub sel_at: f64,
    pub overlay_at: f64,
    pub anim_panel: (Panel, usize, usize),
    pub anim_sel: Option<u32>,
    pub anim_overlay: Overlay,
    pub tv: Option<crate::tv::Tv>,
    /// The chase camera's angle off the plane's tail, degrees (TV mode
    /// swings it slowly round).
    pub chase_orbit: f64,
    /// How far an overlay (credits, help) is scrolled.
    pub scroll: usize,
    pub watch: crate::alerts::Watch,
    pub(crate) extra: crate::extra::Extra,
    /// The airport built in 3D: the one the chased plane is near, else
    /// the board's (worked out every two seconds).
    pub airport3d: Option<LatLon>,
    /// A plane found far away: selected once the feeds bring it in.
    pending_sel: Option<(u32, f64)>,
    /// The selected plane's phase reading, and when it was made.
    pub(crate) sel_reading: Option<(u32, Option<skyfeeds::air::phase::Reading>)>,
    reading_at: f64,
    /// The house log, refreshed every few seconds (it is cloned whole).
    pub house_log: Arc<skyfeeds::air::log::HouseLog>,
    log_at: f64,
    alerts_at: f64,
    pub list_at: usize,
    pub query: String,
    pub replay: Option<Replay>,
    /// The airport the board shows (OurAirports ident).
    pub board: Option<String>,
    /// The thing shown on the card instead of a plane.
    pub picked: Option<crate::pick::Item>,
    /// What the pointer rests on, and where (window pixels).
    pub hover: Option<(crate::pick::Item, [f32; 2])>,
    /// The pointer, window pixels; and where it was when `hover` was made.
    pub pointer: Option<[f32; 2]>,
    hover_from: Option<[f32; 2]>,
    hover_at: f64,
    /// The place under the last pick (the aurora's chance is read there).
    pub pick_ground: Option<LatLon>,
    /// The list of things open, each with its line, and what it is.
    pub things: Vec<(crate::pick::Item, String)>,
    pub things_how: Things,
    /// What the last frame drew that clicks act on.
    pub painted: Painted,
    /// A list's scroll not yet a whole row.
    scroll_acc: f32,
    /// The next click on the map puts home there (settings, "Home is").
    pub placing_home: bool,
    /// What the map is still downloading, in words ("" when nothing is).
    pub missing: String,
    /// The download cache's limit (MB) and the bytes it held last
    /// ([`crate::cache::keep_under`] reads and writes them).
    pub cache_limit: Arc<std::sync::atomic::AtomicU64>,
    pub cache_used: Arc<std::sync::atomic::AtomicU64>,
    /// The colour legend is shown.
    pub legend: bool,
    /// Things in N order, made at the last N.
    near: Vec<crate::pick::Item>,
    near_at: f64,
    picked_at: f64,
    /// The layer panel's row a layer's list was opened from.
    layer_row: usize,
    pub(crate) pick: crate::pick::Cache,
    /// The ground's height under the aircraft, and what each needs to be
    /// drawn at its true height (refreshed every second).
    heights: crate::ground::Heights,
    /// Each plane's point, height and surface, rebuilt when due.
    fleet: crate::fleet::Fleet,
    /// What every point depends on beyond its plane: the replay's moment
    /// (seconds, rounded), the selected plane and the camera.
    fleet_key: (Option<i64>, Option<u32>, Cam),
    /// The replay's moment at the last frame (a jump is a seek).
    fleet_rt: Option<f64>,
    /// Each nearby plane's trail points at their drawn heights, and what
    /// they were worked out from.
    trail_cache: std::collections::HashMap<u32, (TrailKey, Vec<[f32; 3]>)>,
    /// The altimeter setting in half-degree cells, from the METARs it was
    /// worked out from.
    qnh_cells: (usize, std::collections::HashMap<(i32, i32), Option<f64>>),
    fly: Option<Fly>,
    /// The scene's and the window's pixels (last frame).
    pub scene: [u32; 2],
    pub window: [u32; 2],
    /// The screen's pixels per logical pixel (2 on a Retina screen).
    pub screen_scale: f32,
    /// A message at the bottom, until.
    pub hint: Option<(String, f64)>,
    /// Esc at the top level once: again closes.
    pub esc_at: f64,
    // ---- data built for the layers
    pub traffic: Arc<Traffic>,
    points: Arc<Vec<Point>>,
    /// Each plane where its point was last built: hex, place, height (for
    /// picking without working every plane out again).
    pub(crate) fixes: Arc<Vec<(u32, LatLon, f64)>>,
    alerts: Arc<Vec<Point>>,
    pulses: Arc<Vec<Pulse>>,
    trails: Arc<Vec<Line>>,
    path: Arc<Vec<Line>>,
    built: f64,
    slow_built: f64,
    sats_built: f64,
    view_sent: f64,
    clouds_ir: Derived<imagery::Clouds, Grid>,
    clouds_tc: Derived<imagery::Clouds, Grid>,
    jet: Derived<skyfeeds::gfs::Gfs, Grid>,
    sfc: Derived<skyfeeds::gfs::Gfs, Grid>,
    pressure: Derived<skyfeeds::gfs::Gfs, Grid>,
    metar_pts: Derived<Vec<skyfeeds::wx::Metar>, Vec<Point>>,
    hazard_lines: Derived<Vec<skyfeeds::wx::Hazard>, Vec<Line>>,
    quake_pulses: Derived<Vec<skyfeeds::world::Quake>, Vec<Pulse>>,
    fire_pts: Derived<Vec<skyfeeds::world::Fire>, Vec<Point>>,
    airport_pts: Derived<skyfeeds::reference::Airports, Vec<Point>>,
    lightning: Arc<Vec<Point>>,
    sats: Arc<Vec<Point>>,
    sat_path: Arc<Vec<Line>>,
    runways: Arc<Vec<Line>>,
    radar_key: Option<RadarKey>,
    radar_have: usize,
    radar: Option<Arc<Grid>>,
    mrms_key: Option<(i64, i64, i64, i64)>,
    /// Planes in Tab order, made at the last Tab.
    cycle: Vec<u32>,
    cycle_at: f64,
    /// Frame time smoothing for the status line.
    pub fps: f32,
    /// The card's photo on screen (window pixels) and its page.
    pub photo_at: Option<([f32; 4], String)>,
}

/// The view opening on home: the globe, close enough to see the traffic
/// round it, tilted a little.
/// The longest gap between frames while watching: when nothing on screen
/// moves faster than a pixel or two a second.
const IDLE_GAP: f64 = 0.2;
/// How far from the middle "Worth a look" reaches: about 30 miles, near
/// enough to go and see.
pub const WORTH_A_LOOK_M: f64 = 48_000.0;
/// The least window pixels per point of text, per logical pixel of the
/// screen: the legend's 15 pt is at least 13.5 logical pixels tall.
const MIN_PX_PER_PT: f32 = 0.9;

/// The gap to the next frame when the fastest thing on screen moves
/// `fastest` pixels a second: long enough for half a pixel, from `cap` (the
/// most frames a second) to [`IDLE_GAP`].
pub fn pace(fastest: f64, cap: f64) -> f64 {
    (0.5 / fastest.max(1e-9)).clamp(cap, IDLE_GAP.max(cap))
}

/// Seconds a frame may spend rebuilding aircraft points (the rest wait for
/// the next frame, most needed first).
const BUILD_BUDGET_S: f64 = 0.001;

pub fn home_side(home: LatLon) -> Side {
    let mut s = Side::new(Projection::Globe, home.lat, home.lon);
    s.zoom = 5.6;
    s.tilt = 25.0;
    s
}

fn lerp_lon(a: f64, b: f64, k: f64) -> f64 {
    geo::wrap_lon(a + geo::wrap_lon(b - a) * k)
}

impl App {
    pub fn new(feeds: Feeds, settings: Settings) -> App {
        let now = skyfeeds::net::now();
        feeds.set_home(settings.home);
        let mut start = home_side(settings.home);
        start.zoom = 0.4;
        start.tilt = 0.0;
        let mut app = App {
            feeds,
            epoch: now,
            now,
            t: 0.0,
            view: ProjView::new(start),
            layers: layers::registry(settings.layers.as_deref()),
            quality: quality_of(&settings),
            governor: Governor::new(1000.0 / settings.max_fps.max(1) as f32),
            sel: None,
            follow: false,
            cam: Cam::Map,
            panel: Panel::None,
            overlay: if settings.welcomed {
                Overlay::None
            } else {
                Overlay::Welcome
            },
            layer_tab: 0,
            sky_tab: 0,
            editing: None,
            panel_at: 0.0,
            input_at: 0.0,
            wanted: Vec::new(),
            centre_seed: std::cell::Cell::new(None),
            interest: (f64::MIN, Arc::default()),
            sel_at: 0.0,
            overlay_at: 0.0,
            anim_panel: (Panel::None, 0, 0),
            anim_sel: None,
            anim_overlay: Overlay::None,
            tv: None,
            chase_orbit: 0.0,
            scroll: 0,
            watch: crate::alerts::Watch::default(),
            extra: crate::extra::Extra::default(),
            airport3d: None,
            pending_sel: None,
            sel_reading: None,
            reading_at: f64::MIN,
            house_log: Arc::new(skyfeeds::air::log::HouseLog::default()),
            log_at: f64::MIN,
            alerts_at: f64::MIN,
            list_at: 0,
            query: String::new(),
            replay: None,
            board: None,
            picked: None,
            hover: None,
            pointer: None,
            hover_from: None,
            hover_at: f64::MIN,
            pick_ground: None,
            things: Vec::new(),
            things_how: Things::Middle,
            painted: Painted::default(),
            scroll_acc: 0.0,
            placing_home: false,
            missing: String::new(),
            cache_limit: Arc::new(std::sync::atomic::AtomicU64::new(settings.cache_mb)),
            cache_used: Arc::default(),
            legend: true,
            near: Vec::new(),
            near_at: f64::MIN,
            picked_at: f64::MIN,
            layer_row: 0,
            pick: crate::pick::Cache::default(),
            heights: crate::ground::Heights::new(),
            fleet: crate::fleet::Fleet::default(),
            fleet_key: (None, None, Cam::Map),
            fleet_rt: None,
            trail_cache: std::collections::HashMap::new(),
            qnh_cells: (0, std::collections::HashMap::new()),
            fly: None,
            scene: [1600, 1000],
            window: [1600, 1000],
            screen_scale: 1.0,
            hint: None,
            esc_at: -10.0,
            traffic: Arc::new(Traffic::default()),
            points: Arc::new(Vec::new()),
            fixes: Arc::new(Vec::new()),
            alerts: Arc::new(Vec::new()),
            pulses: Arc::new(Vec::new()),
            trails: Arc::new(Vec::new()),
            path: Arc::new(Vec::new()),
            built: f64::MIN,
            slow_built: f64::MIN,
            sats_built: f64::MIN,
            view_sent: f64::MIN,
            clouds_ir: Derived::default(),
            clouds_tc: Derived::default(),
            jet: Derived::default(),
            sfc: Derived::default(),
            pressure: Derived::default(),
            metar_pts: Derived::default(),
            hazard_lines: Derived::default(),
            quake_pulses: Derived::default(),
            fire_pts: Derived::default(),
            airport_pts: Derived::default(),
            lightning: Arc::new(Vec::new()),
            sats: Arc::new(Vec::new()),
            sat_path: Arc::new(Vec::new()),
            runways: Arc::new(Vec::new()),
            radar_key: None,
            radar_have: 0,
            radar: None,
            mrms_key: None,
            cycle: Vec::new(),
            cycle_at: f64::MIN,
            fps: 60.0,
            photo_at: None,
            settings,
        };
        // Open on the globe and come down to home.
        let to = home_side(app.settings.home);
        app.fly_to(to, 4.0);
        app
    }

    /// App seconds of Unix time `u` (the GPU's clock).
    pub fn app_t(&self, u: f64) -> f32 {
        (u - self.epoch) as f32
    }

    /// The moment the aircraft are drawn at: now, or the replay's.
    pub fn data_t(&self) -> f64 {
        self.replay.map_or(self.now, |r| r.t)
    }

    pub fn ui_scale(&self) -> f32 {
        self.settings.ui_scale
    }

    /// Window pixels per point of text and layout: the window's height over
    /// 1080, but never under [`MIN_PX_PER_PT`] of the screen's own pixels
    /// (so text stays readable in a small window and sharp on a dense
    /// screen), times the text-size setting.
    pub fn layout_unit(&self) -> f32 {
        let h = self.window[1].max(1) as f32;
        (h / 1080.0).max(MIN_PX_PER_PT * self.screen_scale) * self.ui_scale()
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.hint = Some((s.into(), self.t + 4.0));
    }

    pub fn track(&self, hex: u32) -> Option<&Arc<Track>> {
        self.traffic.get(hex)
    }

    /// Where a track is drawn now (live or replayed): position, altitude,
    /// heading.
    pub fn fix_of(&self, tr: &Track) -> Option<(LatLon, f64, f64)> {
        self.fix_with(tr, self.fleet.get(tr.now.hex).map(|b| b.surface))
    }

    /// [`App::fix_of`] with the plane's surface `s`.
    fn fix_with(&self, tr: &Track, s: Option<Surface>) -> Option<(LatLon, f64, f64)> {
        match self.replay {
            None => {
                let f = tr.at(self.now);
                let alt = self.height_with(s, f.pos, f.alt, tr.now.on_ground, tr);
                Some((f.pos, alt, f.track))
            }
            Some(r) => {
                let (p, alt) = tr.was(r.t)?;
                let alt = self.height_with(s, p, alt, alt <= 0.0, tr);
                let heading = tr
                    .was(r.t - 30.0)
                    .map(|(q, _)| geo::bearing(q, p))
                    .filter(|_| geo::distance(p, tr.was(r.t - 30.0).map_or(p, |w| w.0)) > 10.0)
                    .unwrap_or(tr.now.track.unwrap_or(0.0));
                Some((p, alt, heading))
            }
        }
    }

    /// The height `tr` is drawn at, metres above sea level, at `p` with a
    /// reported altitude `alt` ([`crate::ground::drawn_m`]).
    pub fn height_of(&self, tr: &Track, p: LatLon, alt: f64, on_ground: bool) -> f64 {
        let s = self.fleet.get(tr.now.hex).map(|b| b.surface);
        self.height_with(s, p, alt, on_ground, tr)
    }

    /// [`App::height_of`] with the plane's surface `s`.
    fn height_with(
        &self,
        s: Option<Surface>,
        p: LatLon,
        alt: f64,
        on_ground: bool,
        tr: &Track,
    ) -> f64 {
        let ground = s
            .filter(|s| s.low)
            .and_then(|_| self.heights.at(p))
            .unwrap_or(0.0);
        crate::ground::drawn_m(
            alt,
            on_ground,
            tr.now.alt_baro.is_some(),
            s.and_then(|s| s.qnh),
            ground,
            s.map_or(0.0, |s| s.wheels),
        )
    }

    /// The altitude `tr` reports now (live or replayed), as its card
    /// and labels give it.
    pub fn reported_alt(&self, tr: &Track) -> f64 {
        match self.replay {
            Some(r) => tr.was(r.t).map_or(0.0, |w| w.1),
            None => tr.at(self.now).alt,
        }
    }

    /// The altimeter setting near `p` (the nearest fresh METAR within
    /// 150 km), from half-degree cells.
    fn qnh_at(&mut self, p: LatLon) -> Option<f64> {
        let m = self.feeds.metars()?;
        let id = Arc::as_ptr(&m) as *const () as usize;
        if self.qnh_cells.0 != id {
            self.qnh_cells = (id, std::collections::HashMap::new());
        }
        let key = ((p.lat * 2.0).round() as i32, (p.lon * 2.0).round() as i32);
        if let Some(q) = self.qnh_cells.1.get(&key) {
            return *q;
        }
        let c = LatLon::new(f64::from(key.0) / 2.0, f64::from(key.1) / 2.0);
        let q = skyfeeds::wx::nearest_metar(&m, c, self.now, 3.0 * 3600.0)
            .filter(|(_, d)| *d < 150_000.0)
            .and_then(|(m, _)| m.altimeter_hpa);
        self.qnh_cells.1.insert(key, q);
        q
    }

    /// A plane's altimeter setting and wheels, and whether the ground
    /// under it is looked up (low, near a close view, or selected). The
    /// setting matters only close up, so it is worked out only there.
    fn surface_of(&mut self, a: &skyfeeds::aircraft::Aircraft, close: Option<&Reach>) -> Surface {
        let alt = a.alt();
        let selected = self.sel == Some(a.hex);
        let qnh = if alt < 5500.0 && (close.is_some() || selected) {
            self.qnh_at(a.pos)
        } else {
            None
        };
        let low =
            (a.on_ground || alt < 3000.0) && (close.is_some_and(|r| r.holds(a.pos)) || selected);
        let wheels = a
            .type_code
            .as_deref()
            .and_then(engine::geo::aircraft::Category::from_icao_type)
            .or_else(|| {
                a.category
                    .as_deref()
                    .and_then(engine::geo::aircraft::Category::from_adsb_category)
            })
            .map_or(1.5, engine::geo::aircraft::wheels_m);
        Surface {
            qnh,
            wheels,
            low,
            at: self.t,
        }
    }

    /// The point in the middle of the screen.
    pub fn centre(&self) -> LatLon {
        let s = self.view.target();
        if s.proj == Projection::Globe {
            return LatLon::new(s.lat, s.lon);
        }
        let mid = [self.scene[0] as f32 * 0.5, self.scene[1] as f32 * 0.5];
        // From the last middle (the view moves little between calls): a
        // few Newton steps, not the whole-globe search.
        let found = self
            .centre_seed
            .get()
            .and_then(|seed| self.view.refine(self.scene, mid, seed))
            .or_else(|| self.view.pick(self.scene, mid));
        self.centre_seed.set(found);
        found.map_or(LatLon::new(s.lat, s.lon), |(lat, lon)| {
            LatLon::new(lat, lon)
        })
    }

    /// Roughly how far the screen reaches from its middle, km.
    pub fn reach_km(&self) -> f64 {
        let s = self.view.target();
        if s.proj == Projection::Globe {
            (s.altitude() * geo::EARTH_M / 1000.0
                * (engine::geo::proj::FOV.to_radians() * 0.5).tan()
                * 1.6)
                .min(10_000.0)
        } else {
            (20_000.0 / s.scale()).min(20_000.0)
        }
    }

    /// No fly-to is running.
    pub fn fly_is_done(&self) -> bool {
        self.fly.is_none()
    }

    pub(crate) fn fly_to(&mut self, mut to: Side, dur: f64) {
        let from = *self.view.target();
        if from.proj != to.proj {
            // Morph first, then the fly is a no-op.
            self.view
                .set_projection(to.proj, self.scene, Some((to.lat, to.lon)));
            to = self.view.b;
        }
        self.view = ProjView {
            a: from,
            b: from,
            mix: 0.0,
            ..self.view
        };
        self.fly = Some(Fly {
            from,
            to,
            t0: self.t,
            dur,
        });
    }

    /// A side like the current one, centred on `p` at `zoom`.
    pub(crate) fn side_at(&self, p: LatLon, zoom: Option<f64>) -> Side {
        let cur = *self.view.target();
        let mut s = Side::new(cur.proj, p.lat, p.lon);
        s.zoom = zoom.unwrap_or(cur.zoom);
        s.tilt = cur.tilt;
        s.roll = if matches!(cur.proj, Projection::Globe | Projection::Azimuthal) {
            cur.roll
        } else {
            0.0
        };
        s
    }

    /// Selects `hex` and flies to it.
    pub fn select(&mut self, hex: u32, fly: bool) {
        if self.sel != Some(hex) {
            self.sel_at = self.t;
        }
        self.sel = Some(hex);
        self.picked = None;
        self.feeds.request_trail(hex);
        if fly && let Some((p, _, _)) = self.track(hex).cloned().and_then(|t| self.fix_of(&t)) {
            let z = self.view.target().zoom.max(6.5);
            let to = self.side_at(p, Some(z));
            self.fly_to(to, 1.6);
        }
    }

    fn set_projection(&mut self, p: Projection) {
        if self.cam != Cam::Map {
            self.leave_cam();
        }
        let centre = if p == Projection::Azimuthal || p == Projection::Globe {
            Some(
                self.sel
                    .and_then(|h| self.track(h).cloned())
                    .and_then(|t| self.fix_of(&t))
                    .map_or(self.settings.home, |f| f.0),
            )
        } else {
            None
        };
        let centre = centre.map(|c| (c.lat, c.lon));
        self.fly = None;
        let globe = self.view.target().proj == Projection::Globe;
        self.view.set_projection(p, self.scene, centre);
        if p == Projection::Globe {
            self.view.b.tilt = 0.0;
        } else if globe {
            // From the globe to a whole map: out to see the world.
            self.view.b.zoom = self.view.b.zoom.min(2.0);
            self.view.b.tilt = 0.0;
            if let Some((lat, lon)) =
                centre.or_else(|| Some((self.centre().lat, self.centre().lon)))
            {
                let mut s = Side::new(p, lat, lon);
                s.zoom = self.view.b.zoom;
                self.view.b = s;
            }
        }
        self.say(p.name().to_string());
    }

    pub(crate) fn leave_cam(&mut self) {
        self.cam = Cam::Map;
        self.view.set_local(None);
    }

    /// The tracks near the screen's middle, nearest first.
    fn near_centre(&self, max: usize) -> Vec<u32> {
        let mid = [self.scene[0] as f32 * 0.5, self.scene[1] as f32 * 0.5];
        let (vp, eye) = self
            .view
            .matrices(f64::from(self.scene[0]) / f64::from(self.scene[1].max(1)));
        // Where each was last built (a quarter second ago close up).
        let mut v: Vec<(f32, u32)> = self
            .fixes
            .iter()
            .filter_map(|(hex, p, alt)| {
                let s = self
                    .view
                    .screen_with(&vp, eye, self.scene, p.lat, p.lon, *alt)?;
                let d2 = (s[0] - mid[0]).powi(2) + (s[1] - mid[1]).powi(2);
                Some((d2, *hex))
            })
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.truncate(max);
        v.into_iter().map(|x| x.1).collect()
    }

    fn cycle_plane(&mut self, dir: i32) {
        if self.t - self.cycle_at > 4.0
            || self.cycle.is_empty()
            || self.sel.is_none_or(|s| !self.cycle.contains(&s))
        {
            self.cycle = self.near_centre(40);
        }
        self.cycle_at = self.t;
        let n = self.cycle.len() as i64;
        if n == 0 {
            self.say("No planes in view yet");
            return;
        }
        let i = self
            .sel
            .and_then(|s| self.cycle.iter().position(|c| *c == s))
            .map_or(if dir > 0 { 0 } else { n - 1 }, |i| {
                (i as i64 + i64::from(dir)).rem_euclid(n)
            });
        if let Some(h) = self.cycle.get(i as usize).copied() {
            self.select(h, false);
        }
    }

    /// The list the open panel shows: how many rows.
    pub fn list_len(&self) -> usize {
        match self.panel {
            Panel::Sky => self.sky_rows().len(),
            Panel::Search => self.search_results().len(),
            Panel::Layers => layers::in_group(self.group()).len(),
            Panel::Settings => crate::setup::ROWS.len(),
            Panel::Board => self.board_rows().len(),
            Panel::Things => self.things.len(),
            Panel::None => 0,
        }
    }

    pub fn overhead(&self) -> Vec<skyfeeds::traffic::Overhead> {
        let mut v = self
            .traffic
            .overhead(self.settings.home, 40_000.0, self.now);
        v.truncate(30);
        v
    }

    /// The nearest plane over home (heard lately, if any is), selected
    /// with its full card; if there is none, says so.
    pub fn over_me(&mut self) {
        let over = self.overhead();
        let fresh = over
            .iter()
            .find(|o| self.track(o.hex).is_some_and(|t| !t.stale(self.now)));
        match fresh.or(over.first()).cloned() {
            Some(o) => {
                self.panel = Panel::None;
                self.picked = None;
                self.settings.card = true;
                self.select(o.hex, true);
                self.say(format!(
                    "Over you: {}, {} away",
                    o.label,
                    self.settings.units.dist(o.look.slant_m)
                ));
            }
            None => self.say(format!(
                "No aircraft over home right now (none within {})",
                self.settings.units.dist(40_000.0)
            )),
        }
    }

    /// What the search finds: planes, then airports.
    pub fn search_results(&self) -> Vec<Found> {
        let q = self.query.trim();
        if q.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<Found> = self
            .traffic
            .find(q)
            .into_iter()
            .take(9)
            .map(|t| Found::Plane(t.now.hex))
            .collect();
        if let Some(ap) = self.feeds.airports() {
            let up = q.to_uppercase();
            if let Some(a) = ap.get(&up) {
                // An airport's code first, unless flights' callsigns start
                // with it ("SWA" is Southwest before it is Jieyang).
                let callsigns = self.traffic.tracks.values().any(|t| {
                    t.now
                        .callsign
                        .as_deref()
                        .is_some_and(|c| c.to_uppercase().starts_with(&up))
                });
                if callsigns {
                    out.push(Found::Airport(a.ident.clone()));
                } else {
                    out.insert(0, Found::Airport(a.ident.clone()));
                }
            } else if up.len() >= 3 {
                // By name or city.
                for a in ap
                    .list
                    .iter()
                    .filter(|a| {
                        matches!(
                            a.kind,
                            skyfeeds::reference::AirportKind::Large
                                | skyfeeds::reference::AirportKind::Medium
                        ) && (a.name.to_uppercase().contains(&up)
                            || a.city
                                .as_deref()
                                .is_some_and(|c| c.to_uppercase().contains(&up)))
                    })
                    .take(3)
                {
                    out.push(Found::Airport(a.ident.clone()));
                }
            }
        }
        // The whole world, for what the view's feeds don't have.
        if q.len() >= 3 {
            let w = self.feeds.world_search(q);
            for a in w
                .found
                .into_iter()
                .filter(|a| self.traffic.get(a.hex).is_none())
                .take(5)
            {
                out.push(Found::Far(Box::new(a)));
            }
        }
        out.truncate(14);
        out
    }

    /// The board of the airport chosen (from skyfeeds: routes looked up in
    /// the background).
    pub fn board_now(&self) -> Option<skyfeeds::board::Board> {
        self.feeds.board(self.board.as_deref()?, 200.0)
    }

    /// The board's rows in the order shown: arrivals, departures, on the
    /// ground.
    pub fn board_rows(&self) -> Vec<(BoardKind, skyfeeds::board::Movement)> {
        let Some(b) = self.board_now() else {
            return Vec::new();
        };
        b.arrivals
            .into_iter()
            .map(|m| (BoardKind::Arriving, m))
            .chain(b.departures.into_iter().map(|m| (BoardKind::Departed, m)))
            .chain(b.on_ground.into_iter().map(|m| (BoardKind::OnGround, m)))
            .collect()
    }

    /// The nearest big airport to the screen's middle.
    fn nearest_airport(&self) -> Option<String> {
        let ap = self.feeds.airports()?;
        let c = self.centre();
        ap.nearest(c, 1, |a| {
            matches!(
                a.kind,
                skyfeeds::reference::AirportKind::Large | skyfeeds::reference::AirportKind::Medium
            ) && a.scheduled
        })
        .first()
        .map(|(a, _)| a.ident.clone())
    }

    fn open_board(&mut self, ident: String) {
        if let Some(a) = self.feeds.airports().and_then(|ap| ap.get(&ident).cloned()) {
            let to = self.side_at(a.pos, Some(self.view.target().zoom.max(8.0)));
            self.fly_to(to, 1.6);
        }
        self.board = Some(ident);
        self.panel = Panel::Board;
        self.follow = false;
        self.list_at = 0;
    }

    fn choose(&mut self) {
        match self.panel {
            Panel::Sky => {
                if let Some(h) = self.sky_rows().get(self.list_at).and_then(|r| r.hex) {
                    self.select(h, true);
                }
            }
            Panel::Settings => self.setup_enter(),
            Panel::Search => match self.search_results().get(self.list_at).cloned() {
                Some(Found::Plane(h)) => {
                    self.panel = Panel::None;
                    self.select(h, true);
                    self.follow = true;
                }
                Some(Found::Airport(id)) => self.open_board(id),
                Some(Found::Far(a)) => {
                    // Fly there: the view's feeds then bring it in.
                    self.panel = Panel::None;
                    let to = self.side_at(a.pos, Some(self.view.target().zoom.max(7.0)));
                    self.fly_to(to, 2.5);
                    self.feeds.set_view(a.pos, 100.0);
                    self.pending_sel = Some((a.hex, self.t));
                    self.say(format!("Flying to {}", a.label()));
                }
                None => self.say("Nothing found"),
            },
            Panel::Layers => {
                if let Some(d) = layers::in_group(self.group()).get(self.list_at) {
                    match crate::pick::PICKABLE.iter().find(|x| **x == d.id) {
                        Some(id) => self.layer_list(id),
                        None => self.toggle_layer(d.id),
                    }
                }
            }
            Panel::Things => {
                if let Some((it, _)) = self.things.get(self.list_at).cloned() {
                    let fly = matches!(self.things_how, Things::Layer(_));
                    self.panel = Panel::None;
                    self.open(it, fly);
                }
            }
            Panel::Board => {
                if let Some((_, r)) = self.board_rows().get(self.list_at) {
                    let h = r.hex;
                    self.select(h, true);
                }
            }
            Panel::None => {
                if let Some(it) = self.picked.clone() {
                    // Enter flies there; there already, it opens its page.
                    let here = geo::distance(self.centre(), it.at)
                        < (self.reach_km() * 100.0).max(it.extent_km * 300.0)
                        || matches!(it.shape.as_ref(), crate::pick::Shape::Field);
                    match self.card_of(&it).and_then(|c| c.link) {
                        Some((link, what)) if here && self.fly.is_none() => {
                            self.open_link(&link, what)
                        }
                        _ => self.fly_to_item(&it),
                    }
                } else if self.sel.is_some() {
                    self.follow = !self.follow;
                    self.say(if self.follow {
                        "Following"
                    } else {
                        "Stopped following"
                    });
                } else {
                    self.cycle_plane(1);
                }
            }
        }
    }

    pub fn toggle_layer(&mut self, id: &str) {
        self.layers.toggle(id);
        let on = self.layers.is_on(id);
        if let Some(d) = layers::def(id) {
            self.say(format!("{} {}", d.name, if on { "on" } else { "off" }));
        }
    }

    /// The layer panel's tab.
    pub fn group(&self) -> layers::Group {
        layers::Group::ALL
            .get(self.layer_tab)
            .copied()
            .unwrap_or(layers::Group::Aircraft)
    }

    /// Carries out `a`.
    pub fn act(&mut self, a: Act) {
        self.input_at = self.t;
        // The pointer only moved: nothing to stop or answer.
        if let Act::Pointer(px) = a {
            self.pointer = Some(px);
            return;
        }
        // An overlay takes the keys first.
        if let Act::Show(o) = a {
            self.overlay = o;
            self.scroll = 0;
            return;
        }
        if self.overlay != Overlay::None {
            match a {
                Act::Back | Act::Help | Act::Credits | Act::Enter | Act::Space => {
                    if self.overlay == Overlay::Welcome && !self.settings.welcomed {
                        self.settings.welcomed = true;
                        if let Err(e) = self.settings.save() {
                            eprintln!("skywatch: {e}");
                        }
                    }
                    self.overlay = match (self.overlay, a) {
                        (Overlay::Help, Act::Credits) => Overlay::Credits,
                        (Overlay::Credits | Overlay::Welcome, Act::Help) => Overlay::Help,
                        _ => Overlay::None,
                    };
                    self.scroll = 0;
                }
                Act::Up => self.scroll = self.scroll.saturating_sub(1),
                Act::Down => self.scroll += 1,
                Act::Zoom(z, _) => {
                    self.scroll = if z > 0.0 {
                        self.scroll.saturating_sub(3)
                    } else {
                        self.scroll + 3
                    }
                }
                Act::Tv => {
                    self.overlay = Overlay::None;
                    self.toggle_tv();
                }
                _ => {}
            }
            return;
        }
        // Typing into a settings row.
        if let Some(text) = &mut self.editing {
            match a {
                Act::Char(c) => text.push(c),
                Act::Space => text.push(' '),
                Act::Backspace => {
                    text.pop();
                }
                Act::Enter => self.setup_enter(),
                Act::Back => self.editing = None,
                _ => {}
            }
            return;
        }
        if self.tv.is_some() && !matches!(a, Act::Layer(..) | Act::Projection(_)) {
            self.toggle_tv();
            return;
        }
        if self.panel == Panel::Settings {
            match a {
                Act::Left => return self.setup_change(-1),
                Act::Right => return self.setup_change(1),
                Act::Space => return self.setup_enter(),
                _ => {}
            }
        }
        if matches!(self.panel, Panel::Layers | Panel::Sky) && matches!(a, Act::Left | Act::Right) {
            let d = if a == Act::Left { -1 } else { 1 };
            let n = if self.panel == Panel::Layers {
                layers::Group::ALL.len()
            } else {
                crate::sky::TABS.len()
            } as i64;
            let tab = if self.panel == Panel::Layers {
                &mut self.layer_tab
            } else {
                &mut self.sky_tab
            };
            *tab = (*tab as i64 + d).rem_euclid(n) as usize;
            self.list_at = 0;
            self.panel_at = self.t;
            return;
        }
        let list = self.panel != Panel::None;
        match a {
            Act::Pan(dx, dy) => {
                self.fly = None;
                self.follow = false;
                if self.cam != Cam::Map {
                    return;
                }
                let k = self.scene[1] as f32 / self.window[1].max(1) as f32;
                self.view.drag(
                    f64::from(dx * k),
                    f64::from(dy * k),
                    f64::from(self.scene[1]),
                );
            }
            Act::Zoom(steps, at) => {
                self.fly = None;
                if self.cam != Cam::Map {
                    return;
                }
                let k = self.scene[0] as f32 / self.window[0].max(1) as f32;
                let px = at.map_or(
                    [self.scene[0] as f32 * 0.5, self.scene[1] as f32 * 0.5],
                    |p| [p[0] * k, p[1] * k],
                );
                let px = if self.follow {
                    [self.scene[0] as f32 * 0.5, self.scene[1] as f32 * 0.5]
                } else {
                    px
                };
                self.view.zoom_at(f64::from(steps), self.scene, px);
            }
            Act::Click(px) => {
                if let Some((r, link)) = self.photo_at.clone()
                    && px[0] >= r[0]
                    && px[0] <= r[0] + r[2]
                    && px[1] >= r[1]
                    && px[1] <= r[1] + r[3]
                {
                    self.open_link(&link, "the photo's page");
                } else {
                    self.click(px);
                }
            }
            Act::OpenPhoto => {
                if let Some(it) = self.picked.clone() {
                    match self.card_of(&it).and_then(|c| c.link) {
                        Some((link, what)) => self.open_link(&link, what),
                        None => self.say("No page for this one"),
                    }
                } else {
                    match self.photo_at.clone() {
                        Some((_, link)) => self.open_link(&link, "the photo's page"),
                        None => self.say("No photo of this plane"),
                    }
                }
            }
            Act::NextPlane => self.cycle_plane(1),
            Act::PrevPlane => self.cycle_plane(-1),
            Act::Select(h) => self.select(h, true),
            Act::SelectNearHome => {
                // The tour may ask before the first frame took the traffic.
                let s = crate::profile::scope("step: feeds");
                self.traffic = self.feeds.traffic();
                drop(s);
                let o = self.overhead();
                let h = o
                    .first()
                    .map(|o| o.hex)
                    .or_else(|| self.near_centre(1).first().copied());
                if let Some(h) = h {
                    self.select(h, true);
                }
            }
            Act::Enter => self.choose(),
            Act::Back => self.back(),
            Act::NextProjection => {
                let p = self.view.target().proj.next();
                self.set_projection(p);
            }
            Act::PrevProjection => {
                let cur = self.view.target().proj;
                let i = Projection::ALL.iter().position(|p| *p == cur).unwrap_or(0);
                let p = Projection::ALL
                    .get((i + Projection::ALL.len() - 1) % Projection::ALL.len())
                    .copied()
                    .unwrap_or(Projection::Globe);
                self.set_projection(p);
            }
            Act::Projection(p) => self.set_projection(p),
            Act::Globe => self.set_projection(Projection::Globe),
            Act::Home => {
                self.leave_cam();
                self.follow = false;
                let mut s = home_side(self.settings.home);
                let cur = self.view.target().proj;
                if cur != Projection::Globe {
                    s = Side::new(cur, s.lat, s.lon);
                    s.zoom = 5.0;
                }
                self.fly_to(s, 2.0);
                self.say(format!("Home: {}", self.settings.home_name));
            }
            Act::Toggle(p) => {
                self.panel = if self.panel == p { Panel::None } else { p };
                self.list_at = 0;
                self.panel_at = self.t;
                if self.panel == Panel::Search {
                    self.query.clear();
                }
                if self.panel == Panel::Board {
                    match self.board.clone().or_else(|| self.nearest_airport()) {
                        Some(id) => self.open_board(id),
                        None => {
                            self.panel = Panel::None;
                            self.say("Airports still loading");
                        }
                    }
                }
            }
            Act::Chase | Act::Cockpit => {
                let want = if a == Act::Chase {
                    Cam::Chase
                } else {
                    Cam::Cockpit
                };
                if self.cam == want {
                    self.leave_cam();
                } else if self.sel.is_none() {
                    self.say("Select a plane first (Tab)");
                } else {
                    self.cam = want;
                    self.fly = None;
                    self.follow = true;
                    if self.view.target().proj != Projection::Globe {
                        self.view
                            .set_projection(Projection::Globe, self.scene, None);
                    }
                    // Morph from here into the plane's camera.
                    self.view.a = *self.view.target();
                    self.view.b = self.view.a;
                    self.view.mix = 1e-6;
                    self.view.morph_s = 1.8;
                    self.say(if want == Cam::Chase {
                        "Chase view"
                    } else {
                        "Cockpit view"
                    });
                }
            }
            Act::Replay => {
                if self.replay.is_some() {
                    self.replay = None;
                    self.say("Live");
                } else {
                    let from = self.replay_from();
                    self.replay = Some(Replay {
                        t: from.max(self.now - 3600.0),
                        rate: 60.0,
                        playing: true,
                    });
                    self.say("Replay: Space pause, Left/Right skip 5 min, Up/Down speed, R live");
                }
            }
            Act::Help => self.overlay = Overlay::Help,
            Act::Credits => {
                self.overlay = Overlay::Credits;
                self.scroll = 0;
            }
            Act::Tv => self.toggle_tv(),
            Act::Show(_) => {}
            Act::UiScale(k) => {
                self.settings.ui_scale = (self.settings.ui_scale * k).clamp(0.6, 2.5);
                if let Err(e) = self.settings.save() {
                    eprintln!("skywatch: {e}");
                }
                self.say(format!("Text size {:.0}%", self.settings.ui_scale * 100.0));
            }
            Act::Up | Act::Down if list => {
                let n = self.list_len().max(1);
                self.list_at = if a == Act::Up {
                    (self.list_at + n - 1) % n
                } else {
                    (self.list_at + 1) % n
                };
            }
            Act::Up | Act::Down if self.replay.is_some() => {
                if let Some(r) = &mut self.replay {
                    r.rate = if a == Act::Up {
                        (r.rate * 2.0).min(960.0)
                    } else {
                        (r.rate / 2.0).max(1.0)
                    };
                }
                let rate = self.replay.map_or(0.0, |r| r.rate);
                self.say(format!("Replay at {rate:.0}x"));
            }
            Act::Left | Act::Right if self.replay.is_some() => {
                let d = if a == Act::Left { -300.0 } else { 300.0 };
                let now = self.now;
                if let Some(r) = &mut self.replay {
                    r.t = (r.t + d).clamp(now - 3.0 * 3600.0, now);
                }
                let from = self.replay_from();
                if let Some(r) = &mut self.replay {
                    r.t = r.t.max(from);
                }
            }
            Act::Up => self.act(Act::Pan(0.0, 80.0)),
            Act::Down => self.act(Act::Pan(0.0, -80.0)),
            Act::Left => self.act(Act::Pan(80.0, 0.0)),
            Act::Right => self.act(Act::Pan(-80.0, 0.0)),
            Act::Space => {
                if let Some(r) = &mut self.replay {
                    r.playing = !r.playing;
                } else if self.panel == Panel::Layers
                    && let Some(d) = layers::in_group(self.group()).get(self.list_at)
                {
                    self.toggle_layer(d.id);
                } else if self.panel == Panel::None {
                    self.over_me();
                }
            }
            Act::OverMe => self.over_me(),
            Act::Scroll(steps) => {
                // A notch a row; touchpads send fractions, kept until whole.
                self.scroll_acc += steps;
                let rows = self.scroll_acc.trunc();
                self.scroll_acc -= rows;
                if rows > 0.0 {
                    self.list_at = self.list_at.saturating_sub(rows as usize);
                } else if rows < 0.0 {
                    let n = self.list_len();
                    self.list_at = (self.list_at + (-rows) as usize).min(n.saturating_sub(1));
                }
            }
            Act::Char(c) => match self.panel {
                Panel::Search => {
                    self.query.push(c);
                    self.list_at = 0;
                }
                Panel::Layers => {
                    if let Some(d) = layers::by_key(self.group(), c) {
                        self.toggle_layer(d.id);
                    }
                }
                _ => {}
            },
            Act::Backspace => {
                if self.panel == Panel::Search {
                    self.query.pop();
                    self.list_at = 0;
                }
            }
            Act::Layer(id, on) => {
                self.layers.set(id, on);
            }
            Act::Pointer(_) => {}
            Act::What => self.what_here(),
            Act::Card => {
                self.settings.card = !self.settings.card;
                if let Err(e) = self.settings.save() {
                    eprintln!("skywatch: {e}");
                }
                self.sel_at = self.t;
                self.say(if self.settings.card {
                    "Full card (V hides it)"
                } else {
                    "Card hidden: a slim line instead (V shows it)"
                });
            }
            Act::NextThing => self.cycle_thing(1),
            Act::PrevThing => self.cycle_thing(-1),
            Act::Legend => {
                self.legend = !self.legend;
                self.say(if self.legend {
                    "Legend open"
                } else {
                    "Legend folded (M opens it)"
                });
            }
            Act::ClickAt(lat, lon) => {
                if let Some(px) = self.window_px(LatLon::new(lat, lon)) {
                    self.pointer = Some(px);
                    self.click(px);
                }
            }
            Act::PointAt(lat, lon) => {
                self.pointer = self.window_px(LatLon::new(lat, lon));
                self.hover_at = f64::MIN;
            }
            Act::LayerList(id) => self.layer_list(id),
            Act::EveryLayer(all) => {
                let start = layers::registry(self.settings.layers.as_deref());
                for d in layers::DEFS {
                    self.layers.set(d.id, all || start.is_on(d.id));
                }
            }
            Act::NightSide => {
                let (_, sun_lon) = skyfeeds::astro::subsolar(self.now);
                let mut s = Side::new(Projection::Globe, 25.0, geo::wrap_lon(sun_lon + 120.0));
                s.zoom = 1.4;
                self.fly_to(s, 0.5);
            }
            Act::SelectNear(lat, lon, speed, high) => {
                self.traffic = self.feeds.traffic();
                let at = LatLon::new(lat, lon);
                let best = self
                    .traffic
                    .tracks
                    .values()
                    .map(|t| &t.now)
                    .filter(|a| a.speed.unwrap_or(0.0) >= speed)
                    .filter(|a| {
                        if high <= 0.0 {
                            a.on_ground
                        } else {
                            !a.on_ground && a.alt() <= high
                        }
                    })
                    .map(|a| (geo::distance(a.pos, at), a.hex))
                    .filter(|x| x.0 < 6000.0)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                match best {
                    Some((_, h)) => self.select(h, true),
                    None => self.say("No plane like that there now"),
                }
            }
            Act::SelectBand(low, high, stale) => {
                self.traffic = self.feeds.traffic();
                let home = self.settings.home;
                let best = self
                    .traffic
                    .tracks
                    .values()
                    .filter(|t| t.stale(self.now) == stale)
                    .filter(|t| !t.now.on_ground && (low..=high).contains(&t.now.alt()))
                    .map(|t| (geo::distance(t.now.pos, home), t.now.hex))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                match best {
                    Some((_, h)) => {
                        self.settings.card = true;
                        self.select(h, true);
                    }
                    None => self.say("No plane like that now"),
                }
            }
        }
    }

    /// The route `tr`'s callsign flies, if it fits where the plane is: a
    /// re-used callsign can carry another day's route, so one far off the
    /// line between its airports is not shown as this flight's.
    pub fn route_of(&self, tr: &Track) -> Option<Arc<skyfeeds::lookup::Route>> {
        let r = self
            .feeds
            .route(tr.now.callsign.as_deref()?)
            .known()?
            .clone();
        Some(r).filter(|r| route_fits(r, tr.now.pos))
    }

    /// The selected plane as a 3D model, while the chase camera follows it.
    pub fn chased(&self) -> Option<engine::geo::model::Pose> {
        if self.cam != Cam::Chase {
            return None;
        }
        let tr = self.track(self.sel?)?;
        let (p, alt, heading) = self.fix_of(tr)?;
        let a = &tr.now;
        // Coordinated bank angle from recent track turn rate: tan(phi) = v * omega / g.
        let bank = if a.on_ground {
            0.0
        } else {
            let mut turn_rate = 0.0;
            let n = tr.trail.len();
            if n >= 2
                && let (Some(p0), Some(p1)) = (tr.trail.get(n - 2), tr.trail.get(n - 1))
            {
                let dt = p1.t - p0.t;
                if dt > 0.5 && dt < 30.0 {
                    let h0 = geo::bearing(p0.pos, p1.pos);
                    let mut dh = (heading - h0 + 540.0).rem_euclid(360.0) - 180.0;
                    if dh.abs() > 90.0 {
                        dh = 0.0;
                    }
                    turn_rate = dh.to_radians() / dt;
                }
            }
            let v = a.speed.unwrap_or(0.0).max(20.0);
            (v * turn_rate / 9.81).atan().to_degrees().clamp(-28.0, 28.0)
        };
        Some(engine::geo::model::Pose::from_track(
            p.lat,
            p.lon,
            alt,
            heading,
            a.speed.unwrap_or(0.0),
            if a.on_ground {
                0.0
            } else {
                a.vertical_rate.unwrap_or(0.0)
            },
            bank,
        ))
    }

    /// The airport worth building in 3D now: in the chase or cockpit, the
    /// one with runways the plane is within 15 km of; else the board's.
    fn airport_close_up(&self) -> Option<LatLon> {
        let ap = self.feeds.airports()?;
        if self.cam != Cam::Map {
            let p = self.track(self.sel?)?.at(self.now).pos;
            let (a, d) = ap
                .nearest(p, 1, |a| {
                    !a.runways.is_empty()
                        && matches!(
                            a.kind,
                            skyfeeds::reference::AirportKind::Large
                                | skyfeeds::reference::AirportKind::Medium
                        )
                })
                .into_iter()
                .next()?;
            return (d < 15_000.0).then_some(a.pos);
        }
        if self.panel == Panel::Board {
            return ap.get(self.board.as_deref()?).map(|a| a.pos);
        }
        if self.layers.is_on("airports") && self.reach_km() < 25.0 {
            let (a, d) = ap
                .nearest(self.centre(), 1, |a| {
                    !a.runways.is_empty()
                        && matches!(
                            a.kind,
                            skyfeeds::reference::AirportKind::Large
                                | skyfeeds::reference::AirportKind::Medium
                        )
                })
                .into_iter()
                .next()?;
            return (d < 12_000.0).then_some(a.pos);
        }
        None
    }

    /// The chased plane's kind of aircraft: from its ICAO type, else its
    /// ADS-B category.
    pub fn chased_kind(&self) -> Option<engine::geo::aircraft::Category> {
        use engine::geo::aircraft::Category;
        let a = &self.track(self.sel?)?.now;
        a.type_code
            .as_deref()
            .and_then(Category::from_icao_type)
            .or_else(|| a.category.as_deref().and_then(Category::from_adsb_category))
    }

    /// Opens `url` (https only) in the system's browser.
    fn open_link(&mut self, url: &str, what: &str) {
        if !url.starts_with("https://") {
            return;
        }
        let r = if cfg!(target_os = "macos") {
            std::process::Command::new("open").arg(url).spawn()
        } else if cfg!(target_os = "windows") {
            std::process::Command::new("explorer").arg(url).spawn()
        } else {
            std::process::Command::new("xdg-open").arg(url).spawn()
        };
        match r {
            Ok(_) => self.say(format!("Opening {what} in the browser")),
            Err(e) => self.say(format!("Could not open the browser: {e}")),
        }
    }

    /// The earliest moment worth replaying: when half the planes now
    /// tracked already had a trail (at most three hours back).
    pub fn replay_from(&self) -> f64 {
        let mut firsts: Vec<f64> = self
            .traffic
            .tracks
            .values()
            .filter_map(|t| t.trail.first().map(|p| p.t))
            .collect();
        let mid = if firsts.is_empty() {
            self.now
        } else {
            let idx = firsts.len() / 2;
            let (_, &mut m, _) = firsts.select_nth_unstable_by(idx, f64::total_cmp);
            m
        };
        mid.clamp(self.now - 3.0 * 3600.0, self.now)
    }

    fn back(&mut self) {
        if self.placing_home {
            self.placing_home = false;
            self.say("Home stays where it was");
        } else if self.watch.shown.is_some() {
            self.watch.dismiss();
        } else if let (Panel::Things, Things::Layer(_)) = (self.panel, self.things_how) {
            self.panel = Panel::Layers;
            self.list_at = self.layer_row;
        } else if self.panel != Panel::None {
            self.panel = Panel::None;
        } else if self.cam != Cam::Map {
            self.leave_cam();
        } else if self.follow {
            self.follow = false;
        } else if self.sel.is_some() || self.picked.is_some() {
            self.sel = None;
            self.picked = None;
        } else if self.replay.is_some() {
            self.replay = None;
        } else {
            self.esc_at = self.t;
            self.say("Press Esc again to close SKYWATCH");
        }
    }

    /// A click at window pixel `px`: a chooser row, else what is under
    /// it. A plane right under it is taken at once; one thing opens its
    /// card; several open a small chooser by the pointer.
    fn click(&mut self, px: [f32; 2]) {
        // What was drawn on top is met first.
        if let Some(h) = self
            .painted
            .hits
            .iter()
            .rev()
            .find(|(r, _)| inside(*r, px))
            .map(|x| x.1.clone())
        {
            return self.hit_act(h);
        }
        if self.covered(px) {
            return;
        }
        if self.placing_home {
            match self.ground_at(px) {
                Some(at) => {
                    self.placing_home = false;
                    // In a town: home takes its name.
                    let w = self.feeds.below(at).unwrap_or_else(|| "there".into());
                    if let Some(town) = w.strip_prefix("over ") {
                        self.settings.home_name =
                            town.split(',').next().unwrap_or(town).to_string();
                    }
                    self.move_home(at);
                    self.say(format!("Home is now {w}"));
                }
                None => self.say("That is not on the Earth: click the map where home is"),
            }
            return;
        }
        let r = self.pick_r();
        let hits = self.hits(px, r);
        self.pick_ground = self.ground_at(px);
        let chooser = matches!(
            (self.panel, self.things_how),
            (Panel::Things, Things::Here(_))
        );
        match hits.as_slice() {
            [] => {
                if chooser {
                    self.panel = Panel::None;
                }
            }
            [one] => {
                if chooser {
                    self.panel = Panel::None;
                }
                self.open(one.clone(), false);
            }
            [first, ..] if matches!(first.src, crate::pick::Src::Plane(_)) => {
                if chooser {
                    self.panel = Panel::None;
                }
                self.open(first.clone(), false);
            }
            _ => self.show_things(hits, Things::Here(px), None),
        }
    }

    /// Whether window pixel `px` is on something drawn over the map.
    fn covered(&self, px: [f32; 2]) -> bool {
        self.painted.boxes.iter().any(|r| inside(*r, px))
            || self.painted.hits.iter().any(|(r, _)| inside(*r, px))
    }

    /// Moves home to `at` and saves it.
    pub fn move_home(&mut self, at: LatLon) {
        self.settings.home = at;
        self.feeds.set_home(at);
        if let Err(e) = self.settings.save() {
            self.say(format!("Could not save the settings: {e}"));
        }
    }

    /// The town typed so far would find: "Chula Vista, California".
    pub fn home_match(&self, typed: &str) -> Option<String> {
        let p = self.feeds.places()?;
        p.find(typed, 1).first().map(|x| x.label())
    }

    /// Whether window pixel `px` is on the open list panel.
    pub fn over_list(&self, px: [f32; 2]) -> bool {
        self.panel != Panel::None && self.painted.list.is_some_and(|r| inside(r, px))
    }

    /// Whether window pixel `px` is on something a click acts on.
    pub fn on_hit(&self, px: [f32; 2]) -> bool {
        self.painted.hits.iter().any(|(r, _)| inside(*r, px))
    }

    /// A click on something drawn.
    fn hit_act(&mut self, h: Hit) {
        match h {
            Hit::Row(i, plane) => {
                self.list_at = i;
                match (self.panel, plane) {
                    (Panel::Sky | Panel::Board, Some(hex)) => self.select(hex, true),
                    // A click turns a layer on or off (Enter lists it).
                    (Panel::Layers, _) => {
                        if let Some(d) = layers::in_group(self.group()).get(i) {
                            self.toggle_layer(d.id);
                        }
                    }
                    // A value steps on; any other row acts as Enter does.
                    (Panel::Settings, _) => {
                        if self.editing.is_some() {
                            self.setup_enter();
                        } else {
                            self.setup_change(1);
                        }
                    }
                    _ => self.choose(),
                }
            }
            Hit::Tab(i) => {
                match self.panel {
                    Panel::Layers => self.layer_tab = i,
                    Panel::Sky => self.sky_tab = i,
                    _ => {}
                }
                self.list_at = 0;
                self.panel_at = self.t;
            }
            Hit::Plane(hex) => self.select(hex, true),
            Hit::Key(a) => self.act(a),
            Hit::Legend => self.act(Act::Legend),
        }
    }

    /// The place drawn at window pixel `px`.
    fn ground_at(&self, px: [f32; 2]) -> Option<LatLon> {
        let k = self.scene[0] as f32 / self.window[0].max(1) as f32;
        self.pick_scene([px[0] * k, px[1] * k])
            .map(|(lat, lon)| LatLon::new(lat, lon))
    }

    /// The place (lat, lon) drawn at scene pixel `p`: Newton steps from the
    /// middle of the map, else the whole-globe search.
    pub(crate) fn pick_scene(&self, p: [f32; 2]) -> Option<(f64, f64)> {
        let c = self.centre();
        self.view
            .refine(self.scene, p, (c.lat, c.lon))
            .or_else(|| self.view.pick(self.scene, p))
    }

    /// The window pixel `p` is drawn at.
    fn window_px(&self, p: LatLon) -> Option<[f32; 2]> {
        let s = self.view.screen(self.scene, p.lat, p.lon, 0.0)?;
        let k = self.window[0] as f32 / self.scene[0].max(1) as f32;
        Some([s[0] * k, s[1] * k])
    }

    /// Opens the list of `items` (lines measured from `from`).
    fn show_things(&mut self, items: Vec<crate::pick::Item>, how: Things, from: Option<LatLon>) {
        self.things = items
            .into_iter()
            .map(|it| {
                let row = self.row_of(&it, from);
                (it, row)
            })
            .collect();
        self.things_how = how;
        self.panel = Panel::Things;
        self.panel_at = self.t;
        self.list_at = 0;
    }

    /// Shows `it`: a plane is selected, an airport opens its board,
    /// anything else its card (flying there if `fly`).
    pub fn open(&mut self, it: crate::pick::Item, fly: bool) {
        use crate::pick::Src;
        match &it.src {
            Src::Plane(h) => {
                if self.track(*h).is_some() {
                    self.select(*h, fly);
                } else {
                    // Far away (the world watch): fly there and take it
                    // when the view's feeds bring it in.
                    self.fly_to_item(&it);
                    self.feeds.set_view(it.at, 100.0);
                    self.pending_sel = Some((*h, self.t));
                }
            }
            Src::Airport(id) => {
                let id = id.clone();
                self.open_board(id);
            }
            _ => {
                if self.picked.as_ref().is_none_or(|p| !p.same(&it)) {
                    self.sel_at = self.t;
                }
                self.sel = None;
                self.follow = false;
                if self.cam != Cam::Map {
                    self.leave_cam();
                }
                if fly {
                    self.fly_to_item(&it);
                }
                self.picked = Some(it);
            }
        }
    }

    /// The list of `layer`'s items, nearest the view first (the layer
    /// turned on if it was off).
    fn layer_list(&mut self, layer: &'static str) {
        if !self.layers.is_on(layer) {
            self.toggle_layer(layer);
        }
        self.layer_row = self.list_at;
        let c = self.centre();
        let mut v: Vec<(f64, crate::pick::Item)> = self
            .items(layer)
            .iter()
            .map(|it| (geo::distance(c, it.at), it.clone()))
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.truncate(300);
        self.show_things(
            v.into_iter().map(|x| x.1).collect(),
            Things::Layer(layer),
            Some(c),
        );
        if self.things.is_empty() {
            self.say("Nothing in this layer yet: its feed may still be loading");
        }
    }

    /// W: everything under the middle of the screen.
    fn what_here(&mut self) {
        let mid = [self.window[0] as f32 * 0.5, self.window[1] as f32 * 0.5];
        let r = self.pick_r() * 1.5;
        let hits = self.hits(mid, r);
        self.pick_ground = self.ground_at(mid);
        self.show_things(hits, Things::Middle, None);
        if self.things.is_empty() {
            self.say("Nothing here from the layers that are on (L turns more on)");
        }
    }

    /// N / Shift+N: the next or previous thing near the middle.
    fn cycle_thing(&mut self, dir: i32) {
        let lost = self
            .picked
            .as_ref()
            .is_none_or(|p| !self.near.iter().any(|n| n.same(p)));
        if self.t - self.near_at > 4.0 || self.near_at > self.t || self.near.is_empty() || lost {
            self.near = self.near_middle();
        }
        self.near_at = self.t;
        let n = self.near.len() as i64;
        if n == 0 {
            self.say("Nothing near the middle from the layers that are on (L turns more on)");
            return;
        }
        let i = self
            .picked
            .as_ref()
            .and_then(|p| self.near.iter().position(|x| x.same(p)))
            .map_or(if dir > 0 { 0 } else { n - 1 }, |i| {
                (i as i64 + i64::from(dir)).rem_euclid(n)
            });
        if let Some(it) = self.near.get(i as usize).cloned() {
            self.pick_ground =
                self.ground_at([self.window[0] as f32 * 0.5, self.window[1] as f32 * 0.5]);
            self.open(it, false);
        }
    }

    /// What the pointer rests on (looked at when it moved, a few times a
    /// second at most).
    fn hover_step(&mut self) {
        // The picked thing's data refreshed as its feed refreshes.
        if self.t - self.picked_at > 5.0 || self.picked_at > self.t {
            self.picked_at = self.t;
            if let Some(p) = self.picked.clone()
                && let Some(n) = self.items(p.layer).iter().find(|x| x.same(&p))
            {
                self.picked = Some(n.clone());
            }
        }
        let Some(px) = self.pointer else {
            self.hover = None;
            return;
        };
        if self.hover_from == Some(px) && self.t - self.hover_at < 1.0 && self.hover_at <= self.t {
            return;
        }
        if self.t - self.hover_at < 0.1 && self.hover_at <= self.t {
            return;
        }
        self.hover_at = self.t;
        self.hover_from = Some(px);
        if self.tv.is_some() || self.overlay != Overlay::None {
            self.hover = None;
            return;
        }
        if self.covered(px) {
            self.hover = None;
            return;
        }
        let r = self.pick_r();
        let n = self.hits(px, r);
        self.hover = n.first().map(|it| {
            let more = n.len().saturating_sub(1);
            let mut it = it.clone();
            if more > 0 {
                it.detail = format!("and {more} more: click to choose");
            }
            (it, px)
        });
    }

    // ------------------------------------------------------------ per frame

    /// Runs time on to `now` (Unix seconds), `dt` seconds since the last
    /// frame; `gpu_ms` is the last frame's GPU time if known.
    pub fn step(&mut self, now: f64, dt: f64, gpu_ms: Option<f32>) {
        self.now = now;
        self.t += dt;
        self.fps += ((1.0 / dt.max(1e-3)) as f32 - self.fps) * 0.05;
        let ms = gpu_ms.unwrap_or((dt * 1000.0) as f32);
        self.governor.budget_ms = 1000.0 / self.settings.max_fps.max(1) as f32;
        self.governor.frame(&mut self.quality, ms, dt as f32);
        if let Some(r) = &mut self.replay
            && r.playing
        {
            r.t += dt * r.rate;
            if r.t >= now {
                self.replay = None;
                self.hint = Some(("Caught up: live".into(), self.t + 3.0));
            }
        }
        if self.hint.as_ref().is_some_and(|h| h.1 < self.t) {
            self.hint = None;
        }
        self.traffic = self.feeds.traffic();
        if self.sel.is_some_and(|h| self.traffic.get(h).is_none()) {
            self.sel = None;
            self.follow = false;
            self.leave_cam();
            self.say("That plane is out of range now");
        }
        // The view: a fly-to, the morph, following, the plane's cameras.
        if let Some(f) = self.fly {
            let k = ((self.t - f.t0) / f.dur).clamp(0.0, 1.0);
            let e = k * k * (3.0 - 2.0 * k);
            let mut s = f.to;
            s.lat = f.from.lat + (f.to.lat - f.from.lat) * e;
            s.lon = lerp_lon(f.from.lon, f.to.lon, e);
            let far = geo::distance(
                LatLon::new(f.from.lat, f.from.lon),
                LatLon::new(f.to.lat, f.to.lon),
            ) / 1000.0;
            let bump = (far / 1500.0).clamp(0.0, 3.0) * (std::f64::consts::PI * e).sin();
            s.zoom = f.from.zoom + (f.to.zoom - f.from.zoom) * e - bump;
            s.tilt = f.from.tilt + (f.to.tilt - f.from.tilt) * e;
            s.roll = f.from.roll + (f.to.roll - f.from.roll) * e;
            s.pan = [
                f.from.pan[0] + (f.to.pan[0] - f.from.pan[0]) * e,
                f.from.pan[1] + (f.to.pan[1] - f.from.pan[1]) * e,
            ];
            if s.proj != Projection::Globe && s.proj != Projection::Azimuthal {
                s = Side {
                    zoom: s.zoom,
                    ..Side::new(s.proj, s.lat, s.lon)
                };
            }
            self.view.a = s;
            self.view.b = s;
            self.view.mix = 0.0;
            if k >= 1.0 {
                self.fly = None;
            }
        }
        self.view.step(dt);
        // What changed since the last frame starts its animation (the
        // panels slide and fade in from when it changed).
        let key = (self.panel, self.layer_tab, self.sky_tab);
        if self.anim_panel != key {
            self.anim_panel = key;
            self.panel_at = self.t - dt;
        }
        if self.anim_sel != self.sel {
            self.anim_sel = self.sel;
            self.sel_at = self.t - dt;
        }
        if self.anim_overlay != self.overlay {
            self.anim_overlay = self.overlay;
            self.overlay_at = self.t - dt;
        }
        let sel_fix = self
            .sel
            .and_then(|h| self.track(h).cloned())
            .and_then(|t| self.fix_of(&t));
        if let Some((p, alt, heading)) = sel_fix {
            let side = match self.cam {
                // The orbit camera waits over the plane for the way back.
                Cam::Chase | Cam::Cockpit => {
                    Some(self.side_at(p, Some(self.view.target().zoom.max(9.0))))
                }
                Cam::Map if self.follow && self.fly.is_none() => {
                    let cur = *self.view.target();
                    let mut s = self.side_at(p, None);
                    if cur.proj == Projection::Globe {
                        s.tilt = cur.tilt;
                    }
                    Some(s)
                }
                Cam::Map => None,
            };
            if let Some(s) = side {
                if self.view.morphing() {
                    self.view.b = s;
                } else {
                    self.view.a = s;
                    self.view.b = s;
                }
            }
            // The plane's own cameras (the engine blends into them).
            let pitch = self
                .sel
                .and_then(|h| self.track(h))
                .and_then(|t| Some((t.now.vertical_rate?, t.now.speed?)))
                .map_or(0.0, |(v, s)| v.atan2(s.max(30.0)).to_degrees());
            match self.cam {
                Cam::Chase => {
                    use engine::geo::aircraft::Category;
                    let base = match self.chased_kind() {
                        Some(Category::WideBody) => 105.0,
                        Some(Category::Light | Category::Helicopter) => 48.0,
                        Some(Category::BusinessJet | Category::RegionalJet | Category::Turboprop) => 68.0,
                        Some(Category::NarrowBody) | None => 80.0,
                    };
                    let back = base + alt.min(10_000.0) * 0.003;
                    self.view.set_local(Some(LocalCam::chase(
                        p.lat,
                        p.lon,
                        alt.max(2.0),
                        heading + self.chase_orbit,
                        back,
                        back * 0.24,
                    )));
                }
                Cam::Cockpit => {
                    // The eye in the cockpit, a little over the fuselage's axis.
                    let mut c = LocalCam::new(p.lat, p.lon, alt + 1.0, heading, pitch - 4.0);
                    c.fov_deg = 65.0;
                    self.view.set_local(Some(c));
                }
                Cam::Map => self.view.set_local(None),
            }
        } else if self.cam != Cam::Map || self.view.local_on {
            if self.sel.is_none() {
                self.cam = Cam::Map;
            }
            self.view.set_local(None);
        }
        self.layers.step(dt as f32);
        let _s = crate::profile::scope("step: wants and view");
        self.want_step();
        // The local feeds follow the view.
        if now - self.view_sent > 3.0 && self.fly.is_none() {
            self.view_sent = now;
            let nm = (self.reach_km() * 1000.0 / geo::NM).clamp(40.0, 250.0);
            self.feeds.set_view(self.centre(), nm);
        }
        if let Some(h) = self.sel
            && (self.sel_reading.as_ref().is_none_or(|r| r.0 != h)
                || self.t - self.reading_at > 1.0
                || self.reading_at > self.t)
        {
            self.reading_at = self.t;
            self.sel_reading = Some((h, self.feeds.flight_phase(h)));
        }
        drop(_s);
        if let Some((h, at)) = self.pending_sel {
            if self.traffic.get(h).is_some() {
                self.pending_sel = None;
                self.select(h, false);
                self.follow = true;
            } else if self.t - at > 60.0 || at > self.t {
                self.pending_sel = None;
            }
        }
        let s = crate::profile::scope("step: alerts");
        self.alerts_check();
        drop(s);
        let _s = crate::profile::scope("step: hover");
        self.hover_step();
        drop(_s);
        let s = crate::profile::scope("step: tv and house log");
        self.tv_step(dt);
        if self.t - self.log_at > 5.0 || self.log_at > self.t {
            self.log_at = self.t;
            self.house_log = Arc::new(self.feeds.house_log());
        }
        drop(s);
        // Close up every quarter second (new reports ease in); a wide view's
        // planes move less than a pixel a second, and the GPU carries them
        // on between builds.
        let _s = crate::profile::scope("step: aircraft");
        self.fleet_step(dt);
        drop(_s);
        if self.layers.is_on("satellites")
            && (self.t - self.sats_built > 0.15 || self.sats_built > self.t)
        {
            let _s = crate::profile::scope("step: satellites");
            self.build_satellites();
            self.sats_built = self.t;
        }
        if self.t - self.slow_built > 2.0 || self.slow_built > self.t {
            let _s = crate::profile::scope("step: slow layers");
            self.build_slow();
            self.slow_built = self.t;
        }
    }

    /// The planes worth a look within [`WORTH_A_LOOK_M`] of the middle,
    /// best first.
    pub fn interesting(&mut self) -> Arc<Vec<skyfeeds::traffic::Interest>> {
        if self.t - self.interest.0 > 1.0 || self.interest.0 > self.t {
            let _s = crate::profile::scope("paint: worth a look");
            let list = self
                .feeds
                .interesting(self.centre(), WORTH_A_LOOK_M / 1000.0, self.now);
            self.interest = (self.t, Arc::new(list));
        }
        self.interest.1.clone()
    }

    /// Wakes the on-demand sources a layer that is on shows, and puts the
    /// others to sleep.
    fn want_step(&mut self) {
        // Fast path: check without allocating when the active on-demand set is unchanged.
        let mut matched = 0usize;
        let mut extra = false;
        for (i, w) in self.wanted.iter().enumerate() {
            let _ = i;
            let active = layers::DEFS
                .iter()
                .any(|d| self.layers.is_on(d.id) && d.sources.contains(w));
            if active {
                matched += 1;
            } else {
                extra = true;
                break;
            }
        }
        if !extra && matched == self.wanted.len() {
            let all_known = layers::DEFS
                .iter()
                .filter(|d| self.layers.is_on(d.id))
                .flat_map(|d| d.sources.iter())
                .filter(|s| s.on_demand())
                .all(|s| self.wanted.contains(s));
            if all_known {
                return;
            }
        }
        let mut want = Vec::new();
        for d in layers::DEFS.iter().filter(|d| self.layers.is_on(d.id)) {
            for s in d.sources.iter().filter(|s| s.on_demand()) {
                if !want.contains(s) {
                    want.push(*s);
                }
            }
        }
        for d in layers::DEFS {
            for s in d.sources.iter().filter(|s| s.on_demand()) {
                self.feeds.want(*s, want.contains(s));
            }
        }
        self.wanted = want;
    }

    fn alerts_check(&mut self) {
        if self.t - self.alerts_at > 2.0 || self.alerts_at > self.t {
            self.alerts_at = self.t;
            let ap = self.feeds.airports();
            let near = |p: LatLon| {
                let ap = ap.as_ref()?;
                let (a, d) = ap
                    .nearest(p, 1, |a| !a.runways.is_empty())
                    .into_iter()
                    .next()?;
                (d < 6000.0).then(|| {
                    a.iata
                        .as_deref()
                        .or(a.icao.as_deref())
                        .unwrap_or(&a.ident)
                        .to_string()
                })
            };
            self.watch.check(
                &self.settings.alerts,
                self.settings.home,
                &self.traffic,
                self.now,
                near,
            );
            // Launches from the pads near home: within the hour, told once;
            // TV mode shows one from half an hour before.
            let home = self.settings.home;
            let mut tv_launch = None;
            if let Some(ls) = self.feeds.launches() {
                let (off, zone) = self.settings.offset(self.now);
                for l in skyfeeds::launches::near(&ls, home, 1500.0) {
                    let dt = l.net - self.now;
                    let when = format!("{} {zone}", self.settings.units.clock(l.net, off, false));
                    if self.settings.alerts.launches && (0.0..3600.0).contains(&dt) {
                        let hint = l.visibility(home).hint;
                        self.watch.launch(
                            &l.id,
                            format!(
                                "Launch at {when}: {} from {}. {hint}",
                                l.name, l.pad.location
                            ),
                            self.now,
                        );
                    }
                    if tv_launch.is_none() && (-900.0..1800.0).contains(&dt) {
                        tv_launch = Some((
                            l.pad.at,
                            format!("Launch: {}", l.rocket),
                            format!(
                                "{} from {} at {when}",
                                if l.mission.is_empty() {
                                    l.name.clone()
                                } else {
                                    l.mission.clone()
                                },
                                l.pad.location
                            ),
                        ));
                    }
                }
            }
            if let Some(tv) = &mut self.tv {
                tv.launch = tv_launch;
            }
        }
        self.watch.step(self.t);
    }

    /// Rebuilds the planes that are due, most needed first and within a
    /// time budget ([`crate::fleet`]), and hands the layers every point
    /// every `every` seconds (at once after a change of selection, camera
    /// or replay).
    fn fleet_step(&mut self, dt: f64) {
        let every = if self.reach_km() < 400.0 || self.cam != Cam::Map || self.replay.is_some() {
            0.25
        } else {
            1.0
        };
        let mut fleet = std::mem::take(&mut self.fleet);
        let traffic = self.traffic.clone();
        fleet.sync(&traffic);
        // A replay's seek, a new rate or a pause moves every point; a new
        // selection or camera changes two.
        let key = (
            self.replay.map(|r| {
                if r.playing {
                    (r.rate * 1000.0) as i64
                } else {
                    0
                }
            }),
            self.sel,
            self.cam,
        );
        let rt = self.replay.map(|r| r.t);
        let jumped = match (self.fleet_rt, rt) {
            (None, None) => false,
            (Some(a), Some(b)) => {
                let step = self.replay.map_or(0.0, |r| r.rate * dt);
                (b - a - step).abs() > 5.0 + step.abs()
            }
            _ => true,
        };
        self.fleet_rt = rt;
        let changed = key != self.fleet_key;
        if jumped || key.0 != self.fleet_key.0 {
            fleet.stale_all();
        } else if changed {
            for h in [self.fleet_key.1, self.sel].into_iter().flatten() {
                fleet.stale(h);
            }
        }
        self.fleet_key = key;
        let reach = self.reach_km() * 1000.0;
        let centre = self.centre();
        let plan = crate::fleet::Plan {
            near: Reach::new(centre, reach * 1.25 + 20_000.0),
            near_every: every,
            far_every: 5.0,
            sel: self.sel,
        };
        let close = (reach < 150_000.0 || self.cam != Cam::Map)
            .then(|| Reach::new(centre, (reach * 1.5).max(30_000.0)));
        let t = self.app_t(self.now);
        let k = match self.replay {
            None => 1.0,
            Some(r) if r.playing => r.rate,
            Some(_) => 0.0,
        };
        let due = fleet.take_due(&traffic, &plan, self.t);
        let start = std::time::Instant::now();
        for (i, hex) in due.iter().enumerate() {
            if i % 16 == 15 && start.elapsed().as_secs_f64() > BUILD_BUDGET_S {
                break;
            }
            let Some(tr) = traffic.tracks.get(hex) else {
                continue;
            };
            let old = fleet.get(*hex).copied();
            let surface = match old.map(|b| b.surface) {
                Some(s) if self.t - s.at < 1.0 && s.at <= self.t => s,
                _ => self.surface_of(&tr.now, close.as_ref()),
            };
            let selected = self.sel == Some(*hex);
            let built = match self.fix_with(tr, Some(surface)) {
                Some((p, alt, heading)) => {
                    let stale = self.replay.is_none() && tr.stale(self.now);
                    let mut pt =
                        convert::aircraft_point(tr, p, alt, heading, t, k, selected, stale);
                    // In the cockpit the eye is inside it; the chase shows
                    // its model.
                    pt.set_flag(
                        engine::geo::points::HIDDEN,
                        selected && self.cam != Cam::Map,
                    );
                    crate::fleet::Built {
                        point: pt,
                        pos: p,
                        alt,
                        at: self.t,
                        surface,
                        shown: true,
                        military: tr.now.flags.military,
                        emergency: convert::is_emergency(tr),
                    }
                }
                // Not in the replay's moment: kept hidden, looked at again
                // when due.
                None => match old {
                    Some(mut b) => {
                        b.point.set_flag(engine::geo::points::HIDDEN, true);
                        b.shown = false;
                        b.at = self.t;
                        b
                    }
                    None => crate::fleet::Built::hidden(tr.now.pos, self.t, surface),
                },
            };
            fleet.put(*hex, built);
        }
        fleet.give_back(due);
        self.fleet = fleet;
        if self.fleet.dirty
            && (changed || jumped || self.t - self.built >= every || self.built > self.t)
        {
            self.built = self.t;
            self.publish_aircraft(t, centre, reach);
        }
    }

    /// Hands the layers every plane's point, the military rings and the
    /// emergencies' pulses, the trails near the view and the selected path.
    fn publish_aircraft(&mut self, t: f32, centre: LatLon, reach: f64) {
        let (pts, fixes) = self.fleet.published(self.sel);
        let mut alerts = Vec::new();
        let mut pulses = Vec::new();
        for (hex, b) in self.fleet.iter().filter(|(_, b)| b.shown) {
            if b.emergency {
                // A phase of its own that holds between builds (a start
                // at each build began its rings again).
                let phase = (hex % 16) as f32 * 0.1;
                pulses.push(convert::pulse(b.pos, phase, 1.6, 25.0, convert::EMERGENCY));
            }
            if b.military {
                alerts.push(convert::marker(
                    b.pos,
                    b.alt as f32,
                    Shape::Ring,
                    9.0,
                    lin(convert::MILITARY, 0.9),
                    t,
                ));
            }
        }
        // Short trails for the planes near the view: each plane's flown
        // points are worked out again only when its trail gains or drops a
        // point (or its height's surface changes).
        let mut trails = Vec::new();
        let mut cache = std::mem::take(&mut self.trail_cache);
        let mut kept = std::collections::HashMap::with_capacity(cache.len());
        if self.layers.is_on("trails") && reach < 400_000.0 {
            let within = Reach::new(centre, reach);
            let until = self.replay.map_or(f64::MAX, |r| r.t);
            let from = until.min(self.now) - 8.0 * 60.0;
            for (hex, b) in self.fleet.iter() {
                if !b.shown || self.sel == Some(*hex) || !within.holds(b.pos) {
                    continue;
                }
                let Some(tr) = self.traffic.tracks.get(hex) else {
                    continue;
                };
                let first = tr.trail.partition_point(|q| q.t <= from);
                let last = tr.trail.partition_point(|q| q.t <= until);
                let key = TrailKey {
                    first,
                    last,
                    end_t: tr.trail.get(last.wrapping_sub(1)).map_or(0.0, |q| q.t),
                    qnh: b.surface.qnh,
                    low: b.surface.low,
                };
                let flown = match cache.remove(hex) {
                    Some((k, pts)) if k == key => pts,
                    _ => tr
                        .trail
                        .get(first..last)
                        .unwrap_or_default()
                        .iter()
                        .map(|q| {
                            let h = self.height_of(tr, q.pos, q.alt, q.alt <= 0.0);
                            [q.pos.lat as f32, q.pos.lon as f32, h as f32]
                        })
                        .collect(),
                };
                if !flown.is_empty() {
                    let mut pts = Vec::with_capacity(flown.len() + 1);
                    pts.extend_from_slice(&flown);
                    pts.push([b.pos.lat as f32, b.pos.lon as f32, b.alt as f32]);
                    let rgb = convert::alt_rgb(b.alt, tr.now.on_ground);
                    trails.push(Line::new(pts, lin(rgb, 0.35), 1.2));
                }
                kept.insert(*hex, (key, flown));
            }
        }
        self.trail_cache = kept;
        self.points = Arc::new(pts);
        self.fixes = Arc::new(fixes);
        self.alerts = Arc::new(alerts);
        self.pulses = Arc::new(pulses);
        self.trails = Arc::new(trails);
        self.path = Arc::new(self.selected_path());
    }

    /// The selected plane's trail (coloured by altitude) and its way on to
    /// its destination.
    fn selected_path(&self) -> Vec<Line> {
        let Some(tr) = self.sel.and_then(|h| self.track(h).cloned()) else {
            return Vec::new();
        };
        let Some((p, alt, _)) = self.fix_of(&tr) else {
            return Vec::new();
        };
        let until = self.replay.map_or(f64::MAX, |r| r.t);
        // Drawn at its true height, coloured by the altitude it reported.
        let mut pts: Vec<(f32, f32, f32, f64)> = tr
            .trail
            .iter()
            .filter(|q| q.t <= until)
            .map(|q| {
                let h = self.height_of(&tr, q.pos, q.alt, q.alt <= 0.0);
                (q.pos.lat as f32, q.pos.lon as f32, h as f32, q.alt)
            })
            .collect();
        pts.push((
            p.lat as f32,
            p.lon as f32,
            alt as f32,
            self.reported_alt(&tr),
        ));
        let mut out = Vec::new();
        // Pieces of one colour each.
        let mut run: Vec<[f32; 3]> = Vec::new();
        let mut run_rgb = None;
        for (lat, lon, a, reported) in pts {
            let rgb = convert::alt_rgb(reported, reported <= 0.0);
            if let Some(c) = run_rgb.filter(|c| *c != rgb) {
                let last = run.last().copied();
                out.push(Line::new(std::mem::take(&mut run), lin(c, 0.95), 2.6));
                run.extend(last);
            }
            run_rgb = Some(rgb);
            run.push([lat, lon, a]);
        }
        if let Some(c) = run_rgb
            && run.len() >= 2
        {
            out.push(Line::new(run, lin(c, 0.95), 2.6));
        }
        if self.replay.is_none()
            && let Some(r) = self.route_of(&tr)
        {
            let d = r.destination.pos;
            let mut l = Line::great_circle(
                (p.lat as f32, p.lon as f32),
                (d.lat as f32, d.lon as f32),
                0.0,
                lin(0xffffff, 0.7),
                1.8,
            );
            l.dash_km = 25.0;
            l.flow_kmps = 4.0;
            out.push(l);
        }
        out
    }

    /// The layers that change slowly: lightning, satellites, runways,
    /// radar.
    fn build_slow(&mut self) {
        let t = self.app_t(self.now);
        if self.layers.is_on("lightning")
            && let Some(f) = self.feeds.lightning()
        {
            let pts = f
                .iter()
                .map(|f| {
                    let age = ((self.now - f.time) / 900.0).clamp(0.0, 1.0) as f32;
                    convert::marker(
                        f.pos,
                        0.0,
                        Shape::Dot,
                        3.0,
                        lin(0xfff27a, 1.0 - 0.8 * age),
                        t,
                    )
                })
                .collect();
            self.lightning = Arc::new(pts);
        }
        // Runways of the airports near the middle, when close.
        if self.layers.is_on("airports")
            && self.reach_km() < 120.0
            && let Some(ap) = self.feeds.airports()
        {
            let c = self.centre();
            let mut lines = Vec::new();
            for (a, _) in ap.nearest(c, 30, |a| !a.runways.is_empty()) {
                for r in &a.runways {
                    if let (Some(lo), Some(hi)) = (r.low.pos, r.high.pos) {
                        let w = (r.width_ft.unwrap_or(100.0) / 40.0).clamp(1.5, 5.0) as f32;
                        lines.push(Line::new(
                            vec![
                                [lo.lat as f32, lo.lon as f32, 0.0],
                                [hi.lat as f32, hi.lon as f32, 0.0],
                            ],
                            lin(0xe8e8f0, 0.85),
                            w,
                        ));
                    }
                }
            }
            self.runways = Arc::new(lines);
        } else if !self.runways.is_empty() {
            self.runways = Arc::new(Vec::new());
        }
        if self.layers.is_on("radar") {
            self.build_radar();
        }
        self.airport3d = self.airport_close_up();
    }

    /// Propagates space stations (ISS, Tiangong, etc.) and Starlink smoothly.
    fn build_satellites(&mut self) {
        let Some(s) = self.feeds.satellites() else {
            return;
        };
        let t = self.app_t(self.now);
        let mut pts = Vec::new();
        let mut path = Vec::new();
        for sat in s.iter() {
            let iss = sat.norad == skyfeeds::orbit::ISS;
            let station = sat.group == "stations";
            if !iss && !station && sat.group != "starlink" {
                continue;
            }
            let Some(f) = sat.at(self.now) else { continue };
            let alt = (f.alt_km * 1000.0) as f32;
            if iss {
                pts.push(convert::marker(
                    f.at,
                    alt,
                    Shape::Diamond,
                    11.0,
                    lin(0xffffff, 1.0),
                    t,
                ));
                let line: Vec<[f32; 3]> = (-15..=90)
                    .filter_map(|m| sat.at(self.now + f64::from(m) * 60.0))
                    .map(|f| [f.at.lat as f32, f.at.lon as f32, (f.alt_km * 1000.0) as f32])
                    .collect();
                let mut l = Line::new(line, lin(0xe0f2fe, 0.75), 2.0);
                l.dash_km = 180.0;
                path.push(l);
            } else if station {
                pts.push(convert::marker(
                    f.at,
                    alt,
                    Shape::Diamond,
                    6.5,
                    lin(0xffd27a, 0.9),
                    t,
                ));
            } else {
                pts.push(convert::marker(
                    f.at,
                    alt,
                    Shape::Dot,
                    2.2,
                    lin(0x88d4ff, 0.8),
                    t,
                ));
            }
        }
        self.sats = Arc::new(pts);
        self.sat_path = Arc::new(path);
    }

    /// Every radar tile of the window is in (building it if not).
    pub fn radar_ready(&mut self) -> bool {
        self.build_radar();
        self.mrms_key.is_some()
            || self
                .radar_key
                .is_some_and(|k| self.radar_have as u32 == k.nx * k.ny)
    }

    /// Over the US, NOAA's MRMS mosaic (1 km, every 2 minutes) for the
    /// view's box: whether it is used.
    fn build_mrms(&mut self) -> bool {
        let c = self.centre();
        if !(20.0..55.0).contains(&c.lat) || !(-130.0..-60.0).contains(&c.lon) {
            self.mrms_key = None;
            return false;
        }
        let Some(m) = self.feeds.mrms() else {
            return false;
        };
        let reach = self.reach_km().clamp(50.0, 2500.0);
        let dlat = reach / 111.0;
        let dlon = dlat / c.lat.to_radians().cos().max(0.2);
        // Rebuilt when the map or the view moved by a fifth of the box.
        let key = (
            m.time as i64,
            (c.lat / dlat * 5.0).round() as i64,
            (c.lon / dlon * 5.0).round() as i64,
            (reach.ln() * 4.0).round() as i64,
        );
        if self.mrms_key == Some(key) {
            return true;
        }
        let (n, sth, w, e) = (c.lat + dlat, c.lat - dlat, c.lon - dlon, c.lon + dlon);
        let (nx, ny) = (512u32, 512u32);
        let mut values = Vec::with_capacity((nx * ny) as usize);
        for j in 0..ny {
            let lat = n - (n - sth) * (f64::from(j) + 0.5) / f64::from(ny);
            for i in 0..nx {
                let lon = w + (e - w) * (f64::from(i) + 0.5) / f64::from(nx);
                let v = m.dbz(lat, lon).filter(|v| v.is_finite()).unwrap_or(0.0);
                values.push(v.max(0.0) as f32);
            }
        }
        self.radar = Some(Arc::new(Grid {
            size: [nx, ny],
            channels: 1,
            values,
            bounds: [n as f32, sth as f32, w as f32, e as f32],
        }));
        self.mrms_key = Some(key);
        true
    }

    fn build_radar(&mut self) {
        if self.build_mrms() {
            return;
        }
        let Some(radar) = self.feeds.radar() else {
            return;
        };
        let frame = radar.frames.len().saturating_sub(1);
        let zoom = self.view.target().zoom;
        let z = ((zoom + 1.5).floor().clamp(2.0, 7.0)) as u32;
        let n = 1u32 << z;
        let c = self.centre();
        let (cx, cy) = imagery::tile_of(c.lat, c.lon, z);
        let span = n.min(4);
        let x0 = cx.saturating_sub(span / 2).min(n - span);
        let y0 = cy.saturating_sub(span / 2).min(n - span);
        let key = RadarKey {
            z,
            x0,
            y0,
            nx: span,
            ny: span,
            frame,
        };
        let tiles: Vec<Option<Arc<imagery::Rgba>>> = (0..span)
            .flat_map(|j| (0..span).map(move |i| (x0 + i, y0 + j)))
            .map(|(x, y)| self.feeds.radar_tile(frame, z, x, y))
            .collect();
        let have = tiles.iter().filter(|t| t.is_some()).count();
        if self.radar_key != Some(key) || have != self.radar_have {
            if have > 0 {
                self.radar = Some(Arc::new(convert::radar_grid(&tiles, z, x0, y0, span, span)));
            }
            self.radar_key = Some(key);
            self.radar_have = have;
        }
    }

    /// The airports to show as points (large and medium), once loaded.
    fn airport_points(&mut self) -> Option<Arc<Vec<Point>>> {
        let t = self.app_t(self.epoch);
        self.airport_pts.get(self.feeds.airports(), |ap| {
            Some(
                ap.list
                    .iter()
                    .filter(|a| {
                        matches!(
                            a.kind,
                            skyfeeds::reference::AirportKind::Large
                                | skyfeeds::reference::AirportKind::Medium
                        )
                    })
                    .map(|a| {
                        let large = a.kind == skyfeeds::reference::AirportKind::Large;
                        convert::marker(
                            a.pos,
                            0.0,
                            Shape::Square,
                            if large { 4.5 } else { 3.0 },
                            lin(if large { 0xf0f0ff } else { 0xb8c0d0 }, 0.85),
                            t,
                        )
                    })
                    .collect(),
            )
        })
    }

    /// The frame for the scene: the view, the Sun, the fades and every
    /// layer's data.
    pub fn geo_frame(&mut self, size: [u32; 2]) -> GeoFrame {
        self.scene = size;
        let on = |l: &Layers, id: &str| l.list().any(|e| e.0.id == id && e.2 > 0.0);
        let mut feeds: Vec<(&'static str, Feed)> = vec![
            ("aircraft", Feed::Points(self.points.clone())),
            ("alerts", Feed::Points(self.alerts.clone())),
            ("alert_pulses", Feed::Pulses(self.pulses.clone())),
            ("trails", Feed::Lines(self.trails.clone())),
            ("path", Feed::Lines(self.path.clone())),
        ];
        let l = self.layers.clone();
        let w = 2048;
        if (on(&l, "clouds_ir") || on(&l, "clouds3d"))
            && let Some(g) = self.clouds_ir.get(self.feeds.clouds_infrared(), |c| {
                Some(convert::cloud_cover(&c.image, w, true))
            })
        {
            if on(&l, "clouds_ir") {
                feeds.push(("clouds_ir", Feed::Grid(g.clone())));
            }
            if on(&l, "clouds3d") {
                feeds.push(("clouds3d", Feed::Grid(g)));
            }
        }
        if on(&l, "clouds_tc")
            && let Some(g) = self.clouds_tc.get(self.feeds.clouds_true_colour(), |c| {
                Some(convert::cloud_cover(&c.image, w, false))
            })
        {
            feeds.push(("clouds_tc", Feed::Grid(g)));
        }
        let winds = self.feeds.winds();
        let uv = |g: &skyfeeds::gfs::Gfs, level| {
            let f = g.winds.iter().find(|w| w.level == level)?;
            Some(convert::gfs_grid(
                f.uv.iter().flat_map(|v| [v[0], v[1]]).collect(),
                2,
            ))
        };
        if on(&l, "wind_jet")
            && let Some(g) = self
                .jet
                .get(winds.clone(), |g| uv(g, skyfeeds::gfs::Level::Hpa250))
        {
            feeds.push(("wind_jet", Feed::Grid(g)));
        }
        if on(&l, "wind_sfc")
            && let Some(g) = self
                .sfc
                .get(winds.clone(), |g| uv(g, skyfeeds::gfs::Level::Surface10m))
        {
            feeds.push(("wind_sfc", Feed::Grid(g)));
        }
        if (on(&l, "pressure") || on(&l, "isobars"))
            && let Some(g) = self.pressure.get(winds, |g| {
                (g.pressure.len() == skyfeeds::gfs::NI * skyfeeds::gfs::NJ)
                    .then(|| convert::gfs_grid(g.pressure.clone(), 1))
            })
        {
            feeds.push(("pressure", Feed::Grid(g.clone())));
            feeds.push(("isobars", Feed::Grid(g)));
        }
        if on(&l, "radar")
            && let Some(g) = &self.radar
        {
            feeds.push(("radar", Feed::Grid(g.clone())));
        }
        let t = self.app_t(self.epoch);
        if on(&l, "metars")
            && let Some(p) = self.metar_pts.get(self.feeds.metars(), |m| {
                Some(
                    m.iter()
                        .map(|m| {
                            convert::marker(
                                m.pos,
                                0.0,
                                Shape::Dot,
                                4.0,
                                lin(convert::category_rgb(m.category.as_deref()), 0.95),
                                t,
                            )
                        })
                        .collect(),
                )
            })
        {
            feeds.push(("metars", Feed::Points(p)));
        }
        if on(&l, "hazards")
            && let Some(h) = self.hazard_lines.get(self.feeds.hazards(), |h| {
                Some(
                    h.iter()
                        .filter(|h| h.area.len() >= 3)
                        .map(|h| {
                            let rgb = convert::hazard_rgb(&h.hazard);
                            convert::ring(&h.area, 0.0, lin(rgb, 0.8), 1.8)
                        })
                        .collect(),
                )
            })
        {
            feeds.push(("hazards", Feed::Lines(h)));
        }
        if on(&l, "quakes")
            && let Some(q) = self.quake_pulses.get(self.feeds.quakes(), |q| {
                Some(
                    q.iter()
                        .filter(|q| q.mag >= 2.5)
                        .enumerate()
                        .map(|(i, q)| {
                            convert::pulse(
                                q.pos,
                                i as f32 * 0.37,
                                3.0,
                                (q.mag as f32 * 40.0).clamp(30.0, 400.0),
                                0xff7040,
                            )
                        })
                        .collect(),
                )
            })
        {
            feeds.push(("quakes", Feed::Pulses(q)));
        }
        if on(&l, "fires")
            && let Some(f) = self.fire_pts.get(self.feeds.fires(), |f| {
                Some(
                    f.iter()
                        .map(|f| {
                            convert::marker(
                                f.pos,
                                0.0,
                                Shape::Dot,
                                (1.5 + f.frp.sqrt() * 0.15).min(5.0) as f32,
                                lin(0xff6a1a, 0.85),
                                t,
                            )
                        })
                        .collect(),
                )
            })
        {
            feeds.push(("fires", Feed::Points(f)));
        }
        if on(&l, "airports")
            && let Some(a) = self.airport_points()
        {
            feeds.push(("airports", Feed::Points(a)));
            feeds.push(("runways", Feed::Lines(self.runways.clone())));
        }
        if on(&l, "lightning") {
            feeds.push(("lightning", Feed::Points(self.lightning.clone())));
        }
        if on(&l, "satellites") {
            feeds.push(("satellites", Feed::Points(self.sats.clone())));
            feeds.push(("sat_path", Feed::Lines(self.sat_path.clone())));
        }
        {
            let _s = crate::profile::scope("layers: extra feeds");
            self.extra_feeds(&mut feeds);
        }
        let mut fades = self.layers.fades(&self.view);
        // The layers' helpers share their fades.
        let fade = |id: &str| fades.iter().find(|f| f.0 == id).map_or(0.0, |f| f.1);
        let extra = [
            ("alert_pulses", fade("alerts")),
            ("runways", fade("airports")),
            ("sat_path", fade("satellites")),
            ("launch_path", fade("launches")),
            (
                "airport3d",
                fade("airports") * self.view.globe_weight() as f32,
            ),
            ("ash", fade("volcanoes")),
            ("storm_points", fade("storms")),
            ("hms_fires", fade("smoke")),
            ("tide", fade("buoys")),
            ("storm_tracks", fade("storms")),
            ("night_lights", fade("night")),
            (
                "airliner",
                fade("aircraft") * self.view.globe_weight() as f32,
            ),
        ];
        for (id, f) in extra {
            fades.push((id, f));
        }
        GeoFrame {
            view: self.view,
            time: f64::from(self.app_t(self.now)),
            sun: sun::direction(self.now),
            size,
            quality: self.quality,
            fades,
            feeds,
        }
    }

    /// Seconds until the next frame is worth drawing (0: at the display's
    /// every refresh). Full rate while anything moves fast on screen:
    /// input, a fly or a morph, a panel sliding, a layer fading, a banner,
    /// the plane's own cameras, TV, the wind. Otherwise as long as the
    /// fastest thing drawn takes to move half a pixel: a jet at 300 m/s
    /// (faster in a replay), the selected route's dashes at 4 km/s; at
    /// least 10 frames a second (30 with a pulsing ring), at most
    /// [`Settings::max_fps`].
    pub fn frame_gap(&self) -> f64 {
        let cap = 1.0 / f64::from(self.settings.max_fps.max(1));
        let shown = |id: &str| self.layers.list().any(|e| e.0.id == id && e.2 > 0.0);
        let busy = self.t - self.input_at < 1.5
            || self.fly.is_some()
            || self.view.morphing()
            || self.cam != Cam::Map
            || self.tv.is_some()
            || self.t - self.panel_at.max(self.sel_at).max(self.overlay_at) < 0.6
            || self.watch.shown.is_some()
            || self.layers.list().any(|e| e.2 > 0.0 && e.2 < 1.0)
            || shown("wind_jet")
            || shown("wind_sfc");
        if busy {
            return cap;
        }
        // How fast the fastest thing on screen moves, pixels a second.
        let rate = match self.replay {
            Some(r) if r.playing => r.rate.max(1.0),
            Some(_) => 0.0,
            None => 1.0,
        };
        let px = f64::from(self.scene[0].max(1)) / f64::from(self.res_scale().max(0.1));
        let m_per_px = (self.reach_km() * 1000.0 / (px * 0.5)).max(1e-3);
        let mut fastest: f64 = 0.0;
        if shown("aircraft") {
            fastest = fastest.max(300.0 * rate / m_per_px);
        }
        // The selected route's dashes flow at 4 km/s.
        if self.sel.is_some() && self.replay.is_none() {
            fastest = fastest.max(4000.0 / m_per_px);
        }
        // The selected or picked thing's ring breathes 3 px (at 1080 rows)
        // at 4 radians a second.
        if self.sel.is_some() || self.picked.is_some() {
            let ui = f64::from(self.layout_unit());
            fastest = fastest.max(3.0 * 0.5 * 4.0 * ui);
        }
        // Pulses grow to their radius in their period, where they show.
        let quakes = self.quake_pulses.last().filter(|_| shown("quakes"));
        let alerts = shown("alerts").then_some(&self.pulses);
        for p in quakes.into_iter().chain(alerts).flat_map(|v| v.iter()) {
            let [lat, lon, _, period] = p.a;
            if self
                .view
                .screen(self.scene, f64::from(lat), f64::from(lon), 0.0)
                .is_some()
            {
                let r = (f64::from(p.b[0]) * 1000.0 / m_per_px).max(2.0);
                fastest = fastest.max(r / f64::from(period).max(0.1));
            }
        }
        pace(fastest, cap)
    }

    /// The scene's share of the window, from the quality.
    pub fn res_scale(&self) -> f32 {
        self.quality.res_scale()
    }

    pub fn quality_name(&self) -> &'static str {
        match self.quality.level {
            Level::Low => "low",
            Level::Medium => "medium",
            Level::High => "high",
        }
    }
}

/// The quality the settings hold, or automatic.
pub fn quality_of(s: &Settings) -> Quality {
    s.picture.map_or_else(Quality::default, Quality::fixed)
}

/// A search result.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Plane(u32),
    Airport(String),
    /// Found by the world-wide search, not tracked here yet: where it is.
    Far(Box<skyfeeds::aircraft::Aircraft>),
}

/// Which part of the airport board a row is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardKind {
    Arriving,
    Departed,
    OnGround,
}

/// Whether a plane at `p` can be flying `r`: its detour through `p` is at
/// most a third longer than the direct way (and 150 km), or it is near
/// either end.
pub fn route_fits(r: &skyfeeds::lookup::Route, p: LatLon) -> bool {
    let (a, b) = (r.origin.pos, r.destination.pos);
    let direct = geo::distance(a, b);
    let via = geo::distance(a, p) + geo::distance(p, b);
    via - direct < (direct / 3.0).max(150_000.0)
        || geo::distance(a, p) < 50_000.0
        || geo::distance(b, p) < 50_000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use skyfeeds::lookup::{Place, Route};

    /// An app with no feeds running, its cache in a directory of its own.
    fn quiet_app(tag: &str) -> App {
        let dir = std::env::temp_dir().join(format!("skywatch-{tag}-{}", std::process::id()));
        let feeds = Feeds::start(skyfeeds::Config {
            cache: skyfeeds::net::Cache { dir },
            sources: Vec::new(),
            ..skyfeeds::Config::default()
        });
        let mut app = App::new(feeds, Settings::default());
        app.overlay = Overlay::None;
        app
    }

    fn middle(r: [f32; 4]) -> [f32; 2] {
        [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5]
    }

    /// A click on a row acts on the row paint drew there: each layer row
    /// drawn, clicked, turns that very layer on or off and puts the cursor
    /// on it.
    #[test]
    fn a_click_acts_on_the_row_drawn_under_it() {
        let mut app = quiet_app("rows");
        app.act(Act::Toggle(Panel::Layers));
        let mut p = crate::ui::Paint::default();
        crate::paint::paint(&mut app, &mut p, [1280, 800]);
        let rows: Vec<([f32; 4], usize)> = app
            .painted
            .hits
            .iter()
            .filter_map(|(r, h)| match h {
                Hit::Row(i, _) => Some((*r, *i)),
                _ => None,
            })
            .collect();
        let defs = layers::in_group(app.group());
        assert_eq!(rows.len(), defs.len(), "every row of the group is drawn");
        for (r, i) in rows {
            let id = defs.get(i).map(|d| d.id).unwrap_or_default();
            let was = app.layers.is_on(id);
            app.act(Act::Click(middle(r)));
            assert_eq!(app.list_at, i);
            assert_ne!(app.layers.is_on(id), was, "{id} toggled");
        }
    }

    /// The last thing drawn is met first; a click on a panel's box that is
    /// not a row does nothing to the map behind it; a click on a key chip
    /// does what its key does.
    #[test]
    fn clicks_meet_the_top_thing_and_stop_at_panels() {
        let mut app = quiet_app("hits");
        app.panel = Panel::Settings;
        app.painted = Painted {
            hits: vec![
                ([0.0, 0.0, 100.0, 40.0], Hit::Row(5, None)),
                ([0.0, 0.0, 100.0, 20.0], Hit::Row(3, None)),
                ([500.0, 700.0, 60.0, 30.0], Hit::Key(Act::Back)),
            ],
            boxes: vec![[0.0, 0.0, 400.0, 400.0]],
            list: Some([0.0, 0.0, 400.0, 400.0]),
        };
        let alt = app.settings.units.alt;
        app.act(Act::Click([10.0, 10.0]));
        assert_eq!(app.list_at, 3, "the row drawn last, on top");
        assert_eq!(crate::setup::ROWS.get(3), Some(&crate::setup::Row::Alt));
        assert_ne!(app.settings.units.alt, alt, "its value stepped on");
        app.act(Act::Click([300.0, 300.0]));
        assert!(app.sel.is_none() && app.picked.is_none() && app.panel == Panel::Settings);
        assert!(app.over_list([300.0, 300.0]) && !app.over_list([600.0, 600.0]));
        app.act(Act::Click([520.0, 710.0]));
        assert_eq!(app.panel, Panel::None, "the Esc chip closed the panel");
    }

    /// Two-finger scrolling over a list moves its cursor a row a notch,
    /// fractions kept until whole, never past either end.
    #[test]
    fn scrolling_moves_the_list() {
        let mut app = quiet_app("scroll");
        app.act(Act::Toggle(Panel::Settings));
        app.act(Act::Scroll(-2.0));
        assert_eq!(app.list_at, 2);
        app.act(Act::Scroll(0.6));
        assert_eq!(app.list_at, 2);
        app.act(Act::Scroll(0.6));
        assert_eq!(app.list_at, 1);
        app.act(Act::Scroll(-100.0));
        assert_eq!(app.list_at, crate::setup::ROWS.len() - 1);
        app.act(Act::Scroll(100.0));
        assert_eq!(app.list_at, 0);
    }

    fn place(icao: &str, lat: f64, lon: f64) -> Place {
        Place {
            icao: icao.into(),
            iata: None,
            name: icao.into(),
            city: None,
            country: None,
            pos: LatLon::new(lat, lon),
        }
    }

    /// Frames come as often as the fastest thing on screen needs to move
    /// half a pixel, five a second at least, never more than the cap.
    #[test]
    fn pacing_follows_what_moves_on_screen() {
        let cap = 1.0 / 60.0;
        assert_eq!(pace(0.0, cap), IDLE_GAP, "nothing moves: 5 a second");
        assert_eq!(pace(1.0, cap), IDLE_GAP, "a pixel a second: 5 a second");
        assert!(
            (pace(6.0, cap) - 0.5 / 6.0).abs() < 1e-9,
            "half a pixel a frame"
        );
        assert_eq!(pace(500.0, cap), cap, "fast: every frame the cap allows");
        assert_eq!(pace(0.0, 1.0), 1.0, "a cap below 5 a second holds");
    }

    /// A Chicago to Nashville route is not shown for a plane climbing out
    /// of San Diego; San Diego to Seattle is.
    #[test]
    fn a_route_far_from_the_plane_is_not_its_own() {
        let ord_bna = Route {
            callsign: "SKW3292".into(),
            flight: None,
            airline: None,
            origin: place("KORD", 41.98, -87.9),
            destination: place("KBNA", 36.12, -86.68),
        };
        let san_sea = Route {
            origin: place("KSAN", 32.73, -117.19),
            destination: place("KSEA", 47.45, -122.31),
            ..ord_bna.clone()
        };
        let near_san = LatLon::new(32.8, -117.3);
        assert!(!route_fits(&ord_bna, near_san));
        assert!(route_fits(&san_sea, near_san));
        assert!(route_fits(&san_sea, LatLon::new(40.0, -120.5)));
    }

    /// Returning to the map via Home, losing a chased plane out of ADS-B
    /// range, or having no live fix clears `LocalCam` instead of trapping the
    /// camera in the old chase/cockpit view.
    #[test]
    fn returning_to_map_or_losing_plane_clears_local_cam() {
        let local = LocalCam::chase(32.7, -117.2, 3000.0, 90.0, 80.0, 20.0);

        // 1. Pressing Home while in Chase clears LocalCam immediately.
        let mut app = quiet_app("cam-home");
        app.sel = Some(0xabc123);
        app.cam = Cam::Chase;
        app.view.set_local(Some(local));
        app.view.local_mix = 1.0;
        app.act(Act::Home);
        assert_eq!(app.cam, Cam::Map);
        assert!(!app.view.local_on, "Home must release LocalCam");
        app.view.step(5.0);
        assert_eq!(app.view.local_mix, 0.0);

        // 2. Losing a chased plane out of ADS-B range clears LocalCam.
        let mut app = quiet_app("cam-lost");
        app.sel = Some(0xabc123);
        app.cam = Cam::Cockpit;
        app.view.set_local(Some(local));
        app.view.local_mix = 1.0;
        app.step(1_700_000_000.0, 0.5, None);
        assert!(app.sel.is_none());
        assert_eq!(app.cam, Cam::Map);
        assert!(!app.view.local_on, "lost plane must release LocalCam");
        assert!(app.view.local_mix < 1.0, "LocalCam must blend back out");

        // 3. Even if cam was stuck without a selection, step clears LocalCam.
        let mut app = quiet_app("cam-no-fix");
        app.cam = Cam::Chase;
        app.view.set_local(Some(local));
        app.view.local_mix = 1.0;
        app.step(1_700_000_000.0, 0.5, None);
        assert_eq!(app.cam, Cam::Map);
        assert!(!app.view.local_on);
    }
}
