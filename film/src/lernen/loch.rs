//! SCHWARZES LOCH's instruments. Under every scene a vast sub-bass drone,
//! two sines beating a fraction of a hertz apart over a dark filtered saw
//! and a rumble. When the metrics rise toward a merger the gravitational
//! wave's chirp sounds, its frequency and amplitude climbing by the
//! inspiral's own law; at the merger it rings down. The accretion disc is
//! a ring of tones, each Doppler-shifted and beamed as it orbits, the
//! inner ones faster. Falling through the event horizon (the plunge's
//! scene, and after the merger) everything but the deepest drone holds a
//! silence.

use super::ensemble::{Hear, fall};
use super::{OPEN, Osc, SR, hash};
use dsp::osc::sin_turns;
use dsp::{Brown, Smoother, Svf, hz};

/// The scenes: the disc's (scheibe, kerr, ergosphaere, zerreissung), the
/// plunge (sturz), the merger (verschmelzung).
const DISC: [usize; 4] = [4, 5, 6, 7];
const PLUNGE: usize = 9;
const MERGER: usize = 10;

/// The chirp's frequency (Hz) as an inspiral `x` 0..1 nears its merger:
/// f grows as (time to merger)^(-3/8), 35 Hz to about 260.
pub(super) fn chirp(x: f32) -> f32 {
    35.0 * (1.0 - 0.995 * x.clamp(0.0, 1.0)).powf(-0.375)
}

pub(super) struct Kit {
    index: usize,
    sub: [Osc; 3],
    dark: Svf,
    brown: Brown,
    chirp: [Osc; 2],
    rising: Smoother,
    seen: f32,
    seen_at: f32,
    ring: f32,
    ring_freq: f32,
    ring_osc: Osc,
    merged: bool,
    disc: [Osc; 6],
    orbit: [f32; 6],
    orbit_step: [f32; 6],
    inv_sqrt_r: [f32; 6],
    disc_ratio: [f32; 6],
    horizon: Smoother,
    crossed: bool,
    hush: f32,
}

impl Kit {
    pub fn new(index: usize, seed: u32) -> Kit {
        let osc = |k: u32| Osc(hash(seed, 500 + k));
        Kit {
            index,
            sub: std::array::from_fn(|k| osc(k as u32)),
            dark: Svf::new(SR, 90.0, 0.9),
            brown: Brown::new(SR, seed ^ 0xB1AC),
            chirp: [osc(10), osc(11)],
            rising: Smoother::new(SR, 0.6, 0.0),
            seen: 0.0,
            seen_at: 0.0,
            ring: 0.0,
            ring_freq: 250.0,
            ring_osc: osc(12),
            merged: false,
            disc: std::array::from_fn(|k| osc(20 + k as u32)),
            orbit: std::array::from_fn(|k| hash(seed, 530 + k as u32)),
            orbit_step: std::array::from_fn(|k| 0.35 * (1.0 + 0.6 * k as f32).powf(-1.5) / SR),
            inv_sqrt_r: std::array::from_fn(|k| 1.0 / (1.0 + 0.6 * k as f32).sqrt()),
            disc_ratio: std::array::from_fn(|k| {
                let tone = OPEN.get(k % 5).copied().unwrap_or(0.0) + if k >= 5 { 12.0 } else { 0.0 };
                (tone / 12.0).exp2()
            }),
            horizon: Smoother::new(SR, 0.25, 1.0),
            crossed: false,
            hush: 1.0,
        }
    }

    /// The black hole plays no theme.
    pub fn note(&mut self, _note: f32, _seconds: f32, _h: &Hear) {}

    pub fn update(&mut self, _note: f32, _level: f32, _h: &Hear) {}

    /// How much of the voice's chord and updates is heard: none past the horizon.
    pub fn hush(&self) -> f32 {
        self.hush
    }

    pub fn run(&mut self, h: &Hear) -> (f32, f32) {
        let (t, tension, acc, root, noise) = (h.t, h.tension, h.acc, h.root, h.noise);
        // Rising: the accuracy a tenth of a second ago against now.
        if t - self.seen_at >= 0.1 || t < self.seen_at {
            let up = ((acc - self.seen) * 40.0).clamp(0.0, 1.0);
            self.rising.set(self.rising.value().max(up * 0.999));
            self.seen = acc;
            self.seen_at = t;
        }
        let rising = self.rising.next(0.0);
        // The horizon: crossed in the plunge once it is most of the way
        // down, and after the merger has rung down; held to the end.
        if self.index == PLUNGE && acc >= 0.8 {
            self.crossed = true;
        }
        if self.index == MERGER && acc >= 0.97 && !self.merged {
            self.merged = true;
            self.ring = 1.0;
            self.ring_freq = chirp(acc);
        }
        if self.merged && self.ring < 0.02 {
            self.crossed = true;
        }
        let open = self.horizon.next(if self.crossed { 0.0 } else { 1.0 });
        self.hush = open;

        // The drone: sub-bass sines a third of a hertz apart, their fifth
        // below, a saw an octave up through a dark low-pass, a rumble.
        let [s0, s1, s2] = &mut self.sub;
        let f = hz(root - 12.0);
        let sub = 0.11 * (s0.sine(f) + s1.sine(f + 0.31)) + 0.05 * s2.sine(hz(root - 17.0));
        let rumble = 0.5 * self.brown.sample() * (0.4 + tension);
        let dark = 0.06 * self.dark.tick(70.0 + 160.0 * (1.0 - tension) + 120.0 * acc, 0.9, s0.0 * 2.0 - 1.0 + rumble).low;
        // Past the horizon only the deepest sine holds.
        let drone = sub * (0.35 + 0.65 * open) + dark * open;

        // The chirp: while the metrics rise, strongest at the merger.
        let gw = if self.merged {
            0.0
        } else {
            let weight = if self.index == MERGER { 1.0 } else { 0.35 };
            let rem = 1.0 - 0.995 * acc.clamp(0.0, 1.0);
            let fc = 35.0 * rem.powf(-0.375);
            // (fc / 35)^(2/3) = rem^(-1/4)
            let amp = 1.0 / (3.8 * rem.sqrt().sqrt());
            let [c0, c1] = &mut self.chirp;
            0.07 * weight * rising * amp * acc.max(0.15) * (c0.sine(2.0 * fc) + 0.5 * c1.sine(4.0 * fc))
        };
        // The ringdown: the new hole's note, dying in a fraction of a second.
        let ring = fall(&mut self.ring, 0.12);
        let rd = 0.12 * ring * self.ring_osc.sine(2.0 * self.ring_freq * (1.0 + 0.2 * ring));

        // The disc: tones on the chord, each on its orbit, inner faster
        // (Kepler), shifted up as it comes toward us and down as it goes,
        // louder approaching (beaming, D^3), panned round.
        let in_disc = DISC.contains(&self.index);
        let bright = if in_disc { 1.0 } else { 0.35 };
        let beta0 = if in_disc { 0.08 + 0.3 * acc } else { 0.03 + 0.1 * acc };
        let disc_base = hz(root + 24.0);
        let (mut l, mut r) = (0.0, 0.0);
        for (k, (o, phase)) in self.disc.iter_mut().zip(self.orbit.iter_mut()).enumerate() {
            let step = self.orbit_step.get(k).copied().unwrap_or(0.0);
            let inv_sr = self.inv_sqrt_r.get(k).copied().unwrap_or(1.0);
            let ratio = self.disc_ratio.get(k).copied().unwrap_or(1.0);
            *phase = (*phase + step).rem_euclid(1.0);
            let beta = (beta0 * inv_sr).min(0.6);
            let toward = sin_turns(*phase);
            let inv_denom = 1.0 / (1.0 - beta * toward);
            let doppler = (1.0 - beta * beta).sqrt() * inv_denom;
            // doppler / sqrt((1 + beta) / (1 - beta)) == (1 - beta) / (1 - beta * toward)
            let beam = ((1.0 - beta) * inv_denom).powi(3);
            let shimmer = 0.75 + 0.25 * sin_turns(t * (5.0 + 1.3 * k as f32));
            let x = 0.022 * bright * beam * shimmer * o.sine(disc_base * ratio * doppler);
            let pan = 0.5 + 0.4 * sin_turns(*phase + 0.25);
            l += x * (1.0 - pan);
            r += x * pan;
        }
        let air = 0.004 * tension * noise * open;
        let sky = gw + rd;
        (drone + (l + air) * open + sky, drone + (r + air) * open + sky)
    }
}
