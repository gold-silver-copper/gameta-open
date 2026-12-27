//! Scratch (never merged): the film's cathedral organ, 20 s, through the old
//! turning speaker and the new.
use dsp::filter::OnePole;
use dsp::osc::sin_turns;
use dsp::part::Part;
use dsp::ring::Ring;
use dsp::{Organ, Press, Registration, SR, Speaker, hz};
use std::io::Write;

const RATE: u32 = SR as u32;

fn wav(name: &str, x: &[f32]) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(name).unwrap());
    let n = (x.len() * 3) as u32;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + n).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&RATE.to_le_bytes()).unwrap();
    f.write_all(&(RATE * 6).to_le_bytes()).unwrap();
    f.write_all(&6u16.to_le_bytes()).unwrap();
    f.write_all(&24u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&n.to_le_bytes()).unwrap();
    for s in x {
        let v = (s.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
        f.write_all(v.to_le_bytes().get(..3).unwrap()).unwrap();
    }
}

/// Rotary speaker (Leslie): split horn and drum spinning past stereo mics.
#[derive(Clone, Debug)]
pub struct Rotary {
    rate: f32,
    split: OnePole,
    horn: Ring<f32>,
    drum: Ring<f32>,
    angles: [f32; 2],
    speeds: [f32; 2],
    pub fast: bool,
}

impl Rotary {
    pub fn new(rate: f32) -> Rotary {
        let rate = dsp::rate(rate);
        Rotary {
            rate,
            split: OnePole::new(rate, 800.0),
            horn: Ring::new((rate * 0.004) as usize + 4),
            drum: Ring::new((rate * 0.006) as usize + 4),
            angles: [0.0, 0.3],
            speeds: [0.8, 0.7],
            fast: false,
        }
    }

    /// One mono sample in, stereo mics out.
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let low = self.split.run(x);
        let high = x - low;
        self.horn.push(high);
        self.drum.push(low);
        let targets = if self.fast { [6.8, 5.9] } else { [0.8, 0.7] };
        let glide = [1.0 / self.rate, 0.25 / self.rate];
        let (mut l, mut r) = (0.0, 0.0);
        for k in 0..2 {
            let (Some(a), Some(s), Some(t), Some(g)) = (
                self.angles.get_mut(k),
                self.speeds.get_mut(k),
                targets.get(k),
                glide.get(k),
            ) else {
                continue;
            };
            *s += (t - *s) * g * 3.0;
            *a = (*a + *s / self.rate).fract();
            let (line, depth, swing) = if k == 0 {
                (&self.horn, self.rate * 0.0012, 0.4)
            } else {
                (&self.drum, self.rate * 0.0018, 0.2)
            };
            for (side, offset) in [(0, 0.0f32), (1, 0.25)] {
                let turn = sin_turns(*a + offset);
                let y = line.read(depth * (1.2 + turn)) * (1.0 - swing * 0.5 * (1.0 + turn));
                if side == 0 {
                    l += y;
                } else {
                    r += y;
                }
            }
        }
        (l, r)
    }
}

fn main() {
    let theme = [
        0.0, 7.0, 12.0, 10.0, 7.0, 3.0, 5.0, 7.0, 0.0, 7.0, 12.0, 15.0, 14.0, 10.0, 12.0,
    ];
    let root = 45.0;
    let note = (4.0 / 3.0 * SR) as usize;
    let mut pedal = Organ::new(SR, Registration::PEDAL);
    let mut manual: [Organ; 3] = std::array::from_fn(|_| Organ::new(SR, Registration::PADS));
    let mut melody = Organ::new(SR, Registration::ORGAN);
    pedal.play(Press::Note, hz(root - 12.0), u64::MAX / 2);
    let (mut old, mut new) = (Rotary::new(SR), Speaker::new(SR, 1.4));
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for i in 0..(20.0 * SR) as usize {
        for (k, (o, up)) in manual.iter_mut().zip([7.0, 12.0, 19.0]).enumerate() {
            if i == k * note {
                o.play(Press::Note, hz(root + 12.0 + up), u64::MAX / 2);
            }
        }
        if i % note == 0 {
            let n = theme[(i / note) % theme.len()];
            melody.play(
                Press::Note,
                hz(root + 12.0 + n),
                (note as f32 * 0.95) as u64,
            );
        }
        let held: f32 = manual.iter_mut().map(|o| 0.45 * o.run()).sum();
        let s = 0.22 * (pedal.run() * 0.7 + held + 0.6 * melody.run());
        let fast = (7.0..15.0).contains(&(i as f32 / SR));
        old.fast = fast;
        new.spin = f32::from(fast);
        a.extend(<[f32; 2]>::from(old.run(s)));
        b.extend(<[f32; 2]>::from(new.run(s)));
    }
    for (name, x) in [("cathedral-1-before.wav", a), ("cathedral-2-after.wav", b)] {
        let loud = dsp::measure::loudness(&x, SR);
        let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        println!("CATHEDRAL {name}: {loud:.2} LUFS, peak {peak:.4}");
        let up = 10f32.powf((-20.0 - loud) / 20.0);
        wav(name, &x.iter().map(|v| v * up).collect::<Vec<_>>());
    }
}
