//! film: an engine for making WW2 films out of gameta's games. Six games'
//! renderers live here as sets (the sky, snow and mountains, the city at
//! night, stone, the desert, raymarched worlds) beside two shader sets; a
//! film is a text file naming shots from them, with bars of a hand-written
//! score, captions, a tint and how each cut is made. The stage loads the
//! sets on a thread of their own, grades every shot as newsreel film and
//! plays the score under it.
//!
//! ```text
//! film movies/stunde-null.film          play a film
//! film movies/ww2.film --from 5         from its sixth shot
//! film --sets                           every shot by name
//! film --set fjell.narvik               one shot, 15 s
//! film --fly                            LUFTKAMPF: fly against the bombers over the valley
//! film --dubstep [--song N]             endless procedural dubstep and its visuals (Space: a new song)
//! film movies/terminal.film --wav PATH  its score (music chip) as a WAV file, offline
//! film ... --script 1280x720            offscreen, commands on stdin (window::script)
//! ```

#[allow(dead_code)]
mod borrego_world;
mod chip;
mod dub;
mod voices;
mod fly;
mod electro;
mod werkmusik;
mod lernen;
mod movie;
mod schwingung;
mod score;
mod sets;
mod stage;


#[cfg(test)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn main() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::No)?;
    let args = &launch.args;
    if args.first().is_some_and(|a| a == "--scores") {
        return scores(args.get(1..).unwrap_or(&[]));
    }
    if args.iter().any(|a| a == "--sets") {
        for name in sets::all() {
            println!("{name}");
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--dubstep") {
        let seed = args.iter().position(|a| a == "--song").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok()).unwrap_or(1);
        if let Some(path) = args.iter().position(|a| a == "--wav").and_then(|i| args.get(i + 1)) {
            return dub::player::wav(seed, path);
        }
        return dub::run(&launch, seed);
    }
    if args.iter().any(|a| a == "--fly") {
        return fly::run(&launch);
    }
    if let Some(i) = args.iter().position(|a| a == "--set") {
        let name = args.get(i + 1).ok_or("--set NAME")?;
        let shot = sets::find(name).ok_or_else(|| format!("no set {name} (film --sets lists them)"))?;
        let entry = stage::Entry {
            scene: shot.make(),
            seconds: 15.0,
            year: String::new(),
            title: name.clone(),
            line: String::new(),
            // A shot alone is seen in the renderer's own colour, lightly toned.
            sepia: 0.08,
            tint: stage::ASH,
            dissolve: false,
            seamless: false,
            clean: name.starts_with("terminal."),
        };
        return stage::run(&launch, name, vec![entry], None);
    }
    let path = args
        .iter()
        .find(|a| !a.starts_with("--") && a.ends_with(".film"))
        .ok_or("usage: film MOVIE.film [--from N] | film --sets | film --set NAME")?;
    let resolved = resolve_movie_path(path);
    let text = std::fs::read_to_string(&resolved).map_err(|e| format!("{path}: {e}"))?;
    let movie = movie::parse(&text).map_err(|e| format!("{path}: {e}"))?;
    if let Some(on) = movie.readout {
        sets::ki::film::set_readout(on);
    }
    let plan: Vec<(u32, score::Mood)> = movie.shots.iter().map(|s| (s.bars, s.mood)).collect();
    let tick = movie.tick;
    let (bpm, electro, werk, schwing) = (movie.bpm, movie.electro, movie.werk, movie.schwingung);
    let learn = movie.lernen;
    let chip = movie.chip;
    let learning: Vec<lernen::Shot> = movie.shots.iter().map(|s| lernen::Shot { bars: s.bars, set: s.set.clone(), mood: s.mood }).collect();
    let voices: Vec<(u32, String)> = movie.shots.iter().map(|s| (s.bars, s.set.clone())).collect();
    let styles: Vec<werkmusik::Shot> = movie.shots.iter().map(|s| werkmusik::Shot { bars: s.bars, style: s.style.clone(), mood: s.mood }).collect();
    if let Some(i) = args.iter().position(|a| a == "--wav") {
        let out = args.get(i + 1).ok_or("--wav PATH")?;
        if !chip {
            return Err("--wav renders the chip score only (music chip)".into());
        }
        let mut song = chip::Chip::new(bpm, &voices)?;
        let mut samples = vec![0.0f32; (song.seconds() * dsp::SR) as usize * 2];
        for piece in samples.chunks_mut(2048) {
            synth::play::Render::render(&mut song, piece);
        }
        synth::play::wav::write(std::path::Path::new(out), &samples).map_err(|e| format!("{out}: {e}"))?;
        println!("{out}: {:.1} s", song.seconds());
        return Ok(());
    }
    let bar = 240.0 / bpm;
    let clean = movie.clean;
    let mut entries = Vec::new();
    let mut prev: Option<(String, f32)> = None;
    for s in movie.shots {
        let seconds = s.bars as f32 * bar;
        // A morph grows out of the shot before (both raymarched); anything
        // else is the set's own scene.
        let morph = (s.morph > 0)
            .then(|| sets::werk::shot(&s.set, prev.as_ref().map(|p| p.0.as_str()), s.morph as f32 * bar, prev.as_ref().map_or(0.0, |p| p.1)))
            .flatten();
        let scene = match morph {
            Some(scene) => scene,
            None => sets::find(&s.set).ok_or_else(|| format!("{path}: no set {}", s.set))?.make(),
        };
        prev = Some((s.set.clone(), seconds));
        entries.push(stage::Entry {
            scene,
            seconds,
            year: s.year,
            title: s.title,
            line: s.line,
            sepia: s.sepia,
            tint: s.tint,
            dissolve: s.dissolve,
            seamless: s.morph > 0 || s.hard,
            clean,
        });
    }
    let music: stage::Music = if chip {
        Box::new(move |out: &synth::play::Out| match chip::Chip::new(bpm, &voices) {
            Ok(song) => Box::new(out.music(song)) as Box<dyn std::any::Any>,
            Err(e) => {
                eprintln!("film: no score: {e}");
                Box::new(())
            }
        })
    } else if learn {
        Box::new(move |out: &synth::play::Out| lernen::play(out, bpm, learning))
    } else if schwing {
        Box::new(move |out: &synth::play::Out| schwingung::play(out, bpm, voices))
    } else if werk {
        Box::new(move |out: &synth::play::Out| werkmusik::play(out, bpm, styles))
    } else if electro {
        Box::new(move |out: &synth::play::Out| Box::new(out.music(electro::Electro::from_moods(bpm, &plan))) as Box<dyn std::any::Any>)
    } else {
        Box::new(move |out: &synth::play::Out| score::play(out, &plan, tick))
    };
    stage::run(&launch, &movie.title, entries, Some(music))
}

fn resolve_movie_path(path: &str) -> std::path::PathBuf {
    let p = std::path::Path::new(path);
    if p.exists() {
        return p.to_path_buf();
    }
    let under_film = std::path::Path::new("film").join(p);
    if under_film.exists() {
        return under_film;
    }
    let from_manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(p);
    if from_manifest.exists() {
        return from_manifest;
    }
    p.to_path_buf()
}


/// Scratch: every film's music as WAV files.
fn scores(what: &[String]) -> Result<(), String> {
    use score::Mood::*;
    fn write(name: &str, seconds: f32, r: &mut dyn synth::play::Render) -> Result<(), String> {
        let mut samples = vec![0.0f32; (seconds * dsp::SR) as usize * 2];
        for piece in samples.chunks_mut(2048) {
            r.render(piece);
        }
        let all = (samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32).sqrt();
        println!("WAV {name} {seconds:.0} s {:.2} dB", 20.0 * all.log10());
        synth::play::wav::write(std::path::Path::new(name), &samples).map_err(|e| e.to_string())
    }
    let read = |name: &str| -> Result<movie::Movie, String> {
        let text = std::fs::read_to_string(resolve_movie_path(name)).map_err(|e| format!("{name}: {e}"))?;
        movie::parse(&text).map_err(|e| e.to_string())
    };
    for w in what {
        match w.as_str() {
            "theme" => {
                let order = [Clock, Dawn, Elegy, March, Battle, Requiem, Lament, Triumph, Morning].map(|m| (6, m));
    let (_host, mut theme) = synth::sheet::start(&score::sheet(&order, true).song(44_100)?, 0)?;
                write("theme.wav", 54.0 * score::BAR_SECONDS + 3.0, &mut theme)?;
            }
            "werk" => {
                let m = read("movies/das-werk.film")?;
                let shots: Vec<werkmusik::Shot> = m.shots.iter().map(|s| werkmusik::Shot { bars: s.bars, style: s.style.clone(), mood: s.mood }).collect();
                let bars: u32 = shots.iter().map(|s| s.bars).sum();
                write("werk.wav", bars as f32 * 240.0 / m.bpm + 3.0, &mut werkmusik::Werk::new(m.bpm, &shots))?;
            }
            "chip" => {
                let m = read("movies/terminal.film")?;
                let shots: Vec<(u32, String)> = m.shots.iter().map(|s| (s.bars, s.set.clone())).collect();
                let mut song = chip::Chip::new(m.bpm, &shots)?;
                write("chip.wav", song.seconds(), &mut song)?;
            }
            "fly" => {
                // (The songs are written on a thread of their own: it is waited for.)
                let out = synth::play::Out::manual();
                let mut score = fly::music::Score::new(Some(&out));
                let mut all: Vec<f32> = Vec::new();
                for (mood, seconds) in [(Morning, 18), (Elegy, 18), (March, 18), (Lament, 20)] {
                    score.to(mood);
                    std::thread::sleep(std::time::Duration::from_secs(4));
                    for _ in 0..seconds * 10 {
                        all.extend(out.advance(4_410));
                    }
                }
                println!("WAV fly {} s", all.len() / 88_200);
                synth::play::wav::write(std::path::Path::new("fly.wav"), &all).map_err(|e| e.to_string())?;
            }
            "set" => dub::player::wav_keys(12, "set.wav")?,
            seed => {
                let n = seed.parse().map_err(|_| format!("what is {seed}?"))?;
                dub::player::wav(n, &format!("dub-{n}.wav"))?;
            }
        }
    }
    Ok(())
}
