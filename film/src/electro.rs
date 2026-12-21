//! The machine score: minimal techno, 4/4, made from audio/dsp's parts.
//! A kick on every beat, an off-beat bass, a sixteenth-note arpeggio, hats,
//! a clap, a pad, and the machine's own sounds: struck metal (an FM bell
//! with an inharmonic partial) on the off-beats and a hiss of steam. Each
//! shot of the film sets how hard it drives (its mood), and the last bar
//! before every cut rises into it.

use dsp::{Biquad, Cymbal, Drum, DrumTone, Kick, Osc, Part, Reverb, SR, Svf, Wave, White, hz};

use cratesynth::score::Mood;

/// How hard a mood drives the machine, 0..1.
fn energy(m: Mood) -> f32 {
    match m {
        Mood::Lament => 0.1,
        Mood::Dawn | Mood::Clock => 0.25,
        Mood::Elegy | Mood::Morning => 0.45,
        Mood::Requiem => 0.55,
        Mood::March => 0.75,
        Mood::Battle | Mood::Triumph => 1.0,
    }
}

/// A minor, i - VI - III - VII: A F C G, roots as MIDI notes.
const ROOTS: [f32; 4] = [45.0, 41.0, 48.0, 43.0];
/// The arpeggio's steps over the chord (semitones above its root).
const ARP: [f32; 16] = [0.0, 12.0, 7.0, 15.0, 12.0, 19.0, 15.0, 24.0, 0.0, 7.0, 12.0, 15.0, 19.0, 24.0, 19.0, 15.0];

fn at<const N: usize>(a: &[f32; N], i: usize) -> f32 {
    a.get(i % N).copied().unwrap_or(0.0)
}

pub struct Electro {
    bpm: f32,
    /// Each shot's bars and energy, in order.
    plan: Vec<(u32, f32)>,
    sample: u64,
    last_step: i64,
    kick: Kick,
    clap: Drum,
    hat: Cymbal,
    open: Cymbal,
    bass: Osc,
    bass_f: Svf,
    bass_env: f32,
    arp: Osc,
    arp_f: Svf,
    arp_env: f32,
    pad: [Osc; 4],
    pad_f: Svf,
    bell_c: Osc,
    bell_m: Osc,
    bell_env: f32,
    bell_hz: f32,
    bass_hz: f32,
    arp_hz: f32,
    pad_hz: [f32; 4],
    steam: White,
    steam_f: Biquad,
    steam_env: f32,
    riser: White,
    riser_f: Svf,
    reverb: Reverb,
    rng: u32,
}

impl Electro {
    pub fn new(bpm: f32, plan: Vec<(u32, f32)>) -> Electro {
        Electro {
            bpm,
            plan,
            sample: 0,
            last_step: -1,
            kick: Kick::new(SR, 7),
            clap: Drum::new(SR, 8, DrumTone::SNARE),
            hat: Cymbal::hat(SR, 9),
            open: Cymbal::ride(SR, 10),
            bass: Osc::new(SR, Wave::Saw),
            bass_f: Svf::new(SR, 200.0, 1.5),
            bass_env: 0.0,
            arp: Osc::new(SR, Wave::Pulse(0.35)),
            arp_f: Svf::new(SR, 1500.0, 2.0),
            arp_env: 0.0,
            pad: [0.0, 0.25, 0.5, 0.75].map(|p| Osc::new(SR, Wave::Saw).at(p)),
            pad_f: Svf::new(SR, 800.0, 0.7),
            bell_c: Osc::new(SR, Wave::Sine),
            bell_m: Osc::new(SR, Wave::Sine),
            bell_env: 0.0,
            bell_hz: hz(81.0),
            bass_hz: hz(ROOTS[0] - 12.0),
            arp_hz: hz(ROOTS[0] + 12.0),
            pad_hz: [0.0, 3.0, 7.0, 10.0].map(|iv| hz(ROOTS[0] + 12.0 + iv)),
            steam: White::new(12),
            steam_f: Biquad::highpass(SR, 3000.0, 0.7),
            steam_env: 0.0,
            riser: White::new(13),
            riser_f: Svf::new(SR, 400.0, 3.0),
            reverb: Reverb::with_room(SR, 2.0, 1.3),
            rng: 0x1234_5678,
        }
    }

    pub fn from_moods(bpm: f32, plan: &[(u32, Mood)]) -> Electro {
        Electro::new(bpm, plan.iter().map(|&(b, m)| (b, energy(m))).collect())
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / 16_777_216.0
    }

    /// The shot playing in `bar`: its energy, the bar within it and its length.
    fn shot(&self, bar: u32) -> (f32, u32, u32) {
        let mut start = 0;
        for &(bars, e) in &self.plan {
            if bar < start + bars {
                return (e, bar - start, bars);
            }
            start += bars;
        }
        (0.0, 0, 1)
    }

    fn total_bars(&self) -> u32 {
        self.plan.iter().map(|p| p.0).sum()
    }

    fn next(&mut self) -> (f32, f32) {
        let t = self.sample as f32 / SR;
        self.sample += 1;
        let beats = t * self.bpm / 60.0;
        let bar = (beats / 4.0) as u32;
        if bar >= self.total_bars() {
            // The machine has stopped: let the room ring out.
            let (l, r) = self.reverb.run_mono(0.0);
            return (l, r);
        }
        let (e, in_shot, len) = self.shot(bar);
        let last_bar = in_shot + 1 == len;
        let step = (beats * 4.0).floor() as i64;
        let s16 = step.rem_euclid(16) as usize;
        let chord = at(&ROOTS, (bar / 2) as usize);
        if step != self.last_step {
            self.last_step = step;
            if s16.is_multiple_of(4) && e > 0.2 && !(last_bar && s16 >= 12 && e < 0.9) {
                self.kick.hit(0.9);
            }
            if (s16 == 4 || s16 == 12) && e > 0.5 {
                self.clap.hit(0.5);
            }
            if s16 % 2 == 1 && e > 0.35 {
                let v = 0.12 + 0.1 * self.rand();
                self.hat.hit(v);
            }
            if s16 % 4 == 2 && e > 0.7 {
                self.open.hit(0.18);
            }
            if s16 % 4 == 2 && e > 0.15 {
                self.bass_env = 1.0;
            }
            if e > 0.4 {
                self.arp_env = 1.0;
            }
            // The machine itself: struck metal on the off-beats, steam on the four.
            if (s16 == 6 || s16 == 14 || (s16 == 11 && e > 0.8)) && e > 0.1 {
                self.bell_env = 0.7 + 0.3 * self.rand();
                self.bell_hz = hz(chord + 36.0 + at(&[0.0, 7.0, 12.0, 3.0], (self.rand() * 4.0) as usize % 4));
            }
            if s16 == 12 && e > 0.3 {
                self.steam_env = 1.0;
            }
            self.bass_hz = hz(chord - 12.0);
            self.arp_hz = hz(chord + 12.0 + at(&ARP, s16));
            self.pad_hz = [0.0, 3.0, 7.0, 10.0].map(|iv| hz(chord + 12.0 + iv));
        }
        let k = 1.0 / SR;
        self.bass_env *= 1.0 - k * 9.0;
        self.arp_env *= 1.0 - k * 14.0;
        self.bell_env *= 1.0 - k * 3.0;
        self.steam_env *= 1.0 - k * 6.0;

        let bass_cut = 120.0 + 1800.0 * self.bass_env * self.bass_env * (0.4 + 0.6 * e);
        let bass = self.bass_f.tick(bass_cut, 2.2, self.bass.next(self.bass_hz)).low * self.bass_env * 0.35;

        let arp_cut = 600.0 + 3000.0 * self.arp_env * e + 600.0 * (t * 0.3).sin();
        let arp = self.arp_f.tick(arp_cut, 2.5, self.arp.next(self.arp_hz)).low * self.arp_env * 0.09 * (e - 0.3).max(0.0) * 1.4;

        let mut pad = 0.0;
        for (i, (o, &f)) in self.pad.iter_mut().zip(&self.pad_hz).enumerate() {
            pad += o.next(f * (1.0 + 0.002 * i as f32));
        }
        let pad = self.pad_f.tick(500.0 + 1200.0 * e, 0.7, pad).low * 0.04;

        // FM bell: a carrier with an inharmonic modulator, like struck steel.
        let m = self.bell_m.next(self.bell_hz * 3.53) * 4.0 * self.bell_env;
        let bell = self.bell_c.next(self.bell_hz * (1.0 + m * 0.02)) * self.bell_env * 0.08;

        let steam = self.steam_f.run(self.steam.sample()) * self.steam_env * self.steam_env * 0.06;

        // A filtered noise rising through the last bar before every cut.
        let rise = if last_bar { ((beats / 4.0).fract()).powi(2) } else { 0.0 };
        let riser = self.riser_f.tick(300.0 + 6000.0 * rise, 3.0, self.riser.sample()).band * rise * 0.12 * e;

        let drums = self.kick.run() * 0.55 + self.clap.run() * 0.25 + self.hat.run() * 0.18 + self.open.run() * 0.1;
        let (rl, rr) = self.reverb.run_mono(bell + pad * 0.5 + arp * 0.4 + riser * 0.3);
        let dry = drums + bass + arp + pad + bell * 0.6 + steam + riser;
        let start = (t * 0.5).min(1.0);
        (synth::play::soft((dry + rl * 0.35) * start), synth::play::soft((dry + rr * 0.35) * start))
    }
}

impl synth::play::Render for Electro {
    fn render(&mut self, out: &mut [f32]) {
        for [a, b] in out.as_chunks_mut::<2>().0 {
            let (l, r) = self.next();
            *a = l;
            *b = r;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machine_plays_loud_finite_and_stops() {
        let mut e = Electro::new(125.0, vec![(2, 0.25), (2, 1.0)]);
        let mut buf = vec![0.0f32; 2 * 4410];
        let mut peaks = vec![];
        // 4 bars at 125 bpm is 7.68 s; render 9 s.
        for _ in 0..90 {
            synth::play::Render::render(&mut e, &mut buf);
            assert!(buf.iter().all(|s| s.is_finite()));
            peaks.push(buf.iter().fold(0.0f32, |m, s| m.max(s.abs())));
        }
        let quiet = peaks.iter().take(38).fold(0.0f32, |m, p| m.max(*p));
        let loud = peaks.iter().skip(40).take(36).fold(0.0f32, |m, p| m.max(*p));
        eprintln!("intro {quiet:.3} full {loud:.3}");
        assert!(quiet > 0.05 && loud > quiet && loud <= 1.0);
    }
}
