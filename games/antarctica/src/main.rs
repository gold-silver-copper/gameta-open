//! antarctica: walk on Antarctica at its real size, on REMA's measured
//! heights, under the sun where it truly is.
//!
//! `antarctica`                         play
//! `antarctica --at 1964-12-21T12:00Z`  play from that moment (UTC) instead of the 1964 expedition
//! `antarctica --place "Taylor Valley"` start there (a name in the gazetteer) instead of at port
//! `antarctica --spot -77.6,163.0`      start at any point (degrees, south and west negative)
//! `antarctica --script WxH [--at T] [--place NAME | --spot LAT,LON] [--settle] [--stream]`   no window and no sound: commands on stdin
//!   (see window::script); with --settle every frame first waits for the land under the eye; with --stream the 32 m data is fetched
//! `antarctica --traverse`               the offline Ulvetanna expedition
//! `antarctica --spires`                 Kestrel photographic survey on skis
//! `antarctica --stream`                 opt into downloads on foot; --offline takes precedence

mod app;
mod cat;
mod chunks;
mod cockpit;
mod coords;
mod explorer;
mod fleet;
mod flight;
mod hut;
mod listen;
mod mapview;
mod names;
mod port;
mod render;
mod rover;
use ::world::alpine::solar as sky;
mod sound;
mod spindrift;
mod spires;
mod stations;
mod stream;
mod terrain;
mod tracks;
mod traverse;
mod walker;
mod weather;
mod yard;

use std::sync::Arc;

fn config() -> window::Config {
    window::Config {
        min_size: Some([960.0, 540.0]),
        ..window::Config::new("antarctica")
    }
}

const HELP: &str = "antarctica: walk on Antarctica at its real size
  antarctica                         walk out at Hook Anchorage. M map, R there to return, N new expedition.
  On the map: B fieldbook, then 1 Twin Spires, 2 Ice Organ, 3 Sun Bridge. Q/W/E view prints.
  F on foot: field camera. 1/2/3 lenses, E expose, E keep or Q retake. F on the map: contact sheet.
  On foot: walk up to a parked truck, cat, ski plane or helicopter and press E. Enter exits when stopped.
  antarctica --traverse              Ulvetanna survey by snowcat and ski (X on map)
  antarctica --spires                Twin Spires by ski camera (P on map or at Kestrel)
  antarctica --at 1964-12-21T12:00Z  play from that moment (UTC) instead of the 1964 expedition
  antarctica --place \"Taylor Valley\"  start there (a name in the SCAR gazetteer) instead of at port
  antarctica --spot -77.6,163.0      start at any point (latitude, longitude; south and west negative)
  antarctica --wav PATH SECS (--place NAME | --spot LAT,LON) [--at T]   a walk's sound (music, wind, steps) to a WAV file
  antarctica --script WxH [--at T] [--place NAME | --spot LAT,LON] [--settle] [--stream]   no window: commands on stdin, frames drawn
                                     offscreen; --settle: each frame waits for the land around the eye; --stream: fetch 32 m data
  antarctica --corridor LAT,LON LAT,LON [--stream]   plan a 32 m offline route; add --stream to install it
  antarctica --offline ...           use installed data only (default); overrides --stream
  antarctica --stream ...            allow 32 m downloads before taking a vehicle
The land's data is found in ANTARCTICA_DATA, else games/antarctica/data in or above the program's folder or the current one.
With --stream and the saved setting on, 32 m data for the walk is fetched from REMA's public host (data.pgc.umn.edu; the request says only
\"gameta-antarctica\") and kept in ANTARCTICA_DATA_FULL, else ~/.cache/gameta-data/antarctica (XDG_CACHE_HOME).";

fn map_point(s: &str) -> Result<(f64, f64), String> {
    s.split_once(',')
        .and_then(|(a, b)| Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?)))
        .filter(|(la, lo)| (-90.0..=-50.0).contains(la) && (-180.0..=180.0).contains(lo))
        .map(|(la, lo)| antarctica::tiles::proj::to_map(la, lo))
        .ok_or_else(|| format!("expected LAT,LON south of 50 S, like -77.6,163.0 (got {s})"))
}

fn main() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::No)?;
    let args = &launch.args;
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{HELP}");
        return Ok(());
    }
    let at = match args.iter().position(|a| a == "--at") {
        Some(i) => Some(
            args.get(i + 1)
                .and_then(|s| sky::parse(s))
                .ok_or("--at wants a UTC time like 1964-12-21T12:00Z")?,
        ),
        None => None,
    };
    let now = sky::wall();
    let clock = match at {
        Some(t) => sky::Clock::at(t, now),
        None => sky::Clock::at(sky::unix_of(1964, 12, 9, 18, 0), now),
    };
    let dir = terrain::find_data()?;
    // The 32 m tiles outside the repository: those fetched and kept.
    let store = terrain::Store::open(&dir)?;
    let store = Arc::new(match terrain::cache_dir() {
        Some(full) => store.with_full(&full),
        None => store,
    });
    let names = names::Names::parse(
        &std::fs::read_to_string(dir.join("names.tsv"))
            .map_err(|e| format!("{}: {e}", dir.join("names.tsv").display()))?,
    );
    if let [mode, rest @ ..] = args.as_slice()
        && mode == "--corridor"
    {
        let [from, to, flags @ ..] = rest else {
            return Err("--corridor needs two LAT,LON pairs".into());
        };
        if let Some(flag) = flags
            .iter()
            .find(|f| !matches!(f.as_str(), "--stream" | "--offline"))
        {
            return Err(format!("unexpected corridor option {flag}"));
        }
        let (a, b) = (map_point(from)?, map_point(to)?);
        if fetches(args) {
            let settings = app::App::new(store.clone(), names, clock, None)
                .keeping(window::data_dir("antarctica"));
            if !settings.streaming {
                return Err("enable 32 m downloads on the map before installing a corridor".into());
            }
            return stream::corridor(&store, a, b, Some(&stream::Http::new()));
        }
        return stream::corridor(&store, a, b, None);
    }
    let place = match args.iter().position(|a| a == "--place") {
        Some(i) => {
            let name = args
                .get(i + 1)
                .ok_or("--place wants a name, like \"Taylor Valley\"")?;
            let n = names.named(name).ok_or_else(|| {
                // Names holding every word given, to choose from.
                let words: Vec<String> = name
                    .to_lowercase()
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect();
                let near: Vec<&str> = names
                    .all
                    .iter()
                    .filter(|n| {
                        let l = n.name.to_lowercase();
                        words.iter().all(|w| l.contains(w.as_str()))
                    })
                    .map(|n| n.name.as_str())
                    .take(8)
                    .collect();
                format!(
                    "--place: no {name} in the gazetteer (data/names.tsv){}",
                    if near.is_empty() {
                        String::new()
                    } else {
                        format!("; names with those words: {}", near.join(", "))
                    }
                )
            })?;
            Some(n.clone())
        }
        None => None,
    };
    // A script's pictures wait for the land under the eye to be built (else frames are timed as they come).
    let settle = args.iter().any(|a| a == "--settle");
    // --spot LAT,LON: set down at any point (degrees, south and west negative).
    let at_spot = match args.iter().position(|a| a == "--spot") {
        Some(i) => {
            let s = args
                .get(i + 1)
                .ok_or("--spot wants LAT,LON, like -77.6,163.0")?;
            Some(map_point(s)?)
        }
        None => None,
    };
    if place.is_some() && at_spot.is_some() {
        return Err("--place and --spot both say where to start: give one".into());
    }
    let spires = args.iter().any(|a| a == "--spires");
    let traverse = spires || args.iter().any(|a| a == "--traverse");
    if traverse && (place.is_some() || at_spot.is_some()) {
        return Err("Kestrel surveys start below Ulvetanna: omit --place and --spot".into());
    }
    let spot = place.as_ref().map(|p| (p.x, p.y)).or(at_spot);
    let stream = fetches(args);
    let make = move |store, names, clock, out| {
        // The coordinates last chosen on the map, and the settings, are kept
        // between runs (a script keeps none of the player's, see window::data_dir).
        let mut a = app::App::new(store, names, clock, out).keeping(window::data_dir("antarctica"));
        if stream {
            a = a.streaming(Arc::new(stream::Http::new()));
        }
        a.outfit()?;
        if spires {
            a.spires();
        } else if traverse {
            a.traverse();
        } else if let Some(n) = &place {
            a.start_at(n);
        } else if let Some((x, y)) = at_spot {
            a.set_down(x, y);
        } else {
            a.port(at.is_none());
        }
        Ok::<_, String>(a)
    };
    match args.first().map(String::as_str) {
        Some("--wav") => {
            // --wav PATH SECS [--place NAME] [--at T]: a walk's sound to a file, no sound card.
            let path = std::path::PathBuf::from(args.get(1).ok_or("--wav PATH SECS")?);
            let secs: f32 = args
                .get(2)
                .and_then(|s| s.parse().ok())
                .ok_or("--wav PATH SECS")?;
            let (x, y) = spot.ok_or("--wav needs --place NAME or --spot LAT,LON")?;
            println!(
                "{}",
                listen::walk(&store, x, y, clock.time(), secs.clamp(1.0, 600.0), &path)?
            );
            Ok(())
        }
        // Play: in a window, or with --script WxH no window and no sound,
        // commands on stdin (see window::script).
        Some(
            "--traverse" | "--spires" | "--at" | "--place" | "--spot" | "--offline" | "--settle"
            | "--stream",
        )
        | None => window::launch(config(), &launch, move || {
            Ok(if window::scripted() {
                make(store, names, clock, None)?.scripted(settle)
            } else {
                make(store, names, clock, Some(synth::play::Out::start()))?
            })
        }),
        Some(other) => Err(format!("unknown argument {other} (try --help)")),
    }
}

/// Both the game and scripted sessions use installed terrain by default.
/// A saved preference can veto a request; it cannot initiate one.
fn fetches(args: &[String]) -> bool {
    let has = |f: &str| args.iter().any(|a| a == f);
    has("--stream") && !has("--offline")
}

#[cfg(test)]
mod tests {
    #[test]
    fn offline_fetches_nothing_whatever_else_is_said() {
        let run = |line: &str| {
            let launch =
                window::Launch::parse(line.split(' ').map(str::to_owned), window::Seeded::No);
            let launch = launch.unwrap_or_else(|e| panic!("{line}: {e}"));
            super::fetches(&launch.args)
        };
        assert!(!run("--spot -80,60"));
        assert!(!run("--traverse"));
        assert!(!run("--spires --offline --stream"));
        assert!(run("--stream --spot -80,60"));
        assert!(!run("--offline --spot -80,60"));
        assert!(!run("--script 960x540 --spot -80,60"));
        assert!(run("--script 960x540 --spot -80,60 --stream"));
        assert!(run("--spot -80,60 --script 960x540 --stream"));
        assert!(!run("--script 960x540 --spot -80,60 --stream --offline"));
        assert!(!run("--script 960x540 --offline --stream"));
    }
}
