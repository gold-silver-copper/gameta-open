//! Single strokes of the bars, bells and gongs, a file each, at one fixed
//! scale (a quarter): `strokes SECONDS`. For measuring; not to be merged.

use dsp::{Idiophone, Stick, Stroke, Struck};
use std::io::Write;

const RATE: u32 = 48_000;

fn wav(name: &str, x: &[f32]) -> std::io::Result<()> {
    let bytes = (x.len() * 3) as u32;
    let mut f = std::io::BufWriter::new(std::fs::File::create(name)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + bytes).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&RATE.to_le_bytes())?;
    f.write_all(&(RATE * 3).to_le_bytes())?;
    f.write_all(&3u16.to_le_bytes())?;
    f.write_all(&24u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&bytes.to_le_bytes())?;
    for v in x {
        let v = (v.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
        f.write_all(&v.to_le_bytes()[..3])?;
    }
    f.flush()
}

/// Two of the new parameters at work: one stroke after another, all as hard,
/// the mallet's head from soft to hard, then a hand laid on what rings.
fn turned(name: &str, body: Idiophone, note: f32) -> std::io::Result<()> {
    let mut s = Struck::new(RATE as f32, body, 7);
    let mut x: Vec<f32> = Vec::new();
    let second = RATE as usize;
    for hard in [0.25, 0.5, 1.0, 2.0, 4.0, 6.0, 1.0] {
        let stick = Stick { hard, ..Stick::OWN };
        let shade = (1.0, 0.0, 0.0);
        s.play_at(
            Stroke::Ring,
            dsp::hz(note),
            0.7,
            u64::MAX / 4,
            Some(1),
            shade,
            stick,
        );
        x.extend((0..2 * second).map(|_| s.run()));
        s.lay_hand(body.bar(note).unwrap_or(0), 0.6);
        x.extend((0..second / 2).map(|_| s.run()));
    }
    let top = x.iter().fold(1e-9f32, |a, v| a.max(v.abs()));
    x.iter_mut().for_each(|v| *v *= 0.5 / top);
    wav(name, &x)
}

fn main() -> std::io::Result<()> {
    turned("turned.bell.wav", Idiophone::BELL, 67.0)?;
    turned("turned.bowl.wav", Idiophone::BOWL, 67.0)?;
    let seconds: f32 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10.0);
    let all: [(&str, Idiophone, &[f32]); 13] = [
        ("bell", Idiophone::BELL, &[36.0, 48.0, 60.0, 72.0]),
        ("dark-bell", Idiophone::DARK_BELL, &[36.0, 48.0, 60.0, 72.0]),
        ("temple-bell", Idiophone::TEMPLE_BELL, &[36.0, 48.0, 60.0]),
        ("bowl", Idiophone::BOWL, &[48.0, 60.0, 72.0]),
        ("gong", Idiophone::GONG, &[28.0, 36.0, 48.0]),
        ("tam-tam", Idiophone::TAM_TAM, &[24.0, 30.0, 36.0]),
        ("kenong", Idiophone::KENONG, &[60.0, 67.0]),
        ("kempul", Idiophone::KEMPUL, &[48.0, 60.0]),
        ("bonang", Idiophone::BONANG, &[60.0, 72.0]),
        ("vibes", Idiophone::VIBES, &[53.0, 60.0, 69.0, 72.0, 89.0]),
        (
            "marimba",
            Idiophone::MARIMBA,
            &[36.0, 48.0, 60.0, 72.0, 84.0],
        ),
        (
            "glockenspiel",
            Idiophone::GLOCKENSPIEL,
            &[79.0, 84.0, 96.0, 108.0],
        ),
        ("music-box", Idiophone::TOOTH, &[60.0, 72.0, 84.0]),
    ];
    for (name, body, notes) in all {
        for &note in notes {
            for (how, vel) in [("pp", 0.2), ("mf", 0.55), ("ff", 1.0)] {
                let mut s = Struck::new(RATE as f32, body, 7);
                s.play(Stroke::Ring, dsp::hz(note), vel, u64::MAX / 4, None);
                let x: Vec<f32> = (0..(seconds * RATE as f32) as usize)
                    .map(|_| 0.25 * s.run())
                    .collect();
                let top = x.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                println!("{name} {note} {how} peak {top:.4}");
                wav(&format!("{name}.{note:.0}.{how}.wav"), &x)?;
            }
        }
    }
    Ok(())
}
