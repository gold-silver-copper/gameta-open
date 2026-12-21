//! Splice — print a drum take to tape, then play the edits against a glass choir.
use synth::play::SR;
use seed::Rng;
use std::f32::consts::TAU;

fn sine(cycles: f32) -> f32 {
    (TAU * cycles).sin()
}

fn hz(key: f32) -> f32 {
    440.0 * 2.0_f32.powf((key - 69.0) / 12.0)
}

fn ramp(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

// Four close mics, one saturated room. Keep the spill between hits: a cut
// into a quiet sixteenth should pick up the previous drum's decay.
fn take(rng: &mut Rng, step: usize) -> Vec<f32> {
    let mut tape = vec![0.0; 20 * step];
    let shell = rng.range(174.0, 217.0);
    for pos in 0..16 {
        let kick = matches!(pos, 0 | 3 | 7 | 10);
        let backbeat = matches!(pos, 4 | 12);
        let ghost = matches!(pos, 6 | 9 | 13 | 15);
        let open = matches!(pos, 2 | 8 | 14);
        let accent = if pos % 2 == 0 { 1.0 } else { 0.48 };
        let mut low = 0.0;
        let mut air = 0.0;
        let mut prev = 0.0;
        let start = step * pos + if pos % 2 == 1 { step / 15 } else { 0 };
        for (i, sample) in tape.iter_mut().skip(start).take(step * 4).enumerate() {
            let t = i as f32 / SR;
            let noise = rng.bipolar();
            low += (noise - low) * 0.13;
            air += (noise - air) * 0.68;
            let metal = sine(5431.0 * t + 1.7 * sine(3290.0 * t));
            let hat = (air - prev + 0.18 * metal) * accent;
            prev = air;
            let mut x = 0.29 * hat * (if open { -14.0 * t } else { -61.0 * t }).exp();
            if kick {
                let skin = 53.0 * t + 2.9 * (1.0 - (-58.0 * t).exp());
                x += 1.45 * sine(skin) * (-14.0 * t).exp() + noise * (-380.0 * t).exp();
            }
            if backbeat || ghost {
                let skin = shell * t + 0.52 * (1.0 - (-95.0 * t).exp());
                let body = sine(skin) + 0.46 * sine(1.59 * skin);
                let wire = (air - low) * (1.0 + 0.32 * sine(88.0 * t));
                let level = if backbeat { 1.0 } else { 0.32 };
                x += level * (body * (-31.0 * t).exp() + 1.45 * wire * (-17.0 * t).exp());
            }
            *sample += x;
        }
    }
    for x in &mut tape {
        *x = (1.45 * *x).tanh();
    }
    tape
}

type Frame = [f32; 2];

fn cut(out: &mut [Frame], tape: &[f32], step: usize, bar: usize, rng: &mut Rng) {
    let sparse = bar < 4 || (12..16).contains(&bar);
    let fill = bar % 4 == 3 || bar == 29;
    let mut muffled = 0.0;
    for (pos, slot) in out.chunks_mut(step).enumerate() {
        if bar >= 30 || (sparse && pos % 2 != 0 && !fill) || (bar == 15 && pos >= 12) {
            continue;
        }
        let roll = (fill && pos >= 8) || (bar >= 16 && pos % 4 == 3 && rng.chance(0.52));
        let src = match pos {
            0 | 4 => pos,
            12 if !fill => 12,
            _ if roll => {
                if rng.chance(0.75) {
                    4
                } else {
                    7
                }
            }
            _ if !sparse && rng.chance(0.31) => rng.below(16),
            _ => pos,
        };
        let repeats = if roll { 2 + rng.below(3) } else { 1 };
        let reverse = roll && rng.chance(0.22);
        let speed = if sparse {
            0.71
        } else if roll {
            rng.range(0.69, 1.68)
        } else {
            1.0
        };
        let gain = if sparse {
            0.26
        } else if roll {
            0.48
        } else {
            0.64
        };
        let pan = if roll { rng.bipolar() * 0.46 } else { 0.0 };
        let len = step / repeats;
        for (i, [l, r]) in slot.iter_mut().enumerate() {
            let j = i % len;
            let offset = if reverse { len - j } else { j };
            let at = offset as f32 * speed;
            let k = src * step + at as usize;
            if let Some(&[a, b]) = tape.get(k..k + 2) {
                let dry = a + (b - a) * at.fract();
                muffled += 0.15 * (dry - muffled);
                let x = if sparse { muffled } else { dry };
                let y =
                    gain * x * ramp(j as f32 / 14.0) * ramp((len - j).min(step - i) as f32 / 91.0);
                *l += y * (1.0 - pan);
                *r += y * (1.0 + pan);
            }
        }
    }
}

fn voice(out: &mut [Frame], len: usize, pan: f32, synth: impl Fn(f32) -> f32) {
    for (i, [l, r]) in out.iter_mut().take(len).enumerate() {
        let t = i as f32 / SR;
        let x = synth(t) * ramp(t * 180.0) * ramp((len - i) as f32 / (0.04 * SR));
        *l += x * (1.0 - pan);
        *r += x * (1.0 + pan);
    }
}

fn song(seed: u64) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    let step = (SR * 15.0 / rng.range(188.0, 204.0)).round() as usize;
    let tonic = 29.0 + rng.below(6) as f32;
    let mut motif = [0.0, 7.0, 14.0, 7.0, 12.0, 19.0];
    rng.shuffle(&mut motif);
    let tape = take(&mut rng, step);
    let mut mix = vec![[0.0; 2]; 32 * 16 * step];
    for bar in 0..32 {
        let sparse = bar < 4 || (12..16).contains(&bar) || bar >= 30;
        let root = tonic
            + match (bar / 2) % 4 {
                1 => -4.0,
                2 => 3.0,
                3 if bar >= 30 => 0.0,
                3 => -2.0,
                _ => 0.0,
            };
        let Some(out) = mix.get_mut(bar * 16 * step..) else {
            continue;
        };
        // Breathing, detuned fifths behind the clockwork melody.
        for (interval, pan) in [(24.0, -0.57), (31.0, 0.48), (38.0, 0.12)] {
            let f = hz(root + interval);
            voice(out, step * 21, pan, |t| {
                let wobble = 0.038 * sine(4.6 * t);
                0.042 * ramp(t * 3.0) * (sine(f * t + wobble) + sine((f + 0.74) * t))
            });
        }
        for (pos, &degree) in [0, 3, 6, 8, 11, 14].into_iter().zip(&motif) {
            if (sparse && pos % 2 == 1) || (bar % 2 == 1 && rng.chance(0.39)) {
                continue;
            }
            let octave = if (24..30).contains(&bar) && pos >= 8 {
                48.0
            } else {
                36.0
            };
            let f = hz(root + degree + octave);
            let pan = rng.range(-0.55, 0.55);
            if let Some(dest) = out.get_mut(pos * step..) {
                voice(dest, 13 * step, pan, |t| {
                    let mallet = 1.7 * sine(2.007 * f * t) * (-18.0 * t).exp();
                    0.16 * sine(f * t + mallet) * (-5.7 * t).exp()
                });
            }
        }
        if !sparse {
            for (pos, dur) in [(0, 6), (7, 3), (10, 6)] {
                let f = hz(root
                    + if pos == 7 && rng.chance(0.6) {
                        12.0
                    } else {
                        0.0
                    });
                if let Some(dest) = out.get_mut(pos * step..) {
                    voice(dest, dur * step, 0.0, |t| {
                        let growl = sine(2.0 * f * t) + sine((2.0 * f + 2.9) * t);
                        0.38 * sine(f * t) + 0.12 * (1.8 * growl).tanh()
                    });
                }
            }
        }
    }
    // Cross-fed dotted-eighth delay on the pitched bus, drums stay dry.
    let mut delay = vec![[0.0; 2]; 3 * step];
    for block in mix.chunks_mut(delay.len()) {
        for ([l, r], [dl, dr]) in block.iter_mut().zip(&mut delay) {
            *l += *dl;
            *r += *dr;
            *dl = *r * 0.23;
            *dr = *l * 0.23;
        }
    }
    for (bar, out) in mix.chunks_mut(16 * step).enumerate() {
        cut(out, &tape, step, bar, &mut rng);
    }
    let frames = mix.len();
    mix.into_iter()
        .enumerate()
        .flat_map(|(i, pair)| {
            let fade = ramp(i as f32 / (0.08 * SR)) * ramp((frames - i - 1) as f32 / (2.1 * SR));
            pair.map(|x| 0.46 * fade * (1.32 * x).tanh())
        })
        .collect()
}

fn main() -> Result<(), String> {
    night_radio::run("splice", song)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_stereo_take() {
        let track = song(0);
        assert_eq!(track, song(0));
        assert_eq!(track.len() % 2, 0);
        assert!((30.0..55.0).contains(&(track.len() as f32 / (2.0 * SR))));
        assert!(track.iter().all(|x| x.abs() <= 0.7));
        let energy = |xs: &[f32]| xs.iter().map(|x| x * x).sum::<f32>() / xs.len() as f32;
        let bars: Vec<_> = track.chunks_exact(track.len() / 32).map(energy).collect();
        assert!(bars.iter().all(|e| *e > 0.0001));
        assert!(bars[4] > bars[0] && bars[16] > bars[14]);
        assert!(energy(&track[track.len() - 4096..]) < 0.001);
    }
}
