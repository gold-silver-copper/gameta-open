//! Scratch: some hundreds of guitars of each row, each played and measured.
use dsp::{GuitarPatch, Part as _, Touch};
use synth::instruments::Kind;
use synth::instruments::node::guitar;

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

/// From where to where each word is tried, in the order of `WORDS`.
fn reach(row: &str) -> [(f32, f32); 10] {
    let still = (0.0, 0.0);
    match row {
        // drive, bright, hollow, tight, cab, mic, pickup, age, place, hardness
        "clean" => [still, (-0.25, 0.1), still, still, still, still, (-0.6, 0.9), (-0.5, 0.8), (-0.5, 1.0), (-0.8, 0.4)],
        "lead" | "picked lead" | "lead guitar" => [(-4.0, 4.0), still, (0.0, 0.9), (-1.0, 0.9), (-1.0, 0.1), (-1.0, 0.4), (-0.7, 1.0), (-0.4, 0.7), still, still],
        "thall" => [still, still, (-1.0, 0.6), (-0.7, 0.8), (-0.9, 0.9), (-0.9, 0.0), (-0.6, 1.0), (0.0, 0.8), still, still],
        _ => [still, still, (-1.0, 0.6), (-0.7, 0.8), (-0.9, 0.9), (-0.9, 0.7), (-0.6, 1.0), (0.0, 0.8), still, still],
    }
}

fn halton(mut i: u32, base: u32) -> f32 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= base as f32;
        r += f * (i % base) as f32;
        i /= base;
    }
    r
}

const TRIED: u32 = 420;

fn main() {
    let mut bands: Vec<(f32, f32)> = vec![(20.0, 140.0), (140.0, 340.0), (340.0, 800.0), (2200.0, 3600.0), (2200.0, 4000.0), (5000.0, 16_000.0), (20.0, 20_000.0)];
    let hz = |e: f32| (10f32.powf(e / 21.4) - 1.0) / 0.00437;
    bands.extend((2..34).map(|e| (hz(e as f32), hz(e as f32 + 1.0))));
    std::thread::scope(|all| {
        for p in guitar::PRESETS.iter().filter(|p| p.kind != Kind::Bass) {
            let bands = &bands;
            all.spawn(move || {
                let mut rows = String::new();
                for i in 0..=TRIED {
                    let mut says = Said::default();
                    if i > 0 {
                        for (k, (from, to)) in reach(p.name).into_iter().enumerate() {
                            says[k] = from + (to - from) * halton(i, [23, 19, 2, 3, 5, 7, 11, 13, 17, 29][k]);
                        }
                    }
                    let x = play(p.patch, p.kind, says, 11);
                    let loud = dsp::measure::loudness(&x.iter().flat_map(|v| [*v, *v]).collect::<Vec<_>>(), RATE);
                    let power = dsp::measure::band_power(&x, RATE, 4096, 2048, bands);
                    let db: Vec<String> = power.iter().map(|b| format!("{:.2}", 10.0 * b.max(1e-20).log10())).collect();
                    rows += &format!("{}\t{}\t{loud:.2}\t{}\n", p.name, says.map(|v| format!("{v:.2}")).join("\t"), db.join("\t"));
                }
                std::fs::write(format!("{}.tsv", p.name.replace(' ', "-")), rows).unwrap();
            });
        }
    });
}
