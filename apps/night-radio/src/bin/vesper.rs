//! Vesper — the bells are underwater, the congregation is on tape.
use synth::play::SR;
use seed::Rng;
use std::f32::consts::TAU;

fn main() -> Result<(), String> {
    night_radio::run("vesper", song)
}

fn sin(cycles: f32) -> f32 {
    (TAU * cycles).sin()
}

fn ratio(semitones: i32) -> f32 {
    2.0_f32.powf(semitones as f32 / 12.0)
}

fn ramp(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

#[derive(Clone, Default)]
struct Frame {
    nave: [f32; 2],
    bass: f32,
    drums: f32,
    duck: f32,
}

impl Frame {
    fn send(&mut self, x: f32, pan: f32) {
        let [l, r] = &mut self.nave;
        *l += x * (1.0 - pan);
        *r += x * (1.0 + pan);
    }
}

fn paint(track: &mut [Frame], at: f32, len: f32, mut voice: impl FnMut(&mut Frame, f32)) {
    for (i, frame) in track
        .iter_mut()
        .skip((at * SR) as usize)
        .take((len * SR) as usize)
        .enumerate()
    {
        voice(frame, i as f32 / SR);
    }
}

// Keep the choir in one register while the floor moves under it.
fn harmony(bar: usize, minor_turn: bool) -> (i32, [i32; 3]) {
    match bar {
        0 | 6 | 12 | 13 => (0, [7, 12, 15]),
        1 | 5 | 7 | 11 => (-2, [5, 10, 14]),
        3 | 9 => (-4, [8, 12, 15]),
        4 | 10 if minor_turn => (3, [7, 10, 15]),
        4 | 10 => (1, [8, 13, 17]),
        _ => (0, [7, 12, 15]),
    }
}

fn choir(track: &mut [Frame], at: f32, beat: f32, hz: f32, pan: f32, spread: f32) {
    let len = 5.2 * beat;
    paint(track, at, len, |frame, t| {
        let env = ramp(t / 0.48) * ramp((len - t) / (1.5 * beat));
        let phase = hz * t + 0.047 * sin(t * 0.81 + pan);
        for side in [-1.0, 1.0] {
            let p = phase + side * (0.15 + spread * t);
            let wave = sin(p) + 0.44 * sin(2.0 * p) + 0.26 * sin(3.0 * p) + 0.14 * sin(5.0 * p);
            frame.send(0.044 * env * wave, pan + side * 0.42);
        }
    });
}

// A syllable with a glassy attack. Run backwards, the same attack
// becomes a breath sucked into the next downbeat.
fn bell(track: &mut [Frame], at: f32, len: f32, hz: f32, pan: f32, reverse: bool) {
    paint(track, at, len, |frame, time| {
        let t = if reverse { len - time } else { time };
        let env = ramp(t / 0.018) * (-3.4 * t / len).exp() * ramp((len - t) / 0.09);
        let p = hz * t + 0.16 * (-21.0 * t).exp() + 0.038 * sin(4.7 * t);
        let vowel = sin(p + (0.09 + 0.3 * env) * sin(2.0 * p));
        let glass = sin(2.012 * p + 0.14 * sin(3.51 * p));
        frame.send(0.18 * env * (vowel + 0.45 * glass), pan);
    });
}

fn kick(track: &mut [Frame], at: f32, hz: f32, weight: f32) {
    paint(track, at, 0.62, |frame, t| {
        let phase = hz * t + 2.45 * (1.0 - (-47.0 * t).exp());
        let click = 0.32 * sin(1360.0 * t) * (-400.0 * t).exp();
        frame.drums += weight * (0.83 * sin(phase) * (-10.0 * t).exp() + click);
        frame.duck = frame.duck.max(weight * (-7.5 * t).exp());
    });
}

fn clap(track: &mut [Frame], at: f32, rng: &mut Rng) {
    let mut low = 0.0;
    let mut high = 0.0;
    paint(track, at, 0.62, |frame, t| {
        let white = rng.bipolar();
        low += 0.13 * (white - low);
        high += 0.59 * (white - high);
        let flam = if t < 0.036 { t % 0.012 } else { t - 0.036 };
        let crack = (high - low) * ((-165.0 * flam).exp() + 0.57 * (-10.0 * t).exp());
        frame.drums += 0.52 * crack + 0.22 * sin(185.0 * t) * (-24.0 * t).exp();
        frame.send(0.16 * crack, -0.25);
    });
}

fn hats(track: &mut [Frame], start: f32, beat: f32, full: bool, rng: &mut Rng) {
    for step in 0..16 {
        let accent = step % 4 == 2;
        if !accent && !rng.chance(if full { 0.63 } else { 0.19 }) {
            continue;
        }
        let swing = if step % 2 == 1 { 0.036 } else { 0.0 };
        let at = start + beat * (step as f32 * 0.25 + swing);
        let decay = if accent { 23.0 } else { 88.0 };
        let pan = rng.range(-0.65, 0.65);
        let mut last = 0.0;
        paint(track, at, 0.29, |frame, t| {
            let noise = rng.bipolar();
            frame.send(0.069 * (noise - last) * (-decay * t).exp(), pan);
            last = noise;
        });
    }
}

fn song(seed: u64) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    let beat = 60.0 / rng.range(74.0, 82.0);
    let tonic = 41.20 * ratio(rng.below(5) as i32);
    let minor_turn = rng.chance(0.5);
    let answer = rng.chance(0.5);
    let mut track = vec![Frame::default(); ((56.0 * beat + 2.4) * SR) as usize];
    for bar in 0..14 {
        let at = bar as f32 * beat * 4.0;
        let (root, notes) = harmony(bar, minor_turn);
        let [low, mid, top] = notes;
        let pulse = matches!(bar, 2..=5 | 8..=11);
        let full = matches!(bar, 8..=11);
        for (n, pan) in [(low, -0.36), (mid, 0.32), (top, 0.0)] {
            choir(
                &mut track,
                at,
                beat,
                tonic * ratio(n + 12),
                pan,
                rng.range(0.32, 0.92),
            );
        }
        let calls = if bar % 2 == 0 {
            [
                (0.0, top),
                (1.75, mid),
                (2.5, if answer { low } else { top }),
            ]
        } else {
            [(0.5, mid), (1.0, low), (2.75, low - 5)]
        };
        for (pos, note) in calls {
            if (bar == 0 || bar >= 12) && pos > 0.0 {
                continue;
            }
            let pan = rng.range(-0.39, 0.39);
            bell(
                &mut track,
                at + pos * beat,
                1.72 * beat,
                tonic * ratio(note + 24),
                pan,
                false,
            );
        }
        if bar % 2 == 1 && bar < 12 {
            bell(
                &mut track,
                at + 2.0 * beat,
                2.0 * beat,
                tonic * ratio(31),
                0.47,
                true,
            );
        }
        if !pulse {
            continue;
        }
        let hz = tonic * ratio(root);
        let len = beat * if bar == 5 || bar == 11 { 3.0 } else { 4.0 };
        paint(&mut track, at, len, |frame, t| {
            let env = ramp(t / 0.035) * ramp((len - t) / 0.13);
            let p = hz * t;
            let snarl = sin(p * 2.0) + sin(p * 3.007);
            let depth = if full { 0.52 } else { 0.22 };
            frame.bass = 0.39 * env * (1.6 * sin(p) + depth * snarl).tanh();
        });
        kick(&mut track, at, tonic, 1.0);
        kick(
            &mut track,
            at + beat * if bar % 2 == 0 { 2.0 } else { 1.75 },
            tonic,
            0.94,
        );
        if full || rng.chance(0.45) {
            kick(&mut track, at + 2.75 * beat, tonic, 0.73);
        }
        for pos in [1.0, 3.0] {
            clap(&mut track, at + pos * beat + 0.016, &mut rng);
        }
        hats(&mut track, at, beat, full, &mut rng);
    }
    mix(track, beat)
}

fn mix(track: Vec<Frame>, beat: f32) -> Vec<f32> {
    let frames = track.len();
    let mut stereo = Vec::with_capacity(2 * frames);
    let mut delay = vec![[0.0, 0.0]; (0.75 * beat * SR) as usize];
    let mut damped = [0.0, 0.0];
    let period = delay.len();
    for (i, f) in track.into_iter().enumerate() {
        let fade = ramp(i as f32 / (0.12 * SR)) * ramp((frames - i) as f32 / (2.7 * SR));
        let Some(tap) = delay.get_mut(i % period) else {
            continue;
        };
        for ((dry, wet), echo) in f.nave.into_iter().zip(&mut damped).zip(tap.iter()) {
            *wet += 0.21 * (*echo - *wet);
            let air = (dry + 0.39 * *wet) * (1.0 - 0.77 * f.duck);
            let x = air + f.drums + f.bass * (1.0 - 0.97 * f.duck);
            stereo.push(0.67 * fade * (1.35 * x).tanh());
        }
        let [l, r] = f.nave;
        let [a, b] = damped;
        *tap = [r + 0.57 * b, l + 0.57 * a];
    }
    stereo
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_render_has_headroom_and_a_quiet_tail() {
        let audio = song(0);
        assert_eq!(audio, song(0));
        let second = 2 * SR as usize;
        assert!((30 * second..=55 * second).contains(&audio.len()));
        assert!(audio.len().is_multiple_of(2));
        assert!(audio.iter().all(|x| x.abs() <= 0.7));
        let energy = |s: &[f32]| s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32;
        let mean = energy(&audio);
        assert!(mean > 0.001);
        let (_, tail) = audio.split_at(audio.len() - second);
        assert!(energy(tail) < mean * 0.1);
    }

    #[test]
    fn choir_stays_close_and_resolves_to_tonic() {
        for turn in [false, true] {
            for bar in 1..14 {
                let prior = harmony(bar - 1, turn).1;
                for (a, b) in prior.into_iter().zip(harmony(bar, turn).1) {
                    assert!((a - b).abs() <= 4);
                }
            }
            assert_eq!(harmony(0, turn), harmony(13, turn));
        }
    }
}
