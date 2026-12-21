//! The gunfight (`docs/rewrite-contract.md`): the content loaded from
//! `assets/data` (or `$ASSETS/data`), a map made from a seed (`--seed N`, a
//! new one each start without it, printed either way), and one of three
//! ways to run it:
//!
//! - `gunfight [--seed N]`: Ten days out (`play::days`), the journey of that seed, in a
//!   window; `--world` opens the title instead (the kept worlds, quick play), and
//!   `--day N` that day alone as practice (`--map FILE --day N [--storey K]`: its ground as a PNG);
//!   `--theme` or `--room` a quick fight as below;
//! - `gunfight [--seed N] [--room N] [--theme NAME] [--script WxH]`: played in a window
//!   (with `--script WxH`, from commands on stdin with no window and no
//!   sound, `window::script`)
//!   (`--room N`: the run begun at its Nth room, those before it cleared;
//!   `--theme NAME`: every site of the map of that theme, for play and
//!   pictures; every mode takes both), the world stepped at 60 Hz
//!   (at most two catch-up steps a frame) and drawn once a frame, with the
//!   pages over it (`play`: pause, the controls card, death, cleared);
//! - `NATIVE_HEADLESS=1 [SHOTS=<folder>] [FRAMES=N] [FRAME_TIME=<file>]
//!   gunfight [--seed N]`: no window, the same loop counted in steps (one a
//!   frame) drawn off screen for N frames (60 by default), the last one
//!   written to `<folder>/gunfight.png` (and, with `SHOT_EVERY=K`, every
//!   Kth frame to `<folder>/gunfight-<frame>.png`, and where each body fell
//!   on the picture printed); with `FRAME_TIME`, the frames'
//!   times after the first 180 written there as JSON (`measure`); the
//!   player played through the window's input, `CURSOR=x,y` where the
//!   cursor rests (in the logical picture's pixels, 1280 x 800, as are
//!   `DRAG`'s), `FIRE_S=S` the left button held the first S seconds
//!   (`CLICK_S=S`: clicked five times a second),
//!   `ZOOM=N` the wheel turned N notches in, `PRESS=Action@frame[+frames],...` an
//!   action's binding pressed at a frame, held that many (`PRESS=Pause@100`: the pause
//!   page; the names are `bindings::Action`'s), `DRAG=x,y>x,y@frame;...`
//!   the left button held from one point to another over 12 frames, held
//!   there 12 more, then let go (the inventory's drag and drop),
//!   `AT=phone` stand over the nearest handset with messages, or
//!   `AT=x,y` the player stood there first (metres on the map; `AT=door`,
//!   `AT=hostile`, `AT=drywall`, `AT=wood^brick`: before the nearest such
//!   thing to kick, the cursor kept on it), `KILL=N`
//!   the N hostiles nearest them laid dead round them, `GIVE=id,...` each
//!   gun let fall at their feet fed, its spare feeds beside it (looting),
//!   `AIM=hostile` the cursor kept on the nearest standing hostile in the
//!   player's sight (`AIM_OFF=x,y` metres off its middle), `SCALE=F` a
//!   window at scale factor F (a HiDPI laptop's 2: the picture, the camera
//!   and the interface that many times larger), `BOT=1` a mind playing
//!   the player instead (`gunfight_sim::bots::adopt`); it says how
//!   many of the player's shots struck a hostile, and the wounds given;
//! - `gunfight --map FILE [--seed N] [--theme NAME]`: the whole map from
//!   above as a PNG, no GPU (`overview`);
//! - `gunfight --sim [SECONDS] [--bot] [--seed N]`: the simulation alone, no
//!   GPU, stepped for SECONDS (3 by default), then how the fight stands (the
//!   hostiles on their feet, the player's condition, when each person went
//!   down, the think stage's cost) and whether every place is still a
//!   number; with `--bot`, a mind plays the player (`gunfight_sim::bots::adopt`).

// One lint beyond the workspace's table, as this crate has always had: no
// call is made for a default that may not be needed.
#![deny(clippy::or_fun_call)]

mod atlas;
mod bindings;
mod camera;
mod first;
mod hud;
mod input;
mod kept;
mod killed;
mod measure;
mod overview;
mod pages;
mod play;
mod report;
mod store;
mod title;
mod windowed;

use std::{
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

use gunfight_draw::{Frame, Renderer};
use gunfight_sim::{Content, Stage, World, body::Condition};

use window::MouseButton;

use crate::{
    bindings::{Action, Button},
    input::raw,
    measure::Times,
    play::{Play, Start},
};

/// The assets this build was made from; `$ASSETS` names others (a copy of
/// the game on another machine).
const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
/// The headless picture's size (pixels): the size `last-bevy` was measured
/// at (`docs/parity.md`).
const PICTURE: [u32; 2] = [1280, 800];
/// Headless frames left out of the times while the world settles.
const SETTLE: u32 = 180;
/// A headless click's press, and the pause after it (steps).
const CLICK_STEPS: u32 = 6;
const USAGE: &str = "usage: gunfight [--fps] [--world] [--seed N] [--column] [--day N [--storey K]] [--room N] [--theme NAME] [--map FILE] [--sim [SECONDS] [--bot]] [--script WxH [--blind]]";

enum Mode {
    Window,
    Headless,
    Sim { seconds: u32, bot: bool },
    Map(PathBuf),
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("gunfight: {why}");
            ExitCode::FAILURE
        }
    }
}

// The bounded checkpoint preserves the content table's ordering. Never read
// its indices against a different set of definitions, including custom assets.
static DATA_REVISION: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

fn data_revision() -> u64 {
    DATA_REVISION.get().copied().unwrap_or_default()
}

fn revision(dir: &Path) -> std::io::Result<u64> {
    let mut hash = 0;
    let mut files = std::fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    files.sort_by_key(|f| f.file_name());
    for file in files {
        let path = file.path();
        let part = if file.file_type()?.is_dir() {
            let nested = revision(&path)?;
            if nested == 0 {
                continue;
            }
            nested
        } else if path.extension().is_some_and(|s| s == "ron") {
            seed::from_text(&std::fs::read_to_string(path)?)
        } else {
            continue;
        };
        hash = seed::mix(
            hash,
            seed::mix(seed::from_text(&file.file_name().to_string_lossy()), part),
        );
    }
    Ok(hash)
}

fn run() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::Yes)?;
    let (mode, mut start, chosen) = args(launch.args.iter().cloned())?;
    chosen.check(&mode, launch.script.is_some())?;
    start.seed = launch.seed()?.unwrap_or(start.seed);
    let assets = std::env::var_os("ASSETS").map_or_else(|| PathBuf::from(ASSETS), PathBuf::from);
    let data = assets.join("data");
    let content = Arc::new(Content::load(&data).map_err(|e| e.to_string())?);
    if matches!(mode, Mode::Window) && !window::scripted() {
        let _ = DATA_REVISION.set(revision(&data).map_err(|e| e.to_string())?);
    }
    println!(
        "gunfight: seed {}, {} item kinds",
        start.seed,
        content.items().count()
    );
    match mode {
        Mode::Window => windowed::run(
            content,
            start,
            &launch,
            &chosen,
            (chosen.day.map(|d| d - 1), chosen.column),
        ),
        Mode::Headless => headless(content, start),
        Mode::Sim { seconds, bot } => {
            let began = Instant::now();
            let world = play::begin(&content, start, false)?;
            println!(
                "map made in {:.0} ms: {} rooms, {} doors, {} people",
                began.elapsed().as_secs_f64() * 1e3,
                world.run.rooms.len(),
                world.doors.len(),
                world.people.iter().count(),
            );
            for r in &world.run.rooms {
                println!(
                    "room at {:.1},{:.1}",
                    (r.min.x + r.max.x) * 0.5,
                    (r.min.y + r.max.y) * 0.5
                );
            }
            simulate(world, seconds, bot)
        }
        Mode::Map(file) => match chosen.day {
            // A day's ground (a storey of the block) from above.
            Some(d) => {
                let storey = chosen.storey.unwrap_or(1);
                use gunfight_sim::campaign::{journey, stage};
                let j = journey(start.seed);
                let day = j.days.get(d - 1).ok_or("--day: 1 to 10")?;
                let route = if chosen.column {
                    gunfight_sim::campaign::Route::Column
                } else {
                    gunfight_sim::campaign::Route::Garrison
                };
                let terms = stage::Terms {
                    floor: storey - 1,
                    route,
                    ..stage::Terms::default()
                };
                if storey > day.floors {
                    return Err(format!("--storey {storey}: day {d} has {}", day.floors));
                }
                let (world, stage) = stage::build(&content, day, terms)?;
                overview::write(&world, stage.search_area(), &file)
            }
            None => overview::write(&play::begin(&content, start, false)?, None, &file),
        },
    }
}

/// The way to run and the seed, from the arguments and `NATIVE_HEADLESS`.
/// What the command line chose besides the mode and the seed: Ten days
/// out or the older games, a run with no picture, one day as practice (from
/// 1) and a storey of it (from 1, for `--map`).
struct Chosen {
    fps: bool,
    preview: bool,
    days: bool,
    blind: bool,
    day: Option<usize>,
    storey: Option<u8>,
    /// The emptier road, After the Column (also chosen on the first briefing).
    column: bool,
}

impl Chosen {
    /// Refuses what would be silently ignored.
    fn check(&self, mode: &Mode, scripted: bool) -> Result<(), String> {
        let refuse = |why: &str| Err(format!("{why} ({USAGE})"));
        if self.preview && (!scripted || self.blind || self.days) {
            return refuse("--fps-preview: use --script WxH --theme NAME");
        }
        if self.fps && !matches!(mode, Mode::Window) {
            return refuse("--fps needs a window or --script");
        }
        if self.blind && !(scripted && matches!(mode, Mode::Window)) {
            return refuse("--blind: only with --script WxH, played in a window's place");
        }
        if self.day.is_some() && !self.days {
            return refuse("--day: a day of Ten days out, not with --world, --theme or --room");
        }
        if self.day.is_some() && !matches!(mode, Mode::Window | Mode::Map(_)) {
            return refuse("--day: played in a window or drawn with --map, not with --sim or headless");
        }
        if self.column && !(self.days && matches!(mode, Mode::Window | Mode::Map(_))) {
            return refuse("--column: a road of Ten days out, in a window or with --map --day");
        }
        if self.column && matches!(mode, Mode::Map(_)) && self.day.is_none() {
            return refuse("--column: with --map it needs --day N (a day's ground on that road)");
        }
        if self.storey.is_some() && !(self.day.is_some() && matches!(mode, Mode::Map(_))) {
            return refuse("--storey: only with --map FILE --day N");
        }
        Ok(())
    }
}

fn args(args: impl Iterator<Item = String>) -> Result<(Mode, Start, Chosen), String> {
    let headless = std::env::var_os("NATIVE_HEADLESS").is_some_and(|v| v == "1");
    let mut mode = if headless {
        Mode::Headless
    } else {
        Mode::Window
    };
    let (mut room, mut theme) = (None, None);
    let (mut world, mut blind) = (false, false);
    let (mut day, mut storey) = (None, None);
    let mut fps = false;
    let mut preview = false;
    let mut column = false;
    let mut args = args.peekable();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--sim" => {
                let seconds = match args.next_if(|a| !a.starts_with("--")) {
                    Some(s) => s
                        .parse()
                        .map_err(|_| format!("--sim {s}: not a whole number"))?,
                    None => 3,
                };
                mode = Mode::Sim {
                    seconds,
                    bot: matches!(mode, Mode::Sim { bot: true, .. }),
                };
            }
            "--bot" => {
                let seconds = match mode {
                    Mode::Sim { seconds, .. } => seconds,
                    _ => 3,
                };
                mode = Mode::Sim { seconds, bot: true };
            }
            "--room" => {
                let n = value(&mut args, "--room", "a number")?;
                let room_n = n.parse();
                room = Some(room_n.map_err(|_| format!("--room {n}: not a whole number"))?);
            }
            "--map" => mode = Mode::Map(PathBuf::from(value(&mut args, "--map", "a file")?)),
            "--theme" => theme = Some(value(&mut args, "--theme", "a name")?),
            "--fps" => fps = true,
            "--fps-preview" => {
                fps = true;
                preview = true;
            }
            "--world" => world = true,
            "--blind" => blind = true,
            "--column" => column = true,
            "--day" | "--storey" => {
                let n = value(&mut args, &arg, "a number")?;
                let n: u8 = n.parse().map_err(|_| format!("{arg} {n}: not a whole number"))?;
                if n == 0 {
                    return Err(format!("{arg} {n}: counted from 1"));
                }
                if arg == "--day" {
                    day = Some(usize::from(n));
                } else {
                    storey = Some(n);
                }
            }
            other => return Err(format!("{other}: unexpected ({USAGE})")),
        }
    }
    let days = !world && room.is_none() && theme.is_none();
    Ok((
        mode,
        Start {
            seed: fresh_seed(),
            room,
            theme,
        },
        Chosen {
            fps,
            preview,
            days,
            blind,
            day,
            storey,
            column,
        },
    ))
}

/// The value after `flag` (`what` it is, for the refusal).
fn value(
    args: &mut impl Iterator<Item = String>,
    flag: &str,
    what: &str,
) -> Result<String, String> {
    args.next()
        .ok_or_else(|| format!("{flag} without {what} ({USAGE})"))
}

/// A new seed each start: the clock's nanoseconds.
pub fn fresh_seed() -> u32 {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    now.subsec_nanos() ^ (now.as_secs() as u32)
}

/// The simulation alone: `seconds` of steps (the player played by a mind
/// if `bot`), then how the fight stands, and the places checked.
fn simulate(mut world: World, seconds: u32, bot: bool) -> Result<(), String> {
    if bot && let Some(player) = world.player {
        gunfight_sim::bots::adopt(&mut world, player, "operator")?;
    }
    let steps = u64::from(seconds) * u64::from(gunfight_sim::STEPS_PER_S);
    println!(
        "gunfight: {seconds} s ({steps} steps){}",
        if bot { ", the player a mind" } else { "" }
    );
    let condition = |world: &World| -> Vec<(gunfight_sim::PersonId, Condition)> {
        world
            .people
            .iter()
            .map(|(id, p)| (id, p.condition()))
            .collect()
    };
    let mut was = condition(&world);
    let trace = std::env::var_os("TRACE").is_some_and(|v| v == "1");
    let (mut think_worst, mut think_total) = (Duration::ZERO, Duration::ZERO);
    // Who has stood inside the still matter: the steps it has now in a row, and at most.
    let mut in_matter = std::collections::BTreeMap::<gunfight_sim::PersonId, (u64, u64)>::new();
    let began = Instant::now();
    let mut report = report::Report::new(&world);
    // Who has what, as drawn for this seed.
    for (id, p) in world.people.iter() {
        let gun = gunfight_sim::items::in_hands(&world.items, id).and_then(|g| world.def(g));
        let side = if world.player == Some(id) {
            "player"
        } else {
            "hostile"
        };
        println!(
            "  {side} {:?} holds {}",
            p.team,
            gun.map_or("nothing", |d| d.name.as_str())
        );
    }
    for _ in 0..steps {
        world.step();
        report.saw(&world);
        let think = world
            .stopwatch
            .stages()
            .find(|(s, _)| *s == Stage::Think)
            .map_or(Duration::ZERO, |(_, d)| d);
        (think_worst, think_total) = (think_worst.max(think), think_total + think);
        for (id, _) in world.people.iter() {
            let inside = gunfight_sim::body::walk::in_matter(&world, id);
            if inside || in_matter.contains_key(&id) {
                let (run, most) = in_matter.entry(id).or_default();
                *run = if inside { *run + 1 } else { 0 };
                *most = (*most).max(*run);
            }
        }
        let now = condition(&world);
        for ((id, before), (_, after)) in was.iter().zip(&now) {
            if before != after {
                let who = if world.player == Some(*id) {
                    "the player".to_owned()
                } else {
                    format!("{id:?}")
                };
                println!(
                    "  {:.1} s: {who} {after:?}",
                    world.steps as f32 / gunfight_sim::STEPS_PER_S as f32
                );
            }
        }
        was = now;
        if trace
            && world
                .steps
                .is_multiple_of(u64::from(gunfight_sim::STEPS_PER_S) * 2)
        {
            say_player(&world);
        }
    }
    println!("stepped in {:.1} ms", began.elapsed().as_secs_f64() * 1e3);
    report.say(&world);
    let (up, all) = gunfight_sim::bots::hostiles_up(&world);
    let player = world.me().map(|p| p.condition());
    println!(
        "hostiles up {up} of {all}{}; the player {player:?}",
        if up == 0 && all > 0 {
            " (room clear)"
        } else {
            ""
        }
    );
    let longest = in_matter.values().map(|(_, most)| *most).max().unwrap_or(0);
    println!(
        "in the matter: {} people, longest {:.2} s",
        in_matter.len(),
        longest as f32 / gunfight_sim::STEPS_PER_S as f32
    );
    println!(
        "think: worst {:.2} ms, mean {:.3} ms",
        think_worst.as_secs_f64() * 1e3,
        think_total.as_secs_f64() * 1e3 / steps.max(1) as f64
    );
    if world.places_finite() {
        println!("every place finite");
        Ok(())
    } else {
        Err(format!("a place that is not a number after {steps} steps"))
    }
}

/// Where the player stands and, played by a mind, what it is about
/// (`TRACE=1`, every two seconds of `--sim`): its plan, posture, what it
/// believes and how far off, its route, its gun's rounds.
fn say_player(world: &World) {
    let Some((id, p)) = world
        .player
        .and_then(|id| Some((id, world.people.get(id)?)))
    else {
        return;
    };
    let at = p.at.truncate();
    let mind = world.bots.mind(id);
    let belief = mind.and_then(|m| m.belief()).map_or_else(
        || "-".to_owned(),
        |c| {
            format!(
                "({:.1},{:.1}) {:.1} m sees {}",
                c.at.x,
                c.at.y,
                c.at.distance(at),
                c.sees
            )
        },
    );
    let held = gunfight_sim::items::in_hands(&world.items, id);
    let gun = held.map(|g| gunfight_sim::weapon::state(world, g));
    let name = |i: Option<gunfight_sim::ItemId>| {
        i.and_then(|i| world.def(i))
            .map_or("-", |d| d.name.as_str())
    };
    let slots: Vec<String> = world.hands.get(id).map_or_else(Vec::new, |k| {
        k.weapons
            .iter()
            .map(|g| {
                format!(
                    "{}{:?}",
                    name(*g),
                    g.map(|g| gunfight_sim::weapon::state(world, g))
                )
            })
            .collect()
    });
    println!(
        "  {:.0} s: player ({:.1},{:.1}) {:.1} m/s {:?} plan {:?} posture {:?} belief {belief} \
         waypoints {} blocked {:.1} holds {} {gun:?} slots {slots:?} doing {:?}",
        world.steps as f32 / gunfight_sim::STEPS_PER_S as f32,
        at.x,
        at.y,
        p.velocity.length(),
        p.condition(),
        mind.map(|m| m.plan),
        mind.map(|m| m.posture),
        mind.map_or(0, |m| m.route.waypoints.len()),
        mind.map_or(0.0, |m| m.blocked_s),
        name(held),
        gunfight_sim::tasks::doing(world, id).map(|d| d.task),
    );
}

/// What the headless run's input does, from the environment.
struct Scripted {
    frames: u32,
    fire_steps: u32,
    click_steps: u32,
    /// The window's scale factor (`SCALE`): the picture this many times
    /// the logical one, every point given scaled with it.
    scale: f64,
    cursor: glam::Vec2,
    /// Actions pressed at frames.
    presses: Vec<(Action, u32, u32)>,
    /// Drags with the left button: from a point to a point (picture
    /// pixels), begun at a frame.
    drags: Vec<(glam::Vec2, glam::Vec2, u32)>,
}

/// A scripted drag's travel, and its hold at the end before the release
/// (frames).
const DRAG_FRAMES: u32 = 12;

/// A point `x,y` in picture pixels.
fn point(at: &str) -> Option<glam::Vec2> {
    let (x, y) = at.split_once(',')?;
    Some(glam::vec2(x.trim().parse().ok()?, y.trim().parse().ok()?))
}

impl Scripted {
    fn from_env() -> Result<Self, String> {
        let steps = |name| -> Result<u32, String> {
            Ok(env_number::<f32>(name)?
                .map_or(0, |s| (s * gunfight_sim::STEPS_PER_S as f32) as u32))
        };
        let scale: f64 = env_number("SCALE")?.unwrap_or(1.0);
        if !(scale.is_finite() && scale > 0.0) {
            return Err(format!("SCALE={scale}: not a scale factor"));
        }
        // Points are given in the logical picture's pixels.
        let logical = |p: glam::Vec2| p * scale as f32;
        let cursor = logical(match std::env::var("CURSOR") {
            Ok(at) => point(&at).ok_or_else(|| format!("CURSOR={at}: not x,y in pixels"))?,
            Err(_) => glam::vec2(PICTURE[0] as f32, PICTURE[1] as f32) / 2.0,
        });
        let mut drags = Vec::new();
        for drag in std::env::var("DRAG")
            .unwrap_or_default()
            .split(';')
            .filter(|d| !d.is_empty())
        {
            let bad = || format!("DRAG={drag}: not x,y>x,y@frame");
            let (path, frame) = drag.split_once('@').ok_or_else(bad)?;
            let (from, to) = path.split_once('>').ok_or_else(bad)?;
            let (from, to) = (point(from).ok_or_else(bad)?, point(to).ok_or_else(bad)?);
            drags.push((
                logical(from),
                logical(to),
                frame.parse().map_err(|_| bad())?,
            ));
        }
        let mut presses = Vec::new();
        for press in std::env::var("PRESS")
            .unwrap_or_default()
            .split(',')
            .filter(|p| !p.is_empty())
        {
            let bad = || format!("PRESS={press}: not Action@frame[+frames]");
            let (name, frame) = press.split_once('@').ok_or_else(bad)?;
            let action = bindings::TABLE
                .iter()
                .find(|(a, ..)| format!("{a:?}") == name)
                .map(|(a, ..)| *a)
                .ok_or_else(bad)?;
            let (frame, held) = frame.split_once('+').unwrap_or((frame, "1"));
            let at = frame.parse().map_err(|_| bad())?;
            let held: u32 = held.parse().map_err(|_| bad())?;
            if held == 0 {
                return Err(bad());
            }
            presses.push((action, at, held));
        }
        Ok(Self {
            frames: env_number("FRAMES")?.unwrap_or(60),
            fire_steps: steps("FIRE_S")?,
            click_steps: steps("CLICK_S")?,
            scale,
            cursor,
            presses,
            drags,
        })
    }

    /// The input at frame `n`: the left button held or clicked, and the
    /// actions pressed then (let go the frame after).
    fn feed(&self, input: &mut window::Input, n: u32) {
        // Held through FIRE_S; clicked through CLICK_S: down 0.1 s, up 0.1 s.
        let clicking = n <= self.click_steps && ((n - 1) / CLICK_STEPS).is_multiple_of(2);
        // A drag: the cursor carried from its start to its end, held there
        // a moment (the verdict shown), then let go.
        let mut dragging = false;
        for &(from, to, at) in &self.drags {
            if let Some(elapsed) = n.checked_sub(at)
                && elapsed <= 2 * DRAG_FRAMES
            {
                let t = (elapsed as f32 / DRAG_FRAMES as f32).min(1.0);
                input.cursor = Some(from.lerp(to, t).to_array());
                dragging = elapsed < 2 * DRAG_FRAMES;
            }
        }
        let set = |input: &mut window::Input, button: Button, down: bool| {
            if down {
                input.press(raw(button))
            } else {
                input.release(raw(button))
            }
        };
        set(
            input,
            Button::Mouse(MouseButton::Left),
            n <= self.fire_steps || clicking || dragging,
        );
        for &(action, at, held) in &self.presses {
            let Some((binding, _)) = bindings::of(action) else {
                continue;
            };
            let modifier = binding
                .with
                .and_then(|m| m.keys().first().copied())
                .map(Button::Key);
            let down = if at == n {
                true
            } else if at.checked_add(held) == Some(n) {
                false
            } else {
                continue;
            };
            if let Some(m) = modifier {
                set(input, m, down);
            }
            set(input, binding.button, down);
        }
    }
}

/// Headless: the loop counted in steps, drawn off screen, the last frame
/// kept as a picture; the frames' times written as JSON if asked. The
/// player is played through the window's own input (`Scripted`), or by a
/// mind (`BOT=1`).
fn headless(content: Arc<Content>, start: Start) -> Result<(), String> {
    let script = Scripted::from_env()?;
    let shots = std::env::var_os("SHOTS").map(PathBuf::from);
    let frame_time = std::env::var_os("FRAME_TIME").map(PathBuf::from);
    let bot = std::env::var_os("BOT").is_some_and(|v| v == "1");
    let mut play = Play::new(content, start, bot, None)?;
    let size = PICTURE.map(|v| (f64::from(v) * script.scale).round() as u32);
    let mut renderer = Renderer::headless(size).map_err(|e| e.to_string())?;
    play.fit(script.scale);
    // For pictures: the player stood at `AT=x,y` (metres on the map), or
    // before something to kick (`AT=door`, `AT=hostile`, `AT=<material>`),
    // the cursor kept on it.
    let at = std::env::var("AT").unwrap_or_default();
    let before = (!at.is_empty() && point(&at).is_none())
        .then(|| facing(&play.world, &at))
        .flatten()
        .or_else(|| point(&at).map(|p| (p, None)));
    let mark = before.and_then(|(_, m)| m);
    if let Some((at, m)) = before {
        println!("stood at {at:.2}, kicking at {m:.2?}");
    }
    if let Some((at, _)) = before
        && let Some(player) = play.world.player
        && let Some(p) = play.world.people.get_mut(player)
    {
        p.at = at.extend(0.0);
        p.facing = mark.map_or(p.facing, |m| (m - at).to_angle());
        gunfight_sim::body::walk::place(&mut play.world);
    }
    loot(&mut play.world, play.start.seed)?;
    play.camera.zoom(env_number("ZOOM")?.unwrap_or(0.0));
    let mut input = window::Input::default();
    input.cursor = Some(script.cursor.to_array());
    let mut times = Times::default();
    // A run too short to settle is measured whole.
    let settle = if script.frames > SETTLE + 1 {
        SETTLE
    } else {
        0
    };
    let began = Instant::now();
    let follow = std::env::var_os("AIM").is_some_and(|v| v == "hostile");
    let aim_off = std::env::var("AIM_OFF")
        .ok()
        .and_then(|v| point(&v))
        .unwrap_or_default();
    let mut tally = Tally::default();
    // A strip of pictures: every Nth frame written besides the last.
    let every: Option<u32> = env_number("SHOT_EVERY")?;
    for n in 1..=script.frames {
        let frame_began = Instant::now();
        script.feed(&mut input, n);
        let target = nearest_hostile(&play.world).filter(|_| follow);
        tally.aimed = target;
        if let Some(at) = target.map(|a| a + aim_off).or(mark) {
            // The lead moves the view with the cursor: settled in a few.
            for _ in 0..8 {
                let view = play.view();
                play.cursor = Some(camera::on_picture(&view, at, renderer.size()));
                input.cursor = play.cursor.map(|c| c.to_array());
            }
        }
        // One step a frame, the frame's and the step's input the same.
        let size = renderer.size();
        play.frame(&mut input, size)?;
        if play.step(&mut input, size) {
            renderer.saw(&play.world);
            tally.saw(&play.world);
        }
        input.seen();
        let stepped = Instant::now();
        let view = play.view();
        if every.is_some() {
            for (_, p) in play.world.people.iter() {
                if p.ragdoll
                    .as_ref()
                    .is_some_and(|r| r.since + 1 == play.world.steps)
                {
                    let on = camera::on_picture(&view, p.at.truncate(), renderer.size());
                    println!("fell: frame {n}, picture ({:.0}, {:.0})", on.x, on.y);
                }
            }
        }
        let quads = play.quads(renderer.size());
        let frame = Frame {
            world: &play.world,
            blend: 0.0,
            view,
            quads: &quads,
            sky: None,
            outline: None,
        };
        let last = n == script.frames;
        let strip = every.is_some_and(|k| k > 0 && n.is_multiple_of(k));
        match shots.as_deref().filter(|_| last || strip) {
            Some(dir) if strip => {
                let path = dir.join(format!("gunfight-{n:05}.png"));
                renderer.picture(&frame, &path).map_err(|e| e.to_string())?;
            }
            Some(dir) => picture(&mut renderer, &frame, dir)?,
            None => renderer.offscreen(&frame).map_err(|e| e.to_string())?,
        }
        // The frame's time holds its GPU work.
        renderer.finish().map_err(|e| e.to_string())?;
        let finished = Instant::now();
        // The last frame's picture is read back: not a frame's time.
        if n > settle && !last {
            times.add(frame_began, stepped, finished, &play.world.stopwatch);
            times.gpu(renderer.gpu_ms());
        }
        if play.quit {
            break;
        }
    }
    println!(
        "gunfight: {} frames headless in {:.1} ms",
        script.frames,
        began.elapsed().as_secs_f64() * 1e3
    );
    tally.say(&play.world);
    if let Some(path) = frame_time {
        times.write(&path, renderer.size())?;
        println!("frame times in {}", path.display());
    }
    Ok(())
}

/// What a headless run's steps did: shots fired, strikes on matter,
/// voxels knocked out, wounds the player gave; the player's shots at a
/// hostile in sight, and what each first struck: his soft matter, his
/// hard (a plate, a helmet, his gun), matter short of him, matter past
/// him; the player's shots with no hostile in sight.
#[derive(Debug, Default)]
struct Tally {
    fired: u32,
    strikes: u32,
    knocked: u32,
    wounds: u32,
    mine: u32,
    soft: u32,
    hard: u32,
    short: u32,
    past: u32,
    blind: u32,
    /// The hostile the cursor is on this frame (where he stands).
    aimed: Option<glam::Vec2>,
    /// The player's last shot, while it has not struck him: where it left
    /// from, how far its target was, and whether its round's last strike
    /// was short of him.
    shot: Option<(glam::Vec2, f32, Option<bool>)>,
}

impl Tally {
    fn saw(&mut self, world: &World) {
        let player = world.player;
        for event in &world.events {
            match *event {
                gunfight_sim::Event::Shot { by, at, .. } if Some(by) == player => {
                    self.fired += 1;
                    self.resolve();
                    match self.aimed {
                        Some(target) => {
                            self.mine += 1;
                            let from = at.truncate();
                            self.shot = Some((from, from.distance(target), None));
                        }
                        None => self.blind += 1,
                    }
                }
                gunfight_sim::Event::Shot { .. } => self.fired += 1,
                gunfight_sim::Event::Struck {
                    by,
                    on,
                    at,
                    material,
                    ..
                } => {
                    self.strikes += 1;
                    if let Some((from, far, _)) = self.shot.filter(|_| Some(by) == player) {
                        let hostile = on.is_some_and(|p| hostiles(world).any(|(h, _)| h == p));
                        let materials = world.physics.materials();
                        let hard = world
                            .content
                            .material(materials, material)
                            .is_some_and(|m| m.hardness >= 0.6);
                        // Short of him by more than his breadth: what stood
                        // between.
                        let short = at.truncate().distance(from) < far - 0.4;
                        match (hostile, hard) {
                            (true, true) => self.hard += 1,
                            (true, false) => self.soft += 1,
                            (false, _) => self.shot = Some((from, far, Some(short))),
                        }
                        if hostile {
                            self.shot = None;
                        }
                    }
                }
                gunfight_sim::Event::Broke { voxels, .. } => self.knocked += voxels,
                gunfight_sim::Event::Wounded { by: Some(by), .. } if Some(by) == player => {
                    self.wounds += 1
                }
                _ => {}
            }
        }
    }

    /// The last shot, never seen to strike him, counted by where its
    /// round's last strike was: short of him (what stood between) or past.
    fn resolve(&mut self) {
        match self.shot.take() {
            Some((_, _, Some(true))) => self.short += 1,
            Some((_, _, Some(false))) => self.past += 1,
            _ => {}
        }
    }

    fn say(&mut self, world: &World) {
        self.resolve();
        let Self {
            fired,
            strikes,
            knocked,
            wounds,
            mine,
            soft,
            hard,
            short,
            past,
            blind,
            ..
        } = *self;
        println!("{fired} shots, {strikes} strikes on matter, {knocked} voxels knocked out");
        let (up, all) = gunfight_sim::bots::hostiles_up(world);
        let none = mine.saturating_sub(soft + hard + short + past);
        println!(
            "the player: of {mine} shots at a hostile in sight, {} struck him ({hard} on his \
             armour or gun first), {short} struck matter short of him, {past} matter past him, \
             {none} nothing; {blind} shots with none in sight; {wounds} wounds given; hostiles \
             up {up} of {all}",
            soft + hard
        );
    }
}

/// The hostiles: their ids and bodies.
fn hostiles(
    world: &World,
) -> impl Iterator<Item = (gunfight_sim::PersonId, &gunfight_sim::body::Person)> {
    let minds = world.bots.minds.iter().filter(|(_, m)| m.hostile);
    minds.filter_map(|(id, _)| Some((*id, world.people.get(*id)?)))
}

/// Where the standing hostile nearest the player that the player has a
/// clear line to (eyes to its middle) stands, on the map.
fn nearest_hostile(world: &World) -> Option<glam::Vec2> {
    let player = world.player?;
    let eye = gunfight_sim::sight::looker(world, player)?.eye;
    let me = eye.truncate();
    hostiles(world)
        .filter(|(_, p)| p.condition() == Condition::Up)
        .filter(|(id, p)| {
            let skip = [
                gunfight_sim::sight::matter(world, player),
                gunfight_sim::sight::matter(world, *id),
            ]
            .concat();
            gunfight_sim::sight::clear(world, (eye, p.at.with_z(p.at.z + 1.2)), &skip)
        })
        .map(|(_, p)| p.at.truncate())
        .min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)))
}

/// Where the player stands to kick `what` (`AT=`), and the point it kicks
/// at: 0.7 m before the nearest door's leaf or hostile (on its feet or
/// fallen), on the side nearer the player; or before the nearest still
/// matter of that material (within 100 m) that a kick from there meets
/// first, low or high (`wood^brick`: that material high over the other
/// low, boards over a sill).
fn facing(world: &World, what: &str) -> Option<(glam::Vec2, Option<glam::Vec2>)> {
    use glam::Vec2;
    let me = world.me()?.at.truncate();
    let by_distance = |a: &Vec2, b: &Vec2| a.distance(me).total_cmp(&b.distance(me));
    let (mark, normal) = match what {
        "phone" => {
            let at = world
                .items
                .iter()
                .filter(|(id, _)| gunfight_sim::atlas::has_texts(world, *id))
                .filter_map(|(id, _)| gunfight_sim::items::ops::position(world, id))
                .map(|p| p.truncate())
                .min_by(by_distance)?;
            return Some((at, None));
        }
        "door" => world
            .doors
            .iter()
            .filter_map(|d| {
                let b = world.physics.body(d.body)?;
                Some((
                    b.middle().truncate(),
                    (b.pose().rot * glam::Vec3::Y).truncate(),
                ))
            })
            .min_by(|a, b| by_distance(&a.0, &b.0))?,
        "hostile" => {
            let at = hostiles(world)
                .map(|(_, p)| p.at.truncate())
                .min_by(by_distance)?;
            (at, (me - at).normalize_or(Vec2::X))
        }
        name => return before_matter(world, me, name),
    };
    let side = if (me - mark).dot(normal) < 0.0 {
        -1.0
    } else {
        1.0
    };
    let stand = mark + normal * side * 0.7;
    Some((stand, Some(mark)))
}

/// Before the nearest still matter named `what` (`facing`).
fn before_matter(
    world: &World,
    me: glam::Vec2,
    what: &str,
) -> Option<(glam::Vec2, Option<glam::Vec2>)> {
    use glam::{Vec2, Vec3};
    let (high, low) = what
        .split_once('^')
        .map_or((what, None), |(h, l)| (h, Some(l)));
    let materials = world.physics.materials();
    let (high, low) = (materials.id(high)?, low.and_then(|l| materials.id(l)));
    let still = world.physics.object(gunfight_sim::Owner::Still)?;
    let pose = world.physics.scene().pose(gunfight_sim::Owner::Still)?;
    let at = |p: Vec3| {
        still
            .get(still.voxel_at(pose.to_local(p)))
            .map(|v| materials.solid_of(v.material))
    };
    // What a kick from `from` along `way` at height `z` meets first.
    let meets = |from: Vec2, way: Vec2, z: f32| {
        let ray = (from.extend(z), way.extend(0.0), 1.0);
        world
            .physics
            .scene()
            .walk_lazy(ray, |_| true)
            .next()
            .map(|h| materials.solid_of(h.matter.material))
    };
    let mut found = Vec::new();
    let n = (100.0 / gunfight_sim::map::VOXEL_M) as i32;
    for y in -n..=n {
        for x in -n..=n {
            let p = me + glam::vec2(x as f32, y as f32) * gunfight_sim::map::VOXEL_M;
            let hit = match low {
                Some(l) => at(p.extend(1.0)) == Some(high) && at(p.extend(0.55)) == Some(l),
                None => at(p.extend(0.55)) == Some(high),
            };
            if hit {
                found.push(p);
            }
        }
    }
    found.sort_by(|a, b| a.distance(me).total_cmp(&b.distance(me)));
    let z = if low.is_some() { 1.0 } else { 0.55 };
    for p in found {
        for n in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
            let stand = p + n * 0.6;
            let room = [0.0, 0.25, -0.25].iter().all(|s: &f32| {
                let q = stand + n.perp() * *s;
                [0.4, 1.2, 1.6].iter().all(|z| at(q.extend(*z)).is_none())
            });
            if room && meets(stand, -n, z) == Some(high) {
                return Some((stand, Some(p)));
            }
        }
    }
    None
}

/// For looting, from the environment: the `KILL=N` hostiles nearest the
/// player laid dead in a fan west of them (the start's wall is east), what
/// they hold let fall; `GIVE=id,...`, each gun let fall at the player's
/// feet, fed, its spare feeds beside it (`seed` its draw's).
fn loot(world: &mut World, seed: u32) -> Result<(), String> {
    if let Some(n) = env_number::<usize>("KILL")?
        && let Some(me) = world.me().map(|p| p.at)
    {
        let mut near: Vec<(gunfight_sim::PersonId, f32)> = hostiles(world)
            .map(|(id, p)| (id, p.at.distance(me)))
            .collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (k, (id, _)) in near.into_iter().take(n).enumerate() {
            if let Some(p) = world.people.get_mut(id) {
                let angle = std::f32::consts::PI + (k as f32 - (n as f32 - 1.0) / 2.0) * 0.8;
                p.at = me + (glam::Vec2::from_angle(angle) * 1.2).extend(0.0);
                p.health.hp = -1.0;
            }
        }
        gunfight_sim::body::walk::place(world);
    }
    for (n, id) in std::env::var("GIVE")
        .unwrap_or_default()
        .split(',')
        .enumerate()
    {
        let Some(player) = world.player.filter(|_| !id.is_empty()) else {
            continue;
        };
        let def = world
            .content
            .item_id(id)
            .ok_or_else(|| format!("GIVE={id}: no such item"))?;
        let seed = u32::try_from(n).unwrap_or(0).wrapping_add(seed);
        gunfight_sim::loadout::lay_armed(world, player, def, seed)
            .ok_or_else(|| format!("GIVE={id}: not a gun that can be fed"))?;
    }
    Ok(())
}
/// The number in the environment variable `name`, if it is set.
fn env_number<T: std::str::FromStr>(name: &str) -> Result<Option<T>, String> {
    match std::env::var(name) {
        Ok(v) => v
            .parse()
            .map(Some)
            .map_err(|_| format!("{name}={v}: not a number")),
        Err(_) => Ok(None),
    }
}

fn picture(renderer: &mut Renderer, frame: &Frame, dir: &Path) -> Result<(), String> {
    let path = dir.join("gunfight.png");
    renderer.picture(frame, &path).map_err(|e| e.to_string())?;
    println!("gunfight: the last frame in {}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripted_drag_uses_elapsed_frames_without_premature_release() {
        let from = glam::vec2(10.0, 20.0);
        let to = glam::vec2(110.0, 20.0);
        let script = Scripted {
            frames: 60,
            fire_steps: 0,
            click_steps: 0,
            scale: 1.0,
            cursor: glam::Vec2::ZERO,
            presses: Vec::new(),
            drags: vec![(from, to, 10)],
        };
        let left = raw(Button::Mouse(MouseButton::Left));
        let mut input = window::Input::default();
        // Start, midpoint, hold, and release boundaries.
        script.feed(&mut input, 10);
        assert!(input.held(left));
        assert_eq!(input.cursor, Some(from.to_array()));

        script.feed(&mut input, 10 + DRAG_FRAMES);
        assert!(input.held(left));
        assert_eq!(input.cursor, Some(to.to_array()));

        script.feed(&mut input, 10 + 2 * DRAG_FRAMES - 1);
        assert!(input.held(left));

        script.feed(&mut input, 10 + 2 * DRAG_FRAMES);
        assert!(!input.held(left));
        assert_eq!(input.cursor, Some(to.to_array()));

        // A drag starting at u32::MAX presses on u32::MAX rather than releasing.
        let edge = Scripted {
            drags: vec![(from, to, u32::MAX)],
            ..script
        };
        let mut edge_in = window::Input::default();
        edge.feed(&mut edge_in, u32::MAX);
        assert!(edge_in.held(left));
        assert_eq!(edge_in.cursor, Some(from.to_array()));
    }
}
