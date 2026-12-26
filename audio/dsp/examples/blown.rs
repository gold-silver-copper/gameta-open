//! Scratch: a brass instrument's notes as a real one's were recorded, one
//! after the other in one file, with a list of where each lies.
use dsp::{Brass, BrassPatch, Breath};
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

fn main() -> std::io::Result<()> {
    let s = |t: f32| (t * R as f32) as u64;
    for (name, patch) in [
        ("horn", BrassPatch::HORN),
        ("trombone", BrassPatch::TROMBONE),
        ("trumpet", BrassPatch::TRUMPET),
        ("tuba", BrassPatch::TUBA),
    ] {
        let mut all: Vec<f32> = Vec::new();
        let (low, top) = patch.range();
        // One after another: (what, the notes: breath, midi, vel, at, held).
        let mut takes: Vec<(String, Vec<(Breath, f32, f32, f32, f32)>)> = Vec::new();
        for n in (low as i32..=top as i32).step_by(3) {
            for (v, vel) in [("pp", 0.15), ("mf", 0.5), ("ff", 1.0)] {
                takes.push((
                    format!("long.{v}.{n}"),
                    vec![(Breath::Long, n as f32, vel, 0.0, 2.0)],
                ));
            }
        }
        for n in (low as i32..=top as i32).step_by(6) {
            let n = n as f32;
            takes.push((
                format!("stac.mf.{n}"),
                vec![(Breath::Staccato, n, 0.6, 0.0, 0.5)],
            ));
            takes.push((
                format!("sung.mf.{n}"),
                vec![(Breath::Sung, n, 0.6, 0.0, 3.0)],
            ));
            let again = (0..6)
                .map(|k| (Breath::Long, n, 0.6, k as f32 * 0.4, 0.36))
                .collect();
            takes.push((format!("again.mf.{n}"), again));
            for up in [2.0, 7.0] {
                if n + up <= top {
                    takes.push((
                        format!("slur{up}.mf.{n}"),
                        vec![
                            (Breath::Long, n, 0.6, 0.0, 1.0),
                            (Breath::Slur, n + up, 0.6, 1.0, 1.0),
                        ],
                    ));
                }
            }
        }
        for (what, notes) in takes {
            let mut b = Brass::new(R as f32, patch, 7);
            let last = notes.iter().map(|n| n.3 + n.4).fold(0.0, f32::max);
            let from = all.len();
            let mut next = notes.iter().peekable();
            for t in 0..s(last + 0.5) {
                while let Some(&&(breath, n, vel, _, held)) = next.peek().filter(|n| s(n.3) <= t) {
                    b.play(breath, dsp::hz(n), vel, s(held));
                    next.next();
                }
                all.push(b.run());
            }
            println!("{name} {what} {from} {}", all.len() - from);
        }
        let t = std::time::Instant::now();
        let mut b = Brass::new(R as f32, patch, 7);
        b.play(Breath::Long, dsp::hz(low + 12.0), 0.8, s(20.0));
        let sum: f32 = (0..s(10.0)).map(|_| b.run().abs()).sum();
        println!("# {name}: 10 s of one player in {:?} ({sum})", t.elapsed());
        wav(&format!("{name}.wav"), &all)?;
    }
    Ok(())
}
