//! The listening desk. Each binary writes and plays its own instruments into a
//! finished take. Only audition and export are shared; export what you heard.
use std::io::{self, BufRead};
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

struct Tape {
    samples: Arc<[f32]>,
    cursor: usize,
}

impl synth::play::Source for Tape {
    fn add(&mut self, out: &mut [f32]) {
        for (mix, sample) in out.iter_mut().zip(self.samples.iter().skip(self.cursor)) {
            *mix += sample;
            self.cursor += 1;
        }
    }
}

fn audition(out: &synth::play::Out, samples: &Arc<[f32]>) -> Result<synth::play::Sound, String> {
    let sound = out.add_music(Tape {
        samples: Arc::clone(samples),
        cursor: 0,
    });
    if sound.sounding() {
        Ok(sound)
    } else {
        Err("could not start playback".into())
    }
}

fn save(path: &Path, samples: &[f32]) -> Result<(), String> {
    synth::play::wav::write(path, samples).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("Saved {}", path.display());
    Ok(())
}

pub fn run(name: &str, song: fn(u64) -> Vec<f32>) -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut seed = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let mut export = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => {
                let n = args.next().ok_or("missing seed")?;
                seed = n.parse().map_err(|_| format!("invalid seed: {n}"))?;
            }
            "--export" => export = Some(args.next().ok_or("missing WAV path")?),
            "--help" | "-h" => {
                println!(
                    "{name} [--seed N] [--export FILE.wav]\nWithout --export, listen and select takes in the terminal."
                );
                return Ok(());
            }
            _ => return Err(format!("unknown option: {arg}")),
        }
    }
    if let Some(path) = export {
        println!("{name} / {seed}");
        return save(Path::new(&path), &song(seed));
    }
    let out = synth::play::Out::start();
    if out.state().is_none() {
        return Err("no audio output; use --export FILE.wav".into());
    }
    println!(
        "Enter next · p previous · r replay · s save WAV · q quit (follow commands with Enter)"
    );
    let mut input = io::stdin().lock().lines();
    loop {
        println!("{name} / {seed}");
        let samples: Arc<[f32]> = song(seed).into();
        let mut playing = audition(&out, &samples)?;
        loop {
            let Some(line) = input.next().transpose().map_err(|e| e.to_string())? else {
                return Ok(());
            };
            match line.trim() {
                "" | "n" => {
                    seed = seed.wrapping_add(1);
                    break;
                }
                "p" => {
                    seed = seed.wrapping_sub(1);
                    break;
                }
                "r" => {
                    drop(playing);
                    playing = audition(&out, &samples)?;
                }
                "s" => {
                    let path = format!("{name}-{seed}.wav");
                    if Path::new(&path).exists() {
                        eprintln!("{path} already exists");
                    } else if let Err(e) = save(Path::new(&path), &samples) {
                        eprintln!("{e}");
                    }
                }
                "q" => return Ok(()),
                other => eprintln!("unknown command: {other}"),
            }
        }
    }
}

#[cfg(test)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[test]
fn playback_adds_once_across_buffers_without_allocating() {
    use synth::play::Source;
    let mut tape = Tape {
        samples: Arc::from([0.2, -0.2, 0.3, -0.3]),
        cursor: 0,
    };
    let mut out = [0.1; 6];
    assert_no_alloc::assert_no_alloc(|| {
        tape.add(&mut out[..2]);
        tape.add(&mut out[2..]);
    });
    assert_eq!(tape.cursor, tape.samples.len());
    for (v, s) in out
        .into_iter()
        .zip(tape.samples.iter().copied().chain(std::iter::repeat(0.)))
    {
        assert!((v - 0.1 - s).abs() < 1e-6);
    }
}
