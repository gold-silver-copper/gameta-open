//! fjell: first-person mountaineering and skiing in endless Norwegian
//! mountains, to black metal that follows the climb.
//!
//! `fjell [--seed N] [--script WxH]`

mod avalanche;
mod body;
pub mod chunks;
mod game;
mod music;
pub mod person;
mod player;
mod ragdoll;
pub mod render;
mod route;
mod save;
mod sfx;
mod trial;

pub use ::world::alpine::{sky, world};
pub use ::world::terrain::Ground;

#[cfg(all(test, debug_assertions))]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

pub fn run() {
    if let Err(e) = start() {
        eprintln!("fjell: {e}");
        std::process::exit(1);
    }
}

fn start() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::Yes)?;
    // Every argument of fjell's own runs something else, then ends.
    let mut args = launch.args.iter().map(String::as_str);
    if let Some(a) = args.next() {
        match a {
            "--trial" => {
                // measuring: no window
                let report = match (args.next(), args.next()) {
                    (Some("descent"), Some(path)) => trial::descent(std::path::Path::new(path)),
                    (Some("fall"), None) => trial::fall(true),
                    (Some("fall"), Some("function")) => trial::fall(false),
                    (Some("mountain"), None) => trial::mountain(),
                    (Some("music"), None) => trial::music(),
                    _ => Err("--trial fall [function] | mountain | music | descent PATH".into()),
                };
                print!("{}", report?);
                return Ok(());
            }
            "-h" | "--help" => {
                println!(
                    "fjell [--seed N] [--script WxH] [--trial fall [function] | mountain | music | descent PATH]\n--script WxH: no window and no sound; commands on stdin, frames drawn offscreen (see window::script).\n--trial fall: no window; times every step of a ragdoll's fall in five worlds (with `function`, on the height function itself, as it was).\n--trial mountain: how tall and steep the mountain a run begins on is, in five worlds.\n--trial music: ten songs in a row as fjell's band writes them (tempo, key, scale, form, who plays what)."
                );
                return Ok(());
            }
            other => return Err(format!("unknown argument {other:?} (try --help)")),
        }
    }
    let seed: Option<u32> = launch.seed()?;
    let default_seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| (d.as_secs() % 1_000_000) as u32);
    let config = window::Config {
        fixed: Some(window::Clock::new(game::RATE, 8)),
        ..window::Config::new("fjell")
    };
    window::launch(config, &launch, || {
        // Made inside the run: a scripted run reads and writes no saves
        // (the save is the default one) and opens no sound.
        let mut save = save::Save::load(default_seed);
        save.seed = seed.unwrap_or(save.seed);
        let scripted = window::scripted();
        let out = if scripted {
            synth::play::Out::silent()
        } else {
            synth::play::Out::start()
        };
        let mut game = game::Fjell::new(save, out);
        game.scripted = scripted;
        Ok(game)
    })
}
