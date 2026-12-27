//! Scratch: each guitar's settings at both ends of their ranges, and eight
//! guitars drawn from them. A file per preset, `SEGMENT` seconds a sound:
//! as it is, then each setting's `from` and `to`, then the eight draws.
use dsp::{GuitarPatch, Part as _, Touch};
use std::io::Write as _;
use synth::instruments::Kind;
use synth::instruments::node::guitar;
use synth::instruments::node::sounds::Draw;

const RATE: f32 = 48_000.0;
const SEGMENT: usize = 6;

const WORDS: [&str; 11] = ["drive", "bright", "hollow", "tight", "cab", "mic", "pickup", "age", "apart", "pick-place", "pick-hardness"];
/// What each word says, in the order of `WORDS`.
type Said = [f32; 11];

/// Six seconds of what such a guitar plays, both sides' sum halved.
fn play(patch: GuitarPatch, kind: Kind, said: Said) -> Vec<f32> {
    let [drive, bright, hollow, tight, cab, mic, pickup, age, apart, at, hardness] = said;
    // (Sixteenths from the start, how many, the notes, how hard.)
    let song: &[(u32, u32, &[f32], f32)] = match kind {
        Kind::Chords => &[
            (0, 1, &[30.0], 0.9), (2, 1, &[30.0], 0.9), (3, 1, &[30.0], 0.8), (4, 4, &[30.0, 37.0], 0.95),
            (8, 1, &[31.0], 0.9), (10, 1, &[30.0], 0.9), (12, 4, &[33.0, 40.0, 45.0], 0.95),
            (16, 1, &[30.0], 0.9), (17, 1, &[30.0], 0.8), (18, 1, &[30.0], 0.9), (20, 10, &[36.0, 43.0, 48.0], 0.95),
            (32, 1, &[30.0], 0.9), (34, 1, &[30.0], 0.9), (36, 1, &[42.0], 0.9), (38, 8, &[30.0, 37.0], 0.95),
        ],
        Kind::Bass => &[
            (0, 3, &[28.0], 0.9), (4, 2, &[28.0], 0.7), (6, 2, &[31.0], 0.9), (8, 6, &[33.0], 0.85), (16, 2, &[28.0], 1.0),
            (18, 2, &[40.0], 0.8), (20, 4, &[35.0], 0.9), (24, 6, &[31.0], 0.6), (32, 12, &[28.0], 0.9),
        ],
        _ => &[
            (0, 4, &[64.0], 0.8), (4, 4, &[67.0], 0.7), (8, 8, &[71.0], 0.9), (16, 2, &[69.0], 0.7), (18, 2, &[67.0], 0.7),
            (20, 4, &[66.0], 0.8), (24, 6, &[59.0], 0.8), (32, 12, &[76.0], 0.95),
        ],
    };
    let step = (RATE * 0.125) as usize;
    let mut guitar = dsp::Guitar::for_node(RATE, patch, dsp::hz(26.0), 7, 8);
    guitar.voice(bright, 1.0);
    guitar.set_up([pickup, age, apart]);
    guitar.drive(10f32.powf(drive / 20.0));
    guitar.hold_pick(dsp::guitar::Pick { place: at, hardness, ..dsp::guitar::Pick::OWN });
    let mut rigs = patch.voicing.map(|v| {
        [(); 2].map(|_| {
            let mut rig = dsp::guitar::rig(RATE, v);
            rig.set(&v.turned([hollow, tight, cab, mic], drive));
            rig
        })
    });
    let mut out = Vec::new();
    for i in 0..SEGMENT * RATE as usize {
        for (n, (at, long, notes, vel)) in song.iter().enumerate() {
            let (on, hold) = (*at as usize * step, *long as usize * step * 9 / 10);
            for (k, note) in notes.iter().enumerate() {
                let owner = (8 * n + k + 1) as u64;
                if i == on {
                    guitar.start(owner, Touch::Picked, (dsp::hz(*note), *vel), hold as u64, false, 0);
                } else if i == on + hold {
                    guitar.release(owner);
                }
            }
        }
        let [a, b] = guitar.run_takes();
        out.push(match &mut rigs {
            Some([ra, rb]) => 0.5 * (ra.run(a) + rb.run(b)),
            None => 0.5 * (a + b),
        });
    }
    out
}

fn main() {
    let mut rows = String::new();
    for p in guitar::PRESETS {
        let draws = guitar::SOUNDS.iter().find(|r| r.0 == p.name).unwrap().1;
        let place = |word: &str| WORDS.iter().position(|w| *w == word).unwrap();
        let mut sounds = vec![("as it is".to_owned(), Said::default())];
        // Each character at both its ends, each word at both of its own.
        for draw in draws {
            let lines: Vec<(&str, Vec<(&str, f32, f32)>)> = match draw {
                Draw::Word(w, a, b) => vec![(*w, vec![(*w, *a, *b)])],
                Draw::Of(all) => all.iter().map(|c| (c.0, c.1.to_vec())).collect(),
            };
            for (name, line) in lines {
                for end in ["from", "to"] {
                    let mut says = Said::default();
                    for (w, a, b) in &line {
                        says[place(w)] = if end == "from" { *a } else { *b };
                    }
                    sounds.push((format!("{} {end} 0", name.replace(' ', "-")), says));
                }
            }
        }
        // Eight songs in a row, dealt round a ring as a book deals them.
        for song in 0..8u32 {
            let (mut says, mut text) = (Said::default(), format!("song {song}:"));
            for (k, draw) in draws.iter().enumerate() {
                let share = |s: f32| (0.618_034 * song as f32 + 0.37 * k as f32 + s).fract();
                let line = match draw {
                    Draw::Word(w, a, b) => vec![(*w, *a, *b)],
                    Draw::Of(all) => all[(share(0.1) * all.len() as f32) as usize].1.to_vec(),
                };
                for (w, a, b) in line {
                    says[place(w)] = a + (b - a) * share(0.5);
                    text += &format!(" {w} {:.2}", says[place(w)]);
                }
            }
            sounds.push((text, says));
        }
        let mut x: Vec<f32> = Vec::new();
        for (said, says) in &sounds {
            let one = play(p.patch, p.kind, *says);
            let loud = dsp::measure::loudness(&one.iter().flat_map(|v| [*v, *v]).collect::<Vec<_>>(), RATE);
            let peak = one.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            rows += &format!("{}\t{said}\t{loud:.2}\t{peak:.2}\n", p.name);
            x.extend(one);
        }
        let mut file = std::io::BufWriter::new(std::fs::File::create(format!("{}.wav", p.name.replace(' ', "-"))).unwrap());
        let bytes = 2 * x.len() as u32;
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + bytes).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0").unwrap();
        file.write_all(&48_000u32.to_le_bytes()).unwrap();
        file.write_all(&96_000u32.to_le_bytes()).unwrap();
        file.write_all(b"\x02\0\x10\0data").unwrap();
        file.write_all(&bytes.to_le_bytes()).unwrap();
        for v in &x {
            file.write_all(&(((v * 0.25).clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes()).unwrap();
        }
    }
    std::fs::write("sounds.tsv", &rows).unwrap();
    print!("{rows}");
}
