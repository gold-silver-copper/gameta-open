//! The game on the window's loop: input becomes what the walker wishes,
//! the walker steps at its fixed rate, and the frame is drawn from their
//! eyes.

use crate::country::Start;
use crate::render::{Renderer, View};
use crate::sky::Sky;
use crate::walk::{EYE, Walker, Wish};
use crate::world::{World, cell_of, cell_rect};
use glam::{Vec2, Vec3};
use gothic::stone::Light;
use gpu::{Gpu, Options, Paint, Painter, Rect, Surface, rgb, wgpu};
use window::winit::event::MouseButton;
use window::winit::keyboard::KeyCode;
use window::{Button, Capture, Ctx, Game, Input};

/// How open the eye gets under a roof (1 in the square).
const DARK: f32 = 2.0;

/// How open the eye is once it has got used to where it is (`night`: 0
/// by day, 1 in full night). In a building's room it is as open as it
/// gets, day or night, so a room at night is darker than by day, lit by
/// its flames; in the street (under a tree as in the open) it opens
/// further at night, for the moon.
pub fn exposure(indoors: bool, night: f32) -> f32 {
    if indoors { DARK } else { 1.0 + 0.8 * night }
}
/// The menu's colours, from the palette (LOOK.md): ink, gold, pale stone, mid stone.
const INK: u32 = 0x0b0a14;
const GOLD: u32 = 0xe9ac5a;
const PALE: u32 = 0xd2cfe0;
const DIM: u32 = 0x848197;
/// The hour the walk begins at: the sun low in the west, through the glass.
const FIRST_HOUR: f32 = 17.2;

struct Gfx {
    gpu: Gpu,
    surface: Surface,
    painter: Painter,
    renderer: Renderer,
}

/// What frames and steps cost, ms, since the town began (the last
/// quarter of an hour of it), and what bringing the town in cost.
#[derive(Default)]
struct Times {
    /// From each frame's start to the next one's, and when the last began.
    whole: Vec<f32>,
    began: Option<std::time::Instant>,
    /// Drawing a frame, here and on the GPU; a walker's step.
    cpu: Vec<f32>,
    gpu: Vec<f32>,
    steps: Vec<f32>,
    /// The most bytes of new parts sent to the GPU in one frame.
    sent: usize,
    /// How often the light's maps were drawn again, and the longest that took here (not on the GPU).
    lit: usize,
    lighting: f32,
    /// The whole of each frame in which they were drawn again, and whether this one is such a frame.
    relit: Vec<f32>,
    relighting: bool,
    /// What this frame did before drawing, and the same of the longest frame so far.
    now: Did,
    worst: (f32, usize, Did),
    /// Steps not taken because what is round the walker was not there
    /// and drawn yet: those the walker wished to move in (they were
    /// held), and those they stood still in anyway (a town's first moments).
    waited: usize,
    stood: usize,
    /// Ms spent answering status lines since the last frame began.
    asked: std::cell::Cell<f32>,
}

/// What a frame did, ms, every phase of it from its start to the next
/// one's: in the frame, bringing the town along, the music and the rest;
/// the walker's steps; drawing: the image to draw into, the scene (of
/// which the light), what is painted over it, sending it to the GPU and
/// showing it; and the window loop's own time round all of it (`outside`:
/// the whole less every part). Then the parts that came and went.
#[derive(Default, Clone, Copy, Debug)]
struct Did {
    bring: f32,
    music: f32,
    frame: f32,
    steps: f32,
    acquire: f32,
    draw: f32,
    light: f32,
    paint: f32,
    submit: f32,
    present: f32,
    outside: f32,
    status: f32,
    came: usize,
    went: usize,
    relit: bool,
}

impl Did {
    /// The game's own calls: the frame, the steps, the drawing.
    fn inside(&self) -> f32 {
        self.frame + self.steps + self.acquire + self.draw + self.paint + self.submit + self.present
    }
}

impl std::fmt::Display for Did {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "frame {:.2} (bring {:.2} music {:.2}) steps {:.2} acquire {:.2} draw {:.2} (light {:.2}) \
             paint {:.2} submit {:.2} present {:.2} outside {:.2} (status lines {:.2}, not counted) came {} went {} relit {}",
            self.frame,
            self.bring,
            self.music,
            self.steps,
            self.acquire,
            self.draw,
            self.light,
            self.paint,
            self.submit,
            self.present,
            self.outside,
            self.status,
            self.came,
            self.went,
            self.relit,
        )
    }
}

/// Milliseconds since `t`.
fn ms_since(t: std::time::Instant) -> f32 {
    t.elapsed().as_secs_f32() * 1000.0
}

/// The middle, the 95th and 99th hundredths and the most of `v`, but for its first `skip`.
fn summary(v: &[f32], skip: usize) -> [f32; 4] {
    let mut s = v.get(skip..).unwrap_or(&[]).to_vec();
    s.sort_by(f32::total_cmp);
    let at = |q: f32| {
        s.get(((s.len() as f32 - 1.0) * q).round() as usize)
            .copied()
            .unwrap_or(0.0)
    };
    [at(0.5), at(0.95), at(0.99), at(1.0)]
}

/// The light's maps and lamps cover a box this far each way from the middle of the walker's cell.
const LIT: f32 = 224.0;

pub struct Cathedra {
    world: World,
    walker: Walker,
    /// The free-fly camera (F10, as in every game): the town is brought
    /// round it and the walker waits while it flies.
    fly: view::Flyer,
    gfx: Option<Gfx>,
    time: f32,
    paused: bool,
    stats: bool,
    times: Times,
    cursor: Option<(f32, f32)>,
    exposure: f32,
    /// The eye's height, eased so steps and landings don't jolt it.
    eye: f32,
    /// What the keys and sticks ask of the walker, kept from the frame for its steps.
    jump: bool,
    /// Set down by `--at` and not yet moved: held where they are, even in the air.
    held: bool,
    /// Set down: where the world starts has come (or `--at` said where).
    placed: bool,
    /// The music, and whether it is heard (None: there is none).
    music: Option<crate::music::Music>,
    audible: Option<bool>,
    /// The cell the light's maps were last drawn round, and the seconds since.
    lit: Option<(i32, i32)>,
    since_lit: f32,
    /// The hour, and with it the sun and the moon.
    sky: Sky,
    /// The nameplate: where the walker is, if that has a name, and the
    /// seconds since they came there.
    plate: Option<(Plate, f32)>,
}

/// What the nameplate says: a room by the name its building gives it, or
/// a landmark of the country by its kind's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plate {
    Room(&'static str),
    Landmark(&'static str),
}

impl Plate {
    /// The plate for a walker whose eye is at `eye`: the room they are in;
    /// else, out in the country, the landmark whose lot they stand on.
    /// None in the open country and in a town's streets.
    fn at(world: &World, eye: Vec3) -> Option<Plate> {
        if let Some(name) = world.room_name(eye) {
            return Some(Plate::Room(name));
        }
        let stand = world.lot(Vec2::new(eye.x, eye.z))?.stand;
        (!stand.of.settled() && crate::kinds::Kind::COUNTRY.contains(&stand.kind))
            .then(|| Plate::Landmark(stand.kind.name()))
    }

    /// Its one line.
    fn said(self) -> String {
        match self {
            Plate::Room(name) => name.to_string(),
            Plate::Landmark(name) => format!("the {name}"),
        }
    }

    /// Its colour, `since` seconds after the walker came there: pale at
    /// first, then dim (one step: LOOK.md has no fades).
    fn colour(since: f32) -> u32 {
        if since < PLATE_FRESH { PALE } else { DIM }
    }
}

/// How long a nameplate is pale before it dims, seconds.
const PLATE_FRESH: f32 = 3.0;

/// How wide `text` is with `gap` more between its letters: its ink,
/// without the column of space after its last letter.
fn spaced_width(paint: &Paint, text: &str, gap: f32) -> f32 {
    paint.text_width(text) + gap * text.chars().count().saturating_sub(1) as f32 - paint.dot
}

/// Dots a capital letter stands tall (the font's lines leave room under them for tails).
const CAPITAL: f32 = 7.0;

/// `text` with `gap` more between its letters.
fn spaced(paint: &mut Paint, x: f32, y: f32, text: &str, gap: f32, colour: gpu::Color) {
    let mut at = x;
    let mut buf = [0u8; 4];
    for c in text.chars() {
        at = paint.text(at, y, c.encode_utf8(&mut buf), colour) + gap;
    }
}

const HELP: [&str; 3] = [
    "W A S D OR ARROWS WALK   MOUSE LOOKS",
    "SHIFT RUNS   SPACE JUMPS   ESC HERE",
    "F3 SHOWS THE FRAME'S TIMES",
];

/// The pause sheet, laid out on the small picture's grid: its panel, its
/// three buttons, and a cell to click for each hour of the day.
struct Sheet {
    panel: Rect,
    buttons: [(Rect, &'static str); 3],
    hours: [Rect; 24],
}

impl Sheet {
    fn new(size: [u32; 2]) -> Sheet {
        let d = Renderer::dot(size);
        // The middle of the screen, on the grid; then everything in dots from the panel's corner.
        let [cx, cy] = size.map(|v| (v as f32 / d / 2.0).floor());
        let (x0, y0) = (cx - 112.0, cy - 104.0);
        let at =
            |x: f32, y: f32, w: f32, h: f32| Rect::new((x0 + x) * d, (y0 + y) * d, w * d, h * d);
        let button = |i: f32| at(42.0, 52.0 + i * 24.0, 140.0, 19.0);
        Sheet {
            panel: at(0.0, 0.0, 224.0, 208.0),
            buttons: [
                (button(0.0), "WALK ON"),
                (button(1.0), "NEW TOWN"),
                (button(2.0), "QUIT"),
            ],
            hours: std::array::from_fn(|h| at(16.0 + h as f32 * 8.0, 142.0, 8.0, 12.0)),
        }
    }
}

impl Cathedra {
    /// The town of `seed`; `at`: where to stand instead of on the square
    /// (x, y, z, then degrees turned and tilted).
    /// `from`: where the walk starts otherwise (before the cathedral, a
    /// castle's gate or a ruin).
    pub fn new(seed: u32, at: Option<[f32; 5]>, hour: Option<f32>, from: Start) -> Cathedra {
        Cathedra::at_hour(seed, at, Sky::new(hour.unwrap_or(FIRST_HOUR)), from)
    }

    /// Begun on the pause sheet, which shows the keys, or walking.
    pub fn on_the_sheet(mut self, paused: bool) -> Cathedra {
        self.paused = paused;
        self
    }

    /// The length of a day, minutes (0: the hour stands still).
    pub fn with_day(mut self, minutes: f32) -> Cathedra {
        self.sky.day = minutes;
        self
    }

    fn at_hour(seed: u32, at: Option<[f32; 5]>, sky: Sky, from: Start) -> Cathedra {
        Cathedra::on(World::new(seed, from), at, sky)
    }

    /// The walker set down in `world` (where it starts, once that has
    /// come: until then nothing is brought and the walker stands still).
    fn on(world: World, at: Option<[f32; 5]>, sky: Sky) -> Cathedra {
        let mut walker = Walker::new(Vec3::ZERO, 0.0);
        if let Some([x, y, z, yaw, pitch]) = at {
            walker = Walker::new(Vec3::new(x, y, z), yaw.to_radians());
            walker.pitch = pitch.to_radians();
        }
        let mut game = Cathedra {
            placed: at.is_some(),
            eye: walker.pos().y,
            world,
            walker,
            gfx: None,
            time: 0.0,
            paused: false,
            fly: view::Flyer::default(),
            stats: false,
            times: Times::default(),
            cursor: None,
            exposure: 1.0,
            jump: false,
            held: at.is_some(),
            music: None,
            audible: None,
            lit: None,
            since_lit: 0.0,
            sky,
            plate: None,
        };
        game.set_down();
        game
    }

    /// Sets the walker down where the world starts, once that has come:
    /// before the church's front, looking up at it (or as the start
    /// asked for looks: `Country::start_from`). Whether they are.
    fn set_down(&mut self) -> bool {
        if !self.placed
            && let Some((pos, yaw, pitch)) = self.world.started()
        {
            self.walker = Walker::new(pos, yaw);
            self.walker.pitch = pitch;
            self.eye = pos.y;
            self.placed = true;
        }
        self.placed
    }

    /// With its music and footsteps: heard (`audible`), or played in silence.
    pub fn with_music(mut self, audible: bool) -> Cathedra {
        self.audible = Some(audible);
        self.start_music();
        self
    }

    /// The music of this town from its beginning, if there is to be music.
    fn start_music(&mut self) {
        // (The old town's music stops before the new one's starts.)
        self.music = None;
        if let Some(audible) = self.audible {
            let at = crate::music::place(&self.world, self.walker.pos());
            let seed = u64::from(self.world.seed);
            self.music = Some(crate::music::Music::start(audible, seed, at));
        }
    }

    /// Another town: the walker set down in its square as it rises round
    /// them, with that town's own music.
    fn new_town(&mut self) {
        let seed = self.world.next_seed();
        let fresh = Cathedra::at_hour(seed, None, self.sky, Start::default());
        self.world = fresh.world;
        self.walker = fresh.walker;
        self.eye = fresh.eye;
        self.placed = fresh.placed;
        self.times = Times::default();
        self.lit = None;
        if let Some(g) = &mut self.gfx {
            g.renderer.clear(&g.gpu);
        }
        self.start_music();
    }

    /// Brings the town along with the walker: takes what the workers have
    /// raised, hands what came and went to the renderer, sends the next
    /// slice of it to the GPU, and has the light's maps drawn again when
    /// what they show has changed.
    fn bring(&mut self, dt: f32) {
        // (Nothing is asked for round the walker before they are set down.)
        if !self.set_down() {
            return;
        }
        self.world
            .follow(self.fly.eye().map_or(self.walker.pos(), |e| e.pos));
        let Some(g) = &mut self.gfx else {
            // Nobody draws: nothing waits to be drawn.
            self.world.fresh.clear();
            self.world.gone.clear();
            self.world.all_drawn();
            return;
        };
        self.times.now.went = self.world.gone.len();
        self.times.now.came = self.world.fresh.len();
        for key in self.world.gone.drain(..) {
            g.renderer.remove(key);
        }
        for (key, drawn) in self.world.fresh.drain(..) {
            // (A cell without buildings has an inside with nothing in it.)
            if !drawn.indices.is_empty() {
                g.renderer.add(&g.gpu, key, drawn);
            }
        }
        let eye = self.walker.pos() + Vec3::Y * EYE;
        if g.renderer.uploading() > 0 {
            let (whole, sent) = g.renderer.upload(&g.gpu, self.world.rank(eye));
            for key in whole {
                self.world.drawn(key);
            }
            self.times.sent = self.times.sent.max(sent);
        }
        // The light follows: its box is round the walker's cell, and is
        // drawn again when the walker changes cell or parts in it came or
        // went (not for each part of a burst: when the burst is over, or
        // half a second on).
        self.since_lit += dt;
        let cell = cell_of(Vec2::new(eye.x, eye.z));
        let moved = self.lit != Some(cell);
        let settled = g.renderer.uploading() == 0 || self.since_lit > 0.5;
        if (moved || g.renderer.stale) && settled {
            let started = std::time::Instant::now();
            let mid = cell_rect(cell.0, cell.1).centre();
            // (From under the lowest thing there: the land falls and rises.)
            let lo = Vec3::new(mid.x - LIT, self.world.low() - 1.0, mid.y - LIT);
            let hi = Vec3::new(mid.x + LIT, self.world.top() + 2.0, mid.y + LIT);
            // The lamps nearest the walker (the grid holds 255).
            let mut lights: Vec<Light> = self
                .world
                .lights()
                .filter(|l| l.pos.cmpge(lo).all() && l.pos.cmple(hi).all())
                .copied()
                .collect();
            // Those of the building the walker stands in come first,
            // then the nearest (the light keeps 255).
            let here = Vec2::new(eye.x, eye.z);
            let lot = self.world.lot(here).map(|s| s.stand);
            let rank = |l: &Light| {
                let within = lot.is_some_and(|s| s.holds(Vec2::new(l.pos.x, l.pos.z), 0.0));
                (!within, l.pos.distance(eye))
            };
            lights.sort_by(|a, b| {
                let (a, b) = (rank(a), rank(b));
                a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
            });
            // (The probes from a little under the walker's feet up.)
            let foot = eye.y - EYE - 16.0;
            g.renderer.region_changed(&g.gpu, lo, hi, foot, &lights);
            self.lit = Some(cell);
            self.since_lit = 0.0;
            self.times.lit += 1;
            self.times.relighting = true;
            self.times.lighting = self.times.lighting.max(ms_since(started));
        }
    }

    /// The frame's own work (`Game::frame` times it).
    fn framed(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        self.time += dt;
        // From one frame's start to the next: the whole of a frame.
        let now = std::time::Instant::now();
        if let Some(before) = self.times.began.replace(now) {
            // (A script's status lines are answered between frames: not
            // the frame's, they are named apart.)
            self.times.now.status = self.times.asked.take();
            let ms = (now - before).as_secs_f32() * 1000.0 - self.times.now.status;
            self.times.whole.push(ms);
            self.times.now.outside = ms - self.times.now.inside();
            if std::mem::take(&mut self.times.relighting) && self.times.whole.len() > 60 {
                self.times.relit.push(ms);
            }
            if self.times.whole.len() > 60 && ms > self.times.worst.0 {
                self.times.worst = (ms, self.times.whole.len(), self.times.now);
            }
        }
        self.times.now = Did::default();
        self.bring(dt);
        self.times.now.bring = ms_since(now);
        self.times.now.relit = self.times.relighting;
        let music = std::time::Instant::now();
        if let Some(m) = &mut self.music {
            let at = crate::music::place(&self.world, self.walker.pos());
            m.frame(at, self.paused, dt);
            if self.walker.grounded() && !self.paused {
                m.step(self.walker.stride(), crate::music::Surface::under(at));
            }
        }
        self.times.now.music = ms_since(music);
        self.cursor = input.cursor.map(|[x, y]| (x, y));
        if input.take(Button::Key(KeyCode::Escape)) {
            self.paused = !self.paused;
        }
        if input.take(Button::Key(KeyCode::F3)) {
            self.stats = !self.stats;
        }
        ctx.capture(if self.paused {
            Capture::Off
        } else {
            Capture::Locked
        });
        if self.paused {
            if input.take(Button::Mouse(MouseButton::Left)) {
                let at = self.cursor;
                let sheet = Sheet::new(ctx.size());
                let [(on, _), (fresh, _), (quit, _)] = sheet.buttons;
                let hour = |r: &Rect| at.is_some_and(|p| r.contains(p));
                if let Some(hour) = sheet.hours.iter().position(hour) {
                    self.sky.set(hour as f32);
                }
                if at.is_some_and(|p| on.contains(p)) {
                    self.paused = false;
                } else if at.is_some_and(|p| fresh.contains(p)) {
                    self.new_town();
                    self.paused = false;
                } else if at.is_some_and(|p| quit.contains(p)) {
                    ctx.exit();
                }
            }
            return;
        }
        self.sky.pass(dt);
        // The nameplate: where the walker is now, and for how long.
        let here = Plate::at(&self.world, self.walker.pos() + Vec3::Y * EYE);
        self.plate = here.map(|now| match self.plate {
            Some((was, since)) if was == now => (now, since + dt),
            _ => (now, 0.0),
        });
        let mut fly = self.fly;
        let from = self.view(1.0);
        let land = &self.world.country.land;
        let flying = fly
            .frame(input, &view::Look::default(), from.eye, dt, |x, z| {
                land.height(x, z)
            })
            .is_some();
        self.fly = fly;
        if flying {
            return;
        }
        let turn = view::Look::default().turn(input);
        self.walker.look(turn.x, turn.y);
        for pad in input.pads.clone() {
            self.walker
                .look(pad.right[0] * 2.6 * dt, pad.right[1] * 1.8 * dt);
            if input.take(Button::Pad(pad.id, window::gilrs::Button::South)) {
                self.jump = true;
            }
        }
        if input.take(Button::Key(KeyCode::Space)) {
            self.jump = true;
        }
        // The eye opens in the dark and narrows in the light, over a second or two.
        let eye = self.walker.pos() + Vec3::Y * EYE;
        // Indoors is in a room a building names: a tree's crown or an
        // arch overhead in the square is no roof.
        let want = exposure(self.world.room(eye).is_some(), self.sky.lights().night);
        let rate = if want > self.exposure { 0.9 } else { 2.2 };
        self.exposure += (want - self.exposure) * (1.0 - (-dt * rate).exp());
    }

    fn wish(&self, input: &Input) -> Wish {
        let mut go = Vec2::new(
            input.axis(KeyCode::KeyD, KeyCode::KeyA)
                + input.axis(KeyCode::ArrowRight, KeyCode::ArrowLeft),
            input.axis(KeyCode::KeyW, KeyCode::KeyS)
                + input.axis(KeyCode::ArrowUp, KeyCode::ArrowDown),
        );
        let mut run = input.key(KeyCode::ShiftLeft) || input.key(KeyCode::ShiftRight);
        for pad in &input.pads {
            go += Vec2::from(pad.left);
            run |= pad.triggers[1] > 0.5;
        }
        Wish {
            go: go.clamp_length_max(1.0),
            run,
            jump: self.jump,
        }
    }

    /// A step of the walk, `wish` being what the walker wants; none
    /// while the walk is paused, the walker held by `--at`, or what they
    /// could touch not there yet.
    fn advance(&mut self, wish: &Wish, dt: f32) {
        // Until a step is taken the walker stands where they are: the
        // frames between show one place, not the last step over again.
        self.walker.on.before = self.walker.on.pos;
        if self.paused {
            return;
        }
        let started = std::time::Instant::now();
        self.jump = false;
        self.held &= wish.go == Vec2::ZERO && !wish.jump;
        if self.held {
            return;
        }
        // No step while what the walker could touch is not there yet
        // (the first moments of a town): they stand where they are.
        if !self.world.ready(self.walker.pos()) {
            if wish.go != Vec2::ZERO || wish.jump {
                self.times.waited += 1;
            } else {
                self.times.stood += 1;
            }
            return;
        }
        self.walker.step(&self.world.solid, wish);
        // Fallen out of the world (it should not happen): back to the square.
        if self.walker.pos().y < -30.0
            && let Some((pos, yaw, _)) = self.world.start()
        {
            self.walker = Walker::new(pos, yaw);
        }
        self.eye += (self.walker.pos().y - self.eye) * (1.0 - (-dt * 18.0).exp());
        self.times.steps.push(ms_since(started));
    }

    /// The eye this frame, `blend` of the way from the last step to the next.
    fn view(&self, blend: f32) -> View {
        let lights = self.sky.lights();
        let w = &self.walker;
        // (Not `lerp`: `a * (1 - t) + b * t` is a float step off `a` when the
        // walker has not moved, and the eye would shake under the pause sheet.)
        let feet = w.before() + (w.pos() - w.before()) * blend;
        // The head rises and falls a little with each stride.
        let bob = (w.stride() * 2.1).sin().abs() * 0.035;
        View {
            eye: self
                .fly
                .eye()
                .unwrap_or_else(|| w.eye(Vec3::new(feet.x, self.eye + EYE + bob, feet.z))),
            fov: 68f32.to_radians(),
            time: self.time,
            exposure: self.exposure,
            sky: lights,
            skyline: self.world.skyline(),
            atmosphere: Default::default(),
        }
    }
}

/// The two lines of numbers F3 shows: what a frame costs here, on the
/// GPU and a step (the middle and the 95th hundredth, ms), then the
/// triangles drawn, the parts there, asked for and on their way to the GPU.
fn stat_lines(
    [cpu, gpu, step]: [[f32; 4]; 3],
    triangles: u32,
    [there, asked, sending]: [usize; 3],
) -> Vec<String> {
    vec![
        format!(
            "CPU {:.1}/{:.1} MS  GPU {:.1}/{:.1} MS  STEP {:.3} MS",
            cpu[0], cpu[1], gpu[0], gpu[1], step[0]
        ),
        format!("{triangles} TRIS  {there} PARTS  {asked} ASKED  {sending} SENDING"),
    ]
}

/// What is drawn over the picture of a screen of `size`, on the small
/// picture's grid: the pause sheet when `hour` is given (the hour it
/// is), else the nameplate `plate` (its line and its colour) in the top
/// left corner, and the lines of `stats`. Three sheets: the small
/// letters, the title's, the buttons'. `screen`: what is cut to (the
/// screen).
fn overlay(
    size: [u32; 2],
    screen: Rect,
    hour: Option<usize>,
    cursor: Option<(f32, f32)>,
    plate: Option<(&str, u32)>,
    stats: &[String],
) -> [Paint; 3] {
    let dot = Renderer::dot(size);
    let mut paint = Paint::new(screen, dot);
    let mut title = Paint::new(screen, dot * 4.0);
    let mut labels = Paint::new(screen, dot * 2.0);
    if let Some(now) = hour {
        // LOOK.md: a small ink panel with a one-dot gold border, in the
        // middle of the stopped picture.
        let sheet = Sheet::new(size);
        let p = sheet.panel;
        paint.rect(p, rgb(INK));
        paint.outline(p, dot, rgb(GOLD));
        let centred = |paint: &Paint, text: &str, gap: f32| {
            p.x + ((p.w - spaced_width(paint, text, gap)) * 0.5 / dot).floor() * dot
        };
        let name = "CATHEDRA";
        let gap = dot * 4.0;
        let x = centred(&title, name, gap);
        spaced(&mut title, x, p.y + 10.0 * dot, name, gap, rgb(PALE));
        for (r, label) in sheet.buttons {
            let over = cursor.is_some_and(|p| r.contains(p));
            if over {
                paint.rect(r, rgb(GOLD));
            } else {
                paint.outline(r, dot, rgb(GOLD));
            }
            let gap = dot * 2.0;
            let lx = centred(&labels, label, gap);
            // Capitals in the middle of the button (a line's ink begins a dot under its top).
            let ly = r.y + ((r.h - CAPITAL * labels.dot) * 0.5 / dot).floor() * dot - labels.dot;
            let ink = rgb(if over { INK } else { PALE });
            spaced(&mut labels, lx, ly, label, gap, ink);
        }
        // The hours: a cell each, night's dark and day's pale, the one it is now gold.
        let line = format!("THE HOUR IS {now}. CLICK ONE:");
        let x = centred(&paint, &line, 0.0);
        paint.text(x, p.y + 128.0 * dot, &line, rgb(DIM));
        for (hour, r) in sheet.hours.into_iter().enumerate() {
            let over = cursor.is_some_and(|p| r.contains(p));
            let night = Sky::new(hour as f32 + 0.5).lights().night;
            let colour = if hour == now || over {
                GOLD
            } else if night > 0.5 {
                0x2f2c3f
            } else {
                DIM
            };
            paint.rect(r.shrink(dot), rgb(colour));
        }
        for (i, line) in HELP.iter().enumerate() {
            let x = centred(&paint, line, 0.0);
            let y = p.y + (166.0 + i as f32 * 12.0) * dot;
            paint.text(x, y, line, rgb(DIM));
        }
    }
    // The nameplate, while walking: one line in the top left corner, a
    // margin of four dots round it. Whole or not at all: a name too long
    // for a narrow screen, or a line too tall for a low one, is left out,
    // never cut.
    if let (None, Some((text, colour))) = (hour, plate) {
        let margin = dot * 4.0;
        let [w, h] = size.map(|v| v as f32);
        if margin + paint.text_width(text) <= w - margin
            && margin + paint.line_height() <= h - margin
        {
            paint.text(margin, margin, text, rgb(colour));
        }
    }
    // The numbers, in the bottom left corner.
    let [_, h] = size.map(|v| v as f32);
    let top = h - paint.line_height() * stats.len() as f32 - dot * 2.0;
    for (i, line) in stats.iter().enumerate() {
        let y = top + paint.line_height() * i as f32;
        paint.text(dot * 4.0, y, line, rgb(PALE));
    }
    [paint, title, labels]
}

impl Game for Cathedra {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        let (gpu, surface) = Surface::open(
            ctx,
            &Options {
                label: "cathedra",
                optional_features: wgpu::Features::TIMESTAMP_QUERY
                    | wgpu::Features::RG11B10UFLOAT_RENDERABLE,
                ..Options::default()
            },
        )?;
        // What this machine's GPU offers (the lighting asks for none of it:
        // light.rs), for the record.
        eprintln!(
            "cathedra: gpu offers: ray query {}, features {:?}",
            gpu.offers.contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY),
            gpu.offers
        );
        eprintln!(
            "cathedra: gpu limits: texture 2d {}, 3d {}, array layers {}, uniform buffer {}, bind groups {}, sampled textures a stage {}, compute workgroups a dimension {}",
            gpu.offered.max_texture_dimension_2d,
            gpu.offered.max_texture_dimension_3d,
            gpu.offered.max_texture_array_layers,
            gpu.offered.max_uniform_buffer_binding_size,
            gpu.offered.max_bind_groups,
            gpu.offered.max_sampled_textures_per_shader_stage,
            gpu.offered.max_compute_workgroups_per_dimension,
        );
        eprintln!("cathedra: {} ({:?})", gpu.adapter.name, gpu.adapter.backend);
        let painter = Painter::new(&gpu.device, surface.format());
        let renderer = Renderer::new(&gpu, surface.format())?;
        gpu.check()?;
        self.gfx = Some(Gfx {
            gpu,
            surface,
            painter,
            renderer,
        });
        Ok(())
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        if let Some(g) = &mut self.gfx
            && let Err(e) = g.surface.resize(&g.gpu, size)
        {
            eprintln!("cathedra: {e}");
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        let started = std::time::Instant::now();
        self.framed(ctx, input, dt);
        self.times.now.frame = ms_since(started);
    }

    fn step(&mut self, _ctx: &mut Ctx, input: &mut Input, dt: f32) {
        if self.fly.eye().is_some() {
            return;
        }
        let started = std::time::Instant::now();
        let wish = self.wish(input);
        self.advance(&wish, dt);
        self.times.now.steps += ms_since(started);
    }

    fn render(&mut self, ctx: &mut Ctx, blend: f32) -> Result<(), String> {
        let started = std::time::Instant::now();
        let view = self.view(blend);
        let Some(g) = &mut self.gfx else {
            return Ok(());
        };
        let Some(frame) = g.surface.frame(&g.gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        self.times.now.acquire = ms_since(started);
        let drawing = std::time::Instant::now();
        let size = g.surface.size();
        let mut encoder = g.gpu.device.create_command_encoder(&Default::default());
        g.renderer
            .draw(&g.gpu, &mut encoder, &frame.view, size, &view);
        self.times.now.draw = ms_since(drawing);
        self.times.now.light = g.renderer.light_ms;
        let painting = std::time::Instant::now();

        // Over the picture, on the small picture's grid: the pause sheet, the numbers.
        let [w, h] = size.map(|v| v as f32);
        let stats = if self.stats {
            // The last ten seconds or so.
            let late = |v: &[f32]| summary(v, v.len().saturating_sub(600));
            let (there, asked) = self.world.counts();
            stat_lines(
                [&self.times.cpu, &self.times.gpu, &self.times.steps].map(|v| late(v)),
                g.renderer.triangles,
                [there, asked, g.renderer.uploading()],
            )
        } else {
            Vec::new()
        };
        let plate = self
            .plate
            .filter(|_| self.fly.eye().is_none())
            .map(|(plate, since)| (plate.said(), Plate::colour(since)));
        let [paint, title, labels] = overlay(
            size,
            Rect::new(0.0, 0.0, w, h),
            self.paused.then_some(self.sky.hour.floor() as usize),
            self.cursor,
            plate
                .as_ref()
                .map(|(said, colour)| (said.as_str(), *colour)),
            &stats,
        );
        g.painter.draw(
            &g.gpu,
            &mut encoder,
            (&frame.view, size),
            None,
            &[&paint, &title, &labels],
        );
        self.times.now.paint = ms_since(painting);
        let submitting = std::time::Instant::now();
        g.renderer.submit(&g.gpu, encoder);
        self.times.now.submit = ms_since(submitting);
        self.times.cpu.push(ms_since(started));
        let presenting = std::time::Instant::now();
        frame.present(&g.gpu);
        self.times.now.present = ms_since(presenting);
        if let Some(ms) = g.renderer.gpu_ms() {
            self.times.gpu.push(ms);
        }
        for v in [
            &mut self.times.whole,
            &mut self.times.cpu,
            &mut self.times.gpu,
            &mut self.times.steps,
        ] {
            if v.len() > 110_000 {
                v.drain(..55_000);
            }
        }
        Ok(())
    }

    /// For a script: where the walker is and how much of the town is
    /// there, then what the frames and steps cost since the town began
    /// (but for its first second), and what bringing the town in cost.
    fn status(&self) -> String {
        let started = std::time::Instant::now();
        let w = &self.walker;
        let [f, c, g] = [&self.times.whole, &self.times.cpu, &self.times.gpu].map(|v| {
            let [p50, p95, p99, max] = summary(v, 60);
            format!("p50 {p50:.2} p95 {p95:.2} p99 {p99:.2} max {max:.2}")
        });
        let s = summary(&self.times.steps, 0);
        let (there, asked) = self.world.counts();
        let (drawn, uploading) = self
            .gfx
            .as_ref()
            .map_or((0, 0), |g| (g.renderer.triangles, g.renderer.uploading()));
        let t = &self.times;
        let relit = summary(&t.relit, 0);
        let light = self
            .gfx
            .as_ref()
            .map_or([0; 6], |g| g.renderer.light_behind());
        let (of, what) = self.world.standing(Vec2::new(w.pos().x, w.pos().z));
        let place = format!(
            "{} {what} {}",
            of.map_or("country", |p| p.name()),
            self.world
                .room(w.pos() + Vec3::Y * EYE)
                .map_or("-".into(), |r| format!("{r:?}")),
        );
        let line = format!(
            "seed {} hour {:.2} pos {:.2},{:.2},{:.2} yaw {:.0} pitch {:.0} grounded {} exposure {:.2} tris {drawn} | \
             at {place} | parts {there} interiors {} asked {asked} uploading {uploading} town_tris {} solid_tris {} solid_mb {:.1} | \
             frame_ms {f} n {} | cpu_ms {c} | gpu_ms {g} n {} | step_ms p50 {:.3} p95 {:.3} max {:.3} | \
             raised {} slowest_ms {:.1} | sent_max_bytes {} | lit {} lit_cpu_max_ms {:.2} lit_frame_ms p50 {:.2} max {:.2} | light flames_waiting {} probes_coming {} flames_dropped {} probes_baked {} bake_max_ms {} bake_tris {} | waited_steps {} stood_waiting_steps {} | worst_frame {:.2} n {} {}",
            self.world.seed,
            self.sky.hour,
            w.pos().x,
            w.pos().y,
            w.pos().z,
            w.yaw().to_degrees(),
            w.pitch.to_degrees(),
            w.grounded(),
            self.exposure,
            self.world.insides(),
            self.world.triangles(),
            self.world.solid.triangles(),
            self.world.solid.bytes() as f32 / (1 << 20) as f32,
            t.whole.len(),
            t.gpu.len(),
            s[0],
            s[1],
            s[3],
            self.world.raised,
            self.world.slowest,
            t.sent,
            t.lit,
            t.lighting,
            relit[0],
            relit[3],
            light[0],
            light[1],
            light[2],
            light[3],
            light[4],
            light[5],
            t.waited,
            t.stood,
            t.worst.0,
            t.worst.1,
            t.worst.2,
        );
        t.asked.set(t.asked.get() + ms_since(started));
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::country::Country;
    use crate::walk::DT;
    use crate::world::raise;
    use std::sync::Arc;

    /// The country the games here are in, worked out once for a test's.
    fn country() -> Arc<Country> {
        Arc::new(Country::new(1))
    }

    /// A game nobody draws, in a town with what the walker could touch
    /// at its start there, half a second into a walk across its square.
    fn walking(country: &Arc<Country>) -> Cathedra {
        let mut world = World::alone_in(country);
        let at = world.start().unwrap_or_default().0;
        world.follow(at);
        let needed: Vec<_> = world.needs(at).collect();
        for key in needed {
            world.take(raise(&world.country, key));
        }
        world.fresh.clear();
        world.all_drawn();
        let mut game = Cathedra::on(world, None, Sky::new(12.0));
        let ahead = Wish {
            go: Vec2::Y,
            ..Wish::default()
        };
        for _ in 0..60 {
            game.advance(&ahead, DT);
        }
        game
    }

    /// The eye over the frames between two steps.
    fn eyes(game: &Cathedra) -> [Vec3; 3] {
        [0.0, 0.4, 1.0].map(|blend| game.view(blend).eye.pos)
    }

    /// The picture stands still while no step is taken: under the pause
    /// sheet, and while the walker is held until what is round them is
    /// there, the eye is in one place whatever part of a step the frame
    /// falls on. (Walking, it moves from frame to frame.)
    #[test]
    fn the_eye_is_still_while_the_walk_is_paused_or_held() {
        let ahead = Wish {
            go: Vec2::Y,
            ..Wish::default()
        };
        let country = country();
        let mut game = walking(&country);
        let [a, _, b] = eyes(&game);
        assert!(a.distance(b) > 0.01, "the walker is not walking: {a} {b}");
        assert_eq!(game.times.waited, 0);
        game.paused = true;
        game.advance(&ahead, DT);
        let [a, b, c] = eyes(&game);
        assert!(a == b && b == c, "paused, the eye moves: {a} {b} {c}");

        // Held: the town round the walker has gone (another's parts have not come).
        let mut game = walking(&country);
        game.world = World::alone_in(&country);
        game.advance(&ahead, DT);
        assert_eq!((game.times.waited, game.times.stood), (1, 0));
        let [a, b, c] = eyes(&game);
        assert!(a == b && b == c, "held, the eye moves: {a} {b} {c}");
    }

    /// The steps counted as waited are those the walker was held in
    /// while they wished to move: walking or jumping. Standing while the
    /// town comes (its first moments, nobody at the keys) is counted apart.
    #[test]
    fn a_walker_is_held_only_when_they_wish_to_move() {
        let country = country();
        let mut game = Cathedra::on(World::alone_in(&country), None, Sky::new(12.0));
        let at = game.walker.pos();
        for _ in 0..50 {
            game.advance(&Wish::default(), DT);
        }
        assert_eq!((game.times.waited, game.times.stood), (0, 50));
        let ahead = Wish {
            go: Vec2::Y,
            ..Wish::default()
        };
        let jump = Wish {
            jump: true,
            ..Wish::default()
        };
        for wish in [ahead, jump, ahead] {
            game.advance(&wish, DT);
        }
        assert_eq!((game.times.waited, game.times.stood), (3, 50));
        assert_eq!(game.walker.pos(), at, "held, the walker moved");
        // With the town there nothing is counted, standing or walking.
        let mut game = walking(&country);
        game.advance(&Wish::default(), DT);
        assert_eq!((game.times.waited, game.times.stood), (0, 0));
    }

    /// Nothing of the land is worked out on the frame's thread (a cold
    /// tile costs more than a frame): a game begun, its walker set down
    /// and a second of steps walked, then NEW TOWN and the same
    /// again, asks the land and the country for nothing on that thread;
    /// the workers do it all.
    #[test]
    fn the_frame_never_works_out_the_land() {
        let before = crate::land::asked_here();
        let mut game = Cathedra::new(5, None, Some(12.0), Start::default());
        let ahead = Wish {
            go: Vec2::Y,
            run: true,
            jump: false,
        };
        for round in 0..2 {
            if round == 1 {
                game.new_town();
                game.times = Times::default();
            }
            let began = std::time::Instant::now();
            while game.times.steps.len() < crate::walk::RATE as usize {
                assert!(
                    began.elapsed().as_secs() < 240,
                    "round {round}: only {} steps in four minutes",
                    game.times.steps.len()
                );
                game.bring(DT);
                game.advance(&ahead, DT);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        let asked = crate::land::asked_here() - before;
        assert_eq!(
            asked, 0,
            "the frame's thread asked the land {asked} times (the start and NEW TOWN included)"
        );
    }

    /// The nameplate is one line in the top left corner while walking,
    /// whole at every size of screen; it is not drawn under the pause
    /// sheet, and a name too long for the screen is left out, not cut. It
    /// is pale when the walker comes somewhere and dim after: one step.
    #[test]
    fn the_nameplate_is_whole_in_its_corner_or_not_there() {
        for size in [[1280, 720], [1920, 1080], [3024, 1964], [1024, 768]] {
            let [w, h] = size.map(|v| v as f32);
            let dot = Renderer::dot(size);
            let all = Rect::new(-1e5, -1e5, 2e5, 2e5);
            for plate in [
                Plate::Room("the lighthouse's watch chamber"),
                Plate::Landmark("stone circle"),
            ] {
                let said = plate.said();
                let shown = Some((said.as_str(), PALE));
                let [paint, title, labels] = overlay(size, all, None, None, shown, &[]);
                assert!(!paint.marks.is_empty(), "{size:?}: no plate for {said:?}");
                assert!(title.marks.is_empty() && labels.marks.is_empty());
                for [x, y] in paint.marks.iter().flat_map(|m| m.corners()) {
                    assert!(
                        x >= 4.0 * dot && x <= w - 4.0 * dot && y >= 4.0 * dot && y <= h * 0.1,
                        "{size:?}: {said:?} reaches {x},{y}"
                    );
                }
                // Cut to the screen, it is the same: nothing of it was cut off.
                let screen = Rect::new(0.0, 0.0, w, h);
                let [cut, ..] = overlay(size, screen, None, None, shown, &[]);
                assert_eq!(cut.marks.len(), paint.marks.len(), "{size:?}");
                let [under, ..] = overlay(size, all, Some(12), None, shown, &[]);
                let [sheet, ..] = overlay(size, all, Some(12), None, None, &[]);
                assert_eq!(
                    under.marks.len(),
                    sheet.marks.len(),
                    "{size:?}: a plate under the pause sheet"
                );
            }
            let long = "the longest name of all ".repeat(12);
            let [none, ..] = overlay(size, all, None, None, Some((long.as_str(), PALE)), &[]);
            assert!(none.marks.is_empty(), "{size:?}: a name cut off");
        }
        // A screen wide enough for the line but too low for it: no plate,
        // not the top of one.
        let low = [800, 8];
        let all = Rect::new(-1e5, -1e5, 2e5, 2e5);
        let shown = Some(("the catacomb", PALE));
        let dot = Renderer::dot(low);
        let [paint, ..] = overlay(low, all, None, None, shown, &[]);
        assert!(
            (4.0 * dot + paint.text_width("the catacomb")) <= 800.0 - 4.0 * dot,
            "the line is no wider than the low screen"
        );
        assert!(paint.marks.is_empty(), "{low:?}: a plate cut off below");
        assert_eq!(Plate::Room("the catacomb").said(), "the catacomb");
        assert_eq!(Plate::Landmark("aqueduct").said(), "the aqueduct");
        assert_eq!(Plate::colour(0.0), PALE);
        assert_eq!(Plate::colour(PLATE_FRESH + 0.1), DIM);
    }

    /// Everything written over the picture is on the screen, whole, at
    /// every size of screen: the pause sheet's title, buttons, hours and
    /// help inside its panel, each button's name inside the button, and
    /// F3's numbers, with counts as large as they get, on the screen and
    /// clear of the sheet.
    #[test]
    fn everything_written_fits_the_screen_at_every_size() {
        let stats = stat_lines(
            [[999.9; 4], [999.9; 4], [99.999; 4]],
            99_999_999,
            [9999, 9999, 9999],
        );
        // (The last is the narrowest picture a screen gives: 341 dots.)
        for size in [[1280, 720], [1920, 1080], [3024, 1964], [1024, 768]] {
            let [w, h] = size.map(|v| v as f32);
            let screen = Rect::new(0.0, 0.0, w, h);
            // Drawn with nothing cut off, to see where each thing lands.
            let all = Rect::new(-1e5, -1e5, 2e5, 2e5);
            let inside = |paint: &Paint, r: Rect, what: &str| {
                for [x, y] in paint.marks.iter().flat_map(|m| m.corners()) {
                    assert!(
                        x >= r.x && x <= r.right() && y >= r.y && y <= r.bottom(),
                        "{size:?}: {what} reaches {x},{y}, outside {r:?}"
                    );
                }
            };
            let sheet = Sheet::new(size);
            for hour in [0, 12, 23] {
                let [paint, title, labels] = overlay(size, all, Some(hour), None, None, &[]);
                inside(&paint, sheet.panel, "the sheet");
                // (The title and the buttons' names stand clear of the gold lines round them.)
                inside(
                    &title,
                    sheet.panel.shrink(3.0 * Renderer::dot(size)),
                    "the title",
                );
                assert!(!title.marks.is_empty() && !labels.marks.is_empty());
                inside(&paint, screen, "the sheet");
                for [x, y] in labels.marks.iter().flat_map(|m| m.corners()) {
                    let at = (x, y);
                    let within = |(r, _): &(Rect, &str)| {
                        let r = r.shrink(Renderer::dot(size));
                        at.0 >= r.x && at.0 <= r.right() && at.1 >= r.y && at.1 <= r.bottom()
                    };
                    assert!(
                        sheet.buttons.iter().any(within),
                        "{size:?}: a button's name reaches {at:?}"
                    );
                }
                // The same on the screen: nothing was cut.
                let cut = overlay(size, screen, Some(hour), None, None, &stats);
                let whole = overlay(size, all, Some(hour), None, None, &stats);
                for (cut, whole) in cut.iter().zip(&whole) {
                    assert_eq!(cut.marks.len(), whole.marks.len(), "{size:?}");
                }
            }
            let [numbers, ..] = overlay(size, all, None, None, None, &stats);
            assert!(!numbers.marks.is_empty());
            inside(&numbers, screen, "F3's numbers");
            for [x, y] in numbers.marks.iter().flat_map(|m| m.corners()) {
                let p = sheet.panel;
                assert!(
                    !(x > p.x && x < p.right() && y > p.y && y < p.bottom()),
                    "{size:?}: F3's numbers are under the sheet at {x},{y}"
                );
            }
        }
    }
}
