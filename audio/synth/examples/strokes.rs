//! Scratch: single strokes of every distorted guitar, dry and through its rig.
use dsp::{Guitar, Part as _, Touch, guitar::rig};
use std::io::Write;
use synth::instruments::node::guitar::PRESETS;

fn main() -> std::io::Result<()> {
    let rate = 48_000.0f32;
    for p in PRESETS.iter().filter(|p| p.patch.voicing.is_some()) {
        let name = p.name.replace(' ', "-");
        for (say, touch, hold) in [
            ("open", Touch::Picked, 1.2f32),
            ("mute", Touch::Muted, 0.6),
            ("dead", Touch::Dead, 0.5),
            ("harm", Touch::Harmonic, 1.2),
        ] {
            for midi in [30u8, 40, 45, 50, 55, 60, 64, 67] {
                for (loud, vel) in [("ff", 1.0f32), ("mf", 0.75), ("pp", 0.4)] {
                    if loud != "mf" && midi != 40 {
                        continue;
                    }
                    let mut both = [Vec::new(), Vec::new()];
                    // (Four strokes of four players: a stroke's own scatter is seen.)
                    for seed in 0..4u32 {
                        let mut g = Guitar::for_node(rate, p.patch, 28.0, 100 + seed, 8);
                        let mut r = p.patch.voicing.map(|v| rig(rate, v));
                        let lead = 4800;
                        let end = (hold * rate) as usize;
                        for i in 0..72_000usize {
                            if i == lead {
                                g.start(
                                    1,
                                    touch,
                                    (dsp::hz(f32::from(midi)), vel),
                                    u64::MAX / 8,
                                    false,
                                    0,
                                );
                            }
                            if i == lead + end {
                                g.release(1);
                            }
                            let x = g.run_takes()[0];
                            both[0].push(x);
                            both[1].push(r.as_mut().map_or(x, |r| r.run(x)));
                        }
                    }
                    for (kind, x) in ["dry", "amp"].iter().zip(&both) {
                        let mut f = std::io::BufWriter::new(std::fs::File::create(format!(
                            "{name}_{say}_{midi}_{loud}_{kind}.wav"
                        ))?);
                        let n = (x.len() * 3) as u32;
                        f.write_all(b"RIFF")?;
                        f.write_all(&(36 + n).to_le_bytes())?;
                        f.write_all(b"WAVEfmt ")?;
                        f.write_all(&16u32.to_le_bytes())?;
                        f.write_all(&1u16.to_le_bytes())?;
                        f.write_all(&1u16.to_le_bytes())?;
                        f.write_all(&48_000u32.to_le_bytes())?;
                        f.write_all(&144_000u32.to_le_bytes())?;
                        f.write_all(&3u16.to_le_bytes())?;
                        f.write_all(&24u16.to_le_bytes())?;
                        f.write_all(b"data")?;
                        f.write_all(&n.to_le_bytes())?;
                        for v in x {
                            let i = (v / 8.0 * 8_388_607.0).clamp(-8_388_607.0, 8_388_607.0) as i32;
                            f.write_all(i.to_le_bytes().get(..3).unwrap_or_default())?;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
