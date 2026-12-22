//! The window game: the title over a view of the world, then the world in
//! first person with only the speed on screen. Esc opens the menu.
//! The body steps on the frame clock, including in scripted play.

use crate::bot::{Hands, Scene};
use crate::field::Spot;
use crate::game::Run;
use crate::render::{Renderer, View};
use crate::ui::{self, Action};
use gpu::{Paint, Painter, Rect, Surface};
use std::sync::Arc;
use std::time::Instant;
use window::winit::event::WindowEvent;
use window::{Button, Capture, Ctx, Game, Input, KeyCode, MouseButton};
use world_gen::content::BiomeKit;

struct Gfx {
    gpu: gpu::Gpu,
    surface: Surface,
    renderer: Renderer,
    painter: Painter,
}

/// `--bench`: the flat bot drives the window for a while; frame times are
/// printed at the end.
pub struct Bench {
    hands: Hands,
    until: f32,
    frames: Vec<f32>,
}

impl Bench {
    pub fn new(secs: f32) -> Bench {
        Bench {
            hands: Hands::new(Scene::Flat),
            until: secs,
            frames: Vec::new(),
        }
    }
}

pub struct App {
    run: Run,
    /// The first frame anchors the movement clock.
    first_frame: Option<Instant>,
    gfx: Option<Gfx>,
    menu: bool,
    pitch: f32,
    /// Mouse turn not yet stepped (rad): spread over the next frame's ticks.
    turn: f32,
    /// No picture at all (no GPU): the game plays, nothing is drawn.
    blind: bool,
    /// A window's game with nothing drawn and no preferences (tests).
    unseen: bool,
    /// Only missing or successfully read preferences may be replaced.
    prefs_path: Option<std::path::PathBuf>,
    /// The mouse's one look setting (`view::Look`: a share of the usual
    /// turn a pixel), the fly camera's too.
    look_set: view::Look,
    /// A throw or a let-go clicked since the last tick stepped.
    throw: bool,
    let_go: bool,
    /// The zoom, 0 to 1 (held Shift, eased over 0.2 s).
    zoom: f32,
    /// How far the aim's throw would bite (None: it falls short), and the
    /// frame it was last traced on.
    reach: (Option<f32>, u32),
    tether: crate::tether::Tether,
    frame: u32,
    spot: Spot,
    time: f32,
    pulse: f32,
    now_ns: u64,
    bench: Option<Bench>,
    /// The title, until the first PLAY.
    title: bool,
    /// The settings sheet is open over the title.
    sheet: bool,
    /// The region's look and name at the eye.
    look: crate::look::Look,
    place: String,
    arrived: f32,
    /// The world being visited, once PLAY has entered one (a window's
    /// play; the blind replays and the bench keep the old field).
    visit: Option<crate::place::Place>,
    deck: Option<crate::place::Start>,
    coast: world_cpu::Coast,
    /// The view of it the renderer draws from.
    seen: Option<std::sync::Arc<world_gen::explore::view::View>>,
    /// Its chunks round the player are still being built.
    loading: bool,
    /// The renderer's next view of the world, being made (`follow_view`).
    seen_next: Option<std::sync::mpsc::Receiver<Result<world_gen::explore::view::View, String>>>,
    /// Whether the renderer can take the world's chunks (a window's; with
    /// no window nothing waits on it).
    ready: bool,
    /// The menu's screen, or none in play (a window's play; the blind
    /// replays and the bench keep the old sheet).
    screen: Option<crate::menu::Screen>,
    /// Play has begun in this world (so the menu leads back to the pause).
    started: bool,
    /// Start was asked while the world was still being woven.
    eager: bool,
    /// The world's seed, and the view's width, degrees.
    seed: u64,
    /// The seed every world entered is made from (`--seed`); none: a new
    /// one from the clock each time.
    asked: Option<u64>,
    /// The free-fly camera (F10, as in every game); the run waits while
    /// it flies, over the level the body stands on.
    fly: view::Flyer,
    view: f32,
    volume: u8,
    muted: bool,
    occluded: bool,
    /// Where the pointer was last seen.
    cursor: Option<[f32; 2]>,
    /// What each key does, and the action waiting for its new key.
    binds: crate::binds::Binds,
    binding: Option<crate::binds::Action>,
}

impl App {
    /// The game with no picture (tests that replay scripts with no GPU).
    #[cfg(test)]
    pub fn blind(mut self) -> App {
        self.blind = true;
        self
    }

    /// A window's game, menus and worlds and all, with no picture, no
    /// preferences read or kept, and nothing in its worlds' chunks (tests
    /// of what the menus do).
    #[cfg(test)]
    pub fn unseen(mut self) -> App {
        self.unseen = true;
        self
    }

    pub fn new(bench: Option<Bench>) -> App {
        App {
            run: Run::new(),
            first_frame: None,
            gfx: None,
            blind: false,
            unseen: false,
            prefs_path: None,
            menu: bench.is_none(),
            pitch: 0.0,
            turn: 0.0,
            // 0.4 of the usual: 0.05 degrees a pixel, as surf players set it.
            look_set: view::Look {
                sensitivity: 0.4,
                invert: false,
            },
            throw: false,
            let_go: false,
            zoom: 0.0,
            reach: (None, 0),
            tether: Default::default(),
            frame: 0,
            spot: Spot::Start,
            time: 0.0,
            pulse: 0.0,
            now_ns: 0,
            title: bench.is_none(),
            sheet: false,
            bench,
            look: crate::look::at(Spot::Start.at().0).0,
            place: String::new(),
            arrived: 0.0,
            visit: None,
            deck: None,
            coast: world_cpu::Coast::Lagoon,
            seen: None,
            loading: false,
            seen_next: None,
            ready: true,
            screen: None,
            started: false,
            eager: false,
            seed: 0,
            asked: None,
            fly: view::Flyer::default(),
            view: 106.0,
            volume: 75,
            muted: false,
            occluded: false,
            cursor: None,
            binds: crate::binds::Binds::default(),
            binding: None,
        }
    }

    pub fn with_sound(mut self, out: synth::play::Out) -> Self {
        self.run.sound = Some(crate::sound::Wake::new(out));
        self
    }

    fn listen(&mut self, playing: bool) {
        if let Some(sound) = &mut self.run.sound {
            let level = if playing && !self.occluded && !self.muted {
                f32::from(self.volume) / 100.
            } else {
                0.
            };
            sound.volume(level);
        }
    }

    fn visibility(&mut self, event: &WindowEvent) {
        if let WindowEvent::Occluded(hidden) = event {
            self.occluded = *hidden;
        }
        // A hidden window need never receive another frame. Silence it
        // now. Only a focused play frame may resume it, not a reveal.
        if matches!(
            event,
            WindowEvent::Focused(false) | WindowEvent::Occluded(true)
        ) {
            self.listen(false);
        }
    }

    /// The look setting's sensitivity, held in its range.
    fn set_aim(&mut self, sensitivity: f32) {
        let r = view::Look::SENSITIVITY;
        self.look_set.sensitivity = sensitivity.clamp(*r.start(), *r.end());
    }

    /// The free-fly camera's frame (F10 switches it, from the body's eye):
    /// whether it flies now.
    fn flying(&mut self, input: &Input, dt: f32) -> bool {
        let from = self.run.view(1.0, self.pitch);
        // The fractal has no heightfield: the eye flies over the level the
        // body stands on (the speed grows with the height over it, as over
        // any ground, and it is no faster than a walk near the body).
        let feet = from.pos.y - 1.7;
        self.fly
            .frame(input, &self.look_set, from, dt, |_, _| feet)
            .is_some()
    }

    /// Every world entered is the world of `seed` (none: a new one each time).
    pub fn with_seed(mut self, seed: Option<u64>) -> App {
        self.asked = seed;
        self
    }

    /// Leaves for a fresh world: a seed from the clock (or the one asked
    /// for, `--seed`), entered where its search starts a player.
    fn enter_world(&mut self, kit: Option<world_gen::content::BiomeKit>) -> Result<(), String> {
        use world_gen::explore::{Chosen, WorldMap};
        let seed = self.asked.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0x5EED, |d| seed::mix(0, d.as_nanos() as u64))
        });
        let lens = world_gen::explore::Lens {
            tall: 1.431_17,
            wide: 16.0 / 9.0,
        };
        // Random fractal is the single-family draw, not the title default.
        let kit = kit.or_else(|| {
            let options = BiomeKit::SINGLES;
            options
                .get(seed::mix(seed, 17) as usize % options.len())
                .copied()
        });
        let map = WorldMap::chosen(seed, Chosen { kit, grow: None });
        // (A test of the menus enters a world of nothing: its chunks are
        // not what it looks at, and meshing them is most of its cost.)
        #[cfg(test)]
        let enter = if self.unseen {
            crate::place::Place::enter_hollow
        } else {
            crate::place::Place::enter
        };
        #[cfg(not(test))]
        let enter = crate::place::Place::enter;
        let explain = |e: String| format!("fractal-surf: world {seed:x} {kit:?}: {e}");
        let (place, start) = enter(map, lens).map_err(explain)?;
        let seen = world_gen::explore::view::View::new(
            place.map(),
            place.origin,
            world_gen::explore::gpu::Table::NEAR,
        )
        .map_err(explain)?;
        self.seed = seed;
        self.run.world = std::sync::Arc::new(place.solid());
        self.seen = Some(Arc::new(seen));
        self.visit = Some(place);
        self.seen_next = None;
        self.launch(start, world_cpu::Coast::Lagoon);
        Ok(())
    }

    fn launch(&mut self, start: crate::place::Start, coast: world_cpu::Coast) {
        self.started = false;
        self.eager = false;
        self.fly = view::Flyer::default();
        self.deck = Some(start);
        self.coast = coast;
        self.arrived = self.time;
        self.relaunch(start, self.now_ns);
    }

    fn relaunch(&mut self, start: crate::place::Start, now_ns: u64) {
        self.zoom = 0.0;
        self.reach = (None, self.frame.wrapping_sub(6));
        self.tether = Default::default();
        self.throw = false;
        self.let_go = false;
        self.turn = 0.0;
        self.run.put_at(start.pos, start.yaw);
        self.pitch = world_gen::explore::opening_pitch(self.shown().kit);
        self.run.reseat(now_ns);
        self.loading = true;
    }

    /// A window's play (not a blind replay or the bench): the new menus
    /// and a hyper-surf world.
    fn modern(&self) -> bool {
        !self.blind && self.bench.is_none()
    }

    /// The renderer's view of the world follows the player: its table
    /// holds the regions within some 11 km of its origin, so when the
    /// player is 2 km from that a view round where they are is made (on a
    /// thread) and taken when it is ready. (It was made once, where the
    /// world was entered: 9 to 13 km on the far world ended.)
    fn follow_view(&mut self) {
        let (Some(v), Some(seen)) = (&self.visit, &self.seen) else {
            return;
        };
        if let Some(rx) = &self.seen_next {
            match rx.try_recv() {
                Ok(Ok(view)) => {
                    self.seen = Some(Arc::new(view));
                    self.seen_next = None;
                    if let Some(g) = &mut self.gfx {
                        g.renderer.cut();
                    }
                }
                Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.seen_next = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
            return;
        }
        let at = v.world(self.run.pos());
        if at.distance(seen.origin) > 2000.0 {
            self.seen_next = Some(v.view_round((at / 256.0).round() * 256.0));
        }
    }

    fn shown(&self) -> crate::menu::Shown<'_> {
        crate::menu::Shown {
            cv: &self.run.cv,
            aim: self.look_set.sensitivity,
            view: self.view,
            volume: self.volume,
            muted: self.muted,
            picture: self.gfx.as_ref().map_or(1.0, |g| g.renderer.world_scale),
            loading: self.loading,
            kit: self.visit.as_ref().and_then(|v| v.map().chosen.kit),
            coast: self.coast,
            playing: self.started,
            binds: &self.binds,
            binding: self.binding,
        }
    }

    /// Does what a clicked word says.
    fn choose(&mut self, ctx: &mut Ctx, act: crate::menu::Act) {
        use crate::body::Tickrate;
        use crate::menu::{Act, Knob, Screen};
        let back = if self.started {
            Screen::Pause
        } else {
            Screen::Title
        };
        match act {
            Act::Start | Act::Resume => {
                if self.loading {
                    self.eager = true;
                    return;
                }
                self.screen = None;
                self.menu = false;
                if !self.started {
                    self.arrived = self.time;
                }
                self.started = true;
                self.run.reseat(self.now_ns);
                ctx.capture(Capture::Locked);
            }
            Act::Land(coast) => {
                if let Some(v) = &self.visit {
                    match v.landfall(coast) {
                        Ok(start) => {
                            self.launch(start, coast);
                            self.screen = Some(Screen::Title);
                        }
                        Err(why) => eprintln!("fractal-surf: {why}"),
                    }
                }
            }
            Act::NewWorld(kit) => {
                if let Err(why) = self.enter_world(kit) {
                    eprintln!("{why}");
                    return;
                }
                if let Some(g) = &mut self.gfx {
                    g.renderer.seen = None;
                    g.renderer.chunks_clear();
                }
                self.screen = Some(Screen::Title);
            }
            Act::Go(screen) => {
                self.eager = false;
                self.screen = Some(screen);
            }
            Act::Back => self.screen = Some(back),
            Act::Quit => ctx.exit(),
            Act::Preset(k) => {
                if let Some((_, cv)) = crate::body::Convars::PRESETS.get(k) {
                    // A preset is CS:S's convars; surf everything stays as set.
                    self.run.set_convars(crate::body::Convars {
                        surf_everything: self.run.cv.surf_everything,
                        ..*cv
                    });
                    self.run.reseat(self.now_ns);
                }
            }
            Act::Nudge(knob, by) => {
                let mut cv = self.run.cv;
                match knob {
                    Knob::Gravity => cv.gravity = (cv.gravity + by).clamp(200.0, 1600.0),
                    Knob::Accelerate => cv.accelerate = (cv.accelerate + by).clamp(1.0, 20.0),
                    Knob::AirAccelerate => {
                        cv.airaccelerate = (cv.airaccelerate + by).clamp(1.0, 1000.0);
                    }
                    Knob::Friction => cv.friction = (cv.friction + by).clamp(0.0, 12.0),
                    Knob::Aim => {
                        self.set_aim(self.look_set.sensitivity * 1.15f32.powf(by));
                    }
                    Knob::View => self.view = (self.view + by).clamp(80.0, 130.0),
                    Knob::Volume => {
                        self.volume = (f32::from(self.volume) + by).clamp(0., 100.) as u8
                    }
                    Knob::Picture => {
                        if let Some(g) = &mut self.gfx {
                            g.renderer.prefer(if by > 0.0 { 1.0 / 0.85 } else { 0.85 });
                        }
                    }
                }
                if cv != self.run.cv {
                    self.run.set_convars(cv);
                    self.run.reseat(self.now_ns);
                }
            }
            Act::Mute => self.muted = !self.muted,
            Act::Tick => {
                let mut cv = self.run.cv;
                cv.tickrate = match cv.tickrate {
                    Tickrate::Stock => Tickrate::Hundred,
                    Tickrate::Hundred => Tickrate::Stock,
                };
                self.run.set_convars(cv);
                self.run.reseat(self.now_ns);
            }
            Act::AutoHop => {
                let mut cv = self.run.cv;
                cv.autobunnyhop = !cv.autobunnyhop;
                self.run.set_convars(cv);
                self.run.reseat(self.now_ns);
            }
            Act::Purist => {
                let mut cv = self.run.cv;
                cv.surf_everything = !cv.surf_everything;
                self.run.set_convars(cv);
                self.run.reseat(self.now_ns);
            }
            Act::Bind(action) => self.binding = Some(action),
        }
        self.save_prefs();
    }

    /// The preferences kept between runs: aim, view, audio, preset
    /// and key bindings. Nothing of a world is kept.
    fn save_prefs(&self) {
        let Some(path) = &self.prefs_path else {
            return;
        };
        if let Err(e) = window::data::write_whole(path, self.prefs_text().as_bytes()) {
            eprintln!("fractal-surf: {}: {e}", path.display());
        }
    }

    /// The preferences as they are kept.
    fn prefs_text(&self) -> String {
        format!(
            "aim {}\nview {}\nvolume {}\nmuted {}\npurist {}\npreset {}\n{}",
            self.look_set.sensitivity,
            self.view,
            self.volume,
            u8::from(self.muted),
            u8::from(!self.run.cv.surf_everything),
            self.run.cv.preset(),
            self.binds.text()
        )
    }

    fn load_prefs(&mut self, path: std::path::PathBuf) {
        self.prefs_path = match window::data::read_known(&path) {
            Ok(text) => {
                if let Some(text) = text {
                    self.read_prefs(&text);
                }
                Some(path)
            }
            Err(e) => {
                eprintln!("fractal-surf: cannot read {e}; preferences will not be saved");
                None
            }
        };
    }

    /// Takes preferences as `prefs_text` keeps them. A number that is not
    /// one in its range (NaN, infinity, nonsense) leaves it as it was.
    fn read_prefs(&mut self, text: &str) {
        use window::data::number;
        let mut purist = false;
        for line in text.lines() {
            self.binds.read(line);
        }
        for (name, v) in window::data::pairs(text) {
            match name {
                "aim" => {
                    let aim = number(v, view::Look::SENSITIVITY);
                    self.look_set.sensitivity = aim.unwrap_or(self.look_set.sensitivity);
                }
                "view" => self.view = number(v, 80.0..=130.0).unwrap_or(self.view),
                "volume" => {
                    if let Ok(level @ 0..=100) = v.parse() {
                        self.volume = level;
                    }
                }
                "muted" if matches!(v, "0" | "1") => self.muted = v == "1",
                "purist" => purist = v == "1",
                "preset" => {
                    if let Some((_, cv)) = v
                        .parse::<usize>()
                        .ok()
                        .and_then(|k| crate::body::Convars::PRESETS.get(k))
                    {
                        self.run.set_convars(*cv);
                    }
                }
                _ => {}
            }
        }
        let cv = crate::body::Convars {
            surf_everything: !purist,
            ..self.run.cv
        };
        self.run.set_convars(cv);
    }

    fn title_screen(&self) -> bool {
        self.title && !self.sheet
    }

    fn buttons(&self, w: f32, h: f32) -> Vec<ui::Button> {
        ui::buttons(
            w,
            h,
            ui::dot(h),
            self.spot,
            self.title_screen(),
            crate::body::Convars::PRESETS
                .get(self.run.cv.preset())
                .map_or("surf", |p| p.0),
        )
    }

    fn frame_ns(&mut self, frame: Instant) -> u64 {
        frame
            .saturating_duration_since(*self.first_frame.get_or_insert(frame))
            .as_nanos() as u64
    }

    /// How many times closer the zoom shows (1 to 3.5, eased in log scale).
    fn magnification(&self) -> f32 {
        let s = self.zoom * self.zoom * (3.0 - 2.0 * self.zoom);
        3.5f32.powf(s)
    }

    /// The horizontal field of view through the zoom, degrees.
    fn fov(&self, wide: f32) -> f32 {
        let half = (wide.to_radians() * 0.5).tan() / self.magnification();
        2.0 * half.atan().to_degrees()
    }

    /// The rope and the claw over the picture, and the zoom's ring.
    fn draw_hook(&mut self, p: &mut Paint, w: f32, h: f32, v: &View, blend: f32) {
        use crate::{body::units, hook};
        let sight = v.sight(w / h);
        let fwd = sight.fwd;
        let white = gpu::rgb(0xf6f2ff);
        self.tether.draw(
            p,
            &self.run,
            &sight,
            (w, h),
            blend,
            self.time,
            ui::accent(self.look.hue),
        );
        // Zoomed, the ring at the middle says what the arc would do.
        self.frame = self.frame.wrapping_add(1);
        if self.zoom > 0.05 {
            if self.frame.wrapping_sub(self.reach.1) >= 6 {
                let world = self.run.world.clone();
                self.reach = (
                    hook::would_bite(&|a, d, r| world.hook(a, d, r), units(sight.eye), fwd),
                    self.frame,
                );
            }
            let d = p.dot;
            // Gravity takes the claw below the centre of the view. Show
            // that gap only while deliberately sighting a new throw.
            let centre = (w * 0.5, h * 0.5);
            let ink = gpu::rgb(0x141326);
            let ring = |p: &mut Paint, at, radius: f32, colour: gpu::Color| {
                for (width, shade) in [(1.7, ink), (0.8, colour)] {
                    p.arc(
                        at,
                        (radius - width) * d,
                        (radius + width) * d,
                        0.,
                        std::f32::consts::TAU,
                        shade.with_alpha(self.zoom * 0.9),
                    );
                }
            };
            if let Some(distance) = self.reach.0 {
                ring(p, centre, 4.5, white);
                if self.run.hook == hook::Hook::Stowed
                    && let Some(drop) = crate::tether::drop_on_screen(&sight, distance, h)
                    && drop > 13. * d
                {
                    ring(p, (centre.0, centre.1 + drop), 3., gpu::rgb(0xffb428));
                }
            } else {
                ring(p, centre, 8.5, gpu::rgb(0xffb428));
            }
        }
    }

    fn act(&mut self, ctx: &mut Ctx, a: Action) {
        match a {
            Action::Put(s) => {
                // In the region the body is in now.
                self.run.cell = crate::field::cell_of(self.run.pos());
                self.spot = s;
                self.run.put(s);
            }
            Action::Sens(k) => self.set_aim(self.look_set.sensitivity * k),
            Action::Sharp(k) => {
                if let Some(g) = &mut self.gfx {
                    g.renderer.prefer(k);
                }
            }
            Action::Preset => {
                let all = crate::body::Convars::PRESETS;
                let next = (self.run.cv.preset() + 1) % all.len();
                if let Some((_, cv)) = all.get(next) {
                    self.run.set_convars(*cv);
                    self.run.reseat(self.now_ns);
                }
            }
            Action::Settings => self.sheet = true,
            Action::Play => {
                self.sheet = false;
                if self.title {
                    self.title = false;
                    self.run.put(self.spot);
                    if !self.blind
                        && self.bench.is_none()
                        && let Err(why) = self.enter_world(Some(BiomeKit::Planets))
                    {
                        eprintln!("{why}");
                        ctx.exit();
                        return;
                    }
                }
                self.menu = false;
                ctx.capture(Capture::Locked);
            }
            Action::Quit => ctx.exit(),
        }
    }
}

impl Game for App {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        if self.blind {
            return Ok(());
        }
        if !self.unseen {
            let (gpu, surface) = Surface::open(ctx, &crate::render::options())?;
            let renderer = Renderer::new(&gpu, surface.format(), surface.size());
            let painter = Painter::new(&gpu.device, surface.format());
            self.gfx = Some(Gfx {
                gpu,
                surface,
                renderer,
                painter,
            });
        }
        if self.bench.is_some() {
            ctx.capture(Capture::Off);
        } else {
            // A window's play: the menus on a world already there.
            // Surf everything unless the player chose the purist's CS:S.
            self.run.set_convars(crate::body::Convars {
                surf_everything: true,
                ..self.run.cv
            });
            if !self.unseen
                && let Some(dir) = window::data_dir("fractal-surf")
            {
                self.load_prefs(dir.join("prefs"));
            }
            self.enter_world(Some(BiomeKit::Planets))?;
            self.title = false;
            self.menu = true;
            self.screen = Some(crate::menu::Screen::Title);
        }
        Ok(())
    }

    fn event(&mut self, _: &mut Ctx, event: &WindowEvent) -> bool {
        self.visibility(event);
        true
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        if let Some(g) = &mut self.gfx {
            if let Err(e) = g.surface.resize(&g.gpu, size) {
                eprintln!("fractal-surf: resize: {e}");
            }
            g.renderer.resize(&g.gpu, size);
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        let _t = crate::prof::span("cpu:frame (game)");
        self.time += dt;
        let [w, h] = ctx.size().map(|v| v as f32);
        if let Some(b) = &mut self.bench {
            b.frames.push(dt);
            if self.time > b.until {
                let mut f: Vec<f32> = b.frames.iter().skip(30).map(|x| x * 1000.0).collect();
                f.sort_by(f32::total_cmp);
                let p = |q: f32| {
                    f.get(((f.len().saturating_sub(1)) as f32 * q) as usize)
                        .copied()
                        .unwrap_or(f32::NAN)
                };
                println!(
                    "bench: {} frames at {}x{}; frame ms p50 {:.2} p95 {:.2} p99 {:.2} max {:.2}",
                    f.len(),
                    w,
                    h,
                    p(0.5),
                    p(0.95),
                    p(0.99),
                    p(1.0)
                );
                ctx.exit();
            }
        }
        self.cursor = input.cursor;
        if self.screen.is_some() || (self.modern() && !self.menu) {
            use crate::menu::{Act, Screen};
            if let Some(action) = self.binding {
                // The next key or mouse button pressed is the action's;
                // Escape leaves it as it was.
                if input.key_pressed(KeyCode::Escape) {
                    self.binding = None;
                } else if let Some(b) = input
                    .pressed_all()
                    .iter()
                    .find(|b| crate::binds::label(**b).is_some())
                {
                    self.binds.set(action, *b);
                    self.binding = None;
                    self.save_prefs();
                }
                input.take(Button::Mouse(MouseButton::Left));
                input.take(Button::Key(KeyCode::Enter));
            } else if input.key_pressed(KeyCode::Escape) || crate::binds::Binds::pad_pause(input) {
                match self.screen {
                    None => {
                        self.screen = Some(Screen::Pause);
                        self.menu = true;
                        ctx.capture(Capture::Off);
                    }
                    Some(Screen::Pause) => self.choose(ctx, Act::Resume),
                    Some(Screen::Title) => {}
                    Some(Screen::Practice) => self.choose(ctx, Act::Go(Screen::Fractals)),
                    Some(_) => self.choose(ctx, Act::Back),
                }
            }
            if let Some(screen) = self.screen {
                let words = crate::menu::layout(screen, w, h, &self.shown());
                if input.pressed(Button::Mouse(MouseButton::Left))
                    && let Some(act) = crate::menu::hit(&words, input.cursor)
                {
                    self.choose(ctx, act);
                } else if input.key_pressed(KeyCode::Enter) {
                    match screen {
                        Screen::Title => self.choose(ctx, Act::Start),
                        Screen::Pause => self.choose(ctx, Act::Resume),
                        _ => {}
                    }
                }
                // A click or an Enter with a screen up is the screen's
                // alone: play does not see it too (the left button is also
                // the throw's, Enter the old sheet's start).
                input.take(Button::Mouse(MouseButton::Left));
                input.take(Button::Key(KeyCode::Enter));
            }
        } else if input.key_pressed(KeyCode::Escape) && self.title {
            self.sheet = !self.sheet;
        } else if input.key_pressed(KeyCode::Escape) && self.bench.is_none() {
            self.menu = !self.menu;
            ctx.capture(if self.menu {
                Capture::Off
            } else {
                Capture::Locked
            });
        }
        let now_ns = self.frame_ns(ctx.now());
        self.now_ns = now_ns;
        let landings = self.run.tally.landings;
        // The chunks follow the player; play waits for those round them.
        if let Some(v) = &mut self.visit {
            v.follow(self.run.pos(), self.run.vel());
            if self.loading && self.ready {
                match v.launch_ready() {
                    Ok(ready) => self.loading = !ready,
                    Err(why) => {
                        eprintln!("fractal-surf: {why}");
                        ctx.exit();
                        return;
                    }
                }
            }
        }
        // With no picture nothing waits to be drawn: what is built is what
        // the body meets.
        if self.gfx.is_none()
            && let Some(v) = &self.visit
        {
            let _ = v.changes(64);
        }
        self.follow_view();
        if self.eager && !self.loading {
            self.eager = false;
            self.choose(ctx, crate::menu::Act::Start);
        }
        let warming = (self.bench.is_some() && self.time < 1.0) || self.loading;
        let flying = !self.menu && !warming && self.flying(input, dt);
        self.listen(input.focused && !self.menu && !warming && !flying);
        if self.menu || warming {
            if self.screen.is_none()
                && input.pressed(Button::Mouse(MouseButton::Left))
                && let Some([cx, cy]) = input.cursor
                && let Some(b) = self
                    .buttons(w, h)
                    .into_iter()
                    .find(|b| b.rect.contains((cx, cy)))
            {
                self.act(ctx, b.action);
            }
            if input.key_pressed(KeyCode::Enter) {
                self.act(ctx, Action::Play);
            }
            self.run.reseat(now_ns);
        } else if flying {
            // The eye flies; the run waits for it.
            self.run.reseat(now_ns);
        } else {
            // The frame's turn is spread over the ticks it steps, as the
            // hand moved through the frame: one tick turned at once would
            // leave the view behind the velocity for the others, and an
            // air-strafe gains nothing then.
            // Zoom: hold Shift to see 3.5 times closer, the mouse slowed
            // to match.
            use crate::binds::{Action, Binds};
            let want = f32::from(u8::from(self.binds.held(input, Action::Zoom)));
            let step = dt / 0.2;
            self.zoom += (want - self.zoom).clamp(-step, step);
            // The mouse by the one look setting (`view::Look`: raw motion,
            // or a drag where the platform will not hold the pointer).
            let mouse = self.look_set.turn(input) / self.magnification();
            // The pad's right stick turns the view 200 degrees a second at
            // full lean, slowed by the zoom as the mouse is.
            let (px, py) = Binds::look(input);
            let stick = 200.0 * dt / self.magnification();
            self.turn += mouse.x + (px * stick).to_radians();
            self.pitch = (self.pitch + mouse.y + (py * stick).to_radians()).clamp(-1.5, 1.5);
            self.throw |= self.binds.pressed(input, Action::Throw);
            self.let_go |= self.binds.pressed(input, Action::LetGo);
            if self.binds.pressed(input, Action::Relaunch) {
                if let Some(start) = self.deck {
                    self.relaunch(start, now_ns);
                    return;
                }
                let (p, yaw) = self.run.safe;
                self.run.put_at(p, yaw);
            }
            let (fwd, side) = self.binds.walk(input);
            let jump = self.binds.held(input, Action::Jump);
            let duck = self.binds.held(input, Action::Duck);
            let pitch = self.pitch;
            let (mut throw, mut let_go) = (self.throw, self.let_go);
            let t = self.time;
            let bench = &mut self.bench;
            let ticks = self.run.ticks_due(now_ns);
            let step = if ticks > 0 {
                self.turn / ticks as f32
            } else {
                0.0
            };
            if ticks > 0 {
                self.turn = 0.0;
                (self.throw, self.let_go) = (false, false);
            }
            self.run.play_to(now_ns, |run| match bench {
                Some(b) => b.hands.intent(run, t),
                None => crate::body::Intent {
                    yaw: run.intent.yaw + step,
                    fwd,
                    side,
                    jump,
                    duck,
                    pitch,
                    throw: std::mem::take(&mut throw),
                    let_go: std::mem::take(&mut let_go),
                },
            });
        }
        if let (Some(sound), Some(place)) = (&self.run.sound, &self.visit) {
            sound.frame(&self.run, place);
        }
        // A brief glow on contact, even if the next tick already took off.
        if self.run.tally.landings != landings {
            self.pulse = 1.0;
        }
        self.pulse *= (-dt * 9.0).exp();
    }

    /// What the game is doing, a line: where the body is (metres) and how
    /// it moves (metres a second), its speed as the HUD shows it (u/s).
    fn status(&self) -> String {
        let b = &self.run.body;
        let (pos, vel) = (self.run.pos(), self.run.vel());
        format!(
            "{}{} pos {:.2} {:.2} {:.2} vel {:.2} {:.2} {:.2} speed {:.0} ground {} ducked {} hook {:?} preset {} zoom {:.2} surf-everything {} bank {} place {}",
            if self.title {
                "title"
            } else if self.menu {
                "menu"
            } else if self.loading {
                "relaunch"
            } else {
                "play"
            },
            if self.loading { " loading" } else { "" },
            pos.x,
            pos.y,
            pos.z,
            vel.x,
            vel.y,
            vel.z,
            b.hspeed(),
            b.ground.is_some(),
            b.ducked,
            self.run.hook,
            crate::body::Convars::PRESETS
                .get(self.run.cv.preset())
                .map_or("surf", |p| p.0),
            self.zoom,
            self.run.cv.surf_everything,
            b.surf.is_some(),
            self.place
        )
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        let _all = crate::prof::span("cpu:render (all)");
        let [w, h] = ctx.size().map(|v| v as f32);
        let d = ui::dot(h);
        let mut small = Paint::new(Rect::new(0.0, 0.0, w, h), d);
        let mut big = Paint::new(Rect::new(0.0, 0.0, w, h), d * 3.0);
        let into = self.run.blend(self.now_ns);
        let speed = self.run.body.hspeed();
        let on_title = self.screen == Some(crate::menu::Screen::Title) && !self.started;
        let eye = if let Some(f) = self.fly.eye() {
            f
        } else if on_title && self.visit.is_some() && !self.loading {
            // The title: the world from where it will start, turning slowly.
            view::Eye {
                yaw: self.run.intent.yaw + (self.time - self.arrived) * 0.04,
                ..self.run.view(1.0, self.pitch)
            }
        } else if self.title || self.loading {
            // The title's view: over the roof (22.86 m, 900 u), turning
            // slowly.
            let (p, yaw) = Spot::Top.at();
            view::Eye {
                pos: p + glam::Vec3::Y * 22.86,
                yaw: yaw + self.time * 0.02,
                pitch: -0.16,
                roll: 0.0,
            }
        } else {
            self.run.view(into, self.pitch)
        };
        let (look, place) = crate::look::at(eye.pos);
        self.look = look;
        let here = match &self.visit {
            Some(v) if !self.title => v.locality(self.run.pos()),
            _ => world_cpu::Locality {
                name: place,
                ..Default::default()
            },
        };
        if self.place != here.name {
            self.place = here.name;
            self.arrived = self.time;
        }
        let view = View {
            eye,
            fov: self.fov(if self.modern() { self.view } else { 100.0 }),
            pulse: self.pulse,
            time: self.time,
            look: self.look,
        };
        if let Some(screen) = self.screen {
            let words = crate::menu::layout(screen, w, h, &self.shown());
            let foot = format!(
                "{}   world {:x}   fractal surf   counter-strike: source movement   worlds of hyper-surf   surf   hook   bunnyhop   a gold-silver-copper project",
                self.place, self.seed
            );
            crate::menu::draw(
                &mut small,
                &words,
                self.cursor,
                w,
                h,
                self.look.hue,
                self.time,
                &foot,
            );
        } else if self.menu {
            let scale = self.gfx.as_ref().map(|g| g.renderer.scale).unwrap_or(1.0);
            let info = format!(
                "{}   mouse {:.3} deg/count   picture {:.0}%",
                self.place,
                (self.look_set.sensitivity * view::Look::RADIANS_PER_PIXEL).to_degrees(),
                scale * 100.0
            );
            ui::menu(
                &mut small,
                &mut big,
                w,
                h,
                &self.buttons(w, h),
                self.title_screen(),
                self.look.hue,
                &info,
            );
        } else {
            ui::play(&mut small, w, h, speed, self.look.hue, self.pulse);
            self.draw_hook(&mut small, w, h, &view, into);
            if self.shown().kit.is_some_and(BiomeKit::is_mixed) {
                ui::island(&mut small, w, h, &self.place, self.time - self.arrived);
            }
        }
        let Some(g) = &mut self.gfx else {
            return Ok(());
        };
        let Some(frame) = g.surface.frame(&g.gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        // The march scale follows the frame rate (gpu::Budget), by the
        // frames that are drawn.
        g.renderer.adapt(ctx.now(), ctx.budget());
        // The world: its chunks as they are built and dropped, and the
        // light of the region the eye is in.
        // The world's chunks go to the GPU as they are built and leave as
        // they are dropped, a batch a frame (more while the world is being
        // woven behind the menu, so entering it is no one long frame).
        // (Once the world's passes are made: `world_ready`.)
        let ready = g.renderer.world_ready(&g.gpu);
        self.ready = ready;
        if let Some(v) = self.visit.as_ref().filter(|_| ready) {
            let _t = crate::prof::span("cpu:chunk hand-over");
            g.renderer.creatures = v.creatures(self.run.pos(), self.run.vel());
            let (fresh, gone) = v.changes(if self.loading { 64 } else { 24 });
            crate::prof::add("n:chunks uploaded", fresh.len() as f64);
            for key in gone {
                g.renderer.chunk_remove(key);
            }
            for chunk in fresh {
                if let Some(mesh) = &chunk.mesh {
                    g.renderer
                        .chunk_put(&g.gpu, chunk.key, chunk.key.corner(), mesh, chunk.family);
                }
            }
        }
        // It is drawn in the light of the region the eye is in.
        match (&self.visit, self.title || self.loading) {
            (Some(v), false) => {
                let _t = crate::prof::span("cpu:region light");
                g.renderer.waves = self.run.waves(eye.pos);
                // Only the practice courses stop at the edge of the near mesh.
                g.renderer.open_sky = v.map().chosen.kit.is_some_and(|k| !k.is_fractal());
                g.renderer.seen = self.seen.clone();
                let region = v.map().region_at(v.world(self.run.pos()));
                g.renderer.light = Some(
                    crate::render::WorldLight::of(&region.look()).coastal(here.coast, here.inland),
                );
            }
            _ => g.renderer.seen = None,
        }
        g.renderer.blank = self.loading && self.visit.is_some();
        let mut encoder = g.gpu.device.create_command_encoder(&Default::default());
        {
            let _t = crate::prof::span("cpu:encode world");
            // The renderer counts the eye from its view's origin, the
            // game from the place's.
            let shift = match (&self.visit, &self.seen) {
                (Some(v), Some(seen)) => (v.origin - seen.origin).as_vec3(),
                _ => glam::Vec3::ZERO,
            };
            let seen_from = View {
                eye: view::Eye {
                    pos: view.eye.pos + shift,
                    ..view.eye
                },
                ..view
            };
            g.renderer
                .draw(&g.gpu, &mut encoder, &frame.view, &seen_from);
        }
        {
            let _t = crate::prof::span("cpu:encode ui");
            g.painter.draw(
                &g.gpu,
                &mut encoder,
                (&frame.view, g.surface.size()),
                None,
                &[&small, &big],
            );
        }
        g.renderer.submit(&g.gpu, encoder);
        {
            let _t = crate::prof::span("cpu:present");
            frame.present(&g.gpu);
        }
        crate::prof::frame();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{Act, Screen};
    use std::time::Duration;

    /// Replays a tester's script on the game with no picture, and fails if
    /// over any second the body reports a speed it isn't moving at.
    fn never_pinned(name: &str, script: &str) -> Result<(), String> {
        let mut s = window::Script::new(
            &crate::config(),
            || Ok(App::new(None).blind()),
            [1280, 720].try_into().unwrap(),
            false,
        )
        .map_err(|e| format!("{name}: {e}"))?;
        let mut frames = 0u32;
        // Per frames command: the frame count, where the body is, its speed,
        // and whether a key that moves it (W A S D, Space) was held.
        let mut seen: Vec<(u32, glam::Vec3, f32, bool)> = Vec::new();
        let mut held: Vec<String> = Vec::new();
        let mut top = 0.0f32;
        for line in script.lines() {
            if line.trim() == "quit" {
                break;
            }
            let n = match line.split_whitespace().collect::<Vec<_>>().as_slice() {
                ["frames", n] => n.parse().unwrap_or(0),
                ["shot", _] => 1,
                _ => 0,
            };
            match line.split_whitespace().collect::<Vec<_>>().as_slice() {
                ["key", "down", k] => held.push((*k).to_string()),
                ["key", "up", k] => held.retain(|h| h != k),
                _ => {}
            }
            let moving = held
                .iter()
                .any(|k| ["KeyW", "KeyA", "KeyS", "KeyD", "Space"].contains(&k.as_str()));
            s.command(line, &|| false)
                .map_err(|e| format!("{name}: {e}"))?;
            if n == 0 {
                continue;
            }
            frames += n;
            let b = s.game().run.body;
            // With the menu or the title up the body is held where it is.
            let playing = !s.game().menu && !s.game().title;
            top = top.max(b.hspeed());
            seen.push((frames, b.pos, b.hspeed(), moving && playing));
            // A second back.
            if let Some(&(f0, p0, _, _)) = seen.iter().rev().find(|w| frames - w.0 >= 60) {
                let span = seen.iter().filter(|w| w.0 > f0);
                let (count, sum) = span.fold((0u32, 0.0f32), |(c, s), w| (c + 1, s + w.2));
                let mean = sum / count.max(1) as f32;
                let secs = (frames - f0) as f32 / 60.0;
                let moved = (b.pos - p0).length();
                // Keys held all that second and the body went nowhere (a
                // hop in place goes up and comes back): stuck.
                let reached = seen
                    .iter()
                    .filter(|w| w.0 > f0)
                    .fold(0.0f32, |m, w| m.max((w.1 - p0).length()));
                let pressed = seen.iter().filter(|w| w.0 > f0).all(|w| w.3);
                assert!(
                    !pressed || reached > 1.0,
                    "{name}: stuck by frame {frames}: keys held for {secs:.1} s and the body moved {moved:.2} u, at {:?}; vel {:?} ground {:?} surf {:?} hull {:?} normal {:?}",
                    b.pos,
                    b.vel,
                    b.ground,
                    b.surf,
                    crate::field::hull(b.pos),
                    crate::field::normal(crate::field::hull(b.pos).1, 2.0)
                );
                assert!(
                    mean < 300.0 || moved >= 0.25 * mean * secs,
                    "{name}: pinned by frame {frames}: {mean:.0} u/s on the HUD, moved {moved:.0} u in {secs:.1} s, at {:?}",
                    b.pos
                );
            }
        }
        eprintln!(
            "{name}: {frames} frames, top speed {top:.0} u/s, ended at {:?}",
            s.game().run.body.pos
        );
        Ok(())
    }

    /// The first tester's floor fuzz (fuzz.py floor, seed 7, 180 s), which
    /// froze the player at 1236 u/s until R.
    #[test]
    fn the_floor_fuzz_never_pins_the_player() {
        assert_eq!(
            never_pinned("floor fuzz 7", include_str!("replays/floor-fuzz-7.txt")),
            Ok(())
        );
    }

    /// The second tester's roof route (wedge.txt), which froze the player at
    /// 3728-4008 u/s until R.
    #[test]
    fn the_roof_wedge_never_pins_the_player() {
        assert_eq!(
            never_pinned("roof wedge", include_str!("replays/roof-wedge.txt")),
            Ok(())
        );
    }

    #[test]
    fn unreadable_preferences_survive_a_settings_change() -> Result<(), String> {
        let path = std::env::temp_dir().join(format!("surf-prefs-{}", std::process::id()));
        let mut app = App::new(None);
        app.load_prefs(path.clone());
        app.view = 95.0;
        app.save_prefs();
        app.view = 80.0;
        app.load_prefs(path.clone());
        assert_eq!(app.view, 95.0);
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.push(0xff);
        std::fs::write(&path, &bytes).unwrap();
        app.load_prefs(path.clone());
        app.view = 100.0;
        app.save_prefs();
        let after = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(after, bytes);
        Ok(())
    }

    /// A kept preference that is not a number in its range (`aim NaN`, a
    /// view of infinity, nonsense) is ignored: the aim and the view stay
    /// as they were. One that is a number in range is taken.
    #[test]
    fn a_kept_preference_that_is_not_a_number_is_ignored() {
        let mut app = App::new(None);
        let (aim, view) = (app.look_set.sensitivity, app.view);
        app.read_prefs("aim NaN\nview inf\n");
        assert_eq!((app.look_set.sensitivity, app.view), (aim, view));
        app.read_prefs("aim -inf\nview 1e9\naim nonsense\n");
        assert_eq!((app.look_set.sensitivity, app.view), (aim, view));
        app.read_prefs("aim 0.25\nview 90\nvolume 40\nmuted 1\n");
        app.read_prefs("volume 101\nmuted nonsense\n");
        assert_eq!((app.look_set.sensitivity, app.view), (0.25, 90.0));
        assert_eq!((app.volume, app.muted), (40, true));
    }

    /// The fly camera near the body flies a walking pace: a second ahead
    /// from the body's eye, over the level its feet stand on 1.7 m below,
    /// is (8 + 0.8 x 1.7) = 9.36 m (with no ground at all it once flew
    /// 1.6 km in that second, through the rock), along the way the body
    /// looks; and the body has not moved.
    #[test]
    fn the_fly_camera_flies_a_walking_pace_near_the_body() {
        let mut app = App::new(None);
        let body = app.run.eye(1.0);
        let key = |k: KeyCode| {
            let mut i = Input::default();
            i.focused = true;
            i.press(Button::Key(k));
            i
        };
        assert!(app.flying(&key(view::FLY_KEY), 0.0));
        let Some(start) = app.fly.eye() else {
            panic!("the fly camera is off");
        };
        assert!(app.flying(&key(KeyCode::KeyW), 1.0));
        let Some(end) = app.fly.eye() else {
            panic!("the fly camera is off");
        };
        let flown = end.pos - start.pos;
        assert!(
            (flown.length() - 9.36).abs() < 0.01,
            "{} m in a second",
            flown.length()
        );
        assert!(
            flown
                .normalize()
                .dot(app.run.view(1.0, app.pitch).forward())
                > 0.9999,
            "flew along {flown}, the body looks along {}",
            app.run.view(1.0, app.pitch).forward()
        );
        assert_eq!(app.run.eye(1.0), body, "the body moved");
    }

    /// A mouse moved right turns the view right: the yaw grows, as
    /// `view::Eye` has it, and the eye's forward swings toward where its
    /// right was (a mirrored turn swings it the other way).
    #[test]
    fn a_mouse_moved_right_turns_the_view_right() -> Result<(), String> {
        let mut s = window::Script::new(
            &crate::config(),
            || Ok(App::new(None).blind()),
            [1280, 720].try_into().unwrap(),
            false,
        )
        .map_err(|e| e.to_string())?;
        s.command("key tap Enter", &|| false)?;
        s.command("frames 3", &|| false)?;
        let was = s.game().run.view(1.0, 0.0);
        let said = s.command("move 60 0", &|| false)?;
        assert_eq!(said.as_deref(), Some("ok move"));
        s.command("frames 3", &|| false)?;
        let now = s.game().run.view(1.0, 0.0);
        let turned = (now.yaw - was.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        assert!(turned > 0.02, "the yaw went {} to {}", was.yaw, now.yaw);
        assert!(
            now.forward().dot(was.right()) > 0.02,
            "it looked along {} and now along {}",
            was.forward(),
            now.forward()
        );
        Ok(())
    }

    /// With `--seed` the world entered is that seed's, every time, never one
    /// from the clock.
    #[test]
    fn the_world_entered_is_the_seed_asked_for() {
        let mut app = App::new(None).unseen().with_seed(Some(0x5eed_1234));
        app.enter_world(None).unwrap();
        assert_eq!(app.seed, 0x5eed_1234);
    }

    /// A window's game with no picture, on its title, its world woven.
    fn on_the_title() -> Result<window::Script<App>, String> {
        let mut s = window::Script::new(
            &crate::config(),
            || Ok(App::new(None).unseen()),
            [1280, 720].try_into().unwrap(),
            false,
        )
        .map_err(|e| e.to_string())?;
        woven(&mut s)?;
        Ok(s)
    }

    fn woven(s: &mut window::Script<App>) -> Result<(), String> {
        for _ in 0..1500 {
            s.command("frames 2", &|| false)?;
            if !s.game().loading {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err("the world was not woven in 30 s".into())
    }

    /// Clicks the word of the screen that is up that does `act`.
    fn click(s: &mut window::Script<App>, act: Act) -> Result<(), String> {
        let game = s.game();
        let screen = game.screen.ok_or("no screen is up")?;
        let words = crate::menu::layout(screen, 1280.0, 720.0, &game.shown());
        let word = words
            .iter()
            .find(|w| w.act == Some(act))
            .ok_or(format!("{screen:?} has no word for {act:?}"))?;
        let (x, y) = (
            word.rect.x + word.rect.w * 0.5,
            word.rect.y + word.rect.h * 0.5,
        );
        s.command(&format!("cursor {x} {y}"), &|| false)?;
        s.command("frames 1", &|| false)?;
        s.command("mouse tap left", &|| false)?;
        s.command("frames 3", &|| false)?;
        Ok(())
    }

    /// A click on START or RESUME is the menu's alone: play begins with
    /// the hook stowed (the left button is also the throw's, and the same
    /// click threw the claw as play began).
    #[test]
    fn a_click_that_starts_or_resumes_throws_no_hook() {
        let run = || -> Result<(), String> {
            let mut s = on_the_title()?;
            click(&mut s, Act::Start)?;
            let g = s.game();
            assert!(!g.menu && g.screen.is_none(), "play has begun");
            assert_eq!(g.run.hook, crate::hook::Hook::Stowed, "started");
            assert!(!g.throw);
            s.command("key tap Escape", &|| false)?;
            s.command("frames 2", &|| false)?;
            assert_eq!(s.game().screen, Some(Screen::Pause));
            click(&mut s, Act::Resume)?;
            let g = s.game();
            assert!(!g.menu && g.screen.is_none(), "play has resumed");
            assert_eq!(g.run.hook, crate::hook::Hook::Stowed, "resumed");
            assert!(!g.throw);
            Ok(())
        };
        assert_eq!(run(), Ok(()));
    }

    #[test]
    fn focus_cannot_restart_an_occluded_voice() {
        let out = synth::play::Out::manual();
        let mut app = App::new(None).with_sound(out.clone());
        app.run.intent.throw = true;
        app.run.step();
        app.visibility(&WindowEvent::Focused(false));
        app.visibility(&WindowEvent::Occluded(true));
        app.visibility(&WindowEvent::Focused(true));
        app.listen(true);
        app.run.step();
        app.visibility(&WindowEvent::Occluded(false));
        app.listen(true);
        // No callback during the entire transition.
        assert!(out.advance(2048).iter().all(|s| s.abs() < 1e-6));
        app.run.step();
        assert!(out.advance(2048).iter().any(|s| s.abs() > 0.001));
    }

    /// Exercise the same menu hits as a player. The manual mixer is
    /// attached explicitly; a scripted run normally has no output.
    #[test]
    fn mute_keeps_the_level_and_silences_play() -> Result<(), String> {
        let out = synth::play::Out::manual();
        let mut s = window::Script::new(
            &crate::config(),
            || Ok(App::new(None).unseen().with_sound(out.clone())),
            [1280, 720].try_into().unwrap(),
            false,
        )
        .map_err(|e| e.to_string())?;
        s.command("key tap Enter", &|| false)?;
        s.command("wait play 20000", &|| false)?;
        let initial = s.game().volume;
        for muted in [true, false] {
            s.command("key tap Escape", &|| false)?;
            s.command("frames 2", &|| false)?;
            click(&mut s, Act::Go(Screen::Settings))?;
            if muted {
                click(&mut s, Act::Nudge(crate::menu::Knob::Volume, -5.))?;
            }
            click(&mut s, Act::Mute)?;
            let mut fresh = App::new(None);
            fresh.read_prefs(&s.game().prefs_text());
            assert_eq!((fresh.volume, fresh.muted), (initial - 5, muted));
            click(&mut s, Act::Go(Screen::Pause))?;
            click(&mut s, Act::Resume)?;
            out.advance(12_000); // Let the master glide to its new level.
            s.command("mouse tap left", &|| false)?;
            s.command("frames 2", &|| false)?;
            let audible = out.advance(2048).iter().any(|x| x.abs() > 0.001);
            assert_ne!(audible, muted);
        }
        Ok(())
    }

    /// Enter starts play from the title and resumes it from the pause, and
    /// does nothing on a screen of settings: the screen stays up, play
    /// does not begin under it. (It began under it, the pointer taken.)
    #[test]
    fn enter_on_a_settings_screen_starts_nothing() {
        let run = || -> Result<(), String> {
            let mut s = on_the_title()?;
            click(&mut s, Act::Go(Screen::Fractals))?;
            click(&mut s, Act::NewWorld(Some(BiomeKit::Atlas)))?;
            woven(&mut s)?;
            for screen in [
                Screen::Fractals,
                Screen::Landfalls,
                Screen::Movement,
                Screen::Settings,
                Screen::Keys,
                Screen::How,
            ] {
                click(&mut s, Act::Go(screen))?;
                assert_eq!(s.game().screen, Some(screen));
                s.command("key tap Enter", &|| false)?;
                s.command("frames 3", &|| false)?;
                let g = s.game();
                assert!(g.menu, "{screen:?}: play began under the menu");
                assert_eq!(g.screen, Some(screen));
                click(&mut s, Act::Go(Screen::Title))?;
                assert_eq!(s.game().screen, Some(Screen::Title));
            }
            s.command("key tap Enter", &|| false)?;
            s.command("frames 3", &|| false)?;
            assert!(!s.game().menu && s.game().screen.is_none());
            Ok(())
        };
        assert_eq!(run(), Ok(()));
    }

    /// Landfalls are alternate starts in the current atlas, not a draw
    /// from the single-family picker. Returning keeps this exact visit.
    #[test]
    fn landfalls_move_the_launch_not_the_world() -> Result<(), String> {
        let mut s = on_the_title()?;
        click(&mut s, Act::Go(Screen::Fractals))?;
        click(&mut s, Act::NewWorld(Some(BiomeKit::Atlas)))?;
        let seed = s.game().seed;
        let world = s.game().run.world.clone();
        let first = s.game().deck.ok_or("no opening")?;
        for coast in world_cpu::Coast::ALL.into_iter().rev() {
            click(&mut s, Act::Go(Screen::Landfalls))?;
            click(&mut s, Act::Land(coast))?;
            let g = s.game();
            assert_eq!(g.seed, seed);
            assert!(Arc::ptr_eq(&world, &g.run.world));
            assert_eq!(g.screen, Some(Screen::Title));
            assert_eq!(g.run.hook, crate::hook::Hook::Stowed);
            let pos = g.deck.ok_or("no berth")?.pos;
            let place = g.visit.as_ref().ok_or("no visit")?;
            assert!(place.world(pos).distance(coast.berth(place.map())?) < 3.);
            assert_eq!(place.locality(pos).coast, coast);
        }
        assert!(s.game().run.pos().distance(first.pos) < 0.05);
        Ok(())
    }

    #[test]
    fn changing_landscapes_from_pause_leaves_zoom_behind() -> Result<(), String> {
        let mut s = on_the_title()?;
        click(&mut s, Act::Start)?;
        for command in [
            "key down ShiftLeft",
            "frames 16",
            "key tap Escape",
            "frames 2",
            "key up ShiftLeft",
        ] {
            s.command(command, &|| false)?;
        }
        assert!(s.game().zoom > 0.9);
        click(&mut s, Act::Go(Screen::Fractals))?;
        click(&mut s, Act::Go(Screen::Practice))?;
        click(
            &mut s,
            Act::NewWorld(Some(world_gen::content::BiomeKit::Silk)),
        )?;
        assert!(
            s.game().zoom < 0.01,
            "new landscape inherited the previous view"
        );
        assert!(s.game().reach.0.is_none());
        Ok(())
    }

    #[test]
    fn relaunch_returns_to_the_same_deck_without_a_hook() -> Result<(), String> {
        let mut s = on_the_title()?;
        let deck = s.game().deck.ok_or("no launch deck")?;
        let seed = s.game().seed;
        click(&mut s, Act::Start)?;
        for cmd in ["key down KeyW", "frames 30", "mouse tap left", "frames 2"] {
            s.command(cmd, &|| false)?;
        }
        assert!(s.game().run.pos().distance(deck.pos) > 0.1);
        s.command("key tap KeyR", &|| false)?;
        s.command("frames 1", &|| false)?;
        let a = s.game();
        assert_eq!(a.seed, seed);
        assert!(
            a.loading && !a.status().contains("play"),
            "wait play matched while relaunching"
        );
        assert!(a.run.pos().distance(deck.pos) < 0.01);
        assert_eq!(a.run.hook, crate::hook::Hook::Stowed);
        Ok(())
    }

    #[test]
    fn fresh_visits_choose_only_fractals_and_practice_is_explicit() -> Result<(), String> {
        let mut s = on_the_title()?;
        assert_eq!(
            s.game().visit.as_ref().and_then(|v| v.map().chosen.kit),
            Some(BiomeKit::Planets)
        );
        for kit in BiomeKit::FRACTALS
            .into_iter()
            .chain(crate::menu::PRACTICE)
            .map(Some)
            .chain([None])
        {
            click(&mut s, Act::Go(Screen::Fractals))?;
            if kit.is_some_and(|k| !k.is_fractal()) {
                click(&mut s, Act::Go(Screen::Practice))?;
            }
            click(&mut s, Act::NewWorld(kit))?;
            let g = s.game();
            assert_eq!(g.screen, Some(Screen::Title));
            let map = g.visit.as_ref().ok_or("no visit")?.map();
            let selected = map.chosen.kit.ok_or("mixed field in a ride")?;
            assert_eq!(selected.is_fractal(), kit.is_none_or(BiomeKit::is_fractal));
            if let Some(wanted) = kit {
                assert_eq!(wanted, selected);
            } else {
                assert!(BiomeKit::SINGLES.contains(&selected));
            }
            if let Some(kit) = kit {
                let view = g.seen.as_ref().ok_or("no view")?;
                assert!(view.regions.iter().flatten().all(|r| r.kit == kit));
            }
        }
        Ok(())
    }

    #[test]
    fn choosing_a_movement_preset_changes_the_hop() -> Result<(), String> {
        let mut s = on_the_title()?;
        let before = crate::body::flat_hop_ticks(&s.game().run.cv);
        click(&mut s, Act::Go(Screen::Movement))?;
        click(&mut s, Act::Preset(5))?;
        let after = crate::body::flat_hop_ticks(&s.game().run.cv);
        assert!(after > before, "the beginner hop should last longer");
        Ok(())
    }

    /// The world has no edge: a player 20 km from where the world was
    /// entered is drawn from a view whose table holds the region they are
    /// in. (The view was made once, at the start, and its table ended 9
    /// to 13 km out: past it the far world was air.)
    #[test]
    fn the_view_of_the_world_follows_the_player() -> Result<(), String> {
        let mut app = App::new(None).unseen();
        app.enter_world(None)?;
        let far = glam::Vec3::new(20_000.0, 0.0, 6_000.0);
        app.run.put_at(far, 0.0);
        let mut followed = false;
        for _ in 0..3000 {
            app.follow_view();
            if let (Some(v), Some(seen)) = (&app.visit, &app.seen) {
                let at = v.world(app.run.pos());
                let region = v.map().region_at(at);
                if at.distance(seen.origin) < 4000.0 && seen.table.holds(seen.least, region.id) {
                    followed = true;
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(followed, "the view stayed where the world was entered");
        Ok(())
    }

    /// What is kept between runs comes back: the aim, the view, the preset,
    /// and the surf choice, in either surf mode.
    #[test]
    fn preferences_come_back_as_they_were_kept() -> Result<(), String> {
        for surf_everything in [false, true] {
            let mut kept = App::new(None).unseen();
            kept.look_set.sensitivity = 0.123;
            kept.view = 97.0;
            kept.run.set_convars(crate::body::Convars {
                surf_everything,
                ..crate::body::Convars::kz()
            });
            let mut next = App::new(None).unseen();
            next.read_prefs(&kept.prefs_text());
            assert_eq!(next.look_set.sensitivity, 0.123);
            assert_eq!(next.view, 97.0);
            assert_eq!(next.run.cv, kept.run.cv);
        }
        Ok(())
    }

    #[test]
    fn play_keeps_the_frame_clock_not_the_wall_clock() {
        let mut app = App::new(None);
        let t0 = Instant::now();
        for f in 0..10u32 {
            let elapsed = Duration::from_secs_f64(f64::from(f) / 60.0);
            assert_eq!(app.frame_ns(t0 + elapsed), elapsed.as_nanos() as u64);
        }
    }
}
