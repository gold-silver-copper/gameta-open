//! The wardrobe: make a medieval character and what they wear and hold out
//! of materials, turn them round as a lit pixel sprite, then walk a stone
//! yard through their eyes and try every weapon and tool.
//!
//! ```text
//! wardrobe                       the playground, in a window
//! wardrobe --screenshot PATH     one frame saved as a PNG, with no window
//! wardrobe --script WxH[@S]      run from commands on stdin (window::script)
//!
//!   --mode turntable|fps         where it starts (the turntable)
//!   --preset NAME                who it starts as (part of a preset's name)
//!   --angle DEG                  the turntable's eye round from the front,
//!                                or the way the walker looks
//!   --light NAME                 noon, dusk or crypt
//!   --at PROP                    fps: stand before the log, ore, soil,
//!                                chest, dummy or alcove
//!   --size WxH                   the screenshot's size (1280x720)
//!   --seed N                     what Randomize starts from
//! ```

#[allow(dead_code)]
mod folk;
mod app;
mod panel;
mod render;
mod room;
mod studio;

use app::{App, Start};
use room::Target;
use studio::Mode;
use window::{Config, Launch, Pixels, Script, Seeded};

/// What the command line asked for besides the engine's own flags.
#[derive(Clone, Debug, PartialEq)]
struct Asked {
    start: Start,
    /// Save one frame here and end.
    screenshot: Option<String>,
    size: Pixels,
}

fn parse(args: &[String], seed: u64) -> Result<Asked, String> {
    let mut asked = Asked {
        start: Start {
            seed,
            ..Start::default()
        },
        screenshot: None,
        size: Pixels::new([1280, 720], 1.0)?,
    };
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--screenshot" => asked.screenshot = Some(value()?.clone()),
            "--mode" => {
                asked.start.mode = match value()?.as_str() {
                    "turntable" => Mode::Turntable,
                    "fps" => Mode::FirstPerson,
                    other => return Err(format!("--mode turntable or fps, not {other:?}")),
                }
            }
            "--preset" => asked.start.preset = Some(value()?.clone()),
            "--light" => asked.start.light = Some(value()?.clone()),
            "--angle" => {
                let text = value()?;
                let degrees = text
                    .parse()
                    .map_err(|_| format!("--angle DEG, not {text:?}"))?;
                asked.start.angle = Some(degrees);
            }
            "--at" => {
                let text = value()?;
                let named = |t: &Target| t.name().split(' ').any(|word| word == text.as_str());
                let found = Target::ALL.into_iter().find(named);
                asked.start.at = Some(found.ok_or_else(|| {
                    format!("--at log, ore, soil, chest, dummy or alcove, not {text:?}")
                })?);
            }
            "--size" => asked.size = value()?.parse().map_err(|e| format!("--size: {e}"))?,
            other => {
                return Err(format!(
                    "unknown argument {other:?} (see the top of main.rs)"
                ));
            }
        }
    }
    Ok(asked)
}

/// One frame of the wardrobe as `asked`, saved as a PNG: the scripted
/// run's own drawing, so it is what a window would show.
fn screenshot(config: &Config, asked: &Asked, path: &str) -> Result<(), String> {
    if path.split_whitespace().count() != 1 {
        return Err(format!("--screenshot: a path with no spaces, not {path:?}"));
    }
    let mut run = Script::new(config, || App::new(&asked.start), asked.size, true)?;
    for line in ["frames 3".to_owned(), format!("shot {path}")] {
        match run.command(&line, &|| false)? {
            Some(answer) if answer.starts_with("err") => return Err(answer),
            _ => {}
        }
    }
    println!("saved {path} ({})", asked.size);
    Ok(())
}

fn main() -> Result<(), String> {
    let launch = Launch::from_env(Seeded::Yes)?;
    let asked = parse(&launch.args, launch.seed()?.unwrap_or(1))?;
    let config = Config {
        size: [1600.0, 900.0],
        min_size: Some([640.0, 450.0]),
        ..Config::new("wardrobe")
    };
    match &asked.screenshot {
        Some(path) => screenshot(&config, &asked, path),
        None => window::launch(config, &launch, || App::new(&asked.start)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn the_command_line_is_read_or_refused_by_name() {
        let asked = parse(
            &args("--mode fps --preset knight --angle 90 --at chest --size 640x400"),
            7,
        );
        let Ok(asked) = asked else {
            panic!("{asked:?}")
        };
        assert_eq!(asked.start.mode, Mode::FirstPerson);
        assert_eq!(asked.start.preset.as_deref(), Some("knight"));
        assert_eq!(asked.start.angle, Some(90.0));
        assert_eq!(asked.start.at, Some(Target::Chest));
        assert_eq!(asked.start.seed, 7);
        assert_eq!(asked.size.size(), [640, 400]);
        assert_eq!(parse(&[], 1).map(|a| a.start), Ok(Start::default()));
        for bad in [
            "--mode sideways",
            "--angle north",
            "--at moon",
            "--size big",
            "--preset",
            "--what",
        ] {
            assert!(parse(&args(bad), 1).is_err(), "{bad} was taken");
        }
        // A preset or a light nobody has is refused when the app is made.
        let nobody = Start {
            preset: Some("wizard".into()),
            ..Start::default()
        };
        assert!(App::new(&nobody).is_err());
        let dark = Start {
            light: Some("neon".into()),
            ..Start::default()
        };
        assert!(App::new(&dark).is_err());
    }
}
