//! Procedural music radio. Pick a genre (or any), then press Next.
//!
//! `--genre NAME --seed N` opens an exact song. `--device null --headless S`
//! runs audio for S seconds without a window. `--screenshot PATH --at S`
//! renders the screen without a sound device; `--view` selects its layout.
//! `--score PATH` and `--export PATH [--seconds S]` write offline artifacts.

mod genre;
mod live;
mod scope;
mod text;
mod view;

#[cfg(test)]
mod route_laws;
#[cfg(test)]
mod tests;

use genre::{Genre, Selection, Tune};
use live::{App, Radio};
use radio::sound::Device;
use std::path::{Path, PathBuf};
use std::time::Duration;
use web_time::Instant;
use tui::crossterm::event::Event;
use view::Layout;
use window::{Config, Launch, Pixels, Script, Seeded};

/// This app's name: on its window, in its files and in what it says.
pub const NAME: &str = "breakcore-a";

/// The one job a command line asks for.
#[derive(Clone, Debug, PartialEq)]
enum Job {
    Window,
    Score(PathBuf),
    Export(PathBuf),
    Screenshot(PathBuf),
    Screenshots(PathBuf),
    Headless(f64),
}

/// What the command line asked for.
#[derive(Clone, Debug)]
struct Asked {
    job: Job,
    selection: Selection,
    /// An export's length; a picture's moment, size and display scale.
    seconds: Option<f64>,
    at: f64,
    view: Option<Layout>,
    size: [u32; 2],
    scale: f64,
    device: Device,
    gain: f32,
    paused: bool,
    soak: bool,
}

/// `text` as a number that is one and is not under zero, for `flag`.
fn amount(flag: &str, text: &str) -> Result<f64, String> {
    match text.parse::<f64>() {
        Ok(n) if n.is_finite() && n >= 0.0 => Ok(n),
        _ => Err(format!("{flag} {text}: a number, not below zero")),
    }
}

fn parse(args: &[String]) -> Result<Asked, String> {
    let mut asked = Asked {
        job: Job::Window,
        selection: Selection::Genre(Genre::Breakcore),
        seconds: None,
        at: 0.0,
        view: None,
        size: [1600, 900],
        scale: 1.0,
        device: Device::Default,
        gain: 0.8,
        paused: false,
        soak: false,
    };
    let mut null_rate = None;
    let job = |asked: &mut Asked, flag: &str, job: Job| match asked.job {
        Job::Window => {
            asked.job = job;
            Ok(())
        }
        _ => Err(format!("{flag}: one job at a time")),
    };
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--genre" => {
                let v = value()?;
                asked.selection = Selection::named(v).ok_or_else(|| {
                    let all: Vec<_> = Selection::all().map(Selection::name).collect();
                    format!("--genre {}, not {v:?}", all.join(" or "))
                })?;
            }
            "--score" => {
                let path = value()?.into();
                job(&mut asked, flag, Job::Score(path))?;
            }
            "--export" => {
                let path = value()?.into();
                job(&mut asked, flag, Job::Export(path))?;
            }
            "--screenshot" => {
                let path = value()?.into();
                job(&mut asked, flag, Job::Screenshot(path))?;
            }
            "--screenshots" => {
                let dir = value()?.into();
                job(&mut asked, flag, Job::Screenshots(dir))?;
            }
            "--view" => {
                let v = value()?;
                asked.view = Some(
                    Layout::parse(v)
                        .ok_or_else(|| format!("--view cockpit, tracker or decks, not {v:?}"))?,
                );
            }
            "--headless" => {
                let s = amount(flag, value()?)?;
                job(&mut asked, flag, Job::Headless(s))?;
            }
            "--seconds" => asked.seconds = Some(amount(flag, value()?)?),
            "--at" => asked.at = amount(flag, value()?)?,
            "--size" => {
                let v = value()?;
                let size = v
                    .split_once('x')
                    .and_then(|(w, h)| Some([w.parse::<u32>().ok()?, h.parse::<u32>().ok()?]));
                asked.size = size
                    .filter(|[w, h]| *w > 0 && *h > 0)
                    .ok_or_else(|| format!("--size {v}: a width and a height, as 1600x900"))?;
            }
            "--scale" => {
                let v = value()?;
                asked.scale = amount(flag, v)?;
                if asked.scale <= 0.0 {
                    return Err(format!("--scale {v}: a number above zero"));
                }
            }
            "--device" => {
                asked.device = match value()?.as_str() {
                    "null" => Device::Null(None),
                    name => Device::Named(name.to_owned()),
                }
            }
            "--null-rate" => {
                let v = value()?;
                null_rate = Some(v.parse().map_err(|_| format!("--null-rate R, not {v:?}"))?);
            }
            "--gain" => {
                let v = value()?;
                let g: f32 = v.parse().map_err(|_| format!("--gain 0..1, not {v:?}"))?;
                if !(0.0..=1.0).contains(&g) {
                    return Err(format!("--gain 0..1, not {g}"));
                }
                asked.gain = g;
            }
            "--paused" => asked.paused = true,
            "--soak" => asked.soak = true,
            other => {
                return Err(format!(
                    "unknown argument {other:?} (see the top of main.rs)"
                ));
            }
        }
    }
    if let (Device::Null(to), Some(r)) = (&mut asked.device, null_rate) {
        *to = Some(r);
    }
    if asked.seconds.is_some() && !matches!(asked.job, Job::Export(_)) {
        return Err("--seconds goes with --export".into());
    }
    Ok(asked)
}

/// The layout the window opens on, and a picture shows: the one
/// `BREAKCORE_VIEW` names (`cockpit`, `tracker` or `decks`), else the
/// cockpit.
fn layout_env() -> Result<Layout, String> {
    match std::env::var("BREAKCORE_VIEW") {
        Ok(word) => {
            Layout::parse(&word).ok_or(format!("BREAKCORE_VIEW={word}: cockpit, tracker or decks"))
        }
        Err(_) => Ok(Layout::default()),
    }
}

fn layout_of(asked: &Asked) -> Result<Layout, String> {
    match asked.view {
        Some(layout) => Ok(layout),
        None => layout_env(),
    }
}

/// Keys named in a line (`c,down,down,tab`: a character, or up, down,
/// left, right, enter, esc, tab, backspace, space), each pressed and let go.
fn shot_keys(line: &str) -> Result<Vec<Event>, String> {
    use tui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let mut events = Vec::new();
    for name in line.split(',').filter(|n| !n.is_empty()) {
        let mut letters = name.chars();
        let code = match (name, letters.next(), letters.next()) {
            ("up", ..) => KeyCode::Up,
            ("down", ..) => KeyCode::Down,
            ("left", ..) => KeyCode::Left,
            ("right", ..) => KeyCode::Right,
            ("space", ..) => KeyCode::Char(' '),
            ("enter", ..) => KeyCode::Enter,
            ("esc", ..) => KeyCode::Esc,
            ("tab", ..) => KeyCode::Tab,
            ("backspace", ..) => KeyCode::Backspace,
            (_, Some(one), None) => KeyCode::Char(one),
            _ => return Err(format!("BREAKCORE_SHOT_KEYS: no key {name:?}")),
        };
        for kind in [KeyEventKind::Press, KeyEventKind::Release] {
            let key = KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind);
            events.push(Event::Key(key));
        }
    }
    Ok(events)
}

/// An error if `path` is there already: asked before the costly work (what
/// keeps a file from being written over is that it is created anew or not
/// at all).
fn fresh(path: &Path, what: &str) -> Result<(), String> {
    match path.exists() {
        true => Err(format!(
            "{} is there already: {what} never writes over a file",
            path.display()
        )),
        false => Ok(()),
    }
}

/// The song as text at `path`.
fn score(tune: Tune, path: &Path) -> Result<(), String> {
    fresh(path, "a score")?;
    let w = tune.write(false, &mut compose::pattern::lower::Tapes::default())?;
    let said = text::score(tune, &w.sheet);
    window::data::write_whole(path, said.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

/// The song rendered offline to a stereo WAV file at `path`: all of it and
/// two seconds after it for its tails, or its first `seconds`.
fn export(tune: Tune, path: &Path, seconds: Option<f64>) -> Result<(), String> {
    fresh(path, "an export")?;
    let w = tune.write(false, &mut compose::pattern::lower::Tapes::default())?;
    let rate = f64::from(w.song.rate());
    let late = w.song.latency() as usize;
    let whole = w.sheet.seconds() + 2.0;
    let frames = (seconds.map_or(whole, |s| s.min(whole)) * rate).round() as usize;
    let all = synth::mixer::render(&w.song, frames + late, 2).map_err(|e| format!("{e:?}"))?;
    let audio = all.get(2 * late..).unwrap_or(&[]);
    let said = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut out = synth::play::wav::Writer::create_new(path).map_err(said)?;
    let wrote = out.push(audio).and_then(|()| out.finish());
    if wrote.is_err() {
        // (What could not be written whole is not left behind.)
        let _ = std::fs::remove_file(path);
    }
    wrote.map_err(said)?;
    println!(
        "exported {} ({:.1} s of {} {}, {:.0} bpm)",
        path.display(),
        frames as f64 / rate,
        tune.genre.name(),
        tune.seed,
        w.sheet.bpm
    );
    Ok(())
}

/// One picture of the window as a PNG at `path`, with no window and no
/// sound card: the song `asked.at` seconds in, the engine played up to
/// that moment so the scopes show its sound.
fn screenshot(asked: &Asked, tune: Tune, path: &Path) -> Result<(), String> {
    fresh(path, "a screenshot")?;
    let layout = layout_of(asked)?;
    let keys = match std::env::var("BREAKCORE_SHOT_KEYS") {
        Ok(line) => shot_keys(&line)?,
        Err(_) => Vec::new(),
    };
    let pixels = Pixels::new(asked.size, asked.scale)?;
    let [w, h] = asked.size.map(f64::from);
    let config = Config {
        size: [w, h],
        ..Config::new(NAME)
    };
    let at = asked.at;
    let selection = asked.selection;
    let make = move || {
        let mut view = live::pictured(tune, at)?;
        view.layout = layout;
        view.selection = selection;
        let mut app = App::pictured(view);
        for event in &keys {
            tui::App::event(&mut app, event);
        }
        Ok(Radio::new(app))
    };
    let mut run = Script::new(&config, make, pixels, true)?;
    for line in ["frames 2".to_owned(), format!("shot {}", path.display())] {
        if let Some(answer) = run.command(&line, &|| false)?
            && answer.starts_with("err")
        {
            return Err(answer);
        }
    }
    println!("saved {}", path.display());
    Ok(())
}

/// Every genre in every layout as PNGs under `dir` (`{genre}-{layout}.png`).
fn screenshots(asked: &Asked, seed: u64, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for genre in Genre::ALL {
        for layout in Layout::ALL {
            let path = dir.join(format!(
                "{}-{}.png",
                genre.name().replace(' ', "-"),
                layout.word()
            ));
            fresh(&path, "a screenshot")?;
        }
    }
    let keys = match std::env::var("BREAKCORE_SHOT_KEYS") {
        Ok(line) => shot_keys(&line)?,
        Err(_) => Vec::new(),
    };
    let pixels = Pixels::new(asked.size, asked.scale)?;
    let [w, h] = asked.size.map(f64::from);
    let config = Config {
        size: [w, h],
        ..Config::new(NAME)
    };
    let at = asked.at;
    for &genre in Genre::ALL {
        let tune = Selection::Genre(genre).tune(seed);
        let keys = keys.clone();
        let make = move || {
            let mut view = live::pictured(tune, at)?;
            view.layout = Layout::Cockpit;
            let mut app = App::pictured(view);
            for event in &keys {
                tui::App::event(&mut app, event);
            }
            Ok(Radio::new(app))
        };
        let mut run = Script::new(&config, make, pixels, true)?;
        for (i, layout) in Layout::ALL.iter().enumerate() {
            let path = dir.join(format!(
                "{}-{}.png",
                genre.name().replace(' ', "-"),
                layout.word()
            ));
            let mut cmds = Vec::new();
            if i > 0 {
                cmds.push("type v".to_owned());
            }
            cmds.push("frames 2".to_owned());
            cmds.push(format!("shot {}", path.display()));
            for line in cmds {
                if let Some(answer) = run.command(&line, &|| false)?
                    && answer.starts_with("err")
                {
                    return Err(answer);
                }
            }
            println!("saved {}", path.display());
        }
    }
    Ok(())
}

/// How the music starts, as the command line asked.
fn opening(asked: &Asked) -> live::Opening {
    live::Opening {
        gain: asked.gain,
        paused: asked.paused,
        selection: asked.selection,
    }
}

/// Runs with no window for `seconds`, exercising its controls if `soak`; says how
/// the audio thread did each minute and at the end.
fn headless(asked: &Asked, seed: u64, seconds: f64) -> Result<(), String> {
    let tune = asked.selection.tune(seed);
    let mut app = live::start(tune, &opening(asked), &asked.device, Layout::default())?;
    let began = Instant::now();
    let (mut turn, mut next, mut said) = (0u64, 3.0, 0u64);
    while began.elapsed().as_secs_f64() < seconds {
        std::thread::sleep(Duration::from_millis(50));
        tui::App::frame(&mut app, 0.05);
        let t = began.elapsed().as_secs_f64();
        if asked.soak && t >= next {
            app.exercise(turn);
            turn += 1;
            next += 0.5 + 2.5 * ((turn * 7919) % 11) as f64 / 10.0;
        }
        if t as u64 / 60 > said {
            said = t as u64 / 60;
            println!("{:.0}s {}", t, app.report());
        }
    }
    println!(
        "end {:.0}s controls {turn} {}",
        began.elapsed().as_secs_f64(),
        app.report()
    );
    Ok(())
}

/// The seed a launch plays: the one asked for (`--seed`), exactly; else,
/// in the window, one from the clock, so each launch plays songs of its own
/// (the head shows it, to note a song); else seed 1, for a headless job.
fn launch_seed(asked: Option<u64>, windowed: bool) -> u64 {
    let clock = || {
        let since = web_time::UNIX_EPOCH.elapsed().unwrap_or_default();
        u64::from(since.subsec_nanos()).max(1)
    };
    asked.unwrap_or_else(|| if windowed { clock() } else { 1 })
}

fn main() -> Result<(), String> {
    let launch = Launch::from_env(Seeded::Yes)?;
    let asked = parse(&launch.args)?;
    let seed = launch_seed(launch.seed()?, asked.job == Job::Window);
    match &asked.job {
        Job::Score(path) => score(asked.selection.tune(seed), path),
        Job::Export(path) => export(asked.selection.tune(seed), path, asked.seconds),
        Job::Screenshot(path) => screenshot(&asked, asked.selection.tune(seed), path),
        Job::Screenshots(dir) => screenshots(&asked, seed, dir),
        Job::Headless(s) => headless(&asked, seed, *s),
        Job::Window => {
            let layout = layout_of(&asked)?;
            let config = Config {
                size: [1600.0, 900.0],
                min_size: Some([640.0, 400.0]),
                ..Config::new(NAME)
            };
            window::launch(config, &launch, || {
                let tune = asked.selection.tune(seed);
                live::start(tune, &opening(&asked), &asked.device, layout).map(Radio::new)
            })
        }
    }
}
