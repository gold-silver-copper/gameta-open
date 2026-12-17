//! fractal surf: surf, hook and bunnyhop through an endless fractal world.
//!
//! `fractal-surf`                      play (Esc for the menu)
//! `fractal-surf --seed N`             play the world of seed N
//! `fractal-surf --script WxH`         play from commands on stdin, no window, no sound
//! `fractal-surf --bot [SECS]`         measure movement with scripted input
//! `fractal-surf --bench [SECS]`       frame times with the flat bot driving the window
//! `fractal-surf --measure-worlds [--reach M] [--rides N] [--threads N] [--json] [--grow X] [--world NAME|all]... SEED...`
//!                              how good each seed's world is for surfing round its spawn (no window, no GPU)

mod app;
mod binds;
use surf::{body, hook};
mod bot;
mod chunkpass;
mod collide;
mod field;
mod game;
mod life;
mod look;
mod measure;
mod menu;
mod mesh;
mod place;
mod prof;
mod render;
mod skypass;
mod sound;
mod tether;
mod ui;

fn config() -> window::Config {
    window::Config {
        pace: window::Pace::Continuous,
        ..window::Config::new("fractal surf")
    }
}

fn seconds(args: &[String], default: f32) -> Result<f32, String> {
    match args {
        [] => Ok(default),
        [s] => s
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .ok_or_else(|| format!("expected positive seconds, got {s}")),
        [_, extra, ..] => Err(format!("unexpected argument {extra}")),
    }
}

fn main() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::Yes)?;
    let args = &launch.args;
    match args.first().map(String::as_str) {
        Some("--bot") => {
            print!(
                "{}",
                bot::main(seconds(args.get(1..).unwrap_or_default(), 60.0)?)
            );
            Ok(())
        }
        Some("--tour") => {
            // Stand, hop, surf, fall in home and two other regions.
            let secs = seconds(args.get(1..).unwrap_or_default(), 60.0)?;
            for m in [1usize, 3, 2] {
                let cell = if m == 1 {
                    (0, 0)
                } else {
                    look::region_of(m).ok_or("no such region near home")?
                };
                let r = bot::simulate_in(bot::Hands::new(bot::Scene::Tour), secs, cell);
                let name = look::MATERIALS
                    .get(m)
                    .map(|x| x.0.replace(' ', "-"))
                    .unwrap_or_default();
                println!(
                    "{name} (cell {cell:?}): {} landings, {} surf ticks, {} misses, end {:.0} u/s",
                    r.landings, r.surf_ticks, r.misses, r.speed_end
                );
            }
            Ok(())
        }
        Some("--scene") => {
            // Trace a run with FRACTAL_SURF_TRACE=1.
            let scene = args.get(1).ok_or("--scene flat|gallery|surf [SECS]")?;
            let sc = bot::Scene::ALL
                .into_iter()
                .find(|s| s.name() == scene)
                .ok_or_else(|| format!("unknown scene {scene}"))?;
            let secs = seconds(args.get(2..).unwrap_or_default(), 10.0)?;
            let r = bot::simulate(sc, secs);
            println!(
                "hops {:?} misses {} end {}",
                r.hop_ticks, r.misses, r.speed_end
            );
            Ok(())
        }
        Some("--help" | "-h") => {
            println!(
                "fractal surf: surf, hook and bunnyhop through an endless fractal world\n  fractal-surf                 play\n  fractal-surf --seed N        play the world of seed N (every world entered; a new one each time otherwise)\n  fractal-surf --script WxH    play from commands on stdin, no window and no sound (see window::script)\n  fractal-surf --bot [SECS]       measure movement with scripted input\n  fractal-surf --scene flat|gallery|surf [SECS]   run one scene\n  fractal-surf --tour [SECS]      ride three regions\n  fractal-surf --bench [SECS]     measure window frame times\n  fractal-surf --measure-worlds [--reach M] [--rides N] [--threads N] [--json] [--grow X] [--world NAME|all]... SEED...   measure each world for surfing round its spawn (reach 300 m, 64 stretches ridden; --world: that world in every region; --grow: every layout grown X times)"
            );
            Ok(())
        }
        Some("--bench") => {
            let secs = seconds(args.get(1..).unwrap_or_default(), 30.0)?;
            window::run(config(), app::App::new(Some(app::Bench::new(secs)))).map(drop)
        }
        Some("--shots") => {
            let dir = args.get(1).ok_or("--shots DIR [SCALE]")?;
            let scale = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(0.5);
            let shadows = args
                .get(3)
                .and_then(|a| a.parse().ok())
                .unwrap_or(render::SHADOWS);
            print!("{}", render::shots(dir, scale, shadows)?);
            Ok(())
        }
        Some("--world-shots") => {
            // --world-shots DIR [SEED] [SCALE]: the world of SEED, six views
            // from its first hall.
            let dir = args.get(1).ok_or("--world-shots DIR [SEED] [SCALE]")?;
            let seed = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(7);
            let scale = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(0.5);
            print!("{}", render::world_shots(dir, seed, scale)?);
            Ok(())
        }
        Some("--measure-worlds") => measure::main(args.get(1..).unwrap_or_default()),
        Some("--survey") => {
            println!("{}", field::survey(20_000));
            Ok(())
        }
        Some("--gpu-bench") => {
            // --gpu-bench FRAMES WxH: offscreen, no window, no sound.
            let frames = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(600);
            let size = args
                .get(2)
                .and_then(|a| a.split_once('x'))
                .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
                .unwrap_or([1920, 1080]);
            let scale = args
                .iter()
                .position(|a| a == "--scale")
                .and_then(|i| args.get(i + 1))
                .and_then(|a| a.parse().ok())
                .unwrap_or(1.0);
            let png = args
                .get(3)
                .filter(|a| !a.starts_with("--"))
                .map(String::as_str);
            let shadows = args
                .iter()
                .position(|a| a == "--shadows")
                .and_then(|i| args.get(i + 1))
                .and_then(|a| a.parse().ok())
                .unwrap_or(render::SHADOWS);
            let num = |k: &str, d: f32| {
                args.iter()
                    .position(|a| a == k)
                    .and_then(|i| args.get(i + 1))
                    .and_then(|a| a.parse().ok())
                    .unwrap_or(d)
            };
            println!(
                "{}",
                render::gpu_bench(
                    frames,
                    size,
                    png,
                    render::Quality {
                        scale: (!args.iter().any(|a| a == "--adapt")).then_some(scale),
                        shadows,
                        lod: num("--lod", render::LOD),
                        ao: num("--ao", render::AO as f32) as u32,
                    }
                )?
            );
            Ok(())
        }
        Some("--play-check") => {
            // --play-check WxH FRAMES: the game as a player starts it, with
            // no window (window::script): the title, a click on PLAY, then
            // FRAMES of hopping with the strafe keys and the mouse switching
            // every half second. Prints each stretch's frame times and
            // PASS when play holds 60 fps (p95 within 16.7 ms).
            let [w, h]: [u32; 2] = args
                .get(1)
                .and_then(|a| a.split_once('x'))
                .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
                .ok_or("--play-check WxH FRAMES")?;
            let frames: u32 = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(600);
            // Enter starts play as soon as the world is woven (a first
            // run compiles its shaders meanwhile).
            let mut cmd = "frames 60\nkey tap Enter\nframes 6000\nkey down Space\n".to_string();
            for k in 0..frames.div_ceil(30) {
                let (key, dx) = if k % 2 == 0 {
                    ("KeyD", 30)
                } else {
                    ("KeyA", -30)
                };
                let other = if k % 2 == 0 { "KeyA" } else { "KeyD" };
                cmd.push_str(&format!("key up {other}\nkey down {key}\n"));
                for _ in 0..3 {
                    cmd.push_str(&format!("move {dx} 0\nframes 10\n"));
                }
            }
            cmd.push_str("quit\n");
            let mut answers = Vec::new();
            window::script(
                &config(),
                || Ok(app::App::new(None)),
                window::Pixels::try_from([w, h])?,
                std::io::Cursor::new(cmd.into_bytes()),
                &mut answers,
            )?;
            let text = String::from_utf8_lossy(&answers);
            // The stretches: the title, the first second of play, then play.
            let stats: Vec<(f32, f32)> = text
                .lines()
                .filter_map(|l| {
                    let mut it = l.split_whitespace();
                    let num = |key: &str, it: &mut std::str::SplitWhitespace| {
                        it.position(|x| x == key)
                            .and_then(|_| it.next())
                            .and_then(|v| v.parse::<f32>().ok())
                    };
                    let p95 = num("p95", &mut it)?;
                    let max = num("max", &mut it)?;
                    Some((p95, max))
                })
                .collect();
            let title = stats.first().copied().unwrap_or((f32::NAN, f32::NAN));
            let first = stats.get(1).copied().unwrap_or((f32::NAN, f32::NAN));
            let rest: Vec<(f32, f32)> = stats.iter().skip(2).copied().collect();
            let p95 = rest.iter().map(|s| s.0).fold(0.0f32, f32::max);
            let max = rest.iter().map(|s| s.1).fold(0.0f32, f32::max);
            // The first screen as much as play: every stretch at 60 fps.
            let pass = title.0 <= 16.7 && first.0 <= 16.7 && p95 <= 16.7;
            println!(
                "play-check {w}x{h}: title p95 {:.1} max {:.1} ms; first second of play p95 {:.1} max {:.1} ms; then {frames} frames hopping and strafing: worst p95 of a sixth of a second {p95:.1}, worst frame {max:.1} ms -> {}",
                title.0,
                title.1,
                first.0,
                first.1,
                if pass { "PASS" } else { "FAIL" }
            );
            if pass {
                Ok(())
            } else {
                Err("play-check: under 60 fps".into())
            }
        }
        Some(other) => Err(format!("unknown argument {other} (try --help)")),
        // Play: in a window, or with --script WxH from commands on stdin,
        // no window and no sound, the game made inside the run.
        None => {
            let seed = launch.seed()?;
            window::launch(config(), &launch, || {
                let mut game = app::App::new(None).with_seed(seed);
                if launch.script.is_none() && std::env::var_os("GAMETA_MUTE").is_none() {
                    game = game.with_sound(play::Out::start());
                }
                Ok(game)
            })
        }
    }
}
