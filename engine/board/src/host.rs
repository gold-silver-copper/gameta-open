//! The window a [`Board`] is played in: the renderer and its layers, the
//! camera, the mouse on the map, fixed ticks, and scripted tours that save
//! pictures.

use crate::base::{Base, Shore, Style};
use crate::earth;
use crate::fields::{Borders, Field, FieldLook, RegionMap, Regions};
use crate::text::Printer;
use crate::ui::{Did, Theme, Ui};
use engine::geo::{
    Feed, GeoFrame, GeoGpu, GeoLayer, GeoScene, Layers, Meta, ProjView, Projection, Quality, Side,
    lines::{Line, Polylines},
    points::{Points, Pulses},
    proj::geo_dir,
    quality::Level,
    shapes::Areas,
};
use engine::gfx::{self, Gpu, Look, PostU, Stage, View, Views};
use glam::DVec3;
use std::sync::Arc;
use window::winit::window::Fullscreen;
use window::{Button, Clock, Config, Ctx, Input, KeyCode, Launch, Mods, MouseButton, Pixels};

/// How a game's window, map and camera begin.
#[derive(Clone, Debug)]
pub struct Setup {
    /// The program's name, and its window's title.
    pub name: &'static str,
    pub title: &'static str,
    /// Where the camera begins.
    pub view: Side,
    /// How far it may go out and in (powers of two; 0 is the whole world).
    pub zoom: [f64; 2],
    /// Where the middle of the window may be: north, south, west, east.
    pub bounds: Option<[f64; 4]>,
    /// The part of the world whose coast is drawn as finely as it is known.
    pub close: Option<[f64; 4]>,
    /// Fixed ticks a second.
    pub ticks: u32,
    pub style: Style,
    pub theme: Theme,
    /// What `--shots` plays: a line of `engine/window`'s script each, where
    /// `cursor` also takes `@LAT,LON` (a place on the map) or `#LABEL` (a
    /// button, `_` for a space), and `shot NAME` saves NAME.png.
    pub tour: &'static str,
}

impl Setup {
    /// The whole world on a globe, in the night style, 20 ticks a second.
    pub fn new(name: &'static str, title: &'static str) -> Setup {
        Setup {
            name,
            title,
            view: Side::new(Projection::Globe, 30.0, 15.0),
            zoom: [-0.3, 5.0],
            bounds: None,
            close: None,
            ticks: 20,
            style: Style::NIGHT,
            theme: Theme::NIGHT,
            tour: "frames 3\nshot start\n",
        }
    }
}

/// What the left button does on the map when it is dragged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hand {
    #[default]
    Pan,
    /// It draws: the game gets [`Event::Stroke`]. The right and the middle
    /// button still pan.
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Drawing,
    /// The button came up: the stroke is whole.
    Done,
    /// Given up (Escape or the other button).
    Dropped,
}

/// What the player did. Places are (lat, lon) degrees.
#[derive(Clone, Debug, PartialEq)]
pub enum Event<A> {
    /// A button, or a thing on the map ([`Ui::spot`]).
    Press(A),
    /// A slider, now at 0..1.
    Slide(A, f32),
    /// A click on the map, not a drag, on a place that is there.
    Click {
        at: (f64, f64),
        button: MouseButton,
        mods: Mods,
    },
    /// The path drawn so far.
    Stroke {
        path: Vec<(f64, f64)>,
        phase: Phase,
        mods: Mods,
    },
    /// A key went down.
    Key(KeyCode, Mods),
}

/// A game on the kit. Each frame: the events, [`Board::frame`], the ticks
/// that are due, [`Board::draw`].
pub trait Board {
    /// What its buttons mean.
    type Act: Clone;
    /// Adds its layers over the ground, once, when there is a GPU.
    fn layers(&mut self, _map: &mut Map<'_>) -> Result<(), String> {
        Ok(())
    }
    fn event(&mut self, event: Event<Self::Act>, cx: &mut Cx<'_>);
    /// One fixed tick.
    fn tick(&mut self, _cx: &mut Cx<'_>) {}
    /// Once a frame: what moves on real time, and what the layers show.
    fn frame(&mut self, _cx: &mut Cx<'_>, _dt: f32) {}
    /// Draws the screen over the map: names on the map first, then panels.
    fn draw(&mut self, ui: &mut Ui<Self::Act>, now: &Now);
    /// One line on its state, for scripts and tests.
    fn status(&self) -> String {
        String::new()
    }
}

/// What a game may add layers with. Layers draw in the order of their
/// numbers; the ground is 0.
pub struct Map<'a> {
    pub gpu: &'a Gpu,
    pub shore: &'a Arc<Shore>,
    scene: &'a mut GeoScene,
    layers: &'a mut Layers,
}

impl Map<'_> {
    /// The projection's GPU side, for a layer of the game's own.
    pub fn geo(&self) -> &GeoGpu {
        &self.scene.geo
    }

    pub fn add(&mut self, id: &'static str, order: i32, layer: Box<dyn GeoLayer>) {
        let meta = self.scene.add(Meta::new(id, id, order), layer);
        self.layers.add(meta, true);
    }

    /// Lines, fed with [`Feed::Lines`].
    pub fn lines(&mut self, id: &'static str, order: i32) {
        let layer = Polylines::new(self.gpu, self.geo(), &[]);
        self.add(id, order, Box::new(layer));
    }

    /// Filled shapes, fed with [`Feed::Areas`]: tens of them, not a
    /// political map (that is [`Map::regions`]).
    pub fn areas(&mut self, id: &'static str, order: i32) {
        let layer = Areas::new(self.gpu, self.geo());
        self.add(id, order, Box::new(layer));
    }

    /// Marks that move by themselves, fed with [`Feed::Points`].
    pub fn points(&mut self, id: &'static str, order: i32) {
        let layer = Points::new(self.gpu, self.geo());
        self.add(id, order, Box::new(layer));
    }

    /// Rings that spread, fed with [`Feed::Pulses`].
    pub fn pulses(&mut self, id: &'static str, order: i32) {
        let layer = Pulses::new(self.gpu, self.geo());
        self.add(id, order, Box::new(layer));
    }

    /// The Earth's rivers down to `rank` (0 the greatest, 6 nearly all) as
    /// layer `"rivers"`, `width` pixels at 1080 rows for the greatest.
    pub fn rivers(&mut self, order: i32, rank: u32, colour: [f32; 4], width: f32) {
        let lines: Vec<Line> = earth::earth()
            .rivers
            .iter()
            .filter(|r| r.rank <= rank)
            .map(|r| {
                let points = r.path.points();
                let points = points.map(|(lat, lon)| [lat as f32, lon as f32, 0.0]);
                let width = width * (1.0 - 0.09 * r.rank.min(8) as f32);
                Line::new(points.collect(), colour, width)
            })
            .collect();
        let mut layer = Polylines::new(self.gpu, self.geo(), &lines);
        // Under what a game draws.
        layer.lift = 3e-5;
        self.add("rivers", order, Box::new(layer));
    }

    pub fn regions(&mut self, id: &'static str, order: i32, map: &RegionMap, borders: Borders) {
        let layer = Regions::new(self.gpu, self.geo(), self.shore.clone(), map, borders);
        self.add(id, order, Box::new(layer));
    }

    /// A [`Field`] of `size` cells over `bounds` (north, south, west, east).
    pub fn field(
        &mut self,
        id: &'static str,
        order: i32,
        size: [u32; 2],
        bounds: [f64; 4],
        look: FieldLook,
    ) {
        let shore = self.shore.clone();
        let layer = Field::new(self.gpu, self.geo(), shore, size, bounds, look);
        self.add(id, order, Box::new(layer));
    }
}

/// What a game can see and do between frames.
pub struct Cx<'a> {
    /// The camera: read it, or set it at once ([`Cx::fly`] glides).
    pub view: &'a mut ProjView,
    pub hand: &'a mut Hand,
    /// Where the Sun is over ([`Style::night`]).
    pub sun: &'a mut DVec3,
    /// Keys held, text typed, the wheel over the map.
    pub input: &'a mut Input,
    /// The place under the mouse, if it is on the map.
    pub hover: Option<(f64, f64)>,
    /// Seconds since the program began (what layers' times are on).
    pub time: f64,
    /// The window, pixels.
    pub size: [u32; 2],
    layers: &'a mut Layers,
    feeds: &'a mut Vec<(&'static str, Feed)>,
    scene: Option<&'a mut GeoScene>,
    fly: &'a mut Option<Fly>,
    zoom: [f64; 2],
    quit: &'a mut bool,
}

impl Cx<'_> {
    /// Gives layer `id` what it shows from now on. A layer sends it to the
    /// GPU when the `Arc` is another one: make a new one when it changed,
    /// not every frame.
    pub fn feed(&mut self, id: &'static str, feed: Feed) {
        self.feeds.retain(|f| f.0 != id);
        self.feeds.push((id, feed));
    }

    /// Fades layer `id` in or out.
    pub fn show(&mut self, id: &str, on: bool) {
        self.layers.set(id, on);
    }

    /// Layer `id` itself (a [`Regions`], a [`Field`], `"base"`'s [`Base`]);
    /// `None` without a GPU.
    pub fn layer<T: 'static>(&mut self, id: &str) -> Option<&mut T> {
        self.scene.as_mut()?.get_mut(id)
    }

    /// Glides the camera to (lat, lon) at `zoom`.
    pub fn fly(&mut self, lat: f64, lon: f64, zoom: f64) {
        let from = centre(self.view, self.size);
        *self.fly = Some(Fly {
            from,
            to: (lat, lon),
            zoom: [
                self.view.target().zoom,
                zoom.clamp(self.zoom[0], self.zoom[1]),
            ],
            along: 0.0,
        });
    }

    /// Morphs to another projection about the middle of the window.
    pub fn project(&mut self, to: Projection) {
        *self.fly = None;
        if self.view.target().proj != to {
            self.view.set_projection(to, self.size, None);
        }
    }

    pub fn quit(&mut self) {
        *self.quit = true;
    }
}

/// What a frame is drawn for.
pub struct Now {
    pub view: ProjView,
    pub hover: Option<(f64, f64)>,
    pub time: f64,
    /// How far (0..1) from the last tick to the next.
    pub blend: f32,
    pub hand: Hand,
}

struct Fly {
    from: (f64, f64),
    to: (f64, f64),
    zoom: [f64; 2],
    along: f64,
}

/// A mouse button that went down on the map.
struct Drag {
    button: MouseButton,
    at: [f32; 2],
    /// It moved far enough to be no click.
    moved: bool,
    /// On a [`Ui::spot`], whose click is the button's.
    spot: bool,
    stroke: Option<Vec<(f64, f64)>>,
    last: [f32; 2],
}

struct Gfx {
    raw: gpu::Gpu,
    surface: gpu::Surface,
    renderer: gfx::Renderer,
    scene: Scene,
    printer: Printer,
}

/// A [`Board`] in its window: what `engine/window` runs.
pub struct Host<B: Board> {
    game: B,
    setup: Setup,
    view: ProjView,
    hand: Hand,
    sun: DVec3,
    hover: Option<(f64, f64)>,
    /// What [`Host::hover`] was found for.
    hovered: Option<([f32; 2], ProjView)>,
    time: f64,
    size: [u32; 2],
    layers: Layers,
    feeds: Vec<(&'static str, Feed)>,
    fly: Option<Fly>,
    quit: bool,
    ui: Ui<B::Act>,
    drag: Option<Drag>,
    /// Wheel notches not yet given to the camera, and where.
    wheel: (f64, [f32; 2]),
    gfx: Option<Gfx>,
}

macro_rules! cx {
    ($h:expr, $input:expr) => {
        Cx {
            view: &mut $h.view,
            hand: &mut $h.hand,
            sun: &mut $h.sun,
            input: $input,
            hover: $h.hover,
            time: $h.time,
            size: $h.size,
            layers: &mut $h.layers,
            feeds: &mut $h.feeds,
            scene: $h.gfx.as_mut().map(|g| &mut g.scene.geo),
            fly: &mut $h.fly,
            zoom: $h.setup.zoom,
            quit: &mut $h.quit,
        }
    };
}

/// The place in the middle of a window of `size` pixels.
fn centre(view: &ProjView, size: [u32; 2]) -> (f64, f64) {
    let side = view.target();
    if side.proj == Projection::Globe {
        return (side.lat, side.lon);
    }
    let mid = size.map(|v| v as f32 * 0.5);
    view.pick(size, mid).unwrap_or((side.lat, side.lon))
}

/// Pixels a press may wander and still be a click.
const CLICK: f32 = 6.0;

impl<B: Board> Host<B> {
    pub fn new(setup: Setup, game: B) -> Host<B> {
        Host {
            game,
            view: ProjView::new(setup.view),
            hand: Hand::Pan,
            sun: DVec3::from_array(geo_dir(15.0, -40.0)),
            hover: None,
            hovered: None,
            time: 0.0,
            size: [1, 1],
            layers: Layers::new(),
            feeds: Vec::new(),
            fly: None,
            quit: false,
            ui: Ui::new(setup.theme),
            drag: None,
            wheel: (0.0, [0.0; 2]),
            gfx: None,
            setup,
        }
    }

    pub fn game(&self) -> &B {
        &self.game
    }

    /// Pixels of a place on the map or of a button, for a script.
    fn find(&self, what: &str) -> Option<[f32; 2]> {
        if let Some(place) = what.strip_prefix('@') {
            let (lat, lon) = place.split_once(',')?;
            return self
                .view
                .screen(self.size, lat.parse().ok()?, lon.parse().ok()?, 0.0);
        }
        self.ui
            .button_at(&what.strip_prefix('#')?.replace('_', " "))
    }

    /// Changes the camera by `f` as far as its bounds allow.
    fn steer(&mut self, f: impl FnOnce(&mut ProjView)) {
        let mut next = self.view;
        f(&mut next);
        let Some([n, s, w, e]) = self.setup.bounds else {
            self.view = next;
            return;
        };
        let (lat, lon) = centre(&next, self.size);
        let round = |v: f64| (v + 540.0).rem_euclid(360.0) - 180.0;
        let half = (e - w) * 0.5;
        let off = round(lon - (w + half));
        let to = (lat.clamp(s, n), w + half + off.clamp(-half, half));
        if (to.0 - lat).abs() + (off - off.clamp(-half, half)).abs() > 1e-6 && !next.morphing() {
            next.a.centre_on(to.0, to.1);
            next.b = next.a;
        }
        self.view = next;
    }

    fn pick(&self, at: [f32; 2]) -> Option<(f64, f64)> {
        self.hover
            .and_then(|h| self.view.refine(self.size, at, h))
            .or_else(|| self.view.pick(self.size, at))
    }

    fn move_camera(&mut self, input: &Input, dt: f64) {
        let h = f64::from(self.size[1]);
        // (Letters pan too, unless something is typed with Ctrl or Alt.)
        let plain = !(input.mods.ctrl || input.mods.alt);
        let axis = |plus: [KeyCode; 2], minus: [KeyCode; 2]| {
            let on = |[arrow, letter]: [KeyCode; 2]| {
                f64::from(u8::from(input.key(arrow) || plain && input.key(letter)))
            };
            on(plus) - on(minus)
        };
        let along = [
            axis(
                [KeyCode::ArrowLeft, KeyCode::KeyA],
                [KeyCode::ArrowRight, KeyCode::KeyD],
            ),
            axis(
                [KeyCode::ArrowUp, KeyCode::KeyW],
                [KeyCode::ArrowDown, KeyCode::KeyS],
            ),
        ];
        if along != [0.0; 2] {
            self.fly = None;
            let [x, y] = along.map(|v| v * h * 0.8 * dt);
            self.steer(|v| v.drag(x, y, h));
        }
        if let Some(at) = input.cursor
            && input.wheel[1] != 0.0
        {
            self.fly = None;
            self.wheel = (
                (self.wheel.0 + f64::from(input.wheel[1])).clamp(-12.0, 12.0),
                at,
            );
        }
        let (left, at) = self.wheel;
        if left != 0.0 {
            let part = if left.abs() < 0.02 {
                left
            } else {
                left * (1.0 - (-dt * 14.0).exp())
            };
            self.wheel.0 = left - part;
            let [lo, hi] = self.setup.zoom;
            let now = self.view.target().zoom;
            let to = (now + part * 0.25).clamp(lo.min(now), hi.max(now));
            let size = self.size;
            self.steer(|v| v.zoom_at((to - now) * 4.0, size, at));
        }
        if !self.view.morphing()
            && let Some(f) = &mut self.fly
        {
            f.along = (f.along + dt / 1.1).min(1.0);
            let k = f.along * f.along * (3.0 - 2.0 * f.along);
            let km = earth::distance_km(f.from, f.to);
            let (lat, lon) = earth::travel(f.from, earth::bearing(f.from, f.to), km * k);
            // A long way is flown higher.
            let up = (km / 5000.0).min(1.2) * (std::f64::consts::PI * k).sin();
            let zoom = f.zoom[0] + (f.zoom[1] - f.zoom[0]) * k - up;
            if f.along >= 1.0 {
                self.fly = None;
            }
            let lo = self.setup.zoom[0];
            self.steer(|v| {
                v.a.zoom = zoom.max(lo);
                v.a.centre_on(lat, lon);
                v.b = v.a;
            });
        }
        self.view.step(dt);
    }

    /// Reads the mouse on the map into `events`.
    fn mouse(&mut self, input: &Input, events: &mut Vec<Event<B::Act>>) {
        let mods = input.mods;
        for c in &input.clicks {
            let Some(at) = c.at else { continue };
            if c.down {
                if let Some(d) = &mut self.drag {
                    // Another button gives a stroke up.
                    if let Some(path) = d.stroke.take() {
                        d.moved = true;
                        let phase = Phase::Dropped;
                        events.push(Event::Stroke { path, phase, mods });
                    }
                    continue;
                }
                let Some(spot) = self.ui.map_at(at) else {
                    continue;
                };
                self.fly = None;
                let draws = c.button == MouseButton::Left && self.hand == Hand::Draw;
                self.drag = Some(Drag {
                    button: c.button,
                    at,
                    moved: false,
                    spot: spot && c.button == MouseButton::Left,
                    stroke: draws.then(|| self.pick(at).into_iter().collect()),
                    last: at,
                });
            } else if self.drag.as_ref().is_some_and(|d| d.button == c.button)
                && let Some(d) = self.drag.take()
            {
                if !d.moved {
                    if !d.spot
                        && let Some(at) = self.pick(at)
                    {
                        let button = c.button;
                        events.push(Event::Click { at, button, mods });
                    }
                } else if let Some(mut path) = d.stroke {
                    path.extend(self.pick(at).filter(|_| at != d.last));
                    let phase = Phase::Done;
                    events.push(Event::Stroke { path, phase, mods });
                }
            }
        }
        let (Some(at), Some(mut d)) = (input.cursor, self.drag.take()) else {
            return;
        };
        if !input.held(Button::Mouse(d.button)) {
            // (Focus went with the button down.)
            if let Some(path) = d.stroke {
                let phase = Phase::Dropped;
                events.push(Event::Stroke { path, phase, mods });
            }
            return;
        }
        let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        if !d.moved && far(at, d.at) >= CLICK {
            d.moved = true;
            self.ui.let_go();
        }
        if d.moved && far(at, d.last) > 0.0 {
            let place = self.pick(at);
            match &mut d.stroke {
                Some(path) => {
                    if far(at, d.last) >= 4.0 {
                        path.extend(place);
                        d.last = at;
                        let (path, phase) = (path.clone(), Phase::Drawing);
                        events.push(Event::Stroke { path, phase, mods });
                    }
                }
                None if d.button == MouseButton::Left && self.hand == Hand::Draw => {}
                None => {
                    let [dx, dy] = [at[0] - d.last[0], at[1] - d.last[1]].map(f64::from);
                    let h = f64::from(self.size[1]);
                    self.steer(|v| v.drag(dx, dy, h));
                    d.last = at;
                }
            }
        }
        self.drag = Some(d);
    }

    fn draw_screen(&mut self, blend: f32) {
        self.ui.begin(self.size, self.view);
        let now = Now {
            view: self.view,
            hover: self.hover,
            time: self.time,
            blend,
            hand: self.hand,
        };
        self.game.draw(&mut self.ui, &now);
        self.ui.end();
    }
}

impl<B: Board> window::Game for Host<B> {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        self.size = ctx.size();
        // With no window and no pictures asked for, the game runs undrawn.
        if ctx.window().is_none() && ctx.offscreen().is_none() {
            return Ok(());
        }
        let (raw, surface) = gpu::Surface::open(ctx, &options(self.setup.name))?;
        let gpu = Gpu::from_gpu(&raw);
        let style = self.setup.style;
        let look = Look {
            vignette: style.vignette,
            ..Look::default()
        };
        let mut renderer = gfx::Renderer::new(&gpu, surface.format(), look);
        renderer.keep_last = false;
        renderer.bloom = style.bloom > 0.0;
        let shore = Arc::new(Shore::new(&gpu, self.setup.close));
        let mut geo = GeoScene::new(&gpu);
        let mut map = Map {
            gpu: &gpu,
            shore: &shore,
            scene: &mut geo,
            layers: &mut self.layers,
        };
        let base = Base::new(&gpu, map.geo(), shore.clone(), style);
        map.add("base", 0, Box::new(base));
        self.game.layers(&mut map)?;
        raw.check()?;
        self.gfx = Some(Gfx {
            printer: Printer::new(&gpu, surface.format()),
            scene: Scene { geo, dt: 0.0 },
            raw,
            surface,
            renderer,
        });
        Ok(())
    }

    fn resized(&mut self, _: &mut Ctx, size: [u32; 2]) {
        self.size = size;
        if let Some(g) = &mut self.gfx
            && let Err(e) = g.surface.resize(&g.raw, size)
        {
            eprintln!("{}: {e}", self.setup.name);
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        self.size = ctx.size();
        self.time += f64::from(dt);
        input.size = self.size;
        let mut events: Vec<Event<B::Act>> = self
            .ui
            .input(input)
            .into_iter()
            .map(|d| match d {
                Did::Press(a) => Event::Press(a),
                Did::Slide(a, v) => Event::Slide(a, v),
            })
            .collect();
        self.mouse(input, &mut events);
        for b in input.pressed_all() {
            match b {
                Button::Key(KeyCode::F11) => {
                    if let Some(w) = ctx.window() {
                        let full = w.fullscreen().is_none();
                        w.set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
                    }
                }
                // Escape gives a stroke up, and does nothing else.
                Button::Key(KeyCode::Escape)
                    if self.drag.as_ref().is_some_and(|d| d.stroke.is_some()) =>
                {
                    if let Some(d) = &mut self.drag
                        && let Some(path) = d.stroke.take()
                    {
                        d.moved = true;
                        let (phase, mods) = (Phase::Dropped, input.mods);
                        events.push(Event::Stroke { path, phase, mods });
                    }
                }
                Button::Key(k) => events.push(Event::Key(*k, input.mods)),
                _ => {}
            }
        }
        self.move_camera(input, f64::from(dt));
        let over = input.cursor.filter(|_| !self.ui.covered());
        if self.hovered != over.map(|at| (at, self.view)) {
            self.hover = over.and_then(|at| self.pick(at));
            self.hovered = over.map(|at| (at, self.view));
        }
        for e in events {
            self.game.event(e, &mut cx!(self, input));
        }
        self.game.frame(&mut cx!(self, input), dt);
        self.layers.step(dt);
        if self.quit {
            ctx.exit();
        }
    }

    fn step(&mut self, ctx: &mut Ctx, input: &mut Input, _dt: f32) {
        self.game.tick(&mut cx!(self, input));
        if self.quit {
            ctx.exit();
        }
    }

    fn render(&mut self, ctx: &mut Ctx, blend: f32) -> Result<(), String> {
        self.draw_screen(blend);
        let Some(g) = &mut self.gfx else {
            return Ok(());
        };
        let [w, h] = g.surface.size();
        // The map at the window's own pixels, up to a 1440-row screen's.
        let k = (1440.0 / h.max(1) as f32).min(1.0);
        let size = [w, h].map(|v| ((v as f32 * k) as u32).max(1));
        let Some(out) = g.surface.frame(&g.raw)? else {
            ctx.retry_later();
            return Ok(());
        };
        let mut frame = Frame {
            geo: GeoFrame {
                view: self.view,
                time: self.time,
                sun: self.sun,
                size,
                quality: Quality::fixed(Level::Medium),
                fades: self.layers.fades(&self.view),
                feeds: self.feeds.clone(),
            },
            stage: Stage {
                clock: engine::clock::Clock {
                    t: self.time,
                    ..Default::default()
                },
                sun: (self.sun, 1.0),
                views: vec![View::full(self.view.camera())],
            },
            post: PostU {
                a: [1.0, 0.0, 0.0, 0.0],
                b: [0.0, 0.0, self.setup.style.bloom, 0.0],
                c: [1.0 / size[0] as f32, 1.0 / size[1] as f32, 0.0, 0.0],
                d: [0.0; 4],
            },
        };
        g.renderer.render(&mut g.scene, &mut frame, size, &out.view);
        g.printer.draw(&mut self.ui.paint, &out.view, [w, h]);
        out.present(&g.raw);
        Ok(())
    }

    fn status(&self) -> String {
        self.game.status()
    }
}

struct Frame {
    geo: GeoFrame,
    stage: Stage,
    post: PostU,
}

impl gfx::Frame for Frame {
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[gfx::Glyph] {
        &[]
    }
    fn stage(&self) -> &Stage {
        &self.stage
    }
}

struct Scene {
    geo: GeoScene,
    dt: f32,
}

impl gfx::Scene for Scene {
    type Frame = Frame;
    fn advance(&mut self, _: &Gpu, _: &mut wgpu::CommandEncoder, _: &Views, _: &Frame, dt: f32) {
        self.dt = dt;
    }
    fn prepare(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        views: &Views,
        frame: &Frame,
        _: [u32; 2],
    ) {
        let dt = std::mem::take(&mut self.dt);
        self.geo.prepare(gpu, enc, views, &frame.geo, dt);
    }
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, _: &Frame, _: [u32; 2]) {
        self.geo.draw(pass, views, 0);
    }
}

fn options(label: &'static str) -> gpu::Options {
    gpu::Options {
        label,
        limits: gpu::Limits::Adapter,
        ..Default::default()
    }
}

fn config(setup: &Setup) -> Config {
    Config {
        title: setup.title.into(),
        fixed: Some(Clock::new(setup.ticks, 6)),
        min_size: Some([960.0, 600.0]),
        ..Config::new(setup.name)
    }
}

/// A game played by commands, for tests and tours.
pub struct Play<B: Board> {
    script: window::Script<Host<B>>,
    /// Where a tour's pictures go.
    dir: String,
}

impl<B: Board> Play<B> {
    /// The game `make` makes on `pixels`. Without `pictures` it needs no
    /// GPU: everything but the drawing happens.
    pub fn new(
        setup: Setup,
        make: impl FnOnce() -> Result<B, String>,
        pixels: Pixels,
        pictures: bool,
    ) -> Result<Play<B>, String> {
        let config = config(&setup);
        let make = || Ok(Host::new(setup, make()?));
        Ok(Play {
            script: window::Script::new(&config, make, pixels, pictures)?,
            dir: ".".into(),
        })
    }

    pub fn game(&self) -> &B {
        self.script.game().game()
    }

    /// Saves the pictures of `shot NAME` in `dir`, made if missing.
    pub fn pictures_in(&mut self, dir: &str) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
        dir.clone_into(&mut self.dir);
        Ok(())
    }

    /// Runs a line of a tour ([`Setup::tour`]): its answer, `None` for a
    /// comment. An answer of `err` is an error here.
    pub fn say(&mut self, line: &str) -> Result<Option<String>, String> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let line = match words.as_slice() {
            ["cursor", what] => {
                let at = self.script.game().find(what);
                let [x, y] = at.ok_or_else(|| format!("{line}: nothing there"))?;
                format!("cursor {x} {y}")
            }
            ["shot", name] => format!("shot {}/{name}.png", self.dir),
            _ => line.to_owned(),
        };
        match self.script.command(&line, &|| false)? {
            Some(a) if a.starts_with("err") => Err(format!("{line}: {a}")),
            answer => Ok(answer),
        }
    }
}

/// Runs a game: in a window; from commands with `--script WxH`; or playing
/// its own tour with `--shots DIR [--size WxH]`, which saves pictures, or
/// `--bench [--size WxH]`, which times 120 frames wherever the tour takes
/// one. A tour needs neither a display nor, but for its pictures, a GPU.
/// Any other argument is an error: a game takes its own out first.
pub fn run<B: Board>(
    setup: Setup,
    launch: &Launch,
    make: impl FnOnce() -> Result<B, String>,
) -> Result<(), String> {
    let (mut dir, mut size, mut bench) = (None, "1920x1200", false);
    let mut args = launch.args.iter().map(String::as_str);
    while let Some(a) = args.next() {
        match a {
            "--shots" => dir = Some(args.next().ok_or("--shots needs a folder")?),
            "--size" => size = args.next().ok_or("--size needs WxH")?,
            "--bench" => bench = true,
            _ => return Err(format!("unknown argument {a:?}")),
        }
    }
    if dir.is_none() && !bench {
        let config = config(&setup);
        return window::launch(config, launch, || Ok(Host::new(setup, make()?)));
    }
    let pictures = match gpu::Gpu::headless(&options(setup.name)) {
        Ok(g) => {
            println!("drawn by {} ({:?})", g.adapter.name, g.adapter.backend);
            true
        }
        Err(e) => {
            println!("no GPU, so no pictures: {e}");
            false
        }
    };
    let tour = setup.tour;
    let begun = std::time::Instant::now();
    let mut play = Play::new(setup, make, size.parse()?, pictures)?;
    play.say("frames 1")?;
    println!("first frame after {} ms", begun.elapsed().as_millis());
    if let Some(d) = dir {
        play.pictures_in(d)?;
    }
    for line in tour.lines().map(str::trim) {
        let shot = line.strip_prefix("shot ");
        if shot.is_some() && !pictures {
            play.say("frames 1")?;
            continue;
        }
        if (shot.is_none() || dir.is_some())
            && let Some(a) = play.say(line)?
            && !line.starts_with("frames")
        {
            println!("{line} -> {a}");
        }
        if let (Some(name), true) = (shot, bench) {
            let times = play.say("frames 120")?.unwrap_or_default();
            println!("{name} at {size}: {times}");
        }
    }
    Ok(())
}
