//! breakcore-a: generated music played live and endlessly, shown as a
//! sampler's face. A genre writes a song from a seed (and a take of each
//! lock group, and its typed settings); the engine plays it on the sound
//! card; before it ends the next one is ready and comes in where it ends.
//! The window has three layouts (the cockpit, the tracker, the big decks
//! and scopes); with no window it does one job of the contract.
//!
//! ```text
//! cargo run --release -p breakcore-a -- [FLAGS]
//!
//!   --genre NAME              the genre (breakcore, thall, dubstep, trap)
//!   --band NAME               re-band the score (electric, electronic, 808,
//!                             chamber, chopped)
//!   --seed N                  the seed (the window's own: one from the
//!                             clock; a headless job's: 1)
//!   --set NAME=VALUE          a setting of the genre at a value (a number,
//!                             or a choice's name), e.g. --set world=dark
//!                             or --genre trap --set style=ukdrill,
//!                             as often as there are settings
//!   --takes G=N,...           lock groups at their takes, e.g. breaks=2
//!
//!   --score PATH              no window: the song as text
//!   --export PATH             no window: the song as a stereo WAV file,
//!     --seconds N             all of it (and its tail), or its first N
//!   --screenshot PATH         no window: one picture of it as a PNG,
//!   --screenshots DIR         no window: every genre in every layout as PNGs,
//!     --view LAYOUT           cockpit, tracker or decks (else BREAKCORE_VIEW),
//!     --at N                  N seconds into the song (0),
//!     --size WxH --scale N    on WxH pixels (1600x900) at a display scale;
//!                             BREAKCORE_SHOT_KEYS=c,down,... the keys pressed
//!                             first
//!   --deal N                  no sound: print the next N songs as dealt
//!   --headless S              no window: play S seconds and say how the
//!     --soak                  audio thread did; with --soak, steer itself
//!
//!   --device NAME             the output whose name holds NAME (the
//!                             system's default); `null`: no sound card,
//!                             the whole engine at a card's pace, unheard
//!   --null-rate R             the null device takes R frames a second
//!   --gain G                  the volume, 0..1 (0.8)
//!   --paused                  start paused (space plays)
//!   --next varied|plain       what N brings: the next few seeds' least
//!                             like the last six (D toggles it), or the next
//!   --ears PATH               where K and X write
//! ```
//!
//! Keys: space play/pause, N next, P previous, S then digits then Enter a
//! seed, 1-9 lock a group, R redraw the unlocked, 0 all from the seed, G
//! the next genre, C the list of genres and of every choice the genre has,
//! `;` `'` choose a setting and `[` `]` move it, up/down and M mute a
//! voice, B the band, `,` `.` a section back or on, K keep, X bad, D the
//! deal, E export a WAV, `-` `=` volume, V and Tab the layout, Esc quit.

mod conductor;
mod deal;
mod ears;
mod genre;
mod live;
mod scope;
mod sound;
mod text;
mod view;

#[cfg(test)]
mod tests;

use genre::GenreId;
use live::App;
use sound::Device;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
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
    Deal(usize),
    Headless(f64),
}

/// What the command line asked for.
#[derive(Clone, Debug)]
struct Asked {
    job: Job,
    genre: GenreId,
    band: Option<genre::BandChoice>,
    /// Settings asked for by name (`NAME=VALUE`), and lock groups at a
    /// take, by name (`G=N`).
    set: Vec<(String, String)>,
    takes: Vec<(String, u32)>,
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
    varied: bool,
    ears: PathBuf,
}

/// Where K and X write when not told: `ears.log` in the directory above the
/// program's own.
fn default_ears() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|e| {
            e.parent()
                .and_then(|d| d.parent())
                .map(|d| d.join("ears.log"))
        })
        .unwrap_or_else(|| PathBuf::from("ears.log"))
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
        genre: GenreId::Breakcore,
        band: None,
        set: Vec::new(),
        takes: Vec::new(),
        seconds: None,
        at: 0.0,
        view: None,
        size: [1600, 900],
        scale: 1.0,
        device: Device::Default,
        gain: 0.8,
        paused: false,
        soak: false,
        varied: true,
        ears: default_ears(),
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
                asked.genre = GenreId::named(v).ok_or_else(|| {
                    let all: Vec<_> = GenreId::ALL.iter().map(|g| g.name()).collect();
                    format!("--genre {}, not {v:?}", all.join(" or "))
                })?;
            }
            "--band" => {
                let v = value()?;
                asked.band = Some(genre::BandChoice::named(v).ok_or_else(|| {
                    let all: Vec<_> = genre::BandChoice::ALL.iter().map(|b| b.name()).collect();
                    format!("--band {}, not {v:?}", all.join(", "))
                })?);
            }
            "--set" => {
                let v = value()?;
                let (name, to) = v
                    .split_once('=')
                    .ok_or_else(|| format!("--set NAME=VALUE, not {v:?}"))?;
                asked.set.push((name.to_owned(), to.to_owned()));
            }
            "--takes" => {
                let v = value()?;
                for one in v.split(',').filter(|s| !s.is_empty()) {
                    let take = one
                        .split_once('=')
                        .and_then(|(g, n)| Some((g.to_owned(), n.parse().ok()?)));
                    asked
                        .takes
                        .push(take.ok_or_else(|| format!("--takes G=N,..., not {one:?}"))?);
                }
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
            "--deal" => {
                let v = value()?;
                let n = v.parse().map_err(|_| format!("--deal N, not {v:?}"))?;
                job(&mut asked, flag, Job::Deal(n))?;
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
            "--next" => {
                asked.varied = match value()?.as_str() {
                    "varied" => true,
                    "plain" => false,
                    v => return Err(format!("--next varied or plain, not {v:?}")),
                }
            }
            "--ears" => asked.ears = PathBuf::from(value()?),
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

/// The song the flags ask for: the genre at `seed`, its groups at the takes
/// asked, its settings as asked.
fn tune_of(asked: &Asked, seed: u64) -> Result<Box<dyn genre::Tune>, String> {
    let mut tune = asked.genre.tune(seed);
    for (name, n) in &asked.takes {
        let groups = tune.groups();
        let k = (groups.iter())
            .position(|(g, _)| g == name)
            .ok_or_else(|| {
                let all: Vec<_> = groups.iter().map(|(g, _)| *g).collect();
                format!("--takes: no group {name:?} (there are {})", all.join(", "))
            })?;
        tune = tune.taken(k, *n);
    }
    for (name, to) in &asked.set {
        tune = set(tune.as_ref(), name, to)?;
    }
    if let Some(band) = asked.band {
        tune = tune.with_band(Some(band));
    }
    Ok(tune)
}

/// `tune` with its setting `name` (the last part of its path) at `to`: a
/// number, or one of a choice's names.
fn set(tune: &dyn genre::Tune, name: &str, to: &str) -> Result<Box<dyn genre::Tune>, String> {
    let fields = tune.fields();
    let k = (fields.iter())
        .position(|(s, _)| genre::last(s.path) == name)
        .ok_or_else(|| {
            let all: Vec<_> = fields.iter().map(|(s, _)| genre::last(s.path)).collect();
            format!("--set: no setting {name:?} (there are {})", all.join(", "))
        })?;
    let v = match fields.get(k).map(|f| f.0.kind) {
        Some(pattern::settings::Kind::Choice { names }) => {
            let i = names
                .iter()
                .position(|n| *n == to)
                .ok_or_else(|| format!("--set {name}: one of {}, not {to:?}", names.join(", ")))?;
            pattern::settings::Value::Choice(i)
        }
        _ => pattern::settings::Value::Number(
            to.parse()
                .map_err(|_| format!("--set {name}: a number, not {to:?}"))?,
        ),
    };
    tune.set(k, v)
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
fn score(tune: &dyn genre::Tune, path: &Path) -> Result<(), String> {
    fresh(path, "a score")?;
    let w = tune.write(&[], false, &mut pattern::lower::Tapes::default())?;
    let said = text::score(tune, &w.sheet);
    window::data::write_whole(path, said.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

/// The song rendered offline to a stereo WAV file at `path`: all of it and
/// two seconds after it for its tails, or its first `seconds`.
fn export(tune: &dyn genre::Tune, path: &Path, seconds: Option<f64>) -> Result<(), String> {
    fresh(path, "an export")?;
    let w = tune.write(&[], false, &mut pattern::lower::Tapes::default())?;
    let rate = f64::from(w.song.rate());
    let late = w.song.latency() as usize;
    let whole = w.sheet.seconds() + 2.0;
    let frames = (seconds.map_or(whole, |s| s.min(whole)) * rate).round() as usize;
    let all = mixer::render(&w.song, frames + late, 2).map_err(|e| format!("{e:?}"))?;
    let audio = all.get(2 * late..).unwrap_or(&[]);
    let said = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut out = play::wav::Writer::create_new(path).map_err(said)?;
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
        tune.genre().name(),
        tune.seed(),
        w.sheet.bpm
    );
    Ok(())
}

/// One picture of the window as a PNG at `path`, with no window and no
/// sound card: the song `asked.at` seconds in, the engine played up to
/// that moment so the scopes show its sound.
fn screenshot(asked: &Asked, tune: Box<dyn genre::Tune>, path: &Path) -> Result<(), String> {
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
    let make = move || {
        let mut view = live::pictured(tune, at)?;
        view.layout = layout;
        let mut app = App::pictured(view);
        for event in &keys {
            tui::App::event(&mut app, event);
        }
        Ok(tui::Shell::new(app))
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
    for genre in GenreId::ALL {
        for layout in Layout::ALL {
            let path = dir.join(format!("{}-{}.png", genre.name(), layout.word()));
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
    for &genre in GenreId::ALL {
        let tune = genre.tune(seed);
        let keys = keys.clone();
        let make = move || {
            let mut view = live::pictured(tune, at)?;
            view.layout = Layout::Cockpit;
            let mut app = App::pictured(view);
            for event in &keys {
                tui::App::event(&mut app, event);
            }
            Ok(tui::Shell::new(app))
        };
        let mut run = Script::new(&config, make, pixels, true)?;
        for (i, layout) in Layout::ALL.iter().enumerate() {
            let path = dir.join(format!("{}-{}.png", genre.name(), layout.word()));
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
        ears: asked.ears.clone(),
        varied: asked.varied,
    }
}

/// Runs with no window for `seconds`, steering itself if `soak`; says how
/// the audio thread did each minute and at the end.
fn headless(asked: &Asked, seed: u64, seconds: f64) -> Result<(), String> {
    let tune = tune_of(asked, seed)?;
    let mut app = live::start(tune, &opening(asked), &asked.device, Layout::default())?;
    let began = Instant::now();
    let (mut turn, mut next, mut said) = (0u64, 3.0, 0u64);
    while began.elapsed().as_secs_f64() < seconds {
        std::thread::sleep(Duration::from_millis(50));
        tui::App::frame(&mut app, 0.05);
        let t = began.elapsed().as_secs_f64();
        if asked.soak && t >= next {
            app.steer(turn);
            turn += 1;
            next += 0.5 + 2.5 * ((turn * 7919) % 11) as f64 / 10.0;
        }
        if t as u64 / 60 > said {
            said = t as u64 / 60;
            println!("{:.0}s {}", t, app.report());
        }
    }
    println!(
        "end {:.0}s steers {turn} {}",
        began.elapsed().as_secs_f64(),
        app.report()
    );
    Ok(())
}

/// The next `n` songs as dealt from the start asked for, one line each, as
/// N would bring them (nothing is played or recorded).
fn deal(asked: &Asked, seed: u64, n: usize) -> Result<(), String> {
    let ears = ears::Ears::at(asked.ears.clone());
    let mut dealer = deal::Dealer::new(asked.varied);
    let mut tune = tune_of(asked, seed)?;
    for k in 0..n {
        let d = deal::Drawn::written(tune.as_ref()).ok_or("a song could not be written")?;
        println!("{:>2}  {}", k + 1, d.line());
        dealer.heard(d, k > 0);
        tune = dealer.next(tune.as_ref(), &ears);
    }
    Ok(())
}

/// The seed a launch plays: the one asked for (`--seed`), exactly; else,
/// in the window, one from the clock, so each launch plays songs of its own
/// (the head shows it, to note a song); else seed 1, for a headless job.
fn launch_seed(asked: Option<u64>, windowed: bool) -> u64 {
    let clock = || {
        let since = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        u64::from(since.subsec_nanos()).max(1)
    };
    asked.unwrap_or_else(|| if windowed { clock() } else { 1 })
}

fn main() -> Result<(), String> {
    let launch = Launch::from_env(Seeded::Yes)?;
    let asked = parse(&launch.args)?;
    let seed = launch_seed(launch.seed()?, asked.job == Job::Window);
    match &asked.job {
        Job::Score(path) => score(tune_of(&asked, seed)?.as_ref(), path),
        Job::Export(path) => export(tune_of(&asked, seed)?.as_ref(), path, asked.seconds),
        Job::Screenshot(path) => screenshot(&asked, tune_of(&asked, seed)?, path),
        Job::Screenshots(dir) => screenshots(&asked, seed, dir),
        Job::Deal(n) => deal(&asked, seed, *n),
        Job::Headless(s) => headless(&asked, seed, *s),
        Job::Window => {
            let layout = layout_of(&asked)?;
            let config = Config {
                size: [1600.0, 900.0],
                min_size: Some([640.0, 400.0]),
                ..Config::new(NAME)
            };
            window::launch(config, &launch, || {
                let tune = tune_of(&asked, seed)?;
                live::start(tune, &opening(&asked), &asked.device, layout).map(tui::Shell::new)
            })
        }
    }
}

#[cfg(test)]
mod band_tests {
    use super::*;

    #[test]
    fn band_flag_parses_and_rebands_scores_cleanly() {
        let bad = parse(&["--band".into(), "kazoo".into()]);
        assert!(bad.is_err());

        for &choice in genre::BandChoice::ALL {
            let args = vec![
                "--genre".into(),
                "trap".into(),
                "--band".into(),
                choice.name().into(),
            ];
            let asked = parse(&args).unwrap();
            assert_eq!(asked.band, Some(choice));
            let tune = tune_of(&asked, 1).unwrap();
            assert_eq!(tune.identity().band, Some(choice));
            assert!(
                tune.identity()
                    .to_string()
                    .contains(&format!("--band {}", choice.name()))
            );
            let written = tune
                .write(&[], false, &mut pattern::lower::Tapes::default())
                .unwrap();
            assert!(!written.sheet.parts.is_empty());
            assert!(
                written
                    .sheet
                    .drawn
                    .iter()
                    .any(|(k, v)| *k == "band" && v == choice.name())
            );
            let samples = mixer::render(&written.song, 44_100, 2).unwrap();
            assert!(samples.iter().all(|x| x.is_finite()));
            assert!(samples.iter().any(|x| x.abs() > 1e-4));
        }
    }
}
