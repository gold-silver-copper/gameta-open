//! A step is what the foot breaks. In snow, a burst of tiny grain
//! fractures: in cold snow (below about -10 C) they break sharply and
//! squeak, in warmer snow they crunch lower and softer. Snow packed by the
//! wind into a crust (wind glaze) gives a brittle crack, then the crunch
//! under it. On rock a step is gravel clicks. On bare ice it is a hard tick
//! and a short scrape. Under every step, the foot's weight, a soft thud.
//!
//! Steps are rendered ahead, several of each ground, and played as clips:
//! [`Steps::step`] picks the next of its ground and varies its pitch.

use crate::door::sfx::BLOCK;
use dsp::{OnePole, Part, Svf, White};
use synth::play::{Clip, Hear, Out, SR};

/// The ground a step lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Snow below about -10 C: it squeaks.
    ColdSnow,
    Snow,
    /// Snow packed hard by the wind.
    Crust,
    /// Bare ice.
    Ice,
    /// Rock and gravel.
    Rock,
}

impl Ground {
    pub const ALL: [Ground; 5] = [
        Ground::ColdSnow,
        Ground::Snow,
        Ground::Crust,
        Ground::Ice,
        Ground::Rock,
    ];

    /// Its name, as a status line says it.
    pub fn name(self) -> &'static str {
        match self {
            Ground::ColdSnow => "cold-snow",
            Ground::Snow => "snow",
            Ground::Crust => "crust",
            Ground::Ice => "ice",
            Ground::Rock => "rock",
        }
    }
}

/// Steps of each ground rendered ahead, played on an output.
pub struct Steps {
    out: Out,
    clips: Vec<(Ground, Clip)>,
    next: usize,
}

/// Steps rendered of each ground: played in turn, so no two steps running
/// are the same sound.
const EACH: u32 = 6;

impl Steps {
    pub fn new(out: &Out) -> Steps {
        let mut clips = Vec::new();
        for (i, g) in Ground::ALL.into_iter().enumerate() {
            for v in 0..EACH {
                clips.push((g, clip(g, 1000 + i as u32 * 100 + v)));
            }
        }
        Steps {
            out: out.clone(),
            clips,
            next: 0,
        }
    }

    /// A step on `g`, `loud` 0..1, from the foot on the `side` (-1 left,
    /// 1 right).
    pub fn step(&mut self, g: Ground, loud: f32, side: f32) {
        self.next = self.next.wrapping_add(1);
        let pool = self.clips.iter().filter(|(of, _)| *of == g);
        let n = pool.clone().count().max(1);
        if let Some((_, c)) = pool.clone().nth(self.next % n) {
            let pitch = 0.94 + 0.12 * ((self.next * 7 % 11) as f32 / 10.0);
            self.out.play(
                c,
                Hear {
                    gain: loud,
                    pan: side * 0.15,
                    pitch,
                    delay: 0.0,
                },
            );
        }
    }
}

/// One step's sound on `g`, seeded.
pub fn clip(g: Ground, seed: u32) -> Clip {
    Clip::new(samples(g, seed))
}

/// One step's samples on `g` (mono, as a [`Clip`] holds them), seeded:
/// 0.32 s, its loudest at the ground's own level.
pub fn samples(g: Ground, seed: u32) -> Vec<f32> {
    let mut white = White::new(seed);
    let mut dice = seed::Rng::new(u64::from(seed));
    let len = (SR * 0.32) as usize;
    let mut mono = vec![0.0f32; len];
    // The heel, then the sole rolling down: grain fractures spread over the step.
    let (grains, centre, q, spread, decay) = match g {
        Ground::ColdSnow => (90, 2800.0, 9.0, 0.16, 0.004),
        Ground::Snow => (140, 650.0, 1.4, 0.14, 0.006),
        // Under the crust, the snow it broke into, a little later.
        Ground::Crust => (100, 1100.0, 2.0, 0.12, 0.005),
        // Ice: few, hard, high, and quickly over.
        Ground::Ice => (18, 4200.0, 6.0, 0.03, 0.0012),
        Ground::Rock => (55, 3200.0, 3.0, 0.08, 0.0015),
    };
    let mut burst =
        |from: usize, n: usize, mut bp: Svf, env: &dyn Fn(f32) -> f32, w: &mut White| {
            for k in 0..n {
                let x = w.sample() * env(k as f32 / n.max(1) as f32);
                if let Some(s) = mono.get_mut(from + k) {
                    *s += bp.outputs(x).band;
                }
            }
        };
    // A crust breaks first: one brittle crack, bright and at once.
    if g == Ground::Crust {
        let n = (0.012 * SR) as usize;
        let crack = |t: f32| (1.0 - t).powi(3) * 8.0;
        burst(0, n, Svf::new(SR, 2200.0, 0.7), &crack, &mut white);
    }
    // A boot on ice slides a little as it lands: a short, thin scrape.
    if g == Ground::Ice {
        let (from, n) = ((0.01 * SR) as usize, (0.07 * SR) as usize);
        let scrape = |t: f32| (t * 8.0).min(1.0) * (1.0 - t).powi(2) * 0.5;
        burst(from, n, Svf::new(SR, 6000.0, 1.5), &scrape, &mut white);
    }
    for _ in 0..grains {
        let at = (dice.unit().powf(1.6) * spread * SR) as usize;
        let f = centre * (0.6 + 0.9 * dice.unit());
        let mut bp = Svf::new(SR, f, q);
        let amp = 0.25 + 0.75 * dice.unit();
        let n = (decay * SR * (0.5 + dice.unit())) as usize;
        // A squeak glides up a little as the grain lets go.
        let glide = if g == Ground::ColdSnow {
            0.6 * dice.unit()
        } else {
            0.0
        };
        for k in 0..n {
            let t = k as f32 / n.max(1) as f32;
            if glide > 0.0 && k % BLOCK == 0 {
                bp.set(&[f * (1.0 + glide * t), q]);
            }
            let x = white.sample() * (1.0 - t).powi(2) * amp;
            if let Some(s) = mono.get_mut(at + k) {
                *s += bp.outputs(x).band;
            }
        }
    }
    // A soft thud under it all: the foot's weight.
    let mut thud = OnePole::new(SR, 120.0);
    let weight = match g {
        Ground::Rock | Ground::Ice => 0.6,
        _ => 1.4,
    };
    for (k, s) in mono.iter_mut().enumerate() {
        let t = k as f32 / SR;
        *s += thud.run(white.sample()) * (-t / 0.05).exp() * (t * 300.0).min(1.0) * weight;
    }
    let peak = mono.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-6);
    let level = match g {
        Ground::ColdSnow | Ground::Crust => 0.30,
        Ground::Snow => 0.26,
        Ground::Ice | Ground::Rock => 0.22,
    };
    mono.into_iter().map(|s| s / peak * level).collect()
}
