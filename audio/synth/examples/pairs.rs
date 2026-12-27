//! Scratch: kinds of guitar for a listener, a file each, all as loud.
use dsp::{GuitarPatch, Part as _, Touch};
use std::io::Write as _;
use synth::instruments::Kind;
use synth::instruments::node::guitar;
use synth::instruments::node::sounds::Draw;

const RATE: f32 = 48_000.0;
const SEGMENT: usize = 8;

const WORDS: [&str; 10] = ["drive", "bright", "hollow", "tight", "cab", "mic", "pickup", "age", "pick-place", "pick-hardness"];
/// What each word says, in the order of `WORDS`.
type Said = [f32; 10];

/// Six seconds of what such a guitar plays, both sides' sum halved.
fn play(mut patch: GuitarPatch, kind: Kind, said: Said, seed: u32) -> Vec<f32> {
    patch.double = 0.0;
    let [drive, bright, hollow, tight, cab, mic, pickup, age, at, hardness] = said;
    // (Sixteenths from the start, how many, the notes, how hard.)
    let song: &[(u32, u32, &[f32], f32)] = match kind {
        Kind::Chords => &[
            (0, 1, &[30.0], 0.9), (2, 1, &[30.0], 0.9), (3, 1, &[30.0], 0.8), (4, 4, &[30.0, 37.0], 0.95),
            (8, 1, &[31.0], 0.9), (10, 1, &[30.0], 0.9), (12, 4, &[33.0, 40.0, 45.0], 0.95),
            (16, 1, &[30.0], 0.9), (17, 1, &[30.0], 0.8), (18, 1, &[30.0], 0.9), (20, 10, &[36.0, 43.0, 48.0], 0.95),
            (32, 1, &[30.0], 0.9), (34, 1, &[30.0], 0.9), (36, 1, &[42.0], 0.9), (38, 8, &[30.0, 37.0], 0.95),
            (48, 1, &[30.0], 0.9), (50, 1, &[30.0], 0.9), (51, 1, &[30.0], 0.9), (52, 12, &[30.0, 37.0, 42.0], 0.95),
        ],
        Kind::Bass => &[
            (0, 3, &[28.0], 0.9), (4, 2, &[28.0], 0.7), (6, 2, &[31.0], 0.9), (8, 6, &[33.0], 0.85), (16, 2, &[28.0], 1.0),
            (18, 2, &[40.0], 0.8), (20, 4, &[35.0], 0.9), (24, 6, &[31.0], 0.6), (32, 12, &[28.0], 0.9), (46, 2, &[31.0], 0.8), (48, 3, &[33.0], 0.9), (52, 12, &[28.0], 0.95),
        ],
        _ => &[
            (0, 4, &[64.0], 0.8), (4, 4, &[67.0], 0.7), (8, 8, &[71.0], 0.9), (16, 2, &[69.0], 0.7), (18, 2, &[67.0], 0.7),
            (20, 4, &[66.0], 0.8), (24, 6, &[59.0], 0.8), (32, 12, &[76.0], 0.95), (46, 2, &[74.0], 0.8), (48, 4, &[71.0], 0.8), (52, 12, &[67.0], 0.9),
        ],
    };
    let step = (RATE * 0.125) as usize;
    let mut guitar = dsp::Guitar::for_node(RATE, patch, dsp::hz(26.0), seed, 8);
    guitar.voice(bright, 1.0);
    guitar.set_up([pickup, age]);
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

/// The row, the kind (none: today's sound), and how it is told apart in a list.
const HEARD: &[(&str, &str)] = &[
    ("thall", ""),
    ("thall", "a big old box, dark and loose"),
    ("thall", "a small box from its edge, all middle"),
    ("sludge", ""),
    ("sludge", "a big old box from its edge, new strings"),
    ("sludge", "a small box, all middle"),
    ("lead guitar", ""),
    ("lead guitar", "a small box, all middle, tight"),
    ("lead guitar", "a big old box, hollow and loose"),
    ("bassgtr", ""),
    ("bassgtr", "a pick on new strings, the amp torn"),
    ("bassgtr", "fingers on old strings, clean"),
    ("bassgtr", "a pick by the bridge, all middle"),
    ("djent", "a small box, all middle"),
    ("djent", "old strings from the cone's edge, hollow"),
    ("baritone", "a small box, all middle"),
    ("baritone", "old strings from the cone's edge, hollow"),
    ("eight string", "a small box, all middle"),
    ("eight string", "old strings from the cone's edge, hollow"),
    ("scooped", "a small box, all middle"),
    ("scooped", "old strings from the cone's edge, hollow"),
    ("guitar", "a small box, all middle"),
    ("guitar", "old strings from the cone's edge, hollow"),
    ("clean", "a hard pick on new strings, by the bridge"),
    ("clean", "felt on old strings, by the neck"),
    ("lead", "a small box, all middle, tight"),
    ("lead", "a big old box, hollow and loose"),
    ("picked lead", "a small box, all middle, tight"),
    ("picked lead", "a big old box, hollow and loose"),
];

fn main() {
    for (n, (row, kind)) in HEARD.iter().enumerate() {
        let p = guitar::PRESETS.iter().find(|p| p.name == *row).unwrap();
        let draws = guitar::SOUNDS.iter().find(|r| r.0 == *row).unwrap().1;
        let mut says = Said::default();
        if !kind.is_empty() {
            let lines = draws.iter().find_map(|d| match d {
                Draw::Of(all) => all.iter().find(|c| c.0 == *kind).map(|c| c.1),
                Draw::Word(..) => None,
            });
            for (w, a, b) in lines.unwrap_or_else(|| panic!("{row}: no {kind}")) {
                says[WORDS.iter().position(|x| x == w).unwrap()] = 0.5 * (a + b);
            }
        }
        // (A riff guitar is two players, hard left and right, as in a song.)
        let left = play(p.patch, p.kind, says, 11);
        let right = if p.kind == Kind::Chords { play(p.patch, p.kind, says, 29) } else { left.clone() };
        let mut x: Vec<f32> = left.iter().zip(&right).flat_map(|(l, r)| [*l, *r]).collect();
        let loud = dsp::measure::loudness(&x, RATE);
        let by = 10f32.powf((-18.0 - loud) / 20.0);
        let frames = x.len() / 2;
        for (i, v) in x.iter_mut().enumerate() {
            *v *= by * ((frames - i / 2) as f32 / 4_800.0).min(1.0);
        }
        let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let kind = if kind.is_empty() { "today" } else { kind };
        println!("{:02} {row} - {kind}\t{loud:.1} LUFS made -18\tpeak {peak:.2}", n + 1);
        let mut file = std::io::BufWriter::new(std::fs::File::create(format!("{:02}.wav", n + 1)).unwrap());
        let bytes = 2 * x.len() as u32;
        for part in [&b"RIFF"[..], &(36 + bytes).to_le_bytes(), b"WAVEfmt \x10\0\0\0\x01\0\x02\0", &48_000u32.to_le_bytes(), &192_000u32.to_le_bytes(), b"\x04\0\x10\0data", &bytes.to_le_bytes()] {
            file.write_all(part).unwrap();
        }
        for v in &x {
            file.write_all(&((v.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes()).unwrap();
        }
    }
}
