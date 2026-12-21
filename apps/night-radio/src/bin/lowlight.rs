//! Lowlight — a music box heard through the floor of a parked car.
use synth::play::SR;
use seed::Rng;
use std::f32::consts::TAU;

fn main() -> Result<(), String> {
    night_radio::run("lowlight", song)
}

fn frames(seconds: f32) -> usize {
    (seconds * SR).round() as usize
}

fn hz(root: f32, steps: i32) -> f32 {
    root * (steps as f32 / 12.0).exp2()
}

struct Tape {
    step: f32, // sixteenth
    audio: Vec<[f32; 2]>,
}

impl Tape {
    fn print(&mut self, at: f32, seconds: f32, pan: f32, mut voice: impl FnMut(f32) -> f32) {
        let start = frames(at * self.step);
        let left = (1.0 - pan).sqrt();
        let right = (1.0 + pan).sqrt();
        let Some(tail) = self.audio.get_mut(start..) else {
            return;
        };
        for (i, [l, r]) in tail.iter_mut().take(frames(seconds)).enumerate() {
            let t = i as f32 / SR;
            let x = voice(t) * ((seconds - t) * 170.0).min(1.0);
            *l += left * x;
            *r += right * x;
        }
    }

    fn glass(&mut self, at: f32, freq: f32, gain: f32, pan: f32, reverse: bool) {
        let len = self.step * if reverse { 6.0 } else { 13.0 };
        self.print(at, len, pan, |t| {
            let t = if reverse { len - t } else { t };
            let p = TAU * freq * t;
            let edge = (-13.0 * t).exp();
            let bell = (p + 1.4 * edge * (2.01 * p).sin()).sin()
                + 0.32 * (0.998 * p).sin()
                + 0.21 * edge * (4.16 * p).sin();
            gain * bell * (t * 330.0).min(1.0) * (-3.8 * t).exp()
        });
    }

    fn mist(&mut self) {
        // Dotted-eighth throw, then two shorter, diffuse reflections.
        for (steps, gain, cutoff) in [(3.0, 0.31, 0.31), (0.47, 0.19, 0.17), (0.73, 0.14, 0.12)] {
            let lag = frames(self.step * steps);
            let mut l = 0.0;
            let mut r = 0.0;
            for (i, [a, b]) in self.audio.clone().into_iter().enumerate() {
                let Some([x, y]) = self.audio.get_mut(i + lag) else {
                    break;
                };
                l += cutoff * (b - l);
                r += cutoff * (a - r);
                *x += gain * l;
                *y += gain * r;
            }
        }
    }

    fn low(&mut self, at: f32, steps: f32, freq: f32, slide: bool) {
        let len = self.step * steps;
        let mut phase = 0.0_f32;
        self.print(at, len, 0.0, |t| {
            let bend = if slide {
                ((t - len * 0.52) / (len * 0.27)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            phase += TAU / SR * (freq * (1.0 + bend) + 37.0 * (-64.0 * t).exp());
            let body = phase.sin() + 0.21 * (2.0 * phase).sin();
            let gate = (t * 22.0).min(1.0) * ((len - t) * 33.0).min(1.0);
            0.51 * (body * 1.75).tanh() * gate * (-0.84 * t).exp()
        });
        self.print(at, 0.34, 0.0, |t| {
            let p = TAU * (51.0 * t + 2.8 * (1.0 - (-53.0 * t).exp()));
            0.89 * (1.6 * p.sin()).tanh() * (-16.0 * t).exp()
                + 0.2 * (TAU * 2250.0 * t).sin() * (-550.0 * t).exp()
        });
    }

    fn clap(&mut self, at: f32, gain: f32, rng: &mut Rng) {
        for (offset, pan) in [(0.0, -0.43), (0.066, 0.55), (0.126, 0.0)] {
            let mut slow = 0.0;
            let mut fast = 0.0;
            let decay = if offset > 0.1 { 15.0 } else { 95.0 };
            self.print(at + offset, 0.32, pan, |t| {
                let n = rng.bipolar();
                slow += 0.15 * (n - slow);
                fast += 0.72 * (n - fast);
                gain * (fast - slow) * (-decay * t).exp()
            });
        }
        self.print(at, 0.18, 0.0, |t| {
            let p = TAU * (189.0 * t - 0.39 * (-90.0 * t).exp());
            gain * 0.67 * p.sin() * (-25.0 * t).exp()
        });
    }

    fn hat(&mut self, at: f32, gain: f32, pan: f32, decay: f32, rng: &mut Rng) {
        let mut prev = 0.0;
        self.print(at, 5.0 / decay, pan, |t| {
            let n = rng.bipolar();
            let metal = (TAU * 5410.0 * t).sin() * (TAU * 2821.0 * t).sin();
            let x = n - prev + 0.68 * metal;
            prev = n;
            x * gain * (-decay * t).exp()
        });
    }
}

// Bass and a close upper voicing, relative to the tonic. Keep the ninth
// hanging over the change from minor to major.
fn chord(bar: usize) -> (i32, [i32; 3]) {
    match bar % 4 {
        0 => (0, [27, 31, 38]),
        1 => (-4, [27, 31, 36]),
        2 => (3, [26, 31, 34]),
        _ => (-2, [26, 29, 36]),
    }
}

fn song(seed: u64) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    let step = 15.0 / rng.range(132.0, 148.0);
    let root = hz(43.654, rng.below(5) as i32);
    let mut tape = Tape {
        step,
        audio: vec![[0.0; 2]; frames(step * 384.0)],
    };
    let mut contour = [0, 1, 2];
    rng.shuffle(&mut contour);
    let pickup = rng.range(4.9, 6.1).round();
    for bar in 0..23 {
        let at = (bar * 16) as f32;
        let (_, notes) = chord(bar);
        let thin = (12..16).contains(&bar) || bar >= 20;
        for (note, pan) in notes.into_iter().zip([-0.75, 0.22, 0.7]) {
            let f = hz(root, note);
            let len = 20.0 * step;
            tape.print(at, len, pan, |t| {
                let p = TAU * f * t + 0.24 * (t * 15.0).sin();
                let swell = (t * TAU * 0.5 / len).sin();
                0.047 * swell * (p.sin() + 0.71 * (p * 1.006).sin() + 0.27 * (3.0 * p).sin())
            });
        }
        let [a, b, c] = contour.map(|i| notes.get(i).copied().unwrap_or(31));
        let answer = bar % 2 == 1;
        let lift = if (16..20).contains(&bar) { 12 } else { 0 };
        let phrase = if answer {
            [(2.0, c), (8.0, b), (11.0, a), (14.0, b + 12)]
        } else {
            [(0.0, a), (pickup, b), (7.0, c), (12.0, a + lift)]
        };
        for (i, (pos, note)) in phrase.into_iter().enumerate() {
            if thin && i % 2 == 1 {
                continue;
            }
            let gain = if i == 0 { 0.17 } else { 0.115 };
            tape.glass(
                at + pos,
                hz(root, note + 12),
                gain,
                rng.range(-0.6, 0.6),
                false,
            );
        }
        if bar % 4 == 3 {
            tape.glass(at + 10.0, hz(root, 43), 0.18, -0.35, true);
        }
    }
    tape.mist();
    for bar in 2..22 {
        let at = (bar * 16) as f32;
        let full = (4..12).contains(&bar) || (16..22).contains(&bar);
        if full {
            let f = hz(root, chord(bar).0);
            let sync = if rng.chance(0.5) { 5.0 } else { 6.0 };
            if bar % 4 == 3 {
                tape.low(at, 7.5, f, false);
                tape.low(at + 10.0, 2.8, f, false);
                tape.low(at + 13.0, 2.9, f, true);
            } else {
                tape.low(at, sync - 0.15, f, false);
                tape.low(at + sync, 3.0, f, false);
                tape.low(at + 11.0, 4.6, f, bar >= 16 && rng.chance(0.5));
            }
        }
        if full || bar == 3 || bar == 15 {
            tape.clap(at + 8.04, 0.61, &mut rng);
            if bar % 4 == 1 {
                tape.clap(at + 14.9, 0.21, &mut rng);
            }
        }
        if bar == 12 || bar == 13 {
            continue;
        }
        for i in 0..8 {
            let pos = at + 2.0 * i as f32 + if i % 2 == 1 { 0.085 } else { 0.0 };
            if i == 7 && (bar % 4 == 3 || rng.chance(0.26)) {
                for j in 0..6 {
                    let x = j as f32 / 6.0;
                    tape.hat(pos + 2.0 * x, 0.036 + x * 0.056, x - 0.5, 120.0, &mut rng);
                }
            } else if full || i % 2 == 0 {
                let open = i == 3 && bar % 2 == 0;
                let gain = if i % 2 == 0 { 0.095 } else { 0.061 };
                tape.hat(
                    pos,
                    gain,
                    if open { -0.41 } else { 0.23 },
                    if open { 16.0 } else { 76.0 },
                    &mut rng,
                );
            }
        }
    }
    let n = tape.audio.len();
    let mut out = Vec::with_capacity(2 * n);
    for (i, frame) in tape.audio.into_iter().enumerate() {
        let fade = ((n - i) as f32 / (SR * 2.7)).min(1.0);
        out.extend(frame.map(|x| 0.60 * (1.48 * x).tanh() * fade));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upper_voices_move_by_at_most_a_third() {
        for bar in 0..4 {
            for (a, b) in chord(bar).1.into_iter().zip(chord(bar + 1).1) {
                assert!(a.abs_diff(b) <= 4);
            }
        }
    }

    #[test]
    fn bounded_stereo_with_audible_drop_and_quiet_exit() {
        let audio = song(7);
        assert_eq!(audio, song(7));
        assert!(audio.len().is_multiple_of(2));
        assert!(audio.iter().all(|x| x.abs() <= 0.7));
        let bar = audio.len() / 24;
        let energy = |xs: &[f32]| xs.iter().map(|x| x * x).sum::<f32>() / xs.len() as f32;
        let drop = energy(&audio[4 * bar..8 * bar]);
        assert!(drop > 0.01 && drop > 2.0 * energy(&audio[..2 * bar]));
        assert!(energy(&audio[23 * bar..]) < 0.01 * drop);
    }
}
