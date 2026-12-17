//! The sounds, synthesised once at play's rate (`sound::SR`). A shot is a sharp
//! crack over a low thump and a short tail, each class of gun its own
//! balance (a pistol's dry snap, a rifle's crack and punch, a shotgun's
//! boom), its report the loudest thing in the mix by far; a blast's roar;
//! a round on steel (a ring) and on anything softer (a thud); a tick the
//! player hears when their round finds someone, and a low blow when they
//! are hit themselves; a footfall (`audio/sfx`'s); and the hands at a gun (a magazine out,
//! one home, the action worked, the selector).

use std::f32::consts::TAU;

use dsp::White;
use gunfight_sim::{CalloutKind, Handling, content::items::GunClass};
use play::Clip;

pub struct Bank {
    pistol: Clip,
    smg: Clip,
    carbine: Clip,
    rifle: Clip,
    shotgun: Clip,
    lmg: Clip,
    pub roar: Clip,
    pub ping: Clip,
    pub thud: Clip,
    pub tick: Clip,
    pub hurt: Clip,
    pub footfall: Clip,
    mag_out: Clip,
    mag_in: Clip,
    bolt: Clip,
    selector: Clip,
    shout_alert: Clip,
    shout_urgent: Clip,
    shout_low: Clip,
}

/// A class of gun's report: how much of each part (crack, body, thump,
/// tail), the thump's frequencies from start to end (Hz), and how long it
/// is (s).
struct Report {
    crack: f32,
    body: f32,
    thump: f32,
    tail: f32,
    hz: (f32, f32),
    seconds: f32,
}

const PISTOL: Report = Report {
    crack: 1.0,
    body: 0.7,
    thump: 0.55,
    tail: 0.14,
    hz: (150.0, 70.0),
    seconds: 0.4,
};
const SMG: Report = Report {
    crack: 0.8,
    body: 0.7,
    thump: 0.5,
    tail: 0.12,
    hz: (160.0, 75.0),
    seconds: 0.32,
};
const CARBINE: Report = Report {
    crack: 1.0,
    body: 0.8,
    thump: 0.8,
    tail: 0.2,
    hz: (105.0, 48.0),
    seconds: 0.55,
};
const RIFLE: Report = Report {
    crack: 1.0,
    body: 0.9,
    thump: 1.0,
    tail: 0.28,
    hz: (95.0, 42.0),
    seconds: 0.7,
};
const SHOTGUN: Report = Report {
    crack: 0.7,
    body: 1.0,
    thump: 1.1,
    tail: 0.32,
    hz: (75.0, 34.0),
    seconds: 0.85,
};
const LMG: Report = Report {
    crack: 0.9,
    body: 0.9,
    thump: 0.9,
    tail: 0.25,
    hz: (90.0, 42.0),
    seconds: 0.6,
};

impl Bank {
    pub fn new(rate: f32) -> Self {
        let mut n = White::from_state(0x0b1a_57ed);
        let rumble = render(rate, 1.6, |t| {
            n.sample() * (0.9 * (-t * 9.0).exp() + 0.35 * (-t * 2.2).exp())
                + 0.9 * (TAU * 42.0 * t).sin() * (-t * 6.0).exp()
        });
        let roar = low(rumble, rate, 0.3);
        let mut n = White::from_state(0xfeed_beef);
        let ping = render(rate, 0.3, |t| {
            0.5 * (TAU * 2600.0 * t).sin() * (-t * 14.0).exp()
                + 0.3 * n.sample() * (-t * 120.0).exp()
        });
        let mut n = White::from_state(0xdead_2bad);
        let thud = low(
            render(rate, 0.12, |t| 0.8 * n.sample() * (-t * 45.0).exp()),
            rate,
            0.2,
        );
        let mut n = White::from_state(0x71c4_0001);
        let tick = render(rate, 0.05, |t| {
            0.5 * (TAU * 1700.0 * t).sin() * (-t * 130.0).exp()
                + 0.25 * n.sample() * (-t * 300.0).exp()
        });
        let mut n = White::from_state(0x4a5b_0c3d);
        let hurt = low(
            render(rate, 0.3, |t| {
                0.6 * (TAU * 58.0 * t).sin() * (-t * 16.0).exp()
                    + 0.5 * n.sample() * (-t * 40.0).exp()
            }),
            rate,
            0.35,
        );
        Self {
            pistol: Clip::new(shot(rate, &PISTOL, 0x1234_5678)),
            smg: Clip::new(shot(rate, &SMG, 0x2234_5678)),
            carbine: Clip::new(shot(rate, &CARBINE, 0x3234_5678)),
            rifle: Clip::new(shot(rate, &RIFLE, 0x4234_5678)),
            shotgun: Clip::new(shot(rate, &SHOTGUN, 0x5234_5678)),
            lmg: Clip::new(shot(rate, &LMG, 0x6234_5678)),
            roar: Clip::new(roar),
            ping: Clip::new(ping),
            thud: Clip::new(thud),
            tick: Clip::new(tick),
            hurt: Clip::new(hurt),
            // A boot on hard ground (`audio/sfx`'s steps, at play's rate).
            footfall: sfx::steps::clip(sfx::steps::Ground::Rock, 0x5eed),
            mag_out: Clip::new(click(
                rate,
                &[(0.0, 1500.0, 0.8), (0.03, 900.0, 0.5)],
                0x1a2b_3c4d,
            )),
            mag_in: Clip::new(click(
                rate,
                &[(0.0, 1100.0, 0.9), (0.05, 2300.0, 0.8)],
                0x2b3c_4d5e,
            )),
            bolt: Clip::new(click(
                rate,
                &[(0.0, 1900.0, 0.9), (0.09, 1300.0, 1.0)],
                0x3c4d_5e6f,
            )),
            selector: Clip::new(click(rate, &[(0.0, 3100.0, 0.5)], 0x4d5e_6f70)),
            shout_alert: Clip::new(bark(rate, (155.0, 210.0), 0.16, 0x61c8_8647)),
            shout_urgent: Clip::new(bark(rate, (185.0, 260.0), 0.22, 0x71c8_8647)),
            shout_low: Clip::new(bark(rate, (130.0, 115.0), 0.19, 0x81c8_8647)),
        }
    }

    /// The report of a gun of `class`.
    pub fn report(&self, class: GunClass) -> &Clip {
        match class {
            GunClass::Pistol | GunClass::Revolver => &self.pistol,
            GunClass::Smg => &self.smg,
            GunClass::Carbine => &self.carbine,
            GunClass::Rifle | GunClass::Battle | GunClass::Dmr | GunClass::Bolt => &self.rifle,
            GunClass::Shotgun => &self.shotgun,
            GunClass::Lmg => &self.lmg,
        }
    }

    /// What the hands at a gun sound like.
    pub fn handled(&self, what: Handling) -> &Clip {
        match what {
            Handling::MagOut => &self.mag_out,
            Handling::MagIn => &self.mag_in,
            Handling::Bolt => &self.bolt,
            Handling::Selector => &self.selector,
        }
    }

    /// A short vocal bark for a tactical callout (pre-synthesized, zero
    /// audio-thread allocations).
    pub fn callout(&self, kind: CalloutKind) -> &Clip {
        match kind {
            CalloutKind::Spotted | CalloutKind::Flanking => &self.shout_alert,
            CalloutKind::UnderFire | CalloutKind::FragOut => &self.shout_urgent,
            CalloutKind::Reloading | CalloutKind::ManDown => &self.shout_low,
        }
    }
}

/// Short formant-shaped vocal bark: pitch glides from `hz.0` to `hz.1` over
/// `seconds` with subtle breath noise, filtered low so it reads as a distant
/// human shout rather than a beep.
fn bark(rate: f32, (f0, f1): (f32, f32), seconds: f32, seed: u32) -> Vec<f32> {
    let mut n = White::from_state(seed);
    let mut phase = 0.0f32;
    let raw = render(rate, seconds, |t| {
        let u = (t / seconds).clamp(0.0, 1.0);
        let env = (u / 0.15).min(1.0) * (1.0 - u).powf(1.4);
        let f = f0 + (f1 - f0) * u;
        phase += TAU * f / rate;
        let voice = 0.55 * phase.sin() + 0.30 * (2.0 * phase).sin() + 0.15 * (3.0 * phase).sin();
        env * (voice + 0.18 * n.sample())
    });
    normal(low(raw, rate, 0.25))
}

/// A report: the crack a few milliseconds of bright noise, the body a
/// darker noise over some tens of milliseconds, the thump a falling sine,
/// the tail the room ringing on low; normalised to a peak of 1.
fn shot(rate: f32, r: &Report, seed: u32) -> Vec<f32> {
    let mut crack = White::from_state(seed);
    let bright = render(rate, r.seconds, |t| crack.sample() * (-t * 320.0).exp());
    let mut body = White::from_state(seed.rotate_left(7));
    let dark = low(
        render(rate, r.seconds, |t| body.sample() * (-t * 45.0).exp()),
        rate,
        0.35,
    );
    let mut tail = White::from_state(seed.rotate_left(13));
    let room = low(
        render(rate, r.seconds, |t| tail.sample() * (-t * 7.0).exp()),
        rate,
        0.12,
    );
    let (from, to) = r.hz;
    let mut phase = 0.0;
    let samples = bright
        .iter()
        .zip(&dark)
        .zip(&room)
        .enumerate()
        .map(|(i, ((c, d), m))| {
            let t = i as f32 / rate;
            phase += TAU * (to + (from - to) * (-t * 28.0).exp()) / rate;
            r.crack * c + r.body * d + r.thump * phase.sin() * (-t * 15.0).exp() + r.tail * m
        });
    normal(samples.collect())
}

/// A handling sound: clicks, each `(when, frequency, how loud)`: a very
/// short tone and a tick of noise.
fn click(rate: f32, clicks: &[(f32, f32, f32)], seed: u32) -> Vec<f32> {
    let last = clicks.iter().map(|c| c.0).fold(0.0, f32::max);
    let mut n = White::from_state(seed);
    render(rate, last + 0.05, |t| {
        let noise = n.sample();
        clicks
            .iter()
            .map(|&(when, hz, loud)| {
                let t = t - when;
                if t < 0.0 {
                    return 0.0;
                }
                loud * (0.35 * (TAU * hz * t).sin() * (-t * 260.0).exp()
                    + 0.25 * noise * (-t * 500.0).exp())
            })
            .sum()
    })
}

/// `samples` scaled so the loudest is 1.
fn normal(mut samples: Vec<f32>) -> Vec<f32> {
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if peak > 0.0 {
        samples.iter_mut().for_each(|s| *s /= peak);
    }
    samples
}

/// `seconds` of samples at `rate`, each from its time.
fn render(rate: f32, seconds: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..(seconds * rate) as usize)
        .map(|i| f(i as f32 / rate))
        .collect()
}

/// A one-pole low-pass, `k` its share at the old game's 22 050 Hz (toward
/// 1 lets more through), the same cut-off at `rate`.
fn low(samples: Vec<f32>, rate: f32, k: f32) -> Vec<f32> {
    let k = 1.0 - (1.0 - k).powf(22_050.0 / rate);
    let mut y = 0.0;
    samples
        .into_iter()
        .map(|x| {
            y += (x - y) * k;
            y
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pistol_crack_and_selector_distinguish_even_and_odd_seeds() {
        // White::from_state keeps even seeds distinct from seed | 1 (unlike
        // White::new which forces bit 0), and stays finite and deterministic.
        let sample4 = |seed: u32| {
            let mut w = White::from_state(seed);
            [w.sample(), w.sample(), w.sample(), w.sample()]
        };
        assert_eq!(sample4(0x1234_5678), sample4(0x1234_5678));
        assert_ne!(sample4(0x1234_5678), sample4(0x1234_5678 | 1));
        assert!(sample4(0x1234_5678).iter().all(|s| s.is_finite()));

        let selector = click(play::SR, &[(0.0, 3100.0, 0.5)], 0x4d5e_6f70);
        let odd_selector = click(play::SR, &[(0.0, 3100.0, 0.5)], 0x4d5e_6f70 | 1);
        assert!(!selector.is_empty() && selector.iter().all(|s| s.is_finite()));
        assert_ne!(
            selector.first().map(|s| s.to_bits()),
            odd_selector.first().map(|s| s.to_bits())
        );

        let pistol = shot(play::SR, &PISTOL, 0x1234_5678);
        let odd_pistol = shot(play::SR, &PISTOL, 0x1234_5678 | 1);
        assert!(!pistol.is_empty() && pistol.iter().all(|s| s.is_finite()));
        assert_ne!(
            pistol.first().map(|s| s.to_bits()),
            odd_pistol.first().map(|s| s.to_bits())
        );
    }
}
