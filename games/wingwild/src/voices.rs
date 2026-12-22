//! One spatial channel per cue. The world supplies the performers and timing;
//! the audio clock only articulates the syllables within each event.
use super::Ears;
use glam::Vec3;
use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Raven,
    Martin,
    Starling,
    WingRush,
    Hoof,
    Splash,
    Goose,
    Frog,
    Marmot,
    Song,
    Answer,
    Insects,
}

use Cue::*;

const CHANNELS: [Cue; 12] = [
    Raven, Martin, Starling, WingRush, Hoof, Splash, Goose, Frog, Marmot, Song, Answer, Insects,
];

impl Cue {
    // Radius (m), close gain and phrase duration (s); zero duration is a bed.
    fn profile(self) -> (f32, f32, f32) {
        match self {
            Raven => (260., 0.088, 0.54),
            Martin => (115., 0.043, 0.23),
            Starling => (160., 0.051, 0.41),
            WingRush => (125., 0.135, 0.),
            Hoof => (65., 0.105, 0.13),
            Splash => (90., 0.145, 0.36),
            Goose => (360., 0.085, 0.47),
            Frog => (90., 0.062, 0.43),
            Marmot => (220., 0.051, 0.61),
            Song => (140., 0.044, 0.54),
            Answer => (140., 0.041, 0.45),
            Insects => (42., 0.017, 0.),
        }
    }

    fn level(self, delta: Vec3, strength: f32) -> f32 {
        let (radius, _, _) = self.profile();
        let r2 = delta.length_squared() / (radius * radius);
        if !strength.is_finite() || !(0. ..1.).contains(&r2) {
            return 0.;
        }
        strength.clamp(0., 1.) * (1. - r2).powi(2) / (1. + 7. * r2)
    }
}

#[derive(Default)]
struct Channel {
    // Only the game thread touches the last event's origin. Reproject it even
    // on empty frames so a head turn during a whistle moves the far ear.
    origin: [AtomicU32; 4],
    // One coherent callback read: 24-bit serial, 8-bit proximity clarity,
    // 16-bit unsigned level, 16-bit signed pan. New events coalesce.
    target: AtomicU64,
}

#[derive(Clone, Default)]
pub(super) struct Field(Arc<[Channel; CHANNELS.len()]>);

impl Field {
    pub(super) fn submit(
        &self,
        ear: Vec3,
        right: Vec3,
        cues: impl IntoIterator<Item = (Cue, Vec3, f32)>,
    ) {
        let mut best = [(0., Vec3::ZERO, 0.); CHANNELS.len()];
        let right = right.normalize_or_zero();
        for (kind, pos, strength) in cues {
            let level = kind.level(pos - ear, strength);
            if let Some(slot) = best.get_mut(kind as usize)
                && level > slot.0
            {
                *slot = (level, pos, strength);
            }
        }
        for ((channel, kind), (mut level, mut pos, strength)) in
            self.0.iter().zip(CHANNELS).zip(best)
        {
            let mut serial = (channel.target.load(Relaxed) >> 40) as u32;
            let (radius, _, duration) = kind.profile();
            if duration > 0. {
                if level > 0. {
                    serial = serial.wrapping_add(1) & 0x00FF_FFFF;
                    for (v, x) in channel.origin.iter().zip([pos.x, pos.y, pos.z, strength]) {
                        v.store(x.to_bits(), Relaxed);
                    }
                } else {
                    let [x, y, z, s] = channel
                        .origin
                        .each_ref()
                        .map(|v| f32::from_bits(v.load(Relaxed)));
                    pos = Vec3::new(x, y, z);
                    level = kind.level(pos - ear, s);
                }
            }
            let d = pos - ear;
            let r2 = (d.length_squared() / (radius * radius)).clamp(0., 1.);
            let clarity = ((1. - r2) * 255.) as u8;
            let pan = (d.dot(right) / d.length().max(0.5)).clamp(-1., 1.);
            let side = (pan * 32767.) as i16 as u16;
            let gain = (level * 65535.) as u16;
            let word = (u64::from(serial) << 40)
                | (u64::from(clarity) << 32)
                | (u64::from(gain) << 16)
                | u64::from(side);
            channel.target.store(word, Relaxed);
        }
    }
}

#[derive(Default)]
pub(super) struct Bank([Voice; CHANNELS.len()]);

impl Bank {
    pub(super) fn listen(&mut self, field: &Field, paused: bool) -> bool {
        let mut live = false;
        for ((voice, channel), kind) in self.0.iter_mut().zip(field.0.iter()).zip(CHANNELS) {
            let word = channel.target.load(Relaxed);
            let serial = (word >> 40) as u32;
            let clarity = (word >> 32) as u8 as f32 / 255.;
            let level = (word >> 16) as u16 as f32 / 65535.;
            let pan = word as i16 as f32 / 32767.;
            let (_, gain, duration) = kind.profile();
            let onset = serial != voice.serial;
            voice.serial = serial;
            if !paused && (onset || duration == 0. && level > 0.) {
                if !voice.live {
                    voice.pan = pan;
                    voice.clarity = clarity;
                } else if onset {
                    // Fade out the interrupted syllable before the next attack.
                    voice.restart = true;
                }
                voice.live = true;
            }
            if voice.live {
                voice.target = if paused { 0. } else { gain * level };
                if level > 0. {
                    voice.side = pan;
                    voice.target_clarity = clarity;
                }
                live = true;
            }
        }
        live
    }

    pub(super) fn sample(&mut self, a: f32, b: f32) -> (f32, f32) {
        let mut sum = (0., 0.);
        for (voice, kind) in self.0.iter_mut().zip(CHANNELS) {
            if voice.live {
                let noise = if kind as usize & 1 == 0 { a } else { b };
                let (l, r) = voice.sample(kind, noise);
                sum.0 += l;
                sum.1 += r;
            }
        }
        sum
    }

    pub(super) fn silence(&mut self) {
        for voice in &mut self.0 {
            voice.stop();
        }
    }
}

#[derive(Default)]
struct Voice {
    serial: u32,
    live: bool,
    restart: bool,
    time: f32,
    target: f32,
    side: f32,
    gain: f32,
    pan: f32,
    clarity: f32,
    target_clarity: f32,
    phase: f32,
    register: f32,
    body: f32,
    f_lp: f32,
    f_bp: f32,
    air_lp: f32,
    ears: Ears,
}

impl Voice {
    fn stop(&mut self) {
        *self = Self {
            serial: self.serial,
            ..Self::default()
        };
    }

    fn formant(&mut self, x: f32, hz: f32, damp: f32) -> f32 {
        let f = (TAU * hz / synth::play::SR).clamp(0.004, 0.72);
        let q = damp.clamp(0.20, 1.6);
        let hp = x - self.f_lp - q * self.f_bp;
        self.f_bp = (self.f_bp + f * hp).clamp(-3.5, 3.5);
        self.f_lp = (self.f_lp + f * self.f_bp).clamp(-3.5, 3.5);
        self.f_bp * q
    }

    fn sample(&mut self, kind: Cue, noise: f32) -> (f32, f32) {
        let (_, peak, duration) = kind.profile();
        if self.restart {
            // At most 4 ms even at full level. The new onset uses the normal gain ramp.
            self.gain = (self.gain - peak * 250. / synth::play::SR).max(0.);
            if self.gain == 0. || self.time >= duration {
                self.restart = false;
                self.gain = 0.;
                self.time = 0.;
            }
        }
        let t = self.time;
        if t == 0. {
            // Hold a slight inflection for the phrase, sampling the existing
            // air noise once rather than advancing any random stream.
            self.register = 1. + 0.042 * noise;
        }
        self.time += 1. / synth::play::SR;
        if duration == 0. {
            // Bed modulation rates have an integer number of cycles in 4 s.
            if self.time >= 4. {
                self.time -= 4.;
            }
        } else if t >= duration {
            self.stop();
            return (0., 0.);
        }
        let slew = if duration == 0. { 38. } else { 520. };
        if !self.restart {
            self.gain += (slew / synth::play::SR) * (self.target - self.gain);
        }
        if self.target == 0. && self.gain < 0.000001 {
            self.stop();
            return (0., 0.);
        }
        self.pan += 0.002 * (self.side - self.pan);
        self.clarity += 0.002 * (self.target_clarity - self.clarity);
        self.body += 0.092 * (noise - self.body);
        let u = if duration > 0. { t / duration } else { 0. };
        let tail = 1. - u;
        let vibrato = |hz: f32| (TAU * hz * t).sin();
        let pulse = |x: f32| (x * 10.).min(1.) * (1. - x * x);
        let reg = self.register;
        let x = match kind {
            Raven => {
                let rasp = vibrato(32.);
                let hz = 172. + 114. * tail + 22. * rasp + 65. * self.body;
                self.phase = (self.phase + reg * hz / synth::play::SR).fract();
                let p = TAU * self.phase;
                let throat = 0.44 * p.sin()
                    + 0.30 * (2. * p).sin()
                    + 0.26 * (3. * p).sin()
                    + 0.16 * (5. * p).sin();
                let src = (0.70 + 0.30 * rasp) * throat + 0.42 * self.body;
                let shaped = self.formant(src, 640. + 190. * tail, 0.42);
                pulse(u) * (0.48 * src + 0.62 * shaped)
            }
            Martin => {
                let s = (2. * u).fract();
                let hz = 3050. + 1020. * s - 1180. * u + 125. * vibrato(42.);
                self.phase = (self.phase + reg * hz / synth::play::SR).fract();
                let p = TAU * self.phase;
                pulse(s) * (0.80 * p.sin() + 0.16 * (2. * p).sin() + 0.05 * (noise - self.body))
            }
            Starling => {
                let note = 5. * u;
                let s = note.fract();
                let idx = note.floor() as i32;
                let hz = 1480. + 860. * s + 520. * vibrato(10.5);
                self.phase = (self.phase + reg * hz / synth::play::SR).fract();
                let p = TAU * self.phase;
                let src = if idx & 1 == 0 {
                    0.62 * p.sin() + 0.26 * (2. * p).sin() + 0.16 * noise
                } else {
                    0.38 * p.sin() + 0.46 * (noise - self.body)
                };
                let shaped = self.formant(src, 2250. + 550. * s, 0.50);
                pulse(s) * (0.55 * src + 0.45 * shaped)
            }
            WingRush => {
                let beat = 0.66 + 0.20 * vibrato(8.25) + 0.14 * vibrato(11.5);
                let whoosh = self.formant(self.body, 360. + 120. * beat, 0.72);
                beat * (0.95 * self.body + 0.55 * whoosh + 0.11 * noise)
            }
            Hoof => {
                let hz = 88. + 162. * tail.powi(5);
                self.phase = (self.phase + reg * hz / synth::play::SR).fract();
                let p = TAU * self.phase;
                let click = tail.powi(10) * 0.46 * (noise - self.body);
                tail.powi(3) * (0.68 * p.sin() + 0.92 * self.body) + click
            }
            Splash => {
                let s = (4. * u).fract();
                let hz = 460. + 1220. * s + 360. * u;
                self.phase = (self.phase + reg * hz / synth::play::SR).fract();
                let p = TAU * self.phase;
                let bubble = self.formant(pulse(s) * p.sin() + 0.35 * noise, 920. + 640. * s, 0.32);
                tail * tail * (0.58 * self.body + 0.40 * noise + 0.36 * bubble)
            }
            Goose => {
                // Brassy nasal honk with pitch break into a resonant 920 Hz formant.
                let hz = 328. + 116. * (u * 5.5).min(1.) - 132. * u + 14. * vibrato(12.);
                self.phase = (self.phase + reg * hz / synth::play::SR).fract();
                let p = TAU * self.phase;
                let src = 0.30 * p.sin() + 0.42 * (2. * p).sin() + 0.28 * (3. * p).sin();
                let nasal = self.formant(src, 910. + 180. * (1. - u), 0.36);
                pulse(u) * (0.42 * src + 0.68 * nasal)
            }
            Frog => {
                let trill = 0.58 + 0.42 * vibrato(23.);
                let hz = 242. + 98. * tail + 48. * trill;
                self.phase = (self.phase + reg * hz / synth::play::SR).fract();
                let p = TAU * self.phase;
                let src = 0.40 * p.sin() + 0.32 * (2. * p).sin() + 0.42 * (4. * p).sin();
                let sac = self.formant(src, 740. + 140. * trill, 0.34);
                pulse(u) * trill * (0.44 * src + 0.62 * sac)
            }
            Marmot => {
                let hz = 2520. + 420. * (u * 9.).min(1.) - 860. * u * u + 28. * vibrato(16.);
                self.phase = (self.phase + reg * hz / synth::play::SR).fract();
                let p = TAU * self.phase;
                let breath = (1. - (u * 6.).min(1.)) * 0.22 * (noise - self.body);
                pulse(u) * (0.86 * p.sin() + 0.10 * (2. * p).sin() + breath)
            }
            Song | Answer => {
                // Phrase contour varies subtly per event via `self.register`.
                let arch = reg > 1.012;
                let note = if kind == Song { 3. * u } else { 2. * u };
                let s = note.fract();
                let step_hz = 330. * note.floor() + 560. * s;
                let hz = if kind == Song {
                    if arch {
                        2360. + 480. * (1. - (2. * u - 1.).abs()) + 290. * s
                    } else {
                        1930. + step_hz
                    }
                } else {
                    2990. - step_hz
                };
                self.phase = (self.phase + reg * (hz + 66. * vibrato(24.)) / synth::play::SR).fract();
                let p = TAU * self.phase;
                pulse(s) * (0.88 * p.sin() + 0.12 * (2. * p).sin())
            }
            Insects => {
                let hz = 4260. + 44. * vibrato(3.25);
                self.phase = (self.phase + reg * hz / synth::play::SR).fract();
                let buzz = TAU * self.phase;
                let rasp = (0.52 + 0.48 * vibrato(46.)) * (0.68 + 0.32 * vibrato(4.5));
                rasp * (0.52 * buzz.sin() + 0.32 * (buzz + TAU * 214. * t).sin() + 0.14 * noise)
            }
        };
        // Distance-dependent atmospheric air absorption: far calls sit back in the valley.
        let air_rate = 0.045 + 0.88 * self.clarity * self.clarity;
        self.air_lp += air_rate * (x - self.air_lp);
        self.ears.sample(self.gain * self.air_lp, self.pan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chorus::{Air, Mix};
    use synth::play::Source;

    fn energy(air: &mut Air) -> [f32; 2] {
        let mut out = [0.; 4096];
        air.add(&mut out);
        assert!(out.iter().all(|x| x.is_finite() && x.abs() < 1.));
        out.as_chunks::<2>()
            .0
            .iter()
            .fold([0., 0.], |[a, b], &[l, r]| [a + l * l, b + r * r])
    }

    #[test]
    fn each_cue_has_a_near_ear_and_dies_without_new_input() {
        for kind in CHANNELS {
            let mix = Mix::default();
            let mut air = Air::new(mix.clone());
            let right = Vec3::X;
            mix.wildlife(Vec3::ZERO, right, [(kind, right, 1.), (kind, -right, 0.1)]);
            let [l, r] = energy(&mut air);
            assert!(r > l && l > 0., "{kind:?}");
            mix.wildlife(Vec3::ZERO, -right, []);
            for _ in 0..16 {
                energy(&mut air);
            }
            assert!(energy(&mut air).into_iter().sum::<f32>() < f32::EPSILON);
        }
    }

    #[test]
    fn a_live_call_turns_with_the_head_and_pause_does_not_replay_it() {
        let mix = Mix::default();
        let mut air = Air::new(mix.clone());
        let submit = |at, strength| {
            mix.wildlife(Vec3::ZERO, Vec3::X, CHANNELS.map(|k| (k, at, strength)));
        };
        submit(Vec3::X, f32::NAN);
        submit(500. * Vec3::X, 1.);
        assert!(energy(&mut air).into_iter().sum::<f32>() < f32::EPSILON);
        submit(Vec3::X, 10.);
        let [l, r] = energy(&mut air);
        assert!(r > l && l > 0.);
        mix.wildlife(Vec3::ZERO, -Vec3::X, []);
        energy(&mut air);
        let [l, r] = energy(&mut air);
        assert!(l > r && r > 0.);
        mix.paused.set(1.);
        for _ in 0..3 {
            energy(&mut air);
        }
        mix.paused.set(0.);
        assert!(energy(&mut air).into_iter().sum::<f32>() < f32::EPSILON);
    }

    #[test]
    fn distant_calls_lose_high_frequencies_compared_to_close_calls() {
        let hf_ratio = |distance: f32| {
            let mix = Mix::default();
            let mut air = Air::new(mix.clone());
            mix.wildlife(
                Vec3::ZERO,
                Vec3::X,
                [(Cue::Starling, Vec3::X * distance, 1.)],
            );
            let mut out = [0.; 8192];
            air.add(&mut out);
            let mut power = 0_f32;
            let mut diff = 0_f32;
            let mut prev = 0_f32;
            for &[_, r] in out.as_chunks::<2>().0 {
                power += r * r;
                diff += (r - prev) * (r - prev);
                prev = r;
            }
            assert!(power > 0.);
            diff / power
        };
        assert!(hf_ratio(125.) < hf_ratio(10.) * 0.75);
    }
}
