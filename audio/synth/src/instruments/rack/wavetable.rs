//! Band-limited wavetables: a set holds frames (spectra to morph between)
//! at one mip level per octave, each with only the harmonics that stay
//! under Nyquist there. Built by additive synthesis once, at startup.

use super::SR;

pub const LEN: usize = 2048;
const LEVELS: usize = 11;
const LOWEST: f32 = 27.5;

pub struct WaveSet {
    pub frames: usize,
    /// `levels[l]` holds every frame, `LEN` samples each.
    levels: Vec<Vec<f32>>,
}

impl WaveSet {
    /// Builds `frames` spectra: `spectrum(frame_t, harmonic)` gives a
    /// harmonic's amplitude and phase (in turns) for `frame_t` in 0..=1.
    pub fn build(
        frames: usize,
        max_harmonic: usize,
        spectrum: impl Fn(f32, usize) -> (f32, f32),
    ) -> WaveSet {
        let frames = frames.max(1);
        let sine: Vec<f32> = (0..LEN)
            .map(|i| (super::TAU * i as f32 / LEN as f32).sin())
            .collect();
        let mut levels = vec![vec![0.0f32; frames * LEN]; LEVELS];
        for f in 0..frames {
            let ft = if frames == 1 {
                0.0
            } else {
                f as f32 / (frames - 1) as f32
            };
            let spec: Vec<(f32, usize)> = (1..=max_harmonic)
                .map(|h| {
                    let (a, ph) = spectrum(ft, h);
                    (a, (ph.rem_euclid(1.0) * LEN as f32) as usize)
                })
                .collect();
            let mut peak: Option<f32> = None;
            for (l, level) in levels.iter_mut().enumerate() {
                let top = LOWEST * 2f32.powi(l as i32);
                let hmax = ((SR * 0.45) / top).floor().max(1.0) as usize;
                let frame = level.get_mut(f * LEN..(f + 1) * LEN).unwrap_or_default();
                for (h, (a, ph)) in spec.iter().enumerate().take(hmax) {
                    if a.abs() < 1e-5 {
                        continue;
                    }
                    let h1 = h + 1;
                    for (i, s) in frame.iter_mut().enumerate() {
                        *s += a * sine.get((h1 * i + ph) % LEN).copied().unwrap_or(0.0);
                    }
                }
                // Every level shares the loudness of the fullest one.
                let p = *peak.get_or_insert_with(|| {
                    frame.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-6)
                });
                for s in frame.iter_mut() {
                    *s /= p;
                }
            }
        }
        WaveSet { frames, levels }
    }

    /// The sample at `phase` (turns) and `morph` (0..=1 across frames) for
    /// a tone of `hz`.
    pub fn sample(&self, phase: f32, morph: f32, hz: f32) -> f32 {
        let l = ((hz.max(1.0) / LOWEST).log2().ceil().max(0.0) as usize).min(LEVELS - 1);
        let Some(level) = self.levels.get(l) else {
            return 0.0;
        };
        let fpos = morph.clamp(0.0, 1.0) * (self.frames - 1) as f32;
        let f0 = fpos.floor() as usize;
        let f1 = (f0 + 1).min(self.frames - 1);
        let ft = fpos - f0 as f32;
        let x = phase.rem_euclid(1.0) * LEN as f32;
        let i0 = x as usize % LEN;
        let i1 = (i0 + 1) % LEN;
        let xt = x - x.floor();
        let at = |f: usize, i: usize| level.get(f * LEN + i).copied().unwrap_or(0.0);
        let a = at(f0, i0) + (at(f0, i1) - at(f0, i0)) * xt;
        let b = at(f1, i0) + (at(f1, i1) - at(f1, i0)) * xt;
        a + (b - a) * ft
    }
}

fn gauss(x: f32, c: f32, w: f32) -> f32 {
    (-((x - c) / w).powi(2)).exp()
}

/// The sets every patch draws from, by index (`Wave::set`).
pub fn library() -> Vec<WaveSet> {
    let seeded = |h: usize, s: u32| {
        ((h as u32).wrapping_mul(2_654_435_761).wrapping_add(s) % 1000) as f32 / 1000.0
    };
    vec![
        // 0 bowed: a sawtooth through a wooden body, dark to bright.
        WaveSet::build(5, 120, |t, h| {
            let body = 1.0
                + 0.9 * gauss(h as f32 * 260.0, 500.0, 180.0)
                + 0.7 * gauss(h as f32 * 260.0, 2600.0 + 600.0 * t, 700.0);
            (
                (h as f32).powf(-(1.25 - 0.35 * t)) * body,
                seeded(h, 3) * 0.1,
            )
        }),
        // 1 glass: a pad of shifting partials, scattered phases.
        WaveSet::build(8, 48, |t, h| {
            let w = (super::TAU * (t * 1.7 + seeded(h, 5))).sin() * 0.5 + 0.5;
            let a = w * (h as f32).powf(-0.9) * if h % 3 == 0 { 0.4 } else { 1.0 };
            (a, seeded(h, 55))
        }),
        // 2 saw to square, for basses and the acid line.
        WaveSet::build(4, 400, |t, h| {
            let saw = 1.0 / h as f32;
            let sq = if h % 2 == 1 { 1.0 / h as f32 } else { 0.0 };
            (saw + (sq - saw) * t, 0.0)
        }),
        // 3 sub bass: the fundamental, with a 2nd and 3rd harmonic that grow
        // with the morph and a quieter run of harmonics up to the 12th
        // above them, so a note written at 37 Hz is heard where it is
        // written on speakers that play nothing under 200 Hz (the ear puts
        // the fundamental back under harmonics it can hear).
        WaveSet::build(2, 12, |t, h| {
            let a = match h {
                1 => 1.0,
                2 => 0.3 + 0.5 * t,
                3 => 0.1 + 0.3 * t,
                _ => (0.1 + 0.35 * t) * 3.0 / h as f32,
            };
            (a, 0.0)
        }),
    ]
}

/// A wavetable instrument: which set, how its morph moves, an amp envelope,
/// a low-pass that follows the note, vibrato, a detuned twin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    pub set: u8,
    /// Morph at the start, where it settles, and how fast (seconds).
    pub morph: (f32, f32, f32),
    /// A slow wander of the morph: rate in Hz, depth.
    pub lfo: (f32, f32),
    pub amp: super::Adsr,
    /// Low-pass cutoff as a multiple of the note, the extra it opens to at
    /// the start, and how fast that closes (seconds); resonance damping.
    pub cutoff: (f32, f32, f32),
    /// How far the filter goes up with the note: 1 all the way, 0 not at all.
    /// (Where it stands on [`ANCHOR`] it stands however far it follows.)
    pub follow: f32,
    pub q: f32,
    pub vibrato: dsp::Vibrato,
    /// Cents between the twin oscillators (0: one oscillator).
    pub detune: f32,
    pub glide: f32,
    pub gain: f32,
}

/// The note (Hz) a filter that follows less is held at: the D below middle C.
pub(crate) const ANCHOR: f32 = 146.83;

/// What a filter that goes `follow` of the way with a note of `hz` stands at, times
/// what it would if it went all the way.
pub(crate) fn lean(hz: f32, follow: f32) -> f32 {
    (hz.max(1.0) / ANCHOR).powf(follow - 1.0)
}

#[derive(Clone, Copy, Debug)]
pub struct WaveVoice {
    pub patch: Wave,
    rate: f32,
    /// Its note's own pitch, as a ratio.
    pub push: f32,
    phase: [f32; 2],
    env: dsp::Adsr,
    filter: dsp::Svf,
    pub hz: f32,
    target: f32,
    vel: f32,
    t: f32,
    vib: f32,
    glide_k: f32,
    detune_half: f32,
    /// What its filter stands at, times where the note would take it ([`lean`]).
    lean: f32,
}

impl WaveVoice {
    /// The note just struck, as it is `age` samples in (a note entered
    /// late): its envelopes there, never run sample by sample.
    pub fn enter(&mut self, age: u64) {
        self.env.advance(age);
    }

    pub fn new(rate: f32, patch: Wave, hz: f32, vel: f32) -> WaveVoice {
        let rate = dsp::rate(rate);
        let mut env = super::envelope(rate);
        patch.amp.start(&mut env);
        let glide_k = if patch.glide > 0.0 {
            1.0 - (-1.0 / (patch.glide * rate)).exp()
        } else {
            1.0
        };
        let detune_half = if patch.detune != 0.0 {
            2f32.powf(patch.detune / 2400.0)
        } else {
            1.0
        };
        WaveVoice {
            patch,
            rate,
            push: 1.0,
            phase: [0.0, 0.37],
            env,
            filter: dsp::Svf::new(rate, 1_000.0, 0.707),
            hz,
            target: hz,
            vel,
            t: 0.0,
            vib: 0.0,
            glide_k,
            detune_half,
            lean: lean(hz, patch.follow),
        }
    }

    pub fn slide(&mut self, hz: f32, vel: f32) {
        self.env.resume();
        self.target = hz;
        self.lean = lean(hz, self.patch.follow);
        self.vel = self.vel.max(vel * 0.8);
        if self.patch.glide <= 0.0 {
            self.hz = hz;
        }
    }

    /// What sounds is made as `patch` is, from here on (its envelopes are not).
    pub fn tone(&mut self, patch: &Wave) {
        (self.patch.morph, self.patch.cutoff) = (patch.morph, patch.cutoff);
        (self.patch.q, self.patch.follow) = (patch.q, patch.follow);
        self.lean = lean(self.target, patch.follow);
    }

    pub fn retrigger(&mut self, hz: f32, vel: f32) {
        self.slide(hz, vel);
        self.patch.amp.start(&mut self.env);
        self.t = 0.0;
    }

    pub fn release(&mut self) {
        self.env.gate(false);
    }

    pub fn done(&self) -> bool {
        self.env.done()
    }

    pub fn releasing(&self) -> bool {
        self.env.stage() == dsp::env::Stage::Release
    }

    pub fn next(&mut self, sets: &[WaveSet], bright: f32) -> f32 {
        let p = self.patch;
        self.hz += (self.target - self.hz) * self.glide_k;
        self.t += 1.0 / self.rate;
        self.vib = (self.vib + p.vibrato.rate / self.rate).fract();
        let hz = self.hz * self.push * p.vibrato.ratio(self.t, self.vib);
        let env = self.env.sample();
        let settle = 1.0 - (-self.t / p.morph.2.max(0.01)).exp();
        let lfo = (super::TAU * self.t * p.lfo.0).sin() * p.lfo.1;
        let morph = (p.morph.0 + (p.morph.1 - p.morph.0) * settle + lfo + 0.15 * (self.vel - 0.7))
            .clamp(0.0, 1.0);
        let Some(set) = sets.get(usize::from(p.set)) else {
            return 0.0;
        };
        // (The twins either side of the note, half the detune each: the
        // pair is in tune.)
        let half = self.detune_half;
        let hz1 = hz / half;
        let mut s = set.sample(self.phase[0], morph, hz1);
        self.phase[0] = (self.phase[0] + hz1 / self.rate).fract();
        if p.detune != 0.0 {
            let hz2 = hz * half;
            s = 0.6 * (s + set.sample(self.phase[1], morph, hz2));
            self.phase[1] = (self.phase[1] + hz2 / self.rate).fract();
        }
        let open = p.cutoff.0 + p.cutoff.1 * (-self.t / p.cutoff.2.max(0.01)).exp();
        let cutoff = hz * open * (0.5 + bright) * (0.6 + 0.6 * self.vel) * self.lean;
        let low = super::filter(&mut self.filter, self.rate, s, cutoff, p.q).low;
        low * env * p.gain * (0.35 + 0.65 * self.vel)
    }
}
