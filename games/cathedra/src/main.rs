//! cathedra: a walk on foot through a generated gothic cathedral and its
//! town, through the day and the night. `cathedra [--seed N] [--hour H] [--day MINUTES] [--start PLACE] [--at X,Y,Z,YAW,PITCH] [--show KIND] [--music-wav PATH [--music-seconds S]] [--script WxH]`.

mod clock;
mod compound;
mod country;
mod game;
#[cfg(not(test))]
use architecture::kinds;
#[cfg(test)]
#[path = "../../../engine/architecture/src/kinds/mod.rs"]
mod kinds;
mod land;
mod music;
mod render;
mod sky;
#[cfg(not(test))]
use architecture::solid;
#[cfg(test)]
#[path = "../../../engine/architecture/src/solid.rs"]
mod solid;
mod town;
#[cfg(not(test))]
use architecture::walk;
#[cfg(test)]
#[path = "../../../engine/architecture/src/walk.rs"]
mod walk;
mod wilds;
mod world;

use country::Start;
use window::{Clock, Config, Pace};

const HELP: &str = "cathedra [--seed N] [--hour H] [--day MINUTES] [--start PLACE] [--at X,Y,Z,YAW,PITCH] [--show KIND] [--music-wav PATH [--music-seconds S]] [--script WxH]
Walk through a gothic town without end and its churches, as the sun and the moon cross the sky: a day
takes a real day, and the walk begins at the hour on your clock.
W A S D or the arrows walk, the mouse looks, Shift runs, Space jumps, Esc opens the pause sheet.
F10 flies the eye free (W A S D, Space and Q up and down, Shift fast) and back; the walker waits.
The game begins on the pause sheet, which shows the keys: click WALK ON. (With --at or --script it begins walking.)
--seed N: the town of that number (a new one each run otherwise; the pause sheet's NEW TOWN makes another).
--hour H: start at that hour of the day (0 to 24; the hour on your clock otherwise; the pause sheet sets it too).
--day MINUTES: for development: how long a day takes (a real day, 1440, otherwise; 0: the hour stands still).
--start PLACE: where the walk begins: cathedral (before the cathedral of the city nearest the middle of the
  world, as otherwise), castle (before the gate of the castle nearest it, looking in), ruin, lighthouse,
  aqueduct, circle (a ring of standing stones) or catacomb (before the nearest of each), mountain (below the
  mountain nearest it, looking up at its summit). A world with no such place near its middle begins before
  its cathedral.
--at X,Y,Z,YAW,PITCH: start standing there (metres; degrees, 0 looks north (-z), 90 east, as in every game).
--show KIND: for development: every great church's lot holds three buildings of that kind (one when
  three do not fit; seeds 1 to 3, or N on for KIND@N) side by side along its front, the middle one before
  the start. KIND is its name as the kinds call it, a hyphen or a space between words.
--music-wav PATH: no window: three minutes of the walk's music (the square, the nave, up the tower and
  down, a street) to a WAV file, as the sound card would play it, for the town of --seed (1 otherwise).
  --music-seconds S: only its first S seconds (60: the square, then into the nave at 40 s).
--script WxH: no window and no sound; commands on stdin, frames drawn offscreen (see window::script). Its
  clock is the frames' own (sixty to a second) and it begins in the late afternoon unless --hour says, so a
  run is the same every time.";

/// The hour the walk begins at: the one asked for; otherwise, for a
/// player, the hour on their clock, and for a script none of its own
/// (the game's first hour, the same every run: the clock is not read).
fn first_hour(asked: Option<f32>, script: bool, clock: impl FnOnce() -> f32) -> Option<f32> {
    asked.or_else(|| (!script).then(clock))
}

/// What the command line asks for (less `--seed` and `--script`, which
/// `window::Launch` takes), read whole before anything is done: an
/// argument it does not know is refused, never passed over.
#[derive(Debug, Default, PartialEq)]
struct Asked {
    at: Option<[f32; 5]>,
    start: Start,
    hour: Option<f32>,
    day: Option<f32>,
    show: Option<String>,
    music_wav: Option<String>,
    music_seconds: Option<usize>,
    help: bool,
}

fn asked(list: &[String]) -> Result<Asked, String> {
    let mut args = list.iter();
    let mut asked = Asked::default();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--hour" => {
                let n = args.next().ok_or("--hour needs a number")?;
                asked.hour = Some(
                    n.parse::<f32>()
                        .ok()
                        .filter(|h| (0.0..=24.0).contains(h))
                        .ok_or_else(|| format!("--hour 0 to 24, not {n:?}"))?,
                );
            }
            "--day" => {
                let n = args.next().ok_or("--day needs a number of minutes")?;
                asked.day = Some(
                    n.parse::<f32>()
                        .ok()
                        .filter(|m| *m >= 0.0)
                        .ok_or_else(|| format!("--day MINUTES (0 or more), not {n:?}"))?,
                );
            }
            "--at" => {
                let text = args.next().ok_or("--at needs X,Y,Z,YAW,PITCH")?;
                let n: Vec<f32> = text.split(',').filter_map(|v| v.parse().ok()).collect();
                asked.at = Some(
                    <[f32; 5]>::try_from(n)
                        .map_err(|_| format!("--at X,Y,Z,YAW,PITCH, not {text:?}"))?,
                );
            }
            "--start" => {
                let places = || {
                    let names: Vec<&str> = Start::ALL.iter().map(|(name, _)| *name).collect();
                    names.join(", ")
                };
                let name = args
                    .next()
                    .ok_or_else(|| format!("--start needs one of {}", places()))?;
                asked.start = Start::named(name)
                    .ok_or_else(|| format!("--start one of {}, not {name:?}", places()))?;
            }
            "--show" => {
                let name = args.next().ok_or("--show needs a kind's name")?;
                asked.show = Some(name.clone());
            }
            "--music-wav" => {
                let path = args.next().ok_or("--music-wav needs a file")?;
                asked.music_wav = Some(path.clone());
            }
            "--music-seconds" => {
                let n = args.next().ok_or("--music-seconds needs a number")?;
                asked.music_seconds = Some(
                    n.parse::<usize>()
                        .ok()
                        .filter(|s| *s > 0)
                        .ok_or_else(|| format!("--music-seconds 1 or more, not {n:?}"))?,
                );
            }
            "--help" | "-h" => asked.help = true,
            other => return Err(format!("unknown argument {other:?} (try --help)")),
        }
    }
    if asked.music_seconds.is_some() && asked.music_wav.is_none() {
        return Err("--music-seconds goes with --music-wav".into());
    }
    Ok(asked)
}

fn main() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::Yes)?;
    let Asked {
        at,
        start,
        hour,
        day,
        show,
        music_wav,
        music_seconds,
        help,
    } = asked(&launch.args)?;
    if help {
        println!("{HELP}");
        return Ok(());
    }
    if let Some(path) = music_wav {
        let seed: u32 = launch.seed()?.unwrap_or(1);
        let path_of = std::path::Path::new(&path);
        let parts = music::walk_wav(path_of, u64::from(seed), music_seconds)?;
        let long = music_seconds.map_or("three minutes".to_string(), |s| format!("{s} seconds"));
        print!("{path}: {long} of the walk's music (town {seed})\n{parts}");
        return Ok(());
    }
    if let Some(name) = &show {
        kinds::show(name)?;
    }
    let day = day.unwrap_or(crate::sky::DAY);
    let seed = launch.seed()?.unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.subsec_nanos() ^ d.as_secs() as u32)
    });
    let config = Config {
        fixed: Some(Clock::new(walk::RATE, 12)),
        pace: Pace::Continuous,
        ..Config::new("cathedra")
    };
    let script = launch.script.is_some();
    window::launch(config, &launch, || {
        let hour = first_hour(hour, script, clock::local_hour);
        Ok(game::Cathedra::new(seed, at, hour, start)
            .with_day(day)
            .on_the_sheet(!script && at.is_none())
            .with_music(!script))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every argument is read before anything is done: one that is not
    /// known refuses the whole line, also after one that would render.
    #[test]
    fn an_unknown_argument_refuses_the_line_before_anything_is_done() {
        let line =
            |words: &[&str]| asked(&words.iter().map(|w| (*w).to_string()).collect::<Vec<_>>());
        assert!(line(&["--music-wav", "out.wav", "--bogus"]).is_err());
        assert!(line(&["--bogus", "--music-wav", "out.wav"]).is_err());
        assert!(line(&["--music-wav"]).is_err(), "a file is needed");
        assert!(
            line(&["--music-seconds", "60"]).is_err(),
            "seconds of no file"
        );
        assert_eq!(
            line(&["--music-wav", "out.wav", "--music-seconds", "60"]).map(|a| a.music_seconds),
            Ok(Some(60))
        );
        assert_eq!(
            line(&["--music-wav", "out.wav", "--hour", "9"]),
            Ok(Asked {
                music_wav: Some("out.wav".into()),
                hour: Some(9.0),
                ..Asked::default()
            })
        );
    }

    /// `--start` names where the walk begins: the cathedral unless it
    /// says the castle, the ruin or a landmark (the lighthouse, the
    /// aqueduct, the stone circle, the catacomb) or the mountain; a place
    /// it does not know, or none, is refused.
    #[test]
    fn a_walk_starts_where_start_says_or_before_the_cathedral() {
        let line =
            |words: &[&str]| asked(&words.iter().map(|w| (*w).to_string()).collect::<Vec<_>>());
        assert_eq!(line(&[]).map(|a| a.start), Ok(Start::Cathedral));
        for (name, start) in [
            ("cathedral", Start::Cathedral),
            ("castle", Start::Castle),
            ("ruin", Start::Ruin),
            ("lighthouse", Start::Lighthouse),
            ("aqueduct", Start::Aqueduct),
            ("circle", Start::Circle),
            ("catacomb", Start::Catacomb),
            ("mountain", Start::Mountain),
        ] {
            assert_eq!(line(&["--start", name]).map(|a| a.start), Ok(start));
            assert!(HELP.contains(name), "--help does not name {name}");
        }
        assert_eq!(Start::ALL.len(), 8, "a start the line is not asked for");
        assert_eq!(
            line(&["--start", "stone-circle"]).map_err(|e| e.contains("circle, catacomb")),
            Err(true),
            "a refusal names the places there are"
        );
        assert!(
            line(&["--seed-less", "--start", "castle"]).is_err(),
            "an unknown argument before it"
        );
        assert!(line(&["--start"]).is_err(), "a place is needed");
        assert!(line(&["--start", "tavern"]).is_err(), "no such start");
        assert!(
            line(&["--start", "Castle"]).is_err(),
            "names are as written"
        );
        assert_eq!(
            line(&["--start", "castle", "--hour", "9"]),
            Ok(Asked {
                start: Start::Castle,
                hour: Some(9.0),
                ..Asked::default()
            })
        );
    }

    /// A script's run begins at the same hour every time (it never
    /// reads the clock); a player's at the hour on their clock; and
    /// either at the hour asked for.
    #[test]
    fn a_script_begins_at_the_same_hour_every_time() {
        let never = || -> f32 { f32::NAN };
        assert_eq!(first_hour(None, true, never), None);
        assert_eq!(first_hour(None, false, || 3.5), Some(3.5));
        assert_eq!(first_hour(Some(9.0), true, never), Some(9.0));
        assert_eq!(first_hour(Some(9.0), false, never), Some(9.0));
        let hour = clock::local_hour();
        assert!((0.0..24.0).contains(&hour), "{hour}");
    }
}
