//! vau: a radio of songs written as s-expressions, the screen the song's
//! own text, lit as it sounds and rewriting itself as it plays. N for the
//! next song, space to pause, G (or a click) for a genre or any.
//!
//! `--genre NAME --seed N` opens an exact song. `--device null [--null-rate R]
//! --headless S [--soak]` runs the radio for S seconds with no window (pressing
//! its keys, with `--soak`). `--export PATH [--seconds S]` renders offline to a
//! stereo WAV file. `--screenshot PATH --bar B [--size WxH] [--scale K]` draws
//! the page B bars into its song, with the engine played up to that moment.

mod band;
mod draw;
mod live;
mod meter;
mod moving;
mod page;
mod read;
mod view;

#[cfg(test)]
mod tests;

use band::{Selection, Tune};
use radio::sound::Device;
use std::path::{Path, PathBuf};
use std::time::Duration;
use web_time::Instant;
use window::{Config, Launch, Pixels, Script, Seeded};

pub const NAME: &str = "vau";

#[derive(Clone, Debug, PartialEq)]
enum Job {
    Window,
    Export(PathBuf),
    Screenshot(PathBuf),
    Headless(f64),
}

#[derive(Clone, Debug)]
struct Asked {
    job: Job,
    selection: Selection,
    seconds: Option<f64>,
    bar: f64,
    size: [u32; 2],
    scale: f64,
    device: Device,
    gain: f32,
    paused: bool,
    soak: bool,
}

fn amount(flag: &str, text: &str) -> Result<f64, String> {
    match text.parse::<f64>() {
        Ok(n) if n.is_finite() && n >= 0.0 => Ok(n),
        _ => Err(format!("{flag} {text}: a number, not below zero")),
    }
}

fn parse(args: &[String]) -> Result<Asked, String> {
    let mut asked = Asked {
        job: Job::Window,
        selection: Selection::Any,
        seconds: None,
        bar: 0.0,
        size: [1280, 800],
        scale: 1.0,
        device: Device::Default,
        gain: 0.8,
        paused: false,
        soak: false,
    };
    let mut null_rate: Option<u32> = None;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
        let job = match flag.as_str() {
            "--genre" => {
                let v = value()?;
                let all: Vec<_> = Selection::all().map(Selection::name).collect();
                asked.selection = Selection::named(v)
                    .ok_or_else(|| format!("--genre {}, not {v:?}", all.join(" or ")))?;
                None
            }
            "--export" => Some(Job::Export(value()?.into())),
            "--screenshot" => Some(Job::Screenshot(value()?.into())),
            "--headless" => Some(Job::Headless(amount(flag, value()?)?)),
            "--seconds" => {
                asked.seconds = Some(amount(flag, value()?)?);
                None
            }
            "--bar" => {
                asked.bar = amount(flag, value()?)?;
                None
            }
            "--size" => {
                let v = value()?;
                let size = v
                    .split_once('x')
                    .and_then(|(w, h)| Some([w.parse::<u32>().ok()?, h.parse::<u32>().ok()?]));
                asked.size = size
                    .filter(|[w, h]| *w > 0 && *h > 0)
                    .ok_or_else(|| format!("--size {v}: as 1280x800"))?;
                None
            }
            "--scale" => {
                asked.scale = amount(flag, value()?)?.max(0.25);
                None
            }
            "--device" => {
                asked.device = match value()?.as_str() {
                    "null" => Device::Null(None),
                    name => Device::Named(name.to_owned()),
                };
                None
            }
            "--null-rate" => {
                let v = value()?;
                let r: u32 = v.parse().map_err(|_| format!("--null-rate R, not {v:?}"))?;
                if r == 0 {
                    return Err(format!("--null-rate {v}: a number above zero"));
                }
                null_rate = Some(r);
                None
            }
            "--gain" => {
                asked.gain = (amount(flag, value()?)? as f32).min(1.0);
                None
            }
            "--paused" => {
                asked.paused = true;
                None
            }
            "--soak" => {
                asked.soak = true;
                None
            }
            other => {
                return Err(format!(
                    "unknown argument {other:?} (see the top of main.rs)"
                ));
            }
        };
        if let Some(job) = job {
            if asked.job != Job::Window {
                return Err(format!("{flag}: one job at a time"));
            }
            asked.job = job;
        }
    }
    if let Some(r) = null_rate {
        match &mut asked.device {
            Device::Null(to) => *to = Some(r),
            _ => return Err("--null-rate goes with --device null".into()),
        }
    }
    if asked.seconds.is_some() && !matches!(asked.job, Job::Export(_)) {
        return Err("--seconds goes with --export".into());
    }
    Ok(asked)
}

fn fresh(path: &Path, what: &str) -> Result<(), String> {
    match path.exists() {
        true => Err(format!(
            "{} is there already: {what} never writes over a file",
            path.display()
        )),
        false => Ok(()),
    }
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
        let _ = std::fs::remove_file(path);
    }
    wrote.map_err(said)?;
    println!(
        "exported {} ({:.1} s of {} {}, {:.0} bpm)",
        path.display(),
        frames as f64 / rate,
        tune.genre,
        tune.number,
        w.sheet.bpm
    );
    Ok(())
}

/// The page `asked.bar` bars into `tune`, as a PNG at `path`.
fn screenshot(asked: &Asked, tune: Tune, path: &Path) -> Result<(), String> {
    fresh(path, "a screenshot")?;
    let began = Instant::now();
    let pixels = Pixels::new(asked.size, asked.scale)?;
    let [w, h] = asked.size.map(f64::from);
    let config = Config {
        size: [w, h],
        ..Config::new(NAME)
    };
    let bar = asked.bar;
    let make = move || live::pictured(tune, bar).map(live::Window::new);
    let mut run = Script::new(&config, make, pixels, true)?;
    for line in ["frames 3".to_owned(), format!("shot {}", path.display())] {
        if let Some(answer) = run.command(&line, &|| false)?
            && answer.starts_with("err")
        {
            return Err(answer);
        }
    }
    println!(
        "saved {} ({} {} bar {:.1} in {:.2} s)",
        path.display(),
        tune.genre,
        tune.number,
        asked.bar,
        began.elapsed().as_secs_f64()
    );
    Ok(())
}

/// The radio with no window for `seconds`, pressing its keys if `soak`;
/// how it did each minute and at the end. An error if it ran short.
fn headless(asked: &Asked, tune: Tune, seconds: f64) -> Result<(), String> {
    let mut app = live::start(tune, &opening(asked), &asked.device)?;
    let began = Instant::now();
    let (mut turn, mut next, mut said) = (0u64, 3.0, 0u64);
    while began.elapsed().as_secs_f64() < seconds {
        std::thread::sleep(Duration::from_millis(16));
        tui::App::frame(&mut app, 0.016);
        let t = began.elapsed().as_secs_f64();
        if asked.soak && t >= next {
            app.exercise(turn);
            turn += 1;
            next += 0.3 + 2.5 * ((turn * 7919) % 11) as f64 / 10.0;
        }
        if t as u64 / 60 > said {
            said = t as u64 / 60;
            println!("{t:.0}s {}", app.report());
        }
    }
    println!(
        "end {:.0}s keys {turn} {}",
        began.elapsed().as_secs_f64(),
        app.report()
    );
    match app.underruns() {
        0 => Ok(()),
        n => Err(format!("{n} underruns")),
    }
}

fn opening(asked: &Asked) -> live::Opening {
    live::Opening {
        gain: asked.gain,
        paused: asked.paused,
        selection: asked.selection,
    }
}

/// The song number a launch opens on: the one asked for; else, in the
/// window, one from the clock; else 1.
fn launch_seed(asked: Option<u64>, windowed: bool) -> u64 {
    let clock = || {
        let since = web_time::UNIX_EPOCH.elapsed().unwrap_or_default();
        u64::from(since.subsec_nanos() % 100_000).max(1)
    };
    asked.unwrap_or_else(|| if windowed { clock() } else { 1 })
}

fn main() -> Result<(), String> {
    let launch = Launch::from_env(Seeded::Yes)?;
    let asked = parse(&launch.args)?;
    let seed = launch_seed(launch.seed()?, asked.job == Job::Window);
    let tune = asked.selection.tune(seed);
    match &asked.job {
        Job::Export(path) => export(tune, path, asked.seconds),
        Job::Screenshot(path) => screenshot(&asked, tune, path),
        Job::Headless(s) => headless(&asked, tune, *s),
        Job::Window => {
            let config = Config {
                size: [1280.0, 800.0],
                min_size: Some([640.0, 400.0]),
                ..Config::new(NAME)
            };
            window::launch(config, &launch, || {
                live::start(tune, &opening(&asked), &asked.device).map(live::Window::new)
            })
        }
    }
}
