//! A roguelike made of Chinese characters. The world ([`world`]) and what
//! is said of it ([`say`]) know nothing of how they look; an art direction
//! ([`look`]) is a typeface, colours and a shader over the same scene.
//!
//! ```text
//! chinarl [LOOK]                      play: arrows or WASD, space waits, Tab the next look
//! chinarl --film DIR [LOOK...]        the walk as DIR/LOOK.mp4 (all looks when none is named)
//! chinarl --shots DIR T,T... [LOOK...] its frames at those seconds as PNG
//! ```

mod film;
mod glyphs;
mod lexicon;
mod look;
mod play;
mod render;
mod say;
mod scene;
mod story;
#[cfg(test)]
mod tests;
mod world;

use look::{LOOKS, called};
use std::path::Path;

/// The looks named, or all of them.
fn looks(names: &[String]) -> Result<Vec<usize>, String> {
    if names.is_empty() {
        return Ok((0..LOOKS.len()).collect());
    }
    let one = |name: &String| {
        called(name).ok_or_else(|| {
            let all: Vec<_> = LOOKS.iter().map(|l| l.key).collect();
            format!("no look {name:?}; there are {}", all.join(", "))
        })
    };
    names.iter().map(one).collect()
}

fn filmed(dir: &str, shots: &[f32], names: &[String]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
    for look in looks(names)?.into_iter().filter_map(|i| LOOKS.get(i)) {
        film::film(look, Path::new(dir), shots)?;
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::Yes)?;
    let args: Vec<&str> = launch.args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["--film", dir, ..] => filmed(dir, &[], launch.args.get(2..).unwrap_or_default()),
        ["--shots", dir, times, ..] => {
            let time = |t: &str| t.parse().map_err(|_| format!("--shots: {t:?} is no time"));
            let times = times
                .split(',')
                .map(time)
                .collect::<Result<Vec<f32>, _>>()?;
            filmed(dir, &times, launch.args.get(3..).unwrap_or_default())
        }
        [] | [_] => {
            let first = looks(&launch.args)?.first().copied().unwrap_or(0);
            let seed = launch.seed()?.unwrap_or(8);
            let config = window::Config::new("chinarl");
            window::launch(config, &launch, || Ok(play::Play::new(seed, first)))
        }
        _ => Err("chinarl [LOOK] | --film DIR [LOOK...] | --shots DIR T,T... [LOOK...]".into()),
    }
}
