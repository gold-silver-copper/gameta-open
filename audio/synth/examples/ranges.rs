//! Scratch: each guitar's settings at both ends of their ranges, and eight
//! guitars drawn from them. A file per preset, `SEGMENT` seconds a sound:
//! as it is, then each setting's `from` and `to`, then the eight draws.
use dsp::{GuitarPatch, Part as _, Touch, Voicing};
use std::io::Write as _;
use synth::instruments::Kind;
use synth::instruments::node::guitar;

const RATE: f32 = 48_000.0;
const SEGMENT: usize = 6;

type Set = fn(&mut GuitarPatch, f32);
type Range = (&'static str, f32, f32, Set);

fn amp(p: &mut GuitarPatch, turn: impl FnOnce(&mut Voicing)) {
    if let Some(v) = &mut p.voicing {
        turn(v);
    }
}
const GAIN: Set = |p, x| amp(p, |v| v.gain = x);
const MID: Set = |p, x| amp(p, |v| v.mid = x);
const TIGHT: Set = |p, x| amp(p, |v| v.tight = x);
/// The cab: the mic from the cone's edge (0) to its middle (1), its peak with it.
const CAB: Set = |p, x| amp(p, |v| (v.mic, v.cone) = (0.1 + 0.6 * x, -1.0 + 2.0 * x));
const PICKUP: Set = |p, x| p.place = x;
const PALM: Set = |p, x| p.mute = x;
const AGE: Set = |p, x| p.wear = x;
const PICK: Set = |p, x| p.bright = x;
const APART: Set = |p, x| (p.double, p.late) = (x, 0.001 * x);
const SHAKE: Set = |p, x| p.vibrato.1 = x;

fn ranges(name: &str) -> Vec<Range> {
    let r = |gain: (f32, f32), mid: (f32, f32), cab: (f32, f32), pickup: (f32, f32)| {
        vec![
            ("gain", gain.0, gain.1, GAIN),
            ("mid", mid.0, mid.1, MID),
            ("cab", cab.0, cab.1, CAB),
            ("pickup", pickup.0, pickup.1, PICKUP),
        ]
    };
    let and = |mut all: Vec<Range>, more: [Range; 2]| {
        all.extend(more);
        all
    };
    match name {
        "guitar" => and(r((0.1, 0.5), (0.3, 0.85), (0.1, 0.75), (0.055, 0.14)), [("palm", 500.0, 1600.0, PALM), ("age", 0.0, 6.0, AGE)]),
        "thall" => and(r((0.5, 0.95), (0.12, 0.7), (0.4, 1.0), (0.05, 0.13)), [("palm", 700.0, 1900.0, PALM), ("tight", 0.3, 0.65, TIGHT)]),
        "eight string" => and(r((0.18, 0.6), (0.08, 0.6), (0.0, 0.6), (0.055, 0.14)), [("palm", 300.0, 900.0, PALM), ("apart", 3.0, 11.0, APART)]),
        "baritone" => and(r((0.35, 0.85), (0.2, 0.85), (0.0, 0.55), (0.05, 0.14)), [("palm", 350.0, 1100.0, PALM), ("apart", 3.0, 11.0, APART)]),
        "djent" => and(r((0.3, 0.75), (0.4, 0.95), (0.4, 0.95), (0.05, 0.12)), [("palm", 450.0, 1400.0, PALM), ("tight", 0.55, 0.9, TIGHT)]),
        "sludge" => and(r((0.6, 1.0), (0.45, 1.0), (0.0, 0.6), (0.06, 0.22)), [("tight", 0.0, 0.4, TIGHT), ("age", 0.0, 8.0, AGE)]),
        "scooped" => and(r((0.35, 0.9), (0.03, 0.45), (0.1, 0.65), (0.05, 0.14)), [("palm", 350.0, 1100.0, PALM), ("age", 0.0, 6.0, AGE)]),
        "clean" => vec![("pick", 0.35, 0.75, PICK), ("pickup", 0.08, 0.27, PICKUP), ("age", 1.0, 10.0, AGE), ("apart", 5.0, 13.0, APART), ("shake", 0.05, 0.25, SHAKE)],
        "bassgtr" => and(r((0.0, 0.2), (0.3, 0.95), (0.3, 0.9), (0.08, 0.25)), [("pick", 0.25, 0.75, PICK), ("age", 3.0, 16.0, AGE)]),
        _ => and(r((0.18, 0.65), (0.45, 1.0), (0.1, 0.7), (0.065, 0.26)), [("shake", 0.15, 0.5, SHAKE), ("age", 0.0, 7.0, AGE)]),
    }
}

/// Six seconds of what such a guitar plays, both sides' sum halved.
fn play(patch: GuitarPatch, kind: Kind) -> Vec<f32> {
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
    let mut rigs = patch.voicing.map(|v| [dsp::guitar::rig(RATE, v), dsp::guitar::rig(RATE, v)]);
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
        let all = ranges(p.name);
        let mut sounds = vec![("as it is".to_owned(), p.patch)];
        for (word, from, to, set) in &all {
            for (end, x) in [("from", from), ("to", to)] {
                let mut patch = p.patch;
                set(&mut patch, *x);
                sounds.push((format!("{word} {end} {x}"), patch));
            }
        }
        for song in 0..8u32 {
            let (mut patch, mut said) = (p.patch, format!("song {song}:"));
            let mut noise = dsp::White::new(1000 + 77 * song);
            (0..9).for_each(|_| _ = noise.sample());
            for (word, from, to, set) in &all {
                let x = from + (to - from) * (0.5 + 0.5 * noise.sample());
                set(&mut patch, x);
                said += &format!(" {word} {x:.3}");
            }
            sounds.push((said, patch));
        }
        let mut x: Vec<f32> = Vec::new();
        for (said, patch) in &sounds {
            let one = play(*patch, p.kind);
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
