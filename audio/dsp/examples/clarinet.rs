//! Scratch: a clarinet's notes as a real one's were recorded, one
//! after the other in one file, with a list of where each lies.
use dsp::{Blowing, Wind, WindPatch};
use std::io::Write;

const R: u32 = 48_000;

fn wav(path: &str, x: &[f32]) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let bytes = (x.len() * 3) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + bytes).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&R.to_le_bytes())?;
    f.write_all(&(R * 3).to_le_bytes())?;
    f.write_all(&3u16.to_le_bytes())?;
    f.write_all(&24u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&bytes.to_le_bytes())?;
    for v in x {
        let v = (v.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
        f.write_all(v.to_le_bytes().get(..3).unwrap_or(&[0; 3]))?;
    }
    f.flush()
}

/// (How, MIDI, velocity, at, held), seconds.
type Played = (Blowing, f32, f32, f32, f32);

/// A phrase of (MIDI, beats), slurred but where a note is negative (tongued).
fn phrase(beat: f32, vel: f32, notes: &[(f32, f32)]) -> Vec<Played> {
    let mut at = 0.0;
    let mut out = Vec::new();
    for (k, (n, beats)) in notes.iter().enumerate() {
        let how = if k == 0 || *n < 0.0 {
            Blowing::Long
        } else {
            Blowing::Slur
        };
        out.push((how, n.abs(), vel, at, beats * beat));
        at += beats * beat;
    }
    out
}

fn main() -> std::io::Result<()> {
    let s = |t: f32| (t * R as f32) as u64;
    let patch = WindPatch::CLARINET;
    let mut takes: Vec<(String, Vec<Played>)> = Vec::new();
    for n in 50..=82 {
        for (v, vel) in [("pp", 0.15), ("mf", 0.5), ("ff", 1.0)] {
            takes.push((
                format!("long.{v}.{n}"),
                vec![(Blowing::Long, n as f32, vel, 0.0, 1.6)],
            ));
        }
    }
    for n in [50, 57, 62, 67, 70, 72, 76, 81] {
        let n = n as f32;
        takes.push((
            format!("sung.mf.{n}"),
            vec![(Blowing::Sung, n, 0.6, 0.0, 2.0)],
        ));
        takes.push((
            format!("stac.mf.{n}"),
            vec![(Blowing::Staccato, n, 0.6, 0.0, 0.5)],
        ));
    }
    // Over the break and across the registers, up and down.
    for (a, b) in [
        (69, 71),
        (70, 72),
        (67, 74),
        (57, 76),
        (62, 81),
        (52, 71),
        (60, 62),
        (74, 76),
    ] {
        for (v, vel) in [("pp", 0.2), ("mf", 0.5), ("ff", 0.95)] {
            for (x, y) in [(a, b), (b, a)] {
                takes.push((
                    format!("slur.{v}.{x}-{y}"),
                    vec![
                        (Blowing::Long, x as f32, vel, 0.0, 0.8),
                        (Blowing::Slur, y as f32, vel, 0.8, 0.8),
                    ],
                ));
            }
        }
    }
    // Lines as songs have them: a walking tune, a run over the break, leaps.
    let lines: [(&str, f32, &[(f32, f32)]); 4] = [
        (
            "walk",
            0.71,
            &[
                (55.0, 1.5),
                (57.0, 0.5),
                (58.0, 2.0),
                (62.0, 3.0),
                (58.0, 1.0),
                (57.0, 1.5),
                (60.0, 0.5),
                (65.0, 2.0),
                (60.0, 4.0),
            ],
        ),
        (
            "break",
            0.3,
            &[
                (64.0, 1.0),
                (65.0, 1.0),
                (67.0, 1.0),
                (69.0, 1.0),
                (70.0, 1.0),
                (72.0, 1.0),
                (74.0, 1.0),
                (72.0, 1.0),
                (71.0, 1.0),
                (69.0, 1.0),
                (67.0, 1.0),
                (64.0, 2.0),
            ],
        ),
        (
            "leaps",
            0.45,
            &[
                (52.0, 1.0),
                (71.0, 1.0),
                (55.0, 1.0),
                (74.0, 1.0),
                (-57.0, 1.0),
                (-76.0, 1.0),
                (-60.0, 1.0),
                (-79.0, 2.0),
            ],
        ),
        (
            "quick",
            0.14,
            &[
                (62.0, 1.0),
                (64.0, 1.0),
                (65.0, 1.0),
                (67.0, 1.0),
                (69.0, 1.0),
                (71.0, 1.0),
                (72.0, 1.0),
                (74.0, 1.0),
                (76.0, 1.0),
                (77.0, 1.0),
                (79.0, 1.0),
                (81.0, 2.0),
            ],
        ),
    ];
    for (name, beat, notes) in lines {
        for (v, vel) in [("pp", 0.2), ("mf", 0.55), ("ff", 0.95)] {
            takes.push((format!("line.{v}.{name}"), phrase(beat, vel, notes)));
        }
    }
    let mut all: Vec<f32> = Vec::new();
    for (what, notes) in takes {
        let mut w = Wind::new(R as f32, patch, 7);
        let last = notes.iter().map(|n| n.3 + n.4).fold(0.0, f32::max);
        let from = all.len();
        let mut next = notes.iter().peekable();
        for t in 0..s(last + 0.4) {
            while let Some(&&(how, n, vel, _, held)) = next.peek().filter(|n| s(n.3) <= t) {
                w.play(how, dsp::hz(n), vel, s(held));
                next.next();
            }
            all.push(w.run());
        }
        let said: Vec<String> = notes
            .iter()
            .map(|n| format!("{}@{:.3}", n.1, n.3))
            .collect();
        println!(
            "clarinet {what} {from} {} {}",
            all.len() - from,
            said.join(",")
        );
    }
    let t = std::time::Instant::now();
    let mut w = Wind::new(R as f32, patch, 7);
    w.play(Blowing::Long, dsp::hz(62.0), 0.8, s(20.0));
    let sum: f32 = (0..s(10.0)).map(|_| w.run().abs()).sum();
    println!("# 10 s of one player in {:?} ({sum})", t.elapsed());
    wav("clarinet.wav", &all)
}
