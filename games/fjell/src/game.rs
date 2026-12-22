//! The game: the title over the mountains, a run (climb, summit, ski,
//! survive), the pause menu and settings, the run's end and the best runs.
//! It owns the world, the climber, the avalanches, the weather and the
//! sound, and tells the renderer what to draw.

use crate::avalanche::{Avalanches, Threat};
use crate::music::{Band, Moment};
use crate::person;
use crate::player::{Controls, Event, Mode, PLANT, PUSH, Player, STROKE};
use crate::ragdoll::Ragdoll;
use crate::render::gear::TrackPoint;
use crate::render::{GearInstance, Instance, Particle, Piece, Renderer, Scene};
use crate::route::{Line, Start};
use crate::save::{Run, Save};
use crate::sfx::Clips;
use crate::sky::{Sky, sky};
use crate::world::{CAIRN_CELL, STONE_CELL, Terrain};
use glam::{Mat4, Quat, Vec2, Vec3};
use gpu::{Color, Paint, Rect, rgb};
use synth::play::{Hear, Out, Sound};
use seed::num::{angle_delta, smoothstep};
use seed::{Rng, cell, cell3};
use compose::door::sfx::snow::{Foley, FoleyKnobs};
use std::collections::{HashMap, HashSet};
use std::fmt::{self, Write as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use ::world::terrain::Ground as _;
use window::gilrs::Button as Pad;
use window::{Button, Capture, Ctx, Game, Input, KeyCode, MouseButton};

/// Fixed steps a second.
pub const RATE: u32 = 120;

/// How intense skiing at `speed` (m/s) on ground whose normal's height is `up` is to the
/// music, 0..1: ordinary fast skiing (25 m/s) sits in the middle; only a long flat-out
/// run on a steep face reaches the top.
pub fn ski_intensity(speed: f32, up: f32) -> f32 {
    0.3 + (speed / 45.0).min(1.0) * 0.4 + (1.0 - up) * 0.3
}

/// How dangerous a fall through the air is, 0..1: how much faster than 10 m/s the skier
/// drops relative to the ground under them. Flying fast down a steep face, a skier who
/// leaves the snow over a roll drops as fast as the face does: that is no danger (it
/// threw the band into its tempest from ordinary skiing).
pub fn fall_danger(p: &Player, t: &Terrain) -> f32 {
    if p.mode != Mode::Air {
        return 0.0;
    }
    let n = t.normal(p.pos.x, p.pos.z);
    let ny = n.y.max(0.2);
    // how fast the ground under the skier falls as they cross it
    let ground = -(n.x * p.vel.x + n.z * p.vel.z) / ny;
    let relative = p.vel.y - ground;
    ((-relative - 10.0) / 10.0).clamp(0.0, 1.0)
}

/// The wool of the coat, breeches and sleeves: loden dyed a dark moss green, to stand out
/// against snow.
pub const LODEN: [f32; 4] = [0.07, 0.105, 0.065, 1.0];

/// The view's turn for a look of `yaw`, `pitch` and `roll` (`view::Eye::rotation`).
fn view_turn(yaw: f32, pitch: f32, roll: f32) -> Quat {
    eye(Vec3::ZERO, yaw, pitch, roll).rotation()
}

/// The eye at `pos` looking with `yaw`, `pitch` and `roll` (the shared convention).
fn eye(pos: Vec3, yaw: f32, pitch: f32, roll: f32) -> view::Eye {
    view::Eye {
        pos,
        yaw,
        pitch,
        roll,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Title,
    Playing,
    Paused,
    Settings { from_title: bool },
    Runs,
    Over,
}

struct Puff {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    max: f32,
    size: f32,
    grow: f32,
    color: [f32; 4],
    gravity: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Stats {
    summits: u32,
    climbed: f32,
    skied: f32,
    top_speed: f32,
    airtime: f32,
    seconds: f32,
    /// Descent challenges finished, and the points they earned.
    descents: u32,
    bonus: f32,
    /// Rune stones found.
    runes: u32,
}

impl Stats {
    fn score(&self) -> u32 {
        (self.summits as f32 * 250.0
            + self.climbed
            + self.skied * 0.5
            + self.airtime * 30.0
            + self.bonus) as u32
    }
}

/// A descent challenge: from a summit to a flare far down in a valley,
/// along a line a skier can run, against a par time.
#[derive(Clone, Copy, Debug)]
struct Descent {
    target: Vec3,
    started: f32,
    par: f32,
}

impl Descent {
    /// The challenge down `line`; the clock starts as you leave its top.
    fn down(line: &Line) -> Descent {
        // a good skier averages about 14 m/s over a long run
        Descent {
            target: line.flare(),
            started: f32::NAN,
            par: (line.length() / 14.0).max(30.0),
        }
    }
}

/// Work for a worker thread: running there, or done, here when no thread
/// could be started (the work then costs this frame its time instead of
/// failing). Dropping a job that is still running asks it to stop (the work
/// is given the flag to watch), so work no one waits for any more does not
/// go on taking the cores.
struct Job<T> {
    state: JobState<T>,
    stop: Arc<AtomicBool>,
}

enum JobState<T> {
    Running(std::thread::JoinHandle<T>),
    Done(T),
}

impl<T: Default + Send + 'static> Job<T> {
    fn start(work: impl FnOnce(&AtomicBool) -> T + Clone + Send + 'static) -> Job<T> {
        let stop = Arc::new(AtomicBool::new(false));
        let here = work.clone();
        let flag = stop.clone();
        let state = match std::thread::Builder::new()
            .name("fjell route".into())
            .spawn(move || work(&flag))
        {
            Ok(handle) => JobState::Running(handle),
            Err(_) => JobState::Done(here(&stop)),
        };
        Job { state, stop }
    }

    fn done(value: T) -> Job<T> {
        Job {
            state: JobState::Done(value),
            stop: Arc::new(AtomicBool::new(false)),
        }
    }

    fn finished(&self) -> bool {
        match &self.state {
            JobState::Running(h) => h.is_finished(),
            JobState::Done(_) => true,
        }
    }

    /// The result, waiting for it if the work is still going; a worker
    /// that died gives the default (nothing found).
    fn wait(mut self) -> T {
        match std::mem::replace(&mut self.state, JobState::Done(T::default())) {
            JobState::Running(h) => h.join().unwrap_or_default(),
            JobState::Done(t) => t,
        }
    }
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// One goal at a time: a flare to ski down to, or a cairn to climb to.
#[derive(Clone, Copy, Debug)]
enum Goal {
    Ski(Descent),
    Climb((i32, i32), Vec3),
}

impl Goal {
    fn at(&self) -> Vec3 {
        match self {
            Goal::Ski(d) => d.target,
            Goal::Climb(_, c) => *c,
        }
    }
}

/// The middle of the world, where the title looks and a run begins when
/// no summit near has a ski line.
fn middle(t: &Terrain) -> Vec3 {
    Vec3::new(0.0, t.height(0.0, 0.0), 0.0)
}

/// Where a run begins when no summit near has a ski line: open ground
/// near the middle (`route::open_ground`), or the middle itself in a world
/// with none within 13 km.
fn fallback_start(t: &Terrain) -> Vec3 {
    crate::route::open_ground(t).unwrap_or_else(|| middle(t))
}

/// World `seed`'s band on `out`. (In this file's tests nobody plays in it:
/// they listen to nothing, and a song is seconds of half the cores for every
/// game made.)
fn band(out: &Out, seed: u32) -> Band {
    #[cfg(test)]
    {
        Band::of_chairs(out, seed, &[])
    }
    #[cfg(not(test))]
    {
        Band::start(out, seed)
    }
}

struct Clock(f32);

impl fmt::Display for Clock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{:02}", (self.0 / 60.0) as u32, (self.0 % 60.0) as u32)
    }
}

fn clock(s: f32) -> Clock {
    Clock(s)
}

struct Audio {
    out: Out,
    music: Band,
    /// The danger the music was last told of (the picture reads it too).
    danger: f32,
    foley: FoleyKnobs,
    _foley: Sound,
    /// The wind past the ears, and the steps (`audio/sfx`'s).
    wind: compose::door::sfx::WindKnobs,
    _wind: Sound,
    steps: compose::door::sfx::steps::Steps,
    clips: Clips,
}

pub struct Fjell {
    save: Save,
    terrain: Terrain,
    renderer: Option<Renderer>,
    audio: Audio,
    screen: Screen,
    sel: usize,
    player: Player,
    avalanches: Avalanches,
    threat: Threat,
    stats: Stats,
    time: f32,
    sky: Sky,
    fresh_snow: f32,
    warmth: f32,
    /// Each cell's cairn, or None where the cell holds no real peak.
    cairns: HashMap<(i32, i32), Option<Vec3>>,
    visited: HashSet<(i32, i32)>,
    resting: bool,
    descent: Option<Descent>,
    /// The line down to the descent's flare.
    line: Option<Line>,
    /// A summit's descent being searched for on a worker thread.
    searching: Option<Job<Option<Line>>>,
    /// Where runs in this world begin, searched for on a worker thread
    /// from the moment the world is chosen.
    begin: Job<Option<Start>>,
    /// Each cell's rune stone (where it stands, which way it faces), if any.
    stones: HashMap<(i32, i32), Option<(Vec3, f32)>>,
    /// The body in a fall, from the crash until it lies still; and the view's turn through
    /// it, which follows the head's.
    ragdoll: Option<Ragdoll>,
    /// The drawn ground round the skier, heights worked out as they are asked for.
    near: crate::chunks::Patch,
    fall_view: Quat,
    /// The eye's place carried over into a fall (from where it was skiing to the fall's
    /// head), fading out; and getting up out of one: the eye and view the fall ended with,
    /// and how far up (0..1).
    eye_shift: Vec3,
    rising: Option<(Vec3, Quat, f32)>,
    /// On the summit, on skis, held still until the first push (a move key, a pole stroke,
    /// a jump): a summit is a crest, and nobody stands on one by friction.
    poised: bool,
    /// A scripted run may ask for a fall on the spot (F9), to look at one.
    pub scripted: bool,
    /// The free-fly camera (F10, as in every game); the run waits while it flies.
    fly: view::Flyer,
    trip: bool,
    /// A scripted run's turntable: the view circles the skier at this angle (F8 turns it
    /// on and a sixth of the way round each press; F7 is the eyes again).
    orbit: Option<f32>,
    /// A scripted run's switch (F6): the skier shaded point by point, as before.
    point_shade: bool,
    /// What each of a fall's steps cost, ms (for `status`).
    fall_ms: Vec<f32>,
    /// Begin was asked for while the line down was still being searched: the run starts
    /// when it is found.
    starting: bool,
    found: HashSet<(i32, i32)>,
    /// Ski tracks laid behind you, oldest first.
    tracks: std::collections::VecDeque<TrackPoint>,
    /// Seconds to the next breath you can see.
    breath: f32,
    track_gap: bool,
    still: f32,
    message: Option<(String, String, f32)>,
    puffs: Vec<Puff>,
    rng: Rng,
    cause: String,
    title_t: f32,
    last_y: f32,
    rope_pts: Vec<Vec3>,
    shake: f32,
    /// Metres the eye sinks after a landing, recovering.
    hurt_flash: f32,
    /// The slider row being dragged with the mouse.
    drag: Option<usize>,
    made_list: bool,
    controls: Controls,
}

/// A rune stone's inscription, in the old formula: who raised it, for
/// whom, and a line about them.
fn inscription(seed: u32, i: i32, j: i32) -> (String, String) {
    const NAMES: [&str; 16] = [
        "Ulf",
        "Thorstein",
        "Gunnar",
        "Sigrid",
        "Ragnhild",
        "Asbjorn",
        "Halfdan",
        "Gudrun",
        "Eyvind",
        "Sven",
        "Toke",
        "Ingrid",
        "Arnfinn",
        "Bjorn",
        "Ketil",
        "Ragnvald",
    ];
    const KIN: [&str; 6] = ["brother", "father", "son", "kinsman", "friend", "mother"];
    const LINES: [&str; 8] = [
        "who fell on the high ice.",
        "who went into the storm and was not found.",
        "who crossed the fjord when the ice was thin.",
        "who climbed where the ravens nest.",
        "who rode the white slide down to Hel.",
        "May the mountain keep them.",
        "who went far, east of the fells.",
        "who carved the way over the pass.",
    ];
    let mut words = Rng::new(cell(u64::from(seed), 0x1ae5, i, j));
    let a = words.pick(&NAMES).copied().unwrap_or("Ulf");
    let mut b = words.pick(&NAMES).copied().unwrap_or("Gunnar");
    if a == b {
        b = "Halfdan";
    }
    let kin = words.pick(&KIN).copied().unwrap_or("kinsman");
    let line = words
        .pick(&LINES)
        .copied()
        .unwrap_or("May the mountain keep them.");
    (
        format!("{a} raised this stone after {b}, the {kin},"),
        line.to_string(),
    )
}

struct CairnName(&'static str, &'static str, &'static str);

impl fmt::Display for CairnName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}{}", self.0, self.1, self.2)
    }
}

fn cairn_name(seed: u32, i: i32, j: i32) -> CairnName {
    // the font has no ø: write it the old way
    const A: [&str; 16] = [
        "Svart", "Kvit", "Store", "Vesle", "Ravn", "Ulv", "Jutul", "Troll", "Isa", "Skodde",
        "Hrim", "Dverg", "Galdh", "Sno", "Storm", "Natt",
    ];
    const B: [&str; 12] = [
        "skar", "egg", "ho", "fonn", "brekk", "nos", "kam", "styg", "berg", "kjerr", "dal", "gjel",
    ];
    const C: [&str; 6] = ["tind", "fjell", "horn", "nuten", "toppen", "pigg"];
    let mut words = Rng::new(cell(u64::from(seed), 0xca1e, i, j));
    CairnName(
        words.pick(&A).copied().unwrap_or("Svart"),
        words.pick(&B).copied().unwrap_or("skar"),
        words.pick(&C).copied().unwrap_or("tind"),
    )
}

fn pad_pressed(input: &Input, b: Pad) -> bool {
    input
        .pads
        .iter()
        .any(|p| input.pressed(Button::Pad(p.id, b)))
}

fn pad_held(input: &Input, b: Pad) -> bool {
    input.pads.iter().any(|p| input.held(Button::Pad(p.id, b)))
}

/// What a menu takes from the keys and from any pad: the choice moved
/// up or down, a row stepped left or right, a row taken, a screen left.
type Keys = (&'static [KeyCode], &'static [Pad]);
const UP: Keys = (&[KeyCode::ArrowUp, KeyCode::KeyW], &[Pad::DPadUp]);
const DOWN: Keys = (&[KeyCode::ArrowDown, KeyCode::KeyS], &[Pad::DPadDown]);
const LEFT: Keys = (&[KeyCode::ArrowLeft, KeyCode::KeyA], &[Pad::DPadLeft]);
const RIGHT: Keys = (&[KeyCode::ArrowRight, KeyCode::KeyD], &[Pad::DPadRight]);
const OK: Keys = (&[KeyCode::Enter, KeyCode::Space], &[Pad::South]);
const BACK: Keys = (&[KeyCode::Escape], &[Pad::East, Pad::Start]);

/// Whether any of `keys` went down this frame.
fn pressed(input: &Input, (keys, pads): Keys) -> bool {
    keys.iter().any(|k| input.key_pressed(*k)) || pads.iter().any(|b| pad_pressed(input, *b))
}

impl Fjell {
    pub fn new(save: Save, out: Out) -> Fjell {
        let seed = save.seed;
        let terrain = Terrain::new(seed);
        let music = band(&out, seed);
        let foley = FoleyKnobs::default();
        let sound = out.add(Foley::new(foley.clone()));
        // An avalanche's roar, a hard landing: the music gives way a little.
        out.duck(0.4);
        let wind = compose::door::sfx::WindKnobs::default();
        let blowing = out.add(compose::door::sfx::Wind::new(wind.clone()));
        let steps = compose::door::sfx::steps::Steps::new(&out);
        let audio = Audio {
            out,
            music,
            danger: 0.0,
            foley,
            _foley: sound,
            wind,
            _wind: blowing,
            steps,
            clips: Clips::new(),
        };
        let spawn = middle(&terrain);
        let mut g = Fjell {
            save,
            terrain,
            renderer: None,
            audio,
            screen: Screen::Title,
            sel: 0,
            player: Player::new(spawn),
            avalanches: Avalanches::new(seed),
            threat: Threat::default(),
            stats: Stats::default(),
            descent: None,
            line: None,
            searching: None,
            begin: Job::start(move |stop| crate::route::start_until(&terrain, stop)),
            stones: HashMap::new(),
            ragdoll: None,
            near: crate::chunks::Patch::round(spawn.x, spawn.z, 60.0),
            fall_view: Quat::IDENTITY,
            eye_shift: Vec3::ZERO,
            rising: None,
            poised: false,
            scripted: false,
            fly: view::Flyer::default(),
            trip: false,
            orbit: None,
            point_shade: false,
            fall_ms: Vec::new(),
            starting: false,
            found: HashSet::new(),
            tracks: std::collections::VecDeque::new(),
            breath: 1.0,
            track_gap: true,
            time: 0.0,
            sky: sky(seed, 0.0),
            fresh_snow: 0.0,
            warmth: 1.0,
            cairns: HashMap::new(),
            visited: HashSet::new(),
            resting: false,
            still: 0.0,
            message: None,
            puffs: Vec::with_capacity(4096),
            rng: Rng::new(u64::from(seed)),
            cause: String::new(),
            title_t: 0.0,
            last_y: spawn.y,
            rope_pts: Vec::new(),
            shake: 0.0,
            hurt_flash: 0.0,
            drag: None,
            made_list: false,
            controls: Controls::default(),
        };
        g.apply_settings();
        g
    }

    #[cfg(test)]
    pub fn player(&self) -> &Player {
        &self.player
    }

    /// Begin, as the menus ask for it: at once if the line down has been
    /// found, else as soon as it is (the title stays up meanwhile; no frame
    /// waits for the search).
    fn begin_run(&mut self) {
        if self.begin.finished() {
            self.start_run();
        } else {
            self.starting = true;
        }
    }

    /// A Begin that was waiting for the line down: the run starts when it is found, if
    /// the title is still up (nothing else can be opened meanwhile, but say so).
    fn poll_begin(&mut self) {
        if self.starting && self.begin.finished() {
            self.starting = false;
            if self.screen == Screen::Title {
                self.start_run();
            }
        }
    }

    pub fn start_run(&mut self) {
        self.visited.clear();
        self.descent = None;
        self.line = None;
        self.searching = None;
        // below a summit, with a line down to a flare in the valley
        let begin = std::mem::replace(&mut self.begin, Job::done(None)).wait();
        self.begin = Job::done(begin.clone());
        let spawn = match &begin {
            Some(b) => {
                self.visited.insert(b.cell);
                self.descent = Some(Descent::down(&b.line));
                self.line = Some(b.line.clone());
                b.line.top()
            }
            None => fallback_start(&self.terrain),
        };
        self.player = Player::new(spawn);
        // nothing of the last run's fall comes into this one
        self.ragdoll = None;
        self.rising = None;
        self.eye_shift = Vec3::ZERO;
        // on skis on a summit's shelf; else on foot, skis ready
        if begin.is_some() {
            self.player.skis = true;
            self.player.mode = Mode::Ski;
        }
        self.poised = self.player.skis;
        // face down the line, or the biggest mountain in sight
        let ahead = begin
            .as_ref()
            .map(|b| b.line.ahead(spawn, crate::route::LOOK));
        self.player.yaw = match ahead {
            Some(q) => (q.x - spawn.x).atan2(-(q.z - spawn.z)),
            None => {
                let mut best = (f32::MIN, 0.0);
                for k in 0..32 {
                    let a = k as f32 / 32.0 * std::f32::consts::TAU;
                    let p = spawn + Vec3::new(a.sin(), 0.0, -a.cos()) * 1500.0;
                    let h = self.terrain.height(p.x, p.z);
                    if h > best.0 {
                        best = (h, a);
                    }
                }
                best.1
            }
        };
        self.player.heading = self.player.yaw;
        self.player.pitch = -0.08;
        self.avalanches.clear();
        self.stats = Stats::default();
        self.time = 0.0;
        self.fresh_snow = 0.0;
        self.warmth = 1.0;
        self.tracks.clear();
        self.found.clear();
        self.puffs.clear();
        let line = match begin {
            Some(_) => "The summit. Push off (W or SHIFT) and ski down to the blue flare.",
            None => "No ski line from the summits near here: climb to a cairn.",
        };
        self.message = Some(("FJELL".into(), line.into(), 6.0));
        self.last_y = spawn.y;
        self.rope_pts.clear();
        self.made_list = false;
        self.screen = Screen::Playing;
    }

    fn set_seed(&mut self, seed: u32) {
        if seed == self.save.seed {
            return;
        }
        self.save.seed = seed;
        self.terrain = Terrain::new(seed);
        self.near = crate::chunks::Patch::round(0.0, 0.0, 60.0);
        self.avalanches = Avalanches::new(seed);
        self.cairns.clear();
        self.stones.clear();
        self.player = Player::new(middle(&self.terrain));
        self.ragdoll = None;
        self.rising = None;
        self.eye_shift = Vec3::ZERO;
        let t = self.terrain;
        self.begin = Job::start(move |stop| crate::route::start_until(&t, stop));
        if let Some(r) = self.renderer.as_mut() {
            r.set_terrain(self.terrain);
        }
        self.audio.music = band(&self.audio.out, seed);
        self.save.store();
    }

    fn apply_settings(&mut self) {
        let s = &self.save.settings;
        self.audio.out.volume(s.master);
        self.audio.out.music_volume(s.music);
        self.audio.foley.volume.set(s.effects);
        self.audio.wind.level.set(s.effects);
    }

    fn play(&self, clip: &synth::play::Clip, gain: f32, pitch: f32) {
        self.audio.out.play(
            clip,
            Hear {
                gain: gain * self.save.settings.effects,
                pan: 0.0,
                pitch,
                delay: 0.0,
            },
        );
    }

    fn play_at(&self, clip: &synth::play::Clip, at: Vec3, gain: f32, pitch: f32) {
        let d = at - self.player.eye();
        let right = Vec3::new(self.player.yaw.cos(), 0.0, self.player.yaw.sin());
        let pan = d.normalize_or_zero().dot(right).clamp(-1.0, 1.0) * 0.8;
        let att = 1.0 / (1.0 + d.length() * 0.15);
        self.audio.out.play(
            clip,
            Hear {
                gain: gain * att * self.save.settings.effects,
                pan,
                pitch,
                delay: 0.0,
            },
        );
    }

    /// Where the run sends you now: down to the descent's flare, else up to
    /// the nearest cairn not yet climbed.
    fn goal(&mut self) -> Option<Goal> {
        if let Some(d) = self.descent {
            return Some(Goal::Ski(d));
        }
        let p = self.player.pos;
        self.cairns_near()
            .filter(|(k, _)| !self.visited.contains(k))
            .min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p)))
            .map(|(k, c)| Goal::Climb(k, c))
    }

    /// Where the compass sends you now.
    fn heading_mark(&mut self) -> Option<Vec3> {
        let p = self.player.pos;
        match (self.goal(), &self.line) {
            // on a descent, the way down is the line, not the straight
            // line to the flare
            (Some(Goal::Ski(_)), Some(line)) => Some(line.ahead(p, crate::route::LOOK)),
            (goal, _) => goal.map(|g| g.at()),
        }
    }

    fn cairns_near(&mut self) -> impl Iterator<Item = ((i32, i32), Vec3)> + use<> {
        let p = self.player.pos;
        let (ci, cj) = (
            (p.x / CAIRN_CELL).floor() as i32,
            (p.z / CAIRN_CELL).floor() as i32,
        );
        let mut out = [None; 25];
        let mut n = 0usize;
        // finding a cairn samples the cell a hundred times: the ring around
        // you is found at once, the outer ring one cell a call, so crossing
        // into new ground never stalls a frame
        let mut budget = 1;
        for j in cj - 2..=cj + 2 {
            for i in ci - 2..=ci + 2 {
                let near = (i - ci).abs() <= 1 && (j - cj).abs() <= 1;
                let c = match self.cairns.get(&(i, j)) {
                    Some(Some(c)) => *c,
                    Some(None) => continue,
                    None if near || budget > 0 => {
                        if !near {
                            budget -= 1;
                        }
                        let c = self.terrain.cairn(i, j);
                        self.cairns.insert((i, j), c);
                        let Some(c) = c else { continue };
                        c
                    }
                    None => continue,
                };
                if let Some(slot) = out.get_mut(n) {
                    *slot = Some(((i, j), c));
                    n += 1;
                }
            }
        }
        if self.cairns.len() > 400 {
            self.cairns
                .retain(|(i, j), _| (i - ci).abs() <= 3 && (j - cj).abs() <= 3);
        }
        out.into_iter().take(n).flatten()
    }

    /// The rune stones of the cells around you (found one new cell a call).
    fn stones_near(&mut self) -> impl Iterator<Item = ((i32, i32), Vec3, f32)> + use<> {
        let p = self.player.pos;
        let (ci, cj) = (
            (p.x / STONE_CELL).floor() as i32,
            (p.z / STONE_CELL).floor() as i32,
        );
        let mut out = [None; 9];
        let mut n = 0usize;
        let mut budget = 1;
        for j in cj - 1..=cj + 1 {
            for i in ci - 1..=ci + 1 {
                let s = match self.stones.get(&(i, j)) {
                    Some(s) => *s,
                    None if budget > 0 => {
                        budget -= 1;
                        let s = self.terrain.runestone(i, j);
                        self.stones.insert((i, j), s);
                        s
                    }
                    None => continue,
                };
                if let Some((at, yaw)) = s
                    && let Some(slot) = out.get_mut(n)
                {
                    *slot = Some(((i, j), at, yaw));
                    n += 1;
                }
            }
        }
        if self.stones.len() > 200 {
            self.stones
                .retain(|(i, j), _| (i - ci).abs() <= 2 && (j - cj).abs() <= 2);
        }
        out.into_iter().take(n).flatten()
    }

    fn controls(&self, input: &Input) -> Controls {
        let k = |c: KeyCode| input.key(c);
        let mut mx = input.axis(KeyCode::KeyD, KeyCode::KeyA);
        let mut mz = input.axis(KeyCode::KeyW, KeyCode::KeyS);
        let mut trig = [false; 2];
        let mut lower = k(KeyCode::ControlLeft) || k(KeyCode::KeyC);
        for p in &input.pads {
            if p.left[0].abs() > mx.abs() {
                mx = p.left[0];
            }
            if p.left[1].abs() > mz.abs() {
                mz = p.left[1];
            }
            // the analog triggers swing the axes on a firm pull
            trig[0] |= p.triggers[0] > 0.6;
            trig[1] |= p.triggers[1] > 0.6;
        }
        lower |= pad_held(input, Pad::LeftTrigger);
        Controls {
            move_x: mx,
            move_z: mz,
            sprint: k(KeyCode::ShiftLeft) || pad_held(input, Pad::RightTrigger),
            jump: input.key_pressed(KeyCode::Space) || pad_pressed(input, Pad::South),
            axe: [
                input.pressed(Button::Mouse(MouseButton::Left))
                    || pad_pressed(input, Pad::LeftTrigger2),
                input.pressed(Button::Mouse(MouseButton::Right))
                    || pad_pressed(input, Pad::RightTrigger2),
            ],
            skis: input.key_pressed(KeyCode::KeyG) || pad_pressed(input, Pad::West),
            piton: input.key_pressed(KeyCode::KeyR) || pad_pressed(input, Pad::North),
            unclip: input.key_pressed(KeyCode::KeyF) || pad_pressed(input, Pad::East),
            lower,
            axe_held: [false; 2],
            pole: input.key_pressed(KeyCode::ShiftLeft) || pad_pressed(input, Pad::RightTrigger),
            lean: input.axis(KeyCode::KeyE, KeyCode::KeyQ),
            fore: input.axis(KeyCode::ArrowUp, KeyCode::ArrowDown),
            // (Ctrl and C pay out rope on a rope; on skis they crouch, as Q and E together do)
            crouch: lower || (k(KeyCode::KeyQ) && k(KeyCode::KeyE)),
        }
        .with_triggers(trig, self.controls)
    }

    /// A crash throws the body: it becomes a ragdoll where the skier is,
    /// moving as they were (`moving`: before the crash stopped them), and
    /// the skier lies where it lies until it is still; then they get up
    /// there. The view is in its head, turning with it no faster than half
    /// a turn a second.
    fn fall(&mut self, dt: f32, moving: Vec3, arrest: bool) {
        let t = self.terrain;
        let crashed = self
            .player
            .events
            .iter()
            .any(|e| matches!(e, Event::Crash { .. }));
        if crashed && self.ragdoll.is_none() {
            let p = &self.player;
            // the body falls the way it faces (the head looks where it likes)
            let forward = Vec3::new(p.heading.sin(), 0.0, -p.heading.cos());
            match Ragdoll::new(&t, p.pos, forward, moving) {
                Ok(r) => {
                    // (from the look before, but not from far up or down: see below)
                    self.fall_view = view_turn(p.yaw, p.pitch.clamp(-0.4, 0.1), 0.0);
                    // the eye goes over into the fall's head from where it was
                    self.eye_shift = (p.eye() - r.eyes().0).clamp_length_max(1.5);
                    self.rising = None;
                    self.ragdoll = Some(r);
                }
                // The old tumble stands in if the body cannot be built.
                Err(e) => eprintln!("fjell: {e}"),
            }
        }
        self.eye_shift *= (1.0 - dt * 5.0).max(0.0);
        if let Some((.., up)) = self.rising.as_mut() {
            *up += dt / 0.8;
            if *up >= 1.0 {
                self.rising = None;
            }
        }
        let Some(r) = self.ragdoll.as_mut() else {
            return;
        };
        let began = std::time::Instant::now();
        if let Err(e) = r.step(&t, dt, arrest) {
            eprintln!("fjell: {e}");
            self.ragdoll = None;
            return;
        }
        if self.fall_ms.len() < 100_000 {
            self.fall_ms.push(began.elapsed().as_secs_f32() * 1000.0);
        }
        let ((pelvis, speed), (eye, head), rest) = (r.pelvis(), r.eyes(), r.at_rest());
        // the way the body lies: the skis' way, or the fallen body's (to get up facing)
        let lies = r
            .ski(0)
            .filter(|_| self.player.skis)
            .map(|(_, _, along)| along)
            .unwrap_or(person::fallen(r, true).ahead);
        // The eye is in the head, and the view turns the way the head faces;
        // but it does not stare into the snow or the sky or go over on its
        // side with it: it looks no more than about 25 degrees down and 6 up
        // (a third of the frame's height: the ground and the horizon are always
        // in it) and rolls no more than 25.
        let facing = head * Vec3::Z;
        let was_yaw = view::Eye::from_rotation(Vec3::ZERO, self.fall_view).yaw;
        let yaw = if Vec2::new(facing.x, facing.z).length() > 0.35 {
            facing.x.atan2(-facing.z)
        } else {
            was_yaw
        };
        let pitch = facing.y.clamp(-1.0, 1.0).asin().clamp(-0.4, 0.1);
        // Nor at the snow at the end of its nose (a face in the snow, or the
        // slope above): then it looks up to level, and failing that down the
        // fall line, where the ground falls away. (It looks 4 m out, and as far
        // again as the body slides in a quarter second: a bump it is sliding at
        // is turned from before it is reached.)
        let from = self.fall_eye(eye);
        let steps = ((4.0 + speed.length() * 0.25).min(20.0) / 0.25) as i32;
        let clear = |yaw: f32, pitch: f32| {
            let dir = Vec3::new(
                yaw.sin() * pitch.cos(),
                pitch.sin(),
                -yaw.cos() * pitch.cos(),
            );
            (1..=steps).all(|k| {
                let p = from + dir * (k as f32 * 0.25);
                p.y > self.drawn(p.x, p.z)
            })
        };
        let n = t.normal(pelvis.x, pelvis.z);
        let downhill = if Vec2::new(n.x, n.z).length() > 0.05 {
            n.x.atan2(-n.z)
        } else {
            yaw
        };
        // And over the brink of a face the frame's lower edge must still find the
        // ground within 300 m, or all it holds is sky and the haze far below: then
        // it looks down the face.
        let low = self.fov() * 0.4;
        let sees = |yaw: f32, pitch: f32| {
            let a = pitch - low;
            let dir = Vec3::new(yaw.sin() * a.cos(), a.sin(), -yaw.cos() * a.cos());
            let mut d = 2.0;
            while d < 300.0 {
                let p = from + dir * d;
                if p.y <= t.height(p.x, p.z) {
                    return true;
                }
                d *= 1.3;
            }
            false
        };
        let (yaw, pitch) = [
            (yaw, pitch),
            (yaw, 0.1),
            (yaw, -0.4),
            (downhill, 0.0),
            (downhill, 0.1),
            (downhill, -0.4),
        ]
        .into_iter()
        .find(|&(y, p)| clear(y, p) && sees(y, p))
        .unwrap_or((downhill, -0.4));
        let level = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let roll = (head * Vec3::Y)
            .dot(level)
            .clamp(-1.0, 1.0)
            .asin()
            .clamp(-0.45, 0.45);
        // It turns toward that no faster than half a turn a second (out of a face full
        // of snow, two), yaw, pitch and roll each of its way: never round through the
        // sky, as a turn between two far headings would.
        let now = view::Eye::from_rotation(Vec3::ZERO, self.fall_view);
        let (now_yaw, now_pitch, now_roll) = (now.yaw, now.pitch, now.roll);
        let rate = if clear(now_yaw, now_pitch) { 1.0 } else { 4.0 };
        let turn = Vec3::new(
            angle_delta(now_yaw, yaw),
            pitch - now_pitch,
            roll - now_roll,
        );
        let step = turn * (std::f32::consts::PI * rate * dt / turn.length().max(1e-6)).min(1.0);
        self.fall_view = view_turn(now_yaw + step.x, now_pitch + step.y, now_roll + step.z);
        let p = &mut self.player;
        if pelvis.is_finite() {
            p.pos = Vec3::new(pelvis.x, t.height(pelvis.x, pelvis.z), pelvis.z);
        }
        p.vel = Vec3::ZERO;
        // (Lying still, they are up: the old tumble would slide them on down a steep face.)
        p.mode = if !rest {
            Mode::Tumble(1.0)
        } else if p.skis {
            Mode::Ski
        } else {
            Mode::Walk
        };
        if rest {
            // Up where they lie: the body and skis the way they lay (the skis'
            // way, or the fallen body's), the head looking the way the fall left
            // it, as far as the neck lets it.
            if Vec2::new(lies.x, lies.z).length() > 0.1 {
                p.heading = lies.x.atan2(-lies.z);
            }
            let ahead = self.fall_view * Vec3::NEG_Z;
            p.yaw = ahead.x.atan2(-ahead.z);
            p.look_by(0.0);
            p.pitch = -0.1;
            p.roll = 0.0;
            // up through a short rise from where the head lay, not at a blink
            let lay = person::eye_above(
                &|x, z| crate::chunks::drawn_height(&t, x, z),
                eye + self.eye_shift,
            );
            self.rising = Some((lay, self.fall_view, 0.0));
            self.ragdoll = None;
        }
    }

    fn step_run(&mut self, dt: f32, c: &Controls) {
        let t = self.terrain;
        let was_mode = self.player.mode;
        let y0 = self.player.pos.y;
        let moving = self.player.vel;
        if self.poised && (c.move_x != 0.0 || c.move_z != 0.0 || c.pole || c.jump || c.skis) {
            self.poised = false;
        }
        if self.poised {
            // held: the skiing does not run; looking about and the stance do
            self.player.hold(dt, c);
        } else {
            self.player.step(dt, c, &t);
        }
        if std::mem::take(&mut self.trip) && self.ragdoll.is_none() {
            self.player.crash(self.player.speed().max(12.0));
        }
        // (S in a fall drags hands and heels: a self-arrest)
        self.fall(dt, moving, c.move_z < -0.1);
        let p = self.player.pos;
        let dy = p.y - y0;
        // the score: height won on the axes, height lost on skis
        match self.player.mode {
            Mode::Climb | Mode::Hang if dy > 0.0 => self.stats.climbed += dy,
            Mode::Ski | Mode::Air if self.player.skis && dy < 0.0 => self.stats.skied -= dy,
            _ => {}
        }
        if self.player.mode == Mode::Air && self.player.skis {
            self.stats.airtime += dt;
        }
        if matches!(self.player.mode, Mode::Ski | Mode::Air) {
            self.stats.top_speed = self.stats.top_speed.max(self.player.speed());
        }
        self.stats.seconds += dt;
        self.time += dt;
        self.sky = sky(self.save.seed, self.time);
        self.fresh_snow = (self.fresh_snow + (self.sky.storm * 0.02 - 0.002) * dt).clamp(0.0, 1.0);

        self.threat = self
            .avalanches
            .step(dt, &t, &mut self.player, self.fresh_snow);
        if let Some(at) = self.threat.released {
            self.play_at(&self.audio.clips.crack, at, 1.0, 1.0);
            self.message = Some((
                "AVALANCHE".into(),
                "Ski across the slope, out of its path!".into(),
                4.0,
            ));
            self.shake = 1.0;
        }

        // cairns: summits to reach, places to rest
        self.resting = false;
        for (key, cpos) in self.cairns_near() {
            let d = Vec2::new(p.x - cpos.x, p.z - cpos.z).length();
            if d < 7.0 && (p.y - cpos.y).abs() < 6.0 {
                if self.visited.insert(key) {
                    self.stats.summits += 1;
                    self.player.refill();
                    self.player.health = (self.player.health + 0.25).min(1.0);
                    self.warmth = 1.0;
                    let name = cairn_name(self.save.seed, key.0, key.1).to_string();
                    self.message = Some((
                        name,
                        format!("{:.0} m  -  summit {}", cpos.y, self.stats.summits),
                        6.0,
                    ));
                    self.play(&self.audio.clips.cairn, 0.9, 1.0);
                    // a summit offers a descent, found on a worker thread
                    // (the search samples the mountain thousands of times)
                    let t = self.terrain;
                    self.searching = Some(Job::start(move |_| {
                        crate::route::from_summit(&t, cpos, crate::route::LEAST_DROP)
                    }));
                }
                if self.player.speed() < 0.5 {
                    self.resting = true;
                }
            }
        }

        // cold: storms and altitude freeze you; rest, sun and low ground warm you
        let alt = (p.y / 2000.0).clamp(0.0, 1.0);
        let cold = self.sky.storm * 0.7 + alt * 0.35 + (1.0 - self.sky.daylight) * 0.25 - 0.25;
        if self.resting {
            self.warmth = (self.warmth + dt / 12.0).min(1.0);
            self.player.health = (self.player.health + dt / 40.0).min(1.0);
        } else {
            self.warmth = (self.warmth - cold * dt / 120.0).clamp(0.0, 1.0);
        }
        if self.warmth <= 0.0 {
            self.player.health -= dt / 45.0;
        }

        // standing still for a while lets the music fall quiet too
        if self.player.speed() < 0.3 && matches!(self.player.mode, Mode::Walk | Mode::Ski) {
            self.still += dt;
        } else {
            self.still = 0.0;
        }

        for i in 0..self.player.events.len() {
            if let Some(e) = self.player.events.get(i).copied() {
                self.on_event(e, was_mode);
            }
        }

        if self.player.health <= 0.0 || self.threat.buried {
            self.cause = if self.threat.buried {
                "buried by an avalanche".into()
            } else if self.warmth <= 0.0 {
                "froze on the mountain".into()
            } else if matches!(was_mode, Mode::Air) {
                "fell".into()
            } else {
                "crashed".into()
            };
            self.end_run();
        }
        if self.searching.as_ref().is_some_and(Job::finished)
            && let Some(job) = self.searching.take()
        {
            match job.wait() {
                Some(line) => {
                    self.descent = Some(Descent::down(&line));
                    self.line = Some(line);
                }
                None => {
                    self.message = Some((
                        "NO LINE DOWN".into(),
                        "no skiable line from this summit: climb on to the next cairn".into(),
                        5.0,
                    ));
                }
            }
        }
        self.step_descent(p);
        for (key, at, _) in self.stones_near() {
            if Vec2::new(p.x - at.x, p.z - at.z).length() < 4.0 && self.found.insert(key) {
                self.stats.runes += 1;
                self.stats.bonus += 150.0;
                let (a, b) = inscription(self.save.seed, key.0, key.1);
                self.message = Some((a, b, 7.0));
                self.play(&self.audio.clips.piton, 0.6, 0.5);
            }
        }
        self.lay_track();
        self.last_y = p.y;
    }

    /// The descent challenge: the clock starts as you leave the summit,
    /// stops at the flare; beating par pays more the faster you were.
    /// The ground as the terrain mesh draws it near you (2 m between
    /// vertices), so tracks lie on the snow you see.
    fn mesh_height(&self, x: f32, z: f32) -> f32 {
        let (gx, gz) = ((x / 2.0).floor() * 2.0, (z / 2.0).floor() * 2.0);
        let (fx, fz) = ((x - gx) / 2.0, (z - gz) / 2.0);
        let h = |a: f32, b: f32| self.terrain.height(a, b);
        let top = h(gx, gz) + (h(gx + 2.0, gz) - h(gx, gz)) * fx;
        let bottom = h(gx, gz + 2.0) + (h(gx + 2.0, gz + 2.0) - h(gx, gz + 2.0)) * fx;
        top + (bottom - top) * fz
    }

    /// How sideways the skis slide (0 running along them, 1 broadside).
    fn skid(&self) -> f32 {
        let p = &self.player;
        let along = Vec3::new(p.heading.sin(), 0.0, -p.heading.cos());
        let flat = Vec3::new(p.vel.x, 0.0, p.vel.z);
        if flat.length() < 1.0 {
            return 0.0;
        }
        along.cross(flat.normalize()).y.abs()
    }

    /// Skis on the snow leave two grooves behind; a jump breaks the track.
    fn lay_track(&mut self) {
        const KEEP: usize = 2400;
        let p = &self.player;
        if p.mode != Mode::Ski || !p.skis {
            self.track_gap = true;
            return;
        }
        let at = Vec3::new(p.pos.x, self.mesh_height(p.pos.x, p.pos.z), p.pos.z);
        let far = self.tracks.back().is_none_or(|l| l.pos.distance(at) > 0.6);
        if !far {
            return;
        }
        let start = self.track_gap || self.tracks.back().is_none_or(|l| l.pos.distance(at) > 3.0);
        self.track_gap = false;
        let n = self.terrain.normal(at.x, at.z);
        let flat = Vec3::new(p.heading.sin(), 0.0, -p.heading.cos());
        let side = flat.cross(n).normalize_or(Vec3::X);
        // a carved ski cuts a thin line; a skidding one scrapes a band; powder is
        // ploughed wide
        let powder = self.terrain.surface(at.x, at.z).powder;
        let width = 0.045 + 0.2 * self.skid() + 0.05 * powder;
        self.tracks.push_back(TrackPoint {
            pos: at,
            side,
            normal: n,
            start,
            width,
        });
        if self.tracks.len() > KEEP {
            self.tracks.pop_front();
            if let Some(f) = self.tracks.front_mut() {
                f.start = true;
            }
        }
    }

    fn step_descent(&mut self, p: Vec3) {
        let Some(mut d) = self.descent else { return };
        let now = self.stats.seconds;
        if d.started.is_nan() {
            if !self.resting && self.player.speed() > 2.0 {
                d.started = now;
                self.descent = Some(d);
            }
            return;
        }
        let t = now - d.started;
        let close = Vec2::new(p.x - d.target.x, p.z - d.target.z).length() < 30.0
            && (p.y - d.target.y).abs() < 15.0;
        if close {
            let bonus = if t <= d.par {
                (300.0 * d.par / t.max(1.0)).min(800.0)
            } else {
                60.0
            };
            self.stats.bonus += bonus;
            self.stats.descents += 1;
            let verdict = if t <= d.par { "under par" } else { "over par" };
            self.message = Some((
                "DESCENT".into(),
                format!(
                    "{}  (par {})  {verdict}  +{bonus:.0}  -  now climb to a cairn",
                    clock(t),
                    clock(d.par)
                ),
                5.0,
            ));
            self.play(&self.audio.clips.cairn, 0.7, 1.5);
            self.descent = None;
            self.line = None;
        } else if t > d.par * 3.0 {
            self.message = Some((
                "DESCENT LOST".into(),
                "the flare burns out  -  climb to a cairn".into(),
                3.0,
            ));
            self.descent = None;
            self.line = None;
        }
    }

    fn on_event(&mut self, e: Event, _was: Mode) {
        let clips = &self.audio.clips;
        let p = self.player.pos;
        match e {
            Event::Step { snow } => {
                let side = if self.rng.unit() < 0.5 { -1.0 } else { 1.0 };
                let ground = if snow > 0.3 {
                    compose::door::sfx::steps::Ground::Snow
                } else {
                    compose::door::sfx::steps::Ground::Rock
                };
                let effects = self.save.settings.effects;
                self.audio
                    .steps
                    .step(ground, (0.25 + 0.2 * snow) * effects, side);
                self.burst(p, 3, 0.4, [0.95, 0.97, 1.0, 0.35], 0.4);
            }
            Event::Plant { ice, at } => {
                let pitch = 0.9 + self.rng.unit() * 0.2;
                let clip = if ice {
                    &self.audio.clips.axe_ice
                } else {
                    &self.audio.clips.axe_rock
                };
                self.play_at(clip, at, 0.9, pitch);
                let col = if ice {
                    [0.75, 0.88, 1.0, 0.8]
                } else {
                    [0.5, 0.48, 0.45, 0.8]
                };
                self.burst(at, 10, 1.5, col, 0.08);
            }
            Event::Miss => self.play(&clips.click, 0.6, 0.7),
            Event::Slip => {
                self.message = Some(("YOUR GRIP FAILS".into(), String::new(), 2.0));
                self.play(&clips.axe_rock, 0.8, 0.6);
            }
            Event::Land { speed } => {
                self.play(&clips.land, (speed / 10.0).clamp(0.2, 1.0), 1.0);
                self.burst(
                    p,
                    20 + (speed * 3.0) as usize,
                    2.0 + speed * 0.2,
                    [0.95, 0.97, 1.0, 0.5],
                    0.5,
                );
                self.shake = self.shake.max((speed / 15.0).min(0.6));
            }
            Event::Crash { speed } => {
                self.play(&clips.crash, 1.0, 1.0);
                self.burst(p, 50, 4.0, [0.95, 0.97, 1.0, 0.6], 0.7);
                self.shake = 1.0;
                self.hurt_flash = (speed / 20.0).clamp(0.3, 1.0);
            }
            Event::Stumble => {
                self.play(&clips.land, 0.8, 0.8);
                self.burst(p, 30, 3.0, [0.95, 0.97, 1.0, 0.5], 0.6);
                self.shake = self.shake.max(0.5);
            }
            Event::Piton { at } => self.play_at(&clips.piton, at, 0.8, 1.0),
            Event::Unclip => self.play(&clips.click, 0.5, 1.3),
            Event::RopeCatch => {
                self.play(&clips.land, 0.6, 1.6);
                self.shake = 0.5;
            }
            Event::Jump => {}
            Event::Pole { good } => {
                let pitch = if good { 1.25 } else { 1.0 } + self.rng.unit() * 0.1;
                let effects = self.save.settings.effects;
                self.audio
                    .steps
                    .step(compose::door::sfx::steps::Ground::Snow, 0.25 * effects, 0.0);
                self.play(
                    &self.audio.clips.click,
                    if good { 0.35 } else { 0.15 },
                    pitch * 0.6,
                );
            }
            Event::Skis(on) => {
                self.play(&clips.click, 0.6, if on { 1.0 } else { 0.8 });
                self.message = Some((
                    if on { "SKIS ON" } else { "SKIS OFF" }.into(),
                    String::new(),
                    1.5,
                ));
            }
            Event::Tree => {
                self.play(&clips.crash, 0.8, 1.3);
                self.burst(p + Vec3::Y * 2.0, 60, 3.0, [0.95, 0.97, 1.0, 0.7], 0.6);
            }
        }
    }

    fn end_run(&mut self) {
        self.record_run();
        self.screen = Screen::Over;
        self.sel = 0;
    }

    /// Leaving a run from the pause menu (or closing the window) keeps it
    /// among the best runs, as one you turned back from.
    fn leave_run(&mut self) {
        if matches!(self.screen, Screen::Playing | Screen::Paused)
            || self.screen == (Screen::Settings { from_title: false })
        {
            self.cause = "turned back".into();
            self.record_run();
        }
    }

    fn record_run(&mut self) {
        let run = Run {
            score: self.stats.score(),
            summits: self.stats.summits,
            climbed: self.stats.climbed.round(),
            skied: self.stats.skied.round(),
            top_speed: self.stats.top_speed,
            airtime: self.stats.airtime,
            seconds: self.stats.seconds.round(),
            seed: self.save.seed,
            cause: self.cause.clone(),
        };
        self.made_list = self.save.record(run);
        self.save.store();
    }

    fn burst(&mut self, at: Vec3, n: usize, speed: f32, color: [f32; 4], size: f32) {
        for _ in 0..n {
            if self.puffs.len() >= 6000 {
                break;
            }
            let v = Vec3::new(
                self.rng.bipolar(),
                self.rng.unit() * 1.2,
                self.rng.bipolar(),
            ) * speed;
            self.puffs.push(Puff {
                pos: at + Vec3::Y * 0.2,
                vel: v,
                life: 0.0,
                max: 0.6 + self.rng.unit() * 1.2,
                size: size * (0.5 + self.rng.unit()),
                grow: size * 0.8,
                color,
                gravity: 3.0,
            });
        }
    }

    fn emit(&mut self, dt: f32) {
        let p = self.player.pos;
        // your breath in the cold air: quicker and heavier when you're spent
        if self.screen == Screen::Playing {
            self.breath -= dt;
            if self.breath <= 0.0 {
                let tired = 1.0 - self.player.stamina;
                self.breath = 3.2 - 2.0 * tired + self.rng.unit() * 0.6;
                let cold = (0.35 + 0.65 * (1.0 - self.warmth) + 0.3 * self.sky.storm).min(1.0);
                let seen = self.camera();
                let (eye, fwd) = (seen.pos, seen.forward());
                for _ in 0..5 {
                    if self.puffs.len() >= 6000 {
                        break;
                    }
                    self.puffs.push(Puff {
                        pos: eye + fwd * 0.3 - Vec3::Y * 0.14
                            + Vec3::new(self.rng.bipolar(), self.rng.bipolar(), self.rng.bipolar())
                                * 0.02,
                        vel: self.player.vel + fwd * (0.5 + 0.4 * self.rng.unit()) + Vec3::Y * 0.15,
                        life: 0.0,
                        max: 1.2 + self.rng.unit() * 0.6,
                        size: 0.04,
                        grow: 0.18,
                        color: [0.95, 0.97, 1.0, 0.18 * cold * (0.7 + 0.6 * tired)],
                        gravity: -0.05,
                    });
                }
            }
        }
        // ski spray: thrown off the edges by the force they turn with (none running
        // straight), out of the turn; powder throws clouds of it, ice a few chips
        if self.player.mode == Mode::Ski {
            let pl = &self.player;
            let sp = pl.speed();
            let under = self.terrain.surface(p.x, p.z);
            let kind = 1.0 + 2.0 * under.powder - 0.7 * under.ice.min(1.0);
            let rate = sp * (pl.carve + 0.6 * self.skid()) * 15.0 * kind;
            let n = (rate * dt + self.rng.unit()) as usize;
            let side = Vec3::new(pl.heading.cos(), 0.0, pl.heading.sin()) * -pl.carve_dir;
            let (vel, carve) = (pl.vel, pl.carve);
            for _ in 0..n {
                if self.puffs.len() >= 6000 {
                    break;
                }
                let v = vel * 0.3
                    + side * (2.0 + 4.0 * carve)
                    + Vec3::new(
                        self.rng.bipolar(),
                        1.0 + self.rng.unit() * 2.0,
                        self.rng.bipolar(),
                    ) * 1.5;
                self.puffs.push(Puff {
                    pos: p + Vec3::Y * 0.1,
                    vel: v,
                    life: 0.0,
                    max: (0.5 + self.rng.unit() * 0.8) * (1.0 + under.powder),
                    size: (0.12 + self.rng.unit() * 0.2) * (1.0 + 1.5 * under.powder),
                    grow: 0.6 * (1.0 + under.powder),
                    color: [0.95, 0.97, 1.0, 0.5],
                    gravity: 4.0 - 2.5 * under.powder,
                });
            }
        }
        // avalanche powder clouds, billowing
        let mut spawn: Vec<(Vec3, Vec3)> = Vec::new();
        for av in &self.avalanches.list {
            for pk in av.packets.iter().filter(|pk| pk.moving) {
                let sp = pk.vel.length();
                if self.rng.unit() < dt * (1.0 + sp * 0.4) {
                    spawn.push((pk.pos, pk.vel));
                }
            }
        }
        for (pos, vel) in spawn {
            if self.puffs.len() >= 6000 {
                break;
            }
            self.puffs.push(Puff {
                pos: pos
                    + Vec3::new(
                        self.rng.bipolar() * 3.0,
                        self.rng.unit() * 2.0,
                        self.rng.bipolar() * 3.0,
                    ),
                vel: vel * 0.6 + Vec3::Y * (1.0 + self.rng.unit() * 2.5),
                life: 0.0,
                max: 3.0 + self.rng.unit() * 3.0,
                size: 3.0 + self.rng.unit() * 4.0,
                grow: 4.0,
                color: [0.92, 0.94, 0.98, 0.35],
                gravity: -0.2,
            });
        }
        // storm spindrift streaming off the ground around you
        if self.sky.storm > 0.3 && self.rng.unit() < self.sky.storm * dt * 8.0 {
            let off = Vec3::new(self.rng.bipolar() * 25.0, 0.0, self.rng.bipolar() * 25.0);
            let at = p + off;
            let g = self.terrain.height(at.x, at.z);
            let w = self.sky.wind;
            self.puffs.push(Puff {
                pos: Vec3::new(at.x, g + 0.3, at.z),
                vel: Vec3::new(w.x, 0.5, w.y) * 0.8,
                life: 0.0,
                max: 2.0,
                size: 1.0 + self.rng.unit() * 1.5,
                grow: 2.5,
                color: [0.95, 0.97, 1.0, 0.18],
                gravity: -0.1,
            });
        }
        let wind = Vec3::new(self.sky.wind.x, 0.0, self.sky.wind.y);
        for q in &mut self.puffs {
            q.life += dt;
            q.vel.y -= q.gravity * dt;
            q.vel += (wind * 0.3 - q.vel) * (dt * 0.8).min(1.0);
            q.pos += q.vel * dt;
            q.size += q.grow * dt;
        }
        self.puffs.retain(|q| q.life < q.max);
    }

    fn intensity_now(&self) -> (f32, f32) {
        let p = &self.player;
        let alt = (p.pos.y / 1800.0).clamp(0.0, 1.0);
        let sp = p.speed();
        let base = match p.mode {
            Mode::Walk => 0.12 + (sp / 7.0).min(1.0) * 0.18,
            Mode::Climb | Mode::Hang => 0.3,
            Mode::Ski | Mode::Air => {
                let n = self.terrain.normal(p.pos.x, p.pos.z);
                ski_intensity(sp, n.y)
            }
            Mode::Tumble(_) => 0.85,
        };
        let i = base + self.sky.storm * 0.25 + alt * 0.12;
        let falling = if self.player.rope.is_none() {
            fall_danger(p, &self.terrain)
        } else {
            0.0
        };
        let danger = self
            .threat
            .danger
            .max(falling)
            // a fresh hurt jolts the music, low health alone doesn't hold it hostage
            .max(self.hurt_flash * 0.8)
            .max(if p.stamina <= 0.05 && p.mode == Mode::Climb {
                0.65
            } else {
                0.0
            });
        (i.clamp(0.0, 1.0), danger)
    }

    fn steer_audio(&mut self, dt: f32) {
        let f = &self.audio.foley;
        let playing = self.screen == Screen::Playing;
        let (i, danger) = if playing {
            self.intensity_now()
        } else {
            (0.0, 0.0)
        };
        // the music follows the run slowly: the door moves it there over bars, not with
        // every turn of speed
        let moment = Moment {
            intensity: i,
            danger,
            rest: !playing || self.resting || self.still > 10.0,
            altitude: (self.player.pos.y / 1800.0).clamp(0.0, 1.0),
        };
        self.audio.danger = danger;
        self.audio.music.tell(&moment, dt);
        let p = &self.player;
        let sp = if playing { p.speed() } else { 0.0 };
        // The air past the ears, and the storm's own wind and its gusts.
        self.audio.wind.speed.set(sp + 18.0 * self.sky.storm);
        self.audio.wind.gusts.set(0.3 + 0.7 * self.sky.storm);
        f.ski.set(if playing && p.mode == Mode::Ski {
            sp
        } else {
            0.0
        });
        f.carve.set(p.carve);
        // the snow under the skis: powder hushes them, ice rattles
        let under = self.terrain.surface(p.pos.x, p.pos.z);
        f.powder.set(under.powder);
        f.ice.set(under.ice);
        f.rumble.set(if playing { self.threat.rumble } else { 0.0 });
    }

    // ---------- drawing ----------

    /// The one look setting (`view::Look`): the sensitivity and invert chosen.
    fn look(&self) -> view::Look {
        view::Look {
            sensitivity: self.save.settings.sensitivity,
            invert: self.save.settings.invert,
        }
    }

    /// The free-fly camera's frame (F10 switches it, from where the eye
    /// is): whether it flies now, over the drawn snow.
    fn flying(&mut self, input: &Input, dt: f32) -> bool {
        let from = self.camera();
        let mut fly = self.fly;
        let on = fly
            .frame(input, &self.look(), from, dt, |x, z| self.drawn(x, z))
            .is_some();
        self.fly = fly;
        on
    }

    /// The vertical field of view in radians: the setting, widening with
    /// speed on skis.
    /// The drawn ground at (x, z): from the patch kept round the skier (a frame asks
    /// hundreds of times, and the height function costs microseconds each), or worked out
    /// where the view is elsewhere (the title's flight).
    fn drawn(&self, x: f32, z: f32) -> f32 {
        if self.near.inside(x, z) > 0.0 {
            self.near.ground(&self.terrain, x, z).0
        } else {
            crate::chunks::drawn_height(&self.terrain, x, z)
        }
    }

    /// Keeps the patch round the skier.
    fn keep_near(&mut self) {
        let p = self.player.pos;
        if self.near.inside(p.x, p.z) < 12.0 {
            self.near.centre_on(p.x, p.z);
        }
    }

    fn above_snow(&self, eye: Vec3) -> Vec3 {
        person::eye_above(&|x, z| self.drawn(x, z), eye)
    }

    /// The eye in a fall, from the ragdoll's: never under the snow, and a head
    /// lying on it sees from a forearm over it, along it.
    fn fall_eye(&self, eye: Vec3) -> Vec3 {
        let e = self.above_snow(eye + self.eye_shift + Vec3::Y * 0.15);
        Vec3::new(e.x, e.y.max(self.drawn(e.x, e.z) + 0.5), e.z)
    }

    fn fov(&self) -> f32 {
        let speed = if matches!(self.player.mode, Mode::Ski | Mode::Air)
            && self.screen == Screen::Playing
        {
            (self.player.speed() / 30.0).min(1.0) * 12.0
        } else {
            0.0
        };
        (self.save.settings.fov + speed).to_radians()
    }

    /// The view: from the skier's eyes, or (a scripted run's turntable)
    /// from a point circling them.
    fn camera(&self) -> view::Eye {
        let Some(angle) = self.orbit else {
            return self.eye_view();
        };
        let centre = match &self.ragdoll {
            Some(r) => r.pelvis().0,
            None => self.player.pos + Vec3::Y * 0.95,
        };
        let at = self.above_snow(centre + Vec3::new(angle.sin(), 0.2, angle.cos()) * 2.3);
        let to = centre - at;
        let pitch = (to.y / Vec2::new(to.x, to.z).length().max(0.1)).atan();
        eye(at, to.x.atan2(-to.z), pitch, 0.0)
    }

    /// The view from the skier's eyes.
    fn eye_view(&self) -> view::Eye {
        match self.screen {
            Screen::Title | Screen::Runs | Screen::Settings { from_title: true } => {
                // a slow flight around the start
                let t = self.title_t * 0.02;
                let c = middle(&self.terrain);
                let r = 900.0;
                let pos = Vec3::new(c.x + t.cos() * r, 0.0, c.z + t.sin() * r);
                let ground = self
                    .terrain
                    .height(pos.x, pos.z)
                    .max(self.terrain.height(c.x, c.z));
                let at = Vec3::new(pos.x, ground + 260.0, pos.z);
                let to = c + Vec3::Y * 200.0 - at;
                let yaw = to.x.atan2(-to.z);
                let pitch = (to.y / Vec2::new(to.x, to.z).length()).atan();
                eye(at, yaw, pitch, 0.0)
            }
            _ => {
                let p = &self.player;
                if let Some(r) = &self.ragdoll {
                    // In a fall the eyes are in the ragdoll's head, never under the snow.
                    return view::Eye::from_rotation(self.fall_eye(r.eyes().0), self.fall_view);
                }
                let mut at = p.eye();
                if let Mode::Tumble(_) = p.mode {
                    at.y -= 1.0;
                }
                // a stride's bob while walking; the knees soak up a landing
                if p.mode == Mode::Walk {
                    at.y += (self.time * 9.0).sin().abs() * (p.speed() / 6.0).min(1.0) * 0.045;
                }
                let s = self.shake;
                let jitter = Vec3::new(
                    (self.time * 41.0).sin(),
                    (self.time * 37.0).cos(),
                    (self.time * 29.0).sin(),
                ) * s
                    * 0.06;
                let at = self.above_snow(at + jitter);
                if let Some((lay, turn, up)) = self.rising {
                    let s = smoothstep(0.0, 1.0, up);
                    let e = view::Eye::from_rotation(
                        self.above_snow(lay.lerp(at, s)),
                        turn.slerp(view_turn(p.yaw, p.pitch, 0.0), s),
                    );
                    return view::Eye {
                        roll: e.roll * (1.0 - s),
                        ..e
                    };
                }
                eye(at, p.yaw, p.pitch + p.body_pitch(), p.roll)
            }
        }
    }

    fn rocks(&mut self) -> Vec<Instance> {
        let mut out = Vec::new();
        let seed = self.save.seed;
        for (key, c) in self.cairns_near() {
            let d = Vec2::new(c.x - self.player.pos.x, c.z - self.player.pos.z).length();
            if d > 2500.0 {
                continue;
            }
            // a cairn: stones stacked into a cone, a tall one on top
            let n = 9;
            for k in 0..n {
                // each stone's turn, size and tint its own draws
                let mut draw = Rng::new(cell3(u64::from(seed), 0xc0, key.0, key.1, k));
                let level = (k as f32 / n as f32 * 3.2).floor();
                let r = (1.0 - level / 3.5) * 0.9;
                let a = draw.unit() * std::f32::consts::TAU;
                let size = 0.9 - level * 0.18 + draw.unit() * 0.2;
                out.push(Instance {
                    pos: [
                        c.x + a.cos() * r,
                        c.y + level * 0.55 + 0.1,
                        c.z + a.sin() * r,
                    ],
                    scale: size,
                    yaw: a,
                    tint: draw.unit(),
                    snow: if self.visited.contains(&key) {
                        0.2
                    } else {
                        0.7
                    },
                });
            }
            out.push(Instance {
                pos: [c.x, c.y + 2.0, c.z],
                scale: 0.5,
                yaw: 0.3,
                tint: 0.5,
                snow: 0.3,
            });
        }
        // an avalanche's body: blocks of slab tumbling under the powder
        // (a tint far past 1 lifts the stone mesh's grey to packed snow)
        let eye = self.player.pos;
        for av in &self.avalanches.list {
            for (k, pk) in av.packets.iter().enumerate() {
                if pk.pos.distance(eye) > 1500.0 {
                    continue;
                }
                let sp = pk.vel.length();
                let mut draw = Rng::new(cell(0, 0xa7a1, k as i64, av.packets.len() as i64));
                out.push(Instance {
                    pos: (pk.pos - Vec3::Y * 0.2).to_array(),
                    scale: 1.2 + 1.6 * draw.unit(),
                    yaw: av.age * sp * 0.15 + draw.unit() * 6.0,
                    tint: 5.5,
                    snow: 1.0,
                });
            }
        }
        // the piton
        if let Some(r) = self.player.rope {
            out.push(Instance {
                pos: r.anchor.to_array(),
                scale: 0.06,
                yaw: 0.0,
                tint: 1.0,
                snow: 0.0,
            });
        }
        out
    }

    /// The rope's points, sagging from the piton to the harness (a small
    /// position-based chain laid over the ground).
    fn rope(&mut self) -> Vec<Vec3> {
        let p = &self.player;
        let Some(r) = p.rope else {
            self.rope_pts.clear();
            return Vec::new();
        };
        let harness = p.pos + Vec3::Y;
        let n = 24;
        if self.rope_pts.len() != n + 1 {
            self.rope_pts = (0..=n)
                .map(|k| r.anchor.lerp(harness, k as f32 / n as f32))
                .collect();
        }
        let len = r.length.max(r.anchor.distance(harness));
        let seg = len / n as f32;
        if let Some(f) = self.rope_pts.first_mut() {
            *f = r.anchor;
        }
        if let Some(l) = self.rope_pts.last_mut() {
            *l = harness;
        }
        for _ in 0..8 {
            for k in 1..n {
                if let Some(q) = self.rope_pts.get_mut(k) {
                    q.y -= 0.02;
                    let g = self.terrain.height(q.x, q.z) + 0.05;
                    q.y = q.y.max(g);
                }
            }
            for k in 0..n {
                let (Some(a), Some(b)) = (
                    self.rope_pts.get(k).copied(),
                    self.rope_pts.get(k + 1).copied(),
                ) else {
                    continue;
                };
                let d = b - a;
                let l = d.length();
                if l > seg && l > 1e-4 {
                    let corr = d * ((l - seg) / l * 0.5);
                    if k > 0
                        && let Some(q) = self.rope_pts.get_mut(k)
                    {
                        *q += corr;
                    }
                    if k + 1 < n
                        && let Some(q) = self.rope_pts.get_mut(k + 1)
                    {
                        *q -= corr;
                    }
                }
            }
        }
        self.rope_pts.clone()
    }

    /// Where every piece of gear is this frame: skis under the boots,
    /// poles and gloves swinging through their strokes, axes in the hands
    /// or in the ice.
    fn gear(&self) -> Vec<(Piece, GearInstance)> {
        let mut out = Vec::new();
        if matches!(
            self.screen,
            Screen::Title | Screen::Runs | Screen::Settings { from_title: true }
        ) {
            return out;
        }
        let p = &self.player;
        let seen = self.eye_view();
        let (eye, yaw) = (seen.pos, seen.yaw);
        let fwd = seen.forward();
        let right = seen.right();
        let up = right.cross(fwd);
        let flat = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
        let ski_flat = Vec3::new(p.heading.sin(), 0.0, -p.heading.cos());
        // wood, iron and leather show their own colours; the tint is the
        // sleeves' wool: undyed grey-brown loden
        let bare = [1.0; 4];
        let jacket = LODEN;
        // a frame from a position and the piece's up and forward
        let place = |origin: Vec3, y: Vec3, z: Vec3, tint: [f32; 4]| {
            let y = y.normalize_or(Vec3::Y);
            let z = (z - y * z.dot(y)).normalize_or(Vec3::Z);
            let x = y.cross(z);
            GearInstance {
                model: Mat4::from_cols(
                    x.extend(0.0),
                    y.extend(0.0),
                    z.extend(0.0),
                    origin.extend(1.0),
                )
                .to_cols_array_2d(),
                tint,
            }
        };
        for (at, yaw) in self.stones.values().flatten() {
            if at.distance(p.pos) < 1500.0 {
                let z = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
                out.push((Piece::Stone, place(*at, Vec3::Y + z * 0.04, z, [1.0; 4])));
            }
        }
        let tumbling = matches!(p.mode, Mode::Tumble(_));
        // a walking bob for the hands
        let bob = (self.time * 7.0).sin() * (p.speed() / 6.0).min(1.0) * 0.012;
        // The hands are the body's: held in front of it, below the eyes, wherever the
        // head looks (the mouse turns only the head), and turned with it in the air.
        let turn = p.body_turn();
        let ahead = turn * Vec3::new(p.heading.sin(), 0.0, -p.heading.cos());
        let side_of = turn * Vec3::new(p.heading.cos(), 0.0, p.heading.sin());
        let above = turn * Vec3::Y;
        let hand = |side: f32, f: f32, u: f32| {
            eye + side_of * (0.3 * side) + above * (u + bob * side) + ahead * f
        };
        // the forearm runs from the hand back down to the elbow, below the
        // shoulder: the sleeve follows it out of the view
        let forearm = |side: f32, grip: Vec3| grip - self.elbow(side, grip);
        if p.skis && !tumbling {
            let n = if p.mode == Mode::Air {
                Vec3::Y
            } else {
                self.terrain.normal(p.pos.x, p.pos.z)
            };
            let z = (ski_flat - n * ski_flat.dot(n)).normalize_or(ski_flat);
            let x = z.cross(n);
            // the skis tip onto their edges in a carve
            let lean = p.carve_dir * p.carve * 0.35;
            for side in [-1.0f32, 1.0] {
                let (at, along, up) = self.ski(side, lean);
                out.push((Piece::Ski, place(at, up, along, bare)));
            }
            // poles: trailing behind, or through a stroke
            let heading = z;
            let lat = x;
            for (k, side) in [(0usize, -1.0f32), (1, 1.0)] {
                let ground = |q: Vec3| Vec3::new(q.x, self.terrain.height(q.x, q.z), q.z);
                let trail = ground(p.pos + lat * (0.4 * side) - heading * 0.55) + Vec3::Y * 0.06;
                // hands forward, low in the view, as a skier holds them:
                // the same share of the view's height at any field of view
                let rest = -0.5 * 0.55 * (self.fov() * 0.5).tan();
                let (mut f, mut u) = (0.5, rest);
                let mut tip = trail;
                if let Some(st) = p.stroke
                    && (st.double || (st.side - side).abs() < 0.1)
                {
                    let planted = st.tips.get(k).copied().unwrap_or(trail);
                    let t = st.t;
                    if t < PLANT {
                        // reach forward and up to plant
                        let a = t / PLANT;
                        f = 0.5 + 0.12 * a;
                        u = rest + 0.08 * a;
                        tip = trail.lerp(planted, a)
                            + Vec3::Y * (0.25 * (a * std::f32::consts::PI).sin());
                    } else if t < PUSH {
                        // push down and back, out of sight
                        let a = (t - PLANT) / (PUSH - PLANT);
                        f = 0.62 - 0.47 * a;
                        u = rest + 0.08 - (0.63 + rest) * a;
                        tip = planted;
                    } else {
                        // and swing back to rest
                        let a = ((t - PUSH) / (STROKE - PUSH)).min(1.0);
                        f = 0.15 + 0.35 * a;
                        u = -0.55 + (0.55 + rest) * a;
                        tip = planted.lerp(trail, a)
                            + Vec3::Y * (0.2 * (a * std::f32::consts::PI).sin());
                    }
                }
                // a little inside the shoulders, where the fists show
                let grip = hand(side, f, u) - side_of * (0.06 * side);
                let axis = grip - tip;
                out.push((Piece::Pole, place(grip, axis, ahead, bare)));
                // the sleeve goes to the elbow; the fist turns round the pole
                let arm = forearm(side, grip).normalize_or(ahead);
                out.push((
                    Piece::Glove,
                    place(
                        grip - axis.normalize_or(Vec3::Y) * 0.07,
                        axis - arm * axis.dot(arm),
                        arm,
                        jacket,
                    ),
                ));
            }
        } else if let Some(r) = self.ragdoll.as_ref().filter(|_| p.skis) {
            // in a fall the skis and poles are where the ragdoll's are
            for i in 0..2 {
                if let Some((at, y, z)) = r.ski(i) {
                    out.push((Piece::Ski, place(at, y, z, bare)));
                }
            }
            for l in r.limbs().filter(|l| l.bone >= crate::body::POLE) {
                let (grip, tip) = (l.from.as_vec3(), l.to.as_vec3());
                out.push((Piece::Pole, place(grip, grip - tip, Vec3::Z, bare)));
            }
        } else if !tumbling {
            // the axes: in the ice where planted, in the hands otherwise
            for (k, side) in [(0usize, -1.0f32), (1, 1.0)] {
                match p.axes.get(k).copied().flatten() {
                    Some(at) => {
                        let wn = self.terrain.normal(at.x, at.z);
                        let into = -Vec3::new(wn.x, 0.0, wn.z).normalize_or(flat);
                        let y = (Vec3::Y + wn * 0.25).normalize_or(Vec3::Y);
                        // the pick's tip sits in the ice
                        let z = (into - y * into.dot(y)).normalize_or(into);
                        let origin = at - y * 0.47 - z * 0.2;
                        out.push((Piece::Axe, place(origin, y, z, bare)));
                        out.push((Piece::Glove, place(origin + y * 0.05, y, z, jacket)));
                    }
                    None => {
                        // a swing throws the pick forward along the look
                        let s = p.swing.get(k).copied().unwrap_or(0.0) / 0.25;
                        let swing = (s * std::f32::consts::PI).sin();
                        let grip = hand(side, 0.42 + 0.1 * swing, -0.38 + 0.08 * swing);
                        let y = (up * (0.8 - 0.7 * swing) + fwd * (0.6 + 0.6 * swing)
                            - right * (0.15 * side))
                            .normalize_or(up);
                        out.push((Piece::Axe, place(grip, y, fwd, bare)));
                        out.push((
                            Piece::Glove,
                            place(grip + y * 0.04, y, forearm(side, grip), jacket),
                        ));
                    }
                }
            }
        }
        out
    }

    /// Where ski `side` (-1 left, 1 right) lies: its binding, the way it
    /// points and its up, tipped onto its edge by `lean`. On the snow it is
    /// seated so that no part of it is under the surface.
    fn ski(&self, side: f32, lean: f32) -> (Vec3, Vec3, Vec3) {
        let p = &self.player;
        let flat = Vec3::new(p.heading.sin(), 0.0, -p.heading.cos());
        if p.mode == Mode::Air {
            // turned with the body about its middle
            let x = flat.cross(Vec3::Y);
            let (turn, middle) = (p.body_turn(), p.pos + Vec3::Y * crate::player::MIDDLE);
            let at = p.pos + x * (0.13 * side) + Vec3::Y * 0.01;
            return (middle + turn * (at - middle), turn * flat, turn * Vec3::Y);
        }
        // braking at a crawl the skis go into a wedge: tips in, tails out
        let wedge = if self.controls.move_z < -0.1 && p.mode == Mode::Ski {
            (1.0 - p.speed() / 7.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let flat = Quat::from_rotation_y(side * 0.3 * wedge) * flat;
        let n = self.terrain.normal(p.pos.x, p.pos.z);
        let x = (flat - n * flat.dot(n)).normalize_or(flat).cross(n);
        let under = p.pos + x * ((0.13 + 0.12 * wedge) * side);
        let (seat, along) = person::ski_seat(&|x, z| self.drawn(x, z), under, flat);
        let across = along.cross(Vec3::Y).normalize_or(x);
        let level = across.cross(along).normalize_or(Vec3::Y);
        // Tipped about the edge that is in the snow, so the edge does not sink.
        let up = (level * lean.cos() - across * lean.sin()).normalize_or(level);
        (
            seat + Vec3::Y * (0.012 + 0.04 * lean.sin().abs()),
            along,
            up,
        )
    }

    /// How the body stands under the eyes: the base of the neck, the
    /// trunk's direction up from the hips, the way the chest faces, the
    /// body's right, and the middle of the hips. The eyes are where the
    /// skiing puts them; the body hangs from them: the trunk leans forward
    /// with speed and more in a tuck, the hips go into a carve.
    fn torso(&self) -> (Vec3, Vec3, Vec3, Vec3, Vec3) {
        let p = &self.player;
        let eye = self.eye_view().pos;
        let on_skis = p.skis && matches!(p.mode, Mode::Ski | Mode::Air);
        // the body faces its own heading, whatever the head looks at (the mouse turns
        // only the head)
        let ahead = Vec3::new(p.heading.sin(), 0.0, -p.heading.cos());
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let tuck = if on_skis {
            self.controls.move_z.max(0.0)
        } else {
            0.0
        };
        let fast = if on_skis {
            (p.speed() / 25.0).min(1.0)
        } else {
            0.0
        };
        // a skier stands with the hips back and the knees forward
        // (and leans with the weight forward or back, a crouch, and Q/E)
        let forward = if on_skis {
            0.18 + 0.15 * p.fore + 0.3 * p.crouch
        } else {
            0.1
        } + 0.06 * fast
            + 0.3 * tuck;
        let into = if on_skis {
            p.carve_dir * p.carve * 0.16 + 0.2 * p.lean
        } else {
            0.0
        };
        // (turned in the air, all of it with the body)
        let turn = p.body_turn();
        let trunk = turn * (Vec3::Y + ahead * forward - right * into).normalize_or(Vec3::Y);
        // the head tips forward to look down: the eyes come out over the chest
        // (the neck is the body's: the head tilts on it, the body does not move)
        let neck = eye - turn * (Vec3::Y * 0.17 + ahead * 0.07);
        (neck, trunk, turn * ahead, turn * right, neck - trunk * 0.52)
    }

    /// Where the elbow of arm `side` (-1 left, 1 right) is when its hand is at `grip`.
    fn elbow(&self, side: f32, grip: Vec3) -> Vec3 {
        let (neck, trunk, ahead, right, _) = self.torso();
        let shoulder = neck - trunk * 0.05 + right * (0.2 * side);
        let pole = right * (0.55 * side) - Vec3::Y * 0.8 - ahead * 0.25;
        vehicles::body::two_bone(
            shoulder.as_dvec3(),
            grip.as_dvec3(),
            0.31,
            0.36,
            pole.as_dvec3(),
        )
        .as_vec3()
    }

    /// The skier's own body for this frame, with what gear the hands hold
    /// (`gear`, for where the mittens are).
    ///
    /// Second: the head alone, when the view is in it (not drawn).
    fn person(
        &self,
        gear: &[(Piece, GearInstance)],
    ) -> (crate::render::gear::Builder, crate::render::gear::Builder) {
        use crate::render::gear::Builder;
        let (mut out, mut unseen) = (Builder::default(), Builder::default());
        if self.screen != Screen::Playing && self.screen != Screen::Paused {
            return (out, unseen);
        }
        // the head is drawn only when it is not being looked out of
        let seen = self.orbit.is_some();
        if let Some(r) = &self.ragdoll {
            let mut body = person::fallen(r, seen);
            if !seen {
                // a forearm across the eyes would fill the view: it is felt, not seen
                let eye = self.fall_eye(r.eyes().0);
                for (w, e) in body.wrists.iter_mut().zip(body.elbows) {
                    if w.is_some_and(|w| w.distance(eye) < 0.45 || e.distance(eye) < 0.35) {
                        *w = None;
                    }
                }
            }
            person::figure(&mut out, &body);
            if !seen && let Some((at, up)) = person::fallen(r, true).head {
                person::head(&mut unseen, at, up, person::fallen(r, true).ahead);
            }
            return (out, unseen);
        }
        let p = &self.player;
        if matches!(p.mode, Mode::Tumble(_)) {
            return (out, unseen);
        }
        let (neck, trunk, ahead, right, pelvis) = self.torso();
        let on_skis = p.skis && matches!(p.mode, Mode::Ski | Mode::Air);
        let legs = if on_skis {
            Vec3::new(p.heading.sin(), 0.0, -p.heading.cos())
        } else {
            ahead
        };
        let (thigh, shin) = (0.46, 0.47);
        let mut sk = person::Skeleton {
            pelvis,
            neck,
            ahead,
            head: seen.then_some((neck + trunk * 0.2 + ahead * 0.02, Vec3::Y)),
            shoulders: [-1.0f32, 1.0].map(|side| neck - trunk * 0.05 + right * (0.2 * side)),
            elbows: [pelvis; 2],
            wrists: [None; 2],
            hips: [-1.0f32, 1.0].map(|side| pelvis + right * (0.1 * side)),
            knees: [pelvis; 2],
            ankles: [p.pos; 2],
            toes: [legs; 2],
            on_skis,
        };
        // the mittens are gear: the arms reach to where they are
        let mittens: Vec<Vec3> = gear
            .iter()
            .filter(|(piece, _)| *piece == Piece::Glove)
            .filter_map(|(_, g)| g.model.get(3))
            .map(|c| Vec3::new(c[0], c[1], c[2]))
            .collect();
        for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let hand = mittens.get(i).copied();
            let elbow = match hand {
                Some(h) => self.elbow(side, h),
                // no mitten drawn: the arm hangs, a little bent
                None => {
                    let shoulder = sk.shoulders.get(i).copied().unwrap_or(neck);
                    shoulder - trunk * 0.3 + right * (0.05 * side) - ahead * 0.03
                }
            };
            let ankle = if on_skis {
                let lean = p.carve_dir * p.carve * 0.35;
                let (at, along, ski_up) = self.ski(side, lean);
                if let Some(t) = sk.toes.get_mut(i) {
                    *t = along;
                }
                at + ski_up * 0.1
            } else {
                // a stride: one foot swings forward as the other goes back
                let pace = (p.speed() / 6.0).min(1.0);
                let swing = (self.time * 9.0).sin() * side * pace;
                let foot = p.pos + right * (0.11 * side) + ahead * (0.28 * swing);
                let lift = (-swing * side).max(0.0) * 0.07;
                Vec3::new(
                    foot.x,
                    self.terrain.height(foot.x, foot.z) + 0.1 + lift,
                    foot.z,
                )
            };
            let hip = sk.hips.get(i).copied().unwrap_or(pelvis);
            let knee = vehicles::body::two_bone(
                hip.as_dvec3(),
                ankle.as_dvec3(),
                thigh,
                shin,
                (legs + right * (0.12 * side)).as_dvec3(),
            )
            .as_vec3();
            let foot = knee + (ankle - knee).normalize_or(Vec3::NEG_Y) * shin as f32;
            let slots = [
                (&mut sk.elbows, elbow),
                (&mut sk.knees, knee),
                (&mut sk.ankles, foot),
            ];
            for (slot, v) in slots {
                if let Some(x) = slot.get_mut(i) {
                    *x = v;
                }
            }
            // no mitten gear on this hand: the whole arm with its own mitten
            if hand.is_none()
                && let Some(w) = sk.wrists.get_mut(i)
            {
                *w = Some(elbow - trunk * 0.3 + ahead * 0.12);
            }
        }
        person::figure(&mut out, &sk);
        if !seen {
            person::head(
                &mut unseen,
                neck + trunk * 0.2 + ahead * 0.02,
                Vec3::Y,
                ahead,
            );
        }
        (out, unseen)
    }

    fn particles(&self) -> Vec<Particle> {
        let mut out: Vec<Particle> = self
            .puffs
            .iter()
            .map(|q| {
                let f = q.life / q.max;
                let a = q.color[3] * (1.0 - f) * (f * 8.0).min(1.0);
                Particle {
                    pos: q.pos.to_array(),
                    size: q.size,
                    color: [q.color[0], q.color[1], q.color[2], a],
                }
            })
            .collect();
        // beacons: a fire burns on every cairn not yet reached, seen from
        // far off through the haze, so there is always somewhere to go
        if self.screen == Screen::Playing || self.screen == Screen::Paused {
            let eye = self.player.eye();
            for (key, c) in self.cairns.iter().filter_map(|(k, c)| c.map(|c| (k, c))) {
                if self.visited.contains(key) {
                    continue;
                }
                let d = c.distance(eye);
                if d > 4000.0 || d < 4.0 {
                    continue;
                }
                let flicker = 0.85
                    + 0.15 * (self.title_t * 13.0 + c.x).sin() * (self.title_t * 7.3 + c.z).cos();
                let top = c + Vec3::Y * 2.6;
                // lifted by its own size so the hill doesn't cut it in half
                let core = (0.6 + d * 0.004) * flicker;
                let halo = (1.5 + d * 0.012) * flicker;
                out.push(Particle {
                    pos: (top + Vec3::Y * core * 0.5).to_array(),
                    size: core,
                    color: [3.0, 1.4, 0.45, 0.9],
                });
                out.push(Particle {
                    pos: (top + Vec3::Y * halo * 0.5).to_array(),
                    size: halo,
                    color: [1.6, 0.6, 0.2, 0.35],
                });
            }
            // the descent's finish: a cold blue flare in the valley
            if let Some(d) = self.descent {
                let dist = d.target.distance(eye);
                let pulse = 0.8 + 0.2 * (self.title_t * 5.0).sin();
                let size = (1.0 + dist * 0.008) * pulse;
                out.push(Particle {
                    pos: (d.target + Vec3::Y * (3.0 + size * 0.5)).to_array(),
                    size,
                    color: [0.6, 1.4, 3.2, 0.9],
                });
                out.push(Particle {
                    pos: (d.target + Vec3::Y * (3.0 + size * 1.5)).to_array(),
                    size: size * 3.0,
                    color: [0.3, 0.7, 1.6, 0.3],
                });
            }
        }
        out
    }

    fn hud(&mut self, size: [u32; 2], scale: f32) -> Paint {
        let [w, h] = size.map(|v| v as f32);
        let dot = (scale * 2.0).max(2.0).round();
        let mut paint = Paint::new(Rect::new(0.0, 0.0, w, h), dot);
        match self.screen {
            Screen::Playing => self.draw_play(&mut paint, w, h, dot),
            Screen::Title => self.draw_title(&mut paint, w, h, dot),
            Screen::Paused | Screen::Settings { from_title: false } => {
                self.draw_play(&mut paint, w, h, dot);
                paint.rect(Rect::new(0.0, 0.0, w, h), rgb(0x0c0906).with_alpha(0.6));
            }
            Screen::Settings { from_title: true } | Screen::Runs => {
                paint.rect(Rect::new(0.0, 0.0, w, h), rgb(0x0c0906).with_alpha(0.6));
            }
            Screen::Over => {
                paint.rect(Rect::new(0.0, 0.0, w, h), rgb(0x100406).with_alpha(0.6));
            }
        }
        match self.screen {
            Screen::Runs => self.draw_runs(&mut paint, w, h, dot),
            Screen::Over => self.draw_over(&mut paint, w, h, dot),
            _ => {}
        }
        let menu = self.menu(h);
        if let Some(title) = menu.title {
            paint.dot = dot * 3.0;
            Self::centered(&mut paint, w, h * 0.2, title, rgb(0xefe9de));
            paint.dot = dot;
        }
        let rects = menu_rects(w, h, dot, menu.rows.len(), menu.top);
        for (i, (row, r)) in menu.rows.iter().zip(&rects).enumerate() {
            self.draw_row(&mut paint, row, *r, i == self.sel, dot);
        }
        if self.save.read_failed() {
            let warning = "Saving off: cannot read fjell.txt. Fix or move it, then restart.";
            Self::fit_dot(&mut paint, warning, w - 8.0 * dot);
            Self::label_centered(&mut paint, w, dot, warning, rgb(0xffcc88));
        }
        paint
    }

    fn centered(paint: &mut Paint, w: f32, y: f32, text: &str, color: Color) {
        let tw = paint.text_width(text);
        paint.text((w - tw) * 0.5, y, text, color);
    }

    /// Text over the world, on a dark band so it reads on bright snow.
    fn label(paint: &mut Paint, x: f32, y: f32, text: &str, color: Color) {
        if text.is_empty() {
            return;
        }
        let pad = paint.dot;
        let r = Rect::new(
            x - pad * 2.0,
            y - pad * 0.5,
            paint.text_width(text) + pad * 4.0,
            paint.line_height() + pad,
        );
        // the HUD blends in linear light: it takes a dark band to read on snow
        paint.rect(r, rgb(0x0c0906).with_alpha(0.8 * color.alpha.min(1.0)));
        paint.text(x, y, text, color);
    }

    /// `text` cut at its double spaces into lines `room` wide, centred,
    /// the last line's top at `bottom`, stacked upward.
    fn lines_up(paint: &mut Paint, w: f32, bottom: f32, text: &str, room: f32, color: Color) {
        let sep_w = paint.text_width("  ");
        let mut buf = String::with_capacity(text.len());
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        let mut cur_w = 0.0f32;
        for part in text.split("  ").filter(|p| !p.is_empty()) {
            let pw = paint.text_width(part);
            if let Some(last) = ranges.last_mut()
                && cur_w + sep_w + pw <= room
            {
                buf.push_str("  ");
                buf.push_str(part);
                last.1 = buf.len();
                cur_w += sep_w + pw;
            } else {
                let start = buf.len();
                buf.push_str(part);
                ranges.push((start, buf.len()));
                cur_w = pw;
            }
        }
        let lh = paint.line_height() * 1.2;
        let n = ranges.len() as f32;
        for (i, &(a, b)) in ranges.iter().enumerate() {
            if let Some(l) = buf.get(a..b) {
                Self::label_centered(paint, w, bottom - (n - 1.0 - i as f32) * lh, l, color);
            }
        }
    }

    fn label_centered(paint: &mut Paint, w: f32, y: f32, text: &str, color: Color) {
        let tw = paint.text_width(text);
        Self::label(paint, (w - tw) * 0.5, y, text, color);
    }

    /// Shrinks the font until `text` fits `room` pixels (never below one
    /// pixel a dot); returns the dot it had.
    fn fit_dot(paint: &mut Paint, text: &str, room: f32) -> f32 {
        let was = paint.dot;
        while paint.dot > 1.0 && paint.text_width(text) > room {
            paint.dot -= 1.0;
        }
        was
    }

    /// The menu on the screen now: its title, its rows and where they start.
    fn menu(&self, h: f32) -> Menu {
        let s = &self.save.settings;
        let button = |t: &str| Row::Button(t.to_string());
        let (title, rows, top) = match self.screen {
            Screen::Playing => (None, Vec::new(), 0.0),
            Screen::Title => (
                None,
                vec![
                    if self.starting {
                        button("Finding a line down...  (click or Esc: never mind)")
                    } else {
                        button("Begin")
                    },
                    Row::Stepper(format!("World {}  -  click for a new one", self.save.seed)),
                    button("Settings"),
                    button("Best runs"),
                    button("Quit"),
                ],
                h * 0.42,
            ),
            Screen::Paused => (
                Some("PAUSED"),
                ["Resume", "Settings", "Restart run", "Main menu", "Quit"]
                    .map(button)
                    .into(),
                h * 0.38,
            ),
            Screen::Settings { .. } => (
                Some("SETTINGS"),
                vec![
                    Row::Slider("Master volume".into(), s.master),
                    Row::Slider("Music".into(), s.music),
                    Row::Slider("Effects".into(), s.effects),
                    Row::Slider(
                        format!("Mouse speed {:.2}", s.sensitivity),
                        (s.sensitivity - SENS.0) / (SENS.1 - SENS.0),
                    ),
                    Row::Button(format!(
                        "Invert look: {}",
                        if s.invert { "yes" } else { "no" }
                    )),
                    Row::Slider(
                        format!("Field of view {:.0}", s.fov),
                        (s.fov - FOV.0) / (FOV.1 - FOV.0),
                    ),
                    button("Back"),
                ],
                h * 0.34,
            ),
            Screen::Runs => (None, vec![button("Back")], h * 0.86),
            Screen::Over => (
                None,
                ["Climb again", "Main menu"].map(button).into(),
                h * 0.62,
            ),
        };
        Menu { title, rows, top }
    }

    fn draw_row(&self, paint: &mut Paint, row: &Row, r: Rect, on: bool, dot: f32) {
        let text_c = if on { rgb(0xfff8ec) } else { rgb(0xc8bca8) };
        paint.rect(r.shrink(2.0), rgb(0x0c0906).with_alpha(0.8));
        if on {
            // the chosen row: oxblood, edged in ochre like a painted board
            let inner = r.shrink(2.0);
            paint.rect(inner, rgb(0x6e2410).with_alpha(0.92));
            for y in [inner.y, inner.y + inner.h - dot * 0.5] {
                paint.rect(Rect::new(inner.x, y, inner.w, dot * 0.5), rgb(0xb88a3c));
            }
        }
        let ty = r.y + (r.h - paint.line_height()) * 0.5;
        match row {
            Row::Button(t) => {
                let tw = paint.text_width(t);
                paint.text(r.x + (r.w - tw) * 0.5, ty, t, text_c);
            }
            Row::Slider(t, v) => {
                paint.text(r.x + 4.0 * dot, ty, t, text_c);
                let bar = slider_bar(r);
                paint.rect(bar, rgb(0x000000).with_alpha(0.6));
                paint.rect(
                    Rect::new(bar.x, bar.y, bar.w * v.clamp(0.0, 1.0), bar.h),
                    rgb(0xd4c8b4).with_alpha(0.9),
                );
                let kx = bar.x + bar.w * v.clamp(0.0, 1.0);
                paint.rect(
                    Rect::new(kx - dot, r.y + r.h * 0.2, dot * 2.0, r.h * 0.6),
                    rgb(0xfff8ec),
                );
            }
            Row::Stepper(t) => {
                let (less, more) = stepper_arrows(r);
                for (b, a) in [(less, "<"), (more, ">")] {
                    paint.rect(b.shrink(dot), rgb(0x000000).with_alpha(0.5));
                    let aw = paint.text_width(a);
                    paint.text(b.x + (b.w - aw) * 0.5, ty, a, text_c);
                }
                let room = more.x - less.right() - 2.0 * dot;
                let was = Self::fit_dot(paint, t, room);
                let tw = paint.text_width(t);
                let y = r.y + (r.h - paint.line_height()) * 0.5;
                paint.text(r.x + (r.w - tw) * 0.5, y, t, text_c);
                paint.dot = was;
            }
        }
    }

    fn draw_title(&self, paint: &mut Paint, w: f32, h: f32, dot: f32) {
        paint.rect(
            Rect::new(0.0, 0.0, w, h * 0.6),
            rgb(0x000000).with_alpha(0.15),
        );
        paint.dot = (dot * 7.0).min((h * 0.2 / 9.0).floor()).max(dot).round();
        let big = paint.dot;
        Self::centered(paint, w, h * 0.1, "FJELL", rgb(0xf3eee4));
        paint.dot = dot;
        Self::label_centered(
            paint,
            w,
            h * 0.1 + 10.0 * big,
            "climb the black mountains  -  ski down alive",
            rgb(0xc8bca8),
        );
        let help = "W/S walk  A/D turn  mouse look (the head only)  LMB/RMB axes  SPACE jump  G skis  Q/E lean  UP/DOWN weight  C/CTRL crouch (on a rope: lower)  SHIFT pole  R piton  F unclip  ESC pause";
        Self::lines_up(paint, w, h - 14.0 * dot, help, w - 8.0 * dot, rgb(0xd2c8b6));
    }

    fn draw_runs(&self, paint: &mut Paint, w: f32, h: f32, dot: f32) {
        paint.dot = dot * 3.0;
        Self::centered(paint, w, h * 0.1, "BEST RUNS", rgb(0xefe9de));
        paint.dot = dot;
        // eleven lines between a fifth and five sixths of the way down
        let room = h * 0.84 - h * 0.22;
        while paint.dot > 1.0 && paint.line_height() * 1.3 * 11.0 > room {
            paint.dot -= 1.0;
        }
        let lh = paint.line_height() * 1.3;
        let mut y = h * 0.22;
        Self::centered(
            paint,
            w,
            y,
            " score  top   climb     ski   km/h      world  end",
            rgb(0x988a76),
        );
        y += lh;
        if self.save.runs.is_empty() {
            Self::centered(paint, w, y, "no runs yet", rgb(0xaa9c88));
        }
        let mut line = String::with_capacity(64);
        for r in &self.save.runs {
            line.clear();
            let _ = write!(
                line,
                "{:>6}  {:>3}  {:>5.0}m  {:>5.0}m  {:>5.0}  {:>9}  {}",
                r.score,
                r.summits,
                r.climbed,
                r.skied,
                r.top_speed * 3.6,
                r.seed,
                r.cause
            );
            Self::centered(paint, w, y, &line, rgb(0xddd3c2));
            y += lh;
        }
        paint.dot = dot;
    }

    fn draw_over(&self, paint: &mut Paint, w: f32, h: f32, dot: f32) {
        paint.dot = dot * 3.0;
        Self::centered(paint, w, h * 0.16, "THE MOUNTAIN TOOK YOU", rgb(0xd8c8c8));
        paint.dot = dot;
        let s = &self.stats;
        let mut buf = String::with_capacity(96);
        let mut y = h * 0.28;
        let step = 11.0 * dot * 1.3;
        let col = rgb(0xd2c8b6);
        let put = |paint: &mut Paint, buf: &mut String, y: &mut f32, args: fmt::Arguments<'_>| {
            buf.clear();
            let _ = buf.write_fmt(args);
            Self::centered(paint, w, *y, buf, col);
            *y += step;
        };
        put(paint, &mut buf, &mut y, format_args!("You {}.", self.cause));
        y += step;
        put(paint, &mut buf, &mut y, format_args!("Score {}", s.score()));
        put(
            paint,
            &mut buf,
            &mut y,
            format_args!(
                "Summits {}   Descents {}   Rune stones {}   Climbed {:.0} m   Skied {:.0} m",
                s.summits, s.descents, s.runes, s.climbed, s.skied
            ),
        );
        put(
            paint,
            &mut buf,
            &mut y,
            format_args!(
                "Top speed {:.0} km/h   Air {:.1} s   Time {}",
                s.top_speed * 3.6,
                s.airtime,
                clock(s.seconds)
            ),
        );
        if self.made_list {
            Self::centered(paint, w, y, "A best run.", col);
        }
    }
    fn draw_play(&mut self, paint: &mut Paint, w: f32, h: f32, dot: f32) {
        let ppos = self.player.pos;
        let way = self.heading_mark();
        let goal = self.searching.is_none().then(|| self.goal()).flatten();
        let stone = self
            .stones_near()
            .filter(|(k, _, _)| !self.found.contains(k))
            .map(|(_, at, _)| at)
            .filter(|at| at.distance_squared(ppos) < 600.0 * 600.0)
            .min_by(|a, b| a.distance_squared(ppos).total_cmp(&b.distance_squared(ppos)));
        let p = &self.player;
        let mut buf = String::with_capacity(96);
        let white = rgb(0xefe9de);
        let dim = rgb(0xc8bca8);
        // crosshair: brackets when an axe would bite
        let (cx, cy) = (w * 0.5, h * 0.5);
        let aim = self
            .terrain
            .ray(p.eye(), p.look(), 2.4)
            .map(|q| self.terrain.normal(q.x, q.z).y < 0.88)
            .unwrap_or(false);
        if aim && !p.skis {
            let s = 8.0 * dot;
            paint.line(
                (cx - s, cy - s),
                (cx - s, cy + s),
                dot * 0.5,
                white.with_alpha(0.8),
            );
            paint.line(
                (cx + s, cy - s),
                (cx + s, cy + s),
                dot * 0.5,
                white.with_alpha(0.8),
            );
        } else {
            paint.rect(
                Rect::new(cx - dot * 0.5, cy - dot * 0.5, dot, dot),
                white.with_alpha(0.6),
            );
        }
        // compass along the top, with the nearest unclimbed cairn
        let cw = w * 0.4;
        let x0 = (w - cw) * 0.5;
        let y0 = 12.0 * dot;
        paint.rect(
            Rect::new(x0, y0 + 10.0 * dot, cw, dot),
            rgb(0x0c0906).with_alpha(0.8),
        );
        let fov = 1.6;
        let mark = |paint: &mut Paint, angle: f32, label: &str, c: Color| {
            let d = angle_delta(p.yaw, angle);
            if d.abs() < fov * 0.5 {
                let x = x0 + (d / fov + 0.5) * cw;
                let tw = paint.text_width(label);
                Self::label(paint, x - tw * 0.5, y0, label, c);
            }
        };
        for (a, l) in [
            (0.0, "N"),
            (std::f32::consts::FRAC_PI_2, "E"),
            (std::f32::consts::PI, "S"),
            (std::f32::consts::PI * 1.5, "W"),
        ] {
            mark(paint, a, l, white);
        }
        // the goal, on the compass (the way to it) and in words
        if self.searching.is_some() {
            Self::label_centered(
                paint,
                w,
                y0 + 14.0 * dot,
                "finding a line down from the summit",
                dim,
            );
        } else if let Some(goal) = goal {
            let d = goal.at() - p.pos;
            let (far, rise) = (Vec2::new(d.x, d.z).length(), d.y);
            buf.clear();
            let (sign, col) = match goal {
                Goal::Climb(key, _) => {
                    let _ = write!(
                        buf,
                        "climb to {}  {far:.0} m  {rise:+.0} m",
                        cairn_name(self.save.seed, key.0, key.1)
                    );
                    ("^", dim)
                }
                Goal::Ski(ds) => {
                    let t = if ds.started.is_nan() { 0.0 } else { self.stats.seconds - ds.started };
                    let _ = write!(
                        buf,
                        "ski down to the flare  {far:.0} m  {rise:+.0} m   {}  par {}",
                        clock(t),
                        clock(ds.par)
                    );
                    ("v", if t <= ds.par { rgb(0x8cc8ff) } else { rgb(0xd08070) })
                }
            };
            let sc = if sign == "v" { rgb(0x4aa8ff) } else { rgb(0xd03020) };
            let w2 = way.unwrap_or(goal.at()) - p.pos;
            mark(paint, w2.x.atan2(-w2.z), sign, sc);
            Self::label_centered(paint, w, y0 + 14.0 * dot, &buf, col);
        }
        // a rune stone close by shows on the compass
        if let Some(at) = stone {
            let d = at - p.pos;
            mark(paint, d.x.atan2(-d.z), "*", rgb(0xb070e0));
        }
        // bars: stamina, warmth, health
        let bw = 120.0 * dot * 0.5;
        let bx = 14.0 * dot;
        let mut by = h - 40.0 * dot;
        for (label, v, c) in [
            ("STAMINA", p.stamina, rgb(0xe8e0d0)),
            ("WARMTH", self.warmth, rgb(0x6aa8e0)),
            ("HEALTH", p.health, rgb(0xa8321e)),
        ] {
            let r = Rect::new(bx + 8.0 * 6.0 * dot, by + 3.0 * dot, bw, 3.0 * dot);
            paint.rect(
                Rect::new(
                    bx - 2.0 * dot,
                    by - dot * 0.5,
                    r.right() - bx + 4.0 * dot,
                    11.0 * dot,
                ),
                rgb(0x0c0906).with_alpha(0.8),
            );
            paint.text(bx, by, label, dim);
            paint.rect(r, rgb(0x000000).with_alpha(0.6));
            paint.rect(
                Rect::new(r.x, r.y, r.w * v.clamp(0.0, 1.0), r.h),
                c.with_alpha(0.85),
            );
            by += 11.0 * dot;
        }
        // numbers: altitude, speed, pitons
        let rx = w - 14.0 * dot;
        let mut right = |paint: &mut Paint, y: f32, col: Color, args: fmt::Arguments<'_>| {
            buf.clear();
            let _ = buf.write_fmt(args);
            let tw = paint.text_width(&buf);
            Self::label(paint, rx - tw, y, &buf, col);
        };
        right(paint, h - 40.0 * dot, white, format_args!("{:.0} m", p.pos.y));
        if p.skis || p.speed() > 8.0 {
            right(paint, h - 29.0 * dot, white, format_args!("{:.0} km/h", p.speed() * 3.6));
        }
        let roped = if p.rope.is_some() { "  roped" } else { "" };
        right(paint, h - 18.0 * dot, dim, format_args!("pitons {}{roped}", p.pitons));
        right(paint, 12.0 * dot, white, format_args!("{}", self.stats.score()));
        // what you can do now
        let hint = match p.mode {
            Mode::Climb => {
                let n = p.axes.iter().flatten().count();
                if n == 1 {
                    "one axe! swing the other (LMB/RMB)  -  R piton"
                } else {
                    "aim higher and swing  -  SPACE over the top / kick off"
                }
            }
            Mode::Hang => "on the rope: W climb  S/CTRL lower  LMB/RMB grab the wall  F unclip",
            Mode::Ski => {
                "SHIFT pole  W skate/tuck  A/D carve  S brake  Q/E lean  UP/DOWN weight  C/CTRL crouch  SPACE jump  G skis off"
            }
            Mode::Air if p.skis => {
                "UP/DOWN pitch  Q/E roll  A/D spin  C tuck  -  turn back before you land"
            }
            Mode::Tumble(_) => "S drag your hands and heels to stop the slide",
            Mode::Walk if aim => "LMB/RMB swing your axes into the wall",
            Mode::Walk if self.resting => "resting at the cairn",
            _ => "",
        };
        if !hint.is_empty() {
            // between the bars on the left and the numbers on the right
            let room = w - 2.0 * (bx + 8.0 * 6.0 * dot + bw + 4.0 * dot);
            Self::lines_up(paint, w, h - 14.0 * dot, hint, room, dim);
        }
        // messages: summit names, warnings
        if let Some((title, sub, t)) = &self.message {
            let a = t.min(1.0);
            paint.dot = dot * 3.0;
            Self::label_centered(paint, w, h * 0.22, title, rgb(0xf3eee4).with_alpha(a));
            paint.dot = dot;
            Self::label_centered(
                paint,
                w,
                h * 0.22 + 36.0 * dot,
                sub,
                rgb(0xddd3c2).with_alpha(a),
            );
        }
    }

    fn frame_menus(&mut self, ctx: &mut Ctx, input: &mut Input) {
        let [w, h] = input.size.map(|v| v as f32);
        let dot = (input.scale as f32 * 2.0).max(2.0).round();
        let menu = self.menu(h);
        let n = menu.rows.len();
        if n == 0 {
            return;
        }
        let rects = menu_rects(w, h, dot, n, menu.top);
        self.sel = self.sel.min(n - 1);
        if pressed(input, UP) {
            self.sel = (self.sel + n - 1) % n;
            self.play(&self.audio.clips.click, 0.4, 1.0);
        }
        if pressed(input, DOWN) {
            self.sel = (self.sel + 1) % n;
            self.play(&self.audio.clips.click, 0.4, 1.0);
        }
        let mut hits = Vec::new();
        if pressed(input, LEFT) {
            hits.push(Hit::Less(self.sel));
        }
        if pressed(input, RIGHT) {
            hits.push(Hit::More(self.sel));
        }
        // (while Begin waits, Enter or Space again keeps waiting: only a click on the
        // row or Esc gives up)
        if pressed(input, OK) && !(self.screen == Screen::Title && self.starting) {
            hits.push(Hit::Row(self.sel));
        }
        // the mouse: hover picks a row, a click acts on what it lands on,
        // a slider follows a held button, the wheel steps the row under it
        let left = Button::Mouse(MouseButton::Left);
        if !input.held(left) {
            self.drag = None;
        }
        if let Some([x, y]) = input.cursor {
            let over = rects.iter().position(|r| r.contains((x, y)));
            if let Some(i) = over
                && input.cursor_delta != [0.0, 0.0]
            {
                self.sel = i;
            }
            if let (Some(i), Some(row), Some(r)) = (
                over,
                over.and_then(|i| menu.rows.get(i)),
                over.and_then(|i| rects.get(i)),
            ) {
                if input.pressed(left) {
                    self.sel = i;
                    let hit = row_hit(row, *r, i, x);
                    if matches!(hit, Hit::Bar(..)) {
                        self.drag = Some(i);
                    }
                    hits.push(hit);
                }
                let wheel = input.wheel[1];
                if wheel > 0.0 {
                    hits.push(Hit::More(i));
                } else if wheel < 0.0 {
                    hits.push(Hit::Less(i));
                }
            }
            if let Some(i) = self.drag
                && !input.pressed(left)
                && let Some(r) = rects.get(i)
            {
                let bar = slider_bar(*r);
                hits.push(Hit::Bar(i, ((x - bar.x) / bar.w).clamp(0.0, 1.0)));
            }
        }
        // What the hits and Escape decided is carried out here: leaving the game.
        let mut quit = false;
        for hit in hits {
            quit |= self.act(hit);
        }
        if (pressed(input, BACK) && self.back()) || quit {
            ctx.exit();
        }
    }

    /// What a menu does when one of its rows is hit; true when that leaves the game.
    fn act(&mut self, hit: Hit) -> bool {
        let row = hit.row();
        let step = match hit {
            Hit::Less(_) => -1.0,
            Hit::More(_) => 1.0,
            Hit::Row(_) | Hit::Bar(..) => 0.0,
        };
        match self.screen {
            // While Begin waits for the line down nothing else on the title is taken (the run
            // would start over whatever was opened); the waiting row itself gives up waiting.
            Screen::Title if self.starting => self.starting = hit != Hit::Row(0),
            Screen::Title => match (row, hit) {
                (0, Hit::Row(_)) => self.begin_run(),
                (1, Hit::Less(_) | Hit::More(_)) => {
                    self.set_seed(self.save.seed.wrapping_add_signed(step as i32));
                }
                (1, Hit::Row(_)) => {
                    let s = self.rng.below(1_000_000) as u32;
                    self.set_seed(s);
                }
                (2, Hit::Row(_)) => self.show(Screen::Settings { from_title: true }, 0),
                (3, Hit::Row(_)) => self.show(Screen::Runs, 0),
                (4, Hit::Row(_)) => return true,
                _ => {}
            },
            Screen::Paused => match (row, hit) {
                (0, Hit::Row(_)) => self.screen = Screen::Playing,
                (1, Hit::Row(_)) => self.show(Screen::Settings { from_title: false }, 0),
                (2, Hit::Row(_)) => {
                    self.leave_run();
                    self.begin_run();
                }
                (3, Hit::Row(_)) => {
                    self.leave_run();
                    self.show(Screen::Title, 0);
                }
                (4, Hit::Row(_)) => {
                    self.leave_run();
                    return true;
                }
                _ => {}
            },
            Screen::Settings { .. } => {
                let s = &mut self.save.settings;
                // a slider row: a click or drag sets it, arrows and the wheel step it
                let set = |v: &mut f32, (lo, hi): (f32, f32), by: f32| match hit {
                    Hit::Bar(_, f) => *v = lo + (hi - lo) * f,
                    _ => *v = (*v + step * by).clamp(lo, hi),
                };
                match row {
                    0 => set(&mut s.master, (0.0, 1.0), 0.1),
                    1 => set(&mut s.music, (0.0, 1.0), 0.1),
                    2 => set(&mut s.effects, (0.0, 1.0), 0.1),
                    3 => set(&mut s.sensitivity, SENS, 0.15),
                    4 => s.invert = !s.invert,
                    5 => set(&mut s.fov, FOV, 5.0),
                    _ => return matches!(hit, Hit::Row(_)) && self.back(),
                }
                self.apply_settings();
            }
            Screen::Runs => return matches!(hit, Hit::Row(_)) && self.back(),
            Screen::Over => match (row, hit) {
                (0, Hit::Row(_)) => self.begin_run(),
                (1, Hit::Row(_)) => self.show(Screen::Title, 0),
                _ => {}
            },
            Screen::Playing => {}
        }
        false
    }

    /// Escape: one screen back; true when that leaves the game.
    fn back(&mut self) -> bool {
        match self.screen {
            // Esc while Begin waits gives up waiting; otherwise it leaves.
            Screen::Title if self.starting => self.starting = false,
            Screen::Title => return true,
            Screen::Paused => self.screen = Screen::Playing,
            Screen::Settings { from_title } => {
                self.save.store();
                match from_title {
                    true => self.show(Screen::Title, 2),
                    false => self.show(Screen::Paused, 1),
                }
            }
            Screen::Runs => self.show(Screen::Title, 3),
            Screen::Over => self.show(Screen::Title, 0),
            Screen::Playing => {}
        }
        false
    }

    /// Opens `screen` with its row `sel` chosen.
    fn show(&mut self, screen: Screen, sel: usize) {
        self.screen = screen;
        self.sel = sel;
    }
}

/// Mouse speed and field of view: their least and greatest.
const SENS: (f32, f32) = (0.15, 3.0);
const FOV: (f32, f32) = (50.0, 110.0);

/// A menu: a title over it, its rows, and the top of the first row.
struct Menu {
    title: Option<&'static str>,
    rows: Vec<Row>,
    top: f32,
}

/// A menu row: how it is drawn and what a click on it does.
enum Row {
    /// Acts when clicked.
    Button(String),
    /// A value 0..1 on a bar: click or drag on the bar to set it.
    Slider(String, f32),
    /// Arrows either side step it; a click in the middle acts.
    Stepper(String),
}

/// What a click, key or wheel did to row `n`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Row(usize),
    /// A slider set to 0..1.
    Bar(usize, f32),
    Less(usize),
    More(usize),
}

impl Hit {
    fn row(self) -> usize {
        match self {
            Hit::Row(i) | Hit::Bar(i, _) | Hit::Less(i) | Hit::More(i) => i,
        }
    }
}

/// The rows of a menu of `n` rows from `top` down, centred, kept on the
/// screen however short it is.
fn menu_rects(w: f32, h: f32, dot: f32, n: usize, top: f32) -> Vec<Rect> {
    let lh = 11.0 * dot * 1.6;
    let rw = (52.0 * 6.0 * dot).min(w - 8.0 * dot);
    let top = top.min(h - (n as f32 + 0.5) * lh).max(0.0);
    (0..n)
        .map(|i| Rect::new((w - rw) * 0.5, top + i as f32 * lh, rw, lh))
        .collect()
}

/// A slider row's bar: the right half of the row.
fn slider_bar(r: Rect) -> Rect {
    Rect::new(r.x + r.w * 0.5, r.y + r.h * 0.35, r.w * 0.46, r.h * 0.3)
}

/// A stepper row's two arrow buttons, at its ends.
fn stepper_arrows(r: Rect) -> (Rect, Rect) {
    let aw = r.h * 1.6;
    (
        Rect::new(r.x, r.y, aw, r.h),
        Rect::new(r.right() - aw, r.y, aw, r.h),
    )
}

/// Where a click at `x` on row `i` landed.
fn row_hit(row: &Row, r: Rect, i: usize, x: f32) -> Hit {
    match row {
        Row::Button(_) => Hit::Row(i),
        Row::Slider(..) => {
            let bar = slider_bar(r);
            // the bar's ends are easy to hit: a little slack either side
            if x >= bar.x - r.h * 0.5 {
                Hit::Bar(i, ((x - bar.x) / bar.w).clamp(0.0, 1.0))
            } else {
                Hit::Row(i)
            }
        }
        Row::Stepper(_) => {
            let (less, more) = stepper_arrows(r);
            if x < less.right() {
                Hit::Less(i)
            } else if x >= more.x {
                Hit::More(i)
            } else {
                Hit::Row(i)
            }
        }
    }
}

impl Controls {
    /// Triggers act like buttons: a pull is a press only on the way down.
    fn with_triggers(mut self, now: [bool; 2], before: Controls) -> Controls {
        for (i, on) in now.iter().enumerate() {
            let was = before.axe_held.get(i).copied().unwrap_or(false);
            if *on
                && !was
                && let Some(a) = self.axe.get_mut(i)
            {
                *a = true;
            }
        }
        self.axe_held = now;
        self
    }
}

impl Game for Fjell {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        if ctx.window().is_none() && ctx.offscreen().is_none() {
            // headless: the game runs, nothing is drawn
            return Ok(());
        }
        let r = Renderer::new(ctx, self.terrain).map_err(String::from)?;
        self.renderer = Some(r);
        Ok(())
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        if let Some(r) = self.renderer.as_mut()
            && let Err(e) = r.resize(size)
        {
            eprintln!("fjell: {e}");
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        self.title_t += dt;
        if self.scripted {
            if input.take(Button::Key(KeyCode::F9)) {
                self.trip = true;
            }
            if input.take(Button::Key(KeyCode::F8)) {
                self.orbit = Some(self.orbit.map_or(0.0, |a| a + std::f32::consts::FRAC_PI_3));
            }
            if input.take(Button::Key(KeyCode::F6)) {
                self.point_shade = !self.point_shade;
            }
            if input.take(Button::Key(KeyCode::F7)) {
                self.orbit = None;
            }
        }
        self.poll_begin();
        let playing = self.screen == Screen::Playing;
        ctx.capture(if playing {
            Capture::Locked
        } else {
            Capture::Off
        });
        if playing {
            if input.take(Button::Key(KeyCode::Escape))
                || pad_pressed(input, Pad::Start)
                || !input.focused
            {
                self.screen = Screen::Paused;
                self.sel = 0;
            } else if self.flying(input, dt) {
                // the fly camera has the keys and the mouse; the run waits
            } else {
                // look: mouse and the right stick
                let look = self.look();
                let inv = if self.save.settings.invert { -1.0 } else { 1.0 };
                // (the head only, within the neck's reach of the body)
                let turn = look.turn(input);
                self.player.look_by(turn.x);
                self.player.pitch += turn.y;
                for pad in &input.pads {
                    self.player
                        .look_by(pad.right[0] * 2.4 * dt * self.save.settings.sensitivity);
                    self.player.pitch +=
                        pad.right[1] * 1.8 * dt * self.save.settings.sensitivity * inv;
                }
                self.player.pitch = self.player.pitch.clamp(-1.5, 1.5);
            }
        } else {
            self.frame_menus(ctx, input);
            // presses the menus saw never reach the run (Space to begin
            // must not also jump)
            for b in input.pressed_all().to_vec() {
                input.take(b);
            }
        }
        if let Some((_, _, t)) = self.message.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.message = None;
            }
        }
        self.shake = (self.shake - dt * 2.0).max(0.0);
        self.hurt_flash = (self.hurt_flash - dt).max(0.0);
        if self.screen != Screen::Playing && self.screen != Screen::Paused {
            // the title's sky moves on its own
            self.sky = sky(self.save.seed, 200.0 + self.title_t * 3.0);
        }
        self.emit(dt);
        self.steer_audio(dt);
    }

    fn step(&mut self, _ctx: &mut Ctx, input: &mut Input, dt: f32) {
        if self.screen != Screen::Playing || self.fly.eye().is_some() {
            return;
        }
        let c = self.controls(input);
        self.controls = c;
        self.step_run(dt, &c);
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        self.keep_near();
        if self.renderer.is_none() {
            return Ok(());
        }
        let mut seen = self.fly.eye().unwrap_or_else(|| self.camera());
        // Whatever the screen and whatever went before: the eye is over the snow.
        seen.pos = self.above_snow(seen.pos);
        let size = self.renderer.as_ref().map_or([1, 1], Renderer::size);
        let hud = self.hud(size, ctx.scale() as f32);
        let rocks = self.rocks();
        let rope = self.rope();
        let tracks: Vec<TrackPoint> = self.tracks.iter().copied().collect();
        let gear = self.gear();
        let (body, head) = self.person(&gear);
        let particles = self.particles();
        let scene = Scene {
            eye: seen,
            fov: self.fov(),
            sky: self.sky,
            time: if self.screen == Screen::Playing || self.screen == Screen::Paused {
                self.time
            } else {
                self.title_t
            },
            rocks: &rocks,
            gear: &gear,
            rope: &rope,
            tracks: &tracks,
            body: &body,
            unseen: &head,
            point_shade: self.point_shade,
            particles: &particles,
            danger: self.audio.danger,
            hurt: (1.0 - self.player.health).max(self.hurt_flash),
            cold: (1.0 - self.warmth * 1.4).clamp(0.0, 1.0),
            hud: &hud,
            extra: crate::render::Extra::default(),
        };
        let Some(r) = self.renderer.as_mut() else {
            return Ok(());
        };
        r.stream(seen.pos);
        r.render(ctx, &scene).map_err(String::from)
    }

    /// For a script: which screen, and where the skier is and what they are doing.
    fn status(&self) -> String {
        let p = &self.player;
        let mut sorted = self.fall_ms.clone();
        sorted.sort_by(f32::total_cmp);
        let at = |q: f32| crate::trial::at(&sorted, q);
        format!(
            "screen {:?} mode {:?} skis {} pos {:.1},{:.1},{:.1} kmh {:.1} health {:.2} falling {} begin {} | fall_step_ms p50 {:.3} p95 {:.3} max {:.3} n {}",
            self.screen,
            p.mode,
            p.skis,
            p.pos.x,
            p.pos.y,
            p.pos.z,
            p.speed() * 3.6,
            p.health,
            self.ragdoll.is_some(),
            // (a Begin waiting for its line, a line still being searched, or one found)
            if self.starting {
                "waiting"
            } else if self.begin.finished() {
                "ready"
            } else {
                "searching"
            },
            at(0.5),
            at(0.95),
            at(1.0),
            sorted.len(),
        )
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.leave_run();
        self.save.store();
        ctx.exit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// A game in a run begun on the open ground near the middle, on foot,
    /// with no line down: for what happens in a run wherever it began. (The
    /// search for the line down from a summit, seconds of every core, is
    /// given up.)
    fn afoot(seed: u32) -> Fjell {
        let mut g = Fjell::new(Save::fresh(seed), Out::manual());
        g.begin = Job::done(None);
        g.start_run();
        g
    }

    /// `afoot`, then set on skis at the top of a face a skier can run
    /// (`route::Slope`, found without the search), facing down it.
    fn on_a_face(seed: u32) -> Result<Fjell, String> {
        let mut g = afoot(seed);
        let t = g.terrain;
        let slope = crate::route::Slope::of(&t, false).ok_or(format!("no face in world {seed}"))?;
        g.player = Player::new(slope.top);
        g.player.skis = true;
        g.player.mode = Mode::Ski;
        g.player.yaw = slope.down(&t, slope.top);
        g.player.heading = g.player.yaw;
        g.player.pitch = -0.08;
        g.last_y = slope.top.y;
        g.poised = false;
        Ok(g)
    }

    /// A cairn's stones differ: the bottom row's sizes and every stone's
    /// tint spread, not one size and one tint for all. (Found in stack plan
    /// F2: both were drawn from a hash shifted out of its bits, so the
    /// bottom stones' sizes were within 0.007 of each other and every tint
    /// was under 0.002.) Across the cairns in sight of the middles of
    /// worlds 1 to 4, where a new game stands you, the bottom stones' sizes
    /// spread; in each of those worlds with a cairn in sight, its stones'
    /// tints spread.
    /// The worlds of 1 to 4 whose middle has no cairn in sight, so no
    /// stones to look at: not a fault (a cairn stands where the land puts
    /// one), named so the others are known to be checked.
    const CAIRNLESS: [u32; 0] = [];

    #[test]
    fn cairn_stones_differ() -> Result<(), String> {
        let worlds: Vec<u32> = (1..=4).collect();
        let seen = crate::route::on_worlds(&worlds, |seed| {
            let (mut bottom, mut tints) = (Vec::new(), Vec::new());
            let mut game = Fjell::new(Save::fresh(seed), Out::manual());
            // (nobody waits for the line down)
            game.begin = Job::done(None);
            let rocks = game.rocks();
            // each cairn is nine stones, the bottom three first, then the tall one on top
            for (k, top) in rocks.iter().enumerate() {
                if top.snow != 0.3 || top.scale != 0.5 || k < 9 {
                    continue;
                }
                let stones = rocks.get(k - 9..k).unwrap_or_default();
                bottom.extend(stones.iter().take(3).map(|s| s.scale));
                tints.extend(stones.iter().map(|s| s.tint));
            }
            (bottom, tints)
        });
        let spread = |v: &[f32]| {
            v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min)
        };
        let mut wrong = Vec::new();
        for (seed, (_, tints)) in &seen {
            if !tints.is_empty() && spread(tints) <= 0.4 {
                wrong.push(format!("world {seed}: tints {tints:?}"));
            }
        }
        // The middles with no cairn in sight are named, so the promise never
        // shrinks unseen.
        let cairnless: Vec<u32> = seen
            .iter()
            .filter(|(_, (_, tints))| tints.is_empty())
            .map(|(seed, _)| *seed)
            .collect();
        if cairnless != CAIRNLESS {
            wrong.push(format!(
                "the middles with no cairn in sight: {cairnless:?}, named as {CAIRNLESS:?}"
            ));
        }
        let bottom: Vec<f32> = seen.iter().flat_map(|(_, (b, _))| b.clone()).collect();
        if bottom.is_empty() || spread(&bottom) <= 0.08 {
            wrong.push(format!(
                "bottom stones' sizes in sight of four middles: {bottom:?}"
            ));
        }
        eprintln!(
            "{} bottom stones in sight of {} of {} middles",
            bottom.len(),
            seen.iter().filter(|(_, (b, _))| !b.is_empty()).count(),
            seen.len()
        );
        if wrong.is_empty() {
            Ok(())
        } else {
            Err(wrong.join("\n"))
        }
    }

    /// Where a run begins when no summit near has a ski line is open, dry
    /// and gentle ground. (The summit a run begins on otherwise:
    /// `begins_held_on_its_summit`.)
    #[test]
    fn the_fallback_start_is_open_gentle_ground() {
        for seed in [1, 2, 3, 17, 42, 1234] {
            let t = Terrain::new(seed);
            let p = fallback_start(&t);
            let s = t.sample(p.x, p.z);
            assert!(
                t.clear_of_trees(p.x, p.z, 2.0),
                "seed {seed}: a tree at {p}"
            );
            assert!(
                s.h > crate::world::SEA + 1.0 && s.river < 0.01,
                "seed {seed}: on the ice at {p}"
            );
            assert!(t.normal(p.x, p.z).y >= 0.9, "seed {seed}: steep at {p}");
        }
    }

    /// A run begins on world `seed`'s summit (the gate's worlds: the search
    /// for it is seconds of every core, so each is a test of its own),
    /// held: in the open and dry (a summit is a crest, not gentle ground),
    /// with somewhere to ski down to (the first goal is 300 m or more below
    /// where you stand; the owner found it always uphill), facing where the
    /// compass sends you; with no input for five seconds you stay put, and
    /// a push lets go. And (`stance`: in one world, as the stepping is
    /// seconds too) held there before the first push, the stance keys work: Q/E lean the body and roll the view, a crouch takes the
    /// eyes down, and a jump from that crouch pops higher than one standing
    /// (a tester found them dead until the skier moved).
    fn begins_held_on_its_summit(seed: u32, stance: bool) -> Result<(), String> {
        let mut game = Fjell::new(Save::fresh(seed), Out::manual());
        game.start_run();
        if game.line.is_none() {
            return Err("no summit with a skiable line".into());
        }
        let t = game.terrain;
        let at = game.player.pos;
        let s = t.sample(at.x, at.z);
        assert!(t.clear_of_trees(at.x, at.z, 2.0), "a tree at {at}");
        assert!(
            s.h > crate::world::SEA + 1.0 && s.river < 0.01,
            "on the ice at {at}"
        );
        let goal = game.goal().map(|g| g.at());
        assert!(
            goal.is_some_and(|g| at.y - g.y >= 300.0),
            "from {at} the goal is {goal:?}"
        );
        let mark = game.heading_mark().ok_or("nowhere to go")?;
        let bearing = (mark.x - at.x).atan2(-(mark.z - at.z));
        let off = angle_delta(game.player.yaw, bearing);
        assert!(
            off.abs() < 0.35,
            "facing {:.0} degrees off the way",
            off.to_degrees()
        );
        let mut top = 0.0f32;
        for _ in 0..RATE * 5 {
            game.step_run(1.0 / RATE as f32, &Controls::default());
            top = top.max(game.player.speed());
        }
        assert!(top < 3.0, "slid off at {:.0} km/h", top * 3.6);
        assert!(game.player.pos.distance(at) < 0.5, "moved off the summit");
        // and the first push lets go
        let push = Controls {
            move_z: 1.0,
            ..Controls::default()
        };
        for _ in 0..RATE * 3 {
            game.step_run(1.0 / RATE as f32, &push);
        }
        assert!(
            game.player.pos.distance(at) > 1.0,
            "still held after pushing off"
        );

        if !stance {
            return Ok(());
        }
        // (each from a run begun anew: the line down is found once)
        let dt = 1.0 / RATE as f32;
        let mut held = |keys: Controls, then_jump: bool| -> Result<Player, String> {
            let g = &mut game;
            g.start_run();
            if !g.poised {
                return Err("the run did not begin held".into());
            }
            for _ in 0..60 {
                g.step_run(dt, &keys);
            }
            if then_jump {
                g.step_run(dt, &Controls { jump: true, ..keys });
                for _ in 0..20 {
                    g.step_run(dt, &keys);
                }
            }
            Ok(g.player.clone())
        };
        let leaning = held(
            Controls {
                lean: -1.0,
                ..Controls::default()
            },
            false,
        )?;
        if leaning.lean > -0.9 || leaning.roll.abs() < 0.05 {
            return Err(format!(
                "Q held a half second on the summit: lean {:.2}, roll {:.2}",
                leaning.lean, leaning.roll
            ));
        }
        let crouched = held(
            Controls {
                crouch: true,
                ..Controls::default()
            },
            false,
        )?;
        if crouched.crouch < 0.9 {
            return Err(format!(
                "C held on the summit: crouch {:.2}",
                crouched.crouch
            ));
        }
        let rise = |p: &Player| p.vel.y;
        let (plain, sprung) = (
            held(Controls::default(), true)?,
            held(
                Controls {
                    crouch: true,
                    ..Controls::default()
                },
                true,
            )?,
        );
        let (a, b) = (plain.pos.y, sprung.pos.y);
        if b < a + 0.2 {
            return Err(format!(
                "a jump from the summit: {a:.2} standing, {b:.2} from a crouch ({:.2}, {:.2} m/s up)",
                rise(&plain),
                rise(&sprung)
            ));
        }
        Ok(())
    }

    #[test]
    fn a_run_begins_held_on_the_summit_of_world_4() -> Result<(), String> {
        begins_held_on_its_summit(4, false)
    }

    #[test]
    fn a_run_begins_held_on_the_summit_of_world_8() -> Result<(), String> {
        begins_held_on_its_summit(8, true)
    }

    /// On skis at rest, both fists are in view at every field of view the
    /// settings allow.
    #[test]
    fn fists_in_view() {
        for fov in [FOV.0, 75.0, FOV.1] {
            let mut game = afoot(17);
            game.save.settings.fov = fov;
            game.player.skis = true;
            game.player.mode = Mode::Ski;
            let view::Eye {
                pos: eye,
                yaw,
                pitch,
                ..
            } = game.camera();
            let fwd = Vec3::new(
                yaw.sin() * pitch.cos(),
                pitch.sin(),
                -yaw.cos() * pitch.cos(),
            );
            let right = Vec3::new(yaw.cos(), 0.0, yaw.sin());
            let up = right.cross(fwd);
            let half = (fov.to_radians() * 0.5).tan();
            let fists: Vec<Vec3> = game
                .gear()
                .iter()
                .filter(|(piece, _)| *piece == Piece::Glove)
                .map(|(_, g)| Vec3::from_slice(&g.model[3][..3]))
                .collect();
            assert_eq!(fists.len(), 2);
            for at in fists {
                let d = at - eye;
                let (x, y) = (d.dot(right) / d.dot(fwd), d.dot(up) / d.dot(fwd));
                // inside the frame of a 16:9 screen, the fist's middle
                // clear of the bottom edge
                assert!(
                    y.abs() < half * 0.92 && x.abs() < half * 16.0 / 9.0,
                    "fov {fov}: a fist at {x:.2}, {y:.2} (edge {half:.2})"
                );
            }
        }
    }

    /// Frames until the run asked for has begun: Begin no longer waits in
    /// its own frame for the line down to be found (up to a minute here).
    fn begun(h: &mut window::Headless<Fjell>) {
        for _ in 0..6000 {
            assert!(h.frame(Duration::from_millis(16)).is_ok());
            if h.game().screen == Screen::Playing {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// After dying in a fall, a new run begins at its start: no fall is
    /// left over from the last one, the skier stands where runs begin, and
    /// the eye is over the snow there, at once and a second later. (The
    /// owner restarted after a death and was under the mountain: the dead
    /// run's ragdoll lived on into the new run.) And a fall's tumbling
    /// costs no health by itself.
    #[test]
    fn a_new_run_after_dying_in_a_fall_begins_at_its_start() -> Result<(), String> {
        for (seed, way) in [(7, 0), (17, 1), (42, 2)] {
            // (runs begun on the open ground, with no line down: what is promised
            // is of any start, and nobody waits for a summit's)
            let mut g = afoot(seed);
            let dt = 1.0 / RATE as f32;
            let c = Controls::default();
            // a crash at 70 km/h beside a tree, heading for it, and a second of its tumble
            // with the skiing running (not held as on the summit): the fall may cost its
            // crash, but the tumble itself costs nothing, however near the tree
            g.poised = false;
            let t = g.terrain;
            // (the nearest: in the 400 m square round the start, or a wider one)
            let near = g.player.pos;
            let tree = [200.0, 800.0, 3000.0]
                .into_iter()
                .find_map(|reach| {
                    let mut trees = Vec::new();
                    t.trees_in(
                        Vec2::new(near.x - reach, near.z - reach),
                        Vec2::new(near.x + reach, near.z + reach),
                        &mut trees,
                    );
                    trees
                        .into_iter()
                        .find(|tr| tr.pos.y > crate::world::SEA + 2.0)
                })
                .ok_or("no tree near the start")?;
            let at = Vec3::new(tree.pos.x + 2.5, 0.0, tree.pos.z);
            g.player.pos = Vec3::new(at.x, t.height(at.x, at.z), at.z);
            // (moving at the tree as it crashes, as in play)
            g.player.vel = Vec3::new(-19.5, 0.0, 0.0);
            g.player.crash(19.5);
            let hurt = g.player.health;
            g.fall(dt, g.player.vel, false);
            if g.ragdoll.is_none() {
                return Err(format!("world {seed}: a crash made no fall"));
            }
            for _ in 0..RATE {
                g.step_run(dt, &c);
            }
            if g.player.health < hurt - 0.03 {
                return Err(format!(
                    "world {seed}: a second of tumbling took health from {hurt:.2} to {:.2}",
                    g.player.health
                ));
            }
            // dead in the fall
            g.player.health = 0.0;
            g.step_run(dt, &c);
            if g.screen != Screen::Over {
                return Err(format!("world {seed}: not over, {:?}", g.screen));
            }
            // every way on from the death screen: Begin again; back to the title and Begin;
            // another world from the title and Begin
            match way {
                0 => g.start_run(),
                1 => {
                    g.screen = Screen::Title;
                    g.begin_run();
                }
                _ => {
                    g.screen = Screen::Title;
                    g.set_seed(seed + 100);
                    g.begin = Job::done(None);
                    g.begin_run();
                }
            }
            if g.screen != Screen::Playing {
                return Err(format!("world {seed}, way {way}: the run did not begin"));
            }
            let start = g.player.pos;
            for k in 0..=RATE {
                if g.ragdoll.is_some() {
                    return Err(format!("world {seed}: the last run's fall is still going"));
                }
                let eye = g.camera().pos;
                let over = eye.y - crate::chunks::drawn_height(&g.terrain, eye.x, eye.z);
                let p = g.player.pos;
                if over < 0.2 || eye.distance(p) > 3.0 || p.distance(start) > 40.0 {
                    return Err(format!(
                        "world {seed}, step {k}: the eye is {over:.2} m over the snow at {eye}, the skier at {p}, the start at {start}"
                    ));
                }
                if matches!(g.player.mode, Mode::Tumble(_)) {
                    return Err(format!("world {seed}: the new run begins in a tumble"));
                }
                g.step_run(dt, &c);
            }
        }
        Ok(())
    }

    /// What a frame of the fall view shows, by rays from the eye: an error if
    /// the eye is under or in the snow, the frame holds no ground (sky or
    /// fog only, the horizon lost) or its middle is snow a few hand-breadths away.
    fn fall_frame(g: &Fjell) -> Result<(), String> {
        let view::Eye {
            pos: eye,
            yaw,
            pitch,
            ..
        } = g.camera();
        let over = eye.y - g.drawn(eye.x, eye.z);
        if over < 0.3 {
            return Err(format!("the eye is {over:.2} m over the snow"));
        }
        let ray = |down: f32| {
            let a = pitch - down;
            let dir = Vec3::new(yaw.sin() * a.cos(), a.sin(), -yaw.cos() * a.cos());
            // the distance to the drawn ground along it, out to 1.5 km
            let mut d = 0.05;
            while d < 1500.0 {
                let p = eye + dir * d;
                if p.y <= crate::chunks::drawn_height(&g.terrain, p.x, p.z) {
                    return d;
                }
                d += (d * 0.05).max(0.05);
            }
            f32::INFINITY
        };
        let half = g.fov() * 0.5;
        // somewhere down the frame's middle column, ground is seen
        if [0.0, 0.3, 0.6, 0.9]
            .iter()
            .all(|k| ray(half * k).is_infinite())
        {
            return Err(format!(
                "no ground in the frame (pitch {pitch:.2}, the eye {over:.1} m over the snow at {eye})"
            ));
        }
        // and the middle of the frame is not the snow at the end of the nose
        let middle = ray(0.0);
        if middle < 1.5 {
            return Err(format!("the snow fills the frame, {middle:.2} m off"));
        }
        Ok(())
    }

    /// A fall that lost the view: (world, speed, look), and what was seen.
    type Lost = ((u32, f32, f32), String);

    /// The falls of `falls` (world, speed, look) that lose the view
    /// (`fall_frame`, every frame of the fall from a quarter second in).
    /// `searched`: from each world's start as the game finds it (a search a
    /// fall); otherwise from the top of a face found in no time
    /// (`on_a_face`).
    fn lost_views(falls: &[(u32, f32, f32)], searched: bool) -> Result<Vec<Lost>, String> {
        let mut worlds: Vec<u32> = falls.iter().map(|f| f.0).collect();
        worlds.dedup();
        let each = crate::route::on_worlds(&worlds, |seed| -> Result<Vec<Lost>, String> {
            let config = window::Config {
                fixed: Some(window::Clock::new(RATE, 8)),
                ..window::Config::new("fjell")
            };
            let mut failed = Vec::new();
            for &(_, speed, look) in falls.iter().filter(|f| f.0 == seed) {
                let mut s = window::Script::new(
                    &config,
                    move || {
                        let mut g = if searched {
                            let mut g = Fjell::new(Save::fresh(seed), Out::manual());
                            g.start_run();
                            g
                        } else {
                            on_a_face(seed)?
                        };
                        g.scripted = true;
                        g.poised = false;
                        g.player.skis = true;
                        g.player.mode = Mode::Ski;
                        g.player.heading = g.player.yaw;
                        g.player.pitch = look;
                        g.player.vel =
                            Vec3::new(g.player.yaw.sin(), 0.0, -g.player.yaw.cos()) * speed;
                        Ok(g)
                    },
                    [64, 36].try_into().unwrap(),
                    false,
                )?;
                s.command("key tap F9", &|| false)?;
                let mut bad = Vec::new();
                for k in 0..700 {
                    s.command("frames 1", &|| false)?;
                    let g = s.game();
                    if g.ragdoll.is_none() && k > 10 {
                        break;
                    }
                    // (a quarter second for the view to come over from where it looked)
                    if k >= 15
                        && let Err(e) = fall_frame(g)
                    {
                        bad.push(format!("frame {k}: {e}"));
                    }
                }
                if !bad.is_empty() {
                    failed.push((
                        (seed, speed, look),
                        format!(
                            "world {seed}, {speed} m/s looking {look}: {} bad frames, first {:?}",
                            bad.len(),
                            bad.first()
                        ),
                    ));
                }
            }
            Ok(failed)
        });
        let mut failed = Vec::new();
        for (seed, falls) in each {
            match falls {
                Ok(bad) => failed.extend(bad),
                Err(e) => return Err(format!("world {seed}: {e}")),
            }
        }
        Ok(failed)
    }

    /// Known defect: falls of `a_fall_keeps_the_horizon` and
    /// `a_fall_from_a_crawl_keeps_the_horizon` that lose the view, as
    /// (world, speed, look).
    const LOST_VIEW: [(u32, f32, f32); 0] = [];

    /// In a fall the view keeps the ground and the horizon in sight: falls
    /// from a fast run, begun looking far up in world 1 and level in world
    /// 2, from the top of a face, but those listed in `LOST_VIEW`.
    #[test]
    fn a_fall_keeps_the_horizon() -> Result<(), String> {
        let lost = lost_views(&[(1, 35.0, 1.4), (2, 7.0, 0.0)], false)?;
        let listed: Vec<_> = LOST_VIEW.into_iter().filter(|f| f.1 > 1.0).collect();
        crate::route::against_list(&lost, &listed)
    }

    /// And falls from a crawl, begun looking far down in world 1 and far
    /// up in world 2, but those listed in `LOST_VIEW`.
    #[test]
    fn a_fall_from_a_crawl_keeps_the_horizon() -> Result<(), String> {
        let lost = lost_views(&[(1, 0.2, -1.4), (2, 0.2, 1.4)], false)?;
        let listed: Vec<_> = LOST_VIEW.into_iter().filter(|f| f.1 < 1.0).collect();
        crate::route::against_list(&lost, &listed)
    }

    /// A scripted run's F9 throws the skier into a fall that lasts, and they get up from it.
    #[test]
    fn a_scripted_fall_lasts_and_ends() -> Result<(), String> {
        let config = window::Config {
            fixed: Some(window::Clock::new(RATE, 8)),
            ..window::Config::new("fjell")
        };
        let mut s = window::Script::new(
            &config,
            || {
                let mut g = afoot(7);
                g.scripted = true;
                // on skis, at 45 km/h along the look
                g.player.skis = true;
                g.player.mode = Mode::Ski;
                g.player.heading = g.player.yaw;
                g.player.vel = Vec3::new(g.player.yaw.sin(), 0.0, -g.player.yaw.cos()) * 12.5;
                Ok(g)
            },
            [640, 360].try_into().unwrap(),
            false,
        )?;
        let mut log = String::new();
        for line in [
            "frames 30",
            "key down KeyW",
            "frames 5",
            "key up KeyW",
            "shot x.png",
            "key tap F9",
        ] {
            s.command(line, &|| false)?;
        }
        let mut falling = 0;
        for k in 0..900 {
            s.command("frames 1", &|| false)?;
            let g = s.game();
            if g.ragdoll.is_some() {
                falling += 1;
            } else if falling > 0 {
                log = format!(
                    "fell for {falling} frames, up at frame {k}, mode {:?}",
                    g.player.mode
                );
                break;
            }
        }
        if !(40..=560).contains(&falling) {
            return Err(format!("a fall of {falling} frames; {log}"));
        }
        Ok(())
    }

    /// Skiing fast down a steep face, a skier who leaves the snow over a
    /// small roll falls fast, but no faster than the ground falls away: that
    /// is not danger and must not throw the band into its tempest. A real
    /// fall, through the air above level ground, is.
    #[test]
    fn a_fast_run_down_a_steep_face_is_not_danger() -> Result<(), String> {
        let mut g = on_a_face(7)?;
        let t = g.terrain;
        let c = g.player.pos;
        let mut face = None;
        'find: for j in -60..60 {
            for i in -60..60 {
                let (x, z) = (c.x + i as f32 * 20.0, c.z + j as f32 * 20.0);
                let n = t.normal(x, z);
                if (0.80..0.84).contains(&n.y) {
                    face = Some((x, z, n));
                    break 'find;
                }
            }
        }
        let (x, z, n) = face.ok_or("no 35 degree face near the start")?;
        let down = Vec2::new(n.x, n.z).normalize_or_zero();
        let fall = n.y.acos();
        let p = &mut g.player;
        p.pos = Vec3::new(x, t.height(x, z) + 0.1, z);
        p.vel = Vec3::new(down.x * fall.cos(), -fall.sin(), down.y * fall.cos()) * 30.0;
        p.mode = Mode::Air;
        p.air_time = 0.05;
        let (_, danger) = g.intensity_now();
        if danger > 0.3 {
            return Err(format!(
                "following a {:.0} degree face at 108 km/h counts as danger {danger:.2}",
                fall.to_degrees()
            ));
        }
        // a real fall: 25 m/s down, 40 m over level ground, a second in the air
        let p = &mut g.player;
        p.pos.y = t.height(x, z) + 40.0;
        p.vel = Vec3::new(0.0, -25.0, 0.0);
        p.air_time = 1.0;
        let (_, danger) = g.intensity_now();
        if danger < 0.6 {
            return Err(format!(
                "falling 25 m/s through the air counts as danger only {danger:.2}"
            ));
        }
        Ok(())
    }

    /// Stepping through worlds on the title starts a search for each, and
    /// each one stepped past stops: wheeling through twenty worlds leaves one
    /// search running, not twenty (each one sixteen threads).
    #[test]
    fn worlds_stepped_past_stop_searching() -> Result<(), String> {
        use std::sync::atomic::AtomicUsize;
        let (started, ended) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let mut jobs = Vec::new();
        for seed in 500..520u32 {
            let (started, ended) = (started.clone(), ended.clone());
            jobs.push(Job::start(move |stop| {
                started.fetch_add(1, Ordering::SeqCst);
                let found = crate::route::start_until(&Terrain::new(seed), stop);
                ended.fetch_add(1, Ordering::SeqCst);
                found
            }));
            // the game keeps the last world's search only (set_seed replaces it)
            if jobs.len() > 1 {
                jobs.remove(0);
            }
        }
        // (every search under way first: one not yet begun would count as stopped)
        let began = std::time::Instant::now();
        while started.load(Ordering::SeqCst) < 20 && began.elapsed().as_secs_f32() < 10.0 {
            std::thread::sleep(Duration::from_millis(20));
        }
        if started.load(Ordering::SeqCst) < 20 {
            return Err("the twenty searches never all began".into());
        }
        let began = std::time::Instant::now();
        while ended.load(Ordering::SeqCst) < 19 && began.elapsed().as_secs_f32() < 3.0 {
            std::thread::sleep(Duration::from_millis(20));
        }
        let left = 20 - ended.load(Ordering::SeqCst);
        if left > 1 {
            return Err(format!(
                "{left} searches still running 3 s after their worlds were stepped past"
            ));
        }
        Ok(())
    }

    /// Spray comes off the edges by the force they turn with: none running
    /// straight, plenty in a hard carve.
    #[test]
    fn spray_comes_from_the_edges() -> Result<(), String> {
        let mut g = Fjell::new(Save::fresh(7), Out::manual());
        g.sky.storm = 0.0;
        let thrown = |g: &mut Fjell, carve: f32| {
            g.puffs.clear();
            g.player.skis = true;
            g.player.mode = Mode::Ski;
            g.player.heading = g.player.yaw;
            g.player.vel = Vec3::new(g.player.yaw.sin(), 0.0, -g.player.yaw.cos()) * 15.0;
            g.player.carve = carve;
            g.player.carve_dir = 1.0;
            for _ in 0..60 {
                g.emit(1.0 / 60.0);
            }
            g.puffs.len()
        };
        let (straight, carving) = (thrown(&mut g, 0.0), thrown(&mut g, 0.8));
        if straight > 0 || carving < 100 {
            return Err(format!(
                "a second at 15 m/s: {straight} running straight, {carving} carving"
            ));
        }
        Ok(())
    }

    /// Begin pressed again while it waits (an impatient Enter or Space) keeps
    /// waiting: only a click on the row or Esc gives up. And Esc while Begin
    /// waits, then Begin again (a tester's keys, as typed: Enter, Esc, then
    /// Enter twice in one frame): the run starts once the line is found.
    #[test]
    fn begin_pressed_again_keeps_waiting_and_begun_again_starts_the_run() -> Result<(), String> {
        let config = window::Config {
            fixed: Some(window::Clock::new(RATE, 8)),
            ..window::Config::new("fjell")
        };
        let mut s = window::Script::new(
            &config,
            || Ok(Fjell::new(Save::fresh(4), Out::manual())),
            [64, 36].try_into().unwrap(),
            false,
        )?;
        s.command("frames 10", &|| false)?;
        s.command("key tap Enter", &|| false)?;
        s.command("frames 3", &|| false)?;
        // (each press checked by itself: a third would start the wait again)
        for again in ["Enter", "Space"] {
            s.command(&format!("key tap {again}"), &|| false)?;
            s.command("frames 3", &|| false)?;
            let g = s.game();
            if !g.starting && g.screen != Screen::Playing {
                return Err(format!("{again} on the waiting Begin gave up waiting"));
            }
        }
        for line in [
            "frames 20",
            "key tap Escape",
            "frames 20",
            "key tap Enter",
            "key tap Enter",
        ] {
            s.command(line, &|| false)?;
        }
        if started_once_found(&mut s)? {
            return Ok(());
        }
        let g = s.game();
        Err(format!(
            "the line was found and the run did not start: {:?}, starting {}",
            g.screen, g.starting
        ))
    }

    /// Waits for the search for the line down to be done (its own word
    /// for it, no clock), then plays ten frames: whether the run started
    /// in them. The search is given a count of short sleeps (120 000 of
    /// 5 ms: ten minutes on an idle machine, and longer the busier it is,
    /// as a sleep is); one that is not done by then is an error.
    fn started_once_found(s: &mut window::Script<Fjell>) -> Result<bool, String> {
        let mut sleeps = 0;
        while !s.game().begin.finished() {
            if sleeps == 120_000 {
                return Err("the search for the line down never finished".into());
            }
            sleeps += 1;
            std::thread::sleep(Duration::from_millis(5));
        }
        for _ in 0..10 {
            s.command("frames 1", &|| false)?;
            if s.game().screen == Screen::Playing {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// A fall begins and ends with the body where the body faces, not where
    /// the head looks: on foot the fallen body faces the way it walked; on skis
    /// the skier gets up facing the way the skis lay, the head still within the
    /// neck's reach. (Reviewers found both following the look.)
    #[test]
    fn a_fall_faces_the_body_not_the_look() -> Result<(), String> {
        let dt = 1.0 / RATE as f32;
        for skis in [false, true] {
            let mut g = afoot(7);
            g.player.skis = skis;
            g.player.mode = if skis { Mode::Ski } else { Mode::Walk };
            g.player.vel = Vec3::ZERO;
            let body = g.player.heading;
            g.player.look_by(1.5);
            g.trip = true;
            g.step_run(dt, &Controls::default());
            let Some(r) = g.ragdoll.as_ref() else {
                return Err(format!("skis {skis}: no fall"));
            };
            let facing = Vec3::new(body.sin(), 0.0, -body.cos());
            let ahead = person::fallen(r, true).ahead;
            let flat = Vec3::new(ahead.x, 0.0, ahead.z).normalize_or_zero();
            if !skis && flat.dot(facing) < 0.7 {
                return Err(format!(
                    "on foot the fallen body faces {:.2} of the body's way",
                    flat.dot(facing)
                ));
            }
            // (where the skis lie as the fall ends)
            let mut lay = None;
            for _ in 0..(8 * RATE as usize) {
                lay = g
                    .ragdoll
                    .as_ref()
                    .and_then(|r| r.ski(0))
                    .map(|(_, _, along)| along)
                    .or(lay);
                g.step_run(dt, &Controls::default());
                if g.ragdoll.is_none() {
                    break;
                }
            }
            if g.ragdoll.is_some() {
                return Err(format!("skis {skis}: still falling after eight seconds"));
            }
            let p = &g.player;
            let skis_way = lay.map_or(body, |a| a.x.atan2(-a.z));
            let turned = angle_delta(skis_way, p.heading);
            let neck = angle_delta(p.heading, p.yaw);
            if skis && turned.abs() > 0.2 {
                return Err(format!(
                    "got up turned {turned:.2} rad from the way the skis lay"
                ));
            }
            if neck.abs() > crate::player::NECK + 1e-3 {
                return Err(format!(
                    "skis {skis}: got up with the head {neck:.2} rad off the body"
                ));
            }
        }
        Ok(())
    }

    /// Looking up and down moves the head, not the body: the neck and the hips
    /// are where they were.
    #[test]
    fn the_body_stays_when_the_head_tilts() {
        let mut g = afoot(7);
        g.player.pitch = 0.0;
        let (neck, _, _, _, hips) = g.torso();
        g.player.pitch = -1.2;
        let (neck2, _, _, _, hips2) = g.torso();
        assert!(
            neck.distance(neck2) < 1e-3 && hips.distance(hips2) < 1e-3,
            "looking down moved the neck {} m, the hips {} m",
            neck.distance(neck2),
            hips.distance(hips2)
        );
    }

    /// Turned in the air, the body and the skis turn with the view: pitched
    /// forward a radian, the skis point down by about as much and the trunk
    /// leans out over them.
    #[test]
    fn turned_in_the_air_the_body_turns_too() -> Result<(), String> {
        let mut g = afoot(7);
        g.player.skis = true;
        g.player.mode = Mode::Air;
        g.player.pos.y += 3.0;
        g.player.heading = g.player.yaw;
        g.player.tilt = Vec2::new(1.0, 0.0);
        let (_, along, _) = g.ski(1.0, 0.0);
        let (_, trunk, ..) = g.torso();
        let flat = Vec3::new(g.player.yaw.sin(), 0.0, -g.player.yaw.cos());
        if along.y > -0.6 || trunk.dot(flat) < 0.6 {
            return Err(format!(
                "pitched a radian forward: the skis point {:.2} down, the trunk leans {:.2} forward",
                -along.y,
                trunk.dot(flat)
            ));
        }
        Ok(())
    }

    /// Begin while the line down is still being found: the title says so,
    /// the other rows wait (a run must not start over a menu opened
    /// meanwhile), a click on it or Esc gives up waiting, and the run starts when it is found.
    #[test]
    fn begin_waits_on_the_title_and_says_so() -> Result<(), String> {
        let mut g = Fjell::new(Save::fresh(8), Out::manual());
        g.begin_run();
        if g.begin.finished() {
            return Err("the search was done at once: nothing to wait for".into());
        }
        let label = |g: &Fjell| match g.menu(720.0).rows.first() {
            Some(Row::Button(t)) => t.clone(),
            _ => String::new(),
        };
        if !label(&g).starts_with("Finding") {
            return Err(format!("Begin waiting reads {:?}", label(&g)));
        }
        // Settings, clicked while waiting, is not opened
        g.act(Hit::Row(2));
        if g.screen != Screen::Title {
            return Err(format!(
                "Settings opened while Begin waited: {:?}",
                g.screen
            ));
        }
        // a click on the waiting row gives up waiting (as Esc does): the run does
        // not start when the line is found
        g.act(Hit::Row(0));
        if g.starting {
            return Err("a click on the waiting Begin did not give up waiting".into());
        }
        while !g.begin.finished() {
            std::thread::sleep(Duration::from_millis(20));
        }
        g.poll_begin();
        if g.screen != Screen::Title {
            return Err("a Begin given up started the run anyway".into());
        }
        // and when it is not given up, the run starts on the title
        g.begin_run();
        g.poll_begin();
        if g.screen != Screen::Playing {
            return Err(format!(
                "Begin with the line found did not start: {:?}",
                g.screen
            ));
        }
        // a Begin that finds the title gone (another screen up) does not start the run
        g.screen = Screen::Settings { from_title: true };
        g.starting = true;
        g.poll_begin();
        if g.screen != (Screen::Settings { from_title: true }) {
            return Err("a waiting Begin took over the settings".into());
        }
        Ok(())
    }

    /// Ordinary fast skiing (90 km/h on a 20 degree slope) sits in the
    /// middle of the music's intensity; only flat out on a steep face is near
    /// the top.
    #[test]
    fn ordinary_fast_skiing_is_the_middle_of_the_music() {
        let ordinary = ski_intensity(25.0, 20f32.to_radians().cos());
        assert!(
            (0.4..0.65).contains(&ordinary),
            "90 km/h on 20 degrees: {ordinary:.2}"
        );
        let wild = ski_intensity(45.0, 40f32.to_radians().cos());
        assert!(wild > 0.75, "160 km/h on 40 degrees: {wild:.2}");
    }

    /// Clicks row `row` of the menu on the screen, `at` of the way across it.
    fn click(h: &mut window::Headless<Fjell>, row: usize, at: f32) {
        let i = h.peek();
        let [w, ht] = i.size.map(|v| v as f32);
        let dot = (i.scale as f32 * 2.0).max(2.0).round();
        let menu = h.game().menu(ht);
        let rects = menu_rects(w, ht, dot, menu.rows.len(), menu.top);
        let r = rects.get(row).copied();
        assert!(r.is_some(), "no row {row} on {:?}", h.game().screen);
        let Some(r) = r else { return };
        let p = [r.x + r.w * at, r.y + r.h * 0.5];
        h.input(move |i| {
            i.cursor = Some(p);
            i.press(Button::Mouse(MouseButton::Left));
        });
        assert!(h.frame(Duration::from_millis(16)).is_ok());
        h.input(|i| i.release(Button::Mouse(MouseButton::Left)));
        assert!(h.frame(Duration::from_millis(16)).is_ok());
    }

    /// A run plays headless, without a window or a GPU, and the menus work
    /// by mouse alone: the world picker's arrow, a settings slider set where
    /// it is clicked, Back, Begin; ten seconds of frames with W held, and
    /// the skier stays on the mountain; and a run left through the pause
    /// menu is kept among the best runs.
    #[test]
    fn menus_by_mouse() {
        let config = window::Config {
            fixed: Some(window::Clock::new(RATE, 8)),
            ..window::Config::new("fjell")
        };
        let h = window::Headless::new(&config, Fjell::new(Save::fresh(8), Out::manual()));
        assert!(h.is_ok(), "{:?}", h.as_ref().err());
        let Ok(mut h) = h else { return };
        assert!(h.frame(Duration::from_millis(16)).is_ok());
        click(&mut h, 2, 0.5);
        assert_eq!(h.game().screen, Screen::Settings { from_title: true });
        // the music slider's bar spans the row from 0.5 to 0.96
        click(&mut h, 1, 0.5 + 0.46 * 0.25);
        let music = h.game().save.settings.music;
        assert!((music - 0.25).abs() < 0.02, "music at {music}");
        click(&mut h, 6, 0.5);
        assert_eq!(h.game().screen, Screen::Title);
        click(&mut h, 0, 0.5);
        begun(&mut h);
        assert_eq!(h.game().screen, Screen::Playing);
        h.input(|i| i.press(Button::Key(KeyCode::KeyW)));
        for _ in 0..600 {
            assert!(h.frame(Duration::from_millis(16)).is_ok());
        }
        let p = h.game().player().pos;
        assert!(p.is_finite());
        let t = h.game().terrain;
        assert!(p.y >= t.height(p.x, p.z) - 0.1);
        h.input(|i| i.press(Button::Key(KeyCode::Escape)));
        assert!(h.frame(Duration::from_millis(16)).is_ok());
        assert_eq!(h.game().screen, Screen::Paused);
        click(&mut h, 3, 0.5);
        assert_eq!(h.game().screen, Screen::Title);
        let runs = &h.game().save.runs;
        assert_eq!(runs.len(), 1, "the run left through the pause menu");
        assert!(
            runs.iter()
                .all(|r| r.cause == "turned back" && r.seconds > 0.0)
        );
        // (last: the search for the world stepped past takes a couple of seconds
        // of processor to stop)
        click(&mut h, 1, 0.99);
        assert_eq!(h.game().save.seed, 9, "the world arrow");
    }
}
