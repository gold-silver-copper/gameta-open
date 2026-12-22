//! The wind: noise through resonant band-pass filters whose pitch and
//! loudness follow its speed (a moan in a breeze, a roar and a whistle in a
//! storm), the two ears' noise apart, and the ground it blows over: among
//! rock the air whistles on the edges, sharper and louder; down in shelter
//! it is hushed and lower; snow blown along the surface hisses. Gusts come
//! and go every half second to two seconds, as strong as the game says.

use crate::door::sfx::BLOCK;
use dsp::{Part, Pink, Svf, White};
use synth::play::{Knob, SR, Source};

/// The wind's dials, shared with the sound card's thread.
#[derive(Clone, Debug)]
pub struct WindKnobs {
    /// The air's speed past the listener, m/s (0 to 40).
    pub speed: Knob,
    /// How much of the ground around is rock, 0 to 1.
    pub rock: Knob,
    /// How sheltered the listener stands, 0 to 1.
    pub shelter: Knob,
    /// How much snow (or sand) is blowing along the surface, 0 to 1.
    pub drift: Knob,
    /// How gusty the wind is, 0 (steady) to 1 (it comes and goes by half
    /// its strength).
    pub gusts: Knob,
    /// How loud it is heard, 0 to 1 (the game's effects volume): 1 unless set.
    pub level: Knob,
}

impl Default for WindKnobs {
    fn default() -> WindKnobs {
        WindKnobs {
            speed: Knob::default(),
            rock: Knob::default(),
            shelter: Knob::default(),
            drift: Knob::default(),
            gusts: Knob::default(),
            level: Knob::new(1.0),
        }
    }
}

/// The wind as a source: [`WindKnobs`] steer it.
pub struct Wind {
    knobs: WindKnobs,
    noise: [Pink; 2],
    hiss: [White; 2],
    grains: [White; 2],
    low: [Svf; 2],
    high: [Svf; 2],
    grain_band: [Svf; 2],
    /// The speed, and the rock, shelter, drift and gustiness, as they
    /// glide; and the level.
    speed: f32,
    level: f32,
    ground: [f32; 4],
    /// The gust now, where it is going, and frames until the next.
    gust: f32,
    gust_to: f32,
    gust_in: u32,
    dice: White,
    /// Eddy swirl oscillator phases (radians, wrapped modulo `TAU`), and
    /// frames into the block.
    eddy: [f32; 2],
    at: usize,
    /// The block's levels: moan, whistle (and its share), hiss, grains.
    levels: [f32; 4],
}

impl Wind {
    pub fn new(knobs: WindKnobs) -> Wind {
        Wind {
            knobs,
            noise: [Pink::new(11), Pink::new(29)],
            hiss: [White::new(5), White::new(7)],
            grains: [White::new(41), White::new(43)],
            low: [Svf::default(); 2],
            high: [Svf::default(); 2],
            grain_band: [Svf::new(SR, 5500.0, 0.8); 2],
            speed: 0.0,
            level: 1.0,
            ground: [0.0; 4],
            gust: 0.65,
            gust_to: 0.65,
            gust_in: 0,
            dice: White::new(97),
            eddy: [0.0; 2],
            at: 0,
            levels: [0.0; 4],
        }
    }

    /// The slow swirl in pitch as the air eddies (-1 to 1).
    pub(crate) fn wobble(&self) -> f32 {
        self.eddy[0].sin() * 0.5 + self.eddy[1].sin() * 0.5
    }

    /// Advances the eddy phases by one `BLOCK`, wrapping cleanly modulo `TAU`.
    pub(crate) fn step_eddy(&mut self) {
        use std::f32::consts::TAU;
        let dt = BLOCK as f32 / SR;
        self.eddy[0] = (self.eddy[0] + dt * 0.37).rem_euclid(TAU);
        self.eddy[1] = (self.eddy[1] + dt * 0.113).rem_euclid(TAU);
    }

    /// Retunes the filters and sets the levels for the next block.
    fn retune(&mut self) {
        let [rock, shelter, drift, gusts] = self.ground;
        let wobble = self.wobble();
        let v = self.speed * (1.0 + gusts * (self.gust - 0.65));
        // Shelter takes the wind's force and its top off.
        let moan = (90.0 + v * 22.0 * (1.0 + 0.15 * wobble)) * (1.0 - 0.3 * shelter);
        let whistle = 700.0 + v * 70.0 * (1.0 + 0.2 * wobble);
        // Rock edges sing: a narrower, louder whistle.
        let whistle_q = 8.0 + 12.0 * rock;
        for (k, (low, high)) in self.low.iter_mut().zip(&mut self.high).enumerate() {
            // The two ears a little apart.
            let k = k as f32;
            low.set(&[moan * (1.0 + 0.03 * k), 3.0]);
            high.set(&[whistle * (1.0 + 0.05 * k), whistle_q]);
        }
        let level = (v / 25.0).powf(1.6).min(1.6) * 0.22 * (1.0 - 0.6 * shelter);
        self.levels = [
            level,
            level * (0.3 + 0.7 * rock) * 0.3 * (v / 25.0).min(1.0),
            ((v - 8.0) / 20.0).clamp(0.0, 1.0) * 0.12 * (1.0 - 0.7 * shelter),
            // Snow grains skittering along the surface, as much as is blowing.
            drift * (v / 15.0).min(1.0) * 0.1 * (1.0 - 0.7 * shelter),
        ];
    }
}

impl Source for Wind {
    fn add(&mut self, out: &mut [f32]) {
        let target = self.knobs.speed.get().clamp(0.0, 40.0);
        let ground = [
            &self.knobs.rock,
            &self.knobs.shelter,
            &self.knobs.drift,
            &self.knobs.gusts,
        ]
        .map(|k| k.get().clamp(0.0, 1.0));
        let level = self.knobs.level.get().clamp(0.0, 1.0);
        let slow = 1.0 - (-1.0 / (SR * 0.6)).exp();
        // The ground changes as the listener walks: over a couple of seconds.
        let slower = 1.0 - (-1.0 / (SR * 2.0)).exp();
        let gust = 1.0 - (-1.0 / (SR * 0.8)).exp();
        for [l, r] in out.as_chunks_mut::<2>().0 {
            self.speed += (target - self.speed) * slow;
            self.level += (level - self.level) * slow;
            for (s, t) in self.ground.iter_mut().zip(ground) {
                *s += (t - *s) * slower;
            }
            if self.gust_in == 0 {
                let unit = |w: &mut White| w.sample() * 0.5 + 0.5;
                self.gust_in = (SR * (0.5 + 1.5 * unit(&mut self.dice))) as u32;
                self.gust_to = 0.3 + 0.7 * unit(&mut self.dice);
            }
            self.gust_in -= 1;
            self.gust += (self.gust_to - self.gust) * gust;
            if self.at == 0 {
                self.retune();
                self.step_eddy();
            }
            self.at = (self.at + 1) % BLOCK;
            let [moan, whistle, hiss, grains] = self.levels;
            let mut ear = |k: usize| {
                let n = self.noise.get_mut(k).map_or(0.0, Pink::sample);
                let h = self.hiss.get_mut(k).map_or(0.0, White::sample);
                let g = self.grains.get_mut(k).map_or(0.0, White::sample);
                let lo = self.low.get_mut(k).map_or(0.0, |f| f.outputs(n).band);
                let hi = self.high.get_mut(k).map_or(0.0, |f| f.outputs(n).band);
                let gr = self
                    .grain_band
                    .get_mut(k)
                    .map_or(0.0, |f| f.outputs(g).band);
                (lo * moan + hi * whistle + h * hiss + gr * grains) * self.level
            };
            *l += ear(0);
            *r += ear(1);
        }
    }
}
