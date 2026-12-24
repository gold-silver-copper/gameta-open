//! How a game starts: the engine's own flags off the command line, and the
//! game made in the mode they ask for.
//!
//! ```no_run
//! # struct Dot;
//! # impl window::Game for Dot {
//! #     fn render(&mut self, _: &mut window::Ctx, _: f32) -> Result<(), String> { Ok(()) }
//! # }
//! fn main() -> Result<(), String> {
//!     let launch = window::Launch::from_env(window::Seeded::Yes)?;
//!     if let Some(arg) = launch.args.first() {
//!         return Err(format!("unknown argument {arg:?}"));
//!     }
//!     let _seed: u32 = launch.seed()?.unwrap_or(1);
//!     window::launch(window::Config::new("dot"), &launch, || Ok(Dot))
//! }
//! ```

use crate::game::{Config, Game};
use crate::pixels::Pixels;

/// The program's own arguments: its command line after its name, or, in a
/// browser, the page's address after `?`, split at each `&` (`?--seed&7`).
pub fn args() -> Result<Vec<String>, String> {
    #[cfg(target_family = "wasm")]
    {
        crate::web::watch_panics();
        Ok(crate::web::args())
    }
    #[cfg(not(target_family = "wasm"))]
    std::env::args_os()
        .skip(1)
        .map(|a| {
            a.into_string()
                .map_err(|a| format!("argument {:?} is not UTF-8", a.to_string_lossy()))
        })
        .collect()
}

/// Whether a game makes its world from a seed. One that does not refuses
/// `--seed`: a seed given is never taken and then ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seeded {
    /// The game reads `--seed N` ([`Launch::seed`]).
    Yes,
    /// The game has no seed: `--seed` is an error.
    No,
}

/// What a game was started with: `--seed N` and `--script WxH[@S]` taken
/// out (the engine's), everything else left for the game, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Launch {
    seed: Option<u64>,
    /// `--script WxH` or `--script WxH@S`: no window and no sound; commands
    /// on stdin, answers on stdout, frames drawn offscreen on `WxH` pixels
    /// of a display of scale `S`, 1 when not given ([`crate::script`]).
    pub script: Option<Pixels>,
    /// The game's own arguments.
    pub args: Vec<String>,
}

impl Launch {
    /// This process's arguments (after the program's name). One that is not
    /// UTF-8 is an error naming it.
    pub fn from_env(seeded: Seeded) -> Result<Launch, String> {
        Launch::parse(args()?, seeded)
    }

    /// `args` with the engine's flags taken out. A flag with no value, or a
    /// value that is not one (`--script 1280`, `--script 1280x720@0`,
    /// `--seed -3`), is an error
    /// naming it; so is `--seed` for a game with no seed.
    pub fn parse(args: impl IntoIterator<Item = String>, seeded: Seeded) -> Result<Launch, String> {
        let mut launch = Launch::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--seed" if seeded == Seeded::No => {
                    return Err("--seed: this game makes nothing from a seed".into());
                }
                "--seed" => {
                    let n = args.next().ok_or("--seed needs a number")?;
                    let seed = n
                        .parse()
                        .map_err(|_| format!("--seed N (0 or more), not {n:?}"))?;
                    launch.seed = Some(seed);
                }
                "--script" => {
                    let pixels = args
                        .next()
                        .ok_or("--script needs a size, like 1280x720 or 3456x2234@2")?;
                    launch.script = Some(pixels.parse().map_err(|e| format!("--script: {e}"))?);
                }
                _ => launch.args.push(arg),
            }
        }
        Ok(launch)
    }

    /// `--seed N` as the game's own seed type: an error naming the seed when
    /// it does not fit (`--seed 5000000000` for a `u32` seed).
    pub fn seed<T: TryFrom<u64>>(&self) -> Result<Option<T>, String> {
        self.seed
            .map(|n| T::try_from(n).map_err(|_| format!("--seed {n} is too big for this game")))
            .transpose()
    }
}

/// Makes the game with `make` and runs it: in a window, or, with
/// `--script WxH[@S]`, from commands on stdin with its frames drawn offscreen.
/// A scripted run is begun before `make` is called, for the whole process:
/// the game and every thread it starts get no data folder
/// ([`crate::data_dir`]) and see [`crate::scripted`]. A scripted run in which
/// a command was answered `err` ends in an error (a non-zero exit from
/// `main`).
pub fn launch<G: Game>(
    config: Config,
    launch: &Launch,
    make: impl FnOnce() -> Result<G, String>,
) -> Result<(), String> {
    match launch.script {
        Some(pixels) => crate::Script::stdio(&config, make, pixels, true),
        None => {
            let ran = make().and_then(|game| crate::run(config, game).map(drop));
            // (A browser shows nothing of what `main` answers.)
            #[cfg(target_family = "wasm")]
            if let Err(why) = &ran {
                crate::web::failed(why);
            }
            ran
        }
    }
}
